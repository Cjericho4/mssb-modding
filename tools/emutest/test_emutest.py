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


class PracticeTest(unittest.TestCase):
    """The practice scenes (proposal tools/datamap/emutest_proposal/practice)."""

    def setUp(self):
        self.routes = sc.load_routes()

    def test_grid_moves(self):
        g = sc.load_grids()["practice"]
        self.assertEqual(sc.grid_moves(g, 0), [])
        self.assertEqual(sc.grid_moves(g, 10), ["Down"] + ["Right"] * 10)   # Wario, measured
        self.assertEqual(sc.grid_moves(g, 4), ["Down"] + ["Right"] * 3 + ["Up"])  # Peach
        self.assertEqual(sc.grid_moves(g, 21), ["Down"] + ["Right"] * 9 + ["Down"])
        with self.assertRaises(ValueError):
            sc.grid_moves(g, 27)   # Hammer Bro: locked on a fresh card
        with self.assertRaises(ValueError):
            sc.grid_moves(g, 22)   # a colour variant has no cell

    def test_batting_plan(self):
        scen = sc.load_scenario("practice_batting")
        plan, movie, cps = sc.compile_plan(scen, self.routes, {"character": 10})
        s2, s3 = plan["captures"]
        self.assertEqual(s2["anchor"]["break"], "slot_fills")
        self.assertEqual(s2["anchor"]["regs"], {"4": 9, "5": 10, "6": 1})
        self.assertEqual(s2["anchor"]["until"]["offset"], addr.SLOT_ANIM)
        self.assertEqual(s3["anchor"]["follow"], "S2")
        self.assertEqual(s3["anchor"]["until"]["eq"], 77)
        # the movie lasts to the end of the run (movie_to_end)
        self.assertGreaterEqual((len(movie) - 256) // 8,
                                sc.POLLS_PER_FRAME * (plan["end_retrace"] + sc.POLL_OFFSET))
        steps = sc.input_steps(self.routes, scen["routes"], {"character": 10})
        start = 1700 + 760 + 430
        rights = [s for s in steps if s["buttons"] == ["Right"] and s["at"] >= 2 * start]
        self.assertEqual(len(rights), 10)

    def test_pitching_plan(self):
        plan, _, _ = sc.compile_plan(sc.load_scenario("practice_pitching"), self.routes)
        a = plan["captures"][0]["anchor"]
        self.assertEqual(a["all"], {"slot0_char": 0, "slot0_anim": 63})
        self.assertEqual(a["until"]["eq"], 66)


class HeapTest(unittest.TestCase):
    """The exhibition heap scene (proposal tools/datamap/emutest_proposal/exhibition_heap.patch)."""

    def test_plan(self):
        scen = sc.load_scenario("exhibition_heap")
        plan, movie, cps = sc.compile_plan(scen, sc.load_routes())
        self.assertTrue(plan["no_dump"])
        by = {b["name"]: b for b in plan["breaks"]}
        self.assertEqual(by["heap_alloc_lo"]["addr"], 0x800AD018)   # blr of _OSAllocFromHeap
        self.assertEqual(by["pool_exh"]["addr"], 0x80018740)        # bl of the 5H+10L pool
        self.assertEqual(by["heap_alloc_lo"]["limit"], 0)
        self.assertEqual(by["heap_alloc_lo"]["disarm"], {"watch": "slot0_anim", "eq": 66})
        self.assertNotIn("disarm", by["heap_set"])
        self.assertEqual(by["heap_alloc_lo"]["reads"][0]["addr"], 0x803C7898)
        self.assertEqual(plan["end_retrace"], 8000)

    def test_summary(self):
        from oracles import heap

        def ev(name, retrace, gap, low, regs):
            return {"kind": "break", "name": name, "retrace": retrace, "epoch": 1, "regs": regs,
                    "gap": gap, "low": low, "high": low + gap}
        events = [
            ev("pool_exh", 10, 5000, 0x1000, {"4": 0x400, "67": 1}),
            ev("heap_alloc_lo", 10, 3000, 0x1800, {"3": 0x1020, "7": 0x1420, "8": 0x1000, "67": 2}),
            ev("heap_alloc_hi", 11, 2000, 0x1800, {"3": 0x2200, "6": 0x2600, "7": 0x2200, "67": 3}),
            ev("heap_free", 12, 2600, 0x1200, {"3": 0x1220, "67": 4}),
            {"kind": "watch", "name": "heap_gap", "retrace": 20, "epoch": 1, "value": 1500},
            {"kind": "watch", "name": "heap_gap", "retrace": 2, "epoch": 0, "value": 0}]
        spec = {"breaks": ["heap_alloc_lo", "heap_alloc_hi", "heap_free"], "pools": ["pool_exh"]}
        s = heap.summary({"events": events}, spec)
        self.assertEqual((s["min_gap"], s["min_at"]["writer"]), (2000, "heap_alloc_hi"))
        self.assertEqual(s["pools"][0]["gap_after"], 3000)
        self.assertEqual(s["largest"][0]["size"], 0x400)
        self.assertEqual(s["min_watch_gap"], 1500)        # epoch 0 (before VIInit) is ignored
        self.assertEqual(heap.lowest(s)["gap"], 1500)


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
