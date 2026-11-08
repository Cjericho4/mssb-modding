# FPS=60 blender --background --factory-startup --python blender_roundtrip.py -- IN.gltf OUT.gltf [ACTION_PREFIX BONE DEGREES]
# What a user does per BLENDER_EXPORT.md: 30 fps scene, default glTF import, optional pose edit, export.
import math
import sys

import bpy
from mathutils import Quaternion

args = sys.argv[sys.argv.index("--") + 1:]
src, dst = args[0], args[1]
scene = bpy.context.scene
for ob in list(bpy.data.objects):
    bpy.data.objects.remove(ob)
scene.render.fps = int(__import__("os").environ.get("FPS", "30"))
scene.render.fps_base = 1.0
bpy.ops.import_scene.gltf(filepath=src)
arm = next(o for o in scene.objects if o.type == "ARMATURE")
print("actions:", len(bpy.data.actions), [a.name for a in bpy.data.actions][:4])

if len(args) > 2:
    prefix, bone, deg = args[2], args[3], float(args[4])
    act = next(a for a in bpy.data.actions if a.name.startswith(prefix))
    ad = arm.animation_data or arm.animation_data_create()
    ad.action = act
    if hasattr(ad, "action_suggested_slot") and not ad.action_slot and act.slots:
        ad.action_slot = act.slots[0]
    pb = arm.pose.bones[bone]
    pb.rotation_mode = "QUATERNION"
    lo, hi = (int(round(x)) for x in act.frame_range)
    q = Quaternion((1, 0, 0), math.radians(deg))
    frames = list(range(lo, hi + 1))
    before = []
    for f in frames:  # read every frame first: new keys would change later evaluations
        scene.frame_set(f)
        before.append(pb.rotation_quaternion.copy())
    for f, r in zip(frames, before):  # a user rotating the arm and keying every frame
        pb.rotation_quaternion = r @ q
        pb.keyframe_insert("rotation_quaternion", frame=f)
    print("edited", act.name, bone, "frames", lo, hi)

bpy.ops.export_scene.gltf(
    filepath=dst, export_format="GLTF_SEPARATE", export_extras=True, export_yup=True,
    export_rest_position_armature=True, export_def_bones=False, export_animations=True,
    export_animation_mode="ACTIONS", export_force_sampling=True, export_frame_step=1,
    export_anim_single_armature=True)
print("exported", dst)
