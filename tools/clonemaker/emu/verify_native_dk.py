"""Check the three native DK fixtures against raw Rio reports and model traces."""
import json
import re
import sys
from pathlib import Path


def require(valid, message):
    if not valid:
        raise ValueError(message)


def verify(folder, name):
    def read(kind):
        return json.loads((folder / f"{name}.{kind}.json").read_bytes())

    game, hud, start = map(read, ("game", "hud", "start"))
    require(game["GameID"] == hud["GameID"] and game["Loaded from HUD"] == 1,
            "Wrong game or lineup")
    trace = (folder / f"{name}.trace").read_text()
    loads = re.findall(r"team=0 roster=(\d) body=([a-f0-9]+) applied=(\d+)", trace)
    require("unchanged" not in trace, "Unmatched DK model")
    for size in ["119736"] + (["60896"] if name == "partial" else []):
        actors = {int(index): address for index, address, length in loads if length == size}
        require(set(actors) == {0, 1, 2}, f"Missing loads at {size}")
        if size == "60896":
            require(len(set(actors.values())) == 3, "Shared field model buffer")

    lines = []
    for slot, jersey in enumerate(("07", "42", "99")):
        key = f"Away Roster {slot}"
        line = game["Character Game Stats"][key]
        require(start[key]["CharID"] == 2, f"{key} did not start as DK")
        for row in (line, hud[key]):
            require(row["RosterID"] == slot and row["CharID"] == 2,
                    f"{key} changed identity")
        events = [e for e in game["Events"]
                  if e["Half Inning"] == 0 and e["Batter Roster Loc"] == slot]
        require(events and all(e["Runner Batter"]["Runner Char Id"] == 2 and
                               e["Runner Batter"]["Runner Roster Loc"] == slot
                               for e in events), f"{key} event mismatch")
        outcomes = [e["Result of AB"] for e in events if e["Result of AB"]]
        require(len(outcomes) == 1 and outcomes[0] in (1, 6, 7), f"{key} unexpected at-bat")
        expected = [1, int(outcomes[0] == 7), int(outcomes[0] == 1)]
        for row in (line, hud[key]):
            stats = row["Offensive Stats"]
            actual = [stats[k] for k in ("At Bats", "Hits", "Strikeouts")]
            require(actual == expected, f"{key} totals disagree with pitches")
        pitches = [e for e in game["Events"] if e["Half Inning"] == 1
                   and e["Pitcher Roster Loc"] == slot and "Pitch" in e]
        require(all(e["Pitch"]["Pitcher Char Id"] == 2 for e in pitches),
                f"{key} pitcher identity mismatch")
        require(line["Defensive Stats"]["Pitches Thrown"] == len(pitches),
                f"{key} pitching total mismatch")
        lines.append([jersey, slot, 2, *expected, len(pitches)])
    if name == "partial":
        require([line[-1] for line in lines] == [0, 0, 3], "Pitch credit moved")
    else:
        require([line[4] for line in lines] == [0, 0, 1], "Hit credit moved")
        require(any(hud.get(base, {}).get("Runner Roster Loc") == 2 and
                    hud[base]["Runner Char Id"] == 2 for base in ("Runner 1B", "Runner 2B", "Runner 3B")),
                "Missing native DK runner")
    return lines


if __name__ == "__main__":
    path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent
    print("run jersey roster character AB H K pitches")
    for run in ("partial", "final"):
        for result in verify(path, run):
            print(run, *result)
