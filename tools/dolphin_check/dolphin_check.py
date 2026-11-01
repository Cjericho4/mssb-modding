#!/usr/bin/env python3
"""Boot the original and a rebuilt disc in headless Dolphin (Docker) and compare what they draw.

    py dolphin_check.py --disc <extracted disc or ISO> --out <new folder>
    py dolphin_check.py --disc <disc> --rebuilt <other disc or ISO> --out <new folder>

Without --rebuilt it first writes <out>/rebuilt (gpc.py rebuild-disc: every character model
and animation bank decoded, re-encoded and put back). Each disc then runs in the
mssb-dolphin-check image (Dolphin 2503 from Debian trixie, OpenGL on Mesa's llvmpipe inside
Xvfb, built from the Dockerfile here) with the key script (default to_match.keys: through the
menus into an exhibition match, about 4 minutes per disc) while every frame is dumped. compare.py then
matches the two frame sequences and writes <out>/compare/report.json and pairs.png
(--baseline: also <out>/baseline/, the original against a second run of itself).
Needs Docker; stdlib Python 3.8+. Frame dumps (about 1 GB per run) are deleted unless
--keep-frames. Everything written is game footage of your own disc: don't share it.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
IMAGE = "mssb-dolphin-check"


def docker(*args):
    print("+ docker " + " ".join(str(a) for a in args), flush=True)
    subprocess.run(["docker"] + [str(a) for a in args], check=True)


def user_args():
    if hasattr(os, "getuid"):  # keep the output owned by you on Linux/macOS
        return ["--user", "%d:%d" % (os.getuid(), os.getgid()), "-e", "HOME=/tmp"]
    return ["-e", "HOME=/tmp"]


def run_disc(disc, out, keys):
    disc = disc.resolve()
    out.mkdir(parents=True)
    if disc.is_file():
        mount, boot = disc.parent, "/disc/" + disc.name
    else:
        mount, boot = disc, "/disc/sys/main.dol"
    docker("run", "--rm", "--shm-size=2g", *user_args(), "-v", "%s:/disc:ro" % mount,
           "-v", "%s:/out" % out.resolve(), "-v", "%s:/s:ro" % HERE, IMAGE,
           "/s/run.sh", boot, "/s/" + keys.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--disc", type=Path, required=True, help="original disc (folder or ISO)")
    parser.add_argument("--rebuilt", type=Path, help="disc to compare (default: rebuild one)")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--keys", type=Path, default=HERE / "to_match.keys",
                        help="key script in this folder (default to_match.keys)")
    parser.add_argument("--baseline", action="store_true",
                        help="run the original a second time and compare the two (the noise level)")
    parser.add_argument("--keep-frames", action="store_true")
    args = parser.parse_args()
    if args.out.exists():
        parser.error("%s already exists" % args.out)
    if args.keys.resolve().parent != HERE:
        parser.error("--keys must be a file in %s" % HERE)
    args.out.mkdir(parents=True)
    rebuilt = args.rebuilt
    if rebuilt is None:
        sys.path.insert(0, str(HERE.parent / "datamap"))
        import gpc
        rebuilt = args.out / "rebuilt"
        gpc.rebuild_disc(args.disc, rebuilt)
    docker("build", "-t", IMAGE, HERE)
    run_disc(args.disc, args.out / "original", args.keys)
    run_disc(rebuilt, args.out / "rebuilt_run", args.keys)
    runs = ["original", "rebuilt_run"]
    compares = [("rebuilt_run", "compare")]
    if args.baseline:
        run_disc(args.disc, args.out / "original_again", args.keys)
        runs.append("original_again")
        compares.append(("original_again", "baseline"))
    for run, name in compares:
        docker("run", "--rm", *user_args(), "-v", "%s:/out" % args.out.resolve(), "-v",
               "%s:/s:ro" % HERE, IMAGE, "python3", "/s/compare.py", "/out/original/frames",
               "/out/%s/frames" % run, "/out/" + name)
    if not args.keep_frames:
        for run in runs:
            for frame in (args.out / run / "frames").glob("*.png"):
                frame.unlink()
    print("report: %s" % (args.out / "compare" / "report.json"))


if __name__ == "__main__":
    main()
