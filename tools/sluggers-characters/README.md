# MSSB + Sluggers DLC

One program for the characters of Mario Super Sluggers (Wii, USA), from your own disc:

1. **Export for Blender:** all 77 characters as `.glb` files with model, bones, weights, textures and 145 animation clips, and their sounds as `.wav` files. Or only the sounds.
2. **Build the mod:** 17 of them with their own voices, and Miis in 12 colours, on a second page of the team screen in Mario Superstar Baseball (GameCube, USA), for Project Rio. Nobody is replaced and no disc is changed. The ten stadiums of Super Sluggers come along with their music and hazards, on extra pages of the stadium menu, six of them also at night. A page *Mods* in the main menu has the settings. Everybody with the same version gets the same mod.

Until version 3.1.0 it was called Sluggers Characters. Versions 1.0 and 2.0 are newer than those. The file was called `sluggers-characters` up to 1.0, and is `MSSB + Sluggers DLC` now.

It is one file for Windows, macOS or Linux. Start it, and its window opens in your browser. Choose your two disc images and the characters. It works without internet, and nothing about you or your discs leaves your computer. At the start it asks GitHub if there is a newer version; `--no-updates` switches that off.

A Wii disc is encrypted. The program does not contain what unlocks it: your own Dolphin does that part, or you convert the image to `.rvz` in Dolphin first. See part 3 of the guide.

| File | What it is |
|---|---|
| `GUIDE.md` | for people: the steps, how to check the result, known problems |
| `AGENTS.md` | the same for an AI agent. The program also prints it: `sluggers-characters agent-guide` |
| `DEVELOPING.md` | for people who want to work on the program |
| `MEMORY.md` | for people who write other mods or Gecko codes: which memory of the game this mod uses, and what is left |
| `checksums` | SHA-256 of everything that comes out, to compare two computers. No game files |
| `app` | the source code, in Rust. `cargo build --release` makes the program |
| `loader` | the source of the code that runs inside the game, in C and assembler |

The program contains no game data. You need your own copy of each disc. What it writes contains Nintendo's work and is for your own use: do not share or upload it.

Not connected with Nintendo. Much of the file format was worked out before us by the people behind the [format notes](https://thatsrightigame.com/sluggers/format_docs/), [Sluggies-dat-tools](https://github.com/Jaws-git/Sluggies-dat-tools) and [MSSB-Export-Models](https://github.com/roeming/MSSB-Export-Models). Thank you.

## Tested

With real discs on Linux, on Windows 11 and on a Mac with Apple's chip: all three gave exactly the same mod. Whole games without a network were only played on Linux, in Project Rio 2.3.0. Short games without a network were also played on Windows and on a Mac. Short online games, some of them between Windows and a Mac, were played in our own test version of Project Rio, not yet in the official one. Versions 2.0 and 2.1 with their hazards, nights and settings were only tried on Windows 11 so far, and not online. The details, and what was not tested, are in part 10 of the guide and in `DEVELOPING.md`.

## Credits

The way to bring a stadium of Super Sluggers into Superstar Baseball follows the stadium porting guide by Thanners. The stadium part of this program is built on its converter.

Character stats, chemistry and hitboxes by clutch, used with permission: all batting, pitching, running and fielding numbers of the 17 characters, all their chemistry, and the hitboxes. Only the body heights and the numbers for being hit by a pitch are by this project. `app/data/character_numbers.json` says for every character what comes from whom.

The places that are changed to leave out the hazards of the older game's stadiums are those of Project Rio's Gecko code for hazardless stadiums.

## Licence

Our code and texts are under the MIT licence, see `LICENSE`. No code was copied from the tools above. The libraries inside the program and the two fonts have their own licences, see `THIRD-PARTY.md`. The licence does not cover what you export or build: that contains Nintendo's work.
