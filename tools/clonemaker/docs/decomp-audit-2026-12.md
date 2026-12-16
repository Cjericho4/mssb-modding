# Clone Maker audit against nlopez99/mssb-decomp

## Follow-up against LittleCoaks, 2026-12-12

Use this table for the current status. The original findings below describe
the earlier build. The IDs in the first column refer to section (c).

I checked the [LittleCoaks source tree and local ports](https://github.com/Cjericho4/mssb-dtk/tree/b563b656ebf0de21e7d912fa463e1c18a681b54c/src)
against the USA revision 0 disc. REL offsets start at the executable section.
Check the instruction in the disc image even when a function matches.
The live pitch loop and the second menu loader still have partial matches.

| Area | Source or retail site | Current behavior |
|---|---|---|
| A2, A3 | `Unknown/model.c`, `fn_80017814` and `fn_80017DBC` | Both setup switches see the body ID. The app can offer private slots 49, 50, 51 and 53 for special bodies. |
| B4 | `game/animation/animation_dispatch.c`, `fielding/fielder.c`, `pitching/pitcher.c`, `match_setup/versus_screens.c` | Nine family lookups use the source for copied gameplay with Donor menus. Keep the slot's clip timing and audio caller ID. |
| B7 | `game/hud/runner_items.c`, `fn_3_21AA8` at `+0x21B04` | DK and Bowser enter the extra runner stage in any slot. |
| B10, B11 | `Unknown/File_0x800639bc.c`, `Unknown/mb_subfunc.c` | The field effects follow the body. The player card frame follows the menu choice. |
| C1, C2 | `menus/captain_select/captain_model_load.c`, `menus/rep_0F60.c` | Only an actual preview redirect changes the actor ID. The three stores use the same map. |
| C3 | `challenge.rel` at `+0x14018` | The setup switch uses the body. The actor keeps the roster ID. The 54 selectors at data offset `0xA978` already select the corresponding extra files at `0xA5D8`. |
| D1 | `game/ball/ball_visuals.c`, `ballAnimations` at `+0x69D3C` | The existing release patch covers the separate wand sprite. Retail loads the fielder ID at `+0x17A`, indexes a six-byte record and compares byte 1 to 33. |
| Practice | `game/practice/practice_simulation.c`, `practice_relatedToSettingCharacters` | Free Play requests and releases the selected player's bank with Source menus. |
| Minigames | `game/minigame/minigame_fielder_anim.c`, `minigameUpdateResultsScene` at `+0xE1144` | Petey uses the winning pose depth for his body. |

LittleCoaks calls module 1 `debug`. Its [preview code](https://github.com/LittleCoaks/mssb-dtk/blob/b01975e8a4113b995c7475d4ba38e2c8f427a77e/src/debug/rep_0610.c)
and [nlopez99/mssb-decomp revision 50bf44570](https://github.com/nlopez99/mssb-decomp/commit/50bf4457063409fe3d245d59a8fd3a8bd36a392d)
describe the same module as the retail `challenge.rel`. Its SHA-1 is
`1078bab4fa28a1ca4df173267205559de3fc0cb8`. These checks cover the
model viewer. They do not establish when normal Challenge play uses it.

The dispatch selects a body. Four hand switches then load the character
again. An ordinary slot can leave the hand index undefined. Check the
callback at `+0xCE68`, the helper at `+0xD1C4` and the two inline copies at
`+0x1413C` and `+0x14428`. Each must read the same body. Verify the resulting
part numbers from `.data+0xF4E8`. Test the second pass for Petey at `+0xD07C`
and the Mario pose event at `+0x17244`. Keep the file indexes unchanged.
The test executes the relocated branches and pair loads. It stops before
the graphics calls.

The LittleCoaks file loader at `972ed90b7` identifies two more checks.
`loadCharacterHandItem` at `0x80021CA4` loads one of six disc descriptors
per slot or a pair from seven ARAM entries per slot. The pair table starts
at `0x800F7424`. The byte at `0x800F743C + slot` selects the pattern.
The signed halfword at `0x800EEAAC + 2 * slot` gives the first hand file
for a body. It does not identify a bone.

`fn_80021ADC` at `0x80021ADC` loads a pose event. The signed halfword at
`0x800EEB18 + 2 * slot` selects the event. A value of -1 skips the load.
Only event IDs 0 through 28 are valid. For disc loads use `0x800F71D8`.
For ARAM use master entry `486 + event`. Compare the packed bytes at the
new blob offset. The loader test stops before asynchronous transfers.

The captain and Challenge menus use the same two four-byte index rows.
The LittleCoaks menu work at `a42920a64` identifies them at `.data+0x278C`
and `.data+0x2FE7C`. The setup at `0x800126EC` uses words 5, 6, 9 and 11
for one part and 7, 8, 10 and 12 for the other. A valid first word does
not establish that the second part exists. The finished disc check reads
both archives from ZZZZ.dat and verifies all eight offsets.
Retail preview A for Blue Shy Guy (44) has two null effect offsets.
The loader accepts these at words 11 and 12. Identify the archive by its
clean descriptor. A clone can use it in another slot. Check the packed
bytes and the six required offsets even when both effects are absent.
The setup routine at `0x80026010` skips a null header. The active update
at `0x80025F00` reads the sequence table. A file check cannot establish
the state of that table. Test a new captain preview first, then switch
from a smaller preview to Blue Shy Guy in the game.

The model viewer also has a separate tracking path. LittleCoaks work at
`6125ae7db` matches the first step at `0x80038F08`. The viewer passes zero
as the part offset. The record at `0x800F79B8` selects part 25 as the
source and part 36 as the destination. The actor maps each part to a bone
through its table at `+0x162`. Keep those part IDs when the body changes.
Use `hand_tracker.py` to check both disc models and the master model in each
slot. The test reconstructs the bone table from the actor tree. It checks
the matrix addresses at the SDK calls. It does not draw or simulate motion.

The [Challenge roster recovery](https://github.com/nlopez99/mssb-decomp/commit/cc2d23975d8805a2048d5d85524f584b231029a8)
and the follow-up LittleCoaks work at `afdc57787` identify a separate captain table.
The finished disc check preserves its order and all 48 preset records. The
player's saved Challenge lineup has nine six-byte records at `0x80365D08`.
Its fields include batting order and fielding position. The presets do not.

Keep mission and opponent selection rules (B12), save data and unlocks tied
to the original player. This pass does not change those rules. See the
[core checks and limits](../core/README.md#how-to-check-a-build).

## Original audit, 2026-12-06

This was a read-only comparison.

**Sources**
- Nino's decomp: `/home/plex/repos/mssb-decomp-nlopez`, checkout `port/rep_AC8-stuck-partials` (b459ff27). File:line citations are for that checkout.
- Clone Maker: `/home/plex/repos/mssb-modding-decomp-notes`, branch `docs/decomp-findings`, `tools/clonemaker/core/src/`.
- Owner's fork notes: `/home/plex/repos/mssb-dtk/.agent/` (mainly `roster_expansion.md` §2–3), used as the "already known" baseline.
- Retail bytes: `mssb-dtk/orig/GYQE01/sys/main.dol` and `files/{game,menus,challenge}.rel`.

**Terms**
- A clone sits in slot **S** (its charID) and copies source **C**.
- **verified** = the reader function is 100% in Nino's `build/GYQE01/report.json` (dated Dec 6) and the table bytes were read from the retail binary. **near-match** = below 100% in that report (87–99.99%); for `fn_3_67620` and `fn_2_8E6A4` Nino's comment says the difference is registers only, the others I did not diff. **inferred** = my reading of what the value does in play, or unmatched code.
- In almost every row below the *code path* is verified but the *in-game meaning* (what a float or id looks like on screen) is inferred. Nothing here was tested in Dolphin.
- "game 0xNNNN" is a game.rel `.data` offset, the same numbering `clone.rs` uses (`lbl_3_data_8168` = `REL_VOICE_BASE`).

**How the sweep was done, and its limits**
- Every subscript in Nino's `src/` whose index is a charID field (`charID`, `CharID`, `charId`, `actor->_252`, `fielder->_17A`, `runner->charID`, `stats.CharID`, minigame participant ids), plus locals copied from one.
- Size sweep of `symbols.txt` for 54- and 55-row objects in all four binaries, then checked against the source.
- Not covered: functions Nino has not decompiled (about 21% of code), and indices passed through function arguments under other names. `fn_80024C6C` (hand masks) is one such undecompiled reader.
- Section (c) came from a separate sweep. I re-read A4, B1, B2 and the `goomba.rs` early return myself; the other rows carry that sweep's citations and match percentages without a second read.
- Helper scripts (not part of the deliverable) are in `/tmp/claude-1000/s/417629869600/scratchpad/w/` and `/tmp/claude-1000/s/417629869600/scratchpad/fork_c/`.

---

## (a) Summary, ranked by impact on a clone

1. **Per-charID code switches are the biggest gap, not tables.** Clone Maker copies one jump-table case (`jumptable_800EEC40`), translates model IDs at six DOL sites only when a Goomba is involved (`goomba.rs:100-110` returns early otherwise), and patches the ball-release and Magikoopa-hand sites (`release_points.rs`, `roster_identity.rs`). Nino's source shows about 25 more places that branch on the slot's charID. The ones a player would see:
   - per-frame model hooks (Boo fade, Bowser Jr, Petey, Monty) follow the slot (c, A1/A2);
   - the copied setup hook re-tests charID inside and does nothing for a Petey or Monty clone in another slot (A4);
   - on hit-by-pitch (`rep_1200.c:1333-1334` calls `fn_3_6FFC4`, which sets `strikeOutOrWalk = 3`), any clone in a Dry Bones slot (48–51) takes the Dry Bones branch (B1);
   - in Challenge, the captain star move is overwritten by `stats.CharID`, which stays S (B2).
2. **The writer of the Star Player flags is now traced: they come from Challenge star missions through `baseID`.** (That the block is saved to the memory card is still inferred.) `lbl_80361B20[i] |= starMissionCompletionTracker._43D6[i]` (menus `fn_2_44F64`). `_43D6` is set for a base character whose stars equal its mission count, then spread to every charID whose `baseID` is that character. Clone Maker leaves `baseID` and `isBase` as the slot's, so a clone always inherits the slot family's unlock. There is a second per-charID flag, `_43D6` itself, read directly in Challenge.
3. **Star-mission bookkeeping mixes two keys.** Mission definitions come from `uniqueIdx` (the source's, after Clone Maker's default UI patch) while completion is stored under `baseID` (the slot's). For a clone in a colour-variant slot, some in-game checks test C's mission list and write into the slot family's record.
4. **Eighteen game.rel tables indexed by charID are not copied.** Thirteen have per-character values (the other five are constant in retail): the batter-vs-pitcher matchup matrix (0x2BD8), a per-character texture index for effect types 10/11 (0x6940), a per-actor texture size that is most likely the shadow (0x111C8), four effect and marker offsets (0x172EC, 0x27ED8, 0x285A8, 0x1F1F0/0x1F2C8), and camera script ids (0x37AC, 0x3888 family, 0x3B4C). All are 54 or 55 plain rows, so a row copy fixes them.
5. **A second per-charID menu model table exists.** menus `.data+0x2FA60` (54 descriptors; row i differs from `menu_char_a` row i for every i) is loaded through a 32-entry base-charID map at `0x2FDC0`. Clone Maker does not write it, and `datamap/catalog.py` folds it into `menu_scene_2f990` as "67 scene ids".
6. **Practice mode loads voice banks by `baseID`.** `fn_3_B3CD4` stores `lbl_800E8558[id].baseID` and loads `fn_800698F8(baseID)`. `roster_identity.rs` fixes the same pattern for minigames only. A clone in a variant slot would get the slot family's bank but play the source's SFX ids.
7. **`uniqueIdx` is a gameplay key, not only a UI key.** The hit-by-pitch box (game 0x76FC) and five special-case tests read it. They follow the source by default and the slot under `--ui donor`.

---

## (b) Table

"CM" = does Clone Maker handle it with default flags.

**Update, branch `fix/clone-char-tables`:** rows marked **Resolved** are now copied from the source (`BODY_ROWS`, `copy_matchups` in `clone.rs`; `patch_menu_models_c` in `menu.rs`; the same game.rel copies in `tools/modding/clone_character.py`). The evidence is in the core README, "Body, camera and matchup tables". Checked by unit tests and `difftest.py`; not tested in Dolphin.

### Runtime and save data (cannot be fixed by copying rows)

| Finding | Address | Indexed by | What it controls | Status | CM | Effect on a clone | Suggested action |
|---|---|---|---|---|---|---|---|
| Star Player flags | `lbl_80361B20` +0x00, u8[54] (bss, object size 0xF8) | charID | Whether the Star Player toggle is allowed. Written by menus `fn_2_44F64` (`rep_08E8.c:2883`): `_00[i] \|= _43D6[i]`. The pointer is set at `rep_0A58.c:1350`, `rep_0AB0.c:4925`, `rep_0730.c:400`. Read at `orderchange.c:953`, `:1691` (both 100%), `rep_3448.c:1615` (99.99%), `rep_31A0.c` | verified | no | Takes the slot's unlock | Code redirect at the readers (index through a slot→source byte table), or document. See (d) for the layout |
| Challenge star flags | `starMissionCompletionTracker._43D6`, u8[54] (0x80361C50+0x43D6) | charID | Set by `fn_2_454E8` (`rep_08E8.c:2781`) and `fn_2_450E4` (`:2864`): base characters (`isBase == 1`) whose earned stars (`fn_8006CDC0`) equal the mission count of `lbl_80109AE8[uniqueIdx]`; then every j with `baseID == i`. Read in Challenge by `rep_1770.c:547-550` (HUD star for pitcher/batter), `static_80056AE4.c:326` and eight more sites (lineup star), `rep_31A0.c:1434`, `static_8004C9FC.c:534` | writers verified; readers 100% except `fn_80061B9C` 99.78% and `fn_3_10CC20` 99.92% | no | Follows the slot's family. In a base slot, `total` is counted from C's mission list (4 to 10 entries per unique character, read from retail) while `done` is S's record | Same redirect, or leave and document |
| Mission records | `starMissionCompletionTracker.chars[54]` (0x34 each) | charID or baseID | Star mission state. `static_8004157C.c:214-222` reads `chars[player->charId]._05` to pick a stat delta; `orderchange.c:1388` reads `.kind` | verified | no | Slot's record | Document |
| Mission key mix | `lbl_80109AE8[32][10]`, `lbl_8010A768[32][10]` | uniqueIdx for definitions, baseID for status | `rep_3DA8.c:1118-1119` (`fn_3_16230C`), `:1163`, `:1189`, `:1343`, `:1368`, `:1412`, `:1439`, `rep_3D50.c:99-100`: `id = [charID].baseID; m = lbl_80109AE8[[charID].uniqueIdx]`. Other sites use `[id].uniqueIdx` (`rep_3DA8.c:988-989`, 99.92%) | verified (`fn_3_16230C`, `fn_3_162080`, `fn_3_161588` 100%; `rep_3D50.c:99` 95.9%) | partly (uniqueIdx patched, baseID not) | Variant-slot clone: C's mission tests, slot family's status slots. Challenge only | Warn for variant slots, or make these sites read `[baseID].uniqueIdx` |
| MVP flags | `lbl_80354768._CF18`, u8[54] | baseID | Set at `rep_12D0.c:2641` for the Exhibition MVP; read by menus `rep_0AB0.c:2581` through `lbl_800E869C` | near-match (`fn_3_759BC` 87.9%) | no | Credited to the slot's base | None |
| Minigame best records | `lbl_803616CC._140[]` | uniqueIdx | `rep_31A0.c:2855` | verified | yes (follows source) | Shares the source's record | None |

### game.rel `.data`, indexed by charID, not copied

| Finding | Address | Indexed by | What it controls | Status | CM | Effect on a clone | Suggested action |
|---|---|---|---|---|---|---|---|
| Matchup matrix | 0x2BD8, u8[55][55] | [batter charID][pitcher charID] | Gates rows of the at-bat event table `lbl_3_data_2398` whose `_20` field asks for (or forbids) a listed pair; `fn_3_21F14`, `rep_A00.c:1349-1397`. Retail pairs: Mario→Luigi, DK, Bowser, Wario; Peach→DK, Daisy, Bowser, Birdo; Yoshi↔babies; Diddy↔Dixie; Boo↔King Boo; and so on. Not symmetric. Colour variants have no pairs | verified | no | Slot's pairs apply, in both row and column | Copy row C→S and column C→S (same shape as the chemistry copy). **Resolved:** row and column copied, 54 × 54 only |
| Effect texture index | 0x6940, u8[54] | pitcher / batter charID | `fn_3_67620` (`rep_EA0.c:1043-1046`): for effect types 10 and 11, picks entry `value + 33` of a loaded file list. Values 0..6; **colour variants differ from their base** (22 of 22) | near-match (98.78%) | no | Slot's value. Likely a colour, since variants differ | Copy the byte, or leave it with the slot if it is meant to follow the recolour. Needs one look in game. **Resolved:** copied from C. The values are a colour index (they run with the colour variants), so the clone shows C's retail colour; not matched to the recolour |
| Per-actor texture size | 0x111C8, f32[55][2] | `actor->_252` | `fn_3_BF070` / `fn_3_BF6C0` (`rep_1E08.c:2543`, `:2325`) pass width and height to `fn_8003A6B0(i, tex, w, h)` for each of the 13 actors. Retail: 1.2 for most, DK and Bowser 1.5, Yoshi and Petey 1.4, Shy Guys and Birdo 1.3, Diddy 0.6, Peach, Daisy and babies 0.5. Most likely the ground shadow | verified (meaning inferred) | no | Slot's size, e.g. a Bowser clone in a baby slot gets 0.5 | Copy the 8-byte row with the body. **Resolved:** copied. The table has 54 rows, not 55 (symbol size 0x1B0) |
| Effect height | 0x172EC, s32[54][2] (÷100000) | `actor->_252` | `fn_3_C1770` (`rep_1F58.c:211`): y offset of a spawned effect. 0.5 to 1.5, tracks body size. Toads 29–32 differ from Red Toad | verified | no | Slot's height | Copy with the body. **Resolved:** copied |
| Marker size class | 0x27ED8, u8[54] → row of 0x27EC0 | `player->_252` | `fn_3_15FB84` (`rep_3CE0.c:285`): two scale values per marker. Classes 0/1/2 (small / normal / big) | verified | no | Slot's class | Copy the byte. **Resolved:** copied |
| Object y offset | 0x285A8, s32[54] (÷100000) | `player->_252` | `fn_3_168704` / `fn_3_168DFC` (`rep_3F60.c:352`, `:232`): −1.5 to −3.5. Red Koopa (42) differs from Green Koopa | verified | no | Slot's offset | Copy with the body. **Resolved:** copied |
| Camera move rate | 0x1F1F0, f32[54] | `model->_252` | `fn_3_FDB30` camera opcode 0x63 (`rep_3090.c:2925`). 0.04 to 0.09 | near-match (99.82%) | no | Slot's rate | Copy. **Resolved:** copied |
| Camera parameter | 0x1F2C8, f32[54] | `model->_252` | Same function, opcode 0x66 (`:2945`). 7.0 for Peach, 0 for all others | near-match | no | Only matters for Peach or slot 4 | Copy. **Resolved:** copied |
| Camera script id | 0x37AC, s32[55] | `g_Runners[0].charID` | `fn_3_FDB30` opcode 0x51 (`rep_3090.c:3206`): 56..87, one per unique character | near-match | no | Slot's script | Copy. **Resolved:** copied |
| Camera script ids | 0x3888, 0x3964, 0x3A40, s32[55] each | `g_Runners[0].charID` | Opcodes 0x52–0x54 (`:3209-3215`): 120 Mario, 121 Wario, 118 everyone else | near-match | no | Only matters for Mario/Wario or slots 0/10 | Copy. **Resolved:** copied |
| Camera value | 0x3B4C, s32[54] | fielder `_17A` or runner charID | `rep_3090.c:1141`, `:1184` (`fn_3_106270`, 100%), `:3071-3078` (`fn_3_FDB30`, 99.82%): 9, except Bowser 78 and Petey 52 | verified | no | Only matters for Bowser/Petey or slots 9/38 | Copy. **Resolved:** copied. The value is a bone id (`_0938` goes to `getAnimRelatedCoordinates`, `rep_3090.c:1119`), so it follows the body |
| Runner slide timing | 0x7760, u8[54][5], columns 0, 1, 3 | `runner->charID` | Columns 0–1: frame window in `fn_3_7F494` (`rep_13B8.c:3654`); column 3: `actionFrames_countDown` in `fn_3_823B4` (`:2776`) | `fn_3_823B4` verified; `fn_3_7F494` near-match (99.91%) | partly: columns 2 and 4 only, and only from the animation source | Columns 0, 1, 3 stay the slot's | Decide per column; they look like animation timing too. **Resolved:** copied from C as gameplay. They are a frames-to-base window and a state countdown, not frames passed to `AnimateCharacter`, and retail has 16, 22, 25 for all 54 characters while columns 2 and 4 vary |
| Throw timing | 0x7D24, u8[54][5], columns 3–4 | `actor->_252` | The only reader in Nino's source is `fn_3_61228` (`rep_E08.c:2250-2251`), which indexes column `anim - 0x1D`. Whether clips 0x20/0x21 reach it, and so whether columns 3–4 are read at all, was not determined | verified reader; column use open | partly: columns 0–2 | Columns 3–4 stay the slot's | Low priority |

Indexed by charID but constant in retail, so copying changes nothing today: game 0x1FF8, 0x20D4, 0x21B0, 0x228C (79 / 82 / 83 / 84 for all 55 rows; `rep_A00.c:717-721`, `:792`), game 0x268FC (all zero; `rep_3880.c:463`), DOL `lbl_80108BF0` s8[5][54] (all 11; `static_80062BE4.c:144`), DOL `lbl_800FC494` (all zero; already in the owner's notes).

### Indexed by uniqueIdx (follow C by default, follow S under `--ui donor`)

| Finding | Address | What it controls | Status | Effect |
|---|---|---|---|---|
| Hit-by-pitch box | game 0x76FC, [32][3] | `fn_3_70280`, `rep_1200.c:1677-1679` | verified | A gameplay table. Under `--ui donor` the clone keeps the slot's box |
| Voice cue frames | game 0x7F7C, s16[32][4] | Frame at which `fn_3_90220(charID, 0 or 7)` fires in at-bat and captain cut-scenes; `rep_A00.c:770`, `:836`, `:1121` | verified | Timing follows C, the voice id follows the copied 0x8168 row |
| Announcer name | DOL `lbl_80108DF4`, u16[33] | `fn_800628D4`, `static_80062578.c:148` | verified | Already documented by the owner |
| Mission text base | DOL `lbl_8010B3E8`, u16[34] | `drawStarProgressionMenu`, `static_80056AE4.c:3004` | verified | Follows C |

### Captain and grid lists (hold charIDs; Clone Maker knowingly leaves them with the slot)

These are lists of charID values, not tables indexed by charID. A clone changes what a listed charID looks like, not the list. Contents read from the retail DOL.

| List | Address | Contents | Readers | Effect on a clone |
|---|---|---|---|---|
| Captain grid | `lbl_800FE930`, u8[2][6] | {0, 4, 10, 6, 2, 54} and {0, 4, 10, 6, 2, 9}; row chosen by `lbl_80361B20._F4` | menus `rep_0438.c:777`, `rep_04B0.c:505`, `:568`, `:791` | A clone in a listed slot is offered as that captain; a captain cloned elsewhere is not |
| Captain list | `lbl_800E854C`, u8[12] | 0, 1, 4, 5, 10, 11, 6, 17, 2, 3, 9, 19 | `rep_31A0.c:1624-1637`, `:2088` | Same |
| Captain list (menus) | `lbl_800FE5D4`, u8[12] | not dumped | `rep_0438.c:739` | Same |
| Unique → base charID | `lbl_800E869C`, u8[32] | the 32 base charIDs | `rep_0AB0.c:2581`; menus `lbl_2_data_2FDC0` holds the same values as s32 | Slot-based |
| Grid scans | `lbl_80108DB8` (33 B), `lbl_80108DDC` (22 B) | base and variant charIDs | retail `fn_800698F8`; dead after `FINDCHAR_PATCH` | Handled |
| Roster grid | `lbl_800FDE84`, u8[36] | charID per cell | `static_8004C9FC.c:1024-1028`, with `isCaptain` | Slot-based |
| Captain teams | `lbl_8034E9A0._4380[captain][..]` (runtime) | default team per captain | `rep_0438.c:788`, `rep_0318.c:1652-2005`, `mb_subfunc.c:379` | Slot-based |
| isCaptain | `lbl_800E8558[..]+4` | 1 for the 12 captains | `static_8004C9FC.c:1028` | Slot-based. See also B2 in (c), which keys the star move on `stats.CharID` |

### menus.rel and Practice

| Finding | Address | Indexed by | What it controls | Status | CM | Effect on a clone | Suggested action |
|---|---|---|---|---|---|---|---|
| Second menu model table | menus `.data+0x2FA60`, 54 × 16 B | charID from `lbl_2_data_2FDC0[32]` (the 32 base charIDs, indexed by a unique index) | `fn_2_8E6A4` (`rep_0F60.c:537`), started from `rep_0AB0.c:6145` with the selected unique index. 53 distinct descriptors, and row i never equals `menu_char_a` row i (read from retail; other rows not cross-compared). The same scene runs a full copy of the model-hook switch (c, C2) | near-match (98.36%); screen not identified | no | That scene shows the replaced character for a clone in a base slot | Redirect row S to row C as `menu.rs` does for `menu_char_a`, and add the table to `catalog.py`. **Resolved:** redirected with `--ui source` for the slots whose `menu_char_a` row is redirected; `catalog.py` lists it as `menu_char_c`. The queueing function is `fn_2_5A224` (a 32-character grid). Row 22 names Red Paratroopa's file (same as row 20), so a Red Pianta clone uses row 21. No buffer limit: `ARAMTransfer` allocates per file |
| Practice voice bank | game.rel `fn_3_B3CD4`, `rep_1BC8.c:321-355`; unload at `rep_DB8.c:690` | `lbl_800E8558[id].baseID`, then `fn_800698F8(baseID)` in `fn_3_90B14` / `fn_3_90C14` (`m_sound.c:518`, `:500`) | Which voice bank Practice loads | verified code path; effect not tested | no (`roster_identity.rs` patches 0x90D08–0x90E90 only) | A clone in a variant slot gets the slot family's bank and plays C's SFX ids, so its voice is probably silent in Practice | Apply the same baseID→participant-ID rewrite to `fn_3_B3CD4`, or test first |

---

## (c) charID special-case switches

Keys: `actor->_252`, `g_Batter/g_Pitcher.charID`, `runner->charID`, `fielder->_17A` and `stats.CharID` all hold S. `lbl_800E8558[..].uniqueIdx` follows C by default.

**Update 2026-12 (branch `fix/clone-charid-switches`):** the translation table is now written for every clone that is not in its own slot, with more hooks in main.dol and stubs in game.rel. Rows marked "yes since 2026-12" below are redirected; the sites, retail words and limits are in `core/README.md`, "Character special cases follow the cloned body". Checked under Unicorn against retail, not in Dolphin. Still open: A-section copies C1–C3, B7, B10–B12. The paragraph below describes the state before that change.

What `goomba.rs` covers: it returns early unless a slot or source is Goomba or Paragoomba, and its table is the identity for every other slot. So for all other clones the only switch handled is `jumptable_800EEC40` (`clone.rs:827`). Its hooks at 0x800114B0, 0x8001D358 and 0x80017F50 already sit in front of the A1 and A2 switches below.

| # | Site | Key | Special-cased characters and effect | Status | CM | Effect on a clone | New? |
|---|---|---|---|---|---|---|---|
| A1 | `model.c:5169` `fn_80011468` (`jumptable_800EEB84`, 6..43); copy at `model.c:1307` `fn_8001D2D4` (`jumptable_800EEE24`) | `actor->_252` | Per-frame pass: 19 → `fn_8004B6EC`; 40/41 → `fn_8004B7F4`; 38 and 18 → `fn_8004BAEC`; 14/37 → `fn_8005240C` (alpha fade); 6, 10, 12, 24–26, 42 and the Paratroopas set model byte `+0x99` | 100% / 98.1% | **yes since 2026-12** (`goomba.rs`, all clones) | A Boo clone elsewhere does not fade; Bowser Jr, Petey, Monty clones lose their hook; a clone in 14, 18, 19, 37, 38 gets the hook on a foreign skeleton | Known tables; `EEE24` was a candidate, now confirmed as the same switch |
| A2 | `model.c:3381` `fn_80017DBC` (`jumptable_800EED00`, 0..47) | `actor->_252` | Second setup hook, same targets as A3 | 100% | **yes since 2026-12** (`goomba.rs`) | Slot's hook after reattachment | Known |
| A3 | `model.c:3568` `fn_80017814` (`jumptable_800EEC40`) | `actor->_252` | Main setup hook | 99.94% | yes (case copied) | — | Known |
| A4 | `static_8004B6EC.c:137` `fn_8004BD6C`, `:189` `fn_8004BAEC`, `:239` `fn_8004B7F4` | `_252`, tested again inside the hook | `fn_8004BD6C`: 38, 18, 40, 41 choose bones and sub-items to hide; `default: return 0` (`:162-163`, checked). `fn_8004BAEC`: 38 → row 0, 18 → row 3 of `lbl_800FC388` | 100% | **yes since 2026-12** (`goomba.rs`; `fn_8004BAEC` hook added at 0x8004BB3C) | A Petey or Monty clone in another slot reaches the hook through the copied case, which then does nothing | **New** |
| A5 | `model.c:695` `fn_8001FC4C` (`jumptable_800EEF4C`, 16..47); callers `model.c:3535`, menus `rep_0568.c:1208`, `rep_0F60.c:913`, challenge `rep_0610.c:3706` | `actor->_252` | Extra left/right mirror bone pairs for Paratroopas, Paragoomba, Birdo, Shy Guys | 100% | **yes since 2026-12** (`goomba.rs`, stub at 0x80024D10) | Lost for those clones when mirrored; foreign pairs for a clone in those slots | Known table, now verified |
| A6 | `fn_80024C6C` (`jumptable_800F7720` / `800F77A8`) | `actor->_252` | Which sub-item each hand uses | not decompiled by Nino | **yes since 2026-12** (hand-mask tables written for every clone) | Slot's hand mask for other clones | Known |
| B1 | `rep_1090.c:90-101` `fn_3_6C4D0`; Toy Field twin `rep_2940.c:310` `fn_3_E1478`; `rep_F80.c:348`, `:368` | `actor->_252` | On `strikeOutOrWalk == 3` (hit by pitch): 0x26 → `fn_3_6A254`; 0x30–0x33 → `actor->_25D = 2` and `fn_3_6A2A4(charID)` | 100% | **yes since 2026-12** (`charid_switches.rs`; DOL event `fn_8004ACF4` in `goomba.rs`) | Any clone in slots 48–51 has its model switched off and the Dry Bones element played; a Dry Bones clone elsewhere does not | **New** |
| B2 | `rep_1188.c:126-209` `fn_3_6EF1C` | `stats.CharID` | Outside Exhibition, for the 12 captain IDs `CaptainStarHitPitch` is overwritten with that ID's star if bought, else 0 (0→1, 1→2, 2→5, 3→6, 4→11, 5→12, 6→9, 17→10, 10→3, 11→4, 9→7, 19→8) | 100% | **yes since 2026-12** when stats are copied (`charid_switches.rs`: the 12 tests see the source's ID); retail under `--no-stats` | In Challenge, a clone in a captain slot gets that captain's star or none; a captain cloned elsewhere keeps its star unbought | **New** |
| B3 | `rep_E08.c:1020-1057` `fn_3_64BDC` | charID and uniqueIdx mixed | Pitcher follow-up: charID 0xB or 0x1B → no wind-up; charID 3, 0xE, 0x25, 0x26 or uniqueIdx 0x17 → anim 0x3F instead of 0x49 | 100% | **yes since 2026-12** (`charid_switches.rs`; the uniqueIdx half reads the source's row) | Six characters lose it when cloned; clones in slots 3, 14, 37, 38 gain it | **New** |
| B4 | `rep_E08.c:1081`, `:1489-1505`; `rep_AC8.c:12429`; `rep_1200.c:1677` | uniqueIdx | Waluigi strikeout argument; Boo, Paratroopa, King Boo, Paragoomba runner flag; Koopa anim 0x39; Magikoopa `fn_3_16696C`; hit-by-pitch box | 100% | yes by default; not under `--ui donor` | Fine by default | **New** as a `--ui donor` caveat |
| B5 | `m_sound.c:1724-1727` `fn_3_8CD74` | `g_Batter.charID` | Contact sound: DK → 0x1AF, Petey → 0x1B0 | 100% | **yes since 2026-12** (`charid_switches.rs`) | Follows the slot | **New** |
| B6 | `rep_F80.c:127` `fn_3_6AA98` | `g_Batter.charID` | DK, Diddy, Yoshi skip the batter effect calls | 100% | **yes since 2026-12** (`charid_switches.rs`) | Follows the slot | **New** |
| B7 | `rep_9B0.c:91` `fn_3_21AA8` | `g_Runners[0].charID` | DK and Bowser run an extra task stage (purpose not traced) | 100% | no | Follows the slot | **New**, minor |
| B8 | `static_8004AC00.c:190`, `:219`, `:327-337` | `actor->_252` | Boos skip the bone-30/34 effects; Mario and Monty have animation-event effects | 100% | **yes since 2026-12** (`goomba.rs`) | Follows the slot | **New** |
| B9 | `static_800521B0.c:87`, `:127` | `actor->charID` | Fade key row: Boo row 0, anything else row 1 | 100% | **yes since 2026-12** (`goomba.rs`, stub at 0x80024D08: a Boo clone gets row 0, a King Boo clone row 1) | A Boo clone uses King Boo's row if A1 is redirected | Known |
| B10 | `static_800638CC.c:133-200` `fn_800639BC` | charID against lists `lbl_803CB8C8`, `lbl_803CB8BC`, `lbl_80108D30`, `lbl_80108D3C` | Ground-step effect size: none for Boos, 1.5 for DK, Bowser, Wario, Waluigi, 0.7 for babies and Toads | 100% | no | Cosmetic; follows the slot | Meaning is **new** |
| B11 | `mb_subfunc.c:1503` `fn_80064918` (0..51) | `stats.CharID` | charID → 0..5 sprite frame on the stat card | 100% | no | Card icon is the slot's | Known |
| B12 | `rep_3DA8.c:1315`; `mb_subfunc.c:446` | charID | A mission counts runners 3 or 39; Challenge opponent fill treats 0x13 specially | 100% / 98.3% | no | Challenge only | **New**, minor |
| C1 | menus `rep_0568.c:1256`, `:1289` `fn_2_16F78` | `player->_252` | Select-screen model: 0x12, 0x26, 0x28, 0x29 choose sub-item pairs; DK and Bowser Jr hooks | 98.6% | no (`menu.rs` swaps only the descriptor) | Monty, Petey or Goomba models in another slot show bat and glove | **New** |
| C2 | menus `rep_0F60.c:877-999` `fn_2_8D270` (`jumptable_2_data_2FEEC`) | `p->_252` | Full copy of the A3 switch plus the C1 pairs | 95.6% | no | Follows the slot | Candidate, now confirmed |
| C3 | challenge `rep_0610.c:3723` `fn_1_135C0` (`jumptable_1_data_F690`) | `actor->_252` | Same hook switch for the Challenge preview actor | 96.4% | no (`challenge_catalog.rs` swaps files only) | Follows the slot | Candidate, now confirmed |
| D1 | `rep_1200.c:941`, `rep_540.c:1263-1267`, `rep_EA0.c:310`, `rep_37A8.c:851` | charID 0x26, 17, baseID 33 | Ball release and held-ball bones | 100% | yes for the sites `release_points.rs` names; the `rep_EA0.c:310` test (`baseID == 0x21`) was not matched to a hook | — | Known |

Not charID despite the name: `orderchange.c:1158-1336` switches a `.charId` field over 0..8 (a field position); `rep_AC8.c` `f->_252` and `rep_E08.c:2171` are a fielder state byte.

**Suggested order of work:** fill the existing Goomba translation table for every clone (covers A1, A2 and the setup re-tests in A4); then B1 and B2, which change play; then A5/A6 and the menu copies.

---

## (d) Other discoveries and contradictions

- **Star Player record layout (`lbl_80361B20`).** From menus `rep_08E8.c:968-985`, `rep_0840.c:3073-3121`, `orderchange.c:971` and `rep_0398.c` (`_F5`): `+0x00` u8[54] star flags, `+0xC6` a 2-D completion grid, `+0xE4` and `+0xE8` per-difficulty flags, `+0xF4` and `+0xF5` single flags. Symbol size is 0xF8; several of Nino's externs declare 0x130, which is an overrun in the declaration only. This replaces the README's "most likely save data; inferred, not traced" with a traced writer.
- **`catalog.py` mis-shapes one table.** `menu_scene_2f990` is listed as 67 scene ids. Nino splits it as `lbl_2_data_2F990[13]` (indexed by scene) and `lbl_2_data_2FA60[54]` (indexed by charID). Row 0 of each names the same file, which is why a byte search made them look like one table. **Resolved:** split into `menu_scene_2f990` (13) and `menu_char_c` (54).
- **`menu_char_b` (menus 0x12EC0) readers.** The Clone Maker README says its readers only size buffers. Nino's `fn_2_477C0` (`rep_08E8.c:2164`, 100%) and its neighbours index it as `[i*19]` and `[i*19 + 2..5]` for i < 54, which runs far past 54 rows. Either the real base is another table reached through this address or the loop reads neighbouring data. I did not resolve this; it is worth one look before relying on "sizes buffers only". **Resolved:** the loops read neighbouring data, and the code is unreachable. The retail asm of `fn_2_477C0` steps 0x130 bytes 54 times from `lbl_2_data_12EC0`, so the fourth read is `lbl_2_data_1324C+8` (a disc offset, 0x8ED7000 after the mask). The only four reference sites are in `fn_2_47540`, `fn_2_477C0`, `fn_2_478F4` and `fn_2_481F4`, and no relocation or call in menus.rel reaches `fn_2_481F4`. Clone Maker needed no change; the core README is corrected.
- **55-row tables.** Several charID tables have 55 rows (0x2BD8 is 55×55; 0x37AC, 0x3888, 0x3964, 0x3A40, 0x79B4; 0x111C8 was listed here in error, it has 54). Row 54 is the "no character" value the menus use. A patcher that copies rows should leave row 54 alone.
- **`lbl_800E8558` field use, confirmed by readers.** `+0` family (non-zero sets a display flag on a minigame HUD pane, `rep_3448.c:1596`, `rep_3A48.c:600`; meaning inferred); `+1` baseID (mission status, MVP flag, Practice voice, Magikoopa tests); `+2` uniqueIdx (missions, voice bank, hit-by-pitch box, records); `+3` isBase (gates every mission loop, `static_8006C48C.c:130`); `+4` isCaptain (`static_8004C9FC.c:1028`, crowd seat choice). Nino's `fn_2_454E8` reads `+2` and writes the same value back (`rep_08E8.c:2794-2801`), a matching artifact, not a real write.
- **Naming conflict inside Nino's headers.** `ChemistryTable` in `include/game/UnknownHomes_Game.h` names offset 0x0C `RedKoopa` and 0x2A `GreenKoopa`; the `CHAR_ID` enum in `include/mssbTypes.h` has 12 = `KOOPA_GREEN`. Clone Maker's `CHAR_NAMES` agrees with the enum. No action.
- **Stat row field names** Clone Maker could adopt (`UnknownHomes_Game.h`): 0x31 `CharacterClass`, 0x32 `Weight`, 0x33 `Captain`, 0x34 `CaptainStarHitPitch`, 0x35 `NonCaptainStarSwing`, 0x36 `NonCaptainStarPitch`, 0x37–0x3A the four stat bars. `stats.rs` already copies the whole row, so star moves follow C, except where B2 overwrites 0x34.
- **Limits.** Nino's `docs/` are about matching technique and hold no model, texture, animation or sound limits. **Not done:** `fn_80018DEC` (the fielder-bank buffer carve the README calls unverified) is decompiled at 98.9% in `src/static/model.c`, so its nine-buffer size can now be read from C; I ran out of time before reading it.
- **No contradiction found** with Clone Maker's per-character table addresses: the eleven charID tables in `constants.rs` (`ADDR_SUBFILES`, `ADDR_MASTER`, `ADDR_PAIRS`, `ADDR_ROWKIND`, `ADDR_SUBITEM_FILES`, `ADDR_GLOVE`, `ADDR_MODELMAP`, `ADDR_CHARSIZE`, `ADDR_JUMPTABLE`, `ADDR_ANIMPARAMS`, `ADDR_FAMILY`) and the game.rel offsets in `clone.rs` each match a symbol of the same start and size in Nino's `symbols.txt`. The descriptor addresses (`ADDR_PORTRAIT_DESC` and the menu ones) fall inside larger symbols and were not checked.

---

## (e) Already handled, confirmed

Each of these has a reader in Nino's source that indexes it the way Clone Maker assumes. Readers are 100% unless a percentage is given; I did not re-check every line here against the report.

- `charSizeMultipliers` 0x800E8300: `rep_1188.c:396-424`, `rep_37A8.c:1286`, `rep_E08.c:2466`.
- `lbl_800EEB18` model map: `model.c:2674` (`fn_80019C00`, 98.6%), `:2587` (`fn_8001A3FC`, only 65.7%, so inferred), `:4027` (an inline).
- `lbl_800F1D78` sub-files through `lbl_803CB790[charID*19 + track]`: `model.c:3903-4414`.
- 15 window tables 0x800FB798..0x800FBD80: `static_8004B284.c:118` (`fn_8004B284`), `static_8004B6EC.c:109` (`fn_8004BEB0`), `static_8004C094.c:65` (`fn_8004C510`).
- game 0x6EF8 `BatterHitbox`, 0x7690 (`game_batter.c:198-199`), 0x7870 (`rep_E08.c:1456-1576`), 0x79B4 and 0x7F10 (`rep_1188.c:396-424`, `rep_AC8.c:12625`), 0x7E34 (`rep_E08.c:2394`, `rep_18E8.c:948`), 0x8168 (`m_sound.c:744`, `:754`), 0x17000 (`rep_1E08.c:3429`).
- menus 0x241C `menu_char_a`: `rep_0568.c:1030`, `:1076`.
- Minigame voice dedupe by baseID (`m_sound.c:438-477`): the site `roster_identity.rs` rewrites.
- Whole stat row and chemistry row/column copy: consistent with `CharacterStats` in Nino's headers.

## Hand equipment checks

Use [the hand loader at c7b03edd0](https://github.com/LittleCoaks/mssb-dtk/blob/c7b03edd0/src/Unknown/model.c#L2354-L2428).
Run `emu/hand_sets.py` on the finished DOL. Check all 54 roster slots.
Reuse each actor with all four combinations of fielding arm and batting stance.
Check each of the three equipment pairs. Hold the transfer queue busy for
one call. Check that the next call completes the same request.
The test intercepts external calls. Use `emu/hand_files.py` to check the
requested files. Use Rio to check the rendered equipment.
