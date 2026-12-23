#!/usr/bin/env python3
"""Check a park release's Mario Stadium wall in memory. It never saves a park or changes a disc.

  python3 geometry/release.py DISC RELEASE.json

Prints one line of JSON when every check passes. Otherwise it explains why and exits with an error.
Offline research only. Fields, limits and rules: geometry/RELEASE.md
"""
from hashlib import sha256
from contextlib import closing
from pathlib import Path
import json
import math
import re
import struct
import sys
import unicodedata

sys.dont_write_bytecode = True
import geometry as g   # noqa: E402

MAX_BYTES = 32 << 20
STOCK = "c140947a409c45324fb0c8297822092b68c8f1a07566b18425010cbb905b7d19"   # unpacked stock file, as in chicago.py
STOCK_WALL = {"left": 40, "center": 0, "right": 40, "bend": 0}               # tenths of a unit
LIMITS = {"left": (40, 80), "center": (0, 40), "right": (40, 80), "bend": (0, 40)}
HAZARDS = ("stock", "none", "more")


class ReleaseError(Exception):
    """A release this tool refuses, in words for the user."""


# ---- Reading the release -------------------------------------------------------------------------------
def exact(value, names, what):
    if type(value) is not dict or set(value) != set(names):
        raise ReleaseError("%s must have exactly these fields: %s." % (what, ", ".join(names)))
    return value


def no_repeats(pairs):
    out = dict(pairs)
    if len(out) != len(pairs):
        raise ReleaseError("The release has a repeated field.")
    return out


def no_constants(name):
    raise ReleaseError("The release has a value that is not a number: %s." % name)


def check_project(project):
    """The outer fields only. The park editor owns the picture and surface checks."""
    exact(project, ("format", "version", "name", "park", "designs"), "The project")
    if project["format"] != "mssb-park-design" or type(project["version"]) is not int or project["version"] != 1:
        raise ReleaseError("The project is not a version 1 park design.")
    name = project["name"].strip() if type(project["name"]) is str else ""
    if not name or len(name.encode("utf-8")) > 60 or any(unicodedata.category(c) == "Cc" for c in name):
        raise ReleaseError("The project needs a name of up to 60 characters.")
    if type(project["designs"]) is not dict or any(type(d) is not dict for d in project["designs"].values()):
        raise ReleaseError("The project's designs are damaged.")
    if project["park"] != "mario-stadium":
        raise ReleaseError("Only Mario Stadium's wall can be checked.")


def check_wall(wall):
    exact(wall, tuple(LIMITS), "The wall")
    for name, (low, high) in LIMITS.items():
        if type(wall[name]) is not int or not low <= wall[name] <= high:
            raise ReleaseError("Wall setting %s must be a whole number from %d to %d." % (name, low, high))
    return {name: wall[name] for name in LIMITS}


def parse(raw, *, allow_stock=False):
    """Check a release file's bytes and return its wall settings."""
    if len(raw) > MAX_BYTES:
        raise ReleaseError("The release is over 32 MB.")
    try:
        release = json.loads(raw.decode("utf-8"), object_pairs_hook=no_repeats, parse_constant=no_constants)
        exact(release, ("format", "version", "game", "team", "project", "rules"), "The release")
        if release["format"] != "mssb-park-release" or type(release["version"]) is not int or release["version"] != 1:
            raise ReleaseError("This is not a version 1 park release.")
        if release["game"] != "GYQE01-r0":
            raise ReleaseError("The release is for a different game.")
        if type(release["team"]) is not str or not re.fullmatch("[A-Za-z0-9_-]{1,80}", release["team"]):
            raise ReleaseError("The team must be 1 to 80 letters, digits, _ or -.")
        check_project(release["project"])
    except (ValueError, RecursionError):
        raise ReleaseError("The release is not valid UTF-8 JSON.") from None
    rules = exact(release["rules"], ("wall", "hazards"), "The rules")
    wall = check_wall(rules["wall"])
    if rules["hazards"] not in HAZARDS:
        raise ReleaseError("Hazards must be stock, none or more.")
    if rules["hazards"] != "stock":
        raise ReleaseError("Hazard changes cannot be checked here.")
    if wall == STOCK_WALL and not allow_stock:
        raise ReleaseError("The wall is stock, so there is nothing to check.")
    return wall


# ---- Wall settings to shape keys -------------------------------------------------------------------------
def part(profile, rise=0.0, inward=0.0):
    """A studied profile with its own height and distance. Its positions and zero values stay."""
    return {spot: (rise if up else 0.0, inward if near else 0.0)
            for spot, (up, near) in g.PROFILES[profile]["keys"].items()}


def value(keys, spot):
    """(rise, inward) of one part at a position, between its keys if needed."""
    if spot in keys:
        return keys[spot]
    run, t = spot
    points = sorted((at, v) for (r, at), v in keys.items() if r == run)
    for (t0, a), (t1, b) in zip(points, points[1:]):
        if t0 < t < t1:
            u = (t - t0) / (t1 - t0)
            return tuple(a[k] + (b[k] - a[k]) * u for k in range(2))
    return 0.0, 0.0


def wall_keys(wall):
    """Keys for geometry.edit. Settings that share a wall run are added together."""
    parts = []
    if wall["left"] != STOCK_WALL["left"]:
        parts.append(part("tall-left", rise=(wall["left"] - 40) / 10))
    if wall["center"]:
        parts.append(part("short-center", inward=wall["center"] / 10))
    if wall["right"] != STOCK_WALL["right"] or wall["bend"]:
        parts.append(part("angled-right", rise=(wall["right"] - 40) / 10, inward=wall["bend"] / 10))
    # The order decides how triangles are split, so it is fixed to keep the result repeatable.
    return {spot: tuple(sum(value(p, spot)[k] for p in parts) for k in range(2)) for spot in sorted(set().union(*parts))}


# ---- Building and checking -------------------------------------------------------------------------------
def in_place(park, keys):
    """Whether the solid wall has a top corner at every requested position."""
    shape = g.Shape(keys)
    corners = [v[:3] for _, c, kind in park.collision.triangles() if kind & 0x7F == g.WALL for v in c]
    for run, t in keys:
        (ax, az), (bx, bz) = g.CORNERS[run], g.CORNERS[run + 1]
        rise, dx, dz = shape.at(run, t)
        want = ax + (bx - ax) * t + dx, -(g.TOP + rise), az + (bz - az) * t + dz
        if not any(math.dist(v, want) < 0.1 for v in corners):
            return False
    return True


def analyze(stock, wall):
    """Build the wall in memory and check the finished bytes. Raises unless everything passes."""
    keys = wall_keys(wall)
    try:
        g.Shape(keys)
    except g.Unsupported as e:
        raise ReleaseError("These wall settings do not work together: %s." % e) from None
    park = g.Stadium(stock)
    changes = g.edit(park, keys)
    new = park.bytes()
    checks, _ = g.verify_edit(stock, new, keys)
    checks.append(("the solid wall stands where the release asks", in_place(g.Stadium(new), keys), ""))
    failed = [title for title, ok, _ in checks if not ok]
    if failed:
        raise ReleaseError("The wall is not safe. Failed: %s." % "; ".join(failed))
    return {
        "wall": wall,
        "validation": {"passed": True, "checks": [title for title, _, _ in checks]},
        "stockSha256": sha256(stock).hexdigest(),
        "geometrySha256": sha256(new).hexdigest(),
        "counts": {"geometryBytes": len(new), "bytesAdded": len(new) - len(stock),
                   "collisionGroupsChanged": changes["collision groups"],
                   "collisionTrianglesAdded": changes["collision triangles added"],
                   "drawnCornersMoved": changes["drawn corners moved"]},
    }


def run(disc, path):
    path = Path(path)
    if not path.is_file():
        raise ReleaseError("The release file was not found.")
    with path.open("rb") as f:
        raw = f.read(MAX_BYTES + 1)
    wall = parse(raw)
    with closing(g.load(disc)) as read:
        stock, _ = read(0)
    if sha256(stock).hexdigest() != STOCK:
        raise ReleaseError("This disc does not have the stock Mario Stadium (USA revision 0).")
    return {"releaseSha256": sha256(raw).hexdigest(), "park": "mario-stadium", "use": "offline-research-only",
            **analyze(stock, wall)}


def main(args):
    if len(args) != 2:
        raise SystemExit(__doc__)
    try:
        report = run(*args)
    except ReleaseError as e:
        print(e, file=sys.stderr)
        return 1
    except (g.Unsupported, OSError) as e:
        print("The park could not be checked: %s" % e, file=sys.stderr)
        return 1
    except (struct.error, ValueError, LookupError, TypeError, ArithmeticError) as e:
        print("The park could not be checked: unexpected data (%s)." % type(e).__name__, file=sys.stderr)
        return 1
    print(json.dumps(report, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
