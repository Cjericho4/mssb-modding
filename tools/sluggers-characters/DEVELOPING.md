# Working on Sluggers Characters

For people who want to change or check the program. How to use it is in `GUIDE.md` and `AGENTS.md`.

**Contents:** [Overview](#overview) · [The code](#the-code) · [File formats](#file-formats) · [Recipes](#recipes) · [The same result everywhere](#the-same-result-everywhere) · [Opening discs](#opening-discs) · [The window](#the-window) · [Build and release](#build-and-release) · [What is not our own work](#what-is-not-our-own-work) · [Tests so far](#tests-so-far) · [Open points](#open-points)

## Overview

```
 Mario Super Sluggers                      Mario Superstar Baseball
 image or unpacked folder                  image
        |                                         |
   dolphin, image                               image
        |                                         |
    sluggers  -- models, pictures, clips --+   baseball -- patterns, animations, numbers
        |                                  |      |
     export                                make (one thread per character)
        |                                  |
  .glb .json .png                  17 recipes, clip table, character numbers
                                           |
                                    pack: custom.bin, customs.xml, .json entry
```

- **Export** reads a model with its clips and writes glTF. It needs only the Wii disc.
- **The mod** converts each character into the files that Superstar Baseball expects, and packs them. Rio adds `custom.bin` to the end of the game's archive `ZZZZ.dat` and puts the loader from `customs.xml` into memory, while the new entry runs. The disc image stays as it is.
- Nothing from a game is in this repository. Whatever is needed is read from the two discs at run time. A test looks for hidden data, see [Tests so far](#tests-so-far).

It is one Rust crate without `unsafe` code of its own: a library, `sluggers`, and a program, `sluggers-characters`, that is the command line and the window.

## The code

All in `app/src`.

| File | Job |
|---|---|
| `main` | command line, help, exit codes |
| `server`, `app/ui` | the window |
| `fail` | the four kinds of errors and their exit codes |
| `image` | reads disc images and Dolphin's RVZ |
| `dolphin` | finds and runs the person's DolphinTool, owns the temporary folder |
| `sluggers`, `baseball` | the two discs: is it the right one, where is what. `sluggers` also reads models and pictures |
| `names` | our names for characters, clips and joints |
| `num` | vectors, turns, rounding rules |
| `clips` | animation curves of both games |
| `export` | glTF, and `verify` for it |
| `job` | one character: recipe, discs, what was read so far |
| `skeleton`, `rig` | the character's joints in the older game; posing |
| `body`, `thin`, `lists` | the near and far body: weights, fewer triangles, drawing lists |
| `pictures` | pictures: resizing, compression, recolouring |
| `table`, `convert` | which clip becomes which animation; converting them |
| `hands` | the six files with hands, bat and glove |
| `faces` | menu pictures and the name |
| `gpc`, `lzss` | the older game's model files and its compression |
| `pack` | the finished mod |
| `codes` | warns about Gecko codes in Rio that change the same places |
| `make` | puts it all together: build, check, verify, remove |

The code that runs inside the game is separate, in `loader/`. See `loader/README.md`.

`make::character` is the best place to start reading: it is the whole way of one character in thirty lines.

## File formats

The knowledge is in the code that reads or writes the format. Names of fields are ours.

| Format | Where |
|---|---|
| Wii and GameCube disc: program, file list | `image::Image::find` |
| RVZ | `image`, after Dolphin's `docs/WiaAndRvz.md` |
| Super Sluggers: list of all files (in `main.dol`), models, joints, weights, textures | `sluggers` |
| Clips of both games: keys, curves, easing | `clips` |
| Superstar Baseball: file table, hand table, numbers, chemistry | `baseball` |
| Superstar Baseball: bodies and hand files | `gpc` for the file, `lists` for drawing lists and weight lists |
| Textures of both consoles: CMPR and the formats with palettes | reading in `sluggers`, writing in `pictures` |
| The older game's compression | `lzss` |
| The mod for Rio: Riivolution XML, game entry, memory layout for the loader | `pack` |

Known from others before us: the [format notes](https://thatsrightigame.com/sluggers/format_docs/), [Sluggies-dat-tools](https://github.com/Jaws-git/Sluggies-dat-tools) and [MSSB-Export-Models](https://github.com/roeming/MSSB-Export-Models). No code was copied from them.

## Recipes

`app/data/recipes/KEY.json` says how one character is made. There are three routes:

- **`full`** (9 characters): body, hands, bat, glove and clips come from Super Sluggers.
- **`like`** (3 coloured Kritters): another recipe with other pictures. `"like": "kritter"`.
- **`recolour`** (5 Yoshis): the older game's own character with new colours. `recolour` lists, per texture, which pictures give the old and the new colour, and `zones` where a part of the picture needs its own rule. `same_shape_as` is the uncoloured one in Super Sluggers.

A `full` recipe:

| Key | Meaning |
|---|---|
| `sluggers_folder` | his number in Super Sluggers, as `list` shows it |
| `base` | the character of Superstar Baseball whose place he takes in the game's memory: timing, voice, cameras |
| `model_scale`, `model_scale_why` | the game applies the size of the base; this makes up the difference |
| `skeleton.bones` | per joint: number, parent, kind, joint in Super Sluggers, track of its animation, what it is |
| `skeleton`, the rest | mirror pairs, order in the file, the joints on the middle line, hand and ground joints, helpers |
| `body.weights` | joint in Super Sluggers to joints here, with shares |
| `body.materials`, `texture_words`, `soft`, `glint`, `order` | how the parts are drawn |
| `body.rules` | which triangles get which material. The first rule that fits wins |
| `body.limits`, `thin` | the most bytes for the near and the far body, and what must not lose detail |
| `clips` | joints that move, fallbacks from the base, how far a foot may be under the ground, shifts |
| `clips.table` | the character's column in `table.rs` |
| `textures` | per texture: which picture, which cut-out, size near and far |
| `hands` | which clip and time gives each of the six hand poses; where bat, ball and glove are |

`table.rs` says for every animation of the older game which clip fills it, from when to when. It was made by looking at the clips.

`app/data/character_numbers.json` holds stats, chemistry and hitboxes, separate from the recipes, with a line on who made what.

**To add a character** (not tried yet with this program; the 17 recipes were made before it):

1. `export` him and look at joints, meshes and clips in Blender.
2. Copy the recipe of the most similar character. Set the numbers, then the joints: every joint with weights needs a line in `skeleton.bones` and in `body.weights`.
3. Add a column to `table.rs`, an entry to `character_numbers.json`, and the key to `RECIPES` in `job.rs`. A colour also goes into `GROUPS` in `make.rs`.
4. Build only him: `build ... --characters KEY`. The program stops if a file is bigger than the game's memory for it.
5. Look at him in the game: batting left and right, pitching, running, catching, the menus.
6. Write the new checksums, see the next part.

The loader has room for 19 characters (`counts` in `loader.json`).

## The same result everywhere

In an online game every computer calculates the game for itself. If one byte of a character differs, the two games drift apart. So Windows, macOS and Linux must build identical files. This is not a matter of course: the older Python version of the export gave other last digits on a Mac than on Linux.

The rules that make it work:

- **No sine from the system.** `sin`, `cos`, `acos` and `atan2` come from the `libm` crate, which is compiled into the program (`num.rs`). Everything else is plus, minus, times, divided and square root on `f64`, which the IEEE 754 standard fixes to the last digit. Do not use `f64::sin`, `powf`, `exp` or `mul_add`; the Rust compiler does not join multiplications and additions on its own.
- **No rounding on the edge.** Where a number is turned into a whole number, compared with a limit or used to choose the smallest, it goes through `num::snap` first (nine decimals). `thin` uses `num::fine` for its costs. So even different digits far behind the point would not change a decision.
- **Fixed order.** Threads work on whole characters and share nothing. Sums run in the order of the file. Lists that decide something are sorted, and maps that are written out are `BTreeMap`.
- **No outside library for pictures.** Resizing and compression are in `pictures.rs`.

How it is checked:

- `tests/same_everywhere.rs` runs these parts on made-up data and compares fixed checksums. It needs no disc. The workflow runs it on Windows, on Macs with Apple's chip, on the Intel version for Macs, and on Linux.
- `app/data/expected.json` has a checksum per character. If a build differs, `build` says so in `differs_from_reference` and ends with exit code 1.
- `checksums/` lists all files that come out of the two USA discs.
- The match code is the first eight digits of the SHA-256 of `customs.xml`, which contains the SHA-256 of `custom.bin`, the numbers, the hitboxes and the loader.

After a change that is meant to alter the result:

```
cargo run --release --example parts all MSSB.iso SLUGGERS_FOLDER_OR_RVZ OUT > new.json   # then: data/expected.json
sluggers-characters build ... --out MOD        # then: checksums/mod.sha256, and the two codes in GUIDE.md and AGENTS.md
sluggers-characters export ... all --out OUT   # then: checksums/exports.sha256
```

Also raise the version in `Cargo.toml`: players compare it. The version itself is in no file that is compared, so a new version alone does not change the lists.

## Opening discs

A Wii disc is encrypted. The key for that is Nintendo's and is not in this program. Dolphin opens the image instead: `DolphinTool convert` writes an RVZ file, in which Dolphin stores the game's data already decrypted. `image.rs` reads that.

We chose `convert` and not `extract` for two reasons: `extract` cannot take out `main.dol` alone, only the whole disc, and the DolphinTool that comes with Project Rio 2.3.0 for Windows is reported to have `convert` but no `extract`.

- Read directly: `.iso` and `.gcm` of GameCube discs, `.rvz` without compression or with Zstandard, folders of unpacked Wii discs.
- Through DolphinTool: Wii `.iso`, `.wbfs`, `.ciso`, `.gcz`, `.wia`, `.rvz` with another compression.
- Dolphin's Mac app contains the tool since release 2612. Rio's Mac app does not.
- `dolphin::find` lists the places it looks at. It starts the tool with `-u`, so that Dolphin's own files stay in the temporary folder too.
- `dolphin::Work` deletes the temporary folder when the disc is closed. `dolphin::guard` does the same for Ctrl+C and a closed text window.

RVZ stores the disc's padding as a recipe for random numbers. We fill in zeros, because no file that we use has padding in it; the checksums of the files would show it.

## The window

The program serves one page on `127.0.0.1`, on a free port, and opens the browser. The address holds a random key after the `#`; every request must carry it, and the `Host` must be right. So no other website can use the program. The page may load nothing from elsewhere (Content-Security-Policy) and stores nothing in the browser.

Long work runs in a thread; the page asks `/api/job` five times a second. The program ends with *Quit*, or after two hours without use.

The idea comes from Park Editor in the same repository.

## Build and release

You need Rust (edition 2024). For the test of the window also Node 22 or newer and Chrome, Chromium or Edge. No game.

```
cd app
cargo test --release
cargo build --release            # target/release/sluggers-characters
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
node --check ui/app.js
node tests/window.mjs target/release/sluggers-characters    # the window in a real browser
python3 third_party.py           # after a change to Cargo.toml: writes THIRD-PARTY.md
```

The workflow `.github/workflows/build-sluggers-characters.yml` does this on GitHub's computers and offers three downloads:

| Download | What is in it |
|---|---|
| Windows | `sluggers-characters.exe` for x64, with the C runtime inside |
| macOS | one program for Apple's chip and Intel, macOS 11 or newer, signed only for itself ("ad hoc"), not by Apple |
| Linux | x64, linked with musl, so that it starts on any distribution |

All three hold the guides, the licences and the checksums. A release: raise the version, run the workflow, build the mod once with real discs from each download, compare the match code, then publish these files.

Never commit or upload what `export` or `build` write. `.gitignore` names the usual endings.

## What is not our own work

| What | Where | Why it is there |
|---|---|---|
| Stats and a part of the chemistry | `data/character_numbers.json` | by clutch, used with permission |
| Single original instructions of Superstar Baseball, 4 bytes each: 118 places, 58 different ones | `data/loader.json`, `loader/` | the loader compares them before it changes a place, and does the replaced ones itself. Every Gecko code holds the same kind of data |
| Addresses and offsets in both games | `loader.json`, `sluggers`, `baseball`, `pack` | to find things on the player's disc |
| Joint numbers, clip numbers, material words, two play sizes, 13 short lengths at the hands, places in the Yoshi pictures | recipes, `table.rs`, `names.rs` | facts about the games that a converter needs |
| Libraries | `Cargo.toml`, `THIRD-PARTY.md` | compression, checksums, JSON, `libm`, Ctrl+C, free space |
| Two fonts, Inter and Rajdhani | `ui/` | Open Font License |

The loader's machine code, the small letters it shows and its message are ours. Its source, in C and assembler, is in `loader/`, with a README of its own. It gives exactly the `loader.json` that the program uses.

Nintendo's models, pictures, animations, sounds and program code are not in here and must never be.

## Tests so far

Only what was really done. "Real discs" means both USA discs. A row without a version was done with 2.0.0. Version 2.0.2 still makes the same mod files, see the last row for Linux with real discs.

The window of 2.0.0 and 2.0.1 did not work: a typing mistake in `app.js`, made after the window had been tested. Nothing was published with it. Since 2.0.2, `tests/window.mjs` opens the window in a browser on every system. If you change anything in `ui/`, run it, and go through the whole window once by hand.

| System | What | Result | When, how often |
|---|---|---|---|
| Linux x64, real discs | Export of all 77 characters: same content as version 1.0 in 154 of 154 `.glb` files, largest difference 5e-13 | right | 26 Dec 2026, once. All 564 files repeated from the disc image: identical |
| | An export opened in Blender 5.0.0, without a window | 95 joints, 145 clips, 3 pictures | once, Funky Kong |
| | All 17 characters against the older Python converter | 135 of 135 character files and 17 of 17 menu files identical | once, plus the match codes of three selections |
| | The mod from: folder, Wii `.iso`, `.rvz` without compression and with Zstandard; the other game as `.iso`, `.rvz` with Zstandard and with LZMA2, `.gcz` | always match code E8FF8FE2 | once each; the `.iso` pair four times |
| | The same in two folders, with 1 and 8 threads, and as the musl build | identical files | once each |
| | DolphinTool of Dolphin 2503 (from a Linux package) and 2609b (from Flatpak, found by the program itself) | `convert` works, nothing left in Dolphin's own folder | 2503: every image above that needs it. 2609b: one export |
| | Project Rio 2.3.0, offline: menus, a 3-inning game with five new characters, then a normal game in the same sitting. All players' files, stats, hitboxes and the loader were compared in memory during the game | right. The normal game uses only the original files | twice, with ten different new characters, once with the `.rvz` as the game. In the first run the test list had more decimals for the strike zone of King K. Rool than the program (difference below 0.000001) and reported that |
| | Version 2.0.2: the window in Firefox and Chromium, with both disc images. Discs mixed up; no DolphinTool, then one chosen; export of one; stop; build of all 17; match code and *Copy*; remove; quit | right, no script error, nothing left behind. The export and the mod match `checksums/` | once in each browser, 26 Dec 2026. *Show the folder* was not tried |
| | Cut off, changed and wrong discs, wrong numbers, too little space, Ctrl+C, SIGTERM and SIGHUP while the disc is being opened | refused or stopped, nothing left behind | once each |
| | Version 2.0.2: the mod with all 17, with and without the new hitboxes; the export of all 77 | E8FF8FE2 and BDFE6324, mod files as in 2.0.0. Exports as in 2.0.0, except that the `.glb` files no longer name the version of the program | once |
| Linux x64, no disc | The loader built from its source, with freshly fetched tools | exactly `loader.json` | 26 Dec 2026, several times |
| | All automatic tests, and the workflow's Linux steps run by hand | pass | several times |
| Windows x64, macOS (Apple chip, and Intel through Rosetta), Linux x64, on GitHub's computers, no disc | The workflow: all automatic tests with the calculation checksums, and a first use of the program | pass on all | once, 26 Dec 2026, version 2.0.0 |
| macOS 27.2.1, Apple M5 Max, real discs (the other game's `.iso`, the unpacked Wii folder), version 2.0.0 from the workflow, command line | All 17 characters, in two folders, one with accents in its name; and once with `--stock-hitboxes` | E8FF8FE2 twice, BDFE6324. All mod files match `checksums/` | 26 Dec 2026, once |
| | Export of 74 and 84 | 15 of 15 files match the `checksums/` of 2.0.0 | once |
| | 74 opened in Blender 5.3.1, without a window | 95 joints, 145 clips, 3 pictures | once |
| | Wrong disc, missing file, a text file named `.iso`, no DolphinTool, a folder without write access; the Wii `.iso` without DolphinTool | clear messages, right exit codes | once |
| | `remove` | nothing left, both discs unchanged | once |
| Linux x64, real discs, version 2.0.0 from the workflow | The mod from both disc images, then `remove` | E8FF8FE2, discs unchanged, nothing left | once |
| Windows, real discs | | | not done yet |

The older Python export (1.0) was used with real discs on a Mac with Apple's chip and on Windows 11, by others. The content was the same as on Linux, but the files were not: other last digits. That is why the rules above exist.

What the automatic tests cover: messages and exit codes; the window in a real browser (77 characters, both folders, every button that chooses something, a refused file, *Quit*, no script error); its protection; `remove`; RVZ files in 24 forms that the test writes itself, and 400 damaged ones; the calculation checksums; and a search for long runs of data in the source files.

## Open points

- Windows: only the automatic tests ran there, nothing with real discs.
- The new test of the window has only run on Linux so far. It is in the workflow for all three systems.
- macOS: not tried are the window, the system's warning at the first start, DolphinTool with a Wii image, a game in Rio, and a real Intel Mac.
- The search for DolphinTool on Windows and macOS: written after reading Dolphin's source, not tried.
- In Rio itself, fielding and dives with the new hitboxes were not tested.
- Rio saves the base character in its statistics. That is why the mod is only for "No Game Mode".
- Export: facial expressions, sounds and Miis are missing, and 54 of the 145 clips have no known meaning.
