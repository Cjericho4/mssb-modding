"""Check where the debug viewer copies its tracked matrix on real body layouts.

Run python3 tools/clonemaker/emu/hand_tracker.py TREE 29:2 34:38 from the repo root.
Supply the extracted finished ISO and each changed slot:body. This runs the first
tracking step up to the matrix write, with SDK calls intercepted.
"""
import argparse
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, ppc_const as R
from charid_rel import reg, SCR, STACK, SENT
from hand_files import boot

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "modding"))
import clone_character as cc

TRACK = 0x800F79B8
STEP = 0x80038F08
COPY = 0x80075030
MULT = 0x80075870


def parts(body):
    """Visit the ACT layout in child then sibling order, as the actor loader does."""
    base, = struct.unpack_from(">I", body, 4)
    version, _, count = struct.unpack_from(">IHH", body, base)
    assert version == 0x007B7960 and 0 < count < 256
    visited = set()
    indices = [0xFFFF] * 120

    def visit(link):
        while link:
            assert 0x20 <= link < 0x20 + 28 * count and (link - 0x20) % 28 == 0
            assert link not in visited
            sibling, _, child, _, part = struct.unpack_from(">IIIHH", body, base + link + 8)
            if part != 0xFFFF:
                assert part < len(indices), (part, count)
                indices[part] = len(visited)
            visited.add(link)
            visit(child)
            link = sibling

    visit(struct.unpack_from(">I", body, base + 12)[0])
    assert len(visited) == count
    return indices


def layouts(root):
    disc = cc.Disc(root)
    dol = cc.Dol((disc.sys / "main.dol").read_bytes())
    for slot in range(54):
        for detail in (0, 1):
            yield slot, detail, parts(cc.load_subfile(disc, dol, slot * 19 + detail))
        yield slot, "master", parts(cc.effective_body(disc, dol, slot))


def tracker(dol):
    """Record the source and destination of the two PSMTXCopy calls in state zero."""
    uc = boot(dol)
    assert struct.unpack(">3i", uc.mem_read(TRACK + 0x78, 12)) == (0, 25, 36)
    actor, bones = SCR + 0x1000, SCR + 0x2000
    obj = SCR + 0x3000
    matrices = SCR + 0x80000
    uc.mem_write(actor + 0x18, struct.pack(">I", bones))
    for i in range(256):
        bone = SCR + 0x10000 + i * 0x140
        uc.mem_write(bones + i * 4, struct.pack(">I", bone))
        uc.mem_write(bone + 0xEC, struct.pack(">I", matrices + i * 0x30))
    calls = []

    def capture(u, pc, size, _):
        calls.append((pc, u.reg_read(reg(3)), u.reg_read(reg(4))))
        if len(calls) == 3:
            u.emu_stop()
        else:
            u.reg_write(R.UC_PPC_REG_PC, u.reg_read(R.UC_PPC_REG_LR))

    for pc in (COPY, MULT):
        uc.hook_add(UC_HOOK_CODE, capture, begin=pc, end=pc)

    def check(slot, indices):
        calls.clear()
        uc.mem_write(obj + 0x162, struct.pack(">120H", *indices))
        uc.mem_write(obj + 0x252, bytes([slot]))
        uc.reg_write(R.UC_PPC_REG_MSR, uc.reg_read(R.UC_PPC_REG_MSR) | 0x2000)
        uc.reg_write(R.UC_PPC_REG_LR, SENT)
        for n, value in ((1, STACK - 0xB0), (2, 0x803D4400), (13, 0x803D3740),
                         (3, obj), (4, actor), (5, 0)):
            uc.reg_write(reg(n), value)
        # Skip the paired-single register saves. The viewer passes zero as the part offset.
        uc.emu_start(STEP + 0x18, SENT, count=80)
        src, dst = (matrices + indices[key] * 0x30 for key in (25, 36))
        assert calls == [(COPY, src, TRACK), (MULT, src, TRACK + 0x48),
                         (COPY, TRACK, dst)], (slot, calls)
        assert uc.mem_read(obj + 0x252, 1) == bytes([slot])

    return check


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tree", type=Path)
    ap.add_argument("pairs", nargs="+")
    ap.add_argument("--retail", type=Path, default=Path("orig/GYQE01"))
    args = ap.parse_args()
    changes = dict(tuple(map(int, pair.split(":"))) for pair in args.pairs)
    assert all(0 <= key < 54 and 0 <= val < 54 for key, val in changes.items())
    retail = {(slot, detail): indices for slot, detail, indices in layouts(args.retail)}
    check = tracker((args.tree / "sys/main.dol").read_bytes())
    seen = set()
    for slot, detail, indices in layouts(args.tree):
        body = changes.get(slot, slot)
        assert indices == retail[body, detail], (slot, body, detail)
        assert 0xFFFF not in (indices[25], indices[36]), (slot, detail)
        check(slot, indices)
        seen.add((indices[25], indices[36]))
    print(f"PASS {args.tree.name} 162 body layouts, {len(seen)} distinct bone pairs, viewer source and destination matrices")


if __name__ == "__main__":
    main()
