# MSSB mod tools

**Free tools for modding Mario Superstar Baseball (GameCube) and playing the result in Project Rio.** New characters, new stadiums, your own uniforms, your own ball parks.

<p align="center">
  <img src="https://mssb.coltonjbradshaw.com/sluggers-characters/stadiums/page-2.jpg" alt="Select Ball Park with a second page: six stadiums from Mario Super Sluggers, beside the ones of the game" width="640">
</p>

| Tool | What it does | Get it |
|---|---|---|
| **Sluggers Characters** | Adds 17 characters and ten stadiums from Mario Super Sluggers on extra pages of the menu. Nobody and nothing is replaced. Also exports all 77 characters for Blender, with sounds. Windows, Mac and Linux | [Guide and download](https://mssb.coltonjbradshaw.com/sluggers-characters/) |
| **Park Editor** | Repaints the ball parks, with a 3D preview, and moves the outfield walls. Test version, Windows | [Guide and download](https://mssb.coltonjbradshaw.com/park-editor/) |
| **Uniform Maker** | Turns one picture into a uniform on all 54 characters. Test version, Windows and Mac | [Guide and download](https://mssb.coltonjbradshaw.com/uniform-maker/) |
| **Clone Maker** | Makes a copy of your game where some characters are replaced by copies of others, with their own colours, stats and names. [Paused](https://github.com/Cjericho4/mssb-modding/issues/66), but it works. Windows and Mac | [Guide](tools/clonemaker/README.md) · [Download 0.9.0](https://github.com/Cjericho4/mssb-modding/releases/tag/v0.9.0) |
| **Player tag** | A small Gecko code that lets two copies of the same character wear different textures, without replacing anybody | [Read more](tools/player-tag/README.md) |

Running a draft league? [League Desk](https://github.com/Cjericho4/mssb-league-desk) is a season manager built around Project Rio, in its own repository.

**You need your own copy of the games.** There are no game files in this repository or in the downloads. Mods for new characters and stadiums are for *No Game Mode* only, never for ranked games. What the tools make from your disc is for your own use: please don't share or upload it.

## What's next, and how to help

The **[roadmap](https://github.com/Cjericho4/mssb-modding/issues/66)** shows what is planned. Every line is an issue you can comment on.

- **You have a Windows PC or a Mac?** [Try one of these](https://github.com/Cjericho4/mssb-modding/issues?q=is%3Aopen+label%3Aneeds-pc-or-mac). No programming needed.
- **You have an opinion?** [These questions](https://github.com/Cjericho4/mssb-modding/issues?q=is%3Aopen+label%3Aquestion) are open.
- **Something is broken?** [Report a problem](https://github.com/Cjericho4/mssb-modding/issues/new/choose).

---

## For developers

The tools rely on what the [mssb-dtk](https://github.com/ProjectRio/mssb-dtk) decompilation found out about the game.

<<<<<<< HEAD
| Folder | Branch | What it is |
|---|---|---|
| `tools/sluggers-characters` | [`sluggers-characters`](https://github.com/Cjericho4/mssb-modding/tree/sluggers-characters/tools/sluggers-characters) | Sluggers Characters, in Rust. Start with `DEVELOPING.md`. Pull requests go to this branch |
| `tools/stadium` | [`claude/park-editor`](https://github.com/Cjericho4/mssb-modding/pull/45) | Park Editor, in Rust |
| `tools/uniforms` | [`claude/uniform-maker`](https://github.com/Cjericho4/mssb-modding/pull/47) | Uniform Maker, in Rust |
| `tools/clonemaker` | `main` | Clone Maker: Rust core (`core/`) and Tauri window (`app/`). [API.md](tools/clonemaker/API.md), [core/README.md](tools/clonemaker/core/README.md) |
| `tools/datamap` | `main` | List, extract and replace the game's files; stats, sounds and animations ([README](tools/datamap/README.md)) |
| `tools/player-tag` | `main` | The player tag code ([README](tools/player-tag/README.md)) |
| `tools/modding` | `main` | The original Python clone patcher (the reference the Rust core is tested against), the recolour audit and small inspectors |
=======
| Folder | What it is |
|---|---|
| `tools/clonemaker` | The Clone Maker: Rust core (`core/`) and Tauri window (`app/`) for Windows, Mac and Linux. Contract between them: [API.md](tools/clonemaker/API.md); design notes: [core/README.md](tools/clonemaker/core/README.md). |
| `tools/datamap` | List, extract and replace the game's files; stats, sounds and animations ([README](tools/datamap/README.md)). |
| `tools/uniforms` | Uniform Maker: put one image on all 54 characters, then export it. Early test version for Windows and Mac ([download](https://mssb.coltonjbradshaw.com/uniform-maker/#get), [how to start](tools/uniforms/docs/START_HERE.txt)). |
| `tools/player-tag` | A small code that lets two copies of a character wear different textures ([README](tools/player-tag/README.md)). |
| `tools/modding` | The original Python clone patcher (the reference the Rust core is tested against), the recolour audit and small inspectors. |
>>>>>>> origin/main

Test builds of every change are under [Actions](https://github.com/Cjericho4/mssb-modding/actions) (artifacts, GitHub login needed).

### Making a Clone Maker release

1. Set the same new version in `tools/clonemaker/app/tauri.conf.json` and `tools/clonemaker/app/Cargo.toml`
   (and the `mssb-clone-maker` entry in its `Cargo.lock`).
2. Write the release notes: copy [release-notes/TEMPLATE.md](release-notes/TEMPLATE.md) to
   `release-notes/v0.2.0.md` and fill it in (what's new, fixes, known issues, how to update).
   Update the [Known issues](tools/clonemaker/README.md#known-issues) in the user guide to match.
3. Commit and push, then `git tag v0.2.0 && git push origin v0.2.0`. Both build workflows check that the
   tag matches the version and that the notes file exists, run the tests, and publish the release
   `v0.2.0` with those notes, the Windows exe and the Mac zip.

### How it relates to mssb-dtk

The game knowledge (addresses, table layouts, formats, the evidence behind them) lives in the
decompilation repository's `.agent/` docs; a comment here that says `.agent/stats.md` means
[that file in an older state of mssb-dtk](https://github.com/Cjericho4/mssb-dtk/tree/5aa673530c5af34cb56412b9c66f6a65e0926fab/.agent). Developer helpers that
read the decompilation (e.g. `tools/datamap/dev_tables.py`) expect a built mssb-dtk checkout next
to this one (`../mssb-dtk`) or at `$MSSB_DTK`.

Put the extracted game at `orig/GYQE01/` (ignored by git) for the tests that need it, e.g.
`python3 tools/clonemaker/difftest.py`.

## License

MIT (see [LICENSE](LICENSE)). The bundled fonts are under the SIL Open Font License (their
`OFL-*.txt` files). Mario Superstar Baseball and its characters belong to Nintendo; this project is
not affiliated with Nintendo.
