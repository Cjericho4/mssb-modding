"""Differential check of the game.rel charID stubs: patched DOL+REL with ID = S against retail DOL+REL with ID = C.
usage: emu_rel.py RETAIL.dol RETAIL_game.rel PATCHED.dol PATCHED_game.rel   (game.rel decompressed)"""
import struct, sys, random, hashlib
from unicorn import Uc, UC_ARCH_PPC, UC_MODE_PPC32, UC_MODE_BIG_ENDIAN, UC_HOOK_CODE, UC_HOOK_MEM_WRITE, UC_HOOK_MEM_UNMAPPED
from unicorn import ppc_const as R
MODEL_IDS = 0x800f77e0; SENT = 0x81700000; STACK = 0x81600000; ACTOR = 0x81200000; SCR = 0x81300000
RELBASE = 0x80C00000; BSS = 0x80F00000
def reg(n): return getattr(R, f'UC_PPC_REG_{n}')
def link(u, rel):
    """Load a REL at RELBASE and apply every relocation (OSLink). Returns section addresses."""
    w = lambda o: struct.unpack_from('>I', rel, o)[0]
    u.mem_write(RELBASE, rel)
    secs = []; bss = BSS
    for i in range(w(0x0c)):
        off, size = w(w(0x10) + i*8), w(w(0x10) + i*8 + 4)
        if off: secs.append(RELBASE + (off & ~1))
        elif size: secs.append(bss); bss += (size + 31) & ~31
        else: secs.append(0)
    for k in range(w(0x2c) // 8):
        mod, p = w(w(0x28) + k*8), w(w(0x28) + k*8 + 4)
        sec = 0; at = 0
        while True:
            delta, kind, tsec, addend = struct.unpack_from('>HBBI', rel, p); p += 8
            if kind == 203: break
            if kind == 202: sec, at = tsec, secs[tsec]; continue
            at += delta
            if kind == 201: continue
            sym = addend if mod == 0 else secs[tsec] + addend
            if not secs[sec]: continue
            old = struct.unpack('>I', u.mem_read(at & ~3, 4))[0] if kind in (10, 2) else None
            if kind == 1: u.mem_write(at, struct.pack('>I', sym))
            elif kind == 4: u.mem_write(at, struct.pack('>H', sym & 0xffff))
            elif kind == 5: u.mem_write(at, struct.pack('>H', sym >> 16))
            elif kind == 6: u.mem_write(at, struct.pack('>H', (sym + 0x8000) >> 16 & 0xffff))
            elif kind == 10: u.mem_write(at, struct.pack('>I', old & 0xfc000003 | (sym - at) & 0x03fffffc))
            else: raise SystemExit('relocation kind %d' % kind)
    return secs
def boot(dol, rel, table=None, seed=0):
    w = lambda o: struct.unpack_from('>I', dol, o)[0]
    u = Uc(UC_ARCH_PPC, UC_MODE_PPC32 | UC_MODE_BIG_ENDIAN)
    u.mem_map(0x80000000, 0x1800000); u.mem_map(0, 0x100000)
    for i in range(18):
        if w(0x90 + i*4): u.mem_write(w(0x48 + i*4), dol[w(i*4):w(i*4) + w(0x90 + i*4)])
    if table: u.mem_write(MODEL_IDS, bytes(table))
    if seed:   # random game state in the REL's bss and the DOL's g_Batter .. g_Runners area
        rnd = random.Random(seed)
        u.mem_write(BSS, bytes(rnd.randrange(4) for _ in range(0x40000)))
    secs = link(u, rel)
    u.mem_write(STACK - 0x8000, struct.pack('>I', SENT) * 0x4000)
    return u, secs
def run(u, text, textlen, pc, regs, mem, stops=(), ret=0, ctr=None, keep=()):
    for a, b in mem: u.mem_write(a, b)
    for n in range(3, 32): u.reg_write(reg(n), SCR + n * 0x1000)
    u.reg_write(reg(1), STACK - 0x1000); u.reg_write(reg(2), 0x803D4400); u.reg_write(reg(13), 0x803D3740)
    u.reg_write(reg(0), 0); u.reg_write(reg(12), 0xDEAD0000)
    for n, v in regs.items(): u.reg_write(reg(n), v)
    if ctr: u.reg_write(R.UC_PPC_REG_CTR, ctr)
    u.reg_write(R.UC_PPC_REG_LR, SENT); u.reg_write(R.UC_PPC_REG_MSR, u.reg_read(R.UC_PPC_REG_MSR) | 0x2000)
    trace = []; steps = [0]; stops = {text + s for s in stops}
    def code(u, addr, size, _):
        steps[0] += 1
        if addr == SENT or addr in stops or steps[0] > 20000:
            if steps[0] > 20000: trace.append(('runaway',))
            u.emu_stop(); return
        if not (text <= addr < text + textlen):       # a call into the DOL
            trace.append(('call', addr, u.reg_read(reg(3)), u.reg_read(reg(4))))
            u.reg_write(reg(3), ret); u.reg_write(R.UC_PPC_REG_PC, u.reg_read(R.UC_PPC_REG_LR))
    def write(u, access, addr, size, value, _):
        if not (STACK - 0x8000 <= addr < STACK): trace.append(('w', addr, size, value & (1 << size*8) - 1))
    def unmapped(u, access, addr, size, value, _):
        u.mem_map(addr & ~0xFFF, 0x2000); return True
    u.hook_add(UC_HOOK_CODE, code); u.hook_add(UC_HOOK_MEM_WRITE, write); u.hook_add(UC_HOOK_MEM_UNMAPPED, unmapped)
    try: u.emu_start(pc, 0xFFFFFFFC, count=30000)
    except Exception as e: trace.append(('exc', str(e)))
    trace.append(('end', u.reg_read(R.UC_PPC_REG_PC) - text, tuple(u.reg_read(reg(n)) for n in keep)))
    return trace
def actor(seed, cid, off, fmt):
    rnd = random.Random(seed)
    b = bytearray(rnd.randrange(256) for _ in range(0x400)) if seed else bytearray(0x400)
    struct.pack_into(fmt, b, off, cid)
    return bytes(b)
def batter_addr(u, text):   # fn_3_6AA98: lis r3, g_Batter@ha ... addi r3, r3, g_Batter@l
    hi = struct.unpack('>I', u.mem_read(text + 0x6AAA0, 4))[0] & 0xffff
    lo = struct.unpack('>h', u.mem_read(text + 0x6AAAA, 2))[0]
    return (hi << 16) + lo
bought = lambda seed: {n: random.Random(seed * 7 + n).randrange(2) for n in (9, 10, 11, 12, 24, 25, 26, 27, 28, 29, 30, 31)}
#  name, start (None = function entry given), regs, where the ID lives, stops, ret values, extra
CASES = [
 ('Visual runner stage', 0x21B04, lambda s: {3: ACTOR}, ('actor', 0xE2, '>h'), (0x21BC8,), (0,), {}),
 ('Visual winner depth', 0xE1144, lambda s: {23: ACTOR}, ('winner', 0x18D0, 'B'), (0xE11B0,), (0,), {}),
 ('B1 fn_3_6C4D0 hit by pitch', 0x6C6D8, lambda s: {24: ACTOR, 23: 0}, ('actor', 0x252, 'B'), (0x6C73C, 0x6C828), (0, 1), {}),
 ('B1 fn_3_E1478 Toy Field',    0xE18E8, lambda s: {31: ACTOR},        ('actor', 0x252, 'B'), (0xE1930,),         (0, 1), {}),
 ('B1 fn_3_6A300 marker',       0x6A350, lambda s: {5: ACTOR},         ('actor', 0x252, 'B'), (),                 (0,), {}),
 ('B3 fn_3_64BDC wind-up',      0x65264, lambda s: {28: ACTOR, 30: 1 + s % 2, 29: 7, 27: 1}, ('actor', 0x252, 'B'), (), (0,), {}),
 ('B3 fn_3_64BDC minigame',     0x654A0, lambda s: {28: ACTOR, 29: 7, 27: 1},  ('actor', 0x252, 'B'), (), (0,), {}),
 ('B5 fn_3_8CD74 contact sound',0x8D628, lambda s: {31: ACTOR},        ('actor', 0x62, '>h'), (),                 (0,), {}),
 ('B6 fn_3_6AA98 batter effect',0x6AA98, lambda s: {},                 ('batter', 0x62, '>h'), (),                (0,), {}),
 ('B2 fn_3_6EF1C captain star', 0x6F2F4, lambda s: {3: ACTOR, **bought(s)}, ('actor', 0x24, '>h'), (),            (0,), {'ctr': 1, 'keep': (4, 5, 6, 7, 8, 9, 10, 11, 12)}),
]
def go(dol, rel, table, case, seed, cid, ret):
    name, pc, regs, (where, off, fmt), stops, _, extra = case
    u, secs = boot(dol, rel, table, seed)
    text = secs[1]; stubs, size = struct.unpack_from('>II', rel, 0x4C + 7 * 8)   # the patched module's code ends in section 7
    textlen = (stubs & ~1) + size - 0xD4 if size else struct.unpack_from('>I', rel, 0x58)[0]
    if fmt == 'B': cid &= 0xff
    elif cid > 0x7fff: cid -= 0x10000
    initial = regs(seed)
    if where == 'winner':
        initial[30] = secs[5] + 0x18EC4  # resultsFielderRowOffsets
        mem = [(ACTOR + off, struct.pack(fmt, cid))]
    elif where == 'actor': mem = [(ACTOR, actor(seed, cid, off, fmt))]
    else:   # g_Batter.charID, and lbl_3_common_bss_32220._A = 3 so that a batter who is not skipped reaches fn_3_C07A0
        hi = struct.unpack('>I', u.mem_read(text + 0x6AACC, 4))[0] & 0xffff; lo = struct.unpack('>h', u.mem_read(text + 0x6AAD2, 2))[0]
        mem = [(batter_addr(u, text) + off, struct.pack(fmt, cid)), ((hi << 16) + lo + 0xA, b'\x03')]
    return run(u, text, textlen, text + pc, initial, mem, stops, ret, **extra)


if __name__ == "__main__":
    rdol, rrel, pdol, prel = [open(p, 'rb').read() for p in sys.argv[1:5]]
    assert hashlib.sha1(rdol).hexdigest() == '8a7f951cd701a9db6ed13a0bd59456d7a44b6fbb'
    u, _ = boot(pdol, prel); job = list(u.mem_read(MODEL_IDS, 54)); slots = {s for s, c in enumerate(job) if s != c}
    print('job table:', {s: job[s] for s in sorted(slots)})
    S = 5; total = 0
    ids = list(range(54)) + [54, 0x7F, 0x80, 0xFF]
    ONLY = sys.argv[5] if len(sys.argv) > 5 else ''
    for case in CASES:
        if ONLY not in case[0]: continue
        seen = set(); n = 0
        for seed in range(1 if case[0].startswith('Visual ') else 4):
            for ret in case[5]:
                base = {c: go(rdol, rrel, None, case, seed, c, ret) for c in ids}
                bad = [t for tr in base.values() for t in tr if t[0] in ('exc', 'runaway')]
                assert not bad, (case[0], bad[:3])
                seen |= {repr(v) for v in base.values()}
                for c in range(54):
                    if c in slots: continue
                    table = list(job); table[S] = c
                    got = go(pdol, prel, table, case, seed, S, ret)
                    assert got == base[c], (case[0], seed, 'clone of', c, got, base[c]); n += 1
                for x in ids:
                    want = base[job[x]] if x < 54 else base[x]
                    got = go(pdol, prel, job, case, seed, x, ret)
                    assert got == want, (case[0], seed, 'job id', x, got, want); n += 1
        if case[0].startswith('Visual '):
            assert len(seen) == 2, (case[0], seen)
        total += n
        print('PASS %-30s %4d comparisons, %2d distinct retail behaviours' % (case[0], n, len(seen)), flush=True)
    print('ALL PASS', total)
