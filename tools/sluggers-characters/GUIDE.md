# Characters of Mario Super Sluggers: for Blender, and in Mario Superstar Baseball

**MSSB + Sluggers DLC** does two things with your own discs:

- **Export for Blender:** any of the 77 characters, with bones, textures, animations and his sounds. Or only the sounds.
- **Build the mod:** 17 characters, with their own voices, on a second page of the team screen in Mario Superstar Baseball, for Project Rio. Nobody is replaced. The ten stadiums of Super Sluggers can come along, on pages of their own, or be the whole mod.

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

Space: 1.6 GB for a short time while the Wii disc is open, about 15 MB for the mod, about 7 MB per exported character (0.6 MB of that are the sounds). Memory: about 1 GB.

## 2. Start the program

Start `sluggers-characters`. Its window opens in your browser. A small text window may stay open beside it; leave it open while you work.

Windows and macOS may warn that they do not know the program, because it is not signed. On Windows: *More info*, *Run anyway*. On a Mac: right-click it, *Open*; if that is refused, *System Settings, Privacy & Security, Open Anyway*.

1. **Choose your discs.** The files that the program uses from them are checked byte by byte. If they were changed, or it is another version, it refuses and says why. A Wii disc image that only Dolphin can open is an exception: "Looks right" means only that it is the right game. Whether DolphinTool can open it, and whether its files are unchanged, shows when you export or build. The same is true for `check` in a terminal. If there is no DolphinTool at all, both say so at once.
2. **Choose characters.** The 17 for the mod are ticked at the start.
3. Press **Export for Blender**, **Only the sounds** or **Build the mod**.

It takes seconds, not minutes. The sounds always come along; *With the sounds* is ticked at the start. Take the tick away if you want the models alone.

## 3. The Wii disc is locked

The data on a Wii disc is encrypted, and this program does not contain what unlocks it. Your own Dolphin does. There are two ways:

- **The program finds your Dolphin.** You choose your `.iso`, `.wbfs` or `.ciso`, and nothing else. It uses *DolphinTool*, a small program that comes with Dolphin. If it is not found, press *Choose DolphinTool*:
  - Windows: `DolphinTool.exe`, beside `Dolphin.exe`. Project Rio's folder has one too.
  - Mac: the Dolphin app itself, version 2612 or newer. Project Rio for Mac has no DolphinTool, so you need Dolphin as well.
  - Linux: found by itself if Dolphin comes from your system's packages or from Flatpak.
- **Without DolphinTool:** in Dolphin (not in Rio, which hides Wii games), right-click Mario Super Sluggers, *Convert File*, format *RVZ*, compression *Zstandard*. The program reads the new `.rvz` directly. For a `.wbfs` or `.ciso` file, Dolphin does not offer *Convert File*. Unpack the disc instead: *Properties, Filesystem*, right-click the disc, *Extract Entire Disc*, and choose that folder in the program. That works with every kind of disc image.

**A `.wbfs` that was split** into `.wbfs`, `.wbf1`, `.wbf2` and so on: keep all parts in one folder and choose the `.wbfs`.

**Version 2.1.0 or older showed a box of Dolphin with "Ignore and continue?"** when the disc was a `.wbfs` or `.ciso`. On Linux and Mac it said "could not open the disc image" instead. That is repaired in 2.1.1. If you pressed *Yes* and got the right match code, your mod is right, and you need not build again.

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
    sounds/*.wav             his voice, and the iron bat of those who have one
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
- **Not exported:** facial expressions, Miis, and sounds that belong to no character, such as music and announcers. Each part of the body has a second picture, a soft highlight. It is in `textures`, but not connected in Blender: of Funky Kong's 5 pictures, Blender shows 3.

### The sounds

Every character has 12 voices as `.wav` files. The Kritters and King K. Rool also have three sounds of their iron bat. *Only the sounds* writes the same files into the same folders, without models, and is done in a moment once the disc is open. In a terminal: `sluggers-characters sounds SLUGGERS.iso 74 "Red Yoshi"`, or `all`.

| File | When you hear it |
|---|---|
| `picked` | he is chosen on the team screen |
| `charge` | the batter starts to charge his swing |
| `happy` | a very good hit, a star swing, a home run. Also a fielder who jumps off a wall or throws to a friend |
| `throw` | a fielder throws. Also the pitcher with a charged pitch |
| `perfect_pitch` | the pitcher lets a charged pitch go at the perfect moment. A star pitch has no voice in this game |
| `strikeout_cheer` | the pitcher after a strikeout |
| `annoyed` | the pitcher after a walk or after hitting the batter. Also the batter who strikes out with a charged swing |
| `hurt` | he is hit by the ball, knocked over or drops the ball. Also the batter after a strikeout, and a throw to somebody he does not like |
| `burnt` | he is on fire, or runs into a wall |
| `win` | the best player after the game, the winner of a minigame |
| `lose` | the loser of a minigame |
| `unused` | not known. The mod does not use it |
| `iron_bat_bunt`, `iron_bat_hit`, `iron_bat_perfect_hit` | the ball on the iron bat |

These are the moments in Mario Superstar Baseball. We matched the voices of Super Sluggers to them.

- **Colours of the same character** have the same voice, so these files are the same: all Yoshis, all Toads, all Kritters. Hammer Bro, Fire Bro and Boomerang Bro share one voice too.
- **Listen and edit:** any sound program opens the files. They have 32,000 Hz, one channel and 16 bits; save an edited one in the same form and under the same name.
- **Your edited files are safe:** a later export into the same folder does not overwrite a sound that you changed, and tells you which ones it left alone. To get the original back, move your file away and export again.
- The `.json` lists the sounds with their names in the game and their lengths.
- The sounds are Nintendo's work, edited ones too. They are for your own use: do not share or upload them.

### Your edited sounds in the mod

1. Export the sounds: *Export for Blender* or *Only the sounds*.
2. Open a file in a sound program, for example Audacity, and change it. Save it as WAV in the same place and **under the same name**. Best is 32,000 Hz, mono, 16 bits. Other sample rates, stereo, and 24 or 32 bits are converted. Save only what you really changed.
3. In *Build the mod*, tick **Use my edited sounds** and choose the folder that holds the characters' folders, such as `Blender files`. In a terminal: `sluggers-characters build MSSB.iso SLUGGERS.iso --edited-sounds FOLDER`.
4. Build. The program says which sounds are changed by you. If one is much louder or quieter than the original, it says that too.
5. Listen in the game.

Files that you did not change, or that are missing, give the original sound. If nothing is changed, the mod is the same as without the folder.

- **Length:** one sound may have 5 seconds, all sounds of one character together about 13. The program stops and says so if it is too much.
- **Colours share one voice.** Change the file of one Kritter, and all four sound like that. Two different versions are refused.
- `unused` is never played, so a change there is left out. So are changes to characters that are not in the mod.
- **Back to the original:** delete the file that you changed, or move it away, and export the sounds again. Or build without the tick.
- Use only sounds from your own discs, or others that you may use.

**With friends:** your edited sounds change the match code, so everybody who plays with you online needs the same edited **file**. Doing the same edit on two computers is not enough: two sound programs, or two versions of one, give slightly different files. We tried it with "3 dB quieter" in two versions of FFmpeg and got two match codes.

- **A voice that you recorded yourself:** send your friends that one `.wav` file. They export the sounds from their own disc, put your file in the same place, and build. Then compare the match codes.
- **A sound from the game, edited or not:** you must not send it. So it is only for playing alone, or with a friend at the same computer. For online games everybody builds without the tick.


## 5. The mod: know this first

- **"No Game Mode" only. Never ranked games, leagues, or anything that counts for public statistics.** Rio does not know the new characters and saves the one they are based on: Funky Kong is saved as DK.
- New characters cannot be captains.
- RetroAchievements in *hardcore* mode switches the mod off.
- In Rio itself, fielding and dives with the new hitboxes were not tested. They were checked with a simulation of the game's code.
- Do not use save states made with the mod in the normal game, or the other way round.

| Character | Timing and cameras of |
|---|---|
| Funky Kong, Wiggler, Kritter and his three colours | Donkey Kong |
| Baby DK, Baby Daisy | Baby Mario |
| Baby Peach | Baby Luigi |
| Tiny Kong | Daisy |
| King K. Rool | Bowser |
| Blooper | Boo |
| Yoshi in red, blue, yellow, light blue, pink | Yoshi |

Bodies, hands, bats, gloves, animations and voices are their own, from Super Sluggers. The coloured Yoshis are the older game's Yoshi in the colours of Super Sluggers. Where Super Sluggers has no fitting animation (the lead-off walk, the long trophy scene, for some the wall climb), the character moves like the one he is based on.

### Stadiums

Tick any of the ten stadiums of Super Sluggers under *Stadiums*, above *Build the mod*. In a terminal: `sluggers-characters build MSSB.iso SLUGGERS.iso --stadiums all`, or `--stadiums daisy-cruiser,toy-field`. `sluggers-characters stadiums` lists the names. For a mod with only stadiums, choose no characters, or add `--characters none`. Each stadium takes half a minute to a minute longer. All 17 characters with all ten stadiums took 10 minutes on 4 processor cores, with 0.8 GB of memory, and the finished mod has 205 MB. The program looks for enough free space before it starts.

- They get **pages of their own**. On *Select Ball Park*, press **Down** for the next page and **Up** for the one before, six stadiums on each. **B** on a new page goes back to the first page. **R** picks one from the page that you see.
- **L changes between day and night,** on all pages at once, until you leave the menu. A small label in the picture says if a stadium has both. Mario Stadium, Wario City, Yoshi Park, Peach Ice Garden, DK Jungle and Daisy Cruiser have a night of their own. **Bowser Jr. Playroom and Bowser Castle share one place,** as in Super Sluggers: the playroom in the day, the castle at night. If you build only one of the two, it keeps its place all the time. Luigi's Mansion and Toy Field look the same day and night in Super Sluggers too.
- **On the first page, L gives you the game's own Mario Stadium at night.** It is the one that the game keeps for its minigames, the same as with Rio's option *Nighttime Mario Stadium*. You do not need that option. The other five stadiums of the first page have only a day.
- At night, the players get the light that the game uses for Mario Stadium at night.
- Do not want the nights? Switch off *Include night versions*, or add `--no-nights`. Then L does nothing, and the playroom and the castle have a place each. The nights make the mod about 7 MB bigger, and each of the six takes as long to build as another stadium.
- **Otherwise the first page stays as it is.** All six stadiums of the game, the minigames, challenge mode and the demo are the original ones.
- The pictures in the menu come from your Super Sluggers disc. That game has none of Toy Field, so the program draws it.
- **All of them but Mario Stadium and Toy Field have their hazards from Super Sluggers,** with their sounds, places, times and speeds:
  - **Peach Ice Garden:** five Freezies slide over the ice. A slow ball bounces off them, a fast one or a throw breaks them. Fielders have to run around them, and break one with a dive. A broken Freezie comes back in the next half inning. At night there are six star rings in the air: a ball that flies through one switches on spotlights that follow the ball and the fielders.
  - **Wario City:** eight arrows on the street. A ball that rolls over one shoots off in its direction, faster at night. With every batter they turn round. Under the five manholes there is water: for one batter in ten, at night one in five, the lids rattle. Then a ball that comes near makes them shoot up. A lid throws the ball back into the air, and the water knocks a fielder over.
  - **Bowser Jr. Playroom:** the ball wakes what is drawn on the floor, once in a play. A Bullet Bill comes out of the ground, loops the loop and flies at the ball; a Chain Chomp hops through the outfield for five seconds. Both throw fielders over. High in the wall are six Thwomps: they send the ball back, and break. Behind each is a second one. In the next half inning all are whole again.
  - **Bowser Castle:** King Bob-omb flies over the outfield. If the ball comes near him, he throws a Bob-omb at a fielder. Podoboos jump onto the field where a fielder waits for the ball, and leave a fire. And the statue in the middle of the wall sometimes breathes fire at who stands below it, more often late in the game. Its mouth glows before.
  - **Yoshi Park:** a train runs in front of the wall: it throws fielders over, and the ball bounces off. A ball that falls into one of the six pipes comes out of another one. At night Wiggler pulls the cars, and Piranha Plants live in the pipes: they snap at a ball that flies by, and another plant spits it out.
  - **DK Jungle:** four to six flowers open when the ball comes near. By day their scent knocks fielders over, at night it makes them fast for three seconds. Cannons beside the outfield sometimes shoot a barrel to where the ball will land; at night it burns and leaves a trail of fire. And at night Donkey Kong stands on the temple. When he beats his drums, the ground shakes in the middle of the outfield.
  - **Luigi's Mansion:** eight graves stand in the outfield. When the ball or a fielder touches one, it falls apart, and sometimes its ghost jumps out in front of the fielder who has the ball or is nearest to it. He falls over from fright. Only Boo and King Boo are not afraid. The graves are back in the next half inning.
  - **Daisy Cruiser:** by day ten tables stand on the deck, in another order each half inning. The ball bounces off them, fielders break them. At night Cheep Cheeps flop about on the deck and knock over who touches them. And Blooper may come up beside the ship, for one batter: he pulls the ship to his side, so that the ball rolls there, and slaps long balls near him back to the infield.
  - The computer does not know the hazards. Do not want them? Switch off *Hazards of Super Sluggers*, or add `--no-hazards`.
  - **Without hazards by a Gecko code,** with the same mod: add the line `043C6650 4E4F485A` to a code. It must be on before the match loads. Nights, music and the glowing lines of Luigi's Mansion stay. It changes nothing in the game's own stadiums: for those, use Rio's code for hazardless stadiums as well. In an online game both players need the same codes.
- Nothing moves in the other stadiums. There is no crowd that moves and no scoreboard with numbers.
- **Each has its own music,** as loud as that of Mario Stadium. It repeats for 5 minutes, fades and starts again, as in the older game. For the music of Mario Stadium instead, switch off *With their own music*, or add `--no-music`. The music makes the mod 17 MB bigger for each stadium: 172 of the 205 MB with all ten.
- Rio's option for a night in Mario Stadium does nothing on the new pages.
- For the game, and so for Rio's statistics, a new stadium is Mario Stadium. If Rio starts a match by itself, without the menu, it can only take the original stadiums.
- The game has little room. The program makes the pictures of most stadiums a little coarser until they fit. Wario City, DK Jungle, Luigi's Mansion and Bowser Jr. Playroom lose the most.
- In Luigi's Mansion, the drop spot of a fly ball is shown on top of the tall grass. Its foul lines and batter's boxes are blue flames. They move only with the hazards.
- The field of Toy Field was 15 cm too high in version 2.2.0, and in our tests a ball once stayed there that nobody fetched, so the play did not end. On a page this is repaired. Other things may still be wrong in Toy Field.
- The stadiums, their nights, their hazards and their music change the match code. Everybody in an online game needs **the same set of stadiums**, not only the one that is played. The order in which they are chosen does not matter. A mod with pages does not play with a mod of version 2.2.0 that has a stadium.

In a terminal there is also the way of version 2.2.0: `--stadium daisy-cruiser` puts one stadium in the place of Mario Stadium in the day. It still makes the same mod as 2.2.0, so Toy Field keeps its old ground there. The menu then still shows Mario Stadium, the night version gets the new music too, and the minigames there lose their water.

### Character Selection Behavior

*Character Selection Behavior*, below the characters, decides which colours of a character can be picked, by both teams together. In a terminal: `--picks`.

| Choice | `--picks` | New characters | Characters of Superstar Baseball |
|---|---|---|---|
| Hybrid | `mixed` | every colour once | one colour |
| MSSB | `superstar` | one colour: one Kritter, one coloured Yoshi | one colour |
| MSS | `sluggers` | every colour once | every colour once: Toads, Bros, Nokis, Piantas, Koopas, Paratroopas, Magikoopas, Shy Guys, Dry Bones |

- With *MSSB*, captain Yoshi and the coloured Yoshis are two characters: he and one of them can be picked. Tick *Treat Sluggers' Yoshis as variants of captain Yoshi* below it (`--one-yoshi`), and only one of them all can be picked.
- With *MSS*, a square stays open until all its colours are taken. Its picture stays the same; the name and the numbers beside it show the colour you get. **L** goes to the next free one, also on a character who is already in the team.
- *Random* never takes a second colour of a character of the older game. It does not take the new characters, as before.
- Challenge mode stays as it is.
- **The same character twice,** such as Mario on both teams: use the Gecko code "All Duplicate Characters". It works with all three choices. While it is on, everybody can be picked as often as you like.
- All but the first change the match code, if the mod has a character with colours.
- For the last choice alone you need no new character and no stadium.

## 6. Play the mod

1. In Rio: *Options, Configuration, Paths, Add*, and choose the folder that the program shows at the end.
2. The game list has a second *Mario Superstar Baseball*. Its maker says "with ...". Start that one.
3. On the team screen press **X** for the second page. **L** changes the colour of Kritter and Yoshi.
4. On *Select Ball Park* press **Down** for the new stadiums, if the mod has some.

The normal entry still starts the normal game.

**With friends:** everybody builds from their own discs, with the same version, the same characters and the same settings (hitboxes, voices, character selection behavior). If somebody uses edited sounds, everybody needs the same ones, see part 4. The program shows a **match code**. It must be the same for everybody. All 17 characters give `854CA51A`. With "New hitboxes" switched off it is `C1DEE283`, with "Their own voices" switched off `4439EE9B`. All 17 characters with all ten stadiums give `930CDEA3`. For *Character Selection Behavior*, all 17 give `371378E4` with *MSSB*, `484BA3F4` with the box for the Yoshis, and `AC572C9D` with *MSS*.

**Version 2.1.0 does not play together with 2.0.2 or older ones,** because the mod has new voices now, and the bats of Tiny Kong and Wiggler are repaired: hers had holes, his had no handle. Everybody has to build again with 2.1.0 or newer.

**Version 1.2 does not play together with 1.0 or older ones:** the loader of the new characters ends 1 KB lower, and the pages of stadiums have L for day and night. Everybody has to build again.

**Version 1.0 is newer than 3.1.0, when the program was still called Sluggers Characters. It does not play together with older ones, if the mod has new characters:** they have new chemistry, hitboxes, icons and animations. Everybody has to build again. Mods with stadiums only are the same as in 3.1.0.

**Versions 2.1.0 to 3.1.0 play together, if the mod has no stadium and *Character Selection Behavior* is *Hybrid*; 2.2.0 to 3.1.0 also with `--stadium`; pages of stadiums need 3.1.0.** What plays together is exactly the same mod, with the same match code. If you have such a mod, keep it.

The folder and the place of the disc may be different on each computer.

1. **Host the right game.** Rio's window for hosting shows both games with the same name, *Mario Superstar Baseball (GYQE01)*, and not the maker. The easy way: before you host, take the folder of the normal game out of Rio's *Paths*, so that only the one with the new characters is left. Do not move or delete the disc image itself. Choose *No Game Mode*, without *Public Match*.
2. In the lobby, everybody must have *OK* under *Game Status*. **"Wrong hash"** means that this player has another mod, or none, or that you hosted the normal game. Do not start then. Compare the match codes.
3. **Check it on the team screen.** If X does not open a second page, it is the normal game. Stop and host again.
4. A new character can only be on one team, like everybody else. Two colours of Kritter or Yoshi can be on different teams.

**Hitboxes:** "New hitboxes" is on at the start. Each new character except the Yoshis then has his own hitbox. Switched off, he has the one of the character he is based on.

**Back to normal:** close Rio. The button *Back to normal: remove the mod* deletes exactly the files that the program made, and their folder if nothing else is in it. In a terminal: `sluggers-characters remove FOLDER`. Then take the folder out of Rio's *Paths*. The program never writes into Rio's own folders, and your discs were never changed.

## 7. Change the numbers

Batting, pitching, speed, chemistry and hitboxes are in one readable file. In a terminal:

```
sluggers-characters numbers my_numbers.json
sluggers-characters build MSSB.iso SLUGGERS.iso --numbers my_numbers.json
```

The match code changes with them. Character stats, chemistry and hitboxes by clutch, used with permission. Only the body heights and the numbers for being hit by a pitch are ours. The file says for every character what comes from whom.

`sluggers-characters --help` lists everything else that works without the window.

## 8. If something goes wrong

| You see | Do this |
|---|---|
| "needs DolphinTool" | see part 3 |
| "could not open the disc image" | the image is damaged, or your Dolphin is very old. Update Dolphin, or take the way without DolphinTool in part 3 |
| "This disc image is cut off" | the file is not complete: copy it again. For a split `.wbfs`, put all parts into one folder |
| "later part of a split disc image" | choose the file that ends in `.wbfs` |
| "main.dol is missing" | you chose a folder that is not the unpacked disc. Choose the disc image instead |
| "This folder has no sounds" | the unpacked folder is not complete: `sound_NA/MY2.brsar` is missing. Use the disc image, or unpack the whole disc again. The models are complete and work alone: take the tick off *With the sounds*, and for the mod off *Their own voices* (in a terminal: `--no-sounds`) |
| "no voice has this name" | a `.wav` file in the folder of your edited sounds has another name than the export gave it. Rename it, or take it out |
| "these characters share one voice" | you changed the same sound for two colours in different ways. Keep one of them |
| "Not enough space" | make 1.6 GB free, for a `.wbfs` or `.ciso` about 3.5 GB (up to 6.5 GB if it holds the whole disc), or let the files go to another drive |
| "was changed, or it is another version" | use a clean image of your USA disc. Discs on which these files were changed by another mod are refused |
| The browser did not open | copy the address from the text window into your browser |
| The new entry is not in Rio's list | add the folder that contains the `.json` file itself, not one above it |
| X does nothing on the team screen | you started the normal entry, or RetroAchievements hardcore is on |
| "Wrong hash" in the lobby | the match codes are different, or somebody does not have the mod. Compare them in the program: *build* shows it, and `sluggers-characters verify FOLDER` |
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

**On Linux, with real discs:** the export of all 77 characters; the mod with all 17, from disc images and from an unpacked folder; the whole window in Firefox and Chromium (version 2.0.2); damaged and wrong discs; and removing the mod. With version 2.1.0, the sounds of all 77 characters, from the disc image and from an unpacked folder: all 942 files are complete, and the image and the folder give the same ones. In Project Rio 2.3.0, offline, with version 2.1.0: everybody's voice on the team screen, and three games with all kinds of new characters, in which each spoke with his own voice and a stock Donkey Kong with his. An edited voice of Funky Kong was heard in a game too. Three normal games played only the game's own sounds. With earlier versions: two short games with ten different new characters, each followed by a normal game that was as it always is.

**A `.wbfs`, a split one and a `.ciso`,** with version 2.1.1 on Linux and real discs: the mod had the right match code from each of them, and the exports were the same as from the `.iso`. On Windows, with a made-up disc image without a game: the converters of Dolphin 2612 and Project Rio 2.3.0 showed the box for the `.wbfs` and the `.ciso` itself, and took the copy that the program makes of them without a question. Every byte was right.

**Version 2.1.2, on Linux and with real discs:** the mod in its three kinds and the export of all 77 characters, from the unpacked folder, the `.iso` and a `.wbfs`. Every file is the same as with 2.1.1.

**One stadium in the place of Mario Stadium, with version 2.2.0 on Windows 11 and real discs:** all ten were converted, and every triangle that was kept was found again in the finished file. In Project Rio 2.3.0, offline, all ten were played, each in part of a game against the computer: each alone, and Daisy Cruiser also in the mod with all 17 characters, but with none of them on a team.

**Pages of stadiums, with version 3.0.0 on Linux and real discs,** in Project Rio 2.3.0, offline, with the mod of all 17 characters and all ten stadiums: every new stadium was chosen from its page and played for about a minute, and the six stadiums of the game too. For each, the stadium in the game's memory and the place of its music were compared with the files. Several games one after the other in one sitting: new, normal, new, at night as well. The menu forwards and back, with R and with B. Nine innings in Daisy Cruiser, with six new characters on the two teams: the computer played both, 10 to 34, and Rio wrote its statistics. A scripted controller against the computer: three innings in Yoshi Park and five in Daisy Cruiser. Two programs on one computer played an inning against each other over a local connection, in our own test version of Rio, without a desync. Not tested: whole online games, the published Rio online, Windows and Mac.

**On a Windows PC and on a Mac with Apple's chip, with version 3.1.0 and real discs,** on 29 December 2026: the mod with all 17 characters and all ten stadiums got `F3116D02` on both, in about 6 minutes on Windows and under 3 on the Mac, there straight from the Wii `.iso` with the DolphinTool of Dolphin 2612. In Project Rio 2.3.0, offline: more than an inning in a new stadium on each, with new characters on the team, then out through the pause menu and into Daisy Cruiser, which had its own music. That was compared by the place on the disc and by the recorded sound, not by ear.

**On Windows and on a Mac with Apple's chip, with version 2.1.0 and real discs:** the mod with all 17 characters got the right match code on both, and the export of two characters with their sounds was the same on both. The same edited sound file gave the same match code on Windows, Mac and Linux.

**On Windows 11, with real discs** (version 2.0.2): the mod with all 17 characters and the export of two, straight from the Wii disc image, with the DolphinTool that Project Rio brings. The program found that tool by itself. All files came out byte for byte as on Linux. The entry started in Rio 2.3.0, the second page opened, and removing the mod left nothing behind.

**On a Mac with Apple's chip, with real discs** (versions 2.0.0 and 2.0.2, with the unpacked Wii disc): the mod and the export of two came out byte for byte as on Linux. One export was opened in Blender 5.3.1. In Rio 2.3.0, a new character was at bat.

**Online,** in our own test version of Project Rio and not in the official one:

- One inning between Windows and a Mac with version 2.1.0. Both sides had the same statistics, and more than 13 minutes of recorded sound were the same on both, byte for byte. The voices of the new characters were found in that recording. Before that, one inning with version 2.0.2.
- A bit more than two innings between Windows and a Mac with version 3.1.0, in Wario City, with a home run. The live game file was the same on both sides at the two points where it was compared, and all 995 desync checks of Rio agreed. The next match in the same lobby started in Daisy Cruiser with its own music.
- Two programs on one Linux computer: three games with eight new characters and, with version 2.1.0, one with sixteen. The longest had three innings. Both sides had the same statistics.

**Not tested:** online games in the official Project Rio, and long ones; a whole game on Windows or on a Mac without the network; on a Mac a build in the program's window by hand, and the warning at the first start; a real game disc as `.wbfs` or `.ciso` on Windows or on a Mac; Macs with Intel chips, except with the automatic tests; discs other than the two USA versions.
