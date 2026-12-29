#!/usr/bin/env python3
"""python3 geometry/test_hazard_plan.py    no game needed. Compares the plan with the real page code and the editor."""
import sys
sys.dont_write_bytecode = True
from contextlib import redirect_stderr, redirect_stdout   # noqa: E402
from hashlib import sha256   # noqa: E402
from pathlib import Path   # noqa: E402
from unittest import mock   # noqa: E402
import base64   # noqa: E402
import copy   # noqa: E402
import importlib.util   # noqa: E402
import io   # noqa: E402
import json   # noqa: E402
import re   # noqa: E402
import struct   # noqa: E402
import subprocess   # noqa: E402
import tempfile   # noqa: E402
import unittest   # noqa: E402
import zlib   # noqa: E402

import hazard_plan as h   # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
# (park, choice): stadium ID, page, planned counts, objects in memory
EXPECTED = {
    ("yoshi-park", "none"): (3, 2, ["off"], {}),
    ("yoshi-park", "more"): (3, 3, [10], {"plant": 10}),
    ("bowser-castle", "none"): (1, 2, ["off", "off"], {"thwomp": 6, "fire": 6}),
    ("bowser-castle", "more"): (1, 3, [10, 10], {"thwomp": 10, "fire": 10}),
    ("wario-palace", "none"): (2, 2, ["off"], {"chomp": 2, "tornado": 2}),
    ("wario-palace", "more"): (2, 3, [5], {"chomp": 2, "tornado": 5}),
    ("dk-jungle", "none"): (5, 2, ["off"], {"cannon": 2}),
    ("dk-jungle", "more"): (5, 3, [5], {"cannon": 5, "klaptrap": 3}),
}


def png(width=1, height=1):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", width, height, 8, 6, 0, 0, 0)) \
        + chunk(b"IDAT", zlib.compress(b"\0" + b"\xff" * 4)) + chunk(b"IEND", b"")


def image(data):
    return base64.b64encode(data).decode()


def release(park="yoshi-park", hazards="more", designs=None):
    return {"format": "mssb-park-release", "version": 1, "game": "GYQE01-r0", "team": "club_1-A",
            "project": {"format": "mssb-park-design", "version": 1, "name": "My club", "park": park,
                        "designs": designs or {}},
            "rules": {"wall": {"left": 40, "center": 0, "right": 40, "bend": 0}, "hazards": hazards}}


def surfaces(park):
    return {surface: rest for owner, surface, *rest in h.SURFACES if owner == park}


def design(park, surface):
    draw, fill, key = surfaces(park)[surface]
    return {"key": key, "image": image(png()), "size": 100, "x": 0 if fill == "sky" else -5, "y": 0,
            **({"background": "#102030"} if draw == "solid" else {}), **({"ink": "shape"} if draw == "stencil" else {}),
            **({"repeat": 2} if fill == "tile" else {})}


def encode(value):
    return json.dumps(value, separators=(",", ":")).encode()


def source(path):
    return (ROOT / path).read_text(encoding="utf-8")


def page_config():
    spec = importlib.util.spec_from_file_location("slot_hazards", str(ROOT / "slots" / "hazards.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def words(module):
    """The hazard table exactly as hazards.py writes it, as numbers."""
    out = []
    for (page, park), changes in module.CHANGES.items():
        for address, value in changes:
            data = struct.pack(">I", value) if isinstance(value, int) else value
            out += [page << 8 | park + 1, address, len(data) // 4, *struct.unpack(">%dI" % (len(data) // 4), data)]
    return out + [0]


class Plans(unittest.TestCase):
    def test_every_choice_gives_the_expected_plan(self):
        self.assertEqual(set(EXPECTED), {(park, choice) for park in h.PARKS for choice in h.PAGES})
        self.assertEqual(set(EXPECTED), set(h.MEASURED))
        for (park, choice), (stadium, page, planned, objects) in EXPECTED.items():
            with self.subTest(park=park, hazards=choice):
                raw = encode(release(park, choice))
                p = h.plan(raw)
                self.assertEqual((p["park"], p["hazards"], p["stadiumId"], p["page"]), (park, choice, stadium, page))
                self.assertEqual([c["planned"] for c in p["counts"]], planned)
                self.assertEqual(p["releaseSha256"], sha256(raw).hexdigest())
                checks = {c["id"]: c for c in p["verification"]["checks"]}
                self.assertEqual(checks["page"]["expect"], page)
                self.assertEqual(checks["stadium"]["expect"], stadium)
                self.assertEqual(checks["objects"]["expect"], objects)
                self.assertEqual("reactions" in checks, choice == "more")
                self.assertEqual("inactive" in checks, choice == "none")
                self.assertTrue(any("Press Up %d times" % page in step for step in p["activation"]))
                self.assertTrue(any(p["parkName"] in step for step in p["activation"]))
                self.assertEqual(bool(p["addedPlacements"]), choice == "more")

    def test_a_plan_never_claims_to_be_installed_or_checked(self):
        for park, choice in EXPECTED:
            p = h.plan(encode(release(park, choice)))
            self.assertIs(p["installed"], False)
            self.assertIs(p["verification"]["done"], False)
            self.assertIs(p["verification"]["required"], True)
            self.assertEqual(p["use"], "offline-research-only")
            self.assertIn("installs nothing", p["activation"][0])
            self.assertIn("no NetPlay", p["activation"][1])

    def test_code_is_bound_only_to_the_observed_park_and_page(self):
        expected = sha256((ROOT / "slots" / "extra_pages.txt").read_bytes()).hexdigest()
        observed = h.plan(encode(release()))["code"]
        self.assertEqual((observed["testedSha256"], observed["digestProven"]), (expected, True))
        self.assertNotIn("reason", observed)
        self.assertEqual(h.plan(encode(release(hazards="none")))["code"]["testedSha256"], expected)
        raw = encode(release("dk-jungle", "none"))
        code = h.plan(raw)["code"]
        self.assertEqual((code["testedSha256"], code["digestProven"]), (None, False))
        self.assertIn("did not record", code["reason"])
        self.assertIsNone(h.plan(encode(release("dk-jungle")))["code"]["testedSha256"])

    def test_plans_are_repeatable_and_tied_to_the_exact_bytes(self):
        raw = encode(release())
        first = h.plan(raw)
        text = json.dumps(first)
        first["counts"].clear()
        first["evidence"]["notTested"].clear()
        first["verification"]["checks"][3]["expect"].clear()
        self.assertEqual(json.dumps(h.plan(raw)), text, "changing a plan must not change the next one")
        self.assertNotEqual(h.plan(raw + b"\n")["releaseSha256"], h.plan(raw)["releaseSha256"])

    def test_pictures_are_checked_but_not_carried(self):
        for park in h.PARKS:
            value = release(park, "none", {s: design(park, s) for s in surfaces(park)})
            pictures = h.plan(encode(value))["pictures"]
            self.assertEqual((pictures["surfaces"], pictures["included"]), (sorted(surfaces(park)), False))


class Refusals(unittest.TestCase):
    def refuse(self, raw, why=""):
        with self.assertRaisesRegex(h.PlanError, why, msg=repr(raw)[:80]):
            h.plan(raw)

    def change(self, value, path, new):
        value = copy.deepcopy(value)
        place = value
        for name in path[:-1]:
            place = place[name]
        place[path[-1]] = new
        return encode(value)

    def test_stock_hazards_need_no_plan(self):
        self.refuse(encode(release(hazards="stock")), "stock")

    def test_other_parks_are_refused(self):
        for park in ("mario-stadium", "peach-garden", "toy-field", "Yoshi Park", "", "__class__", None, 3, [], {}):
            for choice in ("none", "more"):
                self.refuse(encode(release(park, choice)), "tested hazard pages")

    def test_any_wall_change_is_refused(self):
        for name in h.STOCK_WALL:
            for bad in (41, 1, -1, 40.0, 0.0, False, True, "40", None, [], 10 ** 30):
                self.refuse(self.change(release(), ("rules", "wall", name), bad), "stock wall")

    def test_bad_fields_are_refused(self):
        for path, bad in [
                (("format",), "other"), (("version",), 2), (("version",), True), (("version",), 1.0), (("version",), "1"),
                (("game",), "GYQP01-r0"), (("team",), ""), (("team",), "a" * 81), (("team",), "a b"), (("team",), "a\n"),
                (("team",), "\u00e9"), (("team",), 5), (("project",), None), (("project",), []),
                (("project", "format"), "other"), (("project", "version"), True), (("project", "name"), " "),
                (("project", "name"), "a" * 61), (("project", "name"), "a\tb"), (("project", "name"), "\ud800"),
                (("project", "name"), 1), (("project", "designs"), []), (("project", "designs"), None), (("rules",), []),
                (("rules", "wall"), [40, 0, 40, 0]), (("rules", "hazards"), "lots"), (("rules", "hazards"), "More"),
                (("rules", "hazards"), 3), (("rules", "hazards"), None), (("rules", "hazards"), ["more"]),
                (("rules", "hazards"), {"more": None})]:
            self.refuse(self.change(release(), path, bad))

    def test_missing_and_extra_fields_are_refused(self):
        good = release("dk-jungle", "none", {"dk-sign": design("dk-jungle", "dk-sign")})
        h.plan(encode(good))
        for path in ((), ("project",), ("project", "designs", "dk-sign"), ("rules",), ("rules", "wall")):
            names = good
            for name in path:
                names = names[name]
            for name in names:
                value = copy.deepcopy(good)
                place = value
                for step in path:
                    place = place[step]
                del place[name]
                self.refuse(encode(value), "exactly these fields")
            self.refuse(self.change(good, path + ("extra",), 1), "exactly these fields")

    def test_requests_for_other_placements_are_refused(self):
        for path in (("placements",), ("rules", "placements"), ("rules", "count"), ("rules", "page")):
            self.refuse(self.change(release(), path, [[0, 70]]), "exactly these fields")

    def test_bad_designs_are_refused(self):
        good = release("dk-jungle", "none", {"dk-sign": design("dk-jungle", "dk-sign")})
        tail = image(png() + b"\0" * (-(len(png()) + 1) % 3 + 1))
        for name, bad in [("key", "other"), ("key", None), ("size", 9), ("size", 401), ("size", 100.0), ("size", True),
                          ("x", -101), ("y", 101), ("y", "0"), ("background", "102030"), ("background", "#10203g"),
                          ("background", "#102030\n"), ("background", None), ("image", 1), ("image", ""), ("image", "%%%%"),
                          ("image", "\u00e9"), ("image", "\ud800"), ("image", tail + "\n"), ("image", image(b"GIF89a" * 9)),
                          ("image", image(png()[:32])), ("image", image(png(0, 1))), ("image", image(png(1, 4097)))]:
            self.refuse(self.change(good, ("project", "designs", "dk-sign", name), bad))
        self.refuse(self.change(good, ("project", "designs", "dk-sign"), None))
        self.refuse(self.change(release("dk-jungle"), ("project", "designs", "yoshi-turf"),
                                design("yoshi-park", "yoshi-turf")), "does not have")
        turf = release("yoshi-park", "more", {"yoshi-turf": design("yoshi-park", "yoshi-turf")})
        for bad in ("other", None, []):
            self.refuse(self.change(turf, ("project", "designs", "yoshi-turf", "ink"), bad))

    def test_settings_that_do_not_fit_the_surface_are_refused(self):
        seen = set()
        for park, surface, draw, fill, _ in h.SURFACES:
            good = release(park, "none", {surface: design(park, surface)})
            h.plan(encode(good))
            place = ("project", "designs", surface)
            for name, belongs in (("background", draw == "solid"), ("ink", draw == "stencil"), ("repeat", fill == "tile")):
                if belongs:
                    value = copy.deepcopy(good)
                    del value["project"]["designs"][surface][name]
                    self.refuse(encode(value), "exactly these fields")
                else:
                    for extra in ("#102030", "shape", 1, None):
                        self.refuse(self.change(good, place + (name,), extra), "exactly these fields")
            if (draw, fill) in seen:
                continue
            seen.add((draw, fill))
            if fill == "tile":
                for ok in range(1, 9):
                    h.plan(self.change(good, place + ("repeat",), ok))
                for bad in (0, 9, -1, True, 1.0, "1", None, []):
                    self.refuse(self.change(good, place + ("repeat",), bad), "repeat setting")
                for bad in (99, 101):
                    self.refuse(self.change(good, place + ("size",), bad), "repeat setting")
            if fill == "sky":
                for name, bad in (("size", 99), ("size", 200), ("x", 1), ("y", -1)):
                    self.refuse(self.change(good, place + (name,), bad), "whole sky")
        self.assertEqual({fill for _, fill in seen}, {"place", "tile", "sky"})
        self.assertEqual({draw for draw, _ in seen}, {"solid", "clear", "stencil"})

    def test_loose_base64_is_refused(self):
        self.refuse(encode(release("dk-jungle", "none", {"dk-sign": {**design("dk-jungle", "dk-sign"), "image": "QR=="}})),
                    "damaged")

    def test_damaged_files_are_refused(self):
        good = encode(release())
        for bad in (b"", b"[]", b"null", good[:-1], good + b"{}", b"\xef\xbb\xbf" + good, good.replace(b"My club", b"\xff"),
                    good.replace(b'"hazards":"more"', b'"hazards":"none","hazards":"more"'),
                    good.replace(b'"left":40', b'"left":NaN'), good.replace(b'"left":40', b'"left":Infinity'),
                    b"[" * 200000):
            self.refuse(bad)
        for bad in (good.decode(), bytearray(good), memoryview(good), json.loads(good), None):
            self.refuse(bad, "exact bytes")
        with mock.patch.object(h, "MAX_BYTES", len(good) - 1):
            self.refuse(good, "32 MB")


class RealConfiguration(unittest.TestCase):
    """The plan's tables against the page code, the editor and the release format in this project."""
    @classmethod
    def setUpClass(cls):
        cls.pages = page_config()

    def test_both_pages_change_every_planned_park(self):
        for (stadium, page, _, _) in EXPECTED.values():
            self.assertTrue(self.pages.CHANGES[page, stadium])
        self.assertEqual({park for page, park in self.pages.CHANGES if page == 3},
                         {info["stadium"] for info in h.PARKS.values()})

    def test_added_hazards_are_exactly_the_ones_in_the_page_code(self):
        p = self.pages
        lists = {p.PLANTS: ("plant", 28, 20), p.THWOMPS: ("thwomp", 20, 20), p.FIRES: ("fire", 24, 20),
                 p.TORNADOES: ("tornado", 52, 16), p.CANNONS: ("cannon", 20, 20), p.BARRELS: ("barrel", 20, 20)}
        for park, info in h.PARKS.items():
            found = {}
            for address, data in p.CHANGES[3, info["stadium"]]:
                base = max(b for b in lists if b <= address)
                kind, size, end = lists[base]
                self.assertEqual(((address - base) % size, (len(data) - end) % size), (0, 0))
                rows = [struct.unpack_from(">3f", data, i * size) for i in range((len(data) - end) // size)]
                found[kind] = (address - base) // size, [(round(x, 1), round(z, 1)) for x, _, z in rows]
            if "barrel" in found:
                self.assertEqual(found.pop("barrel"), found["cannon"], "each cannon has its own barrel")
            self.assertEqual(set(found), {kind for _, kind, _, _ in info["hazards"]})
            for _, kind, stock, more in info["hazards"]:
                first, places = found[kind]
                self.assertEqual((first, first + len(places)), (stock, more), kind)
                self.assertEqual([(x, z) for k, x, z in h.ADDED[park] if k == kind], places)
                self.assertEqual(h.MEASURED[park, "more"][0][kind], more)
            self.assertEqual({k for k, _, _ in h.ADDED[park]}, set(found))

    def test_the_code_file_holds_this_table_and_three_pages(self):
        table = words(self.pages)
        listed = [int(w, 0) for line in source("slots/hazards.inc").splitlines() if ".long" in line
                  for w in line.split(".long")[1].split(",")]
        self.assertEqual(listed, table)
        lines = source("slots/extra_pages.txt").split()
        self.assertTrue(lines and all(re.fullmatch("[0-9A-F]{8}", w) for w in lines))
        built = b"".join(bytes.fromhex(w) for w in lines)
        self.assertEqual(built.count(struct.pack(">%dI" % len(table), *table)), 1)
        # cmplwi r8,MAXPAGE in menu.s: the highest page that Up can reach
        limits = {int(w, 16) & 0xFFFF for w in lines if w.startswith("2808")}
        self.assertEqual(limits, {h.plan(encode(release()))["code"]["extraPages"]})

    def test_the_memory_checks_use_the_addresses_in_the_code(self):
        menu, park = source("slots/menu.s"), source("slots/park.s")
        base = 0x800E0000 | int(re.search(r"lis 10,0x800E\n\s*ori 10,10,(0x\w+)\n\s*stb 8,PAGE\(10\)", menu)[1], 16)
        page = base + int(re.search(r"\.set PAGE,(0x\w+)", menu)[1], 16)
        stadium = base + int(re.search(r"lbz 0,(\d+)\(9\)\s+# StadiumID", park)[1])
        checks = {c["id"]: c for c in h.plan(encode(release()))["verification"]["checks"]}
        self.assertEqual([int(checks[n]["address"], 16) for n in ("page", "stadium")], [page, stadium])

    def test_parks_and_counts_match_the_editor(self):
        block = re.search(r"export const HAZARDS=\{\n(.*?)\n\};", source("ui/layout.mjs"), re.S)[1]
        shown = {park: [(name, int(stock), int(more)) for name, stock, more in re.findall(r'\["([^"]+)",(\d+),(\d+)', items)]
                 for park, items in re.findall(r'"([a-z-]+)":\{items:\[(.*?)\]\]', block)}
        self.assertEqual(shown, {park: [(name, stock, more) for name, _, stock, more in info["hazards"]]
                                 for park, info in h.PARKS.items()})

    def test_parks_match_the_release_format(self):
        names = re.search(r"const HAZARD_PARKS: \[&str; 4\] = \[(.*?)\];", source("src/release.rs"), re.S)[1]
        self.assertEqual(set(re.findall('"([^"]+)"', names)), set(h.PARKS))

    def test_stadium_ids_and_surfaces_match_the_catalog(self):
        text = source("src/catalog.rs")
        defaults = {}
        for name, body in re.findall(r"(?m)^const (\w+): Surface = Surface \{\n(.*?)^\};", text, re.S):
            defaults[name] = self.fields(body, 4, defaults)
        table = text[text.index("pub const PARKS"):]
        parks = table[:table.index("\n];\n")].split("\n    Park {\n")[1:]
        names, found = {}, []
        for chunk in parks:
            park, name, stadium = re.match(r'\s+id: "([^"]+)",\s+name: "([^"]+)",\s+stadium: (\d+),', chunk).groups()
            names[park] = name, int(stadium)
            blocks = chunk.split("\n            Surface {\n")[1:]
            self.assertEqual(len(blocks), len(re.findall(r"\bSurface \{", chunk)), "every surface is read")
            for block in blocks:
                f = self.fields(block.split("\n            }")[0] + "\n", 16, defaults)
                found.append((park, f["id"].strip('"'), f["draw"].split("::")[1].lower(),
                              f["fill"].split("::")[1].lower(), f["key"].strip('"')))
        self.assertEqual(len(names), 7)     # the six parks and Toy Field
        self.assertEqual({p: names[p] for p in h.PARKS}, {p: (i["name"], i["stadium"]) for p, i in h.PARKS.items()})
        self.assertEqual(sorted(h.SURFACES), sorted(row for row in found if row[0] in h.PARKS))

    def fields(self, body, indent, defaults):
        """A surface's own settings on top of the defaults it names. A setting that neither has is an error."""
        lines = [line[indent:] for line in body.splitlines() if re.match(" {%d}[^ })\\]]" % indent, line)]
        base = [line[2:] for line in lines if line.startswith("..")]
        out = dict(defaults[base[0]]) if base else {}
        for line in lines:
            if not line.startswith(".."):
                name, value = re.fullmatch(r"(\w+): (.*?),?", line).groups()
                out[name] = value
        self.assertEqual({"id", "key", "draw", "fill"} - set(out), set(), body[:80])
        return out

    def test_the_repeat_limit_matches_the_editor(self):
        limit = re.search(r"pub const MAX_REPEAT: u8 = (\d+);", source("src/design.rs"))[1]
        self.assertEqual(h.MAX_REPEAT, int(limit))


class Command(unittest.TestCase):
    def run_main(self, path):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = h.main([str(path)])
        return code, out.getvalue(), err.getvalue()

    def test_command(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "a.park-release.json"
            path.write_bytes(encode(release()))
            code, out, err = self.run_main(path)
            self.assertEqual((code, err), (0, ""))
            self.assertEqual(json.loads(out), h.plan(path.read_bytes()))
            path.write_bytes(encode(release(hazards="stock")))
            code, out, err = self.run_main(path)
            self.assertEqual((code, out), (1, ""))
            self.assertIn("stock", err)
            for bad in (Path(folder) / "missing", folder):
                self.assertEqual(self.run_main(bad)[:2], (1, ""))
        with self.assertRaises(SystemExit):
            h.main([])

    def test_the_file_works_alone(self):
        with tempfile.TemporaryDirectory() as folder:
            tool, path = Path(folder) / "hazard_plan.py", Path(folder) / "a.json"
            tool.write_bytes(Path(h.__file__).read_bytes())
            path.write_bytes(encode(release("dk-jungle", "none")))
            done = subprocess.run([sys.executable, "-I", str(tool), str(path)], stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, cwd=folder, timeout=60)
            self.assertEqual((done.returncode, done.stderr), (0, b""))
            self.assertEqual(json.loads(done.stdout), h.plan(path.read_bytes()))
            self.assertEqual(sorted(p.name for p in Path(folder).iterdir()), ["a.json", "hazard_plan.py"])


if __name__ == "__main__":
    unittest.main()
