"""import_anim tests. The synthetic ones need no game files; the disc ones read your own copy:

    set MSSB_DISC=C:\\path\\to\\extracted_disc    (or .iso; default orig/GYQE01 in the repo)
"""
import base64
import json
import math
import os
from pathlib import Path
import tempfile
import unittest

import animations
import export_gltf as eg
import import_anim as ia

HERE = Path(__file__).resolve().parent
REAL = os.environ.get("MSSB_DISC") or str(HERE.parents[1] / "orig" / "GYQE01")
HAVE_REAL = Path(REAL).exists()


def axis_angle(axis, degrees):
    h = math.radians(degrees) / 2
    return [axis[0] * math.sin(h), axis[1] * math.sin(h), axis[2] * math.sin(h), math.cos(h)]


class StubSkeleton:
    """What encode_track/evaluate need: one bone's rest channels and id."""

    def __init__(self, bone_id=7):
        self.bones = [{"id": bone_id}]

    def rest(self, index):
        return {"translation": [0.1, 0.2, 0.3], "quaternion": [0.0, 0.0, 0.0, 1.0],
                "scale": [1.0, 1.0, 1.0], "scale_quaternion": [0.0, 0.0, 0.0, 1.0]}


def close(a, b, tol):
    return max(abs(x - y) for x, y in zip(a, b)) <= tol


class NameTests(unittest.TestCase):
    def test_action_names(self):
        self.assertEqual(ia.action_target("t15_s00_id105"), (15, 0))
        self.assertEqual(ia.action_target("t2_s02_id77_BatterSwingBat.001"), (2, 2))
        self.assertEqual(ia.action_target("t2_s11"), (2, 11))
        self.assertIsNone(ia.action_target("ArmatureAction"))
        self.assertIsNone(ia.action_target("bank15_sequence0"))


class SignTests(unittest.TestCase):
    def test_continuity_flips_into_one_hemisphere(self):
        a = axis_angle([1, 0, 0], 10)
        b = [-x for x in axis_angle([1, 0, 0], 20)]   # same rotation as +20, other sign
        out, changed = ia.continuous([a, b])
        self.assertGreater(sum(x * y for x, y in zip(out[0], out[1])), 0)
        self.assertEqual(changed, 1)                    # the source itself went the long way
        self.assertTrue(close(out[1], axis_angle([1, 0, 0], 20), 1e-12))

    def test_hint_sets_the_first_sign(self):
        q = axis_angle([0, 1, 0], 30)
        out, changed = ia.continuous([[-x for x in q]], first_hint=q)
        self.assertTrue(close(out[0], q, 1e-12))
        self.assertEqual(changed, 0)

    def test_continuous_keys_play_the_short_way_in_the_game(self):
        quats = [axis_angle([0, 0, 1], d) for d in (0, 120, 240, 359)]
        quats = [q if k % 2 == 0 else [-x for x in q] for k, q in enumerate(quats)]
        out, _ = ia.continuous(quats)
        for a, b in zip(out, out[1:]):
            self.assertGreaterEqual(sum(x * y for x, y in zip(a, b)), 0)


class QuantizationTests(unittest.TestCase):
    def test_keeps_the_existing_grid(self):
        self.assertEqual(ia.choose_quantization([[0.25, -1.5, 1 / 16384]], 0x3E), (0x3E, False))

    def test_off_grid_takes_the_finest_s16(self):
        quant, changed = ia.choose_quantization([[0.1234567, 1.9]], 0x3E)
        self.assertEqual((quant, changed), (0x3E, False))  # finest s16 that holds 1.9 is /16384
        quant, changed = ia.choose_quantization([[0.12345, 3.0]], 0x3E)
        self.assertEqual(quant, 0x3D)                        # 3.0 needs /8192
        self.assertTrue(changed)

    def test_out_of_range_grows_or_goes_float(self):
        self.assertEqual(ia.choose_quantization([[2.5]], 0x3E), (0x3D, True))  # on no grid of 0x3E
        self.assertEqual(ia.choose_quantization([[40000.5]], None), (0x40, False))

    def test_quantize_rounds_to_grid_and_packs(self):
        values = ia.quantize([0.1234567, -1.0], 0x3E)
        animations._pack_numbers(values, 0x3E)  # raises if off grid
        self.assertLessEqual(abs(values[0] - 0.1234567), 0.5 / 16384)


class CurveTests(unittest.TestCase):
    def test_cubicspline_tangents_are_per_second(self):
        """The exporter's CUBICSPLINE for a Hermite track evaluates like the game's Hermite."""
        keys = [{"time": 0.0, "channels": {"translation": [0.0, 0.0, 0.0]},
                 "auxiliary": {"translation": {"in": [0, 0, 0], "out": [2.0, 0, 0], "ease": [0, 0]}}},
                {"time": 6.0, "channels": {"translation": [1.0, 0.5, 0.0]},
                 "auxiliary": {"translation": {"in": [-1.0, 0.3, 0], "out": [0, 0, 0], "ease": [0, 0]}}}]
        track = {"keyframes": keys, "interpolation": 3, "translation_interpolation": 3,
                 "scale_interpolation": 0, "rotation_interpolation": 0, "duration": 6.0}
        kind, times, values, tin, tout = eg.channel_curve(track, "translation")
        rows = [r for a, v, b in zip(tin, values, tout) for r in (a, v, b)]
        curve = ia.Curve(times, rows, kind, "translation")
        for t in (0.5, 1.7, 3.0, 5.5):
            self.assertTrue(close(curve.at(t), eg.sample_track(track, t)["translation"], 1e-9))

    def test_linear_rotation_has_no_flip(self):
        a, b = axis_angle([1, 0, 0], 0), [-x for x in axis_angle([1, 0, 0], 10)]
        curve = ia.Curve([0.0, 10.0], [a, b], "LINEAR", "rotation")
        self.assertTrue(close(curve.at(5.0), eg.slerp(a, b, 0.5), 1e-12))

    def test_dense_times_for_cubic_rotations(self):
        c = ia.Curve([0.0, 3.2], [[0, 0, 0, 1]] * 6, "CUBICSPLINE", "rotation")
        times, how = ia.key_times({"quaternion": c}, 3.2)
        self.assertEqual(times[:3], [0.0, 0.5, 1.0])
        self.assertEqual(times[-2:], [3.0, 3.2])
        c = ia.Curve([0.0, 3.2], [[0, 0, 0]] * 6, "CUBICSPLINE", "translation")
        self.assertEqual(ia.key_times({"translation": c}, 3.2), ([0.0, 3.2], "keys"))


class EncodeTests(unittest.TestCase):
    def test_linear_curves_round_trip_through_the_game_formulas(self):
        """Keys at the glTF's own (non-integer) times; the game's lerp/slerp of the encoded
        track equals the glTF everywhere, within quantization."""
        skel = StubSkeleton()
        times = [0.0, 1.25, 2.5, 3.75, 5.0]
        quats = [axis_angle([0.6, 0.8, 0], 40 * k) for k in range(5)]
        quats[2] = [-x for x in quats[2]]   # a sign flip the importer must undo
        curves = {"quaternion": ia.Curve(times, [eg.slerp(q, q, 0) for q in quats], "LINEAR",
                                         "rotation"),
                  "translation": ia.Curve([0.0, 5.0], [[0, 0, 0], [0.5, -0.25, 1.0]], "LINEAR",
                                          "translation")}
        # the glTF's no-flip reading of the flipped pair goes the long way; the import goes the
        # short way, which is the source re-signed:
        fixed, _ = ia.continuous(quats)
        reference = ia.Curve(times, fixed, "LINEAR", "rotation")
        track, notes = ia.encode_track(skel, 0, curves, None, 5.0)
        self.assertEqual(track["anim_type"], 9)
        self.assertEqual(track["interpolation"], 0x61)
        self.assertEqual([k["time"] for k in track["keyframes"]], times)
        self.assertTrue(any("short way" in n for n in notes))
        animations.write_bank({"bank_id": 0, "user_data_size": 0, "user_data_offset": 0,
                               "sequences": [{"name": "", "tracks": [track]}]})
        for t in [x * 0.1 for x in range(51)]:
            s = eg.sample_track(track, t)
            self.assertTrue(ia.quat_close(eg.unit(s["quaternion"]), reference.at(t), 2e-4))
            self.assertTrue(close(s["translation"], curves["translation"].at(t), 1e-4))

    def test_cubic_translation_becomes_the_games_hermite(self):
        """CUBICSPLINE translation (tangents per second) keyed with the rotation: written as
        Hermite mode 3 without ease at the same keys, exact between keys."""
        skel = StubSkeleton()
        times = [1.0, 4.0, 6.0]
        rows = [[0.3, 0, 0], [0, 0, 0], [-0.2, 0.1, 0],
                [0, 0, 0], [0.5, 0.2, 0], [0.1, 0, 0],
                [0.0, -0.4, 0], [1.0, 0.0, 0.5], [0, 0, 0]]
        curves = {"translation": ia.Curve(times, rows, "CUBICSPLINE", "translation"),
                  "quaternion": ia.Curve(times, [axis_angle([0, 0, 1], d) for d in (0, 30, 50)],
                                         "LINEAR", "rotation")}
        track, notes = ia.encode_track(skel, 0, curves, None, 8.0)
        self.assertEqual(track["translation_interpolation"], 3)
        self.assertEqual([k["time"] for k in track["keyframes"]], [0.0] + times + [8.0])
        for t in [x * 0.25 for x in range(33)]:
            got = eg.sample_track(track, t)["translation"]
            self.assertTrue(close(got, curves["translation"].at(t), 2e-4), (t, got))

    def test_step_channels_and_constant_rest_channels(self):
        skel = StubSkeleton()
        curves = {"translation": ia.Curve([0.0, 2.0, 4.0], [[0, 0, 0], [1, 0, 0], [2, 0, 0]],
                                          "STEP", "translation"),
                  "scale": ia.Curve([0.0], [[1.0, 1.0, 1.0]], "STEP", "scale")}  # rest: ignored
        track, _ = ia.encode_track(skel, 0, curves, None, 4.0)
        self.assertEqual(track["anim_type"], 1)
        self.assertEqual(track["translation_interpolation"], 0)
        self.assertEqual(eg.sample_track(track, 3.9)["translation"], [1.0, 0.0, 0.0])
        self.assertEqual(track["keyframes"][-1]["time"], 4.0)


class GltfFileTests(unittest.TestCase):
    def test_glb_and_missing_bin_are_explained(self):
        with tempfile.TemporaryDirectory() as d:
            glb = Path(d) / "x.glb"
            glb.write_bytes(b"glTF")
            with self.assertRaisesRegex(ia.ImportError_, "glTF Separate"):
                ia.load_gltf(glb)
            sep = Path(d) / "x.gltf"
            sep.write_text(json.dumps({"buffers": [{"uri": "x.bin", "byteLength": 4}]}))
            with self.assertRaisesRegex(ia.ImportError_, "not next to it"):
                ia.load_gltf(sep)
            (Path(d) / "x.bin").write_bytes(b"\0" * 4)
            self.assertEqual(ia.load_gltf(sep)[1], b"\0" * 4)


@unittest.skipUnless(HAVE_REAL, "no retail disc (set MSSB_DISC)")
class DiscTests(unittest.TestCase):
    """Bowser Jr. (19), track 15 sequence 0: the Minigames preview's Action."""

    @classmethod
    def setUpClass(cls):
        import mssb_files
        cls.mf = mssb_files
        _, cls.cat = mssb_files.open_catalog(REAL)
        body = cls.cat.data(cls.cat.find("subfile.%d" % (19 * 19)))
        cls.bank_data = cls.cat.data(cls.cat.find("subfile.%d" % (19 * 19 + 15)))
        bank = animations.parse_bank(cls.bank_data, keyframes=True)
        layout = animations.parse_layout(body)
        doc, buf, layout, handles, poses = eg.skeleton(body, 19, markers=False)
        eg.add_animation(doc, buf, bank, 0, layout, handles, poses, eg.animation_name(15, 0))
        buf.finish(doc)
        cls.doc = doc
        cls.blob = base64.b64decode(doc["buffers"][0]["uri"].split(",", 1)[1])

    def fresh(self):
        return json.loads(json.dumps(self.doc)), bytearray(self.blob)

    def test_unedited_export_changes_nothing(self):
        files, report = ia.bank_files(self.cat, self.doc, self.blob, 19, log=lambda m: None)
        self.assertEqual(files, {})
        self.assertEqual(report["actions"][0]["tracks"], {})

    def test_one_bone_edit_rewrites_one_track_and_both_copies(self):
        doc, blob = self.fresh()
        anim = doc["animations"][0]
        node = next(i for i, n in enumerate(doc["nodes"]) if n["name"] == "bone_23")
        sampler = next(anim["samplers"][c["sampler"]] for c in anim["channels"]
                       if c["target"] == {"node": node, "path": "rotation"})
        rx = axis_angle([1, 0, 0], 30)
        rows = ia.accessor(doc, blob, sampler["output"])
        acc = doc["accessors"][sampler["output"]]
        start = doc["bufferViews"][acc["bufferView"]]["byteOffset"]
        import struct
        flat = [x for q in rows for x in eg.multiply(q, rx)]
        struct.pack_into("<%df" % len(flat), blob, start, *flat)
        files, report = ia.bank_files(self.cat, doc, bytes(blob), 19, log=lambda m: None)
        # tracks 7 and 16 hold identical copies of sequence 0 on retail: mirrored
        self.assertEqual(sorted(files), ["master.451", "subfile.368", "subfile.376", "subfile.377"])
        self.assertEqual(files["master.451"], files["subfile.376"])
        self.assertEqual(list(report["actions"][0]["tracks"]), [23])
        self.assertEqual(report["actions"][0]["mirrored"], ["t7_s00", "t16_s00"])
        edited = ia.sequence_data(animations.parse_bank(files["subfile.376"], True)["sequences"][0])
        for copy in ("subfile.368", "subfile.377"):
            self.assertEqual(ia.sequence_data(
                animations.parse_bank(files[copy], True)["sequences"][0]), edited)
        old = animations.parse_bank(self.bank_data, keyframes=True)
        new = animations.parse_bank(files["subfile.376"], keyframes=True)
        for s_old, s_new in zip(old["sequences"], new["sequences"]):
            for a, b in zip(s_old["tracks"], s_new["tracks"]):
                if s_old["id"] == 0 and a["bone_id"] == 23:
                    self.assertNotEqual(a["keyframes"][0]["channels"], b["keyframes"][0]["channels"])
                    continue
                strip = lambda t: [(k["time"], k["channels"], k["auxiliary"]) for k in t["keyframes"]]
                self.assertEqual(strip(a), strip(b))

    def test_unknown_bone_names_are_refused(self):
        doc, blob = self.fresh()
        node = next(n for n in doc["nodes"] if n["name"] == "bone_23")
        node["name"] = "upper_arm"
        with self.assertRaisesRegex(ia.ImportError_, "no node for bone"):
            ia.bank_files(self.cat, doc, bytes(blob), 19, log=lambda m: None)

    def test_missing_action_is_refused(self):
        with self.assertRaisesRegex(ia.ImportError_, "no Action named"):
            ia.bank_files(self.cat, self.doc, self.blob, 19, ["t2_s02"], log=lambda m: None)

    def test_reoriented_bones_are_converted(self):
        """A tool that re-orients joints (rest and keys both carry a frame change c per bone)
        imports to the same bank as the original file."""
        doc, blob = self.fresh()
        import struct
        names = {i: n["name"] for i, n in enumerate(doc["nodes"])}
        parent = {c: i for i, n in enumerate(doc["nodes"]) for c in n.get("children", [])}
        frames = {i: eg.unit(axis_angle([0.3, 0.9, 0.1], 17 * (k % 5) + 5))
                  for k, i in enumerate(sorted(names))}

        def fix_rotation(i, q):
            cp = frames.get(parent.get(i), [0, 0, 0, 1]) if i in parent else [0, 0, 0, 1]
            return eg.multiply(eg.multiply(ia.conj(cp), q), frames[i])

        def fix_translation(i, v):
            cp = frames.get(parent.get(i), [0, 0, 0, 1]) if i in parent else [0, 0, 0, 1]
            return ia.rotate(ia.conj(cp), v)
        for i, n in enumerate(doc["nodes"]):
            n["rotation"] = fix_rotation(i, n.get("rotation", [0, 0, 0, 1]))
            n["translation"] = fix_translation(i, n.get("translation", [0, 0, 0]))
        for ch in doc["animations"][0]["channels"]:
            s = doc["animations"][0]["samplers"][ch["sampler"]]
            i, path = ch["target"]["node"], ch["target"]["path"]
            if path not in ("rotation", "translation") or s["interpolation"] == "CUBICSPLINE":
                continue
            rows = ia.accessor(doc, blob, s["output"])
            rows = [fix_rotation(i, r) if path == "rotation" else fix_translation(i, r)
                    for r in rows]
            acc = doc["accessors"][s["output"]]
            start = doc["bufferViews"][acc["bufferView"]]["byteOffset"]
            flat = [x for r in rows for x in r]
            struct.pack_into("<%df" % len(flat), blob, start, *flat)
        logs = []
        files, report = ia.bank_files(self.cat, doc, bytes(blob), 19, log=logs.append)
        self.assertTrue(any("re-oriented" in m for m in logs))
        changed = report["actions"][0]["tracks"]
        # only the CUBICSPLINE translation bone (left un-reoriented above) may differ
        self.assertTrue(set(changed) <= {4}, changed)


def export(cat, character, targets):
    """(doc, blob) of a glTF holding the Actions of [(track, sequence)] as export_gltf writes them."""
    body = cat.data(cat.find("subfile.%d" % (character * 19)))
    doc, buf, layout, handles, poses = eg.skeleton(body, character, markers=False)
    for track, seq in targets:
        bank = animations.parse_bank(cat.data(cat.find("subfile.%d" % (character * 19 + track))),
                                     keyframes=True)
        eg.add_animation(doc, buf, bank, seq, layout, handles, poses, eg.animation_name(track, seq))
    buf.finish(doc)
    return doc, bytearray(base64.b64decode(doc["buffers"][0]["uri"].split(",", 1)[1]))


def turn_bone(doc, blob, anim_index, bone, degrees):
    """Rotate every rotation key of bone_<bone> in one Action by `degrees` about X."""
    import struct
    anim = doc["animations"][anim_index]
    node = next(i for i, n in enumerate(doc["nodes"]) if n["name"] == "bone_%d" % bone)
    sampler = next(anim["samplers"][c["sampler"]] for c in anim["channels"]
                   if c["target"] == {"node": node, "path": "rotation"})
    acc = doc["accessors"][sampler["output"]]
    start = doc["bufferViews"][acc["bufferView"]].get("byteOffset", 0) + acc.get("byteOffset", 0)
    rx = axis_angle([1, 0, 0], degrees)
    flat = [x for q in ia.accessor(doc, blob, sampler["output"]) for x in eg.multiply(q, rx)]
    struct.pack_into("<%df" % len(flat), blob, start, *flat)


@unittest.skipUnless(HAVE_REAL, "no retail disc (set MSSB_DISC)")
class MirrorTests(unittest.TestCase):
    """Mario (0): tracks 2, 9 and 10 hold identical copies of batting sequences 0-5 on retail;
    sequence 6 of track 10 differs (a placeholder pose)."""

    @classmethod
    def setUpClass(cls):
        import mssb_files
        _, cls.cat = mssb_files.open_catalog(REAL)
        cls.retail = {t: animations.parse_bank(cls.cat.data(cls.cat.find("subfile.%d" % t)), True)
                      for t in (2, 9, 10)}

    def decoded(self, files, track, seq):
        data = files.get("subfile.%d" % track)
        bank = animations.parse_bank(data, True) if data else self.retail[track]
        return ia.sequence_data(bank["sequences"][seq])

    def edit(self, targets, turns, **kw):
        doc, blob = export(self.cat, 0, targets)
        for index, degrees in turns:
            turn_bone(doc, blob, index, 23, degrees)
        return ia.bank_files(self.cat, doc, bytes(blob), 0, log=lambda m: None, **kw)

    def assert_untouched_except(self, files, track, seqs):
        """Every sequence of a bank but `seqs` decodes as on retail."""
        new = animations.parse_bank(files["subfile.%d" % track], True)
        for a, b in zip(self.retail[track]["sequences"], new["sequences"]):
            if a["id"] not in seqs:
                self.assertEqual(ia.sequence_data(a), ia.sequence_data(b), (track, a["id"]))

    def test_track10_edit_lands_in_its_track2_copy(self):
        files, report = self.edit([(10, 2)], [(0, 30)])
        self.assertEqual(sorted(files), ["subfile.10", "subfile.2", "subfile.9"])
        self.assertEqual(report["actions"][0]["mirrored"], ["t2_s02", "t9_s02"])
        edited = self.decoded(files, 10, 2)
        self.assertNotEqual(edited, ia.sequence_data(self.retail[10]["sequences"][2]))
        self.assertEqual(self.decoded(files, 2, 2), edited)
        self.assertEqual(self.decoded(files, 9, 2), edited)
        for track in (2, 9, 10):
            self.assert_untouched_except(files, track, {2})
        self.assertIn("also written to t2_s02 (identical copy in the input disc)",
                      ia.summary(report))

    def test_no_mirror_leaves_the_copy(self):
        files, report = self.edit([(10, 2)], [(0, 30)], mirror=False)
        self.assertEqual(sorted(files), ["subfile.10"])
        self.assertEqual(report["actions"][0]["mirrored"], [])
        self.assertNotIn("also written", ia.summary(report))

    def test_differing_copy_is_not_mirrored(self):
        # sequence 6: track 9 holds the same animation as track 2, track 10 a placeholder
        self.assertNotEqual(ia.sequence_data(self.retail[2]["sequences"][6]),
                            ia.sequence_data(self.retail[10]["sequences"][6]))
        files, report = self.edit([(2, 6)], [(0, 30)])
        self.assertEqual(sorted(files), ["subfile.2", "subfile.9"])
        self.assertEqual(report["actions"][0]["mirrored"], ["t9_s06"])
        self.assertEqual(report["warnings"], [])

    def test_both_copies_in_the_gltf_are_imported_as_given(self):
        files, report = self.edit([(2, 2), (10, 2)], [(0, 30), (1, -20)])
        two, ten = self.decoded(files, 2, 2), self.decoded(files, 10, 2)
        self.assertNotEqual(two, ten)
        for a in report["actions"]:
            self.assertEqual(list(a["tracks"]), [23])
            self.assertEqual(a["mirrored"], [])
        # track 9's copy is claimed by both edits, which disagree: left as on retail
        self.assertEqual(self.decoded(files, 9, 2), ia.sequence_data(self.retail[9]["sequences"][2]))
        self.assertEqual(len(report["warnings"]), 2, report["warnings"])
        self.assertTrue(any("edits them differently" in w for w in report["warnings"]))

    def test_placeholder_pose_is_not_mirrored(self):
        """Track 10's sequence 6 is the pose that also fills its sequences 7, 27 and 28 (and
        sequence 6 of other banks): not one animation, so not copied."""
        files, report = self.edit([(10, 6)], [(0, 30)])
        self.assertEqual(sorted(files), ["subfile.10"])
        self.assertIn("placeholder pose", report["actions"][0]["not_mirrored"])

    def test_mirror_into_track15_writes_the_aram_copy_too(self):
        files, report = self.edit([(7, 0)], [(0, 30)])
        self.assertEqual(sorted(files), ["master.432", "subfile.15", "subfile.16", "subfile.7"])
        self.assertEqual(files["master.432"], files["subfile.15"])

    def test_unedited_copy_in_the_gltf_takes_the_edit(self):
        """An --all-animations style glTF holds both copies; only one is edited."""
        files, report = self.edit([(2, 2), (10, 2)], [(1, 30)])
        edited = self.decoded(files, 10, 2)
        self.assertEqual(self.decoded(files, 2, 2), edited)
        self.assertEqual(self.decoded(files, 9, 2), edited)
        two = next(a for a in report["actions"] if a["track"] == 2)
        self.assertEqual(two["mirrored_from"], ["t10_s02"])
        self.assertEqual(report["warnings"], [])


if __name__ == "__main__":
    unittest.main()
