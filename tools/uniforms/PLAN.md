# Uniform Maker: plan and contract

How the window looks and speaks: `DESIGN.md`.

For the league's texture artist. Not a programmer, works in Photoshop or a similar program, probably on Windows. Must never need a terminal, Python or us.

## The one thing it must do well
**Upload an image, and see at once what it looks like on every character.** Like Clone Maker: real 3D models that turn, with Front, Side and Back, and the original for
comparison. Everything else is second.

1. Open the app (one file, opens in the browser, works offline). Pick your own clean USA game (.iso or a Dolphin-extracted folder). Remembered for next time.
2. Drop in an image. Also: choose colors and a ready-made pattern without drawing anything, and drop in a separate logo.
   - The flat template (2048 x 2048, `pattern.py` areas) is used as it is. "Get the template" saves it as a labeled PNG, plus a PSD with locked guides if that is cheap.
   - Any other image: ask one simple question with pictures, "Use it as": fabric all over, the front, or the logo. Good default, change it later. Never refuse a normal PNG or JPEG. First answer: our template = Template, transparent background = Logo, everything else = Fabric.
3. A wall of all 54 characters, front and back, fills in as they are ready. Click one for a large model to turn, near and far, original beside uniform.
4. **Live reload:** pick the image from disk with "Watch this file"; each save in Photoshop updates all characters. (The app runs locally, so the server can watch the path.)
5. Touch up one character: save its fitted pictures as layered files with the guide, paint, drop them back in. The painted version wins for that character; the rest stay automatic.
6. Save design: one small file with the artist's image, logo, colors and touch-ups, **no game data**, safe to send to somebody. "Open design" gives the same result on another computer.
7. Export:
   - **Rio texture pack** for friendly games (plain names, one look per character).
   - **Front Office pictures**: PNGs with the template names, sorted per character, that Front Office's existing "Private replacement" and "Original overlay" pickers accept today. Read
     `ui/season-art.mjs` and `docs/front-office.md` in Front Office. Overlay output must hold no stock pixels. Say in the app which of the two to use.

Off or left out: numbers stay off by default. No new character art, no changed disc, no NetPlay code, nothing online.

## Rules that stay
- Color variants keep one original part by default (`variants.py`), with a switch.
- Boo, King Boo and Petey: mild look by default, bold as a choice per character.
- Mirrored and repeated areas: say it in plain words on the character, never paint letters backwards without a warning.
- Packs are written whole or not at all, and never over a folder that the app did not make.
- No game data, maps, models or pictures of them in the repository, the program or a saved design. Everything from the disc is made on the user's computer, in the app's cache folder, with a button to clear it.

## Build
Rust, one program for Windows, Mac and Linux, in `tools/uniforms`, with `../clonemaker/core` for the disc. It is separate from Clone Maker and Park Editor. Copy what is needed from the Park Editor
(`tools/stadium`): local server with key, folder browser, texture names, safe writing, window style. three.js is in `../clonemaker/app/ui/vendor`.

| Part | Files | Owner |
|---|---|---|
| Engine | `src/engine/**`, `tests/engine*.rs` | jersey |
| App | everything else: `src/{main,server,lib}.rs`, `ui/**`, `docs/**`, workflow | stadium |

`Cargo.toml` belongs to App; Engine asks for a dependency by adding its line. Branch `claude/uniform-maker`. Commit only your own files, small commits, no push.

### Interface (Engine offers, App uses). Engine writes it first as compiling stubs, within the first minutes, and says so. Changes are agreed in this file.
Final form. The types are in `src/engine/design.rs` and `src/engine/game.rs`, with a comment on every field; those files are the contract. In short:
```rust
Art { name, bytes, use }     Art::read(name, bytes) -> Result<Art>      art.picture() -> Result<(w, h, rgba)>    // PNG, JPEG, WebP, PSD, KRA or ORA
starters() -> Vec<Starter { id, name, colors: Vec<(what, rgb)> }>       Chosen { id, colors }
Design { version, name, art, logo, starter: Option<Chosen>, cloth: Option<rgb>, keepOnePart, mirroredLogo, own: { id: Own { look, touchUps } } }
advice(&design) -> Vec<String>   // notes on the whole design: show them above the wall, with the mirroredLogo switch
Design::from_json / to_json      flat(&design) -> (2048, 2048, rgba)    template(Option<&design>, psd) -> bytes
Game::open(path, cache)          Game::clear_cache(cache)               // the app gives its cache folder; Game is Send + Sync
characters()  model(id, far) -> Vec<Part>  stock(id)  paint(id, &design) -> Painted { pictures, notes }  thumbnail(id, &pictures, back, size)
touch_up_files(id, &design) -> Vec<(name, bytes)>                       read_touch_up(id, &design, name, bytes) -> Vec<TouchUp>   // the new full list for the character
read_named(&design, name, bytes) -> Vec<(id, TouchUp)>                  // a finished picture with a Rio name; one entry for each character that uses it, near and far.
                                                                        // Only pixels that differ from the game's own picture are kept (onOriginal). unsure: could not be told apart
design.may_hold_game_art()                                              // some touch-up is unsure: say so before saving or passing on
// no art, logo, starter and cloth: only touch-ups count, everybody else stays as in the game
rio_pack(&design, out) -> Report                                        league_pictures(&design, out, overlay) -> Report
```
**Shared pictures.** Many characters share pictures in the game: all Toads the same trim, Luigi and Baby Luigi the same bat (144 of 494 pictures, 53 characters). Rio names a picture
after its bytes, so a plain pack has one version for all of them. New calls:
```rust
game.shared_touch_ups(&design) -> Vec<Shared { id, texture, far, part, others }>   // touch-ups that a plain pack would also show on `others`. Quick. Empty = nothing to ask
game.share(id, &touch_up) -> Vec<(id, TouchUp)>          // "Everyone who shares it": add these to the others' own touch-ups; the wall then shows it too
game.rio_pack_apart(&design, out) -> Report              // "Only Red Toad": like rio_pack, and it writes the code into the folder ("Code for Rio.txt")
CHARACTER_CODE: &str                                     // the 69 lines, for the Copy button
```
- `read_named` still gives one entry for each character that shares a picture. Keep one entry (only him) or all (everyone). It also knows the names that the code makes; those belong to one character.
- `rio_pack` stays as it is, with the note who else changes. Front Office pictures need no code: Desk marks every place in the lineup already, so a touch-up stays with its character there.
- **What the app asks,** once, when somebody touches up or drops a shared picture (`shared_touch_ups` is not empty): "This picture is also on Blue Toad, Yellow Toad, ... Change it on: **Only
  Red Toad** (needs a small code in Rio) or **Everyone who shares it**." Until somebody chooses, nothing is shared.
- **On export to Rio,** when `shared_touch_ups` is not empty: write with `rio_pack_apart` and show the code with a Copy button and the clicks in Rio 2.3.0: "Mods" in the
  bar at the top, tab "Mario Superstar Baseball", "Add New Code...", give it a name, paste the code, Save, then tick it in the list. Start the game again if it was running. Nothing else has
  to be switched on: Rio allows codes from the start. The same code and the same pack on both computers in NetPlay. Only in No Game Mode, never in ranked games. Only
  one of the player codes at a time. Without the code the uniforms are still there and only these touch-ups are missing. The app never changes Rio's settings itself.
- How it works and why only shared pictures are marked: `tools/player-tag/README.md`.

**Photoshop.** The template PSD keeps every label and mark in the gaps *between* the areas, and the lines inside an area (collar, belt, center) are Photoshop ruler guides,
which are never part of a picture. So the flattened image can be read as it is: there is no guide layer over the art that somebody could forget to hide.

`thumbnail` returns RGBA with a transparent background, `size` high and `size * 3 / 4` wide, the character upright and centered, the same scale for front and back.

All calls are safe from several threads. `paint` for one prepared character should feel instant (goal: under 0.3 s). The full wall should fill in under 30 s the first time and
a few seconds after a changed image. Measure and write the real numbers down.

**Measured on 23 December** (Ryzen 3900X, four threads, real disc): first wall of 54 in 7.7 s, after a changed image 0.65 s; painting one prepared character 10 to 45 ms;
Rio pack 10 s and 15 MB; Front Office pictures 1 to 2 s; touch-up files 1.3 s. Preparing is so quick that nothing is written to the cache folder. About 1.1 GB of memory at the peak.
**Compared with the Python tool** (`parity.rs`, last run on engine commit 1fd68ec, 54 characters, three sample patterns, near and far, bold looks, team-colored variants): average difference below 1 of 255 for
every character; at most 0.7% of the spots differ by more than 8 (Donkey Kong, along the edge of his tie), everybody else below 0.07%.
**Known limits.** Most characters mirror the chest, so letters cannot be read there. Front Office paints the far model from the near picture when that is right; the five Toads,
two Koopas and two Paratroopas need far files of their own (`far_tNN_WxH.png`). Front Office takes them since 76b807c, which is not released yet. The export puts them into the folder
"Needs the newer Front Office", because an older version refuses them and then builds nothing. `Report.notes` says so, and names paint by hand that Front Office cannot show. Its overlay has no folds and shadows, because those come from the game. Paint that changes
the picture below it (filters, other blend modes, masks, see-through paint in a PNG) can hold traces of it; such a touch-up is marked unsure. Nothing was tried in the game or in Photoshop itself.
**Paint programs.** Tried on 29 December with GIMP 3.2.8, Krita 5.3.5 and Krita 6.0.5 on Linux: template and touch-up files opened, painted, saved over while the app watched. `tests/editors` holds
small files that they saved. GIMP keeps only the lock on transparent spots, Krita none, so paint on our own layers counts too. Krita opens a touch-up file on the lowest layer, not on PAINT HERE. GIMP's own
.xcf is not read: it holds no finished picture, so the app would have to draw all of GIMP's layers, modes and effects itself.

## Proof, kept small
- Engine: same pictures as the Python tool for all 54 characters in the three sample patterns, near and far, one run (say the allowed difference and the largest seen). Python stays the reference.
- App: one browser run through steps 1 to 7 with the real disc, and the same with an invented game where possible for GitHub.
- No emulator without the coordinator. CPU limit 84/80 °C, four build jobs at most. No repeated full runs.

## Measured in the window, 23 December
Real game, the program limited to two processor threads (`taskset -c 0-1`), browser on the same Ryzen 3900X with an RTX 2070.

| | Chromium | Firefox |
|---|---|---|
| Click to a pressed button | 3 ms | 4 ms |
| "On the front": first character, visible ones, all 54 | 0.10 s, 0.50 s, 0.91 s | 0.10 s, 0.53 s, 0.97 s |
| Dragging a color: page, characters a second | 60 frames, 57 | 59 frames, 52 |
| Open a character: small picture, model | 6 ms, 93 ms | 8 ms, 101 ms |
| Turning model | 60 frames | 56 frames |
| Scrolling the wall | 60 frames | 59 frames |

First wall: 14 s when the image is dropped at once, 10 s after 5 s of waiting, 2.5 s after 20 s, because the characters are prepared in the background as soon as the game is open.
Memory of the program: 0.8 to 1.1 GB at the peak. The prepared characters need 350 MB of it.
Changed in the engine for this: ready designs keep the color numbers of every pixel (same bytes as before, compared for all 12), `paint_near`, `warm`, and the last two pictures stay decoded.
