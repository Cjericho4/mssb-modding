# MSSB Clone Maker

**Put extra copies of your favourite characters into Mario Superstar Baseball.** Four Marios in
four colours, a team of King Boos, a Peach in your own painted outfit, a Mario who moves like
Luigi: the Clone Maker builds a new copy of your game where other characters' slots hold the
clones you design. Play it in Project Rio or Dolphin.

<p align="center">
  <a href="https://github.com/Cjericho4/mssb-modding/releases/latest"><b>⬇ Download the latest release</b></a>
  &nbsp;·&nbsp; Windows and Mac &nbsp;·&nbsp;
  <a href="tools/clonemaker/README.md">User guide</a>
  &nbsp;·&nbsp;
  <a href="https://github.com/Cjericho4/mssb-modding/issues/new/choose">Report a problem</a>
</p>

<p align="center">
  <img src="docs/clone-maker.png" alt="The Clone Maker window before a game is chosen: the clone dock on the left, the stage for the clone's 3D model in the middle, and the clone's settings on the right" width="720">
</p>

> **Beta.** Clones of Mario, Peach, King Boo, Donkey Kong, Bowser, Boo and Dry Bones, and games mixing
> several of them, have been played in Project Rio. See the [known issues](tools/clonemaker/README.md#known-issues).

## What you can do

- **Clones in any colour.** Pick a character, pick which slots it takes over, and give each copy its
  own colour. A 3D preview shows the clone as it looks in the game; turn it round to check every
  side, or see every texture before and after.
- **Several characters in one game.** Mario recolours on the Toad colours and King Boos on the Shy
  Guy colours, all at once.
- **Your own textures.** Export a character's textures as pictures, paint them in any paint
  program, and give a clone your version.
- **Character identity.** Each clone can use the source character’s voice, size, chemistry,
  menu name and picture.
- **Stats for each clone.** Give two copies of the same character different gameplay ratings.
  A clone can also inherit the source character’s stats or the original slot’s stats.
- **Animations from another character.** Make a clone move like someone else (characters whose
  skeleton fits are offered; not well tested yet).
- **Open characters in Blender.** Export any character's textured model, skeleton and animations
  to a file Blender opens.
- **Safe.** Your original game is never changed; the Clone Maker saves a new `.iso` next to it.

## Quick start

1. **Download** `MSSB-Clone-Maker.exe` (Windows) or `MSSB-Clone-Maker-Mac.zip` (Mac) from the
   [latest release](https://github.com/Cjericho4/mssb-modding/releases/latest). Nothing to install.
2. **Choose your game**: your own Mario Superstar Baseball (USA) `.iso`.
3. **Set up your clones**: the character to clone, the slots it takes, a colour for each. A short
   tour shows you around the first time.
4. **Create Patched Game**, then open the new `.iso` in Project Rio or Dolphin and put the clones on
   your team.

The [user guide](tools/clonemaker/README.md) walks through every option, with troubleshooting.
The app shows a **New version** button when an update is out, and a **Feedback** button to report
problems or ideas.

You need your own copy of the game. Share team JSON files and keep your game image on your own machine.

For private matches in Project Rio 2.2.0, open **Game plan** in Clone Maker.
Both players need identical finished game images. Exchange the saved matchup, compare the matchup IDs,
and use **Fast Reset from HUD** in a **No Game Mode** lobby. Use the original game for ranked play.
A private Mac-to-Linux match showed both players the same blue and green Mario clones. See the
[guide to saving two teams for Rio](tools/clonemaker/README.md#save-two-teams-for-project-rio).

---

## For developers

This repository also holds the tools the Clone Maker is built on. They rely on what the
[mssb-dtk](https://github.com/Cjericho4/mssb-dtk) decompilation found out about the game.

| Folder | What it is |
|---|---|
| `tools/clonemaker` | The Clone Maker: Rust core (`core/`) and Tauri window (`app/`) for Windows, Mac and Linux. Contract between them: [API.md](tools/clonemaker/API.md); design notes: [core/README.md](tools/clonemaker/core/README.md). |
| `tools/datamap` | List, extract and replace the game's files; stats, sounds and animations ([README](tools/datamap/README.md)). |
| `tools/uniforms` | Uniform Maker: put one image on all 54 characters, then export it. Early test version for Windows and Mac ([download](https://github.com/Cjericho4/mssb-modding/releases/tag/uniform-maker-test-1), [how to start](tools/uniforms/docs/START_HERE.txt)). |
| `tools/player-tag` | A small code that lets two copies of a character wear different textures ([README](tools/player-tag/README.md)). |
| `tools/modding` | The original Python clone patcher (the reference the Rust core is tested against), the recolour audit and small inspectors. |

Test builds of every change are under [Actions](https://github.com/Cjericho4/mssb-modding/actions)
(artifacts, GitHub login needed).

### Making a release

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
[that file in mssb-dtk](https://github.com/Cjericho4/mssb-dtk/tree/main/.agent). Developer helpers that
read the decompilation (e.g. `tools/datamap/dev_tables.py`) expect a built mssb-dtk checkout next
to this one (`../mssb-dtk`) or at `$MSSB_DTK`.

Put the extracted game at `orig/GYQE01/` (ignored by git) for the tests that need it, e.g.
`python3 tools/clonemaker/difftest.py`.

## License

MIT (see [LICENSE](LICENSE)). The bundled fonts are under the SIL Open Font License (their
`OFL-*.txt` files). Mario Superstar Baseball and its characters belong to Nintendo; this project is
not affiliated with Nintendo.
