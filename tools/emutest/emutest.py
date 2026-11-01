#!/usr/bin/env python3
"""Emulator test harness for GYQE01 mods: play a scenario in headless Dolphin (Docker) on a
patched disc and judge it against the reference disc's golden run.

    py emutest.py run     --disc <patched disc> [--reference <retail disc>] [--scenario tier1_preview]
                          [--source-gltf edited.gltf] [--no-canaries]
    py emutest.py golden  [--reference <retail disc>] [--scenario tier1_preview] [--refresh]
    py emutest.py goto    <route> --disc <disc> [--frames 5] [--character N] [--read ADDR:SIZE]
    py emutest.py audit   --disc <patched disc> [--reference <retail disc>]
    py emutest.py replay  <run id> [--disc <same disc, if it moved>]
    py emutest.py compare [<run a> [<run b>]]     # default: the last run vs the previous one
    py emutest.py runs                            # the index, newest last
    py emutest.py lock                            # deliberate: rewrites LOCK.json ("relock: why")

Discs are extracted folders (sys/ + files/) or .iso files; any patched disc works (importer,
Clone Maker, gpc.py rebuild-disc); the harness never writes to them. `run` = Tier 0 audit (on
the host while the containers play), the golden (two runs of the reference, cached per
disc/scenario/Dolphin/harness), the disc under test and the canaries (expected.json) in parallel
containers, then every oracle the scenario declares. Overall: PASS, FAIL, INVALID (the golden is
not reproducible or a canary did not fail as expected), UNLOCKED (would pass, but a locked file
differs from LOCK.json) or UNGUARDED (would pass, canaries skipped).

Every command writes a run folder <work>/runs/<id>/ that is never overwritten (inputs: plan,
movie, Dolphin INIs; Dolphin output and log; event log, memory reads, capture frames; report and
metrics) and appends a line to <work>/runs/index.jsonl. `replay` re-runs a run from its folder and
says whether it reproduced; `compare` shows metric deltas and flags regressions. --work defaults
to <repo>/.scratch/emutest: game frames and memory, never commit or share. Needs Docker; the
image is built from the Dockerfile here on first use. Stdlib only.
"""
import argparse
import datetime
import hashlib
import json
import os
from pathlib import Path
import secrets
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
sys.path.insert(0, str(HERE))
import addr  # noqa: E402
import audit as audit_mod  # noqa: E402
import fixtures  # noqa: E402
import lock  # noqa: E402
import oracles  # noqa: E402
import scenario as sc  # noqa: E402

IMAGE = "mssb-emutest"
WORK = REPO / ".scratch" / "emutest"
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


def default_reference():
    for p in (REPO / "orig" / "GYQE01", REPO.parent / "mssb-dtk" / "orig" / "GYQE01"):
        if (p / "sys" / "main.dol").exists():
            return p
    return None


def reference_arg(value):
    ref = Path(value) if value else default_reference()
    if not ref or not ref.exists():
        raise SystemExit("--reference: the retail disc the golden is made from")
    return ref


# --- run folders ------------------------------------------------------------------------------
def git_commit():
    try:
        head = subprocess.run(["git", "-C", str(REPO), "rev-parse", "HEAD"], capture_output=True,
                              text=True).stdout.strip()
        dirty = subprocess.run(["git", "-C", str(REPO), "status", "--porcelain", "--", "tools"],
                               capture_output=True, text=True).stdout.strip()
        return head + ("+dirty" if dirty else "")
    except OSError:
        return None


def image_id():
    r = subprocess.run(["docker", "image", "inspect", "-f", "{{.Id}}", IMAGE], capture_output=True,
                       text=True)
    return r.stdout.strip() or None


def new_run(work, kind, name):
    """A fresh run folder (never reused) and its run.json skeleton."""
    rid = "%s_%s_%s_%s" % (datetime.datetime.now().strftime("%Y%m%d_%H%M%S"), kind, name,
                           secrets.token_hex(2))
    folder = Path(work) / "runs" / rid
    folder.mkdir(parents=True)
    lock_file = HERE / "LOCK.json"
    meta = {"id": rid, "kind": kind, "scenario": name,
            "started": datetime.datetime.now().isoformat(timespec="seconds"),
            "git_commit": git_commit(),
            "lock_hash": hashlib.sha256(lock_file.read_bytes()).hexdigest() if lock_file.exists()
            else None, "lock_mismatch": lock.verify(), "dolphin_pinned": lock.dockerfile_pins()[1],
            "image_id": image_id(), "sessions": {}}
    return rid, folder, meta


def close_run(work, folder, meta, verdict, metrics):
    meta["verdict"] = verdict
    meta["metrics"] = metrics
    meta["finished"] = datetime.datetime.now().isoformat(timespec="seconds")
    (folder / "run.json").write_text(json.dumps(meta, indent=1))
    row = {k: meta.get(k) for k in ("id", "kind", "scenario", "started", "git_commit", "verdict")}
    row["discs"] = {n: s.get("disc_hash") for n, s in meta["sessions"].items()}
    row["timings"] = metrics.get("timings", {})
    with open(Path(work) / "runs" / "index.jsonl", "a") as f:
        f.write(json.dumps(row) + "\n")


def read_index(work):
    path = Path(work) / "runs" / "index.jsonl"
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()] \
        if path.exists() else []


# --- docker ---------------------------------------------------------------------------------
def ensure_image():
    if subprocess.run(["docker", "image", "inspect", IMAGE], capture_output=True).returncode:
        log("building the %s image (once) ..." % IMAGE)
        subprocess.run(["docker", "build", "-t", IMAGE, str(HERE)], check=True)


def user_args():
    if hasattr(os, "getuid"):
        return ["--user", "%d:%d" % (os.getuid(), os.getgid()), "-e", "HOME=/tmp"]
    return ["-e", "HOME=/tmp"]


def start_session(disc, plan, movie, out, meta=None, name=None, dhash=None):
    """Start one container on (disc, plan, movie) writing to `out`; returns (Popen, out)."""
    out = Path(out)
    out.mkdir(parents=True)
    (out / "plan.json").write_text(json.dumps(plan, indent=1))
    (out / "run.dtm").write_bytes(movie)
    if meta is not None:
        meta["sessions"][name] = {"disc": str(Path(disc).resolve()), "disc_hash": dhash,
                                  "dir": out.name}
    mount, boot = disc_mount(disc)
    cmd = ["docker", "run", "--rm", "--shm-size=2g", *user_args(),
           "-v", "%s:/disc:ro" % mount, "-v", "%s:/work" % out.resolve(),
           "-v", "%s:/s:ro" % HERE, IMAGE, "python3", "/s/dolphin_session.py",
           "--disc", boot, "--movie", "/work/run.dtm", "--plan", "/work/plan.json",
           "--out", "/work"]
    return subprocess.Popen(cmd, stdout=open(out / "docker.log", "w"), stderr=subprocess.STDOUT), out


def finish(sessions):
    """Wait for (Popen, out) pairs; returns the loaded runs."""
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


# --- scenarios ------------------------------------------------------------------------------
def prepare(name, params=None, drop=()):
    scen = sc.load_scenario(name)
    plan, movie, cps = sc.compile_plan(scen, sc.load_routes(), params, drop_polls=drop)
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
        out += oracles.KINDS[spec["kind"]](sc.subst(spec, params), run, golden, ctx)
    return out


def session_fingerprint(run):
    """Hash of what a session observed: breakpoint and watch events (game proper), capture
    frames, bone tables. Two runs of the same inputs must give the same fingerprint."""
    s = run["session"]
    events = [{k: e[k] for k in ("retrace", "kind", "name", "value", "regs") if k in e}
              for e in sc.final_epoch(s["events"]) if e["kind"] in ("break", "watch")]
    frames = {c: oracles.frames.frame_hashes(run, c) for c in s["capture_frames"]}
    blob = json.dumps({"events": events, "frames": frames, "bones": s["bones"]}, sort_keys=True)
    return hashlib.sha256(blob.encode()).hexdigest()


def golden_key(reference_hash, name, plan, movie):
    harness = [lock.file_hash(HERE / n) for n in ("dolphin_session.py", "gdb.py", "Dockerfile")]
    blob = json.dumps([reference_hash, name, plan, hashlib.sha256(movie).hexdigest(),
                       lock.dockerfile_pins(), harness], sort_keys=True)
    return hashlib.sha256(blob.encode()).hexdigest()[:20]


def ensure_golden(reference, name, work, refresh=False, ref_hash=None):
    """(golden run, golden meta). The golden is two runs of the reference disc in one run folder
    (kind golden); the cache entry <work>/golden/<scenario>/<key>.json points at it."""
    scen, plan, movie, cps = prepare(name)
    ref_hash = ref_hash or disc_hash(reference)
    key = golden_key(ref_hash, name, plan, movie)
    cache = Path(work) / "golden" / name
    cache.mkdir(parents=True, exist_ok=True)
    entry = cache / (key + ".json")
    old = load_json(entry) if entry.exists() else None
    if old and not refresh:
        gdir = Path(work) / "runs" / old["run_id"]
        return attach({"session": load_json(gdir / "a" / "session.json"), "dir": gdir / "a"},
                      cps), old
    log("golden %s for %s: two runs of the reference disc ..." % (key, name))
    ensure_image()
    rid, folder, meta = new_run(work, "golden", name)
    t0 = time.time()
    a, b = finish([start_session(reference, plan, movie, folder / "a", meta, "a", ref_hash),
                   start_session(reference, plan, movie, folder / "b", meta, "b", ref_hash)])
    a, b = attach(a, cps), attach(b, cps)
    ctx = {"disc": reference, "reference": reference, "mode": "determinism"}
    verdicts = [v for v in judge(scen, b, a, ctx) if v["check"].split(".")[0] in
                ("boot", "checkpoint", "events", "frames", "bones")]
    prints = [session_fingerprint(a), session_fingerprint(b)]
    ok = prints[0] == prints[1] and all(v["status"] != "FAIL" for v in verdicts)
    det = {"check": "self_determinism", "status": "PASS" if ok else "FAIL",
           "class": None if ok else "NONDETERMINISTIC",
           "detail": "golden runs a/b fingerprints %s / %s" % (prints[0][:12], prints[1][:12]),
           "verdicts": verdicts}
    gmeta = {"key": key, "scenario": name, "run_id": rid, "reference_hash": ref_hash,
             "golden_hash": prints[0], "self_determinism": det, "created": meta["started"],
             "refreshed_from": old and old["golden_hash"]}
    entry.write_text(json.dumps(gmeta, indent=1))
    with open(cache / "history.jsonl", "a") as f:
        f.write(json.dumps({"key": key, "run_id": rid, "old_hash": old and old["golden_hash"],
                            "new_hash": prints[0], "refresh": refresh,
                            "at": meta["started"]}) + "\n")
    meta["golden"] = gmeta
    metrics = {"timings": {"golden": round(time.time() - t0, 1)}, "session": session_metrics(a)}
    close_run(work, folder, meta, det["status"], metrics)
    return a, gmeta


# --- verdicts, metrics ------------------------------------------------------------------------
def summarize(verdicts):
    return "FAIL" if any(v["status"] == "FAIL" for v in verdicts) else "PASS"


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
            problems.append("%s: expected FAIL/%s, got %s" % (
                spec["audit"]["check"], spec["audit"]["class"], a and "%s/%s" % (
                    a["status"], a["class"])))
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


def session_metrics(run):
    s = run["session"]
    t = s["timings"]
    run_s = t.get("run_s") or 0
    emulated = run_s - t.get("bone_reads_s", 0)
    m = {"session_s": t.get("total_s"), "run_s": run_s, "bone_reads_s": t.get("bone_reads_s", 0),
         "retraces": s["final_retrace"],
         "fps": round(s["final_retrace"] / emulated, 1) if emulated > 0 else None}
    if "arrivals" in run:
        m["checkpoint_frames"] = run["arrivals"]
    return m


def verdict_metrics(verdicts):
    out = {"pass": sum(v["status"] == "PASS" for v in verdicts),
           "fail": sum(v["status"] == "FAIL" for v in verdicts),
           "skip": sum(v["status"] == "SKIP" for v in verdicts),
           "verdicts": {v["check"]: v["status"] + ("/" + v["class"] if v["class"] else "")
                        for v in verdicts}}
    for v in verdicts:
        for k, x in v.get("metrics", {}).items():
            out["%s.%s" % (v["check"], k)] = x
    return out


def write_report(out, report):
    (out / "report.json").write_text(json.dumps(report, indent=1))
    lines = ["# emutest %s: **%s**" % (report["scenario"], report["overall"]), ""]
    if report["unlocked"]:
        lines += ["**UNLOCKED**: locked files differ from LOCK.json, so no verdict below can make "
                  "this run PASS: " + ", ".join(report["unlocked"]), ""]
    g = report["golden"]
    lines += ["* run: `%s` (git %s)" % (report["id"], report["git_commit"]),
              "* disc under test: `%s` (sha256 %s)" % (report["disc"], report["disc_hash"][:16]),
              "* reference: `%s` (sha256 %s)" % (report["reference"], report["reference_hash"][:16]),
              "* golden: key %s, hash %s, run `%s`%s" % (
                  g["key"], g["golden_hash"][:16], g["run_id"],
                  (", refreshed from %s" % g["refreshed_from"][:16]) if g.get("refreshed_from")
                  else ""),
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
    lines += ["", "Capture frames: `target/frames/<capture>/` in this folder. Replay: "
              "`py emutest.py replay %s`." % report["id"], ""]
    (out / "report.md").write_text("\n".join(lines))


# --- commands -------------------------------------------------------------------------------
def cmd_run(args):
    t_start = time.time()
    work = Path(args.work)
    reference = reference_arg(args.reference)
    expected = load_json(HERE / "expected.json")["suites"].get(args.scenario, {})
    ref_hash = disc_hash(reference)
    disc_h = disc_hash(args.disc)
    timings = {}
    t0 = time.time()
    golden, gmeta = ensure_golden(reference, args.scenario, work, ref_hash=ref_hash)
    timings["golden"] = time.time() - t0
    rid, out, meta = new_run(work, "run", args.scenario)
    unlocked = meta["lock_mismatch"]
    if unlocked:
        log("UNLOCKED: " + "; ".join(unlocked))
    scen, plan, movie, cps = prepare(args.scenario)
    ensure_image()
    jobs = {"target": (args.disc, plan, movie, disc_h)}
    canary_specs = {} if args.no_canaries else expected.get("canaries", {})
    for name, spec in canary_specs.items():
        disc, h = reference, ref_hash
        if isinstance(spec.get("disc"), dict):
            disc = fixtures.build_disc(spec["disc"], reference, work, ref_hash)
            h = disc_hash(disc)
        drop = fixtures.drop_polls(spec["movie"]["drop_frames"]) if "movie" in spec else ()
        _, cplan, cmovie, _ = prepare(args.scenario, drop=drop)
        jobs[name] = (disc, cplan, cmovie, h)
    t0 = time.time()
    started = {name: start_session(d, p, m, out / name, meta, name, h)
               for name, (d, p, m, h) in jobs.items()}
    t1 = time.time()  # Tier 0 runs on the host while the containers play
    audit_v = audit_mod.audit(args.disc, reference)
    canary_audit = {name: audit_mod.audit(jobs[name][0], reference)
                    for name, spec in canary_specs.items() if "audit" in spec}
    timings["tier0"] = time.time() - t1
    runs = dict(zip(started, finish(list(started.values()))))
    timings["sessions"] = time.time() - t0
    ctx = {"reference": reference, "source_gltf": args.source_gltf, "mode": "target"}
    target = judge(scen, attach(runs["target"], cps), golden, dict(ctx, disc=args.disc))
    canaries = {}
    for name, spec in canary_specs.items():
        v = judge(scen, attach(runs[name], cps), golden,
                  dict(ctx, disc=jobs[name][0], source_gltf=None))
        ok, text = canary_outcome(name, spec, v, canary_audit.get(name, ()))
        canaries[name] = {"ok": ok, "outcome": text, "verdicts": v,
                          "audit": canary_audit.get(name, [])}
    target_all = audit_v + target
    for v in target_all:
        v["unlocked"] = bool(unlocked)
    det = gmeta["self_determinism"]
    state = overall(target_all, det, canaries, unlocked, guarded=bool(canary_specs))
    timings["total"] = time.time() - t_start
    timings = {k: round(v, 1) for k, v in timings.items()}
    metrics = {"timings": timings, "session": session_metrics(runs["target"]),
               **verdict_metrics(target_all),
               "canaries": {n: c["ok"] for n, c in canaries.items()}}
    report = {"id": rid, "git_commit": meta["git_commit"], "scenario": args.scenario,
              "overall": state, "expected": expected.get("target", {}).get("overall"),
              "disc": str(args.disc), "disc_hash": disc_h, "reference": str(reference),
              "reference_hash": ref_hash,
              "golden": {k: gmeta.get(k) for k in ("key", "golden_hash", "run_id", "created",
                                                   "refreshed_from")},
              "self_determinism": {k: det[k] for k in ("status", "class", "detail")},
              "unlocked": unlocked, "audit": audit_v, "target": target, "canaries": canaries,
              "timings": timings, "metrics": metrics}
    write_report(out, report)
    meta.update(golden_run=gmeta["run_id"], checkpoints=cps, source_gltf=args.source_gltf)
    close_run(work, out, meta, state, metrics)
    log("")
    for v in target_all:
        log("  %-28s %-5s %-20s %s" % (v["check"], v["status"], v["class"] or "", v["detail"][:110]))
    for name, c in canaries.items():
        log("  canary %-21s %-5s %s" % (name, "ok" if c["ok"] else "NO", c["outcome"][:110]))
    log("%s  (run %s, %.0f s; report %s)" % (state, rid, timings["total"], out / "report.md"))
    return 0 if state == "PASS" else 1


def cmd_golden(args):
    _, meta = ensure_golden(reference_arg(args.reference), args.scenario, Path(args.work),
                            refresh=args.refresh)
    log(json.dumps(dict({k: meta[k] for k in ("key", "golden_hash", "run_id", "created")},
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
    for spec in args.read or []:
        where, size = spec.split(":")
        snaps.append({"name": "mem_%08X" % addr.resolve(where), "addr": addr.resolve(where),
                      "size": int(size, 0)})
    plan, movie, cps = sc.compile_plan(scen, routes, extra={"keep_last": args.frames,
                                                           "snapshots": snaps})
    ensure_image()
    rid, folder, meta = new_run(args.work, "goto", args.route)
    meta["checkpoints"] = cps
    run, = finish([start_session(args.disc, plan, movie, folder / "goto", meta, "goto",
                                 disc_hash(args.disc))])
    run = attach(run, cps)
    s = run["session"]
    close_run(args.work, folder, meta, s["status"], {"session": session_metrics(run)})
    log("run %s: status %s, retrace %d, %.0f s" % (rid, s["status"], s["final_retrace"],
                                                   s["timings"]["total_s"]))
    for c in cps:
        log("  checkpoint %-20s %s" % (c["id"], run["arrivals"][c["id"]]))
    for e in s["events"]:
        if e["kind"] == "break":
            log("  break %-14s retrace %d regs %s" % (e["name"], e["retrace"], e.get("regs")))
    log("frames: %s" % (run["dir"] / "frames" / "last"))
    for n, snap in s["snapshots"].items():
        log("  %-18s 0x%08X +0x%X -> %s" % (n, snap["addr"], snap["size"], run["dir"] / snap["file"]))
    return 0 if s["status"] == "ok" else 1


def cmd_audit(args):
    verdicts = audit_mod.audit(args.disc, reference_arg(args.reference))
    for v in verdicts:
        log("  %-18s %-5s %-20s %s" % (v["check"], v["status"], v["class"] or "", v["detail"]))
    return 0 if summarize(verdicts) == "PASS" else 1


def cmd_replay(args):
    """Re-run every session of a past run from its saved plan and movie, on the same discs
    (checked by hash), and compare what was observed."""
    work = Path(args.work)
    src = work / "runs" / args.run
    meta = load_json(src / "run.json")
    problems = []
    if meta.get("lock_hash") != hashlib.sha256((HERE / "LOCK.json").read_bytes()).hexdigest():
        problems.append("LOCK.json differs from the run's")
    if meta.get("image_id") and meta["image_id"] != image_id():
        problems.append("Docker image differs from the run's (%s)" % meta["image_id"][:19])
    ensure_image()
    rid, folder, new = new_run(work, "replay", meta["scenario"])
    new["replay_of"] = args.run
    jobs = {}
    for name, s in meta["sessions"].items():
        disc = Path(args.disc) if args.disc and name in ("target", "goto") else Path(s["disc"])
        h = disc_hash(disc)
        if s.get("disc_hash") and h != s["disc_hash"]:
            problems.append("%s: disc %s has another hash than the run's" % (name, disc))
            continue
        d = src / s["dir"]
        jobs[name] = start_session(disc, load_json(d / "plan.json"), (d / "run.dtm").read_bytes(),
                                   folder / name, new, name, h)
    results = {}
    for name, run in zip(jobs, finish(list(jobs.values()))):
        d = src / meta["sessions"][name]["dir"]
        a = session_fingerprint({"session": load_json(d / "session.json"), "dir": d})
        b = session_fingerprint(run)
        results[name] = {"reproduced": a == b, "before": a[:16], "after": b[:16]}
        if a != b:
            problems.append("%s: observed something else (fingerprint %s -> %s)" % (
                name, a[:12], b[:12]))
    verdict = "REPRODUCED" if not problems else "MISMATCH"
    close_run(work, folder, new, verdict, {"replay": results})
    for name, r in results.items():
        log("  %-12s %s (%s -> %s)" % (name, "same" if r["reproduced"] else "DIFFERENT",
                                       r["before"], r["after"]))
    for p in problems:
        log("  ! " + p)
    log("%s  (run %s)" % (verdict, rid))
    return 0 if verdict == "REPRODUCED" else 1


def flatten(d, prefix=""):
    out = {}
    for k, v in d.items():
        if isinstance(v, dict):
            out.update(flatten(v, prefix + k + "."))
        else:
            out[prefix + k] = v
    return out


def regressions(ma, mb, va, vb, t):
    """[(key, before, after, flag)] for every changed metric; flag '' when not a regression."""
    rows = []
    if va != vb:
        rows.append(("overall", va, vb, "CHANGED"))
    for k in sorted(set(ma) | set(mb)):
        x, y = ma.get(k), mb.get(k)
        if x == y:
            continue
        flag = ""
        numeric = all(isinstance(v, (int, float)) and not isinstance(v, bool) for v in (x, y))
        if k.startswith("verdicts.") or k.startswith("canaries."):
            flag = "CHANGED"
        elif numeric and (k.startswith("timings.") or k.endswith("_s")):
            if y > x * (1 + t["slower_pct"] / 100.0) and y - x > t["slower_min_s"]:
                flag = "SLOWER"
        elif numeric and "residual" in k:
            if y > max(x * t["residual_factor"], t["residual_floor"]):
                flag = "RESIDUAL UP"
        elif k.startswith("session.checkpoint_frames."):
            flag = "MOVED"
        elif numeric and k in ("fail",) and y > x:
            flag = "MORE FAILS"
        elif numeric and k.endswith("differing_frames") and y > x:
            flag = "MORE PIXELS"
        rows.append((k, x, y, flag))
    return rows


def cmd_compare(args):
    """Metric deltas between two runs of a scenario; regressions per thresholds.json."""
    work = Path(args.work)
    rows = [r for r in read_index(work) if r["kind"] == "run"]
    if args.b:
        a, b = args.a, args.b
    else:
        b = args.a or (rows[-1]["id"] if rows else None)
        if not b:
            raise SystemExit("no runs yet")
        scen = load_json(work / "runs" / b / "run.json")["scenario"]
        prev = [r["id"] for r in rows if r["scenario"] == scen and r["id"] < b]
        if not prev:
            raise SystemExit("no earlier run of %s" % scen)
        a = prev[-1]
    ra, rb = (load_json(work / "runs" / x / "run.json") for x in (a, b))
    out = regressions(flatten(ra["metrics"]), flatten(rb["metrics"]), ra["verdict"],
                      rb["verdict"], thresholds()["compare"])
    log("%s -> %s" % (a, b))
    for k, x, y, flag in out:
        log("  %-52s %-16s %-16s %s" % (k, x, y, flag))
    flagged = [r for r in out if r[3]]
    log("regressions: %s" % ("; ".join("%s %s -> %s" % r[:3] for r in flagged) or "none"))
    return 1 if flagged else 0


def cmd_runs(args):
    for r in read_index(args.work)[-args.last:]:
        log("%-56s %-10s %s" % (r["id"], r["verdict"],
                                ", ".join("%s %s" % kv for kv in r.get("timings", {}).items())))
    return 0


def cmd_lock(args):
    data = lock.write()
    log("LOCK.json: %d files, %s, Dolphin %s. Commit it alone: git commit -m \"relock: <why>\"" % (
        len(data["files"]), data["base_image"], data["dolphin_version"]))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--work", default=str(WORK), help="runs and cache folder")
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
    p.add_argument("--read", action="append", metavar="ADDR:SIZE",
                   help="also save this memory at the end (name+off or 0x address)")
    p = sub.add_parser("audit")
    p.add_argument("--disc", required=True)
    p.add_argument("--reference")
    p = sub.add_parser("replay")
    p.add_argument("run")
    p.add_argument("--disc", help="the disc under test, if it moved (its hash must match)")
    p = sub.add_parser("compare")
    p.add_argument("a", nargs="?")
    p.add_argument("b", nargs="?")
    p = sub.add_parser("runs")
    p.add_argument("--last", type=int, default=20)
    sub.add_parser("lock")
    args = parser.parse_args(argv)
    return {"run": cmd_run, "golden": cmd_golden, "goto": cmd_goto, "audit": cmd_audit,
            "replay": cmd_replay, "compare": cmd_compare, "runs": cmd_runs,
            "lock": cmd_lock}[args.cmd](args)


if __name__ == "__main__":
    sys.exit(main())
