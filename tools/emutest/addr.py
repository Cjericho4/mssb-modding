"""Names -> RAM addresses for scenarios and oracles (GYQE01 main.dol).

Users of mssb-modding have no decomp checkout, so the addresses are a table here, copied from
mssb-dtk `config/GYQE01/symbols.txt`; `verify(<mssb-dtk>)` (and test_emutest.py when the
checkout is next to this repo) checks every entry against that file. A name in a scenario may
carry an offset: "g_hugeAnimStruct+0x2D77". The importer and Clone Maker only rewrite
descriptor rows, so code and data addresses do not move between retail and patched discs.
REL symbols (fn_2_*, fn_3_*) are not used yet: they would need the REL load bases.
"""
import re
from pathlib import Path

SYMBOLS = {
    # name: (address, size) -- from symbols.txt
    "g_hugeAnimStruct": (0x8036E548, 0x3154),
    "inMemRoster": (0x80353BE0, 0xB40),
    "lbl_803C6724": (0x803C6724, 0x5C),        # menus team picks (teams/order)
    "g_d_GameSettings": (0x800E86FC, 0x58),
    "lbl_803CBBCC": (0x803CBBCC, 0x4),         # menu scene object pointer (MenusD08State*)
    "lbl_803C77B8": (0x803C77B8, 0x20),        # pad 0 state after PADRead (buttons, trigger)
    "retraceCount": (0x803CBEEC, 0x4),         # VI retrace counter (vi.c)
    "fn_800A84C4": (0x800A84C4, 0x54),         # VI pre-retrace callback (main loop asleep)
    "fn_80016710": (0x80016710, 0x450),        # menu/minigame preview slot loader (charID, slot)
    "fn_80016344": (0x80016344, 0x3CC),        # cutscene/star slot loader
    "fn_8001758C": (0x8001758C, 0x228),        # slot fill (state, slot, charID, team, player, unk, kind, variant)
    "fn_80017814": (0x80017814, 0x514),        # relocate + build actor
    "fn_80021BBC": (0x80021BBC, 0xE8),         # track-15 bank from ARAM master[432+charID]
    "fn_80012B90": (0x80012B90, 0xAF0),        # bat/glove sub-items (non-practice)
    "fn_8001C234": (0x8001C234, 0x2F4),        # pending animation dispatch (called every frame)
    "OSPanic": (0x8006F860, 0x12C),
    "__OSUnhandledException": (0x8006FBA4, 0x2E8),
    "PADRead": (0x8007E188, 0x300),
}

# Struct offsets the oracles read (EMUTEST_DESIGN.md §3.2; mssb-dtk include/Unknown/gap_8001196C.h,
# include/C3/actor.h, include/C3/anim.h).
HUGE_SLOT_PTRS = 0x2C50     # 13 x Gap8001196CAnim*
HUGE_LOAD_STATE = 0x2D77
SLOT_ANIM_PREV, SLOT_ANIM, SLOT_ANIM_NEXT = 0x60, 0x62, 0x64
SLOT_CHAR_ID, SLOT_KIND, SLOT_VARIANT = 0x252, 0x254, 0x259
ROSTER_STRIDE, ROSTER_CHAR_ID = 0xA0, 0x24

_EXPR = re.compile(r"^\s*([A-Za-z_][A-Za-z0-9_]*)?\s*(?:([+-])\s*(0x[0-9A-Fa-f]+|\d+))?\s*$")


def resolve(value):
    """An int, a hex string, or "name[+off]" -> address."""
    if isinstance(value, int):
        return value
    text = str(value)
    if re.fullmatch(r"\s*0x[0-9A-Fa-f]+\s*", text):
        return int(text, 16)
    m = _EXPR.match(text)
    if not m or not m.group(1):
        raise ValueError("bad address expression %r" % value)
    if m.group(1) not in SYMBOLS:
        raise KeyError("unknown symbol %s (add it to addr.SYMBOLS from symbols.txt)" % m.group(1))
    addr = SYMBOLS[m.group(1)][0]
    if m.group(3):
        off = int(m.group(3), 0)
        addr += off if m.group(2) == "+" else -off
    return addr


def size(name):
    return SYMBOLS[name][1]


def verify(dtk_root):
    """Compare the table with mssb-dtk's symbols.txt; returns a list of mismatches."""
    path = Path(dtk_root) / "config" / "GYQE01" / "symbols.txt"
    found = {}
    for line in path.read_text().splitlines():
        m = re.match(r"(\S+) = \.\w+:0x([0-9A-Fa-f]+);.*?(?:size:0x([0-9A-Fa-f]+))?", line)
        if m:
            found[m.group(1)] = (int(m.group(2), 16), int(m.group(3), 16) if m.group(3) else None)
    bad = []
    for name, (addr, sz) in SYMBOLS.items():
        if name not in found:
            bad.append("%s missing from symbols.txt" % name)
        elif found[name][0] != addr or (found[name][1] is not None and found[name][1] != sz):
            bad.append("%s: table 0x%08X/0x%X, symbols.txt 0x%08X/%s" % (
                name, addr, sz, found[name][0], found[name][1]))
    return bad
