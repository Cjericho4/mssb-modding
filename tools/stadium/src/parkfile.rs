//! Reads, changes and rewrites a stadium file without losing a byte. It works in memory only.
//!
//! This follows `geometry/geometry.py`, which stays the reference. Numbers are kept in 64 bits and rounded to the file's
//! 32 bits in the same places, so both programs write the same park.
use mssb_clone_core::{Error, Result};

/// Surface types of the solid park.
pub mod kind {
    /// Grass.
    pub const GRASS: u16 = 1;
    /// A wall fielders can climb.
    pub const WALL: u16 = 2;
    /// Anything out of play, like stands. A fair ball landing here is a home run.
    pub const STRUCTURE: u16 = 3;
    /// Foul line and foul pole.
    pub const FOUL_LINE: u16 = 4;
    /// A wall fielders cannot climb.
    pub const UNCLIMBABLE: u16 = 5;
    /// Dirt.
    pub const DIRT: u16 = 6;
}

/// The most boxes the game tests at once.
const MAX_BOXES: usize = 256;

pub(crate) fn refuse<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

// ---- Arithmetic that is the same on every computer --------------------------------------------------------
/// The exact product of two numbers, as a rounded value and its remainder.
fn product(a: f64, b: f64) -> (f64, f64) {
    const SPLIT: f64 = 134_217_729.0;
    let halves = |v: f64| {
        let t = SPLIT * v;
        let high = t - (t - v);
        (high, v - high)
    };
    let (p, (ah, al), (bh, bl)) = (a * b, halves(a), halves(b));
    (p, ((ah * bh - p) + ah * bl + al * bh) + al * bl)
}

/// The length of a vector, correctly rounded in all but the rarest cases, as in Python. The system's own `hypot` may differ
/// between computers, and two players must get the same park.
fn length(mut v: [f64; 3]) -> f64 {
    v = v.map(f64::abs);
    v.sort_by(|a, b| b.total_cmp(a));
    let h = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if h == 0.0 || !h.is_finite() {
        return h;
    }
    let (mut high, mut low) = product(h, h);
    for c in v {
        let (p, r) = product(c, c);
        high -= p;
        low -= r;
    }
    h - (high + low) / (2.0 * h)
}

/// Length of a flat vector.
pub(crate) fn hypot(x: f64, y: f64) -> f64 {
    length([x, y, 0.0])
}

/// Distance between two points.
pub(crate) fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    length([a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

/// Distance between two points seen from above.
pub(crate) fn flat_distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    hypot(a[0] - b[0], a[1] - b[1])
}

/// The nearest 32-bit number, as the file stores it.
pub(crate) fn f32_of(v: f64) -> f64 {
    v as f32 as f64
}

pub(crate) fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn minus(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// The direction a triangle faces. Its length is twice the area.
pub(crate) fn normal([p, q, r]: [[f64; 3]; 3]) -> [f64; 3] {
    cross(minus(q, p), minus(r, p))
}

fn unit(v: [f64; 3]) -> [f64; 3] {
    let size = dot(v, v).sqrt();
    v.map(|c| c / size)
}

/// Rounded to three decimals, with exact halves going to the even digit.
pub(crate) fn round3(v: f64) -> f64 {
    let scaled = v * 1000.0;
    let near = scaled.round_ties_even();
    if ((scaled - near).abs() - 0.5).abs() > 1e-6 {
        near / 1000.0
    } else {
        format!("{v:.3}").parse().unwrap_or(v)
    }
}

// ---- Reading and writing numbers ---------------------------------------------------------------------------
fn bytes_at<const N: usize>(d: &[u8], at: usize) -> Result<[u8; N]> {
    d.get(at..at.saturating_add(N))
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| Error::new("the park file is cut short".into()))
}
pub(crate) fn u32_at(d: &[u8], at: usize) -> Result<usize> {
    Ok(u32::from_be_bytes(bytes_at(d, at)?) as usize)
}
fn u16_at(d: &[u8], at: usize) -> Result<u16> {
    Ok(u16::from_be_bytes(bytes_at(d, at)?))
}
fn u8_at(d: &[u8], at: usize) -> Result<u8> {
    Ok(bytes_at::<1>(d, at)?[0])
}
fn f32_at(d: &[u8], at: usize) -> Result<f64> {
    Ok(f32::from_be_bytes(bytes_at(d, at)?) as f64)
}
fn put_f32(out: &mut Vec<u8>, v: f64) {
    out.extend((v as f32).to_be_bytes());
}

// ---- Collision ------------------------------------------------------------------------------------------------
/// One corner of the solid park. +Y points down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    /// Place in game units.
    pub at: [f64; 3],
    /// Surface type. The third corner of a triangle decides for the triangle.
    pub kind: u16,
    pub(crate) spare: u16,
}

/// A triangle of the solid park, wound as the game tests it.
pub type Triangle = [Vertex; 3];

/// A list or strip of triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct Primitive {
    lead: u8,
    /// 0 for separate triangles, 1 for a strip.
    pub strip: u8,
    /// Its corners.
    pub vertices: Vec<Vertex>,
}

impl Primitive {
    fn count(&self) -> usize {
        if self.strip != 0 {
            self.vertices.len() - 2
        } else {
            self.vertices.len() / 3
        }
    }

    /// Corner numbers of every triangle, wound as the game tests them.
    pub fn corners(&self) -> impl Iterator<Item = [usize; 3]> + '_ {
        (0..self.count()).map(|k| match (self.strip != 0, k % 2) {
            (false, _) => [3 * k, 3 * k + 1, 3 * k + 2],
            (true, 0) => [k, k + 1, k + 2],
            (true, _) => [k + 1, k, k + 2],
        })
    }

    fn triangles(&self) -> impl Iterator<Item = Triangle> + '_ {
        self.corners().map(|c| c.map(|i| self.vertices[i]))
    }
}

/// A box as the file stores it: lowest x, y, z, then highest.
pub type Bounds = [f64; 6];

/// Boxes over groups of triangles. Boxes may share a group.
#[derive(Clone, Debug)]
pub struct Collision {
    spare: u16,
    /// One box per entry of `refs`.
    pub boxes: Vec<Bounds>,
    /// The group each box covers.
    pub refs: Vec<usize>,
    /// Groups of triangles.
    pub groups: Vec<Vec<Primitive>>,
    closed: Vec<bool>,
    tail: usize,
}

impl Collision {
    fn read(d: &[u8], start: usize, end: usize) -> Result<Self> {
        let (count, spare) = (u16_at(d, start)? as usize, u16_at(d, start + 2)?);
        let table = (0..=count)
            .map(|i| u32_at(d, start + 4 + 4 * i))
            .collect::<Result<Vec<_>>>()?;
        if !(1..=MAX_BOXES).contains(&count) || table[0] != 8 + 4 * count {
            return refuse("unknown collision header");
        }
        let boxes = (0..count)
            .map(|i| {
                let mut b = [0.0; 6];
                for (k, v) in b.iter_mut().enumerate() {
                    *v = f32_at(d, start + table[0] + 24 * i + 4 * k)?;
                }
                Ok(b)
            })
            .collect::<Result<Vec<_>>>()?;
        let mut order = table[1..].to_vec();
        order.sort_unstable();
        order.dedup();
        if order[0] != table[0] + 24 * count {
            return refuse("unknown data before the first collision group");
        }
        let refs = table[1..]
            .iter()
            .map(|o| order.partition_point(|x| x < o))
            .collect();
        let (mut groups, mut closed) = (Vec::new(), Vec::new());
        let mut at = start + order[0];
        for (i, offset) in order.iter().enumerate() {
            if at != start + offset {
                return refuse("gap between collision groups");
            }
            let (mut group, mut ended) = (Vec::new(), true);
            loop {
                if at + 4 > end {
                    // Some files end without the final zero and rely on the zero that follows.
                    ended = false;
                    break;
                }
                let (lead, strip, n) = (u8_at(d, at)?, u8_at(d, at + 1)?, u16_at(d, at + 2)?);
                at += 4;
                if n == 0 {
                    if lead != 0 || strip != 0 {
                        return refuse("unknown group ending");
                    }
                    break;
                }
                let m = if strip != 0 {
                    n as usize + 2
                } else {
                    3 * n as usize
                };
                if at + 16 * m > end || strip > 1 {
                    return refuse("collision runs past its section");
                }
                let vertices = (0..m)
                    .map(|k| {
                        let o = at + 16 * k;
                        Ok(Vertex {
                            at: [f32_at(d, o)?, f32_at(d, o + 4)?, f32_at(d, o + 8)?],
                            kind: u16_at(d, o + 12)?,
                            spare: u16_at(d, o + 14)?,
                        })
                    })
                    .collect::<Result<_>>()?;
                group.push(Primitive {
                    lead,
                    strip,
                    vertices,
                });
                at += 16 * m;
            }
            if !ended && i + 1 != order.len() {
                return refuse("unfinished collision group");
            }
            groups.push(group);
            closed.push(ended);
        }
        if d[at..end].iter().any(|b| *b != 0) {
            return refuse("unknown data after the collision");
        }
        Ok(Self {
            spare,
            boxes,
            refs,
            groups,
            closed,
            tail: end - at,
        })
    }

    /// Without the padding after the last group.
    fn bytes(&self) -> Result<Vec<u8>> {
        let head = 8 + 4 * self.boxes.len();
        let (mut body, mut offsets) = (Vec::new(), Vec::new());
        for (group, closed) in self.groups.iter().zip(&self.closed) {
            offsets.push(head + 24 * self.boxes.len() + body.len());
            for p in group {
                let Some(count) = u16::try_from(p.count()).ok().filter(|n| *n > 0) else {
                    return refuse("too many triangles in one list");
                };
                body.extend([p.lead, p.strip]);
                body.extend(count.to_be_bytes());
                for v in &p.vertices {
                    v.at.iter().for_each(|c| put_f32(&mut body, *c));
                    body.extend(v.kind.to_be_bytes());
                    body.extend(v.spare.to_be_bytes());
                }
            }
            if *closed {
                body.extend([0; 4]);
            }
        }
        let mut out = Vec::with_capacity(head + 24 * self.boxes.len() + body.len());
        out.extend((self.boxes.len() as u16).to_be_bytes());
        out.extend(self.spare.to_be_bytes());
        out.extend((head as u32).to_be_bytes());
        for r in &self.refs {
            out.extend((offsets[*r] as u32).to_be_bytes());
        }
        for v in self.boxes.iter().flatten() {
            put_f32(&mut out, *v);
        }
        out.extend(body);
        Ok(out)
    }

    /// Every triangle.
    pub fn triangles(&self) -> impl Iterator<Item = Triangle> + '_ {
        self.groups.iter().flatten().flat_map(Primitive::triangles)
    }

    /// The exact box around a group.
    pub fn fit(&self, group: usize) -> Bounds {
        let mut b = [f64::INFINITY; 6];
        b[3..].fill(f64::NEG_INFINITY);
        for v in self.groups[group].iter().flat_map(|p| &p.vertices) {
            for k in 0..3 {
                b[k] = b[k].min(v.at[k]);
                b[3 + k] = b[3 + k].max(v.at[k]);
            }
        }
        b.map(f32_of)
    }
}

// ---- Drawing -----------------------------------------------------------------------------------------------------
/// One drawn group: its corners and the triangles that use them.
#[derive(Clone, Debug)]
pub struct Model {
    move_by: [f64; 3],
    array: usize,
    /// Steps per game unit.
    pub unit: f64,
    /// Corners as the file stores them.
    pub raw: Vec<[i64; 3]>,
    /// Lowest and highest x, y and z the game expects.
    pub bounds: [f64; 6],
    /// Texture number and three corner numbers.
    pub triangles: Vec<(usize, [usize; 3])>,
}

impl Model {
    fn read(d: &[u8], layout: usize, move_by: [f64; 3]) -> Result<Self> {
        let at = |k: usize| u32_at(d, layout + 4 * k);
        let (pos, display) = (at(0)?, at(4)?);
        let head = layout + pos;
        let (array, count, quant, parts) = (
            layout + u32_at(d, head)?,
            u16_at(d, head + 4)? as usize,
            u8_at(d, head + 6)?,
            u8_at(d, head + 7)?,
        );
        if quant >> 4 != 3 || parts != 3 {
            return refuse("unknown vertex positions");
        }
        let raw = (0..count)
            .map(|i| {
                let mut p = [0; 3];
                for (k, v) in p.iter_mut().enumerate() {
                    *v = u16_at(d, array + 6 * i + 2 * k)? as i16 as i64;
                }
                Ok(p)
            })
            .collect::<Result<_>>()?;
        let mut bounds = [0.0; 6];
        for (k, v) in bounds.iter_mut().enumerate() {
            *v = f32_at(d, layout + 0x1c + 4 * k)?;
        }
        let mut model = Self {
            move_by,
            array,
            unit: (1u32 << (quant & 15)) as f64,
            raw,
            bounds,
            triangles: Vec::new(),
        };
        model.lists(d, layout, display)?;
        Ok(model)
    }

    fn lists(&mut self, d: &[u8], layout: usize, display: usize) -> Result<()> {
        let states = layout + u32_at(d, layout + display + 4)?;
        let count = u16_at(d, layout + display + 8)? as usize;
        let (mut widths, mut bound) = ([0usize; 16], 0);
        for s in 0..count {
            let at = states + 16 * s;
            let setting = u32_at(d, at + 4)?;
            match u8_at(d, at)? {
                1 if setting >> 13 & 7 == 0 => bound = setting & 0x1fff,
                2 => {
                    for (k, w) in widths.iter_mut().enumerate() {
                        *w = match setting >> (2 * k) & 3 {
                            0 => 0,
                            2 => 1,
                            3 => 2,
                            _ => return refuse("unknown vertex layout"),
                        };
                    }
                }
                _ => {}
            }
            let (first, size) = (u32_at(d, at + 8)?, u32_at(d, at + 12)?);
            if first == 0 || size == 0 {
                continue;
            }
            let mut at = layout + first;
            let (end, stride) = (at + size, widths.iter().sum::<usize>());
            while at < end {
                let op = u8_at(d, at)?;
                match op {
                    0 => at += 1,
                    0x61 => at += 5,
                    0x08 => at += 6,
                    0x80 | 0x90 | 0x98 | 0xa0 => {
                        let n = u16_at(d, at + 1)? as usize;
                        at += 3;
                        let index = |i: usize| -> Result<usize> {
                            let o = at + widths[0] + stride * i;
                            let v = match widths[1] {
                                2 => u16_at(d, o)? as usize,
                                _ => u8_at(d, o)? as usize,
                            };
                            if v < self.raw.len() {
                                Ok(v)
                            } else {
                                refuse("a drawn corner is missing")
                            }
                        };
                        let v = (0..n).map(index).collect::<Result<Vec<_>>>()?;
                        let mut face = |f: [usize; 3]| {
                            self.triangles.push((bound, f.map(|k| v[k])));
                        };
                        match op {
                            0x80 => (0..n / 4).for_each(|q| {
                                face([4 * q, 4 * q + 1, 4 * q + 2]);
                                face([4 * q, 4 * q + 2, 4 * q + 3]);
                            }),
                            0x90 => (0..n / 3).for_each(|q| face([3 * q, 3 * q + 1, 3 * q + 2])),
                            0x98 => (0..n.saturating_sub(2))
                                .for_each(|q| face([q + q % 2, q + 1 - q % 2, q + 2])),
                            _ => (1..n.saturating_sub(1)).for_each(|q| face([0, q, q + 1])),
                        }
                        at += n * stride;
                    }
                    _ => return refuse("unknown drawing command"),
                }
            }
        }
        Ok(())
    }

    /// A corner in game units.
    pub fn point(&self, i: usize) -> [f64; 3] {
        let mut p = self.move_by;
        for (k, v) in p.iter_mut().enumerate() {
            *v += self.raw[i][k] as f64 / self.unit;
        }
        p
    }

    /// Put a corner somewhere else, in the file's own steps.
    pub fn place(&mut self, i: usize, to: [f64; 3]) {
        for (k, v) in to.iter().enumerate() {
            self.raw[i][k] = ((v - self.move_by[k]) * self.unit).round_ties_even() as i64;
        }
    }

    /// The corners of a triangle in game units.
    pub fn face(&self, f: [usize; 3]) -> [[f64; 3]; 3] {
        f.map(|i| self.point(i))
    }
}

// ---- The file --------------------------------------------------------------------------------------------------------
/// A stadium file. Everything not modelled is kept as the original bytes.
#[derive(Clone, Debug)]
pub struct ParkFile {
    data: Vec<u8>,
    /// Offsets of the file's sections.
    pub header: [usize; 16],
    /// The solid park.
    pub collision: Collision,
    sun: Option<Collision>,
    /// Drawn groups of the field.
    pub models: Vec<Model>,
}

impl ParkFile {
    /// Read a whole stadium file.
    pub fn read(data: &[u8]) -> Result<Self> {
        let mut header = [0; 16];
        for (i, v) in header.iter_mut().enumerate() {
            *v = u32_at(data, 4 * i)?;
        }
        let used: Vec<_> = header.iter().copied().filter(|o| *o != 0).collect();
        if header[0] != 0x40 || !used.is_sorted() || used.iter().any(|o| o % 32 != 0) {
            return refuse("not a stadium file");
        }
        if used.last().is_some_and(|o| *o > data.len()) {
            return refuse("the park file is cut short");
        }
        let collision = Collision::read(data, header[2], header[3])?;
        let sun = match header[11] {
            0 => None,
            at => Some(Collision::read(data, at, data.len())?),
        };
        let (actor, geo) = (header[0], header[3]);
        let mut moves = std::collections::BTreeMap::new();
        for i in 0..u16_at(data, actor + 6)? as usize {
            let bone = actor + 0x20 + 0x1c * i;
            let (control, name) = (u32_at(data, bone)?, u16_at(data, bone + 0x14)?);
            let mut by = [0.0; 3];
            if control != 0 {
                if u8_at(data, actor + control)? & !8 != 0 {
                    return refuse("a field model is turned or scaled");
                }
                for (k, v) in by.iter_mut().enumerate() {
                    *v = f32_at(data, actor + control + 32 + 4 * k)?;
                }
            }
            moves.insert(name as usize, by);
        }
        let (count, table) = (u32_at(data, geo + 12)?, u32_at(data, geo + 16)?);
        if count > 64 {
            return refuse("not a stadium file");
        }
        let models = (0..count)
            .map(|i| {
                let Some(by) = moves.get(&i) else {
                    return refuse("a field model has no place");
                };
                Model::read(data, geo + u32_at(data, geo + table + 8 * i)?, *by)
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            data: data.to_vec(),
            header,
            collision,
            sun,
            models,
        })
    }

    /// Write the file again. Without changes this gives the original bytes.
    pub fn bytes(&self) -> Result<Vec<u8>> {
        let mut out = self.data.clone();
        for m in &self.models {
            for (i, v) in m.raw.iter().enumerate() {
                for (k, c) in v.iter().enumerate() {
                    let Ok(c) = i16::try_from(*c) else {
                        return refuse("a drawn corner is out of range");
                    };
                    let at = m.array + 6 * i + 2 * k;
                    out[at..at + 2].copy_from_slice(&c.to_be_bytes());
                }
            }
        }
        if let Some(sun) = &self.sun {
            let mut bytes = sun.bytes()?;
            bytes.resize(bytes.len() + sun.tail, 0);
            out.splice(self.header[11].., bytes);
        }
        let (start, end) = (self.header[2], self.header[3]);
        let mut body = self.collision.bytes()?;
        body.resize(
            if body.len() + self.collision.tail == end - start {
                end - start
            } else {
                body.len().next_multiple_of(32)
            },
            0,
        );
        let size = body.len();
        out.splice(start..end, body);
        // Offsets inside each section are relative to that section, so only the root words move.
        for (i, o) in self.header.iter().enumerate() {
            let o = if *o > start {
                o + size - (end - start)
            } else {
                *o
            };
            out[4 * i..4 * i + 4].copy_from_slice(&(o as u32).to_be_bytes());
        }
        Ok(out)
    }

    /// The file with every drawn corner, the solid park and the section offsets left out. An edit may change nothing else.
    pub fn rest(&self) -> Vec<u8> {
        let mut data = self.data.clone();
        for m in &self.models {
            data[m.array..m.array + 6 * m.raw.len()].fill(0);
        }
        data.drain(self.header[2]..self.header[3]);
        data.drain(..0x40);
        data
    }
}

// ---- The game's ray test ----------------------------------------------------------------------------------------------
/// A triangle to test, with its surface type.
pub type Solid = ([[f64; 3]; 3], u16);

/// The first surface from `a` to `b`, as `didCollideWithBoundingBoxes` and `checkTriangleCollisions` find it.
/// Gives type 0 and no place when nothing is in the way.
pub fn hit<'a>(
    triangles: impl IntoIterator<Item = &'a Solid>,
    a: [f64; 3],
    b: [f64; 3],
) -> (u16, Option<[f64; 3]>) {
    let upright = a[0] == b[0] && a[2] == b[2];
    let axes = if upright {
        [[0.0; 3]; 3]
    } else {
        let look = unit(minus(a, b));
        let right = unit(cross([0.0, 1.0, 0.0], look));
        [right, cross(look, right), look]
    };
    let view = |p: [f64; 3]| {
        if !upright {
            let d = minus(p, a);
            axes.map(|axis| dot(d, axis))
        } else if a[1] - b[1] <= 0.0 {
            [a[0] - p[0], a[2] - p[2], a[1] - p[1]]
        } else {
            [a[0] - p[0], p[2] - a[2], p[1] - a[1]]
        }
    };
    let whole = distance(a, b);
    let (mut best, mut found) = (whole, 0);
    for (corners, kind) in triangles {
        let [p, q, r] = corners.map(view);
        if p[0] * q[1] - q[0] * p[1] < 0.0
            || q[0] * r[1] - r[0] * q[1] < 0.0
            || r[0] * p[1] - p[0] * r[1] < 0.0
        {
            continue;
        }
        let n = cross(minus(q, p), minus(r, q));
        if n[2] == 0.0 {
            continue;
        }
        let d = -dot(n, p) / n[2];
        if 0.0 <= d && d < best {
            (best, found) = (d, *kind);
        }
    }
    if found == 0 {
        return (0, None);
    }
    let mut at = a;
    for k in 0..3 {
        at[k] += (b[k] - a[k]) * best / whole;
    }
    (found, Some(at))
}
