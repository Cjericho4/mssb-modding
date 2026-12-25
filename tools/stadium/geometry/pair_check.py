#!/usr/bin/env python3
"""Check that two computers hold the same finished private park build. Offline research only.

    python3 geometry/pair_check.py inspect GAME.iso SHA256 [BYTES] [PARK]    on each computer, prints one report
    python3 geometry/pair_check.py compare FIRST.json SECOND.json            compares the two reports

PARK is the changed park, such as yoshi-park. Without it the report covers Mario Stadium.
A match says that two reports describe identical ISO contents. It does not approve the park, and it does not allow or
start online play. The reports are not signed, so they only help people who trust each other's computers.
"""
from contextlib import closing
from hashlib import sha256
import json
import os
import re
import stat
import struct
import sys

import geometry as g

sys.dont_write_bytecode = True
DISC_BYTES = 0x57058000     # a full GameCube disc. A build that grew needs its own exact length
MAX_REPORT = 4096
# Exact copies of the park's size entry in each module, from docs/CHICAGO.md. A missed one would load the old park.
COPIES = {"dol": 1, "menus": 0, "game": 1, "challenge": 3}
# The park's place in the game's table, and how many of its three entries share one file.
PARKS = {"mario-stadium": (0, 1), "bowser-castle": (3, 1), "wario-palace": (6, 3), "yoshi-park": (9, 2),
         "peach-garden": (12, 2), "dk-jungle": (15, 3), "toy-field": (18, 3)}
# Rio's night option loads this other file for the park, so a changed wall is in both and a report covers both.
NIGHT = {"mario-stadium": 1}
FIXED = {"format": "mssb-park-copy", "version": 1, "game": "GYQE01-r0", "park": "mario-stadium",
         "descriptorCopies": sum(COPIES.values()), "proof": "iso-contents-only", "approval": "none",
         "use": "offline-research-only"}
HASHES = ("isoSha256", "stadiumSha256", "collisionSha256")
SIZES = ("isoBytes", "stadiumBytes", "collisionBytes")
NIGHT_HASHES = ("nightStadiumSha256", "nightCollisionSha256")
NIGHT_SIZES = ("nightStadiumBytes", "nightCollisionBytes")


class PairError(ValueError):
    """A reason in plain words. It never holds a path."""


def digest(value, name):
    if type(value) is not str or not re.fullmatch("[0-9a-f]{64}", value):
        raise PairError("%s must be 64 lowercase hex digits" % name)
    return value


def length(value, name):
    if type(value) is not int or value <= 0:
        raise PairError("%s must be a whole number above 0" % name)
    return value


def identity(info):
    return info.st_dev, info.st_ino, info.st_size, info.st_mtime_ns


def collision(data):
    """The bytes of section 2, up to the next section."""
    if len(data) < 0x40:
        raise PairError("the park file is too short")
    roots = struct.unpack_from(">16I", data)
    used = [o for o in roots if o]
    if not roots[2] or used != sorted(set(used)) or used[0] < 0x40 or used[-1] >= len(data):
        raise PairError("the park file has damaged section offsets")
    return data[roots[2]:next((o for o in used if o > roots[2]), len(data))]


def fixed(park):
    if type(park) is not str or park not in PARKS:
        raise PairError("the park is not one of the game's parks")
    files = PARKS[park][1] + (park in NIGHT)
    return {**FIXED, "version": 2 if park in NIGHT else 1, "park": park, "descriptorCopies": sum(COPIES.values()) * files}


def measured(park):
    """The names of the hashes and of the sizes in a park's report."""
    return (HASHES + NIGHT_HASHES, SIZES + NIGHT_SIZES) if park in NIGHT else (HASHES, SIZES)


def check_copies(path, desc, times=1):
    """Every module must hold the size entry that was just used to read the park."""
    import disc as dm
    entry = struct.pack(">4I", *desc)
    with closing(dm.Disc(path)) as disc:
        if bytes(disc.boot[:8]) != b"GYQE01\0\0":
            raise PairError("this is not the first USA version of the game")
        found = {}
        for image in disc.images():
            data = bytes(image.data)
            found[image.name] = sum(data[at:at + 16] == entry for _, start, size, _ in image.data_sections()
                                    for at in range(start, start + size - 15, 4))
    if found != {name: count * times for name, count in COPIES.items()}:
        raise PairError("the game modules do not all point to the same park file")


def read_park(path, park="mario-stadium", night=False):
    slot, times = (NIGHT[park], 1) if night else PARKS[park]
    with closing(g.load(path)) as read:
        data, desc = read(slot)
    if len(data) != desc[1] & 0x0FFFFFFF:
        raise PairError("the park file does not match its size entry")
    field = collision(data)
    check_copies(path, desc, times)
    return data, field


def inspect_copy(path, expected_sha256: str, expected_bytes: int = DISC_BYTES, park: str = "mario-stadium") -> dict:
    """Read a finished ISO, check its exact length and SHA-256, then read the park from it again."""
    digest(expected_sha256, "the expected SHA-256")
    length(expected_bytes, "the expected length")
    wanted = fixed(park)
    try:
        before = os.stat(path)
        if not stat.S_ISREG(before.st_mode):
            raise PairError("choose a finished .iso file, not a folder")
        if before.st_size != expected_bytes:
            raise PairError("the ISO is %d bytes, expected %d" % (before.st_size, expected_bytes))
        with open(path, "rb") as f:         # held open, so a replaced file cannot reuse its identity
            seen, total = sha256(), 0
            for block in iter(lambda: f.read(1 << 20), b""):
                seen.update(block)
                total += len(block)
            if total != expected_bytes or seen.hexdigest() != expected_sha256:
                raise PairError("the ISO does not have the expected SHA-256")
            data, field = read_park(path, park)
            dark = read_park(path, park, True) if park in NIGHT else None
            if not identity(before) == identity(os.fstat(f.fileno())) == identity(os.stat(path)):
                raise PairError("the ISO changed during the check")
    except PairError:
        raise
    except OSError:
        raise PairError("the ISO could not be read") from None
    except (Exception, SystemExit):         # the disc reader exits with messages that name the path
        raise PairError("the park could not be read from the ISO") from None
    return {**wanted, "isoSha256": expected_sha256, "isoBytes": expected_bytes,
            "stadiumSha256": sha256(data).hexdigest(), "stadiumBytes": len(data),
            "collisionSha256": sha256(field).hexdigest(), "collisionBytes": len(field),
            **({"nightStadiumSha256": sha256(dark[0]).hexdigest(), "nightStadiumBytes": len(dark[0]),
                "nightCollisionSha256": sha256(dark[1]).hexdigest(), "nightCollisionBytes": len(dark[1])} if dark else {})}


def check_report(value, name):
    park = value.get("park") if type(value) is dict else None
    hashes, sizes = measured(park if type(park) is str else None)
    if type(value) is dict and hashes != HASHES and type(value.get("version")) is int and value["version"] == 1:
        raise PairError("the %s report is from an older version of this tool, which left the night park alone. Build that copy "
                        "again, then compare" % name)
    if type(value) is not dict or set(value) != {*FIXED, *hashes, *sizes}:
        raise PairError("the %s report has missing or extra fields" % name)
    if type(value["park"]) is not str or value["park"] not in PARKS:
        raise PairError("the %s report has an unsupported park" % name)
    for key, wanted in fixed(value["park"]).items():
        if type(value[key]) is not type(wanted) or value[key] != wanted:
            raise PairError("the %s report has an unsupported %s" % (name, key))
    for key in hashes:
        digest(value[key], "%s in the %s report" % (key, name))
    for key in sizes:
        length(value[key], "%s in the %s report" % (key, name))
    if not value["isoBytes"] > value["stadiumBytes"] > value["collisionBytes"] or (
            sizes != SIZES and not value["isoBytes"] > value["nightStadiumBytes"] > value["nightCollisionBytes"]):
        raise PairError("the %s report has impossible sizes" % name)


def compare(first: dict, second: dict) -> dict:
    """Two reports from inspect_copy. Returns the match, or raises ValueError."""
    check_report(first, "first")
    check_report(second, "second")
    keys = sum(measured(first["park"]), ())
    wrong = ["park"] if first["park"] != second["park"] else []
    wrong += [key for key in keys if first[key] != second.get(key)]
    if wrong:
        raise PairError("the two copies differ: %s" % ", ".join(wrong))
    return {"format": "mssb-park-pair", "version": 1, "match": True, **{key: first[key] for key in keys},
            "proof": "matching-reports-only", "approval": "none", "onlinePlay": "not-authorized",
            "use": "offline-research-only"}


def unique(pairs):
    value = dict(pairs)
    if len(value) != len(pairs):
        raise ValueError("repeated field")
    return value


def read_report(path, name):
    try:
        if not os.path.isfile(path):
            raise OSError
        with open(path, "rb") as f:
            raw = f.read(MAX_REPORT + 1)
    except OSError:
        raise PairError("the %s report could not be read" % name) from None
    if len(raw) > MAX_REPORT:
        raise PairError("the %s report is too large" % name)
    try:
        return json.loads(raw.decode("utf-8"), object_pairs_hook=unique)
    except (ValueError, RecursionError):
        raise PairError("the %s report is not valid JSON" % name) from None


def main(args):
    if not (args[:1] == ["inspect"] and 3 <= len(args) <= 5 or args[:1] == ["compare"] and len(args) == 3):
        raise SystemExit(__doc__)
    try:
        if args[0] == "compare":
            result = compare(read_report(args[1], "first"), read_report(args[2], "second"))
        else:
            rest = args[3:]
            park = rest.pop() if rest and not rest[-1].isdigit() else "mario-stadium"
            size = rest[0] if rest else str(DISC_BYTES)
            if len(rest) > 1 or not re.fullmatch("[0-9]{1,12}", size):
                raise PairError("the expected length must be a whole number of bytes")
            result = inspect_copy(args[1], args[2], int(size), park)
    except PairError as e:
        print("Refused: %s." % e, file=sys.stderr)
        return 1
    print(json.dumps(result, separators=(",", ":")))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
