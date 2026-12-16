# Matchup manifest v1

This document proposes a file format for Clone Maker and Project Rio Stream Helper.
The current applications do not exchange this file.

## Purpose

Give the broadcaster one file for the two lineups. Keep the game slot and the
league player separate. For example, two players can use DK (source 2).
One can occupy slot 2 and the other slot 30. Each has a separate name,
number, portrait and statistics record.

## Produce the package

1. Import two complete team sheets. Select the uniforms before the build.
2. Resolve each team and player to a saved lowercase UUIDv4. Store the UUIDs in the team
   library or a future version of the team sheet. Keep v1 team files unchanged.
   The current reader rejects unknown fields. For legacy sheets, ask the
   organizer to link existing players or create records once. Save the links
   before export. Never infer a link from a label, character or batting order.
3. Build both teams into one ISO. Apply the team uniform for each character
   first. A player's override replaces the specified texture. Use the same
   resolved images for both peers. The broadcaster does not need game textures.
4. Verify the finished image. Use its final slot assignments and the exact
   starting `hud.json` bytes. Compute both SHA-256 values before Rio starts.
   Keep the portable HUD outside Rio's writable directory.
5. Write `matchup.mssb.json` and optional artwork into the staged output.
   Publish the directory only after validation. Share only the manifest and
   supplied broadcast artwork with a broadcaster. Exclude game data and local paths.

Use UTF-8 JSON. Reject duplicate keys. Validate against
[the schema](matchup.schema.json). Reject unknown formats. Use a new format
identifier for incompatible changes. See [the example](example.json).
Its hashes and player data are synthetic.

## Identity and integrity

| Field | Rule |
| --- | --- |
| `isoSha256` | Hash the complete finished ISO. Compare the full value on both peers. |
| `hudSha256` | Hash the saved starting HUD including its final newline. Use the first 16 hex digits for the existing Game Plan display ID only. |
| `teamId`, `playerId` | Use persistent UUIDs. Retain a player ID after a transfer, rename, character change or lineup edit. |
| `displayName`, `number` | Use plain text. Keep leading zeros. Permit duplicate display names. |
| `uniformId` | Identify the selected uniform within the team. Use the ISO hash to check the actual build. |
| `players[i]` | Use zero-based Rio roster order for each side. Index 0 is the first starting batter. |
| `charId` | Use the final numeric Rio CharID. Keep it distinct from the fielding position. |
| `sourceCharId` | Use the original body ID. Permit duplicates on both sides. |
| `portraitSha256`, `logoSha256` | Resolve each digest to `assets/<digest>.png` inside the package. |

Require two distinct team IDs and 18 distinct player IDs. Require 18 distinct
game slots across the matchup. Require fielding positions 0 through 8 once
per side. Require one captain per side. Compare every player's slot, starting
position, captain flag, star flag and hands to the corresponding starting HUD
row. Compare the HUD's `Clone Maker SHA256` to `isoSha256`. Reject a mismatch.
Re-export after an edit. A change to broadcast art alone can leave the HUD
and ISO hashes unchanged. Compare the SHA-256 of the manifest bytes separately
when distributing a new presentation. These hashes do not authenticate a sender.

Read only regular files inside the package. Reject links and remote URLs.
Check the digest before decoding each PNG. Limit each image to 2 MiB and
1024 by 1024 pixels. If optional art is absent or invalid, use a generic
portrait or logo and show a warning. Render names as text.

## Resolve live events

1. Select the manifest for one scoreboard and one game. If the ISO and
   starting HUD are unavailable, show the match as unverified. Require the
   operator to confirm it. Two games can have identical lineups.
2. Match all 18 live roster entries to the selected sides and indices.
   Compare numeric CharIDs. For decoded data, use Rio's character table to
   check each expected slot against its decoded name. Reject ambiguous
   mappings. If using two HUD files, require the same game and event.
3. Resolve the batter by batting side and batter roster location. Use
   the other side and pitcher roster location for the pitcher. Use the
   runner's own roster location for a runner. Resolve the captain before
   moving a portrait to the front of a display.
4. Keep the same identity after a position change. Read current positions
   from the live game. Never reassign a player by position, display name,
   source character or controller port.
5. On a missing or mismatched roster, clear custom graphics and suspend
   custom statistics. Use the standard overlay until a complete matching
   snapshot arrives. Clear the binding on a new game or scoreboard change.
   Do not overwrite Rio's HUD or modify the parser's original statistics.
6. Store custom results separately by game instance and player UUID.
   A rematch can reuse the same manifest. Never use a build digest as a
   unique game ID. Disable retail character history for custom players.

## Acceptance checks

Run `uv run --with jsonschema python check_example.py` in this directory.
This checks the example, invalid variants and numeric HUD fixtures.
The checks cover schema and lineup rules. They do not read image files
or validate decoded character names. Test the following cases
with a Rio recording before enabling live imports.

- Put DK in home rows 0 and 1 at slots 2 and 30. Confirm different cards
  for the two batters. Put a third DK on the away team.
- Move a player to pitcher. Keep the player's portrait and statistics.
- Reverse the teams for the next game. Retain the player IDs.
- Replace the HUD with a different lineup. Clear every custom card.
- Replay the same matchup. Start new game totals.
