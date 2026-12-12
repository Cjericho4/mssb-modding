"""Compare the Challenge preview's relocated setup switch with retail.

From the repo root run python3 tools/clonemaker/emu/challenge_preview.py OUTPUT_DIR 29:2 34:38
Give the body, not the animation source. Run the setup, hand and event selectors. Stop before the graphics calls.
"""
import argparse
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, ppc_const as R
from charid_rel import ACTOR, SCR, SENT, STACK, boot, reg

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "modding"))
import clone_character as cc


def hand_decisions(uc, text, data):
    """Run the four hand-pair selectors through both loads, plus the two branch tests."""
    pairs = ((20, 26), (60, 61), (60, 61), (74, 75))
    assert struct.unpack(">8H", uc.mem_read(data + 0xF4E8, 16)) == sum(pairs, ())
    def stop_at(u, pc, size, _):
        if pc == stop:
            u.emu_stop()

    def execute(start, end):
        nonlocal stop
        stop = text + end
        uc.emu_start(text + start, SENT, count=64)
        pc = uc.reg_read(R.UC_PPC_REG_PC)
        assert pc == stop, (slot, hex(start), hex(end), hex(pc - text))

    stop = 0
    uc.hook_add(UC_HOOK_CODE, stop_at)
    results = []
    for slot in range(256):
        row = []
        for site, end, outputs in (
                (0xCE68, 0xCF10, (11, 12)), (0xD1C4, 0xD26C, (5, 0)),
                (0x1413C, 0x141E8, (5, 0)), (0x14428, 0x144D4, (5, 0)),
                (0xD07C, 0xD080, ()), (0x17244, 0x1724C, ())):
            # Use the second actor. Poison the hand index to catch missing switch arms.
            for n in (1, 7, 22, 26, 28, 29, 30, 31):
                uc.reg_write(reg(n), SCR)
            uc.reg_write(reg(1), STACK - 0x100)
            uc.reg_write(reg(3), 1 if site in (0x1413C, 0x14428) else ACTOR)
            uc.reg_write(reg(4), 1)
            uc.reg_write(reg(5), ACTOR)
            uc.reg_write(reg(0), 0x40)
            uc.reg_write(reg(27), ACTOR + 0x3F)
            uc.mem_write(ACTOR + 0x40, bytes([slot]))
            uc.mem_write(SCR + 0x2F03, b"\x01")
            uc.reg_write(R.UC_PPC_REG_LR, SENT)
            execute(site, site + 4)
            body = uc.reg_read(reg(0))
            row.append(body)
            if outputs and body in (38, 40, 41, 18):
                execute(site + 4, end)
                pair = tuple(uc.reg_read(reg(n)) for n in outputs)
                assert pair == pairs[(38, 40, 41, 18).index(body)], (hex(site), slot, body, pair)
                row.append(pair)
            elif not outputs:
                # D07C continues the Petey loop. 17244 selects Mario's event file.
                target = (0xD088 if body == 38 else 0xD090) if site == 0xD07C else (
                    0x1725C if body == 0 else 0x1729C)
                uc.reg_write(reg(10), 0)
                execute(site + 4, target)
                row.append(target)
            assert uc.reg_read(R.UC_PPC_REG_LR) == SENT
            assert uc.mem_read(ACTOR + 0x40, 1)[0] == slot
        results.append(tuple(row))
    return results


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
    return decisions, hand_decisions(uc, text, data)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tree", type=Path)
    ap.add_argument("pairs", nargs="+")
    ap.add_argument("--retail", type=Path, default=Path("orig/GYQE01"))
    args = ap.parse_args()
    changes = dict(tuple(map(int, pair.split(":"))) for pair in args.pairs)
    (retail, hands), (patched, actual) = preview(args.retail), preview(args.tree)
    errors = [(i, hex(retail[changes.get(i, i)]), hex(pc))
              for i, pc in enumerate(patched) if pc != retail[changes.get(i, i)]]
    assert not errors, errors
    errors = [(i, changes.get(i, i), hands[changes.get(i, i)], row)
              for i, row in enumerate(actual) if row != hands[changes.get(i, i)]]
    assert not errors, errors[:5]
    print(f"PASS {args.tree.name} Challenge preview, 256 setup decisions, {len(set(retail))} retail targets,"
          " 1,536 hand and event checks")


if __name__ == "__main__":
    main()
