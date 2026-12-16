"""Check the body-dependent family lookups in a finished GYQE01 folder.

Run from the repository root with Unicorn. Use --donor for Donor UI and
--no-gameplay when that option was passed to the patcher.
"""
import argparse
from pathlib import Path
import sys

from unicorn import ppc_const as R
from charid_rel import boot, reg, MODEL_IDS, STACK

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "modding"))
import clone_character as cc

FAMILY = 0x800E8558
# Offset, instruction after the row load, ID register, table register, result.
LOOKUPS = (
    (0x70358, 0x70364, 4, 5, 3),
    (0x7212C, 0x72138, 4, 5, 3),
    (0x27568, 0x27574, 0, 3, 0),
    (0x6326C, 0x63274, 3, 5, 3),
    (0x633A8, 0x633B4, 0, 3, 0),
    (0x65648, 0x65654, 0, 3, 0),
    (0x240C0, 0x240CC, 3, 5, 0),
    (0x2455C, 0x24568, 3, 4, 0),
    (0x23098, 0x230A4, 3, 4, 0),
)


def check(args):
    disc = cc.Disc(args.folder)
    raw = (disc.sys / "main.dol").read_bytes()
    dol = cc.Dol(raw)
    cpu, sections = boot(raw, bytes(cc.load_rel(disc, dol, 1)))
    text = sections[1]
    retail = cc.Dol((args.disc / "sys/main.dol").read_bytes())
    rows = [retail.u8(FAMILY + i * 6 + 2) for i in range(54)]
    slots = cpu.mem_read(MODEL_IDS, 54)
    assert any(i != s for i, s in enumerate(slots)) and max(slots) < 54
    patched = args.donor and not args.no_gameplay

    for start, end, player, table, result in LOOKUPS:
        for slot, source in enumerate(slots):
            cpu.reg_write(reg(player), slot)
            cpu.reg_write(reg(table), FAMILY)
            cpu.reg_write(reg(6), slot * 6)
            cpu.reg_write(reg(12), 0xDEADBEEF)
            cpu.emu_start(text + start, text + end, count=20)
            assert cpu.reg_read(R.UC_PPC_REG_PC) == text + end
            want = rows[slot if args.donor and args.no_gameplay else source]
            got = cpu.reg_read(reg(result))
            assert got == want, (hex(start), slot, source, got, want)
            if player != result:
                assert cpu.reg_read(reg(player)) == slot, (hex(start), "lost slot")
            if start == 0x6326C:
                assert cpu.reg_read(reg(6)) == slot * 6, "lost slide timing offset"
        for sentinel in (54, 255, 0xFFFFFFFF):
            cpu.reg_write(reg(player), sentinel)
            cpu.reg_write(reg(table), FAMILY)
            cpu.reg_write(reg(6), sentinel * 6 & 0xFFFFFFFF)
            cpu.emu_start(text + start, text + start + 4, count=20)
            want = sentinel * 6 + (FAMILY if start == 0x6326C else 0)
            assert cpu.reg_read(reg(result)) == want & 0xFFFFFFFF, (hex(start), sentinel)
        branch = cpu.mem_read(text + start, 1)[0] >> 2 == 18
        assert branch == patched, (hex(start), branch, patched)
    print("PASS family lookups", len(LOOKUPS), "sites × 54 slots and 3 sentinels")

    # Both copies compare z and both sides of the batter. Stop at the
    # instruction that consumes the hit flag, before writing to game state.
    cpu.reg_write(R.UC_PPC_REG_MSR, cpu.reg_read(R.UC_PPC_REG_MSR) | 0x2000)
    bounds = sections[5] + 0x76FC
    for entry, end, z_reg in [(0x70358, 0x703CC, 9), (0x7212C, 0x721A0, 7)]:
        for slot, source in enumerate(slots):
            index = rows[slot if args.donor and args.no_gameplay else source]
            depth, right, left = cpu.mem_read(bounds + index * 3, 3)
            for x, z, hit in [(0, -1, 0), (0, depth, 1), (0, depth + 1, 0),
                              (right, 0, 1), (right + 1, 0, 0), (-left, 0, 1), (-left - 1, 0, 0)]:
                for n, value in [(0, 0), (1, STACK), (4, slot), (5, FAMILY), (6, bounds), (8, x), (z_reg, z)]:
                    cpu.reg_write(reg(n), value & 0xFFFFFFFF)
                cpu.emu_start(text + entry, text + end, count=60)
                assert cpu.reg_read(R.UC_PPC_REG_PC) == text + end
                assert cpu.reg_read(reg(0)) == hit, (hex(entry), slot, x, z, hit)
    print("PASS hit-by-pitch limits in both the standalone handler and the live pitch loop")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--disc", type=Path, default=Path("orig/GYQE01"))
    parser.add_argument("--donor", action="store_true")
    parser.add_argument("--no-gameplay", action="store_true")
    check(parser.parse_args())
