"""Prepare the optional Stream Helper upload from a finished Clone Maker game."""
import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_example import check_hud, check_lineups


def digest(path):
    h = sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def badge(club, number):
    """Draw a high-contrast jersey number or a club monogram from public fields."""
    base, accent = club["primaryColor"], club["secondaryColor"]
    im = Image.new("RGBA", (256, 256))
    draw = ImageDraw.Draw(im)
    if number is None:
        draw.regular_polygon((128, 128, 123), 6, fill=base, outline=accent, width=9)
        draw.text((128, 124), club["abbreviation"], font=ImageFont.load_default(size=60),
                  anchor="mm", fill=accent)
    else:
        points = [(72, 24), (96, 16), (128, 38), (160, 16), (184, 24), (250, 64),
                  (222, 122), (196, 109), (196, 237), (60, 237), (60, 109), (34, 122), (6, 64)]
        draw.polygon(points, fill=base, outline=accent, width=6)
        draw.line([(20, 76), (54, 95)], fill=accent, width=9)
        draw.line([(236, 76), (202, 95)], fill=accent, width=9)
        draw.rectangle([65, 205, 190, 216], fill=accent)
        draw.text((128, 76), club["abbreviation"], font=ImageFont.load_default(size=27),
                  anchor="mm", fill=accent)
        draw.text((128, 141), number, anchor="mm", fill="white", stroke_width=1,
                  font=ImageFont.load_default(size=89 if len(number) <= 2 else 62))
    data = io.BytesIO()
    im.save(data, format="PNG")
    return data.getvalue()


def prepare(game, destination):
    doc = json.loads((game / "matchup.mssb.json").read_bytes())
    check_hud(doc, (game / "hud.json").read_bytes(), starting=True)
    if digest(game / "matchup.iso") != doc["isoSha256"]:
        raise ValueError("Game image does not match the manifest.")
    if destination.exists():
        raise FileExistsError("Choose a new output directory.")
    with TemporaryDirectory(dir=destination.parent) as stage:
        folder = Path(stage) / "upload"
        folder.mkdir()

        def save(data):
            key = sha256(data).hexdigest()
            (folder / (key + ".png")).write_bytes(data)
            return key

        for club in [doc["away"], doc["home"]]:
            club["logoSha256"] = save(badge(club, None))
            for player in club["players"]:
                if "number" in player:
                    player["portraitSha256"] = save(badge(club, player["number"]))
        check_lineups(doc)
        (folder / "matchup.mssb.json").write_text(json.dumps(doc, indent=2) + "\n", encoding="utf8")
        folder.rename(destination)
    print("Verified image and starting HUD. Select all files in", destination)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path)
    parser.add_argument("destination", type=Path)
    args = parser.parse_args()
    prepare(args.game, args.destination)
