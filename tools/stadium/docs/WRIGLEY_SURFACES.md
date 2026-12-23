# Mario Stadium surfaces for the original ivy skin

USA revision 0, stock Rio `2.3.0` names. Measured from the disc on 2026-12-22. **Not seen in a running game.**
Rio needs these exact file names, with `.png` added. Paint your own art; nothing here comes from the disc's pictures.

## Export list

| # | Exact name | Native | Export at | What to supply |
|---|---|---|---|---|
| 27 | `tex1_128x64_7a9971b6c1cac140_14` | 128x64 | 512x256 | Ivy wall, opaque |
| 28 | `tex1_128x64_0ca1de441c6b3222_14` | 128x64 | 512x256 | **Same picture as 27** |
| 29 | `tex1_128x8_46fc01a671300a84_14` | 128x8 | 512x32 | Outfield wall top, opaque |
| 75 | `tex1_128x64_0907887cf04b87f4_14` | 128x64 | 128x64 | Fully transparent, removes the bunting |
| 109 | `tex1_64x32_fed6608c920af54f_602f413bc39a6204_8` | 64x32 | 64x32 | **Solid black, opaque** |
| 110 | `tex1_64x32_bded1d03043bb1c5_d08f3c7c372b7f2e_8` | 64x32 | 64x32 | **Solid black, opaque** |
| 135 | `tex1_128x64_4ee152cf61a8802b_14` | 128x64 | 512x256 | Green scoreboard body, opaque |

Useful extras:

| # | Exact name | Native | Export at | Use |
|---|---|---|---|---|
| 32 | `tex1_256x32_f14b0b3d59fe77ec_14` | 256x32 | 1024x128 | Low side walls in foul ground, for matching brick |
| 34 | `tex1_128x8_a41b70aaa3d7ea9b_253e82198ad579f2_8` | 128x8 | 512x32 | Top of those side walls |
| 136 | `tex1_128x64_3094e009209760f1_2455b709350249fc_8` | 128x64 | 512x256 | Scoreboard labels and digit panels, **needs transparency** |
| 137 | `tex1_64x64_2fc3e7db12b19785_14` | 64x64 | 512x512 | Round badge or clock face. The Park Editor already flips it correctly |
| 138 | `tex1_32x32_311a1530d9118dea_fe5d44b3ad82d523_8` | 32x32 | 128x128 | Scoreboard posts, opaque |

**All of them:** smooth filtering, **no mipmaps** (no `_m` in the name, so no `_mip1` files), and repeat in both
directions. With no mipmaps, tiny leaves and thin brick lines may shimmer. Use broad ivy shapes. Export sizes are
whole multiples of native, as Rio wants.

**Colour:** the game multiplies each picture by baked light. The wall ranges from full brightness down to about 77%
red and 84% green, so paint slightly bright and leave out strong painted shadows.

## The ivy wall: 27 and 28

- **28 is not just a foot strip.** It is the full-height wall in **left-center**. 27 is the rest. Use one identical
  picture for both, or the wall changes style there.
- **Upright and unmirrored** seen from home, except one short piece in the right field corner (x 57 to 61), which is
  mirrored. Avoid words, numbers and one-off vines.
- **Shape:** one picture covers about 11 to 12.5 units of wall by 4 units high, so roughly 2.9 to 1. The file is
  2 to 1. Paint at about 2.9 to 1, then squeeze it. Otherwise leaves look 1.5 times too wide.
- **Repeats:** from about 2.5 to 5 pictures along each run, so any feature shows many times.

| Wall run, left to right | # | Picture position at its ends |
|---|---|---|
| Left corner, x -61 to -57 | 27 | 0.00 to 0.50 |
| Left field, x -57 to -42 | 27 | 0.00 to 2.50 |
| Left-center, x -42 to -13 | 28 | 0.00 to 3.00 |
| Center, x -13 to 16 | 27 | 0.00 to 2.50 |
| Right-center to right, x 16 to 57 | 27 | 0.00 to 5.00 |
| Right corner, x 57 to 61 | 27 | 0.50 to 0.00, mirrored |

**Seam rule:** runs end at a half picture and the next starts at 0. For continuous ivy, all of these must match: left
edge, right edge and the **center line**. The simplest way is to paint one 256x256 tile and place it twice.

**Foot strips:** both numbers also draw a strip from 0.7 below ground to 0.8 above. It sits 0.3 to 0.5 units
**behind** the wall face, so it is probably hidden from the field. Check for it live.

**Shadows stay:** fixed layers still draw over the ivy. They are a flat light layer at left and left-center (113), a
large soft shadow in right field (95), and another in the right corner (96). Leave all three alone.

## Wall tops: 29 and 34

- **29** is the flat top of the outfield wall, 4 units up. **34** is the flat top of the 2-unit side walls. 34 is **not**
  outfield trim.
- Both are seen edge-on and their direction varies. Use plain colour or symmetrical brick.

## Bunting: 75, 109 and 110

**109 and 110 are not shadows. They add light.** They brighten the wall and its top around the bunting.

| | Bunting (75) | Light patch |
|---|---|---|
| Places | 7: x -55, -44, -27, -7, 10, 28, 46 | The first 6 only: 110 at left, 109 at center and right |
| Width | about 3 to 5 units | about 6 to 9, so **wider than the bunting** |
| Height | 1.0 to 4.0 | 0 to 4, plus the wall top |

- **Yes, clear them** if the bunting goes. Otherwise up to six pale scalloped patches may remain on the ivy. They add
  at most about 15% brightness, so this is polish, not a blocker.
- Every triangle using 109 and 110 in these files is one of those patches. Clearing them touches nothing else found.
- Use **black** for 109 and 110, because black adds nothing. Use **transparent** for 75, because it is a normal picture.
- 75 has no transparency of its own. The bunting shape comes from its triangles, so repainting it as anything
  else keeps the fan shape. It draws after the wall, so a transparent version should leave no hole. Check live.

## Scoreboard: 135 and 136

- **135:** the front uses the left 90% of the picture. The right 10% (from about 0.90) colours the sides, top and bottom.
  The front is 14.4 by 8.4 units, about 1.7 to 1.
- **136** is a sheet of cells and must keep this layout. Positions are fractions, left to right and top to bottom:

| Cell | Left to right | Top to bottom |
|---|---|---|
| HOME | 0.00 to 0.50 | 0.01 to 0.26 |
| GUESTS | 0.50 to 1.00 | 0.01 to 0.26 |
| STRIKE | 0.00 to 0.50 | 0.27 to 0.49 |
| BALL | 0.50 to 1.00 | 0.27 to 0.49 |
| OUT | 0.00 to 0.50 | 0.51 to 0.74 |
| INNING | 0.00 to 0.50 | 0.76 to 0.99 |
| One digit panel, used 12 times | 0.51 to 0.99 | 0.52 to 0.98 |

- Keep the space around the words transparent. Keep the digit panel dark and plain, because the game draws live numbers
  over it. Those numbers are separate and were not checked here.
- Changing 135 alone is safest for a first test. The original light labels should still read on dark green.

## Where else these appear

The disc search unpacked all **1,571** catalogued files, with none failing, and looked for each picture's exact bytes. It
covered every picture in both tables except 137, which `audit.py` had already covered.

**Found only in four files:** Mario Stadium normal, minigame and practice, and Bowser Castle practice. No prop file,
menu, preview or other park has them.

| # | Mario | Mario minigame | Mario practice | Bowser practice |
|---|---|---|---|---|
| 27, 28, 29, 32, 34 | drawn | drawn | drawn | **drawn** |
| 75, 109, 110, 135, 136, 137, 138 | drawn | drawn | drawn | stored, but its field never draws them |

So the ivy will also show in Bowser Castle **practice**. Normal Bowser Castle is unaffected. A picture that
the game builds while running could not be found this way.

**Clashes with Rio's own themes:** 27, 28, 29, 32 and 34 are also replaced by the Mario Stadium part of the Candy Land,
Cyan, Golden, Purple and Red themes. Put the ivy pack above them, or turn them off. None of the bundled themes
replaces the others in the tables.

## Leave alone

- **30** (`tex1_256x32_13f965833181ec10_14`): 508 triangles of concrete all over the stands.
- **95, 96, 113:** shadow and light layers shared with other parts of the park.
- **130, 131:** distant hills. They stand to the right and behind home, **not beyond center field**, so a skyline there
  will not show in the batting view.
- Crowd sheets 2 to 10, which the game animates.

## First live check

1. Is the ivy continuous at x -57, -42, -13, 16 and 57?
2. Does left-center (28) match the rest?
3. Any pale patches, holes or leftover bunting shapes?
4. Does the ivy shimmer from the batting camera?
5. Can you still follow the ball against the wall, and read the score?
