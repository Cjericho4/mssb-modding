"""Run the Python reference and the Rust core on the same jobs and compare the charID special-case patches byte for byte.
Run from the repository root after building the release core: python3 tools/clonemaker/emu/python_mirror_check.py [DISC]"""
import sys, subprocess, struct, shutil, pathlib
sys.path.insert(0, 'tools/modding')
import clone_character as cc, charid_switches as cs
D = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else 'orig/GYQE01'); PY = sys.executable
retail = (D / 'sys/main.dol').read_bytes(); rd = cc.Dol(retail)
cases = [('default', []), ('dk', ['--source', 'dk', '--slot', '29:blue', '--slot', '1:green']),
         ('peach-donor', ['--source', 'peach', '--slot', '44:green', '--ui', 'donor']),
         ('donor-keep', ['--source', 'dk', '--slot', '29', '--ui', 'donor', '--no-gameplay']),
         ('nostats', ['--source', 'luigi', '--slot', '29', '--no-stats']), ('nogameplay', ['--source', 'yoshi', '--slot', '31', '--no-gameplay']),
         ('release', ['--source', 'petey', '--slot', '34', '--slot', '29']),
         ('goomba', ['--source', 'goomba', '--slot', '29']), ('boo-in-captain', ['--source', 'boo', '--slot', 'luigi'])]
for label, opts in cases:
    outs = {}
    for name, cmd in (('py', [PY, 'tools/modding/clone_character.py']), ('rs', ['tools/clonemaker/core/target/release/mssb-clone'])):
        out = pathlib.Path('.scratch/pyrs-' + name)
        if out.exists(): shutil.rmtree(out)
        p = subprocess.run(cmd + ['--disc', str(D), *opts, '--out', str(out)], capture_output=True, text=True)
        assert p.returncode == 0, (label, name, p.stderr[-500:])
        assert 'character special cases follow the cloned bodies' in p.stdout, (label, name)
        d = cc.Disc(out); dol = cc.Dol((d.sys / 'main.dol').read_bytes()); outs[name] = (dol, bytes(cc.load_rel(d, dol, 1)))
    (pd, pr), (xd, xr) = outs['py'], outs['rs']
    # main.dol: every executable section, and the two hand-mask tables with MODEL_IDS, byte for byte
    n = 0
    for i in range(7):
        off, size = struct.unpack_from('>I', retail, i*4)[0], struct.unpack_from('>I', retail, 0x90 + i*4)[0]
        assert pd.data[off:off+size] == xd.data[off:off+size], (label, 'text section', i)
        n += sum(a != b for a, b in zip(retail[off:off+size], xd.data[off:off+size]))
    for t in (cs.SAME_HAND, cs.OPPOSITE_HAND):
        assert pd.read(t, 136) == xd.read(t, 136), (label, hex(t))
    assert pd.read(cs.FRAMES, 54) == xd.read(cs.FRAMES, 54), (label, "card frames")
    assert n and xd.read(cs.MODEL_IDS, 54) != rd.read(cs.MODEL_IDS, 54)
    # game.rel: header, section table, every site word and the whole appended stub block
    u = lambda b, o: struct.unpack_from('>I', b, o)[0]
    assert len(pr) == len(xr) and pr[:0xd4] == xr[:0xd4], (label, 'rel header')
    assert u(xr, 0x58) == cs.RETAIL_TEXT_SIZE, (label, 'retail .text size')
    at, size = cc.rel_header(xr)[1][cs.STUB_SECTION]
    assert size and pr[at:at + size] == xr[at:at + size], (label, 'stubs')
    if label == 'release':
        for site in (0x0B9B4, 0x69D3C, 0x7335C, 0x144760):
            i = 0xD4 + site
            assert pr[i:i+4] == xr[i:i+4] and xr[i] == 0x48, (label, hex(site))
    star = '--no-stats' not in opts
    for k in range(12):
        s = 0xd4 + cs.CAPTAIN_FIRST + k * cs.CAPTAIN_STEP
        assert pr[s:s+4] == xr[s:s+4] and (xr[s] == 0x48) == star, (label, 'captain', k)
    donor = 'donor' in opts and '--no-gameplay' not in opts
    for site, word, _ in cs.FAMILY_SITES:
        offset = 0xd4 + site
        assert u(pr, offset) == u(xr, offset)
        assert (u(xr, offset) >> 26 == 18 if donor else u(xr, offset) == word), (label, hex(site))
    for site, *_ in cs.SITES:
        assert pr[0xd4+site:0xd4+site+4] == xr[0xd4+site:0xd4+site+4] and xr[0xd4+site] >> 2 == 18, (label, hex(site))
    imp = u(xr, 0x28); assert pr[imp:] == xr[imp:], (label, 'relocations')
    print('PASS python == rust: %-14s %d changed code bytes in main.dol, %d stub bytes in game.rel, captain star %s' % (label, n, size, star), flush=True)
    for name in ('py', 'rs'): shutil.rmtree('.scratch/pyrs-' + name)
