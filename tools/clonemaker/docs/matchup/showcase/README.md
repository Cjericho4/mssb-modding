# Show two teams of nine DKs

Use [the portable matchup](18-DK.matchup.json) in Game Plan.
Summit bats first. Harbor fields first. Each club uses the numbers 00 through 08.
Each player has a separate ID. All 18 players use source character 2.

## Build the game

1. Open **Game Plan → Matchup files → Import matchup…**. Select `18-DK.matchup.json`.
2. Check the batting order. Start with Ash, Vale and Beck. Check that Kai pitches for Harbor.
3. Keep the sample names Away and Home for the local test. For a private match, enter both lobby names. Save one copy for both players. Keep all player IDs.
4. Select **Build tournament matchup…**. Use your clean USA disc image. Save the output in a new folder.
5. Keep `matchup.iso`, `hud.json` and `matchup.mssb.json` together. Keep the starting HUD outside Rio.
6. Compare all three SHA-256 values on both computers. Repeat the build after each lineup or texture change.

Run this command in each output folder on macOS. On Linux, use `sha256sum`.

```sh
shasum -a 256 matchup.iso hud.json matchup.mssb.json
```

## Test the uniforms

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
The regular game build exports a manifest without optional artwork.
Use the following command from this directory to add the sample graphics.
Set `GAME` to the finished game folder. Choose a new output folder.

```sh
GAME="/path/to/Tournament matchup"
uv run --python 3.12 --with 'Pillow==10.4.0' --with jsonschema python prepare.py "$GAME" "$GAME/Broadcast"
```

The tool checks the starting HUD and reads the complete image to verify its hash.
It writes a separate copy of the manifest and the PNG files. The original files stay intact.
The sample contains 18 numbered jerseys and two team logos. A player without a number gets no generated jersey.
Send only the files in `Broadcast` to the operator. Check public names first.
Keep the image, starting HUD and account data private.

## Run an offline check

1. Close Rio. In Game Plan, select **Open finished-game roster…**. Open the finished ISO.
2. Select **Load matchup…**. Open the starting HUD. Select **Use in Rio…**. Choose the test profile's `HudFiles` folder.
3. Start Project Rio 2.2.0. Set ports 1 and 2 to **Standard Controller**. Select the two local players in **Rio Config**.
4. Use **No Game Mode Selected**. Select **Enable Fast Reset from HUD**. Verify that Rio loaded the game state. Repeat this step after a port change.
5. Start the finished image. Press the mapped A button on both controllers through setup. The draft can show other characters.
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
uv run --python 3.12 --with 'Pillow==10.4.0' --with jsonschema python test_prepare.py
node --test ../../../app/selftest/*.test.mjs
```

For the browser check, use the local demonstration folder and the Stream Helper guide in `docs/clone-maker.md`.
For a private two-computer game, follow [the private lobby steps](../../../README.md#play-the-matchup-in-project-rio).
Check both displays after a pitch. Compare game IDs and player identities. Repeat after a rematch.
