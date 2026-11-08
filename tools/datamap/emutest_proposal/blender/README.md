# Proposal: real Blender round trip (Blender 5.0, headless)

Blender is on the server: `~/.local/opt/blender-5.0.0-linux-x64/blender`.
`blender_roundtrip.py` does what BLENDER_EXPORT.md tells a user to do: new scene at `FPS`
(default 30), default glTF import, optionally +DEGREES about local X on one bone on every frame
of one Action, then export with the guide's settings (Separate, extras, +Y up, rest position,
all bones, Actions, Always Sample at step 1).

## Findings (Mario, track 10, 30 Actions, retail GYQE01)

| export | Blender fps | importer on Blender's file, nothing edited |
|---|---|---|
| exact curves (old default) | 30 | 296 tracks re-encoded; up to 1.2 (quaternion) on fast bones 16/19, all at half-unit times |
| exact curves | 60 | 81 tracks; rotations below 4e-4, translation up to 0.07 at t=0.5 (bone 4) |
| keyed every step (new default) | 60 | **no bank changed** |

Causes: at 30 fps a Blender frame is one raw unit, but the game steps every half unit, so
Blender's sampled export drops every other game frame. Blender's glTF import also ignores
CUBICSPLINE tangents (it sets AUTO Bezier handles; flat at the first key), which changes Hermite
translations. Fix (committed): export_gltf keys every non-STEP channel every 0.5 raw units by
default (`--exact-curves` for the old output), and the guide says 60 fps.

## Dolphin (practice_batting, harness copy with the P4 proposal + `pose_rest_channels.patch`)

Blender edit: `t10_s02` (swing) bone_23 +30°, 60 fps, new export → `import_anim` rewrote only
bone 23 (subfile.10 in place). Run `20261108_122531_run_practice_batting_0689`:
bones.source.S3 **PASS 9.37e-5** against Blender's glTF, bones.bank PASS, S2 (stance) all PASS,
frames.S3 / bones.golden.S3 FAIL as expected for an edit (12 of 28 frames), canaries ok.

## Harness fix: `pose_rest_channels.patch` (tools/emutest/pose.py)

Without it bones.source fails on Blender files (2.36 at bone 46, even on the unedited stance):
Always Sample keys every bone, including bones the game does not animate, and the oracle took
any keyed bone as animated. The patch ignores a non-CUBICSPLINE channel whose every value equals
the node's own TRS (the importer's `constant_rest` rule). Install with the other proposals:

```
git apply tools/datamap/emutest_proposal/blender/pose_rest_channels.patch
python3 tools/emutest/emutest.py lock
```

Not done: G3 still models a 30 fps resample (step 1); with the new guide it should be step 0.5.
