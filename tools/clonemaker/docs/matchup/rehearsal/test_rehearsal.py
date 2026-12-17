import json
import tempfile
import unittest
from pathlib import Path
from threading import Event
from types import SimpleNamespace
from unittest.mock import Mock, patch

from observe import capture, compare, rio_frames
from record import recording, studio
from run import watch


class ObserverTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.out = self.folder / "out.jsonl"
        self.play = [
            ("121", "0a", False, 0, 0),
            ("121", "0b", False, 0, 0),
            ("121", "0b", True, 0, 0),
        ]

    def test_distinct_final_and_duplicate_poll(self):
        self.assertEqual(
            capture([None, self.play[0], *self.play], self.out), ("121", 1, 0, 0)
        )
        self.assertEqual(len(self.out.read_text().splitlines()), 3)

    def test_reject_incomplete_or_stale_samples(self):
        a, b, final = self.play
        for i, entries in enumerate(
            [
                [b, final],
                [a, final],
                [a, None],
                [a, b],
                [a, ("122", *b[1:])],
                [a, b, (*final[:3], 0, 1)],
                [a, b, ("121", "1b", False, 0, 0)],
            ]
        ):
            with (
                self.subTest(entries=entries),
                self.assertRaises((ValueError, RuntimeError)),
            ):
                capture(entries, self.folder / str(i))

    def test_different_scores_fail_comparison(self):
        other = self.folder / "second"
        capture(self.play, self.out)
        capture([(*x[:3], 1, 0) for x in self.play], other)
        with self.assertRaises(ValueError):
            compare([self.out, other])

    def test_receipt_omits_private_fields_and_keeps_all_slots(self):
        snapshot = {}
        ready = Event()
        self.out.write_text(json.dumps({"format": "rio-broadcast-v1", "phase": "waiting"}))
        frames = rio_frames(self.out, ready, Event(), snapshot=snapshot)
        self.assertIsNone(next(frames))
        hud = {"Away Player": "private", "GameID": "12", "Event Num": "0b",
               "Home Score": 1, "Away Score": 0}
        for side in ("Away", "Home"):
            for i in range(9):
                hud[f"{side} Roster {i}"] = {"RosterID": i, "CharID": "DK", "Extra": "private"}
        self.out.write_text(json.dumps({
            "format": "rio-broadcast-v1", "phase": "frame", "gameOver": True,
            "hudSha256": "f" * 64, "hud": hud,
        }))
        self.assertEqual(next(frames), ("12", "0b", True, 0, 1))
        self.assertEqual(len(snapshot["hud"]), 22)
        self.assertNotIn("private", json.dumps(snapshot))

    def test_no_ready_for_already_live_feed(self):
        ready = Event()
        self.out.write_text(
            json.dumps({"format": "rio-broadcast-v1", "phase": "frame"})
        )
        with self.assertRaises(ValueError):
            next(rio_frames(self.out, ready, Event()))
        self.assertFalse(ready.is_set())

    def test_controller_cannot_start_before_both_observers(self):
        armed = []

        def observer(lock, ready, stop):
            armed.append(lock)
            ready.set()
            if not lock.wait(2):
                raise TimeoutError
            yield from self.play

        locks = [Event(), Event()]
        sources = [(str(i), observer, lock) for i, lock in enumerate(locks)]
        with patch("run.subprocess.Popen") as launch:

            def start(*args, **kwargs):
                self.assertCountEqual(armed, locks)
                for lock in locks:
                    lock.set()

            launch.side_effect = start
            watch(self.folder, sources, 3, ["start"])
            launch.assert_called_once()

    def test_failed_subscription_blocks_controller(self):
        def refused(*args):
            raise ConnectionError

        with (
            patch("run.subprocess.Popen") as launch,
            self.assertRaises(ConnectionError),
        ):
            try:
                watch(self.folder, [("board", refused, None)], 2, ["start"])
            finally:
                launch.assert_not_called()


class RecordingTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name)
        self.file = self.folder / "test.mkv"
        self.file.write_bytes(b"fixture")
        self.client, self.events = Mock(), Mock()
        self.active = SimpleNamespace(output_active=True)
        self.idle = SimpleNamespace(output_active=False)
        for name in ["stream", "virtual_cam", "replay_buffer"]:
            getattr(self.client, f"get_{name}_status").return_value = self.idle
        self.client.get_record_status.side_effect = [
            self.idle,
            self.active,
            self.active,
            self.idle,
            self.idle,
        ]
        self.client.start_record.side_effect = lambda: self.notify("STARTED")
        self.client.stop_record.side_effect = self.finalize

    def notify(self, state):
        callback = self.events.callback.register.call_args.args[0]
        callback(
            SimpleNamespace(
                output_state="OBS_WEBSOCKET_OUTPUT_" + state, output_path=str(self.file)
            )
        )

    def finalize(self):
        self.notify("STOPPED")
        return SimpleNamespace(output_path=str(self.file))

    def test_stop_even_on_controller_error(self):
        with (
            self.assertRaisesRegex(RuntimeError, "controller"),
            recording(self.client, self.events, 1) as finalized,
        ):
            raise RuntimeError("controller")
        self.assertTrue(finalized.is_set())
        self.client.stop_record.assert_called_once()
        self.assertEqual(self.client.get_record_status.call_count, 5)

    def test_no_change_to_active_stream(self):
        self.client.get_stream_status.__name__ = "get_stream_status"
        self.client.get_stream_status.return_value = self.active
        with self.assertRaises(RuntimeError), recording(self.client, self.events, 1):
            self.fail()
        self.client.start_record.assert_not_called()
        self.client.stop_record.assert_not_called()

    def test_missing_stop_acknowledgment_fails(self):
        self.client.stop_record.side_effect = None
        with self.assertRaises(TimeoutError), recording(self.client, self.events, 0.01):
            pass

    def test_empty_file_fails(self):
        self.file.write_bytes(b"")
        with self.assertRaises(RuntimeError), recording(self.client, self.events, 1):
            pass

    @patch.dict("os.environ", OBS_WEBSOCKET_PASSWORD="fixture")
    @patch("record.subprocess.Popen")
    @patch("record.socket.create_connection")
    def test_refuse_existing_control_endpoint(self, connect, spawn):
        with self.assertRaises(RuntimeError), studio("obs", 4455, self.folder):
            self.fail()
        spawn.assert_not_called()


if __name__ == "__main__":
    unittest.main()
