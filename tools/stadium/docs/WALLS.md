# Changing the wall of any park

Pick a park, change its outfield wall, and build a private copy of your own game. USA revision 0 (GYQE01), offline only.
Changed walls stay out of NetPlay, ranked play and league games. League exports still accept pictures only.

## Open the window

Start `mssb-park-editor`, choose your clean game and a park, then press **Walls** at the top. No Python is needed.

1. **Start from** has the original wall and a few examples.
2. Pick a point in the list on the left, or drag it in one of the two drawings: toward home from above, up or down from home plate. You can also
   type a height or a move. A negative number moves the wall away from home, where that is allowed.
3. **Change** applies a value to one point, to left, center or right field, or to the whole wall. Each point stays inside its own limits.
4. The limits and their reasons are beside the point. The full check runs after every change, and again before a copy is built.
5. **Undo**, **Redo**, **Reset point** and **Reset wall** take changes back. **Show original** compares with the original park. The dashed line
   in the drawings and the thin line in the 3D view are the original wall.
6. **Save wall** keeps a small file with your changes and no game data. **Build private copy** makes a new folder with the game in it. It shows
   the free space, needs about 1.5 GB, and never replaces a file. **Stop** keeps nothing.

**Keyboard:** Tab to a drawing. Left and Right pick a point. Up and Down change it by 0.1, Page Up and Page Down by 1. Ctrl+Z undoes. Without 3D, the
two drawings take the whole space and everything else works.

**Pictures** and **Walls** keep separate files. The 3D view shows both together. **Export pack** contains only the pictures.

**Units:** one unit is one metre (3.28 feet). Second base is 38.79 units from home, which is a 90-foot diamond.

## The parks

| Park | What can change | Height | Toward home | Away |
|---|---|---|---|---|
| Mario Stadium | Whole wall, 14 points | 4 to 12 | 8, or 4 beside the poles | no |
| Bowser Castle | The two low walls, 8 points | 5 to 12, but only 5 beside a tower | 3 | no |
| Wario Palace | Whole wall, 10 points | 5 to 10 | 6 | no |
| Yoshi Park | Whole fence, 10 points | 3.2 to 12 | 6, 4 or 3 by point | 3 |
| Peach Garden | Left and right walls, 8 points | 7 to 9 | 4 | no |
| DK Jungle | Whole wall, 9 points | Bank 3.5 to 6, log dam fixed at 6.8 | 3.5 to 4 | no |
| Toy Field | Nothing | | | |

No point at a foul pole moves sideways: the pole, the line and the foul rules must agree. A combination inside these limits can still be refused
by the full check, for example when one point moves far and the points beside it do not.

**What limits each park**

- **Mario Stadium:** near a pole, a bigger move would fold the ground. Night games get the same wall: see below.
- **Bowser Castle:** six Thwomps land on top of the low walls and reach over the edge. A raised wall must also move in 1.4 or more. Star
  pads hang on the center wall, placed by code, so center stays. The towers and the statue are buildings.
- **Wario Palace:** above 10, stones drawn behind the wall fold over. The drawn wall is wavy and stands up to 1.3 behind the solid one, as in
  the original. The Chain Chomps ignore walls.
- **Yoshi Park:** two Piranha Plants stand 5 units from the fence with leaves reaching 3.5. Behind the fence, grass is drawn at the same level, so
  this fence can also move out by 3.
- **Peach Garden:** the castle in center is a building with a mirrored copy in the pond. Two hanging note blocks start 9 units up, 2.6 from the
  wall. At 4.25 the wall would pass under one.
- **DK Jungle:** the wall is a sloping bank. Plants and barrel cannons stand on it, so a higher bank would bury them. A Klaptrap roams up to
  5 units from the wall in left-center.
- **Toy Field:** a minigame. Its seven doors and scoring pads stand at the foot of the wall and are placed from a table in `game.rel`
  (`sta_c6.c:290-310`), so a changed wall would no longer match them.

## Mario Stadium at night

Rio's option **Night Mario Stadium** (Rio Config, Options) loads another park file. Its code sets the game's minigame flag when the park is Mario Stadium, so the game
takes entry 1 of `StadiumFiles` instead of entry 0. That is the park of Bob-omb Derby.

| | Day, entry 0 | Night, entry 1 |
|---|---|---|
| Unpacked size | 1,477,228 bytes | 1,257,952 bytes |
| Solid triangles | 1,608 | 1,763 |
| Solid outfield wall | 263 triangles in the wall's zone | the same 263 |
| More solid pieces | | a scoreboard badge and posts behind center field, small caps at the foul poles, other foul-line pieces |
| Drawn wall | one face, pictures 27 and 28 | the same face, pictures 29 and 30, and a back side |
| Foul poles | picture 58 | picture 60, same places |

One design changes both files in the same copy. Every check runs on both, and if either fails, nothing is built. The message then starts with "At night:". The limits are
the same, because the walls are the same. Rarely, a wall that is fine by day is refused at night, because a drawn piece of ground folds there: one of 140 random walls.

In Rio 2.3.0, one copy (left field 12 high, center 4 closer) was played by day and at night with the option on, 3 full innings each. The same 16 placed balls had the same
result and surface type. Each hit the same wall, within 0.76 units along it (over two night games). The park in memory equalled the file. With the original wall at night, six
of these balls are home runs instead.

- **A game started from a HUD file loads the day park**, even with the night option on. Rio's option acts on the stadium screen, and **Enable Fast Reset from HUD** skips it. Start
  night games from the game's menus.
- **A custom Mario Stadium wall changes the Bob-omb Derby minigame too**, because it shares the night file. That minigame was not played with a changed wall.
- Practice mode uses a third file and keeps the original wall.
- Older copies changed only the day file. Their check file says so when you compare: build the copy again. Copies of other parks stay good.
- The older Python studies (**Field layout**, Green Monster and others) still change the day park only. **Continue in Walls** gives them the night too. The Chicago backdrop is
  a day backdrop.

## The old limit of 8

Earlier work stopped at 8 because `estimateWhereBallWillHitWall` compares the ball with a fixed height of 8. Reading every use of its result
(`fielder.c:6628`, `runner.c:1563` and `1960`) shows that the game treats that answer the same as the next one it would give, so the 8 has no effect of its
own. Bowser Castle has climbable walls of 12 in the original game. The limit is now 12, or lower where the park itself says so.

## Moving a wall away from home

A wall can only move out where two things are true behind it: field drawn at the same level, and nothing standing there. The solid ground
stretches by itself. Trials in memory:

| Park | Result |
|---|---|
| Yoshi Park | 3 units pass every check, for one point or the whole fence. At 4 the painted shadow folds |
| Wario Palace | Refused at 1 unit: the stone shelf would stand in the field |
| DK Jungle | Refused at 1 unit: the drawn bank would stand in the field |
| Mario Stadium, Bowser Castle, Peach Garden | Not tried. Stands, castle or a stone ledge stand right behind the wall |

These parks need new drawn ground and removed stands first.

## What the check proves

It reads the finished file again and compares it with the original:

- It writes back to the same bytes. Pictures, colours, drawing lists and layout are identical, and only the solid part may change size.
- Every changed box fits its triangles. Every other box is untouched. The file is no larger than the largest stock park.
- No surface is folded over, no gap opens in the drawing, and no surface type is added or lost.
- Every 0.75 degrees along a changed part: the fielder's probe finds the wall where the design puts it, balls do not pass through, the drawn wall is
  no further from the solid one than at the same spot of the original, a ball just over the top is free, the field in front is ground, and
  everything behind is structure, so a home run counts.
- The ground, its height and its surface types are the same everywhere away from the wall.

`test_walls.py` breaks every park on purpose: only the drawing moved, only the solid wall moved, a wrong box, grass behind the wall, a changed infield
and one changed picture byte. Each is caught.

The program and the first Python version (`geometry/walls.py`) must agree. `geometry/wall_cases.py` writes Python's answers for the original walls,
every example, values at and past each limit, and 220 random walls per park. `tests/walls.rs` compares the finished file, the report and every refusal. Two runs
of 2,086 cases, one with Python 3.12 and one with 3.9, gave the same bytes and the same words. They refused 960 and 878 cases. Most walls are in both runs. A third run of 2,086 cases covers
the night file of Mario Stadium too, and also agrees. One private
copy of each of the six parks was the same file byte for byte. Most checks also run on an invented park and an invented game, so they need no disc.

**Speed** on the Linux test machine, middle value of 5 checks and 3 copies, with the game already in the disk cache:

| | Python | Park Editor |
|---|---|---|
| Check a wall, Yoshi Park | 4.9 s | 0.06 s |
| Check a wall, Mario Stadium | 3.6 s | 0.04 s |
| Private copy, Yoshi Park | 27 s | 5.3 s |
| Private copy, Mario Stadium, where the game's size table changes too | 54 s | 5.8 s |

A slow drive makes the copies slower.

## Results in the running game

2026-12-23, official Project Rio 2.3.0, no network, stock disc against one edited private copy per park. After a real hit the ball was placed
9 units in front of a chosen spot and released, and the game decided the result. Both discs got the same balls. Every run then played on to the
end of a three-inning game between two computer teams.

| Park and test wall | Shots per disc | Same ball, other result | Largest move of a bounce | Full games, both discs |
|---|---|---|---|---|
| Mario Stadium: left field 10 high, center 5 closer | 14 | 3 | 100.9 to 95.9 | finished |
| Bowser Castle: left 9 high and 2 closer, right 3 closer | 15 | 4 | 87.0 to 84.0 | finished |
| Wario Palace: left field 9 high, center 7 high and 5 closer | 17 | 4 | 97.4 to 92.4 | finished |
| Yoshi Park: left field 6 high, center 8 high and 5 closer | 17 | 5 | 93.3 to 88.3 | finished |
| Yoshi Park: whole fence 3 farther away | 10 | 1 | 93.2 to 96.2 | finished |
| Peach Garden: left wall 9 high, right wall 4 closer | 15 | 5 | 89.9 to 85.9 | finished |
| DK Jungle: left field 6 high, right half 3 closer | 15 | 3 | 97.4 to 94.4 | finished |

- In every run the solid park in memory was the intended file exactly, the drawn corners matched, no fielder went behind the wall, and Rio logged no
  emulator error.
- Bounces came back about 0.15 units in front of the new wall, which is the ball's radius. In DK Jungle they meet the leaning bank up to 0.7 behind its foot.
- Balls between the old and new top were home runs over the original wall and bounced off the raised one.
- Four shots met something besides the wall. In Bowser Castle three balls over the wall hit a landed Thwomp, two on the original disc and one on the changed
  one. In Yoshi Park one ball just over the deeper fence hit one of the posts that stand 0.3 above it. With the closer Bowser wall, a ball that hit a Thwomp behind it became a ground-rule double. In the original it fell back into play.

**A wall of 12:** made in the new window and played with the Moonlight Park pictures. Mario Stadium, left field 12 high, center 4 closer. Balls at 1.6 to 11.6
bounced off the raised wall at three places, and balls at about 14.5 went over for home runs. Two computer teams finished three innings. The solid park and
the drawn corners in memory were the file exactly, no fielder went behind the wall, and Rio logged no emulator error.
The original park got the same 16 balls: six of them, at about 8 and 11.5 along left field, were home runs there and stayed in play here. In center the ball came
back at 95.9 instead of 99.9.

**Not played:** walls of 12 in Yoshi Park and Bowser Castle, and moves of 6 or 8. Those passed only the check on the file. The Chicago backdrop
with a wall from the new editor was not played either.

The shots show that the wall works. They do not show whether a wall is fair: nobody measured robbed home runs, many games, or players against players. The
game's own cameras and replays were not studied.

## Command line

```sh
mssb-park-editor walls parks                                     # every park and why
mssb-park-editor walls show yoshi-park                           # points, limits, reasons, examples
mssb-park-editor walls check GAME.iso --park yoshi-park 4:top=8 4:in=2
mssb-park-editor walls check GAME.iso my.park-walls.json
mssb-park-editor walls build GAME.iso NEW_FOLDER my.park-walls.json
mssb-park-editor walls compare MY_FOLDER their.Park.check.json
```

`check` also reads an extracted game folder. `build` needs the ISO.

**The Python version stays as the reference.** `geometry/walls.py` has the same `parks`, `show` and `check`, `workshop.py walls` builds the same copy, and
`geometry/window.py` still opens its own window. Only Python has the Chicago backdrop and the hazard plans.

## Files

| File | Content |
|---|---|
| `geometry/parks.json` | Each park's wall line, heights, points, limits and reasons, measured from the game's files. No game data. Built into the program |
| `src/walls.rs`, `src/wallcheck.rs`, `src/parkfile.rs` | Limits and the moving rule, the checks, and the park file. One rule for every park |
| `src/copy.rs` | The private copy and the comparison. Parks that share one file between table entries have all of them updated |
| `ui/walls.mjs` | The Walls window |
| `geometry/walls.py`, `workshop.py`, `disc_writer.py`, `pair_check.py` | The Python reference |

**Design file:** `{"format": "mssb-park-walls", "version": 1, "game": "GYQE01-r0", "park": "yoshi-park", "name": "...", "points": [{"point": 4,
"top": 8, "in": 5}]}`. Points left out keep the original wall.

**Older studies:** a saved **Field layout** study (`.park-release.json`) with a changed wall still opens in Park Editor, under **Offline layout**.
**Continue in Walls** moves its shape over, within 0.03 units, and sets the study back to the original wall. The Python workshop still
builds the study itself exactly as before.

**How a point moves:** a place on the wall face, its cap or hung on it moves with the wall. The face stretches in height, and what lies behind and below
the top stays at its height. Ground in front is squeezed evenly over 6 to 12 units instead of being passed over. A place shared with a building
belongs to the wall. `parks.json` lists the drawn pieces that must stay.

## Known side effects

- Pictures stretch with a taller wall. In Mario Stadium the bunting is clearly too long on a wall of 10, and three times as long on a wall of 12.
- Painted light and shadow stay as they were. When the Yoshi Park fence moves out, a thin bright strip shows between the fence and its painted shadow.
- In DK Jungle a raised bank hides the low plants that grow on its edge.
- Fielders can climb the new height wherever the original wall was climbable.
- The game slows fielders near the wall by fixed distances from home (`foul_detection.c`), not by the wall itself.
- The two deep Piranha Plants can already spit a ball over the original fence. A closer fence makes that more likely.
- Extra hazard pages add things near some walls. Do not combine them with a changed wall.
- Stats, overlays and PRSH keep using the original wall.
- The Chicago backdrop leaves little room in Mario Stadium's file. It fits with a taller left field, and is refused with walls that bend in many places.
