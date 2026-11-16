"""Generic oracle kinds. Each module has `check(spec, run, golden, ctx) -> [verdict]`.

run / golden: {"session": session.json dict, "dir": Path, "checkpoints": [...],
               "arrivals": {id: retrace}} (golden None when there is none)
ctx: {"thresholds", "params", "disc" (disc under test), "reference" (golden disc),
      "source_gltf" (optional), "mode": "target" | "determinism" | "golden"}
A verdict: {check, status PASS|FAIL|SKIP, class (failure class or None), detail,
first_bad_frame, evidence, metrics}. Feature suites declare oracles in scenario JSON; a new module is
needed only for a new kind of observation.
"""
from . import boot, checkpoints, events, frames, bones, memory, heap

KINDS = {"boot": boot.check, "checkpoints": checkpoints.check, "events": events.check,
         "frames": frames.check, "bones": bones.check, "memory": memory.check,
         "heap": heap.check}


def verdict(check, ok, cls=None, detail="", first_bad_frame=None, evidence=(), skip=False,
            metrics=None):
    """`metrics`: numbers emutest.py compare tracks between runs (residuals, frames, counts)."""
    return {"check": check, "status": "SKIP" if skip else ("PASS" if ok else "FAIL"),
            "class": None if ok or skip else cls, "detail": detail,
            "first_bad_frame": first_bad_frame, "evidence": list(evidence),
            "metrics": metrics or {}}
