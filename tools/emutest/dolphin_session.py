#!/usr/bin/env python3
"""One Dolphin run inside the mssb-emutest image: Xvfb, `dolphin-emu --batch -m movie`, a GDB
observer and a MemoryWatcher listener, driven by a plan (JSON, compiled by scenario.py). Nothing
here knows about a scene, character or feature: the plan says what to watch, where to break,
when to capture and what to read.

    python3 dolphin_session.py --disc /disc/sys/main.dol --movie run.dtm --plan plan.json --out DIR

Plan keys (addresses are integers):
  end_retrace   stop when the VI retrace counter (counted from the game's VIInit) reaches this
  wall_timeout  seconds before the run is abandoned
  watch         [{name, addr, offsets, shift, mask, signed}]  MemoryWatcher: every change is an
                event stamped with the retrace it was seen on (the counter is watched first)
  breaks        [{name, addr, regs, reads, limit, disarm}]  breakpoints: each hit is an event with
                the registers (64 PC, 67 LR) and reads; removed after `limit` hits (0: never),
                or from the retrace on which the watch `disarm: {watch, eq}` took that value
                (frequent breaks that matter only until then; a `disarm` event is logged)
  crash         [{name, addr}]  breakpoints that end the run (the CRASH class)
  captures      [{id, anchor: {all: {watch: value}, after: break} | {break} |
                 {follow: capture | break: name, regs: {n: v} | all: ..., after: break;
                 until: {slot_ptr, offset, type, eq}, max_frames}, frames,
                 bones: {slot_ptr}, reads}]  from the anchor: keep `frames` dumped frames and,
                with bones, read that slot's actor at every retrace callback. A follow
                capture starts after another one ends (or a matching breakpoint hit, or the
                watch condition), at the
                first retrace callback where
                the slot field equals `eq` (read with the CPU held: exact)
  snapshots     [{name, addr, size}]  memory saved to snapshots/<name>.bin at the end
  keep_last     also keep the last N dumped frames (frames/last/)
A read is {name, addr, size} (hex) or {name, addr, type: u8|s8|u16|s16|u32|s32|f32}.

Writes DIR/session.json and DIR/frames/<capture>/NNNN.png; every other frame is deleted. The
emulator is never paused by wall-clock logic: all stops are breakpoints or explicit interrupts,
so a run is a pure function of (disc, Dolphin build, config, movie).
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import select
import shutil
import socket
import struct
import subprocess
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
import addr  # noqa: E402
import gdb as gdblib  # noqa: E402

RETRACE_COUNT = addr.resolve("retraceCount")  # VI retraceCount (vi.c, .sbss)
RETRACE_CALLBACK = addr.resolve("fn_800A84C4")  # VI pre-retrace callback: main loop asleep
PORT = 9123
TYPES = {"u8": ">B", "s8": ">b", "u16": ">H", "s16": ">h", "u32": ">I", "s32": ">i", "f32": ">f"}


def write_config(user, plan):
    """Every INI from scratch: single core, OpenGL, IR 1, PNG frame dumps, no audio, debugger
    on (breakpoints need DebugModeEnabled), GDB stub, no panic dialogs, OSReport to a log."""
    cfg = user / "Config"
    cfg.mkdir(parents=True, exist_ok=True)
    (cfg / "Dolphin.ini").write_text("""[Core]
GFXBackend = OGL
CPUThread = False
SIDevice0 = 6
SIDevice1 = 0
SIDevice2 = 0
SIDevice3 = 0
EnableCheats = False
[General]
GDBPort = %d
[Movie]
DumpFrames = %s
PauseMovie = False
[DSP]
Backend = No Audio Output
[Interface]
ConfirmStop = False
DebugModeEnabled = True
UsePanicHandlers = False
OnScreenDisplayMessages = False
[Analytics]
PermissionAsked = True
Enabled = False
[AutoUpdate]
UpdateTrack =
""" % (PORT, "False" if plan.get("no_dump") else "True"))
    (cfg / "GFX.ini").write_text("[Settings]\nInternalResolution = 1\nDumpFramesAsImages = True\n")
    (cfg / "Logger.ini").write_text("[Options]\nWriteToFile = True\nWriteToConsole = False\n"
                                    "Verbosity = 2\n[Logs]\nOSREPORT_HLE = True\nOSREPORT = True\n")
    (cfg / "Qt.ini").write_text("[MainWindow]\nshowGameList=false\n")
    watch = user / "MemoryWatcher"
    watch.mkdir(exist_ok=True)
    lines = ["%X" % RETRACE_COUNT]
    for w in plan.get("watch", []):
        lines.append(" ".join(["%X" % w["addr"]] + ["%X" % o for o in w.get("offsets", [])]))
    (watch / "Locations.txt").write_text("\n".join(lines) + "\n")
    return lines


def do_reads(g, reads):
    """{name: value} for a list of reads, in one pipelined round trip."""
    if not reads:
        return {}
    data = g.read_batch([(r["addr"], struct.calcsize(TYPES[r["type"]]) if "type" in r
                          else r["size"]) for r in reads])
    out = {}
    for r, d in zip(reads, data):
        out[r["name"]] = struct.unpack(TYPES[r["type"]], d)[0] if "type" in r else d.hex()
    return out


class Session:
    def __init__(self, args, plan):
        self.args, self.plan = args, plan
        self.out = Path(args.out)
        self.user = Path(args.user)
        self.events = []
        self.captures = {}
        self.bones = {}
        self.retrace = 0
        self.epoch = 0
        self.values = {}
        self.crash = None
        self.timings = {}
        self.pending_capture = None
        self.seen_breaks = set()
        self.breaks = []
        self.arming = set()  # captures polling for their `until` (no re-entry from handle_stop)

    # --- MemoryWatcher ----------------------------------------------------------------
    def open_watcher(self, lines):
        path = str(self.user / "MemoryWatcher" / "MemoryWatcher")
        try:
            os.unlink(path)
        except OSError:
            pass
        self.mw = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.mw.setsockopt(socket.SOL_SOCKET, socket.SO_RCVBUF, 1 << 22)
        self.mw.bind(path)
        self.mw.setblocking(False)
        self.mw_watch = {lines[0]: None}
        for line, w in zip(lines[1:], self.plan.get("watch", [])):
            self.mw_watch[line] = w

    def pump_watcher(self):
        """Drain the MemoryWatcher socket. Dolphin sends blocking datagrams from the CPU
        thread, so the emulator stalls if this is not called at every stop and while waiting."""
        while True:
            try:
                data = self.mw.recv(65536).decode()
            except BlockingIOError:
                return
            parts = data.split("\n")
            for line, value in zip(parts[0::2], parts[1::2]):
                if line not in self.mw_watch:
                    continue
                value = int(value, 16)
                w = self.mw_watch[line]
                if w is None:
                    if value < self.retrace - 60:  # VIInit again: the game proper starts
                        self.epoch += 1
                    self.retrace = value
                    continue
                value = (value >> w.get("shift", 0)) & w.get("mask", 0xFFFFFFFF)
                if w.get("signed") and value >= (w["mask"] + 1) // 2:
                    value -= w["mask"] + 1
                if self.values.get(w["name"]) != value:
                    self.values[w["name"]] = value
                    for b in self.breaks:
                        if b.get("disarm", {}).get("watch") == w["name"] and \
                                b["disarm"]["eq"] == value and "disarm_at" not in b:
                            self.disarm(b)
                    self.events.append({"retrace": self.retrace, "epoch": self.epoch,
                                        "kind": "watch", "name": w["name"], "value": value})
                    self.check_anchors()

    def disarm(self, b):
        """Stop logging break b from the retrace the watch was stamped with (deterministic; the
        watch reaches us a few frames late, so hits logged since then are dropped again); the
        breakpoint itself is removed at its next stop."""
        at = b["disarm_at"] = self.retrace
        self.events = [e for e in self.events if not (
            e["kind"] == "break" and e["name"] == b["name"] and e["epoch"] == self.epoch and
            e["retrace"] >= at)]
        self.events.append({"retrace": at, "epoch": self.epoch, "kind": "disarm",
                            "name": b["name"]})

    def check_anchors(self):
        for cap in self.plan.get("captures", []):
            a = cap["anchor"]
            if cap["id"] in self.captures or "all" not in a or self.pending_capture or \
                    cap["id"] in self.arming:
                continue
            if a.get("after") and a["after"] not in self.seen_breaks:
                continue
            if all(self.values.get(k) == v for k, v in a["all"].items()):
                self.pending_capture = cap

    # --- GDB ------------------------------------------------------------------------------
    def current_retrace(self):
        return self.g.u32(RETRACE_COUNT)

    def frame_count(self):
        """Dumped frames so far; waits for the PNG writer to catch up while the CPU is held."""
        folder = self.user / "Dump" / "Frames"
        last, stable = -1, 0
        while stable < 3:
            n = len(os.listdir(folder)) if folder.exists() else 0
            stable = stable + 1 if n == last else 0
            last = n
            time.sleep(0.05)
        return last

    def start_capture(self, cap, why):
        # start on a retrace callback, like every step after it, so the window's first and
        # last frame counts are taken at the same point of a frame
        self.g.set_break(RETRACE_CALLBACK)
        while True:
            self.g.cont()
            reply = self.g.wait_stop(30)
            self.pump_watcher()
            if reply is None:
                raise gdblib.GdbError("retrace callback not hit")
            if "40:%08x" % RETRACE_CALLBACK in reply:
                break
            if not self.handle_stop(reply):
                raise gdblib.GdbError("crash before the capture window")
        self.g.clear_break(RETRACE_CALLBACK)
        retrace = self.current_retrace()
        first = self.frame_count()
        rec = {"anchor_retrace": retrace, "first_frame": first, "frames": cap["frames"],
               "anchor": why, "reads": do_reads(self.g, cap.get("reads", []))}
        self.captures[cap["id"]] = rec
        self.events.append({"retrace": retrace, "epoch": self.epoch, "kind": "capture",
                            "name": cap["id"], "frame": first})
        self.step_window(cap)
        rec["end_retrace"] = self.current_retrace()
        rec["end_frame"] = self.frame_count()
        self.follow_captures(cap["id"])

    def follow_captures(self, done):
        """Start the captures anchored {follow: <done>, until: ...} now that `done` ended."""
        for cap in self.plan.get("captures", []):
            if cap["anchor"].get("follow") == done and cap["id"] not in self.captures \
                    and cap["id"] not in self.arming:
                self.follow_capture(cap)

    def follow_capture(self, cap):
        """From the end of another capture (anchor `follow`), a breakpoint hit (anchor
        `break` + `regs` filter) or a watch condition (anchor `all`; the MemoryWatcher's late view
        only arms the capture), stop at every retrace callback and read
        `until` (a slot field: {slot_ptr, offset, type, eq}); the first callback where it holds
        is the capture's first frame (read there, then frames-1 more). Exact: evaluated at
        callbacks while the CPU is held, never from the MemoryWatcher's late view. A miss
        within max_frames leaves the capture absent (its oracles fail MISSING_CAPTURE /
        INCONCLUSIVE)."""
        a, g = cap["anchor"], self.g
        u = a["until"]
        size = struct.calcsize(TYPES[u.get("type", "s16")])
        found = False
        self.arming.add(cap["id"])
        g.set_break(RETRACE_CALLBACK)
        try:
            for _ in range(a.get("max_frames", 600)):
                g.cont()
                reply = g.wait_stop(30)
                self.pump_watcher()
                if reply is None:
                    g.interrupt()
                    raise gdblib.GdbError("retrace callback not hit (follow %s)" % cap["id"])
                if "40:%08x" % RETRACE_CALLBACK not in reply:
                    if not self.handle_stop(reply):
                        raise gdblib.GdbError("crash before the capture window")
                    continue
                slot = g.u32(u["slot_ptr"])
                if not slot:
                    continue
                value = struct.unpack(TYPES[u.get("type", "s16")],
                                      g.read(slot + u["offset"], size))[0]
                if value == u["eq"]:
                    found = True
                    break
        finally:
            g.clear_break(RETRACE_CALLBACK)
            self.arming.discard(cap["id"])
        retrace = self.current_retrace()
        if not found:
            self.events.append({"retrace": retrace, "epoch": self.epoch, "kind": "capture_miss",
                                "name": cap["id"]})
            return
        first = self.frame_count() - 1  # the frame this callback's pose belongs to
        rec = {"anchor_retrace": retrace - 1, "first_frame": first, "frames": cap["frames"],
               "anchor": {"follow": a.get("follow"), "break": a.get("break"), "until_retrace": retrace},
               "reads": do_reads(self.g, cap.get("reads", []))}
        self.captures[cap["id"]] = rec
        self.events.append({"retrace": retrace, "epoch": self.epoch, "kind": "capture",
                            "name": cap["id"], "frame": first})
        self.step_window(cap, first_current=True)
        rec["end_retrace"] = self.current_retrace()
        rec["end_frame"] = self.frame_count()
        self.follow_captures(cap["id"])

    def bone_layout(self, slot):
        """A slot's actor: bone ids (boneArray order), matrix array, pipes, remap data."""
        g = self.g
        actor = g.u32(slot)
        head = g.read(actor, 0xA0)
        nbones, = struct.unpack_from(">H", head, 6)
        bone_array, = struct.unpack_from(">I", head, 0x18)
        fwd, = struct.unpack_from(">I", head, 0x60)
        remap, = struct.unpack_from(">I", head, 0x88)
        callback, = struct.unpack_from(">I", head, 0x94)
        ptrs = struct.unpack(">%dI" % nbones, g.read(bone_array, 4 * nbones))
        recs = g.read_batch([(p, 0x140) for p in ptrs])
        pipes = [struct.unpack_from(">I", r, 0xE8)[0] for r in recs]
        live = [p for p in pipes if p]
        return {"slot": slot, "actor": actor, "bones": nbones, "fwd": fwd, "remap": remap,
                "remap_source": list(struct.unpack(">%dH" % nbones, g.read(remap, 2 * nbones)))
                if remap else None,
                "axis137": [r[0x137] for r in recs],
                "anim_flags": [struct.unpack_from(">H", r, 0x134)[0] for r in recs],
                "remap_callback": callback,
                "ids": [struct.unpack_from(">H", r, 0)[0] for r in recs],
                "pipes": pipes, "pipe_lo": min(live) if live else 0,
                "pipe_hi": max(live) + 0x1C if live else 0}

    def step_window(self, cap, first_current=False):
        """Stop at each of the next `frames` retrace callbacks (main loop asleep, pose
        complete); with `bones`, read the slot's animation IDs, actorWorld control, blend
        weight, every bone's forward matrix and pipe (time, previousTime, track) there, in one
        pipelined read per frame."""
        spec = cap.get("bones")
        table = self.bones.setdefault(cap["id"], {"frames": []}) if spec else None
        g = self.g
        g.set_break(RETRACE_CALLBACK)
        t0 = time.time()
        layout = None
        try:
            for k in range(cap["frames"]):
                if not (first_current and k == 0):  # follow captures read the current stop
                    g.cont()
                    reply = g.wait_stop(30)
                    self.pump_watcher()
                    if reply is None:
                        g.interrupt()
                        raise gdblib.GdbError("retrace callback not hit (retrace %d)" %
                                              self.current_retrace())
                    if "40:%08x" % RETRACE_CALLBACK not in reply:  # another breakpoint first
                        if not self.handle_stop(reply):
                            raise gdblib.GdbError("crash during capture")
                        continue
                if spec is None:
                    continue
                if layout is None:
                    slot = g.u32(spec["slot_ptr"])
                    if not slot:
                        continue
                    layout = self.bone_layout(slot)
                    table["layout"] = {k: layout[k] for k in (
                        "actor", "bones", "remap", "remap_source", "axis137", "anim_flags",
                        "remap_callback", "ids")}
                n, slot = layout["bones"], layout["slot"]
                ranges = [(RETRACE_COUNT, 4), (spec["slot_ptr"], 4), (slot, 4), (slot + 0x60, 6),
                          (layout["actor"] + 0x1C, 0x44), (layout["fwd"], 0x30 * n),
                          (layout["actor"] + 0x8C, 4)]
                if layout["pipe_lo"]:
                    ranges.append((layout["pipe_lo"], layout["pipe_hi"] - layout["pipe_lo"]))
                data = g.read_batch(ranges)
                retrace, = struct.unpack(">I", data[0])
                if (struct.unpack(">I", data[1])[0] != slot or
                        struct.unpack(">I", data[2])[0] != layout["actor"]):
                    table["frames"].append({"retrace": retrace, "error": "actor changed"})
                    layout = None
                    continue
                rows = []
                for i in range(n):
                    row = {"m": [round(v, 6) for v in struct.unpack_from(">12f", data[5], 0x30 * i)]}
                    p = layout["pipes"][i]
                    if p:
                        t, pt, sp, track, _, _, _, forward, loop = struct.unpack_from(
                            ">fffIIHBBB", data[7], p - layout["pipe_lo"])
                        row.update(t=t, pt=pt, sp=sp, track=track, forward=forward, loop=loop)
                    rows.append(row)
                table["frames"].append({"retrace": retrace,
                                        "anim": list(struct.unpack(">hhh", data[3])),
                                        "world": data[4].hex(),
                                        "weight": struct.unpack(">f", data[6])[0],
                                        "bones": rows})
        finally:
            g.clear_break(RETRACE_CALLBACK)
        self.timings["bone_reads_s"] = round(self.timings.get("bone_reads_s", 0) +
                                             time.time() - t0, 2)  # window stepping included

    def handle_stop(self, reply):
        """Log a breakpoint hit; False when it is a crash breakpoint."""
        g = self.g
        pc = g.settle()
        for c in self.plan.get("crash", []):
            if pc == c["addr"]:
                regs = {str(n): g.reg(n) for n in (3, 4, 5, 67)}
                self.crash = {"name": c["name"], "pc": pc, "retrace": self.current_retrace(),
                              "regs": regs}
                return False
        for b in self.breaks:
            if pc == b["addr"] and "disarm_at" in b:
                g.clear_break(b["addr"])
                self.breaks.remove(b)
                return True
            if pc == b["addr"]:
                # retrace, registers and reads in one pipelined round trip (frequent breaks,
                # e.g. every arena allocation, cost one stub turn each instead of one per value)
                reads = b.get("reads", [])
                sizes = [struct.calcsize(TYPES[r["type"]]) if "type" in r else r["size"]
                         for r in reads]
                if max(sizes, default=0) > gdblib.CHUNK:
                    values, data = [g.reg(n) for n in b.get("regs", [])], [
                        struct.pack(">I", self.current_retrace())] + g.read_batch(
                        [(r["addr"], n) for r, n in zip(reads, sizes)])
                else:
                    values, data = g.regs_and_reads(b.get("regs", []), [(RETRACE_COUNT, 4)] + [
                        (r["addr"], n) for r, n in zip(reads, sizes)])
                ev = {"retrace": struct.unpack(">I", data[0])[0], "epoch": self.epoch,
                      "kind": "break", "name": b["name"]}
                if b.get("regs"):
                    ev["regs"] = {str(n): v for n, v in zip(b["regs"], values)}
                for r, d in zip(reads, data[1:]):
                    ev[r["name"]] = struct.unpack(TYPES[r["type"]], d)[0] if "type" in r else d.hex()
                self.events.append(ev)
                self.seen_breaks.add(b["name"])
                b["hits"] = b.get("hits", 0) + 1
                if b.get("limit") and b["hits"] >= b["limit"]:
                    g.clear_break(b["addr"])
                    self.breaks.remove(b)
                for cap in self.plan.get("captures", []):
                    a = cap["anchor"]
                    if a.get("break") != b["name"] or cap["id"] in self.captures or \
                            cap["id"] in self.arming or \
                            any(ev.get("regs", {}).get(k) != v for k, v in a.get("regs", {}).items()):
                        continue
                    if "until" in a:
                        self.follow_capture(cap)
                    else:
                        self.start_capture(cap, ev)
                self.check_anchors()
                return True
        self.events.append({"retrace": self.current_retrace(), "epoch": self.epoch,
                            "kind": "stop", "pc": pc, "reply": reply})
        return True

    # --- run ------------------------------------------------------------------------------
    def run(self):
        plan = self.plan
        if self.user.exists():
            shutil.rmtree(self.user)
        lines = write_config(self.user, plan)
        self.open_watcher(lines)
        env = dict(os.environ, DISPLAY=":99", LIBGL_ALWAYS_SOFTWARE="1",
                   QT_QPA_PLATFORM="xcb", XDG_RUNTIME_DIR="/tmp")
        xvfb = subprocess.Popen(["Xvfb", ":99", "-screen", "0", plan.get("screen", "640x480x24"),
                                 "-nolisten", "tcp"], stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL)
        time.sleep(1.0)
        log = open(self.out / "dolphin.log", "w")
        t0 = time.time()
        dolphin = subprocess.Popen(["/usr/games/dolphin-emu", "--batch", "-u", str(self.user),
                                    "-m", self.args.movie, "-e", self.args.disc],
                                   stdout=log, stderr=subprocess.STDOUT, env=env)
        status = "ok"
        self.final_retrace, self.total_frames = self.retrace, -1
        try:
            self.g = gdblib.Gdb(PORT)
            self.timings["connect_s"] = round(time.time() - t0, 2)
            self.breaks = [dict(b) for b in plan.get("breaks", [])]
            for b in plan.get("crash", []) + self.breaks:
                self.g.set_break(b["addr"])
            end = plan["end_retrace"]
            deadline = time.time() + plan.get("wall_timeout", 1800)
            self.g.cont()
            t_run = time.time()
            while True:
                if time.time() > deadline:
                    status = "timeout"
                    self.g.interrupt()
                    break
                if dolphin.poll() is not None:
                    status = "dolphin_exited"
                    break
                ready, _, _ = select.select([self.mw, self.g.sock], [], [], 0.05)
                if self.mw in ready:
                    self.pump_watcher()
                stopped = False
                if self.g.sock in ready or self.g.buf:
                    reply = self.g.wait_stop(0.01)
                    if reply is not None:
                        stopped = True
                        if not self.handle_stop(reply):
                            status = "crash"
                            break
                if self.pending_capture:
                    cap, self.pending_capture = self.pending_capture, None
                    if not stopped:
                        self.g.interrupt()
                        self.g.settle()
                        stopped = True
                    if "until" in cap["anchor"]:  # the watch only arms it: exact from here
                        self.follow_capture(cap)
                    else:
                        self.start_capture(cap, {"watch": cap["anchor"]})
                if self.epoch and self.retrace >= end:
                    if not stopped:
                        self.g.interrupt()
                        self.g.settle()
                    break
                if stopped:
                    self.g.cont()
            self.timings["run_s"] = round(time.time() - t_run, 2)
            if status != "dolphin_exited":
                self.pump_watcher()
                self.final_retrace = self.current_retrace()
                self.total_frames = self.frame_count()
                self.snapshots = self.save_snapshots()
        except gdblib.GdbError as e:
            import traceback
            status = "gdb_error: %s" % e
            self.traceback = traceback.format_exc()
        finally:
            self.g.close() if hasattr(self, "g") else None
            dolphin.terminate()
            try:
                dolphin.wait(10)
            except subprocess.TimeoutExpired:
                dolphin.kill()
            xvfb.terminate()
        self.timings["total_s"] = round(time.time() - t0, 2)
        return status

    def save_snapshots(self):
        snaps = self.plan.get("snapshots", [])
        if not snaps:
            return {}
        folder = self.out / "snapshots"
        folder.mkdir(exist_ok=True)
        data = self.g.read_batch([(s["addr"], s["size"]) for s in snaps])
        out = {}
        for s, d in zip(snaps, data):
            (folder / (s["name"] + ".bin")).write_bytes(d)
            out[s["name"]] = {"addr": s["addr"], "size": s["size"], "file": "snapshots/%s.bin" % s["name"]}
        return out

    def collect_frames(self):
        folder = self.user / "Dump" / "Frames"
        files = sorted(folder.glob("framedump_*.png"), key=lambda p: int(p.stem.split("_")[1])) \
            if folder.exists() else []
        kept = {}
        for cid, cap in self.captures.items():
            dest = self.out / "frames" / cid
            dest.mkdir(parents=True, exist_ok=True)
            names = []
            for k, f in enumerate(files[cap["first_frame"]:cap["first_frame"] + cap["frames"]]):
                shutil.copy(str(f), str(dest / ("%04d.png" % k)))
                names.append("%04d.png" % k)
            kept[cid] = names
        last = self.plan.get("keep_last", 0)
        if last:
            dest = self.out / "frames" / "last"
            dest.mkdir(parents=True, exist_ok=True)
            for f in files[-last:]:
                shutil.copy(str(f), str(dest / f.name))
        if self.args.keep_frames:
            dest = self.out / "frames" / "all"
            dest.mkdir(parents=True, exist_ok=True)
            for f in files:
                shutil.move(str(f), str(dest / f.name))
        return kept, len(files)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--disc", required=True)
    parser.add_argument("--movie", required=True)
    parser.add_argument("--plan", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--user", default="/tmp/dolphin-user")
    parser.add_argument("--keep-frames", action="store_true")
    args = parser.parse_args()
    plan = json.loads(Path(args.plan).read_text())
    Path(args.out).mkdir(parents=True, exist_ok=True)
    version = subprocess.run(["dpkg-query", "-W", "-f=${Version}", "dolphin-emu"],
                             capture_output=True, text=True).stdout
    s = Session(args, plan)
    status = s.run()
    kept, total = s.collect_frames()
    if (s.user / "Config").exists():  # the exact INIs and watch list this run used
        shutil.copytree(str(s.user / "Config"), str(Path(args.out) / "config"), dirs_exist_ok=True)
        shutil.copy(str(s.user / "MemoryWatcher" / "Locations.txt"), str(Path(args.out) / "config"))
    logfile = s.user / "Logs" / "dolphin.log"
    if logfile.exists():
        shutil.copy(str(logfile), str(Path(args.out) / "osreport.log"))
    packages = Path("/etc/emutest-packages.txt")
    pkg = packages.read_text() if packages.exists() else ""
    mesa = next((line.split()[1] for line in pkg.splitlines()
                 if line.startswith("libgl1-mesa-dri ")), None)
    result = {"status": status, "dolphin_version": version,
              "packages_sha256": hashlib.sha256(pkg.encode()).hexdigest(), "mesa": mesa, "final_retrace": s.final_retrace,
              "epoch": s.epoch, "dumped_frames": total, "events": s.events,
              "captures": s.captures, "capture_frames": kept, "bones": s.bones,
              "snapshots": getattr(s, "snapshots", {}), "crash": s.crash, "timings": s.timings,
              "traceback": getattr(s, "traceback", None)}
    (Path(args.out) / "session.json").write_text(json.dumps(result, indent=1))
    print(json.dumps({k: result[k] for k in ("status", "final_retrace", "dumped_frames",
                                             "timings")}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
