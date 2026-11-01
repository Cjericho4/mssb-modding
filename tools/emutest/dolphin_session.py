#!/usr/bin/env python3
"""One Dolphin run inside the mssb-emutest image: Xvfb, `dolphin-emu --batch -m movie`, a GDB
observer and a MemoryWatcher listener, driven by a plan (JSON, written by emutest.py).

    python3 dolphin_session.py --disc /disc/sys/main.dol --movie /work/run.dtm --plan /work/plan.json --out /work/out

Plan keys (addresses are integers):
  end_retrace   stop the run when the VI retrace counter reaches this
  wall_timeout  seconds before the run is abandoned (HANG/timeout)
  watch         [{name, addr, [offsets], mask}]  MemoryWatcher: every change is logged as an event
                with the retrace it was seen on (the retrace counter is watched first, so each
                batch of changes carries the field it belongs to)
  breaks        [{name, addr, regs: [n..], reads: [...], limit}]  GDB breakpoints: each hit logs
                the registers and reads; after `limit` hits the breakpoint is removed
  crash         [{name, addr}]  breakpoints that end the run as a crash
  checkpoints   [{id, retrace, reads}]  stop at the first field >= retrace and read
  captures      [{id, anchor: {watch, eq} | {break}, frames, bones: {slot_ptr}}]  from the anchor
                on, keep `frames` dumped frames and (with bones) read the slot actor's bones at
                every retrace callback
A read is {name, addr, size, type} with type u8/s8/u16/s16/u32/f32/hex or {name, chain: [addr,
off, ...], ...} for pointer chains.

Writes <out>/session.json (events, checkpoints, captures, bones, timings, crash) and moves the
capture frames to <out>/frames/<capture id>/NNNN.png; other frames are deleted.
"""
import argparse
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
import gdb as gdblib  # noqa: E402

RETRACE_COUNT = 0x803CBEEC  # VI retraceCount (vi.c, .sbss)
RETRACE_CALLBACK = 0x800A84C4  # fn_800A84C4, the VI pre-retrace callback: main loop asleep
PORT = 9123


def write_config(user, plan):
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
DumpFrames = True
PauseMovie = False
[DSP]
Backend = No Audio Output
[Interface]
ConfirmStop = False
DebugModeEnabled = True
UsePanicHandlers = False
OnScreenDisplayMessages = False
ShowActiveTitle = False
[Display]
RenderToMain = False
[Analytics]
PermissionAsked = True
Enabled = False
[AutoUpdate]
UpdateTrack =
""" % PORT)
    (cfg / "GFX.ini").write_text("""[Settings]
InternalResolution = 1
DumpFramesAsImages = True
ShowFPS = False
[Hacks]
""")
    (cfg / "Logger.ini").write_text("""[Options]
WriteToFile = True
WriteToConsole = False
WriteToWindow = False
Verbosity = 2
[Logs]
OSREPORT_HLE = True
OSREPORT = True
""")
    (cfg / "Qt.ini").write_text("""[MainWindow]
showGameList=false
[general]
skipped_release_notes=true
""")
    watch = user / "MemoryWatcher"
    watch.mkdir(exist_ok=True)
    lines = ["%X" % RETRACE_COUNT]
    for w in plan.get("watch", []):
        lines.append(" ".join(["%X" % w["addr"]] + ["%X" % o for o in w.get("offsets", [])]))
    (watch / "Locations.txt").write_text("\n".join(lines) + "\n")
    return lines


TYPES = {"u8": ">B", "s8": ">b", "u16": ">H", "s16": ">h", "u32": ">I", "s32": ">i", "f32": ">f"}


def do_read(g, r):
    addr = r.get("addr")
    if "chain" in r:
        addr = r["chain"][0]
        for off in r["chain"][1:]:
            ptr = g.u32(addr)
            if not 0x80000000 <= ptr < 0x81800000:
                return None
            addr = ptr + off
    kind = r.get("type", "hex")
    if kind == "hex":
        return g.read(addr, r["size"]).hex()
    fmt = TYPES[kind]
    count = r.get("count", 1)
    values = list(struct.unpack(">" + fmt[1] * count, g.read(addr, struct.calcsize(fmt) * count)))
    return values[0] if count == 1 else values


class Session:
    def __init__(self, args, plan):
        self.args, self.plan = args, plan
        self.out = Path(args.out)
        self.user = Path(args.user)
        self.events = []
        self.checkpoints = []
        self.captures = {}
        self.bones = {}
        self.retrace = 0
        self.values = {}
        self.crash = None
        self.timings = {}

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
        self.mw_names = {lines[0]: "retrace"}
        for line, w in zip(lines[1:], self.plan.get("watch", [])):
            self.mw_names[line] = w["name"]
        self.mw_masks = {w["name"]: (w.get("mask", 0xFFFFFFFF), w.get("shift", 0))
                         for w in self.plan.get("watch", [])}

    def pump_watcher(self):
        while True:
            try:
                data = self.mw.recv(65536).decode()
            except BlockingIOError:
                return
            parts = data.split("\n")
            for line, value in zip(parts[0::2], parts[1::2]):
                name = self.mw_names.get(line)
                if name is None:
                    continue
                value = int(value, 16)
                if name == "retrace":
                    self.retrace = value
                    continue
                mask, shift = self.mw_masks[name]
                value = (value >> shift) & mask
                if self.values.get(name) != value:
                    self.values[name] = value
                    self.events.append({"retrace": self.retrace, "kind": "watch",
                                        "name": name, "value": value})
                    self.on_watch(name, value)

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

    def on_watch(self, name, value):
        for cap in self.plan.get("captures", []):
            a = cap["anchor"]
            if (a.get("watch") == name and value == a["eq"] and cap["id"] not in self.captures
                    and (not a.get("after") or any(e.get("name") == a["after"]
                                                   for e in self.events))):
                self.pending_capture = cap

    def start_capture(self, cap, why):
        retrace = self.current_retrace()
        first = self.frame_count()
        self.captures[cap["id"]] = {"anchor_retrace": retrace, "first_frame": first,
                                    "frames": cap["frames"], "anchor": why}
        self.events.append({"retrace": retrace, "kind": "capture", "name": cap["id"],
                            "frame": first})
        if cap.get("bones"):
            self.read_bones(cap)

    def bone_layout(self, slot):
        """Actor of a slot: bone ids (boneArray order), forward-matrix array, pipe addresses."""
        g = self.g
        actor = g.u32(slot)
        head = g.read(actor, 0xA0)
        nbones, = struct.unpack_from(">H", head, 6)
        bone_array, = struct.unpack_from(">I", head, 0x18)
        fwd, = struct.unpack_from(">I", head, 0x60)
        remap, = struct.unpack_from(">I", head, 0x88)
        ptrs = struct.unpack(">%dI" % nbones, g.read(bone_array, 4 * nbones))
        recs = g.read_batch([(p, 0x140) for p in ptrs])
        ids = [struct.unpack_from(">H", r, 0)[0] for r in recs]
        pipes = [struct.unpack_from(">I", r, 0xE8)[0] for r in recs]
        live = [p for p in pipes if p]
        callback, = struct.unpack_from(">I", head, 0x94)
        return {"slot": slot, "actor": actor, "bones": nbones, "fwd": fwd, "remap": remap,
                "remap_source": list(struct.unpack(">%dH" % nbones, g.read(remap, 2 * nbones)))
                if remap else None,
                "axis137": [r[0x137] for r in recs],
                "anim_flags": [struct.unpack_from(">H", r, 0x134)[0] for r in recs],
                "remap_callback": callback,
                "ids": ids, "pipes": pipes, "pipe_lo": min(live) if live else 0,
                "pipe_hi": max(live) + 0x1C if live else 0}

    def read_bones(self, cap):
        """At each of the next `frames` retrace callbacks (main loop asleep, pose complete):
        the slot's animation IDs, actorWorld control, every bone's forward matrix and pipe
        (time, previousTime, track). One pipelined read per frame."""
        spec = cap["bones"]
        table = self.bones.setdefault(cap["id"], {"frames": []})
        g = self.g
        g.set_break(RETRACE_CALLBACK)
        t0 = time.time()
        layout = None
        try:
            for _ in range(cap["frames"]):
                g.cont()
                reply = g.wait_stop(20)
                # Dolphin's MemoryWatcher sends blocking datagrams from the CPU thread: an
                # unread socket stalls the emulator, so drain it at every stop
                self.pump_watcher()
                if reply is None:
                    g.interrupt()
                    raise gdblib.GdbError("retrace callback not hit (retrace %d)" %
                                          self.current_retrace())
                if "40:%08x" % RETRACE_CALLBACK not in reply:  # another breakpoint first
                    if not self.handle_stop(reply):
                        raise gdblib.GdbError("crash during capture")
                    continue
                slot = g.u32(spec["slot_ptr"]) if layout is None else layout["slot"]
                if layout is None:
                    if not slot:
                        continue
                    layout = self.bone_layout(slot)
                    table["layout"] = {k: layout[k] for k in (
                        "actor", "bones", "remap", "remap_source", "axis137", "anim_flags",
                        "remap_callback", "ids")}
                n = layout["bones"]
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
                        t, pt, _, track = struct.unpack_from(">fffI", data[7], p - layout["pipe_lo"])
                        row.update(t=t, pt=pt, track=track)
                    rows.append(row)
                table["frames"].append({"retrace": retrace,
                                        "anim": list(struct.unpack(">hhh", data[3])),
                                        "world": data[4].hex(),
                                        "weight": struct.unpack(">f", data[6])[0],
                                        "bones": rows})
        finally:
            g.clear_break(RETRACE_CALLBACK)
        self.timings["bone_reads_s"] = round(self.timings.get("bone_reads_s", 0) +
                                             time.time() - t0, 2)

    def handle_stop(self, reply):
        pc = self.g.settle()
        for c in self.plan.get("crash", []):
            if pc == c["addr"]:
                self.crash = {"name": c["name"], "pc": pc, "retrace": self.current_retrace(),
                              "lr": self.g.reg(67) if False else None,
                              "regs": {str(n): self.g.reg(n) for n in range(3, 8)}}
                return False
        for b in self.breaks:
            if pc == b["addr"]:
                ev = {"retrace": self.current_retrace(), "kind": "break", "name": b["name"]}
                if b.get("regs"):
                    ev["regs"] = {str(n): self.g.reg(n) for n in b["regs"]}
                for r in b.get("reads", []):
                    ev[r["name"]] = do_read(self.g, r)
                self.events.append(ev)
                b["hits"] = b.get("hits", 0) + 1
                if b.get("limit") and b["hits"] >= b["limit"]:
                    self.g.clear_break(b["addr"])
                    self.breaks.remove(b)
                for cap in self.plan.get("captures", []):
                    if cap["anchor"].get("break") == b["name"] and cap["id"] not in self.captures:
                        self.start_capture(cap, ev)
                return True
        self.events.append({"retrace": self.current_retrace(), "kind": "stop", "pc": pc,
                            "reply": reply})
        return True

    def checkpoint(self, cp):
        self.g.interrupt()
        self.g.settle()
        rec = {"id": cp["id"], "retrace": self.current_retrace(), "frame": self.frame_count()}
        for r in cp.get("reads", []):
            rec[r["name"]] = do_read(self.g, r)
        self.checkpoints.append(rec)
        if cp.get("stop"):
            return False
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
        try:
            self.g = gdblib.Gdb(PORT)
            self.timings["connect_s"] = round(time.time() - t0, 2)
            self.breaks = [dict(b) for b in plan.get("breaks", [])]
            for b in plan.get("crash", []) + self.breaks:
                self.g.set_break(b["addr"])
            checkpoints = sorted(plan.get("checkpoints", []), key=lambda c: c["retrace"])
            self.pending_capture = None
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
                if self.g.sock in ready or self.g.buf:
                    reply = self.g.wait_stop(0.01)
                    if reply is not None:
                        if not self.handle_stop(reply):
                            status = "crash"
                            break
                        if self.pending_capture:
                            cap, self.pending_capture = self.pending_capture, None
                            self.start_capture(cap, {"watch": cap["anchor"]["watch"]})
                        self.g.cont()
                        continue
                if self.pending_capture:
                    cap, self.pending_capture = self.pending_capture, None
                    self.g.interrupt()
                    self.g.settle()
                    self.start_capture(cap, {"watch": cap["anchor"]["watch"]})
                    self.g.cont()
                    continue
                if checkpoints and self.retrace >= checkpoints[0]["retrace"]:
                    keep = self.checkpoint(checkpoints.pop(0))
                    if not keep:
                        status = "stopped"
                        break
                    self.g.cont()
                    continue
                if self.retrace >= end:
                    self.g.interrupt()
                    self.g.settle()
                    break
            self.timings["run_s"] = round(time.time() - t_run, 2)
            self.final_retrace = self.current_retrace() if status != "dolphin_exited" else self.retrace
            self.total_frames = self.frame_count()
        except gdblib.GdbError as e:
            import traceback
            status = "gdb_error: %s" % e
            self.traceback = traceback.format_exc()
            self.final_retrace = self.retrace
            self.total_frames = -1
        finally:
            try:
                self.g.close()
            except Exception:
                pass
            dolphin.terminate()
            try:
                dolphin.wait(10)
            except subprocess.TimeoutExpired:
                dolphin.kill()
            xvfb.terminate()
        self.timings["total_s"] = round(time.time() - t0, 2)
        return status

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
                shutil.move(str(f), str(dest / ("%04d.png" % k)))
                names.append("%04d.png" % k)
            kept[cid] = names
        if self.args.keep_frames:
            all_dir = self.out / "frames" / "all"
            all_dir.mkdir(parents=True, exist_ok=True)
            for f in folder.glob("framedump_*.png") if folder.exists() else []:
                shutil.move(str(f), str(all_dir / f.name))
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
    logfile = s.user / "Logs" / "dolphin.log"
    if logfile.exists():
        shutil.copy(logfile, Path(args.out) / "osreport.log")
    result = {"status": status, "dolphin_version": version, "final_retrace": s.final_retrace,
              "dumped_frames": total, "events": s.events, "checkpoints": s.checkpoints,
              "captures": s.captures, "capture_frames": kept, "bones": s.bones,
              "crash": s.crash, "timings": s.timings,
              "traceback": getattr(s, "traceback", None)}
    (Path(args.out) / "session.json").write_text(json.dumps(result, indent=1))
    print(json.dumps({k: result[k] for k in ("status", "final_retrace", "dumped_frames",
                                             "timings")}))
    return 0 if status in ("ok", "stopped") else 1


if __name__ == "__main__":
    sys.exit(main())
