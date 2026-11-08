# MSSB Blender exporter

Exports a Mario Superstar Baseball character from **your own copy of the game** to a `.gltf` file
that Blender opens: the textured body, its skeleton and its animations.

**Using the Clone Maker app (0.3.0-beta or newer)?** Its **Export 3D Model** button does the
same without Python ([guide](https://github.com/Cjericho4/mssb-modding/blob/main/tools/clonemaker/README.md#open-a-character-in-blender)).
This script is for Linux, and for the extra options (one clip, other animation banks, the
skeleton only). It is no longer attached to releases as a zip (the last one was 0.4.0-beta):
run it from a copy of this repository.

## What you need

- **Python 3** ([python.org](https://www.python.org/downloads/); on Windows tick "Add python.exe to PATH").
- Your game as an `.iso`, or an extracted game folder.
- Blender 3.6 or newer.

## Export a character

Get a copy of this repository (**Code > Download ZIP** on GitHub, then unzip it), open a terminal
in its top folder (on Windows: right-click the folder, **Open in Terminal**) and run, with your own
game path:

```powershell
py tools/datamap/export_gltf.py --disc "C:\Games\MSSB.iso" --character mario --all-animations --out mario.gltf
```

On Mac or Linux use `python3` instead of `py`. Use any character name, e.g. `dk`, `peach`,
`babymario`, `kingboo`. Without `--all-animations` you get only the normal swing.

## Open it in Blender

1. In a new scene set **Output Properties > Format > Frame Rate** to **60** (Custom, if 60 isn't
   listed) *before* importing: one Blender frame is then one game frame. Then **File > Import >
   glTF 2.0**, pick `mario.gltf`.
2. Blender plays only the first animation (`t2_s00_id75_BatterIdle`). To pick another: select the
   skeleton, enter **Pose Mode**, set a Dope Sheet panel to **Action Editor**, click the browse
   icon left of the action name and choose one. Names start with `t2` (batting), `t3` (running),
   `t4` (fielding), `t5` (pitching) or `t15` (extras).
3. The normal swing (`t2_s02_id77_BatterSwingBat`) is only 12 frames: set the timeline end to 12
   or step through it with the arrow keys.

The exported file contains the game's models and textures: keep it to yourself, don't share it.
More options: [the full exporter guide](https://github.com/Cjericho4/mssb-modding/blob/main/tools/datamap/README.md#exporting-a-character-mesh-skeleton-and-clip-to-gltf).

## Put an edited animation back into the game

`import_anim.py` writes the Actions you changed back into the game's animation banks (same
skeleton; mesh changes are ignored). The quickest check is the 3D figure on the **Minigames**
character select, which plays Bowser Jr.'s Action `t15_s00_id105`:

1. **Export** just that Action:
   `py tools/datamap/export_gltf.py --disc "C:\Games\MSSB.iso" --character bowserjr --bank 15 --sequence 0 --out bowserjr.gltf`
2. **Edit in Blender.** In a new scene set **Output Properties > Format > Frame Rate** to **60**
   *before* importing (one frame is then one game frame; at 30 or 24 fps Blender drops the
   in-between frames and fast moves come back wrong), then **File > Import >
   glTF 2.0** with the default options. Select the skeleton, enter **Pose Mode**, click the
   bone `bone_23` (an upper arm; the Outliner lists the bones by name). On frame 0 rotate it
   (e.g. **R X 45**, Enter) and press **I** to key it; do the same on frame 56 (the last frame)
   so the loop closes. (Two keys, so the arm eases in and out of the pose; any edit works.)
   Don't move bones in Edit Mode or rename them.
3. **Export from Blender:** **File > Export > glTF 2.0**, with:
   * **Format:** glTF Separate (.gltf + .bin) (glTF Embedded works too; .glb does not)
   * **Include:** nothing under *Limit to* ticked; *Custom Properties* ticked
   * **Transform:** *+Y Up* ticked
   * **Data > Armature:** *Use Rest Position Armature* ticked, *Export Deformation Bones Only*
     **un**ticked
   * **Animation:** ticked; *Animation Mode* **Actions**; *Always Sample Animations* ticked
     (sampling rate 1); *Export all Armature Actions* ticked

   Save as `bowserjr_edited.gltf` (keep the `.bin` next to it).
4. **Import into a new ISO:**
   `py tools/datamap/import_anim.py --disc "C:\Games\MSSB.iso" --gltf bowserjr_edited.gltf --character bowserjr --out "C:\Games\MSSB_anim.iso"`
   It lists the bone tracks it rewrote (bone 23 at least; bones whose Blender curve differs
   slightly from the game's are rewritten too, which is harmless) and the bank files it wrote.
5. **Play it** in Dolphin: start `MSSB_anim.iso`, **Main menu > Minigames > Bob-omb Derby**; the
   character select opens on Bowser Jr., whose figure now moves the arm as you posed it
   (compare with your original ISO). The figure is mirrored, so it may be the arm on the other
   side.

Any other Action works the same way (`t2_s02_id77_BatterSwingBat` is the normal swing, seen at
bat in a match); with `--all-animations` exports, only the Actions you changed are rewritten.
Making an Action longer or shorter (move its last keys) changes how long the game plays it.
This route has been checked in Blender 5.0 with these settings: an unedited import and export
comes back with no bank changed, and an edited swing plays in the game as posed. If the importer
refuses the file, the message says what to change.

The game keeps copies of many animations in several tracks: practice batting plays `t10` where
a match plays `t2`, practice pitching plays `t18` instead of `t5`, and Bowser Jr.'s `t15_s00`
is also `t7_s00` and `t16_s00`. When the copy in your game is identical to the one you edited,
the importer writes your edit there too, so it shows in every mode, and lists it ("also written
to t2_s02 (identical copy in the input disc)"). Add `--no-mirror` to write only the Actions'
own tracks. If your glTF has edited Actions for two copies, each is imported as you made it
(with a warning when they differ).

## Put an edited body into the game

`import_model.py` writes an edited mesh back as the character's body, on the same skeleton
(the animations, hands, gloves and textures stay the game's). The quickest check is practice
batting, where the batter is the hi-detail body:

1. **Export** the character (one Action is enough):
   `py tools/datamap/export_gltf.py --disc "C:\Games\MSSB.iso" --character mario --out mario.gltf`
2. **Edit in Blender.** Import as above (60 fps scene, default options). The body is the object
   `geo_0` (skinned to the armature); a character's rigid pieces are separate objects (Mario's
   head is `geo_1`, drawn by bone 70). Select one, **Tab** into Edit Mode and change it: move or
   scale vertices (e.g. select all of `geo_1`, **S 1.5**), add or delete faces, subdivide. Keep
   every vertex weighted (new vertices take weights from their neighbours; check the Vertex
   Groups panel, the groups are named `bone_<id>`), keep the materials `texture_NN` (paint UVs
   onto the existing textures), and don't touch the armature in Edit Mode. You can also join
   new objects: parent them to the armature with **Ctrl P > With Automatic Weights** (or
   assign groups by hand); faces weighted 1.0 to bone 70 go to the head piece, the rest to the
   skinned body. `subitem_*` objects (hands, gloves) are ignored.
3. **Export from Blender** with the settings of the animation section above (glTF Separate,
   +Y Up, Use Rest Position Armature, Deformation Bones Only unticked); animations may stay
   ticked, they are ignored. Save as `mario_edited.gltf`.
4. **Import into a new ISO:**
   `py tools/datamap/import_model.py --disc "C:\Games\MSSB.iso" --gltf mario_edited.gltf --character mario --out "C:\Games\MSSB_model.iso"`
   It lists the files it wrote with their sizes, the actor workspace used, and what it had to
   leave out (the face shapes when the head's vertex count changed; the low-detail body when
   it is too big for the fielder buffers: then fielders keep the old body).
5. **Play it** in Dolphin: **Practice > Free Play > Free Batting**, pick the character: the
   batter shows your mesh and swings with the game's animations.

Keep the body near the retail size (Mario's hi body is about 120 KB; the importer warns above
153 KB): a much heavier mesh works in practice modes but grows every body buffer in a match.
To try the pipeline without modelling, `make_test_figure.py` (a Blender script; see its
header) builds a blocky figure of one box per bone on the exported skeleton:
`blender --background --factory-startup --python tools/datamap/make_test_figure.py -- mario.gltf figure.gltf`
