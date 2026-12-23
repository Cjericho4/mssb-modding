# Chicago backdrop for Wiggley Field

2026-12-22. USA revision 0, normal Mario Stadium (slot 0). Offline generator, no disc is written.

It replaces the sea, beach, cottages, cliff and palms with brick apartments, rooftop bleachers and a layered skyline. These
are fixed 3D shapes in the stadium file. There is no overlay, moving sky, PRSH effect or code change.

## Run it

From the repository root, with Python 3.8 or newer. `STOCK.bin` is the unpacked stock stadium, `DISC` a clean USA disc.

```
python3 tools/stadium/geometry/chicago.py build STOCK.bin chicago.bin --pack "Wiggley Field - Mario Stadium"
python3 tools/stadium/geometry/chicago.py props DISC props.bin
python3 tools/stadium/geometry/chicago.py views chicago.bin          # optional: what six test cameras see

python3 tools/stadium/geometry/test_chicago.py                       # synthetic, no game needed
MSSB_STADIUM=STOCK.bin MSSB_DISC=DISC python3 tools/stadium/geometry/test_chicago.py     # everything
```

- **You need both files.** The sea, boat and palms are in a separate prop file and are drawn after the stadium.
- `build` accepts only the stock file. It re-reads its result and writes nothing if a check fails.
- `props` also accepts `--water`. It used to add the sea and boat, which are now always hidden, so it changes nothing.
- Existing files are never overwritten.

## What the loader needs

| | Stadium file | Prop file |
|---|---|---|
| Unpacked size | 1,488,396, stock 1,477,228 (+11,168) | Unchanged, 0x22EF0 |
| Limit | 1,491,256 unpacked, so 2,860 bytes are spare | Same size only |
| Space on the disc | 813,480 bytes. It packs to 789,120 | 0x16B18 bytes at `ZZZZ.dat` + 0x07684800 |
| Size entry to change | `StadiumFiles[0]` in `main.dol`, 1 copy in the game module, 3 in the challenge module | None |
| Sections changed | 0 layout, 3 drawing, 5 textures | Entries 2 sea, 4 boat, 7 palms |
| SHA256 | `d04effd38cb2b983f12e88098444bfd53c634cf3ee73483f23b131cffdede719` | `feb88f96879aaf38aa6f274a89ae8dc147445261378f235981d7947d35fcccb2` |

**Collision** (section 2) and the sun test (section 11) are byte-identical. Collision SHA256 is
`d59583a75639f5e3373b522ef8ee2c0a57ec2f2d44df3e581e49cca877de30d8`.

**Textures:** no custom texture is required for the city. Its two pictures are inside the stadium file. `--pack` adds 4x versions
of them, `tex1_256x128_b261a1d7646aa29e_14.png` and `tex1_256x64_c8328115202bf4cd_14.png`. The Wiggley Field v0.2 pack is
still needed for the ivy, brick, clock and turf.

## How it works

- **One new model** with 712 triangles: ground, street, apartments, bleachers, two rows of towers and a haze strip.
- **One new bone** places it at the origin with normal depth testing. The game draws bones by looping over the table
  (`CTRLBuildMatrixRelated`, `stadium_draw.c:1049`), so the new one needs no link to the others.
- **Two pictures are repainted in place:** 130 and 131, the stock hills, which are hidden. The number of textures is unchanged.
- **Hidden pieces** keep their place in the file. Only their drawing commands become no-ops, and register writes stay.
- **All artwork is original** and drawn by the generator. The towers are invented shapes with a general Chicago look.

**To make other scenery**, write a function like `city()` that adds faces with `Mesh.quad`: four corners, a colour, a point on the
visible side, and optionally a picture. `add_bone`, `add_model` and `repaint` do the rest. `TROPICAL` and the
checks are specific to Mario Stadium.

## What is hidden

| Where | Pieces |
|---|---|
| Field model 0 | Sea floor and beach: textures 115, 116, 117, 118, 127 |
| Field model 1 | Cottage: 121 to 125 |
| Field model 2 | Palm shadows 77, cottage 126 and 128, hills 130 and 131, right-field cliff 132 and 133, shore foam 139 |
| Prop file | Moving sea surface, boat, palms |

- **Only drawing changes.** The props' actors, animation, callbacks and random number calls are still in place and still run.
- **Other modes share the prop file.** The sea, boat and palms also vanish in Mario Stadium **practice**, and the sea surface
  in the Mario **minigame** stadium. Those stadium files are not edited, so their beaches remain, without water.
- **Ocean and seagull sounds remain** (`manageMarioStadiumSoundEmmitters`, `sta_c0.c`).

## What the checks cover

`build` tests the finished bytes, and the tests break parks on purpose to show that problems are caught.

- Every other drawn triangle is unchanged: 10,127 kept, 783 hidden. This includes the ivy, scoreboard, crowd and foul poles.
- Every face of the ivy wall in play must be turned toward home. The short returns beside the poles are turned away in
  the stock park, so they are left out of that rule and checked separately for being unchanged.
- Buildings stay outside the whole park. The distance is measured to whole faces, including the edges between corners. The park
  reaches 117.6 units from the city's center point and the apartments stand at about 150.
- New ground stays below the field and behind the wall.
- Six cameras see no sea, cottage or gap in the ground. Each is a grid of 32 by 24 points, so a tiny gap could be missed.
- The prop file differs only by zeros in entries 2, 4 and 7, with nothing left to draw and all register writes kept.

## State of testing

All 29 Chicago tests passed with the clean stadium and prop file. The combined Chicago and Green Monster build
uses 1,489,836 bytes for Mario Stadium. This leaves 1,420 bytes under the current limit. The game loaded the
combined collision data exactly. A controlled left-field shot came back into play. The identical setup on the
stock field produced a home run. See [the workshop results](WORKSHOP.md) for the controls and limits.

## Limits

- The scenery is static: no moving flags, trains, crowd or night lighting.
- Pop-ups, replays and cutscenes may use cameras outside the six that were checked.
- Two players need the same files. Online play was not tested.
- The stock wall leaves 2,860 spare bytes. The Green Monster leaves 1,420. Recheck the size after each edit.
