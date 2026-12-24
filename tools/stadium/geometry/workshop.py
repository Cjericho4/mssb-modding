"""Build a separate local game with a changed park for offline experiments."""
import argparse
from contextlib import closing
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
import disc_writer
import geometry
import pair_check
import release
import walls

STOCK_ISO = disc_writer.SOURCE
DISC_SIZE = pair_check.DISC_BYTES
REPORT = "Park.check.json"
COPY = "Private park.iso"
DESIGN = "Design.park-release.json"
WALL_DESIGN = "Design.park-walls.json"
PRESETS = {
    "Green Monster": {"left": 75},
    "Angled right": {"bend": 30, "right": 65},
    "Short center": {"center": 40},
    "Stock wall": {},
}


def preset(name):
    wall = {**release.STOCK_WALL, **PRESETS[name]}
    return json.dumps({
        "format": "mssb-park-release", "version": 1, "game": "GYQE01-r0", "team": "study",
        "project": {"format": "mssb-park-design", "version": 1, "name": name,
                    "park": "mario-stadium", "designs": {}},
        "rules": {"wall": wall, "hazards": "stock"},
    }, separators=(",", ":")).encode()


def read_small(path, limit=release.MAX_BYTES):
    if not Path(path).is_file():
        raise ValueError("Choose a regular file.")
    with Path(path).open("rb") as f:
        raw = f.read(limit + 1)
    if len(raw) > limit:
        raise ValueError("File exceeds the size limit.")
    return raw


def source_check(path):
    if not path.is_file() or path.suffix.lower() != ".iso" or path.stat().st_size != DISC_SIZE:
        raise ValueError("Select your full, clean USA revision 0 ISO.")
    digest = sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(4 << 20), b""):
            digest.update(chunk)
    if digest.hexdigest() != STOCK_ISO:
        raise ValueError("The source differs from the clean USA revision 0 ISO.")


def publish(stage, folder):
    if os.name == "nt":
        # Windows rename refuses an existing target, including on drives without hard links.
        os.rename(stage, folder)
        return
    folder.mkdir(mode=0o700)
    linked = []
    try:
        for path in sorted(stage.iterdir(), key=lambda f: f.name == COPY):
            target = folder / path.name
            os.link(path, target)
            linked.append((path, target))
    except OSError as exc:
        for path, target in reversed(linked):
            if target.is_file() and not target.is_symlink() and target.samefile(path):
                target.unlink()
        if not any(folder.iterdir()):
            folder.rmdir()
        raise OSError("Cannot publish the build. Use a local drive that supports hard links.") from exc


def build(source, raw, folder, city=False, progress=lambda message: None):
    """Build a Mario Stadium study that was saved in Park Editor. These older studies change the day park only."""
    import scenery

    if type(city) is not bool:
        raise ValueError("Choose either the original backdrop or Chicago.")
    wall = release.parse(raw, allow_stock=city)
    return make(source, folder, city, progress, walls.parks()["mario-stadium"], lambda stock, _: (*scenery.compose(stock, wall, city), []),
                {"releaseSha256": sha256(raw).hexdigest(), "wall": wall}, DESIGN, raw)


def build_walls(source, raw, folder, city=False, progress=lambda message: None):
    """Build a wall design for any park. Only Mario Stadium has the Chicago backdrop."""
    import scenery

    if type(city) is not bool:
        raise ValueError("Choose either the original backdrop or Chicago.")
    park, name, changes = walls.parse(raw)
    if city and park.slug != "mario-stadium":
        raise ValueError("The Chicago backdrop only fits Mario Stadium.")
    changes = {i: v for i, v in changes.items() if walls.changed(park.points[i], *v)}
    found = walls.problems(park, changes)
    if found:
        raise walls.WallError("\n".join(found))
    if not changes and not city:
        raise walls.WallError("The wall is stock, so there is nothing to build.")

    def compose(stock, read):
        files, report = walls.build_files(read, park, changes) if changes else ([(park, stock)], {"park": park.slug, "points": []})
        data = files[0][1]
        if city:
            data, extra = scenery.add_backdrop(stock, data)
            report = {**report, "backdrop": extra}
        return data, report, files[1:]

    return make(source, folder, city, progress, park, compose,
                {"designSha256": sha256(raw).hexdigest(), "park": park.slug, "name": name}, WALL_DESIGN, raw)


def make(source, folder, city, progress, park, compose, about, design_name, raw):
    """Write, read back and publish a private copy. `compose` turns the stock park into the checked new one, with
    its report and any other changed files as (park, bytes)."""
    import chicago

    folder = Path(folder).absolute()
    if folder.exists() or folder.is_symlink() or not folder.parent.is_dir():
        raise ValueError("Use a new folder inside an existing directory.")
    if shutil.disk_usage(folder.parent).free < DISC_SIZE + (64 << 20):
        raise ValueError("Free at least 1.6 GB on the destination drive.")
    source = Path(source)
    progress("Checking your clean game…")
    source_check(source)
    with closing(geometry.load(str(source))) as read:
        files = {p.slot: read(p.slot)[0] for p in (park, park.night) if p}
    progress("Building the stadium and checking every wall section…")
    data, evidence, more = compose(files[park.slot], files.get)
    props = None
    if city:
        props, _ = chicago.hide_props(chicago.load_props(str(source)))
    with TemporaryDirectory(prefix=".park-", dir=folder.parent) as temp:
        stage = Path(temp) / "verified"
        stage.mkdir(mode=0o700)
        progress("Writing a separate game copy and checking the changes…")
        written = disc_writer.write_copy(source, stage / COPY, data, props, None if park.slot == 0 else park, more)
        progress("Reading back the complete ISO, stadium and collision data…")
        check = pair_check.inspect_copy(stage / COPY, written["isoSha256"], park=park.slug)
        if check["stadiumSha256"] != sha256(data).hexdigest():
            raise ValueError("The stadium on disc does not match the validated design.")
        if any(check["nightStadiumSha256"] != sha256(d).hexdigest() for _, d in more):
            raise ValueError("The night stadium on disc does not match the validated design.")
        if props is not None and chicago.load_props(str(stage / COPY)) != props:
            raise ValueError("The original water or trees are still present.")
        summary = {
            "format": "mssb-offline-build", "version": 1, "use": "offline-only",
            **about, "stockSha256": STOCK_ISO, "backdrop": "chicago" if city else "original",
            "artworkInstalled": False, "copy": check, "geometry": evidence, "disc": written,
        }
        for name, content in ((REPORT, check), ("Build.json", summary)):
            (stage / name).write_bytes((json.dumps(content, indent=2) + "\n").encode("utf-8"))
        (stage / design_name).write_bytes(raw)
        publish(stage, folder)
    return summary


def compare(folder, peer):
    folder = Path(folder)
    own = folder / REPORT
    if Path(peer).samefile(own):
        raise ValueError("Choose the check from the other build.")
    local = pair_check.read_report(own, "local")
    other = pair_check.read_report(peer, "peer")
    pair_check.compare(local, other)
    actual = pair_check.inspect_copy(folder / COPY, local["isoSha256"], park=local["park"])
    return pair_check.compare(actual, other)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    cmds = parser.add_subparsers(dest="command", required=True)
    b = cmds.add_parser("build", help="Create a private copy for offline play.")
    b.add_argument("source", type=Path)
    b.add_argument("folder", type=Path, help="New folder on a local drive")
    spec = b.add_mutually_exclusive_group(required=True)
    spec.add_argument("--design", type=Path)
    spec.add_argument("--preset", choices=PRESETS)
    b.add_argument("--chicago", action="store_true")
    n = cmds.add_parser("walls", help="Create a private copy with a wall design for any park.")
    n.add_argument("source", type=Path)
    n.add_argument("folder", type=Path, help="New folder on a local drive")
    n.add_argument("--design", type=Path, required=True)
    n.add_argument("--chicago", action="store_true")
    c = cmds.add_parser("compare", help="Recheck a local copy against another build's report.")
    c.add_argument("folder", type=Path)
    c.add_argument("peer", type=Path)
    h = cmds.add_parser("hazards", help="Check an offline hazard design without activating it.")
    h.add_argument("design", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "compare":
            result = compare(args.folder, args.peer)
        elif args.command == "walls":
            result = build_walls(args.source, read_small(args.design, walls.MAX_BYTES), args.folder, args.chicago,
                                 lambda message: print(message, file=sys.stderr, flush=True))
        elif args.command == "hazards":
            import hazard_plan
            result = hazard_plan.plan(read_small(args.design))
        else:
            raw = read_small(args.design) if args.design else preset(args.preset)
            result = build(args.source, raw, args.folder, args.chicago,
                           lambda message: print(message, file=sys.stderr, flush=True))
        print(json.dumps(result, indent=2))
    except (Exception, SystemExit) as e:
        parser.exit(1, "Stopped. %s\n" % e)


if __name__ == "__main__":
    main()
