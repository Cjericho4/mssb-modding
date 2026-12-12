"""Compare the Challenge preview's relocated setup switch with retail.

From the repo root run python3 tools/clonemaker/emu/challenge_preview.py OUTPUT_DIR 29:2 34:38
Give the body, not the animation source. Only the dispatch runs, not the graphics calls.
"""
import argparse
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, ppc_const as R
from charid_rel import ACTOR, SENT, boot, reg

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "modding"))
import clone_character as cc


def preview(tree):
    disc = cc.Disc(tree)
    dol = cc.Dol((disc.sys / "main.dol").read_bytes())
    rel = bytes(cc.load_rel(disc, dol, 2))
    assert cc.rel_header(rel)[0] == 1
    uc, sections = boot(bytes(dol.data), rel)
    text, data = sections[1], sections[5]
    assert struct.unpack(">54h", uc.mem_read(data + 0xA978, 108)) == tuple(range(54))
    table = struct.unpack(">48I", uc.mem_read(data + 0xF690, 192))
    targets = {text + 0x146EC, *table}
    assert len(targets) > 5 and all(text + 0x14040 <= pc <= text + 0x146EC for pc in targets)

    def stop(u, pc, size, opaque):
        u.emu_stop()

    for target in targets:
        uc.hook_add(UC_HOOK_CODE, stop, begin=target, end=target)
    decisions = []
    for slot in range(256):
        uc.reg_write(reg(31), ACTOR)
        uc.reg_write(R.UC_PPC_REG_LR, SENT)
        uc.mem_write(ACTOR + 0x252, bytes([slot]))
        uc.emu_start(text + 0x14018, SENT, count=25)
        pc = uc.reg_read(R.UC_PPC_REG_PC)
        assert pc in targets and uc.reg_read(R.UC_PPC_REG_LR) == SENT
        assert uc.mem_read(ACTOR + 0x252, 1)[0] == slot
        decisions.append(pc - text)
    return decisions


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tree", type=Path)
    ap.add_argument("pairs", nargs="+")
    ap.add_argument("--retail", type=Path, default=Path("orig/GYQE01"))
    args = ap.parse_args()
    changes = dict(tuple(map(int, pair.split(":"))) for pair in args.pairs)
    retail, patched = preview(args.retail), preview(args.tree)
    errors = [(i, hex(retail[changes.get(i, i)]), hex(pc))
              for i, pc in enumerate(patched) if pc != retail[changes.get(i, i)]]
    assert not errors, errors
    print(f"PASS {args.tree.name} Challenge preview, 256 setup decisions, {len(set(retail))} retail targets")


if __name__ == "__main__":
    main()
