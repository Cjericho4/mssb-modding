//! The extra pages of "Select Ball Park": Super Sluggers' stadiums behind the six of the game, six to a page. This makes the pictures,
//! names and texts of the pages, and the code that shows them and loads the chosen stadium. The code is in `loader/pages.s`.
use crate::baseball::{Disc, Entry, STADIUM_SOUNDS};
use crate::bytes::*;
use crate::fail::*;
use crate::font::{Font, Ink, RAJDHANI};
use crate::pack::Store;
use crate::park::Picture;
use crate::pictures::{self, Img, Kind};
use crate::stadium::{PAIR, Stadium};
use crate::view::{self, Camera};
use crate::{music, sluggers};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;

/// Places on a page.
pub const PLACES: usize = 6;
/// The stadium of the game in each place, from left to right.
const ORDER: [usize; PLACES] = [0, 4, 2, 3, 5, 1];

// ---- the pictures of a page ----

/// The menu's file with the pictures of the stadiums, and where they stand in it: colour tables, names, small pictures, texts and one
/// preview per stadium, in one piece. The second and third previews follow.
const MENU: Entry = [0x40B, 0x4037CF5C, 0x18B3A800, 0x208AF0];
const LIST: usize = 0x20;
const BLOCK: std::ops::Range<usize> = LIST + 0xF60..LIST + 0x7D900;
/// From the pictures of one page to those of the next in custom.bin. The code counts on it.
const STEP: usize = 500 << 10;
/// Super Sluggers' own pictures of its stadiums, 640 x 448, for its team menu.
const SHOTS: usize = 119;
const SHOT: (usize, usize) = (640, 448);
const PREVIEW: (usize, usize) = (588, 218);

/// What the menu shows of a stadium.
pub struct Face {
    /// Its picture in Super Sluggers, in the day. The next one shows the night. None: it is drawn from the stadium.
    pub shot: Option<usize>,
    /// The preview is a strip of the picture. Its first row.
    pub top: usize,
    pub night_top: usize,
    pub text: [&'static str; 2],
}
/// Toy Field, seen from behind home plate.
const TOYS: Camera = Camera { eye: [0.0, -13.0, -24.0], look: [0.0, -4.0, 40.0], half: 0.8 };

/// One of the pictures in the menu's file.
struct Row {
    pixels: usize,
    table: usize,
    w: usize,
    h: usize,
}
fn row(menu: &[u8], i: usize) -> Row {
    let r = LIST + 4 + 32 * i;
    Row { pixels: LIST + at(menu, r), table: LIST + at(menu, r + 4), h: u16be(menu, r + 8) as usize, w: u16be(menu, r + 10) as usize }
}
/// The numbers of a stadium's pictures: small name, big name, small picture, text, preview.
fn rows(stadium: usize) -> [usize; 5] {
    let behind_first = |first: usize, others: usize| if stadium == 0 { first } else { others + stadium };
    [stadium, behind_first(6, 13), behind_first(7, 8), 19 + stadium, 25 + stadium]
}
/// Two pixels per byte, in tiles of 8 x 8.
fn tiles(px: &[u8], w: usize, h: usize) -> Vec<u8> {
    let get = |x: usize, y: usize| if x < w && y < h { px[y * w + x] } else { 0 };
    let mut out = vec![];
    for (by, bx) in (0..h).step_by(8).flat_map(|y| (0..w).step_by(8).map(move |x| (y, x))) {
        for (y, x) in (by..by + 8).flat_map(|y| (bx..bx + 8).step_by(2).map(move |x| (y, x))) {
            out.push(get(x, y) << 4 | get(x + 1, y));
        }
    }
    out
}
/// White letters in the 16 steps of a colour table of the game, each a strength and a brightness. `dark`: with a soft dark line around.
fn letters(ink: &Ink, table: &[u8], dark: bool) -> Vec<u8> {
    let steps: Vec<[f64; 2]> = table.chunks(2).map(|c| [c[0] as f64 / 255.0, c[1] as f64 / 255.0]).collect();
    let (w, h) = (ink.w as i32, ink.h as i32);
    let shade = |x: i32, y: i32| {
        let mut most = 0.0f64;
        for (dx, dy) in (-2..=2).flat_map(|dy| (-2..=2).map(move |dx| (dx, dy))) {
            let part = match dx * dx + dy * dy {
                0 | 1 => 1.0,
                2 => 0.8,
                4 => 0.45,
                5 => 0.3,
                _ => 0.0,
            };
            // the light comes from above on the left
            let (px, py) = (x - dx, y - dy);
            if (0..w).contains(&px) && (0..h).contains(&py) {
                most = most.max(ink.px[(py * w + px) as usize] * part * if dx + dy > 0 { 1.0 } else { 0.8 });
            }
        }
        most
    };
    let best = |alpha: f64, light: f64| {
        let far = |s: &[f64; 2]| (s[0] - alpha) * (s[0] - alpha) + (s[0] * s[1] - light) * (s[0] * s[1] - light);
        (0..steps.len()).fold(0, |b, i| if far(&steps[i]) < far(&steps[b]) { i } else { b }) as u8
    };
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| (ink.px[(y * w + x) as usize], x, y))
        .map(|(c, x, y)| best(if dark { c.max(shade(x, y)) } else { c }, c))
        .collect()
}
fn put(block: &mut [u8], from: usize, b: &[u8]) {
    block[from - BLOCK.start..][..b.len()].copy_from_slice(b);
}
/// What the menu shows in one place.
struct Shown<'a> {
    stadium: &'a Stadium,
    picture: &'a sluggers::Picture,
    /// The first row of its strip.
    top: usize,
    /// What L changes to.
    hint: Option<&'static str>,
}
/// A dark label with a button of the controller and a word, in the upper right corner of a strip.
fn label(strip: &mut [[u8; 4]], w: usize, font: &Font, word: &str) {
    const WIDE: usize = 96;
    const HIGH: usize = 28;
    let (left, top) = (w - WIDE - 26, 28);
    let (mut button, mut text) = (Ink::new(WIDE, HIGH), Ink::new(WIDE, HIGH));
    button.write(font, "L", [18.0, 20.5], 20.0, 1.2, 20.0);
    text.write(font, word, [62.0, 20.5], 21.0, 1.15, 60.0);
    for y in 0..HIGH {
        for x in 0..WIDE {
            let p = &mut strip[(top + y) * w + left + x];
            // the button is a light plate with a dark letter
            let plate = (6..30).contains(&x) && (5..HIGH - 5).contains(&y);
            let i = y * WIDE + x;
            for v in p.iter_mut().take(3) {
                let under = if plate { 215.0 } else { *v as f64 * 0.3 };
                *v = (under + (15.0 - under) * button.px[i] + (255.0 - under) * text.px[i]).clamp(0.0, 255.0) as u8;
            }
        }
    }
}
/// The small picture and the preview of the place that belongs to this stadium of the game. `top`: the first row of the strip.
fn pictures_of(out: &mut [u8], menu: &[u8], stadium: usize, picture: &sluggers::Picture, top: usize, hint: Option<&str>) {
    let [_, _, little, _, preview] = rows(stadium).map(|i| row(menu, i));
    // the small picture has 16 colours and a light line around
    let mut p = pictures::resize_rgba(picture, little.w, little.h);
    for (i, c) in p.px.iter_mut().enumerate() {
        let (x, y) = (i % little.w, i / little.w);
        if x == 0 || y == 0 || x == little.w - 1 || y == little.h - 1 {
            *c = [176, 176, 176, 255];
        }
    }
    let raw: Vec<u16> = p.px.iter().map(|c| pictures::colour16(*c)).collect();
    let map = pictures::fewer(&raw, 16);
    let mut colours: Vec<u16> = map.values().copied().collect();
    colours.sort_unstable();
    colours.dedup();
    let px: Vec<u8> = raw.iter().map(|v| colours.binary_search(&map[v]).unwrap() as u8).collect();
    colours.resize(16, 0);
    put(out, little.table, &colours.iter().flat_map(|c| c.to_be_bytes()).collect::<Vec<_>>());
    put(out, little.pixels, &tiles(&px, little.w, little.h));
    // the big one: a strip, compressed. It fills whole tiles
    let high = SHOT.0 * PREVIEW.1 / PREVIEW.0;
    let mut strip: Vec<[u8; 4]> = picture.px[top * SHOT.0..][..high * SHOT.0].to_vec();
    if let Some(word) = hint {
        label(&mut strip, SHOT.0, &Font::new(RAJDHANI), word);
    }
    let layer = |k: usize| pictures::resize8(&strip.iter().map(|c| c[k]).collect::<Vec<_>>(), SHOT.0, PREVIEW, Kind::Lanczos);
    let l = [layer(0), layer(1), layer(2)];
    let (w, h) = (align(preview.w, 8), align(preview.h, 8));
    let px = (0..w * h).map(|i| {
        let from = (i / w).min(PREVIEW.1 - 1) * PREVIEW.0 + (i % w).min(PREVIEW.0 - 1);
        [l[0][from] as f64, l[1][from] as f64, l[2][from] as f64, 255.0]
    });
    put(out, preview.pixels, &pictures::compress(&Img { w, h, px: px.collect() }));
}
/// Mario Stadium of the older game has a night, but no picture of it: its own pictures, darker and blue.
fn at_night(own: &mut [u8], menu: &[u8]) -> Res<()> {
    let [_, _, little, text, preview] = rows(0).map(|i| row(menu, i));
    // the game's own says "sun-drenched"
    let (font, mut ink) = (Font::new(RAJDHANI), Ink::new(text.w, text.h));
    for (line, base) in [("The beachside stadium", 17.0), ("under the night sky.", 40.0)] {
        ink.write(&font, line, [text.w as f64 / 2.0, base], 20.0, 1.25, text.w as f64 - 6.0);
    }
    put(own, text.pixels, &tiles(&letters(&ink, &menu[text.table..text.table + 32], true), text.w, text.h));
    let dark = |c: [u8; 4]| [c[0] as f64 * 0.30, c[1] as f64 * 0.36, c[2] as f64 * 0.52].map(|v| v as u8);
    let table = menu[little.table..little.table + 32].chunks(2).flat_map(|c| {
        let [r, g, b] = dark(colour_of(u16::from_be_bytes([c[0], c[1]])));
        pictures::colour16([r, g, b, 255]).to_be_bytes()
    });
    put(own, little.table, &table.collect::<Vec<_>>());
    let (w, h) = (align(preview.w, 8), align(preview.h, 8));
    let mut p = sluggers::Picture::cmpr(&menu[preview.pixels..], w, h)?;
    for c in &mut p.px {
        let [r, g, b] = dark(*c);
        *c = [r, g, b, 255];
    }
    label(&mut p.px, w, &font, "Day");
    let px = p.px.iter().map(|c| c.map(f64::from)).collect();
    put(own, preview.pixels, &pictures::compress(&Img { w, h, px }));
    Ok(())
}
/// A solid colour of 16 bits.
fn colour_of(v: u16) -> [u8; 4] {
    if v & 0x8000 != 0 { [v >> 10, v >> 5, v, 31].map(|x| ((x & 31) * 255 / 31) as u8) } else { [v >> 8, v >> 4, v, 15].map(|x| (x & 15) as u8 * 17) }
}
/// One page: the block of the menu's file with other pictures in it. A place without a stadium stays empty.
fn page(menu: &[u8], stadiums: &[Shown]) -> Vec<u8> {
    let mut out = menu[BLOCK].to_vec();
    let font = Font::new(RAJDHANI);
    for (place, stadium) in ORDER.into_iter().enumerate() {
        let [small, big, little, text, _] = rows(stadium).map(|i| row(menu, i));
        let table = |r: &Row| &menu[r.table..r.table + 32];
        let write = |r: &Row, dark: bool, lines: &[&str], size: f64, wide: f64, base: f64, step: f64| {
            let mut ink = Ink::new(r.w, r.h);
            for (i, line) in lines.iter().enumerate() {
                ink.write(&font, line, [r.w as f64 / 2.0, base + step * i as f64], size, wide, r.w as f64 - 6.0);
            }
            tiles(&letters(&ink, table(r), dark), r.w, r.h)
        };
        let s = stadiums.get(place);
        let name = s.map_or("", |s| s.stadium.name);
        put(&mut out, small.pixels, &write(&small, false, &[name], 23.0, 1.0, 18.0, 0.0));
        put(&mut out, big.pixels, &write(&big, true, &[name], 22.0, 1.3, 18.0, 0.0));
        put(&mut out, text.pixels, &write(&text, true, &s.map_or(["", ""], |s| s.stadium.face.text), 20.0, 1.25, 17.0, 23.0));
        let Some(s) = s else {
            // clear
            put(&mut out, little.table, &[0; 32]);
            continue;
        };
        pictures_of(&mut out, menu, stadium, s.picture, s.top, s.hint);
    }
    out
}
/// Checksum over the picture of a stadium.
pub fn digest(p: &sluggers::Picture) -> String {
    sha(p.px.as_flattened())[..16].into()
}
/// The picture of a stadium, from Super Sluggers' menu or drawn.
pub fn shot(s: &Stadium, night: bool, new: &sluggers::Disc) -> Res<sluggers::Picture> {
    let p = match s.face.shot {
        Some(n) => {
            let b = new.file(SHOTS, n + night as usize)?;
            let Some(list) = b.get(..4).and_then(|_| b.get(at(&b, 0)..)).filter(|l| l.len() > 32) else { return fault(format!("the picture of {}", s.name)) };
            Picture::read(list, 0).pixels(list)?
        }
        None => {
            let (objects, textures) = s.model(new, night)?;
            view::take(&objects, &textures, &TOYS, SHOT.0, SHOT.1)?
        }
    };
    if (p.w, p.h) == SHOT { Ok(p) } else { fault(format!("the picture of {} has another size than expected", s.name)) }
}

// ---- the mod ----

/// A stadium in the day or at night.
pub type Version = (&'static Stadium, bool);
/// All versions that the mod needs: first the days, then the nights.
pub fn versions(stadiums: &[&'static Stadium], nights: bool) -> Vec<Version> {
    let night = stadiums.iter().filter(|s| nights && s.night).map(|s| (*s, true));
    stadiums.iter().map(|s| (*s, false)).chain(night).collect()
}
/// The places in the menu, each in the day and at night. With `nights`, `PAIR` shares one. A stadium without a night shows its day.
pub fn spots(stadiums: &[&'static Stadium], nights: bool) -> Vec<[Version; 2]> {
    let find = |id: &str| stadiums.iter().find(|s| nights && s.id == id).copied();
    let other = find(PAIR[0]).and(find(PAIR[1]));
    let places = stadiums.iter().filter(|s| other.is_none_or(|o| o.id != s.id));
    places.map(|s| [(*s, false), other.filter(|_| s.id == PAIR[0]).map_or((*s, nights && s.night), |o| (o, false))]).collect()
}
/// Rows of the game's table of lights: Mario Stadium in the day, and at night.
const LIGHTS: [u8; 2] = [0, 7];
/// The most files, and the most places.
const FILES: usize = 16;
const SPOTS: usize = 10;

/// The entries of a stadium's file, and of its hazards.
pub type Files = (Entry, Option<Entry>);
pub struct Pages {
    /// The stadiums, each once.
    pub stadiums: Vec<&'static Stadium>,
    /// Their versions and files. The number of a file in the game is its place here, from 1.
    files: Vec<(Version, Files)>,
    /// L changes between day and night.
    pub nights: bool,
    /// Mario Stadium's own moving things, made invisible.
    pub things: Entry,
    /// Where the pictures of the game's own page are on the disc. Those of the new pages follow.
    pictures: u32,
    /// For each of the files, the sounds of Mario Stadium with those of its hazards.
    pub sounds: Vec<Option<Entry>>,
    /// All music in one piece, in the order of the stadiums, each as long as the game's own.
    pub music: Option<Vec<u8>>,
    /// Checksums of the pictures of all versions.
    pub shots: Vec<String>,
}
impl Pages {
    /// Puts the pictures into the store. `files`: those of `versions`.
    pub fn new(
        stadiums: &[&'static Stadium],
        nights: bool,
        files: Vec<Files>,
        things: Entry,
        music: Option<Vec<u8>>,
        store: &mut Store,
        (old, new): (&Disc, &sluggers::Disc),
    ) -> Res<Pages> {
        let menu = old.file(MENU)?;
        let ends = |i: usize, k: usize| at(&menu, LIST + 4 + 32 * i + k) + LIST;
        if ends(0, 4) != BLOCK.start || ends(31, 0) != BLOCK.end {
            return fault("the menu's pictures of the stadiums are at another place than expected");
        }
        let files: Vec<(Version, Files)> = versions(stadiums, nights).into_iter().zip(files).collect();
        let shots = files.iter().map(|((s, night), _)| shot(s, *night, new)).collect::<Res<Vec<_>>>()?;
        let spots = spots(stadiums, nights);
        let picture = |v: &Version| &shots[files.iter().position(|f| f.0.0.id == v.0.id && f.0.1 == v.1).unwrap()];
        let mut blocks = vec![];
        for time in 0..1 + nights as usize {
            // the page of the game. At night only Mario Stadium differs
            let mut own = menu[BLOCK].to_vec();
            if time == 1 {
                at_night(&mut own, &menu)?;
            }
            blocks.push(own);
            let shown: Vec<Shown> = spots
                .iter()
                .map(|s| {
                    let differs = s[0].0.id != s[1].0.id || s[0].1 != s[1].1;
                    Shown {
                        stadium: s[time].0,
                        top: if s[time].1 { s[time].0.face.night_top } else { s[time].0.face.top },
                        picture: picture(&s[time]),
                        hint: differs.then_some(["Night", "Day"][time]),
                    }
                })
                .collect();
            blocks.extend(shown.chunks(PLACES).map(|s| page(&menu, s)));
        }
        let mut first = None;
        for mut b in blocks {
            b.resize(STEP, 0);
            let e = store.raw(&b);
            first.get_or_insert(e[2]);
        }
        let shots = shots.iter().map(digest).collect();
        Ok(Pages { stadiums: stadiums.to_vec(), files, nights, sounds: vec![], things, pictures: first.unwrap(), music, shots })
    }
    /// The lines of the mod file that put the code into the game.
    pub fn lines(&self, disc: &Disc) -> Vec<String> {
        let made: Value = serde_json::from_str(include_str!("../data/pages.json")).expect("the code of the pages");
        let int = |v: &Value| v.as_u64().unwrap() as u32;
        let mut code = STANDARD.decode(made["code"].as_str().unwrap()).unwrap();
        let spots = spots(&self.stadiums, self.nights);
        let mut o = Out::default();
        o.w(if self.music.is_some() { music::SIZE } else { 0 }).b(spots.len()).b(spots.len().div_ceil(PLACES)).b(self.nights as usize).b(0);
        for e in std::iter::once(&self.things).chain(self.files.iter().map(|s| &s.1.0)) {
            e.iter().for_each(|w| {
                o.w(*w as usize);
            });
        }
        o.zeros(16 * (FILES - self.files.len()));
        for i in 0..FILES {
            self.files.get(i).and_then(|f| f.1.1).unwrap_or_default().iter().for_each(|w| {
                o.w(*w as usize);
            });
        }
        o.w(self.pictures as usize);
        // which file is in each place, in the day and at night
        let number = |v: &Version| 1 + self.files.iter().position(|f| f.0.0.id == v.0.id && f.0.1 == v.1).unwrap();
        for time in [0, 1] {
            spots.iter().for_each(|s| {
                o.b(number(&s[time]));
            });
            o.zeros(SPOTS - spots.len());
        }
        // the music and the lights of each file. Number 0 is the game's own stadium
        let tune = |v: &Version| 1 + self.stadiums.iter().position(|s| s.id == v.0.id).unwrap();
        for one in [&tune as &dyn Fn(&Version) -> usize, &|v| LIGHTS[v.1 as usize] as usize] {
            o.b(0);
            self.files.iter().for_each(|f| {
                o.b(one(&f.0));
            });
            o.zeros(FILES - self.files.len());
        }
        o.zeros(2);
        let fill = int(&made["fill"]) as usize;
        assert_eq!(code.len(), fill + o.len(), "the code of the pages and its tables");
        code[fill..].copy_from_slice(&o.0);
        let from = int(&made["at"]);
        let mut lines = vec![crate::pack::memory(disc, from, &code)];
        // the sounds, in a place of their own
        let noise = &made["noise"];
        let mut code = STANDARD.decode(noise["code"].as_str().unwrap()).unwrap();
        let mut o = Out::default();
        o.w(disc.words(STADIUM_SOUNDS)[2] as usize);
        for i in 0..FILES {
            self.sounds.get(i).copied().flatten().unwrap_or_default().iter().for_each(|w| {
                o.w(*w as usize);
            });
        }
        let fill = int(&noise["fill"]) as usize;
        assert_eq!(code.len(), fill + o.len(), "the code of the sounds and its table");
        code[fill..].copy_from_slice(&o.0);
        lines.push(crate::pack::memory(disc, int(&noise["at"]), &code));
        for h in made["hooks"].as_array().unwrap() {
            let (at, original, new) = (int(&h[0]), int(&h[1]), int(&h[2]));
            assert_eq!(u32be(&disc.dol, disc.place(at)), original, "the game's program");
            // two are for the music
            if !MUSIC_HOOKS.contains(&at) || self.music.is_some() {
                lines.push(crate::pack::memory(disc, at, &new.to_be_bytes()));
            }
        }
        lines
    }
    /// The number of the stadium with tall grass, if it is there.
    pub fn tall_grass(&self) -> Option<u32> {
        self.files.iter().position(|f| f.0.0.tall_grass).map(|i| i as u32 + 1)
    }
}
/// A stream is opened, and it starts.
const MUSIC_HOOKS: [u32; 2] = [0x800A8D4C, 0x800A89F8];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::baseball::PROPS;
    #[test]
    fn the_code_knows_the_same_places() {
        let made: Value = serde_json::from_str(include_str!("../data/pages.json")).unwrap();
        let code = STANDARD.decode(made["code"].as_str().unwrap()).unwrap();
        let word = |v: u32| code.windows(4).step_by(4).any(|w| u32be(w, 0) == v);
        assert!(word((BLOCK.end - BLOCK.start) as u32), "the size of a page");
        assert!([PROPS[2], 0x06CFD000].into_iter().all(word));
        assert_eq!(STEP % 0x800, 0);
        const { assert!(STEP >= BLOCK.end - BLOCK.start) };
        // the hooks: inside the code, and out of it only to known places
        let at = made["at"].as_u64().unwrap() as u32;
        assert!(at as usize + code.len() <= 0x8003F23C);
        for h in made["hooks"].as_array().unwrap() {
            let (from, new) = (h[0].as_u64().unwrap() as u32, h[2].as_u64().unwrap() as u32);
            let to = from.wrapping_add((((new & 0x3FFFFFC) << 6) as i32 >> 6) as u32);
            assert!((at..at + code.len() as u32).contains(&to));
        }
        assert!(MUSIC_HOOKS.iter().enumerate().all(|(i, h)| made["hooks"][3 + i][0] == *h));
        assert_eq!(made["hooks"].as_array().unwrap().len(), 7);
    }
    #[test]
    fn day_and_night_share_a_place() {
        let all: Vec<&'static Stadium> = crate::stadium::ALL.iter().collect();
        let name = |v: &Version| format!("{}{}", v.0.id, if v.1 { " at night" } else { "" });
        assert_eq!(versions(&all, false).len(), 10);
        assert_eq!(versions(&all, true).len(), FILES, "six of them have a night");
        assert!(spots(&all, false).len() == SPOTS && spots(&all, false).iter().all(|s| name(&s[0]) == name(&s[1])));
        let s = spots(&all, true);
        assert_eq!(s.len(), 9);
        assert!(s.iter().any(|s| name(&s[0]) == "bowser-jr-playroom" && name(&s[1]) == "bowser-castle"));
        assert!(s.iter().any(|s| name(&s[0]) == "daisy-cruiser" && name(&s[1]) == "daisy-cruiser at night"));
        assert!(s.iter().any(|s| name(&s[0]) == "toy-field" && name(&s[1]) == "toy-field"));
        // alone, each of the pair keeps a place of its own
        let one: Vec<&'static Stadium> = all.into_iter().filter(|s| s.id == PAIR[1]).collect();
        assert_eq!(spots(&one, true).iter().map(|s| s.each_ref().map(name)).collect::<Vec<_>>(), [["bowser-castle", "bowser-castle"]]);
    }
    #[test]
    fn pictures_have_the_order_of_the_game() {
        assert_eq!(rows(0), [0, 6, 7, 19, 25]);
        assert_eq!(rows(5), [5, 18, 13, 24, 30]);
        assert_eq!(tiles(&[1, 2, 3, 4], 2, 2)[..8], [0x12, 0, 0, 0, 0x34, 0, 0, 0]);
    }
}
