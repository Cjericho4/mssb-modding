"""Exercise the nine hand-loading phases, including a busy queue and reused actor slots.

Run with a finished sys/main.dol as the argument. Intercept transfer and graphics
calls. hand_files.py checks the disc and ARAM requests below this boundary.
"""
from pathlib import Path
import struct
import sys

from unicorn import UC_HOOK_CODE, ppc_const as R
from charid_rel import reg, SCR, STACK, SENT
from hand_files import boot, QUEUE

ENTRY = 0x80012B90
PHASE = 0x803CBC04
ACTOR = SCR + 0x8000
OWNER = 0x8036E548 + 0x140


def word(n):
    return struct.pack(">I", n)


def check(path):
    uc = boot(path.read_bytes())
    requests = []

    def external(u, pc, size, _):
        if ENTRY <= pc < ENTRY + 0xAF0 or pc == SENT:
            return
        lr = u.reg_read(R.UC_PPC_REG_LR)
        assert ENTRY <= lr < ENTRY + 0xAF0, hex(pc)
        if pc == 0x80021CA4:
            requests.append(tuple(u.reg_read(reg(i)) for i in (3, 4, 5)))
        u.reg_write(reg(3), 0)
        u.reg_write(R.UC_PPC_REG_PC, lr)

    uc.hook_add(UC_HOOK_CODE, external)
    uc.mem_write(ACTOR + 8, word(SCR))
    uc.mem_write(0x803C6CF8 + 0x715, b"\x01")

    def step(busy, phase, done=False):
        uc.mem_write(QUEUE + 0x1E8, bytes([busy]))
        for n, value in ((1, STACK - 0x100), (2, 0x803D4400), (13, 0x803D3740), (3, ACTOR)):
            uc.reg_write(reg(n), value)
        uc.reg_write(R.UC_PPC_REG_LR, SENT)
        uc.emu_start(ENTRY, SENT, count=800)
        assert uc.reg_read(R.UC_PPC_REG_PC) == SENT
        assert uc.mem_read(PHASE, 1) == bytes([phase])
        assert uc.reg_read(reg(3)) == int(done)

    for slot in range(54):
        actor = slot % 9
        base = OWNER + actor * 0x27C
        for arm, stance in ((0, 0), (1, 0), (1, 1), (0, 1)):
            uc.mem_write(ACTOR + 0x252, bytes([slot, 0, actor]))
            uc.mem_write(ACTOR + 0x25A, bytes([arm, stance]))
            uc.mem_write(ACTOR + 0x30, word(0))
            for group, parts in enumerate(((2 + arm, 3 - arm), (1, 0), (5, 4))):
                owner = base + group * 0xD4
                step(False, group * 3 + 1)
                assert uc.mem_read(owner + 0xCD, 3) == bytes([arm, stance, slot])
                for i, part in enumerate(parts):
                    block = owner + (part % 2) * 0x64
                    index = actor * 6 + group * 2 + part % 2
                    assert uc.mem_read(block + 0x60, 1) == bytes([index])
                    dest = SCR + 0x1000 + index * 16
                    uc.mem_write(block, word(dest))
                    phase = group * 3 + i + 1
                    requests.clear()
                    step(True, phase)
                    step(False, (phase + 1) % 9, phase == 8)
                    assert requests == [(slot, part, dest)], (slot, phase, requests)
            assert uc.mem_read(ACTOR + 0x30, 4) == word(base)
    print("PASS 216 equipment sequences, 1296 requests")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
