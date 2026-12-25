#!/usr/bin/env python3
"""Answers of the Python wall tool, for comparing the Rust port with it. Holds settings, words and hashes, no game data.

  python3 geometry/wall_cases.py DISC NEW_FILE.json [RANDOM_WALLS_PER_PARK] [PROCESSES]
  WALL_CASES=NEW_FILE.json MSSB_DISC=DISC cargo test --release --test walls -- --ignored
"""
from concurrent.futures import ProcessPoolExecutor
from contextlib import closing
import json
import os
import random
import sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import geometry as g   # noqa: E402
import walls as w   # noqa: E402

STOCK = {}


def settings(park, count):
    """Every kind of request a person or a damaged file could make, in a fixed order."""
    out = [("stock", {}), *((name, w.example(park, name)) for name in park.examples)]
    for p in park.points:
        for top, inward in ((p.low, 0), (p.high, 0), (p.top, p.near), (p.top, p.out), (p.high, p.near), (p.low, p.out),
                            (p.high + 0.01, 0), (p.low - 0.01, 0), (p.top, p.near + 0.01), (p.top, p.out - 0.01),
                            (p.top + 0.004, 0), (p.top + 0.005, 0)):
            out.append(("limit", {p.number: (round(float(top), 3), round(float(inward), 3))}))
    out += [("all " + name, {p.number: value(p) for p in park.points}) for name, value in (
        ("high", lambda p: (p.high, 0.0)), ("near", lambda p: (p.top, p.near)), ("far", lambda p: (p.top, p.out)),
        ("high and near", lambda p: (p.high, p.near)), ("low", lambda p: (p.low, 0.0)))]
    r = random.Random("walls of " + park.slug)
    for n in range(count if park.points else 0):
        reach, rough = r.choice((0.3, 0.6, 1.0, 1.0)), r.choice((0.03, 0.15, 0.5, 1.0))
        sides = [(r.uniform(0, reach), r.uniform(0, reach)) for _ in range(3)]
        outward, tight, few = r.random() < 0.3, n % 10 != 9, r.random() < 0.3
        changes = {}
        for p in park.points:
            if few and r.random() < 0.6:
                continue
            up, by = sides[0 if p.angle < -15 else 2 if p.angle > 15 else 1]
            up, by = (min(1.0, max(0.0, v + r.uniform(-rough, rough) / 2)) for v in (up, by))
            top = p.top + (p.high - p.top) * up
            inward = p.out * by if outward else p.near * by
            if park.over and n % 3:     # most walls that rise here must also come closer
                inward = p.near * (0.5 + by / 2)
            if not tight:       # a tenth of the walls ignores the limits
                top, inward = top + r.uniform(-1, 1), inward + r.uniform(-1, 1)
            changes[p.number] = round(min(p.high, top) if tight else top, 2), round(inward, 2)
        out.append(("random", changes))
    return [(kind, {i: (float(top), float(inward)) for i, (top, inward) in changes.items()}) for kind, changes in out]


def answer(job):
    slug, disc, kind, changes = job
    park = w.parks()[slug]
    if slug not in STOCK:
        with closing(g.load(disc)) as read:
            STOCK[slug] = {p.slot: read(p.slot)[0] for p in (park, park.night) if p}
    row = {"park": slug, "kind": kind, "points": [[i, *v] for i, v in changes.items()],
           "design": w.design(park, kind, changes).decode(), "problems": w.problems(park, changes)}
    try:
        row["report"] = w.build_files(STOCK[slug].get, park, changes)[1]
    except w.WallError as e:
        row["error"] = str(e)
    return row


def files():
    """Design files, good and damaged, with what the reader makes of them."""
    good = {"format": w.FORMAT, "version": 1, "game": "GYQE01-r0", "park": "yoshi-park", "name": "Test",
            "points": [{"point": 1, "top": 7, "in": 1.5}]}
    p = good["points"][0]
    values = [good, [], {}, {**good, "extra": 1}, {**good, "format": 1}, {**good, "version": True}, {**good, "version": 1.0},
              {**good, "game": "GYQP01"}, {**good, "park": "moon"}, {**good, "park": None}, {**good, "name": " \t"},
              {**good, "name": "x" * 60}, {**good, "name": "x" * 61}, {**good, "name": "é" * 60}, {**good, "name": "a\nb"},
              {**good, "name": " Flèche \U0001f3df "}, {**good, "name": 5}, {**good, "points": {}},
              {**good, "points": []}, {**good, "points": [p, p]}, {**good, "points": [{**p, "point": 10}]},
              {**good, "points": [{**p, "point": -1}]}, {**good, "points": [{**p, "point": 1.0}]},
              {**good, "points": [{**p, "point": 10 ** 30}]}, {**good, "points": [{**p, "point": True}]},
              {**good, "points": [{**p, "top": "7"}]}, {**good, "points": [{**p, "top": None, "in": "x"}]},
              {**good, "points": [{**p, "in": None}]}, {**good, "points": [{"point": 1, "top": 7}]}, {**good, "points": [1]},
              {**good, "points": [{**p, "top": 6.125, "in": 2.675}]}, {**good, "points": [{**p, "top": -0.001}]}]
    raws = [json.dumps(v) for v in values]
    text = raws[0]
    raws += [text.replace("1.5", v) for v in ("NaN", "-Infinity", "1e999", "1.", "01", "+1", "1e-3", "-0", "-0.0", "1.5,")]
    raws += [text.replace('"in": 1.5', '"in": 1.5, "in": 2'), text[:-1], text + " x", "﻿" + text, "", "nul", " " + text + "\n",
             text.replace("Test", "\\u00e9\\ud83d\\ude00"), text.replace("Test", "\\x"), text.replace("Test", "a\tb"),
             '{"a": 1, "a": 2} oops', '[{"a": 1, "a": 2}, oops', " " * (w.MAX_BYTES + 1)]
    out = []
    for raw in raws:
        row = {"raw": raw if len(raw) < 5000 else len(raw)}
        try:
            park, name, changes = w.parse(raw.encode())
            row.update(park=park.slug, name=name, points=[[i, *v] for i, v in changes.items()],
                       design=w.design(park, name, changes).decode())
        except w.WallError as e:
            row["error"] = str(e)
        out.append(row)
    return out


def words():
    """Command line words."""
    out = []
    for slug, line in (("yoshi-park", "4:top=8 4:in=2.5 0:top=5"), ("yoshi-park", "Taller fence"), ("yoshi-park", "Moon wall"),
                       ("yoshi-park", "99:top=5"), ("yoshi-park", "1:up=5"), ("yoshi-park", "1:top=high"), ("yoshi-park", "1:in=-2"),
                       ("yoshi-park", "1:in=2. 2:in=1"), ("yoshi-park", ""), ("toy-field", "0:top=5"), ("yoshi-park", "x 1:in=2")):
        row = {"park": slug, "words": line.split()}
        try:
            row["points"] = [[i, *v] for i, v in w.asked(w.parks()[slug], line.split()).items()]
        except w.WallError as e:
            row["error"] = str(e)
        out.append(row)
    return out


def main(args):
    if len(args) not in (2, 3, 4) or os.path.exists(args[1]):
        raise SystemExit(__doc__)
    disc, count = args[0], int(args[2]) if len(args) > 2 else 200
    jobs = [(slug, disc, kind, changes) for slug, park in w.parks().items() for kind, changes in settings(park, count)]
    with ProcessPoolExecutor(int(args[3]) if len(args) > 3 else 4) as pool:
        walls = list(pool.map(answer, jobs, chunksize=8))
    known = w.parks()
    result = {"walls": walls, "files": files(), "words": words(),
              "shown": {slug: w.describe(p) for slug, p in known.items()},
              "parks": "\n".join("%-15s %-14s %s" % (p.slug, "can be edited" if p.editable else "cannot", p.why) for p in known.values())}
    with open(args[1], "x", encoding="utf-8") as f:
        json.dump(result, f)
    refused = sum("error" in row for row in walls)
    print("%d walls, %d refused, %d files, %d lines of words" % (len(walls), refused, len(result["files"]), len(result["words"])))


if __name__ == "__main__":
    main(sys.argv[1:])
