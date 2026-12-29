# Stadium editor: status

Updated 2026-12-29. Tested on Linux, and on a Windows 11 PC from the command line with a real game. The window has not been used by hand on Windows.

## Works
- 114 surfaces across the six parks and Toy Field, with a 3D preview made from the user's own disc. A marked test design on all of them
  was photographed in the running game and compared with the preview: they agree, except for colours in Toy Field and haze in Wario Palace.
  Peach Garden's stand floor is almost hidden by the crowd and was not picked out for certain. See [docs/PICTURES.md](docs/PICTURES.md)
- Repeating pictures, plain colours, smaller far-away versions, a matching grass edge, and Mario Stadium at night
- **See it in the game:** an optional private, offline Rio run that brings back real pictures from set cameras
- **Sample parks:** Moonlight Park (Mario Stadium) and Ivy Lane Grounds (Peach Garden), built into the program from `samples/` (24 MB).
  All of the art was drawn by code, without game pictures
- **Original pictures:** save the game's own picture of one surface, or of a whole park, edit it and bring it back. All 114 come back exactly when unchanged.
  Edited, five surfaces reach further than their own picture: `mario-grass`, `mario-dirt`, `mario-wall`, `yoshi-grass` and `peach-edging`. The window says so there
- PNG import, placement, save and reopen, conflict check, all-or-nothing export to a new folder
- Every surface is proven again on the user's disc before each export

## Walls, for private offline games only
- **Walls** in the same window and program: drag or type, live check, the real changed park in 3D with the user's art, and a private copy
  that is compared byte for byte. Six of seven parks, not Toy Field. Also on the command line. No Python needed.
  Limits, checks and live results: [docs/WALLS.md](docs/WALLS.md). Never for NetPlay or league games, and league sharing stays closed.
- A wall in Mario Stadium goes into two park files, for day and for Rio's **Night Mario Stadium**. Both are checked, and one failure stops the build.
- The old **Field layout** is no longer a second wall tool. It shows only when an older study is opened, and moves over with one button.
  For the parks with hazard choices it is now called **Hazard study**.
- Python stays as the reference (`geometry/`). Only Python has the Chicago backdrop and the hazard plans. `geometry/geometry.py` keeps the
  first Mario Stadium wall studies. See [docs/GEOMETRY_WRITER.md](docs/GEOMETRY_WRITER.md).

## Agents
- 17 tools from one list (`src/tools.rs`), over MCP (`mssb-park-editor mcp`) and as commands (`mssb-park-editor call`). Guide: [AGENTS.md](AGENTS.md).
- MCP revision 2026-07-28, and 2025-11-25, 2025-06-18 and 2024-11-05 for older clients. Written by hand, no new dependency.
- `look` draws the park in software (`src/draw.rs`). Compared with the window from 70 cameras and with Project Rio from 10: see [Verification](docs/PARK_TESTS.md).
- Not possible yet: an agent that cannot write files can only use plain colours and pictures it is given.

## Tested on Linux, USA revision 0
| Command, from `tools/stadium` | Result |
|---|---|
| `cargo test --locked` without a game | 77 passed. The protocol, the agent tools, the wall checks and a whole copy run without a game |
| `MSSB_DISC=FOLDER WALL_CASES=NEW.json cargo test -- --include-ignored` | 92 tests. Run for the original pictures: all but the Python wall answers and the 1.5 GB copy, which did not change. One needs an extracted folder |
| Python against the program | two runs of 2,086 cases (most walls are in both) and one full copy per park, all identical |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` | clean |
| `node --test tests/*.test.mjs` | 21 passed |
| `node tests/mcp.mjs` with the official MCP client library | passed with the current protocol and with the older one |
| `node tests/window.mjs` (variables in README) | passed with 3D and without |
| `python3 audit.py DISC` | 1,571 files searched, 0 failed (not repeated for the walls) |

`python3 geometry/wall_cases.py DISC NEW.json` makes the Python answers for `WALL_CASES`. It takes about 8 minutes.

Covered: wrong revision and patched games, changed textures, blend, shape and direction, unknown surfaces,
bad pictures, extreme numbers, reserved folder names, existing folders, links, locked folders, no leftovers,
same input gives the same bytes, only chosen files written, and the whole disc unchanged by hash.

A second tester ran earlier snapshots on a Mac with an ISO. The outputs then matched Linux byte for byte.

Saved originals were compared with the textures Project Rio 2.3.0 decodes itself, in one offline demo in Peach Garden: 15 pictures, all the same colours. One had
its half-clear pixels one step (of 255) off, which is fixed. A pack made from three edited originals showed them in the right places in the same demo.

## Limits
- A design with original pictures in it does not open in test 3 or older.
- An edited original has one picture for the whole surface, also where the game mixes several. The other source pictures are not saved.
- The preview leaves out moving props, players, effects, the score digits and Wario Palace's drifting haze.
- "See it in the game" was tested on Linux with the program unpacked from the official 2.3.0 AppImage, in a container.
  The AppImage file itself, Windows and Mac were not tested.
- Mario Stadium's round badge is mirrored by day but not at night, so letters on it read backwards at night.
- The browser's software 3D renderer crashed here. The editor then continues without 3D.
- Text on Wario Palace's far left banner reads backwards, because the game mirrors it.
- Windows 11, 29 December 2026, test 4 from the command line: all 31 pictures of Mario Stadium came back the same after export and import, with new grass only the grass was different, and it showed in Project Rio 2.3.0. A copy with the right-center wall 8 m closer and 12 m high was played for one inning offline, and a hit bounced off the wall in its new place. Not tested on Windows: the window.
