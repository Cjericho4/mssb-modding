"""Test the broadcast export without a disc or a Rio installation."""
from base64 import b64decode
from copy import deepcopy
from hashlib import sha256
import io
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from PIL import Image

from prepare import prepare
from check_example import EXAMPLE, check_hud


class Broadcast(unittest.TestCase):
    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.game = Path(scratch.name)
        self.output = self.game / "Broadcast"
        self.doc = deepcopy(EXAMPLE)
        iso = self.game / "matchup.iso"
        iso.write_bytes(b"test fixture")
        self.doc["isoSha256"] = sha256(iso.read_bytes()).hexdigest()
        hud = {"Clone Maker SHA256": self.doc["isoSha256"]}
        for side in ("home", "away"):
            for i, p in enumerate(self.doc[side]["players"]):
                p["number"] = f"{i:02}"
                hud[f"{side.title()} Roster {i}"] = {
                    "CharID": p["charId"], "Fielding Position": p["fieldingPosition"],
                    "Batting Hand": p["battingHand"], "Fielding Hand": p["fieldingHand"],
                    "Captain": int(p["captain"]), "Superstar": int(p["star"]),
                }
        self.start = json.dumps(hud).encode()
        self.doc["hudSha256"] = sha256(self.start).hexdigest()
        (self.game / "hud.json").write_bytes(self.start)
        self.source = self.game / "matchup.mssb.json"
        self.source.write_text(json.dumps(self.doc))

    def test_export_and_repeat(self):
        prepare(self.game, self.output)
        self.assertEqual(json.loads(self.source.read_bytes()), self.doc)
        doc = json.loads((self.output / self.source.name).read_bytes())
        check_hud(doc, self.start, starting=True)
        keys = set()
        for club in (doc["away"], doc["home"]):
            keys.add(club.pop("logoSha256"))
            for row in club["players"]:
                keys.add(row.pop("portraitSha256"))
        self.assertEqual(doc, self.doc)
        self.assertEqual(len(keys), 20)
        self.assertEqual(len(list(self.output.iterdir())), 21)
        for key in keys:
            file = self.output / f"{key}.png"
            self.assertEqual(sha256(file.read_bytes()).hexdigest(), key)
            with Image.open(file) as im:
                self.assertEqual(im.size, (256, 256))
                im.verify()
        with self.assertRaises(FileExistsError):
            prepare(self.game, self.output)

    def test_changed_files_never_publish(self):
        for name in ("hud.json", "matchup.iso"):
            with self.subTest(name=name):
                path = self.game / name
                data = path.read_bytes()
                path.write_bytes(data + b" ")
                with self.assertRaises(ValueError):
                    prepare(self.game, self.output)
                self.assertFalse(self.output.exists())
                path.write_bytes(data)

    def test_showcase(self):
        fixture = json.loads(Path(__file__).with_name("18-DK.matchup.json").read_bytes())
        colors, ids = set(), set()
        for side in ("away", "home"):
            team = fixture[side]
            kits = {k["kit"]: k["textures"] for k in team["uniforms"] if k["source"] == 2}
            self.assertEqual(set(kits), {"shared", side})
            self.assertEqual(len(team["rows"]), 9)
            for row in team["rows"]:
                self.assertEqual(row["source"], 2)
                ids.add(row["playerId"])
                files = {**kits["shared"], **kits[side], **row.get("textures", {})}
                with Image.open(io.BytesIO(b64decode(files["t08_128x128.png"], validate=True))) as im:
                    self.assertEqual(im.size, (128, 128))
                    colors.add(im.convert("RGB").getpixel((0, 0)))
        self.assertEqual(len(colors), 18)
        self.assertEqual(len(ids), 18)


if __name__ == "__main__":
    unittest.main()
