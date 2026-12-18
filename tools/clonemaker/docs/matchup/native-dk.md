# Run a native league draft

Use the private league forks of Rio and Stream Helper.
Use a local USA retail disc. Do not distribute the disc or model files.

## Build the game in Clone Maker

Select **Include native draft package** to add numbered jerseys for the Rio duplicate draft.
Use the same Clone Maker build on all computers. Use the same Rio league fork on both players' computers.

| Before you build | Check |
| --- | --- |
| Both clubs | Use nine players per club. Give each player a permanent ID and a number. Keep leading zeros. |
| Characters | Mix Luigi, Donkey Kong, Daisy, Toadette, Blue Toad, King Boo, Petey Piranha and Dixie Kong. Each needs a fitted pattern for both views. |
| Repeated picks | Put each character's players in draft order. The first DK pick gets the first DK in that club's list. |
| Appearance | Set each club's two colors. Clone Maker fits both model sizes. It uses white shirts at home and gray shirts away. |
| Player edits | Native play keeps the retail stats. Only the Fast Reset build uses stat edits and painted textures. |

### Organizer

1. Open **Leagues → Schedule → Open matchup**. Or import two saved league teams.
2. Switch to **Tournament mode**. Set each Rio lobby name. Choose one captain per club.
3. Select **Build tournament matchup**. Review the order and numbers on both teams.
4. Check **Include native draft package**. Select **Build with native package**.
5. Select the original USA revision 0 ISO. Choose a parent folder. Wait for **Native draft ready**.
6. Give each player the same `Players.league.json`. Send the contents of `Broadcast` to the broadcaster.
7. Keep `models`, `matchup.iso` and the original disc private. Open **Package files and fingerprint**. Send the fingerprint to both players.

If the option is unavailable, read the message above the lineups.
Return to the editor. Correct the listed player. Save the number in **League setup**.
The native option does not require the fitted jersey switch for the Fast Reset build.

### Both players

1. Open **Tournament mode → Matchup files → Play league game**.
2. Select `Players.league.json`. Check for **Native draft included**.
3. Select **Build and verify**. Choose your own original USA ISO and a parent folder.
4. Wait for **Native draft verified**. Open **Package files and fingerprint**.
5. Compare the displayed fingerprint with the organizer's value.

Clone Maker builds both the standard game and the native package in one new folder.
The player file selects the build mode. Each computer generates its models locally.
Clone Maker checks the broadcast manifest and the native fingerprint before it publishes the folder.
If verification fails, check the app version and the original player file. Rebuild after any lineup change.

## Play

1. Close any previous Rio session. Select **Launch in Rio** in the verified result.
2. On the first launch, select the Project Rio league fork. On Mac, select `ProjectRio.app`.
3. Check **Native draft** in the Rio title bar. Compare the fingerprint with Clone Maker on both computers.
4. Stop if a value is missing or different. Use **Choose another Rio…** to correct the application.
5. Open NetPlay. Select the original USA disc. Leave Fast Reset off. Enable **All Duplicate Characters** on both computers.

Use the same Rio build on both computers. The league fork requires protocol `native-league-2`.
Clone Maker remembers the application until you quit. Close Rio before you change the matchup.
If the package fails verification, rebuild it from the same player file.

### Draft the clubs

Use the home club on controller one. Use the away club on controller two.
Select the captain first. If the captain screen blocks a duplicate, pick a temporary captain.
Draft the player. Select the field slot. Press Start. Replace the temporary captain.
Complete both rosters. Change the batting order or defensive positions as needed.
The player IDs stay with the club when the game switches batting sides.

## Broadcast

Point Stream Helper at the recording computer's broadcast.hud.json.
Use Prepare league on scoreboard 1. Select the Broadcast manifest and all PNG files.
Check both clubs, both current player cards and the runner icons.
The native draft uses all 18 identities to match the artwork.
The Fast Reset path uses the starting HUD digest.

## Record the result

Use the [rehearsal observer](rehearsal/README.md) to save final.rio.json.
Select Import result in League Manager.
Choose models/league.json, final.rio.json and the decoded Rio game report.
Check the score and round. Save the result before you change either roster.

The importer checks the game ID, end event, scores and both sets of player identities.
It checks the source character and jersey number for each roster entry.
It maps the scores to the scheduled clubs when the game reverses the sides.
It does not claim a patched ISO or a Fast Reset digest for a native game.


## Command line for an existing matchup

Use this option only if you already have a matching Broadcast manifest.
Run the command from `tools/clonemaker/core`. Choose a new output directory.

```sh
cargo run --locked --bin mssb-clone -- native-league retail.iso Broadcast/matchup.mssb.json models
```

This command creates only the models directory. Use the window to generate a player file and verify a rebuild.

## Verify a build

Use these checks from `tools/clonemaker`. Use disposable folders for tests with a local disc.
Do not add retail files or generated models to the repository.

```sh
node --test app/selftest/*.test.mjs
(cd core && cargo test --locked)
(cd app && cargo test --locked)
(cd app && cargo run --locked -- --selftest)
```

Set `MSSB_TOURNAMENT_BASE` to the absolute path of your clean USA ISO.
Run the following checks to test the near and far layouts and a mixed draft with all eight patterns and two DKs per club.

```sh
(cd core && cargo test --locked native_patterns_fit_pool_budget -- --ignored)
(cd app && cargo test --locked native_draft_with_multiple_sources -- --ignored)
```

Build a matchup in the window. Set `MSSB_PLAYER_PACKAGE` to the full path of the new player file.
Set `MSSB_PLAYER_OUTPUT` to a new directory in an empty scratch folder.
Run the rebuild test. It also checks that a different fingerprint prevents publication.

```sh
(cd app && cargo test --locked rebuild_player_package -- --ignored)
```

Compare the generated models on both computers. Check one fingerprint in Clone Maker and both Rio logs.
Check the visible jerseys and the Stream Helper cards after a lineup change.
Test a full game before you approve a new pattern for league play.
