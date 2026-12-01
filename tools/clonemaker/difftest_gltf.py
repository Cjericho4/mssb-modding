#!/usr/bin/env python3
"""Check that Clone Maker's "Export 3D Model" (core/src/gltf.rs, `mssb-clone export-gltf`) writes
the same glTF as the Python reference tools/datamap/export_gltf.py (stdlib only).

For each character and option both exporters run into a temporary folder under .scratch, then:
the JSON trees must match key for key (numbers within --tol; asset.generator and the data URIs
are skipped), every accessor's data must match (u16 exactly, f32 within --tol), and every embedded
picture must have the same pixels (painted PNGs: the same bytes). If the reference fails, the
port must fail too. For Goombas, compare body-only exports and check the game's keyed hands
separately against the retail sub-item scripts. Nothing from the game is printed or kept.

    py tools/clonemaker/difftest_gltf.py --disc orig/GYQE01                 # seven characters
    py tools/clonemaker/difftest_gltf.py --disc orig/GYQE01 --chars all     # all 54
"""
import argparse
import base64
import json
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORE = ROOT / "tools/clonemaker/core"
REFERENCE = ROOT / "tools/datamap/export_gltf.py"
SKIP = {("asset", "generator")}
# Mario, Donkey Kong, Peach, Baby Mario, King Boo, Blue Toad, Red Shy Guy
DEFAULT_CHARS = [0, 2, 4, 7, 37, 29, 16]


class Mismatch(Exception):
    pass


class Stats:
    def __init__(self):
        self.max_diff = 0.0
        self.identical = True

    def number(self, a, b, tol, where):
        if isinstance(a, bool) or isinstance(b, bool) or isinstance(a, int) != isinstance(b, int):
            if a != b or type(a) is not type(b):
                raise Mismatch("%s: %r != %r" % (where, a, b))
        diff = abs(a - b)
        if diff:
            self.identical = False
        self.max_diff = max(self.max_diff, diff)
        if diff > tol:
            raise Mismatch("%s: %r != %r (diff %g)" % (where, a, b, diff))


def walk(a, b, path, stats, tol):
    where = "/".join(map(str, path)) or "document"
    if isinstance(a, dict) and isinstance(b, dict):
        if a.keys() != b.keys():
            raise Mismatch("%s: keys %s != %s" % (where, sorted(a), sorted(b)))
        for key in a:
            if (path[-1:] and (path[-1], key) in SKIP) or key == "uri":
                continue
            walk(a[key], b[key], path + [key], stats, tol)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            raise Mismatch("%s: %d != %d items" % (where, len(a), len(b)))
        for i, (x, y) in enumerate(zip(a, b)):
            walk(x, y, path + [i], stats, tol)
    elif isinstance(a, (int, float)) and isinstance(b, (int, float)):
        stats.number(a, b, tol, where)
    elif a != b:
        raise Mismatch("%s: %r != %r" % (where, a, b))


def data_uri(uri):
    return base64.b64decode(uri.split(",", 1)[1])


def png_pixels(png):
    """Width, height, colour type and unfiltered rows of an 8-bit PNG."""
    if png[:8] != b"\x89PNG\r\n\x1a\n":
        raise Mismatch("not a PNG")
    pos, idat, header = 8, b"", None
    while pos < len(png):
        size, name = struct.unpack_from(">I4s", png, pos)
        body = png[pos + 8:pos + 8 + size]
        if name == b"IHDR":
            header = struct.unpack(">IIBBBBB", body)
        elif name == b"IDAT":
            idat += body
        pos += 12 + size
    width, height, depth, colour, _, _, interlace = header
    if depth != 8 or interlace:
        raise Mismatch("unsupported PNG layout")
    bpp = {0: 1, 2: 3, 4: 2, 6: 4}[colour]
    raw = zlib.decompress(idat)
    stride = width * bpp
    rows, previous = [], bytearray(stride)
    for y in range(height):
        kind = raw[y * (stride + 1)]
        row = bytearray(raw[y * (stride + 1) + 1:(y + 1) * (stride + 1)])
        for i in range(stride):
            left = row[i - bpp] if i >= bpp else 0
            up = previous[i]
            corner = previous[i - bpp] if i >= bpp else 0
            if kind == 1:
                row[i] = (row[i] + left) & 255
            elif kind == 2:
                row[i] = (row[i] + up) & 255
            elif kind == 3:
                row[i] = (row[i] + (left + up) // 2) & 255
            elif kind == 4:
                p = left + up - corner
                pa, pb, pc = abs(p - left), abs(p - up), abs(p - corner)
                row[i] = (row[i] + (left if pa <= pb and pa <= pc else up if pb <= pc else corner)) & 255
        rows.append(bytes(row))
        previous = row
    return width, height, colour, b"".join(rows)


def compare(ref_path, port_path, tol, painted):
    a = json.loads(ref_path.read_text(encoding="utf-8"))
    b = json.loads(port_path.read_text(encoding="utf-8"))
    stats = Stats()
    walk(a, b, [], stats, tol)
    buffers = [data_uri(x["uri"]) for x in a["buffers"]], [data_uri(x["uri"]) for x in b["buffers"]]
    stats.bytes_equal = buffers[0] == buffers[1]
    for i, accessor in enumerate(a["accessors"]):
        view = a["bufferViews"][accessor["bufferView"]]
        n = accessor["count"] * {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[accessor["type"]]
        fmt = "<%d%s" % (n, "f" if accessor["componentType"] == 5126 else "H")
        x = struct.unpack_from(fmt, buffers[0][view["buffer"]], view["byteOffset"])
        y = struct.unpack_from(fmt, buffers[1][view["buffer"]], view["byteOffset"])
        if accessor["componentType"] != 5126:
            if x != y:
                raise Mismatch("accessor %d: integer data differs" % i)
            continue
        for k, (p, q) in enumerate(zip(x, y)):
            stats.number(p, q, tol, "accessor %d value %d" % (i, k))
    images = 0
    for i, (p, q) in enumerate(zip(a.get("images", []), b.get("images", []))):
        p, q = data_uri(p["uri"]), data_uri(q["uri"])
        if i in painted:
            if p != q:
                raise Mismatch("image %d: painted PNG bytes differ" % i)
        elif png_pixels(p) != png_pixels(q):
            raise Mismatch("image %d: pixels differ" % i)
        images += 1
    stats.summary = "%d nodes, %d accessors, %d images, %d animations" % (
        len(a["nodes"]), len(a["accessors"]), images, len(a.get("animations", [])))
    return stats


def retail_hand_keys(item, category, index):
    """Read the item's category/index event stream (fn_80025EEC and fn_80024D2C)."""
    def word(off):
        return struct.unpack_from(">I", item, off)[0]
    script = word(12)
    if script:
        count, entries, rows, categories = struct.unpack_from(">4I", item, script)
        if category < categories and index < word(script + 16 + 4 * category):
            row = script + word(script + rows + 4 * category)
            entry = struct.unpack_from(">b", item, row + index)[0]
            if 0 <= entry < count:
                offset = script + word(script + entries + 4 * entry)
                duration, n = struct.unpack_from(">HH", item, offset)
                return duration, [word(offset + 4 + 4 * i) for i in range(n)]
    return 0, []


def check_goomba_hands(path, body_path, disc, character):
    """Compare STEP visibility at every frame against the retail hand scripts and attachment bones."""
    if str(REFERENCE.parent) not in sys.path:
        sys.path.insert(0, str(REFERENCE.parent))
    import export_gltf as retail

    _, catalog = retail.mssb_files.open_catalog(disc)
    stats = catalog.data(catalog.find("stats.0"))[character * 0xA0:(character + 1) * 0xA0]
    items = [catalog.data(catalog.find("subitem.%d" % (character * 6 + i))) for i in range(6)]
    doc = json.loads(path.read_text(encoding="utf-8"))
    body = json.loads(body_path.read_text(encoding="utf-8"))
    buffers = [data_uri(b["uri"]) for b in doc["buffers"]]

    def floats(i, width):
        acc = doc["accessors"][i]
        view = doc["bufferViews"][acc["bufferView"]]
        if acc["componentType"] != 5126 or acc["type"] != {1: "SCALAR", 3: "VEC3"}[width]:
            raise Mismatch("invalid hand animation accessor type")
        start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        stride = view.get("byteStride", width * 4)
        return [struct.unpack_from("<%df" % width, buffers[view["buffer"]], start + k * stride)
                for k in range(acc["count"])]

    pieces = {}
    nodes = doc["nodes"]
    for i, node in enumerate(nodes):
        extra = node.get("extras", {})
        if "subitem_slot" in extra:
            bone = extra["rigid_bone_id"]
            parents = [p for p in nodes if i in p.get("children", [])]
            if len(parents) != 1 or parents[0]["name"] not in ("bone_%d" % bone, "bone_%d_scale_axis_inverse" % bone):
                raise Mismatch("hand node %s is attached to the wrong bone" % node["name"])
            pieces[i] = (bone, extra["subitem_slot"], extra["morph_shape"])

    # The body-only export supplies the independently compared clip list and native durations.
    clips = doc["animations"]
    if [a["name"] for a in clips] != [a["name"] for a in body["animations"]]:
        raise Mismatch("adding Goomba hands changed the clip list")
    used = set()
    for clip, reference in zip(clips, body["animations"]):
        track, seq = clip["name"].split("_")[:2]
        category, index = retail.clip_action(int(track[1:]), int(seq[1:]))
        slots = retail.attachment_slots(stats, category)
        frames = [set() for _ in range(1 + int(reference["extras"]["raw_duration"]))]
        # The batting key flag selects floating bones 60/61. A fielder uses one wrist.
        for side, slot in enumerate(slots):
            duration, keys = retail_hand_keys(items[slot], category, index)
            for t, frame in enumerate(frames):
                time = t % duration if duration else 0
                key = next((w for w in reversed(keys) if (w >> 16 & 0xFFF) <= time), 0)
                if category == 0 and key & 0x20000000:
                    frame.add((60 + side, slot, key & 0xFF))
                if 2 <= category <= 4 and side == int(bool(stats[0x26])):
                    frame.add(((19, 25)[side], slot, key & 0xFF))
        used.update(set.union(*frames))
        channels = [ch for ch in clip["channels"] if ch["target"]["node"] in pieces]
        if sorted(ch["target"]["node"] for ch in channels) != sorted(pieces):
            raise Mismatch("%s is missing or repeating a hand channel" % clip["name"])
        for ch in channels:
            node = ch["target"]["node"]
            piece = pieces[node]
            sampler = clip["samplers"][ch["sampler"]]
            expected = [(t, float(piece in f)) for t, f in enumerate(frames)
                        if t == 0 or (piece in f) != (piece in frames[t - 1])]
            times, scales = floats(sampler["input"], 1), floats(sampler["output"], 3)
            if (ch["target"]["path"] != "scale" or sampler["interpolation"] != "STEP"
                    or len(expected) != len(times) or len(times) != len(scales)
                    or any(abs(t / 30 - time[0]) > 1e-5 or scale != (v,) * 3
                           for (t, v), time, scale in zip(expected, times, scales))):
                raise Mismatch("%s bone %d slot %d shape %d visibility differs from retail" %
                               (clip["name"], *piece))
            if clip is clips[0] and nodes[node]["scale"] != [expected[0][1]] * 3:
                raise Mismatch("initial Goomba hand visibility differs from retail")
    if len(used) != len(pieces) or used != set(pieces.values()):
        raise Mismatch("Goomba hand meshes differ from the set used by the retail keys")


def run(cmd):
    return subprocess.run([str(x) for x in cmd], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)


def paint(folder):
    """Replace one exported texture with a plain RGBA picture of the same size; return its index."""
    target = sorted(folder.glob("t*_*x*.png"))[1]
    width, height = map(int, target.stem.split("_")[1].split("x"))
    rows = b"".join(b"\0" + bytes([255, 0, 255, 255]) * width for _ in range(height))
    chunk = lambda name, data: (struct.pack(">I", len(data)) + name + data +
                                struct.pack(">I", zlib.crc32(name + data) & 0xFFFFFFFF))
    target.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
                       + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
    return int(target.stem[1:3])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--disc", required=True, help="extracted game folder or ISO")
    parser.add_argument("--chars", default=",".join(map(str, DEFAULT_CHARS)), help="charIDs, or 'all'")
    parser.add_argument("--tol", type=float, default=1e-5, help="largest allowed float difference")
    parser.add_argument("--no-build", action="store_true", help="use the existing release build")
    args = parser.parse_args()
    chars = range(54) if args.chars == "all" else [int(c) for c in args.chars.split(",")]
    if not args.no_build:
        subprocess.run(["cargo", "build", "--release", "--quiet"], cwd=CORE, check=True)
    cli = CORE / "target/release" / ("mssb-clone.exe" if sys.platform == "win32" else "mssb-clone")
    scratch = ROOT / ".scratch"
    scratch.mkdir(exist_ok=True)
    failures = 0
    both_failed = 0
    worst = 0.0
    with tempfile.TemporaryDirectory(dir=scratch) as tmp:
        tmp = Path(tmp)
        cases = [(c, opts, ()) for c in chars for opts in ([], ["--all-animations"])]
        # painted textures: Clone Maker's own export, one picture replaced
        run([cli, "--disc", args.disc, "--source", chars[0], "--export-textures", tmp / "painted"])
        painted_index = paint(tmp / "painted")
        cases.append((chars[0], ["--textures", tmp / "painted"], (painted_index,)))
        print("%-4s %-16s %-6s %-11s %s" % ("id", "option", "result", "max |diff|", "contents"))
        for c, opts, painted in cases:
            label = "all animations" if opts == ["--all-animations"] else "painted" if painted else "swing"
            ref, port = tmp / "ref.gltf", tmp / "port.gltf"
            for f in (ref, port):
                f.unlink(missing_ok=True)
            special = c in (40, 41)
            body_opts = [*opts, "--no-attachments"] if special else opts
            a = run([sys.executable, REFERENCE, "--disc", args.disc, "--character", c, *body_opts, "--out", ref])
            b = run([cli, "export-gltf", "--game", args.disc, "--character", c, *body_opts, "--out", port])
            if a.returncode or b.returncode:
                both = not special and bool(a.returncode) and bool(b.returncode)
                failures += not both
                both_failed += both
                print("%-4d %-16s %-6s %-11s reference: %s / port: %s" % (
                    c, label, "same" if both else "FAIL", "-",
                    (a.stderr.strip().splitlines() or ["ok"])[-1], (b.stderr.strip().splitlines() or ["ok"])[-1]))
                continue
            try:
                stats = compare(ref, port, args.tol, painted)
                if special:
                    full = tmp / "hands.gltf"
                    result = run([cli, "export-gltf", "--game", args.disc, "--character", c, *opts, "--out", full])
                    if result.returncode:
                        raise Mismatch("Goomba hand export failed: " + result.stderr.strip())
                    check_goomba_hands(full, ref, args.disc, c)
                    stats.summary += ", hands match retail keys"
            except Mismatch as e:
                failures += 1
                print("%-4d %-16s %-6s %-11s %s" % (c, label, "FAIL", "-", e))
                continue
            worst = max(worst, stats.max_diff)
            print("%-4d %-16s %-6s %-11.3g %s%s" % (c, label, "ok", stats.max_diff, stats.summary,
                                                    ", buffer byte-identical" if stats.bytes_equal else ""))
        shutil.rmtree(tmp / "painted", ignore_errors=True)
    print("%d cases, %d failed, %d refused by both, largest float difference %g" % (
        len(cases), failures, both_failed, worst))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
