"""The suite is tamper-evident: an edited threshold makes the run UNLOCKED (never PASS), and a
canary that passes (or fails in another class) makes it INVALID. Stdlib only:
    py -m unittest test_lock
"""
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import emutest  # noqa: E402
import lock  # noqa: E402

PASS = {"check": "boot", "status": "PASS", "class": None}
DET_OK = {"status": "PASS"}


class LockTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.root = self.tmp / "emutest"
        for name in ("emutest", "datamap", "modding"):
            shutil.copytree(HERE.parent / name, self.tmp / name,
                            ignore=shutil.ignore_patterns("__pycache__", "*.so", "*.pyd"))
        lock.write(self.root)

    def tearDown(self):
        shutil.rmtree(self.tmp)

    def test_repository_lock_matches(self):
        self.assertEqual(lock.verify(), [], "LOCK.json is stale: edit, run, `emutest.py lock`, "
                                            "commit as a relock")

    def test_fresh_lock_verifies(self):
        self.assertEqual(lock.verify(self.root), [])

    def test_edited_threshold_is_unlocked_never_pass(self):
        path = self.root / "thresholds.json"
        data = json.loads(path.read_text())
        data["bones"]["abs"] = 0.5  # quietly loosen the bone tolerance
        path.write_text(json.dumps(data))
        diffs = lock.verify(self.root)
        self.assertTrue(any("thresholds.json" in d for d in diffs))
        state = emutest.overall([PASS], DET_OK, {}, diffs)
        self.assertEqual(state, "UNLOCKED")
        self.assertNotEqual(state, "PASS")

    def test_edited_oracle_and_crlf(self):
        oracle = self.root / "oracles" / "frames.py"
        oracle.write_bytes(oracle.read_bytes().replace(b"\n", b"\r\n"))
        self.assertEqual(lock.verify(self.root), [], "a CRLF checkout must not unlock")
        oracle.write_text(oracle.read_text() + "\n# loosened\n")
        self.assertTrue(lock.verify(self.root))

    def test_imported_module_is_locked(self):
        names = set(lock.compute(self.root)["files"])
        for name in ("modding/clone_character.py", "datamap/formats.py", "datamap/stats.py",
                     "datamap/export_gltf.py", "datamap/animations.py"):
            self.assertIn(name, names)
        lzss = self.tmp / "modding" / "clone_character.py"
        lzss.write_text(lzss.read_text() + "\n# changed\n")
        self.assertTrue(any("clone_character" in d for d in lock.verify(self.root)))

    def test_dolphin_pin_change_unlocks(self):
        docker = self.root / "Dockerfile"
        docker.write_text(docker.read_text().replace("2503+dfsg-1+deb13u1", "2506"))
        self.assertTrue(any("dolphin_version" in d for d in lock.verify(self.root)))

    def test_failing_target_stays_fail_when_unlocked(self):
        fail = dict(PASS, status="FAIL", **{"class": "DESYNC"})
        self.assertEqual(emutest.overall([fail], DET_OK, {}, ["x changed"]), "FAIL")


class CanaryTest(unittest.TestCase):
    SPEC = {"expect": {"check": "bones.source.S1", "class": "ANIM_TRACK_DROPPED"},
            "pass": ["boot"]}

    def canary(self, status, cls):
        return [PASS, {"check": "bones.source.S1", "status": status, "class": cls}]

    def test_canary_failing_as_expected_is_ok(self):
        ok, _ = emutest.canary_outcome("N3", self.SPEC, self.canary("FAIL", "ANIM_TRACK_DROPPED"))
        self.assertTrue(ok)
        self.assertEqual(emutest.overall([PASS], DET_OK, {"N3": {"ok": ok}}, []), "PASS")

    def test_passing_canary_invalidates_the_run(self):
        ok, text = emutest.canary_outcome("N3", self.SPEC, self.canary("PASS", None))
        self.assertFalse(ok)
        self.assertEqual(emutest.overall([PASS], DET_OK, {"N3": {"ok": ok}}, []), "INVALID")

    def test_wrong_class_invalidates_the_run(self):
        ok, _ = emutest.canary_outcome("N3", self.SPEC, self.canary("FAIL", "SOURCE_MISMATCH"))
        self.assertFalse(ok)
        self.assertEqual(emutest.overall([PASS], DET_OK, {"N3": {"ok": ok}}, []), "INVALID")

    def test_nondeterministic_golden_invalidates(self):
        self.assertEqual(emutest.overall([PASS], {"status": "FAIL"}, {}, []), "INVALID")

    def test_skipped_oracle_is_inconclusive_never_pass(self):
        skip = {"check": "bones.bank.S1", "status": "SKIP", "class": None}
        self.assertEqual(emutest.overall([PASS, skip], DET_OK, {}, []), "INCONCLUSIVE")
        self.assertEqual(emutest.overall([PASS, dict(skip, allow_skip=True)], DET_OK, {}, []),
                         "PASS")

    def test_expected_fixture_failure(self):
        frames = {"check": "frames.S1", "status": "FAIL", "class": "FRAME_MISMATCH"}
        expect = {"frames.S1": "FAIL/FRAME_MISMATCH"}
        self.assertEqual(emutest.overall([PASS, frames], DET_OK, {}, [], expect=expect), "PASS")
        other = dict(frames, **{"class": "DESYNC"})
        self.assertEqual(emutest.overall([PASS, other], DET_OK, {}, [], expect=expect), "FAIL")
        self.assertEqual(emutest.overall([PASS, dict(PASS, check="frames.S1")], DET_OK, {}, [],
                                         expect=expect), "FAIL")

    def test_skipped_canaries_never_pass(self):
        self.assertEqual(emutest.overall([PASS], DET_OK, {}, [], guarded=False), "UNGUARDED")


if __name__ == "__main__":
    unittest.main()
