# Run a private league series

Use [Leagues](seasons.md) to save clubs, trade players, schedule games and record season stats.

Use the same Clone Maker build on both computers. Use the same Project Rio fork revision on both computers.
Use a clean USA revision 0 disc image on each computer. Keep the original image and the Rio profiles private.
Give the broadcaster access to the live HUD on one computer.

For the duplicate draft, follow the [native package instructions](native-dk.md).
Select **Include native draft package** during the matchup review.
Use the original disc for native play. Follow the steps below for Fast Reset.

## Organizer

1. Open **Tournament Mode**. Import the Away team. Import the Home team.
2. Check the Rio lobby names and the captain on each side.
3. Use **League setup** for both clubs. Keep existing team and player IDs.
4. Enter numbers as text. Keep the leading zero in a number such as 07.
5. Review the uniforms and player artwork. Check both copies of each repeated character.
6. Select **Matchup files → Save matchup** to keep an editable copy.
7. Select **Build tournament matchup**. Review all 18 players. Check the custom stats notice.
8. Select **Build and export**. Select your original disc image. Select an output folder.
9. Send the same `Players.league.json` to both players. It contains both lineups, lobby names, custom stats and supplied artwork.
10. Give only the contents of `Broadcast` to the broadcaster. Keep the rest of the build folder private.

A change to either team requires a new build. Replace both player files and the broadcast package together.

## Players

1. Get the player file from the organizer. Open **Tournament Mode → Matchup files → Play league game**.
2. Select `Players.league.json`. Check each club, lobby name and jersey number. Check for custom stats.
3. Select **Build and verify**. Choose your clean disc image. Select an output folder.
4. Wait for **Verified against the organizer’s game** on both computers. Stop if either build fails.
5. Select **Use in Rio**. Select the **HudFiles** folder for your Rio profile. Keep the build result open.
6. Add the new folder with `matchup.iso` to Rio. Select this image for NetPlay. Avoid duplicate game entries.
7. Use a direct connection. Check that **Public Match** is off each time you host. Choose **No Game Mode**.
8. Assign both controllers. Select **Fast Reset** after both players join. Check that it stays selected.
9. Start the game. Press the mapped GameCube A button through setup. Check the first batter and pitcher.
10. For a rematch, stop emulation. Select **Use in Rio** again on both computers. Recheck the ports and Fast Reset.

Rio overwrites its working HUD. Always restore the starting HUD before a rematch.
If you closed the result, open **Game Plan → Open finished-game roster**.
Select the verified ISO and load the original `hud.json` from the same build. Select **Use in Rio**.

## Broadcaster

1. Start the [Stream Helper fork](https://github.com/Cjericho4/ProjectRioStreamHelper/tree/codex/league-import).
2. Select the [Rio fork](https://github.com/Cjericho4/ProjectRio/tree/codex/netplay-hud-fielding) file `HudFiles/broadcast.hud.json` in **Connections**.
3. Enable **Follow on Scoreboard 1**. In **Scoreboard 1**, select **Prepare league**.
4. Select the manifest and all PNG files in the Broadcast folder together. Check both club names.
5. Follow the [browser source guide](https://github.com/Cjericho4/ProjectRioStreamHelper/blob/codex/league-import/docs/clone-maker.md). Capture the game and its audio in OBS.
6. Start a local recording. At the first pitch, check both player cards and the score. At **Final**, check the score. Both cards must disappear.
7. Keep the same package selected for the rematch. Check that the game ID changes and the player totals restart.
8. Stop the recording after the last score. Select **Clear league**. Play the recording to check the picture and audio.

If Rio crashes, clear the league before you restart. A crash can leave a stale file.
A missing or invalid feed hides the graphics. Check the profile and file name.
For a mismatch, check the build with the organizer. Start a new game after you correct the mismatch.

## Player file contract

`mssb-league-game-v1` contains two complete version 2 teams in `away` and `home`.
It contains the lowercase SHA-256 of the exact bytes of `Broadcast/matchup.mssb.json` in `broadcastSha256`.
The [manifest](README.md) includes the ISO and starting HUD digests, each player ID, each slot and the artwork digests.
The player build regenerates the manifest locally. It compares the digest before publishing the build folder.
A mismatch discards the staged output. An earlier successful build stays available.

The digest checks reproducibility. It does not authenticate the sender.
Use the original player file from a trusted organizer. Use the editable matchup format for team changes.
The preview shows lineups and numbers. Use gameplay to check how the uniforms fit.

## Test a rehearsal

Use the [rehearsal runner](rehearsal/README.md) to check live event coverage.
Use the OBS option for a dedicated Linux recording session.
