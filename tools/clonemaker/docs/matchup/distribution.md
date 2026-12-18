# Distribute the league tools

## Native draft

Use the [native guide](native-dk.md) to launch a verified matchup in the Rio fork.
Send the same player file to both participants. Keep each local models folder private.
Send the Broadcast folder to the broadcaster. Use the Stream Helper league fork.
Use the original USA disc. Leave Fast Reset off for a native draft.
Check the [validation record](native-validation.md) before a release.

## Available workflow

Keep the organizer's season backup private. Distribute the same tested Clone Maker version to both players.
Use matching builds of the Rio fork. Use the matching helper fork on the broadcast computer.
Use one build on both platforms for each release test. Keep the organizer's game image private.

| Recipient | Send | Local requirement |
| --- | --- | --- |
| Organizer | Clone Maker and season guide | Original disc, club submissions and private backup folder |
| Each player | Clone Maker, Rio and Players.league.json | Original USA revision 0 disc, Rio profile and controller |
| Broadcaster | Stream Helper, Broadcast folder and OBS scene | OBS, game video, game audio and the live feed from one player |
| Scorekeeper | Manifest, final snapshot and decoded report | The organizer's active season in Clone Maker |

Keep the player file private to the participants. It can contain lobby names, club artwork and custom stats.
Never distribute a disc image, profile, credentials or OBS stream key.
Use the default Stream Helper port 5260 unless you change all browser sources.
On a single broadcast computer, use the local Rio feed. A separate broadcast computer needs a tested transport for both the feed and the game capture.

## Proposed release

1. Build one signed package for each supported operating system.
   Include a component manifest with version, commit, platform, file size and SHA-256 for each artifact.
   Verify redistribution rights and include license notices before publishing a bundle.
2. Offer organizer, player and broadcast setup. Install only the components selected for that role.
   Keep profiles and season data outside the application directory.
3. Register the player file with Clone Maker. Open it in the existing review screen.
   Check the local disc revision, free space and the verified build digest before installing the HUD.
4. Let the broadcaster select a single archive. Verify the manifest and artwork before replacing a prepared session.
   Let the user choose game capture and audio. Keep existing OBS profiles unchanged.
5. Run a preflight check for a private lobby, both controllers, matching starting HUDs, the verified overlay and available disk space.
   Stop on a mismatch. Preserve the previous installation and previous build.
6. Offer a result import from a folder after Final. Show the game ID and score for confirmation.
   Keep the current three-file import available for review.

## Release evidence still required

- Install on a clean machine. Test upgrade and rollback with an existing season.
- Have two players and a broadcaster finish a game and a rematch from the guide without developer help.
- Check all 18 identities and scores. Require complete observer logs and matching peer checksums.
- Verify both OBS files and clean exit. Test a wrong package and an interrupted game.
- Review the footage and approved uniforms with the league before an upstream proposal.

The signed installer, automatic updates and single-archive setup are proposals.
