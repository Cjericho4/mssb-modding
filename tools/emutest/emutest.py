#!/usr/bin/env python3
"""Emulator test harness for GYQE01 mods: play a scenario in headless Dolphin (Docker) on a
patched disc and judge it against the reference disc's golden run.

    py emutest.py run    --disc <patched disc> [--reference <retail disc>] [--scenario tier1_preview]
                         [--source-gltf edited.gltf] [--no-canaries]
    py emutest.py golden --reference <retail disc> [--scenario tier1_preview] [--refresh]
    py emutest.py goto   <route> --disc <disc> [--frames 5] [--character N]
    py emutest.py audit  --disc <patched disc> --reference <retail disc>
    py emutest.py lock                      # deliberate: rewrites LOCK.json (commit as "relock: why")

Discs are extracted folders (sys/ + files/) or .iso files; any patched disc works (importer,
Clone Maker, gpc.py rebuild-disc): the harness never writes to them. `run` = Tier 0 audit, the
golden (built once per disc/scenario/Dolphin/harness and cached), the disc under test and the
canaries (expected.json) in parallel containers, then every oracle the scenario declares.
Overall: PASS, FAIL, INVALID (the golden is not reproducible or a canary did not fail as
expected) or UNLOCKED (would pass, but a locked file differs from LOCK.json). Everything written
goes to --work (default <repo>/.scratch/emutest): game frames and memory, never commit or share.
Needs Docker and the image built from the Dockerfile here (built on first use). Stdlib only.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import audit as audit_mod  # noqa: E402
import fixtures  # noqa: E402
import lock  # noqa: E402
import oracles  # noqa: E402
import scenario as sc  # noqa: E402
import addr  # noqa: E402

IMAGE = "mssb-emutest"
WORK = HERE.parent.parent / ".scratch" / "emutest"
SNAPSHOT_STRUCTS = ("g_hugeAnimStruct", "inMemRoster", "lbl_803C6724", "g_d_GameSettings")


def log(msg):
    print(msg, flush=True)


def load_json(path):
    return json.loads(Path(path).read_text())


def thresholds():
    return load_json(HERE / "thresholds.json")


# --- discs ----------------------------------------------------------------------------------
def disc_hash(path):
    """sha256 of an ISO, or of a folder's relative paths and contents (sorted)."""
    path = Path(path)
    h = hashlib.sha256()
    files = [path] if path.is_file() else sorted(p for p in path.rglob("*") if p.is_file())
    for p in files:
        if path.is_dir():
            h.update(p.relative_to(path).as_posix().encode() + b"\0")
        with open(p, "rb") as f:
            for block in iter(lambda: f.read(1 << 22), b""):
                h.update(block)
    return h.hexdigest()


def disc_mount(path):
    path = Path(path).resolve()
    if path.is_file():
        return path.parent, "/disc/" + path.name
    if not (path / "sys" / "main.dol").exists():
        raise SystemExit("%s is neither an ISO nor an extracted disc (sys/main.dol)" % path)
    return path, "/disc/sys/main.dol"


# --- docker ---------------------------------------------------------------------------------
def ensure_image():
    if subprocess.run(["docker", "image", "inspect", IMAGE], capture_output=True).returncode:
        log("building the %s image (once) ..." % IMAGE)
        subprocess.run(["docker", "build", "-t", IMAGE, str(HERE)], check=True)


def user_args():
    if hasattr(os, "getuid"):
        return ["--user", "%d:%d" % (os.getuid(), os.getgid()), "-e", "HOME=/tmp"]
    return ["-e", "HOME=/tmp"]


def start_session(disc, plan, movie, out):
    """Start one container; returns (Popen, out)."""
    out = Path(out)
    if out.exists():
        shutil.rmtree(out)
    out.mkdir(parents=True)
    (out / "plan.json").write_text(json.dumps(plan, indent=1))
    (out / "run.dtm").write_bytes(movie)
    mount, boot = disc_mount(disc)
    cmd = ["docker", "run", "--rm", "--shm-size=2g", *user_args(),
           "-v", "%s:/disc:ro" % mount, "-v", "%s:/work" % out.resolve(),
           "-v", "%s:/s:ro" % HERE, IMAGE, "python3", "/s/dolphin_session.py",
           "--disc", boot, "--movie", "/work/run.dtm", "--plan", "/work/plan.json",
           "--out", "/work"]
    return subprocess.Popen(cmd, stdout=open(out / "docker.log", "w"), stderr=subprocess.STDOUT), out


class _Done:
    def wait(self):
        return 0


def finish(sessions):
    """Wait for (Popen, out) pairs; returns the out folders' loaded runs."""
    runs = []
    for proc, out in sessions:
        proc.wait()
        path = out / "session.json"
        if not path.exists():
            raise SystemExit("the Dolphin container failed; see %s" % (out / "docker.log"))
        runs.append({"session": load_json(path), "dir": out})
    version = lock.dockerfile_pins()[1]
    for r in runs:
        if r["session"]["dolphin_version"] != version:
            raise SystemExit("Dolphin %r in the image, %s pinned: rebuild the image" % (
                r["session"]["dolphin_version"], version))
    return runs


# --- scenario runs ----------------------------------------------------------------------------
def prepare(name, params=None, drop=()):
    scen = sc.load_scenario(name)
    routes = sc.load_routes()
    plan, movie, cps = sc.compile_plan(scen, routes, params, drop_polls=drop)
    plan["wall_timeout"] = thresholds()["timeouts"]["wall_seconds"]
    return scen, plan, movie, cps


def attach(run, cps):
    run["checkpoints"] = cps
    run["arrivals"] = sc.arrivals(run["session"]["events"], cps)
    return run


def judge(scen, run, golden, ctx):
    params = dict(scen.get("params", {}), **ctx.get("params", {}))
    ctx = dict(ctx, params=params, thresholds=thresholds())
    out = []
    for spec in scen["oracles"]:
        spec = sc.subst(spec, params)
        out += oracles.KINDS[spec["kind"]](spec, run, golden, ctx)
    return out


def golden_fingerprint(run, scen):
    """Hash of everything a golden pins: break and watch events, checkpoint arrivals, capture
    frames, bone tables."""
    s = run["session"]
    events = [{k: e[k] for k in ("retrace", "kind", "name", "value", "regs") if k in e}
              for e in sc.final_epoch(s["events"]) if e["kind"] in ("break", "watch")]
    frames = {c: oracles.frames.frame_hashes(run, c) for c in s["capture_frames"]}
    blob = json.dumps({"events": events, "arrivals": run["arrivals"], "frames": frames,
                       "bones": s["bones"]}, sort_keys=True)
    return hashlib.sha256(blob.encode()).hexdigest()


def golden_key(reference_hash, name, plan, movie):
    harness = [lock.file_hash(HERE / n) for n in ("dolphin_session.py", "gdb.py", "Dockerfile")]
    blob = json.dumps([reference_hash, name, plan, hashlib.sha256(movie).hexdigest(),
                       lock.dockerfile_pins(), harness], sort_keys=True)
    return hashlib.sha256(blob.encode()).hexdigest()[:20]


def ensure_golden(reference, name, work, refresh=False, ref_hash=None):
    """The cached golden (two runs of the reference: self_determinism) for a scenario."""
    scen, plan, movie, cps = prepare(name)
    ref_hash = ref_hash or disc_hash(reference)
    key = golden_key(ref_hash, name, plan, movie)
    folder = Path(work) / "golden" / name
    gdir = folder / key
    meta_path = gdir / "golden.json"
    history = folder / "history.json"
    old = load_json(meta_path) if meta_path.exists() else None
    if old and not refresh:
        a = attach({"session": load_json(gdir / "a" / "session.json"), "dir": gdir / "a"}, cps)
        return a, old
    t0 = time.time()
    if not refresh and all((gdir / x / "session.json").exists() for x in "ab"):
        a, b = finish([(_Done(), gdir / "a"), (_Done(), gdir / "b")])  # runs done, judge them
    else:
        log("golden %s for %s: two runs of the reference disc ..." % (key, name))
        ensure_image()
        a, b = finish([start_session(reference, plan, movie, gdir / "a"),
                       start_session(reference, plan, movie, gdir / "b")])
    a, b = attach(a, cps), attach(b, cps)
    ctx = {"disc": reference, "reference": reference, "mode": "determinism"}
    verdicts = [v for v in judge(scen, b, a, ctx) if v["check"].split(".")[0] in
                ("boot", "checkpoint", "events", "frames", "bones")]
    fingerprint = [golden_fingerprint(a, scen), golden_fingerprint(b, scen)]
    det = {"check": "self_determinism", "status": "PASS" if fingerprint[0] == fingerprint[1]
           and all(v["status"] != "FAIL" for v in verdicts) else "FAIL",
           "class": None, "detail": "golden runs a/b fingerprints %s / %s" % (
               fingerprint[0][:12], fingerprint[1][:12]), "first_bad_frame": None,
           "evidence": [], "verdicts": verdicts}
    if det["status"] == "FAIL":
        det["class"] = "NONDETERMINISTIC"
    meta = {"key": key, "scenario": name, "reference_hash": ref_hash,
            "golden_hash": fingerprint[0], "self_determinism": det,
            "created": datetime.datetime.now().isoformat(timespec="seconds"),
            "wall_s": round(time.time() - t0, 1)}
    meta_path.write_text(json.dumps(meta, indent=1))
    hist = load_json(history) if history.exists() else []
    hist.append({"key": key, "old_hash": old and old["golden_hash"], "new_hash": fingerprint[0],
                 "refresh": refresh, "at": meta["created"]})
    history.write_text(json.dumps(hist, indent=1))
    meta["refreshed_from"] = old and old["golden_hash"]
    return a, meta


# --- verdict bookkeeping ------------------------------------------------------------------------
def summarize(verdicts):
    if any(v["status"] == "FAIL" for v in verdicts):
        return "FAIL"
    return "PASS"


def canary_outcome(name, spec, verdicts, audit_verdicts=()):
    """(ok, text): did the canary fail where and how expected.json says?"""
    by = {v["check"]: v for v in list(verdicts) + list(audit_verdicts)}
    want = spec["expect"]
    got = by.get(want["check"])
    problems = []
    if got is None or got["status"] != "FAIL" or got["class"] != want["class"]:
        problems.append("%s: expected FAIL/%s, got %s" % (
            want["check"], want["class"], got and "%s/%s" % (got["status"], got["class"])))
    for check in spec.get("pass", []):
        if by.get(check, {}).get("status") != "PASS":
            problems.append("%s should PASS, got %s" % (check, by.get(check, {}).get("status")))
    if "audit" in spec:
        a = by.get(spec["audit"]["check"])
        if not a or a["status"] != "FAIL" or a["class"] != spec["audit"]["class"]:
            problems.append("%s: expected FAIL/%s" % (spec["audit"]["check"], spec["audit"]["class"]))
    return not problems, "; ".join(problems) or "failed as expected (%s %s)" % (
        want["check"], want["class"])


def overall(target, det, canaries, unlocked, guarded=True):
    """INVALID beats everything: the golden is not reproducible or a canary did not fail as
    expected. A run that would pass is UNLOCKED when locked files changed and UNGUARDED when the
    canaries were skipped."""
    if det["status"] != "PASS" or any(not c["ok"] for c in canaries.values()):
        state = "INVALID"
    else:
        state = summarize(target)
    if state == "PASS" and unlocked:
        state = "UNLOCKED"
    elif state == "PASS" and not guarded:
        state = "UNGUARDED"
    return state


# --- reports ------------------------------------------------------------------------------
def write_report(out, report):
    (out / "report.json").write_text(json.dumps(report, indent=1))
    lines = ["# emutest %s: **%s**" % (report["scenario"], report["overall"]), ""]
    if report["unlocked"]:
        lines += ["**UNLOCKED**: locked files differ from LOCK.json, so no verdict below can make "
                  "this run PASS: " + ", ".join(report["unlocked"]), ""]
    lines += ["* disc under test: `%s` (sha256 %s)" % (report["disc"], report["disc_hash"][:16]),
              "* reference: `%s` (sha256 %s)" % (report["reference"], report["reference_hash"][:16]),
              "* golden: key %s, hash %s%s" % (report["golden"]["key"],
                                               report["golden"]["golden_hash"][:16],
                                               (", refreshed from %s" % report["golden"]
                                                ["refreshed_from"][:16])
                                               if report["golden"].get("refreshed_from") else ""),
              "* self_determinism: %s (%s)" % (report["self_determinism"]["status"],
                                               report["self_determinism"]["detail"]),
              "* wall time: %s" % ", ".join("%s %.0f s" % kv for kv in report["timings"].items()),
              "", "## Disc under test", "", "| check | status | class | detail |",
              "|---|---|---|---|"]
    for v in report["audit"] + report["target"]:
        lines.append("| %s | %s | %s | %s |" % (v["check"], v["status"], v["class"] or "",
                                                v["detail"].replace("|", "/")))
    if report["canaries"]:
        lines += ["", "## Canaries (must fail in their class)", "", "| canary | ok | outcome |",
                  "|---|---|---|"]
        for name, c in report["canaries"].items():
            lines.append("| %s | %s | %s |" % (name, "yes" if c["ok"] else "**NO**", c["outcome"]))
    lines += ["", "Frames of each capture: `%s/frames/<capture>/`." % report["target_dir"], ""]
    (out / "report.md").write_text("\n".join(lines))


# --- commands -------------------------------------------------------------------------------
def default_reference():
    for p in (HERE.parent.parent / "orig" / "GYQE01", HERE.parent.parent.parent / "mssb-dtk" /
              "orig" / "GYQE01"):
        if (p / "sys" / "main.dol").exists():
            return p
    return None


def cmd_run(args):
    t_start = time.time()
    work = Path(args.work)
    reference = Path(args.reference or default_reference() or "")
    if not reference.exists():
        raise SystemExit("--reference: the retail disc the golden is made from")
    unlocked = lock.verify()
    if unlocked:
        log("UNLOCKED: " + "; ".join(unlocked))
    expected = load_json(HERE / "expected.json")["suites"].get(args.scenario, {})
    stamp = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
    out = work / "runs" / ("%s_%s" % (stamp, args.scenario))
    out.mkdir(parents=True)
    timings = {}
    ref_hash = disc_hash(reference)
    disc_h = disc_hash(args.disc)
    t0 = time.time()
    audit_v = audit_mod.audit(args.disc, reference)
    timings["tier0"] = time.time() - t0
    t0 = time.time()
    golden, gmeta = ensure_golden(reference, args.scenario, work, ref_hash=ref_hash)
    timings["golden"] = time.time() - t0
    scen, plan, movie, cps = prepare(args.scenario)
    ensure_image()
    jobs = {"target": (args.disc, plan, movie)}
    canary_specs = {} if args.no_canaries else expected.get("canaries", {})
    canary_audit = {}
    for name, spec in canary_specs.items():
        disc = reference
        if isinstance(spec.get("disc"), dict):
            disc = fixtures.build_disc(spec["disc"], reference, work, ref_hash)
            if "audit" in spec:
                canary_audit[name] = audit_mod.audit(disc, reference)
        drop = fixtures.drop_polls(spec["movie"]["drop_frames"]) if "movie" in spec else ()
        _, cplan, cmovie, _ = prepare(args.scenario, drop=drop)
        jobs[name] = (disc, cplan, cmovie)
    t0 = time.time()
    started = {name: start_session(d, p, m, out / name) for name, (d, p, m) in jobs.items()}
    runs = dict(zip(started, finish(list(started.values()))))
    timings["sessions"] = time.time() - t0
    timings["target_session"] = runs["target"]["session"]["timings"]["total_s"]
    ctx = {"reference": reference, "source_gltf": args.source_gltf, "mode": "target"}
    target = judge(scen, attach(runs["target"], cps), golden, dict(ctx, disc=args.disc))
    canaries = {}
    for name, spec in canary_specs.items():
        disc = jobs[name][0]
        v = judge(scen, attach(runs[name], cps), golden, dict(ctx, disc=disc, source_gltf=None))
        ok, text = canary_outcome(name, spec, v, canary_audit.get(name, ()))
        canaries[name] = {"ok": ok, "outcome": text, "verdicts": v,
                          "audit": canary_audit.get(name, [])}
    target_all = audit_v + target
    if unlocked:
        for v in target_all:
            v["unlocked"] = True
    det = gmeta["self_determinism"]
    state = overall(target_all, det, canaries, unlocked, guarded=bool(canary_specs))
    timings["total"] = time.time() - t_start
    report = {"scenario": args.scenario, "overall": state,
              "expected": expected.get("target", {}).get("overall"),
              "disc": str(args.disc), "disc_hash": disc_h, "reference": str(reference),
              "reference_hash": ref_hash, "golden": {k: gmeta.get(k) for k in (
                  "key", "golden_hash", "created", "refreshed_from")},
              "self_determinism": {k: det[k] for k in ("status", "class", "detail")},
              "unlocked": unlocked, "audit": audit_v, "target": target, "canaries": canaries,
              "target_dir": str(out / "target"), "timings": {k: round(v, 1) for k, v in
                                                             timings.items()}}
    write_report(out, report)
    log("")
    for v in target_all:
        log("  %-28s %-5s %-20s %s" % (v["check"], v["status"], v["class"] or "", v["detail"][:110]))
    for name, c in canaries.items():
        log("  canary %-21s %-5s %s" % (name, "ok" if c["ok"] else "NO", c["outcome"][:110]))
    log("%s  (report: %s)" % (state, out / "report.md"))
    return 0 if state == "PASS" else 1


def cmd_golden(args):
    reference = Path(args.reference or default_reference() or "")
    if not reference.exists():
        raise SystemExit("--reference: the retail disc")
    _, meta = ensure_golden(reference, args.scenario, Path(args.work), refresh=args.refresh)
    log(json.dumps(dict({k: meta[k] for k in ("key", "golden_hash", "created")},
                        self_determinism=meta["self_determinism"]["status"],
                        refreshed_from=meta.get("refreshed_from")), indent=1))
    return 0 if meta["self_determinism"]["status"] == "PASS" else 1


def cmd_goto(args):
    routes = sc.load_routes()
    chain, name = [], args.route
    while name:
        if name not in routes["routes"]:
            raise SystemExit("unknown route %s (have: %s)" % (name, ", ".join(routes["routes"])))
        chain.insert(0, name)
        name = routes["routes"][name].get("after")
    params = {"character": args.character} if args.character is not None else {}
    scen = {"routes": chain, "params": dict(routes["routes"][chain[-1]].get("params", {}), **params),
            "watches": list(routes["watches"]),
            "breaks": sorted({c["break"] for n in chain for c in routes["routes"][n]["checkpoints"]
                              if "break" in c}),
            "captures": [], "end_after": args.frames}
    snaps = [{"name": n, "addr": addr.resolve(n), "size": addr.size(n)} for n in SNAPSHOT_STRUCTS]
    plan, movie, cps = sc.compile_plan(scen, routes, extra={"keep_last": args.frames,
                                                           "snapshots": snaps})
    ensure_image()
    out = Path(args.work) / "goto" / ("%s_%s" % (datetime.datetime.now().strftime("%Y%m%d_%H%M%S"),
                                                args.route))
    run, = finish([start_session(args.disc, plan, movie, out)])
    run = attach(run, cps)
    s = run["session"]
    log("status %s, retrace %d, %.0f s" % (s["status"], s["final_retrace"], s["timings"]["total_s"]))
    for c in cps:
        log("  checkpoint %-20s %s" % (c["id"], run["arrivals"][c["id"]]))
    for e in s["events"]:
        if e["kind"] == "break":
            log("  break %-14s retrace %d regs %s" % (e["name"], e["retrace"], e.get("regs")))
    log("frames: %s" % (out / "frames" / "last"))
    for n, snap in s["snapshots"].items():
        log("  %-18s 0x%08X +0x%X -> %s" % (n, snap["addr"], snap["size"], out / snap["file"]))
    return 0 if s["status"] == "ok" else 1


def cmd_audit(args):
    verdicts = audit_mod.audit(args.disc, args.reference)
    for v in verdicts:
        log("  %-18s %-5s %-20s %s" % (v["check"], v["status"], v["class"] or "", v["detail"]))
    return 0 if summarize(verdicts) == "PASS" else 1


def cmd_lock(args):
    data = lock.write()
    log("LOCK.json: %d files, %s, Dolphin %s. Commit it alone: git commit -m \"relock: <why>\"" % (
        len(data["files"]), data["base_image"], data["dolphin_version"]))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--work", default=str(WORK), help="output and cache folder")
    sub = parser.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("run")
    p.add_argument("--disc", required=True)
    p.add_argument("--reference")
    p.add_argument("--scenario", default="tier1_preview")
    p.add_argument("--source-gltf", help="the glTF the edit was made from (bones.source)")
    p.add_argument("--no-canaries", action="store_true",
                   help="skip the canaries (quick look; the result is then UNGUARDED, never PASS)")
    p = sub.add_parser("golden")
    p.add_argument("--reference")
    p.add_argument("--scenario", default="tier1_preview")
    p.add_argument("--refresh", action="store_true")
    p = sub.add_parser("goto")
    p.add_argument("route")
    p.add_argument("--disc", required=True)
    p.add_argument("--frames", type=int, default=5)
    p.add_argument("--character", type=int)
    p = sub.add_parser("audit")
    p.add_argument("--disc", required=True)
    p.add_argument("--reference", required=True)
    sub.add_parser("lock")
    args = parser.parse_args(argv)
    return {"run": cmd_run, "golden": cmd_golden, "goto": cmd_goto, "audit": cmd_audit,
            "lock": cmd_lock}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())
