"""Builds ../app/data/loader.json, the loader's machine code for 1 to 19 new characters, and ../app/data/pages.json, the code for the
extra pages of stadiums, from the files in this folder.

    python3 build.py            write both
    python3 build.py --check    only compare with them

It needs GCC for PowerPC with its assembler and linker: powerpc-linux-gnu-gcc. README.md says how to get it; on Windows, run this inside WSL.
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
PAGES = HERE.parent / "app/data/pages.json"

FILE_ROW, HAND_ROW, INFO_ROW = 304, 96, 64  # bytes per character in the three tables, see files.s
FILE_ID = 108  # the first new character has the file ID 109
MAIN = 0x80009180  # first instruction of main(), the only one that the mod file changes
ROOT, ROOT_SIZE, ENTRY = 0x817FD5C0, 0x400, 0x80  # the root block, see root.s
MAIN_LOOP = 0x800092D4  # here one hook has two jobs, see boot.s
LINK_END = 0x80071930  # the last instruction of OSLink
FIRST_MODULE_HOOK = 64  # numbers below are handled by page.c
PAGES_AT, PAGES_END = 0x8003E8D8, 0x8003F23C  # room for pages.s: a task for the memory card that the game never starts
THINGS_AT, THINGS_END = 0x8003AFB8, 0x8003B5B0  # and for things.s: another one
# where the game calls pages.s: address, original instruction, new one, its target
PAGE_HOOKS = [
    [0x800625A4, 0x9421FFF0, 0x48000000, "on_code"],
    [0x800092E4, 0x4809EA99, 0x48000001, "on_frame"],
    [0x800A70FC, 0x7C781B78, 0x48000000, "on_file"],
    [0x800A8D4C, 0x93BE0718, 0x48000000, "on_music"],
    [0x800A89F8, 0x4BFCF7C9, 0x48000001, "on_play"],
    [0x8001CC0C, 0x88E30009, 0x48000001, "on_lights"],
    [0x8001CEBC, 0x88C30009, 0x48000001, "on_lights"],
]
# what pages.s uses of the game
GAME = dict(
    memcpy=0x800054F4,
    updateCharacterSelectProcessCode=0x800625A4,
    DCFlushRange=0x8006E894,
    ICInvalidateRange=0x8006E94C,
    on_mario=0x80708E48,
    DVDPrepareStreamAsync=0x800781C0,
    ARAMTransfer=0x800A70DC,
    initDrawCallbackList=0x800A7D7C,
    sndFXStartEx=0x800C836C,
    back_code=0x800625A8,
    back_file=0x800A7100,
    back_music=0x800A8D50,
)
MODULES = ["hitbox", "sound"]  # .c and .json; the order is also in module.h and in ../app/src/pack.rs
# The code runs from any address and saves only the integer registers: no tables, no calls of memcpy, no floating point
FLAGS = "-std=gnu89 -O2 -falign-functions=4 -falign-loops=4 -falign-jumps=4 -fno-inline -mcpu=750 -msoft-float -mno-sdata -mmultiple -ffreestanding -fno-builtin -fno-jump-tables -fno-strict-aliasing -fwrapv -fno-tree-loop-distribute-patterns -fno-common -fno-asynchronous-unwind-tables -fno-ident"


class Tools:
    """The compiler and the assembler, working in a temporary folder."""

    def __init__(self, folder, gcc):
        self.folder = pathlib.Path(folder)
        self.binutils = next((str(gcc / p) for p in ("powerpc-linux-gnu-", "powerpc-eabi-") if (gcc / (p + "gcc")).is_file()), str(gcc / "powerpc-linux-gnu-"))
        for tool in [self.binutils + "gcc", self.binutils + "as"]:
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
        self.run(self.binutils + "gcc", *FLAGS.split(), "-S", "p.c", "-o", "p.s")
        self.run(self.binutils + "as", "-mgekko", "-mregnames", "-o", "p.o", "p.s")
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


def pages(tools):
    """The extra pages of stadiums. The code always stands at the same address, so it is linked here."""

    def make(file, at, start, game):
        (tools.folder / "a.s").write_text(read(file))
        tools.run(tools.binutils + "as", "-mgekko", "-mregnames", "-o", "a.o", "a.s")
        names = [x for name, address in game.items() for x in ("--defsym", f"{name}={address:#x}")]
        tools.run(tools.binutils + "ld", "-Ttext", hex(at), "-e", start, *names, "-o", "a.elf", "a.o")
        tools.run(tools.binutils + "objcopy", "-O", "binary", "-j", ".text", "a.elf", "a.bin")
        return (tools.folder / "a.bin").read_bytes(), tools.symbols("a.elf")

    noise, own = make("things.s", THINGS_AT, "on_noise", GAME)
    assert THINGS_AT + len(noise) == own["end"] <= THINGS_END, "no room for the code of the things"
    code, places = make("pages.s", PAGES_AT, "on_frame", dict(GAME, on_noise=own["on_noise"]))
    assert PAGES_AT + len(code) == places["end"] <= PAGES_END, "no room for the code of the pages"
    hooks = [[at, original, branch | places[to] - at & 0x3FFFFFC] for at, original, branch, to in PAGE_HOOKS]
    return dict(format=1, at=PAGES_AT, code=base64.b64encode(code).decode(), fill=places["fill"] - PAGES_AT, hooks=hooks, noise=dict(at=THINGS_AT, code=base64.b64encode(noise).decode(), fill=own["fill"] - THINGS_AT))


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--gcc", type=pathlib.Path, default="/usr/bin", help="folder of the compiler, usually /usr/bin")
    a.add_argument("--check", action="store_true", help="write nothing, only compare")
    o = a.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        tools = Tools(folder, o.gcc.resolve())
        new = {file: json.dumps(made, separators=(",", ":")) for file, made in [(LOADER, loader(tools)), (PAGES, pages(tools))]}
    for file, text in new.items():
        if not o.check:
            file.write_text(text)
            print("written:", file)
        elif text != file.read_text():
            sys.exit(f"DIFFERENT: {file.name} is not what this source gives")
        else:
            print(file.name, "is exactly what this source gives")


if __name__ == "__main__":
    main()
