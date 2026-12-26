# Characters of Mario Super Sluggers: for Blender, and in Mario Superstar Baseball

**Sluggers Characters** does two things with your own discs:

- **Export for Blender:** any of the 77 characters, with bones, textures and animations.
- **Build the mod:** 17 characters on a second page of the team screen in Mario Superstar Baseball, for Project Rio. Nobody is replaced.

The program contains no game files. It reads your discs and never changes them. **What it writes contains Nintendo's work and is for your own use. Do not share or upload it.** Your friends make their own.

Would you rather let an AI agent do it? Give it `AGENTS.md`.

## 1. What you need

| | |
|---|---|
| Mario Super Sluggers, **USA** | your own Wii disc, as a disc image |
| Mario Superstar Baseball, **USA** | your own GameCube disc, as a disc image. Only for the mod |
| Dolphin | only to open the Wii disc image, see below: https://dolphin-emu.org/download/ |
| Project Rio | to play the mod. Tested with 2.3.0 |
| Blender | to open an export. Tested with 5.0.0: https://www.blender.org/ |

Making disc images of your own discs: https://dolphin-emu.org/docs/guides/ripping-games/

Space: 1.6 GB for a short time while the Wii disc is open, about 10 MB for the mod, about 7 MB per exported character.

## 2. Start the program

Start `sluggers-characters`. Its window opens in your browser. A small text window may stay open beside it; leave it open while you work.

Windows and macOS may warn that they do not know the program, because it is not signed. On Windows: *More info*, *Run anyway*. On a Mac: right-click it, *Open*; if that is refused, *System Settings, Privacy & Security, Open Anyway*.

1. **Choose your discs.** The files that the program uses from them are checked byte by byte. If they were changed, or it is another version, it refuses and says why. A Wii disc image that only Dolphin can open is an exception: "Looks right" means only that it is the right game. Whether DolphinTool can open it, and whether its files are unchanged, shows when you export or build. The same is true for `check` in a terminal. If there is no DolphinTool at all, both say so at once.
2. **Choose characters.** The 17 for the mod are ticked at the start.
3. Press **Export for Blender** or **Build the mod**.

It takes seconds, not minutes.

## 3. The Wii disc is locked

The data on a Wii disc is encrypted, and this program does not contain what unlocks it. Your own Dolphin does. There are two ways:

- **The program finds your Dolphin.** You choose your `.iso` or `.wbfs`, and nothing else. It uses *DolphinTool*, a small program that comes with Dolphin. If it is not found, press *Choose DolphinTool*:
  - Windows: `DolphinTool.exe`, beside `Dolphin.exe`. Project Rio's folder has one too.
  - Mac: the Dolphin app itself, version 2612 or newer. Project Rio for Mac has no DolphinTool, so you need Dolphin as well.
  - Linux: found by itself if Dolphin comes from your system's packages or from Flatpak.
- **Without DolphinTool:** in Dolphin (not in Rio, which hides Wii games), right-click Mario Super Sluggers, *Convert File*, format *RVZ*, compression *Zstandard*. The program reads the new `.rvz` directly.

A folder of the unpacked disc (*Properties, Filesystem, Extract Entire Disc*) works as well.

## 4. In Blender

1. New file. **Set the frame rate to 30** (*Output Properties*) before you import. Blender's 24 puts the keys between frames.
2. *File, Import, glTF 2.0*, choose the `.glb`.
3. In the *Action Editor*, pick a clip.

```
Blender files/
  74_funky_kong/
    74_funky_kong.glb        near model, skeleton, weights, textures, all clips
    74_funky_kong_far.glb    the simpler model for the field, without clips
    74_funky_kong.json       bones, meshes, textures and the list of clips
    textures/*.png
```

It came out right if the character stands upright, looks at you in the front view and holds the arms out. (Wiggler and Blooper look different.) `bat_01_swing` should show the swing of the arms; frame 3 is the moment of the hit in the game. (The bat is only there if you exported it, and there is never a ball.)

Good to know:

- **Clips** have a group, a number and, where we know it, a meaning: `run_00_run`. 54 of the 145 have no known meaning yet. The `.json` marks guesses.
- **Colour variants** (Yoshis, Toads, Kritters ...) share model and clips. Only the pictures differ.
- **Bones** carry the game's number as *track*; known ones have names like `forearm.L`. The hand is not a child of the forearm: it ends a second chain from the collar that twists the sleeve.

```
root
└─ hips                      the only main joint that also moves, not just turns
   └─ pelvis
      ├─ thigh.L ─ shin.L ─ foot.L ─ toes.L        (and .R)
      └─ spine ─ chest
         ├─ neck ─ head ─ hair, bandana, ears ...
         └─ collar.L                               (and .R)
            ├─ upper_arm.L ─ forearm.L
            └─ track_115 ... track_112 ─ hand.L ─ fingers, item.L (the bat)
```

- **Size:** the game draws some characters a little bigger or smaller than their model (Funky Kong 1.05 times, Yoshis 1.18, Baby DK 1.20, King K. Rool 0.90). The export does not include that.
- **Not exported:** facial expressions, sounds, Miis. Each part of the body has a second picture, a soft highlight. It is in `textures`, but not connected in Blender: of Funky Kong's 5 pictures, Blender shows 3.

## 5. The mod: know this first

- **"No Game Mode" only. Never ranked games, leagues, or anything that counts for public statistics.** Rio does not know the new characters and saves the one they are based on: Funky Kong is saved as DK.
- New characters cannot be captains.
- RetroAchievements in *hardcore* mode switches the mod off.
- In Rio itself, fielding and dives with the new hitboxes were not tested. They were checked with a simulation of the game's code.
- Do not use save states made with the mod in the normal game, or the other way round.

| Character | Timing, voice and cameras of |
|---|---|
| Funky Kong, Wiggler, Kritter and his three colours | Donkey Kong |
| Baby DK, Baby Daisy | Baby Mario |
| Baby Peach | Baby Luigi |
| Tiny Kong | Daisy |
| King K. Rool | Bowser |
| Blooper | Boo |
| Yoshi in red, blue, yellow, light blue, pink | Yoshi |

Bodies, hands, bats, gloves and animations are their own, from Super Sluggers. The coloured Yoshis are the older game's Yoshi in the colours of Super Sluggers. Where Super Sluggers has no fitting animation (the lead-off walk, the long trophy scene, for some the wall climb), the character moves like the one he is based on.

## 6. Play the mod

1. In Rio: *Options, Configuration, Paths, Add*, and choose the folder that the program shows at the end.
2. The game list has a second *Mario Superstar Baseball*. Its maker says "with ...". Start that one.
3. On the team screen press **X** for the second page. **L** changes the colour of Kritter and Yoshi.

The normal entry still starts the normal game.

**With friends:** everybody builds with the same version of the program, the same characters and the same hitbox setting. The program shows a **match code**. It must be the same for everybody. All 17 characters give `E8FF8FE2`, or `BDFE6324` with "New hitboxes" switched off.

**Hitboxes:** "New hitboxes" is on at the start. Each new character then has a hitbox that fits his body. Switched off, he has the one of the character he is based on.

**Back to normal:** close Rio. The button *Back to normal: remove the mod* deletes exactly the four files that the program made, and their folder if nothing else is in it. In a terminal: `sluggers-characters remove FOLDER`. Then take the folder out of Rio's *Paths*. The program never writes into Rio's own folders, and your discs were never changed.

## 7. Change the numbers

Batting, pitching, speed, chemistry and hitboxes are in one readable file. In a terminal:

```
sluggers-characters numbers my_numbers.json
sluggers-characters build MSSB.iso SLUGGERS.iso --numbers my_numbers.json
```

The match code changes with them. Character stats and part of the chemistry by clutch, used with permission. We filled in the chemistry that was missing (everything except the Yoshis and 29 values of Baby Peach) and made the hitboxes. The file says for every character what comes from whom.

`sluggers-characters --help` lists everything else that works without the window.

## 8. If something goes wrong

| You see | Do this |
|---|---|
| "needs DolphinTool" | see part 3 |
| "could not open the disc image" | the image is damaged, or your Dolphin is very old. Update Dolphin, or convert the image as in part 3 |
| "main.dol is missing" | you chose a folder that is not the unpacked disc. Choose the disc image instead |
| "Not enough space" | make 1.6 GB free, or let the files go to another drive |
| "was changed, or it is another version" | use a clean image of your USA disc. Discs on which these files were changed by another mod are refused |
| The browser did not open | copy the address from the text window into your browser |
| The new entry is not in Rio's list | add the folder that contains the `.json` file itself, not one above it |
| X does nothing on the team screen | you started the normal entry, or RetroAchievements hardcore is on |
| The game stops with a message | another Gecko code changes the same places. Switch it off: right-click the game, *Properties, Gecko Codes* |
| The entry does not start after you moved the `.iso` | build again with the new place |
| Clips play at the wrong speed in Blender | set 30 frames per second before importing |
| Tail or hair stays bent after changing clips | an older export; make it again |

To change Super Sluggers itself, use [Sluggies-dat-tools](https://jaws-git.github.io/Sluggies-dat-tools/). It can put changed models back into the Wii game and handles facial expressions and sound. We read about it but did not run it.

How the mod works inside: https://mssb.coltonjbradshaw.com/custom-characters/technical.md

## 9. What stays on your computer

- The exports and the mod, in the folders that you chose. At the start these are `Blender files` and `Custom characters` in `Sluggers Characters` in your home folder.
- While the Wii disc is open: a folder `sluggers-characters-temporary` in the same place. It is deleted at the end, also after an error, after *Stop* and after Ctrl+C. Only a crash or a power failure can leave it there. The next run in that folder deletes it, and you may delete it yourself.
- No settings, no lists of your files, nothing in the browser, nothing in the system.
- Rio itself remembers the folder that you add to its *Paths*, until you remove it there.

## 10. What was tested

**On Linux, with real discs:** the export of all 77 characters; the mod with all 17, from disc images and from an unpacked folder; the whole window in Firefox and Chromium (version 2.0.2); damaged and wrong discs; and removing the mod. In Project Rio 2.3.0, offline: two short games with ten different new characters, each followed by a normal game that was as it always is.

**On a Mac with Apple's chip, with real discs** (version 2.0.0, macOS 27.2.1, in a terminal, with the unpacked Wii disc): the mod with all 17 characters and the export of two came out byte for byte as on Linux. One export was opened in Blender 5.3.1. Wrong and missing discs were refused with a clear message, and removing the mod left nothing behind.

**On Windows** only the automatic tests have run so far, and they pass, as on Linux and macOS. They need no disc and check that every system calculates exactly the same digits. Nobody has used the program there with real discs yet.

**Not tested:** on a Mac the window, the warning at the first start, opening a Wii disc image with DolphinTool, a game in Rio, and Macs with Intel chips. On every system: online games with files from this program, and discs other than the two USA versions.
