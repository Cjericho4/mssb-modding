"""Compare retail and built GYQE01 fielder effects and player-card frames under Unicorn.

Example from repo root: python3 tools/clonemaker/emu/field_effects.py PATH_TO_EXTRACTED_ISO 29:2 34:38
Use --donor for --ui donor. Only the visibility call is stubbed. No particles are drawn.
"""
import argparse
from pathlib import Path
import struct

from unicorn import Uc, UC_ARCH_PPC, UC_MODE_PPC32, UC_MODE_BIG_ENDIAN, UC_HOOK_CODE
from unicorn import ppc_const as R

from charid_rel import ACTOR, SENT, STACK, MODEL_IDS, reg

# Stop after scale selection or early exit, and after depth selection or the non-Toad branch.
STOPS = (0x80063C04, 0x80064318, 0x80063F20, 0x80064144)


def boot(tree):
    dol = (tree / "sys/main.dol").read_bytes()
    uc = Uc(UC_ARCH_PPC, UC_MODE_PPC32 | UC_MODE_BIG_ENDIAN)
    uc.mem_map(0x80000000, 0x1800000)
    for i in range(18):
        offset, address, size = (struct.unpack_from(">I", dol, section + i * 4)[0] for section in (0, 0x48, 0x90))
        if size:
            uc.mem_write(address, dol[offset:offset + size])
    uc.reg_write(R.UC_PPC_REG_MSR, uc.reg_read(R.UC_PPC_REG_MSR) | 0x2000)
    uc.reg_write(reg(1), STACK)
    uc.reg_write(reg(2), 0x803D4400)
    uc.reg_write(reg(13), 0x803D3740)

    def visible(u, pc, size, data):
        u.reg_write(reg(3), 1)
        u.reg_write(R.UC_PPC_REG_PC, u.reg_read(R.UC_PPC_REG_LR))

    def stop(u, pc, size, data):
        u.emu_stop()

    uc.hook_add(UC_HOOK_CODE, visible, begin=0x800527C4, end=0x800527C4)
    for pc in STOPS:
        uc.hook_add(UC_HOOK_CODE, stop, begin=pc, end=pc)
    return uc


def effects(uc, slot):
    uc.mem_write(ACTOR + 0x252, bytes([slot]))
    uc.reg_write(reg(27), ACTOR)
    uc.reg_write(reg(8), 0x80110000)
    uc.reg_write(reg(0), int.from_bytes(uc.mem_read(0x803CB8C8, 1), "big", signed=True) & 0xFFFFFFFF)
    uc.emu_start(0x80063A14, SENT, count=400)
    pc = uc.reg_read(R.UC_PPC_REG_PC)
    assert pc in STOPS[:2], (slot, hex(pc))
    size = None if pc == STOPS[1] else (uc.reg_read(R.UC_PPC_REG_FPR31), uc.reg_read(R.UC_PPC_REG_FPR30))
    uc.reg_write(reg(31), 0x80108D30)
    uc.emu_start(0x80063E0C, SENT, count=110)
    pc = uc.reg_read(R.UC_PPC_REG_PC)
    assert pc in STOPS[2:], (slot, hex(pc))
    depth = None if pc == STOPS[3] else uc.reg_read(R.UC_PPC_REG_FPR29)
    assert uc.mem_read(ACTOR + 0x252, 1)[0] == slot
    return size, depth


def frame(uc, slot):
    uc.reg_write(reg(3), slot & 0xFFFFFFFF)
    uc.reg_write(R.UC_PPC_REG_LR, SENT)
    uc.emu_start(0x80064918, SENT, count=20)
    assert uc.reg_read(R.UC_PPC_REG_PC) == SENT
    return uc.reg_read(reg(3))


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("built", type=Path)
    ap.add_argument("pairs", nargs="+")
    ap.add_argument("--retail", type=Path, default=Path("orig/GYQE01"))
    ap.add_argument("--donor", action="store_true")
    args = ap.parse_args()
    raw, built = boot(args.retail), boot(args.built)
    changes = dict(tuple(map(int, pair.split(":"))) for pair in args.pairs)
    assert bytes(built.mem_read(MODEL_IDS, 54)) == bytes(changes.get(i, i) for i in range(54))
    standard = [effects(raw, i) for i in range(256)]
    assert len(set(standard)) >= 4
    ids = [*range(256), -1, -32768, 0xFF01, 0x10001]
    icons = {i: frame(raw, i) for i in ids}
    assert set(icons.values()) == set(range(6))
    errors = []
    for i in range(256):
        if effects(built, i) != standard[changes.get(i, i)]:
            errors.append(("splash", i))
    for i in ids:
        slot = i & 0xFFFF
        expected = icons[i if args.donor else changes.get(slot, i)]
        if frame(built, i) != expected:
            errors.append(("card frame", i))
    assert not errors, errors
    print(f"PASS {args.built.name} 256 splash and depth decisions, {len(ids)} player-card frames")


if __name__ == "__main__":
    main()
