//! Finished files of the characters + the player's disc -> the mod for Rio: custom.bin (files), customs.xml (loader and code), and one
//! .json that Rio lists as a game. The .json names the player's own disc image; customs.xml makes Rio append custom.bin to the game's
//! archive and put the loader into memory, both only while this entry runs. No Gecko codes, no Rio settings.
use crate::baseball::{Disc, Entry, PARK, PROPS, ZZZZ_SIZE};
use crate::bytes::*;
use crate::fail::*;
use crate::pages::Pages;
use crate::picks;
use crate::sounds;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::HashMap;

pub const FOLDER: &str = "Custom characters (mod files)";
pub const ENTRY: &str = "Mario Superstar Baseball with custom characters.json";
/// The loader ends here. What the game reads at start begins at 0x817FDDC0, but moves down when a mod adds a file to the disc: 1 KB stays free for that.
const TOP: u32 = 0x817FD9C0;
pub const STOCK: [&str; 54] = [
    "Mario",
    "Luigi",
    "DK",
    "Diddy",
    "Peach",
    "Daisy",
    "Yoshi",
    "BabyMario",
    "BabyLuigi",
    "Bowser",
    "Wario",
    "Waluigi",
    "Koopa(G)",
    "Toad(R)",
    "Boo",
    "Toadette",
    "ShyGuy(R)",
    "Birdo",
    "Monty",
    "BowserJr",
    "Paratroopa(R)",
    "Pianta(B)",
    "Pianta(R)",
    "Pianta(Y)",
    "Noki(B)",
    "Noki(R)",
    "Noki(G)",
    "Bro(H)",
    "Toadsworth",
    "Toad(B)",
    "Toad(Y)",
    "Toad(G)",
    "Toad(P)",
    "Magikoopa(B)",
    "Magikoopa(R)",
    "Magikoopa(G)",
    "Magikoopa(Y)",
    "KingBoo",
    "Petey",
    "Dixie",
    "Goomba",
    "Paragoomba",
    "Koopa(R)",
    "Paratroopa(G)",
    "ShyGuy(B)",
    "ShyGuy(Y)",
    "ShyGuy(G)",
    "ShyGuy(Bk)",
    "DryBones(Gy)",
    "DryBones(G)",
    "DryBones(R)",
    "DryBones(B)",
    "Bro(F)",
    "Bro(B)",
];

/// One character on his way into the pack.
pub struct Row {
    pub name: String,
    pub base: usize,
    /// His entry in character_numbers.json.
    pub numbers: Value,
    pub art: Vec<u8>,
    pub files: Vec<Entry>,
    pub hands: Vec<Entry>,
    /// Colour group: number (0 = none), place in it.
    pub group: (u8, u8),
    /// The same number, if the colours are variants of each other. Miis are not: 0.
    pub kin: u8,
    /// A colour of the base's own body. These come last.
    pub variant: bool,
    pub hitbox: bool,
    /// None: he speaks like his base.
    pub voices: Option<Speech>,
}
/// His voices for a match: the file, and the number of their family.
pub struct Speech {
    pub file: Entry,
    pub family: usize,
    pub iron_bat: bool,
}
/// A stadium of Super Sluggers in the place of Mario Stadium.
pub struct Park {
    pub name: &'static str,
    pub file: Entry,
    /// Mario Stadium's own moving things, made invisible. Packed, as long as the original.
    pub props: Vec<u8>,
    /// See `marker`.
    pub tall_grass: bool,
    /// Music for the place of `MUSIC`, as long as that.
    pub music: Option<Vec<u8>>,
}
/// Stadiums of Super Sluggers: one instead of Mario Stadium, or up to ten on pages of their own.
pub enum Parks {
    Instead(Park),
    Pages(Pages),
}
pub struct Mod {
    pub xml: String,
    /// What two players compare.
    pub code: String,
}

/// custom.bin: every file once.
#[derive(Default)]
pub struct Store {
    pub bin: Vec<u8>,
    seen: HashMap<String, Entry>,
}
impl Store {
    /// A file that the game wants as it is, not packed. Sounds hardly get smaller.
    pub fn raw(&mut self, b: &[u8]) -> Entry {
        let at = align(self.bin.len(), 0x800);
        self.bin.resize(at, 0);
        self.bin.extend(b);
        self.bin.resize(align(self.bin.len(), 32), 0);
        [0, b.len() as u32, ZZZZ_SIZE + at as u32, b.len() as u32]
    }
    pub fn add(&mut self, plain: &[u8], packed: &[u8]) -> Entry {
        *self.seen.entry(sha(plain)).or_insert_with(|| {
            self.bin.resize(align(self.bin.len(), 0x800), 0);
            let e = [0x40B, plain.len() as u32 | 0x40000000, ZZZZ_SIZE + self.bin.len() as u32, packed.len() as u32];
            self.bin.extend(packed);
            self.bin.resize(align(self.bin.len(), 32), 0);
            e
        })
    }
}

fn b64(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap_or("?")).expect("the loader")
}
fn table(v: &Value) -> Vec<Vec<u32>> {
    v.as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as u32).collect()).collect()
}
fn wrong(name: &str, what: &str) -> Fail {
    Fail::Input(format!("character_numbers.json, {name}: {what}"))
}

/// A character's record for the menu code: pictures, changed numbers, chemistry.
fn definition(r: &Row, page: u8, cell: u8, art: usize, names: &[&str], stock: &[u8]) -> Res<Vec<u8>> {
    let s = &r.numbers["numbers"];
    let num = |v: &Value, what: &str| v.as_u64().filter(|x| *x < 256).map(|x| x as u8).ok_or_else(|| wrong(&r.name, &format!("\"{what}\" must be a whole number from 0 to 255")));
    let side = |k: &str| match s[k].as_str() {
        Some("left") => Ok(1),
        Some("right") => Ok(0),
        _ => Err(wrong(&r.name, &format!("\"{k}\" must be \"left\" or \"right\""))),
    };
    let mut patch: Vec<(u8, u8)> = vec![];
    for (o, k) in [(0, "curve ball speed"), (1, "fast ball speed"), (2, "cursed ball"), (3, "curve"), (4, "curve control")] {
        patch.push((o, num(&s["pitching"][k], k)?));
    }
    patch.extend([(0x20, 0), (0x21, 0)]);
    for k in 0..2 {
        patch.push((0x22 + k, num(&s["fielding ability bits"][k as usize], "fielding ability bits")?));
    }
    patch.extend([(0x26, side("throws")?), (0x27, side("bats")?)]);
    for (o, k) in (0x28..).zip(["slap contact", "charge contact", "slap power", "charge power", "bunting"]) {
        patch.push((o, num(&s["batting"][k], k)?));
    }
    for k in 0..2 {
        patch.push((0x2D + k, num(&s["hit trajectory"][k as usize], "hit trajectory")?));
    }
    for (o, k) in (0x2F..).zip(["speed", "throwing arm", "class", "weight", "captain", "captain star", "star swing", "star pitch"]) {
        patch.push((o, num(&s[k], k)?));
    }
    for (o, k) in (0x37..).zip(["batting", "pitching", "running", "fielding"]) {
        patch.push((o, num(&s["bars"][k], k)?));
    }
    let (mut with_stock, mut with_new, mut most) = ([255u8; 54], [255u8; 32], 100);
    for (n, v) in s["chemistry"].as_object().into_iter().flatten() {
        if n == "stock characters" {
            // as the base character, read from the disc
            with_stock.iter_mut().zip(stock).filter(|x| *x.0 == 255).for_each(|(a, b)| *a = *b);
        } else if n == "everyone else" {
            most = num(v, n)?;
        } else if let Some(i) = STOCK.iter().position(|x| x == n) {
            with_stock[i] = num(v, n)?;
        } else if let Some(i) = names.iter().position(|x| x == n) {
            with_new[i] = num(v, n)?;
        } else if n != "himself" && !crate::make::known(n) {
            return Err(wrong(&r.name, &format!("chemistry with \"{n}\": no such character")));
        }
    }
    let own = names.iter().position(|n| *n == r.name).unwrap();
    if with_new[own] == 255 {
        with_new[own] = s["chemistry"]["himself"].as_u64().map_or(50, |v| v as u8);
    }
    let b = r.base;
    let mut o = Out::default();
    o.b(b).b(cell as usize).b(page as usize).b(patch.len()).b(most as usize).b(r.group.0 as usize).b(r.group.1 as usize).b(usize::from(r.group.0 > 0)).w(art);
    for v in [153 + b, if b < 29 { b } else { b + 28 }, 4 + b, 30 + b, 53 + b] {
        o.h(v);
    }
    o.zeros(2);
    o.b(r.kin as usize).zeros(7);
    let at = o.len();
    patch.iter().for_each(|(k, v)| {
        o.b(*k as usize).b(*v as usize);
    });
    o.0.resize(at + 80, 0);
    o.bytes(&with_stock);
    o.bytes(&with_new);
    o.zeros(10);
    Ok(o.0)
}
/// The hitbox numbers as 32-bit words: first which ones are given, then all.
fn hitbox(module: &Value, r: &Row) -> Res<Vec<u8>> {
    let fields = module["fields"].as_array().unwrap();
    let mut w = vec![0u32; fields.len() + 1];
    for (k, x) in r.numbers["hitbox"].as_object().filter(|_| r.hitbox).into_iter().flatten() {
        let Some(i) = fields.iter().position(|f| f[0] == **k) else { return Err(wrong(&r.name, &format!("the hitbox has no number called \"{k}\""))) };
        w[0] |= 1 << i;
        w[i + 1] = if fields[i][1] == "f32" {
            (x.as_f64().ok_or_else(|| wrong(&r.name, &format!("\"{k}\" must be a number")))? as f32).to_bits()
        } else {
            x.as_u64().filter(|x| *x < 256).ok_or_else(|| wrong(&r.name, &format!("\"{k}\" must be a whole number from 0 to 255")))? as u32
        };
    }
    Ok(w.iter().flat_map(|x| x.to_be_bytes()).collect())
}
/// What sound.c needs per character. The first word says that all are given.
fn sound(r: &Row, menu: Option<&Entry>) -> Vec<u8> {
    let (Some(v), Some(menu)) = (&r.voices, menu) else { return vec![0; 48] };
    let first = sounds::number(v.family, 0) as u32;
    let bat = if v.iron_bat { first + sounds::BAT as u32 } else { 0 };
    let w = [&[1][..], &v.file, menu, &[first, first + sounds::PICK as u32, bat]].concat();
    w.iter().flat_map(|x| x.to_be_bytes()).collect()
}
/// Squares of the select page for a class, in the order they are taken: first the one the game leaves empty, then from below.
fn squares(class: u64) -> Vec<u8> {
    let (a, empty) = match class {
        0 => (0, 2),
        1 => (9, 9),
        2 => (6, 6),
        _ => (3, 5),
    };
    let rest = [2, 1, 0].into_iter().flat_map(|r| [2, 1, 0].map(|k| r * 12 + a + k)).filter(|x| *x != empty);
    std::iter::once(empty).chain(rest).collect()
}

/// The lines that put the loader into memory, and the square of the coloured Yoshis. `menu`: the sound file of the menus with the new voices,
/// if there are any.
fn loader(rows: &[Row], bin: &[u8], menu: Option<&Entry>, disc: &Disc) -> Res<Vec<String>> {
    let n = rows.len();
    let names: Vec<&str> = rows.iter().map(|r| &r.name[..]).collect();
    let l: Value = serde_json::from_str(include_str!("../data/loader.json")).expect("the loader");
    let k = &l["counts"][n - 1];
    let int = |v: &Value| v.as_u64().unwrap() as u32;
    let (mut block, glue, page) = (b64(&k["code"]), b64(&k["glue"]), b64(&l["page"]));
    let own = rows.iter().filter(|r| !r.variant).count();
    for o in k["own"].as_array().unwrap() {
        let o = int(o) as usize;
        block[o + 2..o + 4].copy_from_slice(&(95 + own as u16).to_be_bytes());
    }
    // the parts for hitboxes and voices are hooked only if a character has some. One bit per part
    let modules = l["modules"].as_array().unwrap();
    let active = u32::from(rows.iter().any(|r| r.hitbox && r.numbers["hitbox"].is_object())) | if menu.is_some() { 2 } else { 0 };
    for r in table(&k["ident"]).iter().filter(|r| r[1] & active != 0) {
        block[r[0] as usize..r[0] as usize + 4].copy_from_slice(&r[2].to_be_bytes());
    }
    let mut t = Out::default();
    t.bytes(b"CCHR");
    t.w(n);
    t.0.resize(32, 0);
    for e in rows.iter().flat_map(|r| &r.files).chain(rows.iter().flat_map(|r| &r.hands)) {
        e.iter().for_each(|w| {
            t.w(*w as usize);
        });
    }
    for r in rows {
        t.w(r.base).zeros(60);
    }
    let (mut used, mut at): (Vec<(u8, u8)>, HashMap<u8, (u8, u8)>) = Default::default();
    let (mut defs, mut art, mut pages, mut yoshi) = (vec![], vec![], 0, None);
    let mut rules = vec![]; // where each one with colours has "every colour can be picked once"
    for r in rows {
        // a colour group has one square, in the block of its first colour
        let first = rows.iter().find(|x| r.group.0 > 0 && x.group == (r.group.0, 0)).unwrap_or(r);
        let sq = squares(first.numbers["numbers"]["class"].as_u64().unwrap_or(0));
        let (p, cell) = match at.get(&r.group.0) {
            Some(x) if r.group.0 > 0 => *x,
            _ => (0..9u8).flat_map(|p| sq.iter().map(move |q| (p, *q))).find(|x| !used.contains(x)).ok_or_else(|| Fail::Input("Too many characters of one class.".into()))?,
        };
        used.push((p, cell));
        at.insert(r.group.0, (p, cell));
        pages = pages.max(p as usize + 1);
        if r.base == picks::YOSHI as usize {
            yoshi = Some((p, cell));
        }
        if r.group.0 > 0 {
            rules.push(defs.len() + 7);
        }
        defs.extend(definition(r, p, cell, art.len(), &names, &disc.chemistry(r.base)?)?);
        if r.art.len() > 0x2400 {
            return fault(format!("{}: the menu pictures are too big", r.name));
        }
        art.extend(&r.art);
        art.resize(align(art.len(), 0x2420), 0);
    }
    let g = t.len();
    let code = g + glue.len();
    let s = align(code + page.len(), 16);
    let e = align(s + int(&l["state_size"]) as usize, 16);
    t.bytes(&glue);
    t.bytes(&page);
    t.0.resize(e, 0);
    for (i, v) in [g, code + int(&l["page_entry"]) as usize, s, e, e + defs.len(), pages].into_iter().enumerate() {
        t.put32(8 + 4 * i, v);
    }
    t.bytes(&defs);
    t.bytes(&art);
    let (tab, code, state) = (block.len(), block.len() + code, block.len() + s);
    rules.iter_mut().for_each(|r| *r += block.len() + e);
    let mut o = Out(block);
    o.bytes(&t.0);
    o.align(4);
    // behind the table: the two lists of hooks, hitbox numbers, letters, message; at the end the root, always at the same address
    let on = |bits: u32| bits == 0 || bits & active != 0;
    let word = |a: u32| u32be(&disc.dol, disc.place(a));
    let mut dol: Vec<([u32; 3], bool)> = vec![];
    for r in table(&l["pokes"]) {
        if word(r[0]) != r[1] {
            return input("The game on this disc image is not the expected one.");
        }
        dol.push(([r[0], r[1], r[2]], false));
    }
    dol.extend(table(&k["sites"]).iter().filter(|r| on(r[2])).map(|r| ([r[0], word(r[0]), r[1]], true)));
    let later: Vec<Vec<u32>> = table(&k["later"]).into_iter().filter(|r| on(r[6])).collect();
    let p_dol = o.zeros(12 * dol.len() + 4);
    let p_rel = o.zeros(24 * later.len() + 4);
    let p_mods = o.zeros(16 * modules.len());
    let mut numbers = vec![];
    for (i, m) in modules.iter().enumerate().filter(|m| active >> m.0 & 1 == 1) {
        let from = o.len();
        for r in rows {
            let w = if i == 0 { hitbox(m, r)? } else { sound(r, menu) };
            debug_assert_eq!(w.len(), 4 * (m["fields"].as_array().unwrap().len() + 1));
            o.bytes(&w);
        }
        numbers.push((i, from, (o.len() - from) / n, o.len()));
        o.zeros(align(int(&m["state"]) as usize, 4));
    }
    let p_font = o.bytes(&b64(&l["font"]));
    let p_text = o.bytes(&b64(&l["text"]));
    // the page "Mods", and who may be picked twice
    let (mods, places, start) = settings();
    let p_menu = o.align(32);
    o.bytes(&mods);
    let p_behind = o.len();
    o.zeros(16 + 4 * rules.len());
    let p_picks = o.zeros(picks::size());
    let size = o.align(32);
    let root = int(&l["root"]);
    let base = root - size as u32;
    let total = (TOP - base) as usize;
    o.bytes(&b64(&l["root_code"]));
    o.0.resize(total, 0);
    let jump = |at: u32, to: u32| 0x48000000 | to.wrapping_sub(at) & 0x3FFFFFC;
    let mut set = |at: usize, w: &[u32]| w.iter().enumerate().for_each(|(i, v)| o.put32(at + 4 * i, *v as usize));
    for r in table(&k["back"]) {
        set(r[0] as usize, &[jump(base + r[0], r[1])]);
    }
    for (i, (r, place)) in dol.iter().enumerate() {
        set(p_dol + 12 * i, &[r[0], r[1], if *place { jump(r[0], base + r[2]) } else { r[2] }]);
    }
    for (i, r) in later.iter().enumerate() {
        set(p_rel + 24 * i, &[r[0], r[1], r[2], r[3], r[5], jump(r[3], base + r[4])]);
    }
    let there = |p: usize| base + p as u32;
    for (i, a, step, b) in numbers {
        set(p_mods + 16 * i, &[there(a), step as u32, there(b), 1]);
    }
    let (lib, r) = (base + code as u32, |k: &str| root + int(&l[k]));
    let head = [
        0x4D535342,
        0x4C4F4144,
        int(&l["interface"]),
        base,
        total as u32,
        0,
        ZZZZ_SIZE + bin.len() as u32,
        0,
        0,
        0,
        n as u32,
        active,
        lib + int(&l["install"]),
        lib + int(&l["link"]),
        r("poke"),
        r("quiet"),
        there(p_dol),
        there(p_rel),
        there(p_font),
        there(p_text),
        there(p_mods),
    ];
    set(size, &head);
    let at = there(p_menu);
    for p in places.chunks(8) {
        let (kind, o_, value) = (u32be(p, 0) >> 28, p_menu + (u32be(p, 0) & 0xFFFFFFF) as usize, u32be(p, 4));
        if kind == 3 {
            let new = u32be(&o.0, o_) & 0xFC000003 | value.wrapping_sub(there(o_)) & 0x3FFFFFC;
            o.put32(o_, new as usize);
            continue;
        }
        let a = at + value;
        match kind {
            0 => o.put32(o_, a as usize),
            1 => o.0[o_..o_ + 2].copy_from_slice(&(a as u16).to_be_bytes()),
            _ => o.0[o_..o_ + 2].copy_from_slice(&((a.wrapping_add(0x8000) >> 16) as u16).to_be_bytes()),
        }
    }
    // for the random team: a jump to the loader's page.c, its table, what it keeps; then the rules
    let page = there(code + int(&l["page_entry"]) as usize);
    for (i, w) in [jump(there(p_behind), page), there(tab), there(state), rules.len() as u32].into_iter().enumerate() {
        o.put32(p_behind + 4 * i, w as usize);
    }
    for (i, r) in rules.iter().enumerate() {
        o.put32(p_behind + 16 + 4 * i, there(*r) as usize);
    }
    // the number of the page is the 4th byte of the loader's state, see `State` in page.c
    let square = yoshi.map_or(picks::Square { page: 254, cell: 0, shown: there(state) + 3 }, |(page, cell)| picks::Square { page, cell, shown: there(state) + 3 });
    let (words, sites) = picks::made(there(p_picks), &square, disc)?;
    words.iter().enumerate().for_each(|(i, w)| o.put32(p_picks + 4 * i, *w as usize));
    let sum = o.0.chunks(4).fold(0u32, |x, w| x.rotate_left(5).wrapping_add(u32be(w, 0)));
    o.put32(size + 0x14, sum as usize);
    let main = int(&l["main"]);
    if word(TEXTS.0) != TEXTS.1 {
        return input("The game on this disc image is not the expected one.");
    }
    let mut lines = vec![
        format!("<memory offset=\"0x80000034\" value=\"{base:08X}\"/>"),
        format!("<memory offset=\"0x{base:08X}\" value=\"{}\"/>", hex(&o.0).to_uppercase()),
        format!("<memory offset=\"0x{main:08X}\" value=\"{:08X}\" original=\"{:08X}\"/>", jump(main, r("entry")), word(main)),
    ];
    let texts = (TEXTS.0, TEXTS.1, jump(TEXTS.0, at + start) | 1);
    lines.extend(sites.iter().chain([&texts]).map(|p| format!("<memory offset=\"0x{:08X}\" value=\"{:08X}\" original=\"{:08X}\"/>", p.0, p.2, p.1)));
    Ok(lines)
}
/// Here the game draws the texts of a layer: address, original instruction. `loader/menu` stands in between.
const TEXTS: (u32, u32) = (0x8003568C, 0x4BFDB8A1);
/// The code of the page "Mods", the places in it that depend on its address, and where it starts.
fn settings() -> (Vec<u8>, Vec<u8>, u32) {
    let v: Value = serde_json::from_str(include_str!("../data/menu.json")).expect("the page Mods");
    (b64(&v["code"]), b64(&v["places"]), v["start"].as_u64().unwrap() as u32)
}
/// Where the game draws the players in a match, after the stadium and before the ball and its markers.
const PLAYERS: u32 = 0x8001EED8;
/// A task for the memory card that the game never starts: room for our own code.
const SPARE: u32 = 0x8003AECC;
/// The drop spot of a fly ball lies 6 cm above the ground, so tall grass hides it. This code draws the two markers (2 and 3 of the ball's
/// models) once more, before the players, seen through a camera matrix times 0.94: that leaves the picture as it is, but brings the depth
/// 6 % nearer, in front of the grass. No depth is written, so the players stand in front of the marker. Only in Mario Stadium's place.
///
/// ```text
/// save r27-r31; if (settings.stadium == 0 && (t = models.tables[1])) {
///     for (i = 0; i < 12; i++) m[i] = camera[i] * 0.94;
///     GXSetZMode(1, LEQUAL, 0); GXSetCullMode(BACK); GXSetBlendMode(BLEND, SRCALPHA, INVSRCALPHA, CLEAR);
///     for (e = &t->entries[2]; e < &t->entries[4]; e++) if (e->actor && e->applyControl) drawActorObjectEntry(e, m);
/// } restore; goto drawCharacterActors;
/// ```
#[rustfmt::skip]
const MARKER: [u32; 59] = [
    0x9421FF90, 0x7C0802A6, 0x90010074, 0xBF61005C, 0x7C7B1B78, 0x7C9C2378, 0x7CBD2B78, 0x3C60800F,
    0x88038705, 0x28000000, 0x408200A0, 0x3C608037, 0x83C3E5AC, 0x281E0000, 0x41820090, 0x3800000C,
    0x7C0903A6, 0x387DFFFC, 0x3881000C, 0x3CA08004, 0xC025AFB4, 0xC4030004, 0xEC000072, 0xD4040004,
    0x4200FFF4, 0x38600001, 0x38800003, 0x38A00000, 0x48054961, 0x38600002, 0x48051A29, 0x38600001,
    0x38800004, 0x38A00005, 0x38C00000, 0x48054899, 0x3BFE0154, 0x3BC00002, 0x801F0000, 0x28000000,
    0x4182001C, 0x881F006C, 0x28000000, 0x41820010, 0x7FE3FB78, 0x38810010, 0x48082B11, 0x3BFF0090,
    0x37DEFFFF, 0x4082FFD4, 0x7F63DB78, 0x7F84E378, 0x7FA5EB78, 0xBB61005C, 0x80010074, 0x7C0803A6,
    0x38210070, 0x4BFE3128, 0x3F70A3D7,
];
/// The lines that put this code into memory. With pages, not the game's stadium counts but the number of the chosen one, see `pages.s`.
fn marker(disc: &Disc, page: Option<u32>) -> [String; 2] {
    let mut code = MARKER;
    if let Some(n) = page {
        (code[8], code[9]) = (0x88038753, 0x28000000 | n);
    }
    let call = 0x48000001 | (SPARE - PLAYERS);
    [memory(disc, SPARE, &code.map(u32::to_be_bytes).concat()), memory(disc, PLAYERS, &call.to_be_bytes())]
}
/// A line that changes the game's program. Only if the place holds what it should.
pub fn memory(disc: &Disc, at: u32, new: &[u8]) -> String {
    let old = &disc.dol[disc.place(at)..][..new.len()];
    format!("<memory offset=\"0x{at:08X}\" value=\"{}\" original=\"{}\"/>", hex(new).to_uppercase(), hex(old).to_uppercase())
}
/// The music of Mario Stadium, day and night.
const MUSIC: &str = "/snd/my_snd_h/mario_01_h.adp";
/// The mod for characters, for stadiums, or for both.
pub fn assemble(rows: &[Row], bin: &[u8], menu: Option<&Entry>, disc: &Disc, parks: Option<&Parks>) -> Res<Mod> {
    let mut names: Vec<&str> = rows.iter().map(|r| &r.name[..]).collect();
    let mut lines = vec![];
    if let Some(Parks::Instead(p)) = parks {
        let text = |e: &Entry| e.map(|w| format!("{w:08X}")).concat();
        names.push(p.name);
        lines.push(format!("<!-- props.bin SHA-256 {} -->\n<file disc=\"/ZZZZ.dat\" external=\"props.bin\" offset=\"{}\" resize=\"false\"/>", sha(&p.props), PROPS[2]));
        lines.push(format!("<memory offset=\"0x{PARK:08X}\" value=\"{}\" original=\"{}\"/>", text(&p.file), text(&disc.words(PARK))));
        if p.tall_grass {
            lines.extend(marker(disc, None));
        }
        if let Some(m) = &p.music {
            lines.push(format!("<!-- music.adp SHA-256 {} -->\n<file disc=\"{MUSIC}\" external=\"music.adp\" resize=\"true\"/>", sha(m)));
        }
    }
    if let Some(Parks::Pages(p)) = parks {
        names.extend(p.stadiums.iter().map(|s| s.name));
        lines.extend(p.lines(disc));
        if let Some(n) = p.tall_grass() {
            lines.extend(marker(disc, Some(n)));
        }
        if let Some(m) = &p.music {
            // behind the game's own music
            lines.push(format!("<!-- music.adp SHA-256 {} -->\n<file disc=\"{MUSIC}\" external=\"music.adp\" offset=\"{}\" resize=\"true\"/>", sha(m), crate::music::SIZE));
        }
    }
    if !rows.is_empty() {
        lines.extend(loader(rows, bin, menu, disc)?);
    }
    let xml = format!(
        "<wiidisc version=\"1\">\n<!-- {}. custom.bin SHA-256 {}: two players with different characters do not pass Rio's NetPlay check. -->\n<id game=\"GYQE01\"/>\n<options><section name=\"Custom characters\"><option name=\"Custom characters\" default=\"1\"><choice name=\"On\"><patch id=\"customs\"/></choice></option></section></options>\n<patch id=\"customs\">\n<file disc=\"/ZZZZ.dat\" external=\"custom.bin\" offset=\"{ZZZZ_SIZE}\" resize=\"true\"/>\n{}\n</patch>\n</wiidisc>\n",
        names.join(", "),
        sha(bin),
        lines.join("\n")
    );
    let code = match_code(xml.as_bytes());
    Ok(Mod { xml, code })
}
pub fn match_code(xml: &[u8]) -> String {
    sha(xml)[..8].to_uppercase()
}
/// The file that Rio lists as a game.
pub fn descriptor(iso: &str, names: &[String]) -> String {
    let v = json!({
        "type": "dolphin-game-mod-descriptor", "version": 1, "base-file": iso, "display-name": "Mario Superstar Baseball", "maker": format!("with {}", names.join(", ")),
        "riivolution": {"patches": [{"xml": format!("{FOLDER}/customs.xml"), "options": [{"section-name": "Custom characters", "option-name": "Custom characters", "choice": 1}]}]},
    });
    format!("{v:#}\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_marker_code_calls_the_right_places() {
        // every branch out of it: depth, sides, blending, drawing, and at the end the players
        let out: Vec<u32> = (0u32..).zip(MARKER).filter(|(_, w)| w >> 26 == 18).map(|(i, w)| (SPARE + 4 * i).wrapping_add((((w & 0x3FFFFFC) << 6) as i32 >> 6) as u32)).collect();
        assert_eq!(out, [0x8008F89C, 0x8008C96C, 0x8008F7F0, 0x800BDA94, 0x8001E0D8]);
        assert_eq!(f32::from_bits(MARKER[MARKER.len() - 1]), 0.94);
    }
    /// The page "Mods" writes 50 when chemistry for duplicates and variants is switched off, so all of them must have it. The colours of the Miis are
    /// no variants of each other: they have numbers of their own, the same both ways, and only a Mii with himself is neutral.
    #[test]
    fn variants_are_neutral_at_first() {
        let all: Value = serde_json::from_str(include_str!("../data/character_numbers.json")).unwrap();
        let all = all["characters"].as_object().unwrap();
        let family = |k: &str| ["kritter", "yoshi"].into_iter().find(|f| k.ends_with(f));
        let mut pairs = 0;
        for (a, x) in all {
            let c = &x["numbers"]["chemistry"];
            for (b, y) in all.iter().filter(|(b, _)| *b == a || family(a).is_some() && family(a) == family(b)) {
                let v = c.get(y["name"].as_str().unwrap()).or(c.get("himself").filter(|_| a == b)).and_then(|v| v.as_u64());
                assert!(v == Some(50) || v.is_none() && a == b, "{a} with {b}: {v:?}");
                pairs += 1;
            }
            // with the game's Yoshi as he is with himself
            assert!(family(a) != Some("yoshi") || c.get("stock characters").is_some() && c.get("Yoshi").is_none(), "{a}");
        }
        assert_eq!(pairs, 29 + 4 * 3 + 5 * 4);
        let miis: Vec<_> = all.iter().filter(|(k, _)| k.ends_with("_mii")).map(|(_, x)| (x["name"].as_str().unwrap(), &x["numbers"]["chemistry"])).collect();
        for (a, x) in &miis {
            assert_eq!(x["himself"], 50, "{a}");
            for (b, y) in miis.iter().filter(|(b, _)| a != b) {
                assert!(x[*b] == y[*a] && x[*b].as_u64().is_some_and(|v| (20..90).contains(&v)), "{a} with {b}");
            }
        }
        assert_eq!((miis.len(), &miis[0].1["Purple Mii"], &miis[2].1["Purple Mii"]), (12, &json!(34), &json!(73)));
    }
    /// `new_friends` in loader/menu writes 99 or 50 for a character with himself (165 + his number) and with everybody who has the same number at
    /// 24. So a Mii's numbers with the other colours are out of its reach.
    #[test]
    fn the_switch_for_variants_leaves_the_colours_of_the_miis_alone() {
        let all: Value = serde_json::from_str(include_str!("../data/character_numbers.json")).unwrap();
        let mut numbers = all["characters"]["yellow_mii"].clone();
        (numbers["numbers"]["throws"], numbers["numbers"]["bats"]) = (json!("right"), json!("left"));
        let mut row =
            Row { name: "Yellow Mii".into(), base: 0, numbers, art: vec![], files: vec![], hands: vec![], group: (3, 1), kin: 0, variant: false, hitbox: true, voices: None };
        let names = ["Red Mii", "Yellow Mii", "Purple Mii"];
        let d = definition(&row, 0, 0, 0, &names, &[50; 54]).unwrap();
        assert_eq!((d.len(), d[5], d[24], &d[166..169]), (208, 3, 0, &[37, 50, 73][..]));
        row.kin = 3;
        assert_eq!(definition(&row, 0, 0, 0, &names, &[50; 54]).unwrap()[24], 3);
    }
}
