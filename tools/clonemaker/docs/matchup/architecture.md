# Custom league architecture

Use [Leagues](seasons.md) to save clubs, trade players, schedule games and record season stats.

Give each league player a permanent identity and an individual uniform.
Keep the same identity when a player changes team, character or field position.
Two players can use the same character in the same game.

Use the [native league design](native-design.md) for the launch contract, memory map and release checks.
Use the [operator guide](native-dk.md) for the features in the current build.

## Responsibilities

| Component | Input | Output |
| --- | --- | --- |
| Clone Maker | Two league sheets and a local clean USA disc | Player file, Broadcast folder, Fast Reset image, starting HUD and optional native models |
| Project Rio | Original disc and verified models for a native draft, or the Fast Reset image and starting HUD | Live events, roster identity and final game reports |
| Stream Helper | The Broadcast folder and Rio's live HUD | Team graphics, a scoreboard and player cards |
| OBS | Stream Helper browser sources and game capture | A recording for visual review |

Keep the [manifest specification](README.md) and [schema](matchup.schema.json) as the interface between the tools.
The league importer runs in the [Stream Helper fork](https://github.com/Cjericho4/ProjectRioStreamHelper/tree/codex/native-dk).
Keep integration changes in the forks during validation.

## Native draft package

Use the [native draft workflow](native-dk.md) with the private Rio fork.
Use the original disc for play. Keep each model inside its assigned game slot.
The core lists automatic jersey patterns in `native_league::SOURCES`.
Use edited Studio artwork for any character. The exporter checks both views before publication.
Use [the validation record](native-validation.md) to check the coverage and the remaining release tests.

| File | Consumer | Check |
| --- | --- | --- |
| `Players.league.json` | Clone Maker on each computer | Require `mssb-native-game-v1`, `broadcastSha256` and `nativeSha256` for a native build. |
| `models/league.json` | Rio and League Manager | Preserve team IDs, player IDs, numbers and `sourceCharId`. Put Home first. |
| `models/*.far` and `models/*.near` | Rio | Validate section offsets and check the slot capacity before each copy. |
| `Broadcast/matchup.mssb.json` and PNG files | Stream Helper | Match all 18 player identities for a native draft. |

Compute `nativeSha256` in the order that Rio reads each file.
Prefix each file with its byte length as a 32-bit little-endian integer.
Hash `league.json` first. Process Home and then Away in draft order.
For each player, process the far view before the near view.
Include each source view once, just before its first fitted view.
Compare the result with the fingerprint in the player file. Reject a mismatch before publication.
The standard `mssb-league-game-v1` file keeps its original format.

## Build the Fast Reset matchup

1. Save each team as a version 2 sheet. Retain its team ID and the player IDs.
2. Set the primary and secondary colors. Store a number as text to keep leading zeros.
3. Select the fitted characters for each team. Apply the team selection to each matching row. Keep separate numbers for players with the same character.
4. Use painted textures for other characters as necessary. Apply shared artwork, side artwork and player overrides in that order. Reject overlapping fitted and painted selections for the same character.
5. Assign 18 distinct game slots. Preserve captain eligibility. Reserve a private body in ARAM for each fitted player. Keep the source body intact.
6. Write the near model, distant model and effective ARAM body. Check the memory budget and read back the finished image. Preserve the runtime addresses that Rio uses for events.
7. Give each player the same portable matchup. Build locally from the same clean disc and Clone Maker version. Compare the full image, starting HUD and manifest hashes before NetPlay.
8. Give the broadcaster only the contents of Broadcast. Keep the original game, starting HUD and profiles private.

## Follow a live game

For a native draft, match both clubs by team ID. Match each pick by player ID.
Check the name, number, abbreviation and source character.
Use the current roster order from Rio. A side change can reverse the teams.

For Fast Reset, use the first live event to check all 18 slots against the manifest.
Bind the confirmed roster to one game and scoreboard.
Look up a player by team and roster index. Check the game slot against the manifest.
Use the player ID for league records. Use the source character only to identify the model.
A clone can have a different name in the decoded HUD.

For example, two teammates can both use source 2.
Each has its own player ID, name, number and game slot.
A fielding change moves the player. It does not change the player ID.
Resolve the current roles again after a side change.

Clear custom graphics on a roster mismatch or a new game.
Keep league results separate from retail statistics.
A rematch can reuse a manifest. Use a new game instance for its results.
A jersey icon in Broadcast cannot verify a jersey in the game.

## Acceptance plan

- Test [independent DK clones and mixed lineups](showcase/README.md). Check the numbers on both models. Check that the game can load each batter after a change.
- Review each fitted character at bat and on the field. Inspect small models, mirrored seams, hair, tails and equipment. Record any hidden or distorted digit. Repeat for each new character before adding it to the supported list.
- Confirm club artwork, colors and numbers with the league. Keep trial artwork separate from approved kits.
- Test the same build on two computers in NetPlay. Compare the live batter, pitcher, count and fielding changes across a side change. Resolve differences in fielding events before reporting full agreement.
- Import the matching Broadcast folder in the fork. Check both player cards, the scoreboard and recovery after a mismatch or rematch. Record a complete game with the live overlays in OBS.
- Review the recording and test results before proposing upstream changes.

Use the game recording for appearance checks. Use the finished image for byte checks.
Record the build hashes with the evidence. A passing check in one build does not verify another build.
