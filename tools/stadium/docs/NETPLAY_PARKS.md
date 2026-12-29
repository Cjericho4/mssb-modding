# Custom parks and NetPlay

**Status: proposal only.** Park builds are private and offline. No client or lobby was changed, and nothing here allows
online play.

- **Today:** `geometry/pair_check.py` can show that two finished ISOs are identical before an offline experiment.
- **Rio cannot guarantee this by itself.** Its lobby can miss a different park, and its warnings can be skipped.
- **A real block needs a Rio change** on both the server and each client. Stream Helper cannot provide it.

## Check two copies offline

Run `inspect` on each computer with the SHA-256 recorded when the ISO was built. Then compare the two reports.

```sh
python3 geometry/pair_check.py inspect GAME.iso SHA256 > first.json
python3 geometry/pair_check.py compare first.json second.json
```

`inspect` expects a full-size disc of 1,459,978,240 bytes. If a build grew, add its exact length after the SHA-256.
For a park other than Mario Stadium, add its name last, such as `yoshi-park`.

| A match shows | A match does not show |
| --- | --- |
| Both reports name the same ISO SHA-256 and length | That the park is fair, finished or approved |
| Each ISO's park and collision were read again and hashed | That the reports came from two computers, or are honest |
| The main program and game modules point to that park file | That Rio will boot that file, or use the same codes and settings |

The full ISO hash also covers separate files such as the Chicago props. The park hash alone does not.

## What the official software does

Checked the [Project Rio 2.3.0 source](https://github.com/ProjectRio/ProjectRio/tree/047575e5a0a2aedb5b0cf4e78e00ff3cba2e82cf/Source/Core).
Use that release for the line numbers below. These are client and host code checks. No online session ran.

| Step | Behavior | Source under Source/Core |
| --- | --- | --- |
| Join | Compares the NetPlay version. | `Core/NetPlayServer.cpp:457` |
| Game identity | Reads the initial headers and apploader, boot DOL, file table and banner. The data inside ZZZZ.dat and aaaa.dat is outside these ranges. | [VolumeDisc.cpp](https://github.com/ProjectRio/ProjectRio/blob/2.3.0/Source/Core/DiscIO/VolumeDisc.cpp#L97-L126) |
| Client status | Sends the comparison result. Reports DifferentGame when the game mode is missing. | `Core/NetPlayClient.cpp:3076-3096` |
| Host start | Blocks DifferentGame in an active game mode. Other missing game warnings permit a confirmation. | [NetPlayDialog.cpp](https://github.com/ProjectRio/ProjectRio/blob/2.3.0/Source/Core/DolphinQt/NetPlay/NetPlayDialog.cpp#L703-L721) |
| Local file | Selects the first game with a matching sync identifier. | `DolphinQt/NetPlay/NetPlayDialog.cpp:1419-1440` |
| Server start | Checks settings and coordinates saves and codes. No full-file digest agreement is required at the final start. | [NetPlayServer.cpp](https://github.com/ProjectRio/ProjectRio/blob/2.3.0/Source/Core/Core/NetPlayServer.cpp#L1884-L2099) |
| Optional checksum | The manual file digest uses SHA-1. The server passes results to peers. | `Core/NetPlayClient.cpp:3143-3211`, `Core/NetPlayServer.cpp:1497-1506` |
| Live play | Can report a desync after start. | `Core/NetPlayServer.cpp:1456` |

**Reproduced on disk.** Short center changed 806,544 bytes in one 813,480-byte region inside ZZZZ.dat.
Every byte outside that region matched the original. The boot program and file table stayed identical.
The workshop detected the changed game. A raised wall can change the boot program as well.
Test both cases. Never infer a safe lobby from one changed game that Rio detects.

**Stream Helper.** Rio reads the original stadium ID in
[MSB_StatTracker.cpp](https://github.com/ProjectRio/ProjectRio/blob/2.3.0/Source/Core/Core/MSB_StatTracker.cpp#L656).
The [upstream stadium list](https://github.com/matt-gree/ProjectRioStreamHelper/blob/535b3e2669c539cf453319915944834ef3392e0d/src/data/stadiums.js)
uses the original names. Its [hit visualizer endpoint](https://github.com/matt-gree/ProjectRioStreamHelper/blob/535b3e2669c539cf453319915944834ef3392e0d/server/api/v1/visualizer.py#L20-L29)
loads geometry by name from pyrio. A changed fence still reports Mario Stadium. Do not rely on the stock hit outline or
wall-dependent commentary for custom geometry. For a later integration, use the verified park fingerprint to select an
outline on both broadcasts. Suppress unsupported wall events. Keep the native stadium ID for scoring. Our fork's matchup
reader is separate from the upstream release. Neither overlay can refuse a Rio start.

## Smallest change that would block a mismatch

This is a proposal for a private custom-park mode. Keep the stock lobby flow unchanged.

1. **Host chooses a park profile.** It holds the exact ISO SHA-256 and length. Limit the first version to full ISOs. A mod descriptor can refer to files outside that digest.
2. **Server asks everyone, including the host.** Each start attempt gets a new random number. Each client hashes the
   exact file it will boot and returns that number, the SHA-256 and the length.
3. **Server blocks by default.** Check inside `NetPlayServer::StartGame()`, before `MessageID::StartGame` is sent, because
   both start routes end there. A missing, late, old or different answer calls the abort path. There is no "start anyway".
4. **Client checks again.** On the start message, each client refuses unless its own verified file matches the profile and
   has not changed. Boot the verified path directly.
5. **Clear old answers** on game change, join, leave, abort and every new attempt.
6. **Verify the active rules** after synchronization. Compare the approved mode, active code and hazard settings as well as
   the game files. Require a fresh check on resets and HUD starts. An ISO digest alone cannot detect a different hazard page.

Changing only the dialog is not enough, because the server would still start. This is designed to stop configuration mistakes. It cannot stop a
modified client from lying about its hash.

## Tests required first

Automate these with a server and at least two clients. For every refusal, assert that **no `StartGame` message was sent
and no client booted**. A chat warning does not count.

| Case | Expected |
| --- | --- |
| Same ISO on every computer | Starts once |
| One byte changed in the park, collision, props, or unused space | Refused |
| Same quick hash, different `ZZZZ.dat` contents | Refused. Also assert that Rio's old check says "same game" |
| Different size entry in one `aaaa.dat` module | Refused |
| Wrong length, missing file, read error, or mod descriptor | Refused |
| Host has the wrong file and the guest is right, then the reverse | Refused |
| Two local ISOs with the same quick hash, in either list order | Only the verified file boots |
| No answer, a timeout, or a cancel | Refused |
| Answer from an earlier attempt, a repeated answer, or one for another player | Ignored, then refused |
| Player joins, leaves, or the host changes games during hashing | Old answers cleared, refused |
| File edited or replaced after hashing | That client refuses to boot |
| Codes or saves finish syncing before the hashes, then after | Never starts early |
| Host skips the server check | Each client still refuses |
| Spectator with a different file | Refused |
| Normal game with no park profile | Same as today |

Then repeat the match, the one-byte change and the edited file on two real computers. Matching files do not prove matching
play, so finish with full games that compare positions and scores.

## Rollback

- **Now:** delete the reports and private ISOs. `pair_check.py` changes no game, profile or client.
- **If Rio is changed:** keep it behind a setting that is off by default. Turning it off must also hide park profiles, so a
  park can never start without the check. To remove it, everyone returns to the same official Rio build and the clean ISO.
- **Stop at once** if any refused case starts, a normal game changes, or two matching copies disagree.
