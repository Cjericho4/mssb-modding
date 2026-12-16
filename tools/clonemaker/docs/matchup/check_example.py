"""Run with uv run --with jsonschema python check_example.py."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import unittest

from jsonschema import Draft202012Validator, ValidationError

ROOT = Path(__file__).resolve().parent
SCHEMA = json.loads((ROOT / "matchup.schema.json").read_text(encoding="utf-8"))
EXAMPLE = json.loads((ROOT / "example.json").read_text(encoding="utf-8"))
Draft202012Validator.check_schema(SCHEMA)
VALIDATOR = Draft202012Validator(SCHEMA)


def check_lineups(doc):
    VALIDATOR.validate(doc)
    teams = (doc["away"], doc["home"])
    if teams[0]["teamId"] == teams[1]["teamId"]:
        raise ValueError("duplicate team")
    players = [p for team in teams for p in team["players"]]
    for field in ("playerId", "charId"):
        if len({p[field] for p in players}) != 18:
            raise ValueError(f"duplicate {field}")
    for team in teams:
        rows = team["players"]
        if len({p["fieldingPosition"] for p in rows}) != 9:
            raise ValueError("duplicate position")
        if sum(p["captain"] for p in rows) != 1:
            raise ValueError("captain count")


def check_hud(doc, hud_bytes, *, starting):
    check_lineups(doc)
    hud = json.loads(hud_bytes)
    if starting:
        if sha256(hud_bytes).hexdigest() != doc["hudSha256"]:
            raise ValueError("starting HUD digest")
        if hud.get("Clone Maker SHA256") != doc["isoSha256"]:
            raise ValueError("image digest")
    for side in ("away", "home"):
        for i, player in enumerate(doc[side]["players"]):
            key = f"{side.title()} Roster {i}"
            row = hud.get(key, {})
            fields = {"CharID": player["charId"]}
            if starting:
                fields.update({
                    "Fielding Position": player["fieldingPosition"],
                    "Batting Hand": player["battingHand"],
                    "Fielding Hand": player["fieldingHand"],
                    "Captain": int(player["captain"]),
                    "Superstar": int(player["star"]),
                })
            for field, value in fields.items():
                if type(row.get(field)) is not int or row[field] != value:
                    raise ValueError(f"{key} {field}")


class Contract(unittest.TestCase):
    def setUp(self):
        self.doc = deepcopy(EXAMPLE)
        self.home = self.doc["home"]["players"]
        self.away = self.doc["away"]["players"]

    def test_same_source_and_name_are_allowed(self):
        check_lineups(self.doc)
        self.home[1]["displayName"] = self.home[0]["displayName"]
        check_lineups(self.doc)
        self.assertEqual([p["charId"] for p in self.home[:2]], [2, 30])
        self.assertEqual({p["sourceCharId"] for p in self.home + self.away}, {2})

    def test_cross_team_collisions(self):
        for key in ("charId", "playerId"):
            with self.subTest(key=key):
                saved = self.home[0][key]
                self.home[0][key] = self.away[0][key]
                with self.assertRaisesRegex(ValueError, key):
                    check_lineups(self.doc)
                self.home[0][key] = saved
        self.doc["home"]["teamId"] = self.doc["away"]["teamId"]
        with self.assertRaisesRegex(ValueError, "team"):
            check_lineups(self.doc)

    def test_defense_and_captain(self):
        self.home[1]["captain"] = True
        with self.assertRaisesRegex(ValueError, "captain"):
            check_lineups(self.doc)
        self.home[1]["captain"] = False
        self.home[1]["fieldingPosition"] = self.home[0]["fieldingPosition"]
        with self.assertRaisesRegex(ValueError, "position"):
            check_lineups(self.doc)

    def test_live_positions_can_change_but_slots_cannot(self):
        live = {
            f"{side.title()} Roster {i}": {"CharID": player["charId"]}
            for side in ("away", "home")
            for i, player in enumerate(self.doc[side]["players"])
        }
        live["Home Roster 1"]["Fielding Position"] = 0
        check_hud(self.doc, json.dumps(live).encode(), starting=False)
        live["Home Roster 1"]["CharID"] = 2
        with self.assertRaisesRegex(ValueError, "Home Roster 1 CharID"):
            check_hud(self.doc, json.dumps(live).encode(), starting=False)

    def test_starting_hud(self):
        hud = {"Clone Maker SHA256": self.doc["isoSha256"]}
        for side in ("Away", "Home"):
            for i, player in enumerate(self.doc[side.lower()]["players"]):
                hud[f"{side} Roster {i}"] = {
                    "CharID": player["charId"], "Fielding Position": (i + 2) % 9,
                    "Batting Hand": i % 2, "Fielding Hand": int(side == "Home"),
                    "Captain": int(i == 0), "Superstar": int(i == 3),
                }
        data = json.dumps(hud).encode() + b"\n"
        self.doc["hudSha256"] = sha256(data).hexdigest()
        check_hud(self.doc, data, starting=True)
        with self.assertRaisesRegex(ValueError, "HUD digest"):
            check_hud(self.doc, data.rstrip(), starting=True)
        self.home[1]["battingHand"] = 0
        with self.assertRaisesRegex(ValueError, "Batting Hand"):
            check_hud(self.doc, data, starting=True)

    def test_invalid_structures(self):
        for obj, key, value in (
            (self.doc, "format", "mssb-matchup-v2"),
            (self.doc, "hudSha256", "b" * 16),
            (self.doc["away"], "players", self.away[:-1]),
            (self.home[0], "charId", 54),
            (self.home[0], "portraitSha256", "../other.png"),
            (self.home[0], "portraitUrl", "https://example.org/image"),
        ):
            with self.subTest(key=key):
                original = obj.copy()
                obj[key] = value
                with self.assertRaises(ValidationError):
                    check_lineups(self.doc)
                obj.clear()
                obj.update(original)


if __name__ == "__main__":
    unittest.main()
