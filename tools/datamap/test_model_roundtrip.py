#!/usr/bin/env python3
"""Round trip of every character model and animation bank on the disc (stdlib unittest).

    py test_model_roundtrip.py                 # decode -> encode every model and bank, compare bytes
    set MSSB_DISC=C:\\path\\to\\extracted_disc    (or .iso; default orig/GYQE01 in the repo)
    set MSSB_SLOW=1                            # also repack them all and put them back into a copy
                                               # of the disc (minutes with tools/modding/_lzss.*,
                                               # much longer with the pure-Python LZSS)

Models (gpc.py): hi/lo bodies `subfile.(c*19+0/1)`, hands/gloves `subitem.*`, and the ARAM
copies (`master.0..32` bodies, `master.33..53` texture overlays, `master.54..431` sub-item models
and scripts, `master.486..` body scripts). Banks (animations.write_bank): `subfile.(c*19+2..18)`
and `master.432..485`. Reads the disc only; the slow test writes to a temporary copy.
"""
import json
import os
import shutil
import struct
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import animations  # noqa: E402
import catalog as ct  # noqa: E402
import disc as dm  # noqa: E402
import gpc  # noqa: E402
import mssb_files as mf  # noqa: E402
from animations import Reader  # noqa: E402

REAL = os.environ.get("MSSB_DISC") or str(HERE.parents[1] / "orig" / "GYQE01")
HAVE_REAL = (Path(REAL) / "files" / "ZZZZ.dat").exists() or Path(REAL).is_file()
SLOW = os.environ.get("MSSB_SLOW") == "1"


def unique(cat, ids):
    """Catalog files for `ids`, each file once (variants share banks and hands)."""
    files = {}
    for name in ids:
        f = cat.find(name)
        files.setdefault(f.id, f)
    return list(files.values())


def model_files(cat):
    """[(file, kind)]: kind "model" (body or sub-item), "textures" or "script"."""
    disc = ["subfile.%d" % (c * 19 + t) for c in range(54) for t in (0, 1)]
    disc += ["subitem.%d" % i for i in range(54 * 6)]
    result = [(f, "model") for f in unique(cat, disc)]
    for f in unique(cat, ["master.%d" % i for i in range(54)]):
        result.append((f, "model" if f.refs[0].index < 33 else "textures"))
    # master 54 + c*7 + k: models and event scripts (mostly k 0..3 and 4..6; a model starts
    # with its layout offset 0x20)
    for f in unique(cat, ["master.%d" % i for i in range(54, 432)]):
        result.append((f, "model" if cat.head(f, 4) == b"\0\0\0\x20" else "script"))
    scripts = [f for f in cat.files.values() if f.refs[0].table["id"] == "master" and
               f.refs[0].index >= 486]
    result += [(f, "script") for f in unique(cat, [f.id for f in scripts])]
    return result


def bank_files(cat):
    ids = ["subfile.%d" % (c * 19 + t) for c in range(54) for t in range(2, 19)]
    return unique(cat, ids + ["master.%d" % (432 + c) for c in range(54)])


def reencode(data, kind):
    if kind == "model":
        model = json.loads(json.dumps(gpc.decode(data), allow_nan=False))  # JSON-safe too
        return gpc.encode(model)
    if kind == "textures":
        return gpc.encode_textures(gpc.decode_textures(Reader(data), 0))
    if kind == "script":
        return gpc.encode_script(gpc.decode_script(Reader(data), 0))
    return animations.write_bank(animations.parse_bank(data, keyframes=True))


@unittest.skipUnless(HAVE_REAL, "no retail disc (set MSSB_DISC)")
class RoundTrip(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.disc = dm.Disc(REAL)
        cls.cat = ct.Catalog(cls.disc)
        cls.files = model_files(cls.cat) + [(f, "bank") for f in bank_files(cls.cat)]

    @classmethod
    def tearDownClass(cls):
        cls.disc.close()

    def check(self, kind):
        bad = []
        count = 0
        for f, k in self.files:
            if k != kind:
                continue
            count += 1
            data = self.cat.data(f)
            try:
                if reencode(data, k) != data:
                    bad.append(f.id)
            except ValueError as error:
                bad.append("%s: %s" % (f.id, error))
        self.assertEqual(bad, [])
        return count

    def test_models(self):
        # 108 bodies and 198 distinct disc sub-items; 33 ARAM bodies, 130 ARAM sub-item models
        self.assertEqual(self.check("model"), 306 + 33 + 130)

    def test_textures_and_scripts(self):
        self.assertEqual(self.check("textures"), 21)
        self.assertEqual(self.check("script"), 129)

    def test_banks(self):
        self.assertEqual(self.check("bank"), 576)

    @unittest.skipUnless(SLOW, "set MSSB_SLOW=1 (repacks ~200 MB and copies the disc)")
    def test_replace_into_disc(self):
        """Put every re-encoded file back with mssb_files' replace logic; the copy's files must
        unpack to the original bytes."""
        tmp = Path(tempfile.mkdtemp(prefix="mssb_roundtrip_"))
        try:
            root = tmp / "disc"
            if Path(REAL).is_file():
                dm.cc.extract_iso(Path(REAL), root, lambda message: None)
            else:
                shutil.copytree(REAL, root)
            work = mf.Work(root)
            same_packed = moved = 0
            replaced = []
            for f, kind in self.files:
                if f.container not in ("ZZZZ", "blob"):
                    continue
                data = reencode(self.cat.data(f), kind)
                packed, _, _ = mf.build_packed(f, data)
                same_packed += packed[:f.packed] == self.cat.raw(f)
                report = mf.apply_replace(work, f.id, data)
                moved += report["placement"] not in ("in place", "in place (ARAM blob)")
                replaced.append(f.id)
            work.finish()
            print("\n%d files replaced: %d repacked to the retail bytes, %d no longer fit "
                  "in place" % (len(replaced), same_packed, moved), file=sys.stderr)
            rebuilt = dm.Disc(root)
            cat2 = ct.Catalog(rebuilt)
            bad = [f.id for f in self.cat.files.values() if not f.id.startswith("blob.") and
                   cat2.data(cat2.find(f.id)) != self.cat.data(f)]
            rebuilt.close()
            self.assertEqual(bad, [])
            self.assertEqual(moved, 0)
        finally:
            shutil.rmtree(tmp, ignore_errors=True)


class Synthetic(unittest.TestCase):
    """No game data: a tiny bank and display list built by hand."""

    def test_bank_shared_and_unshared_pools(self):
        key = lambda t, x: {"time": t, "channels": {"quaternion": [0, 0, 0, 1],
                                                    "translation": [x, 0, 0]},
                            "auxiliary": {}}
        track = {"bone_id": 4, "duration": 2.0, "quantization": 0x30, "anim_type": 9,
                 "interpolation": 0x61, "replace_hierarchy_control": 1,
                 "keyframes": [key(0, 1), key(1, 1), key(2, 3)]}
        bank = {"bank_id": 0, "user_data_size": 0, "user_data_offset": 0,
                "sequences": [{"id": 0, "name": "", "tracks": [track]},
                              {"id": 1, "name": "b", "tracks": [dict(track)]}],
                "pool_segments": [{"sequences": [0], "shared": True},
                                  {"sequences": [1], "shared": False}]}
        data = animations.write_bank(bank)
        parsed = animations.parse_bank(data, keyframes=True)
        self.assertEqual(parsed["pool_segments"], [
            {"sequences": [0], "shared": True, "setting_formats": [[9, 0x30]],
             "interpolation_formats": []},
            {"sequences": [1], "shared": False}])
        self.assertEqual(animations.write_bank(parsed), data)
        keys = [k["setting_offset"] for s in parsed["sequences"] for k in s["tracks"][0]["keyframes"]]
        self.assertEqual(keys[0], keys[1])          # shared: identical payloads stored once
        self.assertEqual(len(set(keys[3:])), 3)     # unshared: one payload per key
        self.assertEqual(parsed["sequences"][1]["name"], "b")

    def test_display_list(self):
        widths = gpc.vertex_widths(0x2C3C)          # POS, NRM, TEX0 u16 and TEX1 u8
        commands = [{"bp": 0x12345678},
                    {"op": 0x98, "vertices": [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]]}]
        data = gpc.encode_display_list(commands, widths)
        self.assertEqual(len(data), 32)
        self.assertEqual(data[5:8], b"\x98\x00\x03")
        self.assertEqual(gpc.decode_display_list(data, 0, len(data), widths), commands)


if __name__ == "__main__":
    unittest.main(verbosity=2)
