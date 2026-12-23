# Clone Maker core

Native Rust port of `tools/modding/clone_character.py` and the logic in
`clone_gui.py`, for clean Mario Superstar Baseball USA (GYQE01) discs. It does
not invoke Python or compile the game. Original inputs are read-only.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --manifest-path tools/clonemaker/core/Cargo.toml
./tools/clonemaker/core/target/release/mssb-clone --help
./tools/clonemaker/core/target/release/mssb-clone \
  --disc orig/GYQE01 --source luigi --slot 29:blue --slot 30:red \
  --out .scratch/luigi --iso .scratch/luigi.iso
```

Use one `--stat SLOT:FIELD=VALUE` argument for each override. For example, add
`--stat 29:speed=85 --stat 30:speed=31` to give the two clones different running speeds.
Other values come from the source by default. Add `--no-stats` to inherit the donor's values.
Display bars and gameplay stats have separate controls. See the field names in
[`src/stats.rs`](src/stats.rs).

The CLI accepts the Python patcher's flags and retains its help, planned-edit,
listing and patch messages. `mssb-clone-probe` is a file-oriented interface for
local differential tests, separate from the user CLI.

The `textures DISC CHARID OUTDIR` probe writes decoded textures and fixed-spec
recolours; `api DISC OUTDIR` captures window API results. To measure recolours
through the window's colour-spec path, use:

```sh
./tools/clonemaker/core/target/release/mssb-clone-probe \
  recolour orig/GYQE01 2 .scratch/recolour/2/cases.json .scratch/recolour/2
```

`recolour DISC CHARID CASES.json OUTDIR` reads the audit tool's
`{"source":2,"cases":[{"name":"blue_keep0.5","colour":"blue","keeplum":0.5,"regions":null}]}`
format and writes `OUTDIR/<name>.gpc` from the source's effective body. Colours
accept presets or custom `#rrggbb`; regions are indices, or `null`/omitted for
defaults (an empty list selects no regions). It calls `api::colour_spec`,
`api::region_selection` and `SourcePreview::recoloured`, preserving the current
window behaviour, including custom-colour limitations.

`recolour_audit.py --backend rust --rust-dir .scratch/recolour` writes a
`cases.json` per source and requires the corresponding GPC files. On the first
run it reports missing bodies; generate each source's files with the probe,
then rerun the audit with the same `--rust-dir`.

## Window integration

`api::Core` implements the commands in [`../API.md`](../API.md). Keep one
instance as Tauri state. Run `open_game`, `source_info` and `preview` off the
window thread: first previews load and analyse the actual body textures.
`Core::create(job, emit)` starts a worker and returns its join handle. Forward
each `api::Event` to the corresponding Tauri event name with the payload;
serialized events have `{event, payload}`. `Core::cancel()` sets a flag checked
at the next progress step. The standalone `api::run_job` supports a caller-owned
worker and cancellation token instead.

`Core::validate_job` returns `Option<ApiError>` (`null` or `{error}` in JSON).
Jobs, previews and return types derive serde traits. `api::load_game`,
`donor_choices`, `default_rows`, `colour_spec`, `SourcePreview`, `pick_hint` and
`friendly_error` are also available to non-Tauri callers.

Preview PNG *pixels* match Python; PNG compression bytes are not part of the
window contract. Before/after atlases use the actual patcher's recolour path.
Jobs write `name.log` beside the destination. Each job builds its ISO in a private work folder on the same filesystem.
A successful build renames the completed ISO to the destination. A cancelled build preserves any previous ISO and its new log.
The job removes its scratch extraction unless `keep_work` is true.

## Verification

CI tests require no retail assets:

```sh
cargo test --manifest-path tools/clonemaker/core/Cargo.toml
cargo fmt --manifest-path tools/clonemaker/core/Cargo.toml --check
cargo clippy --manifest-path tools/clonemaker/core/Cargo.toml --all-targets -- -D warnings
```

Local differential checks require user-provided retail files. The runner builds
the C codec for the Python reference and the release Rust binaries, and removes
its generated discs/ISOs automatically, including on failed comparisons:

```sh
source .venv/bin/activate
python tools/clonemaker/difftest.py --synthetic --codecs --helpers --iso
python tools/clonemaker/difftest.py --textures --api --gui
python tools/clonemaker/difftest.py --full-grid
python tools/clonemaker/difftest.py --sound --voice-grid
```

Voice (#29): a clone always speaks with its source's voice. The core writes the
source's SFX base (game.rel 0x8168) to the clone rows in every mode, and with
`--ui donor` merges the source's voice into the donor family's bank
(`src/sound.rs`), checks the merged file (`verify_merged`) and refuses a merge
whose worst-case match could overflow MusyX's ARAM sample heap. These are the
only intended differences from the frozen Python reference: `--voice-grid` runs
the voice cases and every other case accepts exactly those bytes (0x8168 rows,
merged banks at the end of ZZZZ.dat, their DOL/challenge.rel descriptors, the
re-packed RELs) and reads each merged bank back with `tools/datamap/sound.py`.
`--sound` rebuilds all 32 retail voice banks byte-identically and verifies all
992 donor/source merges.

Name box (#19): on the roster screen a colour-variant charID's name sits on a
coloured box (menus `fn_2_74F40`, labels 1..6 red, blue, yellow, green, purple,
black; 0 plain). The core's default `--colour-word clone` gives each such donor
the box of the preset nearest its clone's hue (`menu::label_for_hue`) and leaves
entries that already match, so a clone coloured like its donor changes nothing in
menus.rel. `--colour-word none` (the reference's default, plain boxes) and
`donor` stay byte-identical to the reference; difftest accepts exactly the
changed jump-table addends in the decompressed menus.rel (API.md).

Select-screen models (#19): the big 3D character behind the captain/teammate
screens is `menu_char_a[charID]` (menus.rel `.data+0x241C`, plain descriptors
with no relocations and no other copies; `fn_2_18398` picks the charID from the
captain grid, the roster or the grid cursor, `fn_2_18148` loads it). With
`--ui source` each donor's row becomes the source's (`menu::patch_menu_models`,
which refuses a table whose 54 rows are not distinct retail descriptors). The
model keeps the source's own colours. The preview buffer stride
(`fn_2_17C88` / `fn_2_17ED8`) is the largest `menu_char_a[charID]` over stat rows
0..52 only (row 53 is never scanned), rounded to 32 B; `menu_model_stride`
recomputes it on the patched table and stat charIDs, and a donor whose new model
would not fit keeps its own row (logged). With retail stats every row 0..52
names its own charID, so the source's row is always scanned and the redirect
always fits; the check guards non-retail stat charIDs (and slot 53).

The second per-character model table (`menu_char_c`, `lbl_2_data_2FA60`, menus.rel `.data+0x2FA60`,
54 descriptors of larger files) gets the same redirect for the same slots
(`menu::patch_menu_models_c`). `fn_2_8E6A4` loads row `lbl_2_data_2FDC0[unique index]`, one of the
32 base charIDs, for the character picked on a 32-character grid (`fn_2_5A224`; the screen was not
identified). The setup routines use the preview actor ID for the model hooks and hand bones.

* Only a clone in a base slot (Luigi, Boo, ...) is affected; rows of colour-variant charIDs are
  written too but never read.
* No size check: `ARAMTransfer` gets a null destination and allocates the file's own size
  (`dvdsys.c`). Retail row 1 (0x62C34 B) is already larger than the slot `fn_2_8DCD8` sizes from
  the 13 scene models at 0x2F990.
* Retail row 22 (Red Pianta) names Red Paratroopa's file, the same descriptor as row 20. A Red
  Pianta clone therefore gets row 21, the Pianta file retail shows. Every other row holds a model
  of its own family (compared with the `menu_char_a` files).
* Petey in Luigi's slot keeps Luigi's row here too, like `menu_char_a`. Whether this scene has the
  captain screen's problem was not tested.
* The model keeps the source's own colours, and the text on that screen still comes from the
  unique index. Not tested in Dolphin.

The preview actor ID at `+0x252` follows the model rows that actually changed.
The patch covers the captain and teammate store at `0x181CC` and the second
screen's mode 2 stores at `0x8DAD0` and `0x8E82C`. These offsets start at
menus.rel `.text`. The three stores use a 256-byte map. It leaves every byte
outside the roster unchanged. A retained preview such as Luigi for Petey keeps
its original ID. Donor menus skip this patch. The menu text grows by 352 bytes
including alignment. Read section offsets from the output REL header.

`menu_char_b` (`.data+0x12EC0`) is left alone, and nothing live reads it:

* The only code that references it is `fn_2_47540`, `fn_2_477C0` and their inlined copies in
  `fn_2_478F4` and `fn_2_481F4` (four sites, found from the relocations of the retail menus.rel).
  Nothing in menus.rel calls `fn_2_481F4` or takes its address, so the chain is unreachable.
* The loops do not read it as 54 rows. Retail `fn_2_477C0` steps 0x130 bytes (19 rows) 54 times,
  the shape of main.dol's `lbl_800F1D78[charID*19 + track]`, so from the fourth step it reads past
  the table: the first word out of bounds is a disc offset (`lbl_2_data_1324C+8`), which would
  make the buffer 0x8ED7000 B. `fn_2_47540` does the same with rows `i*19 + 2..5`.
* `fn_2_481F4` would load that scene's models through main.dol's `fn_80016710`, not from this
  table.
* Retail points rows 24-26, 29-47 and 52-53 at Mario's file and 49-51 at Gray Dry Bones'.

`--grid` runs the sampled matrix and option switches. `--full-grid` additionally
compares every source with every preset, grouping the eight presets into eight
clone rows per source. Eight Bowser HUD portraits outgrow the retail space, so that file
moves to the end of ZZZZ.dat; two four-clone groups check the in-place case too.
Each successful case compares all output files,
the ISO bytes and normalized logs; sampled default-compatible cases also run
`test_clone.py --patched` (excluding disabling flags and forced menu relocation,
whose changed behavior contradicts some validator assumptions). `--textures` compares every source's decoded textures,
regions, 12 recolours and all 65,536 RGB5A3 entries per spec. `--api` checks all
54 sources' donor choices, defaults, hints, region controls, captions and preview
pixels. `--gui` checks end-to-end ISO/folder jobs, logs, cancellation and cleanup.

All local differential artifacts live under the checkout's `.scratch` directory.
No retail data or generated discs belong in commits or CI.

For large local grids, `--ram-isos` (Linux) keeps ISO contents in anonymous RAM
files exposed through temporary symlinks under `.scratch`, avoiding sustained
ISO writes to the host disk. In this mode the two CLIs produce their folders
with identical arguments, then their production ISO writers are called directly
(the CLI input-protection checks reject anonymous-file paths). Every byte is
still compared. Ordinary runs exercise the CLI `--iso` path. `--skip-passed LOG`
resumes a grid from the `PASS clone` labels in a previous log. Both are optional;
normal runs use ordinary files and start the complete grid.

The CLI additionally rejects output folders that overlap the original input,
and ISO destinations inside the original extraction. These guards enforce the
original-disc boundary even when `--force` is used.

Parity covers outputs and the expected validation messages. Where the Python
reference would die with an interpreter traceback (malformed numeric recolour
input, badly corrupt binary data), the core returns its own error instead.

## Standalone texture encoding

`texture_encode::encode_texture(rgba, &target)` accepts row-major RGBA8 and a
`texture::Texture`, returning tiled pixel bytes and an optional separate TLUT.
It checks dimensions, byte count, palette capacity and the exact pixel slot size.
It supports the retail sources' CMPR, CI4 and CI8 formats with IA8, RGB565 or
RGB5A3 palettes. `decode_texture_rgba` reads pixels followed by the TLUT and
preserves alpha; the older `decode_texture` remains the checkerboard RGB preview.
Cloning uses it for painted textures (below).

The read-only local inventory/quality probe scans all 54 sources, both disc
tracks, effective ARAM bodies, menu art and HUD portraits. It writes no assets:

```sh
cargo run --release --manifest-path tools/clonemaker/core/Cargo.toml \
  --example texture_quality -- orig/GYQE01
# Add --inventory-only to skip round-trip measurements.
```

It reports texture counts, exact RGBA matches and per-texture mean/worst PSNR
(infinite for exact results). The probe also cross-checks RGBA compositing
against the established preview decoder, except IA8 menu names, which the
legacy preview decoder does not support.

## Painted textures (#37)

`custom_textures` lets players paint a clone's body textures:

```sh
# one PNG per body texture (tNN_WxH.png, alpha kept, unrecoloured) and a README.txt
./tools/clonemaker/core/target/release/mssb-clone --disc orig/GYQE01 --source mario \
  --export-textures .scratch/mario-textures
# use a painted folder for one clone row (repeat per row; SLOT is an id or name)
./tools/clonemaker/core/target/release/mssb-clone --disc orig/GYQE01 --source mario \
  --slot 29:blue --textures 29:.scratch/mario-textures --out .scratch/m --iso .scratch/m.iso
```

Only `*.png` files are read; other files (README.txt, editor files) are ignored. A PNG whose
pixels equal the original (colour under fully transparent texels aside) changes nothing, so an
unedited export gives a byte-identical ISO. A clone with a texture folder is not recoloured;
each edited PNG is encoded with `encode_texture` into every body copy: track 0 and the ARAM body by index, and track 1 (the
low-detail model of fielders and runners) wherever its retail texture is the same picture or a
shrunk copy of it (whole factor, at least 25 dB after a box filter); a box-filtered copy of the
PNG goes there.

Some distant models combine several textures in one image.
Clone Maker checks the clean body and track 1 before it changes these regions.
It maps the vest and trim for the five Toad colors.
It maps the chest and shell panels for both Koopas and both Paratroopas.
It preserves the compressed tiles outside each region.
Use the clean USA image to run the local test.

```sh
MSSB_TOURNAMENT_BASE="/path/to/game.iso" cargo test --release --locked retail_packed_uniforms -- --ignored
```

Low-detail textures drawn separately (Mario's eyes, 128x128 in the body, 32x32 in
track 1) keep the original, and the log says so. Bad folders fail before any game data is copied
(`validate_job` in the window, before the copy in the CLI) with a friendly message: unknown
names, wrong sizes, files that are not PNGs, textures exported from another source.

`--help` and the usage text stay the Python reference's (`difftest --cli` compares them), so the
two flags are documented here. The window exports with `export_textures` and sets
`clones[].textures` (API.md).

Read-only check of a painted clone against the same clone without textures (every copy must
equal the plain copy with the folder painted over it, each painted texture must be exactly the
encoder's output); it prints per-texture RGB PSNR:

```sh
cargo run --release --manifest-path tools/clonemaker/core/Cargo.toml --example \
  custom_texture_check -- orig/GYQE01 plain.iso painted.iso mario 29 .scratch/mario-textures
```

Not covered yet: menu art and HUD portraits (they stay the recoloured source's).

## Animations from (#9)

A clone always wears its source's body; `--anims SLOT:CHARACTER` (repeatable; `clones[].anims` in
the window) makes it play another character's animations:

```sh
./tools/clonemaker/core/target/release/mssb-clone --disc orig/GYQE01 --source mario \
  --slot 29:blue --anims 29:luigi --out .scratch/m --iso .scratch/m.iso
```

Only descriptors change: the slot's `lbl_800F1D78` tracks 2..18 and the ARAM copy of track 15
(`master[432+slot]`) point at that character's retail banks; no shared file is rewritten. Retail
banks fit the game's buffers: `fn_80018B74` sizes them from the largest bank of each kind over all
54 characters. Without `--anims` (or with the source, or a character that shares every bank with
it) the output is byte-identical to before.

`src/anims.rs` checks the skeletons first, by bone ID, which is how the game binds a track to a bone
(`ACTSetAnimation` → `ANIMGetTrackFromSequence`; mssb-dtk `.agent/animations.md` §3). For both body
variants (tracks 0 and 1) and each bank it compares the bones the bank drives on its own character
with the source's body. Bones the body lacks in a bank the game uses refuse the choice (before the
game is copied); the same in tracks 7/8, which nothing is known to request, only warns. Bones the
source's own animations move but the new ones don't ("they stay put") and driven bones with a
different parent bone also warn, in the log (`animations: warning: ...`) and the dropdown's tooltip.
Equal bone counts don't matter. `0xFFFF` is skipped (several unrelated bones share it).

Timing that belongs to the clips follows the animations (`TIMING_ROWS` in `src/clone.rs`, with the
evidence): the 15 DOL frame-event windows (`lbl_800FB798`), game.rel `0x7870` (runner clip frames)
and bytes 0-1 of `0x7E34` (body-check clip frames). Hitboxes, charge frames `0x7690`, foot height
`0x17000`, the slide window and countdown (`0x7760` columns 0, 1, 3), the body, camera and matchup
tables below, size, voice, attachment bones and model script stay the source's. `--no-gameplay` leaves
all of them as the slot's own. The log says which were taken from where.

Read-only roster matrix (exact / warned / refused for every body and animation set), the window's
dropdown for one source, and the messages for one pair:

```sh
cargo run --release --manifest-path tools/clonemaker/core/Cargo.toml --example anim_matrix -- \
  orig/GYQE01 --check --choices mario mario:luigi
```

`difftest.py --anims` runs each case with and without `--anims` and requires the outputs to differ
only in those descriptors, windows and game.rel rows (plus the re-packed game.rel), and checks the
refusals. `--help` stays the Python reference's, so the flag is documented here.

## Clones of several characters (#18)

`--from SLOT:CHARACTER` (repeatable; the window's `clones[].source`) makes that clone copy another
character than `--source`, e.g. `--source mario --slot 29:blue --slot 44:green --from 44:luigi`.
`clone()` loads every cloned character's tracks, body, colour regions, painted textures and
animation plan before it writes anything, then gives each slot its own character's rows. The
rules that keep that safe:

* No cloned character may also be a donor slot of the same job (refused before the copy): every
  source row read from main.dol, game.rel and the stat block is still the retail one.
* Stats: rows are copied first, then chemistry columns, so a Mario clone's chemistry with a Luigi
  clone is Mario's chemistry with Luigi.
* Voice with `--ui donor`: a family bank that clones of several characters use gets each
  character's voice merged in turn (`merge_voice_banks`), checked together by `verify_merged` and
  one worst-case ARAM check.
* With one character the log and the output are unchanged (difftest's frozen cases).

`python tools/clonemaker/difftest.py --multi` checks mixed jobs against one-character jobs of each
character: every slot's tracks, ARAM body, DOL rows, game.rel rows, both menu model rows
(`menu_char_a`, `menu_char_c`), stats row and its chemistry and matchups with non-clones must be
the same, and two clones of different characters must meet with those characters' retail matchup,
plus a shared voice bank and the source-is-a-slot refusal.

## Body, camera and matchup tables (2026-12)

More game.rel `.data` tables indexed by charID follow the source (`BODY_ROWS` and
`copy_matchups` in `src/clone.rs`, with the reader of each). They were found by the audit in
[`../docs/decomp-audit-2026-12.md`](../docs/decomp-audit-2026-12.md); every address, row size and
row count was checked against nlopez99/mssb-decomp (`config/GYQE01/game/symbols.txt` and the
readers in `src/game/`) and the retail game.rel. What each value looks like in play is inferred,
and **none of this was tested in Dolphin**.

| Table | Shape | Reader | What it is |
|---|---|---|---|
| 0x2BD8 | u8[55][55] `[batter][pitcher]` | `fn_3_21F14` | Matchup pairs that allow or forbid at-bat event rows (`lbl_3_data_2398`) |
| 0x111C8 | f32[54][2] | `fn_3_BF070`, `fn_3_BF6C0` | Per-actor texture size, most likely the shadow |
| 0x172EC | s32[54][2] | `fn_3_C1770` | Effect height |
| 0x27ED8 | u8[54] | `fn_3_15FB84` | Marker size class |
| 0x285A8 | s32[54] | `fn_3_168704`, `fn_3_168DFC` | Object y offset |
| 0x1F1F0, 0x1F2C8 | f32[54] | `fn_3_FDB30` (0x63, 0x66) | Camera move rate and value |
| 0x37AC, 0x3888, 0x3964, 0x3A40 | s32[55] | `fn_3_FDB30` (0x51 to 0x54) | Camera script ids |
| 0x3B4C | s32[54] | `fn_3_106270`, `fn_3_FDB30` | Bone the camera follows |
| 0x6940 | u8[54] | `fn_3_67620` | Texture of effect types 10 and 11 |
| 0x7760 columns 0, 1, 3 | u8[54][5] | `fn_3_7F494`, `fn_3_823B4` | Slide window and the countdown after it |

* All are copied from the source (the body), not from the "Animations from" character, and all
  stay the slot's under `--no-gameplay`, like the hitbox and foot-height tables.
* **Matchups** are copied as a row and as a column, the way chemistry is: rows first, then columns
  in place, so a Mario clone against a Luigi clone is Mario against Luigi. Row and column 54
  ("no character") are left alone, as is row 54 of the 55-row camera tables.
* **0x111C8 has 54 rows**, not the 55 the audit lists (symbol size 0x1B0, declared `[0x36]`).
* **0x3B4C** is passed to `getAnimRelatedCoordinates` as a bone id (9 for most, Bowser 78,
  Petey 52), so it belongs to the body's skeleton.
* **0x6940 is a colour.** Retail values run with the colour variants (Toads red, blue, yellow,
  green, purple = 0 to 4; Shy Guys red, blue, yellow, green, black = 0, 1, 2, 3, 6). The clone
  takes its source's value, so a recoloured clone shows its source's retail colour there. Picking
  the value from the recolour hue, as the name box does, is not done.
* **0x7760 columns 0, 1 and 3 are gameplay, not clip frames.** Columns 0 and 1 bound the frames
  left before the base at which a slide may start (computed from distance and speed), and column 3
  is the countdown of the state after the slide. Neither goes to `AnimateCharacter`; columns 2 and
  4 do, and still follow the animations. Retail has 16, 22 and 25 for every character, so on a
  clean disc this copy changes no byte.
* On a clean disc 0x1F2C8, 0x3888, 0x3964, 0x3A40 and 0x3B4C only change for a few characters
  (Peach; Mario and Wario; Bowser and Petey).
* The Python reference makes the same copies (`REL_TABLES`, `REL_MATCHUPS`), so the outputs stay
  byte-identical; `test_clone.py` and `difftest.py --multi` check them.

## Character special cases follow the cloned body (2026-12)

The roster ID selects a player. The body ID selects that player's model and
its hooks. Preserve the roster ID for lineups and saves. Read the body ID
for a character-specific animation or effect. Keep invalid IDs unchanged.
See the [site audit](../docs/decomp-audit-2026-12.md) for the source files.

Slots 49, 50, 51 and 53 can take bodies with special setup code. Translate
the ID before the 48-case dispatch in both DOL setup functions. Only write
the jump table for slots 0 through 47. Slots 48 and 52 share model storage
on the retail disc. Exclude them from the app's list of replacements.

### How to check a build

Use an extracted GYQE01 disc for the comparison tests. Run these commands
from the repository root.

```sh
python3 tools/clonemaker/difftest.py --full-grid --menu-previews --multi --roster-identity
python3 tools/clonemaker/emu/python_mirror_check.py
```

The grid checks the Python and Rust outputs. It accounts for the documented
[menu and sound differences](../API.md). The mirror check compares nine jobs.
It checks DOL code, the hand masks and the game.rel patches. Both tools
account for the 184-byte attachment code when the attachment class changes.

Use Unicorn for the PowerPC checks in `../emu/`. Start with `charid_dol.py`
and `charid_rel.py`. For the examples below, extract a finished Source ISO
with DK in slots 29 and 34 and Blue Magikoopa in slot 30. Set `OUT` to
the extracted directory.

```sh
python3 tools/clonemaker/emu/field_effects.py "$OUT" 29:2 34:2 30:33
python3 tools/clonemaker/emu/challenge_preview.py "$OUT" 29:2 34:2 30:33
python3 tools/clonemaker/emu/hand_files.py "$OUT" 29:2 34:2 30:33
python3 tools/clonemaker/emu/hand_sets.py "$OUT/sys/main.dol"
python3 tools/clonemaker/emu/hand_tracker.py "$OUT" 29:2 34:2 30:33
python3 tools/clonemaker/emu/menu_identity.py orig/GYQE01 "$OUT" 29:2 34:2 30:33
python3 tools/clonemaker/emu/family_lookups.py "$OUT"
python3 tools/clonemaker/emu/practice_voices.py "$OUT"
```

These checks exercise instructions and data. Check rendering, audio and
network play separately in the game.

### main.dol (`src/goomba.rs`)

One table, `MODEL_IDS` at `0x800F77E0` (54 bytes, slot → source, identity elsewhere; inside the
retired hand-mask jump table `0x800F77A8`), and one routine, `TRANSLATE` at `0x80024CC4`
(`r0` = ID in; `r0` = source ID, `r12` = the same sign-extended, CR0 = `r12` against 0; uses no
stack). It used to be written for Goomba clones only.

| Site | Retail word | Now | What it switches |
|---|---|---|---|
| `0x800114B0`, `0x8001D358` | `7C040774` `extsb r4,r0` (+ `3804FFFA` → `380CFFFA`) | `bl TRANSLATE` | A1: per-frame hooks `fn_80011468` / `fn_8001D2D4` (Boo fade, Bowser Jr, Petey, Monty, Goombas, `+0x99` byte) |
| `0x80017C3C` | `7C000774` `extsb r0,r0` | `bl TRANSLATE` | A3: setup hook `fn_80017814` (the jump-table case is still copied as well) |
| `0x80017F50` | `7C000774` | `bl TRANSLATE` | A2: second setup hook `fn_80017DBC` |
| `0x8004B818`, `0x8004BD88`, `0x8004BB3C` | `7C000774` | `bl TRANSLATE` | A4: re-tests in `fn_8004B7F4`, `fn_8004BD6C`, `fn_8004BAEC` (the last one is new: Petey row 0 / Monty row 3 of `lbl_800FC388`) |
| `0x80024CA4`, `0x80024CE8` | `88030252 7C030774 …` (jump tables) | byte-table lookups | A6: hand masks of `fn_80024C6C`, now for every clone |
| `0x8004AD04` | `7C000774` | `bl TRANSLATE` | B1: `fn_8004ACF4`, the Dry Bones animation event that arms the hit-by-pitch bone pile |
| `0x8004AF1C`, `0x8004AFEC`, `0x8004B0D8` | `7C000774` | `bl TRANSLATE` | B8: Boo and King Boo skip the bone 30/34 effects (`fn_8004AE18`, `fn_8004AFA8`) |
| `0x8004AC20`, `0x8004AC24`, `0x8004ACA4` | `88C30252`, `7CC00775`, `7CC00774` | `lbz r0,0x252(r3)`, `bl TRANSLATE`, `mr r0,r12` | B8: Mario and Monty animation-event effects (`fn_8004AC00`) |
| `0x80052248`, `0x80052470` | `881F0252` `lbz r0,0x252(r31)` | `bl 0x80024D08` (`lbz r0,0x252(r31); b TRANSLATE`) | B9: Boo fade key row (Boo row 0, anyone else row 1) in `fn_800521B0` / `fn_8005240C` |
| `0x8001FD20`, `0x8001FD24` | `7C050774`, `3805FFF0` | `b 0x80024D10`, `subi r0,r12,16` | A5: extra mirror bone pairs in `fn_8001FC4C` (a leaf, so the stub `mflr r5; bl TRANSLATE; mtlr r5; b 0x8001FD24` keeps LR in the dead r5) |

The two stubs use six of the seven words freed between the same-hand lookup and its retail
fallback (`0x80024D08..0x80024D20`). Any site whose word is not the retail one refuses the job
before anything is written.

### Field effects and player cards

`fn_800639BC` reads the model ID for the 11 splash checks and the Toad depth
check. `fn_80064918` reads the card frame from a 54-byte table at `0x80109124`.
Source menus use the body's frame. Donor menus use the slot's frame.
The original switch has 52 cases. Preserve the default frame for the last
two IDs before mapping the table. The two effect helpers fit in the old
case bodies.

### Challenge previews

Check the two banks of 19 descriptors and the extra file for each player.
Verify each 16-bit selector at the data offset `0xA978` before and after the
build. A wrong selector can point to another player's valid extra file.

Preserve the captain order at `0x80108EC4` and all 48 Challenge presets at
`ZZZZ.dat + 0x06CFCB80`. Each captain group has four 18-byte presets.
The first nine bytes hold player IDs. A value of `0xFF` means empty. Compare
the full 864 bytes with the input. Do not infer the captain from the first
batter. For example, Bowser Jr.'s group starts with Dry Bones in preset 0.
These presets are separate from the Rio batting order and field positions.

At `challenge.rel` text offset `0x14018`, use the body for the setup switch.
Leave the actor ID at `+0x252` unchanged. Use the body for the four hand
selectors and for the Petey and Mario checks in the model viewer. The
hand table at data offset `0xF4E8` gives Petey parts 20 and 26, Goomba and
Paragoomba parts 60 and 61, and Monty Mole parts 74 and 75. Read the
finished ISO to check each branch, comparison and lookup again.

Check the six disc hand files, seven ARAM parts and optional pose event
for each clone. Read packed bytes at the final archive offsets. To test the
two loader paths, run `python3 tools/clonemaker/emu/hand_files.py OUTPUT_DIR 29:40`
from the repository root for a Goomba in slot 29. Pass each additional
slot and body ID as a separate pair. The test needs Unicorn with PowerPC
support and a clean extraction in `orig/GYQE01`.

When menus.rel changes, check the two preview archives for each selected slot.
Compare the packed bytes in the finished game with the clean archive. Check
the layout, geometry, track and effect offsets for both parts.
Retail preview A for Blue Shy Guy (44) has two null effect offsets.
The loader accepts these at words 11 and 12. Identify the archive by its
clean descriptor. A clone can use it in another slot. Check the packed
bytes and the six required offsets even when both effects are absent.

Read every edited REL back from the finished game through its DOL descriptor.
Compare the unpacked size and digest with the prepared module. This check
covers the instructions, jump tables, data and relocation records.

### game.rel (`src/charid_switches.rs`)

Each site is the instruction that loads the ID. It becomes `b stub`. The stubs sit in the module's
unused section 7, at the end of the file, so game.rel and every retail section keep their size and
address. Project Rio reads the match state at fixed addresses: growing `.text` stopped its live
tracking. `src/game_code.rs` makes the room by writing 161 halves of main.dol addresses into the code
at build time and dropping their relocation records. `test_clone.py` links both modules and checks that
only the branches differ. A stub is:

```
<the retail load>          ; e.g. lbz r4, 0x252(r24)
cmplwi reg, 53
bgt    +16                 ; sentinels keep the loaded value
lis    scratch, 0x800F
addi   scratch, scratch, 0x77E0   ; MODEL_IDS in main.dol (fixed address, so no relocation)
lbzx   reg, scratch, reg
b      site + 4
```

No LR, no stack; scratch is r12 except in `fn_3_6EF1C` (r12 is live there, r22 is free). Every
site compares again before reading CR0. A site word that is not retail, or that a relocation
record would rewrite, refuses the job. Offsets are section-relative (`fn_3_…` numbering).

| Site | Retail word | What it switches |
|---|---|---|
| `0x6C6D8`, `0x6C730` | `88980252`, `88780252` | B1: hit by pitch, `fn_3_6C4D0`. 0x26 → Petey path; 0x30–0x33 → Dry Bones (model off, `fn_3_6A2A4(id)`). The second load is that call's argument: it indexes elements by `id − 0x1F`, so it must be a Dry Bones ID |
| `0xE18E8`, `0xE1928` | `889F0252`, `887F0252` | B1: the Toy Field copy, `fn_3_E1478` |
| `0x6A350` | `88050252` | B1: `fn_3_6A300` picks the bone-pile marker by Dry Bones colour |
| `0x65264`, `0x654A0` | `889C0252` | B3: pitcher follow-up `fn_3_64BDC` (no wind-up for 0xB / 0x1B; clip 0x3F for 3, 0xE, 0x25, 0x26 and unique index 0x17, now read from the source's family row) |
| `0x8D628` | `A87F0062` | B5: contact sound `fn_3_8CD74` (DK 0x1AF, Petey 0x1B0) |
| `0x6AAAC` | `A8030062` | B6: batter effect `fn_3_6AA98` (skipped for DK, Diddy, Yoshi) |
| `0x21B04` | `A80300E2` | `fn_3_21AA8` starts DK and Bowser at runner stage 1. Other runners start at stage 3. |
| `0xE1144` | `881718D0` | `minigameUpdateResultsScene` adds 0 to Petey's depth on the winning team. It adds −1.5 for other winners. |
| `0x6F2F4 + 0x28·k`, k = 0..11 | `AAE30024` `lha r23,0x24(r3)` | B2: Challenge captain star, `fn_3_6EF1C` |

**Captain star (B2).** Outside Exhibition the game overwrites `CaptainStarHitPitch` of each
human-team player whose `stats.CharID` is one of the 12 captains: that captain's star if it was
bought, else 0. The tests now see the source's ID, so a captain's clone gets its source's star
under the same purchase rule in any slot, and a non-captain's clone in a captain slot keeps the
0 of its copied stat row instead of the slot's star on a foreign body. The alternative, skipping
the overwrite for clones, would hand every captain clone its star without buying it. With
`--no-stats` the star byte is the slot's own, so these twelve sites are left retail.

### Family lookups with Donor menus

The game uses the third byte of each six-byte character record for both
menu identity and several in-game decisions. Source menus already update
that byte. Donor menus keep it for the original player. With Donor menus
and copied gameplay tables, divert these nine lookups to the body's row.

| game.rel text offsets | Purpose |
|---|---|
| `0x70358`, `0x7212C` | Hit-by-pitch bounds in the standalone check and the live pitch loop |
| `0x27568` | Magikoopa catch effect |
| `0x6326C`, `0x633A8` | Slide class and Koopa runner animation |
| `0x65648` | Waluigi pitcher animation |
| `0x240C0`, `0x2455C`, `0x23098` | Sound cue frames for the home run, replay and championship scenes |

The sound call still receives the roster ID. The slide still uses the
slot's timing offset in r6. This preserves animation overrides. Donor
menus with `--no-gameplay` retain the original family lookups.

### Limits

Shared DOL hooks use the match body map. A retained menu model can
still get the clone's mirror, sub-item or fade logic from a shared hook.
The menu map covers only the three actor stores described above.
The other two modes of the second menu loader keep their original stores.
Challenge has its own setup switch. The `--anims` option does not change
the body ID.

### Practice voice banks

In Free Play, the game compares player slots by voice bank. It then uses a family ID
to request the bank and release it later. A clone in a variant slot can have a different
voice from the rest of that family.

With Source menus, a bank change makes the selector at game.rel `0xB3CD4` keep the
player ID. `0xB3E78` passes the previous ID to the release function. `0xB3E84`,
`0xB3EA8`, and `0xB3EC4` cache the new ID. `0xB3EDC` passes it to the loader.
The DOL resolver reads the same unique index as the comparison. Donor menus keep
the original code and use the merged voice bank.

Run `python tools/clonemaker/emu/practice_voices.py OUTPUT_FOLDER` with Unicorn
and a finished Source build with DK in Blue Toad’s slot. This check executes the selector and bank resolver.
It intercepts the audio calls and does not test playback.

## FINDCHAR patch vs retail (`fn_800698F8`)

With `ui_source`, `FINDCHAR_PATCH` replaces retail `fn_800698F8` (charID -> menu grid index). Retail
scans the 32 base charIDs then the 22 colour variants (variant -> its family's base index), returns
Birdo's alternate 0x20 once when `useAltBirdoGrid` is set, and `OSPanic`s on an unknown charID. The
patch reads `lbl_800E8558[charID].uniqueIdx` and keeps the Birdo case, so it agrees for every charID
0..53, but has **no bounds check or panic**: a charID outside 0..53 reads past the table. All callers
found pass roster charIDs (mssb-dtk `.agent/character_modding_report.md` §8, Codex reading 2026-10-27).


## Tables confirmed against the matched decomp (2026-12)

These loaders now match byte for byte in the decomp (mssb-dtk branch
`claude/clonemaker-upstream-port`, cross-checked with nlopez99/mssb-decomp). The retail DOL
(SHA-1 `8a7f951cd701a9db6ed13a0bd59456d7a44b6fbb`) was also run under PowerPC emulation with
synthetic rosters. The clone code needed no change; this records why it is right and where its
limits are.

### Bats and gloves (`ADDR_GLOVE`, `ADDR_SUBITEM_FILES`)

* `ADDR_GLOVE` (`lbl_800EEAAC`, 54 × s16) is each character's base row in the six sub-item
  descriptors at `ADDR_SUBITEM_FILES` (`lbl_800F5D98`), and `charID*6` for all 54 in retail. The
  loaders (`fn_800145F8`, `fn_80011CA8`, `LoadModel`) read rows `base+k`.
* The menus' allocator `fn_80014204` instead reads rows `row*6+k`, with `row` counting the
  characters whose base is non-negative. That count equals the charID while no base is negative.
* So the clone needs both writes in `clone.rs`: the base copy (`[S] = C*6`, for the loaders)
  and the six descriptors copied to rows `S*6+k` (for the menu allocator). Never write a negative
  base. Rio Teams reads a clone's source back as `base/6`.
* Memory: each sub-item slice is `S = align32(largest of the 54 × 6 sub-items)`, 0xA3C0 in retail
  (largest 0xA3B0).
  * A match allocates 26 × S = 0x10A180 (`fn_800145F8`, emulated).
  * A menu that calls `fn_80014204(count)` allocates `count × 6 × S` (emulated for count 1 to 3).
  * Clones copy the source's descriptors, so these sizes never change today. A future bat or
    glove import that grows any sub-item past 0xA3B0 costs 26 × the growth per match and
    6 × count × the growth per menu, rounded to 32 bytes.

### Fielder animation banks (`ADDR_SUBFILES` tracks 4 and 17)

* Fielders 0 to 8 share one bank buffer per charID. On a miss, `fn_80015468` (track 4) and
  `fn_80014A18` (track 17) stream `lbl_800F1D78[charID*19 + track]` into the first free of
  nine buffers.
* Emulated: nine fielders with five distinct charIDs made five loads, and every fielder of one
  charID shared a buffer.
* A clone has its own charID, so a clone and its source on one team load the same bank twice.
  This stays within the nine buffers. The buffers are carved by `fn_80018DEC`, which is not
  matched, so their size limit is not verified.

### Star Player (`transferStatsToInMemRoster`, 0x800426DC)

* Turning Star Player on adds the 12 bytes at `lbl_800E86F0` to the live roster row: +50 to
  slap and charge contact, slap and charge power, bunt, speed, throwing arm, cursed ball, curve
  and curve control, and +20 to curveball and fastball speed. It also adds +2 to each stat bar,
  capped at 10. `stats.rs` limits keep every boosted byte within 255.
* Turning it off re-copies the first 30 bytes of the row from the static stats row
  (`memcpy` at 0x800429F0). Clone stat edits therefore have to be in the static row, not only
  the live one. `stats.rs` edits the disc table `stats.0`, which those static rows are most
  likely loaded from; the load itself is not traced here.
* The toggle is allowed only when `lbl_80361B20[charID]` (one byte per charID) is set.
  `orderchange.c` and the game modes test the same byte. A clone uses its slot's charID, so it
  takes the replaced character's Star Player unlock, not the source's. The menus' save code
  points at this table, so it is most likely save data; this is inferred, not traced.

### Patch sites for features not built yet

These are recorded only; Clone Maker does not use them.

* **Per-clone skin:** the 30-byte Star Player `memcpy` at 0x800429F0 (DOL file offset 0x3C1F0,
  instruction `0x4BFC2B05`; r3 = live row, r4 = static row, r5 = 30) overwrites live row
  `+0x05`. Emulation confirmed that a marker there survives Star Player on and is cleared by
  Star Player off, on both sides; adjacent slots kept theirs. A skin byte at `+0x05` would
  need saving around this call.
* **Skin at model load:** the queue callback `0x800177B4` calls the loader at 0x800177E4
  (file offset 0x10FE4).
  * r4 holds the physical model slot.
  * r5 to r10 hold charID, team, roster player, the `+0x1B` parameter, slot kind and retail
    variant.
  * Emulation confirmed the team and player arguments for slot kinds 9 and 10.
* **Per-cell grid portrait:** `fn_80051D00` binds each character-select cell's portrait with
  `bl fn_800363D8` at 0x80051E30 (`li r6, 0x19` at 0x80051E2C, charID in r7, charID 0x36
  substituted at 0x80051E18). `lbl_800FDE84[cell]` is the cell's base charID and
  `lbl_800FDE60[cell]` the draw order. In retail both equal their initializers.
  `fn_80051D00` itself is not matched yet.
