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

from check_broadcast import check
from check_example import EXAMPLE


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

        self.output.mkdir()
        icon = io.BytesIO()
        Image.new("RGBA", (256, 256)).save(icon, "PNG")
        key = sha256(icon.getvalue()).hexdigest()
        self.image = self.output / f"{key}.png"
        self.image.write_bytes(icon.getvalue())
        broadcast = deepcopy(self.doc)
        for club in (broadcast["away"], broadcast["home"]):
            club["logoSha256"] = key
            for row in club["players"]:
                row["portraitSha256"] = key
        self.manifest = self.output / self.source.name
        self.manifest.write_text(json.dumps(broadcast))

    def test_shared_art(self):
        check(self.game)
        self.assertEqual(json.loads(self.source.read_bytes()), self.doc)

    def test_wrong_manifest(self):
        self.manifest.write_bytes(self.source.read_bytes())
        with self.assertRaises(ValueError):
            check(self.game)

    def test_extra_file(self):
        (self.output / "hud.json").write_bytes(self.start)
        with self.assertRaises(ValueError):
            check(self.game)

    def test_changed_files(self):
        for path in (self.game / "hud.json", self.game / "matchup.iso", self.image):
            with self.subTest(path=path):
                data = path.read_bytes()
                path.write_bytes(data + b" ")
                with self.assertRaises(ValueError):
                    check(self.game)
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
