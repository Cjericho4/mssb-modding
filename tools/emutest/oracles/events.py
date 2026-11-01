"""events: the breakpoint event log (load and animation hooks) matches the golden's: same
order, same register arguments, each event within the load shift of the golden's frame."""


def check(spec, run, golden, ctx):
    from . import verdict
    if golden is None:
        return [verdict("events", True, skip=True, detail="no golden")]
    names = set(spec.get("breaks", []))
    t = ctx["thresholds"]["events"]

    def log(r):
        return [e for e in r["session"]["events"] if e["kind"] == "break" and e["name"] in names]
    a, b = log(run), log(golden)
    for k in range(max(len(a), len(b))):
        if k >= len(a) or k >= len(b):
            extra = (a if len(a) > len(b) else b)[k]
            return [verdict("events", False, "EVENT_MISMATCH", "event %d (%s at %d) only in the %s" % (
                k, extra["name"], extra["retrace"], "run" if len(a) > len(b) else "golden"),
                extra["retrace"])]
        x, y = a[k], b[k]
        rx, ry = ({r: v for r, v in e.get("regs", {}).items() if r not in t["ignore_regs"]}
                  for e in (x, y))
        if x["name"] != y["name"] or (t["compare_regs"] and rx != ry):
            return [verdict("events", False, "EVENT_MISMATCH", "event %d: %s %s, golden %s %s" % (
                k, x["name"], rx, y["name"], ry), x["retrace"])]
        if abs(x["retrace"] - y["retrace"]) > t["load_shift_frames"]:
            return [verdict("events", False, "EVENT_SHIFT", "event %d (%s): frame %d, golden %d" % (
                k, x["name"], x["retrace"], y["retrace"]), x["retrace"])]
    return [verdict("events", True, detail="%d events identical" % len(a))]
