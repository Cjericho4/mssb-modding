"""checkpoints: every route arrival checkpoint holds inside its window and, against a golden,
on the same frame (input checkpoints) or within the load tolerance (load checkpoints). A
missing checkpoint is the route's `on_miss` class (DESYNC for menus, HANG for a load that
started and never finished)."""


def check(spec, run, golden, ctx):
    from . import verdict
    t = ctx["thresholds"]["checkpoints"]
    out = []
    for c in run["checkpoints"]:
        got = run["arrivals"].get(c["id"])
        name = "checkpoint.%s" % c["id"]
        if got is None:
            out.append(verdict(name, False, c.get("on_miss", "DESYNC"),
                               "not reached in frames %d..%d" % tuple(c["window"]),
                               c["window"][0]))
            continue
        if golden is None:
            out.append(verdict(name, True, detail="frame %d" % got, metrics={"frame": got}))
            continue
        ref = golden["arrivals"].get(c["id"])
        tol = t["input_tolerance_frames"] if c["kind"] == "input" else t["load_tolerance_frames"]
        ok = ref is not None and abs(got - ref) <= tol
        out.append(verdict(name, ok, "DESYNC", "frame %d, golden %s (tolerance %d)" % (
            got, ref, tol), got, metrics={"frame": got}))
    return out
