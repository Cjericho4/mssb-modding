# One park with a changed wall and changed pictures

Park Editor does both, in two modes with two results: **Pictures** makes a **texture pack**, [**Walls**](WALLS.md) makes a **private copy of the game**.
The 3D view shows them together. This page says how the two results fit together in the game.

## Using both today

1. Open your **clean** game in Park Editor. It refuses a changed game on purpose.
2. In **Pictures**, design the art and choose **Export pack**.
3. In **Walls**, change the wall and choose **Build private copy**.
4. Play the copy in Rio, offline, with the exported pack turned on.

No extra step is needed. The wall tool leaves every picture in the park file byte-identical, and Rio finds a replacement by those bytes.
The wall copy stays private and offline. The pack alone is still fine for the league.

## Tested together

2026-12-23, official Project Rio 2.3.0 on Linux, no network. Four visits per park from the same cameras: original, art only, wall only, wall and art.

| Park and wall | Pack | Result |
|---|---|---|
| Mario Stadium: left field 7.5 high, center 4 closer ("Tall left field" and "Shorter center" together) | Moonlight Park | Art on every part of the wall, 3-inning game finished |
| Mario Stadium: left field **12 high**, center 4 closer, made in the new window | Moonlight Park | Art on every part of the wall, no gap or missing picture, 3-inning game finished. Stars and bunting are three times as tall |
| Peach Garden: left wall 9 high, right wall 4 closer | Ivy Lane Grounds | Art on every part of the wall, 3-inning game finished after one extra inning |

In all three games the solid park and the drawn corners in memory were the changed file exactly, and Rio logged no errors.
Not tried: other parks, the Chicago backdrop with a pack, Windows and Mac.

## What happens to a picture on a moved wall

The wall tool moves corners and keeps every corner's place in the picture. The original art stretches in just the same way as a new one.

| Wall change | What the pictures show |
|---|---|
| Taller | Stretched upward by new height / old height. At 4 to 7.5, stars become clearly tall and thin. At 7 to 9, ivy, bricks and leaves still look right |
| Things on the wall | Bunting and pennants stretch with it. On the wall of 7.5 the bunting is nearly twice as long |
| Only some points taller | See below: straight lines bend |
| Closer to home | No visible change to the art at 4 units, on either wall |
| Ground in front | The dirt strip gets narrower and the mowing pattern is squeezed. You have to look for it |
| Painted shadows | They stay where they were |
| Joins | No gap or missing picture at the foul poles, at the castle or where the wall changes height |

**Where the wall changes height, lines bend.** Each section of wall is two triangles, and each stretches the picture in its own way. In Mario Stadium the
wall falls from 7.5 to 4 between two points. The yellow top follows the slope. The white line near the foot stays level for most of the way, then drops at
the low end. Beside the foul pole, where the height changes over 3 units, one star is badly twisted.

**One picture cannot fix a partial change.** The whole wall shares the same one or two pictures, so squashing the art to correct a tall left field would
flatten the rest. For a wall that is only partly raised:

- Good: ivy, leaves, rough stone, plain padding with upright seams. The Ivy Lane wall looks natural at 9.
- Poor: stars, badges and numbers, and a line along the foot of the wall. Moonlight Park has stars and such a line. It still looks fine from
  the infield, but not close up.

If the **whole** wall is raised by the same amount, prepare the art for the new shape: at 4 to 8 units, draw it for a wall twice as tall, or set
**Copies, top to bottom** to 2. This is worked out from the numbers and was not tried in the game.

## Wall pictures by park

| Park | Wall picture in Park Editor | One repeat, wide by tall | Also on the wall |
|---|---|---|---|
| Mario Stadium | Outfield wall (two textures, same art) | 11.9 by 4.0 | Wall top, bunting |
| Bowser Castle | Outfield wall | 6.3 by 6.1 | Wall cap, boulders, bronze rail |
| Wario Palace | Outfield wall | 10.4 by 5.7 | none |
| Yoshi Park | Outfield fence | 8.6 by 7.2 | none |
| Peach Garden | Garden wall | 6.8 by 8.0 | Foul pole pennants |
| DK Jungle | Earth walls | 15.3 by 6.4 | Planks at the log dam |

## How the program keeps them apart

- It reads only the clean game. The pictures are checked against it, and the wall is changed afterwards in the private copy.
- The 3D view draws the finished changed park file, so it shows the stretch and the bent lines.
- A pack of your own art is safe to share. A pack made from saved originals holds the game's art and is for your own use. The private copy is never shared. League sharing stays closed while a wall is changed.
- It does not correct art for a taller wall. A correct fix for partial walls is new texture coordinates in the park file, which needs its own checks.
