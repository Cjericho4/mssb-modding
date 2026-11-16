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


def load_grids():
    return json.loads((SCENARIOS / "grids.json").read_text())


def grid_moves(grid, target):
    """D-pad presses from a grid's start cell to the cell holding charID `target`. Every move
    goes through the row below the start row, which has no empty cells (the cursor stops on
    locked cells too, measured in the practice pilot), then up or down to the target row."""
    cells, cols = grid["cells"], grid["columns"]
    if target in grid.get("locked", []):
        raise ValueError("charID %d is locked on a fresh memory card (grid %s)" % (
            target, grid["id"]))
    if target not in cells:
        raise ValueError("charID %d has no cell in grid %s" % (target, grid["id"]))
    k = cells.index(target)
    row, col = divmod(k, cols)
    srow, scol = divmod(grid["start"], cols)
    if k == grid["start"]:
        return []
    via = grid["via_row"]
    moves = ["Down" if via > srow else "Up"] * abs(via - srow)
    moves += ["Right" if col > scol else "Left"] * abs(col - scol)
    moves += ["Down" if row > via else "Up"] * abs(row - via)
    return moves


def expand_step(s, params):
    """A route step, or the presses of a grid step {frame, grid, target, spacing}."""
    if "grid" not in s:
        return [s]
    grid = load_grids()[s["grid"]]
    moves = grid_moves(grid, subst(s["target"], params))
    if len(moves) > grid["max_moves"]:
        raise ValueError("grid %s: %d moves, the route allows %d" % (
            s["grid"], len(moves), grid["max_moves"]))
    return [{"frame": s["frame"] + i * s["spacing"], "hold": s.get("hold", 2), "buttons": [m]}
            for i, m in enumerate(moves)]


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
        rparams = dict(route.get("params", {}), **params)
        for s in [x for step in route["steps"] for x in expand_step(step, rparams)]:
            s = subst(dict(s), rparams)
            steps.append({"at": POLLS_PER_FRAME * (start + s["frame"] + POLL_OFFSET),
                          "hold": POLLS_PER_FRAME * s.get("hold", 1),
                          "buttons": s.get("buttons", []), **({"stick": s["stick"]}
                                                               if "stick" in s else {})})
    return steps


def watch_spec(name, w):
    shift, mask, signed = TYPE_BITS[w.get("type", "u32")]
    return {"name": name, "addr": addr.resolve(w["addr"]), "offsets": w.get("offsets", []),
            "shift": shift, "mask": mask, "signed": signed}


SLOT_FIELDS = {"anim": (addr.SLOT_ANIM, "s16"), "char": (addr.SLOT_CHAR_ID, "s8")}


def slot_ptr(slot):
    return addr.resolve("g_hugeAnimStruct") + addr.HUGE_SLOT_PTRS + 4 * slot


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
                       "limit": b.get("limit", 1),
                       **({"reads": [dict(r, addr=addr.resolve(r["addr"])) for r in b["reads"]]}
                          if b.get("reads") else {})})
        dis = scenario.get("disarm")  # {watch, eq, breaks}: frequent breaks needed only until then
        if dis and n in dis["breaks"]:
            breaks[-1]["disarm"] = {"watch": dis["watch"], "eq": dis["eq"]}
    captures = []
    for cap in scenario.get("captures", []):
        c = {"id": cap["id"], "frames": cap["frames"]}
        anchor = cap["anchor"]
        if "checkpoint" in anchor:
            cp = by_id[anchor["checkpoint"]]
            if "break" in cp:
                c["anchor"] = {"break": cp["break"]}
                if "until" in anchor:  # exact: polled at retrace callbacks from the hit on
                    c["anchor"]["regs"] = cp.get("regs", {})
            else:
                c["anchor"] = {"all": cp["all"]}
                if cp.get("after"):
                    c["anchor"]["after"] = by_id[cp["after"]]["break"]
        else:
            c["anchor"] = anchor
        if "follow" in anchor:  # exact: polled at retrace callbacks after another capture
            c["anchor"] = {"follow": anchor["follow"]}
        if "until" in anchor:
            u = subst(anchor["until"], params)
            c["anchor"].update(max_frames=anchor.get("max_frames", 600),
                               until={"slot_ptr": slot_ptr(u["slot"]),
                                      "offset": SLOT_FIELDS[u["field"]][0],
                                      "type": SLOT_FIELDS[u["field"]][1], "eq": u["eq"]})
        if "bones" in cap:
            c["bones"] = {"slot_ptr": slot_ptr(cap["bones"]["slot"])}
        captures.append(c)
    total = sum(routes["routes"][n]["length"] for n in names)
    plan = {"end_retrace": end if end is not None else total + scenario.get("end_after", 0),
            "wall_timeout": scenario.get("wall_timeout", 1200),
            "watch": watches, "breaks": breaks,
            "crash": [{"name": n, "addr": addr.resolve(n)} for n in routes.get("crash", [])],
            "captures": captures}
    if scenario.get("no_dump"):  # memory-only scenes: no PNG frame dumps (faster)
        plan["no_dump"] = True
    if any(c.get("frames", 0) and "bones" in c for c in captures):
        last = max(cps, key=lambda c: c["window"][1])["window"][1] if cps else 0
        plan["end_retrace"] = max(plan["end_retrace"], last + max(c["frames"] for c in captures))
    plan.update(extra or {})
    steps = input_steps(routes, names, params)
    tail = 60
    if scenario.get("movie_to_end"):
        # Dolphin applies the movie header's settings (fast disc speed among them) only while
        # the movie plays: a load after the last record runs at another disc speed (practice
        # pilot: the batter's load took 9 frames longer). Keep the movie going to the end.
        last = max((s["at"] + s["hold"] for s in steps), default=0)
        tail = max(tail, POLLS_PER_FRAME * (plan["end_retrace"] + POLL_OFFSET) + 120 - last)
    movie = dtm.build(steps, tail=tail, drop=drop_polls)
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
