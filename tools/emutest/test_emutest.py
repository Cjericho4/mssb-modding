"""Unit tests for the host side of emutest (no Docker, no disc): py -m unittest test_emutest"""
from pathlib import Path
import struct
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "datamap"))
import addr  # noqa: E402
import dtm  # noqa: E402
import emutest  # noqa: E402
import fixtures  # noqa: E402
import scenario as sc  # noqa: E402

DTK = HERE.parent.parent.parent / "mssb-dtk"


class DtmTest(unittest.TestCase):
    def test_header_and_records(self):
        steps = [{"at": 10, "hold": 4, "buttons": ["A"]},
                 {"at": 20, "hold": 2, "buttons": ["Start", "Down"], "stick": [200, 128]}]
        data = dtm.build(steps, tail=5)
        self.assertEqual(data[:4], b"DTM\x1a")
        self.assertEqual(data[4:10], b"GYQE01")
        polls = (len(data) - 256) // 8
        self.assertEqual(polls, 27)
        self.assertEqual(struct.unpack_from("<Q", data, 21)[0], polls)   # inputCount
        self.assertEqual(data[113:129], bytes(16))                       # no MD5 check
        self.assertEqual(data[139], 0)                                   # single core
        self.assertEqual(struct.unpack_from("<Q", data, 237)[0], 1 << 62)
        self.assertEqual(dtm.to_steps(data), steps)

    def test_drop(self):
        steps = [{"at": 10, "hold": 4, "buttons": ["A"]}]
        self.assertEqual(dtm.to_steps(dtm.build(steps, drop=[0, 1]))[0]["at"], 8)


class ScenarioTest(unittest.TestCase):
    def setUp(self):
        self.routes = sc.load_routes()
        self.scen = sc.load_scenario("tier1_preview")

    def test_polls(self):
        steps = sc.input_steps(self.routes, self.scen["routes"], {})
        self.assertEqual(steps[0], {"at": 1200, "hold": 4, "buttons": ["A"]})
        # minigames route starts at 1700: Down at +23 -> frame 1723 -> poll 2*(1723+2)
        self.assertIn({"at": 3450, "hold": 4, "buttons": ["Down"]}, steps)

    def test_route_order(self):
        with self.assertRaises(ValueError):
            sc.timeline(self.routes, ["minigames"])

    def test_compile(self):
        plan, movie, cps = sc.compile_plan(self.scen, self.routes)
        self.assertEqual([c["id"] for c in cps], ["main_menu", "minigames_chosen", "minigame_list",
                                                  "preview_requested", "preview_ready"])
        self.assertEqual(plan["captures"][0]["anchor"]["after"], "preview")
        self.assertEqual(plan["captures"][0]["bones"]["slot_ptr"], 0x8036E548 + 0x2C50)
        self.assertEqual(cps[-1]["all"]["slot0_char"], 19)

    def test_arrivals(self):
        cps = [{"id": "a", "kind": "input", "all": {"x": 1}, "window": [100, 200]},
               {"id": "b", "kind": "load", "break": "brk", "regs": {"3": 19}, "window": [100, 300]},
               {"id": "c", "kind": "load", "all": {"y": 0}, "after": "b", "window": [100, 300]}]
        events = [{"retrace": 120, "epoch": 0, "kind": "watch", "name": "x", "value": 1},
                  {"retrace": 5, "epoch": 1, "kind": "watch", "name": "y", "value": 0},
                  {"retrace": 150, "epoch": 1, "kind": "watch", "name": "x", "value": 1},
                  {"retrace": 210, "epoch": 1, "kind": "break", "name": "brk", "regs": {"3": 19}},
                  {"retrace": 220, "epoch": 1, "kind": "watch", "name": "y", "value": 2},
                  {"retrace": 230, "epoch": 1, "kind": "watch", "name": "y", "value": 0}]
        # the epoch-0 event (before the game's VIInit) is ignored; y=0 before b does not count
        self.assertEqual(sc.arrivals(events, cps), {"a": 150, "b": 210, "c": 230})

    def test_n5_drops_one_frame_of_polls(self):
        self.assertEqual(fixtures.drop_polls({"frame": 500}), [1004, 1005])


class AddrTest(unittest.TestCase):
    def test_resolve(self):
        self.assertEqual(addr.resolve("g_hugeAnimStruct+0x2D77"), 0x8036E548 + 0x2D77)
        self.assertEqual(addr.resolve("0x80000000"), 0x80000000)
        with self.assertRaises(KeyError):
            addr.resolve("nope")

    @unittest.skipUnless((DTK / "config" / "GYQE01" / "symbols.txt").exists(), "no mssb-dtk")
    def test_table_matches_symbols(self):
        self.assertEqual(addr.verify(DTK), [])


class ExactCurveTest(unittest.TestCase):
    """export_gltf's samplers, evaluated by pose._sample, reproduce sample_track at any time."""

    def key(self, time, name, value, inside=None, out=None, ease=(0, 0)):
        aux = {name: {"in": inside, "out": out, "ease": list(ease)}} if inside else {}
        return {"time": time, "channels": {name: value}, "auxiliary": aux}

    def track(self, keys, name, mode):
        shift = 4 if name == "quaternion" else 0
        return {"keyframes": keys, "interpolation": mode << shift, "scale_interpolation": 0,
                "rotation_interpolation": mode if name == "quaternion" else 0, "duration": 9}

    def check(self, track, channel, path):
        import pose
        import export_gltf as eg
        kind, times, values, tin, tout = eg.channel_curve(track, channel)
        rows = values if kind != "CUBICSPLINE" else [
            v for a, x, b in zip(tin, values, tout) for v in (a, x, b)]
        for i in range(91):
            t = i * 0.1
            want = eg.sample_track(track, t)[channel]
            got = pose._sample([[x / 30] for x in times], rows, t / 30, path, kind)
            for a, b in zip(want, got):
                self.assertAlmostEqual(a, b, places=9, msg="%s mode at t=%g" % (kind, t))

    def test_translation_modes(self):
        keys = [self.key(0, "translation", [0, 1, 2], [0, 0, 0], [3, -1, 0.5]),
                self.key(4, "translation", [5, 0, 1], [1, 2, -2], [0.5, 0.5, 0.5]),
                self.key(9, "translation", [2, 2, 2], [-1, 0, 1], [0, 0, 0])]
        for mode in (0, 1, 2, 3):
            self.check(self.track(keys, "translation", mode), "translation", "translation")

    def test_rotation_modes(self):
        import math
        h = math.sqrt(0.5)
        keys = [self.key(0, "quaternion", [0, 0, 0, 1]), self.key(4, "quaternion", [0, h, 0, h]),
                self.key(9, "quaternion", [h, 0, 0, h])]
        for mode in (0, 6):
            self.check(self.track(keys, "quaternion", mode), "quaternion", "rotation")

    def test_inexpressible_modes_are_resampled(self):
        import export_gltf as eg
        q = [0, 0, 0, 1]
        keys = [self.key(0, "quaternion", q, q, q), self.key(4, "quaternion", q, q, q)]
        self.assertIsNone(eg.channel_curve(self.track(keys, "quaternion", 4), "quaternion"))
        eased = [self.key(0, "translation", [0, 0, 0], [0] * 3, [1] * 3, (0, 0.25)),
                 self.key(4, "translation", [1, 1, 1], [1] * 3, [0] * 3, (0.25, 0))]
        self.assertIsNone(eg.channel_curve(self.track(eased, "translation", 3), "translation"))


class CompareTest(unittest.TestCase):
    T = {"slower_pct": 25, "slower_min_s": 10, "residual_factor": 2.0, "residual_floor": 1e-5}

    def test_flags(self):
        a = {"timings.total": 90.0, "bones.bank.S1.max_residual": 1e-6, "verdicts.boot": "PASS",
             "session.checkpoint_frames.main_menu": 1658}
        b = {"timings.total": 130.0, "bones.bank.S1.max_residual": 5e-4, "verdicts.boot": "FAIL/HANG",
             "session.checkpoint_frames.main_menu": 1660}
        flags = {k: f for k, _, _, f in emutest.regressions(a, b, "PASS", "FAIL", self.T)}
        self.assertEqual(flags, {"overall": "CHANGED", "timings.total": "SLOWER",
                                 "bones.bank.S1.max_residual": "RESIDUAL UP",
                                 "verdicts.boot": "CHANGED",
                                 "session.checkpoint_frames.main_menu": "MOVED"})

    def test_small_changes_pass(self):
        a = {"timings.total": 90.0, "bones.bank.S1.max_residual": 1e-6}
        b = {"timings.total": 95.0, "bones.bank.S1.max_residual": 3e-6}
        self.assertFalse([r for r in emutest.regressions(a, b, "PASS", "PASS", self.T) if r[3]])


if __name__ == "__main__":
    unittest.main()
