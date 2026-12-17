"""Run a dedicated OBS process and finalize its recording before closing it."""

import logging
import os
import socket
import subprocess
import time
from contextlib import contextmanager
from pathlib import Path
from threading import Event

import obsws_python as obs
from obsws_python.error import OBSSDKRequestError

# The SDK includes connection settings in informational log messages.
logging.getLogger("obsws_python").setLevel(logging.CRITICAL)


def ensure_idle(client):
    for status in (
        client.get_record_status,
        client.get_stream_status,
        client.get_virtual_cam_status,
        client.get_replay_buffer_status,
    ):
        try:
            active = status().output_active
        except OBSSDKRequestError as exc:
            if exc.code == 604 and status in (
                client.get_virtual_cam_status,
                client.get_replay_buffer_status,
            ):
                continue
            raise
        if active:
            raise RuntimeError(f"Leave OBS open. Active output from {status.__name__}")


@contextmanager
def recording(client, events, timeout=30):
    started, stopped, finalized = Event(), Event(), Event()
    paths = []

    def on_record_state_changed(data):
        if data.output_state == "OBS_WEBSOCKET_OUTPUT_STARTED":
            started.set()
        elif data.output_state == "OBS_WEBSOCKET_OUTPUT_STOPPED":
            paths.append(data.output_path)
            stopped.set()

    ensure_idle(client)
    events.callback.register(on_record_state_changed)
    client.start_record()
    try:
        if not started.wait(timeout) or not client.get_record_status().output_active:
            raise RuntimeError("OBS did not start recording")
        yield finalized
    finally:
        if stopped.is_set():
            raise RuntimeError("Recording ended before the rehearsal finished")
        result = client.stop_record()
        if not stopped.wait(timeout):
            raise TimeoutError("OBS has not finalized the recording. Leave it open.")
        deadline = time.monotonic() + timeout
        while client.get_record_status().output_active:
            if time.monotonic() >= deadline:
                raise TimeoutError("Recording remains active after the stop event")
            time.sleep(0.05)
        ensure_idle(client)
        path = Path(result.output_path)
        if paths != [str(path)] or not path.is_file() or not path.stat().st_size:
            raise RuntimeError("OBS did not confirm the same nonempty recording")
        finalized.set()
        print(f"Finalized {path}", flush=True)


@contextmanager
def studio(executable, port, directory):
    password = os.environ["OBS_WEBSOCKET_PASSWORD"]
    if not password:
        raise ValueError("Set the OBS WebSocket password")
    address = ("127.0.0.1", port)
    try:
        with socket.create_connection(address, timeout=1):
            raise RuntimeError("An OBS control endpoint is already running")
    except ConnectionRefusedError:
        pass
    options = {"host": address[0], "port": port, "password": password, "timeout": 10}
    with (directory / "obs.log").open("x") as log:
        env = os.environ.copy()
        del env["OBS_WEBSOCKET_PASSWORD"]
        process = subprocess.Popen(
            [executable],
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
            env=env,
        )
        deadline = time.monotonic() + 45
        while True:
            if process.poll() is not None:
                raise RuntimeError("OBS exited during startup")
            try:
                with socket.create_connection(address, timeout=1):
                    break
            except ConnectionRefusedError:
                if time.monotonic() >= deadline:
                    raise TimeoutError("Check the dedicated OBS WebSocket settings")
                time.sleep(0.1)
        finalized = None
        try:
            with (
                obs.ReqClient(**options) as client,
                obs.EventClient(**options) as events,
            ):
                while True:
                    try:
                        client.get_record_status()
                        break
                    except OBSSDKRequestError as exc:
                        if exc.code != 207 or time.monotonic() >= deadline:
                            raise
                        time.sleep(0.1)
                with recording(client, events) as finalized:
                    yield
        finally:
            if finalized is not None and finalized.is_set():
                process.terminate()
                if process.wait(timeout=30):
                    raise RuntimeError("OBS exited with an error")
                print("OBS exited cleanly", flush=True)
