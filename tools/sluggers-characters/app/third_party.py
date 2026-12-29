"""Writes THIRD-PARTY.md: the licences of all libraries that end up in the program, on every system. Run it in app/ after a change to Cargo.toml."""
import json, pathlib, re, subprocess
run = lambda *a: subprocess.run(["cargo", *a], capture_output=True, text=True, check=True).stdout
where = {(p["name"], p["version"]): p for p in json.loads(run("metadata", "--format-version", "1"))["packages"]}
# C code inside a package, with a licence of its own: name in the list, file
INSIDE = {"libmimalloc-sys": ("mimalloc (C code)", "c_src/mimalloc/v3/LICENSE")}
used = set()
for system in ("x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin"):
    for line in run("tree", "--target", system, "-e", "normal,no-proc-macro", "--prefix", "none").splitlines():
        name, version = line.split()[:2]
        if name != "sluggers-characters":
            used.add((name, version[1:]))
rows, texts = [], {}
for key in sorted(used):
    p = where[key]
    files = [f for f in pathlib.Path(p["manifest_path"]).parent.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|unlicense)", f.name)]
    mit = [f for f in files if "mit" in f.name.lower()] or [f for f in files if "apache" not in f.name.lower()] or files
    rows.append(f"| {key[0]} {key[1]} | {p['license']} | {p['repository']} |")
    for f in mit:
        texts.setdefault(f.read_text().strip(), []).append(key[0])
    if key[0] in INSIDE:
        name, file = INSIDE[key[0]]
        texts.setdefault((pathlib.Path(p["manifest_path"]).parent / file).read_text().strip(), []).append(name)
    if not mit:
        rows[-1] += " (its package holds no licence text)"
        print("no licence text in the package:", *key, p["license"])
out = "# Licences of what is inside the program\n\n## Libraries\n\n| Library | Licence | Source |\n|---|---|---|\n" + "\n".join(rows)
out += "\n\nThe Rust standard library is under MIT or Apache-2.0. The Linux program also holds musl 1.2.5, the C library that comes with Rust, under MIT: https://musl.libc.org\n\n## Fonts of the window\n\nInter and Rajdhani are under the SIL Open Font License 1.1.\n\n## Texts\n"
for text, names in texts.items():
    out += "\n### " + ", ".join(sorted(set(names))) + "\n\n```\n" + text + "\n```\n"
out += "\n### musl\n\n```\n" + pathlib.Path("licences/musl.txt").read_text().strip() + "\n```\n"
for f in ("Inter", "Rajdhani"):
    out += f"\n### {f}\n\n```\n" + pathlib.Path(f"ui/OFL-{f}.txt").read_text().strip() + "\n```\n"
pathlib.Path("../THIRD-PARTY.md").write_bytes(out.encode())
print(len(rows), "libraries")
