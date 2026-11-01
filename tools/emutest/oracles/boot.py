"""boot: the run finished its scenario without a crash, hang or harness error."""


def check(spec, run, golden, ctx):
    from . import verdict
    s = run["session"]
    if s.get("crash"):
        c = s["crash"]
        return [verdict("boot", False, "CRASH", "%s hit at retrace %d (r3..r5 %s, LR %08x)" % (
            c["name"], c["retrace"], [hex(c["regs"][k]) for k in ("3", "4", "5")],
            c["regs"]["67"]), c["retrace"], ["session.json"])]
    if s["status"] == "timeout":
        return [verdict("boot", False, "HANG", "wall-clock timeout at retrace %d" %
                        s["final_retrace"], s["final_retrace"])]
    if s["status"] != "ok":
        return [verdict("boot", False, "HARNESS_ERROR", "session status %s" % s["status"],
                        evidence=["session.json", "dolphin.log"])]
    if not s.get("epoch"):
        return [verdict("boot", False, "HANG", "the game never reached VIInit")]
    return [verdict("boot", True, detail="reached retrace %d, %d frames dumped" % (
        s["final_retrace"], s["dumped_frames"]))]
