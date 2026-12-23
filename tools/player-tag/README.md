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
| `build.sh` | Builds the first from the second. `BINUTILS` points to `powerpc-eabi-as` |

Everyone in a game needs the same code and the same pack. It has completed offline games and one private NetPlay game. It is not for ranked games.

[What we tested, with pictures](https://mssb.coltonjbradshaw.com/characters/gecko/)
