# The memory that this mod uses

For everybody who writes another mod or a Gecko code for Mario Superstar Baseball (USA, GYQE01) and wants both to run together. Version 2.2.0, the mod with everything, which is the only one that the program builds unless it is told otherwise. Addresses are those of the running game. A range is given without its last address: `80000000`-`80000010` are 16 bytes.

**In short:** keep out of the ranges under [Where our code and data stand](#where-our-code-and-data-stand) and [Variables](#variables), do not change an instruction that is listed under [Changed instructions](#changed-instructions), and look at [What is left](#what-is-left-for-others) before you take memory at the top.

## Where our code and data stand

These ranges are ours from the start of the game to its end.

| Range | Bytes | What |
|---|---:|---|
| `817A9420`-`817FD9C0` | 345,504 | the loader, the tables and pictures of the characters, the page *Mods*. The word at `80000034`, where memory ends for the game, is lowered to `817A9420` for it |
| `817FD9C0`-`817FDDC0` | 1,024 | left empty on purpose: what the game reads at its start stands behind it, and moves down when a mod adds files to the disc |
| `8003E8D8`-`8003F224` | 2,380 | the pages of stadiums, with their variables, in `loadSaveSlotTask`, which only the demo discs start |
| `8003AECC`-`8003AFB8` | 236 | the drop spot of a fly ball in the tall grass of Luigi's Mansion, in `unused_loadSaveTask` |
| `8003AFB8`-`8003B0EC` | 308 | the sounds of the hazards, in the same unused task |

The size of the block at the top depends on the characters in the mod and grows with new versions. Read the word at `80000034` in place of counting on a number.

## Variables

The game sets these places to 0 when it starts. They hold something only while the game runs.

| Place | Bytes | What |
|---|---:|---|
| `803C664C` | 4 | choosing characters: what is held |
| `803C6650` | 4 | the hazards: `4E4F485A` ("NOHZ") = none. Read when a stadium is loaded. Other codes may write it |
| `803C6654` | 8 | the page *Mods*: rule of selection (0 MSSB, 1 Hybrid, 2 MSS), one Yoshi per team, chosen row, page open, line, random stadium, chemistry, what was changed for it |
| `803C675C` | 18 | which new character a place on the team screen holds, 9 bytes for each side |
| each row of the roster, + 6 | 1 | which new character this is, 0 = one of the game's |
| each player's record on the field, + 0x253 | 1 | the number of his files |
| a picture on the screen, + 0xA9 | 1 | whose picture it is |

The last three are bytes that the game itself leaves alone. In the hole `803C664C`-`803C66B0`, everything from `803C665C` on is free.

These numbers of the game are changed for a moment and put back: a character's row in the table of statistics, the sizes of files, the rows of the batting tables. The chemistry of characters with themselves and their variants is changed while that setting is on. The hazards write into the ball, the fielders and the cameras of the match that is running, as the game's own hazards do; in the blackout of Peach Ice Garden also to `80862788` and `808938D0` (the trail of the ball).

## Changed instructions

At its start the loader compares every place with the original. If one of them holds something else, the mod switches itself off and the original game runs. While the game runs, it checks its hooks in every frame and stops the game with a message if one is gone. So a code that changes one of these places does not work together with the mod, not even in part.

**In the main program, from the start** (46 hooks and 31 places where one instruction is different). `80009180` is the first instruction of `main()`:

```
80009180 800092D4 80009344 8000E970 8000EC7C 800114A0 80017634 80017C38
80017F4C 8001A40C 8001A69C 8001BA38 8001C5D0 8001D348 8001FD1C 80021518
80021638 80021848 80021C28 80021D94 80024CA4 80024CE8 800363D8 800426DC
80042BEC 8004617C 800471F0 80047CE0 80047FE0 80050760 80050F74 8005138C
80057C08 80057CA8 80060184 80061B98 80061B9C 80062368 800628D4 80065DEC
80066EA8 80069854 800698F4 80071930 800A70DC 800C836C
```

```
80013698 80013AE4 80015504 80015544 80015584 800156B8 8001583C 80015874
800158B4 80016418 80016428 800164BC 800164D4 80016504 80016538 800167C8
800167E0 80016810 80016844 800173B4 800173EC 800174D8 80017508 8001751C
80017650 80017704 80017D48 80017D64 80021BDC 80021CCC 8004AC20
```

**The pages of stadiums** (7), **the drop spot in the grass** (`8003568C` belongs to the page *Mods*) **and choosing characters:**

```
800092E4 8001CC0C 8001CEBC 8001EED8 8003568C 80050784 800513B8 800625A4
800A70FC 800A89F8 800A8D4C
```

**In the menus**, as soon as `menus.rel` is loaded:

```
80641C38 80643570 8064357C 8064F35C 8064F378 8064F58C 8064F948 8064F954
80650144 80650384 806C06BC 806C182C
```

**In a match, a minigame or practice**, as soon as `game.rel` is loaded:

```
806534BC 8068CD5C 806AA60C 806AABF4 806AACE0 806AADD8 806ACEF4 806ADC34
806B41C0 806C88A4 806CC6C0 806CF2B4 806D0EDC 806D59A4 806DA198 806EAF50
806ECD84 806EE600 806F2D68 806F31B8 806F3338 80798620 8079C26C 8079CBD4
```

**Only in some cases:**

| Place | When |
|---|---|
| `807C20B0` | the function that sets up Mario Stadium, in one of our stadiums with hazards |
| `80693664` | how high above the ground the game looks for it, in DK Jungle |
| `80707CB8` | hazards switched off, in a stadium of the game |
| `80724428` | hazards switched off, in a stadium of the game |
| `80739A28` | hazards switched off, in a stadium of the game |
| `80736D08` | hazards switched off, in a stadium of the game |
| `807343A4` | hazards switched off, in a stadium of the game |
| `807343B0` | hazards switched off, in a stadium of the game |
| `8070FC30` | hazards switched off, in a stadium of the game |
| `8071339C` | hazards switched off, in a stadium of the game |
| `807C9964` | hazards switched off, in a stadium of the game |
| `807C9998` | hazards switched off, in a stadium of the game |

The last ten are the same changes as in Project Rio's code for hazardless stadiums; a place that holds something else already is left alone, so both work together.

## The game's own free memory

Besides the block at the top, the mod takes nothing from it during a match in one of the game's own stadiums. *Select Ball Park* reads the pictures of another page into free memory (about 510 KB) and copies them when they are complete. *Practice* makes its buffers as big as the biggest new character needs, 277 KB more than before. A new stadium is loaded in the place of Mario Stadium, and with its hazards comes one more file, which holds their models, their animations and their code. It is gone again with the match, and has no fixed address.

That file takes at most 490 KB: DK Jungle and Yoshi Park at night are the biggest, most others take 100 to 390 KB. In more than a hundred test matches in these stadiums, with teams drawn by chance, 765,000 to 2,140,000 bytes of the game's memory were free when the first batter stood at the plate. It was not measured with the biggest characters up to the results of a match, where the game needs more.

## What is left for others

- **At the top:** together all mods should not take more than 512 KB, from `8177DDC0` on; the heap is fullest when the results of a match are shown, and the game does not notice when it is full. This mod uses 346,528 of these 524,288 bytes, so 177,760 are left. Two mods that both lower the word at `80000034` have to agree: the second one goes below the first.
- **Free code blocks that this mod does not touch:** `80005600`-`80006C48` (exception table), `80006C60`-`80008DCC` (exception index), `8001DEA4`-`8001E0D8`, `8001E488`-`8001E784`, `8003B0EC`-`8003B5B0` (behind our sounds), `800B1468`-`800B1500`.
- **Free places for variables that it does not touch:** `80158744`-`8015C740`, `80366318`-`80366AE0`, `80367360`-`8036C400`, `803C5284`-`803C5EA4`, `803C5F94`-`803C6028`, `803C60FC`-`803C639C`, `803C665C`-`803C66B0`, `803C7904`-`803C7994`, `803CB4FC`-`803CB5FC`.
- **Project Rio** has `80001800`-`80003000` for its code handler and `802EBF80`-`802ECF80` for the variables of its codes. Nothing of the mod stands there.
- **On the disc** the mod puts its files behind the end of `ZZZZ.dat` and makes `mario_01_h.adp` longer. Another mod that adds to one of these files does not fit to it.

## Known clashes

`$Captain Placement` changes three of our places (`80060184`, `80066EA8`, `80069854`). The program warns about it.
