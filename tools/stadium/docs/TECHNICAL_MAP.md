# How the parks work, and what can be changed

USA revision 0 (`GYQE01`). Source names are from the finished decompilation at `c12146e51`, read only.
"Checked" means compared with the disc in this work. The surfaces were later seen in a running game: [PICTURES.md](PICTURES.md).

## Short answers

| Change | How | State |
|---|---|---|
| Fixed park pictures: field, walls, stands, signs, sky | Rio texture pack | **Works in this editor** for 114 surfaces, see [PICTURES.md](PICTURES.md) |
| Crowd, scoreboard digits, pond reflection | Built or swapped while playing | Not with one fixed picture |
| Move or remove a wall, hazard or prop | New stadium file or synchronized code on both computers | Not started. Changes play |
| New model for a park | New stadium file | Research. See the last sections |
| A seventh park | New ID across many tables | Not practical. Replace an existing park instead |

## The parks

| ID | Name in Front Office and Rio | Normal | Minigame | Practice |
|---|---|---|---|---|
| 0 | Mario Stadium | own file | own file | own file |
| 1 | Bowser Castle | own file | own file | own file (uses Mario Stadium's practice art) |
| 2 | Wario Palace | own file | normal file | normal file |
| 3 | Yoshi Park | own file | own file | normal file |
| 4 | Peach Garden | own file | own file | normal file |
| 5 | DK Jungle | own file | normal file | normal file |
| 6 | Toy Field | one file for all | | |

ID 6 is a minigame field, not a park for a normal game. No other IDs have files: `NUM_STADIUMS` is 7.

## Loading

1. `StadiumFiles` in `main.dol` (0x800EFBE8) has three 16-byte descriptors per ID. `game.rel` holds a copy.
2. `manageLoadingState` loads entry `StadiumID * 3 + miniGameStadiumIndicator` from `ZZZZ.dat` (LZSS).
3. `updateStadiumFileHeaders` (`stadium_draw.c`) relocates it.
4. `loadStadiumObjects` loads the park's moving props from a second file, `StadiumPropFiles`.

The stadium file starts with 16 offsets:

| Word | Content |
|---|---|
| 0, 3 | Field layout and geometry |
| 1, 4 | Sky layout and geometry |
| 2 | Collision for ball and players |
| 5 | Texture archive for field and sky |
| 10 | Four effect textures |
| 11 | Extra collision, used to decide whether the sun is visible (Mario, Peach) |

Words 6 to 9 hold data this work did not need. Word 12 is an optional texture archive that no US file uses.

## Drawing

- Geometry is C3 "geo palette" data. Each state binds textures, sets a colour mode, then draws a list.
- Axes: +X right, **+Y down**, +Z outfield. Home plate is the origin.
- Each group has its own translation, and the sky also a scale, in the layout.
- Blend mode comes from GPU register writes **inside the drawing lists** (BP register `0x41`), not only
  from the group flags. Mario's turf mark is `source alpha + 1`: its light is added, so black is invisible.
- Yoshi's grass mark uses colour mode 10 then 12: the picture supplies only alpha, a darker grass
  texture supplies colour. Its four corners are reused at other places on orange dirt.

## Texture names

Rio 2.3.0 (`047575e5`, `TextureInfo.cpp`) names a texture from the exact bytes in memory:
`tex1_{width}x{height}{_m}_{XXH64 pixels}{_XXH64 used palette}_{format}`.

- `_m` appears when the minification filter uses mipmaps. Grass, dirt, sand and stone floors do. The editor then writes `_mip1`, `_mip2`
  and so on, down to one pixel.
- The palette hash covers only the lowest to highest index used.
- The league's player tag changes byte 7 of **player** textures. Stadium bytes are never tagged.
- **Checked:** every name in Rio's bundled Birdo Park (21), Sunset Jungle (19) and Waluigi Stadium (17)
  folders matches a name computed from the disc. A second tester matched all 73 distinct base names in the
  stadium-themed folders.

`HiresTextures.cpp`: packs are searched in list order, folders included. The first file with a name wins,
`_arb` is ignored, and exact names win over the `$` wildcards. The editor's conflict check follows this.
`TextureAsset.cpp` warns when a replacement is not a whole multiple of the original size. All exports
are whole multiples.

## The editable surfaces

| Surface | Texture | Drawn by | Also in | Rio themes using it |
|---|---|---|---|---|
| Mario turf mark | 73 | 24 triangles, added light | Mario minigame and practice, Bowser practice | none |
| Mario scoreboard emblem | 137 | 60, **mirrored** | same three | none |
| Bowser gate | 53 | 12 | Bowser minigame | none |
| Wario mound | 17 | 184 | nothing else | none |
| Wario banners | 33 | 184, four banners, one mirrored | nothing else | Golden, Purple |
| Yoshi grass mark | 15, clears 16 | 32 and 2 | Yoshi minigame | Candy Land, Red |
| Peach castle emblem | 93 | 4, with pond reflection | Peach minigame | none |
| Peach portrait | 94 | 4 | Peach minigame | none |
| DK sign | 25 | 12 | nothing else | Golden, Red |

Evidence for each one:

- `audit.py` unpacked all 1,571 catalogued files, with none failing, and searched for the exact pixels at
  every position. It also searched `ZZZZ.dat`, `aaaa.dat`, `main.dol` and the code modules as stored.
  Each picture was found only in the stadium files listed.
- The editor repeats these checks on the user's disc: DOL and stadium file fingerprints, name, triangle
  count, blend mode, direction and sharing across every stadium file. Any difference blocks the park.
- Code that changes scene textures while playing touches others only: the crowd in Mario and Peach
  (`updateStadiumCrowdTextures`, `fanAnimationRelated`) and texture 2 in Bowser Castle (`fn_3_C24A0`).
  `updateStadiumScoreboardTexture` would write to Mario texture 73, but nothing in the source calls it.

**Not proven:** that no other running code ever builds the same bytes, and how each surface looks through
Rio's own renderer. This is not a claim that a texture is unique in memory.

Refused: Mario's big sign (cut to its letters), the Nintendo boards (also colour an outfield wall), the
bunting, Wario's home sign (repeats its top edge) and DK's dugout badge (shared with a moving prop).

## Collision, ball and fielding

**Pictures cannot change any of this.** Collision has its own triangles, in word 2 of the stadium file.

- `didCollideWithBoundingBoxes` (`collision_primitives.c`) tests the ball or player path against boxes,
  then against the triangles in each touched box.
- Every triangle has a surface type: grass, wall, structure, foul line, unclimbable wall, dirt, pit wall,
  pit, rough ground, water, Chomp hazard. Bit `0x80` marks foul ground.

| Park | Boxes | Triangles |
|---|---|---|
| Mario Stadium | 24 | 1,608 |
| Bowser Castle | 12 | 3,161 |
| Wario Palace | 28 | 2,526 |
| Yoshi Park | 20 | 3,165 |
| Peach Garden | 22 | 2,197 |
| DK Jungle | 24 | 1,510 |

More play data is indexed by stadium ID **in code**, not stored in the park file:

- `ballBounceConstants`: bounce and rolling speed for each park.
- `dugoutCoordinates`: where players walk to.
- Wario Palace has its own foul-ball exception, and Peach Garden its own ball-to-fielder rule.
- Bowser Castle is left out of the lowest-ground clamp in `ball_physics.c`.
- Fielders use the same collision for walls, climbing, water and rough ground, so the visible model and
  the collision must agree.

## Hazards and events

Props are drawn, moved and hit through `StadiumObject` callbacks. `checkStatiumHazardCollisions` tests them
apart from the fixed walls.

| Park | Code | Behaviour |
|---|---|---|
| Mario Stadium | `sta_c0.c` | Sea and trees, no hazard |
| Bowser Castle | `sta_c1.c` | Thwomps, fireballs, star pads, lava light |
| Wario Palace | `sta_c2.c` | Chain Chomp, tornadoes |
| Yoshi Park | `sta_c3.c` | Piranha Plants that catch and spit the ball |
| Peach Garden | `sta_c4.c` | Brick blocks, water |
| DK Jungle | `sta_c5.c` | Barrel cannons, Klaptraps |

Hazards use the game's random numbers, and their state is saved and restored as one block. Both online players must run
identical data and code.

## Cameras, crowd, scoreboard, AI

- **Cameras:** `camera.c` picks scenes by `StadiumID` plus a fixed base for intros and other shots.
- **Crowd:** flat pictures. Mario and Peach copy animation frames between textures while playing.
- **Scoreboard:** the digit panels are separate objects drawn by `stadium_scoreboard_digits.c`.
  The editable emblem above them is fixed art.
- **AI:** fielders query the same collision. No separate map of each park for the CPU was found in the files read.
- **Sound:** sound group `StadiumID + 0x27`, plus tables for music and hazards.

## What Rio and PRSH see

Rio's HUD file carries `StadiumID` as a name, for example `Mario Stadium` in the league's test files.
It has no field for texture packs or art. PRSH reads that file, so stats and overlays show the stock
park name whatever art is on. PRSH's own source was not read again for this work.

A pack only changes the computer that has it turned on. Nothing is sent to the opponent, so both players
need the same pack to see the same park.

## League rules: whose art is shown

These are the planned rules. The code comes with Front Office and is not in this branch yet. It decides from the scheduled stadium owner and
the confirmed park, never from the host, home team or Player 1.

- **Game 3**, where the host bats first: the stadium owner's design.
- **Shared park:** only the scheduled owner's design. Both can never be active, because they use the same names.
- **Agreed or drawn alternate park:** the owner's design for that park, otherwise stock art.
- **Flex:** the club may have a design for each park and uses the one picked for the game.
- **Wild Card change or stadium trade:** the new park needs its own approved design. Art does not travel.
- **Player drafts and trades:** no effect.

No player, roster, stadium or mode ID changes in any of these.

**A park with new geometry could follow the same rules**, because rights are stored as a club plus a park
name. It would have to stand in for one of the six stock IDs, and stats would record that stock park. It
could not run as stock art in the official mode, since it changes play.

## Bigger changes, separately

**Hiding or moving an obstacle.** A texture can make something invisible while it still stops the ball. This
editor never does that. A real change needs the drawn object, its collision and its boxes changed
together, plus props code for hazards. Both computers need the same file. It needs a new game mode, the
league's approval, and tests for desync, replays, fielding and foul calls.

**New geometry for an existing park.** Drawing data and collision formats are understood well enough to read,
as the 3D preview shows. Still missing: a writer for both, a way to keep them aligned, memory limits, and a
way to load the file without changing the official disc. Smallest useful experiment: move one fixed wall in
Mario Stadium on a private copy, single player, and compare ball paths.

**A brand-new park.** A seventh playable ID would need entries in file, prop, sound, camera, bounce, dugout,
light, shadow, menu and icon tables, new hazard code, and support in Rio and PRSH, which know six names.
Replacing one of the six avoids nearly all of that.

## Drawing details the preview follows

Found in the drawing lists while comparing the preview with the running game:

- GPU register `0x40` switches the depth test off for marks and shadows on the ground, so they always cover it.
- Register `0x00` sets which side of a triangle is seen. Register `0x41` holds the blend, and its bit 11 means subtract.
- A colour setting with flag `0x10` is drawn without haze. Peach Garden's hills and most of the sky use it.
- Each texture binding says whether the picture repeats or stops at its edge.
- Detail layers follow `Custom_SetState` in C3's `DisplayObject.c`: up to three layers with modes 1, 4, 6, 7, 10 and 12.

## How "See it in the game" works

`src/live.rs` starts Rio with `-u` and an empty temporary folder, `-b` and `-e` and the user's disc. A code file in that folder does three things:

1. It sends the main menu to the title, and the title to the game's own demo match, where the computer plays both sides.
2. It replaces `selectRandomStadium` with the chosen park, and the night flag.
3. It moves the camera from spot to spot (`src/tour.s`) and hides the score display. For each spot it writes a number to an address without
   hardware. Rio logs that, and the editor then keeps the next finished frame from Rio's frame dump.

Rio asks `lobby.dolphin-emu.org` for the NetPlay list when it starts, and its source also has an update check on GitHub. The editor starts it with a
proxy setting that points to a closed local port, so web requests fail on this computer. A listener on that port recorded the lobby request, which
shows that Rio obeys the setting. There is no account in the folder, and Rio never submits games against the computer.
