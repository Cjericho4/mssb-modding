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
import os
import shutil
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

REAL = os.environ.get("MSSB_DISC") or str(HERE.parents[1] / "orig" / "GYQE01")
HAVE_REAL = (Path(REAL) / "files" / "ZZZZ.dat").exists() or Path(REAL).is_file()
SLOW = os.environ.get("MSSB_SLOW") == "1"


@unittest.skipUnless(HAVE_REAL, "no retail disc (set MSSB_DISC)")
class RoundTrip(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.disc = dm.Disc(REAL)
        cls.cat = ct.Catalog(cls.disc)
        cls.files = gpc.character_files(cls.cat)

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
                if gpc.reencode(data, k) != data:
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
            stats = gpc.rebuild_disc(REAL, tmp / "disc", log=lambda message: None)
            print("\n%(replaced)d files replaced: %(same_packed)d repacked to the retail bytes, "
                  "%(moved)d no longer fit in place" % stats, file=sys.stderr)
            rebuilt = dm.Disc(tmp / "disc")
            cat2 = ct.Catalog(rebuilt)
            bad = [f.id for f in self.cat.files.values() if not f.id.startswith("blob.") and
                   cat2.data(cat2.find(f.id)) != self.cat.data(f)]
            rebuilt.close()
            self.assertEqual(bad, [])
            self.assertEqual(stats["replaced"], len(self.files))
            self.assertEqual(stats["moved"], 0)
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

    def test_bank_edits(self):
        key = lambda t, x: {"time": t, "channels": {"translation": [x, 0, 0]}, "auxiliary": {}}
        track = lambda x: {"bone_id": 4, "duration": 1.0, "quantization": 0x30, "anim_type": 1,
                           "interpolation": 1, "replace_hierarchy_control": 0,
                           "keyframes": [key(0, x), key(1, x + 1)]}
        bank = {"bank_id": 0, "user_data_size": 0, "user_data_offset": 0,
                "sequences": [{"id": 0, "name": "", "tracks": [track(1)]},
                              {"id": 1, "name": "", "tracks": [track(5)]}],
                "pool_segments": [{"sequences": [0], "shared": True},
                                  {"sequences": [1], "shared": True}]}
        bank["sequences"].reverse()  # ids no longer match positions: pools follow positions
        parsed = animations.parse_bank(animations.write_bank(bank), keyframes=True)
        self.assertEqual([s["tracks"][0]["keyframes"][0]["channels"]["translation"][0]
                          for s in parsed["sequences"]], [5, 1])
        del bank["pool_segments"][1]  # an unlisted sequence gets a pool of its own
        animations.write_bank(bank)
        bank["sequences"][0]["tracks"][0]["keyframes"][0]["channels"]["translation"][0] = 0.3
        with self.assertRaisesRegex(ValueError, "not on the grid"):
            animations.write_bank(bank)
        bank["sequences"][0]["tracks"][0]["keyframes"][0]["channels"]["translation"][0] = 40000
        with self.assertRaisesRegex(ValueError, "out of range"):
            animations.write_bank(bank)

    def test_skin_cache_ranges(self):
        target = bytes(12 * 40)
        skin = {"sk1": [{"bone": 0, "first": 0, "count": 30}], "sk2": [],
                "acc": [{"bone": 1, "vertices": [20, 21, 35, 37], "weights": [1, 1, 1, 1]}]}
        bzero, flush = gpc.skin_cache_ranges(skin, target)
        # accumulator-only 35..37: bytes 420..455 span lines 13 and 14, so the recomputed
        # range covers both lines
        self.assertEqual(bzero, [12 * 35, 64])
        self.assertEqual(flush, [19, 22])           # lines 7 and 8 hold vertices 20 and 21
        skin["bzero"], skin["flush"] = [12 * 35, 64], []
        self.assertEqual(gpc.skin_cache_ranges(skin, target), ([12 * 35, 64], [19, 22]))

    def test_skin_bzero_spares_sk_output(self):
        target = bytes(12 * 40)
        skin = {"sk1": [{"bone": 0, "first": 0, "count": 30}], "sk2": [],
                "acc": [{"bone": 1, "vertices": [30, 31], "weights": [1, 1]}]}
        # vertex 29 (bytes 348..359) and accumulator-only 30 share line 10
        with self.assertRaisesRegex(ValueError, "would clear SK1/SK2 output"):
            gpc.skin_cache_ranges(skin, target)
        skin["acc"][0]["vertices"] = [35]
        skin["bzero"] = [0, 12 * 40]                # a stored superset reaching SK lines
        with self.assertRaisesRegex(ValueError, "would clear SK1/SK2 output"):
            gpc.skin_cache_ranges(skin, target)

    def test_skin_flush_at_array_end(self):
        target = bytes(12 * 30)                     # padded to 384 bytes: line 11 is 352..383
        skin = {"sk1": [{"bone": 0, "first": 0, "count": 30}], "sk2": [],
                "acc": [{"bone": 1, "vertices": [29], "weights": [1]}]}
        bzero, flush = gpc.skin_cache_ranges(skin, target)
        self.assertEqual((bzero, flush), ([0, 0], [27, 30]))  # 30 addresses the padding line
        skin["flush"] = flush
        self.assertEqual(gpc.skin_cache_ranges(skin, target)[1], [27, 30])

    def test_display_list(self):
        widths = gpc.vertex_widths(0x2C3C)          # POS, NRM, TEX0 u16 and TEX1 u8
        commands = [{"bp": 0x12345678},
                    {"op": 0x98, "vertices": [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]]}]
        data = gpc.encode_display_list(commands, widths)
        self.assertEqual(len(data), 32)
        self.assertEqual(data[5:8], b"\x98\x00\x03")
        self.assertEqual(gpc.decode_display_list(data, 0, len(data), widths), commands)
        commands[1]["vertices"][0][3] = 300          # TEX1 has a one-byte index
        with self.assertRaisesRegex(ValueError, "does not fit"):
            gpc.encode_display_list(commands, widths)


if __name__ == "__main__":
    unittest.main(verbosity=2)
