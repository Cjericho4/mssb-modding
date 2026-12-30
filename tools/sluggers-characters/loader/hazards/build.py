#!/usr/bin/env python3
"""Compiles main.rs, the hazards of the stadiums, and writes ../../app/data/hazards.json. Needs only Rust 1.96 or newer (rustup with the
target powerpc-unknown-linux-gnu is not needed: the code uses nothing of Rust's own library).

usage: python3 build.py [--check]      --check: write nothing, only compare

The code is linked for one address and carries a list of the places that depend on it: loader/pages.s, on_things."""
import base64, json, os, pathlib, re, struct, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
DATA = HERE.parent.parent / "app/data/hazards.json"
BASE = 0x81000000


def run(*a):
    r = subprocess.run([str(x) for x in a], capture_output=True, text=True, env=dict(os.environ, RUSTC_BOOTSTRAP="1"))
    if r.returncode:
        sys.exit(r.stdout + r.stderr)
    return r.stdout


def compile(folder, source=HERE / "main.rs", entry="load", last=""):
    """`entry`: the function that the game calls. `last`: more for the linker, behind the code"""
    sysroot = pathlib.Path(run("rustc", "--print", "sysroot").strip())
    linker = next(sysroot.glob("lib/rustlib/*/bin/rust-lld*"))
    o, elf, script = folder / "a.o", folder / "a.elf", folder / "a.ld"
    flags = ["-Copt-level=s", "-Cpanic=abort", "-Coverflow-checks=off", "-Cdebug-assertions=off", "-Crelocation-model=static", "-Ccodegen-units=1", "-Ctarget-cpu=750"]
    run("rustc", "--crate-type=lib", f"--emit=obj={o}", *flags, "--target", "powerpc-unknown-linux-gnu", source)
    names = re.findall(r"^//@ (\w+) (0x[0-9A-Fa-f]{8})", pathlib.Path(source).read_text(encoding="utf8"), re.M)
    script.write_text(f"ENTRY({entry})\n" + "".join(f"{n} = {a};\n" for n, a in names) + f"SECTIONS {{ . = {BASE:#x}; .text : {{ *(.text*) *(.rodata*) *(.data*) *(.sdata*) *(.got2) *(.bss*) *(.sbss*) . = ALIGN(32); }} {last} /DISCARD/ : {{ *(.eh_frame*) *(.comment) *(.note*) *(.gnu*) }} }}\n")
    run(linker, "-flavor", "gnu", "-m", "elf32ppc", "--no-check-sections", "--emit-relocs", "--no-undefined", "-T", script, "-o", elf, o)
    return elf.read_bytes()


def unpack(d):
    """-> code, start, [(kind, place, value)]. Kinds: 0 the whole address, 1 its lower half, 2 its upper half for a lower one with a sign, 3 a branch to
    the game. The value is a place in the code; for 3 an address of the game"""
    u = lambda f, o: struct.unpack_from(">" + f, d, o)
    start, headers, count = u("I", 0x18)[0], u("I", 0x20)[0], u("H", 0x30)[0]
    sections = [u("10I", headers + 40 * i) for i in range(count)]
    text = next(i for i, s in enumerate(sections) if s[3] == BASE and s[5])
    code = d[sections[text][4] :][: sections[text][5]]
    out = []
    for s in sections:
        if s[1] != 4 or s[7] != text:
            continue
        symbols = sections[s[6]][4]
        for o in range(s[4], s[4] + s[5], 12):
            at, info, add = u("IIi", o)
            value = u("I", symbols + 16 * (info >> 8) + 4)[0] + add & 0xFFFFFFFF
            inside = BASE <= value <= BASE + len(code)
            kind = {1: 0, 4: 1, 6: 2, 10: 3, 26: None, 11: None}[info & 0xFF]
            if kind is None or inside == (kind == 3):
                assert kind is None or kind == 3 or not inside
                continue  # does not depend on where the code is
            assert at - BASE & (3 if kind in (0, 3) else 1) == 0
            out.append((kind, at - BASE, value - BASE if inside else value))
    return code, start - BASE, out


def main():
    with tempfile.TemporaryDirectory() as folder:
        code, start, places = unpack(compile(pathlib.Path(folder)))
    while (16 + 8 * len(places)) % 32:
        places.append(places[-1])  # so the code starts at a multiple of 32
    text = lambda b: base64.b64encode(b).decode()
    made = json.dumps(dict(format=1, start=start, places=text(b"".join(struct.pack(">2I", k << 28 | at, v) for k, at, v in places)), code=text(code)), separators=(",", ":"))
    same = DATA.exists() and DATA.read_text() == made
    print(f"{len(code)} bytes of code, {len(places)} places")
    if "--check" in sys.argv:
        print("exactly what this source gives" if same else "DIFFERENT")
        sys.exit(not same)
    DATA.write_text(made, newline="")
    print("written", DATA)


if __name__ == "__main__":
    main()
