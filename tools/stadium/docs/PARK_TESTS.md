# Park Editor verification

## What passed

The rehearsal used a synthetic Front Office game with a CPU opponent. The matchup came from the stock exporter. The park release used the two Wiggley Field designs for Mario Stadium. Neither side started a game. This test checked the handoff and the files on disk.

| Check | Result |
| --- | --- |
| Mac, Apple silicon, clean USA ISO | 27 Park Editor Rust tests passed. The folder-only revision test ran on Linux. |
| Linux, clean extracted game | 28 Park Editor Rust tests passed, including the revision and patched-game checks. |
| Front Office on Mac | 62 default Rust tests passed. 25 optional tests were excluded from that run. Separate runs passed 11 stock tests and two native rehearsal tests. |
| JavaScript on Mac | All 180 editor and app tests passed. |
| Chromium on Linux | The editor built and checked the single game file with 3D. It also accepted the three separate files without 3D. |
| Windows x64 under Wine | 21 tests passed. Five were filtered out. The Windows export for Wiggley matched the Linux files byte for byte. Both Windows applications were cross-compiled. |
| Geometry on Mac and Linux | All 18 release tests passed on each host. Both custom reports agreed on the geometry hashes below. |
| Preview compared with the writer | Checked 6,724 combinations. Compared acceptance and all 11 points for accepted shapes. These cases use two left heights, two right heights and all 41 × 41 center and bend values. |

Mac prepared the away side. Linux prepared the home side. Each side read the local files again and accepted the other side's check. The two computers used separate copies of the clean game.

| Value | SHA-256 |
| --- | --- |
| Wiggley release | `56ddf1eda0baefc41a4b517ae8d8eb7b9feebfcd31a29deb0073e045433f8c0b` |
| Built park files | `6db7dddcae31a942b2b3192b1a6404f1c8f3ef021448b98480d3e9284e232c6d` |
| Green Monster, 62 drawn corners moved, 16 collision triangles added | `5e3b3d6c8fe71e675b11add932c3cdcebbd5c3976582e955a7e88c3a13f828e9` |
| Custom corners, 222 drawn corners moved, 54 collision triangles added | `58d7e979a10ca094e82c16fc352a7721f9c5d63bcb4222e006d4ff57dbaee4d6` |

A new rehearsal generates new IDs. Compare the two checks from that run. Keep the checks with the exact approved file. The release digest includes the club ID. A new club ID can change the digest even if the pictures stay the same.

The rehearsal also tested rejection. A stale starting game ID, a second check for the same side, a changed lineup, a changed peer digest, an edited PNG and a competing replacement all failed. The editor preserved the edited file. Reopening the correct existing pack did not create a second copy.

**The league steps on this page need Front Office and `tests/league.mjs`, which are not in this branch yet.**

## Repeat the tests

Use a clean USA revision 0 game. Use absolute paths. Keep test folders outside your active Rio profile. Build the applications from the same repository checkout. For the extracted game, point MSSB_DISC to the root of the extraction. Use a full ISO for the Front Office exporter.

```sh
cd tools/stadium
export MSSB_DISC="/path/to/clean/game.iso"
export STOCK_ISO="$MSSB_DISC"
export PARK_EDITOR="$PWD/target/release/mssb-park-editor"
cargo build --release --locked
cargo test --locked
node --test tests/*.test.mjs ../clonemaker/app/selftest/*.test.mjs
python3 geometry/test_preview.py
python3 geometry/test_release.py
(cd ../clonemaker/app && cargo test --locked --release)
```

For the tests that need the game, first run `python3 geometry/wall_cases.py "$MSSB_DISC" "/path/to/NEW.json"` once (about 8 minutes) and set WALL_CASES to that file. With an extracted folder, run `cargo test --locked -- --include-ignored`. With an ISO, add `--skip other_revisions_and_patched_games_are_refused` after `--include-ignored`. To check a saved wall, run `python3 geometry/release.py "$MSSB_DISC" "/path/to/study.park-release.json"`. Compare the geometry hash across hosts. The checker builds the wall in memory. It does not install it.

## Tools for agents

`cargo test` covers the protocol, the work folder, and that commands and MCP give the same answers, all without a game. With MSSB_DISC and `--include-ignored` it also looks
at every surface of every park, checks which edges of a picture really meet, exports, and stops and makes a private copy.

To drive the server with the official client library, install it in a folder outside the repository:

```sh
npm install --prefix /path/to/clients @modelcontextprotocol/client@2.6.0 @modelcontextprotocol/sdk@1.32.3
MCP_CLIENT=/path/to/clients PARK_EDITOR=target/release/mssb-park-editor MSSB_DISC="/path/to/clean/game.iso" node tests/mcp.mjs
```

**How true is `look`?** 2026-12-23, at 960 by 720. Against the 3D view of the window, all seven parks from ten cameras: the largest mean difference in a picture was 5.6 of 255 levels, all of
it at fine edges, because the two smooth them differently. Against Project Rio 2.3.0, Moonlight Park from ten cameras: the mean colour of a picture differed by 0 to 2 levels, except where the
game adds palms and a boat (up to 9) and in the batting view, where it adds players and its display (up to 6). It leaves out players, moving hazards, props, effects and score digits. Crowds stand in one pose.

Pictures in MCP answers are JPEG, because some programs refuse answers over 1 MB. `src/jpeg.rs` was compared with Pillow at quality 90, 65 and 25: the same size and the same mean error.
Pictures saved as files are PNG.

## Repeat the two-computer rehearsal

On computer A, save a Mario Stadium design with custom artwork. Use a new path for the rehearsal directory. Start in `tools/stadium` with the variables above.

```sh
export PARK_REHEARSAL="/path/to/new-rehearsal"
node tests/league.mjs fixture "$PARK_REHEARSAL"
(cd ../clonemaker/app && cargo test --locked --release park_rehearsal_matchup -- --ignored)
node tests/league.mjs away "$PARK_REHEARSAL" "/path/to/Wiggley.park.json"
(cd ../clonemaker/app && cargo test --locked --release park_rehearsal_document -- --ignored)
```

For a design of another park, name the park of the game: `node tests/league.mjs fixture "$PARK_REHEARSAL" "Peach Garden"`. Use a new folder for each design. The away step also checks
that another club, a changed wall and changed hazards are refused.

Front Office reads the surfaces from `../clonemaker/app/ui/season-park-surfaces.mjs`, which the catalog writes. After a change in `src/catalog.rs`, run `UPDATE_LEAGUE=1 cargo test front_office`.
Tests in both projects fail while the two differ.

On computer B, build Park Editor. Set MSSB_DISC and PARK_EDITOR to local paths. Set PARK_REHEARSAL to a separate private folder. Copy only Stadium.park-release.json, Game.park-ticket.json, Matchup.json and away.park-check.json into it. Run `node tests/league.mjs home "$PARK_REHEARSAL"`. Copy home.park-check.json back to computer A. On computer A, run `node tests/league.mjs compare "$PARK_REHEARSAL"`. Both commands must pass.

To test the window, keep the full fixture on the browser test computer. Include Wiggley.park-game.json. Set PLAYWRIGHT to the absolute path of the Playwright module. Set CHROMIUM to the browser executable if needed. Run `node tests/window.mjs`. Require both the 3D and fallback sessions to pass.

## Remaining checks

- Test both applications on a native Windows desktop. Open and save a real approval through the Front Office file dialogs on Windows and macOS. The rehearsal exercised the export code directly.
- Run the same approved matchup on two official Rio clients in a private unscored game. Verify the selected pack, both batting views, score, player identity, both Stream Helper overlays and both OBS recordings. Check rollback.
- Treat earlier offline wall experiments as evidence for those exact presets only. No new shots, online games or live broadcasts ran during this build. Require the [competitive geometry checks](LEAGUE_PARKS.md#requirements-before-competitive-geometry) before enabling a changed wall or hazard for a league game.
