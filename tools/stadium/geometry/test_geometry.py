#!/usr/bin/env python3
"""python3 tools/stadium/geometry/test_geometry.py            synthetic tests, no game needed
MSSB_DISC=disc python3 tools/stadium/geometry/test_geometry.py   also edits and sabotages the real park in memory"""
import math
import os
import random
import struct
import unittest

import geometry as g


def collision(groups, refs=None, closed=True, spare=0x4300):
    """Independent builder. groups = [[(strip, [(x, y, z, type), ...]), ...], ...]"""
    refs = refs or list(range(len(groups)))
    head, body, offsets = 8 + 4 * len(refs), b"", []
    for group in groups:
        offsets.append(head + 24 * len(refs) + len(body))
        for strip, v in group:
            body += struct.pack(">BBH", 0, strip, len(v) - 2 if strip else len(v) // 3)
            body += b"".join(struct.pack(">3f2H", *p, 0) for p in v)
        body += bytes(4)
    boxes = b""
    for r in refs:
        p = [q for _, v in groups[r] for q in v]
        boxes += struct.pack(">6f", *[min(q[k] for q in p) for k in range(3)], *[max(q[k] for q in p) for k in range(3)])
    out = struct.pack(">HHI", len(refs), spare, head) + b"".join(struct.pack(">I", offsets[r]) for r in refs)
    return out + boxes + (body if closed else body[:-4])


FLOOR = [(-10, 0, 0, 1), (10, 0, 0, 1), (-10, 0, 20, 1), (10, 0, 20, 1)]


def stadium(field):
    """A tiny but complete stadium file: one model with one triangle, plus collision."""
    pad = lambda b: b + bytes(-len(b) % 32)   # noqa: E731
    actor = struct.pack(">IHHI", 0x7B7960, 0, 1, 0).ljust(32, b"\0")
    actor += struct.pack(">5I4H", 0x40, 0, 0, 0, 0, 0, 0, 0x100, 0) + bytes(4)
    actor += struct.pack(">I3f4f3f", 8 << 24, 1, 1, 1, 0, 0, 0, 1, 5.0, -2.0, 7.0)
    points = [(0, 0, 0), (128, 0, 0), (0, 0, 256)]
    # layout 0x34, position record, display record, states, list, array
    layout = struct.pack(">5IBxxx6f", 0x40, 0, 0, 0, 0x50, 0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0).ljust(0x40, b"\0")
    layout += struct.pack(">IHBB", 0xC0, 3, 0x37, 3).ljust(16, b"\0")
    layout += struct.pack(">IIH", 0, 0x60, 2).ljust(16, b"\0")
    layout += struct.pack(">BBHIII", 2, 0, 0, 3 << 2, 0, 0) + struct.pack(">BBHIII", 3, 0, 0, 1, 0x80, 32)
    layout = (layout + struct.pack(">BH3H", 0x90, 3, 0, 1, 2)).ljust(0xC0, b"\0")
    layout += b"".join(struct.pack(">3h", *p) for p in points)
    geo = struct.pack(">7I", 0x5BBC61, 0, 0, 1, 20, 32, 0).ljust(32, b"\0") + layout
    parts, at, words = [pad(actor), pad(actor), pad(field), pad(geo), pad(geo), b"TEXTURES".ljust(32, b"\0")], 0x40, []
    for part in parts:
        words.append(at)
        at += len(part)
    return struct.pack(">16I", *(words + [0] * 10)) + b"".join(parts)


class Synthetic(unittest.TestCase):
    def test_collision_round_trips(self):
        tri = [(0, 0, 0, 2), (1, -4, 0, 2), (2, 0, 5, 0x82)]
        for data in (collision([[(1, FLOOR)], [(0, tri), (1, FLOOR), (0, tri + tri)]]),
                     collision([[(1, FLOOR)], [(0, tri)]], refs=[1, 0, 1]),
                     collision([[(1, FLOOR)]], closed=False)):
            c = g.Collision(data, 0, len(data))
            self.assertEqual(c.bytes() + c.tail, data)

    def test_unknown_collision_is_refused(self):
        good = bytearray(collision([[(1, FLOOR)], [(1, FLOOR)]]))
        for at, value in ((0, b"\xff\xff"), (4, b"\0\0\0\x0c"), (12, b"\0\0\0\x40"), (65, b"\x07"), (66, b"\xff\xff")):
            bad = good[:]
            bad[at:at + len(value)] = value
            with self.assertRaises((g.Unsupported, struct.error), msg=at):
                g.Collision(bytes(bad), 0, len(bad))

    def test_strips_wind_like_the_game(self):
        data = collision([[(1, FLOOR)]])
        c = g.Collision(data, 0, len(data))
        normals = [g.cross([b[k] - a[k] for k in range(3)], [d[k] - a[k] for k in range(3)])
                   for _, (a, b, d), _ in c.triangles()]
        self.assertTrue(all(n[1] < 0 for n in normals), "both halves face up (y points down)")

    def test_rays(self):
        wall = [(-10, 0, 20, 2), (10, 0, 20, 2), (-10, -4, 20, 2), (10, -4, 20, 2)]
        data = collision([[(1, FLOOR)], [(1, wall)]])
        rays = g.Rays(g.Collision(data, 0, len(data)))
        kind, at = rays.hit((0.5, -0.5, 1), (0.5, -0.5, 100))
        self.assertEqual(kind, g.WALL)
        self.assertAlmostEqual(math.dist(at, (0.5, -0.5, 20)), 0, places=9)
        self.assertEqual(rays.hit((3, -9, 5), (3, 10, 5)), (g.GRASS, (3, 0, 5)))
        self.assertEqual(rays.hit((0, -4.5, 1), (0, -4.5, 100))[0], 0, "over the top")
        self.assertEqual(rays.hit((3, 5, 5), (3, -5, 5))[0], 0, "from behind")

    def test_boxes_only_skip_what_cannot_be_hit(self):
        rng = random.Random(4)
        spot = lambda: (rng.uniform(-30, 30), rng.uniform(-8, 2), rng.uniform(0, 60))   # noqa: E731
        groups = [[(0, [(*spot(), 3) for _ in range(9)])] for _ in range(8)]
        data = collision(groups)
        c = g.Collision(data, 0, len(data))
        fast, slow = g.Rays(c), g.Rays(c, boxes=False)
        hits = 0
        for _ in range(400):
            a, b = spot(), spot()
            hits += slow.hit(a, b)[0] != 0
            self.assertEqual(fast.hit(a, b), slow.hit(a, b))
        self.assertGreater(hits, 20)

    def test_whole_file_round_trips_and_grows(self):
        data = stadium(collision([[(1, FLOOR)]]))
        park = g.Stadium(data)
        self.assertEqual(park.bytes(), data)
        self.assertEqual(park.models[0].point(1), [6.0, -2.0, 7.0])
        self.assertEqual(park.models[0].triangles, [(None, (0, 1, 2))])
        extra = [list(v) + [0] for v in FLOOR[:3]]
        park.collision.groups[0].append(g.Primitive(0, 0, extra))
        park.models[0].raw[2] = [-5, 6, 7]
        grown = park.bytes()
        again = g.Stadium(grown)
        self.assertEqual((len(grown) - len(data)) % 32, 0)
        self.assertEqual(again.bytes(), grown)
        self.assertEqual(again.models[0].raw[2], [-5, 6, 7])
        self.assertEqual(len(list(again.collision.triangles())), 3)
        self.assertEqual(grown[again.header[5]:], data[park.header[5] :][: len(grown) - again.header[5]])
        park.models[0].raw[0][0] = 40000
        with self.assertRaises(g.Unsupported):
            park.bytes()

    def test_other_files_are_refused(self):
        data = bytearray(stadium(collision([[(1, FLOOR)]])))
        for change in (lambda d: d.__setitem__(3, 0x44), lambda d: d.__setitem__(7, d[7] + 4),
                       lambda d: struct.pack_into(">B", d, 0x40 + 0x40, 12)):
            bad = data[:]
            change(bad)
            with self.assertRaises(g.Unsupported):
                g.Stadium(bytes(bad))
        with self.assertRaises(g.Unsupported, msg="no outfield wall"):
            g.edit(g.Stadium(bytes(data)), g.PROFILES["tall-left"]["keys"])

    def test_cut_keeps_area_and_direction(self):
        (ax, az), (bx, bz) = g.CORNERS[2:4]
        at = lambda t, off, y: [ax + (bx - ax) * t - off, y, az + (bz - az) * t, 2, 0]   # noqa: E731
        whole = [at(0, 0, 0.0), at(1, 0, 0.0), at(0.2, 0, -4.0)]
        parts = g.cut(whole, 2, 0.5)
        self.assertEqual(len(parts), 3)
        normal = lambda c: g.cross([c[1][k] - c[0][k] for k in range(3)], [c[2][k] - c[0][k] for k in range(3)])  # noqa: E731
        total = [sum(normal(p)[k] for p in parts) for k in range(3)]
        for a, b in zip(total, normal(whole)):
            self.assertAlmostEqual(a, b, places=3)
        self.assertTrue(all(g.dot(normal(p), normal(whole)) > 0 for p in parts))
        self.assertEqual(g.cut(whole, 2, 1.0), [whole])

    def test_unsupported_shapes_are_refused(self):
        flat = {(4, 0): (0, 0), (4, 1): (0, 0)}
        g.Shape(flat)
        for profile in g.PROFILES.values():
            g.Shape(profile["keys"])
        cases = {
            "outward": {(4, 0): (0, 0), (4, 0.5): (0, -1), (4, 1): (0, 0)},
            "past the dirt": {(4, 0): (0, 0), (4, 0.5): (0, 4.5), (4, 1): (0, 0)},
            "too tall": {(4, 0): (0, 0), (4, 0.5): (4.5, 0), (4, 1): (0, 0)},
            "lower": {(4, 0): (0, 0), (4, 0.5): (-1, 0), (4, 1): (0, 0)},
            "tear": {(4, 0): (0, 0), (4, 1): (2, 0)},
            "pole moves": {(1, 0): (0, 0), (1, 1): (0, 1), (2, 0): (0, 1), (2, 1): (0, 0)},
            "side wall": {(0, 0): (0, 0), (0, 1): (0, 0)},
            "one end": {(4, 0): (0, 0)},
            "nan": {(4, 0): (0, 0), (4, 0.5): (math.nan, 0), (4, 1): (0, 0)},
        }
        for name, keys in cases.items():
            with self.assertRaises(g.Unsupported, msg=name):
                g.Shape(keys)

    def test_the_same_place_moves_the_same_way(self):
        shape = g.Shape(g.PROFILES["short-center"]["keys"])
        x, z = g.CORNERS[4]
        self.assertAlmostEqual(math.hypot(x, z) - math.hypot(*shape.moved([x, 0.0, z])[::2]), 4, places=6)
        self.assertIsNone(shape.moved([0.0, 0.0, 60.0]))
        self.assertIsNone(shape.moved([0.0, -9.0, 100.0]), "above the wall")


@unittest.skipUnless(os.environ.get("MSSB_DISC"), "set MSSB_DISC to a clean USA disc")
class Disc(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.read = staticmethod(g.load(os.environ["MSSB_DISC"]))
        cls.data = cls.read(0)[0]

    def test_every_file_round_trips(self):
        for slot, name in g.FILES.items():
            data = self.read(slot)[0]
            self.assertEqual(g.Stadium(data).bytes(), data, name)

    def test_only_mario_stadium_can_be_edited(self):
        for slot in (3, 6, 9, 12, 15):
            with self.assertRaises(g.Unsupported, msg=g.FILES[slot]):
                g.edit(g.Stadium(self.read(slot)[0]), g.PROFILES["tall-left"]["keys"])

    def test_a_bend_needs_a_drawn_corner(self):
        with self.assertRaises(g.Unsupported):
            g.edit(g.Stadium(self.data), {(4, 0): (0, 0), (4, 0.3): (1, 0), (4, 1): (0, 0)})

    def test_no_change_is_no_change(self):
        park = g.Stadium(self.data)
        g.edit(park, {(4, 0): (0, 0), (4, 1): (0, 0)})
        self.assertEqual(park.bytes(), self.data)

    def test_profiles_pass(self):
        for name, profile in g.PROFILES.items():
            park = g.Stadium(self.data)
            g.edit(park, profile["keys"])
            failed = [c for c in g.verify_edit(self.data, park.bytes(), profile["keys"])[0] if not c[1]]
            self.assertEqual(failed, [], name)

    def sabotage(self, name, change, expected):
        """A deliberately broken park must fail the named check."""
        keys = g.PROFILES[name]["keys"]
        park = g.Stadium(self.data)
        g.edit(park, keys)
        change(park)
        failed = [title for title, ok, _ in g.verify_edit(self.data, park.bytes(), keys)[0] if not ok]
        self.assertIn(expected, failed)

    def test_checks_catch_a_wall_that_is_only_drawn(self):
        def change(park):
            stock = g.Stadium(self.data)
            park.collision = stock.collision
        self.sabotage("short-center", change, "drawn wall and collision wall agree")

    def test_checks_catch_stale_boxes(self):
        def change(park):
            for box in park.collision.boxes:
                if box[0] == -21.0 and box[5] > 100 and box[2] > 60:
                    box[2] = 97.0   # hides center field's new wall, which now stands at 96
        self.sabotage("short-center", change, "every box fits its triangles exactly")
        self.sabotage("short-center", change, "fielders and balls meet a wall at every angle")

    def test_checks_catch_grass_behind_the_fence(self):
        def change(park):
            for group in park.collision.groups:
                for p in group:
                    for v in p.vertices:
                        if v[3] == g.STRUCTURE and v[2] > 90 and abs(v[0]) < 16 and v[1] > -4.3:
                            v[3] = g.GRASS
        self.sabotage("short-center", change, "fielders and balls meet a wall at every angle")

    def test_checks_catch_a_tall_picture_on_a_low_wall(self):
        def change(park):
            stock = g.Stadium(self.data)
            park.collision = stock.collision
        self.sabotage("tall-left", change, "fielders and balls meet a wall at every angle")

    def test_checks_catch_other_bytes_changing(self):
        def change(park):
            data = bytearray(park.data)
            data[park.header[5] + 0x4000] ^= 1
            park.data = bytes(data)
        self.sabotage("short-center", change, "textures, UVs, colours, lists and layout are identical")

    def test_checks_catch_a_wall_past_the_dirt(self):
        old = g.MAX_INWARD
        keys = {(5, 0): (0, 0), (5, 0.306): (0, 0), (5, 0.569): (0, 6), (5, 1): (0, 0)}
        g.MAX_INWARD = 6.0
        try:
            park = g.Stadium(self.data)
            g.edit(park, keys)
            failed = [title for title, ok, _ in g.verify_edit(self.data, park.bytes(), keys)[0] if not ok]
        finally:
            g.MAX_INWARD = old
        self.assertIn("no surface is turned inside out", failed)


if __name__ == "__main__":
    unittest.main()
