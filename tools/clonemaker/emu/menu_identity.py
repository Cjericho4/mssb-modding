"""Check Clone Maker's two menu previews in a finished extracted game (requires Unicorn).

python3 tools/clonemaker/emu/menu_identity.py RETAIL_DIR PATCHED_DIR [SLOT:SOURCE ...]
List only slots that should show a different preview. Omit kept models and donor-UI slots.
"""
import hashlib
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_PPC, UC_MODE_BIG_ENDIAN, UC_MODE_PPC32
from unicorn import ppc_const as ppc

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "modding"))
import clone_character as cc

# menus.rel .text offset, actor pointer, input ID register, hand switch, actor pointer there, left hand
SITES = [(0x181CC, 4, 8, 0x174B0, 28, 25),
         (0x8DAD0, 3, 0, 0x8D6D8, 30, 27),
         (0x8E82C, 4, 0, 0x8D6D8, 30, 27)]
ACTOR, IDS = 0x81000000, 0x81001000


def read(root):
    disc = cc.Disc(root)
    dol = cc.Dol((disc.sys / "main.dol").read_bytes())
    return bytes(cc.load_rel(disc, dol, 0))


def sections(rel):
    mid, secs, streams = cc.rel_header(rel)
    assert mid == 2
    text, size = secs[1]
    data = secs[5][0]
    # The slices below are PC-relative and must execute unchanged at either address.
    ranges = [(site - 4, site + 4) for site, *_ in SITES]
    ranges += [(0x96D94, size), (0x174B0, 0x1754C), (0x8D6D8, 0x8D774)]
    for _, ptr in streams:
        sec, pos = None, 0
        while True:
            delta, kind, target = struct.unpack_from(">HBB", rel, ptr)
            ptr += 8
            if kind == 203:
                break
            if kind == 202:
                sec, pos = target, 0
                continue
            pos += delta
            if sec == 1 and kind != 201:
                assert not any(lo <= pos < hi for lo, hi in ranges), hex(pos)
    rows = [[rel[data + t + i * 16:data + t + i * 16 + 16] for i in range(54)]
            for t in (0x241C, 0x2FA60)]
    return rel[text:text + size], rows


def reg(i):
    return getattr(ppc, f"UC_PPC_REG_{i}")


def run(text, base, expected):
    u = Uc(UC_ARCH_PPC, UC_MODE_PPC32 | UC_MODE_BIG_ENDIAN)
    u.mem_map(base, (len(text) + 4095) & ~4095)
    u.mem_write(base, text)
    u.mem_map(ACTOR, 8192)
    u.mem_write(IDS, bytes(range(256)))
    for site, dst, src, hands, actor, left in SITES:
        for slot in range(256):
            # Execute the retail byte load, the actor store and any branch it takes.
            if site == 0x181CC:
                u.reg_write(reg(8), IDS + slot - 0x18)
            elif site == 0x8DAD0:
                u.reg_write(reg(4), IDS)
                u.reg_write(reg(5), slot)
            else:
                u.reg_write(reg(26), IDS)
                u.reg_write(reg(0), slot)
            u.reg_write(reg(dst), ACTOR)
            u.reg_write(ppc.UC_PPC_REG_CR, 0x12345678)
            u.reg_write(ppc.UC_PPC_REG_CTR, 9)
            u.mem_write(ACTOR, b"\xA5" * 0x27C)
            u.emu_start(base + site - 4, base + site + 4, count=16)
            assert u.reg_read(ppc.UC_PPC_REG_PC) == base + site + 4
            assert u.reg_read(ppc.UC_PPC_REG_CR) == 0x12345678
            assert u.reg_read(ppc.UC_PPC_REG_CTR) == 9
            assert u.reg_read(reg(src)) == slot and u.reg_read(reg(dst)) == ACTOR
            want = expected.get(slot, slot)
            state = bytearray(b"\xA5" * 0x27C)
            state[0x252] = want
            got = u.mem_read(ACTOR, len(state))
            assert got == state, (hex(site), slot, "preview", want, "actor", got[0x252])

            # Run the game's hand selection up to the first attachment call setup.
            u.reg_write(reg(actor), ACTOR)
            u.emu_start(base + hands, base + hands + 0x9C, count=48)
            assert u.reg_read(ppc.UC_PPC_REG_PC) == base + hands + 0x9C
            pair = u.reg_read(reg(left)), u.reg_read(reg(left - 1))
            assert pair == {38: (2, 3), 18: (4, 5), 40: (6, 7), 41: (6, 7)}.get(want, (1, 0)), (
                hex(hands), slot, want, pair)


def check(retail, patched, expected):
    original = read(retail)
    assert hashlib.sha1(original).hexdigest() == "ae9bdc7539687948695e55e5287eab8d899ce46a"
    clean, stock = sections(original)
    text, models = sections(read(patched))
    for i in range(54):
        source = expected.get(i, i)
        assert models[0][i] == stock[0][source], ("menu_char_a", i, source)
        row = 21 if i in expected and source == 22 else source
        assert models[1][i] == stock[1][row], ("menu_char_c", i, row)
    for base in (0x80500000, 0x80D80000):
        run(text, base, expected)
    restored = bytearray(text[:len(clean)])
    if expected:
        for site, *_ in SITES:
            restored[site:site + 4] = clean[site:site + 4]
    else:
        assert text == clean
    assert restored == clean, "unexpected change to the stock menu code"
    print("PASS menu preview IDs and hands, 3 stores x 256 byte values x 2 load addresses", expected)


if __name__ == "__main__":
    pairs = [arg.split(":") for arg in sys.argv[3:]]
    check(sys.argv[1], sys.argv[2], {cc.parse_char(a): cc.parse_char(b) for a, b in pairs})
