#!/usr/bin/env python3
"""Import edited animations from a glTF back into a character's animation banks.

    py tools/datamap/import_anim.py --disc <game.iso | folder> --gltf <edited.gltf>
                                    --character <name|id> [--actions name,...] --out <new.iso | folder>

The glTF is one written by export_gltf.py (or that file after editing Actions in Blender and
exporting it again): same skeleton, same bone names (`bone_<id>`), mesh changes are ignored.
Each Action is matched to its bank sequence by its name prefix `t<track>_s<sequence>`
(`t15_s00_id105` = track 15, sequence 0; Blender suffixes such as `.001` are fine).

What is written:
  * Only bone tracks whose motion differs from the bank are re-encoded; every other track is
    kept as it is, so an unedited Action (and an unedited glTF) leaves the bank byte-identical.
  * A re-encoded track gets keys at the glTF's own key times (raw ANIM time = seconds x 30) when
    all of that bone's channels are STEP or LINEAR (or CUBICSPLINE translation/scale keyed at
    the same times as the rest), else keys every 0.5 raw units (one game update at the default
    speed: exact at every time the game samples). Translation and scale are written LINEAR,
    STEP or, for CUBICSPLINE, the game's Hermite without ease; rotations as slerp (mode 6) with
    consecutive keys made to share a hemisphere, since the game's slerp takes no shortest path
    by itself. Squad and eased Hermite are never written.
  * Values keep the track's quantization when they lie exactly on its grid; otherwise the finest
    s16 format that holds them (float if none does) is used, and the change is reported.
  * The sequence lasts until the Action's last key. If that differs from the bank, every track of
    the sequence is re-encoded to the new length.
  * Track 15 exists twice (disc subfile c*19+15 and the ARAM copy master 432+c); both are written.
  * The game keeps copies of the same animation in several tracks (practice batting plays
    track 10 where a match plays track 2; practice pitching track 18 for 5). An edited sequence
    is also written to every other track of the character whose input-disc data for that
    sequence is identical to the edited one's, and the report lists those copies (--no-mirror
    turns this off). Copies the glTF has Actions for are imported as given (a warning says when
    two edited copies disagree); a pose that fills several sequences of one bank is a
    placeholder and is not mirrored.

Stdlib only (Python 3.8+). The input disc is never written. Output discs hold your own game
data: don't share them.
"""
import argparse
import base64
import bisect
import copy
import json
import math
from pathlib import Path
import re
import shutil
import struct
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import animations  # noqa: E402
import export_gltf as eg  # noqa: E402
import mssb_files  # noqa: E402

STEP = 0.5            # raw ANIM units per game update at the default speed
SECONDS = 30.0        # raw ANIM units per glTF second
ACTION = re.compile(r"^t(\d+)_s(\d+)(?![0-9])")
IDENTITY = [0.0, 0.0, 0.0, 1.0]
REST_TOLERANCE = 1e-4


class ImportError_(ValueError):
    pass


# --- glTF reading ------------------------------------------------------------------------------
def load_gltf(path):
    """(doc, buffer bytes) of a .gltf with an embedded buffer or a separate .bin next to it."""
    path = Path(path)
    if path.suffix.lower() == ".glb":
        raise ImportError_("%s is a .glb: export from Blender as glTF Separate (.gltf + .bin) or "
                           "glTF Embedded (.gltf)" % path.name)
    try:
        doc = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeDecodeError, ValueError) as e:
        raise ImportError_("cannot read %s as a .gltf: %s" % (path, e))
    buffers = doc.get("buffers") or []
    if len(buffers) != 1:
        raise ImportError_("the glTF must have exactly one buffer (it has %d)" % len(buffers))
    uri = buffers[0].get("uri")
    if uri is None:
        raise ImportError_("the glTF buffer has no uri (a .glb chunk?): export as glTF Separate")
    if uri.startswith("data:"):
        blob = base64.b64decode(uri.split(",", 1)[1])
    else:
        from urllib.parse import unquote
        bin_path = path.parent / unquote(uri)
        if not bin_path.exists():
            raise ImportError_("the glTF's buffer %s is not next to it (glTF Separate writes a .bin "
                               "beside the .gltf: keep them together)" % bin_path.name)
        blob = bin_path.read_bytes()
    return doc, blob


def accessor(doc, blob, index):
    acc = doc["accessors"][index]
    width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    fmt, size, scale = {5126: ("f", 4, None), 5122: ("h", 2, 32767.0), 5123: ("H", 2, 65535.0),
                        5120: ("b", 1, 127.0), 5121: ("B", 1, 255.0)}[acc["componentType"]]
    view = doc["bufferViews"][acc["bufferView"]]
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = view.get("byteStride") or size * width
    rows = []
    for i in range(acc["count"]):
        row = list(struct.unpack_from("<%d%s" % (width, fmt), blob, start + i * stride))
        if scale and acc.get("normalized"):
            row = [max(x / scale, -1.0) for x in row]
        rows.append([float(x) for x in row])
    return rows


def snap(raw):
    """glTF stores seconds as f32: put raw times back on a 1/240 grid when they are that close."""
    grid = round(raw * 240) / 240
    return grid if abs(raw - grid) < 1e-4 else raw


class Curve:
    """One glTF sampler in raw ANIM time; values already converted to game space."""

    def __init__(self, times, values, kind, path):
        self.times, self.kind, self.path = times, kind, path
        if kind == "CUBICSPLINE":
            self.tin, self.values, self.tout = values[0::3], values[1::3], values[2::3]
        else:
            self.values = values
        if kind not in ("STEP", "LINEAR", "CUBICSPLINE"):
            raise ImportError_("unknown glTF interpolation %s" % kind)
        if len(self.values) != len(times) or not times:
            raise ImportError_("a glTF sampler has %d keys but %d values" % (
                len(times), len(self.values)))
        if any(b < a for a, b in zip(times, times[1:])):
            raise ImportError_("a glTF sampler's key times decrease")

    def at(self, t):
        """glTF semantics at raw time t: clamp outside the keys; LINEAR rotations slerp without
        a shortest-path flip (as export_gltf writes them); CUBICSPLINE tangents are per second."""
        times, vals = self.times, self.values
        if t <= times[0] or len(times) == 1:
            return list(vals[0])
        if t >= times[-1]:
            return list(vals[-1])
        i = bisect.bisect_right(times, t) - 1
        a, b = times[i], times[i + 1]
        u = (t - a) / (b - a)
        if self.kind == "STEP":
            return list(vals[i])
        if self.kind == "LINEAR":
            return eg.slerp(vals[i], vals[i + 1], u) if self.path == "rotation" else \
                eg.lerp(vals[i], vals[i + 1], u)
        td = (b - a) / SECONDS
        out = [(2*u**3 - 3*u*u + 1)*p0 + td*(u**3 - 2*u*u + u)*m0 + (3*u*u - 2*u**3)*p1 +
               td*(u**3 - u*u)*m1
               for p0, m0, p1, m1 in zip(vals[i], self.tout[i], vals[i + 1], self.tin[i + 1])]
        return eg.unit(out) if self.path == "rotation" else out


# --- quaternion and vector helpers --------------------------------------------------------------
def conj(q):
    return [-q[0], -q[1], -q[2], q[3]]


def rotate(q, v):
    x, y, z, _ = eg.multiply(eg.multiply(q, [v[0], v[1], v[2], 0.0]), conj(q))
    return [x, y, z]


def quat_close(a, b, tol):
    return min(max(abs(x - y) for x, y in zip(a, b)),
               max(abs(x + y) for x, y in zip(a, b))) <= tol


def vec_close(a, b, tol):
    return max(abs(x - y) for x, y in zip(a, b)) <= tol


# --- the skeleton as the exporter wrote it -----------------------------------------------------
class Skeleton:
    """The disc body's skeleton and the glTF's nodes for it, with the conversion from glTF node
    values to the game's animation channels (export_gltf's conventions run backwards):
    root bones (layout parent None) are turned 180 degrees about X, a leaf bone's rest scale is
    folded into its geometry, a bone with a scale-axis chain has four nodes. If the glTF's rest
    rotations differ from the exporter's (a tool that re-orients bones), each bone's constant
    frame change c is undone: game local = C_parent * glTF local * C_bone^-1."""

    def __init__(self, body, doc):
        self.layout = animations.parse_layout(body)
        nodes = doc.get("nodes", [])
        by_name = {}
        for i, n in enumerate(nodes):
            by_name.setdefault(n.get("name"), i)
        parent_of = {}
        for i, n in enumerate(nodes):
            for c in n.get("children", []):
                parent_of[c] = i
        self.bones = []          # per bone index: dict
        self.by_node = {}        # glTF node -> (bone index, role)
        missing = []
        for index, bone in enumerate(self.layout["bones"]):
            bid = bone["bone_id"]
            pose = eg.read_control(body, self.layout["layout_offset"], bone)
            main = by_name.get("bone_%d" % bid)
            axis = by_name.get("bone_%d_scale_axis" % bid)
            info = {"id": bid, "root": bone["parent_index"] is None, "pose": pose,
                    "main": main, "axis": axis, "scaled": by_name.get("bone_%d_scale" % bid),
                    "leaf": by_name.get("bone_%d_scale_axis_inverse" % bid),
                    "c": IDENTITY, "cp": IDENTITY}
            chained = axis is not None
            scale = pose["scale"]
            info["fold"] = (scale if bone["child_index"] is None and scale != [1.0, 1.0, 1.0] and
                            (not chained or scale[0] == scale[1] == scale[2]) else None)
            self.bones.append(info)
            if main is None:
                missing.append(bid)
                continue
            for role in ("main", "axis", "scaled", "leaf"):
                if info[role] is not None:
                    self.by_node[info[role]] = (index, role)
            if chained and (info["scaled"] is None or info["leaf"] is None):
                raise ImportError_("bone_%d has a scale_axis node but not the rest of its chain" % bid)
        if missing:
            raise ImportError_("the glTF has no node for bone(s) %s of this character (renamed or "
                               "deleted joints? names must stay bone_<id>; in Blender, untick "
                               "'Deformation Bones Only')" % ", ".join(map(str, missing)))
        self._frames(nodes, parent_of)

    def _frames(self, nodes, parent_of):
        """Check the glTF rest pose against the game's and find each bone's frame change."""
        layout = self.layout
        rest_world_rot = {}   # exporter rest world rotation per bone index
        file_world_rot = {}   # this glTF's
        for index in eg.runtime_bone_order(layout):
            info = self.bones[index]
            pose = info["pose"]
            r = eg.multiply(eg.TURN, pose["rotation"]) if info["root"] else pose["rotation"]
            parent = layout["bones"][index]["parent_index"]
            node = nodes[info["main"]]
            fr = node.get("rotation", IDENTITY)
            if parent is None:
                chain, up = IDENTITY, parent_of.get(info["main"])
                while up is not None:   # e.g. Blender's armature node
                    n = nodes[up]
                    if "matrix" in n or any(abs(x) > REST_TOLERANCE for x in n.get("translation", [0, 0, 0])) \
                            or any(abs(x - 1) > REST_TOLERANCE for x in n.get("scale", [1, 1, 1])):
                        raise ImportError_("node %s above bone_%d is moved or scaled: reset the "
                                           "armature object's transform (Object > Clear > "
                                           "Location/Scale) before exporting" % (
                                               n.get("name"), info["id"]))
                    chain = eg.multiply(n.get("rotation", IDENTITY), chain)
                    up = parent_of.get(up)
                info["cp"] = chain
                rest_world_rot[index] = eg.unit(r)
                file_world_rot[index] = eg.unit(eg.multiply(chain, fr))
            else:
                info["cp"] = self.bones[parent]["c"]
                rest_world_rot[index] = eg.unit(eg.multiply(rest_world_rot[parent], r))
                file_world_rot[index] = eg.unit(eg.multiply(file_world_rot[parent], fr))
            c = eg.unit(eg.multiply(conj(rest_world_rot[index]), file_world_rot[index]))
            if quat_close(c, IDENTITY, REST_TOLERANCE):
                c = IDENTITY
            info["c"] = c
            # translations must agree once the parent's frame change is undone
            t = eg.turn_vector(pose["translation"]) if info["root"] else pose["translation"]
            ft = rotate(info["cp"], node.get("translation", [0.0, 0.0, 0.0]))
            if not vec_close(t, ft, REST_TOLERANCE * max(1.0, max(abs(x) for x in t))):
                raise ImportError_("bone_%d's rest position in the glTF differs from the game's "
                                   "(%s vs %s): changing the skeleton (Edit Mode) is not supported"
                                   % (info["id"], fmt(ft), fmt(t)))
            if c != IDENTITY and info["axis"] is not None:
                raise ImportError_("bone_%d (a scale-axis chain) is re-oriented in the glTF: not "
                                   "supported" % info["id"])
        self.reoriented = [self.bones[i]["id"] for i in range(len(self.bones))
                           if self.bones[i]["c"] != IDENTITY or self.bones[i]["cp"] != IDENTITY]

    def rest(self, index):
        """The game-space rest channels of a bone (what an unanimated channel holds)."""
        p = self.bones[index]["pose"]
        return {"translation": list(p["translation"]), "quaternion": list(p["rotation"]),
                "scale": list(p["scale"]), "scale_quaternion": list(p["scale_quaternion"])}

    def converter(self, index, role, path):
        """(game channel, linear function node value -> game value) for one animated node path,
        or None for paths that carry no channel (the chain's inverse-axis node)."""
        info = self.bones[index]
        c, cp, root, fold = info["c"], info["cp"], info["root"], info["fold"]
        if role == "main" and path == "translation":
            def f(v):
                v = rotate(cp, v)
                return eg.turn_vector(v) if root else v
            return "translation", f
        if role == "main" and path == "rotation":
            def f(q):
                q = eg.multiply(eg.multiply(cp, q), conj(c))
                return eg.multiply(eg.TURN, q) if root else q
            return "quaternion", f
        if (role == "main" and info["axis"] is None or role == "scaled") and path == "scale":
            if c != cp:
                def f(v):
                    if not (abs(v[0] - v[1]) < 1e-6 and abs(v[1] - v[2]) < 1e-6):
                        raise ImportError_("bone_%d: non-uniform scale on a re-oriented bone is "
                                           "not supported" % info["id"])
                    return [x * k for x, k in zip(v, fold or [1, 1, 1])]
                return "scale", f
            return "scale", (lambda v: [x * k for x, k in zip(v, fold)]) if fold else list
        if role == "axis" and path == "rotation":
            return "scale_quaternion", list
        if role == "leaf" and path == "rotation":
            return None
        raise ImportError_("bone_%d: the glTF animates %s on node role %s, which has no game "
                           "channel" % (info["id"], path, role))


def fmt(v):
    return "(" + ", ".join("%.4g" % x for x in v) + ")"


# --- Actions -----------------------------------------------------------------------------------
def action_target(name):
    m = ACTION.match(name or "")
    return (int(m.group(1)), int(m.group(2))) if m else None


def read_action(doc, blob, anim, skel):
    """{bone index: {channel: Curve in raw time, game space}} and the Action's raw duration."""
    curves = {}
    end = 0.0
    for ch in anim.get("channels", []):
        target = ch.get("target", {})
        node, path = target.get("node"), target.get("path")
        if path == "weights" or node is None:
            continue
        if node not in skel.by_node:
            continue  # the mesh or armature object; only bones carry the game's channels
        index, role = skel.by_node[node]
        conv = skel.converter(index, role, path)
        if conv is None:
            continue
        channel, f = conv
        sampler = anim["samplers"][ch["sampler"]]
        times = [snap(t[0] * SECONDS) for t in accessor(doc, blob, sampler["input"])]
        if times and times[0] < 0:
            raise ImportError_("Action %s has keys before time 0" % anim.get("name"))
        values = [f(v) for v in accessor(doc, blob, sampler["output"])]
        kind = sampler.get("interpolation", "LINEAR")
        if channel in curves.get(index, {}):
            raise ImportError_("Action %s keys bone_%d's %s twice" % (
                anim.get("name"), skel.bones[index]["id"], channel))
        curves.setdefault(index, {})[channel] = Curve(
            times, values, kind, "rotation" if channel.endswith("quaternion") else path)
        end = max(end, times[-1])
    return curves, end


def evaluate(skel, index, curves, t):
    """Game-space channels of one bone at raw time t from the glTF (rest where not keyed)."""
    values = skel.rest(index)
    for name, curve in curves.items():
        values[name] = curve.at(t)
    return values


def evaluate_track(skel, index, track, t):
    """The same from a bank track (export_gltf.sample_track, the game's formulas)."""
    values = skel.rest(index)
    if track is not None:
        s = eg.sample_track(track, min(t, track["duration"]))
        for name in ("translation", "quaternion", "scale", "scale_quaternion"):
            if name in s:
                values[name] = list(s[name])
        if "euler" in s:
            values["quaternion"] = eg.euler_xyz(s["euler"])
    return values


def tolerance(track, channel):
    """Half a quantization step of the stored channel (at least 1e-5): what counts as unchanged."""
    if channel == "quaternion":
        return max(1e-5, 0.5 / 16384)
    if track is None:
        return 1e-5
    kind, shift = track["quantization"] >> 4, track["quantization"] & 15
    return 1e-5 if kind == 4 else max(1e-5, 0.5 / (1 << shift))


def constant_rest(skel, index, channel, curve):
    """True when a glTF channel holds the bone's rest value all along (Blender and the
    exporter key such channels; they are not animation)."""
    rest = skel.rest(index)[channel]
    if curve.kind == "CUBICSPLINE" and any(abs(x) > 1e-6 for r in curve.tin + curve.tout for x in r):
        return False
    vals = curve.values
    if channel.endswith("quaternion"):
        return all(quat_close(v, rest, 1e-5) for v in vals)
    return all(vec_close(v, rest, 1e-5 * max(1.0, max(abs(x) for x in rest))) for v in vals)


def differs(skel, index, curves, track, duration):
    """Largest deviation between the glTF and the bank track over every key time of either and
    every game step, per channel; None when within tolerance everywhere."""
    times = {STEP * i for i in range(int(math.floor(duration / STEP)) + 1)} | {duration}
    for curve in curves.values():
        times.update(t for t in curve.times if t <= duration)
    if track is not None:
        times.update(k["time"] for k in track["keyframes"])
    worst = None
    for t in sorted(times):
        a = evaluate(skel, index, curves, t)
        b = evaluate_track(skel, index, track, t)
        for name in ("translation", "quaternion", "scale", "scale_quaternion"):
            if name == "quaternion":  # the game normalizes; the stored s16 values are not unit
                qa, qb = eg.unit(a[name]), eg.unit(b[name])
                d = min(max(abs(x - y) for x, y in zip(qa, qb)),
                        max(abs(x + y) for x, y in zip(qa, qb)))
            else:
                d = max(abs(x - y) for x, y in zip(a[name], b[name]))
            if d > tolerance(track, name) and (worst is None or d > worst[0]):
                worst = (d, name, t)
    return worst


# --- encoding ----------------------------------------------------------------------------------
S16 = 3


def choose_quantization(values, existing):
    """The track's quantizeInfo if every value is exactly on its grid and in range; else the
    finest s16 format that holds them; else float. Returns (quantizeInfo, changed?)."""
    flat = [x for v in values for x in v]
    if existing is not None:
        try:
            animations._pack_numbers(flat, existing)
            return existing, False
        except ValueError:
            pass
    biggest = max([abs(x) for x in flat] + [0.0])
    for shift in range(15, -1, -1):
        if round(biggest * (1 << shift)) <= 32767:
            quant = (S16 << 4) | shift
            return quant, existing is not None and quant != existing
    return 0x40, existing is not None and existing != 0x40


def quantize(values, quant):
    kind, shift = quant >> 4, quant & 15
    if kind == 4:
        return [struct.unpack(">f", struct.pack(">f", x))[0] for x in values]
    lo, hi = {0: (0, 255), 1: (-128, 127), 2: (0, 65535), 3: (-32768, 32767)}[kind]
    return [max(lo, min(hi, round(x * (1 << shift)))) / (1 << shift) for x in values]


def continuous(quats, first_hint=None):
    """Unit quaternions with signs chosen so each key shares a hemisphere with the one before
    (the game's slerp never flips). Returns (quaternions, number of flips that changed the path)."""
    out, changed = [], 0
    for i, q in enumerate(quats):
        q = eg.unit(q)
        ref = out[-1] if out else first_hint
        if ref is not None and sum(a * b for a, b in zip(q, ref)) < 0:
            q = [-x for x in q]
            if out and sum(a * b for a, b in zip(quats[i], quats[i - 1])) < 0:
                changed += 1  # the source itself went the long way here
        out.append(q)
    return out, changed


def key_times(curves, duration):
    """The glTF's own key times when every channel is STEP or LINEAR, or when the only cubic
    channels are translation/scale keyed at the same times as every other channel (written as
    the game's Hermite); else every game step. Always 0 and the duration."""
    cubic = [n for n, c in curves.items() if c.kind == "CUBICSPLINE"]
    shared = len({tuple(c.times) for c in curves.values()}) == 1
    if not cubic or shared and all(n in ("translation", "scale") for n in cubic):
        times = {0.0, duration}
        for c in curves.values():
            times.update(t for t in c.times if t <= duration)
        return sorted(times), "keys"
    count = int(math.floor(duration / STEP + 1e-9))
    times = [STEP * i for i in range(count + 1)]
    if duration - times[-1] > 1e-6:
        times.append(duration)
    return times, "every %g" % STEP


def encode_track(skel, index, curves, old, duration):
    """A bank track for bone `index` from its glTF curves: (track dict, notes)."""
    notes = []
    old_type = old["anim_type"] if old else 0
    if old_type & 0x14:
        notes.append("Euler/matrix track rewritten as a quaternion track")
    kind = old_type & (1 | 2 | 8 | 0x20)
    if old_type & 4:
        kind |= 8
    for name, bit in (("translation", 1), ("quaternion", 8), ("scale", 2),
                      ("scale_quaternion", 0x22)):
        if name in curves and not constant_rest(skel, index, name, curves[name]):
            kind |= bit
    if kind == 0:
        kind = 8
    times, how = key_times(curves, duration)
    samples = [evaluate(skel, index, curves, t) for t in times]
    hint = old["keyframes"][0]["channels"].get("quaternion") if old and old_type & 8 else None
    quats, flips = continuous([s["quaternion"] for s in samples], hint)
    if flips:
        notes.append("%d key pair(s) more than 180 degrees apart: played the short way" % flips)
    vector_names = [n for n, bit in (("scale", 2), ("scale_quaternion", 0x20), ("translation", 1))
                    if kind & bit]
    hermite = {}  # channel -> [(in, out)] per key, game tangents (per segment, not per second)
    for n in vector_names:
        c = curves.get(n)
        if c is None or c.kind != "CUBICSPLINE" or how != "keys":
            continue
        where = {t: i for i, t in enumerate(c.times)}
        zero = [0.0] * len(c.values[0])
        pairs = []
        for j, t in enumerate(times):
            i = where.get(t)
            tin = tout = zero
            if i is not None and j > 0 and i > 0 and times[j - 1] == c.times[i - 1]:
                tin = [x * (t - times[j - 1]) / SECONDS for x in c.tin[i]]
            if i is not None and j + 1 < len(times) and i + 1 < len(c.times) \
                    and times[j + 1] == c.times[i + 1]:
                tout = [x * (times[j + 1] - t) / SECONDS for x in c.tout[i]]
            pairs.append((tin, tout))
        hermite[n] = pairs
    vectors = [s[n] for s in samples for n in vector_names] + \
        [v for pairs in hermite.values() for pair in pairs for v in pair]
    if vector_names:
        quant, changed = choose_quantization(vectors, old["quantization"] if old else None)
        if changed:
            notes.append("quantization 0x%02X -> 0x%02X" % (old["quantization"], quant))
    else:
        quant = old["quantization"] if old else 0x30
    keyframes = []
    for j, (t, s, q) in enumerate(zip(times, samples, quats)):
        channels = {}
        for n in vector_names:
            channels[n] = quantize(s[n], quant)
        if kind & 8:
            channels["quaternion"] = quantize(q, 0x3E)
        auxiliary = {n: {"in": quantize(pairs[j][0], quant), "out": quantize(pairs[j][1], quant),
                         "ease": [0.0, 0.0]} for n, pairs in hermite.items()}
        keyframes.append({"time": struct.unpack(">f", struct.pack(">f", t))[0],
                          "channels": channels, "auxiliary": auxiliary})

    def mode(name, linear):
        c = curves.get(name)
        if name in hermite:
            return 3
        return 0 if c is not None and c.kind == "STEP" else linear
    interp = 0
    if kind & 1:
        interp |= mode("translation", 1)
    if kind & 2:
        interp |= mode("scale", 1) << 2
    if kind & 8:
        interp |= mode("quaternion", 6) << 4
    track = {"bone_id": skel.bones[index]["id"], "duration": duration,
             "num_keyframes": len(keyframes), "quantization": quant, "anim_type": kind,
             "interpolation": interp, "translation_interpolation": interp & 3,
             "scale_interpolation": (interp >> 2) & 3, "rotation_interpolation": (interp >> 4) & 7,
             "replace_hierarchy_control": old["replace_hierarchy_control"] if old else 1,
             "keyframes": keyframes}
    notes.insert(0, "%d keys (%s)" % (len(keyframes), how))
    return track, notes


def import_sequence(skel, sequence, curves, end, name, log):
    """Update one bank sequence in place from an Action's curves; returns a report dict."""
    tracks = sequence["tracks"]
    old_duration = max((t["duration"] for t in tracks), default=0.0)
    duration = end if curves else old_duration
    if duration <= 0:
        raise ImportError_("Action %s has no length (its keys all sit at time 0)" % name)
    retimed = abs(duration - old_duration) > 1e-4
    by_bone = {}
    for k, t in enumerate(tracks):
        by_bone.setdefault(t["bone_id"], k)
    report = {"action": name, "sequence": sequence["id"], "duration": duration,
              "old_duration": old_duration, "tracks": {}}
    order = eg.runtime_bone_order(skel.layout)
    rank = {skel.bones[i]["id"]: r for r, i in enumerate(order)}
    slots = list(tracks)  # by position; None = removed
    added = []
    for index in order:
        bid = skel.bones[index]["id"]
        k = by_bone.get(bid)
        old = tracks[k] if k is not None else None
        mine = curves.get(index, {})
        if old is None:
            mine = {n: c for n, c in mine.items() if not constant_rest(skel, index, n, c)}
            if not mine:
                continue
        worst = None
        if not retimed:
            worst = differs(skel, index, mine, old, duration)
            if worst is None:
                continue
        if not mine:
            # the glTF leaves this bone at rest: the game does the same without a track
            slots[k] = None
            report["tracks"][bid] = "removed (the glTF keys nothing on this bone)"
            continue
        track, notes = encode_track(skel, index, mine, old, duration)
        text = ", ".join(notes) + ("" if worst is None else
                                   " (max change %.3g in %s at t=%g)" % worst)
        if old is None:
            added.append(track)
            report["tracks"][bid] = "added: " + text
        else:
            slots[k] = track
            report["tracks"][bid] = text
    if retimed:
        ids = {b["id"] for b in skel.bones}
        for k, t in enumerate(tracks):
            if t["bone_id"] not in ids:  # aux tracks (no bone): stretch their keys
                scale = duration / old_duration if old_duration else 1.0
                slots[k] = dict(t, duration=duration, keyframes=[
                    dict(f, time=f["time"] * scale) for f in t["keyframes"]])
                report["tracks"][t["bone_id"]] = "aux track stretched to %g" % duration
    new_tracks = [t for t in slots if t is not None]
    for track in added:  # in the runtime bone order, as the retail banks list their tracks
        pos = next((p for p, t in enumerate(new_tracks)
                    if rank.get(t["bone_id"], 1 << 20) > rank[track["bone_id"]]), len(new_tracks))
        new_tracks.insert(pos, track)
    sequence["tracks"] = new_tracks
    return report


# --- the whole import ----------------------------------------------------------------------------
def sequence_data(sequence):
    """A sequence's decoded animation (tracks and keys, not where the bank stores them): equal
    for two copies of the same animation, whichever bank or file holds them."""
    return [(t["bone_id"], t["duration"], t["quantization"], t["anim_type"], t["interpolation"],
             t["replace_hierarchy_control"],
             [(k["time"], k["channels"], k["auxiliary"]) for k in t["keyframes"]])
            for t in sequence["tracks"]]


def mirror_copies(banks, original, reps, report, log):
    """Write each changed sequence into every other bank whose input-disc copy of that sequence
    was identical to it (the game keeps the same animation in several tracks, e.g. practice
    batting reads track 10 where a match reads track 2). Sequences the glTF changes itself are
    not overwritten. A pose that fills several sequences of its own bank is a placeholder, not
    a copy: it is not mirrored. Returns the tracks it wrote to."""
    now = {key: sequence_data(banks[key[0]][2]["sequences"][key[1]]) for key in reps}
    changed = {key: data for key, data in now.items() if data != original[key]}
    claims = {}  # twin (track, sequence) -> sources that would write it
    written = set()
    for (t, seq) in sorted(changed):
        bank = banks[t][2]
        twins = [(u, seq) for u in sorted(banks) if u != t and original.get((u, seq)) ==
                 original[(t, seq)]]
        if not twins:
            continue
        filler = [s for s in range(bank["num_sequences"])
                  if s != seq and sequence_data(bank["sequences"][s]) == original[(t, seq)]
                  and (t, s) not in changed]
        if filler:
            reps[(t, seq)]["not_mirrored"] = (
                "not copied to %s: the input disc has this same data at sequences %s of track %d "
                "too, so it is a placeholder pose, not one animation" % (
                    ", ".join(seq_name(*k) for k in twins), ", ".join(map(str, filler)), t))
            continue
        for twin in twins:
            if twin in changed:
                if twin > (t, seq) and changed[twin] != changed[(t, seq)]:
                    report["warnings"].append(
                        "%s and %s are identical copies on the input disc but the glTF edits "
                        "them differently: each was imported as given (the game plays one or "
                        "the other depending on the mode)" % (seq_name(t, seq), seq_name(*twin)))
                continue
            claims.setdefault(twin, []).append((t, seq))
    for twin, sources in sorted(claims.items()):
        if any(changed[s] != changed[sources[0]] for s in sources):
            report["warnings"].append(
                "%s is an identical copy of %s on the input disc, which the glTF edits "
                "differently: %s was left as it was" % (
                    seq_name(*twin), " and ".join(seq_name(*s) for s in sources), seq_name(*twin)))
            continue
        tracks = banks[sources[0][0]][2]["sequences"][twin[1]]["tracks"]
        banks[twin[0]][2]["sequences"][twin[1]]["tracks"] = copy.deepcopy(tracks)
        written.add(twin[0])
        for s in sources:
            reps[s]["mirrored"].append(seq_name(*twin))
        if twin in reps:  # an unedited Action of the glTF: the edit of its copy wins
            reps[twin]["mirrored_from"] = [seq_name(*s) for s in sources]
    for w in report["warnings"]:
        log("warning: " + w)
    return written


def seq_name(track, sequence):
    return "t%d_s%02d" % (track, sequence)


def bank_files(cat, doc, blob, character, actions=None, log=print, mirror=True):
    """Compute the new bank files: ({file id: bytes} of the files that change, report). With
    `mirror`, an edited sequence is also written to its identical copies in other banks."""
    body = cat.data(cat.find("subfile.%d" % (character * 19)))
    skel = Skeleton(body, doc)
    if skel.reoriented:
        log("note: the glTF's bones are re-oriented against the game's (%d bones); their frame "
            "change is undone" % len(skel.reoriented))
    anims = doc.get("animations") or []
    if not anims:
        raise ImportError_("the glTF has no animations (in Blender, export with Animation ticked)")
    chosen = {}
    names = [a.get("name", "") for a in anims]
    wanted = None
    if actions:
        wanted = [a.strip() for a in actions if a.strip()]
        for w in wanted:
            if not any(n == w or n.startswith(w) for n in names):
                raise ImportError_("no Action named %s in the glTF (it has: %s)" % (
                    w, ", ".join(names[:20]) + (" ..." if len(names) > 20 else "")))
    skipped = []
    for anim in anims:
        name = anim.get("name", "")
        if wanted is not None and not any(name == w or name.startswith(w) for w in wanted):
            continue
        target = action_target(name)
        if target is None:
            skipped.append(name)
            continue
        if target in chosen:
            raise ImportError_("Actions %s and %s both name track %d sequence %d: keep one, or "
                               "pick with --actions" % ((chosen[target].get("name"), name) + target))
        chosen[target] = anim
    if skipped:
        log("ignored Actions whose names do not start with t<track>_s<sequence>: " +
            ", ".join(skipped))
    if not chosen:
        raise ImportError_("no Action to import")
    report = {"character": character, "actions": [], "files": {}, "warnings": []}
    for track_no in sorted({t for t, _ in chosen}):
        if not 2 <= track_no <= 18:
            raise ImportError_("track %d is not an animation bank (2..18)" % track_no)
    banks = {}  # track -> (file id, input bytes, parsed bank)
    for track_no in (range(2, 19) if mirror else sorted({t for t, _ in chosen})):
        file_id = "subfile.%d" % (character * 19 + track_no)
        data = cat.data(cat.find(file_id))
        banks[track_no] = (file_id, data, animations.parse_bank(data, keyframes=True))
    # the input disc's decoded data of every sequence an Action names, in every bank, before
    # any edit (what decides which copies are identical)
    original = {(t, s): sequence_data(bank["sequences"][s]) for t, (_, _, bank) in banks.items()
                for s in {s for _, s in chosen} if s < bank["num_sequences"]}
    reps = {}
    for (t, seq), anim in sorted(chosen.items()):
        bank = banks[t][2]
        if not 0 <= seq < bank["num_sequences"]:
            raise ImportError_("Action %s: track %d has sequences 0..%d" % (
                anim.get("name"), t, bank["num_sequences"] - 1))
        curves, end = read_action(doc, blob, anim, skel)
        raw = anim.get("extras", {}).get("raw_duration")
        if raw is not None and abs(raw - end) > 1e-3:
            log("note: Action %s ends at %g raw units; its extras say %g (stale after a "
                "retime?): the last key wins" % (anim.get("name"), end, raw))
        rep = import_sequence(skel, bank["sequences"][seq], curves, end, anim.get("name"), log)
        rep["track"], rep["mirrored"] = t, []
        reps[(t, seq)] = rep
        report["actions"].append(rep)
    touched = {t for t, _ in chosen}
    if mirror:
        touched |= mirror_copies(banks, original, reps, report, log)
    new_files = {}
    for track_no in sorted(touched):  # banks only read to find copies are not rewritten
        file_id, data, bank = banks[track_no]
        new = animations.write_bank(bank)
        if new == data:
            continue
        check = animations.parse_bank(new, keyframes=True)  # it must read back
        if check["num_sequences"] != bank["num_sequences"]:
            raise ImportError_("internal error: the written bank does not read back")
        ids = [file_id]
        if track_no == 15:
            master = "master.%d" % (432 + character)
            if cat.data(cat.find(master)) != data:
                log("warning: %s (the ARAM copy the menus use) differed from %s on the input "
                    "disc; both now get the imported bank" % (master, file_id))
            ids.append(master)
        for i in ids:
            new_files[i] = new
            others = sorted({r.name for r in cat.find(i).refs} - {i})
            report["files"][i] = {"old_size": len(data), "size": len(new),
                                  "shared_with": others}
            if any(o.startswith("subfile.") for o in others):
                log("note: %s is the same disc file as %s: those characters get this animation "
                    "too" % (i, ", ".join(o for o in others if o.startswith("subfile."))))
    return new_files, report


def import_actions(disc, gltf, character, actions=None, out=None, log=print, mirror=True):
    """Import the glTF's Actions into `disc` and write the result to `out` (a new folder, or a
    .iso). Without `out`, only report. `mirror=False` writes only the tracks the Actions name,
    not their identical copies. Returns the report."""
    disc, out = Path(disc), (Path(out) if out else None)
    doc, blob = load_gltf(gltf)
    if out is not None and out.exists():
        raise ImportError_("%s already exists: choose a new folder or ISO name" % out)
    _, cat = mssb_files.open_catalog(str(disc))
    try:
        new_files, report = bank_files(cat, doc, blob, character, actions, log, mirror)
    finally:
        cat.disc.close()
    if out is None:
        return report
    iso = out.suffix.lower() == ".iso"
    root = Path(tempfile.mkdtemp(prefix="mssb_import_", dir=str(out.resolve().parent))) / "disc" \
        if iso else out
    try:
        log("copying %s ..." % disc)
        if disc.is_file():
            mssb_files.cc.extract_iso(disc, root, log)
        else:
            shutil.copytree(str(disc), str(root))
        work = mssb_files.Work(root)
        orig_fst = bytes(work.disc.fst)
        for file_id, data in new_files.items():
            r = mssb_files.apply_replace(work, file_id, data)
            report["files"][file_id]["placement"] = r["placement"]
        work.finish()
        if iso:
            log("writing %s ..." % out)
            mssb_files.write_iso(root, out, orig_fst, base_iso=disc if disc.is_file() else None)
        _, check = mssb_files.open_catalog(str(out))
        try:
            for file_id, data in new_files.items():
                if check.data(check.find(file_id)) != data:
                    raise ImportError_("internal error: %s does not read back from %s" % (file_id, out))
        finally:
            check.disc.close()
    finally:
        if iso:
            shutil.rmtree(str(root.parent), ignore_errors=True)
    return report


def summary(report):
    lines = []
    for a in report["actions"]:
        changed = a["tracks"]
        head = "%s (sequence %d): " % (a["action"], a["sequence"])
        if abs(a["duration"] - a["old_duration"]) > 1e-4:
            head += "length %g -> %g raw units, " % (a["old_duration"], a["duration"])
        if a.get("mirrored_from"):
            lines.append(head + "replaced by the edit of %s (identical copy in the input disc)"
                         % " and ".join(a["mirrored_from"]))
            continue
        if not changed:
            lines.append(head + "unchanged, kept")
            continue
        lines.append(head + "%d bone track(s) re-encoded" % len(changed))
        for bid, text in sorted(changed.items()):
            lines.append("    bone %d: %s" % (bid, text))
        for other in a.get("mirrored", []):
            lines.append("    also written to %s (identical copy in the input disc)" % other)
        if a.get("not_mirrored"):
            lines.append("    " + a["not_mirrored"])
    for file_id, f in report["files"].items():
        lines.append("%s: %d -> %d bytes%s" % (file_id, f["old_size"], f["size"],
                                                ", " + f["placement"] if "placement" in f else ""))
    if not report["files"]:
        lines.append("no bank changed: the output is the input disc")
    for w in report.get("warnings", []):
        lines.append("warning: " + w)
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--disc", required=True, help="the game: extracted folder or .iso")
    parser.add_argument("--gltf", required=True, type=Path, help="the edited .gltf")
    parser.add_argument("--character", required=True, type=eg.character_id)
    parser.add_argument("--actions", help="comma-separated Action names (default: every Action "
                                          "named t<track>_s<sequence>...)")
    parser.add_argument("--out", type=Path, help="new folder or .iso (omit to only report)")
    parser.add_argument("--no-mirror", dest="mirror", action="store_false",
                        help="write only the tracks the Actions name, not the identical copies "
                             "of those sequences in other tracks (e.g. practice mode's)")
    args = parser.parse_args()
    try:
        report = import_actions(args.disc, args.gltf, args.character,
                                args.actions.split(",") if args.actions else None, args.out,
                                lambda m: print(m, file=sys.stderr), args.mirror)
    except (ImportError_, ValueError, OSError) as e:
        parser.exit(2, "error: %s\n" % e)
    print(summary(report))
    if args.out:
        print("wrote %s" % args.out)


if __name__ == "__main__":
    main()
