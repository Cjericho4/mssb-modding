//! Finished files of the characters + the player's disc -> the mod for Rio: custom.bin (files), customs.xml (loader and code), and one
//! .json that Rio lists as a game. The .json names the player's own disc image; customs.xml makes Rio append custom.bin to the game's
//! archive and put the loader into memory, both only while this entry runs. No Gecko codes, no Rio settings.
use crate::baseball::{Disc, Entry, ZZZZ_SIZE};
use crate::bytes::*;
use crate::fail::*;
use crate::sounds;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::HashMap;

pub const FOLDER: &str = "Custom characters (mod files)";
pub const ENTRY: &str = "Mario Superstar Baseball with custom characters.json";
const TOP: u32 = 0x817FDDC0; // the loader ends here, below what the game reads at start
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
    let (mut with_stock, mut with_new, mut most) = ([255u8; 54], [255u8; 20], 100);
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
    o.zeros(10);
    let at = o.len();
    patch.iter().for_each(|(k, v)| {
        o.b(*k as usize).b(*v as usize);
    });
    o.0.resize(at + 80, 0);
    o.bytes(&with_stock);
    o.bytes(&with_new);
    o.zeros(6);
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

/// `menu`: the sound file of the menus with the new voices, if there are any.
pub fn assemble(rows: &[Row], bin: &[u8], menu: Option<&Entry>, disc: &Disc) -> Res<Mod> {
    let n = rows.len();
    let names: Vec<&str> = rows.iter().map(|r| &r.name[..]).collect();
    let l: Value = serde_json::from_str(include_str!("../data/loader.json")).expect("the loader");
    let k = &l["counts"][n - 1];
    let int = |v: &Value| v.as_u64().unwrap() as u32;
    let (mut block, glue, page) = (b64(&k["code"]), b64(&k["glue"]), b64(&l["page"]));
    let own = rows.iter().filter(|r| !r.variant).count();
    for o in k["own"].as_array().unwrap() {
        let o = int(o) as usize;
        block[o + 2..o + 4].copy_from_slice(&(108 + own as u16).to_be_bytes());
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
    let (mut defs, mut art, mut pages) = (vec![], vec![], 0);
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
    let code = block.len() + code;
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
    let sum = o.0.chunks(4).fold(0u32, |x, w| x.rotate_left(5).wrapping_add(u32be(w, 0)));
    o.put32(size + 0x14, sum as usize);
    let main = int(&l["main"]);
    let lines = [
        format!("<memory offset=\"0x80000034\" value=\"{base:08X}\"/>"),
        format!("<memory offset=\"0x{base:08X}\" value=\"{}\"/>", hex(&o.0).to_uppercase()),
        format!("<memory offset=\"0x{main:08X}\" value=\"{:08X}\" original=\"{:08X}\"/>", jump(main, r("entry")), word(main)),
    ];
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
