#!/usr/bin/env python3
"""Compiles main.rs, the page "Mods" of the main menu, and writes ../../app/data/menu.json. Needs only Rust, like ../hazards/build.py, whose
tools it uses.

usage: python3 build.py [--check]      --check: write nothing, only compare"""
import base64, importlib.util, json, pathlib, re, struct, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
DATA = HERE.parent.parent / "app/data/menu.json"
spec = importlib.util.spec_from_file_location("hazards", HERE.parent / "hazards/build.py")
sys.dont_write_bytecode = True
tools = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tools)


def texts(source):
    """The lines "//= NAME text" as the game writes them: ASCII minus 0x21, small letters minus 0x23, 0x4000 end, 0x4001 new line, 0x4002 space."""
    out = ""
    for name, text in re.findall(r"^//= (\w+) (.+)$", source, re.M):
        special = {"\n": 0x4001, " ": 0x4002}
        w = [special.get(c) or ord(c) - (0x23 if c.islower() else 0x21) for c in text.replace("\\n", "\n")] + [0x4000]
        assert all(0 <= x < 94 or x >= 0x4000 for x in w), text
        out += f"pub static {name}: [u16; {len(w)}] = {w};\n"
    return out


def main():
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder)
        source = (HERE / "main.rs").read_text(encoding="utf8")
        (folder / "menu").mkdir()
        (folder / "hazards").mkdir()
        (folder / "menu/main.rs").write_text(source, encoding="utf8")
        (folder / "menu/texts.rs").write_text(texts(source), encoding="utf8")
        (folder / "hazards/mini.rs").write_text((HERE.parent / "hazards/mini.rs").read_text(encoding="utf8"), encoding="utf8")
        code, start, places = tools.unpack(tools.compile(folder, folder / "menu/main.rs", "on_text", "loader = .; behind = .;"))
    text = lambda b: base64.b64encode(b).decode()
    made = json.dumps(dict(format=1, start=start, places=text(b"".join(struct.pack(">2I", k << 28 | at, v) for k, at, v in places)), code=text(code)), separators=(",", ":"))
    same = DATA.exists() and DATA.read_text() == made
    print(f"{len(code)} bytes of code, {len(places)} places")
    if "--check" in sys.argv:
        print("exactly what this source gives" if same else "DIFFERENT")
        sys.exit(not same)
    DATA.write_text(made, newline="")
    print("written", DATA)


main()
