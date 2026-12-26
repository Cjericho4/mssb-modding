"""Builds ../app/data/loader.json, the loader's machine code for 1 to 19 new characters, from the files in this folder.

    python3 build.py --dtk FOLDER            write ../app/data/loader.json
    python3 build.py --dtk FOLDER --check    only compare with it

FOLDER is a copy of https://github.com/ProjectRio/mssb-dtk with three of its tools in it. README.md says how to get them.
No disc is needed."""

import argparse
import base64
import json
import pathlib
import re
import struct
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
LOADER = HERE.parent / "app/data/loader.json"

FILE_ROW, HAND_ROW, INFO_ROW = 304, 96, 64  # bytes per character in the three tables, see files.s
FILE_ID = 108  # the first new character has the file ID 109
MAIN = 0x80009180  # first instruction of main(), the only one that the mod file changes
ROOT, ROOT_SIZE, ENTRY = 0x817FD9C0, 0x400, 0x80  # the root block, see root.s
MAIN_LOOP = 0x800092D4  # here one hook has two jobs, see boot.s
LINK_END = 0x80071930  # the last instruction of OSLink
FIRST_MODULE_HOOK = 64  # numbers below are handled by page.c
MODULES = ["hitbox", "sound"]  # .c and .json; the order is also in module.h and in ../app/src/pack.rs
FLAGS = "-nodefaults -proc gekko -align powerpc -enum int -fp hardware -Cpp_exceptions off -O4,s -inline off -nosyspath -str reuse -use_lmw_stmw on -sdata 0 -sdata2 0"


class Tools:
    """The compiler and the assembler, working in a temporary folder."""

    def __init__(self, folder, dtk):
        self.folder = pathlib.Path(folder)
        self.binutils = str(dtk / "build/binutils/powerpc-eabi-")
        compiler = str(dtk / "build/compilers/GC/2.6/mwcceppc.exe")
        # a Windows program: elsewhere, wibo starts it
        self.compiler = [compiler] if sys.platform == "win32" else [str(dtk / "build/tools/wibo"), compiler]
        for tool in [*self.compiler, self.binutils + "as"]:
            if not any(pathlib.Path(tool + end).is_file() for end in ("", ".exe")):
                sys.exit(f'Missing: {tool}\nREADME.md says how to get the tools.')

    def run(self, *command):
        r = subprocess.run(command, cwd=self.folder, capture_output=True, text=True)
        if r.returncode:
            sys.exit(f"{command[0]} failed:\n{r.stdout}{r.stderr}")
        return r.stdout

    def symbols(self, file):
        rows = [line.split() for line in self.run(self.binutils + "nm", file).splitlines()]
        return {name: int(address, 16) for address, _, name in rows}

    def assemble(self, text, **numbers):
        """Machine code and symbols. The numbers become constants of the assembler."""
        head = "".join(f"\t.set {k},{v}\n" for k, v in numbers.items())
        (self.folder / "a.s").write_text(head + text)
        self.run(self.binutils + "as", "-mgekko", "-o", "a.o", "a.s")
        self.run(self.binutils + "objcopy", "-O", "binary", "-j", ".text", "a.o", "a.bin")
        return (self.folder / "a.bin").read_bytes(), self.symbols("a.o")

    def compile(self, text):
        (self.folder / "p.c").write_text(text)
        self.run(*self.compiler, *FLAGS.split(), "-c", "p.c", "-o", "p.o")
        self.run(self.binutils + "ld", "-Ttext", "0", "-e", "lib", "-o", "p.elf", "p.o")
        for line in self.run(self.binutils + "objdump", "-h", "p.elf").splitlines():
            if re.search(r"\.(s?data2?|s?bss2?|rodata)\b", line) and int(line.split()[2], 16):
                sys.exit(f"The C code has constants or variables outside the code: {line.split()[1]}")
        self.run(self.binutils + "objcopy", "-O", "binary", "-j", ".text", "p.elf", "p.bin")
        return (self.folder / "p.bin").read_bytes(), self.symbols("p.elf")


def read(name):
    return (HERE / name).read_text()


def rows(name):
    """The words of each line, without comments."""
    return [w for w in (line.split("#")[0].split() for line in read(name).splitlines()) if w]


def pieces(text):
    """An assembler file: what stands before the first ";@", then (title, code) of each piece."""
    head, *rest = re.split(r"^;@ ", text, flags=re.M)
    return head, [tuple(p.split("\n", 1)) for p in rest]


def page_code(tools, modules):
    """page.c, guard.c and the modules become one piece of code that runs from any address. lib() is its entry."""
    source = "\n".join(re.sub(r'^#include ".*$', "", read(f), flags=re.M) for f in ("page.c", "guard.c", "module.h", *(m["name"] + ".c" for m in modules)))
    entry = ["void lib(int id, u32* r, Tab* tab) {", "    if (id == 1 || id == 23) guard_frame();", "    if (id < 64) page(id, r, tab);"]
    for i, (m, hook) in enumerate(module_hooks(modules)):
        entry.append(f"    if (id == {FIRST_MODULE_HOOK + i}) {{ if (((ModRow*)ROOT->mods)[{m}].active) {hook['call']}(r, tab); }}")
    return tools.compile("\n".join([source, *entry, "}", ""]))


def module_hooks(modules):
    """(number of the module, hook), in the order of their hook numbers."""
    return [(i, h) for i, m in enumerate(modules) for h in sorted(m["hooks"], key=lambda h: int(h["at"], 16))]


def hook_code(tools, count, own, modules):
    """The pieces that the game's code branches to, for a mod with this many characters. `own` of them have their own skeleton.

    back:   [place, address]: a branch back into the game
    sites:  [address, place, part]: a hook in main.dol. part 1 = hitboxes, 2 = sound: only hooked if the mod has them; 0 is always hooked
    later:  [2 = menus.rel or 3 = game.rel, guard address, guard word, address, place, original (1 = any call), part]"""
    head, file_pieces = pieces(read("files.s"))
    boot = {title.strip(): code for title, code in pieces(read("boot.s"))[1]}
    every_frame = file_pieces[0][1].split("\n0:\n", 1)[1]
    numbers = dict(N=count, KOWN=FILE_ID + own)
    tables = 32 + count * (FILE_ROW + HAND_ROW + INFO_ROW)
    where, size = {}, 0
    for _ in range(3):  # the first rounds only find out how far things are apart
        out, back, sites, later, now = bytearray(), [], [], [], {}

        def put(name, code, home=None):
            now[name] = len(out)
            out.extend(code)
            if home is not None:
                back.append([len(out), home])
                out.extend(bytes(4))
            return now[name]

        def trampoline(name, address, number, original):
            """Calls glue.s, which stands behind the tables, with a hook number. Then the replaced instruction, then back."""
            d = size + tables - (len(out) + 8)
            high, low = (d + 0x8000) >> 16 & 0xFFFF, d & 0xFFFF
            code = [
                0x7D6802A6,  # mflr r11
                0x48000005,  # bl to the next instruction: r12 becomes this address
                0x7D8802A6,  # mflr r12
                0x3D8C0000 | high,  # addis r12, r12, distance
                0x398C0000 | low,  # addi r12, r12, distance
                0x7D8903A6,  # mtctr r12
                0x38000000 | number,  # li r0, number
                0x4E800421,  # bctrl
                0x7D6803A6,  # mtlr r11
                original,
            ]
            return put(name, struct.pack(">10I", *code), address + 4)

        put("frame", tools.assemble(boot["frame"], EVERY=where.get("every", 0) - where.get("frame", 0), NEXT=where.get(MAIN_LOOP, 0) - where.get("frame", 0))[0])
        sites.append([LINK_END, put("link", tools.assemble(boot["link"])[0]), 0])
        put("every", tools.assemble(head + every_frame, TOFF=0, **numbers)[0])
        for title, code in file_pieces[1:]:
            m = re.match(r"0x(\w+)(?: if 0x(\w+) 0x(\w+) was 0x(\w+))?", title)
            address, *guard = [int(x, 16) for x in m.groups() if x]
            here = put(title, tools.assemble(head + code, TOFF=size - len(out), **numbers)[0], address + 4)
            if guard:
                later.append([3, guard[0], guard[1], address, here, guard[2], 0])
            else:
                sites.append([address, here, 0])
        for address, number, original, *guard in rows("page_hooks.txt"):
            address, call = int(address, 16), original == "call"
            word = 0x60000000 if call else int(original, 16)  # page.c does the call itself: nothing to repeat
            here = trampoline(address, address, int(number), word)
            if guard:
                part = {"menus.rel": 2, "game.rel": 3}[guard[2]]
                later.append([part, int(guard[0], 16), int(guard[1], 16), address, here, 1 if call else word, 0])
            else:
                sites.append([address, now["frame"] if address == MAIN_LOOP else here, 0])
        for i, (m, hook) in enumerate(module_hooks(modules)):
            address, original = int(hook["at"], 16), int(hook["original"], 16)
            here = trampoline(address, address, FIRST_MODULE_HOOK + i, original)
            if "guard" in hook:
                later.append([3, int(hook["guard"][0], 16), int(hook["guard"][1], 16), address, here, original, 1 << m])
            else:
                sites.append([address, here, 1 << m])
        out.extend(bytes(-len(out) % 32))
        stable = now == where and size == len(out)
        where, size = now, len(out)
    assert stable, "the distances do not settle"
    glue = tools.assemble(read("glue.s"), GLUE=tables)[0]
    return bytes(out), dict(back=back, sites=sites, later=later, ident=[], glue=base64.b64encode(glue).decode())


def font():
    """7 bytes per letter, from space to Z: one per row, 5 dots wide."""
    out = bytearray((ord("Z") - ord(" ") + 1) * 7)
    for line in read("font.txt").splitlines():
        letter, *dots = line.split(" ")
        at = (ord(letter) - ord(" ")) * 7
        out[at : at + 7] = bytes(int(d, 2) for d in dots)
    return bytes(out)


def message():
    """The text of the stop screen. @ is replaced by the address."""
    text = read("message.txt")
    assert all(len(line) <= 47 for line in text.splitlines()) and len(text.splitlines()) <= 14, "the text does not fit on the screen"
    return text.encode().replace(b"@", b"\1") + b"\0"


def loader(tools):
    text = lambda b: base64.b64encode(b).decode()
    modules = [json.loads(read(name + ".json")) for name in MODULES]
    page, symbols = page_code(tools, modules)
    counts = []
    for n in range(1, 20):
        code, parts = hook_code(tools, n, n, modules)
        other, _ = hook_code(tools, n, n - 1, modules)
        # the places that hold FILE_ID + own: the program sets them when it knows how many are only colours of another
        parts["own"] = [i for i in range(0, len(code), 4) if code[i : i + 4] != other[i : i + 4]]
        assert all(code[i + 2 : i + 4] == struct.pack(">H", FILE_ID + n) for i in parts["own"])
        parts["code"] = text(code)
        counts.append(parts)
    root, places = tools.assemble(pieces(read("root.s"))[1][0][1])
    assert places["entry"] == ENTRY and len(root) <= ROOT_SIZE
    described = [dict(name=m["name"], version=m["version"], fields=m["fields"], state=m["state_bytes"]) for m in modules]
    state_size = int(re.search(r"#define STATE_SIZE\s+(\w+)", read("page.c"))[1], 0)
    return dict(
        format=3,
        interface=1,
        root=ROOT,
        main=MAIN,
        entry=ENTRY,
        root_code=text(root),
        poke=places["poke"],
        quiet=places["quiet"],
        page=text(page),
        page_entry=symbols["lib"],
        install=symbols["guard_install"],
        link=symbols["guard_link"],
        state_size=state_size,
        font=text(font()),
        text=text(message()),
        pokes=[[int(x, 16) for x in row] for row in rows("pokes.txt")],
        modules=described,
        counts=counts,
    )


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--dtk", type=pathlib.Path, required=True, help="folder of mssb-dtk")
    a.add_argument("--check", action="store_true", help="write nothing, only compare")
    o = a.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        new = json.dumps(loader(Tools(folder, o.dtk.resolve())), separators=(",", ":"))
    if o.check:
        same = new == LOADER.read_text()
        print("loader.json is exactly what this source gives" if same else "DIFFERENT: loader.json is not what this source gives")
        sys.exit(0 if same else 1)
    LOADER.write_text(new)
    print("written:", LOADER)


if __name__ == "__main__":
    main()
