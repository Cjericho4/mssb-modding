#!/usr/bin/env python3
"""Turn ordinary park texture packs into an extra-page pack.

  make_pages.py DISC OUT PAGE PACK [PACK ...]

DISC  clean USA disc (ISO or extracted folder), only read     OUT  new folder for the converted pack
PAGE  1 to 3                                                  PACK folder of pictures named for the stock parks

Every picture is copied under the name Rio will look for on that page, so the stock parks keep their own look.
Pictures that do not belong to a park, its props or its menu art are left out and listed."""
import re, shutil, struct, sys
from pathlib import Path
sys.dont_write_bytecode = True
TOOLS = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(TOOLS / "datamap"), str(TOOLS / "modding")]
import disc as dm

STADIUM_FILES = 0x800EFBE8
FIXED = {"menu": (0x40B, 0x4037CF5C, 0x18B3A800, 0x208AF0), "team star": (0x40B, 0x40046100, 0x0E641000, 0x24B48),
         "props 0": (0x40B, 0x40022EF0, 0x07684800, 0x16B18), "props 1": (0x40B, 0x40020260, 0x0769B800, 0x12864),
         "props 2": (0x40B, 0x4002FDC0, 0x076AE800, 0x207F8), "props 3": (0x40B, 0x40024E2C, 0x076CF000, 0x159AC),
         "props 4": (0x40B, 0x4001CB88, 0x076E5000, 0x0EE60), "props 5": (0x40B, 0x40035BD0, 0x076F4000, 0x257FC)}
BLOCK = {0: (8, 8, 4), 1: (8, 4, 8), 2: (8, 4, 8), 3: (4, 4, 16), 4: (4, 4, 16), 5: (4, 4, 16), 6: (4, 4, 32),
         8: (8, 8, 4), 9: (8, 4, 8), 14: (8, 8, 4)}
MASK = (1 << 64) - 1
P1, P2, P3, P4, P5 = 11400714785074694791, 14029467366897019727, 1609587929392839161, 9650029242287828579, 2870177450012600261


def rotl(x, r):
    return ((x << r) | (x >> (64 - r))) & MASK


def xxh64(b):
    def step(a, x):
        return rotl((a + x * P2) & MASK, 31) * P1 & MASK
    n, i = len(b), 0
    if n >= 32:
        v = [(P1 + P2) & MASK, P2, 0, -P1 & MASK]
        for w in struct.iter_unpack("<4Q", b[:n & ~31]):
            v = [step(a, x) for a, x in zip(v, w)]
        i = n & ~31
        h = (rotl(v[0], 1) + rotl(v[1], 7) + rotl(v[2], 12) + rotl(v[3], 18)) & MASK
        for x in v:
            h = ((h ^ step(0, x)) * P1 + P4) & MASK
    else:
        h = P5
    h = (h + n) & MASK
    while i + 8 <= n:
        h = (rotl(h ^ step(0, int.from_bytes(b[i:i + 8], "little")), 27) * P1 + P4) & MASK
        i += 8
    if i + 4 <= n:
        h = (rotl(h ^ (int.from_bytes(b[i:i + 4], "little") * P1 & MASK), 23) * P2 + P3) & MASK
        i += 4
    for x in b[i:]:
        h = rotl(h ^ (x * P5 & MASK), 11) * P1 & MASK
    h ^= h >> 33
    h = h * P2 & MASK
    h ^= h >> 29
    h = h * P3 & MASK
    return h ^ (h >> 32)


def textures(b, at):
    """Yield (width, height, format, pixels, palette bytes) for the texture list at `at`, or nothing if it is not one."""
    if at + 36 > len(b):
        return
    count = struct.unpack_from(">H", b, at)[0]
    if not 0 < count <= 200 or at + 4 + 32 * count > len(b):
        return
    out = []
    for i in range(count):
        r = at + 4 + 32 * i
        data, pal, h, w = struct.unpack_from(">IIHH", b, r)
        fmt, colours = b[r + 23], struct.unpack_from(">H", b, r + 24)[0]
        if fmt not in BLOCK or not 0 < w <= 1024 or not 0 < h <= 1024:
            return
        bw, bh, bpp = BLOCK[fmt]
        size = -(-w // bw) * -(-h // bh) * bw * bh * bpp // 8
        if at + data + size > len(b) or data < 4 + 32 * count:
            return
        out.append((w, h, fmt, b[at + data:at + data + size], b[at + pal:at + pal + 2 * colours] if fmt in (8, 9) else b""))
    yield from out


def rio_name(t, page=0):
    """(size part, rest) of the name Rio gives this picture on this page."""
    w, h, fmt, px, pal = t
    if page:
        px = px[:7] + bytes([px[7] ^ page]) + px[8:]
    tail = ""
    if fmt in (8, 9):
        used = px if fmt == 9 else [n for q in px for n in (q >> 4, q & 15)]
        tail = "_%016x" % xxh64(pal[2 * min(used):2 * max(used) + 2])
    return "%dx%d" % (w, h), "_%016x%s_%d" % (xxh64(px), tail, fmt)


# Mario Stadium's round scoreboard sign. The day park draws it mirrored and the night park does not, so packs draw it
# backwards. The code gives the night one its own name, and it gets a flipped copy.
NIGHT_SIGN = 110


def archive(disc, sizes):
    """Yield (where, texture) for every picture the code marks, skipping sizes no pack picture has."""
    dol = disc.image("dol")
    def read(desc):
        return bytes(dm.unpack(desc, disc.read_zzzz(desc[2], desc[3])))
    files = dict(FIXED)
    for i in range(6):
        files["park %d" % i] = dol.desc_at(dol.ram_off(STADIUM_FILES + 48 * i))
    files["park 0 night"] = dol.desc_at(dol.ram_off(STADIUM_FILES + 16))     # Rio's Night Mario Stadium option
    for name, desc in files.items():
        b = read(desc)
        starts = [struct.unpack_from(">I", b, 0x14 if name.startswith("park") else 0)[0]] if name[:4] in ("park", "menu") else \
            sorted(set(struct.unpack_from(">%dI" % (min(struct.unpack_from(">I", b)[0], 256) // 4), b)))
        for at in starts:
            for i, t in enumerate(textures(b, at)):
                if name == "menu" and (i > 42 or i == 8):
                    continue
                if ("%dx%d" % t[:2], t[2]) in sizes:
                    yield name, t, name == "park 0 night" and i == NIGHT_SIGN


def convert(disc_path, out, page, packs):
    disc = dm.Disc(str(disc_path))
    found = {}
    for pack in packs:
        for f in sorted(Path(pack).rglob("*")):
            m = re.fullmatch(r"tex1_(\d+x\d+)(_m)?((?:_[0-9a-f$]{1,16}){1,2}_(\d+))(_mip\d+)?", f.stem)
            if f.is_file() and f.suffix.lower() in (".png", ".dds") and m:
                found.setdefault((m[1], int(m[4])), {}).setdefault(m[3], []).append((f, m[2] or "", m[5] or ""))
    out, used, where = Path(out), set(), {}
    out.mkdir(parents=True)
    for name, t, flip in archive(disc, found):
        size, stock = rio_name(t)
        for f, mip, level in found[size, t[2]].get(stock, ()):
            new = "tex1_%s%s%s%s%s" % (size, mip, rio_name(t, page | 4 if flip else page)[1], level, f.suffix.lower())
            if flip:
                if f.suffix.lower() != ".png":
                    raise SystemExit("the night sign must be a PNG: %s" % f)
                from PIL import Image
                Image.open(f).transpose(Image.FLIP_LEFT_RIGHT).save(out / new)
                used.add(f)
                where.setdefault(name, set()).add(stock)
                continue
            if (out / new).exists() and (out / new).read_bytes() != f.read_bytes():
                raise SystemExit("two packs draw the same picture: %s" % f)
            shutil.copyfile(f, out / new)
            used.add(f)
            where.setdefault(name, set()).add(stock)
    left = [f for size in found.values() for fs in size.values() for f, _, _ in fs if f not in used]
    return {k: len(v) for k, v in where.items()}, left


if __name__ == "__main__":
    if len(sys.argv) < 5 or sys.argv[3] not in "123":
        raise SystemExit(__doc__)
    done, left = convert(sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:])
    print("converted:", done)
    for f in left:
        print("left out:", f.name)
