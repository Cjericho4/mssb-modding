//! Miis. Super Sluggers has no model of a Mii: 74 bytes say which parts his head is made of, and the console's own library puts them together
//! while the game runs. Here the same is done once, while the mod is made. The parts and the settings of the six ready-made Miis come from the
//! player's disc.
//!
//! Which bits hold which setting: https://wiibrew.org/wiki/Mii_data . Sizes and places follow the library in Super Sluggers, 0x8058DA34 to
//! 0x8058E7A8.
use crate::bytes::*;
use crate::fail::*;
use crate::num::*;
use crate::pictures::spread;
use crate::sluggers::{self, Picture};

/// Bytes of a Mii.
pub const SIZE: usize = 74;
/// The six ready-made Miis: green, blue, red, yellow, light blue, pink.
const READY: u32 = 0x8063_8338;
/// All parts, in 18 lists.
const PARTS: (usize, usize) = (168, 0);
/// From the units of the parts to those of the game (0x803AD644).
pub const UNIT: f64 = 0.012;

/// The settings that the head is made of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mii {
    pub girl: bool,
    pub head: usize,
    pub skin: usize,
    /// Wrinkles or make-up.
    pub marks: usize,
    pub hair: usize,
    pub hair_colour: usize,
    pub flipped: bool,
    /// Kind, turn, colour, size, distance from the middle, place downwards.
    pub brow: [usize; 6],
    pub eye: [usize; 6],
    /// Kind, size, place.
    pub nose: [usize; 3],
    /// Kind, colour, size, place.
    pub mouth: [usize; 4],
    /// Beard, colour of beard and moustache, moustache, its size and place.
    pub beard: [usize; 5],
    /// Size, place sideways and downwards, if there is one.
    pub mole: Option<[usize; 3]>,
}
impl Mii {
    pub fn read(b: &[u8]) -> Res<Mii> {
        if b.len() < SIZE {
            return input("This file is too short for a Mii.");
        }
        let get = |at: usize, shift: u32, bits: u32| (u16be(b, at) as usize) >> shift & ((1 << bits) - 1);
        let m = Mii {
            girl: get(0, 14, 1) == 1,
            head: get(32, 13, 3),
            skin: get(32, 10, 3),
            marks: get(32, 6, 4),
            hair: get(34, 9, 7),
            hair_colour: get(34, 6, 3),
            flipped: get(34, 5, 1) == 1,
            brow: [get(36, 11, 5), get(36, 6, 4), get(38, 13, 3), get(38, 9, 4), get(38, 0, 4), get(38, 4, 5)],
            eye: [get(40, 10, 6), get(40, 5, 3), get(42, 13, 3), get(42, 9, 3), get(42, 5, 4), get(40, 0, 5)],
            nose: [get(44, 12, 4), get(44, 8, 4), get(44, 3, 5)],
            mouth: [get(46, 11, 5), get(46, 9, 2), get(46, 5, 4), get(46, 0, 5)],
            beard: [get(50, 12, 2), get(50, 9, 3), get(50, 14, 2), get(50, 5, 4), get(50, 0, 5)],
            mole: (get(52, 15, 1) == 1).then(|| [get(52, 11, 4), get(52, 1, 5), get(52, 6, 5)]),
        };
        let fits = m.skin < SKIN.len()
            && m.marks < 12
            && m.hair < 72
            && m.brow[0] < 24
            && m.eye[0] < 48
            && m.eye[2] < EYES.len()
            && m.nose[0] < 12
            && m.mouth[0] < 24
            && m.mouth[1] < LIPS.len();
        if fits { Ok(m) } else { input("This Mii has settings that do not exist. The file is damaged.") }
    }
    /// One of the six that Super Sluggers brings.
    pub fn ready(disc: &sluggers::Disc, which: usize) -> Res<Mii> {
        let b = disc.program(READY + (which * SIZE) as u32, SIZE).ok_or_else(|| Fail::Fault("the ready-made Miis are missing".into()))?;
        Mii::read(b)
    }
}

// ---- colours: 0x80638198 and the tables beside it ----

const HAIR: [u32; 8] = [0x1E1A18, 0x382015, 0x552617, 0x704024, 0x727278, 0x49361A, 0x7A5928, 0xC19F64];
const SKIN: [u32; 6] = [0xF0D8C4, 0xFFBC80, 0xD88850, 0xFFB090, 0x985030, 0x522E1C];
const EYES: [u32; 6] = [0x000000, 0x7C8080, 0x705040, 0x706E40, 0x5868B8, 0x488068];
const LIPS: [(u32, u32); 3] = [(0xBE4E26, 0x712A04), (0xD83028, 0x781510), (0xCF4447, 0x7E2528)];
const MOLE: u32 = 0x120F0F;
/// How far each kind of eye and brow is turned by itself, in steps of 11.25 degrees.
const EYE_TURN: [usize; 48] = [
    29, 28, 28, 28, 29, 28, 28, 28, 29, 28, 28, 28, 28, 29, 29, 28, 28, 28, 29, 29, 28, 29, 28, 29, 29, 28, 29, 28, 28, 29, 28, 28, 28, 29, 29, 29, 28, 28, 29, 29, 29, 28, 28, 29,
    29, 29, 29, 29,
];
const BROW_TURN: [usize; 24] = [26, 26, 27, 25, 26, 25, 26, 25, 28, 25, 26, 24, 27, 27, 26, 26, 25, 25, 26, 26, 27, 26, 25, 27];
fn rgb(c: u32) -> V3 {
    [c >> 16 & 255, c >> 8 & 255, c & 255].map(|x| x as f64 / 255.0)
}

// ---- parts ----

struct Parts(Vec<u8>);
struct Shape {
    /// Faces: where nose, beard and hair go.
    places: [V3; 3],
    points: Vec<V3>,
    normals: Vec<V3>,
    uv: Vec<[f64; 2]>,
    /// Corners: point, direction, picture place.
    faces: Vec<[[usize; 3]; 3]>,
}
/// Four values per pixel, 0 to 1.
struct Pic {
    w: usize,
    h: usize,
    px: Vec<[f64; 4]>,
}
fn broken() -> Fail {
    Fail::Fault("the parts of the Miis have another form than expected".into())
}
impl Parts {
    fn piece(&self, list: usize, i: usize) -> Res<&[u8]> {
        let b = &self.0;
        let get = |o: usize| b.get(o..o + 4).map(|_| at(b, o)).ok_or_else(broken);
        let o = get(4 + 4 * list)?;
        let count = b.get(o..o + 2).map(|_| u16be(b, o) as usize).ok_or_else(broken)?;
        if i >= count {
            return Err(broken());
        }
        let from = o + 4 + 4 * (count + 1);
        b.get(from + get(o + 4 + 4 * i)?..from + get(o + 8 + 4 * i)?).ok_or_else(broken)
    }
    fn shape(&self, list: usize, i: usize) -> Res<Shape> {
        let d = self.piece(list, i)?;
        let mut s = Shape { places: [[0.0; 3]; 3], points: vec![], normals: vec![], uv: vec![], faces: vec![] };
        let mut p = 4;
        let kind = d.get(..4).ok_or_else(broken)?;
        if kind == b"face" {
            d.get(..40).ok_or_else(broken)?;
            s.places = [0, 1, 2].map(|k| [0, 1, 2].map(|j| f32be(d, 4 + 12 * k + 4 * j)));
            p = 40;
        }
        let mapped = [b"face", b"mask", b"glas", b"nsln", b"cap_"].iter().any(|k| *k == kind);
        let mut rows = |width: usize, unit: f64| -> Res<Vec<Vec<f64>>> {
            let n = d.get(p..p + 2).map(|_| u16be(d, p) as usize).ok_or_else(broken)?;
            let from = p + 2;
            p = from + 2 * width * n;
            d.get(from..p).ok_or_else(broken)?;
            Ok((0..n).map(|i| (0..width).map(|j| i16be(d, from + 2 * (i * width + j)) as f64 / unit).collect()).collect())
        };
        s.points = rows(3, 256.0)?.iter().map(|v| [v[0], v[1], v[2]]).collect();
        s.normals = rows(3, 16384.0)?.iter().map(|v| [v[0], v[1], v[2]]).collect();
        if mapped {
            s.uv = rows(2, 8192.0)?.iter().map(|v| [v[0], v[1]]).collect();
        }
        let Some(lists) = d.get(p) else { return Ok(s) }; // some hairs have no forehead
        p += 1;
        for _ in 0..*lists {
            let (n, how) = (*d.get(p).ok_or_else(broken)? as usize, *d.get(p + 1).ok_or_else(broken)?);
            let step = if mapped { 3 } else { 2 };
            let c: Vec<[usize; 3]> =
                d.get(p + 2..p + 2 + n * step).ok_or_else(broken)?.chunks(step).map(|c| [c[0] as usize, c[1] as usize, c.get(2).map_or(0, |x| *x as usize)]).collect();
            p += 2 + n * step;
            match how {
                0x90 => s.faces.extend(c.as_chunks::<3>().0.iter().copied()),
                0x98 => s.faces.extend((0..n.saturating_sub(2)).map(|i| if i % 2 == 0 { [c[i], c[i + 1], c[i + 2]] } else { [c[i + 1], c[i], c[i + 2]] })),
                0xA0 => s.faces.extend((1..n.saturating_sub(1)).map(|i| [c[0], c[i], c[i + 1]])),
                _ => return Err(broken()),
            }
        }
        let right = |c: &[usize; 3]| c[0] < s.points.len() && c[1] < s.normals.len() && (!mapped || c[2] < s.uv.len());
        if s.faces.iter().flatten().all(right) { Ok(s) } else { Err(broken()) }
    }
    fn picture(&self, list: usize, i: usize) -> Res<Pic> {
        let d = self.piece(list, i)?;
        d.get(..32).ok_or_else(broken)?;
        let (w, h) = (u16be(d, 2) as usize, u16be(d, 4) as usize);
        let (bw, bh) = match d[0] {
            0 => (8, 8),
            2 => (8, 4),
            5 => (4, 4),
            _ => return Err(broken()),
        };
        d.get(32..32 + w.div_ceil(bw) * h.div_ceil(bh) * 32).ok_or_else(broken)?;
        let mut px = vec![[0.0; 4]; w * h];
        let mut o = 32;
        for (by, bx) in (0..h).step_by(bh).flat_map(|y| (0..w).step_by(bw).map(move |x| (y, x))) {
            for k in 0..bw * bh {
                let c = match d[0] {
                    0 => [(d[o + k / 2] >> if k % 2 == 0 { 4 } else { 0 } & 15) as f64 / 15.0; 4],
                    2 => {
                        let (a, i) = (d[o + k] >> 4, d[o + k] & 15);
                        let i = i as f64 / 15.0;
                        [i, i, i, a as f64 / 15.0]
                    }
                    _ => {
                        let v = u16be(d, o + 2 * k);
                        let p = |s: u32, most: u16| (v >> s & most) as f64 / most as f64;
                        if v >= 0x8000 { [p(10, 31), p(5, 31), p(0, 31), 1.0] } else { [p(8, 15), p(4, 15), p(0, 15), p(12, 7)] }
                    }
                };
                let (x, y) = (bx + k % bw, by + k / bw);
                if x < w && y < h {
                    px[y * w + x] = c;
                }
            }
            o += 32;
        }
        Ok(Pic { w, h, px })
    }
}

// ---- the picture of the face ----

/// Pixels to a side. The library works on a field of 64 units.
const N: usize = 512;
/// Lays a part over the face: its middle or edge at x, y; w units wide, h high; turned. `side`: -1 it ends at x, 1 it begins there and is
/// mirrored, 0 it stands on it.
#[allow(clippy::too_many_arguments)]
fn lay(face: &mut [[f64; 4]], part: &Pic, colour: impl Fn(&[f64; 4]) -> V3, side: i32, at: [f64; 2], size: [f64; 2], turn: f64) {
    let (sn, cs) = (sin(radians(turn)), cos(radians(turn)));
    for (i, out) in face.iter_mut().enumerate() {
        let x = ((i % N) as f64 + 0.5) * 64.0 / N as f64 - at[0];
        let y = ((i / N) as f64 + 0.5) * 64.0 / N as f64 - at[1];
        let (x, y) = (x / 0.88961, y / 0.92767);
        let (u, v) = ((cs * x + sn * y) / size[0], (-sn * x + cs * y) / size[1] + 0.5);
        let u = match side {
            0 => u + 0.5,
            1 => 1.0 - u,
            _ => u + 1.0,
        };
        if !(0.0..1.0).contains(&snap(u)) || !(0.0..1.0).contains(&snap(v)) {
            continue;
        }
        let c = sample(part, u, v);
        let (new, a) = (colour(&c), c[3]);
        for k in 0..3 {
            out[k] = out[k] * (1.0 - a) + new[k] * a; // already multiplied with how solid it is
        }
        out[3] = out[3] * (1.0 - a) + a;
    }
}
fn sample(p: &Pic, u: f64, v: f64) -> [f64; 4] {
    let (x, y) = ((u * p.w as f64 - 0.5).clamp(0.0, p.w as f64 - 1.0), (v * p.h as f64 - 0.5).clamp(0.0, p.h as f64 - 1.0));
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1, a, b) = ((x0 + 1).min(p.w - 1), (y0 + 1).min(p.h - 1), x - x0 as f64, y - y0 as f64);
    let c = |x: usize, y: usize| p.px[y * p.w + x];
    std::array::from_fn(|k| (c(x0, y0)[k] * (1.0 - a) + c(x1, y0)[k] * a) * (1.0 - b) + (c(x0, y1)[k] * (1.0 - a) + c(x1, y1)[k] * a) * b)
}
/// Moustache, mouth, brows, eyes and mole, with their colours already multiplied by how solid they are. The rest is clear.
fn features(m: &Mii, p: &Parts) -> Res<Vec<[f64; 4]>> {
    let mut f = vec![[0.0; 4]; N * N];
    let size = |s: usize| 0.4 * s as f64 + 1.0;
    let flat = |c: u32| move |_: &[f64; 4]| rgb(c);
    let mixed = |c: [f64; 3]| c.map(|x| x.clamp(0.0, 1.0));
    if m.beard[2] > 0 {
        let (k, y) = (size(m.beard[3]), 31.763554 + 1.0761 * m.beard[4] as f64);
        for side in [-1, 1] {
            lay(&mut f, &p.picture(12, m.beard[2])?, flat(HAIR[m.beard[1]]), side, [32.0, y], [4.5 * k, 9.0 * k], 0.0);
        }
    }
    let (a, b, k) = (rgb(LIPS[m.mouth[1]].0), rgb(LIPS[m.mouth[1]].1), size(m.mouth[2]));
    let lips = |t: &[f64; 4]| mixed([0, 1, 2].map(|k| t[0] * a[k] + t[1] * b[k] + t[2]));
    lay(&mut f, &p.picture(11, m.mouth[0])?, lips, 0, [32.0, 29.2589 + 1.0761 * m.mouth[3] as f64], [6.1875 * k, 4.5 * k], 0.0);
    let turn = |own: usize, more: usize| 11.25 * ((own + more) & 31) as f64;
    let (r, d, y, k) = (turn(BROW_TURN[m.brow[0]], m.brow[1]), 0.88961 * m.brow[4] as f64, 16.5498 + 1.0761 * m.brow[5] as f64, size(m.brow[3]));
    let part = p.picture(2, m.brow[0])?;
    lay(&mut f, &part, flat(HAIR[m.brow[2]]), -1, [32.0 - d, y], [5.0625 * k, 4.5 * k], r);
    lay(&mut f, &part, flat(HAIR[m.brow[2]]), 1, [32.0 + d, y], [5.0625 * k, 4.5 * k], 360.0 - r);
    let (r, d, y, k) = (turn(EYE_TURN[m.eye[0]], m.eye[1]), 0.88961 * m.eye[4] as f64, 18.4515 + 1.0761 * m.eye[5] as f64, size(m.eye[3]));
    let (part, c) = (p.picture(1, m.eye[0])?, rgb(EYES[m.eye[2]]));
    let iris = |t: &[f64; 4]| mixed([0, 1, 2].map(|k| t[2] * c[k] + t[1]));
    lay(&mut f, &part, iris, -1, [32.0 - d, y], [5.34375 * k, 4.5 * k], r);
    lay(&mut f, &part, iris, 1, [32.0 + d, y], [5.34375 * k, 4.5 * k], 360.0 - r);
    if let Some([s, x, y]) = m.mole {
        lay(&mut f, &p.picture(10, 1)?, flat(MOLE), 0, [17.766165 + 1.77923 * x as f64, 17.95986 + 1.0761 * y as f64], [size(s); 2], 0.0);
    }
    Ok(f)
}
/// Pixels of skin around the features.
const EDGE: usize = 8;

// ---- the head ----

/// One corner of the head, in the units of the parts.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub pos: V3,
    pub nrm: V3,
    pub uv: [f64; 2],
}
pub struct Head {
    /// All colours in one picture: above the features on skin, as large as they fit, and in a strip below skin, hair and beard.
    pub picture: Picture,
    /// The line of the nose: black, more or less clear.
    pub line: Picture,
    /// Corners in the console's order. true: the line of the nose, with its own picture.
    pub faces: Vec<(bool, [Point; 3])>,
}
/// Where the plain colours stand in the picture: skin, hair, beard.
const PLAIN: [[f64; 2]; 3] = [[0.125, 0.875], [0.375, 0.875], [0.625, 0.875]];
/// The part of the height that belongs to the features, and their distance from its edges.
const UPPER: f64 = 0.75;
const GAP: f64 = 0.02;

pub fn head(m: &Mii, disc: &sluggers::Disc) -> Res<Head> {
    let p = Parts(disc.file(PARTS.0, PARTS.1)?);
    let face = p.shape(3, m.head)?;
    let [nose, beard, hair] = face.places;
    let mut out = vec![];
    let mut put = |s: &Shape, size: f64, at: V3, mirror: bool, lift: f64, clear: bool, uv: &dyn Fn([f64; 2]) -> [f64; 2]| {
        let side = |v: V3| if mirror { [-v[0], v[1], v[2]] } else { v };
        for f in &s.faces {
            let f = if mirror { [f[0], f[2], f[1]] } else { *f };
            out.push((
                clear,
                f.map(|c| {
                    let nrm = unit(side(s.normals[c[1]]));
                    Point { pos: add(add(scale(side(s.points[c[0]]), size), at), scale(nrm, lift)), nrm, uv: uv(s.uv.get(c[2]).copied().unwrap_or_default()) }
                }),
            ));
        }
    };
    let plain = |k: usize| move |_: [f64; 2]| PLAIN[k];
    let size = 0.4 + 0.175 * m.nose[1] as f64;
    let at = add(nose, [0.0, -1.5 * (m.nose[2] as f64 - 8.0), 0.0]);
    put(&p.shape(13, m.nose[0])?, size, at, false, 0.0, false, &plain(0));
    put(&p.shape(8, m.hair)?, 1.0, hair, m.flipped, 0.0, false, &plain(1));
    if m.beard[0] > 0 {
        put(&p.shape(0, m.beard[0])?, 1.0, beard, false, 0.0, false, &plain(2));
    }
    put(&p.shape(14, m.nose[0])?, size, at, false, 0.1, true, &|t| t);

    // The library draws the features on a sheet in front of the face. On this console its edges would show, because light falls on it in another
    // way. But the picture lies on the sheet as if thrown from the front, 100 units wide and high, so it can go onto face and forehead themselves
    let ink = features(m, &p)?;
    let inked = spread(&ink.iter().map(|c| u8::from(snap(c[3]) > 0.0)).collect::<Vec<_>>(), N, EDGE);
    let on = |k: usize| inked.iter().enumerate().filter(|x| *x.1 > 0).map(move |(i, _)| if k == 0 { i % N } else { i / N });
    let from = [0, 1].map(|k| on(k).min().unwrap_or(0) as f64 / N as f64);
    let wide = [0, 1].map(|k| (on(k).max().unwrap_or(0) + 1) as f64 / N as f64 - from[k]);
    let sheet = p.shape(9, m.head)?;
    let c = sheet.faces.first().ok_or_else(broken)?[0];
    let middle = add([sheet.uv[c[2]][0], sheet.uv[c[2]][1], 0.0], scale([-sheet.points[c[0]][0], sheet.points[c[0]][1], 0.0], 0.01));
    let there = |v: V3| [(middle[0] + 0.01 * v[0] - from[0]) / wide[0], (middle[1] - 0.01 * v[1] - from[1]) / wide[1]];
    let (inside, outside) = (|x: f64| GAP + (1.0 - 2.0 * GAP) * x, |x: f64| (x - GAP) / (1.0 - 2.0 * GAP));
    for (s, at, mirror) in [(&face, [0.0; 3], false), (&p.shape(5, m.hair)?, hair, m.flipped)] {
        let side = |v: V3| if mirror { [-v[0], v[1], v[2]] } else { v };
        for f in &s.faces {
            let f = if mirror { [f[0], f[2], f[1]] } else { *f };
            let whole: Vec<(V3, V3)> = f.iter().map(|c| (add(side(s.points[c[0]]), at), unit(side(s.normals[c[1]])))).collect();
            let mut rest = vec![];
            let mut with = whole.clone();
            // only what looks forward; cut along the four edges of the picture
            if whole.iter().map(|x| x.1[2]).sum::<f64>() > 0.0 {
                for (k, sign, edge) in [(0, 1.0, 0.0), (0, -1.0, -1.0), (1, 1.0, 0.0), (1, -1.0, -1.0)] {
                    let (a, b) = split(&with, |v| sign * there(v)[k] - edge);
                    rest.push(b);
                    with = a;
                }
            } else {
                rest.push(std::mem::take(&mut with));
            }
            let mut fan = |l: &[(V3, V3)], uv: &dyn Fn(V3) -> [f64; 2]| {
                out.extend((1..l.len().saturating_sub(1)).map(|i| (false, [l[0], l[i], l[i + 1]].map(|(pos, nrm)| Point { pos, nrm, uv: uv(pos) }))));
            };
            fan(&with, &|v| {
                let [x, y] = there(v);
                [inside(x), UPPER * inside(y)]
            });
            rest.iter().for_each(|l| fan(l, &|_| PLAIN[0]));
        }
    }

    let skin = rgb(SKIN[m.skin]);
    let ink = Pic { w: N, h: N, px: ink };
    let mut picture = Picture::new(N, N);
    let upper = (N as f64 * UPPER) as usize;
    for (i, px) in picture.px.iter_mut().enumerate() {
        let (x, y) = (i % N, i / N);
        let c = if y < upper {
            let [u, v] = [(x as f64 + 0.5) / N as f64, (y as f64 + 0.5) / upper as f64].map(outside);
            let c = sample(&ink, from[0] + u * wide[0], from[1] + v * wide[1]);
            add([c[0], c[1], c[2]], scale(skin, 1.0 - c[3]))
        } else {
            [skin, rgb(HAIR[m.hair_colour]), rgb(HAIR[m.beard[1]]), skin][x * 4 / N]
        };
        let c = c.map(|x| round(snap(x * 255.0)).clamp(0.0, 255.0) as u8);
        *px = [c[0], c[1], c[2], 255];
    }
    let part = p.picture(15, m.nose[0])?;
    let mut line = Picture::new(N / 4, N / 4);
    for (i, px) in line.px.iter_mut().enumerate() {
        let at = |k: usize| (k as f64 + 0.5) * 4.0 / N as f64;
        px[3] = round(snap(sample(&part, at(i % (N / 4)), at(i / (N / 4)))[3] * 255.0)).clamp(0.0, 255.0) as u8;
    }
    Ok(Head { picture, line, faces: out })
}
/// Cuts a flat piece with corners (place, direction) in two: where `side` is not negative, and the rest.
fn split(l: &[(V3, V3)], side: impl Fn(V3) -> f64) -> (Vec<(V3, V3)>, Vec<(V3, V3)>) {
    let (mut a, mut b) = (vec![], vec![]);
    for (i, p) in l.iter().enumerate() {
        let q = &l[(i + 1) % l.len()];
        let (x, y) = (snap(side(p.0)), snap(side(q.0)));
        if x >= 0.0 {
            a.push(*p);
        }
        if x <= 0.0 {
            b.push(*p);
        }
        if x * y < 0.0 {
            let k = x / (x - y);
            let m = [(p.0, q.0), (p.1, q.1)].map(|(p, q)| add(p, scale(sub(q, p), k)));
            a.push((m[0], m[1]));
            b.push((m[0], m[1]));
        }
    }
    // a piece that only touches the edge has no area
    let real = |l: Vec<(V3, V3)>, sign: f64| if l.iter().any(|p| sign * snap(side(p.0)) > 0.0) { l } else { vec![] };
    (real(a, 1.0), real(b, -1.0))
}

// ---- the picture for the menus ----

/// The camera of Super Sluggers for its pictures of Miis (0x8058EABC): this far in front of the head, at this height.
const CAMERA: (f64, f64) = (600.0, 34.5);
/// Its light, and the share of light that is everywhere.
const LIGHT: V3 = [1600.0, 1500.0, 6000.0];
const AROUND: f64 = 160.0 / 255.0;
/// Rows and columns per pixel.
const FINE: usize = 8;
impl Head {
    /// The head from the front, as large as it fits, with clear pixels around it.
    pub fn icon(&self, w: usize, h: usize) -> Picture {
        let see = |p: V3| {
            let k = CAMERA.0 / (CAMERA.0 - p[2]);
            [p[0] * k, (CAMERA.1 - p[1]) * k, CAMERA.0 - p[2]]
        };
        let seen: Vec<(bool, [V3; 3], [f64; 3], [[f64; 2]; 3])> = self
            .faces
            .iter()
            .map(|(line, f)| {
                let bright = |p: &Point| (AROUND + dot(p.nrm, unit(sub(LIGHT, p.pos))).max(0.0)).min(1.0);
                (*line, f.map(|p| see(p.pos)), [bright(&f[0]), bright(&f[1]), bright(&f[2])], f.map(|p| p.uv))
            })
            .collect();
        let end = |k: usize, pick: fn(f64, f64) -> f64, from: f64| seen.iter().flat_map(|s| s.1).map(|p| p[k]).fold(from, pick);
        let (x0, x1, y0, y1) = (end(0, f64::min, f64::MAX), end(0, f64::max, f64::MIN), end(1, f64::min, f64::MAX), end(1, f64::max, f64::MIN));
        // a little room at the edges, as the other characters have
        let step = ((x1 - x0) / (w as f64 - 3.0)).max((y1 - y0) / (h as f64 - 4.0)) / FINE as f64;
        let (fw, fh) = (w * FINE, h * FINE);
        let (left, top) = ((x0 + x1) / 2.0 - step * fw as f64 / 2.0, (y0 + y1) / 2.0 - step * fh as f64 / 2.0);
        let [atlas, line] = [&self.picture, &self.line].map(|p| Pic { w: p.w, h: p.h, px: p.px.iter().map(|c| c.map(|x| x as f64 / 255.0)).collect() });
        let (mut px, mut depth) = (vec![[0.0; 4]; fw * fh], vec![f64::MAX; fw * fh]);
        for (own, p, light, uv) in &seen {
            let q = p.map(|p| [(p[0] - left) / step, (p[1] - top) / step]);
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
            if snap(area) <= 0.0 {
                continue; // turned away
            }
            let range = |k: usize, most: usize| {
                let v = q.map(|q| q[k]);
                (v[0].min(v[1]).min(v[2]).max(0.0) as usize, ((v[0].max(v[1]).max(v[2]) + 1.0).max(0.0) as usize).min(most))
            };
            let ((ax, bx), (ay, by)) = (range(0, fw), range(1, fh));
            for (x, y) in (ay..by).flat_map(|y| (ax..bx).map(move |x| (x, y))) {
                let (gx, gy) = (x as f64 + 0.5 - q[0][0], y as f64 + 0.5 - q[0][1]);
                let b = (gx * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * gy) / area;
                let c = ((q[1][0] - q[0][0]) * gy - gx * (q[1][1] - q[0][1])) / area;
                let s = [1.0 - b - c, b, c].map(snap);
                let mix = |v: [f64; 3]| s[0] * v[0] + s[1] * v[1] + s[2] * v[2];
                let z = mix(p.map(|p| p[2]));
                let i = y * fw + x;
                if s.iter().any(|s| *s < 0.0) || snap(z - depth[i]) > 0.0 {
                    continue;
                }
                let t = sample(if *own { &line } else { &atlas }, mix(uv.map(|t| t[0])), mix(uv.map(|t| t[1])));
                let bright = mix(*light);
                for k in 0..3 {
                    px[i][k] = t[k] * bright * t[3] + px[i][k] * (1.0 - t[3]);
                }
                if t[3] >= 0.5 {
                    (px[i][3], depth[i]) = (1.0, z);
                }
            }
        }
        let mut out = Picture::new(w, h);
        for (i, o) in out.px.iter_mut().enumerate() {
            let (x, y) = (i % w * FINE, i / w * FINE);
            let mut sum = [0.0; 4];
            for p in (0..FINE * FINE).map(|k| px[(y + k / FINE) * fw + x + k % FINE]) {
                (0..3).for_each(|k| sum[k] += p[k] * p[3]);
                sum[3] += p[3];
            }
            if sum[3] > 0.0 {
                let c = |v: f64| round(snap(v * 255.0)).clamp(0.0, 255.0) as u8;
                *o = [c(sum[0] / sum[3]), c(sum[1] / sum[3]), c(sum[2] / sum[3]), c(sum[3] / (FINE * FINE) as f64)];
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_damaged_mii_is_refused() {
        assert!(Mii::read(&[0; 10]).is_err());
        assert!(Mii::read(&[0xFF; SIZE]).is_err());
        let m = Mii::read(&[0; SIZE]).unwrap();
        assert_eq!((m.girl, m.hair, m.mole), (false, 0, None));
    }
}
