#!/usr/bin/env python3
"""Local byte-for-byte checks against Clone Maker's Python reference (stdlib only).

All generated files live in a TemporaryDirectory under .scratch and are removed even on
failure. No original game data is printed. CI can use --synthetic without retail inputs.
"""
import argparse
import os
import random
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MOD = ROOT / "tools/modding"
CORE = ROOT / "tools/clonemaker/core"
RAM_ISOS = False
SKIP_PASSED = set()
sys.path.insert(0, str(MOD))


def run(cmd):
    proc = subprocess.run([str(x) for x in cmd], stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, text=True)
    if proc.returncode:
        raise RuntimeError("command failed (%d): %s\n%s%s" %
                           (proc.returncode, " ".join(map(str, cmd)), proc.stdout, proc.stderr))
    return proc.stdout


def first_difference(a, b):
    """Return the first different byte (including a differing length), or None."""
    offset = 0
    with open(a, "rb") as fa, open(b, "rb") as fb:
        while True:
            aa, bb = fa.read(1 << 20), fb.read(1 << 20)
            if aa != bb:
                return offset + next((i for i, (x, y) in enumerate(zip(aa, bb)) if x != y),
                                     min(len(aa), len(bb)))
            if not aa:
                return None
            offset += len(aa)


def describe(path, offset, disc):
    import clone_character as cc
    dol = cc.Dol((disc / "sys/main.dol").read_bytes())
    if str(path).endswith("main.dol"):
        for name, addr, count in (("subfiles", cc.ADDR_SUBFILES, 54 * 19),
                                  ("master", cc.ADDR_MASTER, 516)):
            base = dol.off(addr, count * 16)
            if base <= offset < base + count * 16:
                return "%s descriptor %d" % (name, (offset - base) // 16)
    if str(path).endswith("ZZZZ.dat"):
        for c in range(54):
            for t in (0, 1):
                d = dol.desc(cc.ADDR_SUBFILES, c * 19 + t)
                if d[2] <= offset < d[2] + d[3]:
                    return "%s track %d compressed resource" % (cc.CHAR_NAMES[c], t)
    if str(path).endswith("aaaa.dat"):
        for i,a in enumerate(cc.ADDR_REL_DESCS):
            d=dol.desc(a,0)
            if d[2]<=offset<d[2]+d[3]:
                return "%s compressed resource" % cc.REL_NAMES[i]
    return "resource outside known descriptor ranges"


def compare_files(a, b, disc=None):
    off = first_difference(a, b)
    if off is not None:
        detail = describe(a, off, disc) if disc else "binary payload"
        if str(a).endswith(".gpc"):
            import clone_character as cc
            g=cc.Gpc(Path(a).read_bytes())
            for t in g.textures:
                if t["data"]<=off<t["data"]+t["size"] or t["tlut"]<=off<t["tlut"]+2*t["colours"]:
                    detail="texture %d (format %d)" % (t["index"],t["fmt"])
                    break
        if str(a).endswith(".iso"):
            import struct
            import clone_character as cc
            with open(a,"rb") as f:
                boot=f.read(0x440)
                fst_off,fst_size=struct.unpack_from(">II",boot,0x424)
                f.seek(fst_off)
                fst=f.read(fst_size)
            for e,p in cc.fst_paths(fst):
                if e["offset"]<=off<e["offset"]+e["size"]:
                    detail="%s + 0x%X" % (p,off-e["offset"])
                    break
        raise AssertionError("%s: first differing offset 0x%X (%s)" % (a, off, detail))


def compare_trees(a, b):
    aa = {p.relative_to(a) for p in a.rglob("*") if p.is_file()}
    bb = {p.relative_to(b) for p in b.rglob("*") if p.is_file()}
    if aa != bb:
        raise AssertionError("output file sets differ: %s" % sorted(aa ^ bb))
    for p in sorted(aa):
        compare_files(a / p, b / p, a)


# --- #29 voice: the intended differences from the frozen Python reference --------------------
SOUND_GROUPS = 0x800EF508   # lbl_800EF508: sound.N descriptors; voice bank of unique index u = row 5 + u
VOICE_BASE = 0x8168         # game.rel .data: u16 SFX base per charID
CHARSIZE = 0x800E8300       # main.dol charSizeMultipliers: 54 x 2 f32 model scale (#38)
FIELDING = [(0x79B4, 0x10), (0x7F10, 2)]  # game.rel .data, scaled by CHARSIZE (#38)


def voice_plan(disc, opts):
    """What the Rust core changes on purpose compared with the reference for these CLI options:
    the clone rows of game.rel 0x8168 always hold the source's SFX base, and with --ui donor each
    donor family's voice bank (other than the source's) is merged with the source's sounds."""
    import clone_character as cc
    def value(flag, default):
        return opts[opts.index(flag) + 1] if flag in opts else default
    source = cc.parse_char(value("--source", "mario"))
    slots = [cc.parse_char(opts[i + 1].split(":")[0]) for i, x in enumerate(opts) if x == "--slot"] or [29, 30, 31, 32]
    dol = cc.Dol((Path(disc) / "sys/main.dol").read_bytes())
    unique = lambda ch: dol.u8(cc.ADDR_FAMILY + ch * 6 + 2)
    rows = {}
    if value("--ui", "source") == "donor":
        for s in slots:
            if unique(s) != unique(source):
                rows.setdefault(5 + unique(s), []).append(s)
    return {"source": source, "slots": slots, "rows": rows, "no_gameplay": "--no-gameplay" in opts,
            "sources": [source],
            "minigame_voices": value("--ui", "source") == "source" and any(unique(s) != unique(source) for s in slots),
            **dict(zip(("colour_word", "box_entries"), colour_word_plan(disc, dol, opts, value))),
            "menu_models": value("--ui", "source") == "source", **menus_rel_layout(disc, dol)}


# --- #19 select-screen 3D models: with --ui source the core points each donor's menu_char_a row
# (menus .data+0x241C, 54 x 16-byte descriptors read by fn_2_18148) at the source's row; the
# reference leaves the table alone. menus.rel is then always re-packed with --ui source.
# The second per-character model table (menus .data+0x2FA60, read by fn_2_8E6A4) gets the same
# rows; a Red Pianta source uses row 21 (retail row 22 names Red Paratroopa's file).
MENU_MODELS_A = 0x241C
MENU_MODELS_C = 0x2FA60
# Store address, load from the preview ID map, store of the translated byte.
PREVIEW_STORES = [(0x181CC, 0x7D8C40AE, 0x99840252),
                  (0x8DAD0, 0x7D8C00AE, 0x99830252),
                  (0x8E82C, 0x7D8C00AE, 0x99840252)]
PREVIEW_GROWTH = (256 + len(PREVIEW_STORES) * 24 + 31) & ~31


def preview_pairs(plan):
    if not plan["menu_models"]:
        return {}
    return {s: plan["source"] for s in plan["slots"] if (s, plan["source"]) != (1, 38)}


def add_preview_stores(rel, pairs):
    """Expand the reference module. Check every byte, including both OSLink streams."""
    import struct
    import clone_character as cc
    if not pairs:
        return
    module, sections, _ = cc.rel_header(rel)
    start, size = sections[1]
    assert (module, start, size) == (2, 0xD4, 0x96D94)
    put = lambda off, value: struct.pack_into(">I", rel, off, value)
    jump = lambda delta: 0x48000000 | (delta & 0x03FFFFFC)
    extra = bytearray(pairs.get(i, i) for i in range(256))
    for site, read, store in PREVIEW_STORES:
        entry = size + len(extra)
        put(start + site, jump(entry - site))
        extra.extend(struct.pack(">6I", 0x48000005, 0x7D8802A6, 0x398C0000 | ((size - entry - 4) & 0xFFFF),
                                 read, store, jump(site + 4 - entry - 20)))
    append_preview_code(rel, extra, PREVIEW_GROWTH)


def append_preview_code(rel, extra, growth):
    import struct
    import clone_character as cc
    _, sections, imports = cc.rel_header(rel)
    start, size = sections[1]
    u32 = lambda off: struct.unpack_from(">I", rel, off)[0]
    put = lambda off, value: struct.pack_into(">I", rel, off, value)
    assert growth == (len(extra) + 31) & ~31
    fields = [0x24, 0x28, 0x48, 0x58]
    fields += [0x4C + i * 8 for i, (off, _) in enumerate(sections) if i > 1 and off]
    fields += [u32(0x28) + i * 8 + 4 for i in range(len(imports))]
    for field in fields:
        put(field, u32(field) + growth)
    rel[start + size:start + size] = extra.ljust(growth, b"\0")


def add_challenge_switch(rel):
    import struct
    import clone_character as cc
    module, sections, _ = cc.rel_header(rel)
    start, size = sections[1]
    assert (module, start, size) == (1, 0xD4, 0x29C5C)
    code = bytearray()
    sites = [(0x14018, 0x881F0252), (0xCE68, 0x88030040), (0xD07C, 0x7C0300AE),
             (0xD1C4, 0x88030040), (0x1413C, 0x7C1B18AE), (0x14428, 0x7C1B18AE),
             (0x17244, 0x88050040)]
    for site, load in sites:
        entry = size + len(code)
        assert struct.unpack_from(">I", rel, start + site)[0] == load
        struct.pack_into(">I", rel, start + site, 0x48000000 | (entry - site))
        code.extend(struct.pack(">7I", load, 0x28000035, 0x41810010, 0x3D80800F, 0x398C77E0,
                                0x7C0C00AE, 0x48000000 | ((site + 4 - entry - 24) & 0x03FFFFFC)))
    append_preview_code(rel, code, 224)


def menu_preview_checks(cli, work, disc):
    """Compare only the menu module and its log with the single-source reference."""
    import clone_character as cc

    def menu(out):
        game = cc.Disc(out)
        return cc.load_rel(game, cc.Dol((game.sys / "main.dol").read_bytes()), 0)

    def menu_lines(log):
        return [line for line in log.splitlines() if line.startswith("menus.rel: ")]

    cases = [
        ("kept", ["--source", "petey", "--slot", "luigi"]),
        ("kept-and-copied", ["--source", "petey", "--slot", "luigi", "--slot", "dk", "--slot", "29:red"]),
        ("donor", ["--source", "goomba", "--slot", "29", "--ui", "donor"]),
        ("reverse", ["--source", "dk", "--slot", "petey", "--slot", "goomba"]),
        ("pianta", ["--source", "22", "--slot", "29:blue"]),
        ("plain-box", ["--source", "monty", "--slot", "29:green", "--colour-word", "none"]),
    ]
    for label, opts in cases:
        with tempfile.TemporaryDirectory(dir=work) as tmp:
            a, b = Path(tmp) / "reference", Path(tmp) / "core"
            args = ["--disc", disc, *opts, "--out"]
            expected = run([sys.executable, MOD / "clone_character.py", *args, a])
            actual = run([cli, *args, b])
            plan = voice_plan(disc, opts)
            check_colour_word(menu(a), menu(b), plan, label)
            want = menu_lines(colour_word_log(expected, plan))
            got = menu_lines(menus_rel_size_masked(actual))
            assert got == want, (label, "menus.rel log", got, want)
        print("PASS menu preview", label, flush=True)


def menus_rel_layout(disc, dol):
    import clone_character as cc
    rel = bytearray(cc.load_rel(cc.Disc(disc), dol, 0))
    _, secs, _ = cc.rel_header(rel)
    off = dol.desc(cc.ADDR_REL_DESCS[0], 0)[2]
    ends = sorted(dol.desc(x, 0)[2] for x in cc.ADDR_REL_DESCS) + [(Path(disc) / "files/aaaa.dat").stat().st_size]
    return {"models_table": secs[5][0] + MENU_MODELS_A, "models_c_table": secs[5][0] + MENU_MODELS_C, "menus_rel_at": off, "menus_rel_room": min(e for e in ends if e > off) - off}


# --- #19 name box: the intended difference in menus.rel ------------------------------------------
# The reference's default (--colour-word none) points every donor's fn_2_74F40 jump-table entry at
# the plain-box case; the core's default (clone) gives each colour-variant donor the box of the
# preset nearest its recolour hue (the donor's own without a hue) and only writes entries that
# change. --colour-word none/donor and --ui donor are byte-identical to the reference.
BOX_LABEL = {"red": 1, "orange": 1, "yellow": 3, "green": 4, "cyan": 2, "blue": 2, "purple": 5, "pink": 5}
BOX_NAME = ["plain", "red", "blue", "yellow", "green", "purple", "black"]


def colour_word_plan(disc, dol, opts, value):
    """None (reference behaviour), or {colour-variant donor charID: name-box label} for the core's
    default, in --slot order, plus the retail jump-table entry offsets."""
    import clone_character as cc
    if value("--ui", "source") != "source" or value("--colour-word", "clone") != "clone":
        return None, {}
    specs = [opts[i + 1] for i, x in enumerate(opts) if x == "--slot"]
    clones = [cc.parse_slot_spec(x) for x in specs] or [
        (29, cc.Recolour("hue=blue")), (30, cc.Recolour("hue=green")),
        (31, cc.Recolour("hue=purple")), (32, cc.Recolour("hue=yellow"))]
    labels = {}
    for s, rc in clones:
        if dol.u8(cc.ADDR_FAMILY + s * 6) == 0:
            continue
        labels[s] = cc.MENUS_COLOUR_LABEL.get(s, 0)
        if rc.hue is not None:
            dist = lambda h: abs((rc.hue - h + 0.5) % 1.0 - 0.5)
            labels[s] = BOX_LABEL[min(cc.COLOUR_PRESETS, key=lambda k: dist(cc.COLOUR_PRESETS[k]))]
    od = cc.Disc(disc)
    entries = cc.colour_word_entries(bytearray(cc.load_rel(od, cc.Dol((od.sys / "main.dol").read_bytes()), 0)))
    return labels, entries


def colour_word_log(text, plan):
    """The reference's log turned into the core's (#19): its 'colour word: label 0' part of the
    menus.rel line replaced by the core's name-box part (or dropped), the core's 3D model part
    added (a menus.rel line is created before the first game.rel line when the reference has
    none), the core's '<donors> keep(s) the donor's name-box colour' line added before the first
    clone line. The packed size of menus.rel is masked on both sides (menus_rel_size_masked);
    its bytes are checked by check_colour_word."""
    import re
    import clone_character as cc
    shift = PREVIEW_GROWTH if preview_pairs(plan) else 0
    labels = plan["colour_word"]
    changed = {} if labels is None else {s: l for s, l in labels.items() if l != cc.MENUS_COLOUR_LABEL.get(s, 0)}
    kept = [] if labels is None else [cc.CHAR_NAMES[s] for s in labels if s not in changed]
    colour = []
    if changed:
        colour = ["colour word: %s (relocation addends at %s)" % (
            ", ".join("%s name box %s (label %d)" % (cc.CHAR_NAMES[s], BOX_NAME[l], l) for s, l in changed.items()),
            ", ".join("0x%X" % (plan["box_entries"][s] + 4 + shift) for s in changed))]
    models = []
    if plan["menu_models"]:
        slots = list(preview_pairs(plan))
        if slots:
            models.append("3D select models (menu_char_a) of %s := %s's (rows at %s)" % (
                ", ".join(cc.CHAR_NAMES[s] for s in slots), cc.CHAR_NAMES[plan["source"]],
                ", ".join("0x%X" % (plan["models_table"] + shift + s * 16) for s in slots)))
        if len(slots) != len(plan["slots"]):
            models.append("3D select model of Luigi kept: Petey's select model cannot be used in Luigi's captain slot")
        if slots:
            models.append("second menu models (menu_char_c) of %s := %s's (rows at %s)" % (
                ", ".join(cc.CHAR_NAMES[s] for s in slots), cc.CHAR_NAMES[plan["source"]],
                ", ".join("0x%X" % (plan["models_c_table"] + shift + s * 16) for s in slots)))
    repack = "re-packed in place at aaaa.dat+0x%08X (N B, room %d B)" % (plan["menus_rel_at"], plan["menus_rel_room"])
    out = []
    seen = False
    for line in menus_rel_size_masked(text).splitlines(True):
        if line.startswith("clone -> slot ") and kept:
            out.append("ui: colour word: %s keep%s the donor's name-box colour\n" % (", ".join(kept), "s" if len(kept) == 1 else ""))
            kept = []
        if line.startswith("game.rel: ") and not seen and (colour or models):
            out.append("menus.rel: %s\n" % "; ".join(colour + models + [repack]))
            seen = True
        if line.startswith("menus.rel: "):
            seen = True
            parts = line[len("menus.rel: "):].rstrip("\n").split("; ")
            if labels is not None:
                parts = [p for p in parts if not re.match(r"colour word: label 0 for charIDs ", p)]
            elif parts[0].startswith("colour word: "):
                moved = re.sub(r"0x[0-9A-F]+", lambda m: "0x%X" % (int(m[0], 16) + shift), parts[0])
                colour, parts = [moved], parts[1:]
            parts = colour + models + parts
            if len(parts) == 1:
                continue
            line = "menus.rel: " + "; ".join(parts) + "\n"
        out.append(line)
    return "".join(out)


RUST_ONLY_LOG = ("challenge.rel: ", "Verified the finished game's ")


def rust_only_log_dropped(text):
    """The core's Challenge preview rows (challenge_catalog.rs) and its check of the finished disc
    (asset_verification.rs) have no counterpart in the reference, so their log lines are dropped;
    the challenge.rel bytes are compared separately (compare_rust_tree)."""
    return "".join(line for line in text.splitlines(True) if not line.startswith(RUST_ONLY_LOG))


def menus_rel_size_masked(text):
    import re
    return re.sub(r"^(menus\.rel: .*re-packed in place at aaaa\.dat\+0x[0-9A-F]+ \()\d+ B", r"\1N B", text, flags=re.M)


def game_rel_size_masked(text):
    """The core also changes voice and handedness code in game.rel (check_roster_identity), so its
    packed size differs by a few bytes. clone_case compares the unpacked modules."""
    import re
    return re.sub(r"^(game\.rel: .*re-packed in place at aaaa\.dat\+0x[0-9A-F]+ \()\d+ B", r"\1N B", text, flags=re.M)


OLD_COLOUR_HELP = """  --colour-word {none,donor}
                        with --ui source: the colour word shown before a
                        clone's name on the roster screen; none (default: the
                        clone is the source, e.g. no 'Purple') or donor (keep
                        e.g. 'Purple')
"""
NEW_COLOUR_HELP = """  --colour-word {clone,donor,none}
                        with --ui source: the coloured box behind a clone's
                        name on the roster screen (colour variants only);
                        clone (default: the colour nearest the clone's
                        recolour, e.g. purple for hue=purple), donor (keep the
                        donor's, e.g. Purple Toad's) or none (the plain box)
"""


def colour_word_help(text):
    """The reference's usage/help with the core's --colour-word choices and help, and Python 3.9's
    heading for the options (newer versions print "options:")."""
    return text.replace("\noptions:\n", "\noptional arguments:\n").replace("[--colour-word {none,donor}]", "[--colour-word {clone,donor,none}]").replace(OLD_COLOUR_HELP, NEW_COLOUR_HELP)


def check_colour_word(ma, mb, plan, label):
    """Account for the name boxes, both model tables and each preview ID store."""
    import struct
    import clone_character as cc
    expected = bytearray(ma)
    for s, l in (plan["colour_word"] or {}).items():
        struct.pack_into(">I", expected, plan["box_entries"][s] + 4, cc.MENUS_COLOUR_CASE[l])
    pairs = preview_pairs(plan)
    for s, c in pairs.items():
        for t, model in ((plan["models_table"], c), (plan["models_c_table"], 21 if c == 22 else c)):
            target, source = t + s * 16, t + model * 16
            expected[target:target + 16] = ma[source:source + 16]
    add_preview_stores(expected, pairs)
    assert bytes(expected) == bytes(mb), label + ": menus.rel differs outside the planned name boxes, previews and identity code"


def voice_changes(plan):
    # every clone now differs on purpose: the model scale row (#38) is always copied
    return True


def chunked_equal(a, b, allowed, label):
    """Files a (reference) and b equal except inside `allowed` [start, end) ranges; the shorter
    one counts as zero-padded (the appended ZZZZ.dat tail)."""
    step = 1 << 22
    with open(a, "rb") as fa, open(b, "rb") as fb:
        off = 0
        while True:
            x, y = fa.read(step), fb.read(step)
            if not x and not y:
                return
            n = max(len(x), len(y))
            x, y = bytearray(x.ljust(n, b"\0")), bytearray(y.ljust(n, b"\0"))
            for s, e in allowed:
                s, e = max(s - off, 0), min(e - off, n)
                if s < e:
                    x[s:e] = y[s:e] = bytes(e - s)
            if x != y:
                k = next(i for i in range(n) if x[i] != y[i])
                raise AssertionError("%s: unexpected difference at 0x%X" % (label, off + k))
            off += n


def check_voice_group(merged, donor, sources, label):
    """Independent check with tools/datamap/sound.py: every FX of the donor and of each source
    resolves in the merged bank to the same FX entry, macro steps and samples (data, ADPCM
    coefficients, rate, length, loop); same group id; FX table sorted (dataGetFX bsearch)."""
    sys.path.insert(0, str(ROOT / "tools/datamap"))
    import sound as sd
    m = sd.Group(merged)
    assert len(m.groups) == 1 and m.groups[0]["id"] == sd.Group(donor).groups[0]["id"], label + ": group id"
    ids = [f["id"] for f in m.groups[0]["fx"]]
    assert ids == sorted(set(ids)), label + ": FX table not sorted/unique"
    want = set()
    for raw, base in [(donor, None)] + sources:
        o = sd.Group(raw)
        if base is not None:
            have = {f["id"] for f in o.groups[0]["fx"]}
            assert all(base + k in have for k in range(13)), label + ": source lines"
        for _, fx, smp in o.fx_table():
            want.add(fx["id"])
            mf = next(f for f in m.groups[0]["fx"] if f["id"] == fx["id"])
            assert mf == fx, (label, "FX 0x%X entry" % fx["id"])
            assert m.object_samples(fx["macro"]) == smp, (label, "FX 0x%X samples" % fx["id"])
            assert m.macro_steps(fx["macro"]) == o.macro_steps(fx["macro"]), (label, "FX 0x%X macro" % fx["id"])
            for sid in smp:
                a, b = m.sample(sid), o.sample(sid)
                assert (a.data[:a.byte_size()], a.adpcm, a.info, a.length_word, a.loop_start, a.loop_length) == \
                       (b.data[:b.byte_size()], b.adpcm, b.info, b.length_word, b.loop_start, b.loop_length), (label, "sample 0x%X" % sid)
        for key in ("macros", "samples", "curves", "keymaps", "layers"):
            assert set(o.groups[0][key]) <= set(m.groups[0][key]), (label, key)
    assert set(ids) == want, label + ": FX that no input has"


def check_roster_identity(reference, result, plan, label):
    """Check the instructions before relocation, then allow only those exact words to differ from Python."""
    import hashlib
    import struct
    import clone_character as cc
    text = cc.rel_header(reference)[1][1][0]
    assert text == cc.rel_header(bytearray(result))[1][1][0]
    if plan["minigame_voices"]:
        # Fingerprints of the retail and native-tested loader/cleanup words in game.rel.
        regions = [(0x90d08, 0x90d10), (0x90d14, 0x90d50), (0x90d54, 0x90d60),
                   (0x90d78, 0x90d7c), (0x90e50, 0x90ea8), (0x90eac, 0x90eb0),
                   (0x90eb8, 0x90ebc), (0x90ecc, 0x90ed0)]
        def fingerprint(rel):
            return hashlib.sha256(b"".join(rel[text+a:text+b] for a, b in regions)).hexdigest()
        assert fingerprint(reference) == "450b5f3e6080b8ae5b548c192924fa82b10621e1be15d6226cb5fae4a193b992", label
        assert fingerprint(result) == "310957e9cf281e4c28575834bca5a21f1ce80d11ba9bc08008659f02fb7f7f04", label
        for a, b in regions:
            reference[text+a:text+b] = result[text+a:text+b]
        # Practice releases the cached participant in r7 and saves the new ID from r29.
        for site, load, move in [(0xB3E78, 0x7C7A00AE, 0x7CE33B78), (0xB3E84, 0x7C1A00AE, 0x7FA0EB78),
                                 (0xB3EA8, 0x88030001, 0x7FA0EB78), (0xB3EC4, 0x88030001, 0x7FA0EB78),
                                 (0xB3EDC, 0x88030001, 0x7FA0EB78)]:
            assert struct.unpack_from(">I", reference, text + site)[0] == load, (label, hex(site))
            assert struct.unpack_from(">I", result, text + site)[0] == move, (label, hex(site))
            struct.pack_into(">I", reference, text + site, move)
    if set(range(33, 37)).intersection([*plan["sources"], *plan["slots"]]):
        mask = sum(1 << (i-33) for i in range(33, 37) if i not in plan["slots"])
        # Three unrolled copies use different roster offsets. The second and third also
        # have an intervening pointer increment that must remain byte-identical.
        for load, row, test in [(0x6bdf0, 0x24, 0x6bdf4), (0x6be10, 0xc4, 0x6be18), (0x6be34, 0xc4, 0x6be3c)]:
            struct.pack_into(">I", reference, text+load, 0xa8660000 | row)
            struct.pack_into(">5I", reference, text+test, 0x3803ffdf, 0x38600000 | mask,
                             0x7c600430, 0x70000001, 0x4182000c)


def check_voice_tree(a, b, disc, plan, label):
    """The Rust tree b equals the reference tree a except the intended #29 voice changes."""
    import struct
    import clone_character as cc
    pa, pb = cc.Disc(a), cc.Disc(b)
    da = cc.Dol((pa.sys / "main.dol").read_bytes())
    db = cc.Dol((pb.sys / "main.dol").read_bytes())
    rows = plan["rows"]
    # game.rel (0x8168 and #38 fielding rows); challenge.rel (the core's Challenge preview rows,
    # check_challenge_catalog, and the voice rows' descriptor copies)
    rel_changed = [True, True]
    # main.dol: only the merged rows' sound descriptors and the re-packed RELs' descriptors
    allowed = [(da.off(SOUND_GROUPS + r * 16, 16), da.off(SOUND_GROUPS + r * 16, 16) + 16) for r in rows]
    allowed += [(da.off(cc.ADDR_REL_DESCS[1 + i], 16), da.off(cc.ADDR_REL_DESCS[1 + i], 16) + 16)
                for i in range(2) if rel_changed[i]]
    if plan["colour_word"] is not None or plan["menu_models"]:  # #19: menus.rel re-packed by one side only
        allowed.append((da.off(cc.ADDR_REL_DESCS[0], 16), da.off(cc.ADDR_REL_DESCS[0], 16) + 16))
    # #38: the clone rows of charSizeMultipliers hold the source's scale
    src_size = da.data[da.off(CHARSIZE + plan["source"] * 8, 8):][:8]
    for s in plan["slots"]:
        o = da.off(CHARSIZE + s * 8, 8)
        assert db.data[o:o + 8] == src_size, (label, "charSizeMultipliers slot", s)
        allowed.append((o, o + 8))
    assert len(da.data) == len(db.data), label + ": main.dol size"
    chunked_equal(pa.sys / "main.dol", pb.sys / "main.dol", allowed, label + " main.dol")
    # aaaa.dat: byte-identical outside the re-packed RELs; inside them, the expanded RELs differ
    # only at the clone rows of 0x8168 (game.rel) and at the merged rows' descriptor copies
    ends = sorted(da.desc(x, 0)[2] for x in cc.ADDR_REL_DESCS) + [(pa.files / "aaaa.dat").stat().st_size]
    allowed = []
    for i in range(2):
        if rel_changed[i]:
            off = da.desc(cc.ADDR_REL_DESCS[1 + i], 0)[2]
            allowed.append((off, min(e for e in ends if e > off)))
            assert db.desc(cc.ADDR_REL_DESCS[1 + i], 0)[2] == off, label + ": REL moved"
    if plan["colour_word"] is not None or plan["menu_models"]:
        off = da.desc(cc.ADDR_REL_DESCS[0], 0)[2]
        allowed.append((off, min(e for e in ends if e > off)))
        assert db.desc(cc.ADDR_REL_DESCS[0], 0)[2] == off, label + ": menus.rel moved"
    chunked_equal(pa.files / "aaaa.dat", pb.files / "aaaa.dat", allowed, label + " aaaa.dat")
    check_colour_word(cc.load_rel(pa, da, 0), cc.load_rel(pb, db, 0), plan, label)
    ga, gb = cc.load_rel(pa, da, 1), cc.load_rel(pb, db, 1)
    # .data located on the clean game.rel (its signature rows may be clone rows now)
    od = cc.Disc(disc)
    clean_rel = cc.load_rel(od, cc.Dol((od.sys / "main.dol").read_bytes()), 1)
    base, _ = cc.rel_data_section(bytearray(clean_rel))
    assert cc.rel_header(ga)[1] == cc.rel_header(gb)[1], (label, "game.rel section offsets or sizes")
    src_base = struct.unpack_from(">H", gb, base + VOICE_BASE + plan["source"] * 2)[0]
    for s in plan["slots"]:
        assert struct.unpack_from(">H", gb, base + VOICE_BASE + s * 2)[0] == src_base, (label, "0x8168 slot", s)
    ga = bytearray(ga)
    for s in plan["slots"]:
        ga[base + VOICE_BASE + s * 2:base + VOICE_BASE + s * 2 + 2] = gb[base + VOICE_BASE + s * 2:base + VOICE_BASE + s * 2 + 2]
    if not plan["no_gameplay"]:
        for off, rs in FIELDING:
            src = ga[base + off + plan["source"] * rs:][:rs]
            for s in plan["slots"]:
                o = base + off + s * rs
                assert gb[o:o + rs] == src, (label, "game.rel 0x%X slot" % off, s)
                ga[o:o + rs] = src
    check_roster_identity(ga, gb, plan, label)
    assert bytes(ga) == bytes(gb), label + ": game.rel differs outside the expected voice, fielding and handedness patches"
    ca, cb = bytearray(cc.load_rel(pa, da, 2)), cc.load_rel(pb, db, 2)
    zz = []
    for r in rows:
        old, new = da.desc(SOUND_GROUPS, r), db.desc(SOUND_GROUPS, r)
        assert old != new and new[0] == 0 and new[1] == new[3] and new[2] % 0x800 == 0, (label, "sound.%d descriptor" % r)
        assert cc.replace_desc(ca, old, new) >= 1, (label, "challenge.rel copy of sound.%d" % r)
        zz.append((new[2], new[2] + new[3]))
    add_challenge_switch(ca)
    check_challenge_catalog(ca, cb, da, db, plan, label)
    assert bytes(ca) == bytes(cb), label + ": challenge.rel differs outside the sound descriptors and preview rows"
    # ZZZZ.dat: the reference bytes plus the merged banks appended after the reference's data
    za, zb = pa.zzzz_size(), pb.zzzz_size()
    used = max([za] + [e for _, e in zz])
    assert zb == cc.align(used, 0x8000), (label, "ZZZZ.dat size", za, zb)
    chunked_equal(pa.files / "ZZZZ.dat", pb.files / "ZZZZ.dat", zz, label + " ZZZZ.dat")
    for s, e in zz:  # only zero padding of the reference under the merged banks
        assert s >= za or not pa.read_zzzz(s, min(e, za) - s).strip(b"\0"), (label, "merged bank over reference data")
    # fst.bin: only the ZZZZ.dat size
    fa, fb = (pa.sys / "fst.bin").read_bytes(), (pb.sys / "fst.bin").read_bytes()
    ent = [e for e, p in cc.fst_paths(fb) if p == "ZZZZ.dat"][0]
    assert ent["size"] == zb, label + ": fst.bin ZZZZ.dat size"
    o = ent["index"] * 12 + 8
    assert fa[:o] == fb[:o] and fa[o + 4:] == fb[o + 4:], label + ": fst.bin"
    # every other file byte-identical
    names = {p.relative_to(a) for p in a.rglob("*") if p.is_file()}
    assert names == {p.relative_to(b) for p in b.rglob("*") if p.is_file()}, label + ": file sets"
    for p in sorted(names):
        if str(p) not in ("sys/main.dol", "sys/fst.bin", "files/aaaa.dat", "files/ZZZZ.dat"):
            compare_files(a / p, b / p, a)
    # the merged banks, read back with the datamap reader
    for r, (s, e) in zip(rows, zz):
        u = r - 5
        src_row = 5 + da.u8(cc.ADDR_FAMILY + plan["source"] * 6 + 2)
        dd = da.desc(SOUND_GROUPS, r)
        sd_ = da.desc(SOUND_GROUPS, src_row)
        check_voice_group(pb.read_zzzz(s, e - s), pa.read_zzzz(dd[2], dd[3]),
                          [(pa.read_zzzz(sd_[2], sd_[3]), src_base)], "%s sound.%d" % (label, r))
    return len(rows)


CHALLENGE_TABLE = 0x2398  # challenge.rel .data: 2 banks x 54 characters x 19 tracks, 16-byte descriptors
CHALLENGE_EXTRA = CHALLENGE_TABLE + (2 * 54 * 19 + 32) * 16  # one extra file per character


def check_challenge_catalog(ca, cb, da, db, plan, label):
    """Rebuild the expected default animation rows and DVD path relocations in both banks."""
    import struct
    import clone_character as cc
    base = cc.rel_header(ca)[1][5][0]
    paths = {off: (p, addend) for p, sec, off, kind, ts, addend in cc.rel_self_relocs(ca)
             if sec == 5 and kind == 1 and ts == 4}
    assert len(ca) == len(cb), label + ": challenge.rel size"
    source = plan["source"]
    original = bytes(ca)
    for s in plan["slots"]:
        for bank in range(2):
            for track in range(19):
                src = source * 19 + track
                row = CHALLENGE_TABLE + ((bank * 54 + s) * 19 + track) * 16
                reloc, _ = paths[row]
                origin = row + (source - s) * 19 * 16
                alt = CHALLENGE_TABLE + (54 * 19 + src) * 16
                desc = struct.unpack_from(">4I", original, base + origin)
                retail = da.desc(cc.ADDR_SUBFILES, src)
                if track < 2:
                    desc = db.desc(cc.ADDR_SUBFILES, s * 19 + track)
                    ca[reloc + 2] = 201
                elif (desc[1::2] == tuple(retail[1::2]) and paths[origin][1] == paths[alt][1]
                      and desc == struct.unpack_from(">4I", original, base + alt)):
                    desc = retail
                    ca[reloc + 2] = 201
                else:
                    struct.pack_into(">I", ca, reloc + 4, paths[origin][1])
                struct.pack_into(">4I", ca, base + row, *desc)
                assert ca[base + row:base + row + 16] == cb[base + row:base + row + 16], (label, "Challenge", s, bank, track)
                assert ca[reloc:reloc + 8] == cb[reloc:reloc + 8], (label, "Challenge path", s, bank, track)
        pos = base + CHALLENGE_EXTRA + s * 16
        src = base + CHALLENGE_EXTRA + source * 16
        ca[pos:pos + 16] = original[src:src + 16]


def voice_log(text, plan):
    """Drop the log lines the voice changes add or alter."""
    drop = ["voice: ", "game.rel: "]
    if plan["rows"]:
        drop += ["challenge.rel: ", "ZZZZ.dat: ", "DRY RUN summary: ", "wrote "]
    return "".join(line for line in text.splitlines(True) if not any(line.startswith(d) for d in drop))


def check_voice_iso(tree, iso, work):
    """The Rust ISO is the reference ISO writer's image of the Rust tree."""
    import clone_character as cc
    expected = work / "voice-expected.iso"
    try:
        cc.write_iso(cc.Disc(tree), expected, lambda _: None)
        compare_files(expected, iso)
    finally:
        expected.unlink(missing_ok=True)


def codec(probe, work, label, data, size=None, lb=11, rp=4):
    import clone_character as cc
    inp, out = work / "codec.in", work / "codec.out"
    inp.write_bytes(data)
    if size is not None:
        expected, used = cc.lzss_decompress(data, size, lb, rp)
        actual_used = int(run([probe, "codec", "decode", inp, out, size, lb, rp, 0]))
        assert out.read_bytes() == expected and used == actual_used, label + " decode"
        data = expected
        inp.write_bytes(data)
    for mode, fn, chain in (("greedy", cc.lzss_compress, 48),
                            ("optimal", cc.lzss_compress_optimal, 256)):
        t = time.perf_counter()
        expected = fn(data, lb, rp, chain)
        py_time = time.perf_counter() - t
        t = time.perf_counter()
        run([probe, "codec", mode, inp, out, 0, lb, rp, chain])
        rs_time = time.perf_counter() - t
        actual = out.read_bytes()
        if actual != expected:
            off = next((i for i, (x, y) in enumerate(zip(actual, expected)) if x != y),
                       min(len(actual), len(expected)))
            raise AssertionError("%s %s first differing offset 0x%X" % (label, mode, off))
        inp.write_bytes(actual)
        used = int(run([probe, "codec", "decode", inp, out, len(data), lb, rp, 0]))
        py_dec, py_used = cc.lzss_decompress(actual, len(data), lb, rp)
        assert out.read_bytes() == py_dec == data and used == py_used, label + " roundtrip"
        inp.write_bytes(data)
        yield py_time, rs_time


def synthetic(probe, work):
    rng = random.Random(31)
    samples = [b"", b"x", bytes(range(256)), bytes([0]) * 8193,
               b"abcabcd" * 1000, bytes(rng.randrange(256) for _ in range(9000))]
    for i, data in enumerate(samples):
        for lb, rp in ((11, 4), (3, 2)):
            list(codec(probe, work, "synthetic %d" % i, data, lb=lb, rp=rp))
    print("PASS synthetic: 12 inputs, both encoders and decoder")


def retail_codecs(probe, work, disc):
    import clone_character as cc
    d = cc.Disc(disc)
    dol = cc.Dol((d.sys / "main.dol").read_bytes())
    resources = {}
    def add(label, name, desc, base=0):
        flags, size, off, comp = desc
        if size & cc.SIZE_COMPRESSED_BIT:
            resources.setdefault((name, base + off, comp, size & 0x0FFFFFFF), label)
    for c in range(54):
        for t in (0, 1):
            add("%s track %d" % (cc.CHAR_NAMES[c], t), "ZZZZ.dat",
                dol.desc(cc.ADDR_SUBFILES, c * 19 + t))
        for m in dol.pair(c):
            if m != -1:
                add("master %d" % m, "ZZZZ.dat", dol.desc(cc.ADDR_MASTER, m),
                    dol.desc(cc.ADDR_MASTER, cc.MASTER_BLOB_ENTRY)[2])
    for a in (cc.ADDR_PORTRAIT_DESC, cc.ADDR_MENU_COMMON_DESC, cc.ADDR_MENU_GRID_DESC):
        add("UI %08X" % a, "ZZZZ.dat", dol.desc(a, 0))
    for i, a in enumerate(cc.ADDR_REL_DESCS):
        add(cc.REL_NAMES[i], "aaaa.dat", dol.desc(a, 0))
    py = rs = 0.0
    for k, ((name, off, comp, size), label) in enumerate(resources.items(), 1):
        raw = d.read_zzzz(off, comp) if name == "ZZZZ.dat" else d.read_aaaa(off, comp)
        for p, r in codec(probe, work, label, raw, size):
            py += p
            rs += r
        print("PASS codecs %d/%d: %s" % (k, len(resources), label), flush=True)
    print("PASS retail codecs: %d resources; encode Python %.3fs Rust %.3fs (includes Rust process startup)" %
          (len(resources), py, rs))


def helpers(probe, disc):
    import clone_character as cc
    d = cc.Disc(disc)
    dol = cc.Dol((d.sys / "main.dol").read_bytes())
    expected = []
    cc.preflight(d, dol, expected.append)
    for o, a, s in dol.sections:
        expected.append("section %d %d %d" % (o, a, s))
    expected.append("dol_size %d" % cc.dol_size(dol.data))
    for e, p in cc.fst_paths((d.sys / "fst.bin").read_bytes()):
        expected.append("fst %d %d %d %s" % (e["index"], e["offset"], e["size"], p))
    for c in range(54):
        b, o = dol.pair(c)
        pe = cc.private_entry(dol, c)
        expected.append("char %d %d %d %s %s" % (c, b, o, "None" if pe is None else "Some(%d)" % pe, list(dol.family(c))))
    for i in range(3):
        rel = cc.load_rel(d, dol, i)
        mid, secs, imps = cc.rel_header(rel)
        expected.append("rel %d %d %s %s" % (i, mid, secs, imps))
        for p, sec, off, kind, ts, add in cc.rel_self_relocs(rel):
            expected.append("reloc %d %s %d %d %d %d" % (p, "None" if sec is None else "Some(%d)" % sec, off, kind, ts, add))
    actual = run([probe, "inspect", disc]).splitlines()
    assert actual == expected, next(((a, b) for a, b in zip(actual, expected) if a != b), "line count")
    print("PASS helpers: DOL sections, FST paths, 54 character tables, all REL self-relocations, preflight")


def iso_roundtrip(probe, work, disc):
    import clone_character as cc
    a, b, extracted = work / "python.iso", work / "rust.iso", work / "extracted"
    try:
        cc.write_iso(cc.Disc(disc), a, lambda _: None)
        run([probe, "write-iso", disc, b])
        compare_files(a, b)
        run([probe, "extract-iso", a, extracted])
        # Compare only FST/system contents: decomp extra files are not on the disc.
        py_extracted = work / "py-extracted"
        cc.extract_iso(a, py_extracted, lambda _: None)
        compare_trees(py_extracted, extracted)
        b.unlink()
        run([probe, "write-iso", extracted, b])
        compare_files(a, b)
        print("PASS ISO: writers, extractors and extract/write roundtrip byte-identical")
    finally:
        for p in (a, b):
            p.unlink(missing_ok=True)
        for p in (extracted, work / "py-extracted"):
            if p.exists():
                shutil.rmtree(p)


def textures(probe, work, disc):
    import clone_character as cc
    import json
    d = cc.Disc(disc)
    dol = cc.Dol((d.sys / "main.dol").read_bytes())
    for c in range(54):
        folder = work / "textures"
        try:
            run([probe, "textures", disc, c, folder])
            g = cc.Gpc(cc.effective_body(d, dol, c))
            regions = cc.source_regions(d, dol, c, g)
            actual = json.loads((folder / "regions.json").read_text())
            assert len(actual) == len(regions), (c, "region count", len(actual), len(regions))
            for a, r in zip(actual, regions):
                for k in r.__slots__:
                    value = getattr(r, k)
                    av = a[k]
                    if k == "skip":
                        av, value = set(av), set(value)
                    if k == "rgb":
                        value = list(value)
                    if isinstance(value, float):
                        assert abs(av-value) <= 1e-14, (c,k,av,value)
                    else:
                        assert av == value, (c,k,av,value)
            for t in g.textures:
                assert (folder / ("decode-%d.rgb" % t["index"])).read_bytes() == cc.decode_texture(cc.texture_bytes(g, t), t), (c, t["index"], "decode")
            for preset in [*cc.COLOUR_PRESETS, "hue=0.317,sat=1.1,keeplum=0.73", "tint=00ff99:0.3", "all=1,hue=yellow", "hue=blue,region=0"]:
                rc = cc.Recolour(preset).resolve(regions)
                out = cc.Gpc(bytes(g.data))
                cc.recolour_gpc(out, rc)
                expected = folder / "expected.gpc"
                expected.write_bytes(out.data)
                compare_files(expected, folder / ("recolour-%s.gpc" % preset))
                # Every possible palette value catches RGB5A3 alpha and rounding differences.
                pal = rc.for_palette()
                data = b"".join(pal.map_rgb5a3(v).to_bytes(2,"big") for v in range(65536))
                assert data == (folder / ("palette-%s.bin" % preset)).read_bytes(), (c,preset,"palette")
            print("PASS textures %d %s: regions, decode, 12 recolours, all RGB5A3 values" % (c,cc.CHAR_NAMES[c]), flush=True)
        finally:
            if folder.exists():
                shutil.rmtree(folder)


def cli_checks(cli, probe, work, disc):
    import json
    import clone_gui as g
    cases = [[],["--help"],["--disc",str(disc)],["--disc",str(disc),"--out",str(disc)],
             ["--disc",str(disc),"--ui","bad"],["--disc"],["--unknown"],
             ["--disc",str(disc),"--dry-run"],
             ["--disc",str(disc),"--dry-run","--source","dk","--slot","29:blue","--slot","30:green"],
             ["--disc",str(disc),"--dry-run","--slot","29:blue","--slot","29:green"],
             ["--disc",str(disc),"--dry-run","--source","54"],
             ["--disc",str(disc),"--dry-run","--source","dk","--slot","49"],
             ["--disc",str(disc),"--dry-run","--source","dk","--slot","48"],
             ["--disc",str(disc),"--dry-run","--source","dk","--slot","52"],
             ["--disc",str(disc),"--dry-run","--slot","12:blue"],
             ["--disc",str(work/"missing"),"--dry-run"],
             ["--disc",str(disc),"--list-slots"]]
    cases += [["--disc",str(disc),"--list-regions","--source",str(c)] for c in range(54)]
    for i,args in enumerate(cases):
        def command(cmd):
            p=subprocess.run([str(x) for x in cmd],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
            return p.returncode,p.stdout,p.stderr
        expected=command([sys.executable,MOD/"clone_character.py",*args])
        expected=tuple(colour_word_help(x) if isinstance(x,str) else x for x in expected)
        if "--dry-run" in args and expected[0]==0:
            expected=(expected[0],game_rel_size_masked(colour_word_log(expected[1],voice_plan(disc,args))),expected[2])
        actual=command([cli,*args])
        actual=(actual[0],rust_only_log_dropped(game_rel_size_masked(menus_rel_size_masked(actual[1]))),actual[2])
        assert expected==actual,(i,args,expected,actual)
    print("PASS CLI: %d help/usage/error/dry-run/listing comparisons" % len(cases),flush=True)
    base={"game":str(disc),"output":str(work/"output.iso"),"source":0,"clones":[{"slot":29,"colour":"blue"}],"keeplum":0.5,"regions":[0],"ui_source":True,"copy_stats":True,"keep_colour_word":False,"keep_work":False}
    tests=[({},4_000_000_000),({"clones":[]},4_000_000_000),
           ({"clones":[{"slot":29,"colour":"blue"}]*2},4_000_000_000),
           ({"source":29},4_000_000_000),({"output":str(work/"x.txt")},4_000_000_000),
           ({"output":str(work/"missing/x.iso")},4_000_000_000),
           ({"output":str(disc/"x.iso")},4_000_000_000),({},10)]
    for changes,free in tests:
        job={**base,**changes}
        py_job=g.Job(job["game"],job["output"],job["source"],[(r["slot"],g.colour_spec(r["colour"])) for r in job["clones"]])
        try:
            g.validate_job(py_job,free_bytes=free)
            expected=None
        except SystemExit as e:
            expected={"error":str(e)}
        path=work/"validation.json"
        path.write_text(json.dumps(job))
        assert json.loads(run([probe,"validate",path,free]))==expected
    print("PASS job validation: %d valid/invalid path/row/space comparisons" % len(tests),flush=True)


def api_checks(probe, work, disc):
    import json
    import base64
    import clone_gui as g
    import test_gui_logic as tg
    folder = work / "api"
    run([probe, "api", disc, folder])
    game, ok, message = g.load_game(disc)
    snap = json.loads((folder / "snapshot.json").read_text())
    assert snap["open"] == {"ok": ok, "message": message, "kind": "iso" if disc.is_file() else "folder"}
    assert snap["sources"] == [{"id": c, "name": g.pretty_name(c)} for c in g.SOURCES]
    assert snap["output"] == str(g.default_output(disc))
    for source in g.SOURCES:
        choices = g.donor_choices(game.dol, source)
        assert snap["choices"][source] == [{"id": c.id, "name": c.name, "note": c.note, "label": c.label, "recommended": c.recommended} for c in choices]
        pv = game.preview(source)
        expected = {"regions": [{"index": i,"label":g.region_label(r),"default":r.default,"swatch":r.swatch} for i,r in enumerate(pv.regions)],
                    "slots": [{"id":c.id,"label":c.label} for c in choices],
                    "default_rows": [{"slot":s,"colour":col} for s,col in g.default_rows(choices)]}
        assert snap["source_info"][source] == expected, (source,"source_info")
        slots = [s for s,_ in g.default_rows(choices)]
        assert snap["hints"][source] == g.pick_hint(game.dol,source,slots)
        assert tg.png_info((folder / ("before-%d.png" % source)).read_bytes()) == tg.png_info(pv.before_png)
        for i,colour in enumerate(("blue","green","#00ff00")):
            result=json.loads((folder/("preview-%d-%d.json" % (source,i))).read_text())
            spec=g.colour_spec(colour)
            assert tg.png_info(base64.b64decode(result["before_png"])) == tg.png_info(pv.before_png)
            assert tg.png_info(base64.b64decode(result["after_png"])) == tg.png_info(pv.after_png(spec)), (source,colour,"preview pixels")
            rc=g.cc.Recolour(spec).resolve(pv.regions)
            caption="All %d textures of %s, before and as %s in %s (changes: %s)" % (pv.tex_count,g.pretty_name(source),g.pretty_name(slots[0]),g.colour_label(colour),rc.describe())
            assert result["caption"] == caption
        print("PASS API %d %s: donors, defaults, hint, regions, preview PNG pixels" % (source,g.pretty_name(source)),flush=True)
    shutil.rmtree(folder)


def gui_jobs(probe, work, disc):
    import json
    import clone_character as cc
    import clone_gui as g
    # Build the ISO inside scratch and remove it along with all job outputs.
    source_iso=work/"input.iso"
    cc.write_iso(cc.Disc(disc),source_iso,lambda _:None)
    try:
        for label,source,input_path,keep,regions,colours,donors,ui,keeplum in (
                ("iso-dk",2,source_iso,True,[0,1],["blue","green"],[29,30],True,0.5),
                ("folder-luigi",1,disc,False,[0],["#00ff00"],[29],True,0.5),
                ("iso-default-toads",0,source_iso,True,[0],["blue","green","purple","yellow"],[29,30,31,32],True,0.5),
                ("folder-donor-custom",0,disc,False,[0],["#20c040"],[1],False,0.7)):
            folder=work/label
            folder.mkdir()
            try:
                py_out=folder/"python.iso"
                rs_out=folder/"rust.iso"
                game,ok,_=g.load_game(input_path)
                assert ok
                selected=g.region_selection(game.preview(source).regions,regions)
                specs=[(slot,g.colour_spec(colour,keeplum,regions=selected)) for slot,colour in zip(donors,colours)]
                py_job=g.Job(input_path,py_out,source,specs,keep_work=True,ui_source=ui)
                py=g.run_job(py_job,lambda _:None)
                job={"game":str(input_path),"output":str(rs_out),"source":source,"clones":[{"slot":s,"colour":colour} for (s,_),colour in zip(specs,colours)],"keeplum":keeplum,"regions":regions,"ui_source":ui,"copy_stats":True,"keep_colour_word":False,"keep_work":keep}
                jobfile=folder/"job.json"
                jobfile.write_text(json.dumps(job))
                events=[json.loads(line) for line in run([probe,"job",jobfile]).splitlines()]
                assert events[-1]["event"] == "done"
                done=events[-1]["payload"]
                plan=voice_plan(disc,["--source",str(source),"--ui","source" if ui else "donor"]+sum((["--slot","%d:%s" % (s,spec)] for s,spec in specs),[]))
                if voice_changes(plan):
                    trees=[folder/"py-tree",folder/"rs-tree"]
                    try:
                        for iso,tree in zip((py_out,rs_out),trees):
                            cc.extract_iso(iso,tree,lambda _:None)
                        check_voice_tree(*trees,disc,plan,label)
                        check_voice_iso(trees[1],rs_out,folder)
                    finally:
                        for tree in trees:
                            shutil.rmtree(tree,ignore_errors=True)
                else:
                    compare_files(py_out,rs_out)
                assert done["hint"] == g.pick_hint(game.dol,source,[s for s,_ in specs],ui)
                if keep and voice_changes(plan):
                    check_voice_tree(Path(py["work"]),Path(done["work"]),disc,plan,label)
                elif keep:
                    compare_trees(Path(py["work"]),Path(done["work"]))
                else:
                    assert done["work"] is None
                    assert set(folder.glob("MSSB-Clone-Maker-work-*")) == {Path(py["work"]).parent}, "Rust work directory was not cleaned"
                progress=[e["payload"] for e in events if e["event"]=="progress"]
                assert progress and all(0<=p["fraction"]<=1 for p in progress)
                log=rs_out.with_suffix(".log").read_text()
                event_log="".join(e["payload"]["line"]+"\n" for e in events if e["event"]=="log")
                assert log==event_log
                py_log=py_out.with_suffix(".log").read_text()
                rs_work=next(e["payload"]["line"].split(": ",1)[1] for e in events if e["event"]=="log" and e["payload"]["line"].startswith("working folder: "))
                py_work=str(Path(py["work"]).parent)
                normalized_py=py_log.replace(py_work,"WORK").replace(str(py_out),"ISO")
                normalized_rs=log.replace(rs_work,"WORK").replace(str(rs_out),"ISO")
                if keep:
                    if voice_changes(plan):
                        normalized_py,normalized_rs=voice_log(colour_word_log(normalized_py,plan),plan),voice_log(rust_only_log_dropped(menus_rel_size_masked(normalized_rs)),plan)
                    assert normalized_py==normalized_rs, "GUI log mismatch"
                assert not list(folder.glob("*.partial.iso"))
                print("PASS GUI job %s: ISO bytes, kept/removed work, log, progress, hint" % label,flush=True)
                # Cancellation must remove its incomplete ISO and working extraction.
                output = folder / "cancel.iso"
                neighbor = folder / "cancel.partial.iso"
                output.write_bytes(b"previous successful build")
                neighbor.write_bytes(b"separate game")
                job.update(output=str(output),keep_work=False)
                jobfile.write_text(json.dumps(job))
                proc=subprocess.run([str(probe),"job",str(jobfile),"cancel"],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
                assert proc.returncode==1 and proc.stderr.strip()=="cancelled"
                assert output.read_bytes() == b"previous successful build"
                assert neighbor.read_bytes() == b"separate game"
                assert "cancelled" in (folder/"cancel.log").read_text()
                print("PASS GUI cancellation and cleanup",flush=True)
            finally:
                shutil.rmtree(folder)
    finally:
        source_iso.unlink(missing_ok=True)


# --- #9 "Animations from": no Python reference; each case is checked against the same Rust job
# without --anims, which must differ only where animations.md / clone.rs TIMING_ROWS say.
ANIMPARAMS = 0x800FB798     # main.dol: 15 x s16[54] frame-event windows
# (table, row size, first animation column, end column)
ANIM_REL_ROWS = [(0x7760, 5, 2, 3), (0x7760, 5, 4, 5), (0x7870, 6, 0, 6),
                 (0x7D24, 5, 0, 3), (0x7E34, 4, 0, 2)]


def anim_case(cli, work, disc, label, opts, anims, expect_error=None, same=False):
    """Run the Rust CLI with and without the --anims options and compare the two extractions."""
    import struct
    import clone_character as cc
    plain, moved = work / (label + "-plain"), work / (label + "-anims")
    extra = sum((["--anims", "%s:%s" % pair] for pair in anims), [])
    try:
        proc = subprocess.run([str(x) for x in [cli, "--disc", disc, *opts, *extra, "--out", moved]],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        if expect_error:
            assert proc.returncode and expect_error in proc.stderr + proc.stdout, (label, proc.stderr)
            assert not moved.exists(), label + ": refused before copying the game"
            print("PASS anims %s refused: %s" % (label, (proc.stderr + proc.stdout).strip().splitlines()[-1]), flush=True)
            return
        assert proc.returncode == 0, (label, proc.stderr)
        base = run([cli, "--disc", disc, *opts, "--out", plain])
        anim_lines = [l for l in proc.stdout.splitlines() if l.startswith("  animations: ")]
        if same:
            compare_trees(plain, moved)
            assert any("shares every bank" in l for l in anim_lines), (label, "log")
            print("PASS anims %s: same banks as the source, byte-identical" % label, flush=True)
            return
        pa, pb = cc.Disc(plain), cc.Disc(moved)
        da = cc.Dol((pa.sys / "main.dol").read_bytes())
        db = cc.Dol((pb.sys / "main.dol").read_bytes())
        od = cc.Dol((Path(disc) / "sys/main.dol").read_bytes())
        no_gameplay = "--no-gameplay" in opts
        # Changing the animation banks repacks the game and Challenge modules.
        allowed = [(da.off(addr, 16), da.off(addr, 16) + 16) for addr in cc.ADDR_REL_DESCS[1:]]
        rel_rows = []
        for slot_name, char in anims:
            s, a = cc.parse_char(slot_name), cc.parse_char(char)
            for t in range(2, 19):
                assert db.desc(cc.ADDR_SUBFILES, s * 19 + t) == od.desc(cc.ADDR_SUBFILES, a * 19 + t), (label, "track", t)
                o = da.off(cc.ADDR_SUBFILES + (s * 19 + t) * 16, 16)
                allowed.append((o, o + 16))
            assert db.desc(cc.ADDR_MASTER, 432 + s) == od.desc(cc.ADDR_MASTER, 432 + a), (label, "master[432+slot]")
            o = da.off(cc.ADDR_MASTER + (432 + s) * 16, 16)
            allowed.append((o, o + 16))
            for k in range(15):
                o = da.off(ANIMPARAMS + (k * 54 + s) * 2, 2)
                want = od.data[od.off(ANIMPARAMS + (k * 54 + (s if no_gameplay else a)) * 2, 2):][:2]
                assert db.data[o:o + 2] == want, (label, "window", k)
                allowed.append((o, o + 2))
            rel_rows.append((s, a))
        assert len(da.data) == len(db.data)
        chunked_equal(pa.sys / "main.dol", pb.sys / "main.dol", allowed, label + " main.dol")
        ends = sorted(da.desc(x, 0)[2] for x in cc.ADDR_REL_DESCS) + [(pa.files / "aaaa.dat").stat().st_size]
        offsets = [da.desc(x, 0)[2] for x in cc.ADDR_REL_DESCS[1:]]
        chunks = [(off, min(e for e in ends if e > off)) for off in offsets]
        chunked_equal(pa.files / "aaaa.dat", pb.files / "aaaa.dat", chunks, label + " aaaa.dat")
        # Clone output verification checks every selected Challenge resource against its
        # clean animation bank. Only those entries and their DVD path relocations may differ.
        ca = bytearray(cc.load_rel(pa, da, 2))
        cb = cc.load_rel(pb, db, 2)
        original = bytearray(cc.load_rel(cc.Disc(disc), od, 2))
        add_challenge_switch(original)
        data, _ = cc.rel_header(ca)[1][5]
        entries = {0x2398 + 16 * ((bank * 54 + slot) * 19 + track)
                   for slot, _ in rel_rows for bank in range(2) for track in range(2, 19)}
        for off in entries:
            ca[data + off:data + off + 16] = cb[data + off:data + off + 16]
        for entry, section, off, _, _, _ in cc.rel_self_relocs(original):
            if section == 5 and off in entries:
                ca[entry + 2] = cb[entry + 2]
                ca[entry + 4:entry + 8] = cb[entry + 4:entry + 8]
        assert ca == cb, label + ": Challenge differs outside the selected animation resources"
        ga, gb = bytearray(cc.load_rel(pa, da, 1)), cc.load_rel(pb, db, 1)
        orig = cc.load_rel(cc.Disc(disc), od, 1)
        base_off, _ = cc.rel_data_section(bytearray(orig))
        # the charID special-case stubs sit in section 7; no retail section moves
        sections = cc.rel_header(orig)[1]
        for rel in (ga, gb):
            now = cc.rel_header(rel)[1]
            assert len(rel) == len(orig) and now[:7] + now[8:] == sections[:7] + sections[8:], (label, "game.rel layout")
        default_anims = cc.parse_char(opts[opts.index("--source") + 1])
        for s, a in rel_rows:
            for table, stride, start, end in ANIM_REL_ROWS:
                dst = base_off + table + s * stride
                plain_src = base_off + table + (s if no_gameplay else default_anims) * stride
                assert ga[dst + start:dst + end] == orig[plain_src + start:plain_src + end], (label, "default timing", s)
                src = base_off + table + a * stride
                if not no_gameplay:
                    ga[dst + start:dst + end] = orig[src + start:src + end]
                assert ga[dst + start:dst + end] == gb[dst + start:dst + end], (label, "game.rel 0x%X" % table)
        assert bytes(ga) == bytes(gb), label + ": game.rel differs outside the animation rows"
        for name in ("files/ZZZZ.dat", "sys/fst.bin"):
            compare_files(plain / name, moved / name)
        names = {p.relative_to(plain) for p in plain.rglob("*") if p.is_file()}
        assert names == {p.relative_to(moved) for p in moved.rglob("*") if p.is_file()}, label + ": file sets"
        for p in sorted(names):
            if str(p) not in ("sys/main.dol", "files/aaaa.dat"):
                compare_files(plain / p, moved / p, plain)
        # Repacking either module can also change the compressed size in its log line.
        extra_lines = [l for l in proc.stdout.replace(str(moved), str(plain)).splitlines() if l not in base.splitlines()]
        assert all(l.startswith(("  animations: ", "game.rel: ", "challenge.rel: ")) for l in extra_lines), (label, extra_lines)
        assert len(anim_lines) >= 2 * len(anims), (label, anim_lines)
        print("PASS anims %s: %d clone(s) moved, rest byte-identical (%d log lines)" % (label, len(anims), len(anim_lines)), flush=True)
    finally:
        for p in (plain, moved):
            if p.exists():
                shutil.rmtree(p)


def anim_checks(cli, work, disc):
    anim_case(cli, work, disc, "mario-luigi", ["--source", "mario", "--slot", "29:blue", "--slot", "30:green"], [("29", "luigi")])
    anim_case(cli, work, disc, "toad-two", ["--source", "redtoad", "--slot", "30:blue", "--slot", "44:green", "--ui", "donor"],
              [("30", "luigi"), ("44", "babymario")])
    # the animations' character is itself a clone slot: its retail banks and rows are used
    anim_case(cli, work, disc, "from-a-slot", ["--source", "mario", "--slot", "29:blue", "--slot", "30:green"], [("30", "bluetoad")])
    anim_case(cli, work, disc, "no-gameplay", ["--source", "mario", "--slot", "29", "--no-gameplay"], [("29", "wario")])
    anim_case(cli, work, disc, "same-banks", ["--source", "bluetoad", "--slot", "30"], [("30", "redtoad")], same=True)
    anim_case(cli, work, disc, "missing-bones", ["--source", "mario", "--slot", "29"], [("29", "dk")],
              expect_error="Donkey Kong's animations move bones that Mario's body does not have")
    anim_case(cli, work, disc, "not-a-clone", ["--source", "mario", "--slot", "29"], [("30", "luigi")],
              expect_error="not one of the clone slots")


# --- #18 clones of several characters: no Python reference; each clone of a mixed job must get
# exactly the rows and files a one-character job of its own character gives it.
CHARSIZE = 0x800E8300       # main.dol: u8[54][8] model scale rows
REL_ROWS = [(0x8168, 2), (0x6EF8, 0x24), (0x7690, 2), (0x7870, 6), (0x7E34, 4), (0x17000, 4), (0x79B4, 0x10), (0x7F10, 2),
            # the body tables (clone.rs BODY_ROWS)
            (0x111C8, 8), (0x172EC, 8), (0x27ED8, 1), (0x285A8, 4), (0x1F1F0, 4), (0x1F2C8, 4), (0x37AC, 4), (0x3888, 4),
            (0x3964, 4), (0x3A40, 4), (0x3B4C, 4), (0x6940, 1), (0x7760, 5)]
MATCHUPS = 0x2BD8           # game.rel .data: u8[55][55] [batter charID][pitcher charID]


def multi_case(cli, work, disc, label, opts, groups, expect_error=None, voice_line=None):
    """groups: [(source, [SLOT:COLOUR, ...])]; the first source is --source, the rest use --from."""
    import clone_character as cc
    first = groups[0][0]
    argv = ["--source", first]
    for c, slots in groups:
        for spec in slots:
            argv += ["--slot", spec]
            if c != first:
                argv += ["--from", "%s:%s" % (spec.split(":")[0], c)]
    mixed = work / (label + "-mixed")
    singles = [work / ("%s-%d" % (label, i)) for i in range(len(groups))]
    try:
        proc = subprocess.run([str(x) for x in [cli, "--disc", disc, *opts, *argv, "--out", mixed]],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        if expect_error:
            assert proc.returncode and expect_error in proc.stderr + proc.stdout, (label, proc.stderr)
            print("PASS multi %s refused: %s" % (label, (proc.stderr + proc.stdout).strip().splitlines()[-1]), flush=True)
            return
        assert proc.returncode == 0, (label, proc.stderr)
        if voice_line:
            assert any(l.startswith("voice: ") and all(v in l for v in voice_line) for l in proc.stdout.splitlines()), (label, "voice merge")
        pm = cc.Disc(mixed)
        dm = cc.Dol((pm.sys / "main.dol").read_bytes())
        gm = cc.load_rel(pm, dm, 1)
        bm, _ = cc.rel_header(gm)[1][5]
        mm = cc.load_rel(pm, dm, 0)
        _, mixed_sections, _ = cc.rel_header(mm)
        src = {cc.parse_char(x.split(":")[0]): cc.parse_char(c) for c, sl in groups for x in sl}
        od = cc.Disc(disc)
        retail_dol = cc.Dol((od.sys / "main.dol").read_bytes())
        expected = bytearray(cc.load_rel(od, retail_dol, 0))
        if "--ui" not in opts or opts[opts.index("--ui") + 1] == "source":
            add_preview_stores(expected, {s: c for s, c in src.items() if (s, c) != (1, 38)})
        at, size = cc.rel_header(expected)[1][1]
        assert mixed_sections[1] == (at, size) and mm[at:at + size] == expected[at:at + size], (label, "menu preview stores")
        stats_m = pm.read_zzzz(cc.ZZZZ_STATS_OFFSET, 54 * 0xA0)
        mine = []
        for (c, slots), single in zip(groups, singles):
            run([cli, "--disc", disc, *opts, "--source", c, *sum((["--slot", x] for x in slots), []), "--out", single])
            ps = cc.Disc(single)
            ds = cc.Dol((ps.sys / "main.dol").read_bytes())
            gs = cc.load_rel(ps, ds, 1)
            bs, _ = cc.rel_header(gs)[1][5]
            ms = cc.load_rel(ps, ds, 0)
            single_sections = cc.rel_header(ms)[1]
            stats_s = ps.read_zzzz(cc.ZZZZ_STATS_OFFSET, 54 * 0xA0)
            for spec in slots:
                s = cc.parse_char(spec.split(":")[0])
                mine.append(s)
                for t in range(19):
                    assert cc.load_subfile(pm, dm, s * 19 + t) == cc.load_subfile(ps, ds, s * 19 + t), (label, s, "track", t)
                assert cc.effective_body(pm, dm, s) == cc.effective_body(ps, ds, s), (label, s, "ARAM body")
                for table, size in [(cc.ADDR_FAMILY, 6), (cc.ADDR_GLOVE, 2), (cc.ADDR_MODELMAP, 2), (cc.ADDR_ROWKIND, 1), (CHARSIZE, 8)] \
                        + ([(cc.ADDR_JUMPTABLE, 4)] if s < 48 else []):
                    assert dm.read(table + s * size, size) == ds.read(table + s * size, size), (label, s, hex(table))
                for k in range(15):
                    assert dm.read(ANIMPARAMS + (k * 54 + s) * 2, 2) == ds.read(ANIMPARAMS + (k * 54 + s) * 2, 2), (label, s, "window", k)
                for k in range(7):
                    assert dm.desc(cc.ADDR_MASTER, 54 + s * 7 + k) == ds.desc(cc.ADDR_MASTER, 54 + s * 7 + k), (label, s, "master", k)
                assert dm.desc(cc.ADDR_MASTER, 432 + s) == ds.desc(cc.ADDR_MASTER, 432 + s), (label, s, "master[432+s]")
                for k in range(6):
                    assert dm.desc(cc.ADDR_SUBITEM_FILES, s * 6 + k) == ds.desc(cc.ADDR_SUBITEM_FILES, s * 6 + k), (label, s, "sub-item", k)
                # slot -> source table that the charID special cases read (goomba.rs MODEL_IDS)
                assert dm.read(0x800F77E0 + s, 1) == ds.read(0x800F77E0 + s, 1) == bytes([cc.parse_char(c)]), (label, s, "MODEL_IDS")
                for table, size in REL_ROWS:
                    assert gm[bm + table + s * size:][:size] == gs[bs + table + s * size:][:size], (label, s, "game.rel 0x%X" % table)
                for table, name in ((MENU_MODELS_A, "menu_char_a row"), (MENU_MODELS_C, "menu_char_c row")):
                    row = table + s * 16
                    m, n = mixed_sections[5][0] + row, single_sections[5][0] + row
                    assert mm[m:m + 16] == ms[n:n + 16], (label, s, name)
            clones = [cc.parse_char(x.split(":")[0]) for _, sl in groups for x in sl]
            for spec in slots if "--no-gameplay" not in opts else []:
                s = cc.parse_char(spec.split(":")[0])
                # matchups with non-clones, as batter (row) and as pitcher (column), like chemistry
                for j in range(55):
                    if j not in clones:
                        for a, b in ((s, j), (j, s)):
                            assert gm[bm + MATCHUPS + a * 55 + b] == gs[bs + MATCHUPS + a * 55 + b], (label, s, "matchup", j)
            for spec in slots if "--no-stats" not in opts else []:
                s = cc.parse_char(spec.split(":")[0])
                # the row except chemistry with other clones, and every non-clone's chemistry with s
                row_m, row_s = bytearray(stats_m[s * 0xA0:(s + 1) * 0xA0]), bytearray(stats_s[s * 0xA0:(s + 1) * 0xA0])
                for o in clones:
                    row_m[0x3B + o] = row_s[0x3B + o] = 0
                assert row_m == row_s, (label, s, "stats row")
                for j in range(54):
                    if j not in clones:
                        assert stats_m[j * 0xA0 + 0x3B + s] == stats_s[j * 0xA0 + 0x3B + s], (label, s, "chemistry", j)
            shutil.rmtree(single)
        if "--no-gameplay" not in opts:
            # clones of different characters meet with their characters' retail matchup
            go = cc.load_rel(od, retail_dol, 1)
            bo, _ = cc.rel_header(go)[1][5]
            for a in src:
                for b in src:
                    assert gm[bm + MATCHUPS + a * 55 + b] == go[bo + MATCHUPS + src[a] * 55 + src[b]], (label, "matchup of clones", a, b)
        print("PASS multi %s: %d clones of %d characters match their one-character jobs" % (label, len(mine), len(groups)), flush=True)
    finally:
        for p in [mixed, *singles]:
            if p.exists():
                shutil.rmtree(p)


def multi_checks(cli, work, disc):
    multi_case(cli, work, disc, "mario-luigi", [], [("mario", ["29:blue", "30:green"]), ("luigi", ["44:purple"])])
    multi_case(cli, work, disc, "late-slots", [], [("dk", ["49", "50"]), ("petey", ["51"]), ("goomba", ["53"])])
    multi_case(cli, work, disc, "early-slot", [], [("petey", ["luigi"]), ("dk", ["34"])])
    # two characters' voices into one family bank (both clones on Toad colours, donor menus)
    multi_case(cli, work, disc, "shared-bank", ["--ui", "donor"], [("mario", ["29:blue"]), ("luigi", ["30:green"])],
               voice_line=("Mario's", "Luigi's"))
    multi_case(cli, work, disc, "three", ["--no-stats"], [("peach", ["29:blue"]), ("dk", ["44:green"]), ("bowser", ["45:red"])])
    multi_case(cli, work, disc, "hands", [], [("petey", ["40"]), ("dk", ["18"]), ("41", ["29"])])
    multi_case(cli, work, disc, "source-is-slot", [], [("mario", ["29:blue", "luigi:green"]), ("luigi", ["30:green"])],
               expect_error="is cloned, so it cannot also be a donor slot")


def grid_cases(full):
    import test_matrix as tm
    yield "default", []
    for label, src, slots, ui in tm.CLI_PATCHES:
        yield label, ["--source", src, "--ui", ui] + sum((["--slot", s] for s in slots), [])
    for flag in ("--no-stats", "--no-gameplay", "--no-aram-overlay"):
        yield flag[2:], [flag]
    for ui in ("source", "donor"):
        yield "ui-" + ui, ["--ui", ui]
    yield "mario-band", sum((["--slot", "%d:hue=%s,from=0,width=0.035,minsat=0.5" % (slot,colour)]
                             for slot,colour in ((29,"blue"),(30,"green"),(31,"purple"),(32,"yellow"))), [])
    yield "colour-word", ["--colour-word", "donor"]
    yield "custom", ["--slot", "29:hue=0.317,sat=1.1,keeplum=0.73"]
    yield "relocate-menu", ["--relocate-menu-art"]
    yield "dk-dry-bones", ["--source", "dk", "--slot", "49", "--slot", "50", "--slot", "51"]
    if full:
        import clone_character as cc
        for src in range(54):
            donors=[s for s in (29,30,31,32,34,35,36,44,45) if s!=src][:8]
            pairs=list(zip(donors,cc.COLOUR_PRESETS))
            yield "%d-all-presets" % src, ["--source",str(src)]+sum(
                (["--slot","%d:%s" % (slot,preset)] for slot,preset in pairs),[])
            if src==9:  # Eight Bowser portraits outgrow the retail space, so that file moves; four fit in place.
                for part in range(2):
                    yield "9-presets-%d" % part, ["--source","9"]+sum(
                        (["--slot","%d:%s" % (slot,preset)] for slot,preset in pairs[part*4:(part+1)*4]),[])


VOICE_CASES = [
    ("v-rio", ["--source", "mario", "--slot", "29", "--ui", "donor"]),
    ("v-three-families", ["--source", "mario", "--slot", "29:blue", "--slot", "44:green", "--slot", "2:red", "--ui", "donor"]),
    ("v-eight-two-families", ["--source", "mario", "--ui", "donor"] + sum((["--slot", "%d" % s] for s in (29, 30, 31, 32, 44, 45, 46, 47)), [])),
    ("v-dk-donor", ["--source", "dk", "--slot", "1:green", "--slot", "30:red", "--ui", "donor"]),
    ("v-same-family", ["--source", "redtoad", "--slot", "29", "--slot", "30", "--ui", "donor"]),
    ("v-mixed-family", ["--source", "redtoad", "--slot", "29", "--slot", "44", "--ui", "donor"]),
    ("v-curve-source", ["--source", "monty", "--slot", "29", "--ui", "donor"]),
    ("v-curve-donor", ["--source", "mario", "--slot", "49:green", "--ui", "donor"]),
    ("v-bros", ["--source", "hammerbro", "--slot", "44", "--slot", "45", "--ui", "donor"]),
    ("v-donor-nogameplay", ["--source", "luigi", "--slot", "29", "--slot", "30", "--ui", "donor", "--no-gameplay"]),
    ("v-source-nogameplay", ["--source", "luigi", "--slot", "29", "--slot", "30", "--no-gameplay"]),
    ("v-donor-nostats-nooverlay", ["--source", "babymario", "--slot", "34:green", "--ui", "donor", "--no-stats", "--no-aram-overlay"]),
]


def clone_case(cli, work, disc, case):
    label, opts = case
    work = work / label
    work.mkdir()
    try:
        clone_case_in(cli, work, disc, label, opts)
    finally:
        shutil.rmtree(work)


def clone_case_in(cli, work, disc, label, opts):
    a, b = work / "python", work / "rust"
    ai, bi = work / "python.iso", work / "rust.iso"
    ram_handles = []
    try:
        if RAM_ISOS:
            for path in (ai,bi):
                fd=os.memfd_create("mssb-clone-difftest",os.MFD_CLOEXEC)
                ram_handles.append(fd)
                path.symlink_to("/proc/%d/fd/%d" % (os.getpid(),fd))
        base = ["--disc", disc, *opts]
        def capture(cmd):
            return subprocess.run([str(x) for x in cmd],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        def normalize(text,folder,iso):
            return text.replace(str(iso),"ISO").replace(str(folder),"OUT")
        t = time.perf_counter()
        py = capture([sys.executable, MOD / "clone_character.py", *base, "--out", a,
                      *([] if RAM_ISOS else ["--iso",ai])])
        if RAM_ISOS and py.returncode==0:
            import clone_character as cc
            cc.write_iso(cc.Disc(a),ai,lambda _:None)
        py_time = time.perf_counter() - t
        t = time.perf_counter()
        rs = capture([cli, *base, "--out", b, *([] if RAM_ISOS else ["--iso",bi])])
        if RAM_ISOS and rs.returncode==0:
            run([cli.with_name("mssb-clone-probe"),"write-iso",b,bi])
        rs_time = time.perf_counter() - t
        assert py.returncode==rs.returncode,(label,"exit status",py.stderr,rs.stderr)
        plan = voice_plan(disc, opts)
        voice = voice_changes(plan) and py.returncode == 0
        py_out, rs_out = normalize(py.stdout,a,ai), normalize(rs.stdout,b,bi)
        # The reference never logs "voice: " lines (a family that already shares the source's
        # bank logs one without any other change).
        # Relocating menu art also emits a Challenge repack line in the reference.
        # Compare the unpacked module in check_voice_tree instead of its packed size.
        py_out = voice_log(rust_only_log_dropped(colour_word_log(py_out, plan)), plan)
        rs_out = voice_log(rust_only_log_dropped(menus_rel_size_masked(rs_out)), plan)
        if py.returncode == 0:
            assert sum(line.startswith("voice: ") and "-> ZZZZ.dat+" in line for line in rs.stdout.splitlines()) == len(plan["rows"]), (label, "voice log")
        assert py_out==rs_out,(label,"stdout",py.stdout,rs.stdout)
        assert normalize(py.stderr,a,ai)==normalize(rs.stderr,b,bi),(label,"stderr",py.stderr,rs.stderr)
        if py.returncode:
            compare_trees(a, b)
            print("PASS clone %s matching reference rejection: %s" % (label,py.stderr.strip()),flush=True)
            return
        if voice:
            merged = check_voice_tree(a, b, disc, plan, label)
            check_voice_iso(b, bi, work)
        else:
            compare_trees(a, b)
            compare_files(ai, bi)
        source = opts[opts.index("--source")+1] if "--source" in opts else "mario"
        ui = opts[opts.index("--ui")+1] if "--ui" in opts else "source"
        slot_args = sum((["--slot", opts[i+1]] for i, x in enumerate(opts) if x == "--slot"), [])
        validator = [sys.executable, MOD / "test_clone.py", "--disc", disc, "--patched", b,
                     "--source", source, "--ui", ui, *slot_args]
        # The validator assumes the default gameplay/stats/overlay settings.
        # The validator assumes the reference's sound files (it predates #29): it checks the
        # reference output when the voice changes apply, and the Rust output (identical) otherwise.
        if (not label[0].isdigit()) and not any(x in opts for x in ("--no-stats", "--no-gameplay", "--no-aram-overlay", "--colour-word", "--relocate-menu-art")):
            if voice:
                validator[validator.index("--patched") + 1] = a
            result = run(validator)
            assert "ALL CHECKS PASSED" in result, label + " test_clone"
        print("PASS clone %s Python %.3fs Rust %.3fs%s" % (label, py_time, rs_time,
              " (voice: %d merged bank(s), 0x8168 rows, rest byte-identical)" % merged if voice else ""), flush=True)
    finally:
        for p in (a, b):
            if p.exists():
                shutil.rmtree(p)
        for p in (ai, bi):
            p.unlink(missing_ok=True)
        for fd in ram_handles:
            os.close(fd)


def clone_grid(cli, work, disc, full, jobs):
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        cases = VOICE_CASES if full == "voice" else grid_cases(full)
        futures = [pool.submit(clone_case, cli, work, disc, case) for case in cases if case[0] not in SKIP_PASSED]
        for future in futures:
            future.result()


def roster_identity_checks(cli, probe, work, disc):
    """Build mixed DK/Magikoopa clones through the CLI and inspect the shipped, packed REL."""
    import clone_character as cc
    original = cc.Disc(disc)
    dol = cc.Dol((original.sys / "main.dol").read_bytes())
    retail = cc.load_game_rel(original, dol)
    for ui in ("source", "donor"):
        with tempfile.TemporaryDirectory(prefix=ui+"-", dir=work) as tmp:
            tree, iso, reopened = [Path(tmp) / name for name in ("tree", "game.iso", "reopened")]
            opts = ["--source", "2", "--slot", "29:blue", "--slot", "34:red",
                    "--slot", "30:green", "--from", "30:33", "--ui", ui]
            clones = {29: 2, 34: 2, 30: 33}
            for slot in clones:
                opts.extend(["--stat", f"{slot}:throwing_hand=1", "--stat", f"{slot}:batting_hand=0"])
            run([cli, "--disc", disc, "--out", tree, "--iso", iso, *opts])
            run([probe, "extract-iso", iso, reopened])
            game = cc.Disc(reopened)
            patched = cc.Dol((game.sys / "main.dol").read_bytes())
            result = cc.load_game_rel(game, patched)
            expected = bytearray(retail)
            plan = {"sources": set(clones.values()), "slots": list(clones), "minigame_voices": ui == "source"}
            check_roster_identity(expected, result, plan, ui)
            text = cc.rel_header(retail)[1][1][0]
            for start, end in [(0x6bd6c, 0x6bea4), (0x90cb0, 0x91064)]:
                assert result[text+start:text+end] == expected[text+start:text+end], (ui, hex(start))
            for slot, source in clones.items():
                original_id = source if ui == "source" else slot
                assert patched.u8(cc.ADDR_FAMILY+slot*6+2) == dol.u8(cc.ADDR_FAMILY+original_id*6+2)
                assert game.read_zzzz(0x6cf8800+0xa0*slot+0x26, 2) == bytes([1, 0])
        print("PASS finished ISO roster identity, voice banks and handedness:", ui, flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--disc", type=Path, default=ROOT / "orig/GYQE01")
    for flag in ("synthetic", "codecs", "helpers", "iso", "grid", "full-grid", "voice-grid", "sound", "textures", "api", "gui", "cli", "anims", "multi", "roster-identity", "menu-previews"):
        ap.add_argument("--" + flag, action="store_true")
    ap.add_argument("--jobs", type=int, default=3, help="independent clone comparisons in parallel")
    ap.add_argument("--ram-isos", action="store_true", help="Linux: store clone comparison ISOs in anonymous RAM files via scratch symlinks")
    ap.add_argument("--skip-passed", type=Path, help="resume a grid, skipping PASS clone labels from this earlier log")
    args = ap.parse_args()
    global RAM_ISOS, SKIP_PASSED
    RAM_ISOS=args.ram_isos
    if RAM_ISOS and not hasattr(os,"memfd_create"):
        ap.error("--ram-isos needs Linux memfd_create")
    if args.skip_passed:
        SKIP_PASSED={line.split()[2] for line in args.skip_passed.read_text().splitlines() if line.startswith("PASS clone ")}

    run(["gcc", "-O2", "-shared", "-fPIC", "-o", MOD / "_lzss.so", MOD / "lzss.c"])
    cargo = Path.home() / ".cargo/bin/cargo"
    run([cargo, "build", "--release", "--manifest-path", CORE / "Cargo.toml"])
    probe = CORE / "target/release/mssb-clone-probe"
    scratch = ROOT / ".scratch"
    scratch.mkdir(exist_ok=True)
    os.environ["TMPDIR"] = str(scratch)
    if not any((args.synthetic, args.codecs, args.helpers, args.iso, args.grid, args.full_grid, args.voice_grid, args.sound, args.textures, args.api, args.gui, args.cli, args.anims, args.multi, args.roster_identity, args.menu_previews)):
        args.synthetic = args.codecs = args.helpers = args.iso = True
    with tempfile.TemporaryDirectory(prefix="core-difftest-", dir=scratch) as tmp:
        work = Path(tmp)
        if args.synthetic:
            synthetic(probe, work)
        if args.helpers:
            helpers(probe, args.disc)
        if args.codecs:
            retail_codecs(probe, work, args.disc)
        if args.iso:
            iso_roundtrip(probe, work, args.disc)
        if args.cli:
            cli_checks(CORE / "target/release/mssb-clone", probe, work, args.disc)
        if args.api:
            api_checks(probe, work, args.disc)
        if args.gui:
            gui_jobs(probe, work, args.disc)
        if args.textures:
            textures(probe, work, args.disc)
        if args.sound:
            print(run([probe, "sound", args.disc]).splitlines()[-1], flush=True)
        if args.grid or args.full_grid:
            clone_grid(CORE / "target/release/mssb-clone", work, args.disc, args.full_grid, args.jobs)
        if args.voice_grid:
            clone_grid(CORE / "target/release/mssb-clone", work, args.disc, "voice", args.jobs)
        if args.anims:
            anim_checks(CORE / "target/release/mssb-clone", work, args.disc)
        if args.roster_identity:
            roster_identity_checks(CORE / "target/release/mssb-clone", probe, work, args.disc)
        if args.menu_previews:
            menu_preview_checks(CORE / "target/release/mssb-clone", work, args.disc)
        if args.multi:
            multi_checks(CORE / "target/release/mssb-clone", work, args.disc)
    return 0


if __name__ == "__main__":
    sys.exit(main())
