# Stadium editor: status

Updated 2026-12-23. Tested on Linux. There is no download yet.

## Works
- 114 surfaces across the six parks and Toy Field, with a 3D preview made from the user's own disc. A marked test design on all of them
  was photographed in the running game and compared with the preview: they agree, except for colours in Toy Field and haze in Wario Palace.
  Peach Garden's stand floor is almost hidden by the crowd and was not picked out for certain. See [docs/PICTURES.md](docs/PICTURES.md)
- Repeating pictures, plain colours, smaller far-away versions, a matching grass edge, and Mario Stadium at night
- **See it in the game:** an optional private, offline Rio run that brings back real pictures from set cameras
- **Sample parks:** Moonlight Park (Mario Stadium) and Ivy Lane Grounds (Peach Garden), built into the program from `samples/` (24 MB).
  All of the art was drawn by code, without game pictures
- PNG import, placement, save and reopen, conflict check, all-or-nothing export to a new folder
- Every surface is proven again on the user's disc before each export

## Walls, a separate offline tool
- `python3 geometry/window.py`: pick a park, edit its outfield wall, build a private copy. Six of seven parks, not Toy Field.
  Limits, checks and live results: [docs/WALLS.md](docs/WALLS.md). Never for NetPlay or league games.
- `geometry/geometry.py` keeps the first Mario Stadium wall studies. See [docs/GEOMETRY_WRITER.md](docs/GEOMETRY_WRITER.md).

## Tested on Linux, USA revision 0
| Command, from `tools/stadium` | Result |
|---|---|
| `MSSB_DISC=... cargo test -- --include-ignored` | 37 passed with an ISO, and the one folder-only test passed with an extracted game |
| `cargo clippy --all-targets` | no warnings |
| `node --test tests/layout.test.mjs` | 11 passed |
| `node tests/window.mjs` (variables in README) | passed with 3D and without |
| `python3 audit.py DISC` | 1,571 files searched, 0 failed |

Covered: wrong revision and patched games, changed textures, blend, shape and direction, unknown surfaces,
bad pictures, extreme numbers, reserved folder names, existing folders, links, locked folders, no leftovers,
same input gives the same bytes, only chosen files written, and the whole disc unchanged by hash.

A second tester ran earlier snapshots on a Mac with an ISO. The outputs then matched Linux byte for byte.

## Limits
- The preview leaves out moving props, players, effects, the score digits and Wario Palace's drifting haze.
- "See it in the game" was tested on Linux with the program unpacked from the official 2.3.0 AppImage, in a container.
  The AppImage file itself, Windows and Mac were not tested.
- Mario Stadium's round badge is mirrored by day but not at night, so letters on it read backwards at night.
- The browser's software 3D renderer crashed here. The editor then continues without 3D.
- Text on Wario Palace's far left banner reads backwards, because the game mirrors it.
- Windows was not tested here.
