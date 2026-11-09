#!/usr/bin/env python3
"""Import a character body (mesh) from a glTF into a disc, on the character's own skeleton.

    py tools/datamap/import_model.py --disc <game.iso | folder> --gltf <edited.gltf>
                                     --character <name|id> [--lo same|keep] --out <new.iso | folder>

The glTF is one written by export_gltf.py, edited in Blender or by script: the mesh may change
freely (vertices, triangles, weights, UVs) but it must stay bound to the exported armature (bone
names `bone_<id>`, the game's rest pose). The character keeps its gameplay, animations, hands and
gloves, texture archive and every table; only its body model changes.

What is written:
  * the hi-detail body: disc subfile c*19+0 and the ARAM master body entry (the copy batters
    and menus load), and, with `--lo same` (default when it fits), the low-detail body that
    fielders and runners use, disc subfile c*19+1. Each is built on that file's own layout
    (descriptor order, skin descriptor, textures, display states), so hi and lo stay consistent.
  * mesh nodes named `geo_<n>` (the exporter's names; Blender's `.001` suffixes are fine) go to
    descriptor n of the hi body: the skinned body, or the rigid piece its bone draws (Mario's
    head on bone 70). Other mesh nodes are split per triangle: a triangle whose corners all hang
    1.0 on a bone that draws a rigid piece goes to that piece, everything else to the skin.
    `subitem_*` meshes (hands, gloves: separate files) and the bone markers are ignored.
  * skin vertices are laid out by the importer: one SK1 list per bone, one SK2 list per bone
    pair (byte weights out of 256), accumulator lists for three or more bones; every list starts
    on its own 32-byte cache line and fits the runtime's locked-cache scratch.
  * display lists in retail's shape: loose triangles (GX_TRIANGLES), quads, then triangle
    strips and fans, one display state group per texture and glTF primitive (material
    `texture_NN` = texture NN of the body's archive; UVs map onto the existing textures), each
    opening with the template's register writes for that texture (cull mode, blending, z
    mode). The triangles are joined in the order they come, so an unedited export gets
    retail's display lists back (up to vertex numbering); what that leaves loose is stripped
    greedily. Weights that are whole bytes out of a retail total keep those bytes, and a
    normal pointing exactly along a template normal takes its raw value (others are
    truncated, as the retail converter did): an unedited export gets retail's values back.
  * the body's morph block (face shapes) is kept only when the piece it deforms keeps the exact
    vertex order of the export (an unedited or position-only edit made outside Blender); the
    shapes then move with their vertices. Otherwise it is dropped (the face no longer changes
    expression), as retail does for several bodies.

Checked before writing: the runtime actor workspace (0x86A0 bytes per actor), skin list sizes,
the fixed fielder buffers for the low-detail body (0x12C40 bytes), index widths, quantization
ranges. Stdlib only. The input disc is never written; the output holds your game data: don't
share it.
"""
import argparse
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
import gpc  # noqa: E402
import import_anim as ia  # noqa: E402
import mssb_files  # noqa: E402

ADDR_PAIRS = 0x800F73B8          # s8[54][2] {body master entry, overlay entry or -1}
ACTOR_MEM_BLOCK_SIZE = 0x86A0    # per-actor workspace (fn_80023B04)
LO_BODY_LIMIT = 0x12C40          # fn_80018270 selector 2: fixed fielder body buffers
HI_BODY_HEAP_LIMIT = 300000      # exhibition: largest hi body that leaves a 512 KiB arena reserve
SK1_MAX = 680                    # A(offset + 12n) <= 0x2000 for any offset < 32
SK2_MAX = 338                    # A(offset + 12n) <= 0x1000
ACC_MAX = 341                    # A(12n) <= 0x1000, A(2n) <= 0x800
WEIGHT_ONE = 256                 # skin byte weights are out of 256 (retail pairs sum to 256)
RETAIL_WEIGHT_TOTALS = (256, 255, 257)   # per-vertex byte sums in retail skins
WEIGHT_EXACT = 1e-3              # a weight * total this close to a whole byte is that byte
NORMAL_KEY = 1 << 16             # direction grid matching a normal to a template normal
NORMAL_MARGIN = 1e-3             # raw steps added before truncating a normal
NORMAL_WELD = 1 / 64             # normals closer than this per component are one vertex
MIN_LIST = 3                     # retail: a bone (pair) group of 1-2 vertices goes to the
                                 # accumulators (the SK1/SK2 kernels need >= 2)
MESH_NAME = re.compile(r"^geo_(\d+)(?:\.\d+)?$")


class ModelError(ValueError):
    pass


# =============================================================================================
# 1. glTF reading: mesh corners in glTF world space at the bind pose
# =============================================================================================
def read_floats(doc, blob, index):
    """Accessor rows as float lists (MAT4 included, column-major as stored)."""
    acc = doc["accessors"][index]
    if acc["type"] != "MAT4":
        return ia.accessor(doc, blob, index)
    if acc["componentType"] != 5126:
        raise ModelError("inverse bind matrices must be floats")
    view = doc["bufferViews"][acc["bufferView"]]
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = view.get("byteStride") or 64
    return [list(struct.unpack_from("<16f", blob, start + i * stride)) for i in range(acc["count"])]


def column_major(values):
    return [[values[c * 4 + r] for c in range(4)] for r in range(4)]


def node_local(node):
    if "matrix" in node:
        return column_major(node["matrix"])
    m = eg.translation_matrix(node.get("translation", [0.0, 0.0, 0.0]))
    m = eg.matmul(m, eg.rotation_matrix(node.get("rotation", [0.0, 0.0, 0.0, 1.0])))
    return eg.matmul(m, eg.scale_matrix(node.get("scale", [1.0, 1.0, 1.0])))


def node_worlds(doc):
    nodes = doc.get("nodes", [])
    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    worlds = {}

    def world(i):
        if i not in worlds:
            local = node_local(nodes[i])
            worlds[i] = eg.matmul(world(parent[i]), local) if i in parent else local
        return worlds[i]
    for i in range(len(nodes)):
        world(i)
    return worlds


def joint_bone_id(name):
    """bone_<id> or the exporter's chained leaf bone_<id>_scale_axis_inverse."""
    m = re.match(r"^bone_(\d+)(?:_scale_axis_inverse)?(?:\.\d+)?$", name or "")
    return int(m.group(1)) if m else None


def material_texture(doc, index, texture_count):
    """Texture id of a glTF material named texture_NN (the exporter's), else None."""
    if index is None:
        return None
    name = doc.get("materials", [])[index].get("name", "")
    m = re.match(r"^texture_(\d+)", name)
    if not m:
        return None
    tex = int(m.group(1))
    if tex >= texture_count:
        raise ModelError("material %s names texture %d; the body has %d" % (name, tex, texture_count))
    return tex


def read_gltf_meshes(doc, blob, texture_count):
    """[{name, primitives: [{texture, corners: [{pos, nrm, uv, influences}], triangles}]}] for
    every skinned mesh node, positions and normals in glTF world space at the bind pose
    (each joint's world rest transform times its inverse bind matrix), influences as
    [(bone_id, weight)] normalized."""
    worlds = node_worlds(doc)
    nodes = doc.get("nodes", [])
    meshes = []
    for node_index, node in enumerate(nodes):
        if "mesh" not in node:
            continue
        name = node.get("name", "")
        if name.startswith("subitem_") or doc["meshes"][node["mesh"]].get("name") == "bone markers":
            continue
        if node.get("name", "").startswith("bone_"):
            continue  # marker cubes on joints
        if "skin" not in node:
            raise ModelError("mesh %s is not bound to the armature (parent it with Armature "
                             "Deform and weight every vertex)" % name)
        skin = doc["skins"][node["skin"]]
        joints = skin["joints"]
        ibms = [column_major(m) for m in read_floats(doc, blob, skin["inverseBindMatrices"])] \
            if "inverseBindMatrices" in skin else [eg.translation_matrix([0, 0, 0])] * len(joints)
        joint_ids = []
        for j in joints:
            bid = joint_bone_id(nodes[j].get("name"))
            if bid is None:
                raise ModelError("mesh %s is bound to joint %s, which is not a game bone" %
                                 (name, nodes[j].get("name")))
            joint_ids.append(bid)
        joint_mats = [eg.matmul(worlds[j], ibm) for j, ibm in zip(joints, ibms)]
        primitives = []
        for prim in doc["meshes"][node["mesh"]]["primitives"]:
            if prim.get("mode", 4) != 4:
                raise ModelError("mesh %s has a non-triangle primitive (mode %d)" %
                                 (name, prim.get("mode")))
            attrs = prim["attributes"]
            positions = ia.accessor(doc, blob, attrs["POSITION"])
            normals = ia.accessor(doc, blob, attrs["NORMAL"]) if "NORMAL" in attrs else None
            uvs = ia.accessor(doc, blob, attrs["TEXCOORD_0"]) if "TEXCOORD_0" in attrs else None
            sets = []
            k = 0
            while "JOINTS_%d" % k in attrs:
                sets.append((ia.accessor(doc, blob, attrs["JOINTS_%d" % k]),
                             ia.accessor(doc, blob, attrs["WEIGHTS_%d" % k])))
                k += 1
            if not sets:
                raise ModelError("mesh %s has no skin weights" % name)
            corners = []
            for v, p in enumerate(positions):
                infl = {}
                for js, ws in sets:
                    for j, w in zip(js[v], ws[v]):
                        if w > 0:
                            infl[int(j)] = infl.get(int(j), 0.0) + w
                total = sum(infl.values())
                if total <= 0:
                    raise ModelError("mesh %s: vertex %d has no weight" % (name, v))
                mat = [[0.0] * 4 for _ in range(4)]
                for j, w in infl.items():
                    for r in range(4):
                        for c in range(4):
                            mat[r][c] += joint_mats[j][r][c] * w / total
                pos = eg.transform_point(mat, p)
                nrm = None
                if normals is not None:
                    n = [sum(mat[r][c] * normals[v][c] for c in range(3)) for r in range(3)]
                    length = math.sqrt(sum(x * x for x in n))
                    nrm = [x / length for x in n] if length else [0.0, 0.0, 1.0]
                by_bone = {}
                for j, w in infl.items():
                    by_bone[joint_ids[j]] = by_bone.get(joint_ids[j], 0.0) + w / total
                corners.append({"pos": pos, "nrm": nrm, "uv": uvs[v] if uvs else [0.0, 0.0],
                                "influences": sorted(by_bone.items())})
            if "indices" in prim:
                flat = [int(i[0]) for i in ia.accessor(doc, blob, prim["indices"])]
            else:
                flat = list(range(len(positions)))
            if len(flat) % 3:
                raise ModelError("mesh %s: index count is not a multiple of 3" % name)
            primitives.append({"texture": material_texture(doc, prim.get("material"), texture_count),
                               "corners": corners,
                               "triangles": [tuple(flat[i:i + 3]) for i in range(0, len(flat), 3)]})
        meshes.append({"name": name, "primitives": primitives})
    if not meshes:
        raise ModelError("the glTF has no mesh bound to the armature")
    return meshes


# =============================================================================================
# 2. routing: glTF triangles -> skinned body / rigid pieces, in game space
# =============================================================================================
def rigid_places(body, skeleton_bones):
    """{bone_id: (inverse placement, mirrored)}: the exporter put a rigid piece of bone b at
    world(b) * fold scale (glTF space)."""
    layout = animations.parse_layout(body)
    poses = []
    for bone in layout["bones"]:
        pose = eg.read_control(body, layout["layout_offset"], bone)
        pose["turn"] = bone["parent_index"] is None
        poses.append(pose)
    # reproduce export_gltf.skeleton's node scale / fold decisions (no scale-axis chains are
    # animated in a body export, so chained = rest scale-axis turned)
    for index, (bone, pose) in enumerate(zip(layout["bones"], poses)):
        scale = pose["scale"]
        chained = any(pose["scale_quaternion"][:3])
        pose["fold"] = None
        if (bone["child_index"] is None and scale != [1.0, 1.0, 1.0] and
                (not chained or scale[0] == scale[1] == scale[2])):
            pose["fold"] = scale
            scale = [1.0, 1.0, 1.0]
        pose["node_scale"] = scale
    worlds = eg.rest_worlds(layout, poses)
    places = {}
    for index, bone in enumerate(layout["bones"]):
        place = eg.matmul(worlds[index], eg.scale_matrix(poses[index]["fold"] or [1.0, 1.0, 1.0]))
        a, b, c = place[0][:3], place[1][:3], place[2][:3]
        det = (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) +
               a[2] * (b[0] * c[1] - b[1] * c[0]))
        places[bone["bone_id"]] = (eg.inverse_affine(place), det < 0)
    return places


def route_meshes(meshes, hi_model, places):
    """Neutral mesh: {"skin": [tri], "rigid": {bone_id: [tri]}, "exact": {descriptor: prims}}.
    A tri is (texture, [corner] * 3, draw) in GX (clockwise) order, draw naming the glTF
    primitive it came from; skin corners in actor space
    (pos, nrm, uv, influences by bone_id), rigid corners in the bone's space."""
    layout = hi_model["layout"]
    skin_id = layout["skin_file_id"]
    owner = {}  # hi descriptor -> bone_id drawing it
    for bone in layout["bones"]:
        if bone["geometry_id"] != 0xFFFF:
            owner.setdefault(bone["geometry_id"], bone["bone_id"])
    rigid_bones = set(owner.values())
    out = {"skin": [], "rigid": {}, "exact": {}, "notes": []}

    def skin_corner(c):
        return {"pos": eg.turn_vector(c["pos"]), "nrm": c["nrm"] and eg.turn_vector(c["nrm"]),
                "uv": c["uv"], "influences": c["influences"]}

    def rigid_corner(c, bone_id):
        inv, _ = places[bone_id]
        nrm = c["nrm"] and eg.transform_normal(inv, c["nrm"])
        return {"pos": eg.transform_point(inv, c["pos"]), "nrm": nrm, "uv": c["uv"]}

    for mesh_index, mesh in enumerate(meshes):
        m = MESH_NAME.match(mesh["name"])
        target = int(m.group(1)) if m else None
        if target is not None and target != skin_id and target not in owner:
            raise ModelError("mesh %s names descriptor %d, which the body does not draw" %
                             (mesh["name"], target))
        if target is not None and target != skin_id:
            out["exact"][target] = mesh["primitives"]
        for prim_index, prim in enumerate(mesh["primitives"]):
            corners = prim["corners"]
            draw = (mesh_index, prim_index)
            for tri in prim["triangles"]:
                cs = [corners[i] for i in tri]
                bone_id = None
                if target is not None and target != skin_id:
                    bone_id = owner[target]
                elif target is None:
                    ones = {c["influences"][0][0] for c in cs
                            if len(c["influences"]) == 1}
                    if len(ones) == 1 and all(len(c["influences"]) == 1 for c in cs) and \
                            next(iter(ones)) in rigid_bones:
                        bone_id = next(iter(ones))
                if bone_id is None:
                    a, b, c = (skin_corner(x) for x in cs)
                    out["skin"].append((prim["texture"], [a, c, b], draw))
                else:
                    a, b, c = (rigid_corner(x, bone_id) for x in cs)
                    order = [a, b, c] if places[bone_id][1] else [a, c, b]
                    out["rigid"].setdefault(bone_id, []).append((prim["texture"], order, draw))
    return out


# =============================================================================================
# 3. building: neutral mesh -> one decoded body (gpc.decode layout), on that body's template
# =============================================================================================
def runtime_rank(layout):
    """{bone_id: index in the runtime bone array} (depth-first child/sibling walk: what skin
    lists address)."""
    bones = layout["bones"]
    order = []

    def visit(i):
        while i is not None:
            order.append(i)
            visit(bones[i]["child"])
            i = bones[i]["next"]
    visit(layout["root"])
    if len(order) != len(bones):
        raise ModelError("the body's bone tree does not reach every bone")
    return {bones[i]["bone_id"]: rank for rank, i in enumerate(order)}


def normal_key(unit):
    return tuple(int(round(x * NORMAL_KEY)) for x in unit)


def known_normals(raws):
    """{direction: raw normal} of a template's normals. export_gltf writes each normal
    normalized, which loses the raw value's length (retail normals are 0.998-1.0 long); a corner
    normal pointing exactly along a template normal gets that raw value back."""
    out = {}
    for n in raws:
        length = math.sqrt(sum(x * x for x in n))
        if length:
            out.setdefault(normal_key([x / length for x in n]), tuple(n))
    return out


def quantize_normal(unit, shift, known):
    """Raw normal for a unit normal: the template's own value when one points the same way,
    else quantize's truncation."""
    raw = known.get(normal_key(unit))
    if raw is not None:
        return raw
    # the retail converter truncated unit normals toward zero (94% of retail normals come back
    # from their normalized floats this way, 34% by rounding); the margin absorbs float error
    # on values that were whole
    out = tuple(int(x * (1 << shift) + math.copysign(NORMAL_MARGIN, x)) for x in unit)
    if not all(-32768 <= q <= 32767 for q in out):
        raise ModelError("normal %s is out of the s16 range at 2^-%d" % (list(unit), shift))
    return out


def quantize(values, shift, what):
    out = []
    for x in values:
        q = int(round(x * (1 << shift)))
        if not -32768 <= q <= 32767:
            raise ModelError("%s value %.4g is out of the s16 range at 2^-%d" % (what, x, shift))
        out.append(q)
    return out


def fitting_shift(values, preferred):
    """The preferred quantization shift if every value fits in s16, else the largest that does."""
    biggest = max([abs(x) for v in values for x in v] + [0.0])
    for shift in range(preferred, -1, -1):
        if round(biggest * (1 << shift)) <= 32767:
            return shift
    raise ModelError("coordinate %.4g is too large for the s16 arrays" % biggest)


def texture_state_groups(states):
    """The template's display-state records split into (header states, draw state) groups and
    the texture id each group binds."""
    groups, pending = [], []
    for s in states:
        pending.append(s)
        if "commands" in s:
            groups.append(pending)
            pending = []
    if not groups:
        raise ModelError("the template descriptor draws nothing")
    return groups


def is_texture_state(s):
    return s["id"] == 1 and s["setting"] >> 16 == 0x1511 and not s["setting"] & 0xE000


def build_states(template_states, draws):
    """Display states for `draws` [(texture, commands)], copying the template's group pattern:
    the first group keeps every state up to its draw (state 2, the vertex descriptor, among
    them); later groups copy the template's second group (or the first group's state-1 records
    plus a state 3) with the texture swapped."""
    groups = texture_state_groups(template_states)
    first = groups[0]
    if len(groups) > 1:
        later = groups[1]
    else:
        later = [dict(s) for s in first if s["id"] == 1] + \
            [{"id": 3, "pad8": 0, "pad16": 0, "setting": 1, "commands": []}]
    preludes = {}      # texture -> the BP writes (cull mode, blend, z mode) its retail list opens with
    for group in groups:
        preludes.setdefault(first_texture(group), list_prelude(group[-1]))
    states = []
    for k, (texture, commands) in enumerate(draws):
        pattern = first if k == 0 else later
        for s in pattern:
            s = {key: value for key, value in s.items() if key != "commands"}
            if is_texture_state(s) and texture is not None:
                s["setting"] = (s["setting"] & ~0x1FFF) | texture
            states.append(s)
        prelude = preludes.get(first_texture(states[-len(pattern):]), list_prelude(pattern[-1]))
        states[-1]["commands"] = [dict(c) for c in prelude] + commands
    return states


def list_prelude(state):
    """The register writes (BP/CP commands) before a template display list's first primitive."""
    out = []
    for command in state.get("commands", []):
        if "op" in command:
            break
        if "nop" not in command:
            out.append(command)
    return out


def first_texture(states):
    for s in states:
        if is_texture_state(s):
            return s["setting"] & 0x1FFF
    return None


def vcd_fields(vcd):
    return [(vcd >> (2 * k)) & 3 for k in range(16)]


def set_vcd_width(vcd, field, count):
    """Widen an indexed attribute to u16 when its array outgrows u8."""
    if count > 255 and (vcd >> (2 * field)) & 3 == 2:
        vcd |= 3 << (2 * field)
    if count > 65536:
        raise ModelError("an array has %d entries; GX indices stop at 65536" % count)
    return vcd


def display_commands(tris, vcd, index_of):
    """GX commands for tris (already in GX order); index_of(corner, field) gives the corner's
    index for a vertex-descriptor field (1 POS, 2 NRM, 5.. TEX0..). Corners with the same
    indices are one GX vertex record; the records are joined by gx_primitives."""
    present = [k for k, f in enumerate(vcd_fields(vcd)) if f]
    records = [tuple(tuple(index_of(c, k) for k in present) for c in tri) for tri in tris]
    return [{"op": op, "vertices": [list(r) for r in vertices]}
            for op, vertices in gx_primitives(records)]


GX_QUADS, GX_TRIANGLES, GX_TRIANGLESTRIP, GX_TRIANGLEFAN = 0x80, 0x90, 0x98, 0xA0
GX_MAX_VERTICES = 65535          # a primitive's vertex count is a u16
FAN_MAX = 6                      # retail fans have 5 or 6 vertices (3 or 4 triangles)
IN_ORDER_MAX = 128               # longest strip in_order_commands looks for (retail: 42)
PHASES = (GX_TRIANGLES, GX_QUADS, GX_TRIANGLESTRIP, GX_TRIANGLEFAN)   # retail command order


def turn_from(tri, a, b):
    """The third corner of tri if tri is (a, b, x) up to rotation (same winding), else None."""
    for k in range(3):
        if tri[k] == a and tri[(k + 1) % 3] == b:
            return tri[(k + 2) % 3]
    return None


def next_edge(verts, fan):
    """The edge (in winding order) the next triangle of a GX strip or fan shares. Strip
    triangle n (third vertex v[n]) is (v[n-2], v[n-1], v[n]) for even n and (v[n-1], v[n-2],
    v[n]) for odd n; fan triangle n is (v[0], v[n-1], v[n])."""
    if fan:
        return verts[0], verts[-1]
    if len(verts) % 2:
        return verts[-1], verts[-2]
    return verts[-2], verts[-1]


def run_at(tris, i, fan):
    """The vertices of the longest GX strip (at most IN_ORDER_MAX vertices) or fan (FAN_MAX)
    whose triangles are tris[i], tris[i + 1], ... in that order, starting with tris[i]'s
    corners as given; a triangle matches in any rotation of its corners."""
    cap = FAN_MAX if fan else IN_ORDER_MAX
    verts = list(tris[i])
    j = i + 1
    while j < len(tris) and len(verts) < cap:
        edge = next_edge(verts, fan)
        x = turn_from(tris[j], edge[0], edge[1])
        if x is None or x in edge:
            break
        verts.append(x)
        j += 1
    return verts


def quad_at(tris, i):
    """GX quad (a, b, c, d), drawn as (a, b, c), (a, c, d), of tris[i] and tris[i + 1] when they
    share an edge with the same winding (tris[i]'s corners as given first), else None."""
    if i + 1 >= len(tris):
        return None
    t = tris[i]
    for a, b, c in (t, (t[1], t[2], t[0]), (t[2], t[0], t[1])):
        d = turn_from(tris[i + 1], a, c)
        if d is not None and d not in (a, c):
            return [a, b, c, d]
    return None


def in_order_commands(tris):
    """[(op, vertices)] splitting tris, in their order, into commands whose ops follow the
    retail order (PHASES: loose triangles, quads, strips of 3+ triangles, fans of 3-4), with
    the fewest vertices, then the fewest strips and fans, longer runs first on a tie. On a
    retail draw flattened by export_gltf.gx_triangles this gives back retail's commands (1600
    of the 1631 retail body draws exactly, the rest split differently at run boundaries, never
    larger)."""
    n = len(tris)
    # best[i][p]: ((vertices, runs), (phase, triangle count, vertices)) for tris[i:] using only
    # commands of phase >= p
    best = [[((0, 0), None)] * 4 for _ in range(n + 1)]
    for i in range(n - 1, -1, -1):
        options = [(0, 1, list(tris[i]))]
        if len(set(tris[i])) == 3:
            strip, fan = run_at(tris, i, False), run_at(tris, i, True)
            quad = quad_at(tris, i)
            if quad:
                options.append((1, 2, quad))
            options += [(2, length - 2, strip[:length]) for length in range(len(strip), 4, -1)]
            options += [(3, length - 2, fan[:length]) for length in range(len(fan), 4, -1)]
        for p in range(3, -1, -1):
            choice = None
            for phase, count, verts in options:
                if phase < p:
                    continue
                rest = best[i + count][phase][0]
                cost = (len(verts) + rest[0], (phase >= 2) + rest[1])
                if choice is None or cost < choice[0]:
                    choice = (cost, (phase, count, verts))
            best[i][p] = choice if choice is not None else ((float("inf"), 0), None)
    out, i, p = [], 0, 0
    while i < n:
        phase, count, verts = best[i][p][1]
        out.append((PHASES[phase], verts))
        i, p = i + count, phase
    return out


def greedy_commands(tris):
    """[(op, vertices)] from a greedy stripifier: from the first triangle not yet drawn (in
    order), the longest strip or fan (FAN_MAX) of three or more triangles through undrawn
    triangles that share an edge with the same winding, trying the triangle's three rotations;
    a triangle no such run takes stays loose."""
    used = [False] * len(tris)
    by_edge = {}                     # directed edge -> triangles holding it, in order
    for k, t in enumerate(tris):
        if len(set(t)) == 3:
            for e in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0])):
                by_edge.setdefault(e, []).append(k)

    def grow(start, fan):
        verts, taken = list(start), {}
        cap = FAN_MAX if fan else GX_MAX_VERTICES
        while len(verts) < cap:
            edge = next_edge(verts, fan)
            k = next((k for k in by_edge.get(edge, ()) if not used[k] and k not in taken), None)
            if k is None:
                break
            verts.append(turn_from(tris[k], edge[0], edge[1]))
            taken[k] = True
        return verts, taken

    out = []
    for i, t in enumerate(tris):
        if used[i]:
            continue
        used[i] = True
        best = ([], [], False)
        if len(set(t)) == 3:
            for start in (t, (t[1], t[2], t[0]), (t[2], t[0], t[1])):
                for fan in (False, True):
                    verts, taken = grow(start, fan)
                    if len(verts) > len(best[0]):
                        best = (verts, taken, fan)
        verts, taken, fan = best
        if len(verts) >= 5:
            for k in taken:
                used[k] = True
            out.append((GX_TRIANGLEFAN if fan else GX_TRIANGLESTRIP, verts))
        else:
            out.append((GX_TRIANGLES, list(t)))
    return out


def chunks(items, step):
    return [items[k:k + step] for k in range(0, len(items), step)]


def gx_primitives(tris):
    """[(op, vertices)] drawing tris [(r0, r1, r2)] (GX clockwise order; r = a vertex record,
    any comparable hashable value) in the retail converter's shape: one GX_TRIANGLES command
    with the loose triangles, one GX_QUADS command with the quads, then the strips and fans.
    in_order_commands splits the triangles as they come (an unedited export, whose triangle
    order is retail's commands flattened by export_gltf.gx_triangles, gets retail's commands
    back); greedy_commands then strips what it left loose (on retail draws it finds nothing:
    retail's loose triangles share no strip). Every triangle keeps its winding (a strip or fan
    may start it on another corner); no degenerate triangles are added."""
    ordered = in_order_commands(tris)
    loose = [tuple(v[k:k + 3]) for op, v in ordered if op == GX_TRIANGLES
             for k in range(0, len(v), 3)]
    return merged(greedy_commands(loose) + [c for c in ordered if c[0] != GX_TRIANGLES])


def merged(commands):
    """commands with every loose triangle in one GX_TRIANGLES command and every quad in one
    GX_QUADS command (split at GX_MAX_VERTICES), first, then the strips and fans in order."""
    loose = [r for op, v in commands if op == GX_TRIANGLES for r in v]
    quads = [r for op, v in commands if op == GX_QUADS for r in v]
    out = [(GX_TRIANGLES, part) for part in chunks(loose, GX_MAX_VERTICES - GX_MAX_VERTICES % 3)]
    out += [(GX_QUADS, part) for part in chunks(quads, GX_MAX_VERTICES - GX_MAX_VERTICES % 4)]
    return out + [(op, v) for op, v in commands if op not in (GX_TRIANGLES, GX_QUADS)]


def group_by_texture(tris, default):
    """[(texture, [corners])]: one draw per texture and source draw (the glTF primitive a
    triangle came from: the exporter writes one per retail display list), in first-seen order."""
    order, by = [], {}
    for texture, corners, *draw in tris:
        texture = default if texture is None else texture
        key = (texture, tuple(draw))
        if key not in by:
            by[key] = []
            order.append(key)
        by[key].append(corners)
    return [(key[0], by[key]) for key in order]


def other_index(field, template):
    """Index for attributes the importer does not supply (TEX1.., colours): entry 0 of the
    template's array, which must exist."""
    if field in (3, 4):
        if not template["colors"] or not template["colors"]["values"]:
            raise ModelError("the template draws colours it has no array for")
        return 0
    channel = field - 5
    if channel >= len(template["texcoords"]) or not template["texcoords"][channel]["values"]:
        raise ModelError("the template draws TEX%d without an array" % channel)
    return 0


def bounds_of(values):
    return [min(v[0] for v in values), max(v[0] for v in values),
            min(v[1] for v in values), max(v[1] for v in values),
            min(v[2] for v in values), max(v[2] for v in values)]


def dequant(raw, shift):
    return [x / (1 << shift) for x in raw]


def uv_array(template, uvs_needed):
    channel = template["texcoords"][0]
    shift = fitting_shift(uvs_needed, channel["quant"] & 15)
    return channel, shift


def build_rigid(template, tris, default_texture):
    """A rigid descriptor (positions, normals, UVs separately indexed) from tris in bone space.
    Normals and UVs are written only where the template's vertex descriptor draws them."""
    desc = {k: v for k, v in template.items()}
    pos_q = template["positions"]["quant"]
    if template["positions"]["comps"] != 3:
        raise ModelError("rigid template descriptor has interleaved positions")
    vcd = template_vcd(template)
    fields = vcd_fields(vcd)
    nrm = template["normals"] if fields[2] else None
    if fields[2] and (not nrm or "values" not in nrm):
        raise ModelError("the template draws normals it has no array for")
    has_uv = bool(fields[5])
    pshift = fitting_shift([c["pos"] for _, cs, *_ in tris for c in cs], pos_q & 15)
    if has_uv:
        tex_channel, ushift = uv_array(template, [c["uv"] for _, cs, *_ in tris for c in cs])
    nshift = nrm["quant"] & 15 if nrm else 0
    known = known_normals(nrm["values"]) if nrm else {}
    positions, normals, uvs = {}, {}, {}

    def index(table, key):
        if key not in table:
            table[key] = len(table)
        return table[key]

    keyed = []
    for texture, cs, *draw in tris:
        out = []
        for c in cs:
            corner = {1: index(positions, tuple(quantize(c["pos"], pshift, "position")))}
            if nrm:
                corner[2] = index(normals, quantize_normal(c["nrm"] or [0.0, 0.0, 1.0], nshift,
                                                           known))
            if has_uv:
                corner[5] = index(uvs, tuple(quantize([c["uv"][0], c["uv"][1]], ushift, "UV")))
            out.append(corner)
        keyed.append((texture, out, *draw))
    by_value = lambda table: [list(k) for k, _ in sorted(table.items(), key=lambda kv: kv[1])]
    desc["positions"] = dict(template["positions"], quant=(pos_q & 0xF0) | pshift,
                             values=by_value(positions))
    vcd = set_vcd_width(vcd, 1, len(positions))
    if nrm:
        desc["normals"] = dict(nrm, values=by_value(normals))
        vcd = set_vcd_width(vcd, 2, len(normals))
    if has_uv:
        desc["texcoords"] = [dict(tex_channel, quant=(tex_channel["quant"] & 0xF0) | ushift,
                                  values=by_value(uvs))] + list(template["texcoords"][1:])
        vcd = set_vcd_width(vcd, 5, len(uvs))
    draws = []
    for texture, group in group_by_texture(keyed, default_texture):
        draws.append((texture, display_commands(
            group, vcd, lambda c, k: c[k] if k in c else other_index(k, template))))
    desc["states"] = with_vcd(build_states(template["states"], draws), vcd)
    desc["bounds"] = bounds_of([dequant(v, pshift) for v in desc["positions"]["values"]])
    return desc


def template_vcd(template):
    for s in template["states"]:
        if s["id"] == 2:
            return s["setting"]
    raise ModelError("the template descriptor has no vertex descriptor state")


def with_vcd(states, vcd):
    for s in states:
        if s["id"] == 2:
            s["setting"] = vcd
    return states


def weight_bytes(influences):
    """[(bone, byte weight)] summing to 256, influences below half a step dropped. Weights that
    are already whole bytes out of a retail total (256, or 255 / 257: retail rounding left
    some vertices there and export_gltf divides by the total) keep those bytes, so an
    unedited export gets retail's weights back."""
    for total in RETAIL_WEIGHT_TOTALS:
        raw = [w * total for _, w in influences]
        if all(abs(x - round(x)) < WEIGHT_EXACT and round(x) >= 1 for x in raw) and \
                sum(round(x) for x in raw) == total:
            return [(b, int(round(x))) for (b, _), x in zip(influences, raw)]
    infl = [(b, w) for b, w in influences if w * WEIGHT_ONE >= 0.5]
    total = sum(w for _, w in infl)
    infl = [(b, w / total) for b, w in infl]
    raw = [w * WEIGHT_ONE for _, w in infl]
    out = [int(math.floor(x)) for x in raw]
    for i in sorted(range(len(raw)), key=lambda i: out[i] - raw[i])[:WEIGHT_ONE - sum(out)]:
        out[i] += 1
    pairs = [(b, w) for (b, _), w in zip(infl, out) if w > 0]
    return pairs


def split_even(items, cap, minimum):
    """items split into the fewest chunks of <= cap, sizes as even as possible (so none is
    below `minimum` when the whole is not)."""
    if not items:
        return []
    chunks = -(-len(items) // cap)
    size, extra = divmod(len(items), chunks)
    out, start = [], 0
    for k in range(chunks):
        n = size + (k < extra)
        out.append(items[start:start + n])
        start += n
    return out


def build_skin(template, skin_template, tris, rank, default_texture):
    """The skinned descriptor (interleaved 12-byte position/normal vertices, UVs separate) and
    its skin lists. Vertex order: SK1 lists by bone, SK2 lists by bone pair, each from a fresh
    32-byte line (lists never share a line: each DMA writes whole lines), then the
    accumulator-only vertices on fresh lines."""
    desc = {k: v for k, v in template.items()}
    shift = skin_template["pos_nrm_shift"]
    if template["positions"]["comps"] != 6 or template["positions"]["quant"] & 15 != shift:
        raise ModelError("unexpected skin descriptor layout in the template")
    nrm_shift = template["normals"]["quant"] & 15
    known = known_normals([v[3:] for v in template["positions"]["values"]])
    has_uv = bool(vcd_fields(template_vcd(template))[5])
    if has_uv:
        tex_channel, ushift = uv_array(template, [c["uv"] for _, cs, *_ in tris for c in cs])
    vertices = {}  # (position + normal raw values, ((rank, byte weight), ...)) -> first seen
    welds = {}
    weld = (1 << nrm_shift) * NORMAL_WELD
    uvs = {}
    keyed = []
    for texture, cs, *draw in tris:
        out = []
        for c in cs:
            weights = tuple(sorted((rank[b], w) for b, w in weight_bytes(
                [(b, w) for b, w in c["influences"]])))
            for b, _ in c["influences"]:
                if b not in rank:
                    raise ModelError("a vertex is weighted to bone %d, which the body lacks" % b)
            pos = tuple(quantize(c["pos"], shift, "skin position"))
            nrm = quantize_normal(c["nrm"] or [0.0, 0.0, 1.0], nrm_shift, known)
            # weld corners of one vertex whose normals differ only by an exporter's rounding
            # (Blender writes slightly different normals per corner)
            key = None
            for other in welds.setdefault((pos, weights), []):
                if max(abs(a - b) for a, b in zip(other[0][3:], nrm)) <= weld:
                    key = other
                    break
            if key is None:
                key = (pos + nrm, weights)
                welds[(pos, weights)].append(key)
            vertices.setdefault(key, len(vertices))
            u = tuple(quantize([c["uv"][0], c["uv"][1]], ushift, "UV")) if has_uv else ()
            uvs.setdefault(u, len(uvs))
            out.append((key, uvs[u]))
        keyed.append((texture, out, *draw))
    # classes
    sk1, sk2, acc_only = {}, {}, []
    for key in vertices:
        weights = key[1]
        if len(weights) == 1:
            sk1.setdefault(weights[0][0], []).append(key)
        elif len(weights) == 2:
            sk2.setdefault((weights[0][0], weights[1][0]), []).append(key)
        else:
            # as retail: the two largest weights in an SK2 list, the rest added by accumulators
            top = sorted(weights, key=lambda bw: (-bw[1], bw[0]))[:2]
            sk2.setdefault(tuple(sorted(b for b, _ in top)), []).append(key)
    lists1, lists2 = [], []
    for bone in sorted(sk1):
        if len(sk1[bone]) < MIN_LIST:
            acc_only += sk1[bone]
            continue
        lists1 += [(bone, chunk) for chunk in split_even(sk1[bone], SK1_MAX, MIN_LIST)]
    for pair in sorted(sk2):
        if len(sk2[pair]) < MIN_LIST:
            acc_only += sk2[pair]
            continue
        lists2 += [(pair, chunk) for chunk in split_even(sk2[pair], SK2_MAX, MIN_LIST)]
    slot = {}
    cursor = 0
    skin = {"pos_nrm_shift": shift, "pad8": skin_template["pad8"], "sk1": [], "sk2": [],
            "acc": []}

    def next_line(index):
        return -(-gpc.align(12 * index, 32) // 12)
    for bone, chunk in lists1:
        first = cursor
        for i, key in enumerate(chunk):
            slot[key] = first + i
        skin["sk1"].append({"bone": bone, "count": len(chunk), "first": first})
        cursor = next_line(first + len(chunk))
    for pair, chunk in lists2:
        first = cursor
        for i, key in enumerate(chunk):
            slot[key] = first + i
        skin["sk2"].append({"bones": list(pair), "first": first,
                            "weights": [[dict(key[1])[pair[0]], dict(key[1])[pair[1]]]
                                        for key in chunk]})
        cursor = next_line(first + len(chunk))
    acc = {}
    for pair, chunk in lists2:
        for key in chunk:
            for bone, w in key[1]:
                if bone not in pair:
                    acc.setdefault(bone, []).append((slot[key], w))
    for i, key in enumerate(acc_only):
        slot[key] = cursor + i
        for bone, w in key[1]:
            while w > 0:   # a byte holds 255: a whole bone is 255 + 1 (as retail)
                acc.setdefault(bone, []).append((cursor + i, min(w, 255)))
                w -= min(w, 255)
    count = cursor + len(acc_only)
    for bone in sorted(acc, key=lambda b: (min(v for v, _ in acc[b]), b)):  # retail order
        entries = sorted(acc[bone], key=lambda e: e[0])
        for chunk in split_even(entries, ACC_MAX, 1):
            skin["acc"].append({"bone": bone, "vertices": [v for v, _ in chunk],
                                "weights": [w for _, w in chunk]})
    values = [[0] * 6 for _ in range(count)]
    for key, index in slot.items():
        values[index] = list(key[0])
    if count > 65535:
        raise ModelError("the skin has %d vertices; arrays stop at 65535" % count)
    desc["positions"] = dict(template["positions"], values=values)
    desc["normals"] = dict(template["normals"])
    vcd = template_vcd(template)
    vcd = set_vcd_width(set_vcd_width(vcd, 1, count), 2, count)
    if has_uv:
        uv_values = [list(k) for k, _ in sorted(uvs.items(), key=lambda kv: kv[1])]
        desc["texcoords"] = [dict(tex_channel, quant=(tex_channel["quant"] & 0xF0) | ushift,
                                  values=uv_values)] + list(template["texcoords"][1:])
        vcd = set_vcd_width(vcd, 5, len(uvs))
    draws = []
    for texture, group in group_by_texture(keyed, default_texture):
        def index_of(corner, k):
            if k in (1, 2):
                return slot[corner[0]]
            if k == 5:
                return corner[1]
            return other_index(k, template)
        draws.append((texture, display_commands(group, vcd, index_of)))
    desc["states"] = with_vcd(build_states(template["states"], draws), vcd)
    used = sorted(set(slot.values()))
    desc["bounds"] = bounds_of([dequant(values[i][:3], shift) for i in used])
    check_skin_lists(skin, count)
    return desc, skin


def check_skin_lists(skin, count):
    """Runtime limits on each list (locked-cache scratch, kernel minimum counts) and that no two
    SK1/SK2 lists write the same 32-byte line."""
    lines = {}
    for kind, item, n in ([("SK1", i, i["count"]) for i in skin["sk1"]] +
                          [("SK2", i, len(i["weights"])) for i in skin["sk2"]]):
        start = 12 * item["first"]
        offset = start % 32
        cap = 0x2000 if kind == "SK1" else 0x1000
        if n < 2 or gpc.align(offset + 12 * n, 32) > cap:
            raise ModelError("%s list of %d vertices breaks the runtime limits" % (kind, n))
        for line in range(start // 32, (start + 12 * n - 1) // 32 + 1):
            if line in lines:
                raise ModelError("two skin lists share cache line %d" % line)
            lines[line] = kind
    for item in skin["acc"]:
        if not 1 <= len(item["vertices"]) <= ACC_MAX:
            raise ModelError("accumulator list of %d vertices" % len(item["vertices"]))
        if any(v >= count for v in item["vertices"]):
            raise ModelError("accumulator vertex outside the array")


def exact_rigid(template, prims, tris_space, default_texture):
    """When a rigid piece's glTF primitives are exactly the exporter's (same corner counts and
    index buffers per display-list draw), map every corner back to its retail array indices.
    Returns {"positions": {index: value}, "normals": ..., "uvs": ...} (bone-space floats) or
    None."""
    draws = [s for s in template["states"] if "commands" in s]
    vcd = None
    expected = []
    for s in template["states"]:
        if s["id"] == 2:
            vcd = s["setting"]
        if "commands" not in s:
            continue
        present = [k for k, f in enumerate(vcd_fields(vcd)) if f]
        records, triangles = [], []
        for cmd in s["commands"]:
            if "op" not in cmd:
                continue
            first = len(records)
            records += [dict(zip(present, v)) for v in cmd["vertices"]]
            triangles += eg.gx_triangles(cmd["op"], list(range(first, len(records))))
        expected.append((records, triangles))
    if len(prims) != len(draws):
        return None
    mapped = {"positions": {}, "normals": {}, "uvs": {}}
    for prim, (records, triangles), space in zip(prims, expected, tris_space):
        if len(prim["corners"]) != len(records) or \
                [tuple(t) for t in prim["triangles"]] != [tuple(t) for t in triangles]:
            return None
        for record, corner in zip(records, space):
            for field, table, value in ((1, "positions", corner["pos"]),
                                        (2, "normals", corner["nrm"]),
                                        (5, "uvs", corner["uv"])):
                if field in record and value is not None:
                    mapped[table].setdefault(record[field], []).append(value)
    return {k: {i: [sum(x) / len(vs) for x in zip(*vs)] for i, vs in table.items()}
            for k, table in mapped.items()}


def build_exact_rigid(template, mapped):
    """The template descriptor with new values at the retail indices (same display lists)."""
    desc = {k: v for k, v in template.items()}
    pshift = template["positions"]["quant"] & 15
    values = [list(v) for v in template["positions"]["values"]]
    for i, p in mapped["positions"].items():
        values[i] = quantize(p, pshift, "position")
    desc["positions"] = dict(template["positions"], values=values)
    if template["normals"] and "values" in template["normals"]:
        nshift = template["normals"]["quant"] & 15
        normals = [list(v) for v in template["normals"]["values"]]
        known = known_normals(normals)
        for i, n in mapped["normals"].items():
            length = math.sqrt(sum(x * x for x in n)) or 1.0
            normals[i] = list(quantize_normal([x / length for x in n], nshift, known))
        desc["normals"] = dict(template["normals"], values=normals)
    if template["texcoords"]:
        channel = template["texcoords"][0]
        ushift = channel["quant"] & 15
        uvs = [list(v) for v in channel["values"]]
        for i, u in mapped["uvs"].items():
            uvs[i] = quantize(u, ushift, "UV")
        desc["texcoords"] = [dict(channel, values=uvs)] + list(template["texcoords"][1:])
    old = template["positions"]["values"]
    if values != old:
        desc["bounds"] = bounds_of([dequant(v, pshift) for v in values])
    return desc


def shift_morph(morph, descriptor, old, new, uv_old, uv_new):
    """Move every position (kind 1) and TEX0 (kind 4) shape of `descriptor` by its vertex's
    displacement, so the shapes follow an edit made in place."""
    for group in morph["groups"] or []:
        for target in group["targets"]:
            if target["descriptor"] != descriptor or target["kind"] & 0x7F not in (1, 4):
                continue
            a, b = (old, new) if target["kind"] & 0x7F == 1 else (uv_old, uv_new)
            indices = [start + k for start, length in target["runs"] for k in range(length)]
            lo, hi = {1: (-128, 127), 2: (-32768, 32767)}.get(target["size"], (None, None))
            for shape in target["shapes"]:
                for value, index in zip(shape, indices):
                    for axis in range(len(value)):
                        moved = value[axis] + b[index][axis] - a[index][axis]
                        if lo is not None and not lo <= moved <= hi:
                            raise ModelError("a morph shape moves out of range")
                        value[axis] = moved


def workspace_bytes(model):
    """f_InitActorWithLayout's carve of the per-actor workspace (Codex audit 2026-11-08)."""
    A = lambda x: (x + 31) & ~31
    layout = model["layout"]
    descriptors = model["geo"]["descriptors"]
    n = len(layout["bones"])
    skinned = layout["skin_file_id"] != 0xFFFF
    lit = skinned and descriptors[layout["skin_file_id"]]["normals"] is not None

    def display(d):
        cost = 0x80 + 0x20 * sum(1 for x in (d["positions"], d["colors"], d["normals"],
                                              d["states"] or None) if x)
        channels = len(d["texcoords"]) or d.get("channels_without_texcoords", 0)
        if d["texcoords"] and channels:
            cost += A(0x10 * channels)
        return cost
    total = 0xA0 + A(4 * n) + (1 + 2 * skinned + (skinned and lit)) * A(0x30 * n)
    total += 0x140 * n + 0x20 * n
    if skinned:
        total += display(descriptors[layout["skin_file_id"]])
    for bone in layout["bones"]:
        if bone["geometry_id"] != 0xFFFF and bone["geometry_id"] < len(descriptors):
            total += display(descriptors[bone["geometry_id"]])
    return total


def build_body(template_bytes, neutral, label, exported=False):
    """One body file from its retail template and the neutral mesh. Returns (bytes, notes)."""
    model = gpc.decode(template_bytes)
    notes = []
    layout = model["layout"]
    descriptors = model["geo"]["descriptors"]
    rank = runtime_rank(layout)
    skin_id = layout["skin_file_id"]
    if skin_id == 0xFFFF or model["skin"] is None:
        raise ModelError("%s has no skin: not supported" % label)
    default_texture = first_texture(descriptors[skin_id]["states"])
    if not neutral["skin"]:
        raise ModelError("nothing is left for the skinned body: keep at least one triangle "
                         "weighted to bones that draw no rigid piece")
    descriptors[skin_id], model["skin"] = build_skin(descriptors[skin_id], model["skin"],
                                                     neutral["skin"], rank, default_texture)
    morph_targets = set()
    if model["morph"] and model["morph"]["groups"]:
        morph_targets = {t["descriptor"] for g in model["morph"]["groups"] for t in g["targets"]}
        morph_targets |= {a["descriptor"] for a in model["morph"]["arrays"]}
    keep_morph = model["morph"] is not None and skin_id not in morph_targets
    owners = {}
    for bone in layout["bones"]:
        if bone["geometry_id"] != 0xFFFF:
            owners.setdefault(bone["geometry_id"], []).append(bone["bone_id"])
    ids = [b["bone_id"] for b in layout["bones"]]
    followed = []
    for d, bones in sorted(owners.items()):
        bone_id = bones[0]
        if ids.count(bone_id) > 1:
            raise ModelError("%s: descriptor %d is drawn by bone id %d, which several bones of "
                             "this skeleton share: not supported yet" % (label, d, bone_id))
        if len(set(bones)) > 1:
            raise ModelError("%s: descriptor %d is drawn by bones %s; not supported" % (label, d, bones))
        tris = neutral["rigid"].get(bone_id)
        if not tris:
            raise ModelError("%s: bone %d draws a rigid piece but the glTF gives it no "
                             "triangles (weight some faces 1.0 to bone_%d)" % (label, bone_id, bone_id))
        template = descriptors[d]
        if d in morph_targets:
            mapped = None
            if exported and d in neutral["exact_space"]:
                mapped = exact_rigid(template, neutral["exact"][d], neutral["exact_space"][d],
                                     default_texture)
            if mapped is not None:
                descriptors[d] = build_exact_rigid(template, mapped)
                shift_morph(model["morph"], d, template["positions"]["values"],
                            descriptors[d]["positions"]["values"],
                            template["texcoords"][0]["values"] if template["texcoords"] else [],
                            descriptors[d]["texcoords"][0]["values"] if template["texcoords"] else [])
                followed.append("descriptor %d (bone %d) keeps the export's vertex order: the "
                                "morph shapes follow it" % (d, bone_id))
                continue
            keep_morph = False
        descriptors[d] = build_rigid(template, tris, default_texture)
    if model["morph"] is not None and not keep_morph:
        model["morph"] = None
        notes.append("morph block dropped (the face shapes need the export's vertex order%s)" %
                     (" of the skinned body, which the importer lays out itself"
                      if skin_id in morph_targets else ""))
    elif model["morph"] is not None:
        notes += followed
    data = gpc.encode(model)
    check = gpc.decode(data)
    if gpc.encode(check) != data:
        raise ModelError("internal error: %s does not re-encode identically" % label)
    used = workspace_bytes(check)
    if used > ACTOR_MEM_BLOCK_SIZE:
        raise ModelError("%s needs 0x%X bytes of actor workspace; the game has 0x%X" %
                         (label, used, ACTOR_MEM_BLOCK_SIZE))
    return data, notes, used


def neutral_mesh(doc, blob, hi_bytes):
    """Read and route the glTF against the hi body (whose descriptor numbers geo_<n> name)."""
    hi = gpc.decode(hi_bytes)
    meshes = read_gltf_meshes(doc, blob, len(hi["textures"]["textures"]))
    places = rigid_places(hi_bytes, hi["layout"]["bones"])
    ids = [b["bone_id"] for b in hi["layout"]["bones"]]
    shared = {i for i in ids if ids.count(i) > 1}
    for mesh in meshes:
        for prim in mesh["primitives"]:
            for c in prim["corners"]:
                for b, _ in c["influences"]:
                    if b in shared:
                        raise ModelError("mesh %s is weighted to bone_%d, an id several bones of "
                                         "this skeleton share: not supported yet" % (mesh["name"], b))
    neutral = route_meshes(meshes, hi, places)
    # per-corner bone-space copies of the geo_<n> primitives for the exact-order check
    owner = {b["geometry_id"]: b["bone_id"] for b in hi["layout"]["bones"]
             if b["geometry_id"] != 0xFFFF}
    neutral["exact_space"] = {}
    for d, prims in neutral["exact"].items():
        inv, _ = places[owner[d]]
        neutral["exact_space"][d] = [
            [{"pos": eg.transform_point(inv, c["pos"]),
              "nrm": c["nrm"] and eg.transform_normal(inv, c["nrm"]),
              "uv": c["uv"]} for c in prim["corners"]] for prim in prims]
    return neutral


# =============================================================================================
# 4. disc writing
# =============================================================================================
def body_entries(cat, dol_bytes, character):
    """(hi subfile id, lo subfile id, master body id) and a refusal when another character
    shares any of them."""
    body, overlay = struct.unpack_from(">2b", dol_bytes, dol_offset(dol_bytes, ADDR_PAIRS + 2 * character))
    hi, lo = "subfile.%d" % (character * 19), "subfile.%d" % (character * 19 + 1)
    master = "master.%d" % body
    problems = []
    if overlay != -1:
        problems.append("its ARAM body is master.%d with texture overlay master.%d" % (body, overlay))
    users = [c for c in range(54) if struct.unpack_from(">b", dol_bytes, dol_offset(
        dol_bytes, ADDR_PAIRS + 2 * c))[0] == body and c != character]
    if users:
        problems.append("master.%d is also the body of characters %s" % (body, users))
    for fid in (hi, lo):
        others = sorted({r.name for r in cat.find(fid).refs} - {fid})
        if others:
            problems.append("%s is the same disc file as %s" % (fid, ", ".join(others)))
    return hi, lo, master, problems


def dol_offset(dol, address):
    """File offset of a RAM address in main.dol (text/data section table)."""
    offsets = struct.unpack_from(">18I", dol, 0)
    addresses = struct.unpack_from(">18I", dol, 0x48)
    sizes = struct.unpack_from(">18I", dol, 0x90)
    for o, a, s in zip(offsets, addresses, sizes):
        if a <= address < a + s:
            return o + address - a
    raise ModelError("address 0x%08X is not in main.dol" % address)


def plan_import(cat, dol_bytes, doc, blob, character, lo_mode="auto", log=print):
    """The new body files: ({file id: bytes}, report)."""
    hi_id, lo_id, master_id, problems = body_entries(cat, dol_bytes, character)
    if problems:
        raise ModelError("character %d shares its body with others (%s): importing into a "
                         "colour variant needs the Clone Maker's slot takeover, not supported "
                         "yet" % (character, "; ".join(problems)))
    hi_bytes = cat.data(cat.find(hi_id))
    master_bytes = cat.data(cat.find(master_id))
    if master_bytes != hi_bytes:
        raise ModelError("%s differs from %s on the input disc: not supported" % (master_id, hi_id))
    neutral = neutral_mesh(doc, blob, hi_bytes)
    report = {"character": character, "files": {}, "notes": [], "skipped": [], "warnings": []}
    hi_new, notes, used = build_body(hi_bytes, neutral, hi_id, exported=True)
    report["notes"] += ["hi: " + n for n in notes]
    report["workspace"] = {"hi": used}
    files = {hi_id: hi_new, master_id: hi_new}
    lo_bytes = cat.data(cat.find(lo_id))
    if lo_mode != "keep":
        try:
            lo_new, notes, used = build_body(lo_bytes, neutral, lo_id)
        except ModelError as e:
            if lo_mode == "same":
                raise
            lo_new = None
            report["skipped"].append("the low-detail body was kept: %s" % e)
        if lo_new is None:
            pass
        elif len(lo_new) > LO_BODY_LIMIT:
            message = ("the low-detail body would be %d bytes; the fielder buffers hold %d "
                       "(0x%X): the retail low-detail body was kept" %
                       (len(lo_new), LO_BODY_LIMIT, LO_BODY_LIMIT))
            if lo_mode == "same":
                raise ModelError(message.replace(": the retail low-detail body was kept",
                                                 " (simplify the mesh or use --lo keep)"))
            report["skipped"].append(message)
        else:
            files[lo_id] = lo_new
            report["notes"] += ["lo: " + n for n in notes]
            report["workspace"]["lo"] = used
    else:
        report["skipped"].append("--lo keep: the retail low-detail body was kept")
    for fid, data in files.items():
        old = cat.data(cat.find(fid))
        report["files"][fid] = {"old_size": len(old), "size": len(data)}
    # fn_80018024 / fn_80018270 size the body buffers from the largest track 0 / 1 file of all
    # characters: a bigger body grows every buffer. An exhibition match holds 5 hi + 10 lo
    # buffers, taken from an arena the game never checks; measured in headless Dolphin
    # (emutest exhibition_heap): 1.30-1.84 MB left at its lowest, by stadium (README)
    for track, fid in ((0, hi_id), (1, lo_id)):
        if fid not in files:
            continue
        biggest = max(cat.find("subfile.%d" % (c * 19 + track)).size for c in range(54))
        size, copies = len(files[fid]), (5, 10)[track]
        if size > biggest:
            advice = "untested"
            if track == 0:
                advice = "keep it under %d bytes (measured limit with a 512 KiB reserve)%s" % (
                    HI_BODY_HEAP_LIMIT, ": over it, a match may run out of memory and crash"
                    if size > HI_BODY_HEAP_LIMIT else "")
            report["warnings"].append(
                "%s is %d bytes, more than the largest retail track-%d body (%d): every "
                "exhibition match needs %d more bytes of memory (%d body buffers); %s" % (
                    fid, size, track, biggest, copies * (size - biggest), copies, advice))
    return files, report


def import_model(disc, gltf, character, out=None, lo_mode="auto", log=print):
    disc, out = Path(disc), (Path(out) if out else None)
    doc, blob = ia.load_gltf(gltf)
    if out is not None and out.exists():
        raise ModelError("%s already exists: choose a new folder or ISO name" % out)
    d, cat = mssb_files.open_catalog(str(disc))
    try:
        files, report = plan_import(cat, bytes(cat.disc.dol.data), doc, blob, character,
                                    lo_mode, log)
    finally:
        cat.disc.close()
    if out is None:
        return report
    for file_id, placement in write_disc(disc, files, out, log).items():
        report["files"][file_id]["placement"] = placement
    return report


def write_disc(disc, files, out, log=print):
    """Copy `disc` to `out` (new folder, or .iso) with `files` {file id: bytes} put back through
    mssb_files' replace logic (in place, or appended; the ARAM blob grows when a master entry
    outgrows its slot). Returns {file id: placement}."""
    disc, out = Path(disc), Path(out)
    placements = {}
    iso = out.suffix.lower() == ".iso"
    root = Path(tempfile.mkdtemp(prefix="mssb_model_", dir=str(out.resolve().parent))) / "disc" \
        if iso else out
    try:
        log("copying %s ..." % disc)
        if disc.is_file():
            mssb_files.cc.extract_iso(disc, root, log)
        else:
            shutil.copytree(str(disc), str(root))
        work = mssb_files.Work(root)
        orig_fst = bytes(work.disc.fst)
        for file_id, data in files.items():
            placements[file_id] = mssb_files.apply_replace(work, file_id, data)["placement"]
        work.finish()
        if iso:
            log("writing %s ..." % out)
            mssb_files.write_iso(root, out, orig_fst, base_iso=disc if disc.is_file() else None)
        _, check = mssb_files.open_catalog(str(out))
        try:
            for file_id, data in files.items():
                if check.data(check.find(file_id)) != data:
                    raise ModelError("internal error: %s does not read back from %s" % (file_id, out))
        finally:
            check.disc.close()
    finally:
        if iso:
            shutil.rmtree(str(root.parent), ignore_errors=True)
    return placements


def summary(report):
    lines = []
    for fid, f in report["files"].items():
        lines.append("%s: %d -> %d bytes%s" % (fid, f["old_size"], f["size"],
                                                ", " + f["placement"] if "placement" in f else ""))
    for k, v in report.get("workspace", {}).items():
        lines.append("%s actor workspace: 0x%X of 0x%X bytes" % (k, v, ACTOR_MEM_BLOCK_SIZE))
    lines += report["notes"] + report["skipped"] + ["warning: " + w for w in report["warnings"]]
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--disc", required=True, help="the game: extracted folder or .iso")
    parser.add_argument("--gltf", required=True, type=Path, help="the edited .gltf")
    parser.add_argument("--character", required=True, type=eg.character_id)
    parser.add_argument("--lo", choices=("auto", "same", "keep"), default="auto",
                        help="low-detail body (fielders, runners): the same mesh (same), the "
                             "retail one (keep), or the same mesh when it fits the fielder "
                             "buffers (auto, default)")
    parser.add_argument("--out", type=Path, help="new folder or .iso (omit to only report)")
    args = parser.parse_args()
    try:
        report = import_model(args.disc, args.gltf, args.character, args.out, args.lo,
                              lambda m: print(m, file=sys.stderr))
    except (ModelError, ia.ImportError_, ValueError, OSError) as e:
        parser.exit(2, "error: %s\n" % e)
    print(summary(report))
    if args.out:
        print("wrote %s" % args.out)


if __name__ == "__main__":
    main()
