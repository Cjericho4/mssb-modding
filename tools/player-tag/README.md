# Player tag

A small Gecko code that lets every player in a lineup wear different textures, even two copies of the same character. It runs on the official
Project Rio 2.3.0 with an unmodified USA disc.

**How it works:** Rio finds a custom texture by a name it computes from the texture's bytes. When a player's model loads, the code writes the
player's place in the lineup into one spare byte of each of that model's textures. Rio then sees different textures, and a texture pack can hold a picture for each place.

- Tag = `0x10 + team * 9 + batting row`, so `0x10` to `0x21`. Team 0 is the port 1 player. No original texture has these values in that byte.
- A pack belongs to one matchup. Swap it for the next game, or it dresses whoever has the same character in the same place.
- Exhibition games only. If any check fails, the textures stay as they came off the disc.

| File | What it is |
|---|---|
| `universal.txt` | The code to paste into Rio |
| `universal.s` | Its source, with comments |
| `character.txt`, `character.s` | Another code: every character on its own, see below |
| `codes-entry-character.json` | Its entry for the shared list of codes |
| `build.sh` | Builds the `.txt` files from the sources. `BINUTILS` points to `powerpc-eabi-as` |

Everyone in a game needs the same code and the same pack. It has completed offline games and one private NetPlay game. It is not for ranked games.

## Every character on its own

Many characters share pictures in the game: all Toads the same trim, Luigi and Baby Luigi the same bat. A normal texture pack cannot tell them apart. `character.txt` writes the
character's number, not his place in the lineup, into the pictures that are shared, and only into those. So one pack fits every game, and copies of one character look the same.
Uniform Maker writes such packs and puts the code into the folder.

- **Pack without the code:** the uniforms are there, only touch-ups made for one character on a shared picture are missing.
- **Code without such a pack:** nothing changes. Other packs keep working, except for shared pictures.
- **One code at a time.** All codes here hook the same place, 0x80017814. The loader for extra characters does not touch that place or anything near it, and this code writes only into the
  pictures of the model that was just loaded. The two have not been tried together in Rio.
- Checked in a PowerPC emulator with every picture of all 54 characters, near and far: 1,590 pictures, 575 new names, none equal to an original name, to another character's or to a name of
  the other codes. No color changes by more than 12 of 255, in 8 x 4 pixels of a picture.

Everyone in the game needs the same code and the same pack. Not for ranked games.

[What we tested, with pictures](https://mssb.coltonjbradshaw.com/characters/gecko/)
