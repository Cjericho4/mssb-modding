#!/usr/bin/env python3
"""Where else on the disc are the Park Editor's pictures? Read-only and writes nothing.

  python3 tools/stadium/audit.py DISC        (about 10 minutes, six processes)

Unpacks every file the datamap catalog knows, then looks for the exact pixel bytes of each editable
surface at any position. It also searches the containers and code files as stored. A picture the
game builds while running, or stores in another encoding, cannot be found this way.
"""
from collections import defaultdict
from multiprocessing import Pool
from pathlib import Path
import re
import struct
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "datamap"))
import disc as dm  # noqa: E402
import mssb_files as mf  # noqa: E402

STADIUM_FILES = 0x800EFBE8
BLOCKS = {0: (4, 8, 8), 8: (4, 8, 8), 14: (4, 8, 8), 9: (8, 8, 4)}   # bits, block width, height


def surfaces():
    """(stadium file, texture, key) from the editor's catalog source."""
    text = (HERE / "src" / "catalog.rs").read_text(encoding="utf-8")
    for park in text.split("Park {\n        id:")[1:]:
        stadium = int(re.search(r"stadium: (\d+)", park).group(1))
        for block in re.split(r"\bSurface \{", park):
            night = int("variant: 1" in block)
            for texture, key in re.findall(r'texture: (\d+),\s*key:\s*"([^"]+)"', block):
                yield stadium * 3 + night, int(texture), key


def pixels(data, index, key):
    base, = struct.unpack_from(">I", data, 0x14)
    header = base + 4 + 0x20 * index
    offset, _, height, width = struct.unpack_from(">IIHH", data, header)
    fmt = data[header + 0x17]
    if not key.startswith("tex1_%dx%d_" % (width, height)) or not key.endswith("_%d" % fmt):
        raise SystemExit("texture %d is not %s on this disc" % (index, key))
    bits, bw, bh = BLOCKS[fmt]
    size = dm.align(width, bw) * dm.align(height, bh) * bits // 8
    return bytes(data[base + offset:base + offset + size])


def find(needles, data):
    found = []
    for name, needle in needles:
        at = data.find(needle)
        while at >= 0:
            found.append((name, at))
            at = data.find(needle, at + 1)
    return found


def start(path, needles):
    global CAT, NEEDLES
    CAT, NEEDLES = mf.open_catalog(path)[1], needles


def scan(file_id):
    f = CAT.find(file_id)
    try:
        return f.meaning() or f.id, f.id, find(NEEDLES, bytes(CAT.data(f)))
    except Exception as error:   # reported below, never ignored
        return f.meaning() or f.id, f.id, str(error)


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    disc, cat = mf.open_catalog(sys.argv[1])
    dol = disc.image("dol")
    needles = []
    for slot, texture, key in surfaces():
        desc = dol.desc_at(dol.ram_off(STADIUM_FILES + 16 * slot))
        data = dm.unpack(desc, disc.read_zzzz(desc[2], desc[3]))
        needles.append((key, pixels(data, texture, key)))
    places, failed = defaultdict(list), []
    ids = [f.id for f in cat.sorted_files()]
    with Pool(6, initializer=start, initargs=(sys.argv[1], needles)) as pool:
        for meaning, file_id, found in pool.imap_unordered(scan, ids, chunksize=8):
            if isinstance(found, str):
                failed.append("%s: %s" % (file_id, found))
                continue
            for key, at in found:
                places[key].append("%s (%s) at 0x%X" % (meaning, file_id, at))
    for name in ["ZZZZ.dat", "aaaa.dat"] + [p for _, p in disc.fst_files() if p.endswith(".rel")]:
        for key, at in find(needles, disc.read_fst_file(name)):
            places[key].append("%s as stored at 0x%X" % (name, at))
    for key, at in find(needles, bytes(dol.data)):
        places[key].append("main.dol at 0x%X" % at)
    print("%d files unpacked and searched, %d could not be unpacked" % (len(ids) - len(failed), len(failed)))
    for key, _ in needles:
        print(key)
        for place in sorted(places[key]):
            print("    " + place)
    print("\n".join(failed))


if __name__ == "__main__":
    main()
