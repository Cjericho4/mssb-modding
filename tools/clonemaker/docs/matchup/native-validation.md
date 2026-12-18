# Native league validation

Use this record with the [operator guide](native-dk.md) and [allocation design](native-design.md).
Scope the results to the builds below. Use a USA revision 0 disc.

| Component | Tested revision | Role |
| --- | --- | --- |
| [Clone Maker](https://github.com/Cjericho4/mssb-modding/commit/85aebd8cb2436ce7b6e863bb3b93498cf255f517) | `85aebd8` | Generate and verify the native package. |
| [Project Rio fork](https://github.com/Cjericho4/ProjectRio/commit/758112c8e1b09b1d0f3ea5c2a8a6f214d36d972b) | `758112c` | Load the package. Size the game pool. Apply each model. |
| [Stream Helper fork](https://github.com/Cjericho4/ProjectRioStreamHelper/commit/0772c31efed668781bac51aac04e00bd92031374) | `0772c31` | Bind the 18 identities to artwork and live statistics. |

## Rebuild the sample

1. Save [Players.league.json](showcase/mixed/Players.league.json).
2. Open **Tournament mode → Matchup files → Play league game**.
3. Select the file. Select **Build and verify**. Choose the original disc and an output folder.
4. Open **Package files and fingerprint**. Check the value below.
5. Select **Launch in Rio**. Compare the fingerprint in the title bar before you load the game.

| Check | Result |
| --- | --- |
| Native SHA-256 | `6b3ea1710a278f48fde8472689d623e1f41d5d962d24eb2b604995ee91f9fa68` |
| Broadcast SHA-256 | `c61120a37017fe34c3e0cd421c9cd87427f87713889e3f9175b56ff398e1012f` |
| Mac and Plex rebuild | Identical player file, model files and Broadcast folder |
| Incorrect fingerprint | Clone Maker withheld the output. Rio rejected the package. |
| Finished image | The mixed roster required a larger HUD archive. All 54 portraits decoded after relocation. |
| Launch | The desktop command opened the Mac fork with a temporary profile and a path that contained spaces. |

## Game and statistics

The local Mac test used automated controls and a prepared roster.
The driver supplied the picks and lineup. The game allocated its own pool.
The test driver ran in a separate build. The preview apps exclude the driver.
The longer five-inning attempt reached its time limit in the third inning.
Use the completed three-inning run for the results below.

The three-inning game ended with Summit 11 and Harbor 0. The final report contained 65 events.
Rio applied the eight fitted patterns in 36 player views. All 94 model writes matched.
The HUD and both game reports contained 18 distinct player IDs and the original character IDs.
Stream Helper matched all 20 broadcast images.
The last decoded HUD matched the final report for four batting and four pitching fields per player.

| Club | DK number | At bats | Hits | Home runs | RBI |
| --- | --- | ---: | ---: | ---: | ---: |
| Harbor | 00 | 2 | 0 | 0 | 0 |
| Harbor | 08 | 1 | 1 | 0 | 0 |
| Summit | 00 | 3 | 2 | 0 | 1 |
| Summit | 08 | 2 | 2 | 1 | 4 |

The batting sides reversed in the test. Use the club ID to match the score.
Keep the public Rio statistics service separate. These checks cover the local files and the fork.

## Painted model checks

The three test rosters cover all 54 character IDs. Each test edits a shared texture.
Mac and Plex generated identical files for all three packages.
The production Rio loader accepted the three fingerprints. It rejected an altered value for each package.
The test checks the two models for each character. It does not grade the look of a uniform.
The separate Mario test checks that individual artwork overrides a team file in both views.

| Roster | Character IDs | Far maximum in bytes | Near maximum in bytes | Distinct views | Model writes | Mismatches |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 0 | 0, 3, 6, …, 51 | 81536 | 137796 | 36 | 91 | 0 |
| 1 | 1, 4, 7, …, 52 | 76864 | 153396 | 36 | 69 | 0 |
| 2 | 2, 5, 8, …, 53 | 77568 | 142652 | 36 | 69 | 0 |

Count a view once per club, player and model size. Check each logged size against the package.
All 108 views matched. All 54 player bindings retained the original character ID.

The in-game checks stop when Rio has applied both views to every player.
Rio labels these mid-game reports with the `crash.` prefix. Each test process exited with status zero.
Exclude these interrupted game reports from league results.
Use the three-inning game above for the final statistics check.

### Repeat the package checks

Build the Rio `NativeDraftTest` target with tests enabled.
Set `MSSB_TEST_RIO_LOADER` to the absolute path of that test executable.
Set `MSSB_TOURNAMENT_BASE` to the absolute path of the original disc.
Run these commands in a shell from `tools/clonemaker`.
The temporary directory contains local game data. Keep it private.

```sh
(
  set -eu
  : "${MSSB_TOURNAMENT_BASE:?Set the disc path}"
  : "${MSSB_TEST_RIO_LOADER:?Set the Rio test path}"
  matrix=$(mktemp -d)
  trap 'rm -rf -- "$matrix"' EXIT
  export MSSB_TEST_NATIVE_MATRIX="$matrix"
  (cd core && cargo test --locked painted_native_rosters_cover_every_character -- --ignored)
  (cd app && cargo test --locked rio_checks_the_painted_rosters -- --ignored)
  (cd app && cargo test --locked painted_native_matchup_keeps_individual_overrides -- --ignored)
)
```

The first check writes three packages. The second check computes each fingerprint in Clone Maker.
It calls the Rio loader and checks the test report for each group.
The third check builds a full game with two painted copies of Mario.
These commands do not start gameplay.

## Desktop checks

The Mac and Linux desktop test suites each passed 30 tests.
The WebKit window test passed on Plex. The Mac window test timed out with the screen locked.
The Stream Helper Rio suite passed 276 tests.
Use an unlocked Mac to check the application picker and the fingerprint in the title bar.

## Release checks still open

- Draft the teams manually on two computers. Swap two batters and two field positions.
- Use the same Rio revision and package on both computers. Test peer rejection with a different package.
- Play a full NetPlay game. Compare the final events and statistics.
- Review the league artwork in both views. Check the number, seams and placement for each player.
- Record a private OBS rehearsal with the prepared broadcast. Check the last out and final frame.
