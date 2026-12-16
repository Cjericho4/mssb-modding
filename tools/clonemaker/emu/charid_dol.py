"""Differential check of the charID translation hooks: patched DOL with _252 = S against retail DOL with _252 = C.
usage: PYTHONPATH=<unicorn 2.1 for PowerPC> charid_dol.py RETAIL_main.dol PATCHED_main.dol   (any Clone Maker output)."""
import struct, sys, random, hashlib
from unicorn import UC_HOOK_MEM_UNMAPPED, Uc, UC_ARCH_PPC, UC_MODE_PPC32, UC_MODE_BIG_ENDIAN, UC_HOOK_CODE, UC_HOOK_MEM_WRITE
from unicorn import ppc_const as R
retail = open(sys.argv[1], 'rb').read(); patched = open(sys.argv[2], 'rb').read()
assert hashlib.sha1(retail).hexdigest() == '8a7f951cd701a9db6ed13a0bd59456d7a44b6fbb'
MODEL_IDS = 0x800f77e0; HELP = (0x80024ca4, 0x80024d2c); SENT = 0x81700000; STACK = 0x81600000
ACTOR = 0x81200000; SCR = 0x81300000; HUGE = 0x8036E548
def reg(n): return getattr(R, f'UC_PPC_REG_{n}')
def boot(dol, table=None):
    w = lambda o: struct.unpack_from('>I', dol, o)[0]
    u = Uc(UC_ARCH_PPC, UC_MODE_PPC32 | UC_MODE_BIG_ENDIAN)
    u.mem_map(0x80000000, 0x1800000); u.mem_map(0, 0x100000)
    for i in range(18):
        if w(0x90 + i*4): u.mem_write(w(0x48 + i*4), dol[w(i*4):w(i*4) + w(0x90 + i*4)])
    if table: u.mem_write(MODEL_IDS, bytes(table))
    u.mem_write(STACK - 0x8000, struct.pack('>I', SENT) * 0x4000)
    return u
def run(u, pc, fn, regs, actor, stop=None, extra=()):
    """fn = (start, end) of the function. Returns the trace of outside calls, writes and the result."""
    u.mem_write(ACTOR, actor)
    for a, b in extra: u.mem_write(a, b)
    for n in range(3, 32): u.reg_write(reg(n), SCR + n * 0x1000)
    u.reg_write(reg(1), STACK - 0x1000); u.reg_write(reg(2), 0x803D4400); u.reg_write(reg(13), 0x803D3740)
    u.reg_write(reg(0), 0); u.reg_write(reg(12), 0xDEAD0000)
    for n, v in regs.items(): u.reg_write(reg(n), v)
    u.reg_write(R.UC_PPC_REG_LR, SENT); u.reg_write(R.UC_PPC_REG_MSR, u.reg_read(R.UC_PPC_REG_MSR) | 0x2000)
    trace = []; steps = [0]
    def code(u, addr, size, _):
        steps[0] += 1
        if addr == SENT or addr == stop or steps[0] > 20000:
            if steps[0] > 20000: trace.append(('runaway',))
            u.emu_stop(); return
        if not (fn[0] <= addr < fn[1] or HELP[0] <= addr < HELP[1]):
            trace.append(('call', addr, u.reg_read(reg(3)), u.reg_read(reg(4))))
            u.reg_write(reg(3), 0); u.reg_write(R.UC_PPC_REG_PC, u.reg_read(R.UC_PPC_REG_LR))
    def write(u, access, addr, size, value, _):
        if not (STACK - 0x8000 <= addr < STACK): trace.append(('w', addr, size, value & (1 << size*8) - 1))
    def unmapped(u, access, addr, size, value, _):   # wild pointers from the random actor read zeros
        u.mem_map(addr & ~0xFFF, 0x2000); return True
    h1 = u.hook_add(UC_HOOK_CODE, code); h2 = u.hook_add(UC_HOOK_MEM_WRITE, write); u.hook_add(UC_HOOK_MEM_UNMAPPED, unmapped)
    try: u.emu_start(pc, 0xFFFFFFFC, count=30000)
    except Exception as e: trace.append(('exc', str(e), u.reg_read(R.UC_PPC_REG_PC)))
    u.hook_del(h1); u.hook_del(h2)
    trace.append(('ret', u.reg_read(reg(3)) if stop is None else None, u.reg_read(R.UC_PPC_REG_PC)))
    return trace
def actor_bytes(seed, cid):
    rnd = random.Random(seed)
    b = bytearray(rnd.randrange(256) for _ in range(0x400)) if seed else bytearray(0x400)
    if seed == 2: struct.pack_into('>h', b, 0x62, rnd.choice([0x69, 0x70, 0x74, -1]))
    b[0x252] = cid & 0xFF; b[0x255] = seed % 13; b[0x254] = seed % 20
    return bytes(b)
ptr = [(HUGE + 0x2C50 + 4*5, struct.pack('>I', ACTOR))]
#        name          pc          (start, end)               regs                      stop        extra
CASES = [
 ('fn_80011468 frame', 0x8001149C, (0x80011468, 0x80011570), {3: ACTOR},               0x80011544, ()),
 ('fn_8001D2D4 frame', 0x8001D344, (0x8001D2D4, 0x8001D600), {3: ACTOR},               0x8001D3EC, ()),
 ('fn_80017814 setup', 0x80017C38, (0x80017814, 0x80017D28), {27: ACTOR},              None, ()),
 ('fn_80017DBC setup', 0x80017F4C, (0x80017DBC, 0x80018030), {30: ACTOR},              None, ()),
 ('fn_8004B7F4',       0x8004B7F4, (0x8004B7F4, 0x8004BAEC), {3: ACTOR},               None, ()),
 ('fn_8004BAEC',       0x8004BAEC, (0x8004BAEC, 0x8004BD6C), {3: ACTOR},               None, ()),
 ('fn_8004BD6C',       0x8004BD6C, (0x8004BD6C, 0x8004BEB0), {3: ACTOR, 4: 1},         None, ()),
 ('fn_8004ACF4 t=.4',  0x8004ACF4, (0x8004ACF4, 0x8004AD54), {3: ACTOR, 'FPR1': 0.4},  None, ()),
 ('fn_8004ACF4 t=.6',  0x8004ACF4, (0x8004ACF4, 0x8004AD54), {3: ACTOR, 'FPR1': 0.6},  None, ()),
 ('fn_8004AC00 t=.5',  0x8004AC00, (0x8004AC00, 0x8004ACC4), {3: ACTOR, 'FPR1': 0.5},  None, ()),
 ('fn_8004AC00 t=.3',  0x8004AC00, (0x8004AC00, 0x8004ACC4), {3: ACTOR, 'FPR1': 0.3},  None, ()),
 ('fn_8004AE18',       0x8004AE18, (0x8004AE18, 0x8004AFA8), {3: 5},                   None, ptr),
 ('fn_8004AFA8',       0x8004AFA8, (0x8004AFA8, 0x8004B1B8), {3: 5},                   None, ptr),
 ('fn_800521B0 row',   0x80052248, (0x800521B0, 0x8005240C), {31: ACTOR},              None, ()),
 ('fn_8005240C row',   0x80052470, (0x8005240C, 0x80052634), {31: ACTOR},              None, ()),
 ('fn_8001FC4C',       0x8001FC4C, (0x8001FC4C, 0x8001FDD4), {3: ACTOR},               None, ()),
]
def go(dol, table, case, seed, cid):
    name, pc, fn, regs, stop, extra = case
    u = boot(dol, table)
    fregs = {}
    r = dict(regs)
    if 'FPR1' in r:
        v = r.pop('FPR1'); u.reg_write(R.UC_PPC_REG_FPR1, struct.unpack('>Q', struct.pack('>d', v))[0])
    return run(u, pc, fn, r, actor_bytes(seed, cid), stop, extra)
S = 5; total = 0
job = list(boot(patched).mem_read(MODEL_IDS, 54)); slots = {s for s, c in enumerate(job) if s != c}
print('job table:', {s: job[s] for s in sorted(slots)})
ids = list(range(54)) + [54, 0x7F, 0x80, 0xFF]
for case in CASES:
    seen = set(); n = 0
    for seed in range(4):
        base = {c: go(retail, None, case, seed, c) for c in ids}
        assert not any(t[0] in ('exc', 'runaway') for tr in base.values() for t in tr), (case[0], [t for tr in base.values() for t in tr if t[0] in ('exc','runaway')][:3])
        seen |= {repr(v) for v in base.values()}
        for c in range(54):                      # slot S holds a clone of c (a source is never a clone slot)
            if c in slots: continue
            table = list(job); table[S] = c
            assert go(patched, table, case, seed, S) == base[c], (case[0], seed, 'clone of', c)
            n += 1
        for x in ids:                            # the job's own clones; everyone else and the sentinels keep retail behaviour
            want = base[job[x]] if x < 54 else base[x]
            assert go(patched, job, case, seed, x) == want, (case[0], seed, 'job id', x); n += 1
    total += n
    print('PASS %-18s %4d comparisons, %2d distinct retail behaviours' % (case[0], n, len(seen)), flush=True)
# hand masks: the patched DOL's own table (a real job), both hands
tab = list(boot(patched).mem_read(MODEL_IDS, 54)); n = 0
for hand in (0, 1):
    for seed in range(1, 6):
        for s in ids:
            def mk(c):
                b = bytearray(actor_bytes(seed, c)); b[0x274] = 1; b[0x254] = 9 + seed % 3; b[0x25a] = hand if seed % 2 else 1 - hand
                return bytes(b)
            c = tab[s] if s < 54 else s
            a = run(boot(retail), 0x80024C6C, (0x80024C6C, 0x80024D2C), {3: ACTOR, 4: hand}, mk(c))
            b = run(boot(patched), 0x80024C6C, (0x80024C6C, 0x80024D2C), {3: ACTOR, 4: hand}, mk(s))
            assert a == b, ('hand', hand, seed, s, c, a, b); n += 1
print('PASS fn_80024C6C hand masks %d comparisons; job table: %s' % (n, {s: c for s, c in enumerate(tab) if s != c}))
print('ALL PASS', total + n)
