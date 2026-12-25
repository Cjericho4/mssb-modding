# Stadium geometry writer: first milestone

**Newer:** every park except Toy Field can now be edited. See [WALLS.md](WALLS.md). This page describes the first Mario Stadium writer, which
Park Editor studies still use. Its cap of 8 units and its ban on outward moves no longer apply to the newer editor.

2026-12-22. USA revision 0, decompilation `c12146e51`, Project Rio `2.3.0`, PRSH `31d85eb`. Offline only.

**What works:** the tool reads all 13 stadium files, rebuilds them byte for byte, and can raise, move and bend Mario
Stadium's outfield wall in memory. Drawing, collision and boxes change together and are checked again from the
finished bytes. **All three walls have also been loaded and tested in the running game**, offline.

## How far each claim goes

| Level | State |
|---|---|
| Offline layout study | **Done** for three wall shapes |
| Finished bytes that read back correctly | **Done**, all checks pass |
| Park the game loads | **Done** for all three, on private disc copies. Collision in memory matched the file exactly |
| Behaviour in play | **Wall bounces and home runs done.** One full three-inning game, `short-center` only |

## Run it

From the repository root, with Python 3.8 or newer. `DISC` is your clean USA ISO or extracted folder.

```
python3 tools/stadium/geometry/geometry.py verify DISC
python3 tools/stadium/geometry/geometry.py study DISC              # all three shapes, or name one
python3 tools/stadium/geometry/geometry.py study DISC --pack       # also sizes, needs a C compiler
python3 tools/stadium/geometry/test_geometry.py                    # synthetic, no game needed
MSSB_DISC=DISC python3 tools/stadium/geometry/test_geometry.py     # everything, about 2 minutes
```

The tool has **no option to save a park**. `--pack` builds the project's compressor in a temporary folder and deletes it.

## Results

**Round trip:** 13 of 13 files identical. Collision is rebuilt from the parsed form, and drawn corners are decoded and
written back. Everything else is carried over as original bytes. Two oddities are kept: Wario Palace shares one group
between two boxes, and Wario Palace and Toy Field end without the usual final zero.

**Wall shapes.** These are sketches at game scale. They do not reproduce any real park's dimensions.

| Shape | Change | Wall top | Distance from home, stock to new | Triangles added | Packed / unpacked bytes |
|---|---|---|---|---|---|
| `tall-left`, Fenway-inspired | Left field raised, slopes down in left-center and in foul ground | 7.5 (stock 4) | Same | 16 | 795,252 / 1,478,668 |
| `angled-right`, Giants-inspired | Right field raised, closer and bent | 6.5 | +30 degrees: 84.3 to 81.8 | 38 | 795,480 / 1,479,244 |
| `short-center`, fence distance | Center moves in, so three wall runs change length | 4.0 | Center: 100.0 to 96.1 | 0 | 795,004 / 1,477,228 |

Stock is 813,480 packed and 1,477,228 unpacked. Repacking is smaller because this compressor searches harder.

**Checked from the finished bytes, for each shape:**

- Textures, texture coordinates, colours, drawing lists and layout are identical. Only the collision section can grow.
- All 24 boxes fit their triangles exactly. Drawn corners stay inside the drawing bounds.
- At 117 angles across fair territory: a fielder's wall probe finds a wall, the drawn and solid walls agree within
  **0.013 units**, and a ball just over the top is not stopped.
- Behind the new wall, everything is structure or foul pole, so the home run rule still applies. In front is ground.
- No surface is turned inside out. Playable ground and all surface types away from the wall are unchanged.

**The checks themselves were tested** by breaking parks on purpose: moving only the drawing, a wrong box, grass behind the
fence, a tall picture on a low wall, a changed texture byte, and a wall past the dirt. Each was caught.
**21 of 21 tests pass**: 10 synthetic and 11 with the disc.

**Independent agreement:** PRSH's own `constants/stadiums/mario_stadium.txt` lists the same wall corners, for example
(15.78, 100.04) and (57.46, 57.40).

## In the running game

2026-12-22, Project Rio 2.3.0, no network, computer against computer. After a real hit the ball was placed 9 units in front of a chosen spot
and released, and the game decided the result.

| Park | Shots | Off the wall | Home runs |
|---|---|---|---|
| Stock, repacked | 17 | 16 | 1 |
| `short-center` | 17 | 13 | 4 |
| `tall-left` | 6 | 5 | 1 |
| `angled-right` | 8 | 7 | 1 |

- Center field bounces moved from 99.89 to 95.93 units from home, which is each wall minus the ball's radius.
- Three shots aimed between the old and new center wall bounced off the stock wall and were home runs over the new one.
- `short-center` played on to the MVP screen and wrote a stat file. The other runs were stopped after their last shot.
- No emulator errors were logged.
- **Packing:** the packed file was filled to exactly the stock size, so its place on the disc did not change. `short-center` left `main.dol`
  untouched. The other two changed one number in it, the unpacked size.
- A Gecko code held the camera still for the pictures. It was active in these runs and does not touch the ball or park.

Scripts, recordings and pictures are kept privately in `mssb-league-evidence` (`tools/park_*.py`, `runs/park_*`, `presentation/`).

## The format, with sources

| Part | Layout | Source |
|---|---|---|
| Root | 16 offsets. Section 2 is collision, 0 and 3 the field layout and drawing, 11 the sun test | `updateStadiumFileHeaders`, `stadium_draw.c:297` |
| Collision | Count, offsets, one box per cell, then triangle lists and strips | `rebaseStadiumPointerTable`, `collision_primitives.h` |
| Corner | Three floats, surface type, spare. The **third** corner sets the triangle's type | `checkTriangleCollisions`, `collision_primitives.c:23` |
| Drawing | 16-bit positions, 1/128 unit in Mario Stadium, plus a placement per group | `AdjustGPLDataPointers`, `geoPalette.c` |
| Drawing bounds | Six floats per group, used to skip groups that are off screen | `CTRLBuildMatrixRelated`, `stadium_draw.c` |

- Up is negative Y. Only one side of a triangle is solid, so corner order matters.
- Boxes come from a grid cut at x 21 and 64 and z -59, -10, 27, 63 and 103. The wall crosses several cells. The game needs only
  that each box covers its own triangles.
- A test may use at most 256 boxes (`flags[256]`).

## The wall

- **Face:** surface type 2 (wall), from (-57.42, 57.36) at the left pole to (57.46, 57.40) at the right pole, 4 units high.
- **Top:** a flat step 0.64 deep, type 3 (structure). In left and right field it drops to a 2.7-unit shelf joined to the
  stands. In center and left-center it drops to the ground.
- **Poles** stand on that shelf, behind the wall, as type 4. They do not move.
- **Seams:** one rule moves a point by its position, for both drawing and collision, so corners that touched still touch.
  Where the wall bends, collision is split at the same places as the drawing.

## Gameplay rules an edit must respect

- **Home runs depend on surface type.** A fair ball in the air scores when it meets structure, or stays above it for 5
  frames (`ball_physics.c`, `ballCollisionLogic` and `checkForBallDead`, line 2974). Grass left behind a moved wall would keep the ball
  in play. Here the shelf or the ground edge moves with the wall.
- **Fielders** find walls with a probe 0.5 units up (`fielder.c`, about line 3150). They jump at or climb type 2 only.
- **A taller type 2 wall can be climbed higher.** Climbing continues while the wall is still there
  (`fielder.c`, about line 12880). A tall wall may therefore be too easy to defend. Type 5 is an unclimbable wall that the ball
  code treats the same way, but it needs its own test.
- **The game's early "over the wall" guess** assumes a height of 8 (`ball_physics.c`, about line 800), so tops are capped at 8.
- **The predicted home run** uses fixed distances of about 135 to 145 units (`ball_physics.c`, about line 1310), not the wall. A
  closer fence may score without the usual call or camera.
- **Starting outfielders** stand at (-34, 60), (0, 76) and (34, 60), well inside every shape here.

## Refused, or a reason to stop

| Refused | Why |
|---|---|
| Any park except normal Mario Stadium | Only its wall has been mapped |
| Moving a wall outward | Needs new ground and removed stands |
| Moving in by more than 4 units | The wall would pass the dirt strip (4.25) and fold the ground |
| A top below 4 or above 8 | Not studied, or beyond the fixed height above |
| Moving a foul pole | Poles, lines and foul rules must agree |
| Bending where the drawing has no corner | The drawing cannot follow |
| Unknown data, turned models, or a wall that would tear | Not understood or not safe |

**Before any game test, stop if** a check fails, a stock round trip differs, the packed file exceeds the preload buffer (971,840), or two
players' files differ.

## Side effects

- Pictures stretch with the wall. On `tall-left` the ivy would be about 1.9 times taller. Bunting moves up with the top.
- Baked light and shadow stay as they were.
- The dirt type is squeezed in front of a closer wall, but the drawn dirt is not repainted. The sound and dust there
  could differ slightly from what is drawn.
- The sun test (section 11) keeps the old wall. This affects sun glare, not play.
- No cameras or moving props were changed. How cameras frame a taller wall is unknown.

## The Wrigley art

The set at `wrigley-v0.1` was reviewed: the concept, ivy, clock and other artwork, inventory and saved design. The ivy
skin works on the stock wall. This writer cannot yet build what the concept adds: the large center scoreboard, clock tower, rooftop
buildings, light towers or skyline. Those need **new** drawn pieces, not moved ones.

## Rio, PRSH and online play

- **Size:** `short-center` keeps the unpacked size and packs smaller, so it could in principle keep `main.dol` unchanged. The other two
  change the unpacked size, so `main.dol` would need a new entry.
- **Online:** Rio's game check does not read `ZZZZ.dat` contents, so two different walls could be accepted as the same game. Its
  desync check should warn only after the ball or score differs. See [WRIGLEY_FEASIBILITY.md](WRIGLEY_FEASIBILITY.md).
- **PRSH** would keep using the stock wall for home run and robbery notes.
- Official mode and league use remain undecided. Nothing here is a proposal to use these walls in ranked play.

## Open

1. Fielders climbing the tall wall and robbing home runs. No natural play at the new walls was studied.
2. A full game on `tall-left` and `angled-right`, and longer games on any of them.
3. The game's own cameras, replays and sun with a taller wall.
4. How much extra memory is safe.
5. Online play. It was not tested, and both players would need the same park.

## Next milestone

1. Watch fielders at the tall wall, and decide between climbable type 2 and unclimbable type 5.
2. Add new drawn pieces with matching structure collision, starting with one simple block behind center field.
3. A fingerprint that both players must match before a game starts.
