#!/usr/bin/env python3
"""Compare two Dolphin frame dumps (runs inside the mssb-dolphin-check image: numpy, Pillow).

    compare.py <frames A> <frames B> <out dir> [--window N] [--step N]

The runs are driven by wall-clock key presses and the discs load at different speeds, so frame
numbers drift. Every `step`-th frame of A is matched to the most similar frame of B within
`window` frames (searched on 160x120 greyscale), then compared at full size: mean absolute
difference per channel (0..255) and the share of differing pixels. Writes report.json and
pairs.png (A left, best B right) for the sampled frames that differ most and a spread of others.
Exits 1 (FAIL) when a run is short, the original's last quarter is not a lit match scene, or
fewer than --min-identical of the in-match samples are identical.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


def frames(folder):
    paths = sorted(Path(folder).glob("framedump_*.png"), key=lambda p: int(p.stem.split("_")[1]))
    return paths


def small(path):
    image = Image.open(path).convert("L")  # frame sizes change between screens
    return np.asarray(image.resize((160, 120), Image.BILINEAR), dtype=np.int16)


def full(path):
    return np.asarray(Image.open(path).convert("RGB"), dtype=np.int16)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("a")
    parser.add_argument("b")
    parser.add_argument("out")
    parser.add_argument("--window", type=int, default=300)
    parser.add_argument("--step", type=int, default=10)
    parser.add_argument("--min-frames", type=int, default=4500,
                        help="fewer frames in either run fails (to_match.keys gives ~5700)")
    parser.add_argument("--min-identical", type=float, default=0.9,
                        help="share of last-quarter (in-match) samples that must be identical")
    args = parser.parse_args()
    a, b = frames(args.a), frames(args.b)
    if not a or not b:
        raise SystemExit("no frames to compare (see dolphin.log next to the frames folder)")
    sb = np.stack([small(p) for p in b])
    rows = []
    for i in range(0, len(a), args.step):
        sa = small(a[i])
        lo, hi = max(0, i - args.window), min(len(b), i + args.window + 1)
        if lo >= hi:
            continue
        scores = np.abs(sb[lo:hi] - sa).mean(axis=(1, 2))
        j = lo + int(scores.argmin())
        fa, fb = full(a[i]), full(b[j])
        if fa.shape != fb.shape:
            rows.append({"a": a[i].name, "b": b[j].name, "offset": j - i, "mean_abs": None,
                         "changed": None, "note": "frame sizes differ"})
            continue
        diff = np.abs(fa - fb)
        rows.append({"a": a[i].name, "b": b[j].name, "offset": j - i,
                     "mean_abs": round(float(diff.mean()), 4),
                     "changed": round(float((diff.max(axis=2) > 0).mean()), 6),
                     "brightness": round(float(fa.mean()), 1),
                     "contrast": round(float(fa.std()), 1)})
    valid = [r for r in rows if r["mean_abs"] is not None]
    summary = {"frames_a": len(a), "frames_b": len(b), "sampled": len(rows),
               "size_mismatch": len(rows) - len(valid),
               "identical": sum(r["mean_abs"] == 0 for r in valid),
               "under_0.5": sum(r["mean_abs"] < 0.5 for r in valid),
               "under_2": sum(r["mean_abs"] < 2 for r in valid),
               # the last quarter is the match: identical frames there mean the same models
               # and animations were drawn
               "identical_last_quarter": sum(r["mean_abs"] == 0
                                             for r in valid[len(valid) * 3 // 4:]),
               "last_quarter": len(valid) - len(valid) * 3 // 4,
               "worst": sorted(valid, key=lambda r: -r["mean_abs"])[:10]}
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "report.json").write_text(json.dumps({"summary": summary, "frames": rows}, indent=1))
    # side by side: the 8 worst and 16 spread over the run
    picks = [r["a"] for r in summary["worst"][:8]]
    spread = valid[::max(1, len(valid) // 16)]
    picks += [r["a"] for r in spread if r["a"] not in picks][:16]
    chosen = [r for r in valid if r["a"] in picks]
    if chosen:
        first = Image.open(Path(args.a) / chosen[0]["a"])
        w, h = first.width // 2, first.height // 2
        sheet = Image.new("RGB", (4 * (2 * w + 8), ((len(chosen) + 3) // 4) * (h + 8)), "white")
        for n, r in enumerate(chosen):
            x, y = (n % 4) * (2 * w + 8), (n // 4) * (h + 8)
            sheet.paste(Image.open(Path(args.a) / r["a"]).resize((w, h)), (x, y))
            sheet.paste(Image.open(Path(args.b) / r["b"]).resize((w, h)), (x + w, y))
        sheet.save(out / "pairs.png")
    # Pass: both runs long enough, the original's last quarter shows a lit, detailed scene
    # (the match was reached, not a black or frozen screen), and nearly all of it is drawn
    # identically by the other disc.
    tail = valid[len(valid) * 3 // 4:]
    failures = []
    if min(len(a), len(b)) < args.min_frames:
        failures.append("only %d/%d frames (want %d): the run stopped early" %
                        (len(a), len(b), args.min_frames))
    if not tail or sum(r["brightness"] > 40 and r["contrast"] > 20 for r in tail) < 0.9 * len(tail):
        failures.append("the last quarter of the original run is not a lit match scene "
                        "(adjust to_match.keys)")
    elif summary["identical_last_quarter"] < args.min_identical * len(tail):
        failures.append("only %d of %d in-match samples are identical" %
                        (summary["identical_last_quarter"], len(tail)))
    summary["failures"] = failures
    (out / "report.json").write_text(json.dumps({"summary": summary, "frames": rows}, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "worst"}))
    for r in summary["worst"][:5]:
        print("  %(a)s ~ %(b)s: mean abs %(mean_abs)s, %(changed)s of pixels differ" % r)
    print("FAIL: " + "; ".join(failures) if failures else "PASS")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
