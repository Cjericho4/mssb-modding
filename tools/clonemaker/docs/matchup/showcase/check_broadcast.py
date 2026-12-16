"""Check a finished Clone Maker game and its broadcast files."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from check_example import check_hud, check_lineups


def digest(path):
    h = sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest()


def check(game):
    name = "matchup.mssb.json"
    source = json.loads((game / name).read_bytes())
    check_hud(source, (game / "hud.json").read_bytes(), starting=True)
    if digest(game / "matchup.iso") != source["isoSha256"]:
        raise ValueError("Game image does not match the manifest.")
    folder = game / "Broadcast"
    doc = json.loads((folder / name).read_bytes())
    check_lineups(doc)
    keys = set()
    for club in (doc["away"], doc["home"]):
        keys.add(club.pop("logoSha256", None))
        for row in club["players"]:
            if "number" in row:
                keys.add(row.pop("portraitSha256", None))
    if None in keys or doc != source:
        raise ValueError("Broadcast manifest does not match the game.")
    files = {folder / f"{key}.png" for key in keys}
    if set(folder.iterdir()) != files | {folder / name}:
        raise ValueError("Unexpected or missing broadcast files.")
    for path in files:
        if path.is_symlink() or digest(path) != path.stem:
            raise ValueError("Invalid artwork digest.")
        with Image.open(path, formats=["PNG"]) as image:
            if image.size != (256, 256):
                raise ValueError("Unexpected artwork size.")
            image.verify()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("game", type=Path)
    check(parser.parse_args().game)
    print("Verified image, starting HUD and broadcast files.")
