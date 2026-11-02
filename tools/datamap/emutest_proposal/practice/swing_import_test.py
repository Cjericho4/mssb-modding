#!/usr/bin/env python3
"""Step 4 of the practice proposal: the importer on a batting animation, the user's path.

    python3 tools/datamap/emutest_proposal/practice/swing_import_test.py --disc <retail> --out <folder>

1. export_gltf: the character's practice batting bank (track 10, every sequence, with mesh)
2. edit, as a Blender user would: +30 degrees about bone 23's local X (upper arm) on every
   rotation key of the swing Action t10_s02_id77_BatterSwingBat
3. import_anim: <out>/g1_t10_arm30 (the edit), <out>/g0_t10_noedit (the export unchanged) and
   <out>/ctl_t02_arm30 (the same edited swing written to track 2 only, the match batting bank:
   practice must not show it), plus <out>/mssb_practice_<char>_swing_arm30.iso for Dolphin.

Then (README): emutest.py run --scenario practice_batting --disc <out>/g1_t10_arm30
--source-gltf <out>/<char>_t10_swing_arm30.gltf. Output discs hold game data: never commit them.
Stdlib only.
"""
import argparse
import base64
import json
from pathlib import Path
import shutil
import subprocess
import sys

DM = Path(__file__).resolve().parent.parent.parent  # tools/datamap
sys.path.insert(0, str(DM))
sys.path.insert(0, str(DM / "emutest_proposal"))
import fixtures_g as fg  # noqa: E402  (the G-fixture edits: rotate_bone, save)


def run(*args):
    print("$ " + " ".join(map(str, args)))
    subprocess.run([sys.executable, *map(str, args)], check=True)


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--disc", required=True, help="retail disc (folder or ISO)")
    p.add_argument("--out", required=True, type=Path)
    p.add_argument("--character", default="mario")
    p.add_argument("--bone", type=int, default=23)
    p.add_argument("--degrees", type=float, default=30.0)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    orig = a.out / ("%s_t10.gltf" % a.character)
    run(DM / "export_gltf.py", "--disc", a.disc, "--character", a.character, "--all-animations",
        "--banks", "10", "--out", orig)
    doc = json.loads(orig.read_text())
    blob = bytearray(base64.b64decode(doc["buffers"][0]["uri"].split(",", 1)[1]))
    swing = next(x["name"] for x in doc["animations"] if x["name"].startswith("t10_s02"))
    fg.rotate_bone(doc, blob, swing, a.bone, a.degrees)
    edited = a.out / ("%s_t10_swing_arm30.gltf" % a.character)
    fg.save(doc, blob, edited)
    for name, src in (("g0_t10_noedit", orig), ("g1_t10_arm30", edited)):
        shutil.rmtree(a.out / name, ignore_errors=True)
        run(DM / "import_anim.py", "--disc", a.disc, "--gltf", src, "--character", a.character,
            "--out", a.out / name)
    ctl = json.loads(edited.read_text())
    ctl["animations"] = [dict(x, name="t02" + x["name"][3:]) for x in ctl["animations"]
                         if x["name"] == swing]
    cpath = a.out / "control_t02_swing_arm30.gltf"
    cpath.write_text(json.dumps(ctl, separators=(",", ":")))
    shutil.rmtree(a.out / "ctl_t02_arm30", ignore_errors=True)
    run(DM / "import_anim.py", "--disc", a.disc, "--gltf", cpath, "--character", a.character,
        "--out", a.out / "ctl_t02_arm30")
    run(DM / "import_anim.py", "--disc", a.disc, "--gltf", edited, "--character", a.character,
        "--actions", swing, "--out", a.out / ("mssb_practice_%s_swing_arm30.iso" % a.character))


if __name__ == "__main__":
    main()
