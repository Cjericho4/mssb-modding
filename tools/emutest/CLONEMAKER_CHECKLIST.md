# Clone Maker: emulator regression checklist (research notes, no code)

System under test (SUT) = the **Rust core** (`tools/clonemaker/core/src/clone.rs`, `menu.rs`, `colour.rs`), the code behind the app's
options. `tools/modding/clone_character.py` is the frozen reference and is **older**: it lacks `menu_char_a` (3D select
model), `charSizeMultipliers`, "Animations from", voice-bank merging for `--ui donor`, painted textures, multi-source clones, and its
`--colour-word` default is `none`, not the app's nearest-hue. Sources read: clone_character.py docstring, test_clone.py, test_matrix.py,
clone.rs, menu.rs, api.rs, README.md, mssb-dtk `.agent/{character_select,roster_flow,character_modding_report,addresses}.md`,
`emutest/{addr.py,routes.json,tier1_preview.json}`.

Confidence tags: **V** = verified in code (file:line area named), **D** = stated in decomp docs/user Rio test, **I** = inferred (needs a probe run), **?** = open question (section 6).

## 0. Notation

| Symbol | Meaning |
|---|---|
| C | source charID (Mario = 0 in every plan below) |
| S | donor slot charID that becomes the clone |
| A | "Animations from" charID; A = C when the option is unset (`clone.rs` `plan.anims`) |
| u(x) | `lbl_800E8558[x*6+2]` uniqueIdx (name/announcer/voice/lineup-portrait key). Row = `{family, baseCharID, uniqueIdx, isBase, isCaptain, colourIdx}`. Never hardcode u(C): read it from the **reference** disc |
| spec(S) | the clone's colour spec (`hue=..,keeplum=..`) |
| **MG** | main-grid donor: not a family member (family 0), has its own select-grid cell, e.g. Luigi 1, Bowser Jr 19. Clone Maker note: "replaces X on the select screen" (`api.rs:107`) |
| **CV** | colour-variant donor: non-base family member with no grid cell, e.g. Blue/Yellow/Green/Purple Toad 29/30/31/32, Blue Shy Guy 44. Note: "recommended" |
| ref disc | unpatched retail GYQE01 played through the same movie; the oracle for every "identical" check |

Routes (as requested): `title`, `captain_select`, `char_preview`, `teammate_grid`, `roster`, `lineup`, `at_bat`, `in_match`, `results`.
Mapping to what exists in `emutest/scenarios/routes.json`: `char_preview` there is the **minigame** character select (3D preview built by
`fn_80016710`, the only menu that builds a character from the ARAM hi body + overlay); `captain_select`/`teammate_grid`/`roster`/`lineup` have no
route yet. Routes that already exist: `main_menu`, `minigames`, `char_preview`.

Which body file each screen draws (decides which part of a broken patch you see where) (D: roster_flow.md 5.3-5.5, character_modding_report 1, 8):

| Screen / actor | Body source | Patched by |
|---|---|---|
| `at_bat` batter (slotKind 9, variant 1) | ARAM blob: `lbl_800F73B8[S] = {body(C), overlay O}` -> recoloured archive over the body's textures | pair + `master[O]` + blob move |
| minigame `char_preview`, cutscene/star (variant 1) | same ARAM path (`fn_80016710`/`fn_80016344`) | same |
| `in_match` fielders (incl. pitcher) and runners (variant 0) | **disc track 1** (low-detail `.gpc`) = `lbl_800F1D78[S*19+1]` | recoloured appended file |
| (fallback when blob not resident) | disc track 0 | recoloured appended file |
| `captain_select`, `roster` big faded 3D character | `menu_char_a[charID]` (menus.rel `.data+0x241C`, 54 x 16 B) | row copied from C, **not recoloured** (known limit L1) |

## 1. Randomness and CPU factors (apply to every row below)

**Pixel-oracle rule.** With stats ON a clone carries C's class, so `characterSelectScreen` assigns fielding positions differently from the ref disc and the match diverges from the first at-bat. On **D1/D3 (stats-ON or mixed), `at_bat`/`in_match` are checked structurally only** (memory, bones oracle, HUD pane frame, hue of the clone's own region), never by frame equality with ref. **D2 (stats OFF, Show clones OFF) is the pixel-oracle disc**: same stat rows give the same position assignment under the same movie, so masked frame equality vs ref is valid there for roster-onward screens.

| Factor | Where | Effect on tests |
|---|---|---|
| CPU team build | `fn_800415A8` (tries family columns 1..4), CPU auto-pick `fn_80067F70` (`randRange(0,19)`) | A clone appears on the CPU team only by chance. **Assert only on the human team.** |
| Auto-fill | `fn_2_102C8` (random strategy 0..2) | Never use Auto-fill in a route that checks clones. |
| Fielding positions | `characterSelectScreen` / `unsure_FillRosterPositions` (random free position when class slots are taken) | Which position the clone plays is random-ish; assert "some fielder slot has charID S", not slot index. (D) |
| Colour assignment, human team | n-th pick of a family base gets the next free member of `lbl_80108EDC` row (Toad row `[13,29,30,31,32]`); L button cycles to next free member (`fn_2_A040`) | Deterministic for a human. Order "13,29,30,31,32" is I (list order assumed); verify with `inMemRoster` charIDs. |
| Batting order | `lbl_803C6724.order[side][slot]` = pick order, editable on `lineup` | To get the clone first at bat, move it on the lineup screen. I |
| Match RNG | game RNG | Compare memory/pixels at fixed checkpoints, not outcomes. Same movie + same disc is deterministic; clone vs ref differ only if roster differs. |
| Unlock flags | `fn_2_2FC0`/`fn_2_348C`: for the 6 uniques in `lbl_803CB748`, every charID with that uniqueIdx is marked "taken" while locked | The harness uses a **fresh memory card each run** (routes.json main_menu). A clone of a locked character (u(C) in `lbl_803CB748`) is unpickable. Use an unlocked source (Mario). V (menus doc) |

## 2. Feature checklist

Each block: change / screens / memory / pixel / negative / confidence. "MEM" addresses are DOL RAM unless marked `[disc]` (offline cross-check on the
extracted patched disc, exact and cheap) or `[rel]` (REL has no fixed RAM address, `addresses.md` header: check offline or by pixels).
All patched tables sit in `main.dol` `.data`, loaded at boot, so they are readable from RAM at `title` onward.

### F00. Boot and ARAM blob (all setups)

| Field | Value |
|---|---|
| Change | Blob (ARAM master data) moved to end of `ZZZZ.dat`; `master[515]` descriptor and ARAM allocation immediates rewritten; only `.text` edits are those 8 bytes (+ F06's `fn_800698F8` head). Option ON or OFF alike. |
| Screens | `title` (boot reaches it, `main_menu`) |
| MEM | `lis r3,0x4D` at 0x800227EC / `addi r3,r3,0x6600` at 0x800227F4 now encode the new blob size = `master[515].packedSize` (`ADDR_MASTER 0x800EFD38 + 515*16`, word 3). `master[515]` offset >= retail ZZZZ size, 0x800-aligned. (V clone.rs "ARAM blob moved") |
| Pixel | Boot, health screen, title identical to ref (frame-compare with `boot` oracle). |
| Negative | Hang on logos / first loading screen (alloc size mismatch); crash at boot. (D symptom table 9) |
| Conf | V |

### F01. Recoloured body models: disc tracks 0/1 (every clone)

| Field | Value |
|---|---|
| Change | `lbl_800F1D78[S*19+0]` and `[S*19+1]` = new LZSS descriptors (flags 0x40B, size word has bit 30, offset 0x20-aligned and >= retail ZZZZ size) pointing at C's track 0/1 `.gpc` recoloured by spec(S). Tracks 2..18 see F03/F13. |
| Setups | MG and CV identical. Painted clone: F15. |
| Screens | `in_match` (fielding, pitching, running): low-detail track 1. `at_bat` falls back to track 0 only if blob not resident. |
| Rand | Which fielder position S plays is random (section 1). Runner appears only when S reaches base. |
| MEM | At `fn_8001758C` break (regs: r4 slot, r5 charID, r6 team, r7 player, r9 slotKind, r10 variant, per routes.json): r5 == S, r10 == 0 for fielders/runners. `[disc]` rows `0x800F1D78+(S*19+t)*16` t=0,1 differ from retail; **texture archive of S's track 1 == C's track 1 archive with recolour** (headers, dims, formats identical; only texels in selected regions change; skin/eyes/gloves untouched). Slot record `g_hugeAnimStruct+0x2C50[slot]+0x252` == S (s8). |
| Pixel | Fielder/runner model of S (structural, not ref-frame equality on D1/D3): same silhouette/pose set as ref Mario; dominant clothing hue within spec(S) tolerance (`hue=blue` etc.), skin and eyes unchanged vs ref Mario, glove leather unchanged. Non-clone players: structural check only on D1/D3 (see pixel-oracle rule), masked frame equality with ref on D2. |
| Negative | Source-coloured clone in field but coloured at bat (track 1 not recoloured); black/garbled textures; donor's original model (descriptors not repointed); crash at 0x800233A0 `f_InitActorWithLayout` (body/layout mismatch); hang when match starts loading (LZSS stream). (D 9) |
| Conf | V (code), I (pixel tolerances) |

### F02. ARAM pair + overlay (batter, minigame preview)

| Field | Value |
|---|---|
| Change | `lbl_800F73B8[S]` (s8[54][2], 0x800F73B8 + S*2) = `{pair[C].body, O}`; `O` = S's retail private master entry (overlay slot if S had one, else S's own body entry). `master[O]` = descriptor of a recoloured **texture archive** (same size as C's archive) appended to blob. |
| Setups | **CV**: O = donor's existing overlay entry (e.g. Blue Toad 34). **MG**: O = donor's own body entry (e.g. Luigi `master[1]`), whose `sizeFlags` becomes the archive size (0xC2C0 for Luigi->Mario case); harmless, do not flag (D 8). |
| Screens | `at_bat` batter; minigame `char_preview` (cursor starts on Bowser Jr 19, so an MG donor of slot 19 shows here with **no new cursor route**: ARAM hi body + track-15 bank, `fn_80016710(S, slot 0)`). |
| MEM | `pair[S][0] == pair[C][0]`, `pair[S][1] == O != -1`; `master[O]` word0 0x40B, word1 bit30 set, offset >= `master[515]` old size inside moved blob; all other 53 pairs unchanged (V test_clone.py 389-418). `fn_80016710` break: r3 == S, r4 == 0 (existing `preview_slot` memory oracle with `$character` = S). |
| Pixel | Batter / preview body = recoloured C: hue toward spec(S), shape equals ref C. |
| Negative | "Looks like plain source in matches, coloured in menus" or the reverse (pair vs track mismatch); black/garbled on clone only (overlay archive size/layout wrong). |
| Conf | V |

### F03. Skeleton/animation/attachment rows alias the source (always on)

| Field | Value |
|---|---|
| Change | `lbl_800F1D78[S*19+2..18]` = clean row of A (A=C default); `master[432+S]` (track-15 ARAM bank) = `master[432+A]`; `master[54+S*7+k]` (k0..6, sub-items bat/glove) = `master[54+C*7+k]`; `lbl_800F5D98[S*6+k]` = C's; glove list `0x800EEAAC` u16[S] = [C]; model map `0x800EEB18` s16; row kind `0x800F743C` u8; **model scale `charSizeMultipliers` 0x800E8300, 8 B/char = {in-game f32, menu-scene f32} = C's** (so a Toad clone of Mario is Mario-sized, not Toad-sized, Mario ~1.18 vs Toads ~1.40, D addresses.md); per-char setup switch `jumptable_800EEC40[S]` (S<48) = C's case. |
| Screens | `at_bat`, `in_match` (all three actions), `char_preview` |
| MEM | Each table row S == row C (A for tracks 2..18 and 432+S). Everything else byte-identical to ref (test_clone.py 416-450, the "differs only in intended tables" check). |
| Pixel | Clone's batting stance, swing, fielding, pitching, running = ref C's animations (same bone pose per frame under the same input): use the existing `bones` oracle with `bank {file: master, track: 15}`. Size: clone's height in pixels == ref C's (ratio test), not donor's. |
| Negative | Clone moves like the donor (rows not aliased); wrong height (scale row); crash on swing/catch (sub-item/bat/glove alias); missing bat/glove. |
| Conf | V (rows), I (pixel ratio) |

### F04. Stats and chemistry: "Give clones X's stats" (ON default)

| Field | Value |
|---|---|
| Change | ON: stat row S (0xA0 B) = row C except `CharID` (+0x24, s16) = S; chemistry (+0x3B+col): for every row j, `stats[j][S] := stats[j][C]` after rows are copied, so **chem(x,y) = orig[src(x)][src(y)]** (src(non-clone)=itself). OFF (`--no-stats`): rows and chemistry untouched, `menu_char_a` stride uses unmodified ids. |
| Setups | MG and CV the same. Multi-source (F16): src(x) per clone. |
| Screens | `roster` (four stat bars +0x37..+0x3A, five chemistry stars via `fn_2_75BE4`: avg of nonzero slot chemistry excluding captain, thresholds 15/35/55/70); `lineup`; `in_match` (pitch speeds +0..4, contact/power). |
| MEM | `Static_Stats_Tables` `lbl_8034E9A0 + S*0xA0` (loaded from ZZZZ+0x06CF8800 at boot): ON bytes == `+C*0xA0` except +0x24 == S; `[j*0xA0+0x3B+S] == [j*0xA0+0x3B+C]` all j, with `[S][S] == orig[C][C]` and `[C][S] == orig[C][C]`. After roster confirm: `inMemRoster` (0x80353BE0 + (team*9+slot)*0xA0): entry whose CharID == S has fields == row C except CharID. OFF: row S == ref row S byte for byte. All non-donor rows (and non-donor chemistry columns) == ref. |
| Pixel | `roster` stat bars of a hovered clone equal ref C's bars (ON) / donor's (OFF); chemistry stars of clone next to Mario show Mario self-chemistry (low). |
| Negative | Roster refuses the slot or odd stats; CharID in entry wrong (== C: clone would load as source's slot and its colour pair is lost); chemistry stars unchanged when ON. |
| Conf | V (clone.rs stats section), I (stars screen) |

### F05. Gameplay tables (game.rel) and DOL animation windows (always on in the app)

| Field | Value |
|---|---|
| Change | game.rel `.data` rows copied from C: voice base `+0x8168` (u16), hitbox `+0x6EF8` (0x24), charge `+0x7690` (2), runner timing `+0x7870` (6), `+0x7E34` (4), foot `+0x17000` (4), fielder hitbox/height `+0x79B4` (0x10), `+0x7F10` (2); DOL `lbl_800FB798` s16[15][54] column S = column A. When A != C the animation-timing rows (`0x7870` 6 B, `0x7E34` bytes 0-1) come from A instead. `--no-gameplay` (CLI only; **not exposed in the app**) keeps all but voice. |
| Screens | `at_bat`, `in_match` |
| MEM | `[rel]` (offline) row S == row C (A for the two timing rows). DOL `0x800FB798 + (k*54+S)*2` == `(k*54+A)`, k0..14. |
| Pixel | Batting contact box / swing timing: swing animation frames identical to ref C (bones oracle); catch/dive behaviours: record only. |
| Negative | Clone swings with donor's hitbox; crash on swing/catch. |
| Conf | V (tables), I (behaviour) |

### F06. Identity keys: uniqueIdx and `fn_800698F8` (Show clones as ON)

| Field | Value |
|---|---|
| Change | ON: `lbl_800E8558[S*6+2]` = u(C); `fn_800698F8` head (16 insns, 0x40 B) rewritten to `return lbl_800E8558[charID].uniqueIdx` keeping the Birdo contract (cell 0x11 returns 0x20 once when `lbl_8034E9A0+0x48AE` set; flag cleared on every return). family/base/isBase/isCaptain/colour bytes **unchanged**. OFF: whole function and table untouched. |
| Setups | MG and CV same (but MG with isBase=1 also changes records/star screens, L10). |
| Screens | Keys announcer, voice bank, lineup/results small portraits, per-grid gameplay row (`fn_8004B284`), unlock logic (`fn_2_2FC0`: locked-unique flags apply to S now). |
| MEM | `0x800E8558 + S*6`: byte2 == u(C), bytes 0,1,3,4,5 == ref; `0x800698F8..+0x40` == FINDCHAR_PATCH bytes (`FINDCHAR_PATCH` in `constants.rs`, written in `clone()`), `+0x40..+0x170` == ref. All 54 charIDs c != donors: `fn_800698F8(c)` result equals ref (test_clone.py 223: u == retail grid for all). Birdo (17) with flag set returns 0x20 then clears flag. OFF: whole function == ref, table == ref. |
| Pixel | None direct (see F07/F12/F08). |
| Negative | Announcer/menus still use donor's name (remap not taken); OSPanic or wrong grid index for a retail character (regression in the rewritten head); Birdo alt-grid flag never clears. |
| Conf | V |

### F07. HUD card portrait (at_bat)

| Field | Value |
|---|---|
| Change | ON: texture `30+S` of the 54-portrait file (ZZZZ.dat 0x1A6B3000, 50x50 CI8 + RGB5A3 palette) := C's pixels with palette recoloured by `spec.for_palette()` (widened boxes), file re-packed **in place** (descriptor unchanged). OFF: file untouched. |
| Setups | MG and CV same, key = **charID** (pane frame `stats.CharID<<16`, `fn_3_91D1C`). |
| Screens | `at_bat` (batter card, pitcher card) |
| Rand | Pitcher identity depends on fielding position (random); put the clone at bat first. |
| MEM | `[disc]` portrait file descriptor words at 0x800EEFE0 and 0x800E8B18 unchanged; decompressed size unchanged; textures 30+c for c != donors byte-identical; `pixels(30+S) == pixels(30+C)`, palette != C's (V test_clone.py 333-346). Emu: batter card pane frame field == S<<16 (pane+0x5C). |
| Pixel | Card crop for S has the same structure as ref C's card (face/cap shape) with hue shifted toward spec(S); skin/eyes within tolerance of ref C; **other characters' cards identical to ref**. OFF: card == ref donor's card. |
| Negative | Donor's own face on the card (portrait not copied) or Mario face in wrong hue; any other character's card changed (shared buffer written). |
| Conf | V, I (tolerances) |

### F08. Menu art keyed by charID: preview name, mini picture, grid portrait

| Field | Value |
|---|---|
| Change | ON: in common file (ZZZZ 0x1A9FE800): name frame (texture `c<29?c:c+28`, 111x18 CI4) of S points at C's pixels (shared palette, not recoloured), mini picture (texture `153+S`, 52x60 CI8) at C's pixels + private recoloured palette; grid file (0x18AEE800): portrait texture `4+S` (50x50 CI8) at C's pixels + private recoloured palette. Files re-packed in place, else appended with every descriptor copy rewritten (DOL x2 each, menus/game/challenge.rel copies). OFF: untouched. |
| MG | `teammate_grid` / `captain_select` (if captain-capable: Luigi 1, Bowser Jr 19, ...): the donor's **own grid cell** now shows C's face (recoloured, name, mini pic). I for `captain_select` (assumed to use the same grid scene `fn_80051D00`, with `lbl_800FE5D4` captain cells). |
| CV | Grid cell **unchanged** (cell holds base charID 13; L2). Clone shows only on `roster`: mini picture (sequence 0x83, frame S) and preview name (sequence 0x82, frame S) on the picked team slot and on hover; roster card via `fn_2_7F8BC`. |
| Screens | `teammate_grid`, `captain_select`, `roster`, also colour cycle (L) refresh via `fn_2_776A0` |
| Rand | Deterministic for the human team. |
| MEM | `[disc]` (`patch_menu_art`, `MenuTextures::retarget`, `menu.rs`) name texture headers (hdr+0 pixel offset) `names[S]` -> `names[C]` data; `mini[S].data == mini[C].data`, palette != C's and 32-aligned private; `portrait[S].data == portrait[C].data`; **48 distinct mini buffers (4 alias groups {12,42} {20,43} {27,52,53} {48,49,51})**: patching 42/53/49/51 must not alter their alias partners (12, 20/43, 27/52, 48). All other textures byte-identical (test_clone.py `check_menu_art`). Emu: pane `0x58+side*9+cursor` field `0x5C` == S<<16 on roster. |
| Pixel | `roster` hover name text crop == ref C's name text crop (same texture, mask out the name box); mini picture: structure == ref C's, hue toward spec(S); MG grid cell: structure == ref C's cell, hue toward spec(S), other cells identical to ref; CV grid: **all cells identical to ref**. |
| Negative | Donor's own name/face on roster; any alias partner recoloured by accident (donor 42 changes 12's mini picture, 43 -> 20, 52/53 -> 27, 49/51 -> 48); a base cell changed for a CV donor; garbled name; crash on roster/records screens. |
| Conf | V (code, offline), D (donor-portrait explanation Rio, user test 2026-10-23), I (`captain_select` scene) |

### F09. Name-box colour ("colour word"): option "Keep the donor's name-box colour"

| Field | Value |
|---|---|
| Change | Not words: labels 0..6 are the coloured box behind the hovered name (pane `0xAE+side`, common seq 0x7B), chosen by a charID switch in menus.rel `fn_2_74F40` (`.data+0x2D844`, 42 relocation addends for charIDs 12..53). Retail: label 1 red {13,16,20,22,25,34,42,50,52}, 2 blue {21,24,29,33,44,51,53}, 3 yellow {23,30,36,45}, 4 green {12,26,27,31,35,43,46,49}, 5 purple {32}, 6 black {47}, 0 plain. **Default (OFF = `ColourWord::Clone`)**: each **CV** donor gets the label of the preset nearest hue(spec) (red/orange->1, cyan/blue->2, yellow->3, green->4, purple/pink->5, never 6); only entries that change are edited. **ON (`Donor`)**: untouched (retail). **Show clones as OFF**: untouched, menus.rel not repacked for this. **MG donors**: no box (`family==0`; `fn_2_74F40` draws it only for family != 0), so no change. Challenge mode hides the box. |
| Screens | `roster` (hover a clone slot), colour cycle |
| Expected table (Mario source, default Toad four) | 29 hue=blue: retail blue = kept; 30 hue=green: retail yellow -> **green**; 31 hue=purple: retail green -> **purple**; 32 hue=yellow: retail purple -> **yellow**. With Keep ON: 29 blue, 30 yellow, 31 green, 32 purple. |
| MEM | `[rel]` offline only (no fixed RAM; `patch_colour_word`, `colour_label`, `label_for_hue` in `menu.rs`; `ColourWord` in `clone.rs`): menus.rel `.data+0x2D844+(S-12)*4` relocation addend (`.text` case offsets 0:0x7559C 1:0x7556C 2:0x75574 3:0x7557C 4:0x75584 5:0x7558C 6:0x75594) matches table above; other 41 entries retail. |
| Pixel | Box region behind the name: mean colour equals the box seen when retail disc hovers a charID with that label (compare box pixels only, mask text). |
| Negative | Grey/plain box on a clone (python default `none` leaked); donor's colour when it should be nearest-hue; black box; box shown on challenge screen; a retail character's box changed. |
| Conf | V (code), D (label groups; "plain" 0 and exact box colours inferred from the switch, textures not decoded), I (pixel mask) |

### F10. 3D select model (`menu_char_a`) and menu model scale

| Field | Value |
|---|---|
| Change | ON: `menu_char_a[S]` row (menus.rel `.data+0x241C + S*16`) := C's row (so the big faded character is **C's model in its own colours**, L1) and the menu-scene scale in `charSizeMultipliers` (F03). **Skipped** for a donor whose new model exceeds the preview stride (largest `sizeFlags & 0x0FFFFFFF` over stat rows 0..52, 32-aligned; row 53 not scanned); the app log says "3D select models of X kept". OFF: untouched. |
| Screens | `captain_select` (actor charID `lbl_800FE5D4[selection]`), `roster` (actors 0/1: `inMemRoster[side][...].stats.CharID`; actors 2/3: `F410.gridPick`) |
| MEM | `[rel]` row == C's row (or == retail when skipped; read the log line); anchors `patch_menu_models`, `menu_model_stride` (`menu.rs`). Emu: `fn_2_18148` stage 1 reads `modelCharID[command]` == S while hovering/captain-picking S. |
| Pixel | Big model has C's shape (not donor's), **in C's original colours** (expected, L1). Do not assert clone hue here. |
| Negative | Donor's own big model (row not copied, or silently skipped); crash/overflow on select screen when source model > stride (slot 53); texture garble. |
| Conf | V (menu.rs), D (README/release notes: own colours), ? whether `captain_select` actor path is as read by Codex (not matched) |

### F11. Select grid cell and colour assignment must NOT change (invariants)

| Field | Value |
|---|---|
| Change | Nothing: `lbl_800FDE84` (grid cells), `lbl_800FE5D4` (captains), `lbl_80108EDC` (families), `lbl_80108DB8/DDC`, family/base/colour bytes of `lbl_800E8558`. |
| Screens | `teammate_grid`, `captain_select`, `roster` |
| MEM | All equal to ref (test_clone.py 326: all other `lbl_800E8558` rows unchanged). Behaviour: picking Toad 5x on one team yields charIDs 13,29,30,31,32 (clones at 29..32 for the default set); hover on grid cell of base Toad = retail art. |
| Pixel | CV donor's family cell identical to ref (known limit L2). MG donor's cell changed (F08). Picked-by-P1 badge appears on the **base** cell (`fn_800506E8`, keyed by base charID), V. |
| Negative | Base Toad tile altered; a clone slot unpickable (family list corrupted); two picks of Toad give the same colour. |
| Conf | V (code), D (user Rio test: "put Toad on a team several times"), I (order) |

### F12. Announcer call-out and character voice

| Field | Value |
|---|---|
| Change | ON: both key off u(S) = u(C) (F06): call-out `fn_800628D4(charID)` -> `sfx = lbl_80108DF4[fn_800698F8(charID)]` (0x80108DF4, u16[33], ids 0x1C4..0x1E5); voice bank `sound.(5+u)` (DOL `lbl_800EF508` row 5+u), SFX = game.rel `+0x8168[S]` (= C's base, +13 lines, `VOICE_LINES`) + line. **OFF (`--ui donor`)**: u(S) stays donor's, so the game loads the **donor family's** voice bank but plays C's SFX ids, so Clone Maker **merges C's voice samples into every affected donor bank** (new `sound.{5+u_D}` file appended; descriptor in main.dol + challenge.rel copies rewritten; build error if merged banks could exceed sound ARAM `0x804000-0x4500`); call-out says the **donor's** name. |
| Screens | Call-out: `captain_select` (captain pick, `fn_2_12A70`), `teammate_grid` confirm (`fn_2_DFAC`, I), `at_bat`/`in_match` batter+pitcher intro (`fn_3_10CC20`, `fn_3_B49D4`). Voice: `at_bat`, `in_match`. |
| Rand | Which voice line plays is random. Assert id range, not a specific id. |
| MEM | Break `sndFXStartEx` 0x800C836C (not in `addr.py` yet) at the intro: r3 == `lbl_80108DF4[u(C)]` ON, `lbl_80108DF4[u(donor)]` OFF; voice ids in `[voiceBase(C), voiceBase(C)+12]` in both. `[disc]` OFF: `lbl_800EF508` row `5+u_D` differs from ref and group id unchanged; ON: rows == ref. |
| Pixel | n/a (audio). Use audio-event log or HLE sound-command capture, not pixels. |
| Negative | Clone silent (bank vs SFX ids mismatch; fixed in Rust core, D); donor's name called when ON; sound-memory overflow/crash at match start (merged banks); announcer plays nothing at intro. |
| Conf | V (code), D (user Rio test: "extra Toad gets Mario's voice and announcer call", ON), I (`sndFXStartEx` arg capture, OFF path audibly untested) |

### F13. "Animations from" (per clone, e.g. Mario with Luigi's animations)

| Field | Value |
|---|---|
| Change | Clone S plays A's banks: tracks 2..18 rows = A's, `master[432+S]` = `master[432+A]`, DOL windows column S = A's, timing rows (`0x7870`, `0x7E34` b0-1) = A's; hitbox/charge/foot/size/voice stay C's (V clone.rs `TIMING_ROWS`). Body textures/model/sub-items/glove stay C's. Only offered when the skeleton "fits" (bone-ID check, `anims.rs`); "Some bones differ" fits can look glitchy. |
| Setups | CV or MG. Per clone (A may itself be a donor slot; rows read from the clean table). |
| Screens | `at_bat`, `in_match` |
| MEM | `[disc]/RAM` rows as F03 with A. Emu: `bones` oracle per bank (`track 15`, `sequence_base 105`): S's pose per frame == A's pose, not C's. |
| Pixel | Batting idle/swing (`BatterIdle` id75, `BatterSwingBat` id77, 6 frames) match A's under the same input; no popped/glitchy limbs for "exact fit" A; for "some bones differ" only assert no crash and bone-dropped set equals the app's warning list. |
| Negative | Clone ignores option (plays C); animation timing from the wrong character; missing bone track -> bone at rest (`ANIM_TRACK_DROPPED` class); crash. |
| Conf | V (code), D (README: hitboxes "not well tested", glitches), ? exact behaviour of dropped bones in Dolphin |

### F14. Colour, "Colours to change", "Keep shading" (spec)

| Field | Value |
|---|---|
| Change | spec = `hue=<name|0..1>,keeplum=<0..1>[,region=i/j]`. Hue shifts only texels in selected regions (default: C's main colour); **skin, eyes and glove leather never change**; keeplum (default 0.5, one value for the whole game) blends how much the original luminance is kept (1 = original shading, 0 = flatter/brighter). Region ticks are per source (apply to all its clones). Same spec drives body (F01/F02), HUD (F07), menu art (F08), name-box label (F09). |
| Screens | all that show the clone |
| MEM | `[disc]` texture archives: texels outside selected regions byte-equal C's (test_matrix.py); CMPR block mode unchanged. |
| Pixel | Dominant hue of clothing region within tolerance of spec hue across body, HUD, mini, grid (one tolerance per surface: body tighter, menu art looser because palette recolour uses widened boxes); keeplum=1.0 clone has lower luminance deviation from ref C than keeplum=0.5. Use the same slot in two discs (D1 vs D3 slot 32) for a cross-disc comparison. |
| Negative | Clone unchanged colour; skin/eyes/glove tinted; whole model tinted (regions ignored); wrong hue between body and portrait (spec not shared). |
| Conf | V (colour.rs), I (all pixel tolerances); known rough spots on DK and Peach (L8) |

### F15. "Own textures" (painted PNG folder)

| Field | Value |
|---|---|
| Change | Painted texels replace the recolour on that clone's body copies (tracks 0/1 and ARAM overlay); **no colour recolour on the body** for that clone, but the colour spec **still drives HUD/menu art/name box** (`clone.rs` uses `rc` for portraits and name word regardless). Low-detail track-1 textures get a shrunk copy of the paint only where retail low-detail is a shrunk copy of the body texture (PSNR >= 25 dB); other low-detail textures keep C's colours. |
| Screens | `at_bat` (full paint), `in_match` fielders/runners (partial, low-detail) |
| MEM | `[disc]` archive texels of painted textures == encoder output of the PNG (within texture-format quantisation); unpainted ones == C's original. |
| Pixel | Painted marker texture visible on batter; on fielders only where the shrunk-copy rule applies; HUD/menu pictures follow the colour spec, not the paint. |
| Negative | Paint absent at bat; batting model painted but fielder fully recoloured by spec (recolour applied to painted clone); wrong size texture accepted. |
| Conf | V (code header and `clone.rs`), ? whether menu portraits for painted clones are meant to follow the dropdown colour |

### F16. Multi-source clones (clones of several characters)

| Field | Value |
|---|---|
| Change | Each clone copies its own source (`from`): u(S)=u(src(S)), stats/chemistry per F04, menu rows per clone, `menu_char_a`, voices (OFF: bank merged per family). A cloned character cannot also be a donor. |
| Screens | all |
| MEM | Per-clone versions of F01-F08 with src(S). Chemistry rule chem(x,y)=orig[src x][src y] also holds across two clones of different sources. |
| Pixel | Each clone shows its own source's face/name/body. |
| Negative | Clone shows the first source for every slot; stats from the wrong source. |
| Conf | V (code), I (pixel), README says only Mario/Peach/King Boo/DK tested in Rio |

### F17. "Show clones as ..." OFF (`--ui donor`) as a whole

Expected state: F06, F07, F08, F09 (not edited), F10 all **retail** for S (donor's own name, card, preview name/picture, box, big model); F12 call-out is the donor's, voice is C's via merged bank; F01-F05, F13-F15 unchanged (model, animation, stats if ON, gameplay tables). Pixel: `roster`/`at_bat`/`lineup` show the donor's own art identical to ref; in-match model is recoloured C. Negative: any source art or name visible. Conf: V.

### F18. Everything else stays identical to retail (global)

| Field | Value |
|---|---|
| MEM | Every non-donor charID row of every table above equals ref (`lbl_800E8558`, `lbl_800F73B8`, `lbl_800F1D78`, master, stats rows + chemistry columns of non-donors vs ref, game.rel rows, jump table, `charSizeMultipliers`, `menu_char_a`), `.text` differs only at the 8 blob-size bytes and the `fn_800698F8` head (V test_clone.py 450-452). |
| Pixel | Non-clone characters (Mario himself, base Red Toad, a Pianta) in `teammate_grid`/`roster`: frame-equal to ref (masking clone pixels) on every disc. In `at_bat`/`in_match`: frame-equal to ref **only on D2** (pixel-oracle rule, section 1); on D1/D3 compare structure/memory. |
| Negative | A shared buffer (alias group, family-shared texture, 54-portrait file) modified, so a neighbour changes; Birdo/Mario announcer or name broken. |
| Conf | V (offline), I (emulator pixel equality, needs masking of clone regions) |

## 3. Quick feature x setup x option matrix

| Feature | MG donor | CV donor | Option that flips it |
|---|---|---|---|
| F01/F02/F03/F05 model, ARAM pair, rows, tables | yes | yes | "Own textures" (F15), Animations (F13) |
| F04 stats + chemistry | yes | yes | Give stats (OFF = donor's) |
| F06 uniqueIdx, `fn_800698F8` | yes (also records/star, L10) | yes | Show clones as |
| F07 HUD card | yes | yes | Show clones as |
| F08 grid portrait | **own cell changes** | cell **unchanged** (L2) | Show clones as |
| F08 roster name + mini picture | yes | yes | Show clones as |
| F09 name-box | none (no box) | nearest hue (default) / retail (Keep ON) | Keep donor's name-box colour, Show clones as |
| F10 3D select model | C's model, C's colours | same | Show clones as |
| F12 announcer/voice | C's | C's | Show clones as (OFF merges bank) |

## 4. Recommended minimal clone set (3 discs + the reference disc)

Source Mario (0, unlocked on a fresh card) everywhere unless stated. Always add the **ref disc** run (same movies) as the oracle.

| Disc | Setup | Options | Covers |
|---|---|---|---|
| **D1 "full ON"** | Donors: **Bowser Jr 19 (MG, hue=pink)**, **29 hue=blue**, **30 hue=green**, **31 hue=purple**, **32 hue=yellow** (the app's default Toad four + one MG). keeplum 0.5, no paint, A=C | Show clones ON, stats ON, Keep name-box OFF | F00-F12, F14, F18: all four name-box cases (29 kept, 30/31/32 changed), CV grid unchanged, MG grid changed, 5 Toad pick order, announcer/voice, HUD. Bowser Jr on slot 19 is reachable by the **existing** `char_preview` route (cursor starts on 19). Needs `private_entry(19)` (? check with `--list-slots`; else use Luigi 1 and add a cursor route). |
| **D2 "full OFF" = the pixel-oracle disc** | Donors **19 (MG)**, **29**, **32** (blue, yellow) | Show clones OFF, stats OFF | masked frame equality vs ref on every roster-onward screen (positions identical to ref); F17, F04 OFF, F12 OFF (merged voice bank, donor call-out), F06/F07/F08/F09/F10 retail checks, F00 boot with merged banks. |
| **D3 "extras"** | Source Mario: **29 with Own textures** (a loud marker colour), **32 hue=yellow, keeplum 1.0, Animations from Luigi**. Source Peach (multi-source): **44 Blue Shy Guy hue=pink**. | Show ON, stats **OFF**, Keep name-box **ON** | F13, F14 (keeplum vs D1 slot 32), F15, F16, F09 Keep ON (retail box on 29 and 32 and 44), F04 OFF with menu stride. Locked-character caveat: Peach is unlocked. |

Per-route to-do on each disc (human team only, no auto-fill): `title` -> `captain_select` (MG donor if captain) -> `teammate_grid` (pick Toad 5x) -> `roster` (hover each clone, cycle L once) -> `lineup` (move clone first) -> `at_bat` (batter + pitcher cards) -> `in_match` (one half-inning each: fielding, pitching, a runner) -> `results`.

## 5. Known limitations the suite must expect (record, never fail)

| ID | Limitation | Source |
|---|---|---|
| L1 | Big 3D select model (captain_select / roster) shows the **source's model in its own colours**, never the clone's colour. Assert shape only. | README Known issues, v0.4.0 notes (D) |
| L2 | CV donor's select-grid tile stays the family base (retail art/name); the clone appears only after picking the base several times or L-cycling. MG donors' tiles do change. mssb-modding #3 (skin picker) is the fix. | character_select.md 8.2/section 3 (D) |
| L3 | Lineup, team, results and in-game small portraits (uniqueIdx-keyed 32-texture file at 0x18ED7000) show the **source's original-colour art** with Show clones ON (donor's with OFF), never the clone's recolour. `clone.rs` opens only the three UI files 0x1A6B3000, 0x1A9FE800, 0x18AEE800 and never 0x18ED7000. README ("lineup ... a picture in the clone's colour") overclaims: report it. A recoloured face on `lineup` would mean that file was patched (negative case). | character_select.md 8.3, `clone.rs` UI section (V) |
| L4 | `menu_char_a` redirect skipped if the source's model is larger than the preview stride (rows 0..52); donor's own big model then shows. Read the app log. | menu.rs |
| L5 | Name-box label has only 5 colours (never black, never "plain" for CV); MG donors show no box. | menu.rs, api.rs |
| L6 | Clone chemistry = source's: clone-source and clone-clone chemistry is the source's self-chemistry (low). Issue #6. | character_select.md section 7 |
| L7 | "Animations from": glitchy limbs for "Some bones differ"; hitboxes may change; track-15 and timing rows follow A. | README (D) |
| L8 | Recolour rough spots (DK, Peach, patches keep old colour); Peach needs both pink regions ticked (#16). Use Mario for hue assertions. | README (D) |
| L9 | Records/star screens: an MG base donor (isBase=1) inherits the source's row (keyed by uniqueIdx). Not in the route list. | character_modding_report section 9 (D) |
| L10 | Random factors (section 1): CPU roster, fielding position, voice line, auto-fill. | roster_flow.md |
| L11 | Painted clone: only part of the low-detail fielder textures are painted. | custom_textures.rs header (V) |
| L12 | Locked source (uniqueIdx in `lbl_803CB748`) makes donors unpickable on a fresh save. | character_select.md section 5 |
| L13 | `fn_800698F8` no longer bounds-checks / panics (negative or >=54 charID reads past the table). Not observable by the routes. | character_modding_report section 8 |
| L14 | Patched ISO exceeds standard size; Gecko codes must be off; online/ranked modes not applicable. | README, clone_character.py |
| L15 | `lbl_800F73B8`-style model caches (`g_hugeAnimStruct+0x2D54/0x2D3C`) are keyed on charID only: fine for clones (own charID) but a stale cache across discs is a harness bug, not a clone bug. | roster_flow.md 5.4 |

## 6. Open questions (to settle with a probe run before asserting)

1. Expect `private_entry(19) == Some(19)` (19 is in no `lbl_80108EDC` family row); confirm via `--list-slots`/`donor_choices` on the ref disc, else fall back to Luigi (1) plus a cursor route.
2. `captain_select`: does it use the DOL grid scene (`fn_80051D00`) and the same grid portrait file as `teammate_grid`? Which MG donors are captain-capable (`lbl_800FE5D4 = {0,1,4,6,2,9,5,17,11,3,10,19}`)?
3. Order of colours assigned by repeated Toad picks (13,29,30,31,32?), and the exact L-cycle behaviour with taken members.
4. (Settled V, see L3.) README overclaims the lineup picture colour; file as a doc bug, assert the source's original art.
5. Exact call site of the announcer on `teammate_grid` confirm (`fn_2_DFAC` vs a caller of `fn_800628D4`); `sndFXStartEx` (0x800C836C) is not in `addr.py`.
6. Which batting-order slot the clone holds by default, and how to place it first via `lineup` in a route.
7. Painted clones: should HUD/menu art follow the dropdown colour (current code: yes)? Name-box for painted clones too?
8. Which six uniques are in `lbl_803CB748` (read it from the ref disc and refuse a locked source).
9. Which implementation is the SUT: Rust core (assumed) or the frozen Python (differs: colour word default, no `menu_char_a`, no scale, no anims, no voice merge).
10. Pixel tolerances (hue distance per surface, silhouette similarity) are unmeasured; derive from the first D1 run and store in `thresholds.json`.
