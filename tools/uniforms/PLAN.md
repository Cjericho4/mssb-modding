# Uniform Maker: plan and contract

For the league's texture artist. Not a programmer, works in Photoshop or a similar program, probably on Windows. Must never need a terminal, Python or us.

## The one thing it must do well
**Upload an image, and see at once what it looks like on every character.** Like Clone Maker: real 3D models that turn, with Front, Side and Back, and the original for
comparison. Everything else is second.

1. Open the app (one file, opens in the browser, works offline). Pick your own clean USA game (.iso or a Dolphin-extracted folder). Remembered for next time.
2. Drop in an image. Also: choose colors and a ready-made pattern without drawing anything, and drop in a separate logo.
   - The flat template (2048 x 2048, `pattern.py` areas) is used as it is. "Get the template" saves it as a labeled PNG, plus a PSD with locked guides if that is cheap.
   - Any other image: ask one simple question with pictures, "Use it as": fabric all over, the front, or the logo. Good default, change it later. Never refuse a normal PNG or JPEG.
3. A wall of all 54 characters, front and back, fills in as they are ready. Click one for a large model to turn, near and far, original beside uniform.
4. **Live reload:** pick the image from disk with "Watch this file"; each save in Photoshop updates all characters. (The app runs locally, so the server can watch the path.)
5. Touch up one character: save its fitted pictures as layered files with the guide, paint, drop them back in. The painted version wins for that character; the rest stay automatic.
6. Save design: one small file with the artist's image, logo, colors and touch-ups, **no game data**, safe to send to somebody. "Open design" gives the same result on another computer.
7. Export:
   - **Rio texture pack** for friendly games (plain names, one look per character).
   - **League Desk pictures**: PNGs with the template names, sorted per character, that League Desk's existing "Private replacement" and "Original overlay" pickers accept today. Read
     `ui/season-art.mjs` and `docs/league-desk.md` in `/home/plex/mssb-desk-credit-20261223` (read only). Overlay output must hold no stock pixels. Say in the app which of the two to use.

Off or left out: numbers stay off by default. No new character art, no changed disc, no NetPlay code, nothing online.

## Rules that stay
- Color variants keep one original part by default (`variants.py`), with a switch.
- Boo, King Boo and Petey: mild look by default, bold as a choice per character.
- Mirrored and repeated areas: say it in plain words on the character, never paint letters backwards without a warning.
- Packs are written whole or not at all, and never over a folder that the app did not make.
- No game data, maps, models or pictures of them in the repository, the program or a saved design. Everything from the disc is made on the user's computer, in the app's cache folder, with a button to clear it.

## Build
Rust, one program for Windows, Mac and Linux, in `tools/uniforms`, with `../clonemaker/core` for the disc. It is separate from Clone Maker and Park Editor. Copy what is needed from the Park Editor
(`/home/plex/repos/mssb-modding-stadium/tools/stadium`): local server with key, folder browser, texture names, safe writing, window style. three.js is in `../clonemaker/app/ui/vendor`.

| Part | Files | Owner |
|---|---|---|
| Engine | `src/engine/**`, `tests/engine*.rs` | jersey |
| App | everything else: `src/{main,server,lib}.rs`, `ui/**`, `docs/**`, workflow | stadium |

`Cargo.toml` belongs to App; Engine asks for a dependency by adding its line. One worktree, `/home/plex/repos/mssb-modding-uniforms`, branch `claude/uniform-maker`. Commit only your own files, small commits, no push.

### Interface (Engine offers, App uses). Engine writes it first as compiling stubs, within the first minutes, and says so. Changes are agreed in this file.
```rust
pub struct Game;                                   // open(path) -> Result<Game>: checks for the clean USA disc
pub struct Design { .. }                           // serde; version number; image, logo, colors, pattern, per-character look and touch-ups
pub enum ImageUse { Template, Fabric, Front, Logo }
pub struct Picture { pub texture: usize, pub far: bool, pub name: String, pub width: u32, pub height: u32, pub rgba: Vec<u8> }
impl Game {
  pub fn characters(&self) -> Vec<CharacterInfo>;            // id, name, family, notes in plain words, choices of look
  pub fn model(&self, id: usize, far: bool) -> Result<Mesh>; // positions, normals, uvs, material -> texture, wrap; for three.js
  pub fn stock(&self, id: usize) -> Result<Vec<Picture>>;
  pub fn paint(&self, id: usize, d: &Design) -> Result<Painted>;  // pictures and notes
  pub fn thumbnail(&self, id: usize, p: &[Picture], back: bool, size: u32) -> Result<Vec<u8>>; // RGBA, no GPU needed
  pub fn touch_up_files(&self, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>>;
  pub fn read_touch_up(&self, id: usize, name: &str, bytes: &[u8]) -> Result<TouchUp>;
  pub fn rio_pack(&self, d: &Design, out: &Path) -> Result<Report>;
  pub fn league_pictures(&self, d: &Design, out: &Path, overlay: bool) -> Result<Report>;
}
```
**Asked for by App (23 December, evening).** Engine may change names and details; write the final form here.
```rust
pub struct Design {            // Default = nothing chosen. serde. A file from another version is refused with a clear sentence.
  pub version: u32, pub name: String,
  pub art: Option<Art>,        // the artist's image
  pub logo: Option<Art>,
  pub starter: Option<Chosen>, // Chosen { id: String, colors: Vec<[u8; 3]> }. Either art or starter makes the uniform. Art as Fabric or Front lies on the starter, or on `cloth`
  pub cloth: [u8; 3],          // plain color under everything
  pub keep_one_part: bool,     // color variants keep one original part. Default true
  pub own: BTreeMap<usize, Own>, // per character: look: Option<String>, touch_ups: Vec<TouchUp>
}
pub struct Art { pub name: String, pub bytes: Vec<u8> /* the file as it came: PNG, JPEG or PSD; base64 in serde */, pub r#use: ImageUse }
impl Art { pub fn read(name: &str, bytes: Vec<u8>) -> Result<Art>; // checks it, guesses `use` (2048 x 2048 with our areas = Template). PSD: its flattened image
           pub fn picture(&self) -> Result<(u32, u32, Vec<u8>)>; }  // RGBA, for the preview
pub struct Starter { pub id: &'static str, pub name: &'static str, pub colors: Vec<(&'static str, [u8; 3])> } // "Body", "Stripes", "Trim": plain words
pub fn starters() -> Vec<Starter>;                                  // 8 to 12
pub fn flat(d: &Design) -> Result<(u32, u32, Vec<u8>)>;             // the whole design as a flat 2048 x 2048 template: gallery pictures and "Go on in Photoshop"
pub fn template(psd: bool) -> Result<Vec<u8>>;                      // the empty labeled template
// Game: Send + Sync. Game::open takes the .iso or the extracted folder. Mesh: Vec<Part { positions, normals, uvs: Vec<f32>, texture: usize, wrap: (Wrap, Wrap), see_through: bool }>
```
`thumbnail` returns RGBA with a transparent background, `size` high and `size * 3 / 4` wide, the character upright and centered, the same scale for front and back.

All calls are safe from several threads. `paint` for one prepared character should feel instant (goal: under 0.3 s). The full wall should fill in under 30 s the first time and
a few seconds after a changed image. Measure and write the real numbers down.

## Proof, kept small
- Engine: same pictures as the Python tool for all 54 characters in the three sample patterns, near and far, one run (say the allowed difference and the largest seen). Python stays the reference.
- App: one browser run through steps 1 to 7 with the real disc, and the same with an invented game where possible for GitHub.
- No emulator without the coordinator. CPU limit 84/80 °C, four build jobs at most. No repeated full runs.
