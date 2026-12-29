#!/usr/bin/env python3
"""Read, change and rewrite stadium geometry in memory. It never saves a park or changes a disc.

  python3 tools/stadium/geometry/geometry.py verify DISC            lossless round trip, every stadium file
  python3 tools/stadium/geometry/geometry.py study DISC [PROFILE]   edit Mario Stadium in memory and check it
      --pack    also compress the result and compare it with the size limits (needs a C compiler)

Formats and rules, with source references: tools/stadium/docs/GEOMETRY_WRITER.md
"""
from collections import Counter
from pathlib import Path
import math
import struct
import sys

sys.dont_write_bytecode = True
TOOLS = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(TOOLS / "datamap"))

STADIUM_FILES = 0x800EFBE8
FILES = {0: "Mario Stadium", 1: "Mario Stadium minigame", 2: "Mario Stadium practice", 3: "Bowser Castle",
         4: "Bowser Castle minigame", 5: "Bowser Castle practice", 6: "Wario Palace", 9: "Yoshi Park",
         10: "Yoshi Park minigame", 12: "Peach Garden", 13: "Peach Garden minigame", 15: "DK Jungle", 18: "Toy Field"}
GRASS, WALL, STRUCTURE, FOUL_LINE, UNCLIMBABLE, DIRT = 1, 2, 3, 4, 5, 6
FOUL = 0x80
MAX_BOXES = 256        # flags[256] in didCollideWithBoundingBoxes
PRELOAD = 0xF0000 - 0x2BC0


class Unsupported(Exception):
    """An edit or file this writer refuses."""


def unpack(fmt, data, at):
    return struct.unpack_from(">" + fmt, data, at)


# ---- Collision (sections 2 and 11) ------------------------------------------------------------------
class Primitive:
    """A triangle list or strip. Each vertex is [x, y, z, type, spare], with +y pointing down."""

    def __init__(self, lead, strip, vertices):
        self.lead, self.strip, self.vertices = lead, strip, vertices

    def count(self):
        return len(self.vertices) - 2 if self.strip else len(self.vertices) // 3

    def triangles(self):
        """(corners, type), wound as the game tests them."""
        v = self.vertices
        for k in range(self.count()):
            if not self.strip:
                a, b, c = v[3 * k:3 * k + 3]
            elif k % 2:
                b, a, c = v[k:k + 3]
            else:
                a, b, c = v[k:k + 3]
            yield (a, b, c), c[3]


class Collision:
    """Boxes over triangle groups. Boxes may share a group."""

    def __init__(self, data, start, end):
        count, self.spare = unpack("HH", data, start)
        table = unpack("%dI" % (count + 1), data, start + 4)
        if not 0 < count <= MAX_BOXES or table[0] != 8 + 4 * count:
            raise Unsupported("unknown collision header")
        self.boxes = [list(unpack("6f", data, start + table[0] + 24 * i)) for i in range(count)]
        order = sorted(set(table[1:]))
        if order[0] != table[0] + 24 * count:
            raise Unsupported("unknown data before the first collision group")
        self.refs = [order.index(o) for o in table[1:]]
        self.groups, self.closed = [], []
        at = start + order[0]
        for i, offset in enumerate(order):
            if at != start + offset:
                raise Unsupported("gap between collision groups")
            group, closed = [], True
            while True:
                if at + 4 > end:
                    # Some files end without the final zero and rely on the zero that follows.
                    closed = False
                    break
                lead, strip, n = unpack("BBH", data, at)
                at += 4
                if n == 0:
                    if lead or strip:
                        raise Unsupported("unknown group ending")
                    break
                m = n + 2 if strip else 3 * n
                if at + 16 * m > end or strip > 1:
                    raise Unsupported("collision runs past its section")
                group.append(Primitive(lead, strip, [list(unpack("3f2H", data, at + 16 * k)) for k in range(m)]))
                at += 16 * m
            if not closed and i + 1 != len(order):
                raise Unsupported("unfinished collision group")
            self.groups.append(group)
            self.closed.append(closed)
        self.tail = bytes(data[at:end])
        if any(self.tail):
            raise Unsupported("unknown data after the collision")

    def bytes(self):
        """Serialize without the padding after the last group."""
        head = 8 + 4 * len(self.boxes)
        body, offsets = bytearray(), []
        for group, closed in zip(self.groups, self.closed):
            offsets.append(head + 24 * len(self.boxes) + len(body))
            for p in group:
                if not 0 < p.count() < 0x10000:
                    raise Unsupported("too many triangles in one list")
                body += struct.pack(">BBH", p.lead, p.strip, p.count())
                for v in p.vertices:
                    body += struct.pack(">3f2H", *v)
            if closed:
                body += bytes(4)
        out = struct.pack(">HHI", len(self.boxes), self.spare, head)
        out += b"".join(struct.pack(">I", offsets[r]) for r in self.refs)
        return out + b"".join(struct.pack(">6f", *b) for b in self.boxes) + bytes(body)

    def triangles(self):
        """(group, corners, type) for every triangle."""
        for i, group in enumerate(self.groups):
            for p in group:
                for corners, kind in p.triangles():
                    yield i, corners, kind

    def fit(self, group):
        """The exact box around a group."""
        points = [v for p in self.groups[group] for v in p.vertices]
        return [f32(pick(v[k] for v in points)) for pick in (min, max) for k in range(3)]


def f32(value):
    return struct.unpack(">f", struct.pack(">f", value))[0]


# ---- Drawing (sections 0 and 3) ---------------------------------------------------------------------
class Model:
    """One drawn group: position array, placement, bounds and the triangles that use them."""

    def __init__(self, data, layout, move):
        self.layout, self.move = layout, move
        pos, _, tex, _, display = unpack("5I", data, layout)
        array, self.count, quant, parts = unpack("IHBB", data, layout + pos)
        if quant >> 4 != 3 or parts != 3:
            raise Unsupported("unknown vertex positions")
        self.array, self.unit = layout + array, float(1 << (quant & 15))
        self.raw = [list(unpack("3h", data, self.array + 6 * i)) for i in range(self.count)]
        self.bounds = unpack("6f", data, layout + 0x1C)
        self.triangles = list(self._triangles(data, tex, display))   # (texture, three position indices)

    def point(self, i):
        return [self.raw[i][k] / self.unit + self.move[k] for k in range(3)]

    def _triangles(self, data, tex, display):
        states, count = unpack("IH", data, self.layout + display + 4)
        widths, bound = None, None
        for s in range(count):
            kind, _, _, setting, first, size = unpack("BBHIII", data, self.layout + states + 16 * s)
            if kind == 1 and not setting >> 13 & 7:
                bound = setting & 0x1FFF
            elif kind == 2:
                widths = [{0: 0, 2: 1, 3: 2}[setting >> 2 * k & 3] for k in range(16)]
            if not (first and size):
                continue
            at = self.layout + first
            end, stride = at + size, sum(widths)
            while at < end:
                op = data[at]
                if op in (0, 0x61, 0x08):
                    at += {0: 1, 0x61: 5, 0x08: 6}[op]
                    continue
                n, = unpack("H", data, at + 1)
                at += 3 + widths[0]
                v = [unpack("BBH"[widths[1]], data, at + stride * i)[0] for i in range(n)]
                at += n * stride - widths[0]
                if op == 0x80:
                    faces = [f for q in range(0, n - 3, 4) for f in ((q, q + 1, q + 2), (q, q + 2, q + 3))]
                elif op == 0x90:
                    faces = [(q, q + 1, q + 2) for q in range(0, n - 2, 3)]
                elif op == 0x98:
                    faces = [(q + q % 2, q + 1 - q % 2, q + 2) for q in range(n - 2)]
                elif op == 0xA0:
                    faces = [(0, q, q + 1) for q in range(1, n - 1)]
                else:
                    raise Unsupported("unknown drawing command")
                for f in faces:
                    yield bound, tuple(v[k] for k in f)


# ---- The file ---------------------------------------------------------------------------------------
class Stadium:
    """A stadium file. Everything not modelled is kept as the original bytes."""

    def __init__(self, data):
        self.data = bytes(data)
        self.header = list(unpack("16I", data, 0))
        used = [o for o in self.header if o]
        if self.header[0] != 0x40 or used != sorted(used) or any(o % 32 for o in used):
            raise Unsupported("not a stadium file")
        self.collision = Collision(data, self.header[2], self.header[3])
        self.sun = Collision(data, self.header[11], len(data)) if self.header[11] else None
        actor, geo = self.header[0], self.header[3]
        moves = {}
        for i in range(unpack("H", data, actor + 6)[0]):
            bone = actor + 0x20 + 0x1C * i
            control, name = unpack("I", data, bone)[0], unpack("H", data, bone + 0x14)[0]
            if control and data[actor + control] & ~8:
                raise Unsupported("a field model is turned or scaled")
            moves[name] = unpack("3f", data, actor + control + 32) if control else (0.0, 0.0, 0.0)
        count, table = unpack("II", data, geo + 12)
        self.models = [Model(data, geo + unpack("I", data, geo + table + 8 * i)[0], moves[i]) for i in range(count)]

    def bytes(self):
        out = bytearray(self.data)
        for m in self.models:
            for i, v in enumerate(m.raw):
                if any(not -0x8000 <= c < 0x8000 for c in v):
                    raise Unsupported("a drawn corner is out of range")
                struct.pack_into(">3h", out, m.array + 6 * i, *v)
        if self.sun:
            sun = self.sun.bytes() + self.sun.tail
            out[self.header[11]:] = sun
        start, end = self.header[2], self.header[3]
        body = self.collision.bytes()
        if len(body) + len(self.collision.tail) == end - start:
            body += self.collision.tail
        else:
            body += bytes(-len(body) % 32)
        grow = len(body) - (end - start)
        out[start:end] = body
        # Offsets inside each section are relative to that section, so only the root words move.
        struct.pack_into(">16I", out, 0, *[o + grow if o > start else o for o in self.header])
        return bytes(out)


# ---- The game's ray test, in double precision ---------------------------------------------------------
class Rays:
    """`didCollideWithBoundingBoxes` and `checkTriangleCollisions` for one collision section."""

    def __init__(self, collision, boxes=True):
        self.boxes = boxes and collision.boxes
        groups = [[(tuple(tuple(v[:3]) for v in c), t) for p in g for c, t in p.triangles()] for g in collision.groups]
        self.groups = [groups[r] for r in collision.refs]

    def hit(self, a, b):
        """(type, point) of the first surface from a to b, or (0, None)."""
        negative = lambda v: math.copysign(1.0, v) < 0   # noqa: E731
        if a[0] == b[0] and a[2] == b[2]:
            if a[1] - b[1] <= 0:
                view = lambda p: (a[0] - p[0], a[2] - p[2], a[1] - p[1])   # noqa: E731
            else:
                view = lambda p: (a[0] - p[0], p[2] - a[2], p[1] - a[1])   # noqa: E731
        else:
            look = unit([a[k] - b[k] for k in range(3)])
            right = unit(cross((0.0, 1.0, 0.0), look))
            up = cross(look, right)
            view = lambda p: [dot([p[k] - a[k] for k in range(3)], axis) for axis in (right, up, look)]   # noqa: E731
        best, kind = math.dist(a, b), 0
        for i, group in enumerate(self.groups):
            if self.boxes:
                box = self.boxes[i]
                if any(negative(a[k] - box[k]) and negative(b[k] - box[k]) or
                       negative(box[3 + k] - a[k]) and negative(box[3 + k] - b[k]) for k in range(3)):
                    continue
            for corners, t in group:
                p, q, r = (view(c) for c in corners)
                if p[0] * q[1] - q[0] * p[1] < 0 or q[0] * r[1] - r[0] * q[1] < 0 or r[0] * p[1] - p[0] * r[1] < 0:
                    continue
                n = cross([q[k] - p[k] for k in range(3)], [r[k] - q[k] for k in range(3)])
                if n[2] == 0:
                    continue
                d = -dot(n, p) / n[2]
                if 0 <= d < best:
                    best, kind = d, t
        if not kind:
            return 0, None
        whole = math.dist(a, b)
        return kind, tuple(a[k] + (b[k] - a[k]) * best / whole for k in range(3))


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(v):
    size = math.sqrt(dot(v, v))
    return tuple(c / size for c in v)


# ---- Mario Stadium's outfield wall ----------------------------------------------------------------------
# Corners of the wall face, left to right, from the collision. Runs 2 to 5 are fair, 0, 1 and 6 are foul.
CORNERS = [(-60.703, 52.091), (-59.134, 54.609), (-57.422, 57.357), (-41.547, 82.787), (-13.305, 100.038),
           (15.781, 100.038), (57.461, 57.396), (60.701, 54.090)]
TOP = 4.0            # stock wall height
REACH = 0.72         # the wall top is 0.64 deep, bunting stands up to 0.66 in front
POLE = 58            # texture of the foul poles
TRACK = 4.25         # narrowest dirt strip in front of the wall
MAX_INWARD = 4.0     # the wall must stay on that strip
MAX_TOP = 8.0        # the over-the-wall guess in ball_physics.c uses a fixed height of 8

# Shapes are {(run, position along it): (height added, units moved toward home)}. Between keys the change is linear.
# They are play-scale sketches, not measurements of any real park.
PROFILES = {
    "tall-left": {
        "about": "Fenway-inspired: a tall wall from the left pole to left-center",
        "keys": {(1, 0): (0, 0), (1, 1): (3.5, 0), (2, 0): (3.5, 0), (2, 1): (3.5, 0), (3, 0): (3.5, 0),
                 (3, 1 / 3): (0, 0), (3, 1): (0, 0)}},
    "angled-right": {
        "about": "Giants-inspired: right field is taller, closer and bent, so right-center plays deeper beside it",
        "keys": {(5, 0): (0, 0), (5, 0.306): (0, 0), (5, 0.569): (2.5, 3), (5, 1): (2.5, 0), (6, 0): (2.5, 0),
                 (6, 1): (0, 0)}},
    "short-center": {
        "about": "Fence distance: straightaway center moves in, so all three fair runs change length",
        "keys": {(3, 0): (0, 0), (3, 1): (0, 4), (4, 0): (0, 4), (4, 1): (0, 4), (5, 0): (0, 4), (5, 1): (0, 0)}},
}


def along(x, z, only=None):
    """(run, position 0 to 1, offset behind the face) of the nearest wall run."""
    best = None
    for run, (a, b) in enumerate(zip(CORNERS, CORNERS[1:])):
        if only is not None and run != only:
            continue
        dx, dz = b[0] - a[0], b[1] - a[1]
        size = math.hypot(dx, dz)
        t = ((x - a[0]) * dx + (z - a[1]) * dz) / size ** 2
        held = min(1.0, max(0.0, t))
        distance = math.hypot(x - a[0] - dx * held, z - a[1] - dz * held)
        if best is None or distance < best[0]:
            best = distance, run, t if only is not None else held, ((z - a[1]) * dx - (x - a[0]) * dz) / size
    return best[1:]


class Shape:
    """A checked wall profile."""

    def __init__(self, keys):
        self.runs = {}
        for (run, t), (rise, inward) in keys.items():
            if not 1 <= run <= 6 or not 0 <= t <= 1:
                raise Unsupported("only the wall from the left corner to the right corner can change")
            if not all(map(math.isfinite, (rise, inward))):
                raise Unsupported("the change is not a number")
            if inward < 0:
                raise Unsupported("moving a wall outward would leave grass under the stands")
            if inward > MAX_INWARD:
                raise Unsupported("a wall can move in by at most %g units" % MAX_INWARD)
            if not 0 <= rise <= MAX_TOP - TOP:
                raise Unsupported("the wall top must stay between %g and %g" % (TOP, MAX_TOP))
            if inward and (run in (1, 6) or (run, t) in ((2, 0), (5, 1))):
                raise Unsupported("the foul poles cannot move")
            # The direction is fixed at each key, so a straight wall between two keys stays straight.
            (ax, az), (bx, bz) = CORNERS[run], CORNERS[run + 1]
            x, z = ax + (bx - ax) * t, az + (bz - az) * t
            away = math.hypot(x, z)
            self.runs.setdefault(run, []).append((float(t), (float(rise), -x / away * inward, -z / away * inward)))
        for run, points in self.runs.items():
            points.sort()
            if points[0][0] != 0 or points[-1][0] != 1:
                raise Unsupported("run %d needs values at both ends" % run)
        for run in range(0, 7):
            if math.dist(self.at(run, 1.0), self.at(run + 1, 0.0)) > 1e-9:
                raise Unsupported("the wall would tear between runs %d and %d" % (run, run + 1))

    def at(self, run, t):
        points = self.runs.get(run)
        if not points:
            return 0.0, 0.0, 0.0
        for (t0, a), (t1, b) in zip(points, points[1:]):
            if t <= t1:
                u = (t - t0) / (t1 - t0)
                return tuple(a[k] + (b[k] - a[k]) * u for k in range(3))
        return points[-1][1]

    def bends(self):
        return [(run, t) for run, points in self.runs.items() for t, _ in points if 0 < t < 1]

    def moved(self, p, ground=False):
        """New place of a point that belongs to the wall, or None. The same rule serves drawing and
        collision, so corners that touch before an edit still touch after it. `ground` also squeezes
        the dirt strip in front of the wall evenly instead of letting the wall pass over it."""
        x, h, z = p[0], -p[1], p[2]
        run, t, behind = along(x, z)
        near = along(x, z, run)[1]
        a, b = CORNERS[run], CORNERS[run + 1]
        size = math.hypot(b[0] - a[0], b[1] - a[1])
        part = 1.0
        if ground and -TRACK < behind < -REACH:
            part, behind = (behind + TRACK) / (TRACK - REACH), 0.0
        if not -REACH <= behind <= REACH or abs(near - t) * size > REACH or not -0.05 < h < 4.2:
            return None
        rise, dx, dz = self.at(run, t)
        if h < 1.0 or behind > 0.5 and h < 3.9:   # foot of the wall, and the step behind its top
            rise = 0.0
        if not (rise or dx or dz):
            return None
        return [x + dx * part, p[1] - rise, z + dz * part]


def key(p):
    return tuple(round(c, 3) for c in p[:3])


def cut(corners, run, t):
    """Split one triangle where it crosses position t of a wall run. Order is kept."""
    side = [along(v[0], v[2], run)[1] - t for v in corners]
    size = math.dist(CORNERS[run], CORNERS[run + 1])
    if min(side) * size > -0.01 or max(side) * size < 0.01:
        return [corners]
    before, after = [], []
    for i in range(3):
        a, b, da, db = corners[i], corners[(i + 1) % 3], side[i], side[(i + 1) % 3]
        if da <= 0:
            before.append(a)
        if da >= 0:
            after.append(a)
        if da * db < 0:
            # Always from the same end, so neighbours get the identical point.
            if key(b) < key(a):
                a, b, da, db = b, a, db, da
            u = da / (da - db)
            middle = [f32(a[k] + (b[k] - a[k]) * u) for k in range(3)] + corners[2][3:]
            before.append(middle)
            after.append(middle)
    return [[p[0], p[i], p[i + 1]] for p in (before, after) for i in range(1, len(p) - 1)]


def edit(park, keys):
    """Apply a wall shape to drawing, collision and boxes. Returns what changed."""
    shape = Shape(keys)
    walls = {key(v)[::2] for _, c, t in park.collision.triangles() if t & 0x7F == WALL for v in c if v[1] < -3.9}
    for x, z in CORNERS:
        if not any(math.hypot(x - a, z - b) < 0.02 for a, b in walls):
            raise Unsupported("this park does not have Mario Stadium's outfield wall")
    model = park.models[1]
    for run, t in shape.bends():
        size = math.dist(CORNERS[run], CORNERS[run + 1])
        face = [along(p[0], p[2]) for p in map(model.point, range(model.count)) if abs(p[1] + TOP) < 0.03]
        if not any(r == run and abs(u - t) * size < 0.1 and abs(o) < 0.05 for r, u, o in face):
            raise Unsupported("the drawn wall has no corner at %d:%.3f to bend at" % (run, t))

    touched, splits = set(), 0
    c = park.collision
    for g, group in enumerate(c.groups):
        for p in group:
            pieces, changed = [corners for corners, _ in p.triangles()], False
            for run, t in shape.bends():
                size = math.dist(CORNERS[run], CORNERS[run + 1])
                result = []
                for corners in pieces:
                    # Split only when an edge lies along the wall; the rest of the triangle follows.
                    near = [along(v[0], v[2], run) for v in corners]
                    edge = [u for v, (_, u, o) in zip(corners, near) if abs(o) <= REACH and -4.2 < v[1] < 0.05
                            and -REACH < u * size < size + REACH]
                    split = len(edge) > 1 and (min(edge) - t) * size < -0.01 and (max(edge) - t) * size > 0.01
                    new = cut(corners, run, t) if split else [corners]
                    changed |= len(new) > 1
                    splits += len(new) - 1
                    result += new
                pieces = result
            if changed:
                p.strip, p.vertices = 0, [list(v) for corners in pieces for v in corners]
                touched.add(g)
            for v in p.vertices:
                # Foul poles stand behind the wall and stay where they are.
                new = None if v[3] & 0x7F == FOUL_LINE else shape.moved(v, v[3] & 0x7F in (GRASS, DIRT))
                if new:
                    v[:3] = [f32(n) for n in new]
                    touched.add(g)
    for i, r in enumerate(c.refs):
        if r in touched:
            c.boxes[i] = c.fit(r)

    drawn = 0
    for number, m in enumerate(park.models):
        if number == 0:   # the field itself; the wall is in the other two groups
            continue
        fixed = {i for texture, f in m.triangles if texture == POLE for i in f}
        for i in range(m.count):
            p = m.point(i)
            if i in fixed or number == 2 and p[1] > -1.0 and along(p[0], p[2])[2] > 0.5:
                continue
            new = shape.moved(p)
            if new:
                m.raw[i] = [round((new[k] - m.move[k]) * m.unit) for k in range(3)]
                drawn += 1
    return {"collision groups": len(touched), "collision triangles added": splits, "drawn corners moved": drawn}


# ---- Checks on the finished bytes -------------------------------------------------------------------------
def verify_edit(before, after, keys):
    """Re-read the new file and test it. Returns a list of (check, passed, detail)."""
    old, new, shape, out = Stadium(before), Stadium(after), Shape(keys), []
    note = lambda name, ok, detail="": out.append((name, bool(ok), detail))   # noqa: E731
    note("writes back to the same bytes", new.bytes() == after)

    grow = len(after) - len(before)
    note("only the collision section changes size", grow == new.header[3] - old.header[3] and grow % 32 == 0,
         "%+d bytes" % grow)
    note("root offsets stay aligned and in order", all(
        n == (o + grow if o > old.header[2] else o) for o, n in zip(old.header, new.header)))
    blank = bytearray(before), bytearray(after)
    for data, park in zip(blank, (old, new)):
        for m in park.models:
            data[m.array:m.array + 6 * m.count] = bytes(6 * m.count)
        del data[park.header[2]:park.header[3]]
        del data[:0x40]
    note("textures, UVs, colours, lists and layout are identical", blank[0] == blank[1])

    fits = [max(abs(a - b) for a, b in zip(box, new.collision.fit(r))) for box, r in
            zip(new.collision.boxes, new.collision.refs)]
    note("every box fits its triangles exactly", max(fits) == 0, "%d boxes" % len(fits))
    note("drawn corners stay inside the drawing bounds", all(
        m.bounds[2 * k] <= v[k] / m.unit <= m.bounds[2 * k + 1] for m in new.models for v in m.raw for k in range(3)))

    # Same place before means same place after, across both representations.
    def places(park):
        return [key(v) for _, c, t in park.collision.triangles() if t & 0x7F != FOUL_LINE for v in c]
    def normal(p, q, r):
        return cross([q[k] - p[k] for k in range(3)], [r[k] - p[k] for k in range(3)])
    flipped = []
    for a, b in zip(old.models, new.models):
        for texture, f in a.triangles:
            n0, n1 = normal(*map(a.point, f)), normal(*map(b.point, f))
            if n0 != n1 and dot(n0, n0) > 1e-9 and dot(n0, n1) <= 0:
                flipped.append("drawn texture %d" % texture)
    # Ground must face up. The stock file has one sliver, so the counts are compared with stock.
    tests = [lambda c, t: t & 0x7F in (GRASS, DIRT) and normal(*c)[1] > 1e-5,
             lambda c, t: dot(normal(*c), normal(*c)) < 1e-10]
    (down0, thin0), (down1, thin1) = ([sum(test(c, t) for _, c, t in p.collision.triangles()) for test in tests]
                                      for p in (old, new))
    if down1 > down0:
        flipped.append("%d ground triangles" % (down1 - down0))
    note("no surface is turned inside out", not flipped, ", ".join(flipped))
    note("no new zero-size triangles", thin1 <= thin0, "%d, stock %d" % (thin1, thin0))
    kinds = [Counter(t for _, _, t in p.collision.triangles()) for p in (old, new)]
    note("no surface type is added or lost", set(kinds[0]) == set(kinds[1]) and len(places(new)) >= len(places(old)))

    rays = [Rays(old.collision), Rays(new.collision)]
    plain = Rays(new.collision, boxes=False)
    faces = [tuple(tuple(m.point(i)) for i in f) for m in new.models[1:2] for t, f in m.triangles if t in (27, 28)]
    drawn = Rays.__new__(Rays)
    drawn.boxes, drawn.groups = None, [[(f[::-1], 1) for f in faces] + [(f, 1) for f in faces]]
    gaps = []
    wrong = Counter()
    lengths, tops = [], []
    for step in range(-58, 59):
        angle = math.radians(step * 0.79)
        way = math.sin(angle), math.cos(angle)
        point = lambda r, h: (way[0] * r, -h, way[1] * r)   # noqa: E731
        first = rays[1].hit(point(0, 0.5), point(200, 0.5))
        stock = rays[0].hit(point(0, 0.5), point(200, 0.5))
        if not first[1] or first[0] & 0x7F != WALL:
            wrong["fielder probe does not find a wall"] += 1
            continue
        wall = math.hypot(first[1][0], first[1][2])
        run, t, _ = along(stock[1][0], stock[1][2])
        lengths.append((step * 0.79, math.hypot(stock[1][0], stock[1][2]), wall))
        top = None
        for h10 in range(5, 84):
            kind, at = rays[1].hit(point(wall - 1.5, h10 / 10), point(wall + 0.3, h10 / 10))
            if kind & 0x7F == WALL:
                top = h10 / 10
        if top is None:
            wrong["no wall top"] += 1
            continue
        tops.append(top)
        if drawn.hit(point(wall - 3, top + 0.25), point(wall + 3, top + 0.25))[1]:
            wrong["drawn wall is taller than the solid one"] += 1
        if rays[1].hit(point(wall - 3, top + 0.25), point(wall + 0.5, top + 0.25))[0]:
            wrong["a ball just over the top is stopped"] += 1
        for h in (0.5, top - 0.2):
            seen = drawn.hit(point(wall - 3, h), point(wall + 3, h))
            solid = rays[1].hit(point(wall - 3, h), point(wall + 3, h))
            if not seen[1] or not solid[1]:
                wrong["drawn wall missing"] += 1
            else:
                gaps.append(abs(math.dist(seen[1], solid[1])))
        # A fair ball just over the top must be above structure at once and all the way to the old wall.
        far = math.hypot(stock[1][0], stock[1][2]) + 0.7
        r = wall + 0.1
        while r < far:
            kind, _ = rays[1].hit(point(r, top + 1.5), (way[0] * r, 10.0, way[1] * r))
            if kind & 0x7F not in (STRUCTURE, FOUL_LINE):
                wrong["not structure behind the wall (type %d)" % (kind & 0x7F)] += 1
            r += 0.2
        for back in (0.3, 1.0, 3.0, 8.0):
            kind, _ = rays[1].hit(point(wall - back, 3), (way[0] * (wall - back), 10.0, way[1] * (wall - back)))
            if kind & 0x7F not in (GRASS, DIRT):
                wrong["not ground in front of the wall (type %d)" % (kind & 0x7F)] += 1
        for h in (0.5, top - 0.3, top + 0.5, 12.0):
            a, b = point(wall - 6, h), point(wall + 25, h * 0.6)
            if rays[1].hit(a, b) != plain.hit(a, b):
                wrong["a box hides a surface"] += 1
    note("fielders and balls meet a wall at every angle", not wrong, dict(wrong) or "%d angles" % len(lengths))
    note("wall tops", tops and max(tops) <= MAX_TOP, tops and "%.1f to %.1f units" % (min(tops), max(tops)))
    note("drawn wall and collision wall agree", gaps and max(gaps) < 0.1, gaps and "largest gap %.3f units" % max(gaps))

    same, moved, shifted = Counter(), [], 0.0
    for x in range(-66, 67, 6):
        for z in range(-48, 103, 6):
            run, t, behind = along(x + 0.37, z + 0.29)
            if abs(behind) < 9 and shape.runs.get(run):
                continue
            a, b = (x + 0.37, -30.0, z + 0.29), (x + 0.37, 10.0, z + 0.29)
            r0, r1 = rays[0].hit(a, b), rays[1].hit(a, b)
            change = math.dist(r0[1], r1[1]) if r0[0] and r1[0] else 0.0
            # Structure behind the fence may share an edge with the moved wall. Playable ground may not move.
            if r0[0] & 0x7F == STRUCTURE:
                shifted = max(shifted, change)
                change = 0.0
            equal = r0[0] == r1[0] and change < 1e-4
            same[equal] += 1
            if not equal:
                moved.append("(%.1f, %.1f) type %d to %d" % (a[0], a[2], r0[0], r1[0]))
    note("ground and surface types away from the edit are unchanged", not moved, ", ".join(moved[:4]) or
         "%d points, structure behind the fence shifts by up to %.2f in height" % (same[True], shifted))
    return out, lengths


def load(path):
    import disc as dm
    disc = dm.Disc(path)
    dol = disc.image("dol")

    def read(slot):
        desc = dol.desc_at(dol.ram_off(STADIUM_FILES + 16 * slot))
        return bytes(dm.unpack(desc, disc.read_zzzz(desc[2], desc[3]))), desc
    read.close = disc.close
    return read


def packed_size(data):
    """Compress with the project's own C codec, built in a temporary folder."""
    import ctypes
    import subprocess
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        library = Path(folder) / "lzss.so"
        subprocess.run(["cc", "-O2", "-shared", "-fPIC", "-o", str(library), str(TOOLS / "modding" / "lzss.c")],
                       check=True)
        lib = ctypes.CDLL(str(library))
        lib.lzss_compress_optimal.restype = ctypes.c_size_t
        lib.lzss_compress_optimal.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p] + [ctypes.c_int] * 3
        lib.lzss_decompress.restype = ctypes.c_longlong
        lib.lzss_decompress.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t,
                                        ctypes.c_int, ctypes.c_int]
        out = ctypes.create_string_buffer(len(data) * 9 // 8 + 64)
        size = lib.lzss_compress_optimal(data, len(data), out, 11, 4, 256)
        back = ctypes.create_string_buffer(len(data))
        if lib.lzss_decompress(out.raw[:size], size, back, len(data), 11, 4) < 0 or back.raw != data:
            raise Unsupported("the compressed file does not unpack to the same bytes")
        return size


def main(args):
    pack = "--pack" in args
    args = [a for a in args if a != "--pack"]
    if len(args) not in (2, 3) or args[0] not in ("verify", "study") or args[0] == "verify" and len(args) != 2:
        raise SystemExit(__doc__)
    read = load(args[1])
    if args[0] == "verify":
        for slot, name in FILES.items():
            data, _ = read(slot)
            park = Stadium(data)
            if park.bytes() != data:
                raise SystemExit("%s: DIFFERENT after the round trip" % name)
            print("%-24s identical, %7d bytes, %2d boxes, %4d collision triangles, %5d drawn triangles" % (
                name, len(data), len(park.collision.boxes), sum(1 for _ in park.collision.triangles()),
                sum(len(m.triangles) for m in park.models)))
        return 0
    names = args[2:] or list(PROFILES)
    data, desc = read(0)
    failed = False
    for name in names:
        if name not in PROFILES:
            raise SystemExit("profiles: " + ", ".join(PROFILES))
        profile = PROFILES[name]
        park = Stadium(data)
        changes = edit(park, profile["keys"])
        new = park.bytes()
        checks, lengths = verify_edit(data, new, profile["keys"])
        print("\n%s\n  %s" % (name, profile["about"]))
        print("  " + ", ".join("%s: %s" % item for item in changes.items()))
        for title, ok, detail in checks:
            failed |= not ok
            print("  %-4s %s%s" % ("ok" if ok else "FAIL", title, " (%s)" % detail if detail else ""))
        shown = [row for row in lengths if any(abs(row[0] - a) < 0.4 for a in (-44, -30, -15, 0, 15, 30, 44))]
        print("  wall distance from home, stock -> new: " + ", ".join("%+.0f deg %.1f -> %.1f" % r for r in shown))
        if pack:
            size = packed_size(new)
            print("  packed %d (stock %d, Mario's disc space 815104, preload buffer %d), unpacked %d (stock %d)" % (
                size, desc[3], PRELOAD, len(new), len(data)))
            failed |= size > PRELOAD
    return int(failed)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
