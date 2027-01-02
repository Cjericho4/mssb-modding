//! Picture work: resizing, compression, recolouring, colour tables. Resizing and laying over follow the arithmetic of the Pillow library.
use crate::bytes::*;
use crate::fail::*;
use crate::gpc::{self, Tex};
use crate::job::*;
use crate::num::*;
use crate::sluggers::Picture;
use std::collections::{BTreeMap, HashMap};

/// A picture with fractions: red, green, blue, transparency, 0 to 255.
#[derive(Clone)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[f64; 4]>,
}
impl From<&Picture> for Img {
    fn from(p: &Picture) -> Img {
        Img { w: p.w, h: p.h, px: p.px.iter().map(|c| c.map(|x| x as f64)).collect() }
    }
}

// ---- resizing ----

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Lanczos,
    Box,
}
fn sinc(x: f64) -> f64 {
    if x == 0.0 { 1.0 } else { sin(x * PI) / (x * PI) }
}
/// For every new pixel: the first old one, and the shares.
fn shares(old: usize, new: usize, kind: Kind) -> Vec<(usize, Vec<f64>)> {
    let scale = old as f64 / new as f64;
    let wide = scale.max(1.0);
    let reach = wide * if kind == Kind::Lanczos { 3.0 } else { 0.5 };
    (0..new)
        .map(|i| {
            let centre = (i as f64 + 0.5) * scale;
            let a = (centre - reach + 0.5).max(0.0) as usize;
            let b = ((centre + reach + 0.5) as usize).min(old);
            let one = |x: usize| {
                let x = (x as f64 - centre + 0.5) * (1.0 / wide);
                match kind {
                    Kind::Lanczos if (-3.0..3.0).contains(&x) => sinc(x) * sinc(x / 3.0),
                    Kind::Box if x > -0.5 && x <= 0.5 => 1.0,
                    _ => 0.0,
                }
            };
            let w: Vec<f64> = (a..b).map(one).collect();
            let total = w.iter().fold(0.0, |a, x| a + x);
            (a, w.iter().map(|x| x / total).collect())
        })
        .collect()
}
fn flip<T: Copy>(a: &[T], w: usize) -> Vec<T> {
    let h = a.len() / w;
    (0..w).flat_map(|x| (0..h).map(move |y| (x, y))).map(|(x, y)| a[y * w + x]).collect()
}
/// One direction: `a` has rows of length `w`; the number of rows changes.
fn rows<T: Copy>(a: &[T], w: usize, new: usize, kind: Kind, add: impl Fn(&[(T, f64)]) -> T) -> Vec<T> {
    let old = a.len() / w;
    if old == new {
        return a.to_vec();
    }
    let mut out = Vec::with_capacity(new * w);
    for (first, s) in shares(old, new, kind) {
        for x in 0..w {
            out.push(add(&s.iter().enumerate().map(|(k, s)| (a[(first + k) * w + x], *s)).collect::<Vec<_>>()));
        }
    }
    out
}
fn both<T: Copy>(a: &[T], w: usize, to: (usize, usize), kind: Kind, add: impl Fn(&[(T, f64)]) -> T + Copy) -> Vec<T> {
    let h = a.len() / w;
    let a = flip(&rows(&flip(a, w), h, to.0, kind, add), h);
    rows(&a, to.0, to.1, kind, add)
}
/// Fractions, kept in single precision between the two directions.
fn resize(a: &[f64], w: usize, to: (usize, usize)) -> Vec<f64> {
    let a: Vec<f32> = a.iter().map(|x| *x as f32).collect();
    let r = both(&a, w, to, Kind::Lanczos, |v| v.iter().fold(0.0f64, |s, (x, k)| s + *x as f64 * k) as f32);
    r.into_iter().map(|x| x as f64).collect()
}
/// Whole numbers from 0 to 255.
pub fn resize8(a: &[u8], w: usize, to: (usize, usize), kind: Kind) -> Vec<u8> {
    both(a, w, to, kind, |v| {
        let one = |k: f64| (k * (1 << 22) as f64 + if k >= 0.0 { 0.5 } else { -0.5 }) as i64;
        (v.iter().fold(1i64 << 21, |s, (x, k)| s + *x as i64 * one(*k)) >> 22).clamp(0, 255) as u8
    })
}
fn div255(x: u32) -> u32 {
    ((x >> 8) + x) >> 8
}
/// Clear pixels must not bleed into the others.
pub fn resize_rgba(p: &Picture, w: usize, h: usize) -> Picture {
    let layer = |k: usize| {
        let v: Vec<u8> = p.px.iter().map(|c| if k < 3 { div255(c[k] as u32 * c[3] as u32 + 128) as u8 } else { c[3] }).collect();
        resize8(&v, p.w, (w, h), Kind::Lanczos)
    };
    let l = [layer(0), layer(1), layer(2), layer(3)];
    let px = (0..w * h).map(|i| {
        let a = l[3][i] as u32;
        let c = |k: usize| if a == 0 || a == 255 { l[k][i] } else { (255 * l[k][i] as u32 / a).min(255) as u8 };
        [c(0), c(1), c(2), a as u8]
    });
    Picture { w, h, px: px.collect() }
}
/// One picture laid over another.
pub fn over(front: &Picture, back: &Picture) -> Picture {
    let px = front.px.iter().zip(&back.px).map(|(f, b)| {
        let (fa, ba) = (f[3] as u32, b[3] as u32);
        if fa == 0 {
            return *b;
        }
        let whole = fa * 255 + ba * (255 - fa);
        let c1 = fa * 255 * 255 * 128 / whole;
        let c2 = 255 * 128 - c1;
        let c = |k: usize| (div255(f[k] as u32 * c1 + b[k] as u32 * c2 + (128 << 7)) >> 7) as u8;
        [c(0), c(1), c(2), div255(whole + 128) as u8]
    });
    Picture { w: front.w, h: front.h, px: px.collect() }
}
/// Every pixel becomes the largest value within `r` steps.
pub fn spread(a: &[u8], w: usize, r: usize) -> Vec<u8> {
    let line = |a: &[u8], w: usize| -> Vec<u8> { a.chunks(w).flat_map(|l| (0..w).map(move |x| *l[x.saturating_sub(r)..(x + r + 1).min(w)].iter().max().unwrap())).collect() };
    let h = a.len() / w;
    flip(&line(&flip(&line(a, w), w), h), h)
}

// ---- compression: 4 x 4 pixels share two colours of 16 bits and mixtures of them ----

const SEE: [f64; 3] = [0.30, 0.59, 0.11]; // how strongly the eye sees red, green and blue

fn to565(c: V3) -> u16 {
    let q = |x: f64, most: f64| round(snap(snap(x.clamp(0.0, 255.0)) * most / 255.0)) as u16;
    q(c[0], 31.0) << 11 | q(c[1], 63.0) << 5 | q(c[2], 31.0)
}
fn from565(v: u16) -> V3 {
    let (r, g, b) = (v >> 11, v >> 5 & 63, v & 31);
    [(r << 3 | r >> 2) as f64, (g << 2 | g >> 4) as f64, (b << 3 | b >> 2) as f64]
}
fn mixtures(v0: u16, v1: u16, hole: bool) -> Vec<V3> {
    let (a, b) = (from565(v0), from565(v1));
    let m = |p: f64, q: f64, d: f64| [0, 1, 2].map(|k| ((p * a[k] + q * b[k]) / d).floor());
    if hole { vec![a, b, m(1.0, 1.0, 2.0)] } else { vec![a, b, m(2.0, 1.0, 3.0), m(1.0, 2.0, 3.0)] }
}
/// Best mixture for a pixel, and how far off it is.
fn best(p: V3, of: &[V3]) -> (usize, f64) {
    let far = |c: &V3| {
        snap(
            (0..3)
                .map(|k| {
                    let d = (p[k] - c[k]) * SEE[k].sqrt();
                    d * d
                })
                .sum(),
        )
    };
    let mut b = (0, far(&of[0]));
    for (i, c) in of.iter().enumerate().skip(1) {
        let d = far(c);
        if d < b.1 {
            b = (i, d);
        }
    }
    b
}
/// The direction in which the colours differ most, found by turning the axes step by step (Jacobi).
fn main_axis(d: &[V3]) -> V3 {
    let mut s = [0, 1, 2].map(|i| [0, 1, 2].map(|j| d.iter().map(|r| r[i] * r[j]).sum::<f64>()));
    let mut v = EYE;
    for _ in 0..12 {
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            if s[p][q].abs() < 1e-30 {
                continue;
            }
            let h = (s[q][q] - s[p][p]) / (2.0 * s[p][q]);
            let t = if h >= 0.0 { 1.0 } else { -1.0 } / (h.abs() + (h * h + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let n = t * c;
            let turn = |x: f64, y: f64| (c * x - n * y, n * x + c * y);
            for r in &mut s {
                (r[p], r[q]) = turn(r[p], r[q]);
            }
            for k in 0..3 {
                (s[p][k], s[q][k]) = turn(s[p][k], s[q][k]);
            }
            for r in &mut v {
                (r[p], r[q]) = turn(r[p], r[q]);
            }
        }
    }
    let first = |w: V3| (0..3).fold(0, |b, k| if w[k] > w[b] { k } else { b });
    let i = first([0, 1, 2].map(|k| snap(s[k][k])));
    let a = [v[0][i], v[1][i], v[2][i]];
    scale(a, if a[first(a.map(|x| snap(x.abs())))] >= 0.0 { 1.0 } else { -1.0 })
}
/// The two end colours that give the pixels best, if pixel i is made of `a[i]` parts of the first and the rest of the second.
fn two_ends(a: &[f64], p: &[V3]) -> [V3; 2] {
    let (mut aa, mut ab, mut bb, mut x, mut y) = (0.0, 0.0, 0.0, [0.0; 3], [0.0; 3]);
    for (u, p) in a.iter().zip(p) {
        let v = 1.0 - u;
        (aa, ab, bb) = (aa + u * u, ab + u * v, bb + v * v);
        (x, y) = (add(x, scale(*p, *u)), add(y, scale(*p, v)));
    }
    let d = aa * bb - ab * ab;
    [[0, 1, 2].map(|k| (bb * x[k] - ab * y[k]) / d), [0, 1, 2].map(|k| (aa * y[k] - ab * x[k]) / d)]
}
fn fit(p: &[V3], hole: bool) -> [u16; 2] {
    let see = SEE.map(f64::sqrt);
    let n = p.len() as f64;
    let mean = scale(p.iter().fold([0.0; 3], |a, b| add(a, *b)), 1.0 / n);
    let d: Vec<V3> = p.iter().map(|c| [0, 1, 2].map(|k| (c[k] - mean[k]) * see[k])).collect();
    let axis = if p.len() > 1 { main_axis(&d) } else { [1.0, 0.0, 0.0] };
    let along: Vec<f64> = d.iter().map(|v| dot(*v, axis)).collect();
    let end = |t: f64| to565([0, 1, 2].map(|k| mean[k] + axis[k] * t / see[k]));
    let parts: &[f64] = if hole { &[1.0, 0.0, 0.5] } else { &[1.0, 0.0, 2.0 / 3.0, 1.0 / 3.0] };
    let score = |v: [u16; 2]| {
        let of = mixtures(v[0], v[1], hole);
        let b: Vec<(usize, f64)> = p.iter().map(|c| best(*c, &of)).collect();
        (b.iter().map(|x| x.1).sum::<f64>(), b)
    };
    let mut v = [end(along.iter().copied().fold(f64::MIN, f64::max)), end(along.iter().copied().fold(f64::MAX, f64::min))];
    let mut found: Option<(f64, [u16; 2])> = None;
    for turn in 0..6 {
        let (s, choice) = score(v);
        if found.is_none_or(|b| s < b.0 - 1e-6) {
            found = Some((s, v));
        } else if turn > 1 {
            break;
        }
        let a: Vec<f64> = choice.iter().map(|c| parts[c.0]).collect();
        if a.iter().all(|x| *x == a[0]) {
            break;
        }
        v = two_ends(&a, p).map(to565);
    }
    // small steps of the two colours, as long as they help
    let (mut s, mut v) = found.unwrap();
    let mut going = s > 1.0;
    while going {
        going = false;
        for k in 0..2 {
            for (shift, most) in [(11, 31), (5, 63), (0, 31)] {
                for up in [true, false] {
                    let f = v[k] >> shift & most;
                    if (up && f == most) || (!up && f == 0) {
                        continue;
                    }
                    let mut w = v;
                    w[k] = if up { w[k] + (1 << shift) } else { w[k] - (1 << shift) };
                    let new = score(w).0;
                    if new < s - 1e-6 {
                        (s, v, going) = (new, w, true);
                    }
                }
            }
        }
    }
    v
}
pub fn compress(im: &Img) -> Vec<u8> {
    let mut out = Vec::with_capacity(im.w * im.h / 2);
    for y in (0..im.h).step_by(8) {
        for x in (0..im.w).step_by(8) {
            for (sy, sx) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
                let b: [[f64; 4]; 16] = std::array::from_fn(|i| im.px[(y + sy + i / 4) * im.w + x + sx + i % 4]);
                let seen: Vec<V3> = b.iter().filter(|c| c[3] >= 128.0).map(|c| [c[0], c[1], c[2]]).collect();
                if seen.is_empty() {
                    out.extend([0, 0, 0, 0, 255, 255, 255, 255]);
                    continue;
                }
                let hole = seen.len() < 16;
                let mut v = fit(&seen, hole);
                // which colour is larger tells the console whether there are holes
                if (hole && v[0] > v[1]) || (!hole && v[0] < v[1]) {
                    v.swap(0, 1);
                }
                out.extend(v.iter().flat_map(|c| c.to_be_bytes()));
                let of = mixtures(v[0], v[1], hole);
                let bits = b.iter().fold(0u32, |n, c| n << 2 | if c[3] < 128.0 { 3 } else { best([c[0], c[1], c[2]], &of).0 as u32 });
                out.extend(if !hole && v[0] == v[1] { 0 } else { bits }.to_be_bytes());
            }
        }
    }
    out
}

/// Black with sixteen steps of how solid it is: 8 x 4 pixels in a block, a byte each.
fn clear_black(im: &Img, w: usize, h: usize) -> Vec<u8> {
    let a = resize(&im.px.iter().map(|c| c[3]).collect::<Vec<_>>(), im.w, (w, h));
    let blocks = (0..h).step_by(4).flat_map(|y| (0..w).step_by(8).map(move |x| (x, y)));
    blocks.flat_map(|(x, y)| (0..32).map(move |k| (y + k / 8) * w + x + k % 8)).map(|i| ((snap(a[i]).clamp(0.0, 255.0) * 15.0 / 255.0 + 0.5) as u8) << 4).collect()
}

// ---- the pictures of a body ----

/// Smaller, with a little more edge if wanted.
fn shrink(im: &Img, w: usize, h: usize, sharp: f64) -> Img {
    if (im.w, im.h) == (w, h) {
        return im.clone();
    }
    let solid = |c: &[f64; 4]| if c[3] >= 128.0 { 1.0 } else { 0.0 };
    let layer = |k: usize| resize(&im.px.iter().map(|c| if k < 3 { c[k] * solid(c) } else { solid(c) * 255.0 }).collect::<Vec<_>>(), im.w, (w, h));
    let alpha: Vec<f64> = layer(3).iter().map(|x| (x / 255.0).clamp(0.0, 1.0)).collect();
    let mut c = [0, 1, 2].map(|k| layer(k).iter().zip(&alpha).map(|(x, a)| x / a.max(0.02)).collect::<Vec<f64>>());
    if sharp != 0.0 {
        for l in &mut c {
            let soft = blur(l, w);
            l.iter_mut().zip(soft).for_each(|(x, s)| *x += sharp * (*x - s));
        }
    }
    let px = (0..w * h).map(|i| [c[0][i].clamp(0.0, 255.0), c[1][i].clamp(0.0, 255.0), c[2][i].clamp(0.0, 255.0), if snap(alpha[i]) >= 0.5 { 255.0 } else { 0.0 }]);
    Img { w, h, px: px.collect() }
}
fn blur(a: &[f64], w: usize) -> Vec<f64> {
    let h = a.len() / w;
    let mix = |p: f64, q: f64, r: f64| 0.25 * p + 0.5 * q + 0.25 * r;
    let v: Vec<f64> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            mix(a[y.saturating_sub(1) * w + x], a[i], a[(y + 1).min(h - 1) * w + x])
        })
        .collect();
    (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            mix(v[y * w + x.saturating_sub(1)], v[i], v[y * w + (x + 1).min(w - 1)])
        })
        .collect()
}
/// The near and the far picture file.
pub fn archives(job: &Job) -> Res<[Vec<u8>; 2]> {
    let mut out: [Vec<Tex>; 2] = Default::default();
    for t in list(&job.c["textures"]) {
        let s = &t["source"];
        let source = if s.is_null() {
            None
        } else {
            let mut im = Img::from(&job.picture(job.folder, s["file"].as_str().unwrap(), u(&s["texture"]))?);
            if s["crop"].is_array() {
                let [x0, y0, x1, y1] = [0, 1, 2, 3].map(|k| u(&s["crop"][k]));
                im = Img { w: x1 - x0, h: y1 - y0, px: (y0..y1).flat_map(|y| im.px[y * im.w + x0..y * im.w + x1].to_vec()).collect() };
            }
            if let Some(peak) = s["grey"].as_f64() {
                im.px.iter_mut().for_each(|c| *c = [c[0] * (peak / 255.0), c[1] * (peak / 255.0), c[2] * (peak / 255.0), 255.0]);
            }
            Some(im)
        };
        for (o, which) in out.iter_mut().zip(["near", "far"]) {
            let (w, h) = (u(&t[which][0]), u(&t[which][1]));
            let soft = t["soft"] == true;
            let data = match &source {
                Some(im) if soft => clear_black(im, w, h),
                Some(im) => compress(&shrink(im, w, h, f(&t["sharp"]))),
                None => {
                    // the ball is the stock character's own picture
                    let b = job.stock(job.pattern, 0)?;
                    let (w, h, at) = gpc::pictures(&b)[0];
                    b[at..at + w * h / 2].to_vec()
                }
            };
            o.push(Tex { w, h, kind: if soft { 2 } else { 14 }, data });
        }
    }
    Ok(out.map(|l| gpc::write_pictures(&l)))
}

// ---- colour variants of a stock body ----

/// How colours change from one picture to another: (colour before, colour after, number of pixels).
struct Change(Vec<(V3, V3, f64)>);
impl Change {
    fn new(pairs: impl Iterator<Item = (V3, V3)>) -> Change {
        let mut m: BTreeMap<[i64; 3], (V3, V3, f64)> = BTreeMap::new();
        for (a, b) in pairs {
            let e = m.entry(a.map(|x| round(x / 4.0) as i64)).or_insert(([0.0; 3], [0.0; 3], 0.0));
            *e = (add(e.0, a), add(e.1, b), e.2 + 1.0);
        }
        Change(m.into_values().filter(|e| e.2 >= 3.0).map(|(a, b, n)| (a.map(|x| x / n), b.map(|x| x / n), n)).collect())
    }
    /// The colour with the change its twelve nearest neighbours went through.
    fn of(&self, c: V3) -> V3 {
        let mut near: Vec<(f64, f64, usize)> = self
            .0
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let d = norm(sub(e.0, c));
                (snap(d), d, i)
            })
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let w: Vec<(f64, V3)> = near
            .iter()
            .take(12)
            .map(|(_, d, i)| {
                let e = &self.0[*i];
                let r = d + 2.0;
                (e.2.sqrt() / (r * r * r), sub(e.1, e.0))
            })
            .collect();
        let total: f64 = w.iter().map(|x| x.0).sum();
        let d = w.iter().fold([0.0; 3], |a, (k, d)| add(a, scale(*d, k / total)));
        if d.iter().any(|x| x.abs() >= 6.0) { add(c, d) } else { c }
    }
}
/// Near and far body of the stock character with new colours. Blocks without a changed pixel keep their bytes.
pub fn recolour(job: &Job) -> Res<[Vec<u8>; 2]> {
    let like = u(&job.c["same_shape_as"]);
    let mut out = [job.stock(job.base, 0)?.to_vec(), job.stock(job.base, 1)?.to_vec()];
    for body in &mut out {
        let places = gpc::pictures(body);
        for r in list(&job.c["recolour"]) {
            let (w, h, at) = places[u(&r["slot"])];
            let old = body[at..at + w * h / 2].to_vec();
            let im = Img::from(&Picture::cmpr(&old, w, h)?);
            let file = r["pairs"][0].as_str().unwrap();
            let number = r["pairs"][1].as_u64().map(|x| x as usize);
            let model = job.model(like, 0)?;
            let largest = || {
                let a = |i: &usize| model.textures[*i].w * model.textures[*i].h;
                (0..model.textures.len()).rev().max_by_key(a).unwrap()
            };
            let i = number.unwrap_or_else(largest);
            let (a, b) = (job.picture(like, file, i)?, job.picture(job.folder, file, i)?);
            let colour = |c: [u8; 4]| [c[0] as f64, c[1] as f64, c[2] as f64];
            let area = |z: &serde_json::Value| [0, 1, 2, 3].map(|k| u(&z[k]));
            let inside = |z: &[usize; 4], x: usize, y: usize| (z[0]..z[2]).contains(&x) && (z[1]..z[3]).contains(&y);
            // zones change by their own part of the picture, the rest by what is outside all zones
            let zones: Vec<([usize; 4], Vec<[usize; 4]>)> = list(&r["zones"]).iter().map(|z| (area(&z["sluggers"]), list(&z["mssb"]).iter().map(area).collect())).collect();
            let learn = |ok: &dyn Fn(usize, usize) -> bool| Change::new((0..a.px.len()).filter(|i| ok(i % a.w, i / a.w)).map(|i| (colour(a.px[i]), colour(b.px[i]))));
            let rest = learn(&|x, y| !zones.iter().any(|z| inside(&z.0, x, y)));
            let own: Vec<Change> = zones.iter().map(|z| learn(&|x, y| inside(&z.0, x, y))).collect();
            let mut known: HashMap<(usize, [u64; 3]), V3> = HashMap::new();
            let mut new = im.clone();
            for (i, c) in new.px.iter_mut().enumerate() {
                let zone = zones.iter().rposition(|z| z.1.iter().any(|m| inside(m, i % w, i / w)));
                let k = [c[0], c[1], c[2]];
                let change = zone.map_or(&rest, |z| &own[z]);
                let n = *known.entry((zone.map_or(0, |z| z + 1), k.map(f64::to_bits))).or_insert_with(|| change.of(k));
                *c = [n[0].clamp(0.0, 255.0), n[1].clamp(0.0, 255.0), n[2].clamp(0.0, 255.0), c[3]];
            }
            let mut data = compress(&new);
            let same = |x: usize, y: usize| (0..3).all(|k| (new.px[y * w + x][k] - im.px[y * w + x][k]).abs() <= 0.5);
            for (n, block) in data.chunks_mut(8).enumerate() {
                let (tile, part) = (n / 4, n % 4);
                let (x, y) = (tile % (w / 8) * 8 + part % 2 * 4, tile / (w / 8) * 8 + part / 2 * 4);
                if (0..16).all(|i| same(x + i % 4, y + i / 4)) {
                    block.copy_from_slice(&old[n * 8..n * 8 + 8]);
                }
            }
            body[at..at + data.len()].copy_from_slice(&data);
        }
    }
    Ok(out)
}

// ---- 16-bit colours of the menus ----

/// 5 bits each without transparency, or 4 bits each with 3 bits of it.
pub(crate) fn colour16(p: [u8; 4]) -> u16 {
    let [r, g, b, a] = p.map(|x| x as u16);
    if a >= 0xE0 {
        0x8000 | (r >> 3) << 10 | (g >> 3) << 5 | b >> 3
    } else if a >= 16 {
        (a >> 5) << 12 | (r >> 4) << 8 | (g >> 4) << 4 | b >> 4
    } else {
        0
    }
}
fn channels(v: u16) -> [i64; 4] {
    if v & 0x8000 != 0 {
        [(v >> 10 & 31) as i64 * 8, (v >> 5 & 31) as i64 * 8, (v & 31) as i64 * 8, 255]
    } else {
        [(v >> 8 & 15) as i64 * 17, (v >> 4 & 15) as i64 * 17, (v & 15) as i64 * 17, (v >> 12 & 7) as i64 * 36]
    }
}
/// Maps colours to at most `most` of them: the set is split where it is widest, again and again.
pub(crate) fn fewer(values: &[u16], most: usize) -> HashMap<u16, u16> {
    let mut count: BTreeMap<u16, i64> = BTreeMap::new();
    values.iter().for_each(|v| *count.entry(*v).or_insert(0) += 1);
    if count.len() <= most {
        return count.keys().map(|v| (*v, *v)).collect();
    }
    let mut boxes: Vec<Vec<u16>> = vec![count.keys().copied().collect()];
    while boxes.len() < most {
        let mut best: Option<(i64, usize, usize)> = None;
        for (i, b) in boxes.iter().enumerate().filter(|b| b.1.len() > 1) {
            let wide = [0, 1, 2, 3].map(|k| b.iter().map(|v| channels(*v)[k]).max().unwrap() - b.iter().map(|v| channels(*v)[k]).min().unwrap());
            let k = (0..4).fold(0, |m, k| if wide[k] > wide[m] { k } else { m });
            let key = wide[k] * b.iter().map(|v| count[v]).sum::<i64>();
            if best.is_none_or(|b| key > b.0) {
                best = Some((key, i, k));
            }
        }
        let Some((_, i, k)) = best else { break };
        let mut b = std::mem::take(&mut boxes[i]);
        b.sort_by_key(|v| (channels(*v)[k], *v));
        let total: i64 = b.iter().map(|v| count[v]).sum();
        let (mut run, mut cut) = (0, 1);
        for (n, v) in b[..b.len() - 1].iter().enumerate() {
            run += count[v];
            cut = n + 1;
            if 2 * run >= total {
                break;
            }
        }
        let second = b.split_off(cut);
        boxes.splice(i..=i, [b, second]);
    }
    let mut out = HashMap::new();
    for b in boxes {
        let total: i64 = b.iter().map(|v| count[v]).sum();
        let mean = [0, 1, 2, 3].map(|k| b.iter().map(|v| channels(*v)[k] * count[v]).sum::<i64>() as f64 / total as f64);
        let far = |v: u16| {
            let c = channels(v);
            (0..4).map(|k| (c[k] as f64 - mean[k]) * (c[k] as f64 - mean[k])).sum::<f64>()
        };
        let near = b.iter().copied().fold(b[0], |m, v| if (far(v), v) < (far(m), m) { v } else { m });
        b.iter().for_each(|v| {
            out.insert(*v, near);
        });
    }
    out
}
/// Pixels as numbers into a table of 256 colours, and the table.
pub fn with_table(p: &Picture) -> (Vec<u8>, Vec<u8>) {
    let raw: Vec<u16> = p.px.iter().map(|c| colour16(*c)).collect();
    let map = fewer(&raw, 256);
    let v: Vec<u16> = raw.iter().map(|c| map[c]).collect();
    let mut table = v.clone();
    table.sort_unstable();
    table.dedup();
    let mut px = vec![];
    for by in (0..p.h).step_by(4) {
        for bx in (0..p.w).step_by(8) {
            for (y, x) in (by..by + 4).flat_map(|y| (bx..bx + 8).map(move |x| (y, x))) {
                px.push(if x < p.w && y < p.h { table.binary_search(&v[y * p.w + x]).unwrap() as u8 } else { 0 });
            }
        }
    }
    table.resize(256, 0);
    let mut t = Out::default();
    table.iter().for_each(|c| {
        t.h(*c as usize);
    });
    (px, t.0)
}

/// A PNG file.
pub fn png(p: &Picture) -> Vec<u8> {
    let raw: Vec<u8> = p.px.chunks(p.w).flat_map(|l| [0].into_iter().chain(l.iter().flatten().copied())).collect();
    let mut o = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut part = |kind: &[u8], d: &[u8]| {
        o.extend((d.len() as u32).to_be_bytes());
        let from = o.len();
        o.extend(kind);
        o.extend(d);
        let c = crc(&o[from..]);
        o.extend(c.to_be_bytes());
    };
    let mut h = Out::default();
    h.w(p.w).w(p.h).b(8).b(6).b(0).b(0).b(0);
    part(b"IHDR", &h.0);
    part(b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9));
    part(b"IEND", &[]);
    o
}
fn crc(d: &[u8]) -> u32 {
    !d.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xEDB88320 } else { c >> 1 }))
}
