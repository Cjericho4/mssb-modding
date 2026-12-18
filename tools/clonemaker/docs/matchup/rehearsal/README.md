# Monitor a private rehearsal

Use this tool for one game at a time. It checks the live event sequence and score.
It can also start and stop a dedicated OBS Studio process on Linux.
It does not change the game, the HUD or the Stream Helper settings.

Use the [league guide](../league-weekend.md) to prepare the matchup.
Use the Project Rio fork with the Boolean `gameOver` field.
Use the Stream Helper fork with **Prepare league** on Scoreboard 1.
Select the normal away and home order. Disable side swap.

## Prepare each computer

Run the following commands in this folder. Use Python 3.11 or later.
A Rio-only observer needs only Python.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python -m unittest discover
```

Use an existing Rio profile with a `broadcast.hud.json` file.
Check that the feed shows `waiting` or `disconnected`.
Check that Stream Helper has the correct league.
Use a new output directory name for each run.

## Arm the observers

1. On the first player computer, start the Rio observer.

   ```sh
   python3 run.py game1-player --hud "$RIO_USER/HudFiles/broadcast.hud.json"
   ```

2. On the recording computer, start both observers.
   Set the port to the local Stream Helper port.

   ```sh
   .venv/bin/python run.py game1-desk --hud "$RIO_USER/HudFiles/broadcast.hud.json" --helper-port 5260
   ```

3. Wait for `READY` on both computers before you start NetPlay.
   The board observer requires a reply from the prepared session.
   The Rio observer reads the initial snapshot before it reports readiness.
4. Play the game. Wait for `FINAL` on both computers.
   Check the game ID, play count and score in each line.
5. Compare the completed reports and NetPlay checksums separately.
   Keep the original reports private.
6. Stop emulation. Restore the starting HUD on both computers.
   Use new directories and a new game ID for the next run.

For a scripted test, append `--` and the controller command to the runner command.
Start the remote observers first. Wait for each one to report `READY`.
Use the controller command only on the computer that starts the game.
The runner starts the controller after all local observers report readiness.
It terminates that child at the end of the run. Use a short-lived input driver.
Do not use the emulator as the child.

## Record with OBS on Linux

Use a dedicated OBS profile in an isolated session. Configure the scene and recording folder first.
Use MKV. Enable the local WebSocket server with authentication.
Keep the port private. Supply the password in `OBS_WEBSOCKET_PASSWORD` through your environment.
Close the test instance before you run the command. Do not use automatic recording on startup.
Use this command in place of step 2.

```sh
.venv/bin/python run.py game1-desk --hud "$RIO_USER/HudFiles/broadcast.hud.json" --helper-port 5260 --obs /usr/bin/obs --obs-port 4455
```

The runner refuses an occupied control port. It requests recording before it starts the observers.
It waits for the recording event and active status. It keeps six seconds after Final by default.
Set `--post-roll` to change this interval. Set `--timeout` to change the one-hour game limit.

Wait for the recording path and `OBS exited cleanly`. Check the exit status.
The runner requires the stop event, inactive output, matching paths and a nonempty file.
It closes only the process it started. A controller error also triggers recording cleanup.
If startup or shutdown fails, inspect the dedicated OBS window and the local `obs.log`.
If recording is still active, stop it in OBS. Wait for the file to close before you exit.
Keep the OBS log private. It can contain local paths.

## Check coverage

Each JSON Lines file contains a timestamp and five values.
The values are game ID, event number, final flag, away score and home score.
The observer skips identical polls. It requires 0a, 0b, 1a, 1b and the rest in order.
A separate Final repeats the last b event. A missing update or an early disconnect fails the run.
The runner compares both local feeds without the timestamps.
Copy the two result folders to one computer to compare all three logs.

```sh
python3 -c 'from observe import compare; compare(["game1-player/rio.jsonl", "game1-desk/rio.jsonl", "game1-desk/board.jsonl"])'
```

Rio replaces the latest snapshot. A busy computer can still miss a short update.
The observer checks for changes every 10 ms in a separate thread.
A controller delay cannot block that thread. The runner never fills gaps from another peer.
A complete event sequence verifies the observed score and event order only.
Use the game reports to check all play values. Use the recording to check the picture and audio.

## Keep the result

Use `--hud` to save `final.rio.json` after the observers agree on Final.
This file retains the digest, score, game ID, last event and 18 roster slots. It omits lobby names.
Keep it with the [season result files](../seasons.md#import-a-result).
