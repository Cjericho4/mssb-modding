"""Character special cases follow the cloned body: mirror of Clone Maker's Rust patches
(tools/clonemaker/core/src/goomba.rs and charid_switches.rs; sites and retail words are documented in
tools/clonemaker/core/README.md).  Retail code special-cases characters by roster ID; a clone keeps its
slot's ID, so these tests are pointed at a slot -> source table.  Every site is checked against its retail
word before anything is written."""
import struct

COUNT = 54
OPPOSITE_HAND, SAME_HAND = 0x800F77A8, 0x800F7720
MODEL_IDS = OPPOSITE_HAND + 56
TRANSLATE, OPPOSITE_LOOKUP, SAME_LOOKUP = 0x80024CC4, 0x80024CA4, 0x80024CE8
OPPOSITE_END, SAME_END = 0x80024CE0, 0x80024D24
RANGE_CHECK = 0x28000035
FADE_STUB, MIRROR_STUB, MIRROR_SITE = 0x80024D08, 0x80024D10, 0x8001FD20
HOOKS = [(0x800114B0, 0x7C040774), (0x8001D358, 0x7C040774), (0x80017C3C, 0x7C000774), (0x80017F50, 0x7C000774),
         (0x8004B818, 0x7C000774), (0x8004BD88, 0x7C000774), (0x8004BB3C, 0x7C000774), (0x8004AD04, 0x7C000774),
         (0x8004AF1C, 0x7C000774), (0x8004AFEC, 0x7C000774), (0x8004B0D8, 0x7C000774)]
# (site, retail word, replacement); 0 = bl TRANSLATE, 1 = bl FADE_STUB, 2 = b MIRROR_STUB
EDITS = [(0x800114B4, 0x3804FFFA, 0x380CFFFA), (0x8001D35C, 0x3804FFFA, 0x380CFFFA),
         (0x8004AC20, 0x88C30252, 0x88030252), (0x8004AC24, 0x7CC00775, 0), (0x8004ACA4, 0x7CC00774, 0x7D806378),
         (0x80052248, 0x881F0252, 1), (0x80052470, 0x881F0252, 1),
         (MIRROR_SITE, 0x7C050774, 2), (0x8001FD24, 0x3805FFF0, 0x380CFFF0)]


def _b(src, dst, link=0):
    return 0x48000000 | ((dst - src) & 0x03FFFFFC) | link


CARD = 0x80064918
FRAMES = 0x80109124


def patch_dol(dol, pairs, ui_source=True):
    """pairs: [(slot, source)].  dol: clone_character.Dol.  Returns True if main.dol changed."""
    models = list(range(COUNT))
    for s, c in pairs:
        models[s] = c
    if models == list(range(COUNT)):
        return False

    def expect(addr, word):
        if dol.u32(addr) != word:
            raise SystemExit("Unrecognized character model logic at 0x%08X." % addr)

    def words(addr, ws):
        dol.write(addr, struct.pack(">%dI" % len(ws), *ws))

    for site, word in HOOKS:
        expect(site, word)
    for site, word, _ in EDITS:
        expect(site, word)
    for site in (OPPOSITE_LOOKUP, SAME_LOOKUP):
        expect(site, 0x88030252)
        expect(site + 4, 0x7C030774)

    def masks(table, fallback):
        out = []
        for m in models:
            addr = dol.u32(table + (m - 14) * 4) if 14 <= m < 48 else fallback
            if not 0x80024CD0 <= addr <= 0x80024D24 or addr % 4:
                raise SystemExit("Unexpected subitem hand-mask switch.")
            ins = dol.u32(addr)
            expect(addr + 4, 0x4E800020)
            value = struct.unpack(">h", struct.pack(">H", ins & 0xFFFF))[0]
            if ins >> 16 != 0x3860 or not -1 <= value <= 2:
                raise SystemExit("Unexpected subitem hand-mask value.")
            out.append(value & 0xFF)
        return bytes(out)

    opposite, same = masks(OPPOSITE_HAND, OPPOSITE_END), masks(SAME_HAND, SAME_END)
    switch = [0x7C600734, 0x28000033, 0x41810044, 0x3C608011, 0x5400103A, 0x38639124, 0x7C03002E, 0x7C0903A6, 0x4E800420]
    frames = {}
    for n in (4, 1, 2, 5, 3, 0):
        frames[CARD + 4 * len(switch)] = n
        switch += [0x38600000 | n, 0x4E800020]
    for i, word in enumerate(switch):
        expect(CARD + i * 4, word)
    try:
        values = [frames[dol.u32(FRAMES + i * 4)] for i in range(52)] + [0, 0]
    except KeyError:
        raise SystemExit("Unrecognized player card frame.")
    splash = [0x80063A14, 0x80063A8C, 0x80063AC0, 0x80063AE0, 0x80063B00, 0x80063B20,
              0x80063B58, 0x80063B78, 0x80063B98, 0x80063BB8, 0x80063BD8]
    for site in splash:
        expect(site, 0x887B0252)
    expect(0x80063E0C, 0x88BB0252)
    dol.write(FRAMES, bytes(values[i] for i in models) if ui_source else bytes(values))
    words(CARD, [0x7C600734, 0x38600000, RANGE_CHECK, 0x4D810020, 0x3C608011, 0x38639124, 0x7C6300AE, 0x4E800020])
    for reg, sites, stub in ((3, splash, CARD + 32), (5, [0x80063E0C], CARD + 56)):
        words(stub, [0x881B0252 | reg << 21, RANGE_CHECK | reg << 16, 0x4D810020, 0x3D80800F | reg << 16,
                     0x880C0000 | reg << 21 | (MODEL_IDS & 0xFFFF), 0x4E800020])
        for site in sites:
            words(site, [_b(site, stub, 1)])
    for site, table, fallback, m in ((OPPOSITE_LOOKUP, OPPOSITE_HAND, OPPOSITE_END, opposite),
                                     (SAME_LOOKUP, SAME_HAND, SAME_END, same)):
        dol.write(table, m)
        words(site, [0x88030252, RANGE_CHECK, 0x41810000 | (fallback - (site + 8)), 0x3C60800F,
                     0x38630000 | (table & 0xFFFF), 0x7C6300AE, 0x7C630774, 0x4E800020])
    dol.write(MODEL_IDS, bytes(models))
    words(TRANSLATE, [RANGE_CHECK, 0x41810010, 0x3D80800F, 0x398C0000 | (MODEL_IDS & 0xFFFF),
                      0x7C0C00AE, 0x7C0C0775, 0x4E800020])
    words(FADE_STUB, [0x881F0252, _b(FADE_STUB + 4, TRANSLATE)])
    words(MIRROR_STUB, [0x7CA802A6, _b(MIRROR_STUB + 4, TRANSLATE, 1), 0x7CA803A6, _b(MIRROR_STUB + 12, MIRROR_SITE + 4)])
    for site, _ in HOOKS:
        words(site, [_b(site, TRANSLATE, 1)])
    for site, _, new in EDITS:
        words(site, [{0: _b(site, TRANSLATE, 1), 1: _b(site, FADE_STUB, 1), 2: _b(site, MIRROR_STUB)}.get(new, new)])
    return True


# game.rel: (section-relative site, retail load, register, scratch register)
RETAIL_TEXT_SIZE = 0x16E3A4
SITES = [(0x6C6D8, 0x88980252, 4, 12), (0x6C730, 0x88780252, 3, 12), (0xE18E8, 0x889F0252, 4, 12),
         (0xE1928, 0x887F0252, 3, 12), (0x6A350, 0x88050252, 0, 12), (0x65264, 0x889C0252, 4, 12),
         (0x654A0, 0x889C0252, 4, 12), (0x8D628, 0xA87F0062, 3, 12), (0x6AAAC, 0xA8030062, 0, 12),
         (0x21B04, 0xA80300E2, 0, 12), (0xE1144, 0x881718D0, 0, 12)]
CAPTAIN_FIRST, CAPTAIN_STEP, CAPTAIN_LOAD = 0x6F2F4, 0x28, 0xAAE30024
CAPTAIN_IDS = [0, 1, 2, 3, 4, 5, 6, 17, 10, 11, 9, 19]


RUNNER_ADD = 0x7C653214
FAMILY_SITES = [(0x70358, 0x1C640006, 4), (0x7212C, 0x1C640006, 4), (0x27568, 0x1C000006, 0),
                (0x6326C, RUNNER_ADD, 3), (0x633A8, 0x1C000006, 0), (0x65648, 0x1C000006, 0),
                (0x240C0, 0x1C030006, 3), (0x2455C, 0x1C030006, 3), (0x23098, 0x1C030006, 3)]


def attachment(id):
    if 33 <= id <= 36:
        return 33
    return id if id in (17, 38) else 0


def patch_rel(rel, pairs, captain_star, donor_ui_gameplay=False):
    """rel: bytearray of the decompressed game.rel, edited in place.  Returns True if it changed."""
    if all(s == c for s, c in pairs):
        return False
    bad = SystemExit("Unrecognized GYQE01 character special-case instructions in game.rel.")
    u32 = lambda o: struct.unpack_from(">I", rel, o)[0]
    table, text_entry = u32(0x10), u32(0x10) + 8
    text_start, text_len = u32(text_entry) & ~1, u32(text_entry + 4)
    imports, import_size = u32(0x28), u32(0x2C)
    if (u32(0) != 3 or u32(0x1C) != 3 or table != 0x4C or u32(0x0C) != 17 or text_start != 0xD4
            or text_len < RETAIL_TEXT_SIZE or text_len % 4 or text_start + text_len > imports
            or imports + import_size > len(rel) or import_size != 16):
        raise bad
    sites = SITES + ([(CAPTAIN_FIRST + k * CAPTAIN_STEP, CAPTAIN_LOAD, 23, 22) for k in range(12)] if captain_star else [])
    relocated = set()
    for k in range(import_size // 8):
        p, sec, off = u32(imports + k * 8 + 4), 0, 0
        while True:
            delta, kind, tsec, _ = struct.unpack_from(">HBBI", rel, p)
            p += 8
            if kind == 203:
                break
            if kind == 202:
                sec, off = tsec, 0
                continue
            off += delta
            if kind != 201 and sec == 1:
                relocated.add(off & ~3)
    for site, load, reg, scratch in sites:
        if u32(text_start + site) != load or site in relocated:
            raise bad
    if captain_star:
        for k, cid in enumerate(CAPTAIN_IDS):
            if u32(text_start + CAPTAIN_FIRST + k * CAPTAIN_STEP + 4) != 0x2C170000 | cid:
                raise bad
    families = FAMILY_SITES if donor_ui_gameplay else []
    for site, op, _ in families:
        if u32(text_start + site) != op or site in relocated:
            raise bad
    extra = bytearray()
    if any(attachment(s) != attachment(c) for s, c in pairs):
        reads = [(0x0B9B4, 0xA8BF017A, 5), (0x69D3C, 0xA803017A, 0),
                 (0x7335C, 0xA804011A, 0), (0x144760, 0xA81B017A, 0)]
        if text_len != RETAIL_TEXT_SIZE or any(u32(text_start + site) != load or site in relocated
                                              for site, load, reg in reads):
            raise bad
        models = dict(pairs)
        extra.extend(models.get(i, i) for i in range(54))
        extra.extend(b"\0\0")
        for site, load, reg in reads:
            entry = text_len + len(extra)
            extra += struct.pack(">8I", load, RANGE_CHECK | reg << 16, 0x41810014, 0x48000005,
                                 0x7D8802A6, 0x398C0000 | ((text_len - entry - 16) & 0xFFFF),
                                 0x7C0C00AE | reg << 21 | reg << 11, _b(entry + 28, site + 4))
            struct.pack_into(">I", rel, text_start + site, _b(site, entry))
        extra += b"\0" * (-len(extra) % 32)
    for site, load, reg, scratch in sites:
        entry = text_len + len(extra)
        extra += struct.pack(">7I", load, RANGE_CHECK | reg << 16, 0x41810010,
                             0x3C000000 | scratch << 21 | MODEL_IDS >> 16,
                             0x38000000 | scratch << 21 | scratch << 16 | MODEL_IDS & 0xFFFF,
                             0x7C0000AE | reg << 21 | scratch << 16 | reg << 11, _b(entry + 24, site + 4))
        struct.pack_into(">I", rel, text_start + site, _b(site, entry))
    for site, op, reg in families:
        entry = text_len + len(extra)
        row = 0x7C656214 if op == RUNNER_ADD else (0x7D836378 if reg == 4 else 0x7D806378)
        extra += struct.pack(">10I", 0x28000035 | reg << 16, 0x4181001C, 0x3D80800F, 0x398C77E0,
                             0x7D8C00AE | reg << 11, 0x1D8C0006, row, _b(entry + 28, site + 4),
                             op, _b(entry + 36, site + 4))
        struct.pack_into(">I", rel, text_start + site, _b(site, entry))
    extra += b"\0" * (-len(extra) % 32)
    growth, end = len(extra), text_start + text_len
    fields = [table + i * 8 for i in range(2, 17) if u32(table + i * 8)] + [imports + 4, imports + 12, 0x24, 0x28, 0x48]
    for f in fields:
        if (u32(f) & ~1 if f < imports else u32(f)) < end:
            raise bad
    for f in fields:
        struct.pack_into(">I", rel, f, u32(f) + growth)
    struct.pack_into(">I", rel, text_entry + 4, text_len + growth)
    rel[end:end] = extra
    return True
