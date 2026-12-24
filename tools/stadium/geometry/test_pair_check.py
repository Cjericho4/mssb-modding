#!/usr/bin/env python3
"""python3 geometry/test_pair_check.py                    synthetic tests, no game needed
MSSB_DISC=game.iso python3 geometry/test_pair_check.py    also inspects a real clean ISO"""
from contextlib import redirect_stderr, redirect_stdout
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace
from unittest import mock
import io
import json
import os
import re
import struct
import tempfile
import unittest

import geometry as g
import pair_check as p
import release as r
from test_geometry import FLOOR, collision, stadium

import disc as dm       # geometry.py puts its folder on the path

FIELD = collision([[(1, FLOOR)]])
PARK = stadium(FIELD)
ISO = bytes(range(256)) * 64
SHA = sha256(ISO).hexdigest()
DESC = (0x40B, 0x40000000 | len(PARK), 0x1000, 0x800)


def report(**changes):
    """A report of one park file."""
    return {**p.fixed("yoshi-park"), "isoSha256": "a" * 64, "isoBytes": 9000, "stadiumSha256": "b" * 64, "stadiumBytes": 900,
            "collisionSha256": "c" * 64, "collisionBytes": 90, **changes}


def mario(**changes):
    """A report of the park with a second file for night games."""
    return {**report(), **p.fixed("mario-stadium"), "nightStadiumSha256": "d" * 64, "nightStadiumBytes": 800,
            "nightCollisionSha256": "e" * 64, "nightCollisionBytes": 80, **changes}


NIGHT_PARK = PARK + bytes(32)
NIGHT_DESC = (0x40B, 0x40000000 | len(NIGHT_PARK), 0x2000, 0x900)


def fake_disc(boot=b"GYQE01\0\0", counts=p.COPIES, desc=DESC, dark=None):
    """Modules with the size entry in a data section, plus one in code that must not be counted."""
    entry, night, images = struct.pack(">4I", *desc), struct.pack(">4I", *NIGHT_DESC), []
    for name, count in counts.items():
        data = entry + bytes(16) + entry * count + night * (p.COPIES[name] if dark is None else dark[name]) + bytes(16)
        sections = [(1, 16, len(data) - 16, False)]
        images.append(SimpleNamespace(name=name, data=bytearray(data), data_sections=lambda s=sections: s))
    return SimpleNamespace(boot=boot, images=lambda: images, close=mock.Mock())


class Inspect(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)
        self.path = self.folder / "private-name.iso"
        self.path.write_bytes(ISO)
        self.day = PARK, DESC
        self.read = mock.Mock(side_effect=lambda slot: (NIGHT_PARK, NIGHT_DESC) if slot == 1 else self.day)
        self.disc = fake_disc()
        for where, name, new in ((g, "load", mock.Mock(return_value=self.read)),
                                 (dm, "Disc", mock.Mock(side_effect=lambda path: self.disc))):
            patch = mock.patch.object(where, name, new)
            patch.start()
            self.addCleanup(patch.stop)

    def inspect(self, sha=SHA, size=len(ISO), path=None):
        return p.inspect_copy(path or self.path, sha, size)

    def refuse(self, words, **settings):
        with self.assertRaisesRegex(ValueError, words) as caught:
            self.inspect(**settings)
        self.assertNotIn("private-name", str(caught.exception))
        self.assertNotIn(str(self.folder), str(caught.exception))

    def test_report_holds_the_real_hashes(self):
        value = self.inspect()
        self.assertEqual(value, {**p.FIXED, "version": 2, "descriptorCopies": 10, "isoSha256": SHA, "isoBytes": len(ISO),
                                 "stadiumSha256": sha256(PARK).hexdigest(), "stadiumBytes": len(PARK),
                                 "collisionSha256": sha256(p.collision(PARK)).hexdigest(),
                                 "collisionBytes": len(p.collision(PARK)),
                                 "nightStadiumSha256": sha256(NIGHT_PARK).hexdigest(), "nightStadiumBytes": len(NIGHT_PARK),
                                 "nightCollisionSha256": sha256(p.collision(NIGHT_PARK)).hexdigest(),
                                 "nightCollisionBytes": len(p.collision(NIGHT_PARK))})
        self.assertEqual((value["approval"], value["use"]), ("none", "offline-research-only"))
        self.assertNotIn("private-name", json.dumps(value))
        self.assertEqual([c.args for c in self.read.call_args_list], [(0,), (1,)])
        self.assertEqual((self.read.close.call_count, self.disc.close.call_count), (2, 2))

    def test_collision_is_section_two(self):
        self.assertEqual(p.collision(PARK), FIELD + bytes(-len(FIELD) % 32))

    def test_wrong_contents_are_refused_before_the_park_is_read(self):
        for changed in (b"\1" + ISO[1:], ISO[:-1] + b"\0"):
            self.path.write_bytes(changed)
            self.refuse("expected SHA-256")
        self.path.write_bytes(ISO)
        self.refuse("expected SHA-256", sha="0" * 64)
        g.load.assert_not_called()

    def test_wrong_length_is_refused(self):
        for changed in (ISO + b"\0", ISO[:-1], b""):
            self.path.write_bytes(changed)
            self.refuse("bytes, expected", sha=sha256(changed).hexdigest())
        with self.assertRaisesRegex(ValueError, str(p.DISC_BYTES)):
            p.inspect_copy(self.path, SHA)

    def test_bad_expected_values_are_refused(self):
        for bad in ("", "a" * 63, "a" * 65, SHA.upper(), "g" * 64, SHA + "\n", None, 1, SHA.encode()):
            self.refuse("64 lowercase hex", sha=bad)
        for bad in (True, 0, -1, 1.0, "1", None):
            self.refuse("whole number", size=bad)

    def test_only_a_regular_file_is_accepted(self):
        self.refuse("not a folder", path=self.folder)
        self.refuse("could not be read", path=self.folder / "private-name-missing.iso")

    def test_reader_errors_do_not_show_the_path(self):
        for error in (SystemExit("%s is not a disc" % self.path), g.Unsupported(str(self.path)), OSError(str(self.path)),
                      struct.error("short"), KeyError(str(self.path)), IndexError()):
            self.read.side_effect = error
            self.refuse("could not be read")

    def test_damaged_parks_are_refused(self):
        roots = list(struct.unpack_from(">16I", PARK))
        for at, value in ((2, 0), (2, roots[1]), (2, roots[3] + 4), (0, 0x20), (5, len(PARK)), (9, 0x40)):
            changed = roots[:]
            changed[at] = value
            self.day = struct.pack(">16I", *changed) + PARK[0x40:], DESC
            self.refuse("section offsets")
        self.day = b"", (0, 0, 0, 0)
        self.refuse("too short")
        self.day = PARK, (DESC[0], DESC[1] + 1, *DESC[2:])
        self.refuse("size entry")

    def test_every_module_must_point_to_the_same_park(self):
        for name, count in p.COPIES.items():
            for wrong in {count + 1, max(count - 1, 0)} - {count}:
                self.disc = fake_disc(counts={**p.COPIES, name: wrong})
                self.refuse("same park file")
                self.disc = fake_disc(dark={**p.COPIES, name: wrong})      # a forgotten copy of the night entry
                self.refuse("same park file")
        self.disc = fake_disc(desc=(*DESC[:3], DESC[3] + 1))
        self.refuse("same park file")

    def test_other_versions_are_refused(self):
        for boot in (b"GYQE01\0\1", b"GYQE01\1\0", b"GYQP01\0\0"):
            self.disc = fake_disc(boot=boot)
            self.refuse("first USA version")

    def test_a_change_during_the_check_is_refused(self):
        def change(slot):
            os.utime(self.path, (1, 1))
            return (NIGHT_PARK, NIGHT_DESC) if slot == 1 else (PARK, DESC)
        self.read.side_effect = change
        self.refuse("changed during")

    def test_a_file_replaced_during_the_check_is_refused(self):
        def change(slot):
            info = os.stat(self.path)
            other = self.folder / "other"
            other.write_bytes(ISO)
            os.utime(other, ns=(info.st_atime_ns, info.st_mtime_ns))
            os.replace(other, self.path)
            return (NIGHT_PARK, NIGHT_DESC) if slot == 1 else (PARK, DESC)
        self.read.side_effect = change
        self.refuse("changed during")

    def test_command_output(self):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            self.assertEqual(p.main(["inspect", str(self.path), SHA, str(len(ISO))]), 0)
            self.assertEqual(p.main(["inspect", str(self.path), "0" * 64, str(len(ISO))]), 1)
            for bad in (["-1"], ["other-park"], ["5", "6"], ["yoshi-park", str(len(ISO))], ["-1", "yoshi-park"]):
                self.assertEqual(p.main(["inspect", str(self.path), SHA, *bad]), 1, bad)
        self.assertEqual(out.getvalue(), json.dumps(self.inspect(), separators=(",", ":")) + "\n")
        self.assertEqual(err.getvalue().count("Refused:"), 6)
        self.assertNotIn("private-name", out.getvalue() + err.getvalue())

    def test_command_can_name_another_park(self):
        self.disc, out = fake_disc(counts={name: 2 * n for name, n in p.COPIES.items()}), io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(p.main(["inspect", str(self.path), SHA, str(len(ISO)), "yoshi-park"]), 0)
        self.assertEqual((json.loads(out.getvalue())["park"], json.loads(out.getvalue())["descriptorCopies"]),
                         ("yoshi-park", 2 * sum(p.COPIES.values())))
        self.read.assert_called_once_with(9)

    def test_parks_match_the_editor_and_the_wall_tool(self):
        catalog = Path(p.__file__).resolve().parents[1].joinpath("src/catalog.rs").read_text(encoding="utf-8")
        ids = re.findall(r'(?m)^    Park \{\n\s+id: "([^"]+)",\n\s+name: "([^"]+)",\n\s+stadium: (\d+),', catalog)
        files = re.findall('"([^"]+)"', re.search(r"pub const FILES: .*?= \[(.*?)\];", catalog, re.S)[1])
        self.assertEqual(len(files), 3 * len(ids))
        self.assertEqual(p.PARKS, {park: (3 * int(at), files[3 * int(at):3 * int(at) + 3].count(name))
                                   for park, name, at in ids})
        walls = json.loads(Path(p.__file__).with_name("parks.json").read_text(encoding="utf-8"))["parks"]
        self.assertEqual({w["slug"]: w["slot"] for w in walls}, {park: slot for park, (slot, _) in p.PARKS.items()})
        self.assertEqual({w["slug"]: w["night"]["slot"] for w in walls if "night" in w}, p.NIGHT)


class Compare(unittest.TestCase):
    def test_a_match_is_not_an_approval(self):
        value = p.compare(report(), report())
        self.assertIs(value["match"], True)
        self.assertEqual((value["approval"], value["onlinePlay"], value["proof"], value["use"]),
                         ("none", "not-authorized", "matching-reports-only", "offline-research-only"))
        self.assertEqual({k: value[k] for k in p.HASHES + p.SIZES}, {k: report()[k] for k in p.HASHES + p.SIZES})

    def test_night_is_part_of_the_match(self):
        value = p.compare(mario(), mario())
        self.assertEqual([value[k] for k in p.NIGHT_HASHES + p.NIGHT_SIZES], ["d" * 64, "e" * 64, 800, 80])
        self.assertNotIn("nightStadiumSha256", p.compare(report(), report()))
        for key in p.NIGHT_HASHES + p.NIGHT_SIZES:
            other = mario(**{key: "f" * 64 if key in p.NIGHT_HASHES else mario()[key] + 1})
            with self.assertRaisesRegex(ValueError, "differ: %s$" % key):
                p.compare(mario(), other)
            for value in (None, "", 0, True):
                with self.assertRaisesRegex(ValueError, "second"):
                    p.compare(mario(), mario(**{key: value}))
            with self.assertRaisesRegex(ValueError, "missing or extra"):
                p.compare(mario(), {k: v for k, v in mario().items() if k != key})
        with self.assertRaisesRegex(ValueError, "impossible sizes"):
            p.compare(mario(), mario(nightCollisionBytes=800))
        with self.assertRaisesRegex(ValueError, "differ: park"):
            p.compare(mario(), report())

    def test_reports_from_before_the_night_wall_say_what_to_do(self):
        old = {**report(), **p.FIXED}
        for pair, name in (((old, mario()), "first"), ((mario(), old), "second"), ((old, old), "first")):
            with self.assertRaisesRegex(ValueError, "the %s report is from an older version.*Build that copy again" % name):
                p.compare(*pair)
        # Other parks have one file, so their older reports stay good.
        self.assertEqual(report()["version"], 1)
        with self.assertRaisesRegex(ValueError, "unsupported version"):
            p.compare(report(), report(version=2))

    def test_each_difference_is_named(self):
        for key in p.HASHES + p.SIZES:
            other = report(**{key: "d" * 64 if key in p.HASHES else report()[key] + 1})
            for pair in ((report(), other), (other, report())):
                with self.assertRaisesRegex(ValueError, "differ: %s$" % key):
                    p.compare(*pair)

    def refuse(self, bad):
        for pair, name in (((bad, report()), "first"), ((report(), bad), "second"), ((bad, bad), "first")):
            with self.assertRaisesRegex(ValueError, name, msg=bad):
                p.compare(*pair)

    def test_malformed_reports_are_refused(self):
        for bad in (None, [], "", 1, {}, list(report().items()), report(extra=1), p.compare(report(), report())):
            self.refuse(bad)
        for key in report():
            self.refuse({k: v for k, v in report().items() if k != key})
            for value in (None, [], {}, True, 1.0, "", "other", -1, 0):
                self.refuse(report(**{key: value}))
        for key in p.HASHES:
            for value in ("A" * 64, "a" * 63, "a" * 64 + "\n", "g" * 64):
                self.refuse(report(**{key: value}))

    def test_impossible_sizes_are_refused(self):
        for changes in ({"isoBytes": 900}, {"stadiumBytes": 90}, {"collisionBytes": 9001}):
            self.refuse(report(**changes))

    def test_a_report_cannot_claim_approval(self):
        self.refuse(report(approval="approved"))
        self.refuse(report(use="online"))

    def command(self, first, second):
        out, err = io.StringIO(), io.StringIO()
        with tempfile.TemporaryDirectory() as folder:
            paths = [Path(folder) / name for name in ("one.json", "two.json")]
            for path, raw in zip(paths, (first, second)):
                path.write_bytes(raw)
            with redirect_stdout(out), redirect_stderr(err):
                code = p.main(["compare", *map(str, paths)])
            self.assertNotIn(folder, out.getvalue() + err.getvalue())
        return code, out.getvalue(), err.getvalue()

    def test_command(self):
        good = json.dumps(report()).encode()
        code, out, err = self.command(good, good + b"\n")
        self.assertEqual((code, json.loads(out), err), (0, p.compare(report(), report()), ""))
        for bad in (json.dumps(report(isoSha256="d" * 64)).encode(), b"", b"[]", good[:-1], good + b"{}", b"\xff",
                    b"\xef\xbb\xbf" + good, good.replace(b'"version": 1', b'"version": 1, "version": 1'),
                    good.replace(b": 9000", b": NaN"), b"[" * 4000, good + b" " * p.MAX_REPORT):
            code, out, err = self.command(good, bad)
            self.assertEqual((code, out), (1, ""), bad[:40])
            self.assertIn("Refused:", err)

    def test_missing_files_and_arguments(self):
        err = io.StringIO()
        with redirect_stderr(err):
            self.assertEqual(p.main(["compare", "/no/such/one", "/no/such/two"]), 1)
        self.assertNotIn("/no/such", err.getvalue())
        for bad in ([], ["compare"], ["inspect", "a"], ["approve", "a", "b"], ["compare", "a", "b", "c"]):
            with self.assertRaises(SystemExit):
                p.main(bad)


@unittest.skipUnless(os.path.isfile(os.environ.get("MSSB_DISC", "")), "set MSSB_DISC to a clean USA .iso file")
class RealDisc(unittest.TestCase):
    def test_a_clean_iso_and_its_module_copies(self):
        path, seen = os.environ["MSSB_DISC"], sha256()
        with open(path, "rb") as f:
            for block in iter(lambda: f.read(1 << 20), b""):
                seen.update(block)
        value = p.inspect_copy(path, seen.hexdigest(), os.path.getsize(path))
        self.assertEqual(value["stadiumSha256"], r.STOCK)
        walls = json.loads(Path(p.__file__).with_name("parks.json").read_text(encoding="utf-8"))["parks"]
        self.assertEqual(value["nightStadiumSha256"], walls[0]["night"]["sha256"])
        self.assertTrue(p.compare(value, dict(value))["match"])


if __name__ == "__main__":
    unittest.main()
