#!/usr/bin/env python3
"""Dolphin input movies (.dtm, Dolphin 2503 `DTMHeader`) from scenario steps, and back.

    py dtm.py build scenarios/tier1_preview.json out.dtm [--drop POLL]
    py dtm.py steps recorded.dtm            # print a GUI-recorded movie as scenario steps

A movie is a 256-byte header and one 8-byte GameCube pad record per SI poll. The header pins the
deterministic configuration (single core, DSP HLE, fast disc, JIT, fresh memory card) because
bSaveConfig is set, and leaves the MD5 zero so the same movie plays on any disc. Steps are
{"at": poll, "hold": polls, "buttons": [...], "stick": [x, y]}; polls outside every step press
nothing. The movie ends after the last step plus `tail` polls; Dolphin then returns to the
(idle) live pad.
"""
import argparse
import json
from pathlib import Path
import struct

BUTTONS = ("Start", "A", "B", "X", "Y", "Z", "Up", "Down", "Left", "Right", "L", "R")
CONNECTED = 1 << 14
RECORD = struct.Struct("<H6B")
START_TIME = 946684800  # 2000-01-01; during playback the RTC is this plus emulated time


def header(polls):
    h = bytearray(256)
    h[0:4] = b"DTM\x1a"
    h[4:10] = b"GYQE01"
    h[11] = 1          # controllers: GC pad in port 1
    h[12] = 0          # bFromSaveState
    struct.pack_into("<QQQQI", h, 13, polls, polls, 0, 0, 0)  # frames, inputs, lag, VI, rerecords
    h[49:54] = b"emutest"[:5]
    h[81:84] = b"OGL"
    h[97:100] = b"HLE"
    # md5 (113..128) zero: no disc checksum
    struct.pack_into("<Q", h, 129, START_TIME)
    h[137:151] = bytes([1,   # bSaveConfig: the settings below are applied
                        1,   # bSkipIdle
                        0,   # bDualCore
                        0,   # bProgressive
                        1,   # bDSPHLE
                        1,   # bFastDiscSpeed
                        1,   # CPUCore: JIT64
                        1,   # bEFBAccessEnable
                        1,   # bEFBCopyEnable
                        0,   # bSkipEFBCopyToRam
                        0,   # bEFBCopyCacheEnable
                        0,   # bEFBEmulateFormatChanges
                        0,   # bImmediateXFB
                        0])  # bSkipXFBCopyToRam
    h[151] = 1         # memcards: slot A
    h[152] = 1         # bClearSave: fresh card every playback
    h[160] = 1         # bUseFMA
    struct.pack_into("<Q", h, 237, 1 << 62)  # tickCount: never end on ticks
    return bytes(h)


def records(steps, tail=60):
    """One (buttons, stick_x, stick_y) per poll."""
    end = max((s["at"] + s.get("hold", 1) for s in steps), default=0) + tail
    polls = [[0, 128, 128] for _ in range(end)]
    for s in steps:
        bits = 0
        for name in s.get("buttons", []):
            bits |= 1 << BUTTONS.index(name)
        x, y = s.get("stick", [128, 128])
        for p in range(s["at"], s["at"] + s.get("hold", 1)):
            polls[p][0] |= bits
            if (x, y) != (128, 128):
                polls[p][1:] = [x, y]
    return polls


def build(steps, tail=60, drop=None):
    """The .dtm bytes; `drop` removes the record of one poll (the N5 desync control)."""
    polls = records(steps, tail)
    if drop is not None:
        del polls[drop]
    body = b"".join(RECORD.pack(b | CONNECTED, 0, 0, x, y, 128, 128) for b, x, y in polls)
    return header(len(polls)) + body


def input_steps(scenario):
    """The input steps of a scenario (steps that press something)."""
    return [s for s in scenario["steps"] if "at" in s and ("buttons" in s or "stick" in s)]


def to_steps(data):
    """Turn a movie back into steps (runs of identical non-idle records)."""
    if data[:4] != b"DTM\x1a":
        raise ValueError("not a .dtm")
    steps = []
    last = None
    for i in range(256, len(data) - 7, 8):
        bits, _, _, x, y, _, _ = RECORD.unpack_from(data, i)
        poll = (i - 256) // 8
        key = (bits & 0xFFF, x, y)
        if key == (0, 128, 128):
            last = None
            continue
        if key == last:
            steps[-1]["hold"] += 1
            continue
        step = {"at": poll, "hold": 1,
                "buttons": [n for k, n in enumerate(BUTTONS) if bits >> k & 1]}
        if (x, y) != (128, 128):
            step["stick"] = [x, y]
        steps.append(step)
        last = key
    return steps


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="cmd", required=True)
    b = sub.add_parser("build")
    b.add_argument("scenario", type=Path)
    b.add_argument("out", type=Path)
    b.add_argument("--drop", type=int, help="leave out the record of this poll")
    s = sub.add_parser("steps")
    s.add_argument("movie", type=Path)
    args = parser.parse_args()
    if args.cmd == "build":
        scenario = json.loads(args.scenario.read_text())
        args.out.write_bytes(build(input_steps(scenario), scenario.get("tail", 60), args.drop))
    else:
        print(json.dumps(to_steps(args.movie.read_bytes()), indent=1))


if __name__ == "__main__":
    main()
