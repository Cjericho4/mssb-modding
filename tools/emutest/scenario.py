"""Scenarios and routes -> a session plan and a movie; checkpoints evaluated from a run's events.

A route (scenarios/routes.json) is a screen-to-screen step list with arrival checkpoints, in
frames relative to the route's start; a route starts where the previous one ends. A scenario
(scenarios/<id>.json) lists routes, parameters, the watches and breakpoints to log, captures
and the oracles to apply. Feature suites add routes and scenarios as data; nothing here is
specific to one screen or character. Stdlib only.
"""
import json
from pathlib import Path

import addr
import dtm

HERE = Path(__file__).resolve().parent
SCENARIOS = HERE / "scenarios"
TYPE_BITS = {"u8": (24, 0xFF, False), "s8": (24, 0xFF, True), "u16": (16, 0xFFFF, False),
             "s16": (16, 0xFFFF, True), "u32": (0, 0xFFFFFFFF, False)}
POLLS_PER_FRAME = 2   # SI polls per VI retrace in this game (measured, M1 findings)
POLL_OFFSET = 2       # the game sees poll p on retrace p/2 - 2


def load_routes():
    return json.loads((SCENARIOS / "routes.json").read_text())


def load_scenario(name):
    path = Path(name) if name.endswith(".json") else SCENARIOS / (name + ".json")
    return json.loads(path.read_text())


def subst(value, params):
    if isinstance(value, str) and value.startswith("$"):
        return params[value[1:]]
    if isinstance(value, dict):
        return {k: subst(v, params) for k, v in value.items()}
    if isinstance(value, list):
        return [subst(v, params) for v in value]
    return value


def timeline(routes, names):
    """[(name, route, start frame)] for a route chain; checks each route follows its `after`."""
    out, start, prev = [], 0, None
    for name in names:
        route = routes["routes"][name]
        if route.get("after") != prev:
            raise ValueError("route %s must follow %s, not %s" % (name, route.get("after"), prev))
        out.append((name, route, start))
        start += route["length"]
        prev = name
    return out


def checkpoints(routes, names, params):
    """Absolute checkpoints of a route chain: [{id, route, kind, window: [lo, hi], ...}]."""
    out = []
    for name, route, start in timeline(routes, names):
        for c in route.get("checkpoints", []):
            c = subst(dict(c), dict(route.get("params", {}), **params))
            c["route"] = name
            c["window"] = [start + c["window"][0], start + c["window"][1]]
            out.append(c)
    return out


def input_steps(routes, names, params):
    steps = []
    for name, route, start in timeline(routes, names):
        for s in route["steps"]:
            s = subst(dict(s), params)
            steps.append({"at": POLLS_PER_FRAME * (start + s["frame"] + POLL_OFFSET),
                          "hold": POLLS_PER_FRAME * s.get("hold", 1),
                          "buttons": s.get("buttons", []), **({"stick": s["stick"]}
                                                               if "stick" in s else {})})
    return steps


def watch_spec(name, w):
    shift, mask, signed = TYPE_BITS[w.get("type", "u32")]
    return {"name": name, "addr": addr.resolve(w["addr"]), "offsets": w.get("offsets", []),
            "shift": shift, "mask": mask, "signed": signed}


def compile_plan(scenario, routes, params=None, drop_polls=(), end=None, extra=None):
    """(plan dict, movie bytes, checkpoint list) for a scenario."""
    params = dict(scenario.get("params", {}), **(params or {}))
    names = scenario["routes"]
    cps = checkpoints(routes, names, params)
    by_id = {c["id"]: c for c in cps}
    watches = [watch_spec(n, routes["watches"][n]) for n in scenario.get("watches", [])]
    breaks = []
    for n in scenario.get("breaks", []):
        b = routes["breaks"][n]
        breaks.append({"name": n, "addr": addr.resolve(b["addr"]), "regs": b.get("regs", []),
                       "limit": b.get("limit", 1)})
    captures = []
    for cap in scenario.get("captures", []):
        c = {"id": cap["id"], "frames": cap["frames"]}
        anchor = cap["anchor"]
        if "checkpoint" in anchor:
            cp = by_id[anchor["checkpoint"]]
            if "break" in cp:
                c["anchor"] = {"break": cp["break"]}
            else:
                c["anchor"] = {"all": cp["all"]}
                if cp.get("after"):
                    c["anchor"]["after"] = by_id[cp["after"]]["break"]
        else:
            c["anchor"] = anchor
        if "bones" in cap:
            c["bones"] = {"slot_ptr": addr.resolve("g_hugeAnimStruct") + addr.HUGE_SLOT_PTRS +
                          4 * cap["bones"]["slot"]}
        captures.append(c)
    total = sum(routes["routes"][n]["length"] for n in names)
    plan = {"end_retrace": end if end is not None else total + scenario.get("end_after", 0),
            "wall_timeout": scenario.get("wall_timeout", 1200),
            "watch": watches, "breaks": breaks,
            "crash": [{"name": n, "addr": addr.resolve(n)} for n in routes.get("crash", [])],
            "captures": captures}
    if any(c.get("frames", 0) and "bones" in c for c in captures):
        last = max(cps, key=lambda c: c["window"][1])["window"][1] if cps else 0
        plan["end_retrace"] = max(plan["end_retrace"], last + max(c["frames"] for c in captures))
    plan.update(extra or {})
    steps = input_steps(routes, names, params)
    movie = dtm.build(steps, drop=drop_polls)
    return plan, movie, cps


def final_epoch(events):
    """Events after the game's VIInit (the retrace counter restarts there)."""
    top = max((e.get("epoch", 0) for e in events), default=0)
    return [e for e in events if e.get("epoch", 0) == top or e["kind"] != "watch"]


def arrivals(events, cps):
    """{checkpoint id: first retrace it held inside its window, or None}."""
    events = final_epoch(events)
    found = {}
    for c in cps:
        lo, hi = c["window"]
        if c.get("after") and found.get(c["after"]) is None:
            found[c["id"]] = None
            continue
        floor = max(lo, found.get(c.get("after"), lo) or lo)
        hit = None
        if "break" in c:
            for e in events:
                if e["kind"] == "break" and e["name"] == c["break"] and lo <= e["retrace"] <= hi \
                        and all(e.get("regs", {}).get(k) == v for k, v in c.get("regs", {}).items()):
                    hit = e["retrace"]
                    break
        else:
            state = {}
            for e in sorted((e for e in events if e["kind"] == "watch"),
                            key=lambda e: e["retrace"]):
                if e["retrace"] > hi:
                    break
                state[e["name"]] = e["value"]
                if e["retrace"] >= floor and all(state.get(k) == v for k, v in c["all"].items()):
                    hit = e["retrace"]
                    break
            if hit is None and all(state.get(k) == v for k, v in c["all"].items()):
                hit = floor  # already true when the window opened
        found[c["id"]] = hit
    return found
