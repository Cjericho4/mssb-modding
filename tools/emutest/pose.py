"""Predict a character actor's bone forward matrices, the way the game builds them.

Two independent links (EMUTEST_DESIGN.md §3.4), both composed by `local_matrices` and
`forward_matrices`:
  bank_controls(body, bank, seq, times)       animation controls sampled from an ANIM bank (bones.bank)
  gltf_controls(gltf, action, layout, times)  animation controls read back from an exported/edited
                                              glTF with the exporter's conventions undone (bones.source)
Matrices are 4x4 nested lists (row major, column vectors); the game stores the top 3 rows.
Composition (animations.md §5.1, matched C): control matrix M = T·R·Qs·S·Qs⁻¹; an animated bone
has local = Anim (or Rest·Anim when the track's replaceHierarchyCtrl is 0), with the channels the
track does not animate copied from the rest control; a bone without a track uses its rest
control; forward = parent.forward·local when inheritanceFlag is 1 and the bone has a parent,
otherwise actorWorld·local. Stdlib only.
"""
import base64
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "datamap"))
import animations  # noqa: E402
import export_gltf as eg  # noqa: E402

IDENTITY_Q = [0.0, 0.0, 0.0, 1.0]


def unit(q):
    n = math.sqrt(sum(x * x for x in q))
    return [x / n for x in q] if n else list(IDENTITY_Q)


def control_matrix(c):
    """CTRLBuildMatrix: {translation, rotation (xyzw), scale, scale_quaternion}."""
    m = eg.translation_matrix(c["translation"])
    for part in (eg.rotation_matrix(unit(c["rotation"])),
                 eg.rotation_matrix(unit(c["scale_quaternion"])),
                 eg.scale_matrix(c["scale"]),
                 eg.rotation_matrix(eg.inverse(unit(c["scale_quaternion"])))):
        m = eg.matmul(m, part)
    return m


def world_control(raw):
    """actorWorld from the 0x44-byte worldControl bytes read from the actor (+0x1C)."""
    kind = raw[0]
    if kind & 0x10:
        rows = struct.unpack_from(">12f", raw, 4)
        return [list(rows[0:4]), list(rows[4:8]), list(rows[8:12]), [0.0, 0.0, 0.0, 1.0]]
    c = {"translation": [0.0] * 3, "rotation": list(IDENTITY_Q), "scale": [1.0] * 3,
         "scale_quaternion": list(IDENTITY_Q)}
    if kind & 1:
        c["scale"] = list(struct.unpack_from(">3f", raw, 4))
    if kind & 4:
        c["rotation"] = list(struct.unpack_from(">4f", raw, 16))
    elif kind & 2:
        c["rotation"] = eg.euler_xyz(struct.unpack_from(">3f", raw, 16))
    if kind & 8:
        c["translation"] = list(struct.unpack_from(">3f", raw, 32))
    if kind & 0x20:
        c["scale_quaternion"] = list(struct.unpack_from(">4f", raw, 44))
    return control_matrix(c)


def rest_controls(body):
    layout = animations.parse_layout(body)
    rest = []
    for bone in layout["bones"]:
        p = eg.read_control(body, layout["layout_offset"], bone)
        rest.append({"translation": p["translation"], "rotation": p["rotation"],
                     "scale": p["scale"], "scale_quaternion": p["scale_quaternion"]})
    return layout, rest


def bank_controls(body, bank, sequence_id, times):
    """(layout, rest controls, {bone index: (animation control, replaceHierarchyCtrl)}) from the
    bank. `times`: {bone id: raw ANIM time the game sampled (pipe previousTime)}. Channels a
    track does not animate keep the rest control's values (ACTSetBoneTrack)."""
    layout, rest = rest_controls(body)
    tracks = {t["bone_id"]: t for t in bank["sequences"][sequence_id]["tracks"]}
    anim = {}
    for index, bone in enumerate(layout["bones"]):
        track = tracks.get(bone["bone_id"])
        if track is None or bone["bone_id"] not in times:
            continue
        s = eg.sample_track(track, times[bone["bone_id"]])
        c = dict(rest[index])
        if "translation" in s:
            c["translation"] = s["translation"]
        if "quaternion" in s:
            c["rotation"] = s["quaternion"]
        elif "euler" in s:
            c["rotation"] = eg.euler_xyz(s["euler"])
        if "scale" in s:
            c["scale"] = s["scale"]
            c["scale_quaternion"] = s.get("scale_quaternion", IDENTITY_Q)
        anim[index] = (c, track["replace_hierarchy_control"])
    return layout, rest, anim


FLIP_X = [[-1.0, 0, 0, 0], [0, 1.0, 0, 0], [0, 0, 1.0, 0], [0, 0, 0, 1.0]]
FLIP_Y = [[1.0, 0, 0, 0], [0, -1.0, 0, 0], [0, 0, 1.0, 0], [0, 0, 0, 1.0]]
TURN_Y = [[-1.0, 0, 0, 0], [0, 1.0, 0, 0], [0, 0, -1.0, 0], [0, 0, 0, 1.0]]  # lbl_80111640


def axis_pi(axis):
    m = [[1.0, 0, 0, 0], [0, 1.0, 0, 0], [0, 0, 1.0, 0], [0, 0, 0, 1.0]]
    for k in range(3):
        if k != axis:
            m[k][k] = -1.0
    return m


def local_matrices(layout, rest, anim, remap=None):
    """fn_800B313C's local matrices, {bone index: matrix}. `remap` (actor+0x88 not NULL):
    {"source": [array index per array index], "axis": [bone +0x137 per array index]}: an
    animated bone then plays its source bone's control, conjugated by FlipY (bone has a parent)
    or FlipX (root), then turned by π about +0x137's axis. Assumes blend weight 1 and no
    remap callback (the harness checks both)."""
    order = eg.runtime_bone_order(layout)
    out = {}
    for k, index in enumerate(order):
        if index not in anim:
            out[index] = control_matrix(rest[index])
            continue
        control, replace = anim[index]
        if remap is None:
            m = control_matrix(control)
        else:
            source = order[remap["source"][k]]
            m = control_matrix(anim[source][0] if source in anim else rest[source])
            f = FLIP_Y if layout["bones"][index]["parent_index"] is not None else FLIP_X
            m = eg.matmul(eg.matmul(f, m), f)
            if remap["axis"][k] in (1, 2, 3):
                m = eg.matmul(m, axis_pi(remap["axis"][k] - 1))
        if not replace:
            m = eg.matmul(control_matrix(rest[index]), m)
        out[index] = m
    return out


# --- glTF side ---------------------------------------------------------------------------
def load_gltf(path):
    """A .gltf with an embedded (data URI) or separate (.bin next to it) buffer, as written by
    export_gltf or Blender ("glTF Separate"). .glb is not read."""
    import json
    path = Path(path)
    doc = json.loads(path.read_text())
    doc["_base"] = str(path.parent)
    return doc


def gltf_blob(doc):
    buffers = doc.get("buffers") or []
    if len(buffers) != 1:
        raise ValueError("glTF must have exactly one buffer (got %d)" % len(buffers))
    uri = buffers[0].get("uri")
    if uri is None:
        raise ValueError("glTF buffer without a uri (.glb is not supported; export .gltf)")
    if uri.startswith("data:"):
        return base64.b64decode(uri.split(",", 1)[1])
    path = Path(doc.get("_base", ".")) / uri
    if not path.exists():
        raise ValueError("glTF buffer file %s not found next to the .gltf" % path)
    return path.read_bytes()


def _accessor(doc, blob, index):
    acc = doc["accessors"][index]
    view = doc["bufferViews"][acc["bufferView"]]
    width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[acc["type"]]
    if acc["componentType"] != 5126:
        raise ValueError("animation accessor %d is not float" % index)
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = view.get("byteStride", 4 * width)
    return [list(struct.unpack_from("<%df" % width, blob, start + i * stride))
            for i in range(acc["count"])]


def _sample(times, values, t, path, kind):
    """A glTF sampler at time t (seconds): STEP, LINEAR (rotation: the game's slerp) or
    CUBICSPLINE (values are [in tangent, value, out tangent] per key)."""
    keys = [x[0] for x in times]
    if kind == "CUBICSPLINE":
        tin, vals, tout = values[0::3], values[1::3], values[2::3]
    else:
        vals = values
    if t <= keys[0] or len(keys) == 1:
        return vals[0]
    if t >= keys[-1]:
        return vals[-1]
    i = max(k for k in range(len(keys) - 1) if keys[k] <= t)
    a, b = keys[i], keys[i + 1]
    u = (t - a) / (b - a) if b > a else 0.0
    if kind == "STEP":
        return vals[i]
    if kind == "LINEAR":
        return eg.slerp(vals[i], vals[i + 1], u) if path == "rotation" else \
            eg.lerp(vals[i], vals[i + 1], u)
    if kind == "CUBICSPLINE":
        td = b - a
        return [(2*u**3 - 3*u*u + 1)*p0 + td*(u**3 - 2*u*u + u)*m0 + (3*u*u - 2*u**3)*p1 +
                td*(u**3 - u*u)*m1
                for p0, m0, p1, m1 in zip(vals[i], tout[i], vals[i + 1], tin[i + 1])]
    raise ValueError("unsupported glTF interpolation %s" % kind)


def gltf_controls(doc, action, layout, seconds):
    """({bone index: (control, 1)} for the animated bones in game space, {bone indices whose
    value is not exact at their time}) from a glTF written by export_gltf (or edited from one):
    node TRS at `seconds` ({bone id: t} on the Action's own timeline), with the exporter's
    conventions undone: the 180° X turn of root bones, the four-node scale-axis chain
    (T·R, Qs, S, Qs⁻¹) and leaf rest scales folded into geometry (node extras `folded_scale`).
    A sampler the exporter resampled (extras dense_samplers) is exact only on its
    dense_step_raw grid; between grid points its bone is reported as not exact. Bones are
    matched by node extras `bone_id` and node name `bone_<id>`."""
    blob = gltf_blob(doc)
    anims = [a for a in doc.get("animations", []) if a.get("name") == action]
    if not anims:
        raise ValueError("the glTF has no animation named %s (has: %s)" % (
            action, ", ".join(a.get("name", "?") for a in doc.get("animations", []))))
    anim = anims[0]
    dense = set(anim.get("extras", {}).get("dense_samplers", []))
    step = anim.get("extras", {}).get("dense_step_raw", 0.5)
    channels = {}
    for ch in anim["channels"]:
        s = anim["samplers"][ch["sampler"]]
        channels[(ch["target"]["node"], ch["target"]["path"])] = (
            _accessor(doc, blob, s["input"]), _accessor(doc, blob, s["output"]),
            s.get("interpolation", "LINEAR"), ch["sampler"] in dense)
    nodes = doc["nodes"]
    by_name = {n.get("name"): i for i, n in enumerate(nodes)}
    inexact = set()

    def trs(node_index, path, default, t, index):
        key = (node_index, path)
        if key in channels:
            times, values, kind, is_dense = channels[key]
            raw = t * 30
            if is_dense and abs(raw / step - round(raw / step)) > 1e-4:
                inexact.add(index)
            return _sample(times, values, t, path, kind)
        return nodes[node_index].get(path, default)

    def holds_rest(node_index, path, values):
        # Blender's "Always Sample Animations" keys every bone, even ones the game leaves at
        # rest; a channel that only repeats the node's own value animates nothing
        rest = nodes[node_index].get(path, {"translation": [0.0, 0.0, 0.0], "rotation":
                                            IDENTITY_Q, "scale": [1.0, 1.0, 1.0]}[path])
        return all(min(max(abs(a - b) for a, b in zip(v, rest)),
                       max(abs(a + b) for a, b in zip(v, rest)) if path == "rotation" else 9.0)
                   < 1e-5 for v in values)

    out = {}
    animated = {node for (node, path), (_, values, kind, _) in channels.items()
                if kind == "CUBICSPLINE" or not holds_rest(node, path, values)}
    for index, bone in enumerate(layout["bones"]):
        bid = bone["bone_id"]
        main = by_name.get("bone_%d" % bid)
        if main is None or nodes[main].get("extras", {}).get("bone_id", bid) != bid:
            raise ValueError("the glTF has no node bone_%d for bone %d (renamed or removed "
                             "joint?)" % (bid, bid))
        t = seconds.get(bid, 0.0)
        translation = trs(main, "translation", [0.0, 0.0, 0.0], t, index)
        rotation = trs(main, "rotation", IDENTITY_Q, t, index)
        axis = by_name.get("bone_%d_scale_axis" % bid)
        if axis is not None:
            scaled = by_name["bone_%d_scale" % bid]
            scale = trs(scaled, "scale", [1.0, 1.0, 1.0], t, index)
            scale_q = trs(axis, "rotation", IDENTITY_Q, t, index)
        else:
            scale = trs(main, "scale", [1.0, 1.0, 1.0], t, index)
            scale_q = IDENTITY_Q
        fold = nodes[main].get("extras", {}).get("folded_scale")
        if fold:
            scale = [a * b for a, b in zip(scale, fold)]
        if bone["parent_index"] is None:  # undo the root turn (180° about X, self-inverse)
            translation = eg.turn_vector(translation)
            rotation = eg.multiply(eg.TURN, rotation)
        nodes_of_bone = {main, axis, by_name.get("bone_%d_scale" % bid)}
        if animated & nodes_of_bone:
            out[index] = ({"translation": translation, "rotation": rotation, "scale": scale,
                           "scale_quaternion": scale_q}, 1)
    return out, inexact


def action_duration(doc, action):
    """Raw ANIM duration of a glTF action: extras raw_duration, else the last key * 30."""
    anim = next(a for a in doc["animations"] if a.get("name") == action)
    if "raw_duration" in anim.get("extras", {}):
        return anim["extras"]["raw_duration"]
    blob = gltf_blob(doc)
    return max(_accessor(doc, blob, s["input"])[-1][0] for s in anim["samplers"]) * 30


def forward_matrices(layout, locals_, world, remapped=False):
    """{bone index: forward matrix}: parent.forward·local or actorWorld·local; a remapped actor's
    actorWorld is turned 180° about Y first."""
    if remapped:
        world = eg.matmul(world, TURN_Y)
    fwd = {}
    for index in eg.runtime_bone_order(layout):
        bone = layout["bones"][index]
        parent = bone["parent_index"]
        base = fwd[parent] if bone["inheritance"] == 1 and parent is not None else world
        fwd[index] = eg.matmul(base, locals_[index])
    return fwd


def residual(game_rows, predicted):
    """Largest |game - predicted| over the 12 stored elements, and the tolerance excess
    max(|d| - max(abs_tol, rel_tol·|value|))."""
    flat = [x for row in predicted[:3] for x in row]
    return max(abs(a - b) for a, b in zip(game_rows, flat)), flat
