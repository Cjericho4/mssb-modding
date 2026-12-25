#!/usr/bin/env python3
"""python3 tools/stadium/geometry/test_scenery.py                  synthetic tests, no game needed
MSSB_DISC=disc python3 tools/stadium/geometry/test_scenery.py    also builds and sabotages real parks in memory"""
from contextlib import closing
from hashlib import sha256
from unittest import mock
import json
import os
import unittest

import chicago as c
import geometry as g
import release as r
import scenery as s
from test_chicago import FIELD_SHA
from test_geometry import FLOOR, collision, stadium
from test_release import wall

PARK = stadium(collision([[(1, FLOOR)]]))
PARK_SHA = sha256(PARK).hexdigest()
MONSTER = {"left": 75}
MONSTER_SHA = "5e3b3d6c8fe71e675b11add932c3cdcebbd5c3976582e955a7e88c3a13f828e9"    # from docs/PARK_TESTS.md


def passing(title="fine"):
    return [(title, True, "")]


def failing(title):
    return [(title, False, "")]


class Inputs(unittest.TestCase):
    def setUp(self):
        for module, name in ((g, "edit"), (c, "build"), (r, "analyze")):
            patch = mock.patch.object(module, name, side_effect=AssertionError("built from bad input"))
            patch.start()
            self.addCleanup(patch.stop)

    def refused(self, stock, settings, chicago, words):
        with self.assertRaisesRegex(r.ReleaseError, words):
            s.compose(stock, settings, chicago)

    def test_both_writers_expect_the_same_stock_file(self):
        self.assertEqual(c.STOCK, r.STOCK)

    def test_the_switch_must_be_a_bool(self):
        for bad in (0, 1, None, "true", [], 1.0):
            self.refused(PARK, wall(), bad, "Chicago")

    def test_bad_walls_are_refused(self):
        with mock.patch.object(r, "STOCK", PARK_SHA):
            for name, (low, high) in r.LIMITS.items():
                for bad in (True, None, "75", 50.0, [], low - 1, high + 1):
                    self.refused(PARK, wall(**{name: bad}), True, name)
                self.refused(PARK, {k: v for k, v in wall().items() if k != name}, True, "exactly these fields")
            for bad in ({}, None, [40, 0, 40, 0], wall(extra=1)):
                self.refused(PARK, bad, True, "exactly these fields")

    def test_only_the_stock_file_is_accepted(self):
        for chicago in (False, True):
            for settings in (wall(), wall(**MONSTER)):
                self.refused(PARK, settings, chicago, "not the stock")
                self.refused(b"", settings, chicago, "not the stock")
        with mock.patch.object(r, "STOCK", PARK_SHA):
            for bad in (bytearray(PARK), memoryview(PARK), None, "park"):
                self.refused(bad, wall(), False, "as bytes")

    def test_nothing_asked_changes_nothing(self):
        with mock.patch.object(r, "STOCK", PARK_SHA):
            data, report = s.compose(PARK, wall(), False)
        self.assertEqual(data, PARK)
        self.assertIs(report["changed"], False)
        self.assertEqual(report["counts"]["bytesAdded"], 0)
        self.assertEqual(report["aloneSha256"], {"wall": None, "chicago": None})


class Refusals(unittest.TestCase):
    """The writers and checks are replaced, so each result can be made to fail."""

    def compose(self, settings, chicago, **changes):
        report = {"geometrySha256": PARK_SHA, "validation": {"checks": ["fine"]},
                  "counts": {"collisionGroupsChanged": 0, "collisionTrianglesAdded": 0, "drawnCornersMoved": 0}}
        values = {"edit": {}, "city": (PARK, {}), "backdrop": passing(), "walls": (passing(), []), "place": True,
                  "report": report, "limit": len(PARK), **changes}
        with mock.patch.object(r, "STOCK", PARK_SHA), mock.patch.object(c, "LIMIT", values["limit"]), \
                mock.patch.object(g, "edit", return_value=values["edit"]), \
                mock.patch.object(c, "build", return_value=values["city"]), \
                mock.patch.object(c, "verify", return_value=values["backdrop"]), \
                mock.patch.object(g, "verify_edit", return_value=values["walls"]), \
                mock.patch.object(r, "in_place", return_value=values["place"]), \
                mock.patch.object(r, "analyze", return_value=values["report"]):
            return s.compose(PARK, settings, chicago)

    def test_all_passing(self):
        for settings, chicago in ((wall(), True), (wall(**MONSTER), False), (wall(**MONSTER), True)):
            data, report = self.compose(settings, chicago)
            self.assertEqual(data, PARK)
            self.assertEqual((report["wall"], report["chicago"]), (settings, chicago))
            self.assertEqual(json.loads(json.dumps(report)), report)

    def test_any_failed_check_stops_everything(self):
        both, alone = (wall(**MONSTER), True), (wall(), True)
        for settings, changes, words in (
                (alone, {"backdrop": failing("sea is back")}, "sea is back"),
                (both, {"backdrop": failing("sea is back")}, "sea is back"),
                (both, {"walls": (failing("walls meet"), [])}, "walls meet"),
                (both, {"place": False}, "where the settings ask")):
            with self.assertRaisesRegex(s.SceneryError, words):
                self.compose(*settings, **changes)

    def test_a_different_rebuild_is_refused(self):
        report = {"geometrySha256": "0" * 64, "validation": {"checks": []},
                  "counts": {"collisionGroupsChanged": 0, "collisionTrianglesAdded": 0, "drawnCornersMoved": 0}}
        with self.assertRaisesRegex(s.SceneryError, "same bytes"):
            self.compose(wall(**MONSTER), False, report=report)

    def test_the_limit_applies_to_every_kind(self):
        for settings, chicago in ((wall(), True), (wall(**MONSTER), False), (wall(**MONSTER), True)):
            with self.assertRaisesRegex(s.SceneryError, "1 over the limit"):
                self.compose(settings, chicago, limit=len(PARK) - 1)

    def test_what_a_writer_refuses_is_refused(self):
        with mock.patch.object(r, "STOCK", PARK_SHA):
            for settings, chicago in ((wall(), True), (wall(**MONSTER), False), (wall(center=40, bend=30), False)):
                with self.assertRaisesRegex(s.SceneryError, "cannot be built"):
                    s.compose(PARK, settings, chicago)


@unittest.skipUnless(os.environ.get("MSSB_DISC"), "set MSSB_DISC to a clean USA disc")
class Disc(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with closing(g.load(os.environ["MSSB_DISC"])) as read:
            cls.stock = read(0)[0]
        cls.keys = r.wall_keys(wall(**MONSTER))
        cls.walled, cls.city, cls.both = s.build(cls.stock, cls.keys, True)

    def test_backdrop_alone_is_the_known_build(self):
        data, report = s.compose(self.stock, wall(), True)
        self.assertEqual(sha256(data).hexdigest(), FIELD_SHA)
        self.assertEqual(report["stadiumSha256"], FIELD_SHA)

    def test_wall_alone_is_the_known_build(self):
        data, report = s.compose(self.stock, wall(**MONSTER), False)
        self.assertEqual(sha256(data).hexdigest(), MONSTER_SHA)
        self.assertEqual(report["counts"]["collisionTrianglesAdded"], 16)

    def test_green_monster_with_the_backdrop(self):
        data, report = s.compose(self.stock, wall(**MONSTER), True)
        self.assertEqual(data, self.both)
        self.assertEqual(report["aloneSha256"], {"wall": MONSTER_SHA, "chicago": FIELD_SHA})
        self.assertEqual(len(data), len(self.walled) + len(self.city) - len(self.stock), "nothing else grows")
        self.assertEqual(report["counts"]["bytesSpare"], c.LIMIT - len(data))
        self.assertGreaterEqual(report["counts"]["bytesSpare"], 0)
        parts, walls, city, stock = map(c.sections, (data, self.walled, self.city, self.stock))
        self.assertEqual(parts.keys(), stock.keys())
        for i, part in parts.items():
            if i != 3:      # the drawing holds both changes and is compared by the checks
                self.assertEqual(part, walls[i] if i == 2 else city[i] if i in (0, 5) else stock[i], i)

    def test_other_walls_with_the_backdrop(self):
        for settings in ({"right": 65, "bend": 30}, {"center": 40}):
            with self.subTest(settings):
                report = s.compose(self.stock, wall(**settings), True)[1]
                self.assertGreaterEqual(report["counts"]["bytesSpare"], 0)

    def test_the_order_does_not_matter(self):
        park = g.Stadium(self.city)
        g.edit(park, self.keys)
        self.assertEqual(park.bytes(), self.both)

    def test_two_raised_sides_fit_only_without_the_backdrop(self):
        settings = wall(left=75, right=65, bend=30)
        s.build(self.stock, r.wall_keys(settings), False)
        with self.assertRaisesRegex(s.SceneryError, "over the limit"):
            s.compose(self.stock, settings, True)

    def test_the_limit_is_exact(self):
        with mock.patch.object(c, "LIMIT", len(self.both)):
            self.assertEqual(s.build(self.stock, self.keys, True)[2], self.both)
        with mock.patch.object(c, "LIMIT", len(self.both) - 1), self.assertRaisesRegex(s.SceneryError, "1 over the limit"):
            s.build(self.stock, self.keys, True)

    def failed(self, data):
        return [title for title, ok in s.check_both(self.walled, self.city, data, self.keys, views=False) if not ok]

    def test_checks_catch_a_moved_building(self):
        data = bytearray(self.both)
        data[g.Stadium(self.both).models[-1].array + 1] ^= 1
        self.assertIn("the backdrop is identical to the one on its own", self.failed(bytes(data)))

    def test_checks_catch_changed_collision(self):
        parts = c.sections(self.both)
        surface = g.Stadium(self.both).collision
        surface.groups[0][0].vertices[0][0] += 1.0
        parts[2] = surface.bytes() + surface.tail
        self.assertIn("collision is byte-identical to the wall on its own", self.failed(c.join(parts)))

    def test_checks_catch_a_changed_picture(self):
        parts = c.sections(self.both)
        body = bytearray(parts[5])
        body[c.pixel_ranges(body)[27][0]] ^= 1
        parts[5] = bytes(body)
        failed = self.failed(c.join(parts))
        self.assertIn("the backdrop is identical to the one on its own", failed)
        self.assertIn("backdrop added to the wall: only the two hill pictures are repainted", failed)

    def test_checks_catch_a_missing_wall(self):
        self.assertIn("the solid wall stands where the settings ask", self.failed(self.city))

    def test_checks_catch_a_missing_backdrop(self):
        # Asked directly, because chicago.verify expects at least one new face.
        self.assertTrue(s.same_backdrop(self.city, self.both))
        self.assertFalse(s.same_backdrop(self.city, self.walled))


if __name__ == "__main__":
    unittest.main()
