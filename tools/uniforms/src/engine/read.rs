//! Reads one character model from the game: bones, triangles, pictures. Bind pose, upright: +Y up, facing +Z.
use super::{Result, apart, bad};
use mssb_clone_core::texture::{Gpc, decode_texture};
use std::collections::HashMap;
use std::hash::Hasher;

pub type V3 = [f64; 3];
type Mat = [[f64; 4]; 4];

struct R<'a>(&'a [u8]);
impl R<'_> {
    fn b<const N: usize>(&self, o: usize) -> Result<[u8; N]> {
        self.0
            .get(o..o + N)
            .and_then(|v| v.try_into().ok())
            .ok_or_else(|| bad("a character model in this game is cut short"))
    }
    fn u8(&self, o: usize) -> Result<usize> {
        Ok(self.b::<1>(o)?[0] as usize)
    }
    fn u16(&self, o: usize) -> Result<usize> {
        Ok(u16::from_be_bytes(self.b(o)?) as usize)
    }
    fn u32(&self, o: usize) -> Result<usize> {
        Ok(u32::from_be_bytes(self.b(o)?) as usize)
    }
    fn f32(&self, o: usize) -> Result<f64> {
        let v = f32::from_be_bytes(self.b(o)?);
        if v.is_finite() {
            Ok(v as f64)
        } else {
            Err(bad("bad number in a character model"))
        }
    }
    /// `n` numbers of one vector, quantized as `q` says.
    fn vector(&self, o: usize, n: usize, q: usize) -> Result<Vec<f64>> {
        let scale = (1u32 << (q & 15)) as f64;
        (0..n)
            .map(|i| {
                Ok(match q >> 4 {
                    0 => self.u8(o + i)? as f64 / scale,
                    1 => self.u8(o + i)? as u8 as i8 as f64 / scale,
                    2 => self.u16(o + 2 * i)? as f64 / scale,
                    3 => self.u16(o + 2 * i)? as u16 as i16 as f64 / scale,
                    4 => self.f32(o + 4 * i)?,
                    _ => return Err(bad("unknown number format in a character model")),
                })
            })
            .collect()
    }
}
fn width(q: usize) -> usize {
    match q >> 4 {
        0 | 1 => 1,
        2 | 3 => 2,
        _ => 4,
    }
}

fn mul(a: &Mat, b: &Mat) -> Mat {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}
fn rotation(q: &[f64]) -> Mat {
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    [
        [
            1. - 2. * (y * y + z * z),
            2. * (x * y - z * w),
            2. * (x * z + y * w),
            0.,
        ],
        [
            2. * (x * y + z * w),
            1. - 2. * (x * x + z * z),
            2. * (y * z - x * w),
            0.,
        ],
        [
            2. * (x * z - y * w),
            2. * (y * z + x * w),
            1. - 2. * (x * x + y * y),
            0.,
        ],
        [0., 0., 0., 1.],
    ]
}
fn scaling(v: &[f64]) -> Mat {
    [
        [v[0], 0., 0., 0.],
        [0., v[1], 0., 0.],
        [0., 0., v[2], 0.],
        [0., 0., 0., 1.],
    ]
}
fn quat(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}
fn unit4(q: [f64; 4]) -> [f64; 4] {
    let l = q.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-12);
    q.map(|x| x / l)
}

pub struct Bone {
    pub id: usize,
    /// Position in `Model::bones`.
    pub parent: Option<usize>,
    pub head: V3,
}
/// One picture of the model, as the game holds it.
pub struct Tex {
    pub index: usize,
    pub w: usize,
    pub h: usize,
    pub wrap: [u8; 2],
    pub rgba: Vec<u8>,
    /// The file name Rio 2.3.0 asks for.
    pub name: String,
    /// The name with the code for every character on its own, for a picture that others share.
    pub own_name: Option<String>,
}
pub struct Model {
    pub bones: Vec<Bone>,
    pub pos: Vec<V3>,
    pub nrm: Vec<V3>,
    pub uv: Vec<[f64; 2]>,
    pub joints: Vec<[u16; 8]>,
    pub weights: Vec<[f64; 8]>,
    pub tri: Vec<[usize; 3]>,
    /// Picture of each triangle.
    pub tex: Vec<Option<usize>>,
    /// Color of each triangle without a picture.
    pub color: Vec<[u8; 3]>,
    pub pics: Vec<Tex>,
}
impl Model {
    pub fn pic(&self, i: usize) -> Option<&Tex> {
        self.pics.iter().find(|t| t.index == i)
    }
}

struct RawBone {
    parent: Option<usize>,
    next: Option<usize>,
    child: Option<usize>,
    geometry: usize,
    id: usize,
    control: usize,
}

fn xx(b: &[u8]) -> u64 {
    let mut h = xxhash_rust::xxh64::Xxh64::new(0);
    h.write(b);
    h.finish()
}
/// The name the emulator will ask for (Dolphin's rule, checked against Rio 2.3.0).
fn texture_name(g: &Gpc, t: &mssb_clone_core::texture::Texture) -> Result<String> {
    name_of(g, t, &g.data[t.data..t.data + t.size])
}
fn name_of(g: &Gpc, t: &mssb_clone_core::texture::Texture, data: &[u8]) -> Result<String> {
    let palette = match t.fmt {
        8 | 9 => {
            let (mut lo, mut hi) = (255usize, 0usize);
            for &b in data {
                for n in if t.fmt == 8 { [b >> 4, b & 15] } else { [b, b] } {
                    lo = lo.min(n as usize);
                    hi = hi.max(n as usize);
                }
            }
            let p = g
                .data
                .get(t.tlut + 2 * lo..t.tlut + 2 * hi + 2)
                .ok_or_else(|| bad("a palette in this game is cut short"))?;
            format!("_{:016x}", xx(p))
        }
        _ => String::new(),
    };
    let mip = if g.data[t.hdr + 14] < 2 { "" } else { "_m" };
    Ok(format!(
        "tex1_{}x{}{mip}_{:016x}{palette}_{}",
        t.w,
        t.h,
        xx(data),
        t.fmt
    ))
}
/// The names that the known player tag codes give to a model's pictures, for all 18 places of the two lineups: the 65-line league code
/// (bits in the first color block) and the two older ones (byte 7).
pub fn tagged_names(body: Vec<u8>) -> Result<Vec<String>> {
    const ROWS: [u32; 18] = [
        0x40, 0x41, 0x61, 0x10000, 0x10001, 0x10041, 0x10061, 0x200021, 0x210001, 0x210021,
        0x210060, 0x400021, 0x400061, 0x410021, 0x410060, 0x600001, 0x600061, 0x610021,
    ];
    let g = Gpc::new(body)?;
    let mut out = vec![];
    for t in &g.textures {
        let stock = &g.data[t.data..t.data + t.size];
        if stock.len() < 8 {
            continue;
        }
        let mut data = stock.to_vec();
        for (row, bits) in ROWS.iter().enumerate() {
            for first in [0x10, 0xA0] {
                data[..8].copy_from_slice(&stock[..8]);
                data[7] = first + row as u8;
                out.push(name_of(&g, t, &data)?);
            }
            data[..8].copy_from_slice(&stock[..8]);
            if t.fmt == 14 {
                let w = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                let keep = if w >> 16 > w & 0xFFFF {
                    0x0800_0000
                } else {
                    0x800
                };
                data[..4].copy_from_slice(&((w & !0x0861_0861) | keep | bits).to_be_bytes());
            } else if t.fmt == 8 {
                (0..8).for_each(|i| data[i] = data[i] & 0xFE | ((row + 0x10) >> (7 - i)) as u8 & 1);
            } else {
                continue;
            }
            out.push(name_of(&g, t, &data)?);
        }
    }
    Ok(out)
}
fn picture(g: &Gpc, t: &mssb_clone_core::texture::Texture, id: usize) -> Result<Tex> {
    let bytes = t.bytes(&g.data)?;
    let rgb = decode_texture(&bytes, t)?;
    let mut rgba: Vec<u8> = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|c| [c[0], c[1], c[2], 255])
        .collect();
    if t.fmt == 14 {
        let mut blocks = bytes.as_chunks::<8>().0.iter();
        for by in (0..t.h).step_by(8) {
            for bx in (0..t.w).step_by(8) {
                for (sy, sx) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
                    let Some(b) = blocks.next() else { continue };
                    let (c0, c1) = (
                        u16::from_be_bytes([b[0], b[1]]),
                        u16::from_be_bytes([b[2], b[3]]),
                    );
                    let bits = u32::from_be_bytes([b[4], b[5], b[6], b[7]]);
                    if c0 > c1 {
                        continue;
                    }
                    for i in 0..16 {
                        let (x, y) = (bx + sx + i % 4, by + sy + i / 4);
                        if (bits >> (30 - 2 * i)) & 3 == 3 && x < t.w && y < t.h {
                            rgba[(y * t.w + x) * 4 + 3] = 0;
                        }
                    }
                }
            }
        }
    }
    Ok(Tex {
        index: t.index,
        w: t.w,
        h: t.h,
        wrap: [g.data[t.hdr + 12].min(2), g.data[t.hdr + 13].min(2)],
        rgba,
        own_name: if t.fmt == 14 && apart::marked(id, t.index) {
            let mut data = g.data[t.data..t.data + t.size].to_vec();
            apart::mark(&mut data, id);
            Some(name_of(g, t, &data)?)
        } else {
            None
        },
        name: texture_name(g, t)?,
    })
}

fn triangles(op: u8, n: usize) -> Vec<[usize; 3]> {
    match op & 0xF8 {
        0x80 => (0..n / 4)
            .flat_map(|q| {
                let q = q * 4;
                [[q, q + 2, q + 1], [q, q + 3, q + 2]]
            })
            .collect(),
        0x90 => (0..n / 3).map(|t| [3 * t, 3 * t + 2, 3 * t + 1]).collect(),
        0x98 => (2..n)
            .map(|i| {
                if i % 2 == 0 {
                    [i - 2, i, i - 1]
                } else {
                    [i - 1, i, i - 2]
                }
            })
            .collect(),
        _ => (2..n).map(|i| [0, i, i - 1]).collect(),
    }
}

type Influence = ([u16; 8], [f64; 8]);
fn skin(r: &R, count: usize) -> Result<Vec<Option<Influence>>> {
    let s = r.u32(12)?;
    let mut raw: Vec<Vec<(usize, usize)>> = vec![Vec::new(); count];
    let mut put = |v: usize, b: usize, w: usize| -> Result<()> {
        raw.get_mut(v)
            .ok_or_else(|| bad("bad skin data in a character model"))?
            .push((b, w));
        Ok(())
    };
    let (n1, n2, na) = (r.u16(s)?, r.u16(s + 2)?, r.u16(s + 4)?);
    let (p1, p2, pa) = (r.u32(s + 8)?, r.u32(s + 12)?, r.u32(s + 16)?);
    for i in 0..n1 {
        let o = s + p1 + i * 0x40 + 0x30;
        let start = (r.u32(o + 4)? + r.u8(o + 12)?) / 12;
        for j in 0..r.u16(o + 10)? {
            put(start + j, r.u16(o + 8)?, 255)?;
        }
    }
    for i in 0..n2 {
        let o = s + p2 + i * 0x74 + 0x60;
        let (weights, start) = (s + r.u32(o + 4)?, (r.u32(o + 8)? + r.u8(o + 18)?) / 12);
        for j in 0..r.u16(o + 16)? {
            put(start + j, r.u16(o + 12)?, r.u8(weights + 2 * j)?)?;
            put(start + j, r.u16(o + 14)?, r.u8(weights + 2 * j + 1)?)?;
        }
    }
    for i in 0..na {
        let o = s + pa + i * 0x44 + 0x30;
        let (ids, weights) = (s + r.u32(o + 4)?, s + r.u32(o + 12)?);
        for j in 0..r.u16(o + 18)? {
            put(r.u16(ids + 2 * j)?, r.u16(o + 16)?, r.u8(weights + j)?)?;
        }
    }
    Ok(raw
        .into_iter()
        .map(|v| {
            let total: usize = v.iter().map(|x| x.1).sum();
            (total > 0).then(|| {
                let (mut j, mut w) = ([0u16; 8], [0f64; 8]);
                for (k, (b, x)) in v.iter().take(8).enumerate() {
                    j[k] = *b as u16;
                    w[k] = *x as f64 / total as f64;
                }
                (j, w)
            })
        })
        .collect())
}

fn layout(r: &R) -> Result<(usize, Option<usize>, usize, Vec<RawBone>)> {
    let at = r.u32(4)?;
    let count = r.u16(at + 6)?;
    let link = |p: usize| -> Result<Option<usize>> {
        match p {
            0 => Ok(None),
            p if p >= 0x20 && (p - 0x20) / 0x1C < count => Ok(Some((p - 0x20) / 0x1C)),
            _ => Err(bad("bad bone link in a character model")),
        }
    };
    let bones = (0..count)
        .map(|i| {
            let b = at + 0x20 + i * 0x1C;
            Ok(RawBone {
                control: r.u32(b)?,
                next: link(r.u32(b + 8)?)?,
                parent: link(r.u32(b + 12)?)?,
                child: link(r.u32(b + 16)?)?,
                geometry: r.u16(b + 20)?,
                id: r.u16(b + 22)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok((at, link(r.u32(at + 12)?)?, r.u16(at + 20)?, bones))
}
/// The game's own order: a walk down the bone tree.
fn walk(b: &[RawBone], mut at: Option<usize>, out: &mut Vec<usize>) -> Result<()> {
    while let Some(i) = at {
        if out.contains(&i) {
            return Err(bad("the bones of a character model go in a circle"));
        }
        out.push(i);
        walk(b, b[i].child, out)?;
        at = b[i].next;
    }
    Ok(())
}
/// Rest transform and folded leaf scale of every bone.
fn rest(r: &R, at: usize, bones: &[RawBone], order: &[usize]) -> Result<Vec<(Mat, [f64; 3])>> {
    let mut out: Vec<Option<(Mat, [f64; 3])>> = (0..bones.len()).map(|_| None).collect();
    for &i in order {
        let b = &bones[i];
        let (mut t, mut q, mut s, mut a) = ([0.; 3], [0., 0., 0., 1.], [1.; 3], [0., 0., 0., 1.]);
        if b.control != 0 {
            let o = at + b.control;
            let kind = r.u8(o)?;
            let f = |k: usize| r.f32(o + k);
            if kind & 1 != 0 {
                s = [f(4)?, f(8)?, f(12)?];
            }
            if kind & 4 != 0 {
                q = unit4([f(16)?, f(20)?, f(24)?, f(28)?]);
            } else if kind & 2 != 0 {
                let [x, y, z] = [f(16)?, f(20)?, f(24)?].map(|d| d.to_radians() / 2.);
                let (qx, qy, qz) = (
                    [x.sin(), 0., 0., x.cos()],
                    [0., y.sin(), 0., y.cos()],
                    [0., 0., z.sin(), z.cos()],
                );
                q = unit4(quat(quat(qz, qy), qx));
            }
            if kind & 8 != 0 {
                t = [f(32)?, f(36)?, f(40)?];
            }
            if kind & 0x20 != 0 {
                a = unit4([f(44)?, f(48)?, f(52)?, f(56)?]);
            }
        }
        let turned = a[..3].iter().any(|&x| x != 0.);
        let mut fold = [1.; 3];
        if b.child.is_none() && s != [1.; 3] && (!turned || (s[0] == s[1] && s[1] == s[2])) {
            fold = s;
            s = [1.; 3];
        }
        if b.parent.is_none() {
            t = [t[0], -t[1], -t[2]];
            q = quat([1., 0., 0., 0.], q);
        }
        let mut m = [
            [1., 0., 0., t[0]],
            [0., 1., 0., t[1]],
            [0., 0., 1., t[2]],
            [0., 0., 0., 1.],
        ];
        for part in [
            rotation(&q),
            rotation(&a),
            scaling(&s),
            rotation(&[-a[0], -a[1], -a[2], a[3]]),
        ] {
            m = mul(&m, &part);
        }
        if let Some(p) = b.parent {
            let up = out[p]
                .as_ref()
                .ok_or_else(|| bad("a bone comes before its parent"))?
                .0;
            m = mul(&up, &m);
        }
        out[i] = Some((m, fold));
    }
    out.into_iter()
        .map(|v| v.ok_or_else(|| bad("a bone is not part of the skeleton")))
        .collect()
}
fn inverse3(m: &Mat) -> [[f64; 3]; 3] {
    let [a, b, c, _] = m[0];
    let [d, e, f, _] = m[1];
    let [g, h, i, _] = m[2];
    let k = [
        [e * i - f * h, c * h - b * i, b * f - c * e],
        [f * g - d * i, a * i - c * g, c * d - a * f],
        [d * h - e * g, b * g - a * h, a * e - b * d],
    ];
    let det = a * k[0][0] + b * k[1][0] + c * k[2][0];
    k.map(|r| r.map(|x| x / if det.abs() < 1e-12 { 1e-12 } else { det }))
}
fn det3(m: &Mat) -> f64 {
    let [a, b, c, _] = m[0];
    a * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - b * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + c * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}

/// `id`: the character it belongs to, for the names of its pictures.
pub fn read(body: Vec<u8>, id: usize) -> Result<Model> {
    let g = Gpc::new(body)?;
    let r = R(&g.data);
    let (at, root, skin_id, raw) = layout(&r)?;
    let mut order = Vec::new();
    walk(&raw, root, &mut order)?;
    let poses = rest(&r, at, &raw, &order)?;
    let place: HashMap<usize, usize> = order.iter().enumerate().map(|(k, &i)| (i, k)).collect();
    let mut owner = HashMap::new();
    for (i, b) in raw.iter().enumerate() {
        if b.geometry != 0xFFFF {
            owner.entry(b.geometry).or_insert(i);
        }
    }
    let mut m = Model {
        bones: order
            .iter()
            .map(|&i| Bone {
                id: raw[i].id,
                parent: raw[i].parent.and_then(|p| place.get(&p).copied()),
                head: std::array::from_fn(|q| poses[i].0[q][3]),
            })
            .collect(),
        pos: vec![],
        nrm: vec![],
        uv: vec![],
        joints: vec![],
        weights: vec![],
        tri: vec![],
        tex: vec![],
        color: vec![],
        pics: g
            .textures
            .iter()
            .map(|t| picture(&g, t, id))
            .collect::<Result<_>>()?,
    };
    let geo = r.u32(8)?;
    let (count, table) = (r.u32(geo + 12)?, r.u32(geo + 16)?);
    for d in 0..count.min(1024) {
        let l = geo + r.u32(geo + table + 8 * d)?;
        let (p, c, t, n, s) = (
            r.u32(l)?,
            r.u32(l + 4)?,
            r.u32(l + 8)?,
            r.u32(l + 12)?,
            r.u32(l + 16)?,
        );
        if p == 0 || s == 0 {
            continue;
        }
        let array = |o: usize| -> Result<(usize, usize, usize, usize)> {
            Ok((
                l + r.u32(l + o)?,
                r.u16(l + o + 4)?,
                r.u8(l + o + 6)?,
                r.u8(l + o + 7)?,
            ))
        };
        let (pa, pn, pq, pc) = array(p)?;
        let vector = |a: usize, i: usize, comps: usize, q: usize| {
            r.vector(a + i * comps * width(q), comps, q)
        };
        let positions = (0..pn)
            .map(|i| vector(pa, i, pc, pq))
            .collect::<Result<Vec<_>>>()?;
        let normals = if n != 0 && pc != 6 {
            let (a, k, q, comps) = array(n)?;
            (0..k)
                .map(|i| vector(a, i, comps, q))
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![]
        };
        let uvs = if t != 0 && r.u8(l + 20)? != 0 {
            let (a, k, q, comps) = array(t)?;
            (0..k)
                .map(|i| vector(a, i, comps, q))
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![]
        };
        let colors = if c != 0 {
            let (a, k, q, _) = array(c)?;
            let size = [2, 3, 4, 2, 3, 4][(q >> 4).min(5)];
            (0..k)
                .map(|i| r.u16(a + i * size))
                .collect::<Result<Vec<_>>>()?
        } else {
            vec![]
        };
        let skinned = d == skin_id;
        let influence = if skinned { skin(&r, pn)? } else { vec![] };
        let bone = owner.get(&d).copied();
        let (mut texture, mut vcd) = (None, 0usize);
        for j in 0..r.u16(l + s + 8)? {
            let st = l + r.u32(l + s + 4)? + 16 * j;
            let (id, setting, prim, size) =
                (r.u8(st)?, r.u32(st + 4)?, r.u32(st + 8)?, r.u32(st + 12)?);
            if id == 1 && (setting >> 13) & 7 == 0 {
                texture = Some(setting & 0x1FFF);
            }
            if id == 2 {
                vcd = setting;
            }
            if prim == 0 {
                continue;
            }
            let wide: Vec<usize> = (0..16)
                .map(|k| [0, 1, 1, 2][(vcd >> (2 * k)) & 3])
                .collect();
            let stride: usize = wide.iter().sum();
            let (mut at, end) = (l + prim, l + prim + size);
            while at < end {
                let op = r.u8(at)? as u8;
                match op {
                    0 => at += 1,
                    0x61 => at += 5,
                    0x08 => at += 6,
                    0x80..=0xA7 => {
                        let n = r.u16(at + 1)?;
                        at += 3;
                        let first = m.pos.len();
                        let Some(owner) = (if skinned { Some(usize::MAX) } else { bone }) else {
                            at += n * stride;
                            continue;
                        };
                        let mut shade = Vec::with_capacity(n);
                        for v in 0..n {
                            let mut o = at + v * stride;
                            let mut ix = [None; 16];
                            for k in 0..16 {
                                ix[k] = match wide[k] {
                                    0 => None,
                                    1 => Some(r.u8(o)?),
                                    _ => Some(r.u16(o)?),
                                };
                                o += wide[k];
                            }
                            let oops = || bad("a triangle in a character model points nowhere");
                            let pi = ix[1].ok_or_else(oops)?;
                            let raw = positions.get(pi).ok_or_else(oops)?;
                            let mut x = [raw[0], raw[1], raw[2]];
                            let mut nn = if pc == 6 {
                                let from = &positions[ix[2].unwrap_or(pi).min(pn - 1)];
                                [from[3], from[4], from[5]]
                            } else {
                                normals
                                    .get(ix[2].unwrap_or(pi))
                                    .map_or([0.; 3], |v| [v[0], v[1], v[2]])
                            };
                            let (mut js, mut ws) = ([0u16; 8], [0f64; 8]);
                            if skinned {
                                x = [x[0], -x[1], -x[2]];
                                nn = [nn[0], -nn[1], -nn[2]];
                                (js, ws) = influence[pi].ok_or_else(oops)?;
                            } else {
                                let (w, f) = &poses[owner];
                                let k = mul(w, &scaling(f));
                                let y = x;
                                x = std::array::from_fn(|a| {
                                    k[a][0] * y[0] + k[a][1] * y[1] + k[a][2] * y[2] + k[a][3]
                                });
                                let inv = inverse3(&k);
                                let y = nn;
                                nn =
                                    std::array::from_fn(|a| (0..3).map(|q| y[q] * inv[q][a]).sum());
                                js[0] = place[&owner] as u16;
                                ws[0] = 1.;
                            }
                            let len = nn.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
                            m.pos.push(x);
                            m.nrm.push(nn.map(|v| v / len));
                            m.uv.push(
                                ix[5]
                                    .and_then(|i| uvs.get(i))
                                    .map_or([0.; 2], |v| [v[0], v[1]]),
                            );
                            m.joints.push(js);
                            m.weights.push(ws);
                            shade
                                .push(ix[3].and_then(|i| colors.get(i)).copied().unwrap_or(0xFFFF));
                        }
                        let flip =
                            !skinned && det3(&mul(&poses[owner].0, &scaling(&poses[owner].1))) < 0.;
                        for t in triangles(op, n) {
                            let c = shade[t[0]];
                            let color = [
                                (c >> 11) * 255 / 31,
                                (c >> 5 & 63) * 255 / 63,
                                (c & 31) * 255 / 31,
                            ];
                            let t = t.map(|k| k + first);
                            m.tri.push(if flip { [t[0], t[2], t[1]] } else { t });
                            m.tex.push(texture);
                            m.color.push(color.map(|v| v as u8));
                        }
                        at += n * stride;
                    }
                    _ => return Err(bad("unknown drawing command in a character model")),
                }
            }
        }
    }
    if m.tri.is_empty() {
        return Err(bad("a character model has no triangles"));
    }
    Ok(m)
}
