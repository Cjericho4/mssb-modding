"""Compare the retail and cloned DOL hand loaders up to the asynchronous transfers.

Example: python3 tools/clonemaker/emu/hand_files.py OUTPUT_DIR 29:40 34:38
"""
import argparse
import hashlib
from pathlib import Path
import struct

from unicorn import Uc, UC_ARCH_PPC, UC_MODE_PPC32, UC_MODE_BIG_ENDIAN, UC_HOOK_CODE, ppc_const as R
from charid_rel import reg, SENT, STACK, SCR

QUEUE = 0x803716B8
MASTER = 0x800EFD38
DEST = SCR + 0x4000


def boot(dol):
    uc = Uc(UC_ARCH_PPC, UC_MODE_PPC32 | UC_MODE_BIG_ENDIAN)
    uc.mem_map(0x80000000, 0x1800000)
    for pos, address, length in zip(*(struct.unpack_from(">18I", dol, off) for off in (0, 0x48, 0x90))):
        if length:
            uc.mem_write(address, dol[pos:pos + length])

    def stop(u, pc, size, _):
        u.emu_stop()

    for target in (0x80021F2C, 0x800A70DC, SENT):
        uc.hook_add(UC_HOOK_CODE, stop, begin=target, end=target)
    uc.mem_write(SCR, b"".join(struct.pack(">I", i) for i in range(378)))
    return uc


def call(uc, entry, flags, *args):
    uc.mem_write(QUEUE, bytes(0x578))
    uc.mem_write(QUEUE + 0x1D8, struct.pack(">4I", SCR, SCR, SCR, SCR))
    uc.mem_write(QUEUE + 0x1EA, bytes([flags]))
    uc.reg_write(reg(1), STACK)
    uc.reg_write(R.UC_PPC_REG_LR, SENT)
    for i, arg in enumerate(args):
        uc.reg_write(reg(i + 3), arg & 0xFFFFFFFF)
    uc.emu_start(entry, SENT, count=400)
    return uc.reg_read(R.UC_PPC_REG_PC)


def hand(uc, slot, part, aram):
    assert call(uc, 0x80021CA4, 2 if aram else 0, slot, part, DEST) == 0x80021F2C
    assert uc.mem_read(QUEUE + 0x1C8, 3) == b"\x01\x00\x01"
    addr, dest, kind, index, callback, pair = struct.unpack(">6I", uc.mem_read(QUEUE + 0x18, 24))
    assert dest == DEST
    if aram:
        first, second = pair >> 16, pair & 0xFFFF
        assert first // 7 == second // 7 == slot and first == index
        assert kind == 3 and callback == 0x8002244C
        assert addr == MASTER + (54 + first) * 16
        return first % 7, second % 7, uc.mem_read(addr, 16), uc.mem_read(MASTER + (54 + second) * 16, 16)
    assert addr == 0x800F5D98 + (slot * 6 + part) * 16
    assert kind == index == pair == 0 and callback == 0x80022620
    return uc.mem_read(addr, 16)


def pose(uc, slot, aram):
    selector, = struct.unpack(">h", uc.mem_read(0x800EEB18 + 2 * slot, 2))
    pc = call(uc, 0x80021ADC, 8 if aram else 0, selector, DEST)
    if selector == -1:
        assert pc == SENT and uc.reg_read(reg(3)) == 0
        return None
    assert 0 <= selector < 29 and pc == 0x800A70DC
    addr, dest, kind, index = (uc.reg_read(reg(i)) for i in range(3, 7))
    assert dest == DEST
    assert addr == (MASTER + (486 + selector) * 16 if aram else 0x800F71D8 + selector * 16)
    assert (kind, index) == ((3, selector) if aram else (0, 0))
    return selector, uc.mem_read(addr, 16)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("tree", type=Path)
    ap.add_argument("pairs", nargs="+")
    ap.add_argument("--retail", default=Path("orig/GYQE01"), type=Path)
    args = ap.parse_args()
    clean = (args.retail / "sys/main.dol").read_bytes()
    assert hashlib.sha1(clean).hexdigest() == "8a7f951cd701a9db6ed13a0bd59456d7a44b6fbb"
    a, b = boot(clean), boot((args.tree / "sys/main.dol").read_bytes())
    changes = dict(tuple(map(int, pair.split(":"))) for pair in args.pairs)
    for slot in range(54):
        body = changes.get(slot, slot)
        for aram in (False, True):
            for part in range(6):
                assert hand(a, body, part, aram) == hand(b, slot, part, aram), (slot, part, aram)
            assert pose(a, body, aram) == pose(b, slot, aram), (slot, aram)
    print(f"PASS {args.tree.name} 648 hand requests and 108 pose decisions across disc and ARAM")


if __name__ == "__main__":
    main()
