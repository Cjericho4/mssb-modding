"""Fast tests plus an optional ISO build and a separate opt-in window test."""
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import mock
import json
import os
import shutil
import time
import unittest

import workshop as w


def hazard_release():
    value = json.loads(w.preset("Stock wall"))
    value["project"]["park"] = "yoshi-park"
    value["rules"]["hazards"] = "more"
    return json.dumps(value).encode()


class Lab(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.source = self.root / "original.iso"
        self.source.write_bytes(b"clean")
        self.out = self.root / "new"

    def test_presets(self):
        for name, patch in w.PRESETS.items():
            self.assertEqual(w.release.parse(w.preset(name), allow_stock=True), {**w.release.STOCK_WALL, **patch})
        with self.assertRaises(w.release.ReleaseError):
            w.release.parse(w.preset("Stock wall"))

    def test_refuse_before_copy(self):
        for data, city in [(w.preset("Stock wall"), False), (hazard_release(), True),
                           (w.preset("Green Monster"), "yes"), (b"{}", False)]:
            with self.assertRaises((ValueError, w.release.ReleaseError)):
                w.build(self.source, data, self.out, city)
            self.assertFalse(self.out.exists())

    def walls(self, slug="wario-palace", points=((1, 7.0, 1.5),)):
        park = w.walls.parks()[slug]
        return w.walls.design(park, "Test", {i: (top, inward) for i, top, inward in points})

    def test_wall_designs_refused_before_copy(self):
        for data, city, why in ((self.walls(points=()), False, "nothing to build"), (self.walls(), True, "only fits Mario"),
                                (self.walls(points=((1, 40.0, 0),)), False, "height must stay"), (self.walls(), "no", "Choose"),
                                (self.walls("toy-field", ()), False, "scoring pads"), (b"{}", False, "exactly")):
            with self.subTest(why=why), self.assertRaisesRegex(ValueError, why):
                w.build_walls(self.source, data, self.out, city)
            self.assertFalse(self.out.exists())
        with self.assertRaisesRegex(ValueError, "USA"):
            w.build_walls(self.source, self.walls(), self.out)
        self.assertEqual(list(self.root.iterdir()), [self.source])

    def test_wall_build_uses_the_chosen_park(self):
        """The right slot is read, checked, written and read back. The slow parts are replaced."""
        park, data = w.walls.parks()["wario-palace"], self.walls()

        def write(source, target, stadium, props, chosen, more):
            self.assertEqual((stadium, props, chosen.slug, more), (b"new", None, park.slug, []))
            target.write_bytes(b"iso")
            return {"isoSha256": "1" * 64}
        with mock.patch.object(w, "source_check"), mock.patch.object(w.geometry, "load") as loader, \
                mock.patch.object(w.walls, "build", return_value=(b"new", {"park": park.slug})) as build, \
                mock.patch.object(w.disc_writer, "write_copy", side_effect=write), \
                mock.patch.object(w.pair_check, "inspect_copy", return_value={"stadiumSha256": w.sha256(b"new").hexdigest()}) as check:
            loader.return_value.side_effect = lambda slot: (b"stock %d" % slot, ())
            loader.return_value.close = lambda: None
            summary = w.build_walls(self.source, data, self.out)
        self.assertEqual(build.call_args[0][0], b"stock 6")
        self.assertEqual(check.call_args[1], {"park": park.slug})
        self.assertEqual((summary["park"], summary["name"], summary["use"]), (park.slug, "Test", "offline-only"))
        self.assertEqual({f.name for f in self.out.iterdir()}, {w.COPY, w.REPORT, "Build.json", w.WALL_DESIGN})
        self.assertEqual((self.out / w.WALL_DESIGN).read_bytes(), data)

    def test_a_mario_wall_goes_into_day_and_night(self):
        """Both files are read, built, handed to the writer and found again. One that is missing at night stops the build."""
        data, seen = self.walls("mario-stadium", ((8, 6.0, 0.0),)), []

        def write(source, target, stadium, props, chosen, more):
            seen.append((stadium, chosen, [(p.slot, p.name, d) for p, d in more]))
            target.write_bytes(b"iso")
            return {"isoSha256": "1" * 64}
        good = {"stadiumSha256": w.sha256(b"new 0").hexdigest(), "nightStadiumSha256": w.sha256(b"new 1").hexdigest()}
        parts = dict.fromkeys(("validation", "stockSha256", "stadiumSha256", "counts", "wall"))
        with mock.patch.object(w, "source_check"), mock.patch.object(w.geometry, "load") as loader, \
                mock.patch.object(w.walls, "build", side_effect=lambda stock, p, _: (b"new %d" % p.slot, {**parts, "park": stock.decode()})), \
                mock.patch.object(w.disc_writer, "write_copy", side_effect=write), \
                mock.patch.object(w.pair_check, "inspect_copy", return_value={**good, "nightStadiumSha256": "0" * 64}) as check:
            loader.return_value.side_effect = lambda slot: (b"stock %d" % slot, ())
            loader.return_value.close = lambda: None
            with self.assertRaisesRegex(ValueError, "night stadium on disc"):
                w.build_walls(self.source, data, self.out)
            self.assertFalse(self.out.exists())
            check.return_value = good
            summary = w.build_walls(self.source, data, self.out)
        self.assertEqual(seen[-1], (b"new 0", None, [(1, "Mario Stadium at night", b"new 1")]))
        self.assertEqual((summary["geometry"]["park"], set(summary["geometry"]["night"])), ("stock 0", set(parts)))

    def test_wrong_source(self):
        with self.assertRaisesRegex(ValueError, "USA"):
            w.build(self.source, w.preset("Short center"), self.out)
        self.assertEqual(list(self.root.iterdir()), [self.source])

    def test_refuse_existing_folder(self):
        self.out.mkdir()
        with self.assertRaisesRegex(ValueError, "new folder"):
            w.build(self.source, w.preset("Angled right"), self.out)
        self.assertEqual(list(self.out.iterdir()), [])

    def test_publish_exclusive(self):
        stage = self.root / "stage"
        stage.mkdir()
        (stage / w.COPY).write_bytes(b"A")
        self.out.mkdir()
        (self.out / w.COPY).write_bytes(b"B")
        with self.assertRaises(OSError):
            w.publish(stage, self.out)
        self.assertEqual((self.out / w.COPY).read_bytes(), b"B")

    @unittest.skipIf(os.name == "nt", "Windows uses no-replace directory rename")
    def test_failed_link_rolls_back(self):
        stage = self.root / "stage"
        stage.mkdir()
        (stage / w.COPY).write_bytes(b"A")
        (stage / w.REPORT).write_bytes(b"B")
        real = os.link

        def fail_second(path, target):
            if target.name == w.COPY:
                self.assertTrue((self.out / w.REPORT).exists())
                raise OSError("storage failure")
            real(path, target)

        with mock.patch.object(os, "link", fail_second), self.assertRaises(OSError):
            w.publish(stage, self.out)
        self.assertFalse(self.out.exists())

    def test_no_self_comparison(self):
        report = self.root / w.REPORT
        report.write_text("{}")
        with self.assertRaisesRegex(ValueError, "other build"):
            w.compare(self.root, report)

    def test_no_partial_on_failed_readback(self):
        import scenery
        with mock.patch.object(w, "source_check"), mock.patch.object(w.geometry, "load") as loader, \
                mock.patch.object(scenery, "compose", return_value=(b"x", {})), \
                mock.patch.object(w.disc_writer, "write_copy", return_value={"isoSha256": "0"*64}), \
                mock.patch.object(w.pair_check, "inspect_copy", return_value={"stadiumSha256": "0"*64}):
            loader.return_value.return_value = (b"a", ())
            with self.assertRaisesRegex(ValueError, "does not match"):
                w.build(self.source, w.preset("Green Monster"), self.out)
        self.assertEqual(list(self.root.iterdir()), [self.source])

    @unittest.skipUnless(os.environ.get("MSSB_ISO"), "requires clean USA ISO")
    def test_real_build_and_local_drift(self):
        source = Path(os.environ["MSSB_ISO"])
        summary = w.build(source, w.preset("Green Monster"), self.out, True)
        self.assertEqual(summary["use"], "offline-only")
        self.assertFalse(summary["artworkInstalled"])
        self.assertEqual(summary["geometry"]["counts"]["bytesSpare"], 1420)
        self.assertEqual(summary["copy"]["isoSha256"],
                         "b1384214754cf940a7d85734bfef748c08cdab8571b4231014d2f18bf105d8e7")
        self.assertEqual(summary["disc"]["propsSha256"],
                         "feb88f96879aaf38aa6f274a89ae8dc147445261378f235981d7947d35fcccb2")
        other = self.root / "peer.json"
        for name in (w.REPORT, "Build.json"):
            self.assertNotIn(b"\r", (self.out / name).read_bytes())
        shutil.copyfile(self.out / w.REPORT, other)
        self.assertTrue(w.compare(self.out, other)["match"])
        with (self.out / w.COPY).open("r+b") as copy:
            copy.seek(-1, 2)
            value = copy.read(1)[0]
            copy.seek(-1, 2)
            copy.write(bytes([value ^ 1]))
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            w.compare(self.out, other)
        w.source_check(source)

    @unittest.skipUnless(os.environ.get("MSSB_ISO"), "requires clean USA ISO")
    def test_real_wall_build(self):
        source = Path(os.environ["MSSB_ISO"])
        summary = w.build_walls(source, self.walls("yoshi-park", ((4, 6.0, 2.0), (5, 6.0, 2.0))), self.out)
        self.assertEqual((summary["copy"]["park"], summary["copy"]["descriptorCopies"]), ("yoshi-park", 10))
        self.assertEqual([c["name"] for c in summary["disc"]["changes"]], ["Yoshi Park"])
        other = self.root / "peer.json"
        shutil.copyfile(self.out / w.REPORT, other)
        self.assertTrue(w.compare(self.out, other)["match"])

    @unittest.skipUnless(os.environ.get("PARK_WINDOW_TEST") == "1", "requires a display")
    def test_desktop(self):
        import window
        root = window.tk.Tk()
        app = window.Window(root)
        self.addCleanup(app.close)
        root.update()
        app.build()
        self.assertIn("Choose", app.status.get())
        path = self.root / "plants.json"
        path.write_bytes(hazard_release())
        app.files["hazard"].set(str(path))
        app.hazards()
        self.assertIn("6 → 10", app.details.get("1.0", "end"))
        app.files["out"].set(str(self.root))
        app.files["iso"].set(str(self.source))
        app.build()
        deadline = time.monotonic() + 10
        while app.busy and time.monotonic() < deadline:
            root.update()
            time.sleep(0.01)
        self.assertFalse(app.busy)
        self.assertIn("Stopped", app.status.get())
        self.assertTrue(all(not item.instate(["disabled"]) for item in app.controls))

    @unittest.skipUnless(os.environ.get("PARK_WINDOW_TEST") == "1", "requires a display")
    def test_wall_editor(self):
        import window
        root = window.tk.Tk()
        app = window.Window(root)
        self.addCleanup(app.close)
        root.update()
        editor = app.editor
        self.assertEqual(len(editor.names), 7)
        for park in editor.parks.values():
            editor.choose(park)
            root.update()
            self.assertEqual(len(editor.table.get_children()), len(park.points))
            for name in park.examples:
                editor.begin(name)
                self.assertIn("Within the limits", editor.verdict.get())
        editor.choose(editor.parks["toy-field"])
        self.assertIn("scoring pads", editor.verdict.get())
        self.assertTrue(all(b.instate(["disabled"]) for b in editor.buttons))

        editor.choose(editor.parks["yoshi-park"])
        editor.table.selection_set("4")
        root.update()
        editor.top_value.set("6,5")                 # a comma works too
        editor.apply()
        self.assertEqual(editor.changes, {4: (6.5, 0.0)})
        editor.in_value.set("-2")
        editor.apply()
        self.assertEqual(editor.changes, {4: (6.5, -2.0)})
        self.assertIn("Within the limits", editor.verdict.get())
        editor.in_value.set("9")
        editor.apply()
        self.assertIn("Not allowed", editor.verdict.get())
        app.build_wall()
        self.assertIn("Stopped", app.status.get())
        editor.top_value.set("words")
        editor.apply()
        self.assertEqual(editor.changes[4][0], 6.5)
        editor.reset()
        self.assertEqual(editor.changes, {})
        editor.area.set("The whole wall")
        editor.selected()
        editor.top_value.set("5")
        editor.apply()
        self.assertEqual({v for v in editor.changes.values()}, {(5.0, 0.0)})
        self.assertEqual(len(editor.changes), 10)

        path = self.root / "a.park-walls.json"
        path.write_bytes(editor.design())
        editor.choose(editor.parks["mario-stadium"])
        editor.read(path)
        self.assertEqual((editor.park.slug, len(editor.changes)), ("yoshi-park", 10))
        path.write_bytes(b"{}")
        editor.read(path)
        self.assertIn("Stopped", app.status.get())
        self.assertEqual(len(editor.changes), 10)


if __name__ == "__main__":
    unittest.main()
