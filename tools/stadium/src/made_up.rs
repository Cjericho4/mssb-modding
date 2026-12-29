//! A small invented park and disc for tests that run without the game. Nothing here comes from the game.
use crate::{
    parkfile::{f32_of, normal},
    wallcheck::sha256,
    walls::Wall,
};
use mssb_clone_core::lzss;
use serde_json::json;

const TOP: f64 = 4.0;
const SHELF: f64 = 1.0;
/// Left foul corner, left pole, left-center, right-center, right pole, right foul corner.
const LINE: [[f64; 2]; 6] = [
    [-60.0, 48.0],
    [-56.0, 56.0],
    [-30.0, 88.0],
    [30.0, 88.0],
    [56.0, 56.0],
    [60.0, 48.0],
];

/// The same place, farther from home by some units.
fn out(p: [f64; 2], by: f64) -> [f64; 2] {
    let k = 1.0 + by / (p[0] * p[0] + p[1] * p[1]).sqrt();
    [p[0] * k, p[1] * k]
}
fn at(p: [f64; 2], h: f64) -> [f64; 3] {
    [f32_of(p[0]), -h, f32_of(p[1])]
}
/// Four corners as two triangles that face `toward`.
fn quad(c: [[f64; 3]; 4], toward: [f64; 3]) -> [[[f64; 3]; 3]; 2] {
    [[c[0], c[1], c[2]], [c[0], c[2], c[3]]].map(|[p, q, r]| {
        let n = normal([p, q, r]);
        if n[0] * toward[0] + n[1] * toward[1] + n[2] * toward[2] > 0.0 {
            [p, q, r]
        } else {
            [p, r, q]
        }
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ground,
    Face,
    Cap,
    Behind,
}

/// Triangles between two places on the wall, by part, with the surface type.
fn stretch(a: [f64; 2], b: [f64; 2]) -> Vec<(Part, u16, [[f64; 3]; 3])> {
    let up = [0.0, -1.0, 0.0];
    let home = [-(a[0] + b[0]), 0.0, -(a[1] + b[1])];
    let (dirt, inner, back, far) = (-5.0, -30.0, 0.6, 30.0);
    let mut parts = Vec::new();
    let mut add =
        |part, kind, quad: [[[f64; 3]; 3]; 2]| parts.extend(quad.map(|t| (part, kind, t)));
    let level = |from: f64, to: f64, h: f64| {
        [
            at(out(a, from), h),
            at(out(b, from), h),
            at(out(b, to), h),
            at(out(a, to), h),
        ]
    };
    let upright = |by: f64, low: f64, high: f64| {
        [
            at(out(a, by), low),
            at(out(b, by), low),
            at(out(b, by), high),
            at(out(a, by), high),
        ]
    };
    add(Part::Ground, 1, quad(level(inner, dirt, 0.0), up));
    add(Part::Ground, 6, quad(level(dirt, 0.0, 0.0), up));
    add(Part::Face, 2, quad(upright(0.0, 0.0, TOP), home));
    add(Part::Cap, 3, quad(level(0.0, back, TOP), up));
    add(
        Part::Behind,
        3,
        quad(upright(back, SHELF, TOP), home.map(|c| -c)),
    );
    add(Part::Behind, 3, quad(level(back, far, SHELF), up));
    parts
}

fn words(out: &mut Vec<u8>, values: &[u32]) {
    values.iter().for_each(|v| out.extend(v.to_be_bytes()));
}

/// One group of solid triangles as the file stores it.
fn solid(triangles: &[(u16, [[f64; 3]; 3])]) -> (Vec<u8>, [f64; 6]) {
    let (mut bytes, mut bounds) = (vec![0, 0], [f64::INFINITY; 6]);
    bounds[3..].fill(f64::NEG_INFINITY);
    bytes.extend((triangles.len() as u16).to_be_bytes());
    for (kind, c) in triangles {
        for v in c {
            for k in 0..3 {
                bytes.extend((v[k] as f32).to_be_bytes());
                (bounds[k], bounds[3 + k]) = (bounds[k].min(v[k]), bounds[3 + k].max(v[k]));
            }
            bytes.extend(kind.to_be_bytes());
            bytes.extend([0, 0]);
        }
    }
    bytes.extend([0; 4]);
    (bytes, bounds)
}

/// One drawn group: its corners, and a list of triangles for each texture.
fn drawn(lists: &[(u32, Vec<[[f64; 3]; 3]>)]) -> Vec<u8> {
    let mut places: Vec<[i16; 3]> = Vec::new();
    let mut packed = Vec::new();
    for (texture, triangles) in lists {
        let mut list = vec![0x90];
        list.extend((3 * triangles.len() as u16).to_be_bytes());
        for v in triangles.iter().flatten() {
            let raw = v.map(|c| (c * 128.0).round() as i16);
            let i = places.iter().position(|p| *p == raw).unwrap_or_else(|| {
                places.push(raw);
                places.len() - 1
            });
            list.extend((i as u16).to_be_bytes());
        }
        list.resize(list.len().next_multiple_of(32), 0);
        packed.push((*texture, list));
    }
    let array = 0x60;
    let states = (array + 6 * places.len()).next_multiple_of(16);
    let count = 1 + packed.len();
    let mut first = states + 16 * count;
    let mut out = Vec::new();
    words(&mut out, &[0x40, 0, 0, 0, 0x50, 0, 0]);
    for v in [-120.0f32, 120.0, -30.0, 5.0, -20.0, 140.0] {
        out.extend(v.to_be_bytes());
    }
    out.resize(0x40, 0);
    words(&mut out, &[array as u32]);
    out.extend((places.len() as u16).to_be_bytes());
    out.extend([0x37, 3]);
    out.resize(0x50, 0);
    words(&mut out, &[0, states as u32]);
    out.extend((count as u16).to_be_bytes());
    out.resize(array, 0);
    places
        .iter()
        .flatten()
        .for_each(|c| out.extend(c.to_be_bytes()));
    out.resize(states, 0);
    words(&mut out, &[2 << 24, 3 << 2, 0, 0]);
    for (texture, list) in &packed {
        words(
            &mut out,
            &[1 << 24, *texture, first as u32, list.len() as u32],
        );
        first += list.len();
    }
    packed.iter().for_each(|(_, list)| out.extend(list));
    out
}

/// The unpacked file of a park with one plain wall, 4 high.
pub fn stadium() -> Vec<u8> {
    let (mut ground, mut standing) = (Vec::new(), Vec::new());
    let mut lists = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for (i, w) in LINE.windows(2).enumerate() {
        let foul = if i == 0 || i == 4 { 0x80 } else { 0 };
        for (part, kind, t) in stretch(w[0], w[1]) {
            let group = if part == Part::Ground {
                &mut ground
            } else {
                &mut standing
            };
            group.push((kind | foul, t));
        }
        // The drawn wall also has a corner halfway along center field, where the solid one has none.
        let half = [0, 1].map(|k| (w[0][k] + w[1][k]) / 2.0);
        let pieces = if i == 2 {
            vec![(w[0], half), (half, w[1])]
        } else {
            vec![(w[0], w[1])]
        };
        for (a, b) in pieces {
            for (part, _, t) in stretch(a, b) {
                lists[part as usize].push(t);
            }
        }
    }
    let mut file = vec![0; 0x40];
    let mut header = [0u32; 16];
    let mut section = |i: usize, bytes: &[u8]| {
        file.resize(file.len().next_multiple_of(32), 0);
        header[i] = file.len() as u32;
        file.extend(bytes);
    };
    // Two drawn groups without a place of their own.
    let mut actor = vec![0; 0x20 + 2 * 0x1c];
    actor[6..8].copy_from_slice(&[0, 2]);
    actor[0x20 + 0x1c + 0x14 + 1] = 1;
    section(0, &actor);

    let ((a, box_a), (b, box_b)) = (solid(&ground), solid(&standing));
    let mut collision = Vec::new();
    let body = 8 + 4 * 2 + 24 * 2;
    words(&mut collision, &[2 << 16, 16, body, body + a.len() as u32]);
    box_a
        .iter()
        .chain(&box_b)
        .for_each(|v| collision.extend((*v as f32).to_be_bytes()));
    collision.extend(a);
    collision.extend(b);
    collision.resize(collision.len().next_multiple_of(32), 0);
    section(2, &collision);

    let [floor, face, cap, behind] = lists;
    let models = [
        drawn(&[(1, floor)]),
        drawn(&[(2, face), (3, cap), (4, behind)]),
    ];
    let mut geo = Vec::new();
    let start = 0x40;
    words(&mut geo, &[0, 0, 0, 2, 0x20]);
    geo.resize(0x20, 0);
    words(&mut geo, &[start, 0, start + models[0].len() as u32, 0]);
    geo.resize(start as usize, 0);
    models.iter().for_each(|m| geo.extend(m));
    section(3, &geo);
    // Something that stands for the pictures.
    section(
        5,
        &(0..4096u32)
            .map(|i| ((i * i) >> 5) as u8)
            .collect::<Vec<_>>(),
    );
    file.resize(file.len().next_multiple_of(32), 0);
    for (i, v) in header.iter().enumerate() {
        file[4 * i..4 * i + 4].copy_from_slice(&v.to_be_bytes());
    }
    file
}

/// The same park at night, with other pictures.
pub fn night() -> Vec<u8> {
    let mut file = stadium();
    let at = file.len() - 40;
    file[at..at + 8].copy_from_slice(b"at night");
    file
}

/// What the wall tool knows about the invented park.
pub fn wall() -> Wall {
    let point = |label: &str, run: usize, t: f64, near: f64| json!({"label": label, "at": [run, t], "top": [4, 9], "in": [0, near], "why": {"top": "A made-up limit.", "in": "A made-up reason."}});
    let data = json!({
        "slug": "mario-stadium", "name": "Made-up Park", "stadium": 0, "slot": 0, "sha256": sha256(&stadium()),
        "editable": true, "why": "One plain wall.", "outward": "Nothing is behind it.",
        "line": LINE, "tops": [[TOP, TOP], [TOP, TOP], [TOP, TOP], [TOP, TOP], [TOP, TOP]], "caps": [0.7, 0.7, 0.7, 0.7, 0.7],
        "night": {"slot": 1, "sha256": sha256(&night()), "face": [[1, 2]], "keep": []},
        "face": [[1, 2]], "keep": [], "examples": {"Tall and close": {"about": "", "points": [
            {"point": 0, "top": 7.5, "in": 0}, {"point": 1, "top": 7.5, "in": 1}, {"point": 2, "top": 6, "in": 4}, {"point": 3, "top": 4, "in": 1}]}},
        "points": [point("Left pole", 1, 0.0, 0.0), point("Left-center", 2, 0.0, 6.0), point("Center", 2, 0.5, 6.0),
            point("Right-center", 3, 0.0, 6.0), point("Right pole", 4, 0.0, 0.0)],
    });
    Wall::from_json(data)
}

/// Bytes that pack well, like most files.
fn padded(bytes: &[u8], spare: usize) -> Vec<u8> {
    let packed = lzss::compress_optimal(bytes, 11, 4, 256).unwrap();
    let target = (packed.len() + spare).next_multiple_of(4);
    crate::copy::pack_exact(bytes, target, 0x40b).unwrap().0
}

/// A complete small disc image that holds the park, the way the game stores it.
pub fn disc() -> Vec<u8> {
    let mut zzzz = vec![7; 0x800];
    let entries_of_parks = [stadium(), night()].map(|park| {
        let packed = padded(&park, 400);
        let entry = [
            0x40b,
            0x4000_0000 | park.len() as u32,
            zzzz.len() as u32,
            packed.len() as u32,
        ];
        zzzz.extend(&packed);
        zzzz.resize(zzzz.len().next_multiple_of(0x800), 9);
        entry
    });

    // Three game modules with none, one and three copies of the park's entry.
    let (mut aaaa, mut entries) = (vec![0; 64], Vec::new());
    for copies in [0, 1, 3] {
        let mut module = vec![0; 0x40];
        module[0x0f] = 2;
        module[0x13] = 0x20;
        let mut data = b"made up ".repeat(60);
        for _ in 0..copies {
            for entry in &entries_of_parks {
                words(&mut data, entry);
                data.extend(b"between ");
            }
        }
        module[0x20..0x24].copy_from_slice(&0x41u32.to_be_bytes()); // code comes first
        module[0x27] = 0x10;
        module[0x28..0x2c].copy_from_slice(&0x50u32.to_be_bytes());
        module[0x2c..0x30].copy_from_slice(&(data.len() as u32).to_be_bytes());
        module.resize(0x50, 1);
        module.extend(data);
        let raw = padded(&module, 24);
        entries.push([
            0x40b,
            0x4000_0000 | module.len() as u32,
            aaaa.len() as u32,
            raw.len() as u32,
        ]);
        aaaa.extend(raw);
    }

    // The main program: one data part with the module list and the stadium list.
    let base = 0x800e_8a00u32;
    let mut data = vec![0; 0x7400];
    let mut put = |address: u32, values: &[u32]| {
        let mut bytes = Vec::new();
        words(&mut bytes, values);
        let at = (address - base) as usize;
        data[at..at + bytes.len()].copy_from_slice(&bytes);
    };
    entries
        .iter()
        .enumerate()
        .for_each(|(i, e)| put(0x800e_8aa8 + 16 * i as u32, e));
    put(0x800e_fbe8, &entries_of_parks[0]);
    put(0x800e_fbf8, &entries_of_parks[1]);
    let mut dol = vec![0; 0x100];
    for (at, v) in [(0x1c, 0x100), (0x64, base), (0xac, data.len() as u32)] {
        dol[at..at + 4].copy_from_slice(&u32::to_be_bytes(v));
    }
    dol.extend(data);

    let (dol_at, fst_at) = (0x2800u32, 0xa800u32);
    let names = b"ZZZZ.dat\0aaaa.dat\0";
    let (zzzz_at, aaaa_at) = (0xb000u32, 0xb000 + zzzz.len() as u32);
    let mut fst = Vec::new();
    words(
        &mut fst,
        &[
            1 << 24,
            0,
            3,
            0,
            zzzz_at,
            zzzz.len() as u32,
            9,
            aaaa_at,
            aaaa.len() as u32,
        ],
    );
    fst.extend(names);
    let mut iso = vec![0; aaaa_at as usize];
    let mut place = |at: u32, bytes: &[u8]| {
        let at = at as usize;
        iso.resize(iso.len().max(at + bytes.len()), 0);
        iso[at..at + bytes.len()].copy_from_slice(bytes);
    };
    place(0, b"GYQE01");
    place(0x1c, &0xc233_9f3du32.to_be_bytes());
    for (at, v) in [(0x420, dol_at), (0x424, fst_at), (0x428, fst.len() as u32)] {
        place(at, &v.to_be_bytes());
    }
    place(dol_at, &dol);
    place(fst_at, &fst);
    place(zzzz_at, &zzzz);
    place(aaaa_at, &aaaa);
    iso.resize(iso.len().next_multiple_of(0x8000), 0);
    iso
}
