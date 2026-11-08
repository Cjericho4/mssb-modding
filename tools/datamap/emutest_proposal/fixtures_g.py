"""Proposed G0-G3 fixtures (EMUTEST_DESIGN.md §4.2): the user's real path, scripted.

  export_gltf (the character's disc files)  ->  scripted edit of the glTF, the way a Blender
  user would  ->  import_anim  ->  a disc folder, plus the edited glTF as the source for
  bones.source.

  G0 gltf_noop        export, import unchanged: the bank must come back byte-identical
  G1 gltf_rotate_bone +30 degrees about the bone's local X on every key of one bone in one Action
  G2 gltf_retime      every key of one Action at 2x its time (CUBICSPLINE tangents halved,
                      extras raw_duration doubled): the game must play it at half speed
  G3 gltf_resample    G1's edit, then every channel of the Action resampled LINEAR at every
                      Blender frame at 30 fps (1 raw unit; spec "step"): a different key count

To install: merge build_g() into tools/emutest/fixtures.py's build_disc() as recipes "G0".."G3"
(the spec carries character, track, sequence, bone_id), add the expected.json entries from
expected_entries.json, apply emutest_fixture.patch, add scenarios/tier1_preview_long.json, relock.
Stdlib only.
"""
import base64
import json
import math
from pathlib import Path
import shutil
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))  # tools/datamap (from tools/datamap/emutest_proposal)
sys.path.insert(0, str(HERE.parent / "datamap"))  # (installed as tools/emutest/fixtures_g.py)
import animations  # noqa: E402
import export_gltf as eg  # noqa: E402
import mssb_files  # noqa: E402

STEP = 0.5  # raw ANIM units per game update at the default speed


# --- glTF in memory: doc + one bytearray buffer -------------------------------------------------
def export_source(disc, character, track, sequences):
    """export_gltf's skeleton-only glTF of the character's hi body subfile and bank subfile
    (what a user exports), one Action per sequence. Returns (doc, blob)."""
    _, cat = mssb_files.open_catalog(str(disc))
    body = cat.data(cat.find("subfile.%d" % (character * 19)))
    bank = animations.parse_bank(cat.data(cat.find("subfile.%d" % (character * 19 + track))),
                                 keyframes=True)
    layout = animations.parse_layout(body)
    axes = eg.scale_axis_bones(layout, [bank["sequences"][s]["tracks"] for s in sequences])
    doc, buf, layout, handles, poses = eg.skeleton(body, character, axes, markers=False)
    for s in sequences:
        eg.add_animation(doc, buf, bank, s, layout, handles, poses, eg.animation_name(track, s))
    buf.finish(doc)
    blob = bytearray(base64.b64decode(doc["buffers"][0]["uri"].split(",", 1)[1]))
    return doc, blob


def save(doc, blob, path):
    doc = dict(doc)
    doc["buffers"] = [{"byteLength": len(blob), "uri": "data:application/octet-stream;base64," +
                       base64.b64encode(bytes(blob)).decode("ascii")}]
    Path(path).write_text(json.dumps(doc, separators=(",", ":")) + "\n", encoding="utf-8")


WIDTH = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}


def read(doc, blob, index):
    acc = doc["accessors"][index]
    view = doc["bufferViews"][acc["bufferView"]]
    w = WIDTH[acc["type"]]
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    flat = struct.unpack_from("<%df" % (w * acc["count"]), blob, start)
    return [list(flat[i:i + w]) for i in range(0, len(flat), w)]


def write(doc, blob, index, rows):
    """Overwrite an accessor in place (same count)."""
    acc = doc["accessors"][index]
    if len(rows) != acc["count"]:
        raise ValueError("accessor %d holds %d rows, not %d" % (index, acc["count"], len(rows)))
    view = doc["bufferViews"][acc["bufferView"]]
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    flat = [x for r in rows for x in r]
    struct.pack_into("<%df" % len(flat), blob, start, *flat)
    w = WIDTH[acc["type"]]
    acc["min"] = [min(r[i] for r in rows) for i in range(w)]
    acc["max"] = [max(r[i] for r in rows) for i in range(w)]


def append(doc, blob, rows, kind):
    while len(blob) % 4:
        blob.append(0)
    start = len(blob)
    flat = [x for r in rows for x in r]
    blob += struct.pack("<%df" % len(flat), *flat)
    doc["bufferViews"].append({"buffer": 0, "byteOffset": start, "byteLength": 4 * len(flat)})
    w = WIDTH[kind]
    doc["accessors"].append({"bufferView": len(doc["bufferViews"]) - 1, "componentType": 5126,
                             "count": len(rows), "type": kind,
                             "min": [min(r[i] for r in rows) for i in range(w)],
                             "max": [max(r[i] for r in rows) for i in range(w)]})
    return len(doc["accessors"]) - 1


def action(doc, name):
    found = [a for a in doc.get("animations", []) if a.get("name") == name]
    if not found:
        raise ValueError("no Action %s" % name)
    return found[0]


def node_index(doc, name):
    return next(i for i, n in enumerate(doc["nodes"]) if n.get("name") == name)


# --- the edits ----------------------------------------------------------------------------------
def rotate_bone(doc, blob, name, bone_id, degrees=30.0):
    """+degrees about the bone's local X on every rotation key of one bone in one Action:
    q' = q * rx (node-local, so it is the bone's own X whatever its parent does)."""
    anim = action(doc, name)
    node = node_index(doc, "bone_%d" % bone_id)
    half = math.radians(degrees) / 2
    rx = [math.sin(half), 0.0, 0.0, math.cos(half)]
    for ch in anim["channels"]:
        if ch["target"]["node"] == node and ch["target"]["path"] == "rotation":
            s = anim["samplers"][ch["sampler"]]
            if s.get("interpolation", "LINEAR") == "CUBICSPLINE":
                raise ValueError("rotate_bone: CUBICSPLINE rotation not handled")
            write(doc, blob, s["output"], [eg.multiply(q, rx) for q in read(doc, blob, s["output"])])
            return
    raise ValueError("Action %s does not key bone_%d's rotation" % (name, bone_id))


def retime(doc, blob, name, factor=2.0):
    """Every key of one Action at factor x its time; CUBICSPLINE tangents (per second) / factor;
    extras raw_duration x factor."""
    anim = action(doc, name)
    inputs = sorted({s["input"] for s in anim["samplers"]})
    for index in inputs:
        write(doc, blob, index, [[t[0] * factor] for t in read(doc, blob, index)])
    for s in anim["samplers"]:
        if s.get("interpolation") == "CUBICSPLINE":
            rows = read(doc, blob, s["output"])
            write(doc, blob, s["output"], [[x / factor for x in r] if k % 3 != 1 else r
                                           for k, r in enumerate(rows)])
    extras = anim.setdefault("extras", {})
    if "raw_duration" in extras:
        extras["raw_duration"] *= factor


def sample(times, values, t, path, kind):
    """A glTF sampler at t seconds, the way bones.source reads it (no shortest-path flip)."""
    keys = [x[0] for x in times]
    vals = values[1::3] if kind == "CUBICSPLINE" else values
    if t <= keys[0] or len(keys) == 1:
        return vals[0]
    if t >= keys[-1]:
        return vals[-1]
    i = max(k for k in range(len(keys) - 1) if keys[k] <= t)
    a, b = keys[i], keys[i + 1]
    u = (t - a) / (b - a)
    if kind == "STEP":
        return vals[i]
    if kind == "LINEAR":
        return eg.slerp(vals[i], vals[i + 1], u) if path == "rotation" else \
            eg.lerp(vals[i], vals[i + 1], u)
    tin, tout, td = values[0::3], values[2::3], b - a
    return [(2*u**3 - 3*u*u + 1)*p0 + td*(u**3 - 2*u*u + u)*m0 + (3*u*u - 2*u**3)*p1 +
            td*(u**3 - u*u)*m1 for p0, m0, p1, m1 in zip(vals[i], tout[i], vals[i + 1], tin[i + 1])]


def resample(doc, blob, name, step=STEP):
    """Every sampler of one Action replaced by LINEAR keys at every `step` raw units (exact at
    the times the game samples; rotations stay on their slerp arcs)."""
    anim = action(doc, name)
    end = max(read(doc, blob, s["input"])[-1][0] for s in anim["samplers"]) * 30
    count = int(round(end / step))
    raw = [step * i for i in range(count + 1)]
    times = append(doc, blob, [[r / 30] for r in raw], "SCALAR")
    paths = {ch["sampler"]: ch["target"]["path"] for ch in anim["channels"]}
    for k, s in enumerate(anim["samplers"]):
        old_t, old_v = read(doc, blob, s["input"]), read(doc, blob, s["output"])
        kind = s.get("interpolation", "LINEAR")
        rows = [sample(old_t, old_v, r / 30, paths[k], kind) for r in raw]
        s["output"] = append(doc, blob, rows, "VEC4" if paths[k] == "rotation" else "VEC3")
        s["input"] = times
        s["interpolation"] = "LINEAR"
    anim.get("extras", {}).pop("dense_samplers", None)


# --- the fixture --------------------------------------------------------------------------------
def build_g(spec, reference, out):
    """Make fixture `spec` (recipe G0..G3, character, track, sequence, bone_id) from the
    reference disc into the folder `out`: out/disc (sys/ + files/) and out/source.gltf.
    Returns (disc folder, source glTF, importer summary text)."""
    out = Path(out)
    c, track, seq = spec["character"], spec["track"], spec["sequence"]
    doc, blob = export_source(reference, c, track, [seq])
    name = eg.animation_name(track, seq)
    recipe = spec["recipe"]
    if recipe in ("G1", "G3"):
        rotate_bone(doc, blob, name, spec["bone_id"], spec.get("degrees", 30.0))
    if recipe == "G2":
        retime(doc, blob, name, spec.get("factor", 2.0))
    if recipe == "G3":
        resample(doc, blob, name, spec.get("step", 1.0))
    if recipe not in ("G0", "G1", "G2", "G3"):
        raise ValueError("unknown fixture recipe %s" % recipe)
    out.mkdir(parents=True, exist_ok=True)
    source = out / "source.gltf"
    save(doc, blob, source)
    disc = out / "disc"
    if disc.exists():
        shutil.rmtree(disc)
    # The importer runs as its own process so it is not part of the harness lock: an importer
    # change is the code under test, not a change to the harness.
    importer = next(d / "import_anim.py" for d in (HERE.parent, HERE.parent / "datamap")
                    if (d / "import_anim.py").exists())
    run = subprocess.run([sys.executable, str(importer), "--disc", str(reference), "--gltf",
                          str(source), "--character", str(c), "--out", str(disc)],
                         capture_output=True, text=True)
    if run.returncode:
        raise RuntimeError("import_anim failed: %s" % (run.stderr or run.stdout).strip())
    report = run.stdout
    (out / "import_report.txt").write_text(report)
    return disc, source, report


def main():
    import argparse
    p = argparse.ArgumentParser(description="build one G fixture (disc folder + source glTF)")
    p.add_argument("recipe", choices=["G0", "G1", "G2", "G3"])
    p.add_argument("--reference", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--character", type=int, default=19)
    p.add_argument("--track", type=int, default=15)
    p.add_argument("--sequence", type=int, default=0)
    p.add_argument("--bone", type=int, default=23)
    a = p.parse_args()
    disc, source, report = build_g({"recipe": a.recipe, "character": a.character,
                                    "track": a.track, "sequence": a.sequence,
                                    "bone_id": a.bone}, a.reference, a.out)
    print("disc %s\nsource %s\n%s" % (disc, source, report))


if __name__ == "__main__":
    main()
