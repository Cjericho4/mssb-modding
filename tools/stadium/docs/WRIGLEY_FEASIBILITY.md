# An original Wrigley-style park: what it takes

Read-only study, 2026-12-22. No game was run. USA revision 0; decompilation `c12146e51`; Project Rio tag
`2.3.0` (`047575e5`); PRSH `31d85eb` (`v2.0.0-4`). **Fact** = read in source or on the disc. **Open** = needs a test.

**Corrected the same day:** the desync check (section 4), the wall and bunting details (section 1) and the file size limits
(sections 2 and 5). Exact names and painting rules are in [WRIGLEY_SURFACES.md](WRIGLEY_SURFACES.md).

## Verdict

| Goal | Route | Verdict |
|---|---|---|
| Ivy walls, brick, green board, new skyline art on Mario Stadium | Texture pack, stock IDs | **Feasible.** Same play. The look is unproven until seen live |
| Angled well walls, taller walls, rooftop seats, new clock, manual line score | New stadium file behind ID 0 | **Plausible, unproven.** Changes play. Needs a stadium writer and a private mode |
| "Wrigley" as a seventh choice in the menu | New ID everywhere | **Not practical.** Do not start here |

A skin can look like ivy, but it stays Mario Stadium: 4-unit-high wall, same corners, same home runs.

## 1. Cosmetic skin: does the ivy idea hold?

**Yes, the wall is separable.** Measured from Mario Stadium's normal file (`ZZZZ.dat` 0x06CFD000).

| Texture | Size | What it covers | For this idea |
|---|---|---|---|
| 27 | 128x64 | Outfield wall except left-center, 47 triangles | **Ivy and brick** |
| 28 | 128x64 | Full wall in left-center, 21 | **Same picture as 27** |
| 29 | 128x8 | Flat top of the outfield wall | Brick or wood cap |
| 32, 34 | 256x32, 128x8 | Low foul-side walls and their tops | Optional matching brick |
| 75 | 128x64 | Bunting hung on the wall, 126 | Clear it, or it covers the ivy |
| 109, 110 | 64x32 | **Added light** around the bunting, not shadows | Black out with 75 |
| 135 | 128x64 | Scoreboard body | Green board |
| 136 | 128x64 | HOME / INNING / GUESTS labels | Restyle, keep the panel places |
| 137 | 64x64 | Round badge above the board | Clock **face**, frozen hands |
| 130, 131 | 256x64, 256x128 | Distant hills to the right and behind home | Skyline there, but not in the batting view |
| 2, 4, 6, 8, 9, 10 | crowd sheets | Animated crowd | Leave alone, cells are copied and swapped in play |
| 30, 47, 63 | concrete and structure | Used all over the stands | Recolours everything, not one wall |

**Limits on the ivy**

- **It repeats.** One picture spans about 11 to 12.5 units along a wall 4 high, and runs show up to 5 copies. A unique
  vine or painted distance would show several times.
- **Seams fall at half a picture.** The left edge, right edge and center line must all match.
- Fixed light and shadow layers (95, 96 and 113) keep drawing over parts of the wall.
- One short piece in the right field corner is mirrored.
- Flat triangles only. No leaf depth, and no overhanging basket.

**Sharing:** a search of all 1,571 catalogued files found these pictures only in Mario Stadium's normal, minigame and
practice files and Bowser Castle's practice file. Bowser practice draws the wall pictures (27, 28, 29, 32, 34), but
only stores the bunting and scoreboard ones. That does not block the skin.

**Sky:** the cloud ring rotates slowly (`drawStadiumObjects`, `stadium_draw.c`, `PSMTXRotRad` with `rotationSpeed`
2.9e-5 radians per frame). A skyline painted there would drift. The fixed hills are not past center
field. That view is open sea and sky, so a skyline there needs new geometry.

**Scoreboard numbers:** `scoreboardDigits_updateValues` (`stadium_scoreboard_digits.c:93`) feeds only runs, inning,
strikes, balls and outs at fixed places. An inning-by-inning manual board needs code. `inningScoreDisplayRelated`
has unused line-score drawing for two parks, but its caller `updateStadiumScoreboardTexture` is itself never called
in the source. That is a lead, not a feature.

**Editor today:** only the turf mark and emblem are approved for this park. Walls need a "repeating surface" type
with a half-tile seam check, plus grouped export of 27, 28, trim and cleared bunting.

## 2. A new stage behind an existing ID

**Loading is friendly.** `StadiumFiles` (`character_files.c:43`, main.dol 0x800EFBE8) points at one packed file. It holds
drawing, textures and collision, relocated by `updateStadiumFileHeaders` (`stadium_draw.c:297`).

**Size limits.** Three different numbers matter:

| Limit | Packed bytes | Room above Mario's 813,480 |
|---|---|---|
| Preload buffer, `0xF0000 - 0x2BC0` = 983,040 - 11,200 (`loadStadiumFileAsync`, `character_files.c:2254`) | **971,840** | 158,360 |
| Mario's own space on the disc, up to the next file (0x06DC4000) | 815,104 | 1,624 |
| Leaving `main.dol` untouched, since it stores the exact sizes | 813,480, with the same unpacked size | 0 |

The first is a fact about the **preload path**, and Peach Garden (971,804) fits it with 36 bytes to spare. When nothing is
preloaded, `manageLoadingState` loads directly and that path shows no such fixed buffer. Treat 971,840 as the working limit,
not as a proven crash point. The safe unpacked size is **open**: the largest stock file is 1,491,256 bytes.

**What the file alone can change:** wall shape, wells, stands, rooftops, a board model, and ball and player
collision (`didCollideWithBoundingBoxes`, `collision_primitives.c:116`).

**What stays in code by stadium ID** and would remain Mario Stadium's:

- `ballBounceConstants` and `dugoutCoordinates` (`gameplay_tables.c:59`, `:8`)
- `stadiumHitAngleCFOffsets` (`gameplay_tables.c:55`), which labels hits left, center and right
- Sea, trees, seagulls and crowd set up by `loadMarioStadium` (`sta_c0.c:113`)
- Digit positions, cameras, music and lighting

A real Wrigley-style park therefore also needs code to remove the sea and trees and move the digits. Ivy that swallows a
ball is a new rule in code, and not a stock behaviour. Fielding AI reads the collision, but how it handles tight
wells is **open**.

**Tool:** a first writer now edits this wall in memory. It cannot add new pieces. Three edited
walls were tested offline in the game. See [GEOMETRY_WRITER.md](GEOMETRY_WRITER.md).

### How Rio could load it

1. **New ISO.** Works like Clone Maker's output. Simple, large, and each player builds it from their own disc.
2. **Riivolution patch with a Dolphin mod descriptor.** Rio 2.3.0 still has this. `Boot.cpp:275-300` boots a `.json`
   that adds file patches to a base game, and `RiivolutionParser.h:78-92` supports offset and length inside a file. This
   avoids sharing an ISO. **Open:** nobody here has run it with `ZZZZ.dat` or in Rio NetPlay.
3. **Gecko code.** Fine for small changes: Rio's own Night Mario Stadium is one (`GeckoCodeConfig.h:51`). Too small
   for a stadium.

Texture packs cannot replace files or collision.

## 3. A seventh selectable ID

The IDs are not open-ended. Known stops:

- `NUM_STADIUMS` is 7 and ID 6 is already Toy Field (`mssbTypes.h:334`). A new park would be ID 7.
- The menu maps exactly six cursor slots: `cursorToStadIDMapping[6]` (`stadium_select.c:77`).
- Seven-entry tables: `StadiumFiles`, `StadiumPropFiles`, `callStadiumPointerFun`, bounce, dugout, sound, light, shadow,
  camera and style. An ID of 7 reads past them.
- Rio: `cStadiumIdToStadiumName` ends at 6 (`MSB_StatTracker.h:261`), and one lookup uses `.at()`
  (`MSB_StatTracker.cpp:1079`), which throws for an unknown ID. Fast Reset caps the cursor at 5
  (`MSB_GenerateQuickMatchSetupGeckoCode.cpp:488`).
- PRSH: fixed names and wall shapes for the seven known stadiums (`server/rio/pyrio/stadiums.py`,
  `constants/stadiums/*.txt`).

It would need coordinated changes to the game, Rio, its stats service and PRSH.

## 4. NetPlay: what is really checked

**This is the main risk. "Same game" does not prove "same stadium".**

- The GameCube check, `VolumeGC::GetSyncHash` (`VolumeGC.cpp:160`), covers headers, the main program, and **every file's
  name and size, but not its contents**. A changed `ZZZZ.dat` of the same size passes, as long as `main.dol` is unchanged.
- A mod descriptor hashes the patch XML and chosen options (`GameFile.cpp:611-643`), **not the replacement files** in the
  code read.
- A mismatch is only a question the host can accept: "Not all players have the game. Do you really want to start?"
  (`NetPlayDialog.cpp:714`).
- The host can run a full-file SHA-1 from **Checksum > Current game** (`NetPlayDialog.cpp:216`,
  `NetPlayClient.cpp:3172`). It is manual and never blocks. For a descriptor it should hash only the small `.json`,
  since it hashes the listed file path.
- **Baseball uses its own desync check, and it does cover play.** *(An earlier version of this note said the value was
  unrelated to the game. That was wrong.)* Rio's built-in `$Checksum` code (`GeckoCodeConfig.h:272`) adds up the **ball's
  position**, score, inning, count, outs, runners, stars, pitcher and other values, and stores the sum at 0x802EBFB8.
  `Core.cpp:252` sends it every 60 frames, and each side compares it with its own value from 5 checks earlier
  (`NetPlayClient.cpp:3098`, `:1841`).
- So different walls should be flagged a few seconds after the ball or score differs. It does **not** compare stadium files,
  cannot warn before that, and is a plain sum, so equal totals can hide a difference. Its only visible action found is a
  short message advising a restart (`NetPlayDialog.cpp:1327`). It does not stop the game. Dolphin's usual timing check is
  not sent for baseball (`FrameUpdateOnCPUThread`, `Core.cpp:200`).
- No reference to custom textures or texture packs was found in the NetPlay sources. **Packs are neither sent nor
  compared.** Codes are different: the host can send its Gecko codes (`NetPlayServer.cpp:2439`).
- No NetPlay code that sends a game, ISO or replaced file was found.

So a cosmetic skin should not cause a desync if players differ: one sees ivy, one sees blue. A geometry change will. **Proposal:**
our own fingerprint check before each game that stops the match rather than warns.

## 5. Smallest reversible proof

**A. Skin (no rule changes).** Original seamless ivy on 27 and 28, top on 29, bunting cleared (75, 109, 110), and
green 135. Add 136 and the 137 clock later. One local stock-Rio game. Check seams, squash, shimmer, score digits and hit visibility. Undo by
turning the pack off.

**B. Gameplay (separate approval).** Move **one** short outfield wall section about 3 units deeper in Mario Stadium,
drawing and collision together. Nothing else. On a private copy, keep the packed and unpacked sizes
exactly as they are, so `main.dol` and the file list stay unchanged. That leaves no spare room, so the new file must pack to
813,480 bytes or less and be padded.

1. Rebuild the untouched file with the new writer and prove identical behaviour data before moving anything.
2. Offline, single player: replay the same set of hits into, over and beside the section. Compare landing points with
   stock. Hits elsewhere must match exactly.
3. Check wall jumps, climbing, fielders in the corner, home runs, foul calls, replays and nine innings.
4. Two local copies with the same file: identical positions and scores for a full game.

**Stop at once if:**

- the visible wall and the collision differ anywhere
- any hit away from the section changes
- the packed file exceeds 813,480 bytes in this first test, or memory runs out
- two matching copies ever disagree
- a deliberate mismatch (one stock, one changed) is **not** refused by our own check before the game starts. Test this
  first, because Rio alone may accept it

Undo by deleting the private copy. Stock discs and profiles are never touched.

## 6. Stats, official mode and league

- **Rio and PRSH would say "Mario Stadium".** Rio reads only the ID (`MSB_StatTracker.cpp:656`).
- **PRSH would be wrong about walls.** `is_home_run` and robbed-home-run checks use its own stock wall file, so moved
  walls give wrong home-run and robbery notes. A skin has no such problem.
- **Risk in the official mode, fact and open question:** the disc ID stays `GYQE01` and the stadium ID stays 0, so the client
  would label a changed park Mario Stadium. Whether Rio's server or the mode's rules would catch it is **open**.

**Proposals, not league policy.** Nobody has agreed to these yet:

- Keep changed walls out of the official mode, and decide how such games are recorded.
- Let a skin follow the scheduled stadium owner, as the Park Editor's rule does, although Front Office does not use it yet.
- For a changed park: a league vote, a version number, a required fingerprint, and no private dimensions through home rights.

## 7. Later parks, including a city or Petco-inspired one

- Do the skin and the one-wall proof first. The writer, fingerprint check and test hits are reusable.
- Choose a host ID by its built-in behaviour. Mario Stadium has no hazard and spare file space, so it is the best base,
  but only one replacement per ID can be loaded at a time.
- A warehouse in left field is a good second test because it is one large, simple shape.

## Still open

- How any of this looks or runs in Rio. Nothing here was tested live.
- Whether mod descriptors work with this disc and Rio's modes, stats and NetPlay.
- Safe unpacked size, and how fielding AI handles concave walls.
- How quickly and how reliably Rio's checksum reports a wall mismatch.
- Whether Rio's server applies checks that are not in the client source.
