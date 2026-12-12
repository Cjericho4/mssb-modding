"""Check Practice bank selection in a finished Clone Maker folder with a changed voice bank.

Run from the repo root with the same Python/Unicorn setup as charid_rel.py.
Example: python tools/clonemaker/emu/practice_voices.py path/to/clone-output
"""
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, ppc_const as R
from charid_rel import boot, reg, STACK, SENT

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "modding"))
import clone_character as cc

# The selector asks these two routines to change voice banks. Emulate up to
# their boundaries, then run the DOL bank resolver on the actual arguments.
RELEASE = 0x90AB0
REQUEST = 0x90B14
SELECT = 0xB3CD4


def check(path):
    disc = cc.Disc(Path(path))
    raw = (disc.sys / "main.dol").read_bytes()
    dol = cc.Dol(raw)
    rel = bytes(cc.load_rel(disc, dol, 1))
    cpu, sections = boot(raw, rel)
    text = sections[1]
    calls = []

    def address(hi, lo):
        high = int.from_bytes(cpu.mem_read(text + hi + 2, 2), "big")
        low = int.from_bytes(cpu.mem_read(text + lo + 2, 2), "big", signed=True)
        return (high << 16) + low

    practice = address(0xB3CDC, 0xB3CEC)
    minigame = address(0xB3D60, 0xB3D64)

    def intercept(cpu, pc, size, data):
        arg = cpu.reg_read(reg(3))
        if pc == text + REQUEST:
            assert cpu.reg_read(reg(4)) == 0xFFFFFFFF
        calls.append((pc - text, arg))
        cpu.reg_write(reg(3), 1)
        cpu.reg_write(R.UC_PPC_REG_PC, cpu.reg_read(R.UC_PPC_REG_LR))

    for target in (text + RELEASE, text + REQUEST):
        cpu.hook_add(UC_HOOK_CODE, intercept, begin=target, end=target)

    def invoke(pc):
        cpu.reg_write(reg(1), STACK)
        cpu.reg_write(R.UC_PPC_REG_LR, SENT)
        cpu.emu_start(pc, SENT, count=1000)
        assert cpu.reg_read(R.UC_PPC_REG_PC) == SENT
        return cpu.reg_read(reg(3))

    def bank(slot):
        cpu.reg_write(reg(3), slot)
        return invoke(0x800698F8)

    def select(slot, first, second, side=0):
        calls.clear()
        cpu.mem_write(practice + 0x1D9, b"\0")
        cpu.mem_write(practice + 0x193, b"\x04")  # Free Play
        cpu.mem_write(practice + 0x24, struct.pack(">I", side))
        cpu.mem_write(practice + 0x15A, struct.pack(">hh", first, second))
        cpu.mem_write(minigame + 0x19E8 + side * 9, bytes([slot]))
        assert invoke(text + SELECT) == 1
        cached = struct.unpack(">hhhh", cpu.mem_read(practice + 0x15A, 8))
        return cached, [(action, bank(arg)) for action, arg in calls]

    rows = [dol.u8(0x800E8558 + slot * 6 + 2) for slot in range(54)]
    assert [bank(slot) for slot in range(54)] == rows, "Use a source-UI build"
    assert any(rows[dol.u8(0x800E8558 + i * 6 + 1)] != rows[i] for i in range(54)), (
        "Use a cross-family clone in a colour slot, such as DK in Blue Toad's slot"
    )
    assert select(0, -1, -1) == ((-1, -1, -1, -1), [])  # Mario is preloaded.
    for slot in range(1, 54):
        cached, events = select(slot, -1, -1)
        assert events == [(REQUEST, rows[slot])], (slot, events, rows[slot])
        assert cached == (slot, -1, slot, -1), (slot, cached)
        first = next(x for x in range(1, 54) if rows[x] != rows[slot])
        assert select(slot, first, -1, 1) == ((first, slot, slot, -1), events)
        assert select(slot, first, slot) == ((first, slot, -1, -1), [])
        for prior in range(1, 54):
            cached, events = select(slot, first, prior, 1)
            if rows[prior] == rows[slot]:
                assert cached == (first, prior, -1, -1) and not events
            else:
                assert cached == (first, slot, slot, -1)
                assert events == [(RELEASE, rows[prior]), (REQUEST, rows[slot])], (slot, prior, events)
    print("PASS Practice voice selection: preloaded Mario, 53 playable choices, both sides, 2,809 bank transitions")


if __name__ == "__main__":
    check(sys.argv[1])
