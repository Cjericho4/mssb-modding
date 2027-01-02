# Working on MSSB + Sluggers DLC

For people who want to change or check the program. How to use it is in `GUIDE.md` and `AGENTS.md`. Which memory of the game the mod uses, for other mods: [MEMORY.md](MEMORY.md).

**Contents:** [Overview](#overview) · [The code](#the-code) · [File formats](#file-formats) · [Voices](#voices) · [Hazards](#hazards) · [The page "Mods"](#the-page-mods) · [Holes](#holes) · [Recipes](#recipes) · [The same result everywhere](#the-same-result-everywhere) · [Opening discs](#opening-discs) · [The window](#the-window) · [Other versions](#other-versions) · [Build and release](#build-and-release) · [What is not our own work](#what-is-not-our-own-work) · [Tests so far](#tests-so-far) · [Open points](#open-points)

## Overview

```
 Mario Super Sluggers                      Mario Superstar Baseball
 image                                     image
        |                                         |
   dolphin, image                               image
        |                                         |
    sluggers  -- models, pictures, clips --+   baseball -- patterns, animations, numbers
        |                                  |      |
     export                                make (one thread per character)
        |                                  |
  .glb .json .png                  29 recipes, clip table, character numbers
                                           |
                                    pack: custom.bin, customs.xml, .json entry
```

- **Export** reads a model with its clips and writes glTF. It needs only the Wii disc.
- **The mod** converts each character into the files that Superstar Baseball expects, and packs them. Rio adds `custom.bin` to the end of the game's archive `ZZZZ.dat` and puts the loader from `customs.xml` into memory, while the new entry runs. The disc image stays as it is.
- Nothing from a game is in this repository. Whatever is needed is read from the two discs at run time. A test looks for hidden data, see [Tests so far](#tests-so-far).

It is one Rust crate, with `unsafe` code only in `dialog.rs`, for the window of Windows for choosing files: a library, `sluggers`, and a program, `sluggers-characters`, that is the command line and the window.

## The code

All in `app/src`.

| File | Job |
|---|---|
| `main` | command line, help, exit codes |
| `server`, `app/ui` | the window |
| `update` | other versions of the program: the list on GitHub and the download. The only part that goes online |
| `change` | Mac and Linux: the change to another version, with a helper, what it watches, and the way back |
| `fail` | the four kinds of errors and their exit codes |
| `image` | reads disc images and Dolphin's RVZ |
| `dolphin` | finds and runs the person's DolphinTool, owns the temporary folder |
| `sluggers`, `baseball` | the two discs: is it the right one, where is what. `sluggers` also reads models and pictures |
| `names` | our names for characters, clips and joints |
| `num` | vectors, turns, rounding rules |
| `clips` | animation curves of both games |
| `export` | glTF, and `verify` for it |
| `job` | one character: recipe, discs, what was read so far |
| `skeleton`, `rig` | the character's joints in the older game; posing |
| `body`, `thin`, `lists` | the near and far body: weights, fewer triangles, drawing lists |
| `pictures` | pictures: resizing, compression, recolouring |
| `table`, `convert` | which clip becomes which animation; converting them |
| `hands` | the six files with hands, bat and glove |
| `faces` | the head from Super Sluggers' menu, and the name |
| `mii` | the head of a Mii: puts its parts together, paints the face, draws the picture for the menus |
| `sounds` | the voices: the Wii sound archive, `.wav`, the older game's sound files, limits |
| `edited`, `adpcm` | voices that a person changed: reading and checking the `.wav` files; packing them. Whole numbers only |
| `stadium` | a stadium for the older game: the whole way, the size limit, the check |
| `park`, `strips` | its model: reading both games' files, pieces with short numbers, triangle strips, writing |
| `sight` | which triangles no camera sees |
| `ground` | what the ball touches |
| `squeeze` | makes its pictures pack smaller |
| `music` | its music: reading BRSTM, 32,000 to 48,000 samples per second, repeating, packing as the GameCube's stream format |
| `hazards` | what gets in the way in some stadiums: the file with the models, the sounds and the code of `loader/hazards` |
| `pages` | the extra pages of the stadium menu: their pictures, names and texts, and the tables for the code in `loader/pages.s` |
| `font`, `view` | writing with a TrueType font; drawing a stadium from its model |
| `gpc`, `lzss` | the older game's model files and its compression |
| `pack` | the finished mod |
| `picks` | which colours can be picked on the team screen: a small assembler and the code for it |
| `codes` | warns about Gecko codes in Rio that change the same places |
| `make` | puts it all together: build, check, verify, remove |

The code that runs inside the game is separate, in `loader/`. See `loader/README.md`.

`make::character` is the best place to start reading: it is the whole way of one character in thirty lines.

## File formats

The knowledge is in the code that reads or writes the format. Names of fields are ours.

| Format | Where |
|---|---|
| Wii and GameCube disc: program, file list | `image::Image::find` |
| RVZ | `image`, after Dolphin's `docs/WiaAndRvz.md` |
| Super Sluggers: list of all files (in `main.dol`), models, joints, weights, textures | `sluggers` |
| Clips of both games: keys, curves, easing | `clips` |
| Superstar Baseball: file table, hand table, numbers, chemistry | `baseball` |
| Superstar Baseball: bodies and hand files | `gpc` for the file, `lists` for drawing lists and weight lists |
| Textures of both consoles: CMPR and the formats with palettes | reading in `sluggers`, writing in `pictures` |
| The older game's compression | `lzss` |
| Sound archive of Super Sluggers (BRSAR), and the recordings in it (RWSD, RWAR, RWAV) | `sounds::Archive` |
| Sound files of Superstar Baseball (MusyX: project, pool, sample directory, samples) | `sounds::Bank` |
| The mod for Rio: Riivolution XML, game entry, memory layout for the loader | `pack` |

Known from others before us: the [format notes](https://thatsrightigame.com/sluggers/format_docs/), [Sluggies-dat-tools](https://github.com/Jaws-git/Sluggies-dat-tools) and [MSSB-Export-Models](https://github.com/roeming/MSSB-Export-Models). No code was copied from them.

## Voices

Both games store a voice in the same way: DSP-ADPCM, 32,000 Hz, one channel. `build` copies the packed bytes. Nothing is encoded, so every system gets the same file. For `.wav`, `Wave::unpack` calculates with whole numbers only.

**Whose voice.** The Wii program has two tables: 0x80631550, 8 bytes per character, the third one is his "family" (0 to 40; colours share one), and 0x80631FD0, twelve sound numbers per family. `Disc::voices` reads them, so no list of ours is needed. Superstar Baseball has 32 families with one sound file each, and a list with one number per character ID (`characterSoundArray` in `game.rel`). To that number it adds the number of the moment.

**Which voice for which moment.** The number of the moment is the same in both games, with one shift:

| Superstar Baseball | Super Sluggers | Our name | When, in Superstar Baseball |
|---|---|---|---|
| 0 | `_v1` | `happy` | a well hit ball, scenes with the batter after a home run, a throw to a friend, a catch on the wall |
| 1 | | | never played |
| 2 | `_v3` | `charge` | the batter starts to charge |
| 3 | `_v4` | `annoyed` | the pitcher after a walk; the batter after a big swing that was the third strike |
| 4 | `_v5` | `strikeout_cheer` | the pitcher after a strikeout |
| 5 | `_v6` | `throw` | a fielder's normal throw, a charged pitch |
| 6 | `_v7` | `perfect_pitch` | a charged pitch that is let go at the perfect moment (`ChargePitchType` 3). There is no voice at a star pitch, for nobody: the code has a branch for it (`PauseSimulationFrameCount` 5), but it is never reached |
| 7 | `_v8` | `win` | most valuable player |
| 8 | | | never played |
| 9 | `_v10` | `lose` | the losers of a minigame. The new characters are not in minigames |
| 10 | `_v11` | `hurt` | hit by a pitch, tackled, a throw to somebody he does not like, the batter after a strikeout |
| 11 | `_v12` | `burnt` | burnt, or against a wall |
| 12, and the menu's own list | `_v13` | `picked` | picked on the team screen |
| | `_v14` | `unused` | nothing like it; only in Super Sluggers |

How we know: 12 families kept some of their old recordings, and comparing the sound itself finds 56 pairs. Some families use one recording for several moments, so not every pair says something, but the clear ones (Donkey Kong, Diddy Kong, King Boo, Paratroopa, Magikoopa) give this shift for 0, 2, 3, 5, 7, 9, 10 and 11. For 4 and 6 the length of the voices agrees best with this shift, over all 32 families (0.99 and 0.90 seconds, 0.43 and 0.46). And the Wii program plays the numbers in the same situations. No voice was judged by ear.

**Changed voices.** `build --edited-sounds FOLDER` reads a folder in the form of the export. A file whose samples are the original ones changes nothing, so its packed bytes stay the original ones and the match code too. Only a changed file is packed again, by our own encoder. Colours share one set of voices: two different versions for one set are refused.

**The ball on the bat.** In Superstar Baseball, a DK and a Petey have one sound of their own for every hit, instead of the normal ones and their voice. The new characters on their places do not. In Super Sluggers, Kritter and King K. Rool hit with an iron bat (three sounds, `bb_hit_iron_*`), and so they do here.

**Room.** The game has 8,387,328 bytes of sound memory. The worst normal match needs 7.96 million: 18 characters with the biggest voices in the biggest stadium. With the new ones it is 8.11 million. `sounds::fit` calculates this for every build. A sound file must also not be bigger than the biggest one of the game (252,928 bytes), because main memory is made for that.

## Pages of stadiums

The mod leaves every stadium of the game alone. The code in `loader/pages.s` does the rest while the game runs. It hooks seven places of `main.dol`, and stands in a task for the memory card that only the demo discs start (`loadSaveSlotTask`, 0x8003E8D8, 2,380 of 2,404 bytes). Until 1.0.0 it was behind `pack::marker`, where there is no room for the nights. The character loader and Rio's built-in codes use other places.

**The choice.** The game has seven stadium numbers, and many tables with a row for each. So a new stadium is played as stadium 0 in the day. Which one it really is stands in a byte of the settings that the game never uses, 0x800E8753: 0 for none, else the number of its file in the mod, from 1: first all days, then all nights. It counts only in an exhibition game (mode 0) with stadium 0 in the day. Every confirmation in the menu sets it or clears it, and so does the main menu.

**Files.** All of them go through `ARAMTransfer` (0x800A70DC). If the wanted entry is the one of Mario Stadium in the day, or that of its props, the code hands over ours. The game's tables stay as they are, so there is nothing to put back.

**Day and night.** Y changes the variable `night`, and the pages of the night are read in the same way as another page: on the disc, the pictures of all nights stand behind those of all days. The table `places` says which file is in each place, in the day and at night. So `stadium::PAIR` can share a place, and a stadium without a night has the same file twice. `tunes` and `lights` say which piece of music and which row of lights a file has.

- The night of a stadium of Super Sluggers is file 1 of its folder. Bowser Castle and Luigi's Mansion have the same model there as in file 0, Toy Field has none, and in the folder of Bowser Jr. Playroom it is a Mario Stadium at night with a mushroom on its board. The ground is the same file for both, and so is the music. Daisy Cruiser at night has no sky: it is file 159 of folder 137, with the moon and the sea. `park::join` puts the two together.
- The game's own Mario Stadium: its entry behind that of the day is a night, made for the minigames. The game takes it for a normal match if the byte behind the stadium's number (0x800E8706) is 1. Rio's code *Nighttime Mario Stadium* sets it too. We clear it as long as nothing is chosen in the menu, so an earlier choice leaves nothing behind.
- Lights on the players: `initStadiumLighting` and `setupStadiumAndPropLights` take the row of the stadium, 0 to 6, and in the minigames 7 more. `on_lights` gives row 7 at night. Rio's code alone leaves row 0 there.

**The score and the alpha test.** The game draws no fully clear pixels (0xF3 = 0x3C0000) and sets that nowhere again between the stadium, the effects and the score. The score, the count, the diamond and the portraits stand exactly 2 m in front of the camera and are tested against the depth. So every object of a stadium ends with that value (`GAME_ALPHA` in `park.rs`). Until 2.0.0 it ended with 0x3F0000, "always": then the clear pixels of an effect near the camera wrote their depth as well, and parts of the score were gone for a picture. Not with `--stadium`, which keeps the mod of 2.2.0. Measured in Project Rio, 56 places under the score: something nearer than 2 m in 14 of 59,805 pictures before, in none of 315,232 since, apart from the ground in the scene after a home run, where the camera stands half a metre above it.

**Music.** The game opens a stream by its number. Our pieces stand behind the game's own in `mario_01_h.adp`, each as long as that one, and the code sets start and length. The game's own piece needs its length too: otherwise the music of the normal Mario Stadium would go on into the first new one after 5 minutes. After a match the game keeps the opened piece, and starts it again if the next match has the same stadium number. So the code sets the start once more when the music starts (0x800A89F8). In 3.0.0 it did not: after Daisy Cruiser, Luigi's Mansion still had the music of Daisy Cruiser. No new files on the disc: the disc's list of files would grow, and it lies directly above the loader.

**Pictures.** The menu's file has everything about the six stadiums in one piece of 510,368 bytes: colour tables, names, small pictures, texts and the first of three previews. A page is that piece with other pictures in it. The page of the game is in `custom.bin` too, to come back to it. A page is read into free memory (8 MB are free there, with 17 characters) and copied when it is complete. Until then the buttons do nothing. A new stadium has one preview, and the second and third entry point to it.

**Empty places.** The cursor skips them, and R never picks one.

## Hazards

`loader/hazards` is a small program for the moving things of some stadiums. It stands in the file with their models, so it takes no memory in other stadiums. `on_file` in `loader/pages.s` hands over that file instead of the one of Mario Stadium, and puts `on_things` into the game's list of functions that set up a stadium (0x807C20B0 in `game.rel`). `on_things` corrects the addresses in the code, which are only known now, and starts it. `loader/hazards/build.py` compiles it with nothing but Rust and writes `data/hazards.json`.

The game has a frame for such things (`stadium_framework.c` in mssb-dtk): a list of objects with a place, a model and a function per frame. It draws them, gives them shadows, and copies them for replays. So everything that a hazard remembers stands in its object. Random numbers come from the game's `rng`: its seed is the same on both sides of an online game. The ball is not found by the triangles of the models, but by our own code, once per frame.

**Balls that would be foul:** a ball off a pipe beside the infield stays in play, as in Super Sluggers (0x8012F6AC asks nothing about the foul line). But this game guesses at the hit whether it will be foul (0x808909A4), and then the batter does not run. So `in_play` changes that guess to fair as soon as something of the stadium sends the ball another way. If it still comes down foul, it is foul.

**Fielders at a pipe** are pushed out of it and 4 cm a frame along it, to the side that they run to already (`push_out`). Until 2.1.1 it was always the same side, and where that and their own way cancelled each other, they ran in place.

**Throws:** in Super Sluggers a thrown ball touches only what has a mark for it (0x8012E3F4, 0x8012E4F0): pipes, Freezies, tables, Cheep Cheeps, graves and the Bob-omb. It passes the train, barrels, Bullet Bill, Chain Chomp, Thwomps and King Bob-omb, and manholes and King Bob-omb do not wake for it (0x802FFC74, 0x802F0160). Here it is the same: `ball_is_free` is any ball nobody has, `ball_is_hit` the same without throws. A table that a throw meets at the height of its top, 1.4 to 1.85 m, falls over, and the ball goes on.

**The rules** were read from the program of Super Sluggers, one class per stadium: `GmModel::CBbGimmickCtrlPeach` (0x802FC3B8 to 0x802FED7C) and `...Wario` (0x802FF148 to 0x80301B48). The places are written into memory by code that runs at the start (0x802FEEE0 and 0x80301B88). Distances in metres, times in frames of 1/60 second:

| What | Super Sluggers | Here |
|---|---|---|
| Freezies slide | 10 m to both sides, 600 frames there and back | the same |
| Ball against a Freezie | below 0.16 per frame it bounces off with 0.6 of its speed, at least 0.04 and at most 0.15; faster, or a throw: it breaks | the same. What a ball does after breaking one was not found: here it bounces off as well |
| A fielder at a Freezie | goes around it, and breaks it with his special move | goes around it, and breaks it with a dive: the older game has no such move |
| Pieces | 20 frames, 30 more flickering; how they fly is done by particles | the same times. The 14 pieces of the broken model fly apart |
| Star rings | only at night. A batted ball inside makes the stadium dark at once (0x802FD594): its colours times 8/255, those of players, Freezies and spotlights stay (0x802FB778). All rings are gone. For 120 frames the ball, its shadow, markers and trail cannot be seen (0x802FEAF4), and all fielders stop but the selected one, who covers a base, has the ball and some more (0x800E9D84). Spotlights on the selected fielder and the outfield, after 120 frames on the ball too. It ends with the first fielder who has the ball, or after 300 frames; then another ring can do it again | the same, see *The blackout* below. Until 2.1.1 a ring only switched nine spotlights on |
| Arrows | a ball on the ground gets 0.2 per frame, at night 0.45, in their direction. One arrow per play. They turn with every batter | the same |
| Manholes | armed in 10 of 100 cases, at night in 20. A ball within 8 m sets them off | the same |
| The lid | armed, it rattles (file 69, a loop of 50 units); then it rises for 120 frames, by a table (0x806A4FE8), and falls in 56 (0x806A5060), reeling (file 71, a loop of 12 units) | the same, with both tables and animations |
| Ball on a lid | bounces with 0.8 of its speed, 0.7 while it falls, at most 0.5. A ball that was falling is down then: who catches it has no out | the same. A lid that comes up under the ball also takes it along |
| A fielder in the water | is thrown over | the same |
| The water | drawn with particles | a column with the picture of the ponds in the adventure |

Bowser Jr. Playroom (`...KoopaJr`, 0x802F46E4 to 0x802F8558, places 0x802F8598) and Bowser Castle (`...Koopa`, 0x802ED8E0 to 0x802F44F0, places 0x802F4530):

| What | Super Sluggers | Here |
|---|---|---|
| Drawings on the floor | a batted ball within 11 m (Chain Chomp) or 10 m (Bullet Bill) and below 1 m, once in a play. 12 frames later it comes, if no fielder has the ball, at the place farthest from the ball | the same |
| Bullet Bill | rises by 0.3 per frame, a loop of 3.8 m in 60 frames, then 0.3 per frame to where the ball was, but never within 40 degrees of the line to home base | the same |
| Chain Chomp | waits 30 frames, then 300 frames with 0.2 per frame towards the nearest fielder, 5 degrees to and fro every 12 frames. Turns round in 18 frames at walls and 48 m from home base. Hops with 0.6, gravity 0.05 | the same, with a chain of 8 links. His mouth snaps and he nods all the time, 20 frames each |
| Both | throw fielders over; the ball bounces off with 0.95 of its speed, 0.2 to 0.5. Bullet Bill flies off when he has hit a fielder | the same |
| Thwomps | six places with two each. The ball goes back with 0.3 of its speed and counts as down, as after a wall: who catches it then has no out (0x802F7D10, 0x8012F6AC). 60 frames cracked, 30 falling apart, 30 until the second one is in front. One at a time. All are back in the next half inning | the same times. How the ten pieces fall is ours. Until 2.1.0 the ball kept its speed and was still in the air, so a catch was an out |
| King Bob-omb | his round: 900 frames, 40 m to both sides. If the ball is within 20 m and a fielder within 15 m, he throws after 60 frames: 45 frames of flight, up to 2 m beside the fielder, 48 to 90 m from home base. 240 frames until the next | the same. He flies (file 59) and throws (file 60) as there: the Bob-omb is at joint 30, his hand, and leaves after 60 frames; then he flies on at once (0x802F0660, 0x802F0984). Super Sluggers cuts from one animation to the other, here they are mixed over 8 frames |
| Bob-omb | bounces off walls, lies for 45 frames, explodes for 30 frames, 6 m wide. Fielders push it along; the ball and fire knock it away | the same. The explosion is that of the bombs in Piranha Panic: the game's own code (`bombBlast`) with its two pictures, which the program takes from the file of the minigames |
| Podoboos | four, if the ball is within 30 m and a fielder within 5 m of where they land. Speed 0.2 to 0.3, upwards 0.95, gravity 0.02. A fire of 5 m for 60 frames, 60 frames until the next | the same, the fire as a flat piece of lava. A Podoboo is two discs that look at the camera, the front one shrinks and grows (file 62). Drops fall off it (file 64), four at a time for each, in a fixed order in place of chance |
| The statue | awake for 40 of 100 batters in the last inning, 5 less for each inning that is left, at least 15. Who comes within 16 m to both sides and 16 m in front starts it: 30 frames growing, 30 full, 30 less. 24 degrees off the vertical, 20 to both sides, 40 across | the same. The flames are pieces of lava; a glow in the mouth instead of the eyes |

Yoshi Park (`...Yoshi`, 0x80301D94 to 0x80307680, places 0x803076C0) and DK Jungle (`...Donkey`, 0x802E6C60 to 0x802ED764, places 0x802ED7A4):

| What | Super Sluggers | Here |
|---|---|---|
| Pipes | six, 1.8 m wide around their middle, 3 m high. Against the side: half of the speed, and the ball is down. From above, still in the air (0x80305F0C): 12 frames, 45 and 12 later out of another one, 0.12 to the side and 0.08 up, within 22 degrees of a way that each pipe has. A throw touches a pipe only up to 1.5 m: it goes in and comes 45 frames later out of one of the two beside the infield, 0.14 towards it and 0.09 up (0x80305C38); higher ones pass | the same. Only a batted ball bounces off up to 3.2 m, as high as the pipe is |
| Piranha Plants (night) | come up in 50 frames if a batted ball that nobody has is within 20 m, turn by 0.3 rad per frame, snap for 30 frames at a ball within 7 m and 1.5 to 10 m high; the mouth has it within 1.68 m. Then the snap ends, 30 frames of chewing, 24 down, 45 on the way; another plant comes up for 50, swings for 65 and spits from 4 m, 5 m in front: 0.2 forwards, 0.1 down. About 232 frames in all. A ball that falls into a pipe at night: 24, 45, 50 and 65 (0x80304854, 0x80306184, the times at 0x8062CDE8 and 0x807995E8) | the same, with all six animations. Until 2.1.1 there were five poses, the times of the pipes by day, and the plants were faster: up in 10 frames, the mouth down after 15 |
| Train | 600 frames across (at night Wiggler, 450), 120 in the tunnels, always from left to right. Fielders fall over; the ball bounces off with 0.15 to 0.5 and is down (0x80303A60). A ball that no fielder had yet in this play and that comes into a car from above (a frame ago higher than 2.8 m, Wiggler 2.7; not the engine and not Wiggler's head) is a home run, or a ground rule double if it was down before (0x80303D9C), and rides along | the same, with boxes instead of circles. In both, the Yoshi train whistles once when it leaves the tunnel, and Wiggler does not. Super Sluggers also has a quiet sound of the wheels, which is left out. Home run and double are the game's own functions, as for a ball into the stands. The car is open up to 3.2 m (Wiggler 3.4), above that a ball flies over it. The ball rides at the foot of the car, where it cannot be seen, and stays in the tunnel. Of both trains only the wheels move by themselves, once round in 120 frames while they can be seen |
| Roots | up to 3.6 m high along the wall (surface 12). Players run over them: the game looks for the ground from 20 m up (0x80111AD0) | the same. `roots_load` lets the game look from 3.97 m instead of 1 m, only in this stadium, and `roots` lifts how high a fielder reaches by the height he stands on |
| Flowers | four to six of six places, new in each half inning. A batted ball within 8 m: 48 frames, then the scent for who is within 4.5 m. Day: dizzy for 120 frames. Night: 1.8 times as fast for 180 frames | the same, but this game has no dizzy players: they fall over. The clouds are its effects `aroma_b` (day, purple) and `aroma_a` (night, yellow with sparks) from file 10 of folder 160, 30 frames long, with a model for every second frame. The cloud stands nearer to the camera than there: seen from the cameras of this game it would hang behind the flower. By day the flower closes for 48 frames and opens wide as it puffs, at night it blows itself up: its own animations (0x802EAF54), all six files are the same |
| Cannons | both turn after the ball until somebody has it. In 40 of 100 plays, if the ball will land 40 to 75 m from home base, one shoots: when the ball falls and is more than 40 m from home base (0x802E8E84), unless a fielder had it before; the barrel comes 12 frames later, along a curve of seven points, first to that place, then across. It breaks at fielders and walls; the ball goes back | the same, with the animation of file 116 |
| Burning barrel (night) | sets on fire, and leaves a fire every 6 frames for 42 frames | the same |
| Donkey Kong (night) | awake for 12 of 100 batters: a ball within 15 m of (0, 70) lets the ground shake for 48 frames, and who is there falls | the same, once for each batter; his place on the temple is ours. He drums as long as he is awake, also before the pitch, until a fielder has the ball: a loop of 165 frames with the big drum (811) at 25, 69 and 107 and the other one (812) at 47, 85 and 129, twice as fast while the ground shakes (0x8062CB08, 0x80798F38). Super Sluggers plays them with volume 127 and 117, and almost everything else with 107. Ours: 127, 120 and 110. That was not enough: nearly all of their sound is at 56 to 60 Hz, which ears hardly notice and small speakers do not play. So the same recording is rebalanced (`Wave::rebalanced`): less below 85 Hz, more of the rest, peaks levelled, and each beat fades sooner. Just louder does not work: the recording is at the limit already, and overlapping beats go over it. When the ground begins to shake, the loop starts just before its first beat, so that five fast beats fit into the 48 frames |

Luigi's Mansion (`...Luigi`, 0x802F8804 to 0x802FA518) and Daisy Cruiser (`...Daisy`, 0x802DD9D4 to 0x802E6678, places 0x802E67A0):

| What | Super Sluggers | Here |
|---|---|---|
| The foul lines and batter's boxes | file 146, drawn with number 68. Its picture runs along the lines once in 250 frames | the last object of the park, so they are there without hazards too. `glow` moves the texture points. Not with `--stadium`: that keeps the mod of 2.2.0 |
| Graves | eight. Ball or fielder: 30 frames flickering, then gone; 60 frames later the ghost waits until the ball is within 10 m. All are back in the next half inning | the same |
| Ghosts | in 66 of 100 cases, after 12 to 30 frames, 2 m in front of the fielder with the ball, else of the nearest one. He is frightened for 90 frames and loses the ball; the ghost goes up. Three kinds, each once at a time. Not for Boo and King Boo | the same, but this game has no frightened players: he falls over. They wave for 90 frames, then turn round twice and go up. The code does the turning (`SPIN`), the poses the rest, and they stand closer where much happens (`GHOST_TIMES` in `hazards.rs`, `POSES` in `loader/hazards`: both must be the same) |
| Tables (day) | ten, in one of five orders for each half inning. From above the ball goes up again, with at most 0.5; from the side it bounces off with 0.3 of its speed. Both ways it is down (0x802E27EC). Fielders break them | the same. Breaking is file 148, 78 frames and 30 flickering. Three tables can break at once, each with a model; if there is a fourth, the pieces of the oldest lie down. Their light does not depend on which side is up |
| Cheep Cheeps (night) | four, with new places in each half inning, 70 m from home base within 30 degrees, free of the fielders. Each hops in a circle of 3 to 6 m, gravity 0.015, up 0.2 to 0.6 | the same, one in each quarter of that arc, circles of 3 m, up 0.2 to 0.4. Their fins flap in 46 frames, each fish by its own clock, which stands while it is gone. When one goes, ours shrinks; there it flickers and falls |
| Blooper (night) | when the sides change, but not before the first half inning: comes in 50 of 100 cases, left or right, or goes if he is there. So he stays for one half inning. 120 frames to come up, 180 until the ship leans by 5 degrees. A loop of 80 units at 0.3 per frame, turned by 50 degrees to the field. His two arms (file 151) come up, wave, lie down on the deck and let go, the long one (154) sways; the waves (156) roll in 200 frames. The stadium is turned, and players and ball are lifted by x * tan(angle) | the same, but the field stays flat: the cameras lean, see below. The sides change while the picture is black, and the 230 frames that he needs here pass while the score is shown. If it is skipped, `ship` ends them at once when it is black again, so every half inning starts with the ship as it should be. On the ground the ball rolls to his side. In 2.0.0 he came and went with the batters, and had two poses that took turns |
| His long arm | goes for a batted ball in the air, 45 m or more from home base, within 38 m of his place, once in a play: 18 m in 30 frames. If the ball is within 3.8 m of its hand, it goes towards (0, 40) with 0.8 of its speed, 0.2 to 0.5 (0x802E15A0, 0x802E1788) | hits every such ball after 30 frames, so the foot of the arm moves as far as that needs |

**What moves smoothly** (`Alive`, `Again`, `Clip` in `hazards.rs`; `act`, `pose`, `slide` in `loader/hazards`): the file has one model and the points of some poses of its own animations. The code lets the points slide from pose to pose, like the flames of the foul lines. That is smaller than a model for each pose. Pieces that stand still have no poses. `Alive` names the file, its objects and its clips. `Again` is the same once more for a thing that moves for itself, such as the six Piranha Plants: its own points, but the same pictures and poses. An object calls `act` once per frame with the animation and the time in it, and `pose` with the number of its model. One animation goes over into the next within 8 frames, except after `rest`. Everything stands in the object, so replays show the same. Animations of Super Sluggers run with 0.5 units per frame and in a circle, if nothing else is set (0x80371FD8, 0x804EFE38), and stand still while the thing is hidden.

Some change their shape without joints: Chain Chomp's jaw, the flowers by day, Blooper's waves. `clips::shapes` reads how much of which shape, `Model::reshape` adds it.

A model that moves keeps the light of its first pose. Where that would be seen, `posed_as` gives it another one. For the same reason the game's `alpha` of an object does nothing to our models: it goes into the light of the game, and ours have theirs in the colours of their points. Blooper's waves fade by these colours (`fade_waves`), in 16 steps. The blackout is quite black; in Super Sluggers 3 % are left.

**The blackout** (`rings`, `unseen`, `stand_still` in `loader/hazards`): a black box around the camera (`Dark`), drawn whatever the depth is. The game draws the last of its stadium objects that do not fade first, behind the stadium and before the players, so the box lies on stadium and sky only. Nothing in the game has to be changed back. The ball and its markers are left out while the box is drawn. The fielders are stunned for one frame, again and again, by the game's own counter for star hits (fielder + 0x1EF): they keep their tasks, and go on by themselves when that stops. Who is in the middle of a catch, throw, jump or dive ends it first, and who is within 6 m of a low ball may catch it.

**The ship leans** (`lean` in `loader/hazards`): the field of this game is flat in too many places to turn it. So the cameras stand on the ship and lean with it: the up vector of the two cameras (0x803C639C, + 0x88) is turned about the z axis. The game sets it only in `resetCameras`, when a match begins, and in no other place. Where the cameras are and what they look at does not change. The sky and the sea are turned back, so that they stay level: `stadium.rs` leaves a mark in the last eight bytes of the controls of these parts, and keeps their triangles that no level camera sees. Blooper and his arms are moved with the sea. The only difference to Super Sluggers: the players lean with the ship.

Some models have joints, or no shades of their own because Super Sluggers lights them while it draws. `hazards::posed` puts them into one pose of their animation and gives them their light. A second layer with an opaque picture is a highlight and is added to the first (`shine`).

**The switch:** 0x4E4F485A ("NOHZ") at 0x803C6650, free memory of the game, means no hazards. X on *Select Ball Park* writes it (`hazards_button` in `loader/menu`, which also draws both labels; for that it looks into the tables of `pages.s`), or a Gecko code. `load` then makes only object 0, which shows nothing, and in Luigi's Mansion lets the lines glow. The word is only read there, so it counts from the next stadium that is loaded. For the game's own stadiums, `no_hazards` in `loader/menu` makes the same changes in `game.rel` as Project Rio's code for hazardless stadiums, in exhibition games only, once that part is loaded and long before the stadium is. A place that does not hold its original word is left alone, so both codes work together.

Sounds: `sounds::stadium` adds them to the sound file of Mario Stadium, with numbers from 0x3000 on. Each stadium with hazards has a file of its own, so that only its sounds need sound memory. `loader/things.s` hands it over; it stands at 0x8003AFB8 because `pages.s` has no room left.

## The page "Mods"

Everybody gets the same mod, so that everybody has the same match code. What people want differently is a setting in the game. It stands in memory only: no file changes, and in an online game both consoles get the same buttons, so they have the same settings. The game sets them to 0 when it starts.

| Address | What |
|---|---|
| 0x803C664C | which team has a Yoshi, for `picks` |
| 0x803C6650 | the switch for stadiums without hazards, see *Hazards* |
| 0x803C6654 | Character Selection Behavior: 0 MSSB, 1 Hybrid, 2 MSS |
| 0x803C6655 | 1 = all Yoshis are one character |
| 0x803C6656 to 0x803C6658 | our row is chosen, our page is open, the setting under the cursor |
| 0x803C6659 | R on *Select Ball Park*: we have chosen for this one |
| 0x803C665A | 1 = duplicates and variants have chemistry |
| 0x803C665B | what `friends` has done: 0 nothing, 1 the new characters, because Rio's code is on, 2 everybody |

`loader/menu/main.rs` is the row and the page, written in Rust like the hazards. `build.py` beside it compiles it and turns the texts into the game's letters. `pack.rs` puts it behind the loader at the top of memory, with the code of `picks`, and corrects the addresses. It comes in at two places: where the game draws the texts of a layer (0x8003568C), and at the call of `mainMenu_update` in `menus.rel` (0x80641C38), which it changes itself once that part is loaded.

There is no picture of ours in it. `part` calls the game's own `drawUIElement` with the graphics of the main menu and of the options, which are both in memory there: the row is element 59 of set 2 and the orange mark element 55, the page is made of the background, bars, panel and buttons of the options. A button of the options has its word as its first part, so `blank` leaves that part out. The places and times were read from the running game. The words are drawn with `DrawText`, in the last of the game's 30 texts, which gets its old content back.

For *MSSB* the loader's own mark "every colour once" of each character is switched off, for *MSS* `picks` counts the colours of the older characters too.

**Duplicates and variants.** Everybody has 50 with himself and with his other colours; from 90 on it is good, and the game leaves out exactly 100 in its lists. `friends` writes 99, once and not in every frame: into the game's table (0x8034E9A0, 0xA0 bytes per character, chemistry from 0x3B) for each with himself and for the nine colour groups, 140 places like Project Rio's code, and into the loader's table of the new characters (`chem` and `pair` of `Def` in `page.c`) for each with himself, for his variants, and for the coloured Yoshis with Yoshi. Who is a variant of whom says `kin` in `Def`: the number of the colour group, but 0 for the Miis, whose colours only share a square and have numbers of their own with each other. `page.c` itself knows nothing of it. *No* writes 50 again, so all these pairs must have 50 in `character_numbers.json`; two tests in `pack.rs` look. If Mario has 99 with himself and it was not us, Rio's code is on, and the new characters follow. While a stand-in is in the game's table nothing is written.

**R on *Select Ball Park*.** The game lets its cursor jump six times among the six places that are shown. When that starts, `random_park` chooses a page, so that every stadium is as likely as the others, day or night, and the switch for the hazards. It asks `pages.s` for the pictures of that page (`WANTED`); that also keeps the cursor off empty places.

**A random team.** The game fills it in one of three ways: by chemistry with the captain, anybody, or two of each class. It always took the first colour, and knows only its own characters. `random_places` sends its three calls in `cssRandomFillRoster` to `fill`, which keeps the three ways but chooses from everybody whom the page "Mods" allows: first a character, then one of his colours that is still free. While a function of the menu runs, `page.c` lets the new characters wear the IDs of others. `fill` has `page.c` take that back, writes base ID and number, and has it put in place again: `loader` is a jump to `page` in `page.c`, which `pack.rs` writes behind the code together with the addresses of the loader's table and state. Challenge mode keeps the game's own way. The random numbers are the game's, so both sides of an online game get the same.

A new setting: a byte in memory, a row in `draw_page` and `page`, and the code that asks for it.

## Practice Mode

Only *Free Play* lets you choose: one character, on a grid that is drawn and moved by the same functions as that of the team screen. But it belongs to `game.rel`, nobody has a captain or a team, and one pick needs no stand-ins. So `page.c` keeps the pick in `State.prac` and gives the game the ID of his base.

| What | How |
|---|---|
| The page | **Z** (`PAGE_BUTTON`), because X is the hand there. In the minigames Z is free too, and Y is the superstar. `draw_z` in `loader/menu` writes *Z Page* beside the game's B and A |
| His numbers | `practice_loadCharacter` (0x806F31B8) copies the row of the base into the roster. For that moment the row is ours, mark included; everything that looks for the mark works from there on. Only the player's own pick comes with a hand, so the original characters of the lessons and the other fielders are not touched |
| Animations | practice has files of its own: 10 batting, 11 running, 15 and 18 pitching. For the original characters they hold clips of 2, 3, 16 and 5. `make` gives both the same file, so the mod does not grow |
| Memory | the buffers are made before anybody is chosen, for the biggest original character (`initMatchModelMemory`, kind 2). Character 52, who never plays there, lends his entries in the list of files, Mario his hands: see `largest` in `files.s`. That costs 277 KB of the game's memory, only in Practice |
| Hitboxes | the same code as in a match, `hb_mark` |
| Voices | the game keeps those of two families, one on top of the other, and does not load a family again that is there. `sound_practice` throws out the one of the base, or of another new character of the same family, before the game looks. Mario's are always there. Whoever is not loaded is silent, like the other fielders; so the Miis are, too |
| The best player of the last match | still stands in memory (0x80353B91), and the batter was taken for him. `files.s` does not look there in Practice |

## Holes

The console reads short lists of points with 8-bit numbers, and there 255 means "leave this point out". A mesh with more than 255 points needs 16-bit numbers. Up to 2.0.2 the hand files changed over only above 256. Tiny Kong's hand (174 points) and bat (82) have exactly 256 together: one point of the bat was left out, every strip that used it was turned inside out from there on, and the bat had holes.

So `rig::drawn` reads a finished file as the console does, and `rig::complete` compares the result with the triangles that were wanted, for every body and every hand file in every build. `tests/closed.rs` compares the finished characters with the discs: open edges, lost triangles, and the triangles of the bat. That is how the missing handle of Wiggler's bat was found.

A hand is one stiff piece here, but in Super Sluggers its end is blended onto the forearm. Where the hand reaches far behind the wrist, that end sticks out when the wrist bends. `"wrist": {"style": "round", "size": ...}` in a recipe pulls it in and closes it. Funky Kong and Tiny Kong need it.

The sleeve can be open too: Funky Kong's fur ends in a wide tube, and beside the bent wrist one looked into it. `"close": {"18": 19}` in `body` closes the end of the sleeve on bone 18 with a lid in its own colours, whose middle goes half with bone 19. With `"wrist": 12` the end of the hand that reaches into the sleeve is part of the body, in material 12: its inner end hangs on the forearm, its outer end on the hand, so it bends like the original. The lid then lies deeper in the sleeve.

## Pitching

A new character stands with the back foot on the rubber from the start (`Converter::stand`), and there as close as possible to where the ball leaves the base character's hand. From then on every step is the one of Super Sluggers. The game takes the ball from the hand, so a pitch takes up to 4 frames more or fewer to the plate than that of the base character (measured in Project Rio: Kritter and Wiggler more, King K. Rool fewer). The way back starts where he landed (`walk_back`). After a strikeout or a walk the game puts him where he stands, so these two clips start in the middle (`VERDICTS`). For five frames it would still mix in the way he had come with the pitch; `files.s` (0x8001BA38) switches that off for new characters, as the game does for all clips but those of pitchers and batters.

The clips between two pitches (waiting, tired, the stretch, taking the mound) stand on the rubber too. The stretch and the tired clip begin and end in the way he waits (`stretch` in `table.rs`), because the game mixes two clips for a moment only. Until 2.1.1 the stretch stood somewhere else, and everybody jumped by up to 1.8 m before and after it. Where a wind-up is shorter than the time until the ball leaves, he goes on waiting and glides into it (`wind`); before, he stood frozen. The same after the pitch: if it is over before the base character's, he goes on with the waiting clip that the game plays next (`afterwards`). Blooper stood still for 1.3 seconds there, because Boo's pitch is longer.

**Which hand has the bat:** the one whose fingers stay closed in all batting clips of Super Sluggers. That is the left one (joint 2) for most, and the right one (joint 3) for Wiggler and Tiny Kong: `"hand": "R"` under `hands.bat`. In the wrong hand, the bat goes through an open palm as soon as he swings.

## Recipes

`app/data/recipes/KEY.json` says how one character is made. There are three routes:

- **`full`** (9 characters): body, hands, bat, glove and clips come from Super Sluggers.
- **`like`** (3 coloured Kritters): another recipe with other pictures. `"like": "kritter"`.
- **`recolour`** (5 Yoshis): the older game's own character with new colours. `recolour` lists, per texture, which pictures give the old and the new colour, and `zones` where a part of the picture needs its own rule. `same_shape_as` is the uncoloured one in Super Sluggers.

A `full` recipe:

| Key | Meaning |
|---|---|
| `sluggers_folder` | his number in Super Sluggers, as `list` shows it |
| `base` | the character of Superstar Baseball whose place he takes in the game's memory: timing, voice, cameras |
| `model_scale`, `model_scale_why` | the game applies the size of the base; this makes up the difference |
| `skeleton.bones` | per joint: number, parent, kind, joint in Super Sluggers, track of its animation, what it is |
| `skeleton`, the rest | mirror pairs, order in the file, the joints on the middle line, hand and ground joints, helpers |
| `body.weights` | joint in Super Sluggers to joints here, with shares |
| `body.materials`, `texture_words`, `soft`, `glint`, `order` | how the parts are drawn |
| `body.rules` | which triangles get which material. The first rule that fits wins |
| `body.limits`, `thin` | the most bytes for the near and the far body, and what must not lose detail |
| `clips` | joints that move, fallbacks from the base, how far a foot may be under the ground, shifts |
| `clips.table` | the character's column in `table.rs` |
| `textures` | per texture: which picture, which cut-out, size near and far |
| `hands` | which clip and time gives each of the six hand poses; where bat, ball and glove are |

`table.rs` says for every animation of the older game which clip fills it, from when to when. It was made by looking at the clips.

`app/data/character_numbers.json` holds stats, chemistry and hitboxes, separate from the recipes, with a line on who made what.

**To add a character** (not tried yet with this program; the 17 recipes were made before it):

1. `export` him and look at joints, meshes and clips in Blender.
2. Copy the recipe of the most similar character. Set the numbers, then the joints: every joint with weights needs a line in `skeleton.bones` and in `body.weights`.
3. Add a column to `table.rs`, an entry to `character_numbers.json`, and the key to `RECIPES` in `job.rs`. A colour also goes into `GROUPS` in `make.rs`.
4. Build only him: in a small program of your own, `make::Order::new` with other `characters` and no `stadiums`, then `make::build`. The program stops if a file is bigger than the game's memory for it.
5. Look at him in the game: batting left and right, pitching, running, catching, the menus.
6. Write the new checksums, see the next part.

The loader has room for 32 characters (`counts` in `loader.json`). There are 29. More than 32 are not possible in this way: the game takes the file number, 96 to 127, for a signed byte.

## Miis

Super Sluggers has 24 bodies without a head, folders 95 to 106 for boys and 107 to 118 for girls, one for each of the 12 colours. The console's own library puts the head together while the game runs, from settings of 74 bytes and a file with all parts (folder 168, file 0: 18 lists of shapes and pictures). `mii` does the same once, while the mod is made:

- **Settings:** the six ready-made Miis stand in the program of Super Sluggers, at 0x80638338. `"mii"` in a recipe is the number of one: 0 green, 1 blue, 2 red, 3 yellow, 4 light blue, 5 pink. Each has two colours.
- **Face:** moustache, mouth, brows, eyes and mole are painted on one picture in this order, as in 0x8058DA34 to 0x8058E7A8. The pictures of the older game know only clear and solid, so the features stand on a narrow edge in the colour of the skin.
- **Head:** face, forehead, nose, hair and beard are put on joint 70, 0.012 of their size (0x803AD644). The sheet with the features is wider than the face. Only the triangles that show something are kept, because the console also hides what is behind clear ones.
- **Picture for the menus:** drawn from the head with the camera angle and the light of Super Sluggers (0x8058EABC), but larger.
- **Body:** stiff pieces, one per joint (`body.rigid_to_skin`). The hands are stiff too, so they stand in the hand files without fingers that move (`hands.hand_mesh`). Super Sluggers puts the bat through the palm; `hands.bat.grip` moves it 8 cm into the hole between the fingers.
- **Picture of the head:** Super Sluggers draws the features on a sheet in front of the face. Here its edges would show, because the light falls on it in another way. The picture lies on the sheet as if thrown from the front (0.01 per unit, exactly), so `head` puts it onto the triangles of face and forehead themselves, cut along the edges of the picture. Features and skin fill its upper three quarters, below are the plain colours. The line of the nose has a picture of its own, black with 16 steps of how solid it is (`"soft"` in the recipe).
- **Mario's fire:** the game sets the hand of a pitcher on fire who takes the mound as character 0. A line in `pokes.txt` makes it look at the file ID, so a Mii just bows, with the clip of Super Sluggers.
- **Voice:** none, as in Super Sluggers. They get twelve moments of silence, or they would speak like Mario.
- **File 12** is another one than that of all other characters: 22 clips instead of 24, and the first nine lie on their back. Nothing of it is used (`mii` and `idle` in `table`): he waits with clip 9 of file 8, cheers instead of the two clips at the end, and runs and waits normally where others run with their arms out or stretch.
- **Not built yet:** glasses, and wrinkles or make-up. The six ready-made Miis have none.
- **Stats, chemistry and hitboxes** by clutch. The chemistry: whoever is good with the Mii of one colour has, with every other Mii, the number that these two colours have with each other.
- **Sides:** a Mii says himself whether he is a boy or a girl. Girls bat left, boys right, and all throw right, as in the table of Super Sluggers (0x806CE9A8, 142 bytes per character). `sides` in `make` puts it in; `"throws"` and `"bats"` in `character_numbers.json` would win.

## The same result everywhere

In an online game every computer calculates the game for itself. If one byte of a character differs, the two games drift apart. So Windows, macOS and Linux must build identical files. This is not a matter of course: the older Python version of the export gave other last digits on a Mac than on Linux.

The rules that make it work:

- **No sine from the system.** `sin`, `cos`, `acos` and `atan2` come from the `libm` crate, which is compiled into the program (`num.rs`). Everything else is plus, minus, times, divided and square root on `f64`, which the IEEE 754 standard fixes to the last digit. Do not use `f64::sin`, `powf`, `exp` or `mul_add`; the Rust compiler does not join multiplications and additions on its own.
- **No rounding on the edge.** Where a number is turned into a whole number, compared with a limit or used to choose the smallest, it goes through `num::snap` first (nine decimals). `thin` uses `num::fine` for its costs. So even different digits far behind the point would not change a decision.
- **Fixed order.** Threads work on whole characters and share nothing. Sums run in the order of the file. Lists that decide something are sorted, and maps that are written out are `BTreeMap`.
- **No outside library for pictures.** Resizing and compression are in `pictures.rs`.

How it is checked:

- `tests/same_everywhere.rs` runs these parts on made-up data and compares fixed checksums. It needs no disc. The workflow runs it on Windows, on Macs with Apple's chip, on the Intel version for Macs, and on Linux.
- `app/data/expected.json` has a checksum per character, and three per stadium: file, music and picture. Toy Field has a fourth, for its file with `--stadium`. If a build differs, `build` says so in `differs_from_reference` and ends with exit code 1.
- `checksums/` lists all files that come out of the two USA discs.
- The match code is the first eight digits of the SHA-256 of `customs.xml`, which contains the SHA-256 of `custom.bin`, the numbers, the hitboxes and the loader.

After a change that is meant to alter the result:

```
cargo run --release --example parts all MSSB.iso SLUGGERS_OR_RVZ OUT > new.json   # then: data/expected.json
sluggers-characters build ... --out MOD        # then: checksums/mod.sha256, and the match code in GUIDE.md and AGENTS.md
sluggers-characters export ... all --out OUT   # then: checksums/exports.sha256
```

Also raise the version in `Cargo.toml`: players compare it. The version itself is in no file that is compared, so a new version alone does not change the lists.

## The entry in Rio's lists

The mod is a second entry in Rio's game list: a `.json` file with a name, a maker, the path of the player's disc and our `customs.xml`. It has the name of the original game. In the window for hosting an online game nobody can tell the two apart, but with another name the lobby of Rio 2.3.0 loses buttons: `NetPlayDialog::UpdateLobbyLayout` compares the exact text "Mario Superstar Baseball (GYQE01)" and takes everything else for Mario Golf (no *Night Mario Stadium*, *Disable Replays*, *Fast Reset*, *Random Stadium*). A change in Rio could compare the game ID there instead. The rest of Rio looks at the game ID (settings, Gecko codes, textures, stat files) or at the contents (the check in the lobby).

Rio remembers every entry by the path of its file and does not read the file again when it changes. So the line with the maker, which lists the characters, stays the old one if you build again with other characters into the same folder, until you choose *View, Purge Game List Cache*. The game itself is always the new one.

## Opening discs

A Wii disc is encrypted. The key for that is Nintendo's and is not in this program. Dolphin opens the image instead: `DolphinTool convert` writes an RVZ file, in which Dolphin stores the game's data already decrypted. `image.rs` reads that.

We chose `convert` and not `extract` for two reasons: `extract` cannot take out `main.dol` alone, only the whole disc, and the DolphinTool that comes with Project Rio 2.3.0 for Windows is reported to have `convert` but no `extract`.

- Read directly: `.iso`, `.gcm` and `.ciso` of GameCube discs, `.rvz` without compression or with Zstandard, and, only for our own tests, folders of unpacked Wii discs.
- Through DolphinTool: Wii `.iso`, `.gcz`, `.wia`, `.rvz` with another compression.
- Through a copy and then DolphinTool: Wii `.wbfs` (also split) and `.ciso`, see below.
- Dolphin's Mac app contains the tool since release 2612. Rio's Mac app does not.
- `dolphin::find` lists the places it looks at. It starts the tool with `-u`, so that Dolphin's own files stay in the temporary folder too.
- The copy is not packed (`-c none`). For Dolphin that makes no difference (4.3 seconds, packed 4.3 to 4.4), but this program must unpack what it reads, and it reads almost everything twice, for the checksums and for the work: opening a packed copy and exporting one character took 4.1 to 4.7 seconds, with a plain one 0.7 to 1.0. The plain copy has 1.63 GB, the packed one 1.25 GB. `dolphin::way` decides: packed only if there is not enough space for the other. For a `.wbfs` or `.ciso` it counts the GCZ file too, which is there at the same time.
- `dolphin::Work` deletes the temporary folder when the disc is closed. `dolphin::guard` does the same for Ctrl+C and a closed text window.

**WBFS and CISO** leave out the unused parts of the disc and do not say how big it was. Dolphin's `convert` checks the opposite with `ASSERT(infile->GetDataSizeType() == DataSizeType::Accurate)` in `WIABlob.cpp`. On Windows a box asks "Ignore and continue?"; without a window the answer is always no, and the tool crashes. Dolphin's own window does not offer *Convert File* for these files. So `container.rs` reads them itself and first writes a GCZ file into the temporary folder, a format that states its size: used blocks as they are, empty ones packed to a few bytes each. It is about as big as the container, and the tool converts it without a question. An `.iso` with holes would need no format at all, but on Windows it takes the full 4.7 GB. The size is that of a Wii disc with one layer, or with two if something is used behind the first. A new version of this part must be tested with a tool that has no window: only there the fault cannot be clicked away. `examples/container_copy.rs` writes the copy alone.

RVZ stores the disc's padding as a recipe for random numbers. We fill in zeros, because no file that we use has padding in it; the checksums of the files would show it.

## The window

The program serves one page on `127.0.0.1`, on a free port, and opens the browser. The address holds a random key after the `#`; every request must carry it, and the `Host` must be right. So no other website can use the program. The page may load nothing from elsewhere (Content-Security-Policy) and stores nothing in the browser.

`export` and `sounds` work on several characters at a time, like `build`. `workers::in_order` gives out the characters in order and hands back the results in order, so text, progress and errors look as if one thread had done it. If one character fails, all before it are finished. Some after it may be there too.

Long work runs in a thread; the page asks `/api/job` five times a second. The program ends with *Quit*, or after two hours without use.

*Choose* and *Change* open the window of the system (`dialog.rs`): the COM object `IFileOpenDialog` on Windows, `osascript` on a Mac, `zenity` or `kdialog` on Linux. No library is used for it. If there is none, or with `--own-list`, the page shows a list of its own. `tests/window.mjs` uses that, because nobody could click in the other one.

`build` works on up to four stadiums at a time. The longest part of a stadium was to find out which triangles no camera ever sees. The discs are the same for everybody, so the answer is too: it is in `data/seen.json`, with nothing of the game in it, only a yes or no for each triangle and how many pixels each picture fills. `sight::find` takes it if the checksum of everything that it depends on is the same, and looks for itself if not. After a change to that part: `cargo run --release --example seen MSSB.iso SLUGGERS.rvz data/seen.json`.

The idea comes from Park Editor in the same repository.

## Other versions

`update.rs` reads the list of releases of this repository with the `curl` of the system, so there is no network library in the program. It takes only what fits all of this:

- the tag is `sluggers-characters-VERSION`, with three numbers;
- the file is `MSSB-Sluggers-DLC-VERSION-Windows-x64.zip` (up to 2.1.0 `-Windows.zip`), `-Mac.tar.gz` or `-Linux.tar.gz`. The versions 2 and 3 have other names, on purpose: they are older than 1.0.0;
- GitHub gives a SHA-256 for it.

**So a release must keep these names, and its number must be higher than all before.** The tick *pre-release* on GitHub makes it a "test build" in the window; without it, it is a "finished release".

**The numbers 2.0.2, 2.1.0 to 2.1.2, 2.2.0, 3.0.0 and 3.1.0 have a tag of the old Sluggers Characters.** So a tag gets one more zero: `sluggers-characters-2.1.00` is 2.1.0, `sluggers-characters-2.1.01` is 2.1.1. The updater reads numbers, and the names of the files stay plain. All versions since 1.0.1 read it that way.

**On Windows, the file is `MSSB-Sluggers-DLC-VERSION-Windows-x64.zip` since 2.1.1.** 2.0.0 and 2.1.0 look for `-Windows.zip` and put it in place by themselves. That ends badly, see below, so they must not find a newer one. The list still knows both names.

**On Windows, the browser gets another version** (`server.rs`, `update`), and the program ends. A first 2.1.1 with the helper of Mac and Linux was tried on Windows: after it had written the 2.1.0 that Windows Defender blocks, Defender took the helper too, and then the program that had worked. A copy of the same program had been clean before. So we think that it is this behaviour of a program without a signature, not something in the file; it is not proven. Do not bring it back before the program is signed. Do not look for ways around the scanner.

**On Mac and Linux, the change is `change.rs`,** since 2.1.1. It is not in the Windows program. The program copies itself to `NAME~update`, becomes that copy with the hidden command `change`, and the helper opens the same address with the same key, so the page stays alive and asks it for each step. It downloads, checks the archive, takes only known names out of it, writes `NAME~new`, lets it say its version, writes `NAME~old`, and moves the new one into the place in one step: there is always a whole program. Then it starts it at a port that it knows and watches for 30 seconds if the file is there, the process runs and the page answers. After any snag it puts itself back, for it is the version that worked. What the helper has to know comes in the environment, `SLUGGERS_CHANGE`, and the address of the file is checked again. At the end it waits for the new program, because the terminal waits for the helper.

`tidy` runs at each start. If a helper is there, it is the first start after a change: the helper goes, `NAME~old` stays. Otherwise `NAME~old` goes. The texts beside the program are replaced only after the 30 seconds, and only if `AGENTS.md` there is that of the running version.

**Before each release:** scan the Windows file that GitHub built, not one of your own. `MpCmdRun.exe -Scan -ScanType 3 -File FILE -DisableRemediation` only looks. With 2.1.0, Defender took the file of the release and not our own build of the same source.

## Build and release

You need Rust (edition 2024). The Linux program for others is built with `--target x86_64-unknown-linux-musl`, and for that also `musl-gcc` (package `musl-tools`). For the test of the window also Node 22 or newer and Chrome, Chromium or Edge. No game.

```
cd app
cargo test --release
cargo build --release            # target/release/sluggers-characters
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
node --check ui/app.js
node tests/window.mjs target/release/sluggers-characters    # the window in a real browser
python3 third_party.py           # after a change to Cargo.toml: writes THIRD-PARTY.md
```

Eight tests need your own discs. They are left out unless you ask for them, and write only into a temporary folder:

```
export MSSB=.../baseball.iso  SLUGGERS=.../sluggers.rvz  BRSAR=.../unpacked/DATA/files/sound_NA/MY2.brsar
cargo test --release -- --ignored
```

They compare the meshes with the original (holes, lost triangles, bats), the sounds of the export, all voices of the mod before and after our encoder, and the match codes of this version.

The workflow `.github/workflows/build-sluggers-characters.yml` does this on GitHub's computers and offers three downloads:

| Download | What is in it |
|---|---|
| Windows | `MSSB + Sluggers DLC.exe` for x64, with the C runtime inside. Cargo allows no spaces in a name, so the workflow renames the program |
| macOS | one program for Apple's chip and Intel, macOS 11 or newer, signed only for itself ("ad hoc"), not by Apple |
| Linux | x64, linked with musl, so that it starts on any distribution. With the allocator mimalloc: in musl's own, all threads wait for one lock, and most of the time was lost there. The other systems keep theirs |

All three hold the guides, the licences and the checksums. A release: raise the version, run the workflow, build the mod once with real discs from each download, compare the match code, then publish these files.

Never commit or upload what `export` or `build` write. `.gitignore` names the usual endings.

## What is not our own work

| What | Where | Why it is there |
|---|---|---|
| Stats, chemistry and hitboxes | `data/character_numbers.json` | by clutch, used with permission. Body heights and the numbers for being hit by a pitch are ours |
| The method for the stadiums, and the converter that ours was written after | `stadium`, `park`, `strips`, `sight`, `ground`, `squeeze` | from the stadium porting guide by Thanners |
| Single original instructions of Superstar Baseball, 4 bytes each: 118 places, 58 different ones, 5 more for the stadiums and 5 for the choice of colours | `data/loader.json`, `data/pages.json`, `picks.rs`, `loader/` | the loader compares them before it changes a place, and does the replaced ones itself. Every Gecko code holds the same kind of data |
| Addresses and offsets in both games | `loader.json`, `sluggers`, `baseball`, `pack` | to find things on the player's disc |
| Joint numbers, clip numbers, material words, two play sizes, 13 short lengths at the hands, places in the Yoshi pictures | recipes, `table.rs`, `names.rs` | facts about the games that a converter needs |
| Libraries | `Cargo.toml`, `THIRD-PARTY.md` | compression, checksums, JSON, `libm`, Ctrl+C, free space, memory on Linux |
| Two fonts, Inter and Rajdhani | `ui/`; the names of the new stadiums are written with Rajdhani | Open Font License |

The loader's machine code, the small letters it shows and its message are ours. Its source, in C and assembler, is in `loader/`, with a README of its own. It gives exactly the `loader.json` that the program uses.

Nintendo's models, pictures, animations, sounds and program code are not in here and must never be.

## Tests so far

Only what was really done. "Real discs" means both USA discs. A row without a version was done with Sluggers Characters 2.0.0. The versions 2.0.0 to 3.1.0 in these rows are older than 1.0.0: the program got a new name and started again at 1.0. MSSB + Sluggers DLC 2.0.0 is always called that here. 1.1 to 1.7 were never released. The mod files are the same in 2.0.0 to 2.0.2; 2.1.0 has new ones, because of the voices, and 2.1.1 to 3.1.0 have those of 2.1.0, if there is no stadium and no `--picks`. With `--stadium`, 3.0.0 and 3.1.0 have those of 2.2.0.

The window of 2.0.0 and 2.0.1 did not work: a typing mistake in `app.js`, made after the window had been tested. Nothing was published with it. Since 2.0.2, `tests/window.mjs` opens the window in a browser on every system. If you change anything in `ui/`, run it, and go through the whole window once by hand.

| System | What | Result | When, how often |
|---|---|---|---|
| Linux x64, real discs | Export of all 77 characters: same content as version 1.0 in 154 of 154 `.glb` files, largest difference 5e-13 | right | 26 Dec 2026, once. All 564 files repeated from the disc image: identical |
| | An export opened in Blender 5.0.0, without a window | 95 joints, 145 clips, 3 pictures | once, Funky Kong |
| | All 17 characters against the older Python converter | 135 of 135 character files and 17 of 17 menu files identical | once, plus the match codes of three selections |
| | The mod from: folder, Wii `.iso`, `.rvz` without compression and with Zstandard; the other game as `.iso`, `.rvz` with Zstandard and with LZMA2, `.gcz` | always match code E8FF8FE2 | once each; the `.iso` pair four times |
| | The same in two folders, with 1 and 8 threads, and as the musl build | identical files | once each |
| | DolphinTool of Dolphin 2503 (from a Linux package) and 2609b (from Flatpak, found by the program itself) | `convert` works, nothing left in Dolphin's own folder | 2503: every image above that needs it. 2609b: one export |
| | Project Rio 2.3.0, offline: menus, a 3-inning game with five new characters, then a normal game in the same sitting. All players' files, stats, hitboxes and the loader were compared in memory during the game | right. The normal game uses only the original files | twice, with ten different new characters, once with the `.rvz` as the game. In the first run the test list had more decimals for the strike zone of King K. Rool than the program (difference below 0.000001) and reported that |
| | Version 2.0.2: the window in Firefox and Chromium, with both disc images. Discs mixed up; no DolphinTool, then one chosen; export of one; stop; build of all 17; match code and *Copy*; remove; quit | right, no script error, nothing left behind. The export and the mod match `checksums/` | once in each browser, 26 Dec 2026. *Show the folder* was not tried |
| | Cut off, changed and wrong discs, wrong numbers, too little space, Ctrl+C, SIGTERM and SIGHUP while the disc is being opened | refused or stopped, nothing left behind | once each |
| | Version 2.0.2: the mod with all 17, with and without the new hitboxes; the export of all 77 | E8FF8FE2 and BDFE6324, mod files as in 2.0.0. Exports as in 2.0.0, except that the `.glb` files no longer name the version of the program | once |
| Linux x64, no disc | The loader built from its source, with freshly fetched tools | exactly `loader.json` | 26 Dec 2026, several times |
| | All automatic tests, and the workflow's Linux steps run by hand | pass | several times |
| Windows x64, macOS (Apple chip, and Intel through Rosetta), Linux x64, on GitHub's computers, no disc | The workflow: all automatic tests with the calculation checksums, and a first use of the program; since 2.0.2 also the window in a browser | pass on all | 26 Dec 2026, versions 2.0.0, 2.0.2 and 2.1.0 |
| macOS 27.2.1, Apple M5 Max, real discs (the other game's `.iso`, the unpacked Wii folder), version 2.0.0 from the workflow, command line | All 17 characters, in two folders, one with accents in its name; and once with `--stock-hitboxes` | E8FF8FE2 twice, BDFE6324. All mod files match `checksums/` | 26 Dec 2026, once |
| | Export of 74 and 84 | 15 of 15 files match the `checksums/` of 2.0.0 | once |
| | 74 opened in Blender 5.3.1, without a window | 95 joints, 145 clips, 3 pictures | once |
| | Wrong disc, missing file, a text file named `.iso`, no DolphinTool, a folder without write access; the Wii `.iso` without DolphinTool | clear messages, right exit codes | once |
| | `remove` | nothing left, both discs unchanged | once |
| Linux x64, real discs, version 2.0.0 from the workflow | The mod from both disc images, then `remove` | E8FF8FE2, discs unchanged, nothing left | once |
| Windows 11, Intel Core i9, real discs (the complete Wii `.iso`), version 2.0.2 from the workflow | The mod with all 17, in the window, with the DolphinTool of the portable Rio 2.3.0. The program had found the one of the installed Rio by itself | E8FF8FE2, both files match `checksums/` | 26 Dec 2026, twice |
| | Export of 74 and 84, with each of the two tools | 15 of 15 files match `checksums/` | once each |
| | Project Rio 2.3.0, offline: the entry starts, the second page opens, new characters can be picked, a Kritter changes his colour | right. No whole game | once |
| | Discs in both orders, an empty `.iso`, a folder that cannot be made, `remove` | right, nothing left | once each |
| macOS, Apple chip, version 2.0.2 | The mod with all 17; Project Rio 2.3.0, offline: Funky Kong picked and at bat | E8FF8FE2, right. Stopped after the first out | mod twice, game once |
| Linux x64, two programs in NetPlay on one computer, a private test version of Rio based on 2.3.0 | Lobby with the same mod, without the mod, and with the other hitboxes | "OK"; "Wrong hash"; "Wrong hash" | once each |
| | Whole games with eight new characters on two teams: 3 innings and 1 inning with 2.0.2 on both sides | the same picks, marks, stat files and game states on both sides, no desync | two games |
| | A normal game in the same session after a game with the mod | right, all file tables as in the original | once |
| | Guest with the mod and the disc in other folders | accepted, right | once |
| | Version 2.1.0: a whole game with 16 new characters at once, 3 innings | the same statistics and 312 game states on both sides, the same sounds in memory, 1.75 MB of sound memory free, no desync | once |
| Linux x64, version 2.1.0, Project Rio 2.3.0, offline | Every sound that the game starts was written down by a small test code, with the place in the game that asked for it, and compared with who is speaking. The emulator's recorded sound was compared with the recordings from the Wii disc | |
| | All 17 picked on the team screen, and a stock DK | everybody his own voice | once each |
| | Four games of 3 innings, computer against computer: Funky Kong against a stock DK; and all other new kinds, up to seven at a time, with a stock DK in the same team | every voice belongs to the right one, none is missing in memory. Those of the first two games were also found in the recorded sound, always 0.04 to 0.06 seconds after the game starts them | once each |
| | Three normal games with the mod switched on, one of them right after a game with new characters | 560, 598 and 768 sounds, all in memory, none of the new ones | once each |
| | A changed voice: Funky Kong's `happy`, played backwards | the recorded sound fits the reversed voice, not the original; his other voices are the original ones | once |
| | Funky Kong with the controller: charged and perfect pitch, strikeout, striking out; best player (made so by a memory write, a Kritter became it by himself) | his own voices | once or more each |
| | Tiny Kong and Wiggler at bat, 80 to 90 pictures each: walk-up, stance, charge, bunt, swing, running; Tiny Kong also batting left-handed | bats without holes, wrists closed. The same pictures of 2.0.2's files show the holes | once each |
| Linux x64, version 2.1.0 from the workflow | The mod with all 17, the export of all 77 with sounds, `remove` | 0F338AAC, 1,506 of 1,506 exported files match `checksums/` | once |
| Windows 11 and macOS (Apple chip), real discs, version 2.1.0 from the workflow, command line | The mod with all 17 | 0F338AAC on both | once each |
| | Export of 74 and 84 with sounds, and their sounds alone | 39 of 39 and 24 of 24 files the same on both | once each |
| | A changed `picked` of Funky Kong. First the same command, 3 dB quieter, with FFmpeg 7.1 and 9.1: the two programs gave different samples, so two match codes. Then a calculation in whole numbers, each sample halved: the same file | the same file gives the same match code, on Linux too | once each |
| Linux x64, real discs, version 2.1.1, a DolphinTool (2503) without a window | The mod with all 17 from a `.wbfs`, a `.wbfs` split in two and a `.ciso`, the other game as `.iso` and as `.ciso`. The same with 2.1.0 to compare | 0F338AAC and both files right each time. 2.1.0 fails with all three | 26 Dec 2026, two or three times each |
| | The two other kinds of the mod from the `.wbfs`; the export of all 77 from the `.wbfs` and from the `.ciso` | 646E89FF and E8586004; 1,506 of 1,506 files match `checksums/` each time | once each |
| | The window in Chromium with the split `.wbfs` and the other game as `.ciso`: exports, sounds, the mod with a changed sound | right, no script error | once |
| | Containers cut off, a missing second part, a `.wbf1` chosen, 1.6 and 2.6 GB of space, Ctrl+C at four moments of both steps | refused with the reason, or stopped. Nothing left behind | once each |
| | A made-up disc without a game as `.wbfs` and `.ciso`: the tool alone, and with our copy | alone it asks and crashes; the copy converts, and the SHA-1 of the whole disc is right | once |
| Linux x64, 12-core desktop (Ryzen 9 3900X), real discs, version 2.1.2 from the workflow, 8 characters at a time, against 2.1.1 | The mod with all 17, from: unpacked folder; `.iso`; `.wbfs` | 0F338AAC each time. 3.1 seconds, 2.1.1 needed 17; 8 against 27; 14 against 34 | 26 Dec 2026, twice each |
| | Export of all 77, from the same three | 1,506 of 1,506 files match `checksums/` each time. 3.5 seconds, 2.1.1 needed 36; 12 against 49; 15 against 56 (middle values). In one round 2.1.2 needed 21 and 29 from the images, while the disk was probably still writing older files | folder twice, images five times |
| | The two other kinds of the mod; export of all with `--jobs` 1, 2, 4 and 8 | right, the same files. 20, 11, 6 and 4 seconds; 0.2, 0.3, 0.6 and 1.0 GB of memory at most. Building needs 1.0 GB, with 2.1.1 0.5 | once each |
| Windows and macOS in NetPlay over a private connection, our own test version of Rio based on 2.3.0 | One inning with 2.0.2, one inning with 2.1.0. The inputs came from a script. With 2.1.0 Kritter, Funky Kong and a stock DK in one game; the last run was a walk | the same statistics on both sides, no desync | one game each |
| | The recorded sound of the game with 2.1.0 | 805 seconds in common, the same bytes on both. In it: seven voices of the team screen, `charge`, `throw`, `perfect_pitch`, `strikeout_cheer`, `hurt` after a strikeout, `annoyed` after a walk, `win`. Found by comparing the waveform, nobody listened to all of it | once |
| | Tiny Kong's and Wiggler's bats, on Metal and Direct3D 12 | closed, and the grip is there, from the angles that the game showed | once |
| Windows 11, real discs, version 2.2.0 built by hand | All ten stadiums: converted, every triangle that was kept found again in the file, music included. Mods without a stadium | right. All 17 without a stadium still give 0F338AAC | 28 Dec 2026, each stadium several times: the same match code each time |
| | Project Rio 2.3.0, hidden, offline, against the computer: all ten stadiums, and Daisy Cruiser and Luigi's Mansion with all 17 characters | about an inning each, no crash. Faults found there and repaired: a black patch and a hidden drop spot in Luigi's Mansion, streaks in the sky of Mario Stadium, chalk lines in Wario City. None of the new characters was on a team | once or more each |
| | The recorded music of all ten, compared with ours by computer | the right theme, sample for sample. The start again after 5 minutes was not reached | once each |
| | The window by hand in the browser of the Claude app: discs, stadium, music, build | right, no script error. `tests/window.mjs` was changed, but not run: no Node there | several times |
| Linux x64, real discs, version 3.0.0 built by hand | The eight tests with real discs, and the window with both discs | right | 28 Dec 2026 |
| | All 17 with all ten stadiums; one stadium from the unpacked folder and from the `.iso` | the same files each time, CE45B6E3 with all of them. 600 seconds with 4 cores, at most 0.8 GB of memory (GNU time), 198 MB on the disk | three times, the others once |
| | Without a stadium: the three kinds. `--stadium` with Daisy Cruiser alone, and with Luigi's Mansion and all 17 | as before: 0F338AAC, 646E89FF, E8586004; 3E1BFD27 and A702D649 as with 2.2.0 | once each |
| | Project Rio 2.3.0, offline, scripted controllers from the title, the mod with everything: all ten new stadiums and the six of the game, each for about a minute | right. The solid part of the stadium in memory was compared with the file, the place and length of the music on the disc with the plan | once or more each |
| | The menu: all pages forwards and back, every place, R, B, back from the game settings | right. After coming back, the pictures of the first page in memory are the original ones, byte for byte | several times |
| | One sitting: Peach Ice Garden to the end, Mario Stadium at night to the end, Toy Field; another one: Luigi's Mansion, then Mario Stadium in the day | right. With Rio's code for the night switched on, the new stadiums stay in the day | once each |
| | The music of the normal Mario Stadium, recorded past its end | starts again from its own beginning. A first version of the code left it the whole, now longer file: found by comparing the length, and repaired | once |
| | The demo, with a choice forced into memory | the game's own stadium | three demos, one of them in Mario Stadium |
| | Nine innings, six new characters on the two teams, the computer plays both: Daisy Cruiser, Yoshi Park, Toy Field with its repaired ground, and the game's own Mario Stadium to compare | right, every play ended by itself: 119, 68, 176 and 84 plays | once each, Toy Field twice |
| | The same in Toy Field with the ground of 2.2.0, three games | a loose ball at height 0.30 instead of 0.15 that nobody fetched, and once two runners on first base who did not move until the controller sent them. This one we cannot explain for certain. The third game, five innings, was right | three games |
| | A scripted controller against the computer: Yoshi Park 3 innings, Daisy Cruiser 5, Mario Stadium of Super Sluggers and Bowser Jr. Playroom 1 each | right, every play ended by itself | once each |
| | Free memory of the game in the two biggest stadiums, with the biggest characters on both teams, up to the end of the ceremony | at least 704,600 bytes. The lowest point is in the ceremony; until the end of the match it was 844,152. The game does not notice when its memory is full | three matches of one inning |
| Windows 11, version 3.1.0 and before it 2.3.0, built by hand | Character Selection Behavior in Project Rio 2.3.0, hidden, offline, two controllers moved by a script: `superstar` with and without `--one-yoshi`, `sluggers`, and `sluggers` without new characters | right: every colour of Toad and Bro, some of Noki, all Yoshis and Kritters, captain Yoshi, L on the square, on a picked character and while changing positions, giving back, random teams, a team for the computer, the start of a match, and again after going back to the main menu | 28 Dec 2026, once or more each |
| Linux, version 3.1.0, a second check by somebody else, Project Rio 2.3.0, offline | About 28,900 random presses with two controllers, 40 % of them in the same frame, with all three rules and `--one-yoshi`; one match of one inning with each | nobody twice and no colour too many. With `--one-yoshi` the square of the coloured Yoshis stayed closed after the game's own Yoshi was given back: corrected, and right since then. Still open: if both players press A in the same frame, one on the own Yoshi and one on the coloured ones, both get one | 28 Dec 2026 |
| | Two programs over a local connection, `sluggers` with two stadiums | the same picks, teams and score on both sides, no desync. Only the first minutes of two matches | twice |
| | The music, with 3.0.0 and with 3.1.0: a match in a new stadium left by the pause menu, then another stadium | 3.0.0 plays the music of the stadium before; 3.1.0 is right in all 8 matches | once each |
| | The same with the Gecko code "All Duplicate Characters", and with `mixed` | Mario, red Toad, the same coloured Yoshi and the same Kritter on both teams, and Mario twice on one; random teams | once each |
| | The window by hand: the choice, and a build with it | right, the same match code as in the terminal. `tests/window.mjs` was changed, but not run | once |
| | Leaving a match from the pause menu, then another stadium, with two on pages: Daisy Cruiser, Luigi's Mansion, the normal Mario Stadium, Luigi's Mansion, Daisy Cruiser | the right piece of music each time. The sound of the first two was recorded: sample for sample | five matches in one sitting |
| | All 17 with all ten stadiums, and each stadium alone | F3116D02 with all of them; `custom.bin` and `music.adp` are the same as on Linux. The program found no difference from its checksums in any of them | once each |
| Windows 11, version 1.0.0, built by hand | Chemistry and hitboxes by clutch: every number in the finished mod compared with his table; then a match in Project Rio 2.3.0, hidden, offline, with 16 of the 17 new characters | the same numbers. In the match, the stats of all 16, and the fielding numbers of all 12 who have their own, were right. The batting numbers were seen for three of them. No whole game was played | 28 Dec 2026, once |
| | Icons, pitching, wrists, swings and catches: every clip of the nine complete characters measured against its original with `examples/review.rs`; Funky Kong, Baby Peach and Kritter pitching, filmed in a hidden Project Rio 2.3.0, offline | the back foot stays on the rubber, and the ball leaves the hand where it did. In batting, running and celebrations the feet slide no more than in Super Sluggers | 28 Dec 2026 |
| | All nine complete characters' feet while pitching, measured; Baby DK, Tiny Kong, Kritter, King K. Rool and Wiggler pitching and Funky Kong at bat, filmed in a hidden Project Rio 2.3.0, offline | the back foot stays where it is until the stride. Funky Kong's hands are joined to his arms | 29 Dec 2026 |
| | The new hitboxes: a match with 16 of the 17 new characters, numbers read from the game's memory | the fielding numbers of all 12 who have their own were right, the batting numbers were seen for three. Then the mod was played by clutch | 29 Dec 2026 |
| Windows 11, real discs, version 1.0.0 as downloaded | All 17 with all ten stadiums, in a terminal and by hand in the window (Zen browser) | 8C193CA8 both times; `custom.bin`, `customs.xml` and `music.adp` are the same as on Linux. 348 seconds in the terminal, 806 MiB of memory at most | 29 Dec 2026, once each |
| | Project Rio 2.3.0, offline: an inning in Wario City with new characters on both teams, out through the pause menu, Daisy Cruiser, out again, the normal Mario Stadium. Where the music starts was read from Rio's log, with the sound off | right: 3, 8 and 0 pieces behind the start of the music file. Two normal catches by a new character, one dive that missed. No caught dive and no wall jump came up | 29 Dec 2026, once |
| Linux x64, two programs in NetPlay over a local connection, our own test version of Rio based on 2.3.0 | One inning in Daisy Cruiser. The guest turned the pages, the host chose. Each script pressed only its own controller | the same score and state on both sides, no desync | once |
| Linux x64, real discs, version 1.0.0 from the workflow | All 17; without the hitboxes; without the sounds; `superstar`, with `--one-yoshi`, `sluggers`; all ten stadiums; Daisy Cruiser alone | 669D015C, C705729B, 1771A6B1, A7709C64, 57ED7D1A, E3E4258D, 8C193CA8, and 759AC1DA as in 3.1.0. No difference from the checksums | 29 Dec 2026, once each |
| | Project Rio 2.3.0, offline, two scripted controllers: a match in Bowser Castle with new characters on both teams, everything installed | right until our time limit ended it in the third inning, 0 to 0 | once |
| Windows 11, version 1.0.0 with the loader 1 KB lower | `loader.json` was changed by hand, because the tools for `build.py` were not there: run `build.py --check`. All 17; without the hitboxes; without the sounds; with the changed sounds of the test; `superstar`, with `--one-yoshi`, `sluggers`; all ten stadiums. Then in Project Rio 2.3.0, hidden, offline: a match, also with 1 and with 40 files added to the disc by another mod, and Funky Kong pitching | 854CA51A, C1DEE283, 4439EE9B, B8377CEE, 371378E4, 484BA3F4, AC572C9D, AD69F5A6. `custom.bin` and `music.adp` are the same as before. With 40 added files the old loader gave a black screen, the new one plays | 29 Dec 2026, once each |
| Windows 11, version 1.1.0, Project Rio 2.3.0, hidden, offline | L on every page; what is chosen in every kind of place, by day and night; matches of a minute in all six nights, in the game's own Mario Stadium at night, in Bowser Castle and Bowser Jr. Playroom from their shared place, and in the day after a night | the right stadium, music and lights each time. The files of the ten days are those of 1.0.0. `pages.json` was written by a small assembler of our own: run `build.py --check` | once each |
| Windows 11, real discs, MSSB + Sluggers DLC 2.0.0, built by hand | The mod; the export of all 77; the disc tests `edited_sounds` and `a_stadium`; the window by hand in a browser, with the list of versions | B51C09AC, `custom.bin`, `customs.xml` and `music.adp` the same as from the last test build. Exports: models, pictures and sounds as before; in 21 `.json` files `joints_moved` is one lower, because the fading of a colour no longer counts as a joint. The window: right | 30 Dec 2026, once each |
| | Project Rio 2.3.0, hidden, offline: the page *Mods*, the choice of characters with all rules, thousands of random presses in the main menu, X and Y on *Select Ball Park*, matches without hazards in eight stadiums, the chemistry on the team screen | right. No whole game, nothing online | 30 Dec 2026 |
| Windows 11, 6 cores, real discs, MSSB + Sluggers DLC 2.1.0, built by hand | The mod, with several stadiums at a time and `seen.json` | FBCBB005, before the ship leaned, the score stopped flickering and Blooper moved (0DDE480C since then). `custom.bin` and `music.adp` as in 2.0.0. 92 seconds, 2.0.0 needed 461; 0.8 GB of memory at most | 30 Dec 2026, twice |
| | Project Rio 2.3.0, hidden, offline: 57 random teams with all three rules, one Yoshi, and the code for duplicates; 28 times R on *Select Ball Park*; two matches with random teams in a random stadium | nobody twice, no colour too many; every place came up, and the game loads what is shown; the rosters in the match are those of the team screen | 30 Dec 2026 |
| | The window of Windows for choosing a disc and a folder: chosen, cancelled | right. On a Mac and on Linux it was not tried | once |
| Windows 11, real discs, MSSB + Sluggers DLC 2.1.0 as finished | The mod; the disc tests `edited_sounds` and `a_stadium` | 0DDE480C, all three files the same from two builds | 31 Dec 2026, twice |
| | Project Rio, hidden, offline, set-up plays: the score in the new stadiums; Blooper and the leaning ship over several half innings; balls off Thwomps, tables, manhole covers, pipes and the train; the roots; home runs and doubles into the cars, by day and at night; a new batter with player 2 away; all 194 pairs of the chemistry setting; Donkey Kong's drums, in recordings of the sound | right. The score: 0 of 315,232 pictures in play with a part missing, before 14 of 59,805. The drums: 71 of 345,000 samples at the limit before the pitch, about 1,000 of 122,000 with the shaking. No whole game, nothing online | 30 and 31 Dec 2026 |
| Windows 11 and Ubuntu in WSL, version 2.1.1 | Windows: another version by the browser. Linux: `tests/change.rs` with somebody who takes the file away at once, later, and after ending the program; the change to 2.0.0 from GitHub, with a script for the page | right; on Linux the helper was gone after the end, and the terminal waited for the new program | 31 Dec 2026 |
| Windows 11, 6 cores, real discs, MSSB + Sluggers DLC 2.2.0, built by hand | The mod with the 12 Miis, before 2.1.0 as finished was merged | B4EADE99. The files of the 17 older characters did not change. 86 seconds; the loader takes 342 KB of the 512 KB that are safe | 31 Dec 2026 |
| | Project Rio 2.3.2, hidden, offline: all twelve on the team screen with L, eight random teams, matches with all twelve on the field | right: faces, names, bat, glove, throwing, fielding | 31 Dec 2026 |
| Windows 11, real discs, MSSB + Sluggers DLC 2.2.0 with 2.1.0 as finished | The mod; the disc tests `edited_sounds` and `a_stadium` | 1010D946, all three files the same from two builds. The files of the stadiums, sounds and hazards are those of 2.1.0 | 31 Dec 2026, twice |
| | Project Rio, hidden, offline: all twelve Miis on the team screen; eight random teams; a match of 200 seconds in the game's own Mario Stadium and one of 150 in DK Jungle at night, both with all twelve; set-up plays in Yoshi Park: home runs and doubles into the cars, by day and at night; Donkey Kong's drums, set awake by a script, in recordings of the sound | right. No whole game, nothing online | 31 Dec 2026, once each |
| Windows 11, MSSB + Sluggers DLC 2.2.0 with 2.1.1 as released | The mod; the disc tests `edited_sounds` and `a_stadium`; another version by the browser | 1010D946, byte for byte the mod from before the merge; the program ended and stayed in its place | 31 Dec 2026 |
| Windows 11, MSSB + Sluggers DLC 2.2.0 with the stats, chemistry and hitboxes of the Miis by clutch | The mod; the disc tests `edited_sounds`, `a_stadium` and `closed` | 734D0DB7. The files of the 17 older characters and the stadiums did not change | 31 Dec 2026 |
| | Project Rio 2.3.2, hidden, offline: the setting for duplicates and variants on and off seven times; stats of all twelve Miis, hitboxes of eight in the field and at bat, read from memory; a girl at bat and on the mound; a Mii as best player after a win and a defeat; a pitcher who waits | right: two colours keep their numbers in both positions, a colour with itself has 50 or 99. The waiting pitcher lay in the air before | 31 Dec 2026, once each |
| | After the first test by clutch: strikeouts by Funky Kong and a Mii, a Mii at bat and taking the mound, filmed in Project Rio, hidden | 0512D0F5. Nobody hops when his strikeout clip starts, the bat is in both hands, no fire | 31 Dec 2026, once or twice each |
| | After the second: a Mii at bat from near, a throw at a pipe of Yoshi Park at 1 m and one at 2.3 m, set up in Project Rio, hidden | 41C343CD. No edges around the features; in at first base and out at third after 45 frames, a loose ball from then on, the play ended; the higher one passed | 31 Dec 2026, once each |
| | After the third: the same ball as a throw and as a batted ball through the train, a barrel, Bullet Bill, Chain Chomp, two Thwomps, King Bob-omb, a manhole and a table, set up in Project Rio, hidden; the button pictures on *Select Ball Park* and *Mods* | 01C0F4C2. Throws pass, the table falls over, the manhole stays shut; batted balls bounce off (not repeated for the barrel and the manhole) | 31 Dec 2026, once each |
| | Practice Mode in Project Rio, hidden, offline. Free Play, all four kinds: Wiggler, King K. Rool, Funky Kong, Tiny Kong, Baby DK, Kritters, Miis and coloured Yoshis batting, running, pitching, striking somebody out; numbers and hitboxes read from memory; the sounds that start, in a list; then a lesson, the team screen and a match | 9D6E7168. Everybody is himself, with his own voice; the Miis are silent. At least 1,361,360 bytes of the game's memory stayed free | 31 Dec 2026, once each |
| | Practice Mode and the throws in one mod, in Project Rio, hidden: a Mii batting in Free Play; a throw and a batted ball at a barrel and a manhole | BC11F7BA. As in the two before | 31 Dec 2026, once each |
| | Two reports about Yoshi Park, old against new, in Project Rio, hidden: a batted ball guessed foul off a pipe beside the infield; a fielder of the computer running at a pipe with the ball behind it | B8CE92A1. The batter runs in 20 of 21 plays (before, he stayed at home base); in one the batter stopped after the first steps. That comes from the infield fly rule of the game: 60 frames after the hit, with runners on first and second and less than two outs. The batter is not forced to first base then, and stops when the runner goes back to first. The test had put a fair pop-up into the foul pipe; a real foul does not fulfil the rule. Round the pipe in 40 frames at most, 38 times (before, up to 106) | 31 Dec 2026 |
| | Three reports about animations, in Project Rio, hidden: Wiggler and Tiny Kong at bat on both sides and after a swing; Wiggler's normal pitch; all clips of the pitchers measured where one goes over into the other | 984103DB. The bat is in the closed hand, the knob below it; no stand-still and no jump before the pitch; at most 4 cm between the stretch and waiting (before, up to 1.76 m) | 1 Jan 2027 |
| | After a film of clutch: what every new character does after a pitch, measured; Blooper's charged pitch in Project Rio, hidden | 53961B48. He goes on floating; before, he stood still for 1.3 seconds | 1 Jan 2027 |
| | The Piranha Plants in Project Rio, hidden: one eats a ball, another one spits it out, filmed; 9 balls that fall into the foul pipes at night and 4 by day, until somebody has them | F4598F44. All six animations in their order, without a jump; every play ended, the batter reached first base. 1,369,608 bytes of memory free (before, 1,573,000) | 1 Jan 2027 |
| | All hazards with their own animations, in Project Rio, hidden, filmed and looked at one by one: Podoboos, King Bob-omb, ghosts, both trains, Chain Chomp, tables, Cheep Cheeps, Blooper, cannons, flowers, manholes, plants; the cannon that waits for 40 m; the blackout of Peach Ice Garden | B2834595. Shapes move without jumps, plays end. 37 real plays with the blackout and 35 without, with human and computer teams in the field: all ended, and everybody who stood still went on afterwards. Not seen: the blackout in a replay, pause in the dark, an online game | 1 Jan 2027 |

The older Python export (1.0) was used with real discs on a Mac with Apple's chip and on Windows 11, by others. The content was the same as on Linux, but the files were not: other last digits. That is why the rules above exist.

What the automatic tests cover: messages and exit codes; that several threads give the same results, order and errors as one; how the disc copy is written, and that it goes away after success, error and *Stop*; the window in a real browser (77 characters, both folders, every button that chooses something, the stadiums, the colours, a refused file, *Quit*, no script error); its protection; `remove`; RVZ files in 24 forms that the test writes itself, and 400 damaged ones; the calculation checksums; and a search for long runs of data in the source files.

## Open points

- Character Selection Behavior (`picks`): see *The page "Mods"*. The code asks in every frame what is chosen. It is called where the grid is drawn (0x800513B8) and where its cursor moves (0x80050784), both behind the loader's own hooks, and with *MSS* from three places in `menus.rel` (0x8064F954, 0x8064357C, 0x8064F378) that it changes itself when the team screen is there. Once per frame it works out from the picks who is taken. If the instruction at 0x80067BAC is not the original one, a Gecko code for duplicates is on, and it does nothing; none of its places is one that those codes change. Not tried: online games since the settings are in the game, a memory card on which the Bros are still locked, real hardware.
- Walls (`ground`): the game lets a player climb surface 2, or jump off it, but not 5. For the ball both are the same. Clamber looks for the wall 0.5 m above the ground and within 5 m, Wall Jump 2.5 m above it and within 7 m (`clamberInitialization` and `wallJumpInitialization` in mssb-dtk). In fair ground the lower wall is 2 in all stadiums of the older game. Super Sluggers has 5 there in Wario City, Peach Ice Garden and Luigi's Mansion, in most of Daisy Cruiser and in two gates of Yoshi Park, so `convert` makes them 2, but only on the pages, so that `--stadium` keeps its match codes. Foul ground stays as it is: in some of these stadiums its walls are 2, in the older game nearly all are 5. In the right field of DK Jungle, rocks in front of the wall hide it from Clamber until the player is close, and from Wall Jump in three places about 2 degrees wide.
- Toy Field: its field is a plate 15 cm above the height of all others. `ground::level` moves it to 0, but only on the pages, so that `--stadium` keeps the match codes of 2.2.0. Other things in Toy Field are said to be wrong too; we do not know which.
- Stadiums: nothing that moves. On the pages all of them are the game's stadium 0, see *Pages of stadiums*. With `--stadium`, the table of the files is at 0x800EFBE8 (7 stadiums, 3 kinds each, 16 bytes per entry). The table of the props is in the packed `game.rel`, so `props.bin` is written over the old file at its place and must not be longer. All ten were tried in the game, on Windows, each for part of an inning. A picture that repeats hundreds of times (Mario Stadium, Peach Ice Garden) gets objects of its own, see `Object::coarse`: it left the sky of Mario Stadium only 1/64 for its texture points, and streaks in it. Heights are whole steps of 1/128 m: `park::raise_markings` lifts a level marking by one step if it would get the same height as the ground below it (the chalk lines of Wario City). In Luigi's Mansion the drop spot of a fly ball lay hidden in the tall grass: `pack::marker` puts 236 bytes of code in the place of a task that the game never starts (0x8003AECC), called from 0x8001EED8. The music is `snd/my_snd_h/mario_01_h.adp`, stream 0 of the table at 0x800E87B4: 48,000 samples per second, played from the start again at its end. Ours has the same size, so nothing on the disc moves. Luigi's Mansion draws a clump of flowers before the field behind it: its clear pixels left a black patch in right field, so `sight::skip_clear` tells the chip to leave them out. The other nine have no such patch from three places and stay as they were.
- Pages of stadiums: if Bowser's Castle is still locked, `pages.s` opens its place for the time a new page is shown. Rio always unlocks everything, so this was never seen working. Not tried are the official Rio online and whole online games. In a match, small things that the game keeps per stadium are those of Mario Stadium, such as the shape behind the list of the next batters.
- Windows and macOS: no whole game without the network yet.
- macOS: not tried are a build in the window by hand (the automatic test uses it in Chrome; choosing the discs by hand worked), the system's warning at the first start, and a real Intel Mac.
- Online games with the published Rio 2.3.0, and long ones, are not tested.
- Voices: `burnt`, the stock DK at bat against new characters online, and a batter hit by a pitch were not heard yet.
- The search for DolphinTool on macOS: written after reading Dolphin's source, not tried. With the path given (`--dolphin-tool`, or Dolphin.app chosen in the window) a Wii `.iso` works with Dolphin 2612.
- In Rio itself, fielding and dives with the new hitboxes were not tested.
- Rio saves the base character in its statistics. That is why the mod is only for "No Game Mode".
- Export: facial expressions and Miis are missing, and 54 of the 145 clips have no known meaning.
