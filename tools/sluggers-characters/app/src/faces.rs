//! The menu pictures: the head from Super Sluggers' own menu, and the name in the letters of the stock names on the player's disc.
use crate::bytes::*;
use crate::fail::*;
use crate::job::*;
use crate::num::round;
use crate::park;
use crate::pictures::*;
use crate::sluggers::Picture;
use std::collections::{BTreeMap, HashMap};

// ---- heads ----

/// Super Sluggers' file with the heads of all characters, seen from the front: one sheet with 20 to a row, in the order of the characters.
const HEADS: (usize, usize) = (119, 2);
const CELL: [usize; 2] = [49, 52];
/// The sheet stands in the list once for every colour table, from here on. Six characters before the new ones share a table with another.
const FIRST: usize = 79;
const SHARED: usize = 6;

/// His head, from the front.
fn head(job: &Job) -> Res<Picture> {
    if let Some(m) = job.mii()? {
        return Ok(m.icon(CELL[0], CELL[1])); // the sheet has none for them: Super Sluggers draws them too
    }
    let missing = || Fail::Fault("the heads in Super Sluggers' menu are at another place than expected".into());
    let c = job.folder.checked_sub(18 + SHARED).ok_or_else(missing)?;
    let b = job.sluggers.file(HEADS.0, HEADS.1)?;
    let list = b.get(..4).and_then(|_| b.get(at(&b, 0)..)).filter(|l| l.len() > 32 && park::Picture::count(l) > FIRST + c).ok_or_else(missing)?;
    let sheet = park::Picture::read(list, FIRST + c).pixels(list)?;
    let n = c + SHARED;
    let (x, y) = (n % 20 * CELL[0], n / 20 * CELL[1]);
    if (sheet.w, sheet.h) != (1024, 256) || y + CELL[1] > sheet.h {
        return Err(missing());
    }
    let mut px: Vec<[u8; 4]> = (y..y + CELL[1]).flat_map(|y| sheet.px[y * sheet.w + x..][..CELL[0]].iter().copied()).collect();
    // Funky Kong's has a faint line along the whole upper and left edge, which was forgotten in Super Sluggers. No head reaches these edges.
    for (i, p) in px.iter_mut().enumerate() {
        if i < CELL[0] || i % CELL[0] == 0 {
            *p = [0; 4];
        }
    }
    Ok(Picture { w: CELL[0], h: CELL[1], px })
}
/// In the middle of a clear picture of this size.
fn framed(p: &Picture, w: usize, h: usize) -> Picture {
    let mut out = Picture::new(w, h);
    let (x, y) = ((w - p.w) / 2, (h - p.h) / 2);
    for (i, row) in p.px.chunks(p.w).enumerate() {
        out.px[(y + i) * w + x..][..p.w].copy_from_slice(row);
    }
    out
}

// ---- names ----

const NAMES: &str = "Mario|Luigi|Donkey Kong|Diddy Kong|Peach|Daisy|Yoshi|Baby Mario|Baby Luigi|Bowser|Wario|Waluigi|Koopa Troopa|Toad|Boo|Toadette|Shy Guy|Birdo|Monty Mole|Bowser Jr.|Koopa Paratroopa|Blue Pianta|Red Pianta|Yellow Pianta|Blue Noki|Red Noki|Green Noki|Hammer Bro|Toadsworth|Blue Toad|Yellow Toad|Green Toad|Purple Toad|Magikoopa|Red Magikoopa|Green Magikoopa|Yellow Magikoopa|King Boo|Petey Piranha|Dixie Kong|Goomba|Paragoomba|Red Koopa Troopa|Green Koopa Paratroopa|Blue Shy Guy|Yellow Shy Guy|Green Shy Guy|Black Shy Guy|Dry Bones|Green Dry Bones|Red Dry Bones|Blue Dry Bones|Fire Bro|Boomerang Bro";
const WIDE: usize = 111;
const HIGH: usize = 18;
/// Rows of 16 steps of brightness.
type Ink = Vec<Vec<u8>>;

struct Record {
    pixels: usize,
    table: usize,
    w: usize,
    h: usize,
}
fn record(b: &[u8], i: usize) -> Record {
    let t = at(b, 0);
    let r = t + 4 + i * 32;
    Record { pixels: t + at(b, r), table: t + at(b, r + 4), h: u16be(b, r + 8) as usize, w: u16be(b, r + 10) as usize }
}
fn read_name(b: &[u8], c: usize) -> Ink {
    let r = record(b, if c < 29 { c } else { c + 28 });
    let mut g = vec![vec![0; r.w]; r.h];
    let mut o = r.pixels * 2;
    for (by, bx) in (0..r.h).step_by(8).flat_map(|y| (0..r.w).step_by(8).map(move |x| (y, x))) {
        for (y, x) in (by..by + 8).flat_map(|y| (bx..bx + 8).map(move |x| (y, x))) {
            let v = if o.is_multiple_of(2) { b[o / 2] >> 4 } else { b[o / 2] & 15 };
            o += 1;
            if x < r.w && y < r.h {
                g[y][x] = v;
            }
        }
    }
    g
}
fn usual(c: char) -> f64 {
    match c {
        'i' | 'l' | '.' | 'I' => 3.0,
        'j' => 5.0,
        'r' | 't' => 7.0,
        's' => 8.0,
        'M' | 'w' => 13.0,
        'W' | 'm' => 14.0,
        _ => 9.0,
    }
}
/// Splits a word's columns into its letters: cut where there is least ink, near the usual widths.
fn cuts(ink: &[u32], word: &str) -> Option<Vec<(usize, usize)>> {
    let w = ink.len();
    let letters: Vec<char> = word.chars().collect();
    let k = w as f64 / (letters.iter().map(|c| usual(*c) + 1.0).sum::<f64>() - 1.0);
    type Way = (f64, Option<(usize, usize)>);
    // insertion order matters for equal costs, so a list instead of a map
    let mut best: Vec<Vec<(usize, Way)>> = vec![vec![(0, (0.0, None))]];
    for (n, c) in letters.iter().enumerate() {
        let want = usual(*c) * k;
        let mut next: Vec<(usize, Way)> = vec![];
        for (a, (cost, _)) in best.last().unwrap() {
            for z in a + 2..=w.min(a + (want * 1.6) as usize + 4) {
                if n == letters.len() - 1 && z != w {
                    continue;
                }
                let d = (z - a) as f64 - want;
                let c = cost + d * d * 0.35 + if z == w { 0.0 } else { ink[z] as f64 };
                let to = if z == w { z } else { z + 1 };
                match next.iter_mut().find(|x| x.0 == to) {
                    Some(x) if c < x.1.0 => x.1 = (c, Some((*a, z))),
                    Some(_) => {}
                    None => next.push((to, (c, Some((*a, z))))),
                }
            }
        }
        best.push(next);
    }
    let mut out = vec![];
    let mut b = w;
    for l in best[1..].iter().rev() {
        let cut = l.iter().find(|x| x.0 == b)?.1.1?;
        out.push(cut);
        b = cut.0;
    }
    out.reverse();
    Some(out)
}
/// The best copy of each letter: from names of full size only, the one with the cleanest edges.
fn letters(b: &[u8]) -> HashMap<char, Ink> {
    let mut found: BTreeMap<char, (f64, Ink)> = BTreeMap::new();
    for (c, name) in NAMES.split('|').enumerate() {
        let g = read_name(b, c);
        let ink: Vec<u32> = (0..WIDE).map(|x| g.iter().map(|r| r[x] as u32).sum()).collect();
        let first = ink.iter().position(|x| *x > 0).unwrap();
        let last = ink.iter().rposition(|x| *x > 0).unwrap();
        let words: Vec<&str> = name.split(' ').collect();
        let need: f64 = words.iter().flat_map(|w| w.chars()).map(|c| usual(c) + 1.0).sum();
        if ((last - first + 1) as f64) < need * 0.93 {
            continue; // squeezed names have thinner letters
        }
        let mut gaps: Vec<(usize, usize, usize)> = vec![];
        let mut x = first;
        while x <= last {
            if ink[x] == 0 {
                let e = (x..).find(|e| ink[*e] > 0).unwrap();
                gaps.push((e - x, x, e));
                x = e;
            }
            x += 1;
        }
        gaps.sort_by(|a, b| b.cmp(a));
        gaps.truncate(words.len() - 1);
        gaps.sort_by_key(|g| g.1);
        let mut from = first;
        for (n, word) in words.iter().enumerate() {
            let to = gaps.get(n).map_or(last + 1, |g| g.1);
            for (ch, (p, q)) in word.chars().zip(cuts(&ink[from..to], word).unwrap_or_default()) {
                let side = |x: Option<usize>| x.and_then(|x| ink.get(x)).copied().unwrap_or(0) as f64;
                let edge = side((from + p).checked_sub(1)) + side(Some(from + q)) + ((q - p) as f64 - usual(ch)).abs() * 2.0;
                if found.get(&ch).is_none_or(|f| edge < f.0) {
                    found.insert(ch, (edge, g.iter().map(|r| r[from + p..from + q].to_vec()).collect()));
                }
            }
            from = gaps.get(n).map_or(0, |g| g.2);
        }
    }
    let mut out: HashMap<char, Ink> = found.into_iter().map(|(k, v)| (k, v.1)).collect();
    out.insert(
        '-',
        (0..HIGH)
            .map(|y| {
                vec![
                    if y == 8 || y == 9 {
                        15
                    } else if y == 7 || y == 10 {
                        7
                    } else {
                        0
                    };
                    5
                ]
            })
            .collect(),
    ); // no stock name has one
    if let Some(g) = out.get(&'G').filter(|_| !out.contains_key(&'O')) {
        // nor this one: the left half of a G, and the same mirrored
        let half = g[0].len().div_ceil(2);
        let round = g.iter().map(|r| r[..half].iter().chain(r[..g[0].len() - half].iter().rev()).copied().collect()).collect();
        out.insert('O', round);
    }
    out
}
fn write_name(name: &str, font: &HashMap<char, Ink>) -> Res<Ink> {
    let mut g: Ink = vec![vec![]; HIGH];
    for (i, c) in name.chars().enumerate() {
        if c == ' ' {
            g.iter_mut().for_each(|r| r.extend([0; 5]));
            continue;
        }
        let l = font.get(&c).ok_or(Fail::Fault(format!("no letter \"{c}\" in the stock names")))?;
        for (r, l) in g.iter_mut().zip(l) {
            r.extend(l);
            if i + 1 < name.chars().count() {
                r.push(0);
            }
        }
    }
    let w = g[0].len();
    if w > WIDE {
        // too long: squeezed, as the game does with its longest names
        let flat: Vec<u8> = g.iter().flatten().map(|v| v * 17).collect();
        return Ok(resize8(&flat, w, (WIDE, HIGH), Kind::Box).chunks(WIDE).map(|r| r.iter().map(|v| round(*v as f64 / 17.0) as u8).collect()).collect());
    }
    let a = (WIDE - w) / 2;
    Ok(g.into_iter().map(|r| [vec![0; a], r, vec![0; WIDE - w - a]].concat()).collect())
}
/// Two pixels per byte, in tiles of 8 x 8.
fn packed(g: &Ink) -> Vec<u8> {
    let v = |x: usize, y: usize| g.get(y).and_then(|r| r.get(x)).copied().unwrap_or(0);
    let mut out = vec![];
    for (by, bx) in (0..24).step_by(8).flat_map(|y| (0..112).step_by(8).map(move |x| (y, x))) {
        for (y, x) in (by..by + 8).flat_map(|y| (bx..bx + 8).step_by(2).map(move |x| (y, x))) {
            out.push(v(x, y) << 4 | v(x + 1, y));
        }
    }
    out
}

/// Head, name and face in one file, in the form of the game's own menu pictures.
pub fn art(job: &Job) -> Res<Vec<u8>> {
    let head = head(job)?;
    let (head, face) = (framed(&head, 52, 60), framed(&resize_rgba(&head, 47, 50), 50, 50));
    let b = job.baseball.menu()?;
    let name = write_name(job.c["name"].as_str().unwrap(), &letters(&b))?;
    let r = record(&b, 2);
    let (a1, p1) = with_table(&head);
    let (a2, p2) = with_table(&face);
    let list: [(Vec<u8>, &[u8], usize, usize, usize, usize, usize); 3] =
        [(a1, &p1, 60, 52, 9, 256, 2), (packed(&name), &b[r.table..r.table + 32], HIGH, WIDE, 8, 16, 0), (a2, &p2, 50, 50, 9, 256, 2)];
    let mut o = Out::default();
    o.h(3).h(0).zeros(96);
    for (i, (pixels, table, h, w, kind, colours, table_kind)) in list.into_iter().enumerate() {
        o.align(32);
        let t = o.bytes(table);
        o.align(32);
        let p = o.bytes(&pixels);
        let mut n = Out::default();
        n.w(p).w(t).h(h).h(w).b(0).b(0).b(1).b(1).f(0.0).b(0).b(0).b(0).b(kind).h(colours).b(table_kind).b(0).w(0);
        o.put(4 + 32 * i, &n.0);
    }
    Ok(o.0)
}
