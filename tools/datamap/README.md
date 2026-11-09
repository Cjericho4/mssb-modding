# mssb_files.py: list, extract and replace Mario Superstar Baseball data files

Almost everything in Mario Superstar Baseball (GameCube, USA, `GYQE01`) lives inside two big
files on the disc, `files/ZZZZ.dat` (450 MB) and `files/aaaa.dat` (the game's code modules).
They have no directory: the game finds each file through tables hard-coded in its code.
This tool knows all of those tables, so it can list every file, unpack it, and put a modified
copy back.

Requirements: Python 3.8 or newer (`py --version`). Nothing else to install. Keep the
`tools/modding` folder next to `tools/datamap`, because the tool uses its LZSS packer.

Your disc can be:
* a `.iso` file (convert `.rvz`/`.nkit` first: Dolphin, right-click the game, **Convert File**, ISO), or
* an extracted folder (Dolphin, right-click the game, **Properties**, **Filesystem**,
  right-click the disc, **Extract Entire Disc**). The folder contains `sys\` and `files\`.

The tool never writes to your input. `replace` always writes a **new** folder or ISO.
Extracted files are for your own copy of the game only. Don't share them.

## Quick start (Windows PowerShell)

```powershell
cd C:\mssb-modding\tools\datamap
$disc = "D:\Games\Mario Superstar Baseball (US).iso"

# every file: id, offset, sizes, format, what it is
py mssb_files.py list $disc
py mssb_files.py list $disc --csv files.csv          # open in Excel
py mssb_files.py list $disc --table subfile          # one table only
py mssb_files.py tables                              # what each table is and which code loads it

# details of one file: every descriptor that names it, texture list, sequences, ...
py mssb_files.py info $disc res.15

# unpack one file, or everything (about 1 GB), with manifest.json
py mssb_files.py extract $disc res.15 .\out
py mssb_files.py extract $disc all .\out_all

# put a modified file back; writes a new ISO (or a folder if --out has no .iso)
py mssb_files.py replace $disc res.15 .\out\res.15.ui.bin --out D:\Games\mssb_mod.iso
```

## Editing text (dialogue, character bios, tutorials)

The game has five text banks: `text_menu.0` (954 strings: Challenge dialogue, items),
`menu_1ff84.1` (599 strings: records, character bios), `game_284e8.0` (168 strings:
practice/tutorial), `game_common.4` (23 strings: minigames) and `text_sys.0` (11 strings).

```powershell
py mssb_files.py text-export $disc menu_1ff84.1 bios.txt
notepad bios.txt                                   # edit the text, keep the leading number + TAB
py mssb_files.py text-import bios.txt bios.bin
py mssb_files.py replace $disc menu_1ff84.1 bios.bin --out D:\Games\mssb_bios.iso
```

In the text file, `\n` is a line break, `<XX>` is a control code (colours, text box, voice:
leave them as they are or copy them) and `{XXXX}` is a glyph with no ASCII equivalent (button
icons, symbols). Letters, digits, space and `! " ' ( ) , - . ?` are supported. Strings can get
longer or shorter.

## Editing character stats, chemistry and Challenge teams

```powershell
py mssb_files.py stats-export $disc stats.json
notepad stats.json                                 # change values; delete what you don't touch
py mssb_files.py stats-import $disc stats.json --out D:\Games\mssb_stats.iso
```

`stats.json` has one entry per character (`id` 0..53, CHAR_ID order) with named fields
(`speed`, `slap_power`, `curve`, `fielding_abilities`, `captain_star`, `star_swing`, ...), its
`chemistry` with every character, and the 12 `captain_teams` (lineup 0 is the Challenge starting
team). Only keys present in your file are written, so a file with just
`{"format": "mssb-stats 1", "characters": [{"id": 0, "speed": 90}]}` is a valid mod. Typos and
out-of-range values are refused before anything is written. Field meanings, ranges and what the
game does with each value: `.agent/stats.md` in the repo. Chemistry is stored twice (A with B and
B with A): change both. The star-player bonus (+50, +20 to pitch speeds) is in `main.dol`, not in
this file. The 1..10 bars are what the menus show; no in-match reader was found.

## Inspecting character animation banks and bones (R5)

Tracks 2..18 in `subfile` are banks; body tracks 0/1 contain the skeleton. Extract first,
then use the stdlib inspector (sequence/track IDs are zero-based):

```powershell
py mssb_files.py extract $disc subfile.2 .\out_anim
py animations.py .\out_anim\subfile.2.anim --out bank.json
py animations.py .\out_anim\subfile.2.anim --sequence 2 --keyframes --out swing.json
py mssb_files.py extract $disc subfile.0 .\out_anim
py animations.py .\out_anim\subfile.0.gpc --layout --out bones.json
py audit_animations.py $disc audit.json
py -m unittest test_animations
```

The audit decodes all character banks and layouts, compares descriptor sharing and decoded-byte
hashes, verifies ARAM/disc track-15 equality, and exports all 54 characters' DOL event windows.
It takes several minutes. With --keyframes, the inspector dumps each key's **channels**
and **auxiliary** data (in/out vectors or quaternion controls and, where present, an ease pair).
For an eased segment, use the current key's ease[1] and the next key's ease[0]; the
segment_ease helper returns that pair. The inspector does not evaluate curves or write animations.
Files/JSON with key values are local game data; don't redistribute them. Extraction uses canonical alias
filenames (check the output manifest). Track purposes, binary layouts, swap requirements and
remaining Blender work: [.agent/animations.md](https://github.com/Cjericho4/mssb-dtk/blob/main/.agent/animations.md).

### Exporting a character mesh, skeleton and clip to glTF

From the repo root, export Mario's normal batting swing (track 2, sequence 2):

```powershell
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character mario --out mario_swing.gltf
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character dk --bank 2 --sequence 2 --out dk_swing.gltf
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character babymario --skeleton-only --out baby_bones.gltf
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character mario --no-mesh --out mario_markers.gltf
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character mario --textures painted_mario --out mario_painted.gltf
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character mario --all-animations --out mario_moves.gltf
py tools/datamap/export_gltf.py --disc orig/GYQE01 --character mario --all-animations --banks 2,4,15 --out mario_bat_field_extra.gltf
py tools/datamap/test_export_gltf.py
```

The self-contained glTF includes body triangles, normals and UVs from the `.gpc` geo palette
(each display list's vertex layout comes from its vertex descriptor, display state 2; every one
of the 54 characters exports),
its embedded body textures as PNGs, skin weights from its SK1, SK2 and accumulator lists,
inverse bind matrices from the full rest transforms, and every rigid display piece (a head,
a hat, a crown) as its own mesh on the same skin, placed at its bone's rest transform and
weighted 1.0 to that bone. The hands and glove are separate models in the game (sub-items,
`subitem.N`); the export attaches the two the game attaches for the first clip, as rigid pieces
`subitem_<slot>` of the wrist bones 19 and 25 with the body's textures: for a fielding or
pitching clip the glove on the non-throwing hand and a bare throwing hand, otherwise both bare
hands by batting stance, each in the hand shape (morph) of the clip's first frame. With
`--all-animations` that is the batting pair. `--no-attachments` leaves them out.
Each draw group uses its primary texture. By default it has
one animation, keyed at the bank's own key times (1 raw ANIM time unit = 1/30 s) with the
game's interpolation where glTF has it: STEP, LINEAR (rotations: slerp), and CUBICSPLINE for
Hermite and Bezier channels (Blender imports them as Bezier keys). Channels glTF cannot express
(squad rotations, eased Hermite, Euler) are sampled every half raw unit, the step the game
samples at; the Action's extras list them. `--all-animations` adds every nonempty
sequence from normal-match tracks 2 (batting), 3 (running), 4 (fielding), 5 (pitching) and
15 (extra); use `--banks` to choose other disc tracks. The Actions share the same skeleton
and have names such as `t2_s02_id77_BatterSwingBat`. Gameplay IDs and labels are
reverse-engineered annotations, not strings stored in the ANIM bank; unnamed IDs retain
their numeric `tN_sNN_idN` label. `--skeleton-only` omits the clip;
`--no-mesh` leaves out the body and puts a small marker cube on each bone instead. `--textures` reads matching `tNN_WxH.png` files from
Clone Maker's **Export Textures** folder, embedding painted PNGs where present and keeping
the other retail textures. Coordinates: every body's bind-space vertices and rest skeleton (all 54) have the
feet at Y=0, the head toward -Y and the face toward -Z, so the root bones are turned 180° about
X (a rotation, not a mirror) and the glTF stands up along +Y, facing +Z; in Blender it stands
along +Z and faces -Y (the front view). GX winds front faces clockwise, so each triangle is
written counter-clockwise, as glTF requires; the normals already point outwards.
Bones: each bone is one node (T, R, S). A bone whose scale axis an exported clip turns away
from identity keeps the exact T·R·Qs·S·Qs⁻¹ chain as four nodes (`bone_N`,
`bone_N_scale_axis`, `bone_N_scale`, `bone_N_scale_axis_inverse`), so which bones have a chain
depends on the clips exported. Blender's armature rest pose cannot hold scale; the importer
puts a node's rest scale into the pose instead. So a leaf bone's rest scale (Mario's head is
0.14) is folded into its geometry and divided out of its scale keys, and every clip keys the
rest scale of the few non-leaf bones that have one (Donkey Kong, the Shy Guys, Toadsworth and
the Magikoopas), so any Action poses the whole body even after **Pose > Clear Transform**.
What is lost: on those non-leaf bones Blender's own rest pose (**Rest Position**, or a cleared
pose with no Action) shows the parts they move unscaled. Extra TEV texture stages
and transparency are simplified: the primary stage supplies the base colour, and the existing
Clone Maker RGB decoder paints transparent retail texels over a checkerboard; painted PNGs
keep their original alpha. Bat/glove, gameplay
event timing and blend transitions remain to be done. The
animation exporter matches tracks to bones by bone ID; tracks without a
matching bone are omitted. Exports contain local retail animation and mesh data: do not commit
or redistribute them.

**Playing another animation in Blender.** The importer stores every animation as an NLA track
but plays only the first (`t2_s00_id75_BatterIdle`). To switch: select the skeleton, enter Pose
Mode, set a Dope Sheet panel to **Action Editor**, click the browse icon left of the action name
and pick one. Or, in the **Nonlinear Animation** editor, click a track's star to solo it. The
normal swing (`t2_s02_id77_BatterSwingBat`) is only 6 frames, so set the timeline end to 6 or
step through it.

## Voices, announcer, sound effects and music

Every voice line, sound effect and announcer call is a sample inside one of 48 sound groups
(`sound.0` .. `sound.47`). Character voices are `sound.5` .. `sound.36` (Mario is `sound.5`; the
first command lists which is which), the announcer's name calls are in `sound.37`.

```powershell
py mssb_files.py sound-list $disc                    # the 48 groups: what each one is
py mssb_files.py sound-list $disc sound.5            # Mario: 13 voice lines, which sample each plays

# export, edit, put back (only WAVs you changed are re-encoded)
py mssb_files.py sound-export $disc sound.5 .\mario_voice      # smp_XXXX.wav + manifest.json
#   edit or replace a WAV in Audacity etc.; keep the file name. Mono or stereo, any rate, 8/16/24/32-bit.
py mssb_files.py sound-import $disc sound.5 .\mario_voice --out D:\Games\mssb_voice.iso

# give every Toad (all colours) Mario's voice; lossless, one command
py mssb_files.py voice-swap $disc Toad Mario --out D:\Games\mssb_toad_mario.iso

# music: the stadium themes etc. are snd\my_snd_h\*.adp; export them to WAV
py mssb_files.py music-export $disc mario_01_h .\music      # or 'all'
```

* `manifest.json` says which SFX (and for voices which line: 0 = happy, 10 = hurt, ...) uses each
  sample. Several lines can share one sample.
* Re-encoding is DSP-ADPCM, like the game (about 40 dB SNR). Keep replacements about as long as
  the originals: all 18 players' voice banks are loaded into sound memory at match start.
* `voice-swap <target> <voice>` takes a character name (`BlueToad`, `Mario`), a charID or a voice
  name (`Toad`). It changes the voice of every character that shares the target's voice bank
  (colour variants, and clones made with `clone_character.py --ui source` of that character).
* The menu has its own copies of some captains' clips (`sound.38`); change them there too.
* Music: replace the `.adp` in an extracted disc folder (Dolphin rebuilds the file table); any
  length works. The tools can export but not yet encode `.adp` (use a DTK/ADP encoder).
* Details and what is still unknown: `.agent/sounds.md`.

## Writing character models and animation banks back (round trip)

`gpc.py` decodes a body (`subfile.(c*19+0/1)`, `master.0..32`) or hand/glove (`subitem.N`,
ARAM `master.54..`) into plain JSON-compatible data and encodes it again;
`animations.write_bank` does the same for an ANIM bank parsed with
`animations.parse_bank(data, keyframes=True)`. The encoders rebuild every table, offset, display
list, vertex array, skin list and morph work buffer from the decoded data, and reproduce all
1,195 retail character files byte for byte. This is the base for importing edited models
(issue #23, `import_model.py` below).

```powershell
py mssb_files.py extract $disc subfile.0 .\out
py gpc.py check .\out\subfile.0.gpc                   # decode, re-encode, compare
py gpc.py decode .\out\subfile.0.gpc mario.json       # bones, vertices, display lists, skin, morphs
py gpc.py encode mario.json mario.gpc                 # back to the game's format
py gpc.py rebuild-disc $disc D:\Games\roundtrip.iso   # every character file re-encoded and put back
```

Kept as stored rather than derived (Phase 2 has to supply or recompute them): texture pixels,
palettes and header bytes; bone rest poses; each geometry descriptor's bounding box (the
converter computed it from unquantized vertices, so it is slightly larger than the stored
vertices); colour arrays; display-state settings; the zero blocks that follow some skin
source copies (`source_extra`); morph shapes; event scripts. The skin's bzero range (vertices
only accumulator lists write, zeroed before they add) and cache-flush list (lines of the other
accumulator vertices) are kept when they cover those vertices' bytes (a byte test, so six retail bodies whose
range leaves the last vertex's tail line uncleared still round-trip), and recomputed to whole cache lines or extended otherwise; a range that would clear a line of
SK1/SK2 output is refused. The converter's exact flush order (with repeats) is not understood. Two stale converter pointers (the layout's palette-name offset and each descriptor's
texture-palette-name offset) are recomputed with the converter's own miscounts. A bank's pool
layout (`pool_segments`: which sequences were converted together, shared or per-key payload
pools, pool order) is read from the file. Repacked files are smaller than retail (tighter LZSS),
so they always fit in place but are not the retail packed bytes. The JSON is your game's data:
don't share it.

**Importing edited animations.** `import_anim.py` takes a glTF written by `export_gltf.py`
whose Actions you edited (in Blender, or by script) and writes them back into the character's
animation banks, on the same skeleton. Each Action goes to the bank sequence its name starts
with (`t15_s00_id105` = track 15, sequence 0; Blender's `.001` suffixes are fine):

```powershell
py tools/datamap/import_anim.py --disc $disc --gltf bowserjr_edited.gltf --character bowserjr --out D:\Games\mssb_anim.iso
py tools/datamap/import_anim.py --disc $disc --gltf bowserjr_edited.gltf --character bowserjr     # report only
py tools/datamap/import_anim.py ... --actions t15_s00_id105                                       # only this Action
py tools/datamap/test_import_anim.py
```

Only bone tracks whose motion differs from the bank are rewritten, so unedited Actions (and an
unedited export) leave the bank byte-identical. A rewritten track is keyed at the glTF's own key
times (raw ANIM time = seconds × 30) when every channel of that bone is STEP or LINEAR, and every
0.5 raw units (one game update) otherwise; translation and scale are written linear, rotations
as slerp, with consecutive keys made to share a hemisphere (the game's slerp never takes the
short way by itself). Values keep the track's quantization when they lie on its grid, else the
finest 16-bit format that holds them. The Action's last key sets the sequence's length: stretch
the Action and the game plays it slower. Track 15 is written to both of its copies (disc and
ARAM). glTF Separate (.gltf + .bin) and embedded .gltf both work; .glb does not. Bone nodes
must keep their `bone_<id>` names, the rest pose must stay the game's (no Edit Mode changes;
bones that a tool only re-orients are converted back), and mesh edits are ignored. A bank file
shared by several characters (colour variants) changes for all of them; the tool says so.
Blender steps: [BLENDER_EXPORT.md](BLENDER_EXPORT.md#put-an-edited-animation-back-into-the-game).

**Importing a model.** `import_model.py` takes a glTF written by `export_gltf.py` whose mesh you
edited (moved, added or deleted vertices, new triangles, new weights, new UVs) and writes it
into the disc as that character's body, on the same skeleton. Gameplay, animations, hands and
gloves, textures and every table stay the character's:

```powershell
py tools/datamap/export_gltf.py --disc $disc --character mario --out mario.gltf
# ... edit the mesh in Blender (BLENDER_EXPORT.md), export as mario_edited.gltf ...
py tools/datamap/import_model.py --disc $disc --gltf mario_edited.gltf --character mario --out D:\Games\mssb_model.iso
py tools/datamap/import_model.py --disc $disc --gltf mario_edited.gltf --character mario     # report only
py tools/datamap/import_model.py ... --lo keep        # leave the fielders' low-detail body alone
py tools/datamap/test_import_model.py
```

It writes the hi-detail body (disc `subfile.(c*19)` and its ARAM copy `master.N`, which batters
and menus show) and, when it fits, the low-detail body fielders and runners use
(`subfile.(c*19+1)`; `--lo auto`, the default). Each is built on that file's own layout, so the
texture archive, texture ids and the ARAM texture overlay stay valid. Mesh objects named
`geo_<n>` go to descriptor n of the body (Mario: `geo_0` the skinned body, `geo_1` the head,
a rigid piece of bone 70); other objects are split per triangle (faces hung 1.0 on a bone that
draws a rigid piece go to that piece, the rest to the skin). Hands and gloves (`subitem_*`) are
separate files and are ignored. Materials must stay `texture_NN` (UVs map onto the body's
existing textures; new textures: Clone Maker). The importer lays out the skin itself: one SK1
list per bone, one SK2 list per bone pair (weights out of 256), accumulators for a third bone
and for groups of one or two vertices, every list on its own 32-byte cache line, as retail.
Display lists take retail's shape (loose triangles, quads, then triangle strips and fans,
each list opening with the template's register writes for its texture): triangles are joined
in the order they come, so an unedited export gets retail's display lists back (up to vertex
numbering; Mario's body comes out 160 bytes smaller than retail, some bodies a few hundred
bytes larger from the importer's own skin layout); what that leaves loose is stripped greedily. Skin
weights and normals of an unedited export come back as retail's bytes (weights that are whole
bytes out of 256, 255 or 257, the totals retail uses; a normal pointing exactly along one of
the template body's normals takes that raw value, others are truncated as the converter did).

The face shapes (the body's morph block) survive only while the head keeps the export's
vertex order (moving or scaling vertices keeps it; Blender 5.0 kept it for Mario's head); any change of the
head's vertex or face count drops them and the face no longer changes expression (several
retail bodies have none). Refused with a message: a body bigger than the game's per-actor
workspace (0x86A0 bytes; Mario uses 0x5260, and only bones and drawn pieces count, not
vertices), skin lists over the runtime's locked-cache limits, a rigid piece left without
faces, a character whose body is shared with colour variants (Toads, Shy Guys, Piantas,
Koopas, ...; that needs Clone Maker's slot takeover), and a mesh weighted to a bone id several
bones share (Luigi, Toadette and Toadsworth use id 65535 more than once). A low-detail body over 0x12C40 bytes
(the fixed fielder buffers) is not written: the retail one stays and the report says so. A body
bigger than the largest retail one (153,396 bytes hi, 81,536 lo) works in practice batting and
pitching, but every body buffer grows with it, and an exhibition match holds five hi-body buffers
(sized by the largest hi body of all 54 characters, whoever plays) in memory the game never
checks: measured in headless Dolphin, retail leaves 1.30 MB (Peach Garden) to 1.84 MB (DK
Jungle) free at the lowest point of a match, and each byte of the largest hi body over 153,408
costs 5 (a 286,976-byte Mario: 667,840 bytes less, as predicted). **Keep the largest hi body
under 300,000 bytes** (unpacked; the import report prints the size): that keeps a 512 KiB reserve
for what was not measured (Bowser Castle, later innings, other modes). The report warns above
153,396 and says when a body is over 300,000. Checked in headless Dolphin
(practice batting and pitching): an unchanged export of Mario renders exactly like retail (0
differing frames in the stance and swing windows), a 1.5x head, a decimated
body with a subdivided head, and a blocky test figure (`make_test_figure.py`) all boot, load
and animate. The glTF and the disc hold your game's data: don't share them.

**Checking a disc in Dolphin.** `tools/emutest/emutest.py` (needs Docker; on Windows, Docker
Desktop) plays a scripted input movie in headless Dolphin (Debian's Dolphin 2503 pinned, OpenGL
on Mesa llvmpipe, single core, fresh memory card) on your disc and on the retail disc, and
compares what the game does: menu checkpoints, the model-load breakpoints, every frame of a
capture window and, read from the game's memory at each frame, every bone matrix of the
character (checked against the bank written on the disc and against the exported glTF). Tier 1
plays to the Minigames character select, whose 3D preview is built from the ARAM body and the
track-15 bank:

```powershell
py tools\emutest\emutest.py run --disc D:\Games\roundtrip.iso --reference $disc
```

It prints PASS, FAIL (with a named class such as DESYNC, CRASH, FRAME_MISMATCH,
ANIM_TRACK_DROPPED), INCONCLUSIVE (a check could not judge enough to decide), INVALID (the retail golden is not reproducible or a canary did not fail as
expected, or the cached golden changed) or UNLOCKED (a file that defines the checks differs
from `tools/emutest/LOCK.json`).
The first run builds the image and the retail golden (about 5 minutes); later runs take about
90 seconds. Reports, frames and logs go to `.scratch/emutest/runs/<run id>/`. Details, the
other commands (`goto`, `audit`, `replay`, `compare`) and the Windows hand check:
`tools/emutest/WINDOWS.md`. To change what the test checks: edit, run, `emutest.py lock`, commit
LOCK.json alone as a "relock:" commit that says why.

What this proves today: Phase 1 puts back files whose unpacked bytes are identical to retail,
so the disc check exercises repacking and placement (descriptors, LZSS, the ARAM blob, ISO
writing), not the model codec; the codec itself is proven by the byte-exact round trip. A
`gpc.py rebuild-disc` disc passes every check. It becomes a codec check once edited models
(Phase 2) are put back.

## How replace works

1. The new file is packed the same way as the old one (LZSS 11/4 for almost everything; stored
   files stay stored).
2. If it fits the old slot, it's written in place. Otherwise it's appended to the end of
   `ZZZZ.dat`. With `--reuse-gaps` it goes into the ~190 MB of `ZZZZ.dat` that no table
   references instead, so the ISO keeps its retail size. Use that if the larger ISO is a problem
   on your loader.
3. **Every** descriptor that names the file is updated. The common UI files, for example, have up
   to 8 copies across `main.dol`, `game.rel` and `challenge.rel`. When a REL changes, it's re-packed
   into `aaaa.dat` (this takes 15 to 40 seconds).
4. For files inside the ARAM blob (`master.*`: character bodies, texture overlays, track-15 ANIM banks),
   the blob is moved to the end of `ZZZZ.dat` when a member grows. The blob descriptor and the
   hard-coded ARAM allocation size in `main.dol` are updated too.
5. `sys\fst.bin` sizes are updated. For an ISO, a file that grew is moved past the last file.
6. The output is re-read and checked. The replaced file must decode to your file, every other
   file must be byte-identical, and the only changed bytes in `main.dol` and the RELs may be the
   descriptor rows the tool rewrote.

`replace` works on files inside `ZZZZ.dat` and `aaaa.dat` (everything `list` shows without
`--fst`). The FST files (`snd\my_snd_h\*.adp` music, `opening.bnr`) are listed with `--fst` and
copied by `extract --fst`, but the tool doesn't replace them. To change music, swap the `.adp` in
an extracted folder (Dolphin rebuilds the FST from the folder).

Size limits to keep in mind: the ARAM blob lives in 16 MB of ARAM (retail 4.9 MB). A texture
overlay (`master.33` to `master.53`) must stay exactly the size of the body texture archive it
overwrites.

## Tests

```powershell
py test_mssb_files.py                      # synthetic disc (no game data) + quick real-disc checks
$env:MSSB_DISC = "D:\Games\Mario Superstar Baseball (US).iso"
$env:MSSB_SLOW = "1"; py test_mssb_files.py RealDisc   # decompress every file, real replace round trip
py test_model_roundtrip.py                 # every character model and bank re-encodes identically (1 min)
py test_import_model.py                    # model import ($env:BLENDER builds the test figure too;
                                           # $env:MSSB_SLOW = "1" round-trips every character, 1 min)
$env:MSSB_SLOW = "1"; py test_model_roundtrip.py      # ... and put back into a copy of the disc
```

`MSSB_SLOW` round trips repack about 200 MB; build `tools\modding\lzss.c` first (see
`tools/modding/test_lzss.py`) or they take a long time in pure Python.

The full map of the data, with every table, format and loader, is in `.agent/data_map.md`.
