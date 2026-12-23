# Manage a league season

Use **Leagues (preview)** in Game Plan or Tournament Mode. Keep one organizer copy of the season.
Use the same device for edits unless you move a backup. Clone Maker stores each season locally.
The app does not sync devices or publish results.

![The organizer sends separate player and broadcast files. Rio supplies live data and video. Clone Maker imports results.](league-flow.svg)

## Start a season

1. Select **Leagues (preview) → New season**. Enter a name. Select **Create season**.
2. Select **Import club** for a team file. To use a working draft, select **Save Away draft** or **Save Home draft**.
3. For a version 1 sheet, enter the club name, abbreviation and colors. Select **Register club** once.
4. For a version 2 sheet, check the existing identity. Use **Update club** to replace that club's roster and uniforms.
5. Select **Edit** for each player. Set the display name and jersey number. Keep leading zeros.
6. Select **Back up season**. Store the JSON file in a private folder.

Use a different abbreviation for each club. Give each player one permanent ID.
Do not register an old sheet again to rename a club. That operation creates new identities.

## Change a lineup or uniform

1. Select the club. Select **Edit lineup & uniforms**.
2. Choose the working draft to replace. Save any current work first.
3. Set the batting order, field positions and captain. Set the Rio lobby name.
4. Use the [uniform controls](../../README.md) to select fitted jerseys or import artwork.
   Use a different number for each copy of the same character.
5. Return to **Leagues**. Save the edited draft. Confirm **Update club**.
6. Make a new backup.

The working draft and saved club are separate. A draft edit does not update the season automatically.
Keep custom textures with the correct character. A fitted jersey excludes painted textures for that model.

## Transfer a player

Import all completed games first. Select **Trade** on the player's row.
Choose a destination club and a player to exchange. Choose an open spot for a one-way transfer.
Check the names and numbers before you confirm. Both club changes save together.
Player IDs, numbers, player textures and stat overrides move with each player.
The destination spot sets the field position. Club uniforms stay with the club.
Resolve captain conflicts or overlapping textures in the editor first.
After the move, check both lineups and fill open spots before the next build.

## Schedule and distribute a game

1. Select **Schedule**. Enter the round. Choose Away and Home. Select **Schedule game**.
2. Select **Open matchup**. Check both drafts before you replace them.
   The schedule uses the latest saved rosters. The two working drafts are copies.
3. Use **Tournament mode → Build tournament matchup**. Review all 18 players and any stat overrides.
4. Choose the [native draft](native-dk.md) or [Fast Reset](league-weekend.md). Keep the build folder for the result.
5. Give each player the same player file. Give the broadcaster the contents of Broadcast.
6. Run the [observer](rehearsal/README.md) with `--hud` on at least one player computer.
   Use a new folder for each game. Wait for READY before play. Wait for FINAL before stopping.
7. For a rematch, schedule another game. For Fast Reset, restore the original HUD on each computer.

The organizer can cancel an unplayed game. Back up the season before importing results.
Restore a backup as a new copy if you need to correct a confirmed result.

## Import a result

Collect three JSON files in one folder. Keep the files private.
For a native draft, use `models/league.json` in place of `matchup.mssb.json`.
The importer matches native players by team ID and player ID. It skips the starting HUD check for native play.

| File | Source | Purpose |
| --- | --- | --- |
| `matchup.mssb.json` | The Broadcast folder for that build | Connect assigned slots to permanent player IDs. |
| `final.rio.json` | The observer folder | Check the completed game, starting HUD digest, last event and final score. |
| `decoded.*.json` | The Rio profile under `StatFiles/MarioSuperstarBaseball` | Read the 18 individual stat lines. Choose the report for the same game ID. |

1. Select **Schedule → Import result** on the correct round. Select all three files together.
2. Check the clubs, score and game ID. Select **Record result** once.
3. Open **Standings** for wins, losses, ties and run differential.
4. Open **Season stats**. Select a name to check the original number and name in each round.
5. Make a new backup. Import the game before you change the players, characters or numbers.

The app accepts the confirmed final snapshot from the observer or the original final Rio frame.
A disconnected frame cannot replace the last play. A duplicate game ID cannot score twice in one season.
Use the trusted organizer's manifest. The checks can detect inconsistent inputs.
They cannot authenticate the organizer or prove which disc a player actually ran.

## Read the stat lines

In the exhibition, two players used the same DK source. The decoded Rio report showed Toad(Y) and Toad(G).
Rio stored two independent stat lines. Its labels described the assigned slots.
Clone Maker matches side, roster index and assigned character against the final HUD and report.
It joins each line to the player ID in the manifest. It never groups players by model or label.
The first Away batter has roster index 0. Moving to another field position does not change this index during play.

| Column | Meaning |
| --- | --- |
| G | Recorded games on the roster |
| AB, H, HR, RBI | At-bats, hits, home runs and runs batted in |
| BB | Four-ball walks. This count excludes hit batters. |
| Outs pitched, K pitched | Outs recorded as pitcher and pitching strikeouts |

Season totals follow a player across trades. Each completed game keeps its original player labels and numbers.
These records stay local. Public Rio leaderboards do not receive league IDs from this feature.

## Back up, restore and roll over

- Use **Back up season** for a complete private copy. Include club artwork in your storage estimate.
  The maximum backup size is 128 MiB. The browser storage quota can be smaller.
- Use **Restore backup** to create a separate copy. Give it a distinct name.
  Use the active season selector to return to the original.
- Use **New season** and select the carry-over option to keep the current clubs, kits and player IDs.
  The new season starts without games or results.
- If a different window saved the season, reopen **Leagues** before making another change.
  Keep one organizer in charge of the active copy.

See the [distribution plan](distribution.md) for release boundaries and the next acceptance tests.
