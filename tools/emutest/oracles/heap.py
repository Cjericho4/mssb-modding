"""heap: free space left in the game's own two-ended bump arena (lbl_803C7898 = {gap, low cursor,
high cursor}; _OSAllocFromHeap / fn_800ACF34 never check exhaustion, so running out corrupts
memory instead of failing). The scenario breaks at the return of every arena writer (low and
high allocation, resize/free of the last low block, set-arena) and reads the three words there,
so the minimum gap over those events is the exact minimum over the run (direct writes by other
code are covered by the end-of-frame `heap_gap` watch, reported next to it). PASS when the
minimum gap is at least thresholds.json heap.min_gap_bytes; the model pools (`pools`) and the
largest allocations are reported, and the full allocation table goes to <session>/heap.json.

spec: {kind: heap, breaks: [writer break names], pools: [pool break names], watch: "heap_gap"}
"""
import json

LO, HI = "heap_alloc_lo", "heap_alloc_hi"


def _hex(v):
    return "0x%X" % v if v is not None else None


def summary(session, spec, retrace_to_route=None):
    writers = set(spec.get("breaks", []))
    pools = set(spec.get("pools", []))
    rows, pool_rows = [], []
    bad_words = 0
    pending = []  # pool calls waiting for the low alloc they lead to
    for e in session["events"]:
        if e["kind"] != "break" or "gap" not in e:
            continue
        r = e.get("regs", {})
        if e["name"] in pools:
            pending.append({"pool": e["name"], "retrace": e["retrace"], "request": r.get("4"),
                            "caller": _hex(r.get("67")), "gap_before": e["gap"],
                            "low_before": _hex(e["low"]), "high_before": _hex(e["high"]),
                            **{k: _hex(e[k]) for k in ("os_lo", "os_hi", "scene_lo", "scene_hi")
                               if k in e}})
            continue
        if e["name"] not in writers:
            continue
        if e["high"] - e["low"] != e["gap"]:
            bad_words += 1
        size = None
        if e["name"] == LO:
            size = r["7"] - r["3"]   # the block's aligned size (r7 = its end = the new low)
        elif e["name"] == HI:
            size = r["6"] - r["7"]   # old high - new high (block + 8-byte prefix + alignment)
        row = {"retrace": e["retrace"], "epoch": e.get("epoch", 0), "writer": e["name"],
               "caller": _hex(r.get("67")), "block": _hex(r.get("3")), "size": size,
               "gap": e["gap"], "low": _hex(e["low"]), "high": _hex(e["high"])}
        rows.append(row)
        if pending and e["name"] == LO:
            p = pending.pop(0)
            p.update(gap_after=e["gap"], block=row["block"], size=size)
            pool_rows.append(p)
    pool_rows += pending
    low = min(rows, key=lambda x: x["gap"]) if rows else None
    top = max((e.get("epoch", 0) for e in session["events"]), default=0)
    watch = [e for e in session["events"] if e["kind"] == "watch" and
             e["name"] == spec.get("watch", "heap_gap") and e.get("epoch", 0) == top]
    wlow = min(watch, key=lambda e: e["value"]) if watch else None
    disarm = next((e["retrace"] for e in session["events"] if e["kind"] == "disarm"), None)
    return {"min_gap": low["gap"] if low else None, "min_at": low,
            "min_watch_gap": wlow["value"] if wlow else None,
            "min_watch_retrace": wlow["retrace"] if wlow else None,
            "breaks_disarmed_at": disarm, "writes": len(rows),
            "inconsistent_words": bad_words, "pools": pool_rows,
            "largest": sorted((x for x in rows if x["size"]), key=lambda x: -x["size"])[:12],
            "table": rows}


def lowest(s):
    """The run's minimum: the lowest breakpoint read, or a lower end-of-frame watch value
    (after the breaks were disarmed)."""
    m = dict(s["min_at"])
    if s["min_watch_gap"] is not None and s["min_watch_gap"] < m["gap"]:
        m.update(gap=s["min_watch_gap"], retrace=s["min_watch_retrace"], writer="watch",
                 caller="?")
    return m


def check(spec, run, golden, ctx):
    from . import verdict
    s = summary(run["session"], spec)
    try:
        (run["dir"] / "heap.json").write_text(json.dumps(s, indent=1))
    except (OSError, TypeError, KeyError):
        pass
    need = ctx["thresholds"].get("heap", {}).get("min_gap_bytes", 0)
    metrics = {"min_gap": s["min_gap"], "min_watch_gap": s["min_watch_gap"],
               "writes": s["writes"]}
    for p in s["pools"]:
        metrics["%s_request" % p["pool"]] = p["request"]
        if "gap_after" in p:
            metrics["%s_gap_after" % p["pool"]] = p["gap_after"]
    g = summary(golden["session"], spec) if golden else None
    g = lowest(g)["gap"] if g and g["min_gap"] is not None else None
    if s["min_gap"] is None:
        return [verdict("heap", False, "HEAP_NOT_MEASURED", "no arena write was seen",
                        metrics=metrics)]
    if spec.get("pools") and not any("gap_after" in p for p in s["pools"]):
        return [verdict("heap", False, "HEAP_NOT_MEASURED", "no model pool was allocated (%s)" %
                        ", ".join(spec["pools"]), metrics=metrics)]
    m = lowest(s)
    metrics["min_gap_all"] = m["gap"]
    if g is not None:
        metrics.update(golden_min_gap=g, min_gap_delta=m["gap"] - g)
    pools = "; ".join("%s r4=0x%X gap %d -> %s" % (p["pool"], p["request"], p["gap_before"],
                                                    p.get("gap_after")) for p in s["pools"])
    detail = ("minimum gap %d bytes (0x%X) at retrace %d after %s from %s%s; %s; need >= %d" % (
        m["gap"], m["gap"], m["retrace"], m["writer"], m["caller"],
        "" if g is None else " (golden %d, delta %+d)" % (g, m["gap"] - g), pools, need))
    if s["inconsistent_words"]:
        detail += "; %d reads where gap != high - low" % s["inconsistent_words"]
    return [verdict("heap", m["gap"] >= need, "HEAP_LOW", detail, m["retrace"],
                    metrics=metrics)]
