#!/usr/bin/env python3
"""python3 tools/stadium/geometry/test_chicago.py                  synthetic tests, no game needed
MSSB_STADIUM=stock.bin python3 tools/stadium/geometry/test_chicago.py  also builds and sabotages the real park in memory
MSSB_DISC=disc adds the prop file"""
from collections import Counter
from contextlib import redirect_stdout
from hashlib import sha256
from pathlib import Path
from unittest import mock
import io
import os
import struct
import unittest
import zlib

import chicago as c
import geometry as g
from test_geometry import FLOOR, collision, stadium

PARK = stadium(collision([[(1, FLOOR)]]))
# The build that was put on the private test disc. Change these only together with the artwork or scenery.
FIELD_SHA = "d04effd38cb2b983f12e88098444bfd53c634cf3ee73483f23b131cffdede719"
PROPS_SHA = "feb88f96879aaf38aa6f274a89ae8dc147445261378f235981d7947d35fcccb2"


def grown(layout):
    parts = c.sections(PARK)
    parts[0], parts[3] = c.add_bone(parts[0], 1), c.add_model(parts[3], layout)
    return c.join(parts)


class Synthetic(unittest.TestCase):
    def test_sections_round_trip(self):
        self.assertEqual(c.join(c.sections(PARK)), PARK)
        odd = PARK + b"\1\2\3"      # the last section of the real file is not a multiple of 32
        self.assertEqual(c.join(c.sections(odd)), odd)

    def test_a_model_can_be_added(self):
        mesh = c.city()
        data = grown(mesh.bytes())
        old, new = g.Stadium(PARK), g.Stadium(data)
        self.assertEqual(new.bytes(), data)
        self.assertEqual(new.models[0].triangles, old.models[0].triangles)
        self.assertEqual([new.models[0].point(i) for i in range(3)], [old.models[0].point(i) for i in range(3)])
        self.assertEqual(new.models[1].move, (0.0, 0.0, 0.0))
        self.assertEqual(len(new.models[1].triangles), 2 * sum(map(len, mesh.quads.values())))
        self.assertEqual({t for t, _ in new.models[1].triangles}, {c.BRICK, c.SKYLINE})
        before, after = c.sections(PARK), c.sections(data)
        self.assertEqual([i for i in before if before[i] != after[i]], [0, 3])
        for v in new.models[1].raw:
            for k in range(3):
                self.assertTrue(new.models[1].bounds[2 * k] <= v[k] / 64 <= new.models[1].bounds[2 * k + 1])

    def test_the_new_bone_moves_what_is_behind_the_table(self):
        actor = bytearray(c.sections(PARK)[0])
        struct.pack_into(">I", actor, 0x10, 0x40)       # a header offset behind the bones
        struct.pack_into(">I", actor, 0x24, 0x20)       # a link inside the bones
        out = c.add_bone(bytes(actor), 1)
        self.assertEqual(g.unpack("H", out, 6)[0], 2)
        self.assertEqual(g.unpack("I", out, 0x10)[0], 0x40 + 0x1C)
        self.assertEqual(g.unpack("I", out, 0x24)[0], 0x20)
        first, second = g.unpack("I", out, 0x20)[0], g.unpack("I", out, 0x3C)[0]
        self.assertEqual(out[first:first + 44], bytes(actor[0x40:0x40 + 44]))
        self.assertEqual((out[second], second % 4), (8, 0))
        self.assertEqual(g.unpack("3f", out, second + 32), (0.0, 0.0, 0.0))
        self.assertEqual(g.unpack("H", out, 0x3C + 0x1A)[0], 0, "no draw flags")

    def test_lists_are_aligned(self):
        layout = c.city().bytes()
        self.assertEqual(len(layout) % 32, 0)
        drawn = [(first, size) for _, _, _, _, first, size in c.states(layout, 0) if size]
        self.assertEqual(len(drawn), 3)
        for first, size in drawn:
            self.assertEqual((first % 32, size % 32), (0, 0))

    def test_scenery_fits_and_is_repeatable(self):
        self.assertEqual(c.city().bytes(), c.city().bytes())
        growth = len(grown(c.city().bytes())) - len(PARK)
        self.assertLessEqual(growth, 14028)

    def test_every_face_is_turned_to_the_viewer(self):
        mesh = c.Mesh()
        square = [(-1, -2, 50), (1, -2, 50), (1, 0, 50), (-1, 0, 50)]
        for corners in (square, square[::-1]):
            mesh.quad(corners, (255, 255, 255), (0, 0, 0))
        points = [[v / 64 for v in p] for p in mesh.points]
        for quad in mesh.quads[None]:
            a, b, d = (points[quad[k][0]] for k in (0, 1, 2))
            self.assertLess(g.dot(g.cross(c.minus(b, a), c.minus(d, a)), c.minus((0, 0, 0), a)), 0)
        with self.assertRaises(g.Unsupported):
            mesh.quad(square, (255, 255, 255), (0, 0, 50))

    def test_ground_starts_behind_the_wall(self):
        for angle in range(-60, 61, 5):
            x, _, z = c.spot(angle, c.behind_wall(angle), 0)
            if z > 55:
                self.assertGreater(g.along(x, z)[2], .7, angle)

    def test_buildings_do_not_overlap(self):
        row = c.flats()
        self.assertTrue(all(a[1] <= b[0] + 1e-9 for a, b in zip(row, row[1:])))
        self.assertTrue(row[0][0] <= -100 and row[-1][1] >= 100)

    def test_distance_counts_edges_and_inside(self):
        x, z = c.CENTER
        wide = [(x - 130, -20, z + 75), (x + 130, -20, z + 75), (x + 130, 0, z + 75)]
        self.assertAlmostEqual(c.nearest(wide), 75, msg="all corners are 150 away, the edge is not")
        self.assertAlmostEqual(c.nearest([(x, 0, z + 100), (x + 10, 0, z + 110), (x - 10, 0, z + 110)]), 100)
        around = [(x - 200, -20, z - 100), (x + 200, -20, z - 100), (x, -20, z + 200)]
        self.assertEqual((c.nearest(around), c.nearest(around[::-1])), (0, 0))

    def test_blanking_keeps_register_writes(self):
        parts = c.sections(grown(c.city().bytes()))
        geo = bytearray(parts[3])
        layout = c.layouts(geo)[1]
        before = [(op, s, e) for _, op, s, e in c.walk(geo, layout)]
        start = next(s for op, s, e in before if op == 0x80)
        original = bytes(geo)
        self.assertEqual(c.blank(geo, layout, {c.BRICK}), 1)
        self.assertEqual(len(geo), len(original))
        self.assertNotIn(c.BRICK, {t for t, op, _, _ in c.walk(geo, layout) if op >= 0x80})
        self.assertEqual(geo[start:start + 3], b"\0\0\0")
        # A register write in front of a primitive survives.
        small = bytearray(c.sections(PARK)[3])
        place = c.layouts(small)[0]
        _, _, _, _, first, size = c.states(small, place)[1]
        small[place + first:place + first + size] = (b"\x61\x41\0\4\xa1" + struct.pack(">BH3H", 0x90, 3, 0, 1, 2)).ljust(size, b"\0")
        self.assertEqual(c.blank(small, place), 1)
        self.assertEqual(small[place + first:place + first + size], b"\x61\x41\0\4\xa1".ljust(size, b"\0"))

    def test_broken_lists_are_refused(self):
        geo = bytearray(c.sections(PARK)[3])
        place = c.layouts(geo)[0]
        first = place + c.states(geo, place)[1][4]
        for change in (b"\x33", b"\x90\xff\xff"):
            bad = geo[:]
            bad[first:first + len(change)] = change
            with self.assertRaises(g.Unsupported):
                list(c.walk(bad, place))

    def test_repaint_touches_one_picture(self):
        def entry(offset, w, h, form):
            return struct.pack(">IIHH4BfBBBBHBBHH", offset, 0x9999, h, w, 1, 1, 1, 1, 0.0, 0, 0, 0, form, 16, 2, 0, 0, 0)
        head = struct.pack(">HH", 132, 0)
        start = c.pad(bytes(4 + 32 * 132))
        rows = b"".join(entry(len(start) + (32 if n == c.BRICK else 0 if n != c.SKYLINE else 32 + 16384), *(
            (*c.SIZES[n], 8) if n in c.SIZES else (8, 8, 14))) for n in range(132))
        archive = (head + rows).ljust(len(start), b"\0") + bytes(range(32)) + bytes(16384 + 8192)
        out = c.repaint(archive, {c.BRICK: b"\7" * 16384})
        self.assertEqual(out[:4 + 32 * c.BRICK], archive[:4 + 32 * c.BRICK])
        self.assertEqual(out[len(start):len(start) + 32], bytes(range(32)))
        self.assertEqual(out[len(start) + 32:len(start) + 32 + 16384], b"\7" * 16384)
        self.assertEqual(out[len(start) + 32 + 16384:], bytes(8192))
        self.assertEqual(g.unpack("I", out, 4 + 32 * c.BRICK + 4)[0], 0, "palette removed")
        self.assertEqual(out[4 + 32 * c.BRICK + 23], 14)
        with self.assertRaises(g.Unsupported):
            c.repaint(archive, {c.BRICK: b"\7" * 16385})

    def test_hash(self):
        for text, value in ((b"", 0xEF46DB3751D8E999), (b"a", 0xD24EC4F1A98C6E5B), (b"abc", 0x44BC2CF5AD770999)):
            self.assertEqual(c.xxh64(text), value)

    def test_block_compression(self):
        red, blue = (255, 0, 0), (0, 0, 255)
        flat = c.cmpr([[red] * 8 for _ in range(8)])
        self.assertEqual(flat, struct.pack(">HHI", 0xF800, 0xF800, 0) * 4)
        half = c.cmpr([[red] * 2 + [blue] * 2 + [red] * 4 for _ in range(8)])
        self.assertEqual(half[:8], struct.pack(">HHI", 0xF800, 0x001F, 0x05050505))
        for pixels, size in zip(c.pictures().values(), (16384, 8192)):
            self.assertEqual(len(pixels), size)
            for i in range(0, size, 8):     # first colour lower than the second would mean see-through pixels
                a, b, bits = struct.unpack_from(">HHI", pixels, i)
                self.assertTrue(a > b or a == b and not bits)

    def test_larger_pictures(self):
        files = c.pack_files(2)
        self.assertEqual(len(files), 2)
        for name, data in files.items():
            w, h = map(int, name.split("_")[1].split("x"))
            self.assertEqual(struct.unpack_from(">II", data, 16), (2 * w, 2 * h))
            size = struct.unpack_from(">I", data, 33)[0]
            self.assertEqual(len(zlib.decompress(data[41:41 + size])), 2 * h * (6 * w + 1))

    def test_other_parks_are_refused(self):
        with self.assertRaises(g.Unsupported):
            c.build(PARK)
        with self.assertRaises(g.Unsupported):
            c.hide_props(bytes(1000))


@unittest.skipUnless(os.environ.get("MSSB_STADIUM"), "set MSSB_STADIUM to the unpacked stock stadium")
class Real(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.stock = Path(os.environ["MSSB_STADIUM"]).read_bytes()
        cls.new, cls.gone = c.build(cls.stock)

    def failed(self, data, views=False):
        return [title for title, ok, _ in c.verify(self.stock, data, views) if not ok]

    def test_all_checks_pass(self):
        self.assertEqual(self.failed(self.new, True), [])

    def test_collision_and_foreground(self):
        a, b = c.sections(self.stock), c.sections(self.new)
        self.assertEqual((a[2], a[11]), (b[2], b[11]))
        self.assertEqual([i for i in a if a[i] != b[i]], [0, 3, 5])
        old, new = (Counter(f for f in c.faces(g.Stadium(d)) if f[1] in c.PROTECTED | {g.POLE}) for d in (self.stock, self.new))
        self.assertTrue({27, 28, g.POLE} <= {t for _, t, _ in old})
        self.assertEqual(old, new)

    def test_wall_and_its_returns_at_the_poles(self):
        old, new = (c.wall_sides(g.Stadium(d)) for d in (self.stock, self.new))
        self.assertEqual(old, new)
        away = [face for _, face, side in old if side > 0]
        self.assertTrue(away, "the returns are turned away from home")
        for face in away:
            self.assertGreaterEqual(max(abs(p[0]) for p in face), 60)
        self.assertEqual({p[0] > 0 for face in away for p in face}, {False, True}, "one at each pole")

    def test_one_turned_wall_face_is_refused(self):
        park = g.Stadium(self.stock)
        c.check_wall(park)
        drawn = park.models[1].triangles
        at = next(i for i, (t, f) in enumerate(drawn) if t == 27 and all(abs(park.models[1].point(k)[0]) < 60 for k in f)
                  and min(park.models[1].point(k)[1] for k in f) < -3)
        drawn[at] = (27, drawn[at][1][::-1])
        with self.assertRaises(g.Unsupported):
            c.check_wall(park)

    def test_repeatable(self):
        self.assertEqual(c.build(self.stock)[0], self.new)
        self.assertEqual(sha256(self.new).hexdigest(), FIELD_SHA)

    def test_building_twice_is_refused(self):
        with self.assertRaises(g.Unsupported):
            c.build(self.new)

    def test_names_match_rio(self):
        archive = c.sections(self.stock)[5]
        start, end = c.pixel_ranges(archive)[27]
        self.assertEqual("%016x" % c.xxh64(archive[start:end]), "7a9971b6c1cac140")

    def test_the_stock_view_shows_what_the_check_looks_for(self):
        hidden = {(n, t) for n, group in c.TROPICAL.items() for t in group}
        park = g.Stadium(self.stock)
        self.assertTrue(any(hidden & set(c.view(park, camera)) for camera in c.CAMERAS.values()))

    def sabotage(self, change, expected):
        parts = c.sections(self.new)
        change(parts)
        self.assertIn(expected, self.failed(c.join(parts)))

    def test_checks_catch_changes(self):
        def flip(section, at):
            def change(parts):
                body = bytearray(parts[section])
                body[at] ^= 1
                parts[section] = bytes(body)
            return change
        def move_a_corner(section, pick):
            def change(parts):      # still a valid file, so only the comparison can notice it
                surface = pick(g.Stadium(self.new))
                surface.groups[0][0].vertices[0][0] += 1.0
                parts[section] = surface.bytes() + surface.tail
            return change
        self.sabotage(move_a_corner(2, lambda p: p.collision), "collision and sun collision are byte-identical")
        self.sabotage(move_a_corner(11, lambda p: p.sun), "collision and sun collision are byte-identical")
        self.sabotage(flip(4, 100), "only layout, geometry and textures change")
        self.sabotage(flip(5, c.pixel_ranges(c.sections(self.new)[5])[27][0]), "only the two hill pictures are repainted")
        wall = g.Stadium(self.new).models[1]
        point = next(f[0] for t, f in wall.triangles if t == 27)
        self.sabotage(flip(3, wall.array - g.Stadium(self.new).header[3] + 6 * point + 1),
                      "every other drawn triangle is unchanged")

    def test_checks_catch_a_building_on_the_field(self):
        with mock.patch.object(c, "STREET", 90.0):
            new = c.build(self.stock)[0]
        self.assertIn("buildings stand outside the whole park", self.failed(new))

    def test_checks_catch_a_face_that_cuts_in_between_its_corners(self):
        mesh = c.city()
        corners = [c.spot(-60, 150, 20), c.spot(60, 150, 20), c.spot(60, 150, 0), c.spot(-60, 150, 0)]
        mesh.quad(corners, (255, 255, 255), c.HOME)
        with mock.patch.object(c, "city", return_value=mesh):
            new = c.build(self.stock)[0]
        self.assertEqual(self.failed(new), ["buildings stand outside the whole park"])


@unittest.skipUnless(os.environ.get("MSSB_DISC"), "set MSSB_DISC to a clean USA disc")
class Props(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.props = c.load_props(os.environ["MSSB_DISC"])

    def test_command_line(self):
        """With or without --water, the command saves the file that hides sea, boat and palms."""
        for extra in ([], ["--water"]):
            with mock.patch.object(c, "save") as save, redirect_stdout(io.StringIO()):
                c.main(["props", os.environ["MSSB_DISC"], "not-written.bin", *extra])
            save.assert_called_once_with("not-written.bin", c.hide_props(self.props)[0])
            self.assertEqual(sha256(save.call_args[0][1]).hexdigest(), PROPS_SHA)

    def test_only_drawing_changes(self):
        props = self.props
        new, count = c.hide_props(props)
        offsets = g.unpack("19I", props, 0)
        self.assertGreater(count, 0)
        self.assertEqual(len(new), len(props))
        changed = [i for i, (a, b) in enumerate(zip(props, new)) if a != b]
        entries = {max(e for e in range(19) if offsets[e] <= i) for i in changed}
        self.assertEqual(entries, {c.SEA, c.BOAT, c.PALM})
        self.assertTrue(all(new[i] == 0 for i in changed))
        # Nothing is left to draw, and every register write is still there.
        for entry in entries:
            for layout in c.layouts(new, offsets[entry]):
                self.assertFalse([op for _, op, _, _ in c.walk(new, layout) if op >= 0x80])
                writes = [[props[a:b] for _, op, a, b in c.walk(data, layout) if op in (0x61, 0x08)] for data in (props, new)]
                self.assertEqual(*writes)


if __name__ == "__main__":
    unittest.main()
