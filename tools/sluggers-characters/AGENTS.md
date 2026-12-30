# Instructions for AI agents: MSSB + Sluggers DLC

You are helping your human with characters from their own copy of Mario Super Sluggers (Wii, USA). One program does two jobs:

- **Export:** a character as a `.glb` file for Blender, with his sounds as `.wav` files. Or only the sounds.
- **Mod:** 17 characters added to Mario Superstar Baseball (GameCube, USA) for Project Rio.

This file is complete: you do not need the web. `sluggers-characters agent-guide` prints it.

In the commands, `sluggers-characters` stands for the program file, `MSSB + Sluggers DLC.exe` on Windows and `MSSB + Sluggers DLC` elsewhere. The name has spaces, so it needs quotes: `& ".\MSSB + Sluggers DLC.exe" list` in PowerShell, `"./MSSB + Sluggers DLC" list` on a Mac or Linux.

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
- For the mod: does anybody else play with it? Then characters, hitbox setting, voices, edited sounds, numbers file and program version must be the same for all.
- Before `remove`.

## Tell your human before you build the mod

- "No Game Mode" only. Rio saves the character that a new one is based on (Funky Kong as DK), so never ranked games, leagues or public statistics.
- New characters cannot be captains. RetroAchievements hardcore mode switches the mod off.
- In Rio itself, fielding and dives with the new hitboxes were not tested.
- The new stadiums are on extra pages of *Select Ball Park*: Down and Up change the page. The game's own stadiums stay. Nothing moves in the new ones, they have no night, and for Rio's statistics each of them is Mario Stadium.

## Commands

Put paths with spaces in quotes. Add `--json` to every command: one JSON object with `ok` and `exit_code`.

**1. Check the discs**

```
sluggers-characters check "MSSB.iso" "SLUGGERS.iso" --json
```

Each disc alone works too. `SLUGGERS` is a disc image or the folder of an unpacked disc; `MSSB` is a disc image. The answer has one part per disc, `baseball` and `sluggers`:

- `"complete": true`: the checksums of everything that is there are right. For the Wii disc, read `sounds` as well, see below. That is `main.dol`, `dt_na.dat` and `MY2.brsar` (the sounds) of the Wii disc; the program code, `aaaa.dat` and `ZZZZ.dat` of the other. A change elsewhere on the disc, such as in the music, is not noticed.
- `"complete": false`: the image looks right from outside, but only Dolphin can open it. `dolphin_tool` says which tool will be used, and the image is checked completely by `export` and `build`. If `dolphin_tool` is `null`, none was found: `ok` is false, `error` says why, and the exit code is 3. Then see step 2.

- `"sounds"` under `sluggers`: `true` = models and sounds are complete. `false` = only the models are complete, the unpacked folder has no `sound_NA/MY2.brsar`. `ok` and `complete` are still true then, because the models work, but `export` and `build` need `--no-sounds` and `sounds` stops with exit code 3. Tell your human. Better: use the disc image, or let your human unpack the whole disc again.

Go on only with `"ok": true`. If a disc is refused, do not try to get round that.

**2. Only if `dolphin_tool` is null**

A Wii disc is encrypted. The program does not contain what unlocks it and uses the DolphinTool of your human's own Dolphin: `DolphinTool.exe` beside `Dolphin.exe` or in Project Rio's folder on Windows; inside `Dolphin.app` on a Mac, from version 2612 (Rio for Mac has none); `dolphin-tool` on Linux. If you know where it is, add `--dolphin-tool "PATH"` to `check`, `export`, `sounds` and `build`; the path of the tool, of its folder or of the Mac app all work.

If there is no Dolphin, ask your human for one of these:

- Install Dolphin from https://dolphin-emu.org/download/ .
- In Dolphin, right-click Mario Super Sluggers, Convert File, format RVZ, compression Zstandard. The program reads the new `.rvz` without any tool. This does not work in Project Rio: it hides Wii games.
- For a `.wbfs` or `.ciso` file, Dolphin does not offer Convert File. There: right-click the game, Properties, Filesystem, right-click the disc, Extract Entire Disc. Give the program that folder.

With DolphinTool, `.wbfs` (also split into `.wbf1` and so on: give the `.wbfs`) and `.ciso` work like an `.iso` since version 2.1.1. Older versions failed on them, or a box asked "Ignore and continue?". Update the program then. 2.1.0 to 3.1.0 make the same mod if it has no stadium and no `--picks`, with the same match codes: they play together, and nobody has to build again. The same goes for 2.2.0 to 3.1.0 with `--stadium`. Mods with `--stadiums` need 3.1.0 on every computer.

**3. Find characters**

```
sluggers-characters list --json
```

`characters`: 77 entries with `number`, `name`, `for_the_mod` (the key for `--characters`, or null) and `colour_of`.

**4a. Export**

```
sluggers-characters export "SLUGGERS.iso" 74 "Red Yoshi" --out "OUT" --json
```

Options: `--clips all|none|field,bat,run,pitch,catch,mvp,menu,file13,file14`, `--bat left|right`, `--glove left|right`, `--fps 30`, `--no-sounds`, `--jobs N` (characters at a time; the usual number is that of the processor's threads, 8 at most). `all` instead of names exports everybody: 560 MB, 43 MB of that are the sounds. On a desktop computer with 12 cores and Linux that takes about 4 seconds from an unpacked folder, 12 from an `.iso` and 15 from a `.wbfs`; with fewer cores it takes longer. It needs about 1 GB of memory, with `--jobs 2` 0.3 GB.

The sounds come along by default. Use `--no-sounds` only if your human does not want them.

`exported` has one entry per character. Expect `faults: []`, `clips: 145` and `sounds: 12` (15 for the Kritters and King K. Rool, who have an iron bat). For orientation: 74 Funky Kong has 95 joints, 5694 triangles, 5 pictures, height 3.333. 84 Red Yoshi has 92, 5516, 4, 2.222.

If Blender is there, look at a file without a window (set 30 frames per second before importing):

```
blender --background --factory-startup --python-expr "import bpy; bpy.ops.wm.read_factory_settings(use_empty=True); bpy.context.scene.render.fps=30; bpy.ops.import_scene.gltf(filepath=r'FILE'); a=[o for o in bpy.data.objects if o.type=='ARMATURE'][0]; print('BONES',len(a.data.bones),'ACTIONS',len(bpy.data.actions),'IMAGES',len(bpy.data.images))"
```

Funky Kong: `BONES 95 ACTIONS 145 IMAGES 3`. Blender shows 3 of his 5 pictures: the other two are highlight layers, which are not connected to a material.

**4b. Only the sounds**

```
sluggers-characters sounds "SLUGGERS.iso" 74 "Red Yoshi" --out "OUT" --json
```

`all` works here too. It converts no models, so it takes about a second once the disc is open. The files have the same places and names as with `export`: `OUT/74_funky_kong/sounds/happy.wav`. In the answer, `sounds` is a list per character: `file`, `event`, `name_in_game`, `group`, `sample_rate`, `samples`, `loop`. After `export`, the same list is in the `.json` of the character.

- Every file: WAV, 32,000 Hz, one channel, 16 bits. The names stay the same in later versions.
- The moments, as Mario Superstar Baseball uses them: `picked` team screen; `charge` starts to charge a swing; `happy` very good hit, star swing, home run; `throw` fielder's throw, charged pitch; `perfect_pitch` charged pitch let go at the perfect moment (a star pitch has no voice); `strikeout_cheer` pitcher after a strikeout; `annoyed` pitcher after a walk or a hit batter, batter after striking out on a charged swing; `hurt` hit, knocked over, drops the ball, strikes out; `burnt` on fire or into a wall; `win` best player after the game; `lose` loses a minigame; `iron_bat_bunt`, `iron_bat_hit`, `iron_bat_perfect_hit`. `unused`: not known, not used by the mod.
- Your human may edit the files, best in the same form and under the same name. A later `export` or `sounds` into the same folder does not overwrite a changed file; it names it in `kept_sounds`. To get the original back, move the edited file away and export again. Never delete an edited file without asking.
- Rule 3 is also true for sounds, original or edited: do not share, upload or send them, also not to an online converter or a speech service.

How to put edited sounds into the mod: step 4c, `--edited-sounds`.


**4c. Build the mod**

```
sluggers-characters build "MSSB.iso" "SLUGGERS.iso" --out "MOD" --json
```

The two discs may be given in either order. Options: `--characters "funky,kritter"` (default: all 17), `--stock-hitboxes` (leaves the new hitboxes out; changes the match code), `--no-sounds` (leaves the new voices out: they speak like the characters whose places they take; changes the match code), `--edited-sounds FOLDER` (see below), `--stadiums all|NAME,NAME` (see below), `--picks RULE` (see below), `--numbers FILE`, `--dolphin-tool PATH`. It takes about 3 seconds from an unpacked folder, 8 from an `.iso` and 14 from a `.wbfs`, on a desktop computer with 12 cores and Linux, and about 1 GB of memory.

```
{"ok": true, "folder": "MOD", "match_code": "669D015C", "characters": [...], "new_hitboxes": true, "own_voices": true, "edited_sounds": [], "notes": [], "differs_from_reference": [], "warnings": [], "exit_code": 0}
```

All 17 characters give `669D015C`, `C705729B` with `--stock-hitboxes`, `1771A6B1` with `--no-sounds`, or `8C193CA8` with `--stadiums all`, unless `--numbers` or edited sounds are used. Mods with new characters from 3.1.0 and older (`0F338AAC`, and `E8FF8FE2` before 2.1.0) do not play together with these: everybody has to build again. `warnings` names a Gecko code in Rio that would stop the game: tell your human.

If `differs_from_reference` is not empty, this computer got other results than the makers of the program. Playing alone is fine. Report it, and do not use it online unless the match codes are equal.

**Stadiums:** `--stadiums all`, or for example `--stadiums daisy-cruiser,toy-field`, puts these stadiums of Super Sluggers on extra pages of *Select Ball Park*. `sluggers-characters stadiums --json` lists the ten names. `--characters none` makes a mod with only stadiums. Their music comes along, unless you add `--no-music`; the answer says so in `stadium_music`. The match code is another one then. The order in which you name them does not matter. The answer has `stadiums` (their names) and `stadium_qualities`: for each, how close the coarsest picture is to the original, in decibels. Above 32 nobody sees a difference, 99 means unchanged. Plan half a minute to a minute, and 18 MB of disk space, for each stadium. All 17 characters with all ten took 10 minutes on 4 processor cores, 0.8 GB of memory and 198 MB of disk space. Too little space is refused with exit code 4 before the work starts.

`--stadium daisy-cruiser` is the way of 2.2.0, and only one of the two can be used: this one stadium takes the place of Mario Stadium in the day. The menu still shows Mario Stadium, and the minigames there lose their water. The answer then has `stadium` (its name) and `stadium_quality`. It gives the same match codes as 2.2.0.

**Which colours can be picked:** `--picks RULE`, for both teams together. Every rule but `mixed` changes the match code, unless `superstar` finds no chosen character with colours: then the mod is the same. The answer has the rule in `picks`.

- `mixed` (default, as in older versions): every colour of a new character once, one colour of a character of the older game.
- `superstar`: one colour of each character, as in the older game. One Kritter, one coloured Yoshi, and the game's own green Yoshi besides. With `--one-yoshi` the green one counts as a colour too: only one of them all. The answer has it in `one_yoshi`.
- `sluggers`: every colour of each character once, as in Super Sluggers. Also Toads, Hammer, Fire and Boomerang Bro, Nokis and so on. Works with `--characters none` and without a stadium too.
- The same colour twice, or Mario on both teams: that is what the Gecko code "All Duplicate Characters" is for. It works with every rule and switches the rule off while it is on.

**Edited sounds:** `--edited-sounds "OUT"`, with exactly the folder that `export` or `sounds` wrote, the one that holds `74_funky_kong` and so on. Not together with `--no-sounds`.

- Files that are unchanged or missing give the original sound. If nothing is changed, the match code is the same as without the option.
- Best form: WAV, 32,000 Hz, one channel, 16 bits, under the same name. Other sample rates (4,000 to 384,000 Hz), stereo, 8, 24 and 32 bits are converted. MP3 and others are refused.
- `edited_sounds` lists what was changed, such as `"Funky Kong: happy, picked"`; `verify` shows it again later. Changed sounds are not in `differs_from_reference`. Read `notes` to your human: too quiet, too loud, silent, or a change that was left out.
- Limits: 5 seconds per sound, about 13 seconds for all sounds of one character. Too long, a wrong name, or two colours of one character with different versions of the same sound: exit code 3, `error` says which file.
- Back to the original: your human deletes or moves the changed file, then export again. Or build without the option.
- Online, everybody needs the same edited file. The same edit made twice is not enough: two sound programs, or two versions of one, give different samples and another match code. A voice that your human recorded may be sent to friends as a file. Sounds from the game may not, edited or not (rule 3): they are only for playing alone or at the same computer, and for online games everybody builds without them.
- Do not fetch sounds from the web for this. Use only sounds from your human's own discs, or others that they may use.

**5. Put it into Rio.** Your human does this in Rio's window: Options, Configuration, Paths, Add, the folder `MOD`. Do not edit Rio's settings files, and do not copy anything into Rio's folders: the mod works from its own folder. The new entry has the maker "with ...". On the team screen, X shows the second page and L changes the colour of Kritter and Yoshi.

**6. Check later**

```
sluggers-characters verify "MOD" --json
sluggers-characters verify "OUT/74_funky_kong/74_funky_kong.glb" --json
```

For a mod folder it gives the `match_code`. Comparing the code with friends is fine; sending the folder is not.

**Online games** (NetPlay). Rio's window for hosting shows both games with the same name, "Mario Superstar Baseball (GYQE01)", and not the maker. Easiest: before hosting, your human takes the folder of the normal game out of Rio's Paths (never move or delete the disc image). Then No Game Mode, without Public Match. If X does not open a second page on the team screen, it was the normal game: stop and host again. Every player must have "OK" under Game Status. "Wrong hash" means: no mod, or another match code. Do not start then; compare `verify` on both computers. Folders and places of the discs may differ. A new character can only be on one team; two colours of one are fine. Tested in short games in our own test version of Project Rio, one of them between Windows and a Mac; not in the official one.

**Back to normal**

```
sluggers-characters remove "MOD" --json
```

Rio must be closed. It deletes only the four files that `build` made; `left` names other files that stay. Then your human takes the folder out of Rio's paths. Nothing else needs to be undone: the program never writes outside the folder given with `--out`. While it runs, a folder `sluggers-characters-temporary` is in there; it is deleted at the end, also after an error or Ctrl+C. If a crash left it behind, you may delete it.

**Compare with another system:** the folder `checksums` lists the SHA-256 of all files that come out: `mod.sha256`, `mod-stock-hitboxes.sha256`, `mod-no-sounds.sha256`, `mod-stadiums.sha256` (all 17 with all ten stadiums) and `exports.sha256`; `stadium-pages.txt` has the match code of each stadium alone, without characters (with sounds; with `--no-sounds` the `.json` files differ and the `.wav` files are missing). In the folder MOD or OUT: `sha256sum -c LIST` (Linux), `shasum -a 256 -c LIST` (Mac). On Windows compare with `Get-FileHash`. Checksums may be shared, the files may not.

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
| 130 | stopped with Ctrl+C | no temporary files are left. `export` works on several characters at a time: after a stop or an error, a few that come later in your list may be there already |
| 5 | a fault in the program | report `error` to your human |

| Message | Cause |
|---|---|
| `needs DolphinTool` | step 2 |
| `could not open the disc image` | a damaged image or a very old Dolphin. The words in brackets are Dolphin's own |
| `This disc image is cut off` | an incomplete copy, or a part of a split `.wbfs` is in another folder |
| `later part of a split disc image` | give the `.wbfs`, not the `.wbf1` |
| `This folder has no sounds` | the unpacked folder lacks `sound_NA/MY2.brsar`: use the disc image, unpack the whole disc again, or `--no-sounds` with `export` |
| `no voice has this name` | a `.wav` in the folder of edited sounds has another name than the export gave it |
| `share one voice` | the same sound was changed in two ways for two colours of one character |
| `Not enough space` | choose an `--out` on a drive with 1.6 GB free; for a `.wbfs` or `.ciso` about 3.5 GB, up to 6.5 GB. The message says how much |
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
- Not exported: facial expressions, the highlight layer as a material, Miis, music and announcers.
