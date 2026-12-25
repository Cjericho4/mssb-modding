#!/usr/bin/env python3
"""python3 geometry/test_release.py                  synthetic tests, no game needed
MSSB_DISC=disc python3 geometry/test_release.py    also builds and checks real walls in memory"""
from contextlib import redirect_stderr, redirect_stdout
from hashlib import sha256
from pathlib import Path
from unittest import mock
import copy
import io
import json
import os
import tempfile
import unittest

import release as r
import geometry as g
from test_geometry import FLOOR, collision, stadium

PARK = stadium(collision([[(1, FLOOR)]]))
PRESETS = {"tall-left": {"left": 75}, "angled-right": {"right": 65, "bend": 30}, "short-center": {"center": 40}}
# Triangles added and unpacked size, from docs/GEOMETRY_WRITER.md.
KNOWN = {"tall-left": (16, 1478668), "angled-right": (38, 1479244), "short-center": (0, 1477228)}


def wall(**changes):
    return {**r.STOCK_WALL, **changes}


def release(**changes):
    return {"format": "mssb-park-release", "version": 1, "game": "GYQE01-r0", "team": "club_1-A",
            "project": {"format": "mssb-park-design", "version": 1, "name": "My club", "park": "mario-stadium",
                        "designs": {}},
            "rules": {"wall": wall(**changes), "hazards": "stock"}}


def encode(value):
    return json.dumps(value, separators=(",", ":")).encode()


def command(disc, raw):
    """Run the tool on a release file. Returns (exit code, stdout, stderr)."""
    out, err = io.StringIO(), io.StringIO()
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "a.park-release.json"
        path.write_bytes(raw)
        with redirect_stdout(out), redirect_stderr(err):
            code = r.main([disc, str(path)])
    return code, out.getvalue(), err.getvalue()


class Synthetic(unittest.TestCase):
    def test_presets_give_the_studied_keys(self):
        for name, settings in PRESETS.items():
            # Order matters too, because it decides how triangles are split.
            self.assertEqual(list(r.wall_keys(wall(**settings)).items()), list(g.PROFILES[name]["keys"].items()), name)

    def test_separate_sides_combine_unchanged(self):
        keys = r.wall_keys(wall(left=75, right=65, bend=30))
        self.assertEqual(keys, {**g.PROFILES["tall-left"]["keys"], **g.PROFILES["angled-right"]["keys"]})

    def test_shared_runs_are_added(self):
        keys = r.wall_keys(wall(left=60, center=10, right=50, bend=10))
        g.Shape(keys)
        for spot, (rise, inward) in {(3, 0): (2, 0), (3, 1 / 3): (0, 1 / 3), (3, 1): (0, 1), (4, 0): (0, 1),
                                     (5, 0): (0, 1), (5, 0.306): (0, 0.694), (5, 0.569): (1, 1.431),
                                     (5, 1): (1, 0), (6, 1): (0, 0)}.items():
            self.assertAlmostEqual(keys[spot][0], rise, msg=spot)
            self.assertAlmostEqual(keys[spot][1], inward, msg=spot)

    def test_each_limit_is_a_valid_shape(self):
        for settings in ({"left": 80}, {"right": 80}, {"center": 40}, {"bend": 40}, {"left": 41}, {"bend": 1},
                         {"left": 80, "right": 80, "bend": 40}, {"left": 80, "center": 40, "right": 80}):
            g.Shape(r.wall_keys(wall(**settings)))

    def test_too_much_inward_together_is_refused(self):
        with self.assertRaisesRegex(r.ReleaseError, "do not work together"):
            r.analyze(PARK, wall(center=40, bend=30))

    def test_whitespace_is_allowed(self):
        value = release(left=75)
        self.assertEqual(r.parse(json.dumps(value, indent=2).encode() + b"\n"), wall(left=75))

    def test_bad_wall_values_are_refused(self):
        for name, (low, high) in r.LIMITS.items():
            for bad in (True, False, None, "75", 50.0, [], {}, low - 1, high + 1, 10 ** 30):
                with self.assertRaises(r.ReleaseError, msg=(name, bad)):
                    r.parse(encode(release(**{name: bad})))

    def test_bad_fields_are_refused(self):
        cases = [(("format",), "other"), (("version",), 2), (("version",), True), (("version",), 1.0),
                 (("game",), "GYQE01"), (("team",), ""), (("team",), "a" * 81), (("team",), "a b"), (("team",), "a\n"),
                 (("team",), "\u00e9"), (("team",), 5), (("project",), None), (("project", "format"), "other"),
                 (("project", "version"), True), (("project", "name"), " "), (("project", "name"), "a" * 61),
                 (("project", "name"), "a\tb"), (("project", "name"), "\ud800"), (("project", "name"), 1),
                 (("project", "park"), "yoshi-park"), (("project", "park"), []), (("project", "designs"), []),
                 (("project", "designs"), {"mario-turf": 1}), (("rules",), []), (("rules", "wall"), [75, 0, 40, 0]),
                 (("rules", "hazards"), "none"), (("rules", "hazards"), "more"), (("rules", "hazards"), "lots"),
                 (("rules", "hazards"), None), (("rules", "hazards"), {})]
        for path, bad in cases:
            value = release(left=75)
            place = value
            for name in path[:-1]:
                place = place[name]
            place[path[-1]] = bad
            with self.assertRaises(r.ReleaseError, msg=(path, bad)):
                r.parse(encode(value))

    def test_missing_and_extra_fields_are_refused(self):
        good = release(left=75)
        for path in ((), ("project",), ("rules",), ("rules", "wall")):
            names = good
            for name in path:
                names = names[name]
            for change in [None, *names]:
                value = copy.deepcopy(good)
                place = value
                for name in path:
                    place = place[name]
                if change is None:
                    place["extra"] = 1
                else:
                    del place[change]
                with self.assertRaises(r.ReleaseError, msg=(path, change)):
                    r.parse(encode(value))

    def test_stock_wall_is_refused(self):
        with self.assertRaisesRegex(r.ReleaseError, "stock"):
            r.parse(encode(release()))

    def test_damaged_files_are_refused(self):
        good = encode(release(left=75))
        for bad in (b"", b"[]", b"null", good[:-1], good + b"{}", b"\xef\xbb\xbf" + good, good.replace(b"My club", b"\xff"),
                    good.replace(b'"left":75', b'"left":75,"left":75'), good.replace(b":75", b":NaN"),
                    good.replace(b":75", b":Infinity"), b"[" * 200000):
            with self.assertRaises(r.ReleaseError, msg=bad[:40]):
                r.parse(bad)
        with mock.patch.object(r, "MAX_BYTES", len(good) - 1), self.assertRaisesRegex(r.ReleaseError, "32 MB"):
            r.parse(good)

    def test_a_failed_check_stops_everything(self):
        changes = {"collision groups": 1, "collision triangles added": 0, "drawn corners moved": 1}
        with mock.patch.object(g, "edit", return_value=changes):
            with mock.patch.object(g, "verify_edit", return_value=([("walls meet", False, "")], [])):
                with self.assertRaisesRegex(r.ReleaseError, "walls meet"):
                    r.analyze(PARK, wall(left=75))
            with mock.patch.object(g, "verify_edit", return_value=([("walls meet", True, "")], [])):
                with self.assertRaisesRegex(r.ReleaseError, "where the release asks"):
                    r.analyze(PARK, wall(left=75))

    def test_failures_print_no_report(self):
        good = encode(release(left=75))
        load = mock.Mock(return_value=mock.Mock(return_value=(PARK, None)))
        with mock.patch.object(g, "load", load):
            code, out, err = command("disc", encode(release()))
            self.assertEqual((code, out), (1, ""))
            load.assert_not_called()
            code, out, err = command("disc", good)
            self.assertEqual((code, out), (1, ""))
            self.assertIn("stock Mario Stadium", err)
            with mock.patch.object(r, "STOCK", sha256(PARK).hexdigest()):
                self.assertEqual(command("disc", good)[:2], (1, ""), "no outfield wall")
                with mock.patch.object(r, "analyze", side_effect=TypeError):
                    self.assertEqual(command("disc", good)[:2], (1, ""))
        with redirect_stderr(io.StringIO()):
            self.assertEqual(r.main(["disc", "/no/such/release"]), 1)
        with self.assertRaises(SystemExit):
            r.main([])


@unittest.skipUnless(os.environ.get("MSSB_DISC"), "set MSSB_DISC to a clean USA disc")
class Disc(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.disc = os.environ["MSSB_DISC"]
        with r.closing(g.load(cls.disc)) as read:
            cls.data = read(0)[0]

    def test_the_disc_is_the_known_stock_file(self):
        self.assertEqual(sha256(self.data).hexdigest(), r.STOCK)

    def test_presets_match_the_studied_walls(self):
        for name, settings in PRESETS.items():
            with self.subTest(name):
                park = g.Stadium(self.data)
                g.edit(park, g.PROFILES[name]["keys"])
                report = r.analyze(self.data, wall(**settings))
                self.assertEqual(report["geometrySha256"], sha256(park.bytes()).hexdigest())
                counts = report["counts"]
                self.assertEqual((counts["collisionTrianglesAdded"], counts["geometryBytes"]), KNOWN[name])

    def test_combined_walls_pass(self):
        for settings in ({"left": 75, "right": 65, "bend": 30},
                         {"left": 60, "center": 10, "right": 50, "bend": 10}):
            with self.subTest(settings):
                self.assertTrue(r.analyze(self.data, wall(**settings))["validation"]["passed"])

    def test_an_unchanged_park_does_not_pass_as_the_release(self):
        self.assertFalse(r.in_place(g.Stadium(self.data), r.wall_keys(wall(left=75))))

    def test_command_reports_the_exact_file(self):
        raw = json.dumps(release(center=40), indent=1).encode() + b"\n"
        code, out, err = command(self.disc, raw)
        self.assertEqual(code, 0, err)
        report = json.loads(out)
        self.assertEqual(out, json.dumps(report, separators=(",", ":")) + "\n")
        self.assertEqual(report["releaseSha256"], sha256(raw).hexdigest())
        self.assertEqual(report["wall"], wall(center=40))
        self.assertEqual(report["use"], "offline-research-only")


if __name__ == "__main__":
    unittest.main()
