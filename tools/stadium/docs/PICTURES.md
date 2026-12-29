# Every picture in every park

What each picture covers, whether Park Editor can change it, what else shares it, and how it was checked. USA revision 0, Rio 2.3.0, December 2026.

| Park | Surfaces in the editor | Pictures the park draws | Editable, or handled for you |
|---|---|---|---|
| Mario Stadium | 31 | 129 | 35 |
| Bowser Castle | 15 | 60 | 15 |
| Wario Palace | 17 | 66 | 17 |
| Yoshi Park | 11 | 112 | 13 |
| Peach Garden | 18 | 107 | 22 |
| DK Jungle | 14 | 56 | 14 |
| Toy Field | 8 | 23 | 8 |

A surface can cover several pictures. For example, the outfield wall of Mario Stadium has two, and changing the grass also redraws the ragged
edge around the dirt.

Saving a surface's original gives its main picture, one file for each of the 114 surfaces. These are the game's art, for your own use.

## How it was checked in the game

1. Every picture of a park was replaced by a test picture with its own number, an F for direction and a red left edge. A private, offline Rio run
   photographed the park from 11 set cameras. Four more looked up at the sky, for the skies of Mario Stadium,
   Bowser Castle and DK Jungle and for both samples. This shows which number covers what. Done for all seven parks.
2. The editor then exported its own marked design for **every surface of every park**, and the same cameras photographed it. The editor's preview was
   taken from the same spots and compared. Direction, mirroring, cropping and repeats agreed on every surface seen. Colours agreed
   too, except in Toy Field.
3. Mario Stadium was also checked at night.

Names of small trim come from its position and shape, not from a close look at each piece.

**Seen best** in the tables is the camera that shows most of the picture, measured in the editor's preview. That preview agrees with the game, but the
column itself is a calculation, not a game picture.

| Marked design | Middle difference, preview to game | Share of the picture that agrees |
|---|---|---|
| Mario Stadium | 3.0 | 84% |
| Bowser Castle | 1.0 | 86% |
| Wario Palace | 10.0 | 56% |
| Yoshi Park | 1.0 | 91% |
| Peach Garden | 1.0 | 93% |
| DK Jungle | 2.0 | 91% |
| Toy Field | 39.0 | 32% |
| Sample "Moonlight Park" | 2.0 | 87% |
| Sample "Ivy Lane Grounds" | 1.0 | 93% |

Difference is out of 255. The rest is mostly players, props and the crowd's movement.

## What the preview leaves out

- Moving things: hazards, palms, boats, flags, water, fire, the score digits, players, and the crowd's movement.
- **Wario Palace:** a drifting haze in front of the walls, so dark pictures look a little paler in the game. The gold shine is flat too.
- **Bowser Castle, DK Jungle, Peach Garden:** lava, waterfalls, sunbeams and pond water.
- The clouds turn slowly during a game. The preview shows where they start.
- **Toy Field:** the preview is rough. The plastic is shiny and clearly darker in the game, and the preview has holes where the pads are.
- The preview now follows the game for haze, shadows, light layers, night, repeats, edges and draw order.

**See it in the game** shows all of these, with one catch. **Mario Stadium's palms, boat and moving sea are not drawn while a batter waits** at the
plate, because the batting camera never sees them. This is in the original too (`sta_c0.c`: hidden in the states default and at bat). The set
cameras do see that spot, so pictures of the same park can differ: with palms when a ball was in play at that moment, without them when not.

## Things to know when designing

- **Repeats.** Most walls, floors and skies show the picture many times. Edges must meet. Some copies are mirrored, so avoid words.
- **Smaller versions.** Grass, dirt, sand and stone floors are also drawn from half-size versions far away. The editor writes these files itself.
- **Night.** Mario Stadium at night uses the same pictures with less light, plus its own sky. The round scoreboard badge is **mirrored by day but not
  at night**, so a badge with letters reads backwards at night. One pack cannot fix both. A symmetrical badge avoids it.
- **Shared.** Mario Stadium's pictures also appear in its minigame, its practice park and partly in Bowser Castle's practice park. Some files
  hold a picture that they never draw. The window names those apart, and the tables leave them out. Example: the sky colour of Mario Stadium is
  stored in Yoshi Park, but Yoshi Park keeps its own sky. This was checked in the game with the Moonlight Park pack on.
- **Skies.** Mario Stadium by day, Bowser Castle and DK Jungle draw a **sky colour** behind a ring of clouds. The cloud ring ends about 20 to 27
  degrees up, so a changed cloud picture without a matching sky colour shows a hard line when the camera looks up. Match the colours, or let the top
  of the cloud picture fade out. All other skies, night included, are one picture whose top line is pulled up to the point overhead. Keep that
  line one plain colour, or streaks appear.
- The two mowing patterns also colour the small field on the Challenge map. `audit.py` searched all 1,571 files on the disc: no other
  editable picture was found outside the park files, except in Toy Field's own moving parts.
- **Light tower boards.** Two small spots of this picture also colour the foul lines on the outfield wall. See [Play cues](#play-cues).
- **Crowd.** In Mario Stadium and Peach Garden the game copies fans into the picture while you play, so its name keeps changing.
- **Readability.** Lines, bases, plates and hazards are left alone on purpose. Keep the ball visible: it is white and small.

## Play cues

Things players read during a game: foul lines, foul poles, bases, plates, wall lines and warning edges. For the six league parks, and for Mario
Stadium at night, each drawn piece at these places was matched with its picture.

**One picture lends its colour to a play cue: Mario Stadium's Light tower boards.** The white foul lines painted on the outfield wall
have no picture of their own. The game stretches one small spot of the boards over each line:

| Line | Spot on the boards | Size of the spot |
|---|---|---|
| Left | 37% from the left, 23% from the top | under 1% of the width, 3% of the height |
| Right | 69% from the left, 27% from the top | under 1% of the width, under 1% of the height |

The editor keeps both spots white, with a small margin, unless you untick **Keep the foul lines on the wall white**. On a dark board each shows as
a tiny white dot, so put a light star or letter there. Moonlight Park has a star on each. Packs exported before this change can have dark lines.

**No other league park does this**, and neither does Ivy Lane Grounds. The foul lines on the ground, the foul poles, bases, plates, pitching rubbers and
batter boxes have their own pictures in all six, and the editor leaves those alone. The light stripe on Bowser Castle's foul pole
towers has its own picture too.

**Some editable pictures are a cue themselves.** Keep them easy to tell from what is around them:

| Park | Surface | What players read |
|---|---|---|
| Mario Stadium | Infield dirt | The warning track in front of the wall |
| Mario Stadium | Outfield wall top | The top edge of the wall |
| Bowser Castle | Stone trim, Pale paving | The base paths |
| Bowser Castle | Outfield wall | The brick of the foul pole towers. A very light wall hides the light stripe on them |
| Bowser Castle | Bronze rail | The rail on the low outfield walls and around the lava pits |
| Yoshi Park | Outfield fence, Infield fence | The fence changes from pale to brown at the foul poles. Keep the two different |
| Peach Garden | Foul pole pennants | Where the foul line meets the wall, under each pole |
| DK Jungle | Wooden mound and bases | The round floors under the bases |
| DK Jungle | River bed | Where the river crosses the field |

In Ivy Lane Grounds the pennants are green on a green wall. Their light edges keep them visible, but they stand out less than the original red.

## Moving things

Props, hazards and effects come from a second file for each park. Their pictures are not in the tables. Rio can replace them too, but the editor
does not offer them, because it cannot show them in place, and many are hazards that players must recognise.

## Mario Stadium

129 pictures drawn, 35 of them editable or handled for you. Stored but never drawn: 3, 5, 7, 13, 14, 70, 71, 72, 74, 114, 120.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 0 | The sky above and behind the clouds, by day | Yes | **Sky colour**, whole sky | practice, Bowser practice | Looking up |
| 1 | The sky all around | Yes | **Clouds**, repeats | practice, Bowser practice | Home run |
| 2 | Crowd | No | crowd, redrawn while you play | Mario Stadium minigame, Peach Garden | Behind home plate |
| 4 | Crowd | No | crowd, redrawn while you play | its minigame | Left foul ground |
| 6 | Crowd | No | crowd, redrawn while you play | - | not from the test cameras |
| 8 | Crowd | No | crowd, redrawn while you play | Mario Stadium minigame, Peach Garden | Behind home plate |
| 9 | Crowd | No | crowd, redrawn while you play | Mario Stadium minigame, Peach Garden | Behind home plate |
| 10 | Crowd | No | crowd, redrawn while you play | its minigame | Left foul ground |
| 11 | Base paths, mound and warning track | Yes | **Infield dirt**, repeats | night, practice, Bowser practice | From home plate |
| 12 | All the grass, infield and outfield | Yes | **Grass**, repeats | night, practice, Bowser practice | Outfield |
| 15 | Foul lines | No | needed to read the game: lines, bases, plates | Mario Stadium minigame, Mario Stadium practice, Bowser Castle practice, Yoshi Park, Peach Garden, Peach Garden minigame | Overhead |
| 16 | Batter boxes and lines | No | needed to read the game: lines, bases, plates | Mario Stadium minigame, Mario Stadium practice, Bowser Castle practice, Yoshi Park, Peach Garden, Peach Garden minigame | From home plate |
| 17 | Batter box dirt | Yes | with **Infield dirt** | night, practice | From home plate |
| 18 | Edge between grass and dirt | Yes | drawn from your grass and dirt | night, practice | From home plate |
| 19 | Line edges | No | needed to read the game: lines, bases, plates | Mario Stadium minigame, Mario Stadium practice, Yoshi Park, Peach Garden, Peach Garden minigame | Overhead |
| 20 | Line edges | No | needed to read the game: lines, bases, plates | Mario Stadium minigame, Mario Stadium practice, Yoshi Park, Peach Garden, Peach Garden minigame | From home plate |
| 21 | Home plate | No | needed to read the game: lines, bases, plates | night, practice, Bowser practice | Outfield |
| 22 | Bases | No | needed to read the game: lines, bases, plates | night, practice, Bowser practice | Left foul ground |
| 23 | Worn dirt | No | shadow or light painted over other pictures | night, practice | From home plate |
| 24 | Worn dirt light | No | shadow or light painted over other pictures | night, practice | From center field |
| 25 | Lighter stripes inside the diamond | Yes | **Mowing pattern, infield**, repeats | night, practice | From home plate |
| 26 | Lighter stripes on the outfield grass | Yes | **Mowing pattern, outfield**, repeats | night, practice | Outfield |
| 27 | The wall from corner to corner | Yes | **Outfield wall**, repeats | night, practice, Bowser practice | Home run |
| 28 | Outfield wall, left-center | Yes | with **Outfield wall** | night, practice, Bowser practice | Home run |
| 29 | The flat top edge of the outfield wall | Yes | **Outfield wall top**, repeats | night, practice, Bowser practice | Overhead |
| 30 | The long pale band along both decks | Yes | **Deck front**, repeats | night, practice, Bowser practice | Behind home plate |
| 31 | The curved roofs seen from above | Yes | **Roof, top**, repeats | night, practice | Overhead |
| 32 | The low walls in foul ground | Yes | **Side walls**, repeats | night, practice, Bowser practice | Behind home plate |
| 33 | Roof edge beams | No | tiny or thin trim | night, practice | Right foul ground |
| 34 | The flat top edge of the low walls | Yes | **Side wall top**, repeats | night, practice, Bowser practice | Behind home plate |
| 35 | Behind the benches on both sides | Yes | **Dugout back wall**, repeats | night, practice, Bowser practice | Right foul ground |
| 36 | Roof edge beams | No | tiny or thin trim | night, practice | Left foul ground |
| 37 | Blue wall behind the stands | No | could be added, no clear need yet | night, practice, Bowser practice | Left field |
| 38 | White rails | No | tiny or thin trim | night, practice, Bowser practice | Overhead |
| 39 | Dugout side | No | could be added, no clear need yet | night, practice, Bowser practice | From center field |
| 40 | Dugout floor | No | could be added, no clear need yet | night, practice, Bowser practice | Right foul ground |
| 41 | The curved roofs seen from the field | Yes | **Roof, underside**, repeats | night, practice | Left field |
| 42 | Roof edge beams | No | tiny or thin trim | night, practice | Left foul ground |
| 43 | Dugout roof | No | could be added, no clear need yet | night, practice, Bowser practice | not from the test cameras |
| 44 | Dugout ends | No | tiny or thin trim | night, practice, Bowser practice | From center field |
| 45 | Dugout roof | No | could be added, no clear need yet | night, practice, Bowser practice | High stands |
| 46 | Stairs between the seats | Yes | **Steps**, repeats | night, practice, Bowser practice | Behind home plate |
| 47 | Concrete behind the stands | No | could be added, no clear need yet | night, practice, Bowser practice | Left field |
| 48 | Stand ends | No | tiny or thin trim | night, practice, Bowser practice | Behind home plate |
| 49 | Benches | No | cut sheet or shape: many small pieces | night, practice | Right foul ground |
| 50 | Walkways | No | could be added, no clear need yet | night, practice, Bowser practice | Overhead |
| 51 | Walkways | No | could be added, no clear need yet | night, practice, Bowser practice | Overhead |
| 52 | Seats of the lower deck, behind the crowd | Yes | **Lower seats**, repeats | night, practice | Overhead |
| 53 | Seats of the upper deck, behind the crowd | Yes | **Upper seats**, repeats | night, practice | Overhead |
| 54 | Stand doorways | No | could be added, no clear need yet | night, practice, Bowser practice | Behind home plate |
| 55 | Stand ends | No | tiny or thin trim | night, practice | Outfield |
| 56 | Stand ends | No | tiny or thin trim | night, practice | Outfield |
| 57 | Stand doorways | No | could be added, no clear need yet | night, practice, Bowser practice | From center field |
| 58 | Foul poles | No | needed to read the game: lines, bases, plates | night, practice | Left field |
| 59 | Light tower plates | No | tiny or thin trim | night, practice | Looking up |
| 60 | The two boards on the light towers in left and right field | Yes | **Light tower boards**, one picture | night, practice | Looking up |
| 61 | Roof pillars | No | tiny or thin trim | night, practice | From center field |
| 62 | Roof pillars | No | tiny or thin trim | night, practice | Right foul ground |
| 63 | Roof pillars | No | tiny or thin trim | night, practice | Left foul ground |
| 64 | Roof trusses | No | cut sheet or shape: many small pieces | night, practice | Left foul ground |
| 65 | Light tower beams | No | cut sheet or shape: many small pieces | night, practice | Looking up |
| 66 | Light frames | No | cut sheet or shape: many small pieces | night, practice | Looking up |
| 67 | Big sign supports | No | tiny or thin trim | night, practice | Behind home plate |
| 68 | Lamps | No | tiny or thin trim | Mario Stadium practice | Looking up |
| 69 | Foul pole nets | No | needed to read the game: lines, bases, plates | night, practice | Right field |
| 73 | Painted on the grass behind second base | Yes | **Center field turf mark**, one picture | night, practice | From center field |
| 75 | Half-round cloths hung on the outfield wall | Yes | **Bunting**, one picture | night, practice | Home run |
| 76 | Shadows and light | No | shadow or light painted over other pictures | night, practice | Left field |
| 77 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Overhead |
| 78 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left field |
| 79 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Overhead |
| 80 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Left field |
| 81 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Left field |
| 82 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left field |
| 83 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left field |
| 84 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Overhead |
| 85 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Left field |
| 86 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Left field |
| 87 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Left foul ground |
| 88 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Right field |
| 89 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | not from the test cameras |
| 90 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Right field |
| 91 | Shadows and light | No | shadow or light painted over other pictures | night, practice, Bowser practice | Right field |
| 92 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right field |
| 93 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | not from the test cameras |
| 94 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right field |
| 95 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right field |
| 96 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right field |
| 97 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right field |
| 98 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Overhead |
| 99 | Shadows and light | No | shadow or light painted over other pictures | night, practice | Right foul ground |
| 100 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right foul ground |
| 101 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right foul ground |
| 102 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Right foul ground |
| 103 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | From center field |
| 104 | Shadows and light | No | shadow or light painted over other pictures | Mario Stadium practice | Left foul ground |
| 105 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left foul ground |
| 106 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left field |
| 107 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Overhead |
| 108 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Behind home plate |
| 109 | Bunting shadow | Cleared | goes away when you change **Bunting** | night, practice | Home run |
| 110 | Bunting shadow | Cleared | goes away when you change **Bunting** | night, practice | Left field |
| 111 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left field |
| 112 | Shadows and light | No | shadow or light painted over other pictures | night, practice | High stands |
| 113 | Shadows and light | No | shadow or light painted over other pictures | practice, Bowser practice | Left field |
| 115 | The sand beyond center field | Yes | **Beach**, repeats | night, practice | Overhead |
| 116 | The water by the beach | Yes | **Shallow water**, repeats | night, practice | Outfield |
| 117 | Reef under the water | No | could be added, no clear need yet | night, practice | Outfield |
| 118 | Water shine | No | shadow or light painted over other pictures | night, practice | Outfield |
| 119 | Dugout trim | No | cut sheet or shape: many small pieces | night, practice, Bowser practice | Right foul ground |
| 121 | Beach house ceiling | No | tiny or thin trim | night, practice | Home run |
| 122 | Beach house posts | No | tiny or thin trim | night, practice | Home run |
| 123 | Beach house floor | No | tiny or thin trim | night, practice | Home run |
| 124 | The house beyond right-center field | Yes | **Beach house roof**, repeats | night, practice | Home run |
| 125 | The house beyond right-center field | Yes | **Beach house walls**, repeats | night, practice | Home run |
| 126 | Beach house windows | No | tiny or thin trim | night, practice | Home run |
| 127 | Open sea | No | could be added, no clear need yet | night, practice | Outfield |
| 128 | Beach house light | No | shadow or light painted over other pictures | Mario Stadium practice | Home run |
| 129 | Big stadium sign | No | held on purpose | night, practice | Behind home plate |
| 130 | Far hills | No | could be added, no clear need yet | night, practice | not from the test cameras |
| 131 | Behind the stands at home plate | Yes | **Mountain**, one picture | night, practice | From center field |
| 132 | Hills and cliffs beyond the foul lines | Yes | **Rock cliffs**, repeats | night, practice | Right field |
| 133 | Hillside tree shapes | No | cut sheet or shape: many small pieces | night, practice | Left foul ground |
| 134 | The green tops of the hills | Yes | **Hillside trees**, repeats | night, practice | Left foul ground |
| 135 | The big board behind the numbers | Yes | **Scoreboard board**, one picture | night, practice | Home run |
| 136 | Scoreboard labels and number boxes | No | held on purpose | night, practice | Home run |
| 137 | The round badge on top of the scoreboard | Yes | **Scoreboard emblem**, one picture | night, practice | Home run |
| 138 | The posts that hold the scoreboard | Yes | **Scoreboard posts**, repeats | night, practice | Home run |
| 139 | Palm shadows | No | shadow or light painted over other pictures | night, practice | Overhead |

## Bowser Castle

60 pictures drawn, 15 of them editable or handled for you. Stored but never drawn: 3, 14, 16, 17, 38, 42, 45, 46, 52, 61, 62, 63, 65.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 0 | The sky above and behind the storm clouds | Yes | **Sky colour**, whole sky | its minigame | Looking up |
| 1 | The sky all around | Yes | **Storm clouds**, repeats | its minigame | Looking up |
| 2 | Empty layer over the outfield | No | fully transparent, so nothing shows | its minigame | not from the test cameras |
| 4 | Home plate and foul lines | No | needed to read the game: lines, bases, plates | - | Overhead |
| 5 | Bases | No | needed to read the game: lines, bases, plates | - | Right foul ground |
| 6 | Most of the playing field | Yes | **Stone floor**, repeats | its minigame | Outfield |
| 7 | Dark floor by the back wall | No | could be added, no clear need yet | its minigame | Overhead |
| 8 | Rounded stones around the base paths and the face | Yes | **Stone trim**, repeats | its minigame | From home plate |
| 9 | Glow on the turrets | No | tiny or thin trim | its minigame | Overhead |
| 10 | Base paths, mound and the big face in center field | Yes | **Pale paving**, repeats | its minigame | From home plate |
| 11 | Pitching rubber | No | needed to read the game: lines, bases, plates | - | From home plate |
| 12 | The rocks around the castle | Yes | **Hills**, repeats | its minigame | High stands |
| 13 | The high brick wall and the round towers in it | Yes | **Outfield wall**, repeats | its minigame | Home run |
| 15 | Foul pole tower | No | tiny or thin trim | its minigame | Right field |
| 18 | Turret tops | No | tiny or thin trim | its minigame | Home run |
| 19 | Torch pillars, top | No | tiny or thin trim | its minigame | Right field |
| 20 | Foul pole tower | No | tiny or thin trim | its minigame | Right field |
| 21 | Pillar tops | No | tiny or thin trim | its minigame | Overhead |
| 22 | Pillar tops | No | tiny or thin trim | its minigame | Overhead |
| 23 | The top rows of the outfield wall, and the low walls in foul ground | Yes | **Wall cap and side walls**, repeats | its minigame | Home run |
| 24 | Low wall walkway | No | could be added, no clear need yet | its minigame | Overhead |
| 25 | The walls behind home plate and behind the outfield | Yes | **Castle walls**, repeats | its minigame | From center field |
| 26 | Chequered roof floor | No | could be added, no clear need yet | its minigame | Overhead |
| 27 | Arch around the gate | No | tiny or thin trim | its minigame | Behind home plate |
| 28 | Battlements | No | cut sheet or shape: many small pieces | its minigame | High stands |
| 29 | The towers and walls beyond the outfield | Yes | **Outer towers**, repeats | its minigame | Right foul ground |
| 30 | Side tower blocks | No | cut sheet or shape: many small pieces | its minigame | Looking up |
| 31 | Battlements | No | cut sheet or shape: many small pieces | its minigame | Left foul ground |
| 32 | Battlements | No | cut sheet or shape: many small pieces | its minigame | Left foul ground |
| 33 | Dugout benches | No | cut sheet or shape: many small pieces | its minigame | Right foul ground |
| 34 | Stone statue | No | held on purpose | its minigame | Home run |
| 35 | Dugouts | No | cut sheet or shape: many small pieces | its minigame | From center field |
| 36 | Side forts | No | could be added, no clear need yet | its minigame | Left foul ground |
| 37 | Side fort tops | No | could be added, no clear need yet | its minigame | Left foul ground |
| 39 | The towers beside the gate behind home plate | Yes | **Gate towers**, repeats | its minigame | Behind home plate |
| 40 | Gate tower tops | No | tiny or thin trim | its minigame | Behind home plate |
| 41 | Cannon turrets | No | cut sheet or shape: many small pieces | its minigame | Outfield |
| 43 | Dugout wall top | No | tiny or thin trim | its minigame | Behind home plate |
| 44 | Dugout wall top | No | tiny or thin trim | its minigame | High stands |
| 47 | Gate posts | No | tiny or thin trim | its minigame | Behind home plate |
| 48 | Dugout spikes | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 49 | Spiked frame of the gate | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 50 | Hot rock around the lava | No | tiny or thin trim | its minigame | Overhead |
| 51 | Hot rock around the lava | No | tiny or thin trim | its minigame | Home run |
| 53 | The big door behind the batter | Yes | **Gate behind home plate**, one picture | its minigame | Behind home plate |
| 54 | The tall wooden gates at both foul poles | Yes | **Side gates**, repeats | its minigame | Right field |
| 55 | Foul pole tower | No | tiny or thin trim | its minigame | Right field |
| 56 | Dugout trim | No | tiny or thin trim | its minigame | From center field |
| 57 | Wall walkways | No | could be added, no clear need yet | its minigame | Overhead |
| 58 | Dugout wall | No | could be added, no clear need yet | its minigame | Left foul ground |
| 59 | Dugout wall trim | No | tiny or thin trim | its minigame | High stands |
| 60 | Along the low outfield walls, and around the lava pits | Yes | **Bronze rail**, repeats | its minigame | Left field |
| 64 | The row of stones along the foot of the wall | Yes | **Boulders**, repeats | its minigame | Home run |
| 66 | Chains | No | cut sheet or shape: many small pieces | its minigame | not from the test cameras |
| 67 | Dugout wall trim | No | tiny or thin trim | its minigame | High stands |
| 68 | Castle wall top | No | could be added, no clear need yet | its minigame | Behind home plate |
| 69 | Jewelled columns | No | cut sheet or shape: many small pieces | its minigame | Right field |
| 70 | Fort windows | No | tiny or thin trim | its minigame | Right foul ground |
| 71 | Cracks | No | shadow or light painted over other pictures | its minigame | Outfield |
| 72 | Lava pit grating | No | needed to read the game: lines, bases, plates | its minigame | Overhead |

## Wario Palace

66 pictures drawn, 17 of them editable or handled for you. Stored but never drawn: 35.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 0 | Gold shine | No | shadow or light painted over other pictures | - | Looking up |
| 1 | Golden head | No | held on purpose | - | Home run |
| 2 | Shadows | No | shadow or light painted over other pictures | - | Overhead |
| 3 | Statue and plates | No | tiny or thin trim | - | From home plate |
| 4 | Golden head | No | held on purpose | - | Home run |
| 5 | The low gate behind home plate | Yes | **Home gate**, repeats | - | Behind home plate |
| 6 | Window screens | No | tiny or thin trim | - | Right foul ground |
| 7 | Inside the giant W beyond center field | Yes | **Wooden doors**, repeats | - | Home run |
| 8 | Far city | No | could be added, no clear need yet | - | Left field |
| 9 | Pennants and poles | No | cut sheet or shape: many small pieces | - | Left field |
| 10 | Most of the playing field | Yes | **Outfield sand**, repeats | - | Outfield |
| 11 | The paler sand around the bases | Yes | **Infield sand**, repeats | - | From home plate |
| 12 | Sand ripples | No | shadow or light painted over other pictures | - | Outfield |
| 13 | Infield star points | No | tiny or thin trim | - | From home plate |
| 14 | Infield star rays | No | tiny or thin trim | - | From home plate |
| 15 | Batter box carpets | No | needed to read the game: lines, bases, plates | - | From home plate |
| 16 | Green base mats | No | held on purpose | - | From home plate |
| 17 | The round mat under the pitcher | Yes | **Pitcher's mound**, one picture | - | From home plate |
| 18 | Light shafts | No | shadow or light painted over other pictures | - | Overhead |
| 19 | Home plate mat pattern | No | shadow or light painted over other pictures | - | From home plate |
| 20 | Worn sand | No | shadow or light painted over other pictures | - | Right foul ground |
| 21 | Green eyes | No | tiny or thin trim | - | not from the test cameras |
| 22 | Rooftop carpets | No | tiny or thin trim | - | not from the test cameras |
| 23 | Dugout carpets | No | could be added, no clear need yet | - | Right foul ground |
| 24 | Foul lines | No | needed to read the game: lines, bases, plates | - | From home plate |
| 25 | Wall windows | No | tiny or thin trim | - | Left field |
| 26 | Tower windows | No | tiny or thin trim | - | Looking up |
| 27 | City windows | No | tiny or thin trim | - | Left foul ground |
| 28 | Cloth beside the sign | No | cut sheet or shape: many small pieces | - | Behind home plate |
| 29 | The cloth sign over the arch | Yes | **Sign behind home plate**, one picture | - | Behind home plate |
| 30 | Edge of the giant W | No | tiny or thin trim | - | Home run |
| 31 | Rooftop walls | No | tiny or thin trim | - | Right foul ground |
| 32 | Dugout curtains | No | held on purpose | - | Right foul ground |
| 33 | On the towers around the outfield | Yes | **Hanging banners**, one picture | - | Left field |
| 34 | Pairs of small flags beyond the outfield | Yes | **Pole flags**, repeats | - | High stands |
| 36 | The sky all around | Yes | **Sky**, repeats | - | Looking up |
| 37 | The ground outside the walls | Yes | **Cobbles**, repeats | - | Overhead |
| 38 | The small striped domes on the towers | Yes | **Tower domes**, repeats | - | Looking up |
| 39 | Pale stone trim | No | tiny or thin trim | - | Overhead |
| 40 | Brick walls around the park | Yes | **City bricks**, repeats | - | Left field |
| 41 | Rooftop floors | No | tiny or thin trim | - | Overhead |
| 42 | Around the giant W beyond center field | Yes | **Purple panels**, repeats | - | Home run |
| 43 | Corner stones | No | tiny or thin trim | - | Home run |
| 44 | Side cave walls | No | tiny or thin trim | - | Right field |
| 45 | The big dome behind home plate | Yes | **Dome**, repeats | - | Behind home plate |
| 46 | Minaret | No | tiny or thin trim | - | not from the test cameras |
| 47 | Ledge | No | tiny or thin trim | - | Overhead |
| 48 | The tall towers beyond the outfield, and the wall behind home plate | Yes | **Tower stone**, repeats | - | Looking up |
| 49 | Column stripes | No | tiny or thin trim | - | Behind home plate |
| 50 | Column carving | No | tiny or thin trim | - | Looking up |
| 51 | Tile band over the giant W | No | tiny or thin trim | - | Home run |
| 52 | Balcony | No | tiny or thin trim | - | Left field |
| 53 | Wall windows | No | tiny or thin trim | - | Behind home plate |
| 54 | Crooked chimneys | No | tiny or thin trim | - | Looking up |
| 55 | Minaret | No | tiny or thin trim | - | Left foul ground |
| 56 | Pots and trim | No | tiny or thin trim | - | Right foul ground |
| 57 | Pots and trim | No | tiny or thin trim | - | Left foul ground |
| 58 | The painted wall all around the field | Yes | **Outfield wall**, repeats | - | Home run |
| 59 | City wall top | No | could be added, no clear need yet | - | Right field |
| 60 | City wall top | No | tiny or thin trim | - | Overhead |
| 61 | The plaster walls around the park | Yes | **City walls**, repeats | - | Left foul ground |
| 62 | Cracked plaster | No | could be added, no clear need yet | - | Left field |
| 63 | Broken plaster | No | could be added, no clear need yet | - | Left foul ground |
| 64 | Neck of the golden head | No | tiny or thin trim | - | Outfield |
| 65 | Turban of the golden head | No | held on purpose | - | Looking up |
| 66 | Wooden beams | No | tiny or thin trim | - | Behind home plate |

## Yoshi Park

112 pictures drawn, 13 of them editable or handled for you. Stored but never drawn: 0, 9, 23, 24, 83, 84, 93, 94, 95, 112, 113, 118.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 1 | The sky all around | Yes | **Sky**, repeats | its minigame | Looking up |
| 2 | The round patches at the bases and the mound | Yes | **Dirt**, repeats | its minigame | High stands |
| 3 | All the grass, on the field and around it | Yes | **Grass**, repeats | its minigame | Overhead |
| 4 | Rock | No | could be added, no clear need yet | its minigame | Behind home plate |
| 5 | Rough grass | Yes | with **Grass** | its minigame | Outfield |
| 6 | The grass mark in the outfield, the rings around the bases, and patches outside | Yes | **Dark grass**, repeats | its minigame | Overhead |
| 7 | Batter boxes and lines | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Bowser Castle practice, Peach Garden, Peach Garden minigame | From home plate |
| 8 | Foul lines | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Bowser Castle practice, Peach Garden, Peach Garden minigame | From home plate |
| 10 | Line edges | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Peach Garden, Peach Garden minigame | From home plate |
| 11 | Line edges | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Peach Garden, Peach Garden minigame | From home plate |
| 12 | Orange dirt ring around the mound | No | could be added, no clear need yet | its minigame | From center field |
| 13 | Home plate | No | needed to read the game: lines, bases, plates | - | From home plate |
| 14 | Bases | No | needed to read the game: lines, bases, plates | - | Right foul ground |
| 15 | Mown into the grass beyond second base | Yes | **Outfield grass mark**, one picture | its minigame | From center field |
| 16 | Light in the grass mark | Cleared | goes away when you change **Outfield grass mark** | its minigame | Outfield |
| 17 | Rings around the bases, shape | No | cut sheet or shape: many small pieces | its minigame | From home plate |
| 18 | Petals around the mound | No | shadow or light painted over other pictures | its minigame | From home plate |
| 19 | Shadow in the infield | No | shadow or light painted over other pictures | - | From home plate |
| 20 | The rail fence in foul ground | Yes | **Infield fence**, repeats | its minigame | Behind home plate |
| 21 | The board fence around the outfield | Yes | **Outfield fence**, repeats | its minigame | Home run |
| 22 | Foul poles and fence posts | No | needed to read the game: lines, bases, plates | its minigame | Right field |
| 25 | Bench tops | No | tiny or thin trim | its minigame | High stands |
| 26 | The white windmill in left field and the houses | Yes | **Windmill walls**, repeats | its minigame | Outfield |
| 27 | The windmill and house roofs | Yes | **Red roofs**, repeats | its minigame | Right field |
| 28 | House steps | No | tiny or thin trim | its minigame | Right field |
| 29 | House windows | No | tiny or thin trim | its minigame | Right field |
| 30 | Doors | No | tiny or thin trim | its minigame | Right field |
| 31 | House foundations | No | tiny or thin trim | its minigame | Left field |
| 32 | Stone path | No | tiny or thin trim | its minigame | Right field |
| 33 | Windmill windows | No | tiny or thin trim | its minigame | Left field |
| 34 | Windmill ledges | No | tiny or thin trim | its minigame | Outfield |
| 35 | The long green house, and some of the trees | Yes | **House behind home plate**, repeats | its minigame | Behind home plate |
| 36 | Cardboard edges | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 37 | Cardboard edges | No | cut sheet or shape: many small pieces | its minigame | High stands |
| 38 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right field |
| 39 | Coloured card for trees and small houses | No | held on purpose | its minigame | From home plate |
| 40 | Coloured card for trees and small houses | No | held on purpose | its minigame | Home run |
| 41 | Coloured card for trees and small houses | No | held on purpose | its minigame | From home plate |
| 42 | Coloured card for trees and small houses | No | held on purpose | its minigame | From home plate |
| 43 | Coloured card for trees and small houses | No | held on purpose | its minigame | From home plate |
| 44 | Coloured card for trees and small houses | No | held on purpose | its minigame | From home plate |
| 45 | Cardboard edges | No | cut sheet or shape: many small pieces | its minigame | not from the test cameras |
| 46 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 47 | Coloured card for trees and small houses | No | held on purpose | its minigame | Left foul ground |
| 48 | Coloured card for trees and small houses | No | held on purpose | its minigame | Left field |
| 49 | Coloured card for trees and small houses | No | held on purpose | its minigame | Left field |
| 50 | Coloured card for trees and small houses | No | held on purpose | its minigame | Left field |
| 51 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 52 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 53 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 54 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 55 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 56 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 57 | Coloured card for trees and small houses | No | held on purpose | its minigame | Left field |
| 58 | Coloured card for trees and small houses | No | held on purpose | its minigame | Behind home plate |
| 59 | Coloured card for trees and small houses | No | held on purpose | its minigame | Behind home plate |
| 60 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 61 | Coloured card for trees and small houses | No | held on purpose | its minigame | Behind home plate |
| 62 | Coloured card for trees and small houses | No | held on purpose | its minigame | Right foul ground |
| 63 | Coloured card for trees and small houses | No | held on purpose | its minigame | Left foul ground |
| 64 | House pillars | No | tiny or thin trim | its minigame | Behind home plate |
| 65 | House chimney | No | tiny or thin trim | its minigame | Behind home plate |
| 66 | Apples on the house | No | tiny or thin trim | its minigame | Behind home plate |
| 67 | Post box | No | tiny or thin trim | its minigame | Behind home plate |
| 68 | Yoshi sign | No | tiny or thin trim | its minigame | Behind home plate |
| 69 | Tall building, top | No | tiny or thin trim | its minigame | Left foul ground |
| 70 | Tall building, trim | No | tiny or thin trim | its minigame | Left foul ground |
| 71 | Tall building, wall | No | could be added, no clear need yet | its minigame | Left foul ground |
| 72 | Tall building, windows | No | tiny or thin trim | its minigame | Left foul ground |
| 73 | Fruit tree | No | held on purpose | its minigame | Home run |
| 74 | Fruit tree | No | held on purpose | its minigame | Home run |
| 75 | Fruit tree | No | held on purpose | its minigame | Home run |
| 76 | Fruit tree | No | held on purpose | its minigame | Home run |
| 77 | Fruit tree | No | held on purpose | its minigame | Home run |
| 78 | Fruit tree | No | held on purpose | its minigame | Home run |
| 79 | Fruit tree | No | held on purpose | its minigame | Home run |
| 80 | Fruit tree | No | held on purpose | its minigame | Home run |
| 81 | The water around the island | Yes | **Sea**, repeats | its minigame | Outfield |
| 82 | Water shine | No | shadow or light painted over other pictures | its minigame | Outfield |
| 85 | Grass patches, shape | No | cut sheet or shape: many small pieces | its minigame | Overhead |
| 86 | Shore, shape | No | cut sheet or shape: many small pieces | its minigame | Outfield |
| 87 | Flowers and leaves | No | held on purpose | its minigame | Right field |
| 88 | Flowers and leaves | No | held on purpose | its minigame | Right field |
| 89 | Flowers and leaves | No | held on purpose | its minigame | Left field |
| 90 | Flowers and leaves | No | held on purpose | its minigame | Overhead |
| 91 | Dark gaps | No | tiny or thin trim | its minigame | not from the test cameras |
| 92 | Sunlight on the field | No | shadow or light painted over other pictures | - | Outfield |
| 96 | Shadows | No | shadow or light painted over other pictures | its minigame | Overhead |
| 97 | Shadows | No | shadow or light painted over other pictures | its minigame | Overhead |
| 98 | Shadows | No | shadow or light painted over other pictures | its minigame | Overhead |
| 99 | Shadows | No | shadow or light painted over other pictures | its minigame | Right field |
| 100 | Shadows | No | shadow or light painted over other pictures | its minigame | Overhead |
| 101 | Shadows | No | shadow or light painted over other pictures | its minigame | Left foul ground |
| 102 | Shadows | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 103 | Shadows | No | shadow or light painted over other pictures | its minigame | Left foul ground |
| 104 | Shadows | No | shadow or light painted over other pictures | its minigame | Overhead |
| 105 | Shadows | No | shadow or light painted over other pictures | its minigame | Left field |
| 106 | Shadows | No | shadow or light painted over other pictures | its minigame | Left field |
| 107 | Shadows | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 108 | Shadows | No | shadow or light painted over other pictures | its minigame | Right foul ground |
| 109 | Shadows | No | shadow or light painted over other pictures | its minigame | Right foul ground |
| 110 | Shadows | No | shadow or light painted over other pictures | its minigame | Right foul ground |
| 111 | Shadows | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 114 | Shadows | No | shadow or light painted over other pictures | its minigame | Behind home plate |
| 115 | Shadows | No | shadow or light painted over other pictures | its minigame | Behind home plate |
| 116 | Shadows | No | shadow or light painted over other pictures | its minigame | High stands |
| 117 | Shadows | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 119 | Shadows | No | shadow or light painted over other pictures | its minigame | From home plate |
| 120 | Shadows | No | shadow or light painted over other pictures | its minigame | Overhead |
| 121 | Shadows | No | shadow or light painted over other pictures | its minigame | Left foul ground |
| 122 | Shadows | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 123 | Shadows | No | shadow or light painted over other pictures | its minigame | Right foul ground |

## Peach Garden

107 pictures drawn, 22 of them editable or handled for you. Stored but never drawn: 0, 3, 4, 5, 6, 7, 8, 9, 10.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 1 | The sky all around | Yes | **Sky**, repeats | its minigame | Looking up |
| 2 | Crowd | No | crowd, redrawn while you play | Mario Stadium, Mario Stadium minigame | Right foul ground |
| 11 | All the grass | Yes | **Grass**, repeats | its minigame | Overhead |
| 12 | Base paths, mound and garden paths | Yes | **Clay paths**, repeats | its minigame | From home plate |
| 13 | Clay paths, same picture as 12 | Yes | with **Clay paths** | its minigame | From home plate |
| 14 | Path between mound and home | No | tiny or thin trim | its minigame | From home plate |
| 15 | Foul lines | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Bowser Castle practice, Yoshi Park, Peach Garden minigame | Overhead |
| 16 | Batter boxes and lines | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Bowser Castle practice, Yoshi Park, Peach Garden minigame | From home plate |
| 17 | Line edges | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Yoshi Park, Peach Garden minigame | Overhead |
| 18 | Line edges | No | needed to read the game: lines, bases, plates | Mario Stadium, Mario Stadium minigame, Mario Stadium practice, Yoshi Park, Peach Garden minigame | From home plate |
| 19 | Home plate | No | needed to read the game: lines, bases, plates | its minigame | From home plate |
| 20 | Bases | No | needed to read the game: lines, bases, plates | its minigame | Left foul ground |
| 21 | The low hedges in the outfield | Yes | **Hedges**, repeats | its minigame | Right field |
| 22 | Edging corners | No | tiny or thin trim | its minigame | From home plate |
| 23 | The stone borders of the paths | Yes | **Path edging**, repeats | its minigame | Right field |
| 24 | Path edging | Yes | with **Path edging** | its minigame | Outfield |
| 25 | Path edging | Yes | with **Path edging** | its minigame | Outfield |
| 26 | Path edging | Yes | with **Path edging** | its minigame | Left field |
| 27 | Round edging | No | cut sheet or shape: many small pieces | its minigame | From home plate |
| 28 | Pond rim | No | could be added, no clear need yet | its minigame | Outfield |
| 29 | The red roofs of the castle | Yes | **Castle roof**, repeats | its minigame | Looking up |
| 30 | The front of the castle | Yes | **Castle stone**, repeats | its minigame | Home run |
| 31 | Castle ledges | No | could be added, no clear need yet | its minigame | Home run |
| 32 | Castle front, upper stone | No | could be added, no clear need yet | its minigame | Home run |
| 33 | Castle base | No | tiny or thin trim | its minigame | Home run |
| 34 | The tall pillars on the castle front | Yes | **Castle pillars**, repeats | its minigame | From center field |
| 35 | Spire tops | No | cut sheet or shape: many small pieces | its minigame | Outfield |
| 36 | The big door beyond center field | Yes | **Castle door**, one picture | its minigame | Home run |
| 37 | Door hinges | No | tiny or thin trim | its minigame | Home run |
| 38 | Castle windows | No | tiny or thin trim | its minigame | Outfield |
| 39 | The rough stone walls beyond the outfield corners | Yes | **Garden outer walls**, repeats | its minigame | Right field |
| 40 | Outer wall top | No | tiny or thin trim | its minigame | Overhead |
| 41 | Outer wall corners | No | tiny or thin trim | its minigame | Left field |
| 42 | Outer wall windows | No | cut sheet or shape: many small pieces | its minigame | Right field |
| 43 | The brick wall around the field | Yes | **Garden wall**, repeats | its minigame | Behind home plate |
| 44 | Pebble ground | No | could be added, no clear need yet | its minigame | Overhead |
| 45 | Brick under the stands | No | could be added, no clear need yet | its minigame | Behind home plate |
| 46 | Stair trim | No | tiny or thin trim | its minigame | Left field |
| 47 | Stairs | No | tiny or thin trim | its minigame | Left field |
| 48 | Garden wall top | No | tiny or thin trim | its minigame | Left foul ground |
| 49 | Garden wall ends | No | tiny or thin trim | its minigame | Left field |
| 50 | Garden wall ends | No | tiny or thin trim | its minigame | Left foul ground |
| 51 | Golden arches | No | tiny or thin trim | its minigame | Home run |
| 52 | Arcade columns | No | tiny or thin trim | its minigame | Right foul ground |
| 53 | Arcade arches | No | tiny or thin trim | its minigame | Right foul ground |
| 54 | Arcade ceiling | No | tiny or thin trim | its minigame | Right foul ground |
| 55 | Arcade floor edge | No | tiny or thin trim | its minigame | Right foul ground |
| 56 | Arcade trim | No | cut sheet or shape: many small pieces | its minigame | Right foul ground |
| 57 | The red steps between the seats | Yes | **Stand steps**, repeats | its minigame | Left foul ground |
| 58 | The red floor under the crowd | Yes | **Stand floor**, repeats | its minigame | Left foul ground |
| 59 | Stand steps, stone | No | tiny or thin trim | its minigame | Left foul ground |
| 60 | Balcony front | No | could be added, no clear need yet | its minigame | Left foul ground |
| 61 | Dugout columns | No | tiny or thin trim | its minigame | Left foul ground |
| 62 | The pale walls behind home plate | Yes | **Court walls**, repeats | its minigame | Behind home plate |
| 63 | Court wall top | No | tiny or thin trim | its minigame | Right foul ground |
| 64 | Carved bands | No | tiny or thin trim | its minigame | Behind home plate |
| 65 | Court floor | No | could be added, no clear need yet | its minigame | Behind home plate |
| 66 | Court arch | No | tiny or thin trim | its minigame | Behind home plate |
| 67 | Carved arch over the portrait | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 68 | Portrait columns | No | tiny or thin trim | its minigame | Behind home plate |
| 69 | Portrait frame | No | tiny or thin trim | its minigame | Behind home plate |
| 70 | Portrait frame | No | tiny or thin trim | its minigame | Behind home plate |
| 71 | Columns | No | held on purpose | its minigame | Behind home plate |
| 72 | Columns | No | held on purpose | its minigame | Behind home plate |
| 73 | Portrait frame | No | tiny or thin trim | its minigame | Behind home plate |
| 74 | Column tops | No | tiny or thin trim | its minigame | Behind home plate |
| 75 | Red carpet stairs | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 76 | Red carpet | No | tiny or thin trim | its minigame | not from the test cameras |
| 77 | Red carpet | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 78 | Stair rails | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 79 | Dugout roof | No | cut sheet or shape: many small pieces | its minigame | Behind home plate |
| 80 | Dugout wall | No | could be added, no clear need yet | its minigame | Right foul ground |
| 81 | Stair walls | No | tiny or thin trim | its minigame | Behind home plate |
| 82 | Stair walls | No | tiny or thin trim | its minigame | not from the test cameras |
| 83 | Flag poles | No | needed to read the game: lines, bases, plates | its minigame | Right field |
| 84 | Flag pole tops | No | tiny or thin trim | its minigame | not from the test cameras |
| 85 | Pennant tips | No | tiny or thin trim | its minigame | Left field |
| 86 | The two cloths under the foul poles | Yes | **Foul pole pennants**, one picture | its minigame | Right field |
| 87 | Pennant tips | No | tiny or thin trim | its minigame | Left field |
| 88 | Dugout sofas | No | cut sheet or shape: many small pieces | its minigame | Left foul ground |
| 89 | Tree trunks | No | tiny or thin trim | its minigame | High stands |
| 90 | Trees | No | could be added, no clear need yet | its minigame | Left field |
| 91 | Trees | No | could be added, no clear need yet | its minigame | Left field |
| 92 | The hills around the garden | Yes | **Hills**, repeats | its minigame | High stands |
| 93 | High on the castle beyond center field | Yes | **Castle emblem**, one picture | its minigame | Home run |
| 94 | Between the columns behind the batter | Yes | **Portrait behind home plate**, one picture | its minigame | Behind home plate |
| 95 | Evening shade over the castle | No | shadow or light painted over other pictures | its minigame | Outfield |
| 96 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Home run |
| 97 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Home run |
| 98 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Home run |
| 99 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Outfield |
| 100 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Outfield |
| 101 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Outfield |
| 102 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Right field |
| 103 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Outfield |
| 104 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Right field |
| 105 | Shadows and light | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 106 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Right foul ground |
| 107 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Right foul ground |
| 108 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Right foul ground |
| 109 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Left field |
| 110 | Shadows and light | No | shadow or light painted over other pictures | its minigame | not from the test cameras |
| 111 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Left foul ground |
| 112 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Overhead |
| 113 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Behind home plate |
| 114 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Behind home plate |
| 115 | Shadows and light | No | shadow or light painted over other pictures | its minigame | Behind home plate |

## DK Jungle

56 pictures drawn, 14 of them editable or handled for you. Stored but never drawn: none.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 0 | Giant banana | No | could be added, no clear need yet | - | Behind home plate |
| 1 | Palm leaves | No | held on purpose | - | Left field |
| 2 | Batter box boards | No | needed to read the game: lines, bases, plates | - | Right foul ground |
| 3 | Home plate rings | No | held on purpose | - | From home plate |
| 4 | Hut door | No | tiny or thin trim | - | Right field |
| 5 | The dark trees all around | Yes | **Jungle**, repeats | - | Right foul ground |
| 6 | Misty far trees | No | could be added, no clear need yet | - | From center field |
| 7 | Small flowers | No | tiny or thin trim | - | Right foul ground |
| 8 | The bare ground on the field and the banks | Yes | **Dirt**, repeats | - | High stands |
| 9 | Grass overhang | No | cut sheet or shape: many small pieces | - | Home run |
| 10 | The stream across the outfield | Yes | **River bed**, repeats | - | From center field |
| 11 | Sunlight on the field | No | shadow or light painted over other pictures | - | Outfield |
| 12 | The grass on the field and the banks | Yes | **Grass**, repeats | - | Overhead |
| 13 | Ragged grass patches, shape | No | cut sheet or shape: many small pieces | - | Home run |
| 14 | The outfield wall and the banks behind home plate | Yes | **Earth walls**, repeats | - | Behind home plate |
| 15 | Carved into the board fence in right-center field | Yes | **Cannon sign**, one picture | - | Right field |
| 16 | Big palm trunk | No | tiny or thin trim | - | Right foul ground |
| 17 | Big palm leaves | No | held on purpose | - | Right field |
| 18 | Shop counter | No | tiny or thin trim | - | Right field |
| 19 | Dugout badges | No | held on purpose | - | High stands |
| 20 | DK and Nintendo sign | No | cut sheet or shape: many small pieces | - | not from the test cameras |
| 21 | Small tree | No | tiny or thin trim | - | Right field |
| 22 | Vines | No | cut sheet or shape: many small pieces | - | Left field |
| 23 | Small ferns | No | tiny or thin trim | - | Outfield |
| 24 | Foul lines | No | needed to read the game: lines, bases, plates | - | From home plate |
| 25 | The wide board beyond center field | Yes | **Outfield sign**, one picture | - | Home run |
| 26 | Ferns | No | held on purpose | - | Home run |
| 27 | Palm leaves | No | held on purpose | - | Looking up |
| 28 | Broad leaves | No | held on purpose | - | Home run |
| 29 | Palm leaves | No | held on purpose | - | Right field |
| 30 | Grass tufts | No | cut sheet or shape: many small pieces | - | Behind home plate |
| 31 | Wooden posts | No | tiny or thin trim | - | Right field |
| 32 | Rope bridge | No | cut sheet or shape: many small pieces | - | Right foul ground |
| 33 | Ropes | No | tiny or thin trim | - | Right field |
| 34 | Shadows | No | shadow or light painted over other pictures | - | Overhead |
| 35 | Shadows | No | shadow or light painted over other pictures | - | Overhead |
| 36 | The sky above and behind the clouds | Yes | **Sky colour**, whole sky | - | Looking up |
| 37 | The sky all around | Yes | **Clouds**, repeats | - | Looking up |
| 38 | Sunbeams | No | shadow or light painted over other pictures | - | not from the test cameras |
| 39 | The ruins in left field | Yes | **Temple stone**, repeats | - | Left foul ground |
| 40 | Temple ledge | No | tiny or thin trim | - | Left foul ground |
| 41 | Temple faces | No | tiny or thin trim | - | Left foul ground |
| 42 | Stone wheel | No | cut sheet or shape: many small pieces | - | Left field |
| 43 | The volcano and the grey cliffs | Yes | **Rocks**, repeats | - | Home run |
| 44 | Temple base | No | tiny or thin trim | - | Left field |
| 45 | Barrels | No | cut sheet or shape: many small pieces | - | Outfield |
| 46 | The striped tent in right field | Yes | **Tent**, repeats | - | Overhead |
| 47 | Bolts | No | tiny or thin trim | - | not from the test cameras |
| 48 | Giant stalk | No | tiny or thin trim | - | Left field |
| 49 | Board fences, benches and the hut | Yes | **Planks**, repeats | - | Right foul ground |
| 50 | Tree stumps | No | tiny or thin trim | - | Right field |
| 51 | The round wooden floors at the mound and the bases | Yes | **Wooden mound and bases**, repeats | - | From home plate |
| 52 | Hut boards | No | tiny or thin trim | - | Right field |
| 53 | Palm trunks | No | tiny or thin trim | - | Left field |
| 54 | Tree bark | No | tiny or thin trim | - | Right field |
| 55 | Wooden trim around the bases | No | tiny or thin trim | - | From home plate |

## Toy Field

23 pictures drawn, 8 of them editable or handled for you. Stored but never drawn: 5, 15, 19, 26, 27.

| No. | What it covers | Editable | How, or why not | Also shown in | Seen best |
|---|---|---|---|---|---|
| 0 | The sky all around | Yes | **Night sky**, repeats | - | Looking up |
| 1 | Home plate and sign letters | No | needed to read the game: lines, bases, plates | - | Looking up |
| 2 | The machines beyond the wall | Yes | **Lamp housings**, repeats | - | Outfield |
| 3 | Lamp glass | No | tiny or thin trim | - | Outfield |
| 4 | Lamp bases | No | tiny or thin trim | - | Outfield |
| 6 | Dark pads | No | needed to read the game: lines, bases, plates | - | From home plate |
| 7 | The posts and rails behind the infield | Yes | **Grey tubes**, repeats | - | Behind home plate |
| 8 | The posts of the outfield wall | Yes | **Yellow posts**, repeats | - | Home run |
| 9 | The floor and most of the walls | Yes | **Blue plastic**, repeats | - | From center field |
| 10 | Frames and trim around the field | Yes | **Grey metal**, repeats | - | High stands |
| 11 | Red trim | No | tiny or thin trim | - | Behind home plate |
| 12 | Pitching plate | No | needed to read the game: lines, bases, plates | - | From home plate |
| 13 | Yellow frames | No | tiny or thin trim | - | Behind home plate |
| 14 | The sloped panels and the sign board behind the infield | Yes | **Blue panels**, repeats | - | Behind home plate |
| 16 | The sloped panels above the outfield wall | Yes | **Yellow panels**, repeats | - | Overhead |
| 17 | Screws | No | held on purpose | - | Behind home plate |
| 18 | Yellow screws | No | tiny or thin trim | - | Overhead |
| 20 | Floodlight bulbs | No | tiny or thin trim | Mario Stadium minigame | Looking up |
| 21 | Floodlight frames | No | cut sheet or shape: many small pieces | - | Looking up |
| 22 | Floodlight glow | No | shadow or light painted over other pictures | - | Looking up |
| 23 | Floodlight rays | No | shadow or light painted over other pictures | - | Looking up |
| 24 | Dark infield pads | No | needed to read the game: lines, bases, plates | - | High stands |
| 25 | Letters on the infield pads | No | needed to read the game: lines, bases, plates | - | High stands |
