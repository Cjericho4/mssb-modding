# The loader

The code that runs inside Mario Superstar Baseball while the mod is on. It gives the new characters their files, their page on the team screen, their names, pictures, numbers, chemistry, hitboxes and voices. All other characters stay as they are.

`pages.s` is a piece of its own: the extra pages of stadiums. It does not need the loader, and the loader does not know it. See *Pages of stadiums* in `../DEVELOPING.md`.

Everything here is our own work. There are no foreign headers: `page.c` defines the few types it needs itself. `build.py` turns the files into `../app/data/loader.json` and `../app/data/pages.json`, and the program puts them into the mods.

**Contents:** [Files](#files) · [How it starts](#how-it-starts) · [Where it hooks the game](#where-it-hooks-the-game) · [Memory](#memory) · [Limits](#limits) · [Build it](#build-it)

## Files

| File | What it does |
|---|---|
| `root.s` | the first code that runs, called from the start of `main()`; and two small helpers |
| `guard.c` | checks that nothing else changed the game, puts the hooks in, and checks them again in every frame |
| `boot.s` | the piece that runs every frame, and the one that runs when a part of the game was loaded |
| `files.s` | a new character loads his own body, animations, hands, bat and glove |
| `page.c` | the second page, names, pictures, stats and chemistry |
| `glue.s` | between the hooks and `page.c`: saves the registers |
| `hitbox.c`, `hitbox.json`, `module.h` | own hitboxes: the code, the names of the numbers and its two hooks, and what it shares with `page.c` |
| `sound.c`, `sound.json` | own voices: the code, the numbers it gets per character, and its six hooks |
| `page_hooks.txt` | the hooks that call `page.c` |
| `pokes.txt` | 26 places where only one instruction is changed |
| `font.txt`, `message.txt` | letters and text of the stop screen |
| `pages.s` | the extra pages of stadiums, their files and music. Only in mods with stadiums |
| `build.py` | makes `loader.json` and `pages.json` from all this |

`../app/src/pack.rs` joins `loader.json` with the characters of a mod: it adds their tables, numbers and pictures, and works out all branches.

## How it starts

1. The mod file (`customs.xml`) puts one block of code and data at the top of memory, tells the game that memory ends below it, and changes one instruction: the first of `main()`.
2. `guard_install` checks three things: the block is complete; the game's archive has the size that belongs to this mod; all 70 places in the main program still hold the original instructions. If one of them is wrong, nothing is hooked and the original game runs.
3. If all is right, it writes the hooks.
4. `menus.rel` and `game.rel` are loaded later. At that moment `guard_link` checks each place there and hooks it.
5. In every frame all hooks are checked, from two places in the main loop. If another code took one away, the game stops with a message. Going on could mix two codes.

## Where it hooks the game

The two lists name every address with a remark. In short:

| What | Where | Why |
|---|---|---|
| Files | `files.s`, `pokes.txt` | the code that loads bodies, animations and hands reads a "file ID" that is our own, not the character ID. For IDs that the game does not have, it gets the entry from our table |
| Size of the buffers | `files.s`, 0x8001A40C and 0x8001A69C | the game reserves memory for the biggest file of a match. Ours count too |
| Special cases of a model | `files.s`, from 0x800114A0 | the game treats some characters' joints in a special way. That must not happen to a new one with his own skeleton |
| Team screen and star menu | `page_hooks.txt` | here a new character needs an ID of his own. While one of these functions runs, he borrows the ID of somebody whom nobody has picked; `page.c` explains it |
| Pictures in menus and in the match | `page_hooks.txt`, hooks 6 to 8, 12 and 13 | his head and his name |
| Chemistry in a match | `page_hooks.txt`, hooks 15 to 17 | runner and batter, throws between fielders |
| Hitboxes | `hitbox.json` | a fielder's record when it is filled; the batter's two rows in the game's tables while he bats |
| Voices: loading | `sound.json`, 0x80021638 and 0x80021848 | the place in the roster decides whose sound file is read; the menu gets its own file with our voices added |
| Voices: playing | `sound.json`, the other four | the game knows a voice by character ID, and ours have the ID of their base. `sound.c` finds out who speaks from the caller and gives the game our number. If a voice is not in memory, the game's own number stays |

In the roster of a match, and so in Rio's statistics, he keeps the character ID of his base.

## Memory

| Where | How much | What |
|---|---|---|
| top of memory, ends at 0x817FD9C0 | 194 KB with all 17 characters | code, tables, pictures. The game gets that much less |
| 0x817FD5C0 | the last 1 KB of it | the "root": always at the same address, see `struct Root` in `guard.c` |
| each roster row, +6 | 1 byte | which new character this is. The game does not use the byte |
| each player's record on the field, +0x253 | 1 byte | the file ID. The game does not use the byte |
| 0x803C675C | 18 bytes | the same mark for the picks on the team screen |
| the record of a picture on the screen, +0xA9 | 1 byte | whose picture it is, so that `page.c` can show ours |

Numbers that are borrowed for a moment (a row of the stat table, the sizes in the file table, the rows of the batting tables) are put back afterwards.

## Limits

- Only for the USA version (GYQE01, revision 0), and only tested in Project Rio 2.3.0. `page.c` looks at one address of Rio's own code there.
- At most 19 new characters, 8 colour groups, and 9 KB of menu pictures per character.
- New characters cannot be captains.
- It cannot run together with another code that changes the same places. It notices that and stops.
- The code runs from an address that is not known when it is compiled. So the C files must not have static variables, strings, float constants or `switch`. `build.py` stops if the compiler puts something outside the code.

## Build it

You need Python 3, and three tools that the decompilation project [mssb-dtk](https://github.com/ProjectRio/mssb-dtk) uses as well. Its own script fetches them:

```
git clone https://github.com/ProjectRio/mssb-dtk.git
cd mssb-dtk
mkdir -p build/tools
python3 tools/download_tool.py wibo build/tools/wibo --tag 1.0.0-beta.5
python3 tools/download_tool.py compilers build/compilers --tag 20250812
python3 tools/download_tool.py binutils build/binutils --tag 2.42-1
```

| Tool | Version | For |
|---|---|---|
| Metrowerks C compiler for GameCube, `GC/2.6/mwcceppc.exe` | 2.4.7 build 107 | the C files. It is not ours and not free software; we only name it |
| wibo | 1.0.0-beta.5 | starts that Windows program on Linux |
| GNU binutils for PowerPC | 2.42 | the assembler files |

Then, in this folder:

```
python3 build.py --dtk PATH/TO/mssb-dtk --check     # are the two files what this source gives?
python3 build.py --dtk PATH/TO/mssb-dtk             # write them
```

With these versions, the result is exactly the `loader.json` in this repository, byte for byte (SHA-256 `f4bcde3d...bb11e6`). Tried on 26 December 2026 on Linux x64, with tools fetched by the commands above. Everything in `loader.json` comes from the files in this folder. Other compilers and other systems were not tried.

A change to the loader changes the match code of every mod. So raise the version of the program, and write new checksums as `../DEVELOPING.md` describes.
