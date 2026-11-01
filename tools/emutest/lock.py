"""Tamper evidence: LOCK.json pins every file that defines what the suite checks.

Locked: the harness (*.py here except tests), scenarios/*.json, oracles/*.py, thresholds.json,
expected.json, the Dockerfile (pinned base image digest and Dolphin version), and the datamap
modules the predictions are made with (animations.py, export_gltf.py, mssb_files.py, catalog.py,
disc.py). On a mismatch the suite still runs, but every verdict is marked UNLOCKED and the
overall result can never be PASS. `emutest.py lock` rewrites LOCK.json; commit that change on
its own with a message that says "relock" and why.
"""
import hashlib
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
DATAMAP = HERE.parent / "datamap"
LOCK = HERE / "LOCK.json"
DATAMAP_FILES = ("animations.py", "export_gltf.py", "mssb_files.py", "catalog.py", "disc.py")


def locked_files(root=HERE):
    files = [p for p in sorted(root.glob("*.py")) if not p.name.startswith("test_")]
    files += sorted((root / "oracles").glob("*.py")) + sorted((root / "scenarios").glob("*.json"))
    files += [root / "thresholds.json", root / "expected.json", root / "Dockerfile"]
    files += [root.parent / "datamap" / n for n in DATAMAP_FILES]
    return files


def file_hash(path):
    # line endings normalised so a Windows checkout (CRLF) hashes the same
    return hashlib.sha256(path.read_bytes().replace(b"\r\n", b"\n")).hexdigest()


def dockerfile_pins(root=HERE):
    text = (root / "Dockerfile").read_text()
    base = re.search(r"^FROM (\S+)", text, re.M).group(1)
    version = re.search(r"DOLPHIN_VERSION=(\S+)", text).group(1)
    return base, version


def compute(root=HERE):
    files = {}
    for p in locked_files(root):
        files[p.relative_to(root.parent).as_posix()] = file_hash(p)
    base, version = dockerfile_pins(root)
    return {"files": files, "base_image": base, "dolphin_version": version}


def write(root=HERE):
    data = compute(root)
    (root / "LOCK.json").write_text(json.dumps(data, indent=1, sort_keys=True) + "\n")
    return data


def verify(root=HERE):
    """[] when every locked file matches LOCK.json, else the list of differences."""
    path = root / "LOCK.json"
    if not path.exists():
        return ["LOCK.json missing"]
    want = json.loads(path.read_text())
    have = compute(root)
    bad = []
    for name in sorted(set(want["files"]) | set(have["files"])):
        if want["files"].get(name) != have["files"].get(name):
            bad.append("%s %s" % (name, "added" if name not in want["files"] else
                                  "missing" if name not in have["files"] else "changed"))
    for key in ("base_image", "dolphin_version"):
        if want.get(key) != have[key]:
            bad.append("%s %s -> %s" % (key, want.get(key), have[key]))
    return bad
