"""Capture one game from Rio and Stream Helper without controlling either."""

import json
import time
from pathlib import Path


def require(condition, message):
    if not condition:
        raise ValueError(message)


def final_snapshot(frame):
    hud = frame["hud"]
    summary = {key: hud[key] for key in ("GameID", "Event Num", "Away Score", "Home Score")}
    for side in ("Away", "Home"):
        for index in range(9):
            key = f"{side} Roster {index}"
            fields = ("RosterID", "CharID", "LeagueTeamID", "LeaguePlayerID", "LeagueClub",
                      "LeaguePlayerName", "LeagueCharID", "JerseyNumber")
            summary[key] = {k: hud[key][k] for k in fields if k in hud[key]}
    return {
        "format": frame["format"],
        "phase": frame["phase"],
        "gameOver": frame["gameOver"],
        "hudSha256": frame["hudSha256"],
        "hud": summary,
    }


def rio_frames(path, ready, stop, *, snapshot=None):
    initial = True
    previous = None
    while not stop.is_set():
        data = path.read_bytes()
        if data != previous:
            previous = data
            frame = json.loads(data)
            require(frame["format"] == "rio-broadcast-v1", "Unknown Rio feed")
            phase = frame["phase"]
            if initial:
                require(phase in ("waiting", "disconnected"), "Arm Rio before play")
                ready.set()
                initial = False
            if phase == "frame":
                hud = frame["hud"]
                if frame["gameOver"] is True and snapshot is not None:
                    snapshot.update(final_snapshot(frame))
                yield (
                    str(hud["GameID"]).replace(",", ""),
                    hud["Event Num"],
                    frame["gameOver"],
                    hud["Away Score"],
                    hud["Home Score"],
                )
            else:
                require(phase in ("waiting", "disconnected"), "Invalid Rio phase")
                yield None
        stop.wait(0.01)


def board_frames(port, ready, stop):
    import socketio

    with socketio.SimpleClient(reconnection=False) as client:
        client.connect(f"http://127.0.0.1:{port}", transports=["websocket"])
        session = client.call(
            "v1.state.get", {"key": "score.1.clone_session"}, timeout=5
        )
        require(
            session and session["phase"] in ("waiting", "disconnected"),
            "Prepare the league on Scoreboard 1 before play",
        )
        ready.set()
        state = {}
        while not stop.is_set():
            try:
                event = client.receive(timeout=0.25)
            except socketio.exceptions.TimeoutError:
                continue
            if event[0] not in ("v1.state.set", "v1.state.set_batch"):
                continue
            data = event[1]
            for item in data.get("items", [data]):
                if item["key"].startswith("score.1."):
                    state[item["key"][8:]] = item["value"]
            match = state.get("clone_matchup")
            phase = (state.get("clone_session") or {}).get("phase")
            if phase in ("waiting", "disconnected"):
                yield None
            elif match and phase in ("live", "final"):
                yield (
                    match["gameId"],
                    match["eventNum"],
                    phase == "final",
                    state["score_left"],
                    state["score_right"],
                )


def capture(frames, output):
    previous = None
    expected = "0a"
    with output.open("x") as log:
        for entry in frames:
            if entry == previous:
                continue
            require(entry is not None, "Disconnected before Final")
            game, event, final, away, home = entry
            require(type(final) is bool, "Missing final state")
            require(previous is None or game == previous[0], "Game changed")
            if final:
                require(
                    previous and event.endswith("b") and event == previous[1],
                    "Final without the last play",
                )
                require(entry[3:] == previous[3:], "Score changed after last play")
            else:
                require(event == expected, f"Expected {expected}, received {event}")
                number = int(event[:-1])
                expected = f"{number}b" if event.endswith("a") else f"{number + 1}a"
            print(json.dumps([time.time(), entry]), file=log, flush=True)
            if final:
                return game, int(event[:-1]) + 1, away, home
            previous = entry
    raise RuntimeError("Stopped before Final")


def compare(paths):
    reference = None
    for path in paths:
        rows = [json.loads(line)[1] for line in Path(path).read_text().splitlines()]
        require(rows and rows[-1][2] is True, f"Incomplete log {path}")
        if reference is not None:
            require(rows == reference, f"Observer mismatch in {path}")
        reference = rows
