# League parks

**This guide needs Front Office, which is not in this branch yet.** The editor and its file checks work without it.

## Decision

Use Park Editor for design and local file checks. Use Front Office for club ownership and game approval. Keep the stock Project Rio stadium ID. Leave the Rio and Stream Helper installations unchanged.

Give both streamers one private game file. Build the texture pack on each computer. Read the pack back before the players compare checks. The league can change artwork without changing its season book or its player IDs.

Treat a different fence, collision boundary or hazard as a gameplay change. Keep these changes in the offline study workflow. A texture can change the picture of a fence. It cannot change the result of a hit.

## People and files

```mermaid
flowchart TD
  D[Creator in Park Editor] --> R[Park release with club ID and original PNGs]
  R --> C{Front Office approval}
  S[Confirmed schedule and lineup] --> C
  M[Built matchup] --> C
  C -->|Stock rules| P[One private park game file]
  C -->|Changed rules| X[Stop league export]
  P --> A[Streamer A]
  P --> B[Streamer B]
  A --> AA[Build with local game and read files back]
  B --> BB[Build with local game and read files back]
  AA --> V{Compare opposite sides}
  BB --> V
  V -->|Mismatch| F[Stop and resolve]
  V -->|Match| I[Check active packs and rehearse in Rio]
  D --> W[Offline wall or hazard study]
  W -->|Mario Stadium wall| H[Rebuild in memory and check collision]
```

### Author

1. Start Park Editor. Select a clean GYQE01 revision 0 disc or extracted game.
2. Choose a park. Import a PNG for each surface that you want to change. Check the other parks or modes that use the same picture.
3. Select **League → Share this park**. Select a confirmed Matchup.json to list both clubs. Choose the stadium owner. You can also enter the club ID directly.
4. Confirm that you can share the images. Save the release. Give the original file to the commissioner. Keep the ISO and the built texture folder private.

**Open design** reads old park designs and new park releases. **Save design** and **Export pack** are for stock gameplay only. Change a wall in [**Walls**](WALLS.md), for private offline games only: league sharing stays closed while a wall is changed. **Hazard study** plans hazards in the parks that have the choice. Save a study to keep those settings. Use a new name for a revision.

### Commissioner

1. Confirm the game in Front Office. Check the park and its owner. A host can bat first. A playoff can have a different host and stadium owner.
2. Build the matchup. Resolve any duplicate player artwork warnings. A game needs a saved pack fingerprint to export one file.
3. Select **Approve park** on the schedule. Open the release. Check the club, park, affected surfaces and release ID. Check the artwork in Park Editor before you approve.
4. Save the approved game and give its `.park-game.json` file directly to both streamers. It contains the roster and Rio display names. Keep it private. A ticket alone requires the two other files.
5. After a trade, stadium switch, new lineup confirmation, rule change or art revision, review the next matchup again. Keep each approved file with the game record. Do not replace old game records.

Use the scheduled `venueTeam` and the confirmed `lineup.stadium`. Resolve the Wild Card, Flex or shared-park choice first. Keep the stock park if the league has no approved design. Never silently substitute another club's art.

### Each streamer

1. Use the same approved file. In Front Office, select **Open matchup**. Check both lineups and the starting method. Use the usual local player artwork. The park file does not distribute the player replacement library.
2. Find the active user folder in Rio. Close Rio before changing packs. For rehearsal, use an empty test folder outside the game.
3. In Park Editor, select **League → Prepare a matchup**. Choose the approved game. Select your club. Choose the parent folder for texture packs. To use the result in Rio, select the correct profile's TexturePacks folder.
4. Select **Build and verify**. The editor creates a new folder or checks the existing folder. It never replaces a different pack. If a different file can replace the same surface, resolve the conflict and try again.
5. Save your check. Exchange checks privately. On each computer, open the other streamer's check. The editor reads your local files again. Stop if the checks differ.
6. Enable the named pack in Rio. Check the manager order, the park, both batting views, lettering at night and both broadcasts. Verify the start method and approved mode separately. Do not use a rehearsal file for a scored game.
7. Disable the park pack to return to stock. Keep old packs outside the active texture folder when they target the same surfaces. No installer changes Rio settings.

## File contract, version 1

| File | Content and check |
| --- | --- |
| `.park.json` | Existing design. Preserve the park slug, picture keys, placement and cleaned artwork. |
| `.park-release.json` | Bind a club ID to one design, GYQE01-r0 and rules. Hash the exact UTF-8 bytes with SHA-256. A whitespace change needs a new ticket. Limit the file to 32 MiB. |
| `.park-ticket.json` | Bind the release digest to the book, scheduled game, starting game ID, venue owner and park. Issue a new ticket after reconfirmation. |
| `.park-game.json` | Include the original release text, ticket and standard stock matchup. The original matchup retains its pack and HUD or menu fingerprints. A pre-build approval gives a separate ticket. The two players then select Matchup.json, ticket and release together in Park Editor. |
| `.park-check.json` | Include one side, book, game, owner, park, release digest, normalized matchup digest and full folder digest. Exclude paths, pictures, player names and credentials. |

The starting ID binds one **confirmation** of a game. It differs from the recorded live Rio game ID. Player identities stay in Front Office. The ticket grants no new privileges and contains no code.

The release reader checks the surface catalog, PNG dimensions, key, placement, repeat, background, ink and foul line setting. Front Office reads the same 106 surfaces as the editor. Toy Field is left out. The list is `mssb-park-surfaces` version 1, and Front Office refuses any other version. The author step re-encodes artwork. The name of the local folder uses the first 16 hexadecimal digits of the release digest. Use the full hashes for comparison. Reject a reused name with different contents.

The local verifier reconstructs the expected output from the disc. Compare every byte of every expected file. Include park-design.json and blanking textures. Refuse links, subfolders, missing files, changed files and extra items. Sort by file name. Hash each name and payload with separate unsigned 64-bit little-endian byte lengths. Both streamers must select opposite sides. A check reflects a moment in time. Repeat it after a change.

### Limits of the check

A hash detects disagreement. It does not prove who sent the file or that another person is running the game. Get approval directly from the commissioner. Neither tool can see which pack Rio has enabled. The folder scan covers the selected tree. It cannot rule out higher priority replacements elsewhere. A matching check is not permission to play an official match.

Stock artwork uses the original park ID and boundaries. PRSH can continue using the stock stadium definition. It does not learn a new stadium name from the packet. No public stat submission, custom park API, server installation or fork is required to exchange the artwork. This workflow does not validate every gameplay setting or replace the existing player pack check.

## Geometry and hazards

Use [Offline Workshop](WORKSHOP.md) for a private disc copy. This separate tool can combine the Chicago
scenery and a Mario Stadium wall. It does not issue tickets. See [the NetPlay proposal](NETPLAY_PARKS.md)
for the remaining checks. Keep stock releases in Front Office.

The Mario Stadium editor uses tenths of one game unit. Keep both heights from 40 through 80. Keep each inward movement from 0 through 40. At the bend on run 5 the center movement still contributes 43.1 percent. Enforce `431 × center + 1000 × bend ≤ 40000`. Preserve both poles. The sketch uses the same key positions as the writer. An edited preset loses its recorded test label.

Run the [wall checker](../geometry/RELEASE.md) on a private copy of the game. Compare both the release and geometry fingerprints. This step checks finished collision and drawing data in memory. It does not install a modified park. The display uses the previous offline experiments for exact presets. The measurements are controlled shots, so they cannot predict home run rates.

Yoshi Park, Bowser Castle, Wario Palace and DK Jungle have hazard study choices. The UI saves the intended rule. It never installs Gecko lines. The extra DK Jungle setting keeps the Klaptrap count unchanged. Peach Garden supports art only. New stadium slots, new meshes, obstacle placement and moving props remain separate work.

## Requirements before competitive geometry

1. Produce a deterministic local build for a specific game revision and approved ruleset. Recheck the packed size, memory limits, draw bounds, all collision boxes and stock fallback. Keep the clean disc intact.
2. Compare the complete materialized game changes, including collision, hazard placements, executable edits and mode code. A matching stock ID, texture name or ordinary lobby check cannot establish that every edited resource agrees.
3. First test the official client in a private, unscored session. Deliberately mismatch one client. Require a stop before gameplay. A manual file comparison cannot enforce that stop inside Rio. If the official client cannot enforce it, propose a lobby comparison for the active gameplay fingerprint. Document that gap before any fork change.
4. Run matching clients on Windows and Linux. Repeat with macOS. Play complete games. Compare the ball path, rebound, home run, wall climb, robbery, adjacent seams, hazards, score, player identities and final reports. Return to stock without restarting. Repeat the menu and HUD start paths where supported.
5. Check both Stream Helper views. For any custom fence, compare each wall-dependent event against the new boundary. If the helper uses a stock boundary, supply a versioned profile with the exact game fingerprint or suppress those derived claims until the helper can interpret it. Keep native IDs stable.
6. Require explicit league approval of the exact ruleset. Keep online geometry disabled until the enforcing client, both streams and rollback pass.

## Source map

| Responsibility | Files |
| --- | --- |
| ID, park and approval | Front Office, not in this branch yet |
| Shared Rust checks | `tools/stadium/src/release.rs`, `preflight.rs`, `export.rs` |
| Local editor | `tools/stadium/src/server.rs`, `ui/app.mjs`, `ui/match.mjs`, `ui/layout.mjs` |
| Geometry | `tools/stadium/geometry/geometry.py`, `release.py`, `test_preview.py` |
| End-to-end checks | `tools/stadium/tests/window.mjs` |

Build from the same repository checkout. Front Office links the park library without the editor server. Keep the stadium folder beside the existing clonemaker folder in CI. Run [the verification steps](PARK_TESTS.md) before packaging.
