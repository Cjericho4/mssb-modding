#!/usr/bin/env python3
"""Build a Chicago backdrop for Mario Stadium from an unpacked stadium file. It never touches a disc.

  python3 tools/stadium/geometry/chicago.py build STOCK.bin OUT.bin [--pack FOLDER]   new stadium file, checked
  python3 tools/stadium/geometry/chicago.py views PARK.bin                            what each test camera sees
  python3 tools/stadium/geometry/chicago.py props DISC OUT.bin                        prop file without sea, boat and palms

Both files are needed: the sea, boat and palms are drawn after the stadium file. `props` also accepts --water, which used to
add the sea and boat and is now always on. --pack also writes larger versions of the two new pictures, named for Rio.
Outputs are never overwritten.
How it works, limits and what was checked: tools/stadium/docs/CHICAGO.md
"""
from collections import Counter
from hashlib import sha256
from pathlib import Path
import math
import random
import struct
import sys
import zlib

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import geometry as g   # noqa: E402
from geometry import Unsupported, cross, dot, unpack   # noqa: E402

STOCK = "c140947a409c45324fb0c8297822092b68c8f1a07566b18425010cbb905b7d19"
LIMIT = 1491256             # largest unpacked size the private loader accepts
SKYLINE, BRICK = 130, 131   # the stock hills. They are hidden, and their pixel space holds the new art
SIZES = {SKYLINE: (256, 64), BRICK: (256, 128)}
# Drawn pieces to hide, by field model: sea floor and beach, then the cottage, then palm shadows on the sand (77), more
# cottage (126, 128), hills (130, 131), the cliff in right field and its grass (132, 133) and foam at the shore (139).
TROPICAL = {0: {115, 116, 117, 118, 127}, 1: {121, 122, 123, 124, 125}, 2: {77, 126, 128, 130, 131, 132, 133, 139}}
PROTECTED = {27, 28, 29, 32, 34, 73, 75, 109, 110, 135, 136, 137, 138}
PROPS = (0x40B, 0x40022EF0, 0x07684800, 0x16B18)
SEA, BOAT, PALM = 2, 4, 7      # geometry entries of the prop file, from marioStadiumInputArray in sta_c0.c
CAMERAS = {"hero": ((0, -33, -10), (0, -1, 78), .64), "center": ((-4, -11, 37), (-4, -6, 99), .63),
           "left": ((8, -11, 27), (-46, -4, 74), .60), "right": ((-6, -11, 27), (46, -4, 74), .60),
           "board": ((-9, -9, 61), (-9, -9, 103), .62), "high": ((0, -51, -15), (0, -3, 66), .69)}


def pad(data, size=32):
    return bytes(data) + bytes(-len(data) % size)


def minus(a, b):
    return [a[k] - b[k] for k in range(3)]


# ---- Reading and changing the file ------------------------------------------------------------------
def sections(data):
    head = unpack("16I", data, 0)
    return {i: bytes(data[o:next((e for e in head[i + 1:] if e), len(data))]) for i, o in enumerate(head) if o}


def join(parts):
    """Offsets inside a section are relative to it, so only the root words follow a change of size."""
    head, body = [0] * 16, b""
    for i in sorted(parts):
        body = pad(body)        # before each section, never after the last one, which has no padding in the stock file
        head[i] = 0x40 + len(body)
        body += parts[i]
    return struct.pack(">16I", *head) + body


def layouts(geo, start=0):
    count, table = unpack("II", geo, start + 12)
    return [start + unpack("I", geo, start + table + 8 * i)[0] for i in range(count)]


def states(data, layout):
    display = layout + unpack("I", data, layout + 16)[0]
    first, count = unpack("IH", data, display + 4)
    return [unpack("BBHIII", data, layout + first + 16 * s) for s in range(count)]


def walk(data, layout):
    """(texture, command, start, end) for every command in a model's drawing lists."""
    texture, widths = None, [0] * 16
    for kind, _, _, setting, first, size in states(data, layout):
        if kind == 1 and not setting >> 13 & 7:
            texture = setting & 0x1FFF
        elif kind == 2:
            codes = [setting >> 2 * k & 3 for k in range(16)]
            if 1 in codes[1:]:
                raise Unsupported("a drawing list holds its corners directly")
            widths = [(0, 1, 1, 2)[c] for c in codes]
        if not (first and size):
            continue
        at, end = layout + first, layout + first + size
        while at < end:
            op = data[at]
            if op in (0, 0x61, 0x08):
                step = {0: 1, 0x61: 5, 0x08: 6}[op]
            elif op in (0x80, 0x90, 0x98, 0xA0):
                step = 3 + unpack("H", data, at + 1)[0] * sum(widths)
            else:
                raise Unsupported("unknown drawing command")
            if at + step > end:
                raise Unsupported("a drawing list runs past its end")
            yield texture if widths[5] else None, op, at, at + step
            at += step


def blank(data, layout, hidden=None):
    """Replace primitives with GPU no-ops, all of them or those using a hidden texture. Register writes stay,
    because blending set in one list carries on into the next."""
    count = 0
    for texture, op, start, end in walk(data, layout):
        if op >= 0x80 and (hidden is None or texture in hidden):
            data[start:end] = bytes(end - start)
            count += 1
    return count


def add_bone(actor, model):
    """Place one more model at the origin. The bone table grows, so everything behind it moves."""
    count, = unpack("H", actor, 6)
    end, size = 0x20 + 0x1C * count, 0x1C
    out = bytearray(actor[:end] + bytes(size) + actor[end:])
    out += bytes(-len(out) % 4)
    fields = [8, 12, 16, 28] + [0x20 + size * i + 4 * k for i in range(count) for k in range(5)]
    for at in fields:
        value, = unpack("I", out, at)
        if value >= end:
            struct.pack_into(">I", out, at, value + size)
    first = next(0x20 + size * i for i in range(count) if unpack("H", out, 0x20 + size * i + 0x14)[0] != 0xFFFF)
    names = [unpack("H", out, 0x20 + size * i + 0x16)[0] for i in range(count)]
    struct.pack_into(">H", out, 6, count + 1)
    # No draw flags: normal depth test, normal blending, no player shadows.
    struct.pack_into(">5I2H2BH", out, end, len(out), 0, 0, 0, 0, model, max(names) + 1, *out[first + 0x18:first + 0x1A], 0)
    out += struct.pack(">I3f4f3f", 8 << 24, 1, 1, 1, 0, 0, 0, 1, 0, 0, 0).ljust(0x44, b"\0")
    return pad(out)


def add_model(geo, layout):
    """Append a layout and a longer descriptor table. Existing models keep their place."""
    count, table = unpack("II", geo, 12)
    out = pad(geo)
    old = geo[table:table + 8 * count]
    where = len(out) + len(pad(bytes(8 * count + 8)))
    head = bytearray(out)
    struct.pack_into(">II", head, 12, count + 1, len(out))
    return bytes(head) + pad(old + struct.pack(">I", where) + old[4:8]) + pad(layout)


def record(archive, number):
    return 4 + 32 * number


def pixel_ranges(archive):
    """(start, end) of each picture's first level."""
    out = []
    for i in range(unpack("H", archive, 0)[0]):
        at = record(archive, i)
        start, _, high, wide = unpack("IIHH", archive, at)
        bits, bw, bh = {0: (4, 8, 8), 8: (4, 8, 8), 14: (4, 8, 8), 1: (8, 8, 4), 2: (8, 8, 4), 9: (8, 8, 4), 3: (16, 4, 4),
                        4: (16, 4, 4), 5: (16, 4, 4), 10: (16, 4, 4), 6: (32, 4, 4)}[archive[at + 23]]
        out.append((start, start + (-(-wide // bw) * bw) * (-(-high // bh) * bh) * bits // 8))
    return out


def repaint(archive, pictures):
    """Write CMPR pixels over existing pictures of the same size. Numbers and offsets do not change."""
    out, ranges = bytearray(archive), pixel_ranges(archive)
    for number, pixels in pictures.items():
        at, (start, end) = record(archive, number), ranges[number]
        if unpack("HH", archive, at + 8) != SIZES[number][::-1] or end - start < len(pixels):
            raise Unsupported("texture %d is not the expected picture" % number)
        if any(a < start + len(pixels) and b > start for i, (a, b) in enumerate(ranges) if i != number):
            raise Unsupported("texture %d shares its pixels" % number)
        out[start:start + len(pixels)] = pixels
        struct.pack_into(">I", out, at + 4, 0)                      # no palette
        out[at + 14:at + 16] = b"\1\1"                             # smooth, no mipmaps
        struct.pack_into(">fBBBBHB", out, at + 16, 0.0, out[at + 20], 0, 0, 14, 0, 0)
    return bytes(out)


# ---- Scenery ------------------------------------------------------------------------------------------
class Mesh:
    """Four-cornered faces with a colour, and a picture if wanted. Corners are game units, +y down."""
    UNIT, FINE = 6, 10      # binary places of positions and picture positions

    def __init__(self):
        self.points, self.colors, self.uvs = {}, {}, {}
        self.quads = {BRICK: [], SKYLINE: [], None: []}

    def quad(self, corners, color, toward, texture=None, uv=None):
        """Corners in order around the face. `toward` is any point on the side that must be visible."""
        colors = list(color) if isinstance(color[0], tuple) else [color] * 4
        uv = list(uv) if uv else [None] * 4
        side = dot(cross(minus(corners[1], corners[0]), minus(corners[2], corners[0])), minus(toward, corners[0]))
        if abs(side) < 1e-6 or (texture is None) != (uv[0] is None):
            raise Unsupported("a scenery face is edge-on or has no picture position")
        if side > 0:        # the game's lists run clockwise seen from the front
            corners, colors, uv = corners[::-1], colors[::-1], uv[::-1]
        row = []
        for p, c, t in zip(corners, colors, uv):
            slot = lambda table, key: table.setdefault(key, len(table))   # noqa: E731
            row.append((slot(self.points, tuple(round(v * 2 ** self.UNIT) for v in p)), slot(self.colors, rgb565(c)),
                        None if t is None else slot(self.uvs, tuple(round(v * 2 ** self.FINE) for v in t))))
        self.quads[texture].append(row)

    def bytes(self):
        """One display layout. All its offsets are relative to its own start."""
        if len(self.points) > 0xFFFF or len(self.colors) > 256 or any(
                not -0x8000 <= v < 0x8000 for table in (self.points, self.uvs) for key in table for v in key):
            raise Unsupported("the scenery is too large for one model")
        wide = len(self.uvs) > 256

        def draw(quads):
            if not 0 < 4 * len(quads) < 0x10000:
                raise Unsupported("a scenery list is empty or too long")
            body = struct.pack(">BH", 0x80, 4 * len(quads))
            for p, c, t in (corner for quad in quads for corner in quad):
                body += struct.pack(">HB", p, c) + (b"" if t is None else struct.pack(">H" if wide else ">B", t))
            return pad(body)
        plain = 3 << 2 | 2 << 6
        steps = [(2, plain | (3 if wide else 2) << 10, b"")]
        for texture in (BRICK, SKYLINE):
            steps += [(1, texture | 1 << 16 | 1 << 20, b""), (3, 1, draw(self.quads[texture]))]
        steps += [(2, plain, b""), (3, 5, draw(self.quads[None]))]

        lists = len(pad(bytes(0x70 + 16 * len(steps))))
        table, body = b"", b""
        for kind, setting, drawing in steps:
            table += struct.pack(">BBHIII", kind, 0, 0, setting, lists + len(body) if drawing else 0, len(drawing))
            body += drawing
        points = lists + len(body)
        body += pad(b"".join(struct.pack(">3h", *p) for p in self.points))
        uvs = lists + len(body)
        body += pad(b"".join(struct.pack(">2h", *t) for t in self.uvs))
        colors = lists + len(body)
        body += pad(b"".join(struct.pack(">H", c) for c in self.colors))
        bounds = [pick(p[k] for p in self.points) / 2 ** self.UNIT for k in range(3) for pick in (min, max)]
        head = struct.pack(">5IBxxx", 0x40, 0x48, 0x50, 0, 0x60, 1).ljust(0x1C, b"\0") + struct.pack(">6f", *bounds)
        head = head.ljust(0x40, b"\0") + struct.pack(">IHBB", points, len(self.points), 0x30 | self.UNIT, 3)
        head += struct.pack(">IHBB", colors, len(self.colors), 0, 3)
        head += struct.pack(">IHBBII", uvs, len(self.uvs), 0x30 | self.FINE, 2, 0, 0)
        head += struct.pack(">IIHH", lists, 0x70, len(steps), 0).ljust(16, b"\0")
        return pad(head + table) + body


CENTER = (0.0, 20.0)    # the city stands on circles around this point in the infield
STREET = 150.0          # front of the apartments
EDGE = 330.0            # end of the ground
FLOOR = -0.1            # height of the ground, just under the field
ABOVE, HOME = (0.0, -1000.0, 0.0), (0.0, -20.0, 20.0)


def spot(angle, radius, height):
    """A point by compass angle from straightaway center, positive toward right field."""
    a = math.radians(angle)
    return CENTER[0] + radius * math.sin(a), -height, CENTER[1] + radius * math.cos(a)


def behind_wall(angle):
    """Radius just behind the outfield wall, or a radius under the stands elsewhere."""
    dx, dz = math.sin(math.radians(angle)), math.cos(math.radians(angle))
    for a, b in zip(g.CORNERS, g.CORNERS[1:]):
        ex, ez, px, pz = b[0] - a[0], b[1] - a[1], a[0] - CENTER[0], a[1] - CENTER[1]
        turn = dx * ez - dz * ex
        if abs(turn) > 1e-9 and 0 <= (px * dz - pz * dx) / turn <= 1 and (px * ez - pz * ex) / turn > 0:
            return (px * ez - pz * ex) / turn + 1.2
    return 74.0


def upright(mesh, angle, radius, low, high, width, color, top=None, texture=None, uv=None):
    """An upright face turned to the infield. `top` is the width at the top if it differs."""
    a, b = (math.degrees(w / 2 / radius) for w in (width, width if top is None else top))
    mesh.quad([spot(angle - b, radius, high), spot(angle + b, radius, high), spot(angle + a, radius, low),
               spot(angle - a, radius, low)], color, HOME, texture, uv)


def ground(mesh, steps=24):
    colors = [(170, 166, 158), (82, 84, 88), (184, 180, 170), (116, 120, 116)]   # lots, street, sidewalk, city
    angles = [360 / steps * i - 180 for i in range(steps + 1)]
    for a, b in zip(angles, angles[1:]):
        near, far = ([behind_wall(v), 130.0, 145.0, STREET + 1, EDGE] for v in (a, b))
        for i, color in enumerate(colors):
            mesh.quad([spot(a, near[i], FLOOR), spot(a, near[i + 1], FLOOR), spot(b, far[i + 1], FLOOR),
                       spot(b, far[i], FLOOR)], color, ABOVE)
        mesh.quad([spot(a, EDGE - 2, 20), spot(b, EDGE - 2, 20), spot(b, EDGE - 2, FLOOR), spot(a, EDGE - 2, FLOOR)],
                  [(172, 188, 204), (172, 188, 204), (134, 142, 146), (134, 142, 146)], HOME)


def inset(texture, x0, y0, x1, y1):
    """Picture positions of a cell, kept off its edges so neighbours do not bleed in."""
    w, h = SIZES[texture]
    x0, y0, x1, y1 = (x0 + .75) / w, (y0 + .75) / h, (x1 - .75) / w, (y1 - .75) / h
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def flats():
    """(left angle, right angle, height, number) along the street, with a few gaps for side streets."""
    out, angle, i = [], -100.0, 0
    while angle < 100:
        width = math.degrees((17, 21, 15, 19, 23, 16, 20)[i % 7] / STREET)
        out.append((angle, angle + width, (15, 17, 13.5, 16, 18, 14.5, 16.5, 15.5)[i % 8], i))
        angle += width + (3.2 if i % 8 == 5 else 0)
        i += 1
    return out


def apartments(mesh, depth=14.0):
    row = flats()
    tints = [(255, 250, 244), (236, 228, 222), (255, 238, 228), (226, 220, 216)]
    walls = [(134, 62, 48), (106, 72, 54), (150, 108, 78), (94, 48, 42)]
    for n, (a, b, high, i) in enumerate(row):
        style = (0, 1, 3, 0, 2, 1, 3)[i % 7]
        mesh.quad([spot(a, STREET, high), spot(b, STREET, high), spot(b, STREET, 0), spot(a, STREET, 0)],
                  tints[i % 4], HOME, BRICK, inset(BRICK, style % 2 * 128, style // 2 * 64, style % 2 * 128 + 128,
                                                   style // 2 * 64 + 64))
        mesh.quad([spot(a, STREET, high), spot(b, STREET, high), spot(b, STREET + depth, high),
                   spot(a, STREET + depth, high)], (104, 98, 94) if i % 2 else (126, 118, 110), ABOVE)
        for at, other, away in ((a, n - 1, -5), (b, n + 1, 5)):
            joined = 0 <= other < len(row) and min(abs(at - row[other][0]), abs(at - row[other][1])) < 1e-6
            low = row[other][2] if joined else 0
            if high > low:
                mesh.quad([spot(at, STREET, high), spot(at, STREET + depth, high), spot(at, STREET + depth, low),
                           spot(at, STREET, low)], walls[style], spot(at + away, STREET, high))
        middle = (a + b) / 2
        if i % 5 in (1, 3):
            bleachers(mesh, a + .7, b - .7, high)
        elif i % 6 == 2:
            upright(mesh, middle, STREET + 8, high, high + 3, 2.4, (70, 64, 60))
            upright(mesh, middle, STREET + 8, high + 3, high + 7.5, 4.6, (128, 88, 62))
            upright(mesh, middle, STREET + 8, high + 7.5, high + 9.5, 5.2, (92, 68, 54), top=.8)


def bleachers(mesh, a, b, roof):
    """Sloped rooftop seats, a front rail and closed sides."""
    near, far, low, high = STREET + 1, STREET + 11, roof + .9, roof + 6
    mesh.quad([spot(a, far, high), spot(b, far, high), spot(b, near, low), spot(a, near, low)], (255, 255, 255),
              spot((a + b) / 2, near, high + 50), SKYLINE, inset(SKYLINE, 128, 0, 256, 64))
    mesh.quad([spot(a, near, low), spot(b, near, low), spot(b, near, roof), spot(a, near, roof)], (44, 88, 64), HOME)
    for at, away in ((a, -5), (b, 5)):
        mesh.quad([spot(at, near, roof), spot(at, near, low), spot(at, far, high), spot(at, far, roof)], (78, 84, 92),
                  spot(at + away, near, roof))


def tower(mesh, angle, radius, low, high, width, strip, tint, top=None):
    """A distant building. The window pattern repeats upward every 64 pixels."""
    across = max(12, min(62, width * 2.4))
    x0, x1 = (64 * strip + 32 - across / 2) / 256, (64 * strip + 32 + across / 2) / 256
    drop = (high - low) / 26
    upright(mesh, angle, radius, low, high, width, tint, top, SKYLINE, [(x0, 0), (x1, 0), (x1, drop), (x0, drop)])


def skyline(mesh):
    """Two rows of towers and four taller ones. All shapes are invented, only the general look is Chicago's."""
    far = [(226, 236, 246), (208, 222, 238), (236, 238, 242)]
    for i in range(40):
        angle = 9.0 * i - 180
        high = (44, 52, 38, 56, 47, 41, 54)[i % 7] * (1 if abs(angle) < 125 else .55)
        tower(mesh, angle, 318, 0, high, (30, 22, 36, 26, 40)[i % 5], 0, far[i % 3])
    dark, glass, pale = (112, 120, 136), (150, 180, 204), (222, 224, 226)
    for low, high, width in ((0, 46, 25), (46, 56, 17), (56, 62, 9)):       # stepped tower with two masts
        tower(mesh, -13, 292, low, high, width, 1, dark)
    tower(mesh, 16, 292, 0, 60, 24, 1, (128, 132, 144), top=14)             # tapering tower with two masts
    for angle, low, high in ((-13.5, 62, 71), (-12.5, 62, 71), (15.3, 60, 69), (16.7, 60, 69)):
        upright(mesh, angle, 292, low, high, 1.1, (206, 210, 216))
    for low, high, width in ((0, 48, 20), (48, 58, 12), (58, 66, 1.4)):     # setbacks and a spire, left field
        tower(mesh, -50, 292, low, high, width, 1, pale)
    for angle in (47.6, 51.4):                                              # slim pair, right field
        tower(mesh, angle, 292, 0, 53, 13, 0, glass)
    middle = [(214, 176, 152), (196, 204, 214), (134, 142, 156), (226, 206, 178), (150, 178, 202)]
    for i in range(36):
        angle, high, width = 6.6 * i - 118, (30, 36, 26, 41, 33, 38, 28, 35)[i % 8], (16, 12, 20, 14, 18, 11, 22)[i % 7]
        tower(mesh, angle, 236, 0, high, width, 1 if i % 5 != 4 else 0, middle[i % 5])
        if i % 4 == 1:
            tower(mesh, angle, 236, high, high + 5, width * .55, 1, middle[i % 5])


def city():
    mesh = Mesh()
    ground(mesh)
    apartments(mesh)
    skyline(mesh)
    return mesh


# ---- Artwork ------------------------------------------------------------------------------------------
class Canvas:
    """Art is drawn in game pixels and can be made larger, so both sizes match."""

    def __init__(self, size, scale):
        self.scale, self.wide, self.high = scale, size[0] * scale, size[1] * scale
        self.rows = [[(0, 0, 0)] * self.wide for _ in range(self.high)]

    def rect(self, x0, y0, x1, y1, color):
        a, b = max(0, round(x0 * self.scale)), min(self.wide, round(x1 * self.scale))
        for y in range(max(0, round(y0 * self.scale)), min(self.high, round(y1 * self.scale))):
            self.rows[y][a:b] = [color] * max(0, b - a)

    def disc(self, x, y, size, color):
        steps = max(1, round(2 * size * self.scale))
        for i in range(steps):
            down = (2 * i + 1) / steps - 1
            half = size * math.sqrt(1 - down * down)
            self.rect(x - half, y + size * (2 * i / steps - 1), x + half, y + size * (2 * (i + 1) / steps - 1), color)


def shade(color, by):
    return tuple(min(255, int(v * by)) for v in color)


def facade(c, x, y, brick, trim, bays, porch, rng):
    """A three-storey front, 128 by 64 pixels, with a cornice, stone sills, a stoop and sometimes wooden porches."""
    c.rect(x, y, x + 128, y + 64, brick)
    if c.scale > 1:
        grain = random.Random(7)    # its own numbers, so both sizes get the same windows
        for row in range(43):
            top = y + 1.5 * row
            c.rect(x, top, x + 128, top + .25, shade(brick, .82))
            for k in range(33):
                left = x + 4 * k + 2 * (row % 2)
                if left < x + 127.75:
                    c.rect(left, top, left + .25, top + 1.5, shade(brick, .82))
                    if grain.random() < .12:
                        c.rect(left + .25, top + .25, min(left + 4, x + 128), top + 1.5, shade(brick, grain.choice((.9, 1.12))))
    c.rect(x, y, x + 128, y + 5, trim)
    c.rect(x, y + 4, x + 128, y + 5, shade(trim, .7))
    for k in range(32):
        c.rect(x + 4 * k + 1, y + 5, x + 4 * k + 3, y + 6.5, shade(trim, .8))
    c.rect(x, y + 58, x + 128, y + 64, shade(trim, .66))
    pitch, glass = 128 / bays, (50, 62, 80)
    for b in range(bays):
        middle = x + pitch * (b + .5)
        if porch and b >= bays - 2:
            continue
        if b % 2 == 0:
            c.rect(middle - 9, y + 8, middle + 9, y + 58, shade(brick, 1.14))
            c.rect(middle + 9, y + 8, middle + 10.5, y + 58, shade(brick, .7))
        for floor in range(3):
            top, half = y + 11 + 16 * floor, 5.5 if b % 2 == 0 else 3.8
            if floor == 2 and b == bays // 2:
                c.rect(middle - 6, top - 1, middle + 6, y + 60, trim)
                c.rect(middle - 4, top + 1, middle + 4, y + 60, (54, 74, 60))
                c.rect(middle - 2.5, top + 3, middle + 2.5, top + 9, (150, 168, 172))
                for step in range(3):
                    c.rect(middle - 6 - step, y + 59 + 1.5 * step, middle + 6 + step, y + 60.5 + 1.5 * step,
                           shade(trim, 1 - .08 * step))
                continue
            c.rect(middle - half - 1, top - 1.5, middle + half + 1, top, trim)
            c.rect(middle - half - 1, top + 11, middle + half + 1, top + 12.2, trim)
            c.rect(middle - half, top, middle + half, top + 11, glass)
            c.rect(middle - half + .8, top + .8, middle + half - .8, top + 5, (104, 124, 146))
            look = rng.random()
            if look < .3:
                c.rect(middle - half + .8, top + .8, middle + half - .8, top + 3.5, (222, 214, 196))
            elif look < .42:
                c.rect(middle - half + .8, top + 6, middle + half - .8, top + 10.4, (226, 190, 116))
            c.rect(middle - half, top + 5.2, middle + half, top + 6, shade(trim, .9))
    if porch:
        left, wood = x + 128 - 2 * pitch + 2, (158, 138, 112)
        c.rect(left, y + 8, x + 126, y + 58, (62, 52, 48))
        for floor in range(3):
            low = y + 24 + 16.5 * floor
            c.rect(left, low, x + 126, low + 1.6, wood)
            c.rect(left, low - 5.4, x + 126, low - 4.6, wood)
            for k in range(int((x + 126 - left) / 2.5)):
                c.rect(left + 2.5 * k, low - 5, left + 2.5 * k + .7, low, shade(wood, .84))
        for k in range(4):
            post = left + (x + 124.4 - left) * k / 3
            c.rect(post, y + 8, post + 1.6, y + 60, shade(wood, 1.12))


def brick_art(scale=1):
    c, rng = Canvas(SIZES[BRICK], scale), random.Random(1914)
    facade(c, 0, 0, (152, 68, 52), (208, 196, 172), 7, False, rng)      # red with limestone
    facade(c, 128, 0, (118, 78, 58), (196, 180, 152), 7, True, rng)     # brown with porches
    facade(c, 0, 64, (172, 120, 86), (222, 212, 190), 5, False, rng)    # tan
    facade(c, 128, 64, (108, 50, 44), (112, 142, 122), 7, False, rng)   # dark red with a copper cornice
    return c.rows


def skyline_art(scale=1):
    """Left to right: hazy glass, masonry windows, and rows of rooftop fans."""
    c, rng = Canvas(SIZES[SKYLINE], scale), random.Random(312)
    c.rect(0, 0, 64, 64, (204, 214, 224))
    for y in range(0, 64, 4):
        c.rect(0, y + 1, 64, y + 3, (184, 198, 212))
    for x in range(0, 64, 8):
        c.rect(x, 0, x + 2, 64, (214, 222, 230))
    c.rect(64, 0, 128, 64, (200, 194, 186))
    for y in range(0, 64, 8):
        for x in range(64, 128, 8):
            c.rect(x + 2, y + 2, x + 6, y + 6, rng.choice([(104, 114, 130)] * 5 + [(126, 138, 154)] * 3 + [(214, 196, 150)]))
    c.rect(128, 0, 256, 64, (112, 118, 126))
    skins = [(244, 208, 176), (222, 176, 138), (176, 124, 88), (126, 84, 60), (94, 62, 46)]
    shirts = [(38, 74, 156)] * 5 + [(238, 238, 236)] * 4 + [(196, 44, 48)] * 3 + [(120, 160, 210), (60, 64, 76), (222, 184, 72)]
    for row in range(8):
        y = 8 * row
        c.rect(128, y + 6.6, 256, y + 8, (152, 158, 164))
        for seat in range(20):
            if rng.random() < .1:
                continue
            x, shirt = 128 + 6.4 * seat + 3.2 + rng.uniform(-.5, .5), rng.choice(shirts)
            c.rect(x - 2.2, y + 3.4, x + 2.2, y + 7.2, shirt)
            c.disc(x, y + 2.3, 1.5, rng.choice(skins))
            if rng.random() < .6:
                c.rect(x - 1.5, y + .5, x + 1.5, y + 1.7, rng.choice(((30, 60, 140), (190, 40, 44), (236, 236, 232))))
    return c.rows


def rgb565(c):
    return c[0] >> 3 << 11 | c[1] >> 2 << 5 | c[2] >> 3


def cmpr(rows):
    """GX's block format, fully opaque: 8x8 tiles of four 4x4 blocks with two stored colours each."""
    distance = lambda a, b: sum((p - q) ** 2 for p, q in zip(a, b))   # noqa: E731

    def block(pixels):
        colors = sorted(set(pixels))
        ends = max(((a, b) for a in colors for b in colors), key=lambda pair: distance(*pair))
        high, low = sorted(map(rgb565, ends), reverse=True)
        if high == low:
            return struct.pack(">HHI", high, low, 0)
        a, b = (((v >> 11) * 255 // 31, (v >> 5 & 63) * 255 // 63, (v & 31) * 255 // 31) for v in (high, low))
        shades = [a, b] + [tuple((w * p + (3 - w) * q) // 3 for p, q in zip(a, b)) for w in (2, 1)]
        bits = 0
        for p in pixels:
            bits = bits << 2 | min(range(4), key=lambda i: distance(p, shades[i]))
        return struct.pack(">HHI", high, low, bits)
    out, known = bytearray(), {}
    for y in range(0, len(rows), 8):
        for x in range(0, len(rows[0]), 8):
            for v, u in ((y, x), (y, x + 4), (y + 4, x), (y + 4, x + 4)):
                pixels = tuple(p for row in rows[v:v + 4] for p in row[u:u + 4])
                if pixels not in known:
                    known[pixels] = block(pixels)
                out += known[pixels]
    return bytes(out)


def png(rows):
    chunk = lambda name, body: struct.pack(">I", len(body)) + name + body + struct.pack(">I", zlib.crc32(name + body))   # noqa: E731
    raw = b"".join(b"\0" + bytes(v for p in row for v in p) for row in rows)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def xxh64(data):
    """The hash in Rio's texture names, seed 0."""
    p1, p2, p3, p4, p5 = (0x9E3779B185EBCA87, 0xC2B2AE3D27D4EB4F, 0x165667B19E3779F9, 0x85EBCA77C2B2AE63,
                          0x27D4EB2F165667C5)
    keep = (1 << 64) - 1
    turn = lambda v, n: (v << n | v >> 64 - n) & keep   # noqa: E731
    mix = lambda lane, v: turn((lane + v * p2) & keep, 31) * p1 & keep   # noqa: E731
    at = 0
    if len(data) >= 32:
        lanes = [p1 + p2 & keep, p2, 0, -p1 & keep]
        while at + 32 <= len(data):
            lanes = [mix(lane, v) for lane, v in zip(lanes, struct.unpack_from("<4Q", data, at))]
            at += 32
        h = sum(turn(lane, n) for lane, n in zip(lanes, (1, 7, 12, 18))) & keep
        for lane in lanes:
            h = ((h ^ mix(0, lane)) * p1 + p4) & keep
    else:
        h = p5
    h = h + len(data) & keep
    while at + 8 <= len(data):
        h = (turn(h ^ mix(0, struct.unpack_from("<Q", data, at)[0]), 27) * p1 + p4) & keep
        at += 8
    if at + 4 <= len(data):
        h = (turn(h ^ struct.unpack_from("<I", data, at)[0] * p1 & keep, 23) * p2 + p3) & keep
        at += 4
    for byte in data[at:]:
        h = turn(h ^ byte * p5 & keep, 11) * p1 & keep
    h = (h ^ h >> 33) * p2 & keep
    h = (h ^ h >> 29) * p3 & keep
    return h ^ h >> 32


def pictures():
    return {BRICK: cmpr(brick_art()), SKYLINE: cmpr(skyline_art())}


def pack_files(scale=4):
    """Rio file name to PNG, for the larger versions."""
    art = {BRICK: brick_art, SKYLINE: skyline_art}
    return {"tex1_%dx%d_%016x_14.png" % (*SIZES[n], xxh64(pixels)): png(art[n](scale)) for n, pixels in pictures().items()}


# ---- Building and checking -----------------------------------------------------------------------------
def wall_sides(park):
    """(texture, corners, side) for the upright faces of the ivy wall. A negative side is turned toward home."""
    faces = [(t, [park.models[1].point(i) for i in f]) for t, f in park.models[1].triangles if t in (27, 28)]
    return [(t, (a, b, c), dot(cross(minus(b, a), minus(c, a)), minus(HOME, a))) for t, (a, b, c) in faces
            if min(a[1], b[1], c[1]) < -3]


def check_wall(park):
    """The wall in play shows which way round the game's corners go, and every face of it must agree. The short
    returns beside the foul poles, beyond 60 units to either side, are turned away from home and are not part of it."""
    front = [(t, side) for t, face, side in wall_sides(park) if all(abs(p[0]) < 60 for p in face)]
    if {t for t, _ in front} != {27, 28} or any(side >= 0 for _, side in front):
        raise Unsupported("the outfield wall does not face home the way the scenery assumes")


def build(data):
    """The new stadium file, and how many drawing commands were blanked in each model."""
    park, parts = g.Stadium(data), sections(data)
    if len(park.models) != 3:
        raise Unsupported("this is not the normal Mario Stadium")
    check_wall(park)
    geo = bytearray(parts[3])
    places = layouts(geo)
    gone = {n: blank(geo, places[n], hidden) for n, hidden in TROPICAL.items()}
    if not all(gone.values()):
        raise Unsupported("the tropical pieces are not where they should be")
    left = {setting & 0x1FFF for part in (parts[4],) for layout in layouts(part)
            for kind, _, _, setting, _, _ in states(part, layout) if kind == 1}
    left |= {t for layout in places for t, op, _, _ in walk(geo, layout) if op >= 0x80}
    if left & {SKYLINE, BRICK}:
        raise Unsupported("the hill pictures are still in use")
    parts[0] = add_bone(parts[0], len(places))
    parts[3] = add_model(bytes(geo), city().bytes())
    parts[5] = repaint(parts[5], pictures())
    out = join(parts)
    if len(out) > LIMIT:
        raise Unsupported("the result is %d bytes, %d over the limit" % (len(out), len(out) - LIMIT))
    return out, gone


def faces(park):
    """Every drawn triangle as (model, texture, corners)."""
    return [(n, t, tuple(tuple(m.point(i)) for i in f)) for n, m in enumerate(park.models) for t, f in m.triangles]


def view(park, camera, across=32, down=24):
    """Counter of the nearest (model, texture) over a grid of picture points. None is open sky, 'hole' is missing ground."""
    eye, target, zoom = camera
    look = g.unit(minus(target, eye))
    right = g.unit(cross((0.0, 1.0, 0.0), look))
    up = cross(look, right)
    wide, high = .25 / zoom, .175 / zoom
    ready = []
    for n, t, (a, b, c) in faces(park):
        e1, e2, s = minus(b, a), minus(c, a), minus(eye, a)
        normal = cross(e1, e2)
        away = dot(normal, s)
        if away >= 0:
            continue        # seen from behind, and the game culls it
        flat = [[dot(minus(p, eye), axis) for axis in (right, up, look)] for p in (a, b, c)]
        if any(all(sign * p[k] > size * p[2] for p in flat) for k, size in ((0, wide), (1, high)) for sign in (1, -1)):
            continue
        ready.append(((n, t), normal, cross(e2, s), cross(s, e1), away))
    seen = Counter()
    for i in range(across):
        for j in range(down):
            u, v = ((2 * i + 1) / across - 1) * wide, ((2 * j + 1) / down - 1) * high
            d = [look[k] + u * right[k] + v * up[k] for k in range(3)]
            best, name = 512.0, None
            for key, normal, p, q, away in ready:
                turn = -dot(normal, d)
                if turn >= 0:
                    continue
                s, t = dot(d, p) / turn, dot(d, q) / turn
                if s >= 0 and t >= 0 and s + t <= 1 and 1 < away / turn < best:
                    best, name = away / turn, key
            if name is None and d[1] > 0:
                reach = (-FLOOR - eye[1]) / d[1]
                if math.hypot(eye[0] + reach * d[0] - CENTER[0], eye[2] + reach * d[2] - CENTER[1]) < EDGE - 20:
                    name = "hole"
            seen[name] += 1
    return seen


def nearest(face):
    """Shortest distance on the ground plan from the city's center to a face, counting its edges and its inside."""
    plan = [(p[0] - CENTER[0], p[2] - CENTER[1]) for p in face]
    best, turns = math.inf, []
    for (ax, az), (bx, bz) in zip(plan, plan[1:] + plan[:1]):
        ex, ez = bx - ax, bz - az
        size = ex * ex + ez * ez
        t = max(0.0, min(1.0, -(ax * ex + az * ez) / size)) if size else 0.0
        best = min(best, math.hypot(ax + t * ex, az + t * ez))
        turns.append(ax * bz - az * bx)
    inside = all(v > 1e-9 for v in turns) or all(v < -1e-9 for v in turns)
    return 0.0 if inside else best


def verify(before, after, views=True):
    """Re-read the finished bytes. Returns a list of (check, passed, detail)."""
    old, new, a, b, out = g.Stadium(before), g.Stadium(after), sections(before), sections(after), []
    note = lambda name, ok, detail="": out.append((name, bool(ok), detail))   # noqa: E731
    changed = [i for i in a if a[i] != b.get(i)]
    note("collision and sun collision are byte-identical", a[2] == b[2] and a.get(11) == b.get(11),
         sha256(b[2]).hexdigest()[:16])
    note("only layout, geometry and textures change", changed == [0, 3, 5] and a.keys() == b.keys(), str(changed))
    note("size fits", len(after) <= LIMIT, "%+d bytes, %d spare" % (
        len(after) - len(before), LIMIT - len(after)))
    note("one model is added", len(new.models) == len(old.models) + 1)

    hidden = {(n, t) for n, group in TROPICAL.items() for t in group}
    was, now = Counter(faces(old)), Counter(faces(new))
    fresh = [c for (n, _, c) in now.elements() if n == len(old.models)]
    kept = Counter({f: k for f, k in was.items() if f[:2] not in hidden})
    rest = Counter({f: k for f, k in now.items() if f[0] < len(old.models)})
    note("every other drawn triangle is unchanged", kept == rest, "%d kept, %d hidden, %d new" % (
        sum(kept.values()), sum(was.values()) - sum(kept.values()), len(fresh)))
    note("no protected picture is hidden", not PROTECTED & {t for _, t in hidden})

    # In the old part of the geometry only the two table words and blanked commands may differ.
    allowed = set(range(12, 20))
    for n, layout in enumerate(layouts(a[3])):
        for t, op, start, end in walk(a[3], layout):
            if op >= 0x80 and t in TROPICAL.get(n, ()):
                allowed.update(range(start, end))
    odd = [i for i, (p, q) in enumerate(zip(a[3], b[3])) if p != q and (i not in allowed or q and i >= 20)]
    note("old geometry bytes differ only where pieces were blanked", not odd, "%d stray bytes" % len(odd))
    ranges, spare = pixel_ranges(a[5]), set()
    for n in (SKYLINE, BRICK):
        spare.update(range(*ranges[n]), range(record(a[5], n) + 4, record(a[5], n) + 8),
                     range(record(a[5], n) + 14, record(a[5], n) + 27))
    odd = [i for i, (p, q) in enumerate(zip(a[5], b[5])) if p != q and i not in spare]
    note("only the two hill pictures are repainted", not odd and len(a[5]) == len(b[5]), "%d stray bytes" % len(odd))
    bones = [[(unpack("H2B", part, at + 0x14 + 2 * (k > 0))[0]) for k in (0, 1)] + [unpack("H", part, at + 0x1A)[0]]
             for part in (a[0], b[0]) for at in range(0x20, 0x20 + 0x1C * unpack("H", part, 6)[0], 0x1C)]
    count, = unpack("H", a[0], 6)
    note("old bones keep their models, names and flags", bones[:count] == bones[count:2 * count] and
         all(m.move == n.move for m, n in zip(old.models, new.models)))

    # Whole faces, not corners: a wide face can cut in between two corners that are far enough out.
    raised = [c for c in fresh if any(-p[1] > .5 for p in c)]
    flat = [p for c in fresh for p in c if -p[1] <= .5]
    reach = max(math.hypot(p[0] - CENTER[0], p[2] - CENTER[1]) for n, t, c in kept for p in c if n)
    front = min(map(nearest, raised), default=0.0)
    note("buildings stand outside the whole park", reach < front - 3, "park reaches %.1f, nearest building face %.1f" % (
        reach, front))
    note("new ground is below the field and behind the wall", all(p[1] >= 0 for p in flat) and all(
        g.along(p[0], p[2])[2] > .7 for p in flat if p[2] > 55 and abs(p[0]) < 55), "%d corners" % len(flat))
    far = max(math.dist(p, camera[0]) for c in fresh for p in c for camera in CAMERAS.values())
    note("nothing passes the far limit of 512", far < 500, "farthest %.0f" % far)
    if views:
        for name, camera in CAMERAS.items():
            seen, total = view(new, camera), 32 * 24
            bad = [k for k in seen if k == "hole" or k in hidden]
            note("view %s has no sea, cottage or hole" % name, not bad, "%d%% city, %d%% sky" % (
                100 * sum(k for key, k in seen.items() if key and key[0] == len(old.models)) // total,
                100 * seen[None] // total))
    return out


def hide_props(props, entries=(SEA, BOAT, PALM)):
    """The prop file with chosen models never drawn. Everything that runs or moves stays."""
    if len(props) != PROPS[1] & 0xFFFFFF:
        raise Unsupported("not Mario Stadium's prop file")
    offsets = unpack("19I", props, 0)
    if any(not 76 <= offsets[e] < offsets[e + 1] <= len(props) for e in entries):
        raise Unsupported("unknown prop file layout")
    out, count = bytearray(props), 0
    for entry in entries:
        hidden = 0
        for layout in layouts(out, offsets[entry]):
            for _, _, start, end in list(walk(out, layout)):
                if not offsets[entry] <= start < end <= offsets[entry + 1]:
                    raise Unsupported("a prop list lies outside its model")
            hidden += blank(out, layout)
        if not hidden:
            raise Unsupported("no drawing found in prop entry %d" % entry)
        count += hidden
    return bytes(out), count


def load_props(path):
    """The unpacked stock prop file from a clean disc, which is closed again."""
    import disc as dm
    disc = dm.Disc(path)
    try:
        return bytes(dm.unpack(PROPS, disc.read_zzzz(PROPS[2], PROPS[3])))
    finally:
        disc.close()


def save(path, data):
    with open(path, "xb") as f:     # never replaces a file
        f.write(data)
    print("wrote %s, %d bytes, SHA256 %s" % (path, len(data), sha256(data).hexdigest()))


def main(args):
    args, folder = list(args), None
    if "props" in args:
        args = [a for a in args if a != "--water"]
    if "--pack" in args[:-1]:
        at = args.index("--pack")
        folder = Path(args[at + 1])
        del args[at:at + 2]
    if args[:1] == ["build"] and len(args) == 3:
        stock = Path(args[1]).read_bytes()
        if sha256(stock).hexdigest() != STOCK:
            raise SystemExit("That is not the stock normal Mario Stadium file (USA revision 0).")
        new, gone = build(stock)
        checks = verify(stock, new)
        print("drawing commands blanked by model: %s" % gone)
        for title, ok, detail in checks:
            print("%-4s %s%s" % ("ok" if ok else "FAIL", title, " (%s)" % detail if detail else ""))
        if not all(ok for _, ok, _ in checks):
            raise SystemExit("Nothing was written because a check failed.")
        save(args[2], new)
        if folder:
            folder.mkdir(parents=True, exist_ok=True)
            for name, picture in pack_files().items():
                save(folder / name, picture)
    elif args[:1] == ["views"] and len(args) == 2 and not folder:
        park = g.Stadium(Path(args[1]).read_bytes())
        for name, camera in CAMERAS.items():
            seen = view(park, camera)
            print(name + ": " + ", ".join("%s %.1f%%" % (
                "sky" if key is None else key if key == "hole" else "model %d texture %s" % key, 100 * k / 768)
                for key, k in seen.most_common()))
    elif args[:1] == ["props"] and len(args) == 3 and not folder:
        new, count = hide_props(load_props(args[1]))
        print("%d drawing commands blanked, size unchanged" % count)
        save(args[2], new)
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main(sys.argv[1:])
