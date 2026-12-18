# Native league design

## Goal

Give each league player a permanent identity and a visible club jersey.
Allow both clubs to draft the same character more than once.
Keep the original character ID and abilities. Keep each player's stats separate.
Show the correct player on the broadcast after a substitution in the lineup.
Keep the disc, local models and Rio profile on each computer.

## Game flow

```mermaid
flowchart LR
  S[Season and scheduled clubs] --> C[Clone Maker review]
  C --> P[Players.league.json]
  C --> B[Broadcast manifest and PNG files]
  P --> A[Player A local build]
  P --> D[Player B local build]
  A --> R[Rio fork A]
  D --> T[Rio fork B]
  R <-->|Same protocol and fingerprint| T
  B --> H[Stream Helper fork]
  R -->|Live roster and events| H
  H --> O[OBS]
  R -->|Final snapshot and decoded game| L[League Manager]
  A -->|models/league.json| L
```

1. Open the scheduled teams. Give each occupied position a player ID and number.
2. Use the native build option. Publish the files together after all checks pass.
3. Rebuild on each computer. Verify the broadcast and native digests.
4. Launch the compatible Rio fork from the verified result. Keep NetPlay setup under player control.
5. Assign each repeated pick to the next unused player of that character on that club.
6. Track the assignment through roster sorting and batting order changes.
7. Use team ID and player ID to join the HUD to the artwork and final statistics.
8. Keep the public Rio statistics interface unchanged.

## Launch contract

Keep the verified folder and expected fingerprint in the desktop backend.
Use a file picker for the Rio application. Never read an executable path from a league file.
Pass the models directory and expected fingerprint as separate arguments to a new process.
Reject an incomplete launch request or a mismatched package before the game can start.
Keep the local retail disc for NetPlay. Do not start a second local game.
Show the active league fingerprint in Rio.
Keep manual launches available for test profiles.

## Artwork by player ID

Use the same uniform rules in both builds. Resolve shared files first.
Apply side files next. Apply the individual files last.
Use the permanent player ID to find the local folder during export.
Keep the paths out of the player file. Include only the edited PNG data.
Load the original in-game body with its retail texture overlays.
Map each edited texture to the near and far models with the Studio texture mapper.
Check that both outputs differ from their source. Reject an unchanged view.
Use the fitted pattern when the player has no painted files.
Reject a player without artwork or a supported pattern.

For the standard image, compress the HUD portrait archive after the lineup changes.
If it grows past its original space, move it with the other menu assets.
Update both DOL descriptors and the matching REL entries. Verify the portrait table after the move.

## Model allocation

The original implementation required matching file lengths and identical section offsets.
A fitted pattern can add texture coordinates or a texture panel.
King Boo needs a larger panel. Six of the first eight patterns change the layout.
The actor loader relocates the section offsets after the model reaches memory.

Use the USA revision 0 executable. See the LittleCoaks functions in
`src/Unknown/model.c` and the matching assembly in `build/GYQE01/asm/Unknown/model.s`.

| Point | Responsibility |
| --- | --- |
| `animationInitializationRunnerRelated`, 0x80018714 | Compare the retail maxima with the fitted far and near sizes before alignment. |
| `_OSAllocFromHeap`, call at 0x80018740 | Let the game allocate the pool. Keep the allocation and release in the game. |
| `hugeAnimStruct`, 0x8036E548 | Check the pool base, total size, view strides and exact slot address. |
| `fn_8001758C` | Keep the original ARAM transfer and cache reads. |
| `fn_80017814`, 0x80017814 | Match the original bytes and active player. Copy the fitted model before the game relocates its pointers. |

The standard pool has nine far slots, four near slots and one cache per view.
The game rounds each stride to 32 bytes. The total is ten far strides plus five near strides.
Keep both caches separate from actor slots. Preserve the retail maximum if it is larger.
Check the actual destination slot even if the source view has a different size.
Reject invalid sections and excessive growth. Keep a source check on each write.
Do not write past a slot, reserve an unowned address, or change ARAM transfer sizes.
Keep other game modes and unmodified sessions outside this allocation path.

## Release checks

- Exercise both views of every fitted source. Include the largest expansion and an unchanged model.
- Check a mixed roster, repeated players, lineup swaps and both clubs.
- Check the first and last slot, cache boundaries, a short pool, a corrupt header and an incorrect digest.
- Reject a peer with a different model protocol or fingerprint.
- Verify launch from a path with spaces. Check cancellation and an incompatible Rio build.
- Play a private game between the Mac and Plex. Compare the live identities and final game reports.
- Rehearse the broadcast. Check the cards and runner icons through Final. Delete temporary captures.

Model allocation and jersey artwork have separate acceptance criteria.
Require a fitted pattern for both views before you offer automatic numbering.
Use the 54-character painted roster test to check the independent Studio path.
Keep each new pattern in the test matrix. Check the visible result in the game.

## Mixed roster reference

Use the [operator guide](native-dk.md) to rebuild the [sample player file](showcase/mixed/Players.league.json).
Use these nine slots on each club. Repeat Donkey Kong in the last slot.
Give each player a different ID. Use numbers 00 through 08 on each club.
Read the sizes in bytes before the game rounds each stride.

| Character | ID | Far retail | Far fitted | Near retail | Near fitted |
| --- | ---: | ---: | ---: | ---: | ---: |
| Donkey Kong | 2 | 60896 | 60896 | 119736 | 119736 |
| Luigi | 1 | 66368 | 68960 | 153396 | 156564 |
| Daisy | 5 | 74688 | 77152 | 139544 | 143896 |
| Toadette | 15 | 71872 | 73248 | 106224 | 108144 |
| Blue Toad | 29 | 58240 | 59232 | 103856 | 105648 |
| King Boo | 37 | 73024 | 75072 | 94976 | 97024 |
| Petey Piranha | 38 | 68448 | 68448 | 104128 | 104128 |
| Dixie Kong | 39 | 76544 | 77984 | 127612 | 129884 |

Allow up to 16384 extra bytes in steps of 32. Check the section offsets in Rio.
For this lineup, expect a far stride of 77984 and a near stride of 156576.
Check the 36 combinations of club, player and view in the Rio log.
Check the original character IDs in the numeric HUD. Match all 18 player IDs to the broadcast.
Use the same Rio revision and `native-league-2` fingerprint on each peer.
Keep the [Rio hook and test instructions](https://github.com/Cjericho4/ProjectRio/blob/codex/native-dk/docs/NativeDK.md) with the fork.
