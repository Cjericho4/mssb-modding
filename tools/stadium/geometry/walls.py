#!/usr/bin/env python3
"""Change the outfield wall of any mapped park in memory, and prove the result. It never saves a park or changes a disc.

  python3 geometry/walls.py parks                           every park, what can change, and why not
  python3 geometry/walls.py show PARK                       the wall's points, with their limits and reasons
  python3 geometry/walls.py check DISC DESIGN.park-walls.json
  python3 geometry/walls.py check DISC --park PARK 3:top=7.5 4:in=2     (or an example's name)

A wall is a row of points. Each point has a height and a distance, and the wall is straight between points. Everything known
about a park is in parks.json, measured from the game's own file. Format and rules: docs/WALLS.md
"""
from collections import Counter
from contextlib import closing
from hashlib import sha256
from pathlib import Path
import json
import math
import re
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import geometry as g   # noqa: E402

DATA = Path(__file__).resolve().with_name("parks.json")
FORMAT = "mssb-park-walls"
MAX_BYTES = 1 << 20
MAX_STADIUM = 1491256              # the largest stock stadium, unpacked. The game has room for at least this much
GROUND = (g.GRASS, g.DIRT, 9, 10)  # grass, dirt, rough ground, water
HARD = (g.WALL, g.UNCLIMBABLE)     # what stops fielders and balls
BEHIND = (g.STRUCTURE, g.FOUL_LINE)
STARTS = ((-34.0, 60.0), (0.0, 76.0), (34.0, 60.0))   # where the outfielders wait
ROOM = 6.0                         # units to leave between a waiting outfielder and the wall
STEEP = 0.42                       # the least squarely a stretch of wall may face home, about 25 degrees
FLAT = 0.15                        # anything this low counts as ground
FEET = 3.28084                     # one unit is one metre: second base is 38.79 units from home, which is 127 ft 3 in


class WallError(g.Unsupported, ValueError):
    """A wall this tool refuses, in words for the user."""


def feet(units):
    return units * FEET


# ---- What is known about each park ---------------------------------------------------------------------
class Point:
    """A place where the wall can bend: a corner, or a spot where the drawn wall already has one."""

    def __init__(self, park, number, data):
        self.number, self.label = number, data["label"]
        self.run, self.t = data["at"]
        a, b = park.line[self.run], park.line[self.run + 1]
        self.x, self.z = (a[k] + (b[k] - a[k]) * self.t for k in range(2))
        self.away = math.hypot(self.x, self.z)
        self.angle = math.degrees(math.atan2(self.x, self.z))
        self.top = park.top(self.run, self.t)
        self.low, self.high = data["top"]        # allowed height of the top
        self.out, self.near = data["in"]         # allowed move toward home. A negative number is away from home
        self.why = data["why"]
        self.pair = data.get("pair")             # a second corner, very close by, that always moves along

    def moved(self, rise, inward):
        """(x, z, height of the top) after a change."""
        return self.x - self.x / self.away * inward, self.z - self.z / self.away * inward, self.top + rise


class Park:
    def __init__(self, data):
        self.data = data
        self.slug, self.name, self.slot, self.sha256 = (data[k] for k in ("slug", "name", "slot", "sha256"))
        self.stadium, self.editable, self.why = data["stadium"], data["editable"], data["why"]
        self.notes, self.examples = data.get("notes", []), data.get("examples", {})
        self.line = [tuple(p) for p in data.get("line", [])]
        self.tops, self.caps = data.get("tops", []), data.get("caps", [])   # per section: [left, right] height, depth
        self.fixed = set(data.get("fixedSections", []))                     # buildings and corners that never move
        self.crest = data.get("crest", [])          # top corners of a leaning wall: [x, z, corner]
        self.straight = data.get("straight", [])    # corners without a point of their own
        self.hidden = data.get("hidden", [])        # drawn ends inside a building: [x, z, section, position past its end]
        self.above, self.dip = data.get("above", 0.3), data.get("dip", 0.2)  # uneven top, solid and drawn
        self.front, self.strip = data.get("front", 0.7), data.get("strip", 12.0)
        self.lid = data.get("lid", 0.0)             # the back of a cap that rises but stays where it is
        self.sunk = data.get("sunk", 0.12)          # how far behind the solid face the drawn one may lie
        self.floor, self.gap = data.get("floor", -0.06), data.get("gap", 0.12)
        self.face = {tuple(f) for f in data.get("face", [])}
        self.keep = {tuple(f) for f in data.get("keep", [])}
        self.away, self.over = data.get("away", []), data.get("over", [])
        self.points = [Point(self, i, p) for i, p in enumerate(data.get("points", []))]
        # Rio's night option loads another file with the same wall. Only its place, contents and picture numbers differ.
        night = data.get("night")
        self.night = Park({**{k: v for k, v in data.items() if k != "night"}, **night, "name": self.name + " at night"}) if night else None

    def near(self, x, z):
        """(section, position 0 to 1, offset behind the face, distance along the wall past its end)."""
        best = None
        for px, pz, corner in self.crest:
            # A leaning wall's top corner lies behind its foot. It must follow that corner exactly.
            if math.hypot(x - px, z - pz) < 0.75:
                run, held = (corner, 0.0) if corner < len(self.line) - 1 and corner not in self.fixed else (corner - 1, 1.0)
                a, b = self.line[run], self.line[run + 1]
                return run, held, ((z - a[1]) * (b[0] - a[0]) - (x - a[0]) * (b[1] - a[1])) / math.dist(a, b), 0.0
        for run, (a, b) in enumerate(zip(self.line, self.line[1:])):
            dx, dz = b[0] - a[0], b[1] - a[1]
            size = math.hypot(dx, dz)
            t = ((x - a[0]) * dx + (z - a[1]) * dz) / size ** 2
            held = min(1.0, max(0.0, t))
            distance = math.hypot(x - a[0] - dx * held, z - a[1] - dz * held)
            # A corner shared with a building belongs to the wall, because the wall is what moves.
            if best is None or distance < best[0] - (0.02 if run in self.fixed else 1e-9) or (
                    best[1] in self.fixed and run not in self.fixed and distance < best[0] + 0.02):
                best = distance, run, held, ((z - a[1]) * dx - (x - a[0]) * dz) / size, abs(t - held) * size
        return best[1:]

    def top(self, run, t):
        a, b = self.tops[run]
        return a + (b - a) * t


def parks():
    """Every park by its short name, in the game's order."""
    with DATA.open(encoding="utf-8") as f:
        data = json.load(f)
    return {p["slug"]: Park(p) for p in data["parks"]}


# ---- The design file ---------------------------------------------------------------------------------------
def no_repeats(pairs):
    out = dict(pairs)
    if len(out) != len(pairs):
        raise WallError("The design has a repeated field.")
    return out


def number(value, what):
    if type(value) not in (int, float) or not math.isfinite(value):
        raise WallError("%s must be a number." % what)
    return round(float(value), 2)


def parse(raw):
    """(park, name, changes) from a design file's bytes. Changes are {point number: (top, inward)}."""
    if len(raw) > MAX_BYTES:
        raise WallError("The design is over 1 MB.")
    try:
        data = json.loads(raw.decode("utf-8"), object_pairs_hook=no_repeats)
    except (UnicodeDecodeError, json.JSONDecodeError, RecursionError):
        raise WallError("The design is not valid UTF-8 JSON.") from None
    if type(data) is not dict or set(data) != {"format", "version", "game", "park", "name", "points"}:
        raise WallError("The design must have exactly these fields: format, version, game, park, name, points.")
    if data["format"] != FORMAT or type(data["version"]) is not int or data["version"] != 1:
        raise WallError("This is not a version 1 wall design.")
    if data["game"] != "GYQE01-r0":
        raise WallError("The design is for a different game.")
    park = parks().get(data["park"]) if type(data["park"]) is str else None
    if not park:
        raise WallError("The design names a park this tool does not know.")
    name = data["name"].strip() if type(data["name"]) is str else ""
    if not name or len(name) > 60 or re.search(r"[\x00-\x1f\x7f]", name):
        raise WallError("The design needs a name of up to 60 characters.")
    if type(data["points"]) is not list:
        raise WallError("The design's points must be a list.")
    changes = {}
    for row in data["points"]:
        if type(row) is not dict or set(row) != {"point", "top", "in"} or type(row["point"]) is not int:
            raise WallError("Each point needs exactly these fields: point, top, in.")
        if row["point"] in changes or not 0 <= row["point"] < len(park.points):
            raise WallError("%s has no point %s, or it is listed twice." % (park.name, row["point"]))
        changes[row["point"]] = number(row["top"], "A height"), number(row["in"], "A distance")
    return park, name, changes


def design(park, name, changes):
    """The bytes of a design file. Points left at their stock place are not written."""
    rows = [{"point": i, "top": round(top, 2), "in": round(inward, 2)} for i, (top, inward) in sorted(changes.items())
            if changed(park.points[i], top, inward)]
    return (json.dumps({"format": FORMAT, "version": 1, "game": "GYQE01-r0", "park": park.slug, "name": name,
                        "points": rows}, indent=1) + "\n").encode("utf-8")


def example(park, name):
    """The changes of a named example wall."""
    try:
        rows = park.examples[name]["points"]
    except KeyError:
        raise WallError("%s has no example called %s." % (park.name, name)) from None
    return {row["point"]: (float(row["top"]), float(row["in"])) for row in rows}


def changed(point, top, inward):
    return abs(top - point.top) > 0.004 or abs(inward) > 0.004


# ---- What the user may ask for -------------------------------------------------------------------------------
def problems(park, changes):
    """Every reason to refuse these changes, in words for the user. An empty list means they may be built."""
    if not park.editable:
        return ["%s cannot be edited. %s" % (park.name, park.why)]
    out = []
    for i, (top, inward) in sorted(changes.items()):
        p = park.points[i]
        if not changed(p, top, inward):
            continue
        who = "Point %d (%s)" % (i, p.label)
        if top < p.low - 1e-6 or top > p.high + 1e-6:
            out.append("%s: its height must stay %s. %s" % (who, spread(p.low, p.high), p.why["top"]))
        if inward > p.near + 1e-6 or inward < p.out - 1e-6:
            if inward < 0 and p.out == 0:
                out.append("%s cannot move away from home. %s" % (who, p.why.get("out", park.data["outward"])))
            else:
                out.append("%s: %s %s" % (who, sideways(p), p.why["in"]))
    if out:
        return out
    shape = Shape(park, changes)
    for o in park.over:
        for i in range(21):
            rise, dx, dz = shape.at(o["section"], o["from"] + (o["to"] - o["from"]) * i / 20)
            if rise > 0.05 and math.hypot(dx, dz) < o["in"] - 0.01:
                out.append("%s comes down on top of the wall here and would be stuck in a taller one. Raise this part only if it "
                           "also moves at least %.1f toward home, together with the points on both sides. (%s)" % (
                               o["name"], o["in"], o["where"]))
                break
    rows, stock = shape.corners(), Shape(park, {}).corners()
    for i, slope in enumerate(slopes(rows)):
        if slope < min(STEEP, slopes(stock)[i]) - 0.01:
            a, b = ((label(park, r) or "the next corner") for r in rows[i:i + 2])
            out.append("Between %s and %s the wall would run almost straight away from home plate. Make those two distances more "
                       "alike." % (a, b))
    for x, z, reach, what in [(x, z, ROOM, "a waiting outfielder") for x, z in STARTS] + [
            (k["x"], k["z"], k["reach"], k["name"]) for k in park.away]:
        before, after = (to_line(x, z, r) for r in (stock, rows))
        if after < min(before, reach) - 1e-6:
            out.append("The wall would come within %.1f units of %s at (%.0f, %.0f). Leave at least %.1f." % (
                after, what, x, z, min(before, reach)))
    return out


def slopes(rows):
    """For each stretch of wall, how squarely it faces home: 1 is square on, 0 is straight away."""
    out = []
    for (ax, az, *_), (bx, bz, *_) in zip(rows, rows[1:]):
        size, x, z = math.hypot(bx - ax, bz - az), (ax + bx) / 2, (az + bz) / 2
        out.append(abs((bx - ax) * z - (bz - az) * x) / size / math.hypot(x, z) if size > 0.05 else 1.0)
    return out


def label(park, row):
    for p in park.points:
        if (p.run, p.t) == (row[3], row[4]) or p.t in (0, 1) and row[4] in (0, 1) and p.run + p.t == row[3] + row[4]:
            return p.label


def spread(low, high):
    return "at %g" % low if high - low < 1e-6 else "between %g and %g" % (low, high)


def sideways(p):
    """How far a point may move, in words."""
    if p.near == p.out == 0:
        return "It cannot move toward home or away from it."
    words = "Up to %g toward home" % p.near
    return words + (", or up to %g away from it (type a negative number)." % -p.out if p.out else ".")


def to_line(x, z, rows):
    best = math.inf
    for (ax, az, *_), (bx, bz, *_) in zip(rows, rows[1:]):
        dx, dz = bx - ax, bz - az
        if not dx and not dz:
            continue
        t = min(1.0, max(0.0, ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz)))
        best = min(best, math.hypot(x - ax - dx * t, z - az - dz * t))
    return best


# ---- Moving the wall -------------------------------------------------------------------------------------------
class Shape:
    """How far each place along the wall rises and moves. One rule serves the drawing and the solid park, so
    corners that touched before an edit still touch after it."""

    def __init__(self, park, changes):
        self.park, self.runs = park, []
        ends = {}
        marks = [[] for _ in park.line[1:]]
        for p in park.points:
            top, inward = changes.get(p.number, (p.top, 0.0))
            value = (top - p.top, -p.x / p.away * inward, -p.z / p.away * inward)
            if p.t in (0, 1):
                ends[p.run + int(p.t)] = value
                if p.pair is not None:
                    x, z = park.line[p.pair]
                    ends[p.pair] = top - p.top, -x / math.hypot(x, z) * inward, -z / math.hypot(x, z) * inward
            else:
                marks[p.run].append((p.t, value))
        zero = (0.0, 0.0, 0.0)
        for corner in park.straight:        # corners that only follow, because the drawn wall has none there
            left, right = corner, corner
            while left in park.straight:
                left -= 1
            while right in park.straight:
                right += 1
            length = lambda i, j: sum(math.dist(*park.line[k:k + 2]) for k in range(i, j))   # noqa: E731
            u = length(left, corner) / length(left, right)
            a, b = ends.get(left, zero), ends.get(right, zero)
            ends[corner] = tuple(a[k] + (b[k] - a[k]) * u for k in range(3))
        for run, middle in enumerate(marks):
            if run in park.fixed:
                self.runs.append([(0.0, zero), (1.0, zero)])
                continue
            self.runs.append([(0.0, ends.get(run, zero)), *sorted(middle), (1.0, ends.get(run + 1, zero))])
        self.still = [not any(any(v) for _, v in points) for points in self.runs]

    def at(self, run, t):
        points = self.runs[run]
        for (t0, a), (t1, b) in zip(points, points[1:]):
            if t <= t1:
                u = (t - t0) / (t1 - t0)
                return tuple(a[k] + (b[k] - a[k]) * u for k in range(3))
        return points[-1][1]

    def corners(self):
        """(x, z, top, section, position) of every point on the face, left to right, after the change."""
        out = []
        for run, points in enumerate(self.runs):
            a, b = self.park.line[run], self.park.line[run + 1]
            for t, (rise, dx, dz) in points:
                out.append((a[0] + (b[0] - a[0]) * t + dx, a[1] + (b[1] - a[1]) * t + dz,
                            self.park.top(run, t) + rise, run, t))
        return out

    def bends(self):
        """Places inside a section where the change is not straight."""
        out = []
        for run, points in enumerate(self.runs):
            for (t0, a), (t, m), (t1, b) in zip(points, points[1:], points[2:]):
                u = (t - t0) / (t1 - t0)
                if any(abs(a[k] + (b[k] - a[k]) * u - m[k]) > 1e-6 for k in range(3)):
                    out.append((run, t))
        return out

    def drawn(self, p, ground):
        """The same for a corner of the drawing. Some drawn walls run on into a building, and that hidden end must swing with
        the wall, or the visible part would leave the solid wall."""
        for x, z, run, t in self.park.hidden:
            if math.hypot(p[0] - x, p[2] - z) < 0.05 and not self.still[run]:
                a, b = self.runs[run][0][1], self.runs[run][-1][1]
                return [p[0] + a[1] + (b[1] - a[1]) * t, p[1], p[2] + a[2] + (b[2] - a[2]) * t]
        return self.moved(p, ground)

    def moved(self, p, ground=False):
        """New place of a point [x, y, z], or None if it stays. `ground` also squeezes the ground in front evenly,
        so the wall never passes over it."""
        x, h, z = p[0], -p[1], p[2]
        run, t, back, past = self.park.near(x, z)
        if self.still[run] or past > self.park.front:
            return None
        rise, dx, dz = self.at(run, t)
        top, cap, front, strip = self.park.top(run, t), self.park.caps[run], self.park.front, self.park.strip
        if ground and -strip < back <= 0.02 and h < FLAT:
            rise, part = 0.0, min(1.0, (back + strip) / strip)
        elif -front <= back <= max(cap, self.park.lid) + 0.12 and h > self.park.floor:
            part = 1.0 if back <= cap + 0.12 else 0.0
            if h > top + self.park.above:
                rise = 0.0          # a taller neighbour that shares this corner
            elif h < top - self.park.dip:
                # The face stretches. Whatever lies behind and below the top stays at its height.
                rise = rise * h / top if back < self.park.sunk and h > FLAT else 0.0
        else:
            return None
        if abs(rise) + abs(dx) + abs(dz) < 1e-9:
            return None
        return [x + dx * part, p[1] - rise, z + dz * part]

    def follows(self, v, run):
        """Whether an edge that ends here may lie along this section and bend with it."""
        a, b = self.park.line[run], self.park.line[run + 1]
        dx, dz = b[0] - a[0], b[1] - a[1]
        size = math.hypot(dx, dz)
        along = ((v[0] - a[0]) * dx + (v[2] - a[1]) * dz) / size
        back = ((v[2] - a[1]) * dx - (v[0] - a[0]) * dz) / size
        edge = self.park.front
        if v[3] & 0x7F == g.FOUL_LINE or not -edge < along < size + edge:
            return False
        if -edge <= back <= max(self.park.caps[run], self.park.lid) + 0.12:
            return True
        return -self.park.strip <= back <= 0.02 and -v[1] < FLAT

    def reach(self, x, z):
        """Whether the edit may touch this place, seen from above."""
        run, _, back, past = self.park.near(x, z)
        return not self.still[run] and -self.park.strip - 0.5 < back < self.park.caps[run] + 9 and past < 9


def cut(shape, corners, run, t):
    """Split one triangle where it crosses a bend. Each corner is [x, y, z, type, spare, new place]. Order is kept."""
    a, b = shape.park.line[run], shape.park.line[run + 1]
    dx, dz = b[0] - a[0], b[1] - a[1]
    size = math.hypot(dx, dz)
    side = [((v[0] - a[0]) * dx + (v[2] - a[1]) * dz) / size - t * size for v in corners]
    follow = [shape.follows(v, run) for v in corners]
    if not any(follow[i] and follow[i - 1] and min(side[i], side[i - 1]) < -0.01 and max(side[i], side[i - 1]) > 0.01
               for i in range(3)):
        return [corners]        # no edge lies along the wall here, so the whole triangle simply stretches
    before, after = [], []
    for i in range(3):
        j = (i + 1) % 3
        p, q, dp, dq = corners[i], corners[j], side[i], side[j]
        if dp <= 0.01:
            before.append(p)
        if dp >= -0.01:
            after.append(p)
        if min(dp, dq) < -0.01 and max(dp, dq) > 0.01:
            if g.key(q) < g.key(p):         # always from the same end, so neighbours get the identical point
                p, q, dp, dq = q, p, dq, dp
            u = dp / (dp - dq)
            middle = [g.f32(p[k] + (q[k] - p[k]) * u) for k in range(3)] + corners[2][3:5]
            # An edge along the wall bends with it. Any other edge must stay straight, or its neighbour would leave a hole.
            place = shape.moved(middle, True) if follow[i] and follow[j] else [
                p[5][k] + (q[5][k] - p[5][k]) * u for k in range(3)]
            middle.append(place or middle[:3])
            before.append(middle)
            after.append(middle)
    return [[p[0], p[i], p[i + 1]] for p in (before, after) for i in range(1, len(p) - 1)]


def flat(corners):
    n = normal(*corners)
    return abs(n[1]) > 0.98 * math.sqrt(g.dot(n, n))


def kept(model, number_, park):
    """Drawn corners that never move: those of the pieces to keep, unless the wall's own face stands on them."""
    if (number_, None) in park.keep:
        return set(range(model.count))
    face = {i for texture, f in model.triangles if (number_, texture) in park.face for i in f}
    return {i for texture, f in model.triangles if (number_, texture) in park.keep for i in f} - face


def edit(stadium, park, changes):
    """Apply a wall to the drawing, the solid park and its boxes. Returns what changed."""
    shape = Shape(park, changes)
    walls = {g.key(v)[::2] for _, c, t in stadium.collision.triangles() for v in c if t & 0x7F in HARD + BEHIND}
    for x, z in park.line:
        if not any(math.hypot(x - a, z - b) < 0.05 for a, b in walls):
            raise WallError("This file does not have %s's outfield wall." % park.name)

    touched, splits, solid = set(), 0, stadium.collision
    for number_, group in enumerate(solid.groups):
        for p in group:
            for v in p.vertices:
                new = None if v[3] & 0x7F == g.FOUL_LINE else shape.moved(v, True)
                v.append(new or v[:3])
                if new:
                    touched.add(number_)
            pieces, split = [corners for corners, _ in p.triangles()], False
            for run, t in shape.bends():
                result = []
                for corners in pieces:
                    new = cut(shape, corners, run, t)
                    split |= len(new) > 1
                    splits += len(new) - 1
                    result += new
                pieces = result
            if split:
                p.strip, p.vertices = 0, [list(v) for corners in pieces for v in corners]
                touched.add(number_)
            for v in p.vertices:
                v[:] = [g.f32(n) for n in v[5]] + v[3:5]
    for i, r in enumerate(solid.refs):
        if r in touched:
            solid.boxes[i] = solid.fit(r)

    drawn = 0
    for number_, m in enumerate(stadium.models):
        stay = kept(m, number_, park)
        uneven = {tuple(m.raw[i]) for _, f in m.triangles if not flat([m.point(i) for i in f]) for i in f}
        for i in range(m.count):
            new = None if i in stay else shape.drawn(m.point(i), tuple(m.raw[i]) not in uneven)
            if new:
                m.raw[i] = [round((new[k] - m.move[k]) * m.unit) for k in range(3)]
                drawn += 1
    return {"collision groups": len(touched), "collision triangles added": splits, "drawn corners moved": drawn}


# ---- Checking the finished bytes ---------------------------------------------------------------------------------
def normal(p, q, r):
    return g.cross([q[k] - p[k] for k in range(3)], [r[k] - p[k] for k in range(3)])


class Slices:
    """Every triangle of a park, cut down to the few that cross a vertical plane through home. The game's own ray test
    then runs on those, which gives the same answers much faster."""

    def __init__(self, triangles):
        self.triangles = [(tuple(tuple(v[:3]) for v in c), t) for c, t in triangles]

    def plane(self, sin, cos):
        keep = []
        for c, t in self.triangles:
            side = [v[0] * cos - v[2] * sin for v in c]
            if min(side) <= 1e-5 and max(side) >= -1e-5 and max(v[0] * sin + v[2] * cos for v in c) > -1:
                keep.append((c, t))
        return fast(keep)

    def spot(self, x, z):
        return fast([(c, t) for c, t in self.triangles if min(v[0] for v in c) <= x + 1e-5 and
                     max(v[0] for v in c) >= x - 1e-5 and min(v[2] for v in c) <= z + 1e-5 and
                     max(v[2] for v in c) >= z - 1e-5])


def fast(triangles):
    rays = g.Rays.__new__(g.Rays)
    rays.boxes, rays.groups = None, [triangles]
    return rays


def solid(stadium):
    return Slices((c, t) for _, c, t in stadium.collision.triangles())


def drawn_face(stadium, park):
    """The drawn face, solid from both sides."""
    out = []
    for number_, m in enumerate(stadium.models):
        for texture, f in m.triangles:
            if (number_, texture) in park.face:
                c = tuple(tuple(m.point(i)) for i in f)
                out += [(c, 1), (c[::-1], 1)]
    return Slices(out)


def drawn_all(stadium):
    """Everything drawn, visible from both sides."""
    out = []
    for m in stadium.models:
        for _, f in m.triangles:
            c = tuple(tuple(m.point(i)) for i in f)
            out += [(c, 1), (c[::-1], 1)]
    return Slices(out)


def expected(rows, angle):
    """(distance, top, section, position) where the asked-for wall crosses an angle from home, or None."""
    sin, cos = math.sin(angle), math.cos(angle)
    best = None
    for (ax, az, a_top, run, t), (bx, bz, b_top, run2, t2) in zip(rows, rows[1:]):
        sa, sb = ax * cos - az * sin, bx * cos - bz * sin
        if sa == sb or sa * sb > 0:
            continue
        u = sa / (sa - sb)
        r = (ax + (bx - ax) * u) * sin + (az + (bz - az) * u) * cos
        end = 1.0 if run2 != run else t2
        if r > 0 and (best is None or r < best[0]):
            best = r, a_top + (b_top - a_top) * u, run, t + (end - t) * u
    return best


def verify(before, after, park, changes, step=0.75):
    """Read the new file again and test it. Returns [(check, passed, detail)] and [(angle, old distance, new distance, top)]."""
    old, new, shape, out = g.Stadium(before), g.Stadium(after), Shape(park, changes), []
    note = lambda name, ok, detail="": out.append((name, bool(ok), str(detail)))   # noqa: E731
    note("writes back to the same bytes", new.bytes() == after)
    grow = len(after) - len(before)
    note("only the solid park changes size", grow == new.header[3] - old.header[3] and grow % 32 == 0, "%+d bytes" % grow)
    note("the file fits the game's memory", len(after) <= max(MAX_STADIUM, len(before)), "%d bytes" % len(after))
    note("root offsets stay aligned and in order", all(
        n == (o + grow if o > old.header[2] else o) for o, n in zip(old.header, new.header)))
    blank = bytearray(before), bytearray(after)
    for data, file in zip(blank, (old, new)):
        for m in file.models:
            data[m.array:m.array + 6 * m.count] = bytes(6 * m.count)
        del data[file.header[2]:file.header[3]]
        del data[:0x40]
    note("pictures, colours, lists and layout are identical", blank[0] == blank[1])

    # Boxes: a changed group's box fits exactly, every other box is untouched.
    body = lambda c, r: [(p.lead, p.strip, p.vertices) for p in c.groups[r]]   # noqa: E731
    bad = 0
    for i, r in enumerate(new.collision.refs):
        same = body(old.collision, r) == body(new.collision, r)
        bad += new.collision.boxes[i] != (old.collision.boxes[i] if same else new.collision.fit(r))
    note("every box fits its triangles", bad == 0 and new.collision.refs == old.collision.refs,
         "%d boxes" % len(new.collision.boxes))
    note("drawn corners stay inside the drawing bounds", all(
        m.bounds[2 * k] - 0.02 <= v[k] / m.unit <= m.bounds[2 * k + 1] + 0.02
        for m in new.models for v in m.raw for k in range(3)))

    # Nothing folds over, and pieces that touched still touch.
    flipped, torn = Counter(), Counter()
    for number_, (a, b) in enumerate(zip(old.models, new.models)):
        for texture, f in a.triangles:
            n0, n1 = normal(*map(a.point, f)), normal(*map(b.point, f))
            if n0 != n1 and g.dot(n0, n0) > 1e-7 and g.dot(n0, n1) <= 0:
                flipped["drawn texture %d" % texture] += 1
        stay = kept(a, number_, park)
        places = {}
        for i in range(a.count):
            if i not in stay:
                places.setdefault(tuple(a.raw[i]), set()).add(tuple(b.raw[i]))
        torn["drawn group %d" % number_] += sum(len(v) > 1 for v in places.values())
    tests = [lambda c, t: t & 0x7F in GROUND and normal(*c)[1] > 1e-5,
             lambda c, t: g.dot(normal(*c), normal(*c)) < 1e-10]
    (down0, thin0), (down1, thin1) = ([sum(test(c, t) for _, c, t in p.collision.triangles()) for test in tests]
                                      for p in (old, new))
    if down1 > down0:
        flipped["ground"] += down1 - down0
    note("no surface is turned inside out", not flipped, dict(flipped) or "")
    note("no new empty triangles", thin1 <= thin0, "%d, stock %d" % (thin1, thin0))
    note("the drawing has no new gaps", not +torn, dict(+torn) or "")
    kinds = [Counter(t for _, _, t in p.collision.triangles()) for p in (old, new)]
    note("no surface type is added or lost", set(kinds[0]) == set(kinds[1]))

    note(*walk(old, new, park, shape, step, rows := []))
    tops = [r[3] for r in rows]
    note("the wall stands where the design asks", rows, rows and "%d angles, tops %.1f to %.1f, distance %.1f to %.1f" % (
        len(rows), min(tops), max(tops), min(r[2] for r in rows), max(r[2] for r in rows)))
    note(*field(old, new, park, shape))
    return out, rows


def walk(old, new, park, shape, step, rows):
    """Look at the wall from home at many angles, the way fielders and balls meet it. Where the stock wall is uneven or has a
    post, the new wall must match the same spot of the stock wall."""
    wrong, gaps = Counter(), [0.0]
    solids, faces = [solid(old), solid(new)], [drawn_face(old, park), drawn_face(new, park)]
    # A wall that moves away from home uncovers new field. Something flat must be drawn there, and nothing may stand on it.
    everything = drawn_all(new) if any(m[1] * p[0] + m[2] * p[1] > 1e-6 for r, p in zip(shape.runs, park.line)
                                       for _, m in r) else None
    new_rows = shape.corners()
    first, last = (math.degrees(math.atan2(r[0], r[1])) for r in (new_rows[0], new_rows[-1]))

    def look(number_, angle, wall, top, lean):
        """What a fielder, a ball and the eye meet at one angle."""
        sin, cos = math.sin(angle), math.cos(angle)
        hard, face = solids[number_].plane(sin, cos), faces[number_].plane(sin, cos)
        point = lambda r, h: (sin * r, -h, cos * r)   # noqa: E731
        over, seen = park.above + 0.1 + lean, {}
        kind, at = hard.hit(point(20, 0.5), point(200, 0.5))
        seen["probe"] = kind, math.hypot(at[0], at[2]) - wall if at else math.inf
        gap, stops = [], []
        for h in (0.5, top * 0.5, top - park.dip):
            hit, drawn = (s.hit(point(wall - 3, h), point(wall + 3, h)) for s in (hard, face))
            stops.append(hit[0] & 0x7F in HARD)
            gap.append(math.dist(hit[1], drawn[1]) if hit[1] and drawn[1] else None)
        seen["stops"], seen["gap"] = all(stops), gap
        seen["over"] = bool(hard.hit(point(wall - 3, top + over), point(wall + 0.5, top + over))[0])
        seen["tall"] = bool(face.hit(point(wall - 3, top + over), point(wall + 0.5, top + over))[1])

        def under(r):
            kind = hard.hit(point(r, 40), (sin * r, 15.0, cos * r))[0]
            if not kind:        # the ray ran exactly along an edge: look a hair beside it
                x, z = sin * r + 0.013, cos * r + 0.017
                kind = solids[number_].spot(x, z).hit((x, -40.0, z), (x, 15.0, z))[0]
            return kind & 0x7F
        seen["under"] = under
        return seen

    for i in range(int((last - first - 0.8) / step) + 1):
        angle = math.radians(first + 0.4 + step * i)
        now = expected(new_rows, angle)
        if not now or shape.still[now[2]]:
            continue
        wall, top, run, t = now
        a, b = park.line[run], park.line[run + 1]
        x, z = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
        was, was_top = math.hypot(x, z), park.top(run, t)
        # A ray from home crosses a slanted wall at an angle, so a sloping top needs a little more room.
        near = [expected(new_rows, angle + d) for d in (-0.004, 0.004)]
        lean = max([abs(n[1] - top) for n in near if n and n[2] == run], default=0.0) / 0.004 / wall * 1.5
        one, two = look(0, math.atan2(x, z), was, was_top, lean), look(1, angle, wall, top, lean)
        rows.append((math.degrees(angle), was, wall, top))
        if two["probe"][0] != one["probe"][0] or abs(two["probe"][1] - one["probe"][1]) > 0.12:
            wrong["a fielder does not find the wall where it should be"] += 1
        wrong["a ball passes through the wall"] += not two["stops"] and one["stops"]
        for g0, g1 in zip(one["gap"], two["gap"]):
            if g1 is None:
                wrong["the drawn wall is missing"] += g0 is not None
            elif g0 is not None:
                gaps.append(max(0.0, g1 - g0))
        wrong["a ball just over the top is stopped"] += two["over"] and not one["over"]
        wrong["the drawn wall is taller than the solid one"] += two["tall"] and not one["tall"]
        if everything and wall > was + 0.05:
            scene = everything.plane(math.sin(angle), math.cos(angle))
            for back in (0.3, 0.8, 1.6, 2.4):
                x, z = math.sin(angle) * (wall - back), math.cos(angle) * (wall - back)
                floor = scene.hit((x, -6.0, z), (x, 1.0, z))[1]
                wrong["no drawn field in front of the wall"] += not floor or -floor[1] < -0.3
                wrong["something drawn stands in front of the wall"] += bool(floor) and -floor[1] > 0.5
        # Behind the wall a fair ball must meet structure at once, or a home run would stay in play.
        r = 0.1
        while r < max(was - wall, 0.0) + max(park.caps[run], park.lid) + 1.0:
            kind = two["under"](wall + r)
            if kind not in BEHIND + HARD and one["under"](was + min(r, park.caps[run])) in BEHIND:
                wrong["surface type %d behind the wall" % kind] += 1
            r += 0.4
        for back in (0.3, 1.0, 2.0):
            kind = two["under"](wall - back)
            if kind not in GROUND and one["under"](was - back) in GROUND:
                wrong["surface type %d in front of the wall" % kind] += 1
    worst, wrong = max(gaps), +wrong
    if worst > park.gap:
        wrong["the drawn and solid wall come apart by %.2f units" % worst] += 1
    return "fielders and balls meet the drawn wall at every angle", rows and not wrong, (
        dict(wrong) or "%d angles, drawn and solid at most %.3f units further apart than in the original" % (len(rows), worst))


def field(old, new, park, shape):
    """Ground, heights and surface types away from the wall must be exactly as they were."""
    a, b, moved, same, shifted = solid(old), solid(new), [], 0, 0.0
    edge = max(abs(p[0]) for p in park.line) + 12, max(p[1] for p in park.line) + 12
    x = -edge[0]
    while x < edge[0]:
        z = -45.0
        while z < edge[1]:
            px, pz = x + 0.37, z + 0.29
            if not shape.reach(px, pz):
                ends = (px, -60.0, pz), (px, 25.0, pz)
                r0, r1 = a.spot(px, pz).hit(*ends), b.spot(px, pz).hit(*ends)
                shift = math.dist(r0[1], r1[1]) if r0[1] and r1[1] else 0.0
                if r0[0] == r1[0] and r0[0] & 0x7F == g.STRUCTURE:
                    shifted, shift = max(shifted, shift), 0.0   # behind the fence, a slope may share an edge with the wall
                if r0[0] != r1[0] or shift > 1e-3:
                    moved.append("(%.1f, %.1f) type %d to %d" % (px, pz, r0[0], r1[0]))
                else:
                    same += 1
            z += 5.0
        x += 5.0
    return ("ground and surface types away from the wall are unchanged", not moved,
            ", ".join(moved[:4]) or "%d places, structure behind the wall shifts by up to %.2f in height" % (same, shifted))


# ---- Building -------------------------------------------------------------------------------------------------------
def build(stock, park, changes):
    """(stadium bytes, report). Raises WallError with the reason unless every check passes."""
    if sha256(stock).hexdigest() != park.sha256:
        raise WallError("This disc does not have the stock %s (USA revision 0)." % park.name)
    found = problems(park, changes)
    if found:
        raise WallError("\n".join(found))
    changes = {i: v for i, v in changes.items() if changed(park.points[i], *v)}
    if not changes:
        raise WallError("The wall is stock, so there is nothing to build.")
    stadium = g.Stadium(stock)
    if stadium.bytes() != stock:
        raise WallError("%s does not survive a plain rewrite." % park.name)
    try:
        counts = edit(stadium, park, changes)
        new = stadium.bytes()
    except g.Unsupported as e:
        raise WallError("This wall cannot be built: %s." % str(e).rstrip(".")) from None
    checks, rows = verify(stock, new, park, changes)
    failed = ["%s%s" % (title, " (%s)" % detail if detail else "") for title, ok, detail in checks if not ok]
    if failed:
        raise WallError("The change is too sharp for this part of the wall. Make it smaller, or give the points beside it a "
                        "similar height and distance. Failed: %s." % "; ".join(failed))
    return new, {
        "park": park.slug, "use": "offline-private-experiment-only",
        "points": [{"point": i, "label": park.points[i].label, "top": top, "in": inward}
                   for i, (top, inward) in sorted(changes.items())],
        "validation": {"passed": True, "checks": [title for title, _, _ in checks]},
        "stockSha256": park.sha256, "stadiumSha256": sha256(new).hexdigest(),
        "counts": {"stadiumBytes": len(new), "bytesAdded": len(new) - len(stock),
                   "collisionGroupsChanged": counts["collision groups"],
                   "collisionTrianglesAdded": counts["collision triangles added"],
                   "drawnCornersMoved": counts["drawn corners moved"]},
        "wall": [{"angle": round(a, 2), "distanceBefore": round(r0, 2), "distance": round(r1, 2), "top": round(t, 2)}
                 for a, r0, r1, t in rows[::8]],
    }


def build_files(read, park, changes):
    """The wall in every file of the park: ([(park, bytes)], report). `read` gives a stock file by its slot. One failure
    refuses them all, so day and night never differ."""
    data, report = build(read(park.slot), park, changes)
    out = [(park, data)]
    if park.night:
        try:
            data, night = build(read(park.night.slot), park.night, changes)
        except WallError as e:
            raise WallError("At night: %s" % e) from None
        out.append((park.night, data))
        report["night"] = {k: night[k] for k in ("validation", "stockSha256", "stadiumSha256", "counts", "wall")}
    return out, report


# ---- Command line -----------------------------------------------------------------------------------------------------
def asked(park, words):
    """Changes from words like 3:top=7.5 or 4:in=2, or the name of an example."""
    if words and not re.match(r"\d+:", words[0]):
        return example(park, " ".join(words))
    changes = {}
    for word in words:
        found = re.fullmatch(r"(\d+):(top|in)=(-?\d+(?:\.\d+)?)", word)
        if not found or int(found[1]) >= len(park.points):
            raise WallError("Write changes as POINT:top=HEIGHT or POINT:in=UNITS. %s has points 0 to %d." % (
                park.name, len(park.points) - 1))
        i = int(found[1])
        top, inward = changes.get(i, (park.points[i].top, 0.0))
        changes[i] = (float(found[3]), inward) if found[2] == "top" else (top, float(found[3]))
    return changes


def describe(park):
    lines = ["%s: %s" % (park.name, park.why)]
    for p in park.points:
        lines.append("  %2d  %-26s %6.1f units (%3.0f ft) from home at %+5.1f degrees, top %4.1f" % (
            p.number, p.label, p.away, feet(p.away), p.angle, p.top))
        lines.append("      height %s. %s" % (spread(p.low, p.high), p.why["top"]))
        lines.append("      %s %s" % (sideways(p), p.why["in"]))
    return "\n".join(lines + ["  Note: " + n for n in park.notes] + ["  Example: " + n for n in park.examples])


def main(args):
    known = parks()
    try:
        if args == ["parks"]:
            for park in known.values():
                print("%-15s %-14s %s" % (park.slug, "can be edited" if park.editable else "cannot", park.why))
            return 0
        if len(args) == 2 and args[0] == "show" and args[1] in known:
            print(describe(known[args[1]]))
            return 0
        if len(args) >= 3 and args[0] == "check":
            if args[2] == "--park":
                if len(args) < 5 or args[3] not in known:
                    raise SystemExit(__doc__)
                park, name = known[args[3]], " ".join(args[4:])
                changes = asked(park, args[4:])
            else:
                with open(args[2], "rb") as f:
                    park, name, changes = parse(f.read(MAX_BYTES + 1))
            with closing(g.load(args[1])) as read:
                _, report = build_files(lambda slot: read(slot)[0], park, changes)
            print(json.dumps({"name": name, **report}, indent=1))
            return 0
    except (WallError, OSError) as e:
        print(e, file=sys.stderr)
        return 1
    raise SystemExit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
