//! A stadium's model: read from either game, and written in the form of Superstar Baseball. Both games were built with the same model
//! library, so the data moves across directly: vertex colours, which hold all the light, drawing order and pictures stay as they are.
//!
//! Super Sluggers has y up and the outfield towards -z, Superstar Baseball y down and the outfield towards +z: (x, y, z) becomes
//! (x, -y, -z). That is half a turn, no mirror. Both use metres.
use crate::bytes::*;
use crate::fail::*;
use crate::num::*;
use crate::sluggers::Picture as Pixels;
use crate::strips;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Alpha blending, depth test "less or equal", depth write, one side: how the game expects the graphics chip between two parts.
const NORMAL: u32 = 0x374;
/// The alpha test of the game: only what is not fully clear.
const GAME_ALPHA: u32 = 0x3C0000;
/// Our own bit in the state: pixels that are fully clear are left out. Otherwise they hide what is drawn behind them later, as a black patch.
pub const SKIP_CLEAR: u32 = 1 << 11;
/// Numbers of one byte. 255 itself makes the chip leave the point out.
const MOST: usize = 255;

/// Numbers of the position, the colour, and the texture point of every layer.
pub type Corner = [u32; 10];
pub type Tri = [Corner; 3];
/// Triangles that are drawn in one go.
#[derive(Clone, Debug)]
pub struct Part {
    /// Super Sluggers' state 6: blending, depth, cut-out, sides.
    pub mode: u32,
    /// Catches the shadows of the players.
    pub shadow: bool,
    /// How each layer is joined to what is there.
    pub ops: Vec<u8>,
    pub masks: Vec<bool>,
    /// Setting of the texture of each layer. The lowest 13 bits are its number.
    pub tex: Vec<u32>,
    pub tris: Vec<Tri>,
}
#[derive(Clone, Debug)]
pub struct Object {
    pub parts: Vec<Part>,
    pub points: Vec<V3>,
    /// 0: RGB565, 3: RGBA4.
    pub colour_format: u8,
    pub colours: Vec<[u8; 2]>,
    /// Texture points per layer.
    pub coords: Vec<Vec<[f64; 2]>>,
}
impl Part {
    /// Painted over what is there, or leaves no depth: here the order counts.
    pub fn ordered(&self) -> bool {
        self.mode >> 5 & 7 == 7 || self.mode >> 8 & 1 == 0
    }
    /// How many numbers of a corner are used.
    fn width(&self) -> usize {
        2 + self.ops.len()
    }
    pub fn pictures(&self) -> impl Iterator<Item = usize> {
        self.tex.iter().map(|v| (v & 0x1FFF) as usize)
    }
}
impl Object {
    /// Lowest and highest x, y and z of a part.
    fn bounds(&self, p: &Part) -> [[f64; 2]; 3] {
        let mut b = [[f64::MAX, f64::MIN]; 3];
        for c in p.tris.iter().flatten() {
            for (k, v) in self.points[c[0] as usize].iter().enumerate() {
                b[k] = [b[k][0].min(*v), b[k][1].max(*v)];
            }
        }
        b
    }
    pub fn far(&self, p: &Part) -> bool {
        self.bounds(p).iter().any(|b| b[1] - b[0] > 240.0)
    }
    /// A picture that repeats so often that its texture points leave few binary places. Such a part gets objects of its own: all texture
    /// points of an object have the same number of places, and at 1/64 the edge of a sky already takes colours from its other edge.
    pub fn coarse(&self, p: &Part) -> bool {
        let largest = |k: usize| p.tris.iter().flatten().filter_map(|c| self.coords.get(k)?.get(c[2 + k] as usize)).flatten().fold(1e-6, |m: f64, x| x.abs().max(m));
        (0..p.ops.len()).any(|k| places(largest(k), 12) < FEW)
    }
    /// A sky: huge, high, opaque. It is drawn first, so that see-through parts blend with it.
    pub fn sky(&self, p: &Part) -> bool {
        let [x, y, z] = self.bounds(p);
        (x[1] - x[0]).max(z[1] - z[0]) > 240.0 && y[0] < -60.0 && !p.ordered()
    }
}

// ---- reading ----

fn cut() -> Fail {
    Fail::Fault("a stadium file ends too early".into())
}
fn part(b: &[u8], from: usize) -> Res<&[u8]> {
    b.get(from..).ok_or_else(cut)
}
/// The values of an array: `n` numbers each.
fn values(g: &[u8], layout: usize, array: usize, n: usize) -> Vec<Vec<f64>> {
    let (off, count, packed, width) = (at(g, array), u16be(g, array + 4) as usize, g[array + 6], g[array + 7] as usize);
    let (kind, size) = match packed >> 4 {
        k @ (0 | 1) => (k, 1),
        k @ (2 | 3) => (k, 2),
        k => (k, 4),
    };
    let k = 1.0 / (1u32 << (packed & 15)) as f64;
    let one = |o: usize| match kind {
        0 => g[o] as f64 * k,
        1 => g[o] as i8 as f64 * k,
        2 => u16be(g, o) as f64 * k,
        3 => i16be(g, o) as f64 * k,
        _ => f32be(g, o),
    };
    (0..count).map(|i| (0..n).map(|j| one(layout + off + size * (width * i + j))).collect()).collect()
}
/// The triangles of a display list: for each corner the numbers in the order of `slots`.
fn triangles(b: &[u8], slots: &[(usize, usize)]) -> Res<Vec<[[u32; 12]; 3]>> {
    let step: usize = slots.iter().map(|s| s.1).sum();
    let (mut o, mut out) = (0, vec![]);
    while o < b.len() {
        match b[o] {
            0 => o += 1,
            0x61 => o += 5, // a write to the chip's registers
            op => {
                let n = u16be(b, o + 1) as usize;
                o += 3;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    let (mut row, mut p) = ([0; 12], o);
                    for (k, (_, size)) in slots.iter().enumerate() {
                        row[k] = if *size == 1 { b[p] as u32 } else { u16be(b, p) as u32 };
                        p += size;
                    }
                    v.push(row);
                    o += step;
                }
                match op & 0xF8 {
                    0x90 => out.extend(v.as_chunks::<3>().0.iter().map(|c| [c[0], c[1], c[2]])),
                    0x98 => out.extend(v.windows(3).enumerate().map(|(i, c)| if i % 2 == 0 { [c[0], c[1], c[2]] } else { [c[1], c[0], c[2]] })),
                    0xA0 => out.extend((1..n.saturating_sub(1)).map(|i| [v[0], v[i], v[i + 1]])),
                    0x80 => out.extend(v.as_chunks::<4>().0.iter().flat_map(|c| [[c[0], c[1], c[2]], [c[0], c[2], c[3]]])),
                    _ => return fault(format!("the drawing command {op:#x} in a stadium")),
                }
            }
        }
    }
    Ok(out)
}
fn turn(q: Quat, v: V3) -> V3 {
    let ([x, y, z, w], t) = (q, [2.0 * (q[1] * v[2] - q[2] * v[1]), 2.0 * (q[2] * v[0] - q[0] * v[2]), 2.0 * (q[0] * v[1] - q[1] * v[0])]);
    [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]
}

/// The objects of a park in the older game's space, in drawing order, and its pictures. `old`: it is a file of the older game.
pub fn read(d: &[u8], old: bool) -> Res<(Vec<Object>, Vec<u8>)> {
    read_posed(d, old, &[], |_, _| None)
}
/// The same. `posed`: where the points of a bone and its mesh are, if they do not simply hang on it. `skins`: meshes that hang on no single
/// bone. For them it gets a bone that does not exist.
pub fn read_posed(d: &[u8], old: bool, skins: &[usize], posed: impl Fn(usize, usize) -> Option<Vec<V3>>) -> Res<(Vec<Object>, Vec<u8>)> {
    if d.len() < 64 {
        return Err(cut());
    }
    let (g, a, t) = if old {
        (part(d, at(d, 12))?, part(d, at(d, 0))?, part(d, at(d, 20))?)
    } else {
        let from = at(d, 12);
        let end = (0..8).map(|k| at(d, 4 * k)).filter(|x| *x > from && *x <= d.len()).min().unwrap_or(d.len());
        (part(d, at(d, 4))?, part(d, at(d, 8))?, d.get(from..end).ok_or_else(cut)?)
    };
    let (list, sign) = (at(g, 16), if old { 1.0 } else { -1.0 });
    let mut out = vec![];
    let bones = u16be(a, 6) as usize;
    for i in 0..bones + skins.len() {
        let bone = 0x20 + 0x1C * i;
        let (control, number) = if i < bones { (at(a, bone), u16be(a, bone + 20)) } else { (0, skins[i - bones] as u16) };
        if number == 0xFFFF {
            continue;
        }
        let (mut size, mut q, mut place) = ([1.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0; 3]);
        if control != 0 {
            let (kind, v) = (a[control], |k: usize| f32be(a, control + 4 + 4 * k));
            if kind & 1 != 0 {
                size = [v(0), v(1), v(2)];
            }
            if kind & 4 != 0 {
                q = [v(3), v(4), v(5), v(6)];
            }
            if kind & 8 != 0 {
                place = [v(7), v(8), v(9)];
            }
        }
        let l = at(g, list + 8 * number as usize);
        let [points, colours, texels, _, drawing] = [0, 4, 8, 12, 16].map(|k| at(g, l + k));
        if points == 0 || drawing == 0 {
            continue;
        }
        let points = match posed(i, number as usize) {
            Some(p) => p.iter().map(|v| [v[0], sign * v[1], sign * v[2]]).collect(),
            None => values(g, l, l + points, 3)
                .iter()
                .map(|v| {
                    let v = turn(q, [v[0] * size[0], v[1] * size[1], v[2] * size[2]]);
                    [v[0] + place[0], sign * (v[1] + place[1]), sign * (v[2] + place[2])]
                })
                .collect(),
        };
        let mut o = Object { parts: vec![], points, colour_format: 0, colours: vec![], coords: vec![] };
        if colours != 0 {
            let (from, count) = (l + at(g, l + colours), u16be(g, l + colours + 4) as usize);
            o.colour_format = g[l + colours + 6] >> 4;
            if !matches!(o.colour_format, 0 | 3) {
                return fault(format!("colours of kind {} in a stadium", o.colour_format));
            }
            o.colours = (0..count).map(|i| [g[from + 2 * i], g[from + 2 * i + 1]]).collect();
        }
        let white = o.colours.len() as u32;
        o.colours.push([255, 255]);
        if texels != 0 {
            o.coords = (0..g[l + 0x14] as usize).map(|i| values(g, l, l + texels + 16 * i, 2).iter().map(|v| [v[0], v[1]]).collect()).collect();
        }
        let flip = size.iter().product::<f64>() < 0.0;
        let (mut tex, mut form, mut ops, mut masks, mut mode, mut shadow) = ([None; 8], 0u32, 0xFFFFFFF0u32, 0u8, NORMAL, false);
        let states = l + at(g, l + drawing + 4);
        for s in (0..u16be(g, l + drawing + 8) as usize).map(|i| states + 16 * i) {
            let v = u32be(g, s + 4);
            match (g[s], old) {
                (1, _) => tex[(v >> 13 & 7) as usize] = Some(v),
                (2, true) | (3, false) => form = v,
                (4, false) => (ops, masks) = (v, g[s + 1]),
                (3, true) => {
                    ops = (0..8).map(|k| ((v >> (4 * k) & 15).wrapping_sub(1) & 15) << (4 * k)).sum();
                    shadow = u16be(g, s + 2) != 0;
                }
                (6, _) => mode = v,
                (7, _) => shadow = v == u32::from_be_bytes(*b"Shdw"),
                (n, _) => return fault(format!("drawing state {n} in a stadium")),
            }
            if u32be(g, s + 8) == 0 {
                continue;
            }
            // 4 is the colour alone, 15 the end
            let mut p =
                Part { mode, shadow, ops: (0..8).map(|k| (ops >> (4 * k) & 15) as u8).take_while(|x| !matches!(x, 4 | 15)).collect(), masks: vec![], tex: vec![], tris: vec![] };
            let plain = p.ops.first() == Some(&3); // the picture without the colours
            if plain {
                p.ops[0] = 0;
            }
            p.masks = (0..p.ops.len()).map(|k| masks >> k & 1 == 1).collect();
            p.tex = (0..p.ops.len()).map(|k| tex[k]).collect::<Option<_>>().ok_or_else(|| Fail::Fault("a layer without a picture in a stadium".into()))?;
            let slots: Vec<(usize, usize)> = (0..12).filter(|k| form >> (2 + 2 * k) & 3 != 0).map(|k| (k, if form >> (2 + 2 * k) & 3 == 2 { 1 } else { 2 })).collect();
            let place = |k: usize| slots.iter().position(|s| s.0 == k);
            let layers = (0..p.ops.len()).map(|k| place(4 + k)).collect::<Option<Vec<_>>>().ok_or_else(|| Fail::Fault("a layer without texture points in a stadium".into()))?;
            let (Some(position), colour) = (place(0), if plain { None } else { place(2) }) else { return fault("a part without points in a stadium") };
            let from = l + at(g, s + 8);
            for t in triangles(g.get(from..from + at(g, s + 12)).ok_or_else(cut)?, &slots)? {
                let mut t: Tri = t.map(|r| {
                    let mut c = [0; 10];
                    (c[0], c[1]) = (r[position], colour.map_or(white, |k| r[k]));
                    layers.iter().enumerate().for_each(|(k, n)| c[2 + k] = r[*n]);
                    c
                });
                if t[0][0] == t[1][0] || t[1][0] == t[2][0] || t[0][0] == t[2][0] {
                    continue;
                }
                if flip {
                    t.swap(0, 1);
                }
                p.tris.push(t);
            }
            if !p.tris.is_empty() {
                o.parts.push(p);
            }
        }
        if !o.parts.is_empty() {
            out.push(o);
        }
    }
    Ok((out, t.to_vec()))
}

// ---- drawing states ----

fn register(o: &mut Vec<u8>, number: u32, v: u32) {
    o.push(0x61);
    o.extend((number << 24 | v).to_be_bytes());
}
/// Super Sluggers' state 6 as writes to the registers of the graphics chip. The older format has no state for these.
fn registers(o: &mut Vec<u8>, s: u32) {
    register(o, 0x40, s >> 4 & 0x1F); // depth: test, how, write
    register(o, 0xFE, 0xFE3);
    register(o, 0x41, [0x100, 0x4A1, 0x421, 0x921][(s >> 2 & 3) as usize]); // blending: none, alpha, add, subtract
    let (cut, skip) = (s >> 10 & 1 == 1, s & SKIP_CLEAR != 0);
    // cut-out: alpha of at least 128. Fully clear: less than 8
    register(
        o,
        0xF3,
        if cut {
            0x3E0080
        } else if skip {
            0x3E0008
        } else {
            0x3F0000
        },
    );
    register(o, 0xFE, 0xC000);
    register(o, 0x00, if s & 1 == 1 { 0 } else { 0x4000 }); // both sides, or hide the backs
    if cut || skip {
        register(o, 0xFE, 0x40);
        register(o, 0x43, 0); // test the depth after the cut-out
    }
}
/// Layers that the older game has no code for, as texture stages of the chip.
fn stages(o: &mut Vec<u8>, p: &Part) -> Res<()> {
    for (k, op) in p.ops.iter().enumerate().map(|(k, op)| (k as u32, *op)) {
        // what is there; and its strength: the mask of a layer 6, or the picture's own alpha
        let ((c, a), by) = (if k > 0 { (0, 0) } else { (10, 5) }, if p.masks[k as usize] { 2 } else { 9 });
        let (colour, alpha, minus, to): ([u32; 4], [u32; 4], u32, u32) = match op {
            0 => continue, // picture x what is there: code 1 of the older game
            1 => ([c, 8, by, 15], [7, 7, 7, a], 0, 0),
            2 => ([c, 15, 8, 8], [7, a, 4, 7], 0, 0),
            5 => ([15, 8, by, c], [7, 7, 7, a], 0, 0),
            6 => ([15, 12, 8, 15], [7, 7, 7, 4], 0, 1),
            7 => ([15, 8, by, c], [7, 7, 7, a], 1, 0),
            _ => return fault(format!("a layer of kind {op} in a stadium")),
        };
        register(o, 0xC0 + 2 * k, colour[3] | colour[2] << 4 | colour[1] << 8 | colour[0] << 12 | minus << 18 | 1 << 19 | to << 22);
        register(o, 0xC1 + 2 * k, alpha[3] << 4 | alpha[2] << 7 | alpha[1] << 10 | alpha[0] << 13 | 1 << 19 | to << 22);
    }
    Ok(())
}

// ---- pieces with short numbers ----

/// The different values of one kind in a piece, numbered in the order they came.
#[derive(Default)]
struct Set {
    number: HashMap<u32, u8>,
    list: Vec<u32>,
}
impl Set {
    fn put(&mut self, v: u32) -> u8 {
        *self.number.entry(v).or_insert_with(|| {
            self.list.push(v);
            (self.list.len() - 1) as u8
        })
    }
}
/// Corners in the short numbers of a piece.
type Strip = Vec<[u8; 10]>;
/// At most 255 different positions, colours and texture points.
#[derive(Default)]
struct Piece {
    sets: [Set; 10],
    /// Which part, and its strips and triangles.
    parts: Vec<(usize, Vec<Strip>)>,
}
impl Piece {
    fn fits(&self, corners: &[Corner], width: usize) -> bool {
        (0..width).all(|k| {
            let new: BTreeSet<u32> = corners.iter().map(|c| c[k]).filter(|v| !self.sets[k].number.contains_key(v)).collect();
            self.sets[k].list.len() + new.len() <= MOST
        })
    }
    fn add(&mut self, part: usize, corners: &[Corner], width: usize) {
        if self.parts.last().is_none_or(|p| p.0 != part) {
            self.parts.push((part, vec![]));
        }
        let mut s = vec![];
        for c in corners {
            let mut short = [0; 10];
            (0..width).for_each(|k| short[k] = self.sets[k].put(c[k]));
            s.push(short);
        }
        self.parts.last_mut().unwrap().1.push(s);
    }
}
fn pieces(parts: &[(&Part, Vec<Tri>)], tries: usize) -> Vec<Piece> {
    let mut out = vec![Piece::default()];
    for (number, (p, tris)) in parts.iter().enumerate() {
        let width = p.width();
        if p.ordered() {
            // strips only of neighbours in the list
            let mut i = 0;
            while i < tris.len() {
                let mut best: Option<(Vec<Corner>, usize)> = None;
                let piece = out.last().unwrap();
                for r in 0..3 {
                    let (mut s, mut j) = (vec![tris[i][r], tris[i][(r + 1) % 3], tris[i][(r + 2) % 3]], i + 1);
                    while let Some(t) = tris.get(j) {
                        let n = s.len();
                        let (a, b) = if n % 2 == 1 { (s[n - 1], s[n - 2]) } else { (s[n - 2], s[n - 1]) };
                        let Some(q) = (0..3).find(|q| t[*q] == a && t[(q + 1) % 3] == b) else { break };
                        s.push(t[(q + 2) % 3]);
                        if !piece.fits(&s, width) && piece.fits(&s[..n], width) {
                            s.pop();
                            break;
                        }
                        j += 1;
                    }
                    if best.as_ref().is_none_or(|b| j > b.1) {
                        best = Some((s, j));
                    }
                }
                let (s, j) = best.unwrap();
                if !piece.fits(&s, width) && !piece.sets[0].list.is_empty() {
                    out.push(Piece::default());
                    continue;
                }
                out.last_mut().unwrap().add(number, &s, width);
                i = j;
            }
            continue;
        }
        let mut near: HashMap<u32, Vec<usize>> = HashMap::new();
        for (i, t) in tris.iter().enumerate() {
            t.iter().for_each(|c| near.entry(c[0]).or_default().push(i));
        }
        let (mut left, mut count, mut first, mut recent) = (vec![true; tris.len()], tris.len(), 0, Vec::<u32>::new());
        while count > 0 {
            // grow a patch around what was added last
            let piece = out.last().unwrap();
            let around = |points: &[u32]| points.iter().filter_map(|v| near.get(v)).flatten().copied().filter(|i| left[*i]).collect::<BTreeSet<_>>();
            let mut close = around(&recent[recent.len().saturating_sub(24)..]);
            if close.is_empty() {
                close = around(&piece.sets[0].list);
            }
            let shared = |i: usize| tris[i].iter().map(|c| (0..width).filter(|k| piece.sets[*k].number.contains_key(&c[*k])).count()).sum::<usize>();
            // of equal ones the first
            let mut pick = close.into_iter().filter(|i| piece.fits(&tris[*i], width)).map(|i| (shared(i), std::cmp::Reverse(i))).max().map(|x| x.1.0);
            while first < tris.len() && !left[first] {
                first += 1;
            }
            if pick.is_none() && piece.sets[0].list.len() < 200 {
                pick = (first..tris.len()).find(|i| left[*i] && piece.fits(&tris[*i], width));
            }
            let Some(i) = pick else {
                out.push(Piece::default());
                recent.clear();
                continue;
            };
            (left[i], count) = (false, count - 1);
            out.last_mut().unwrap().add(number, &tris[i], width);
            recent.extend(tris[i].map(|c| c[0]));
        }
    }
    out.retain(|c| !c.parts.is_empty());
    // the loose triangles of each part become strips
    let (mut lists, mut codes) = (vec![], vec![]);
    for (_, prims) in out.iter().flat_map(|c| &c.parts).filter(|x| !parts[x.0].0.ordered()) {
        let (mut number, mut code) = (HashMap::new(), vec![]);
        let mut id = |v: [u8; 10]| {
            *number.entry(v).or_insert_with(|| {
                code.push(v);
                code.len() as u32 - 1
            })
        };
        lists.push(prims.iter().map(|t| [id(t[0]), id(t[1]), id(t[2])]).collect::<Vec<_>>());
        codes.push(code);
    }
    let mut found = strips::best(&lists, tries).into_iter().zip(&codes);
    for (_, prims) in out.iter_mut().flat_map(|c| &mut c.parts).filter(|x| !parts[x.0].0.ordered()) {
        let (strips, code) = found.next().unwrap();
        *prims = strips.iter().map(|s| s.iter().map(|v| code[*v as usize]).collect()).collect();
    }
    out
}
fn commands(o: &mut Vec<u8>, prims: &[Strip], width: usize, keep: bool) {
    let bytes = |o: &mut Vec<u8>, s: &Strip| s.iter().for_each(|c| o.extend(&c[..width]));
    let flush = |o: &mut Vec<u8>, run: &mut Vec<&Strip>| {
        for q in run.chunks(7000) {
            o.push(0x90);
            o.extend((3 * q.len() as u16).to_be_bytes());
            q.iter().for_each(|s| bytes(o, s));
        }
        run.clear();
    };
    let mut run = vec![];
    for s in prims {
        if s.len() == 3 {
            run.push(s);
            continue;
        }
        if keep {
            flush(o, &mut run);
        }
        o.push(0x98);
        o.extend((s.len() as u16).to_be_bytes());
        bytes(o, s);
    }
    flush(o, &mut run);
}

// ---- writing ----

/// The code of Mario Stadium draws its crowd into nine textures from number 2 on. The park gets small spare ones there: width, height, format.
const SPARES: [(u16, u16, u8); 9] = [(8, 8, 1), (8, 8, 14), (8, 8, 1), (8, 8, 14), (8, 8, 14), (8, 8, 14), (8, 8, 14), (8, 8, 14), (8, 8, 14)];
const FIRST: usize = 2;
/// The number of a texture behind the spare ones.
pub fn moved(n: usize) -> usize {
    if n >= FIRST { n + SPARES.len() } else { n }
}

/// All pieces of an object share these: whole numbers, how many binary places they have, and where they start.
struct Numbers {
    /// Of every point its places in all poses, the first one first. Most things have one pose.
    points: Vec<Vec<[i16; 3]>>,
    places: u32,
    colours: Vec<[u8; 2]>,
    coords: Vec<Vec<[i16; 2]>>,
    coord_places: Vec<u32>,
}
/// One piece as an object of the older game.
fn layout(c: &Piece, parts: &[(&Part, Vec<Tri>)], n: &Numbers, colour_format: u8, as_before: bool) -> Res<Vec<u8>> {
    let pick = |k: usize| c.sets[k].list.iter().map(|v| *v as usize);
    let points: Vec<[i16; 3]> = pick(0).map(|v| n.points[v][0]).collect();
    let mut colours: Vec<[u8; 2]> = pick(1).map(|v| n.colours[v]).collect();
    if colours.len() == 1 {
        colours.push(colours[0]); // the game treats a single colour in another way
    }
    let layers = c.parts.iter().map(|p| parts[p.0].0.ops.len()).max().unwrap().max(1);
    let (head, drawing) = (0x34, 0x34 + 16 + 16 * layers);
    let mut o = Out::default();
    o.zeros(drawing + 12);
    let from = o.bytes(&points.iter().flatten().flat_map(|x| x.to_be_bytes()).collect::<Vec<_>>());
    o.put32(head, from);
    o.put32(head + 4, points.len() << 16 | (0x30 | n.places as usize) << 8 | 3);
    o.align(4);
    let from = o.bytes(colours.as_flattened());
    o.put32(head + 8, from);
    o.put32(head + 12, colours.len() << 16 | (colour_format as usize) << 12 | if colour_format == 3 { 4 } else { 3 });
    for k in 0..layers {
        let mut t: Vec<[i16; 2]> = if k < n.coords.len() { pick(2 + k).map(|v| n.coords[k][v]).collect() } else { vec![] };
        if t.is_empty() {
            t.push([0, 0]);
        }
        o.align(4);
        let from = o.bytes(&t.iter().flatten().flat_map(|x| x.to_be_bytes()).collect::<Vec<_>>());
        o.put32(head + 16 + 16 * k, from);
        o.put32(head + 20 + 16 * k, t.len() << 16 | (0x30 | n.coord_places.get(k).copied().unwrap_or(0) as usize) << 8 | 2);
    }
    // (number, flags, setting, which list)
    let (mut states, mut lists): (Vec<(usize, usize, u32, Option<usize>)>, Vec<Vec<u8>>) = (vec![], vec![]);
    let (mut tex, mut now): ([Option<u32>; 8], Option<&Part>) = ([None; 8], None);
    for (i, (which, prims)) in c.parts.iter().enumerate() {
        let (p, mut new, mut dl) = (parts[*which].0, vec![], vec![]);
        for (k, v) in p.tex.iter().enumerate().filter(|(k, v)| tex[*k] != Some(**v)).collect::<Vec<_>>() {
            tex[k] = Some(*v);
            new.push((1, 0, v & 0xFFE000 | moved((v & 0x1FFF) as usize) as u32));
        }
        // on a part that catches shadows, the game loads the picture of the shadows behind the layers. What was there must be loaded
        // again: without that, the soft edges of the grass in DK Jungle are not there at night
        if p.shadow && !as_before {
            tex.iter_mut().skip(p.ops.len()).for_each(|t| *t = None);
        }
        if now.is_none_or(|n| n.mode != p.mode) {
            registers(&mut dl, p.mode);
        }
        if now.is_none_or(|n| (&n.ops, &n.masks, n.shadow) != (&p.ops, &p.masks, p.shadow)) {
            let code = (0..p.ops.len()).map(|k| 1 << (4 * k)).sum::<u32>();
            new.push((3, if p.shadow { 0x60 } else { 0 }, if code == 0 { 5 } else { code }));
            stages(&mut dl, p)?;
        }
        if now.is_none_or(|n| n.ops.len() != p.ops.len()) || new.is_empty() {
            new.push((2, 0, 2 << 2 | 2 << 6 | (0..p.ops.len()).map(|k| 2 << (10 + 2 * k)).sum::<u32>()));
        }
        commands(&mut dl, prims, p.width(), p.ordered());
        if i + 1 == c.parts.len() && p.mode != NORMAL {
            registers(&mut dl, NORMAL); // leave the chip as the game expects it
        }
        if i + 1 == c.parts.len() && !as_before {
            // The game never draws fully clear pixels, and sets that nowhere again. Without this, the clear pixels of an effect near the camera
            // hide the score behind them
            register(&mut dl, 0xF3, GAME_ALPHA);
        }
        dl.resize(align(dl.len(), 32), 0);
        let last = new.len() - 1;
        states.extend(new.into_iter().enumerate().map(|(k, (a, b, c))| (a, b, c, (k == last).then_some(lists.len()))));
        lists.push(dl);
        now = Some(p);
    }
    o.align(4);
    let list = o.zeros(16 * states.len());
    let places: Vec<usize> = lists
        .iter()
        .map(|l| {
            o.align(32);
            o.bytes(l)
        })
        .collect();
    for (i, (number, flags, v, l)) in states.iter().enumerate() {
        let (from, size) = l.map_or((0, 0), |l| (places[l], lists[l].len()));
        [number << 24 | flags, *v as usize, from, size].iter().enumerate().for_each(|(k, x)| o.put32(list + 16 * i + 4 * k, *x));
    }
    [places[0], list, states.len() << 16].iter().enumerate().for_each(|(k, x)| o.put32(drawing + 4 * k, *x));
    [head, head + 8, head + 16, 0, drawing, layers << 24 | 0xFF << 16].iter().enumerate().for_each(|(k, x)| o.put32(4 * k, *x));
    // the game leaves out what the camera cannot see by this box
    for k in 0..3 {
        let side = |v: Option<i16>| ((v.unwrap() as f64 / (1u32 << n.places) as f64) as f32).to_be_bytes();
        let all = || pick(0).flat_map(|v| &n.points[v]).map(|p| p[k]);
        o.put(0x1C + 8 * k, &side(all().min()));
        o.put(0x20 + 8 * k, &side(all().max()));
    }
    Ok(o.0)
}
/// Level markings that lie so close above other level ground that both would get the same height in the file: the chalk lines of Wario
/// City, 5 mm above the asphalt. The game would show now one, now the other. Such a part is raised by one step.
pub fn raise_markings(objects: &mut [Object]) {
    const STEP: f64 = 1.0 / (1u32 << PLACES) as f64;
    // after a raise it may meet the next layer
    for _ in 0..4 {
        // the level heights of every part at places on the field, every half metre
        let mut field: BTreeMap<(i32, i32), Vec<(f64, usize, usize)>> = BTreeMap::new();
        for (oi, o) in objects.iter().enumerate() {
            // only what looks at the depth
            for (pi, p) in o.parts.iter().enumerate().filter(|p| p.1.mode >> 4 & 15 == 7) {
                for v in p.tris.iter().map(|t| t.map(|c| o.points[c[0] as usize])) {
                    if v[0][1].abs() > 0.5 || v[1][1] != v[0][1] || v[2][1] != v[0][1] {
                        continue;
                    }
                    let area = |a: V3, b: V3, c: V3| (b[0] - a[0]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[0] - a[0]);
                    let all = area(v[0], v[1], v[2]);
                    let from = |k: usize, least: f64| (v.iter().map(|v| v[k]).fold(f64::MAX, f64::min).max(least) * 2.0).ceil() as i32;
                    let to = |k: usize, most: f64| (v.iter().map(|v| v[k]).fold(f64::MIN, f64::max).min(most) * 2.0).floor() as i32;
                    for (x, z) in (from(0, -90.0)..=to(0, 90.0)).flat_map(|x| (from(2, -20.0)..=to(2, 130.0)).map(move |z| (x, z))) {
                        let q = [x as f64 / 2.0 + 0.013, 0.0, z as f64 / 2.0 + 0.017];
                        if all != 0.0 && [area(q, v[1], v[2]), area(v[0], q, v[2]), area(v[0], v[1], q)].iter().all(|a| a / all >= 0.0) {
                            field.entry((x, z)).or_default().push((v[0][1], oi, pi));
                        }
                    }
                }
            }
        }
        // up is towards -y
        let mut lost: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for l in field.values() {
            for top in l {
                let same = |low: &&(f64, usize, usize)| low.0 - top.0 > 0.0008 && round(low.0 / STEP) == round(top.0 / STEP);
                if l.iter().any(|low| same(&low)) {
                    *lost.entry((top.1, top.2)).or_default() += 1;
                }
            }
        }
        // a few places are chance, not a marking
        lost.retain(|_, n| *n >= 10);
        if lost.is_empty() {
            return;
        }
        for (oi, pi) in lost.into_keys() {
            let o = &mut objects[oi];
            let mut new: HashMap<u32, u32> = HashMap::new();
            for c in o.parts[pi].tris.iter_mut().flatten() {
                c[0] = *new.entry(c[0]).or_insert_with(|| {
                    let [x, y, z] = o.points[c[0] as usize];
                    o.points.push([x, y - STEP, z]);
                    o.points.len() as u32 - 1
                });
            }
        }
    }
}
/// Binary places of a position: 1/128 m, up to 256 m from the middle.
const PLACES: u32 = 7;
/// Fewer binary places than this show: at 1/256 a picture moves by a pixel at most.
const FEW: u32 = 8;
/// Binary places for whole numbers of 16 bits, up to `most`.
fn places(largest: f64, most: u32) -> u32 {
    (1..=most).rev().find(|p| (1u32 << p) as f64 <= 32767.0 / largest).unwrap_or(0)
}
/// A finished object with its place and whether it catches shadows.
pub struct Made {
    pub data: Vec<u8>,
    pub shadow: bool,
    pub place: [f64; 3],
    /// Its points in every pose, in the order of the file.
    pub poses: Vec<Vec<[i16; 3]>>,
}
/// Some parts of an object, with the triangles that are kept, in the older game's form.
/// `as_before`: as in version 2.2.0, see `layout`.
pub fn convert(o: &Object, parts: &[(&Part, Vec<Tri>)], tries: usize, as_before: bool) -> Res<Vec<Made>> {
    convert_moving(o, &[], parts, tries, as_before)
}
/// The same for something that moves. `more`: the points of the object in its other poses.
pub fn convert_moving(o: &Object, more: &[Vec<V3>], parts: &[(&Part, Vec<Tri>)], tries: usize, as_before: bool) -> Res<Vec<Made>> {
    if more.iter().any(|m| m.len() != o.points.len()) {
        return fault("a pose with another number of points");
    }
    let poses = || std::iter::once(&o.points).chain(more);
    let all = || parts.iter().flat_map(|p| p.1.iter().flatten()).flat_map(|c| poses().map(|p| p[c[0] as usize]));
    let side = |k: usize| all().fold((f64::MAX, f64::MIN), |b, v| (b.0.min(v[k]), b.1.max(v[k])));
    let sides = [side(0), side(1), side(2)];
    let mid = sides.map(|(a, b)| round((a + b) / 2.0));
    let reach = (0..3).map(|k| (sides[k].1 - mid[k]).max(mid[k] - sides[k].0)).fold(0.0, f64::max) + 0.01;
    let mut n = Numbers { points: vec![], places: places(reach, PLACES), colours: vec![], coords: vec![vec![]; o.coords.len()], coord_places: vec![] };
    let largest = |k: usize| -> f64 {
        let used = parts.iter().filter(|p| p.0.ops.len() > k).flat_map(|p| p.1.iter().flatten()).filter_map(|c| o.coords[k].get(c[2 + k] as usize));
        used.flatten().fold(1e-6, |m, x| x.abs().max(m))
    };
    let whole = o.coords.iter().map(|c| places(c.iter().flatten().fold(1e-6, |m, x| x.abs().max(m)), 12));
    n.coord_places = whole.enumerate().map(|(k, n)| if n < FEW { places(largest(k), 12) } else { n }).collect();
    /// Numbers equal values alike: by the old number, and by the value.
    struct Known<T>(HashMap<u32, u32>, HashMap<T, u32>);
    impl<T: std::hash::Hash + Eq + Clone> Known<T> {
        fn put(&mut self, old: u32, list: &mut Vec<T>, make: impl FnOnce() -> T) -> u32 {
            *self.0.entry(old).or_insert_with(|| {
                let v = make();
                *self.1.entry(v.clone()).or_insert_with(|| {
                    list.push(v);
                    list.len() as u32 - 1
                })
            })
        }
    }
    fn none<T>() -> Known<T> {
        Known(HashMap::new(), HashMap::new())
    }
    let (mut points, mut colours) = (none(), none());
    let mut coords: Vec<Known<[i16; 2]>> = o.coords.iter().map(|_| none()).collect();
    let mut kept = vec![];
    for (p, tris) in parts {
        let mut list = vec![];
        for t in tris {
            let mut q = *t;
            for c in &mut q {
                let (old, step) = (c[0] as usize, (1u32 << n.places) as f64);
                c[0] = points.put(c[0], &mut n.points, || poses().map(|p| [0, 1, 2].map(|k| round((p[old][k] - mid[k]) * step) as i16)).collect());
                let colour = o.colours[c[1] as usize];
                c[1] = colours.put(c[1], &mut n.colours, || colour);
                for k in 0..p.ops.len() {
                    let (old, step) = (*o.coords[k].get(c[2 + k] as usize).ok_or_else(cut)?, (1u32 << n.coord_places[k]) as f64);
                    c[2 + k] = coords[k].put(c[2 + k], &mut n.coords[k], || old.map(|x| round(x * step) as i16));
                }
            }
            if q[0][0] != q[1][0] && q[1][0] != q[2][0] && q[0][0] != q[2][0] {
                list.push(q);
            }
        }
        if !list.is_empty() {
            kept.push((*p, list));
        }
    }
    let poses = |c: &Piece| (0..=more.len()).map(|k| c.sets[0].list.iter().map(|v| n.points[*v as usize][k]).collect()).collect();
    let made = |c: &Piece| Ok(Made { poses: poses(c), data: layout(c, &kept, &n, o.colour_format, as_before)?, shadow: c.parts.iter().any(|p| kept[p.0].0.shadow), place: mid });
    if kept.is_empty() { Ok(vec![]) } else { pieces(&kept, tries).iter().map(made).collect() }
}
/// A set of objects with their names.
pub fn geometry(items: &[(String, &[u8])]) -> Vec<u8> {
    let n = items.len();
    let mut o = Out::default();
    [0x005BBC61, 0, 0, n, 0x14].into_iter().for_each(|x| {
        o.w(x);
    });
    o.zeros(8 * n);
    for (i, (name, _)) in items.iter().enumerate() {
        let mut text = name.clone().into_bytes();
        text.truncate(15);
        text.resize(16, 0);
        let from = o.bytes(&text);
        o.put32(0x18 + 8 * i, from);
    }
    o.align(32);
    for (i, (_, b)) in items.iter().enumerate() {
        let from = o.bytes(b);
        o.put32(0x14 + 8 * i, from);
        o.align(32);
    }
    o.0
}
/// The first texture points of the last object of a park in the older game's form, which may be in several pieces. For each piece: where they are
/// in the file, how many places they have, and the points.
pub fn last_coords(file: &[u8]) -> Res<Vec<(usize, u32, Vec<[i16; 2]>)>> {
    let from = at(file, 12);
    let g = part(file, from)?;
    let items: Vec<(usize, &[u8])> = (0..at(g, 12)).map(|i| (at(g, 0x14 + 8 * i), &g[at(g, 0x18 + 8 * i)..][..16])).collect();
    let object = |name: &[u8]| name.split(|c| *c == b'c').next().unwrap().to_vec();
    let Some(last) = items.last().map(|i| object(i.1)) else { return Err(cut()) };
    let pieces = items.iter().filter(|i| object(i.1) == last);
    pieces
        .map(|(item, _)| {
            let (start, form) = (item + at(g, item + 0x44), at(g, item + 0x48));
            let b = g.get(start..start + 4 * (form >> 16)).ok_or_else(cut)?;
            Ok((from + start, form as u32 >> 8 & 15, b.as_chunks::<4>().0.iter().map(|c| [i16::from_be_bytes([c[0], c[1]]), i16::from_be_bytes([c[2], c[3]])]).collect()))
        })
        .collect()
}
/// A skeleton: per bone the number of its object (0xFFFF: none), whether it catches shadows, and its place.
pub fn actor(bones: &[(usize, bool, [f64; 3])], name: &str) -> Vec<u8> {
    let n = bones.len();
    let control = 0x20 + 0x1C * n;
    let mut o = Out::default();
    o.w(0x007B7960).h(0).h(n).w(12).w(0x20).w(control + 0x34 * n).h(0xFFFF).h(0).w(0).w(0);
    for (i, (object, shadow, _)) in bones.iter().enumerate() {
        o.w(control + 0x34 * i).w(if i > 0 { 0x20 + 0x1C * (i - 1) } else { 0 }).w(if i + 1 < n { 0x20 + 0x1C * (i + 1) } else { 0 }).w(0).w(0);
        o.h(*object).h(i).b(1).b(0).b(0).b(if *shadow { 8 } else { 0 });
    }
    for (_, _, place) in bones {
        o.w(8 << 24);
        [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0].iter().chain(place).for_each(|x| {
            o.f(*x);
        });
        o.zeros(8);
    }
    o.bytes(name.as_bytes());
    o.b(0);
    o.align(32);
    o.0
}

// ---- pictures ----

/// Where a picture is in the texture section, and what it is.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    pub from: usize,
    pub palette: usize,
    pub w: usize,
    pub h: usize,
    pub levels: usize,
    pub format: u8,
    pub colours: usize,
    pub palette_kind: u8,
}
pub fn size(format: u8, w: usize, h: usize) -> Res<usize> {
    let (bw, bh, n) = match format {
        0 | 8 | 14 => (8, 8, 32),
        1 | 2 | 9 => (8, 4, 32),
        3..=5 => (4, 4, 32),
        6 => (4, 4, 64),
        _ => return fault(format!("a picture of format {format} in a stadium")),
    };
    Ok(w.div_ceil(bw) * h.div_ceil(bh) * n)
}
impl Picture {
    pub fn count(t: &[u8]) -> usize {
        u16be(t, 0) as usize
    }
    pub fn read(t: &[u8], i: usize) -> Picture {
        let r = 32 * i;
        let levels = if t[r + 18] > 1 { t[r + 26] as usize + 1 } else { 1 };
        Picture {
            from: at(t, r + 4),
            palette: at(t, r + 8),
            h: u16be(t, r + 12) as usize,
            w: u16be(t, r + 14) as usize,
            levels,
            format: t[r + 27],
            colours: u16be(t, r + 28) as usize,
            palette_kind: t[r + 30],
        }
    }
    /// With all smaller versions of it.
    pub fn bytes(&self) -> Res<usize> {
        (0..self.levels).map(|l| size(self.format, (self.w >> l).max(1), (self.h >> l).max(1))).sum()
    }
    pub fn indexed(&self) -> bool {
        matches!(self.format, 8 | 9)
    }
    /// The picture itself, without its smaller versions.
    pub fn pixels(&self, t: &[u8]) -> Res<Pixels> {
        let palette = if self.indexed() { self.palette + 2 * self.colours } else { 0 };
        if t.len() < (self.from + size(self.format, self.w, self.h)?).max(palette) {
            return Err(cut());
        }
        Pixels::decode(t, self.w, self.h, self.format, self.from, (self.palette, self.colours, self.palette_kind))
    }
}
/// Two files as one: the objects of the first are drawn first.
pub fn join((mut objects, first): (Vec<Object>, Vec<u8>), (second, more): (Vec<Object>, Vec<u8>)) -> Res<(Vec<Object>, Vec<u8>)> {
    let (n, m) = (Picture::count(&first), Picture::count(&more));
    let mut o = Out::default();
    o.zeros(32 * (n + m));
    let mut number = 0;
    for (t, count) in [(&first, n), (&more, m)] {
        o.align(32);
        let from = o.bytes(t);
        for i in 0..count {
            let mut row = t.get(32 * i..32 * i + 32).ok_or_else(cut)?.to_vec();
            if i == 0 {
                row[..4].fill(0); // how many there are
            }
            for k in [4, 8].into_iter().filter(|k| at(&row, *k) != 0).collect::<Vec<_>>() {
                let v = (at(&row, k) + from) as u32;
                row[k..k + 4].copy_from_slice(&v.to_be_bytes());
            }
            o.put(32 * number, &row);
            number += 1;
        }
    }
    o.put(0, &((n + m) as u16).to_be_bytes());
    objects.extend(second.into_iter().map(|mut x| {
        x.parts.iter_mut().flat_map(|p| &mut p.tex).for_each(|v| *v += n as u32);
        x
    }));
    Ok((objects, o.0))
}
/// The pictures that are drawn, with the spare ones in front of number 2. The others become blanks.
pub fn textures(t: &[u8], used: &BTreeSet<usize>) -> Res<Vec<u8>> {
    let n = Picture::count(t);
    let mut o = Out::default();
    o.zeros(32 * (n.max(FIRST) + SPARES.len()));
    o.0[..2].copy_from_slice(&((n.max(FIRST) + SPARES.len()) as u16).to_be_bytes());
    let blank = o.zeros(32);
    let mut seen: HashMap<&[u8], usize> = HashMap::new();
    let mut put = |o: &mut Out, b| {
        *seen.entry(b).or_insert_with(|| {
            o.align(32);
            o.bytes(b)
        })
    };
    let empty = |o: &mut Out, r: usize, w: u16, h: u16, format: u8| {
        o.put32(r + 4, blank);
        o.put32(r + 12, (h as usize) << 16 | w as usize);
        o.0[r + 27] = format;
    };
    for i in 0..n {
        let r = 32 * moved(i);
        if !used.contains(&i) {
            empty(&mut o, r, 8, 8, 14);
            continue;
        }
        let p = Picture::read(t, i);
        o.put(r + 4, t.get(32 * i + 4..32 * i + 32).ok_or_else(cut)?);
        if r > 0 {
            o.put(r, &t[32 * i..32 * i + 4]);
        }
        let from = put(&mut o, t.get(p.from..p.from + p.bytes()?).ok_or_else(cut)?);
        o.put32(r + 4, from);
        let palette = if p.indexed() { put(&mut o, t.get(p.palette..p.palette + 2 * p.colours).ok_or_else(cut)?) } else { 0 };
        o.put32(r + 8, palette);
    }
    for (i, (w, h, f)) in SPARES.into_iter().enumerate() {
        empty(&mut o, 32 * (FIRST + i), w, h, f);
    }
    o.align(32);
    Ok(o.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whatever the last part needs, the game finds its own alpha test behind an object. If not, the score flickers.
    #[test]
    fn an_object_leaves_the_alpha_test_as_the_game_has_it() {
        let corner = |p: u32| [p, 0, p, 0, 0, 0, 0, 0, 0, 0];
        for mode in [NORMAL, NORMAL | 1, NORMAL | 1 << 10, NORMAL | SKIP_CLEAR] {
            let part = Part { mode, shadow: false, ops: vec![0], masks: vec![false], tex: vec![0], tris: vec![[0, 1, 2].map(corner)] };
            let points = vec![[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [0.0, 0.0, 9.0]];
            let coords = vec![vec![[0.0, 0.0], [1.0, 0.5], [1.0, 1.0]]];
            let o = Object { parts: vec![part.clone()], points, colour_format: 0, colours: vec![[255; 2]], coords };
            let last = |as_before| {
                let made = convert(&o, &[(&part, part.tris.clone())], 200, as_before).unwrap().remove(0);
                made.data.windows(5).rfind(|w| w[..2] == [0x61, 0xF3]).map(|w| [w[2], w[3], w[4]])
            };
            assert_eq!(last(false), Some([0x3C, 0, 0]), "{mode:#x}");
            assert_eq!(last(true), Some([0x3F, 0, 0]), "{mode:#x}: as in version 2.2.0");
        }
    }
}
