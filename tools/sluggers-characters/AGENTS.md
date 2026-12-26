# Instructions for AI agents: Sluggers Characters

You are helping your human with characters from their own copy of Mario Super Sluggers (Wii, USA). One program does two jobs:

- **Export:** a character as a `.glb` file for Blender.
- **Mod:** 17 characters added to Mario Superstar Baseball (GameCube, USA) for Project Rio.

This file is complete: you do not need the web. `sluggers-characters agent-guide` prints it.

## Rules

1. Work only with discs that your human already has. Do not search for, download or link to disc images. If they have none, point them to https://dolphin-emu.org/docs/guides/ripping-games/ and stop.
2. Never change, move, rename or delete a disc image or an unpacked disc. The program only reads them.
3. Everything the program writes contains Nintendo's work and is for your human's own use. Do not upload, publish, commit, send or share it, and do not post renders of it. This includes cloud storage, online converters and image services. Not even to a person who owns the games: they make their own.
4. Do not install anything without asking.
5. Report what you ran and what it printed. If a check failed, say so.
6. Do not help to use the mod in ranked modes, leagues or public statistics.

## Ask your human

- Export or mod? Which characters?
- Where are the discs? Where should the files go? (Not inside the folder of a disc.)
- Is there 1.6 GB of free space where the files should go? Opening the Wii disc needs it for a short time.
- For the mod: does anybody else play with it? Then characters, hitbox setting, numbers file and program version must be the same for all.
- Before `remove`.

## Tell your human before you build the mod

- "No Game Mode" only. Rio saves the character that a new one is based on (Funky Kong as DK), so never ranked games, leagues or public statistics.
- New characters cannot be captains. RetroAchievements hardcore mode switches the mod off.
- In Rio itself, fielding and dives with the new hitboxes were not tested.

## Commands

Put paths with spaces in quotes. Add `--json` to every command: one JSON object with `ok` and `exit_code`.

**1. Check the discs**

```
sluggers-characters check "MSSB.iso" "SLUGGERS.iso" --json
```

Each disc alone works too. `SLUGGERS` is a disc image or the folder of an unpacked disc; `MSSB` is a disc image. The answer has one part per disc, `baseball` and `sluggers`:

- `"complete": true`: the checksums of everything the program uses are right. That is `main.dol` and `dt_na.dat` of the Wii disc; the program code, `aaaa.dat` and `ZZZZ.dat` of the other. A change elsewhere on the disc, such as in the music, is not noticed.
- `"complete": false`: the image looks right from outside, but only Dolphin can open it. `dolphin_tool` says which tool will be used, and the image is checked completely by `export` and `build`. If `dolphin_tool` is `null`, none was found: `ok` is false, `error` says why, and the exit code is 3. Then see step 2.

Go on only with `"ok": true`. If a disc is refused, do not try to get round that.

**2. Only if `dolphin_tool` is null**

A Wii disc is encrypted. The program does not contain what unlocks it and uses the DolphinTool of your human's own Dolphin: `DolphinTool.exe` beside `Dolphin.exe` or in Project Rio's folder on Windows; inside `Dolphin.app` on a Mac, from version 2612 (Rio for Mac has none); `dolphin-tool` on Linux. If you know where it is, add `--dolphin-tool "PATH"` to `check`, `export` and `build`; the path of the tool, of its folder or of the Mac app all work.

If there is no Dolphin, ask your human for one of these:

- Install Dolphin from https://dolphin-emu.org/download/ .
- In Dolphin, right-click Mario Super Sluggers, Convert File, format RVZ, compression Zstandard. The program reads the new `.rvz` without any tool. This does not work in Project Rio: it hides Wii games.

**3. Find characters**

```
sluggers-characters list --json
```

`characters`: 77 entries with `number`, `name`, `for_the_mod` (the key for `--characters`, or null) and `colour_of`.

**4a. Export**

```
sluggers-characters export "SLUGGERS.iso" 74 "Red Yoshi" --out "OUT" --json
```

Options: `--clips all|none|field,bat,run,pitch,catch,mvp,menu,file13,file14`, `--bat left|right`, `--glove left|right`, `--fps 30`. `all` instead of names exports everybody (about 20 seconds and 520 MB).

`exported` has one entry per character. Expect `faults: []` and `clips: 145`. For orientation: 74 Funky Kong has 95 joints, 5694 triangles, 5 pictures, height 3.333. 84 Red Yoshi has 92, 5516, 4, 2.222.

If Blender is there, look at a file without a window (set 30 frames per second before importing):

```
blender --background --factory-startup --python-expr "import bpy; bpy.ops.wm.read_factory_settings(use_empty=True); bpy.context.scene.render.fps=30; bpy.ops.import_scene.gltf(filepath=r'FILE'); a=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; print('BONES',len(a.data.bones),'ACTIONS',len(bpy.data.actions),'IMAGES',len(bpy.data.images))"
```

Funky Kong: `BONES 95 ACTIONS 145 IMAGES 3`. Blender shows 3 of his 5 pictures: the other two are highlight layers, which are not connected to a material.

**4b. Build the mod**

```
sluggers-characters build "MSSB.iso" "SLUGGERS.iso" --out "MOD" --json
```

The two discs may be given in either order. Options: `--characters "funky,kritter"` (default: all 17), `--stock-hitboxes` (leaves the new hitboxes out; changes the match code), `--numbers FILE`, `--dolphin-tool PATH`. It takes seconds on a fast computer.

```
{"ok": true, "folder": "MOD", "match_code": "E8FF8FE2", "characters": [...], "new_hitboxes": true, "differs_from_reference": [], "warnings": [], "exit_code": 0}
```

All 17 characters give `E8FF8FE2`, or `BDFE6324` with `--stock-hitboxes`, unless `--numbers` is used. `warnings` names a Gecko code in Rio that would stop the game: tell your human.

If `differs_from_reference` is not empty, this computer got other results than the makers of the program. Playing alone is fine. Report it, and do not use it online unless the match codes are equal.

**5. Put it into Rio.** Your human does this in Rio's window: Options, Configuration, Paths, Add, the folder `MOD`. Do not edit Rio's settings files, and do not copy anything into Rio's folders: the mod works from its own folder. The new entry has the maker "with ...". On the team screen, X shows the second page and L changes the colour of Kritter and Yoshi.

**6. Check later**

```
sluggers-characters verify "MOD" --json
sluggers-characters verify "OUT/74_funky_kong/74_funky_kong.glb" --json
```

For a mod folder it gives the `match_code`. Comparing the code with friends is fine; sending the folder is not.

**Back to normal**

```
sluggers-characters remove "MOD" --json
```

Rio must be closed. It deletes only the four files that `build` made; `left` names other files that stay. Then your human takes the folder out of Rio's paths. Nothing else needs to be undone: the program never writes outside the folder given with `--out`. While it runs, a folder `sluggers-characters-temporary` is in there; it is deleted at the end, also after an error or Ctrl+C. If a crash left it behind, you may delete it.

**Compare with another system:** the folder `checksums` lists the SHA-256 of all files that come out: `mod.sha256`, `mod-stock-hitboxes.sha256` and `exports.sha256`. In the folder MOD or OUT: `sha256sum -c LIST` (Linux), `shasum -a 256 -c LIST` (Mac). On Windows compare with `Get-FileHash`. Checksums may be shared, the files may not.

**Other numbers:** `sluggers-characters numbers FILE` writes the built-in stats, chemistry and hitboxes into a file. Change it only if your human wants that, and give it to `build` with `--numbers`. The match code changes.

**The window** opens with no command at all. `--no-open` only prints its address; it is meant for people.

## Exit codes

| Code | Meaning | What to do |
|---|---|---|
| 0 | done | go on |
| 1 | finished, but something does not match: `check` (other disc), `export` and `verify` (`faults` or `wrong`), `build` (`differs_from_reference`) | see above. Do not call it good |
| 2 | wrong command line | read the message, `--help` |
| 3 | a disc, folder, name, number or DolphinTool is not right; `error` says which | fix the input; never change the disc |
| 4 | cannot write there, too little space, or the folder belongs to something else | choose another folder |
| 130 | stopped with Ctrl+C | nothing is left behind |
| 5 | a fault in the program | report `error` to your human |

| Message | Cause |
|---|---|
| `needs DolphinTool` | step 2 |
| `could not open the disc image` | a damaged image or a very old Dolphin. The words in brackets are Dolphin's own |
| `Not enough space` | choose an `--out` on a drive with 1.6 GB free |
| `main.dol is missing` | the folder is not an unpacked disc. Give the disc image instead |
| `was changed, or it is another version` | a modified image; a clean USA disc is needed |
| `fits several` | use the number, or the key from `list` |

## Facts for further work with exports

- glTF 2.0: up is Y, the face looks along +Z, the left hand is at +X. Units are the game's own.
- One time unit of the game is 1/30 s. Keys are written per frame, linear.
- Node `extras.track` is the game's joint number. The same numbers mean the same main joints in Mario Superstar Baseball: 4 hips, 5 pelvis, 6 spine, 7 chest, 8 neck, 9 head, 16-19 left collar, upper arm, forearm, hand, 22-25 right, 28-31 left thigh, shin, foot, toes, 32-35 right.
- The hand is not a child of the forearm. It ends a separate twist chain that starts at the collar.
- Up to five joints per point, so `JOINTS_1` and `WEIGHTS_1` may be present.
- In the `.json`, `name_is_a_guess: true` marks clip names that are guesses. Do not state them as facts.
- Not exported: facial expressions, the highlight layer as a material, sounds, Miis.
