//! The moving things of Super Sluggers' stadiums that get in the way: Freezies, manholes and so on. A stadium with hazards gets a file of its
//! own for them: the code, the pictures, and the models. The code is in `loader/hazards`, and knows the models by their order here.
use crate::bytes::*;
use crate::fail::*;
use crate::num::{PI, cos, sin};
use crate::park::{self, Object, Tri};
use crate::sluggers;
use crate::sounds::{Archive, Wave};
use crate::stadium::Stadium;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::collections::BTreeSet;

/// The folder of Super Sluggers with these things.
const THINGS: usize = 137;
enum Model {
    /// A file of that folder.
    File(usize),
    /// The same, but every object in it is a model of its own.
    Pieces(usize, usize),
    /// A column of water, 1 m high. Super Sluggers draws it with particles.
    Water,
}
use Model::*;
/// The number that the code has for the kind of stadium, and its models.
fn models(s: &Stadium, night: bool) -> Option<(usize, Vec<Model>)> {
    match s.id {
        "peach-ice-garden" if night => Some((1, vec![File(97), Pieces(99, 14), File(98), File(100)])),
        "peach-ice-garden" => Some((1, vec![File(97), Pieces(99, 14)])),
        "wario-city" => Some((2, vec![File(66), File(70), File(71), Water, File(67), File(72)])),
        _ => None,
    }
}
pub fn has(s: &Stadium) -> bool {
    models(s, false).is_some()
}

/// The sounds, in the order of their numbers in the code.
const SOUNDS: [&str; 7] = ["stpc_bnd_freez", "stpc_br_freez", "stpc_ring", "stpc_switch", "stwa_water", "stwa_manhall_hit", "stwa_ball_accel"];
pub fn sounds(a: &Archive) -> Res<Vec<Wave>> {
    SOUNDS.iter().map(|n| a.find(n)).collect()
}

/// The picture of the water: that of the ponds in Super Sluggers' adventure.
const POND: (usize, usize) = (127, 24);
fn water(disc: &sluggers::Disc) -> Res<(Vec<Object>, Vec<u8>)> {
    let (mut objects, textures) = park::read(&disc.file(POND.0, POND.1)?, false)?;
    objects.truncate(1);
    let Some(part) = objects.first_mut().and_then(|o| o.parts.first().cloned()) else { return fault("the water has no picture") };
    const SIDES: usize = 16;
    let mut o = Object { parts: vec![], points: vec![], colour_format: 3, colours: vec![[0xBD, 0xFB], [0xFF, 0xFE]], coords: vec![vec![]] };
    for i in 0..=SIDES {
        let a = 2.0 * PI * (i % SIDES) as f64 / SIDES as f64;
        for (k, (r, y)) in [(2.5, 0.0), (2.9, -1.0)].into_iter().enumerate() {
            o.points.push([r * sin(a), y, r * cos(a)]);
            o.coords[0].push([3.0 * i as f64 / SIDES as f64, 1.5 * k as f64]);
        }
    }
    let corner = |p: usize| {
        let mut c = [0; 10];
        (c[0], c[1], c[2]) = (p as u32, p as u32 % 2, p as u32);
        c
    };
    let tris: Vec<Tri> = (0..SIDES).flat_map(|i| [[2 * i, 2 * i + 1, 2 * i + 2], [2 * i + 2, 2 * i + 1, 2 * i + 3]].map(|t| t.map(corner))).collect();
    // both sides, mixed by alpha, and no depth: one looks into it
    let mut p = part;
    (p.mode, p.shadow, p.tris) = (0x75, false, tris);
    p.ops.truncate(1);
    p.masks.truncate(1);
    p.tex.truncate(1);
    o.parts.push(p);
    Ok((vec![o], textures))
}

/// The code with its list of places, and in front of it: where it starts, how many places, the kind of stadium and the number of models, its size.
fn code(kind: usize, models: usize) -> Vec<u8> {
    let made: Value = serde_json::from_str(include_str!("../data/hazards.json")).expect("the code of the hazards");
    let part = |k: &str| STANDARD.decode(made[k].as_str().unwrap()).unwrap();
    let (places, code) = (part("places"), part("code"));
    let mut o = Out::default();
    o.w(made["start"].as_u64().unwrap() as usize).w(places.len() / 8).w(kind << 16 | models).w(code.len());
    o.bytes(&places);
    assert_eq!(o.len() % 32, 0, "the code starts at a multiple of 32");
    o.bytes(&code);
    o.0
}
/// The file with the hazards of a stadium. None: it has none.
pub fn file(s: &Stadium, night: bool, disc: &sluggers::Disc) -> Res<Option<Vec<u8>>> {
    let Some((kind, list)) = models(s, night) else { return Ok(None) };
    let mut all: Option<(Vec<Object>, Vec<u8>)> = None;
    let mut ends = vec![];
    for m in &list {
        let one = match m {
            File(n) | Pieces(n, _) => park::read(&disc.file(THINGS, *n)?, false)?,
            Water => water(disc)?,
        };
        let sum = match all {
            None => one,
            Some(all) => park::join(all, one)?,
        };
        let end = sum.0.len();
        match m {
            Pieces(_, n) if end != ends.last().unwrap_or(&0) + n => return fault("something breaks into another number of pieces"),
            Pieces(_, n) => ends.extend(end - n + 1..=end),
            _ => ends.push(end),
        }
        all = Some(sum);
    }
    let (objects, textures) = all.unwrap();
    let used: BTreeSet<usize> = objects.iter().flat_map(|o| &o.parts).flat_map(|p| p.pictures()).collect();
    let mut parts = vec![code(kind | (night as usize) << 8, ends.len()), park::textures(&textures, &used)?];
    let mut from = 0;
    for (i, end) in ends.into_iter().enumerate() {
        let mut made = vec![];
        for o in &objects[from..end] {
            made.extend(park::convert(o, &o.parts.iter().map(|p| (p, p.tris.clone())).collect::<Vec<_>>(), 200)?);
        }
        let bones: Vec<_> = made.iter().enumerate().map(|(i, m)| (i, m.shadow, m.place)).collect();
        let items: Vec<_> = made.iter().enumerate().map(|(k, m)| (format!("h{i}p{k}"), &m.data[..])).collect();
        parts.extend([park::actor(&bones, "hazard.gpc"), park::geometry(&items)]);
        from = end;
    }
    let mut o = Out::default();
    o.zeros(align(4 * parts.len(), 32));
    for (i, p) in parts.iter().enumerate() {
        let from = o.bytes(p);
        o.put32(4 * i, from);
        o.align(32);
    }
    Ok(Some(o.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_code_fits_to_the_loader() {
        let b = code(2, 6);
        let (start, places, kind, size) = (at(&b, 0), at(&b, 4), at(&b, 8), at(&b, 12));
        let from = 16 + 8 * places;
        assert_eq!((from % 32, size % 32, b.len(), kind), (0, 0, from + size, 2 << 16 | 6));
        assert!(start < size && start % 4 == 0);
        for p in b[16..from].chunks(8) {
            let (kind, place, value) = (at(p, 0) >> 28, at(p, 0) & 0xFFF_FFFF, at(p, 4));
            // three kinds of addresses inside the code, and branches to the game
            assert!(place < size && kind <= 3 && if kind == 3 { (0x8000_3100..0x80B0_0000).contains(&value) } else { value <= size }, "{kind} {place:#x} {value:#x}");
            if kind == 3 {
                assert_eq!(b[from + place] >> 2, 18, "a branch");
            }
        }
    }
    #[test]
    fn only_some_stadiums_have_hazards() {
        let with: Vec<&str> = crate::stadium::ALL.iter().filter(|s| has(s)).map(|s| s.id).collect();
        assert_eq!(with, ["wario-city", "peach-ice-garden"]);
    }
}
