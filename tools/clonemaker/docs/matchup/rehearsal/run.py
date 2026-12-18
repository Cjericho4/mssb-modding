"""Arm the observers before play and finish a private OBS recording after Final."""

import argparse
import json
import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from contextlib import nullcontext
from functools import partial
from pathlib import Path
from threading import Event

from observe import board_frames, capture, compare, rio_frames


def watch(folder, sources, timeout, command):
    stop = Event()
    jobs = []
    controller = None
    deadline = time.monotonic() + timeout
    with ThreadPoolExecutor(max_workers=len(sources)) as pool:
        try:
            for name, source, address in sources:
                ready = Event()
                path = folder / f"{name}.jsonl"
                frames = source(address, ready, stop)
                jobs.append((pool.submit(capture, frames, path), ready, path))
            launched = False
            final_deadline = None
            while True:
                for future, _, _ in jobs:
                    if future.done():
                        future.result()
                        if final_deadline is None:
                            final_deadline = time.monotonic() + 5
                if not launched and all(ready.is_set() for _, ready, _ in jobs):
                    if command:
                        env = os.environ.copy()
                        env.pop("OBS_WEBSOCKET_PASSWORD", None)
                        controller = subprocess.Popen(command, env=env)
                    print("READY", flush=True)
                    launched = True
                if controller and controller.poll() not in (None, 0):
                    raise RuntimeError(
                        f"Controller exited with {controller.returncode}"
                    )
                if all(f.done() for f, _, _ in jobs):
                    compare([path for _, _, path in jobs])
                    print("FINAL", *jobs[0][0].result(), flush=True)
                    return
                if final_deadline is not None and time.monotonic() >= final_deadline:
                    raise TimeoutError("An observer missed Final")
                if time.monotonic() >= deadline:
                    raise TimeoutError(
                        "Rehearsal timed out before all observers saw Final"
                    )
                stop.wait(0.025)
        finally:
            stop.set()
            if controller and controller.poll() is None:
                controller.terminate()
                controller.wait(timeout=10)


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--hud", type=Path)
    parser.add_argument("--helper-port", type=int)
    parser.add_argument("--obs", type=Path, help="Dedicated Linux OBS executable")
    parser.add_argument("--obs-port", type=int, default=4455)
    parser.add_argument("--timeout", type=int, default=3600)
    parser.add_argument("--post-roll", type=float, default=6)
    split = argv.index("--") if "--" in argv else len(argv)
    args = parser.parse_args(argv[:split])
    sources = []
    snapshot = {}
    if args.hud:
        sources.append(("rio", partial(rio_frames, snapshot=snapshot), args.hud))
    if args.helper_port:
        sources.append(("board", board_frames, args.helper_port))
    if not sources or args.timeout <= 0 or args.post_roll < 0:
        parser.error("Select a feed, a positive timeout and a nonnegative post-roll")
    args.directory.mkdir()
    session = nullcontext()
    if args.obs:
        from record import studio

        session = studio(args.obs, args.obs_port, args.directory)
    with session:
        watch(args.directory, sources, args.timeout, argv[split + 1 :])
        if snapshot:
            with (args.directory / "final.rio.json").open("x") as file:
                json.dump(snapshot, file)
        if args.obs:
            time.sleep(args.post_roll)


if __name__ == "__main__":
    main(sys.argv[1:])
