"""Tests for the general wall editor. The disc tests need MSSB_DISC, your clean USA ISO or extracted folder."""
from contextlib import closing
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import mock
import json
import math
import os
import struct
import unittest

import geometry as g
import walls as w

DISC = os.environ.get("MSSB_DISC")
PARKS = w.parks()
EDITABLE = [p for p in PARKS.values() if p.editable]
# Every park file with a wall that can change, the night file too.
FILES = {**{p.slug: p for p in EDITABLE}, **{p.slug + " at night": p.night for p in EDITABLE if p.night}}

# Found by trying random walls: fine by day, but a drawn piece of the night park folds over.
ONLY_AT_NIGHT = [{0: (8.62, 0.0), 1: (8.75, 0.0), 2: (7.69, 4.0), 3: (7.28, 5.82), 4: (7.22, 3.98), 5: (8.54, 4.27), 7: (9.52, 4.65),
                  8: (9.3, 6.01), 10: (10.12, 4.25), 11: (10.86, 6.23), 13: (10.29, 0.0)}]


def difference(day, night, within=1e-3):
    """Why two answers of Rays.hit, (surface type, place or None), do not agree. None when they do. Two misses agree."""
    if (day[1] is None) != (night[1] is None):
        return "only the %s ray missed" % ("day" if day[1] is None else "night")
    if day[0] != night[0]:
        return "surface type %d by day, %d at night" % (day[0], night[0])
    if day[1] is not None and math.dist(day[1], night[1]) > within:
        return "%.4f units apart" % math.dist(day[1], night[1])
    return None


def raw(**changes):
    value = {"format": w.FORMAT, "version": 1, "game": "GYQE01-r0", "park": "wario-palace", "name": "Test",
             "points": [{"point": 1, "top": 7, "in": 1.5}]}
    value.update(changes)
    return json.dumps(value).encode()


class Data(unittest.TestCase):
    def test_every_park_is_listed(self):
        self.assertEqual(sorted((p.stadium, p.slot) for p in PARKS.values()),
                         [(0, 0), (1, 3), (2, 6), (3, 9), (4, 12), (5, 15), (6, 18)])
        self.assertEqual([p.slug for p in PARKS.values() if not p.editable], ["toy-field"])
        self.assertTrue(all(len(p.sha256) == 64 and p.why for p in PARKS.values()))

    def test_lines_and_points(self):
        for park in EDITABLE:
            with self.subTest(park.slug):
                self.assertEqual(len(park.tops), len(park.line) - 1)
                self.assertEqual(len(park.caps), len(park.line) - 1)
                angles = [p.angle for p in park.points]
                self.assertEqual(angles, sorted(angles))
                self.assertEqual(len({p.label for p in park.points}), len(park.points))
                for p in park.points:
                    self.assertTrue(p.low - 1e-6 <= p.top <= p.high + 1e-6 and p.out <= 0 <= p.near, p.label)
                    self.assertTrue(p.why["top"] and p.why["in"], p.label)
                    self.assertNotIn(p.run, park.fixed)

    def test_examples_stay_inside_the_limits(self):
        for park in EDITABLE:
            self.assertGreaterEqual(len(park.examples), 2)
            for name in park.examples:
                with self.subTest(park=park.slug, name=name):
                    changes = w.example(park, name)
                    self.assertEqual(w.problems(park, changes), [])
                    self.assertTrue(any(w.changed(park.points[i], *v) for i, v in changes.items()))
        with self.assertRaisesRegex(w.WallError, "no example"):
            w.example(EDITABLE[0], "Moon wall")


class Difference(unittest.TestCase):
    def test_two_rays(self):
        here, there = (2, (1.0, -2.0, 90.0)), (2, (1.0, -2.0, 90.5))
        self.assertIsNone(difference((0, None), (0, None)))
        self.assertIsNone(difference(here, (2, (1.0, -2.0, 90.0005))))
        self.assertEqual(difference(here, (0, None)), "only the night ray missed")
        self.assertEqual(difference((0, None), here), "only the day ray missed")
        # A miss is not a hit at home plate.
        self.assertEqual(difference((0, None), (0, (0.0, 0.0, 0.0))), "only the day ray missed")
        self.assertEqual(difference(here, (3, here[1])), "surface type 2 by day, 3 at night")
        self.assertEqual(difference(here, there), "0.5000 units apart")


class Design(unittest.TestCase):
    def test_round_trip(self):
        park, name, changes = w.parse(raw())
        self.assertEqual((park.slug, name, changes), ("wario-palace", "Test", {1: (7.0, 1.5)}))
        again = w.parse(w.design(park, name, {**changes, 0: (5.0, 0.0)}))
        self.assertEqual(again[2], changes)     # a point at its stock place is left out

    def test_damaged_designs(self):
        point = {"point": 1, "top": 7, "in": 0}
        for bad, why in ((b"\xff", "UTF-8"), (b"[]", "exactly"), (raw(format="x"), "version 1"), (raw(version=True), "version 1"),
                         (raw(game="GYQP01"), "different game"), (raw(park="moon"), "does not know"), (raw(park=[]), "does not know"),
                         (raw(name=""), "name"), (raw(name="a\nb"), "name"), (raw(name="x" * 61), "name"), (raw(points={}), "list"),
                         (raw(points=[point, point]), "listed twice"), (raw(points=[{**point, "point": 99}]), "no point"),
                         (raw(points=[{**point, "point": -1}]), "no point"), (raw(points=[{**point, "point": True}]), "exactly"),
                         (raw(points=[{**point, "top": "7"}]), "number"), (raw(points=[{"point": 1, "top": 7}]), "exactly"),
                         (raw().replace(b"1.5", b"NaN"), "number"), (raw().replace(b"1.5", b"1e999"), "number"),
                         (raw().replace(b'"in": 1.5', b'"in": 1.5, "in": 2'), "repeated"), (b" " * (w.MAX_BYTES + 1), "1 MB")):
            with self.subTest(why=why, bad=bad[:80]), self.assertRaisesRegex(w.WallError, why):
                w.parse(bad)

    def test_words(self):
        park = PARKS["yoshi-park"]
        self.assertEqual(w.asked(park, ["4:top=8", "4:in=2.5", "0:top=5"]), {4: (8.0, 2.5), 0: (5.0, 0.0)})
        self.assertEqual(w.asked(park, ["Taller", "fence"]), w.example(park, "Taller fence"))
        for bad in (["99:top=5"], ["1:up=5"], ["1:top=high"]):
            with self.assertRaises(w.WallError):
                w.asked(park, bad)


class Limits(unittest.TestCase):
    def refuse(self, slug, changes, why):
        found = w.problems(PARKS[slug], changes)
        self.assertTrue(found and why in " ".join(found), found)

    def test_each_reason_names_the_place(self):
        for park in EDITABLE:
            for p in park.points:
                for top, inward in ((p.high + 1, 0), (p.low - 1, 0), (p.top, p.near + 1), (p.top, p.out - 1)):
                    found = w.problems(park, {p.number: (top, inward)})
                    self.assertTrue(found and p.label in found[0], (park.slug, p.label, top, inward))
        self.assertEqual(w.problems(PARKS["mario-stadium"], {}), [])

    def test_park_rules(self):
        self.refuse("mario-stadium", {1: (4, 1)}, "foul pole")
        self.refuse("yoshi-park", {2: (3.2, 4), 3: (3.2, 4)}, "Piranha Plant")
        self.refuse("bowser-castle", {1: (9, 0), 2: (9, 0)}, "Thwomp")
        self.refuse("peach-garden", {1: (7, 4.5)}, "note block")
        self.refuse("peach-garden", {3: (7, 1)}, "castle tower")
        self.refuse("dk-jungle", {1: (8, 0)}, "log dam")
        self.refuse("toy-field", {}, "scoring pads")
        self.refuse("wario-palace", {4: (5, -1)}, "cannot move away")

    def test_waiting_outfielder(self):
        park = PARKS["mario-stadium"]
        with mock.patch.object(w, "STARTS", ((0.0, 92.0),)):
            self.refuse("mario-stadium", {7: (4, 6), 8: (4, 6), 9: (4, 6)}, "waiting outfielder")
            self.assertEqual(w.problems(park, {7: (4, 1), 8: (4, 1), 9: (4, 1)}), [])


class Shapes(unittest.TestCase):
    def test_straight_between_points(self):
        park = PARKS["mario-stadium"]
        shape = w.Shape(park, {8: (6.0, 4.0)})
        middle, side = shape.at(4, 0.5), shape.at(4, 0.25)
        self.assertAlmostEqual(middle[0], 2.0)
        self.assertAlmostEqual(math.hypot(*middle[1:]), 4.0)
        self.assertTrue(all(abs(a - b / 2) < 1e-9 for a, b in zip(side, middle)))
        self.assertEqual(shape.bends(), [(4, 0.5)])
        self.assertEqual(w.Shape(park, {}).bends(), [])

    def test_corners_that_follow(self):
        park = PARKS["dk-jungle"]       # the dam's inner corners have no points of their own
        shape = w.Shape(park, {1: (6.83, 2.0), 2: (6.83, 2.0)})
        for corner in (4, 5, 6):
            self.assertAlmostEqual(math.hypot(*shape.at(corner, 0)[1:]), 2.0, places=1)
        park = PARKS["wario-palace"]    # two corners that move as one
        shape = w.Shape(park, {2: (6.0, 2.0)})
        self.assertAlmostEqual(math.hypot(*shape.at(5, 0)[1:]), 2.0)
        self.assertAlmostEqual(math.hypot(*shape.at(6, 0)[1:]), 2.0)

    def test_buildings_stay(self):
        for slug in ("bowser-castle", "peach-garden"):
            park = PARKS[slug]
            shape = w.Shape(park, {p.number: (p.high, p.near) for p in park.points})
            for run in park.fixed:
                self.assertEqual(shape.at(run, 0.5), (0.0, 0.0, 0.0))

    def test_where_the_wall_is_expected(self):
        park = PARKS["mario-stadium"]
        r, top, run, t = w.expected(w.Shape(park, {7: (4, 5), 8: (4, 5), 9: (4, 5)}).corners(), 0.0)
        self.assertAlmostEqual(r, 95.04, places=1)
        self.assertEqual((top, run), (4.0, 4))


@unittest.skipUnless(DISC, "set MSSB_DISC to a clean USA game")
class Disc(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with closing(g.load(DISC)) as read:
            cls.stock = {slug: read(p.slot)[0] for slug, p in {**PARKS, **FILES}.items()}

    def edited(self, slug, step=3.0):
        """A stock file, a good edit, and what the checks say about any other bytes."""
        park = FILES[slug]
        changes = w.example(park, next(iter(park.examples)))
        stadium = g.Stadium(self.stock[slug])
        w.edit(stadium, park, changes)
        return park, changes, stadium, lambda data: {t for t, ok, _ in w.verify(self.stock[slug], data, park, changes, step)[0]
                                                     if not ok}

    def test_no_change_gives_the_same_bytes(self):
        for slug, park in {**PARKS, **FILES}.items():
            with self.subTest(slug):
                stadium = g.Stadium(self.stock[slug])
                self.assertEqual(stadium.bytes(), self.stock[slug])
                if park.editable:
                    w.edit(stadium, park, {})
                    self.assertEqual(stadium.bytes(), self.stock[slug])

    def test_examples_build(self):
        for slug, park in FILES.items():
            for name in park.examples:
                with self.subTest(park=slug, name=name):
                    new, report = w.build(self.stock[slug], park, w.example(park, name))
                    self.assertTrue(report["validation"]["passed"] and new != self.stock[slug])
                    self.assertLessEqual(len(new), w.MAX_STADIUM)
        self.assertEqual(new, w.build(self.stock[slug], park, w.example(park, name))[0])

    def test_night_gets_the_same_wall(self):
        park = PARKS["mario-stadium"]
        self.assertEqual([p.slug for p in EDITABLE if p.night], [park.slug])
        read = {0: self.stock[park.slug], 1: self.stock[park.slug + " at night"]}
        changes = w.example(park, "Tall left field")
        files, report = w.build_files(read.get, park, changes)
        self.assertEqual([p.slot for p, _ in files], [0, 1])
        self.assertEqual(report["wall"], report["night"]["wall"])
        self.assertNotEqual(report["stadiumSha256"], report["night"]["stadiumSha256"])
        self.assertEqual(report["validation"], report["night"]["validation"])
        # The solid wall is the same in both, seen from home.
        rays = [g.Rays(g.Stadium(data).collision) for _, data in files]
        hit = missed = 0
        for angle in range(-44, 45, 4):
            a = math.radians(angle)
            # Past the tall part, a ball at 6 flies on and meets what stands behind, which differs at night.
            for h in (0.5, 3.5, 6.0) if angle <= -14 else (0.5, 3.5):
                day, night = (r.hit((0, -h, 0), (200 * math.sin(a), -h, 200 * math.cos(a))) for r in rays)
                self.assertIsNone(difference(day, night), "at %d degrees, height %.1f" % (angle, h))
                hit, missed = hit + (day[1] is not None), missed + (day[1] is None)
        self.assertEqual((hit, missed), (52, 2))      # at -20 and -16 degrees the top slopes down below 6
        # One park has one file, and a report without a night part.
        files, report = w.build_files({9: self.stock["yoshi-park"]}.get, PARKS["yoshi-park"], w.example(PARKS["yoshi-park"], "Taller fence"))
        self.assertEqual((len(files), "night" in report), (1, False))

    def test_a_wall_that_fails_only_at_night_is_refused(self):
        park = PARKS["mario-stadium"]
        read = {0: self.stock[park.slug], 1: self.stock[park.slug + " at night"]}
        with self.assertRaisesRegex(w.WallError, "^At night: .*does not have the stock Mario Stadium at night"):
            w.build_files({**read, 1: read[0]}.get, park, w.example(park, "Tall left field"))
        for changes in ONLY_AT_NIGHT:
            w.build(read[0], park, changes)
            with self.assertRaisesRegex(w.WallError, "^At night: The change is too sharp"):
                w.build_files(read.get, park, changes)

    def test_agrees_with_the_older_mario_writer(self):
        park, probes = PARKS["mario-stadium"], []
        old = g.Stadium(self.stock[park.slug])
        g.edit(old, g.PROFILES["tall-left"]["keys"])
        new = g.Stadium(self.stock[park.slug])
        w.edit(new, park, w.example(park, "Tall left field"))
        for stadium in (old, new):
            rays = g.Rays(stadium.collision)
            probes.append([rays.hit((0, -h, 0), (200 * math.sin(a), -h, 200 * math.cos(a)))
                           for h in (0.5, 5.0) for a in (-0.9, -0.75, -0.6, -0.5, -0.4, 0, 0.6)])
        for a, b in zip(*probes):
            self.assertEqual(a[0], b[0])
            if a[1]:
                self.assertLess(math.dist(a[1], b[1]), 0.02)

    def test_broken_parks_are_caught(self):
        meets, ground = "fielders and balls meet the drawn wall at every angle", "ground and surface types away from the wall are unchanged"
        for slug in FILES:
            stock = self.stock[slug]
            with self.subTest(slug):
                park, changes, good, failed = self.edited(slug)
                data = good.bytes()
                self.assertEqual(failed(data), set())

                only = g.Stadium(data)                      # the solid wall moved, the drawing did not
                for a, b in zip(only.models, g.Stadium(stock).models):
                    a.raw = b.raw
                self.assertIn(meets, failed(only.bytes()))

                only = g.Stadium(stock)                     # the drawing moved, the solid wall did not
                for a, b in zip(only.models, good.models):
                    a.raw = b.raw
                self.assertIn(meets, failed(only.bytes()))

                bad = g.Stadium(data)                       # a box that does not fit its triangles
                bad.collision.boxes[0][4] += 1.0
                self.assertIn("every box fits its triangles", failed(bad.bytes()))

                bad = g.Stadium(data)                       # ground where a home run should land on structure
                for group in bad.collision.groups:
                    for p in group:
                        for v in p.vertices:
                            if v[3] == g.STRUCTURE:
                                v[3] = g.GRASS
                self.assertIn(meets, failed(bad.bytes()))

                bad = g.Stadium(data)                       # an infield that changed its surface
                for group in bad.collision.groups:
                    for p in group:
                        for v in p.vertices:
                            if math.hypot(v[0], v[2]) < 45 and v[3] & 0x7F in w.GROUND:
                                v[3] = g.WALL
                self.assertIn(ground, failed(bad.bytes()))

                bad = bytearray(data)                       # one changed picture byte
                at = struct.unpack_from(">16I", data)[5] + 0x4000
                bad[at] ^= 1
                self.assertIn("pictures, colours, lists and layout are identical", failed(bytes(bad)))

    def test_refusals(self):
        mario, wario = PARKS["mario-stadium"], PARKS["wario-palace"]
        with self.assertRaisesRegex(w.WallError, "does not have the stock"):
            w.build(self.stock["wario-palace"], mario, {1: (6.0, 0.0)})
        with self.assertRaisesRegex(w.WallError, "nothing to build"):
            w.build(self.stock["wario-palace"], wario, {1: (5.0, 0.0)})
        with self.assertRaisesRegex(w.WallError, "too sharp"):
            w.build(self.stock["mario-stadium"], mario, {9: (12.0, 8.0)})
        with self.assertRaisesRegex(w.WallError, "does not have"):
            w.edit(g.Stadium(self.stock["yoshi-park"]), wario, {1: (7.0, 0.0)})

    def test_disc_plan_for_every_park(self):
        """Which bytes of the disc would change. Nothing is written."""
        import disc_writer
        disc = disc_writer._open(Path(DISC))
        self.addCleanup(disc.close)
        times = {0: 1, 3: 1, 6: 3, 9: 2, 12: 2, 15: 3, 18: 3}
        for slug, park in PARKS.items():
            with self.subTest(slug):
                grown = self.stock[slug] + bytes(32)
                changes = disc_writer._plan(disc, grown, None, park)[0]
                names = [c.name for c in changes]
                self.assertEqual(names.count("main.dol stadium size"), times[park.slot])
                self.assertEqual({n for n in names if n != "main.dol stadium size"},
                                 {park.name, "game module stadium size", "challenge module stadium size"})
                self.assertEqual([len(c.old) for c in changes], [len(c.new) for c in changes])
        # Day and night together: two files and two sizes, but each module only once.
        park = PARKS["mario-stadium"]
        day, night = (self.stock[slug] + bytes(32) for slug in ("mario-stadium", "mario-stadium at night"))
        changes, images, least = disc_writer._plan(disc, day, None, None, [(park.night, night)])
        self.assertEqual(sorted(c.name for c in changes), [
            "Mario Stadium", "Mario Stadium at night", "challenge module stadium size", "game module stadium size",
            "main.dol stadium size", "main.dol stadium size"])
        self.assertEqual(len(least), 2)
        for name, count in disc_writer.COPIES.items():
            for data in (day, night):
                size = struct.pack(">I", 0x40000000 | len(data))
                self.assertGreaterEqual(images[name].count(size), count)

    def test_command_line(self):
        with TemporaryDirectory() as folder:
            path = Path(folder) / "x.park-walls.json"
            path.write_bytes(raw())
            with mock.patch("builtins.print") as out:
                self.assertEqual(w.main(["check", DISC, str(path)]), 0)
                self.assertEqual(json.loads(out.call_args[0][0])["park"], "wario-palace")
                self.assertEqual(w.main(["check", DISC, "--park", "mario-stadium", "1:in=2"]), 1)
                self.assertEqual(w.main(["show", "dk-jungle"]), 0)
                self.assertEqual(w.main(["parks"]), 0)
            self.assertEqual(list(Path(folder).iterdir()), [path])


if __name__ == "__main__":
    unittest.main()
