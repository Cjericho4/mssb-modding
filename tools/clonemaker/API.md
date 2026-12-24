# Clone Maker: window ↔ core contract (#30)

The Tauri window (`app/`, #33) talks to the Rust core (`core/`, #31 #32) only through these commands
and events. Each one ports a function of the Python reference (`tools/modding/clone_gui.py` logic
layer, `clone_character.py`); behaviour, wording of messages and outputs must match it. Change this
file in the same commit as any change to a command.

Intended divergence (#29): the core always copies the source's voice SFX base (game.rel 0x8168) to
the clone rows, and with `ui_source: false` merges the source's voice into each donor family's
voice bank (`sound.(5+u)`, appended to ZZZZ.dat; DOL and challenge.rel descriptors updated), with
`voice: ` log lines. The Python reference does neither; `difftest.py` allows exactly these bytes.

Intended divergence (#19, mssb-modding): the roster screen's coloured name box (the "colour word",
`fn_2_74F40` labels 1..6 = red, blue, yellow, green, purple, black). With `ui_source: true` and
`keep_colour_word: false` each colour-variant donor gets the label of the colour preset nearest its
clone's hue (red/orange red, yellow, green, cyan/blue blue, purple/pink purple; the donor's own
without a hue), and only the changed name-box entries are written. The
reference instead points every donor at the plain box; that is still `--colour-word none` on the
CLI (not reachable from the window). `difftest.py` checks menus.rel's decompressed bytes against
the reference with the new jump-table addends and preview changes. It adjusts the reference's
`menus.rel: colour word:` log line and `--colour-word` help the same way.

The core also uses the source character's 3D models when `ui_source` is true (#19).
Use the slots from `source_info` for both manual and automatic selection.
Slots 49, 50, 51 and 53 have private model storage. They can take a character
with a special setup routine. The app omits shared slots 48 and 52.

Both preview tables in `menus.rel` use 54 descriptors of 16 bytes each.
The captain and teammate screens use `menu_char_a` at `.data+0x241C`.
The second preview loader uses `menu_char_c` at `.data+0x2FA60`.
Preview models keep their original colours.

Each redirected preview uses the source ID for hand bones and model setup.
The selection and the roster keep the slot ID. The second table uses Blue Pianta's
archive for Red Pianta and retains Red Pianta's ID. Both previews keep the slot model
if the replacement exceeds the preview buffer or Petey replaces Luigi.

The Python reference leaves these preview tables and instructions unchanged.
Run `python3 tools/clonemaker/difftest.py --menu-previews --multi` with an extracted
GYQE01 game in `orig/GYQE01`. The tests compare the menu bytes and logs.
The offsets in the log refer to the final decompressed module.
To check actor IDs and hand attachments with Unicorn, run
`python3 tools/clonemaker/emu/menu_identity.py RETAIL_DIR PATCHED_DIR 2:38 29:38`
for a build that shows Petey in the DK and Blue Toad slots. List only changed previews.

Types: `colour` is a preset name (`red orange yellow green cyan blue purple pink`) or `"#rrggbb"`
(custom). Paths are strings. Errors are `{ "error": "<friendly message>" }` (see `friendly_error`).
`regions` (in `preview` and `job`) are the ticked region indices; the core drops them when they are
exactly the source's defaults (`region_selection`). `fraction` is 0..1 of the whole job.

## Commands
| Command | Args | Returns | Python reference |
|---|---|---|---|
| `open_game` | `path` | `{ ok, message, kind: "iso"\|"folder" }` | `load_game`, `friendly_preflight` |
| `sources` | | `[{ id, name }]` | `SOURCES`, `pretty_name` |
| `source_info` | `source` | `{ regions: [{ index, label, default, swatch }], slots: [{ id, label }], default_rows: [{ slot, colour }] }` | `source_regions`, `region_label`, `donor_choices`, `default_rows` |
| `next_free_slot` | `source, used: [id]` | `id \| null` (in `source_info().slots` order) | `next_free_slot` |
| `anim_choices` | `source` | `[{ id, label, exact, note }]`: the source's own first (`"<Name> (own)"`), then every other set of animation banks its body can wear, exact bone matches before the rest; refused sets are left out, a family that shares its banks appears once by family name (`id` = its first member). `note` lists what differs, one line each | none (#9) |
| `preview` | `request: { source, slot, colour, keeplum, regions: [index], textures?, anims? }` (with `textures`, the after side is the painted body, no recolour; `anims` other than the source adds `"; animations from <Name>"` to the caption) | `{ before_png, after_png, caption, textures }` (base64 PNG; `textures`: the after side's pictures one PNG each, in archive order, for the 3D stage) | `SourcePreview`, `colour_spec`, `atlas_layout` |
| `stage_model` | `source` | .glb bytes (an `ArrayBuffer`): the source's in-match body (`effective_body`, as `preview`) playing the fielder's stand-still loop `t4_s00_id0_FielderStandStill`, with the hand and glove the game attaches to the wrists, without pictures; each textured material's `extras` holds `{ texture, sampler }` and the window fills in `preview`'s `textures` | none (the window's 3D stage) |
| `default_output` | `game_path` | `path` | `default_output` |
| `validate_job` | `job` | `null \| { error }` | `validate_job` |
| `export_textures` | `source, folder` | `{ folder, count }`: the new kit contains the PNGs and README.txt. The first kit uses `<folder>/<Name> textures`. Later kits use a numbered folder. | none (#37) |
| `export_gltf` | `source, all_animations, path, textures?` | `{ path, name, bones, animations }`: `source` written to the `.gltf` file `path` for Blender (textured body, skeleton, and the normal swing or, with `all_animations`, every animation of tracks 2, 3, 4, 5 and 15); `textures` is a folder of painted `tNN_WxH.png` (from `export_textures`) used instead of those textures | `tools/datamap/export_gltf.py` (`--all-animations`, `--textures`) |
| `create` | `job` | starts the job; results come as events | `run_job` |
| `cancel` | | stops the running job at its next progress step | `run_job(cancel=)` |

`job` = `{ game, output, source, clones: [{ slot, colour, textures?, anims?, source?, regions?, stats? }], keeplum, regions: [index],
ui_source, copy_stats, keep_colour_word, keep_work }` (`keep_colour_word`: keep the donors' retail name-box colour, #19).

`export_gltf` writes the same file as the Python reference given the same character and options
(the body of disc track 0, every accessor byte-identical; embedded PNGs have the same pixels but
are compressed differently); `difftest_gltf.py` checks it. The window calls it with
`allAnimations` (Tauri's camelCase for `all_animations`) and never passes `textures`.

`clones[].source` and `clones[].regions` (optional, #18; no Python reference) let one game hold clones
of several characters: the charID that clone copies and its ticked colour regions (`source_info`
of that character). Omitted: the job's `source` and `regions`, and a job whose clones all copy
`source` is byte-identical to one without the fields. Every per-character row (tracks, ARAM body,
model scale, game.rel tables, stats row, voice) comes from the clone's own character; chemistry
between two clones of different characters is those characters' chemistry. `validate_job` refuses
a slot that is also one of the job's cloned characters ("X is being cloned, so it can't also be
replaced"). With `ui_source: false`, a donor family bank used by clones of several characters gets
all of their voices (one merge per character, one ARAM check for the whole set). The `done` hint
has one sentence per character.

Each `clones[].stats` object contains sparse integer overrides keyed by field name.
For example, `{"speed":85,"charge_power":90}` changes two bytes on that clone.
Use `character_stats(character)` for field names, labels, bounds and inherited values.
When `copy_stats` is enabled, query the source. Otherwise query the destination slot.

`clones[].textures` (optional, #37; no Python reference) is a folder of painted PNGs made by
`export_textures` for the job's source. Each edited PNG replaces that body texture in every copy
the clone uses (tracks 0 and 1, the ARAM body), and that clone's body is not recoloured: unedited
PNGs and missing files keep the source's original texture. `validate_job` checks the folders (names, sizes, PNG) against the
source before the job starts, so it needs the opened game. Omitted or `null`: recolour only.

`clones[].anims` (optional, #9; no Python reference) is the charID whose animations that clone plays
("Animations from"); omitted, `null` or the source: its own, and the job is byte-identical to one
without the field. The clone's ANIM descriptors (`lbl_800F1D78` tracks 2..18, ARAM `master[432+slot]`)
then point at that character's banks, and the frame-event windows and clip-frame rows follow them
(`core/README.md`, "Animations from"). `validate_job` refuses animations that move bones the
source's body lacks (`anim_choices` never offers them), so it needs the opened game.

## Events (core → window, while `create` runs)
| Event | Payload |
|---|---|
| `log` | `{ line }` (also written to `<output>.log`) |
| `progress` | `{ fraction, label }` (stages: "Unpacking the game", "Copying the game", "Patching", "Writing the new ISO") |
| `done` | `{ iso, work \| null, hint }` (`pick_hint`) |
| `error` | `{ message, cancelled: bool }` |

## Window-side commands (in `app/`, not the core)
| Command | Args | Returns | Why |
|---|---|---|---|
| `path_exists` | `path` | `bool` | the "`<name>` already exists. Replace it?" question before `create` |
| `launch_options` | | `{ selftest, dir, game }` | tells the page to run its `--selftest` walk-through (`--game`, scratch `dir`) |
| `selftest_mark` | `name` | | screenshot hook between self-test states (`MSSB_SHOT_CMD`) |
| `selftest_report` | `ok, lines` | exits the app | the self-test result (stdout or `--log`), exit code 0/1 |
| `selftest_edit_png` | `path, how` | | the self-test edits an exported texture like a player: `paint` (white stripes) or `junk` (not a PNG) |
| `selftest_check_gltf` | `path` | `"<nodes> nodes, <animations> animations, <images> images, <bytes> bytes"` | the self-test reads back an exported .gltf as glTF 2.0 |
| `open_feedback` | | | **Report a problem or an idea**: GitHub's new-issue page (fixed URL) |
| `open_releases` | | | the **Get version …** button: the releases page (fixed URL) |
| `about` | | `{ version, computer }` | the version in the header and the lines **Version and help** copies |
| `show_file` | `path` | | **Show the file** after a game is made: marks it in the file manager (an existing file only, never opened) |
| `open_blender_guide` | | | the user guide's "Open a character in Blender" section (fixed URL) |
