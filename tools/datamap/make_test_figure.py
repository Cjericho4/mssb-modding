# Build a blocky test figure on a character's own skeleton, for checking import_model.py.
#
#   blender --background --factory-startup --python tools/datamap/make_test_figure.py -- IN.gltf OUT.gltf
#
# IN.gltf is a character exported by export_gltf.py. The script imports it, replaces its mesh with
# one box per major bone (a bone that owns enough of the original vertices: head, torso, upper and
# lower arms and legs, ...), each box fitted to those vertices in the bone's own frame and weighted
# 1.0 to its bone (all SK1 in the game's skin), then exports with BLENDER_EXPORT.md's settings.
# Each box takes its bone's most used material and samples one spot of that texture (a tiny UV
# square at the median UV of the bone's original vertices), so it is a plain colour: red cap,
# blue overalls, and so on. The box on a bone that draws a rigid piece (Mario's head, bone 70)
# is named geo_<that descriptor> so the importer puts it there.
#
# The output is built from the game's skeleton and textures: keep it to yourself, like the export.
import statistics
import sys

import bpy
from mathutils import Vector

MIN_VERTICES = 12    # bones owning fewer original vertices get no box
SHRINK = 0.85        # boxes slightly smaller than the vertices they cover
UV_SPOT = 0.004      # side of the UV square each box samples


def texture_image(mat):
    """The image a glTF-imported material's base colour samples, or None."""
    if mat is None or not mat.use_nodes:
        return None
    for node in mat.node_tree.nodes:
        if node.type == "TEX_IMAGE" and node.image is not None:
            return node.image
    return None


def dominant_colour(items):
    """(u, v, material) of a spot showing the most common colour among a bone's vertices (so a
    head gets its cap, not a stray eye), else the median UV of the most used material."""
    mats = [m for _, _, m in items if m is not None]
    mat = max(set(mats), key=mats.count) if mats else None
    mine = [(uv, m) for _, uv, m in items if m is mat]
    image = texture_image(mat)
    if image is not None and image.size[0]:
        w, h = image.size
        pixels = image.pixels[:]
        votes = {}
        for uv, _ in mine:
            x = min(w - 1, max(0, int((uv[0] % 1.0) * w)))
            y = min(h - 1, max(0, int((uv[1] % 1.0) * h)))
            rgb = tuple(int(pixels[4 * (y * w + x) + c] * 4) for c in range(3))
            votes.setdefault(rgb, []).append(uv)
        best = max(votes.values(), key=len)
        return statistics.median(u for u, _ in best), statistics.median(v for _, v in best), mat
    return (statistics.median(uv[0] for uv, _ in mine),
            statistics.median(uv[1] for uv, _ in mine), mat)


def main():
    args = sys.argv[sys.argv.index("--") + 1:]
    src, dst = args[0], args[1]
    scene = bpy.context.scene
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    scene.render.fps = 60
    bpy.ops.import_scene.gltf(filepath=src)
    arm = next(o for o in scene.objects if o.type == "ARMATURE")
    meshes = [o for o in scene.objects if o.type == "MESH"]

    # which glTF mesh name (geo_<n>) is a rigid piece of which bone: every vertex on one group
    rigid_name = {}
    owned = {}       # bone name -> [(armature-space position, uv, material)]
    for ob in meshes:
        if ob.name.startswith("subitem_") or ob.name.startswith("bone"):
            continue
        groups = {g.index: g.name for g in ob.vertex_groups}
        uv_layer = ob.data.uv_layers.active
        corner_uv = {}
        corner_mat = {}
        for poly in ob.data.polygons:
            for li in poly.loop_indices:
                v = ob.data.loops[li].vertex_index
                corner_uv.setdefault(v, tuple(uv_layer.data[li].uv) if uv_layer else (0.0, 0.0))
                corner_mat.setdefault(v, poly.material_index)
        bones_seen = set()
        for v in ob.data.vertices:
            if not v.groups:
                continue
            g = max(v.groups, key=lambda x: x.weight)
            bone = groups[g.group]
            bones_seen.add(bone)
            mat = ob.material_slots[corner_mat.get(v.index, 0)].material if ob.material_slots else None
            owned.setdefault(bone, []).append((ob.matrix_world @ v.co, corner_uv.get(v.index, (0, 0)), mat))
        if len(bones_seen) == 1 and ob.name.split(".")[0] != "geo_0":
            rigid_name[bones_seen.pop()] = ob.name.split(".")[0]
    materials = {}
    for ob in meshes:
        bpy.data.objects.remove(ob)

    boxes = []
    to_arm = arm.matrix_world.inverted()
    for bone_name, items in sorted(owned.items()):
        if len(items) < MIN_VERTICES or bone_name not in arm.data.bones:
            continue
        bone = arm.data.bones[bone_name]
        frame = arm.matrix_world @ bone.matrix_local   # bone space -> world
        inv = frame.inverted()
        local = [inv @ p for p, _, _ in items]
        lo = Vector([min(p[i] for p in local) for i in range(3)])
        hi = Vector([max(p[i] for p in local) for i in range(3)])
        centre, half = (lo + hi) / 2, (hi - lo) / 2 * SHRINK
        for i in range(3):
            half[i] = max(half[i], 0.01)
        corners = [frame @ (centre + Vector((sx * half[0], sy * half[1], sz * half[2])))
                   for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
        u, v, mat = dominant_colour(items)
        boxes.append((bone_name, corners, (u, v), mat))

    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    rigid = []
    skin_parts = []
    for bone_name, corners, uv, mat in boxes:
        (rigid if bone_name in rigid_name else skin_parts).append((bone_name, corners, uv, mat))

    def build(name, parts):
        verts, polys, uvs, mats, weights = [], [], [], [], []
        slots = []
        for bone_name, corners, (u, v), mat in parts:
            base = len(verts)
            verts += [to_arm @ c for c in corners]
            if mat not in slots:
                slots.append(mat)
            for f in faces:
                polys.append(tuple(base + i for i in f))
                uvs.append([(u, v), (u + UV_SPOT, v), (u + UV_SPOT, v + UV_SPOT), (u, v + UV_SPOT)])
                mats.append(slots.index(mat))
            weights.append((bone_name, range(base, base + 8)))
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([tuple(p) for p in verts], [], polys)
        layer = mesh.uv_layers.new(name="UVMap")
        for poly, quad in zip(mesh.polygons, uvs):
            for li, uv in zip(poly.loop_indices, quad):
                layer.data[li].uv = uv
        for m in slots:
            mesh.materials.append(m)
        for poly, m in zip(mesh.polygons, mats):
            poly.material_index = m
            poly.use_smooth = False
        ob = bpy.data.objects.new(name, mesh)
        scene.collection.objects.link(ob)
        ob.parent = arm
        for bone_name, indices in weights:
            group = ob.vertex_groups.new(name=bone_name)
            group.add(list(indices), 1.0, "REPLACE")
        mod = ob.modifiers.new("Armature", "ARMATURE")
        mod.object = arm
        return ob

    build("test_figure", skin_parts)
    for bone_name, corners, uv, mat in rigid:
        build(rigid_name[bone_name], [(bone_name, corners, uv, mat)])
    print("test figure: %d boxes (%s), rigid pieces %s" % (
        len(boxes), ", ".join(b for b, _, _, _ in boxes), sorted(rigid_name.values())))
    bpy.ops.export_scene.gltf(
        filepath=dst, export_format="GLTF_SEPARATE", export_extras=True, export_yup=True,
        export_rest_position_armature=True, export_def_bones=False, export_animations=True,
        export_animation_mode="ACTIONS", export_force_sampling=True, export_frame_step=1,
        export_anim_single_armature=True)


main()
