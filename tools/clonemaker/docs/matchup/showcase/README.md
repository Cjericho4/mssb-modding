# Verify numbered jerseys

Use [the mixed player file](mixed/Players.league.json) for the native Rio draft.
Follow the [native guide](../native-dk.md) to verify the package on each computer.
Check the [validation record](../native-validation.md) for the expected results.


## Show two teams of nine DKs

Use [the numbered matchup](DK-jerseys.matchup.json) in Game Plan.
Summit bats first. Harbor fields first. Ash wears 27. Kai wears 34.
Each player has a separate ID. All 18 players use source character 2.

## Build the game

1. Open **Game Plan → Matchup files → Import matchup…**. Select `DK-jerseys.matchup.json`.
2. Check the batting order. Start with Ash, Vale and Beck. Check that Kai pitches for Harbor.
3. Keep the sample names Away and Home for the local test. For a private match, enter both lobby names. Save one copy for both players. Keep all player IDs.
4. Select **Build tournament matchup…**. Use your clean USA disc image. Save the output in a new folder.
5. Keep `matchup.iso`, `hud.json` and `matchup.mssb.json` together. Keep the starting HUD outside Rio.
6. Compare all three SHA-256 values on both computers. Repeat the build after each lineup or texture change.

Run this command in each output folder on macOS. On Linux, use `sha256sum`.

```sh
shasum -a 256 matchup.iso hud.json matchup.mssb.json
```

## Verify the fitted models

The team sheet stores the optional Boolean `dkJerseys`. The default is false.
The build uses the number on each player and the colors on the league team.
The manifest identifies the uniform as `dk-home` or `dk-away`.
Use the clean USA revision 0 image. Clone Maker checks both DK model layouts.
It maps the two sides of the back separately so the digits read left to right.
It writes the near model, the distant model and a private body in ARAM.
A texture overlay alone cannot change the coordinates on the shared body.
The build reads the three copies from the finished image and checks their bytes.

Check the gray shirt and navy cuffs on the first batter. Check the white shirt and teal cuffs on the pitcher.
Hit the ball into left center field. Check for 04 and 05 on the fielders.
Check the face, hands and red tie. Compare the numbers with the manifest.

To repeat the disc test, start in `tools/clonemaker`. Set `MSSB_TOURNAMENT_BASE` to your clean ISO.
Use a new output directory.

```sh
work=$(mktemp -d)
export MSSB_TOURNAMENT_AWAY="$work/away.json"
export MSSB_TOURNAMENT_HOME="$work/home.json"
export MSSB_TOURNAMENT_OUTPUT="$work/game"
jq .away docs/matchup/showcase/DK-jerseys.matchup.json > "$MSSB_TOURNAMENT_AWAY"
jq .home docs/matchup/showcase/DK-jerseys.matchup.json > "$MSSB_TOURNAMENT_HOME"
cargo test --manifest-path app/Cargo.toml --release --locked build_local_fixture -- --ignored --nocapture
```

## Test a mixed lineup

Select each character once per team. The optional `fittedJerseys` array stores source IDs.
Use 1 for Luigi, 2 for DK, 5 for Daisy, 15 for Toadette, 29 for Blue Toad,
37 for King Boo, 38 for Petey Piranha and 39 for Dixie Kong.
Existing sheets can use `dkJerseys` for DK. Do not select DK twice.
A mixed team uses `fitted-home` or `fitted-away` in the manifest.

Set `MSSB_TOURNAMENT_BASE` to the clean USA image. Run this test from `tools/clonemaker`.

```sh
cargo test --manifest-path app/Cargo.toml --release --locked mixed_jerseys_survive_both_sides -- --ignored --nocapture
```

The test uses two DKs and seven other characters on each team.
It reads the digits from each finished model. It compares the near model to the private ARAM body.
The game relocates up to five model sections. An extended texture or coordinate table can move the skin and optional actor effects.
The test compares the effects offset relative to the skin and all bytes from the skin to the end of the original model.

In Rio, check both DK numbers during the swing. Watch the transition from Luigi to Daisy.
Continue to the ninth batter. Check the live roster after the side changes.
Record which numbers you can read at normal camera distance.

## Test the painted texture layers

Use [the solid-color fixture](18-DK.matchup.json) for this separate test.

Use the first batter on each team to check the side kit.
Use the other eight players to check individual textures.
Each player has a different body color. The field test uses solid colors.
The broadcast uses numbered jersey icons. These icons do not change the game.

To use club artwork, import a matching Studio PNG for each source and kit in **Team uniforms**.
Apply the shared kit first. A home or away texture replaces the shared texture with the same filename.
A player texture replaces both. Remove a test color from the player before you check a team texture.
Keep the original player ID when you change a number or texture.

## Prepare the broadcast

Use the local Stream Helper test build for this section.
Clone Maker creates `Broadcast` when you build a matchup with two league sheets.
Use its manifest for artwork. Use the top-level manifest for text only.
Check that the sample has 18 numbered jersey icons and two team badges.
A blank number omits the icon. Identical icons use one file.
Check public names. Send only the files in `Broadcast` to the operator.
Keep the image, starting HUD and account data private.

## Run an offline check

1. Close Rio. In Game Plan, select **Open finished-game roster…**. Open the finished ISO.
2. Select **Load matchup…**. Open the starting HUD. Select **Use in Rio…**. Choose the test profile's `HudFiles` folder.
3. Start Project Rio 2.2.0. Set ports 1 and 2 to **Standard Controller**. Select the two local players in **Rio Config**.
4. Use **No Game Mode Selected**. Select **Enable Fast Reset from HUD**. Verify that Rio loaded the game state. Repeat this step after a port change.
5. Start the finished image. Press Start to skip the opening movie. Press the mapped A button on both controllers through setup. The draft can show other characters.
6. Pitch once. Check that Rio updates `hud.json` and `decoded.hud.json`. Keep the saved starting copy intact.
7. In Stream Helper, enable **Follow local HUD** on **Connections**. Select the live decoded file. Select **Scoreboard 1 → Import league**. Select all 21 files in `Broadcast`.
8. Check both club names and the game ID. Confirm the selection. Compare the scoreboard and both stat cards.
9. Select **Clear league**. Check that the open roster loses its number labels. Import again for each new game.

## Check the recording

| Event | Summit batter | Harbor pitcher | Pitches | Strikeouts |
| --- | --- | --- | ---: | ---: |
| 1a | Ash #00 | Kai #07 | 1 | 0 |
| 3a | Vale #01 | Kai #07 | 3 | 1 |
| 6a | Beck #02 | Kai #07 | 6 | 2 |

These counts apply to the supplied replay. A new game can have different counts.
Use the live roster index for identity. The decoded character name can describe the game slot.

## Run local tests

Run these commands from this directory. The tests need no game files.

```sh
uv run --python 3.12 --with jsonschema python ../check_example.py
uv run --python 3.12 --with 'Pillow==10.4.0' --with jsonschema python test_broadcast.py
node --test ../../../app/selftest/*.test.mjs
cd ../../../app
cargo test --locked league_export
```

For the browser check, use the local demonstration folder and the Stream Helper guide in `docs/clone-maker.md`.
For a private two-computer game, follow [the private lobby steps](../../../README.md#play-the-matchup-in-project-rio).
Check both displays after a pitch. Compare game IDs and player identities. Repeat after a rematch.
