# Run a native league draft

Use the private league forks of Rio and Stream Helper.
Use a local USA retail disc. Do not distribute the disc or model files.

## Export

1. In League Manager, assign nine players to each club.
2. Set a permanent player ID and a number for each player.
3. Put repeat picks in the order you want to draft them.
4. Export the matchup and the Broadcast folder.
5. Run the command below from tools/clonemaker/core.

```sh
cargo run --locked --bin mssb-clone -- native-league retail.iso Broadcast/matchup.mssb.json models
```

Choose a new output directory. The command reads the original character from sourceCharId.
It uses the fitted patterns in jersey::SOURCES. It rejects a missing pattern.
It applies the club colors and the jersey number to both model sizes.
It does not import hand-painted textures.
The output contains league.json and local models. Keep the Broadcast folder for OBS.

## Play

Build the same package on both computers.
Set RIO_NATIVE_LEAGUE to the absolute models directory. Start Rio.
Compare the NativeLeague ready digests. Enable All Duplicate Characters.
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
