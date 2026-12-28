//! Changes the pictures of a park so that they pack smaller. The game's packer only looks back 2 KB, so a block of 4 x 4 pixels may take
//! the colours or the pattern of a block close before it, if that saves more than it harms. Parks that are far too big also get some
//! pictures in half the size.
use crate::bytes::*;
use crate::fail::*;
use crate::park::{Picture, size};
use crate::pictures;
use crate::sluggers::Picture as Pixels;
use crate::{lzss, workers};
use std::collections::{BTreeMap, BTreeSet};

type C = [f32; 4];
/// How strongly red, green and blue count.
const SEE: [f32; 3] = [0.9, 1.5, 0.6];
/// How far back the packer looks, in blocks of 8 bytes.
const BACK: usize = 255;

fn rgb(c: u16) -> [i32; 3] {
    let (r, g, b) = ((c >> 11) as i32, (c >> 5 & 63) as i32, (c & 31) as i32);
    [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2]
}
/// The four colours of a block.
fn palette(ends: [u8; 4]) -> [C; 4] {
    let (c0, c1) = (u16be(&ends, 0), u16be(&ends, 2));
    let (p, q) = (rgb(c0), rgb(c1));
    let mix = |f: &dyn Fn(i32, i32) -> i32, a: f32| [f(p[0], q[0]) as f32, f(p[1], q[1]) as f32, f(p[2], q[2]) as f32, a];
    let (first, last) = (mix(&|p, _| p, 255.0), mix(&|_, q| q, 255.0));
    if c0 > c1 {
        [first, last, mix(&|p, q| (5 * p + 3 * q) >> 3, 255.0), mix(&|p, q| (3 * p + 5 * q) >> 3, 255.0)]
    } else {
        [first, last, mix(&|p, q| (p + q) / 2, 255.0), mix(&|p, q| (p + q) / 2, 0.0)]
    }
}
/// The colour that a pattern gives pixel `i`.
fn pick(pattern: u32, i: usize) -> usize {
    (pattern >> (30 - 2 * i) & 3) as usize
}
fn ends_of(b: &[u8]) -> [u8; 4] {
    [b[0], b[1], b[2], b[3]]
}
fn block(ends: [u8; 4], pattern: u32) -> [u8; 8] {
    let p = pattern.to_be_bytes();
    [ends[0], ends[1], ends[2], ends[3], p[0], p[1], p[2], p[3]]
}
fn decode(b: &[u8]) -> [C; 16] {
    let (p, pattern) = (palette(ends_of(b)), u32be(b, 4));
    std::array::from_fn(|i| p[pick(pattern, i)])
}
fn distance(a: &C, b: &C) -> f32 {
    if a[3] != b[3] {
        return 60000.0; // clear stays clear
    }
    if a[3] == 0.0 { 0.0 } else { (0..3).map(|k| SEE[k] * (a[k] - b[k]) * (a[k] - b[k])).sum() }
}
/// The best pattern for given colours, and its error.
fn fit(t: &[C; 16], p: &[C; 4]) -> (u32, f32) {
    t.iter().fold((0, 0.0), |(pattern, sum), x| {
        let mut best = (0, f32::MAX);
        for (i, c) in p.iter().enumerate() {
            let d = distance(x, c);
            if d < best.1 {
                best = (i as u32, d);
            }
        }
        (pattern << 2 | best.0, sum + best.1)
    })
}
/// The error of a block, or None if it reaches the limit.
fn error(t: &[C; 16], p: &[C; 4], pattern: u32, limit: f32) -> Option<f32> {
    let mut e = 0.0;
    for i in 0..16 {
        e += distance(&t[i], &p[pick(pattern, i)]);
        if e >= limit {
            return None;
        }
    }
    Some(e)
}
/// The two end colours that suit a pattern best, for blocks without clear pixels.
fn best_ends(t: &[C; 16], pattern: u32) -> Option<[u8; 4]> {
    const FIRST: [f32; 4] = [1.0, 0.0, 0.625, 0.375];
    let (mut aa, mut ab, mut bb, mut x, mut y) = (0.0f32, 0.0f32, 0.0f32, [0f32; 3], [0f32; 3]);
    for i in 0..16 {
        let a = FIRST[pick(pattern, i)];
        let b = 1.0 - a;
        (aa, ab, bb) = (aa + a * a, ab + a * b, bb + b * b);
        for k in 0..3 {
            x[k] += a * t[i][k];
            y[k] += b * t[i][k];
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() < 1e-3 {
        return None;
    }
    let short = |v: [f32; 3]| {
        let f = |x: f32, most: f32| (x / 255.0 * most).round().clamp(0.0, most) as u16;
        f(v[0], 31.0) << 11 | f(v[1], 63.0) << 5 | f(v[2], 31.0)
    };
    let c0 = short([0, 1, 2].map(|k| (bb * x[k] - ab * y[k]) / det));
    let c1 = short([0, 1, 2].map(|k| (aa * y[k] - ab * x[k]) / det));
    let (a, b) = (c0.to_be_bytes(), c1.to_be_bytes());
    (c0 > c1).then_some([a[0], a[1], b[0], b[1]])
}
/// Blocks of a CMPR picture. `strength`: how much error one saved bit is worth. Also gives the sum of the squared errors.
fn blocks(src: &[u8], strength: f32) -> (Vec<u8>, f64) {
    let (mut out, mut sum): (Vec<u8>, f64) = (Vec::with_capacity(src.len()), 0.0);
    let mut run = (0, 0); // distance and length of the copy in progress
    for (i, b) in src.as_chunks::<8>().0.iter().enumerate() {
        let t = decode(b);
        let clear = t.iter().any(|c| c[3] == 0.0);
        // smooth blocks show errors more than busy ones
        let mean: [f32; 3] = std::array::from_fn(|k| t.iter().map(|c| c[k]).sum::<f32>() / 16.0);
        let busy = t.iter().map(|c| (0..3).map(|k| (c[k] - mean[k]) * (c[k] - mean[k])).sum::<f32>()).sum::<f32>() / 16.0;
        let weight = 1.0 + 6.0 * libm::expf(-(busy / 120.0));
        let (own, own_pattern) = (ends_of(b), u32be(b, 4));
        // the block itself costs 72 bits
        let (mut best, mut least) = ((block(own, own_pattern), (0, 0)), strength * 72.0);
        let mut offer = |b: [u8; 8], e: f32, bits: f32, copy: (usize, usize), least: &mut f32| {
            let cost = weight * e + strength * bits;
            if cost < *least {
                *least = cost;
                best = (b, copy);
            }
        };
        // colour 3 of a block with three colours is clear
        let holes = |p: &[C; 4], pattern: u32| !clear && p[3][3] == 0.0 && pattern & pattern >> 1 & 0x55555555 != 0;
        let from = i.saturating_sub(BACK);
        let mut colours: Vec<(f32, [u8; 4])> = vec![];
        for j in (from..i).rev() {
            let c = &out[8 * j..8 * j + 8];
            let (ends, pattern, far) = (ends_of(c), u32be(c, 4), i - j);
            let p = palette(ends);
            if !holes(&p, pattern)
                && let Some(e) = error(&t, &p, pattern, least / weight)
            {
                let more = run.0 == far && run.1 + 8 <= 17;
                offer(block(ends, pattern), e, if more { 1.0 } else { 16.0 }, (far, if more { run.1 + 8 } else { 8 }), &mut least);
            }
            let (fitting, e) = fit(&t, &p);
            offer(block(ends, fitting), e, 52.0, (0, 0), &mut least);
            if !colours.iter().any(|x| x.1 == ends) {
                colours.push((e, ends));
            }
            if !clear
                && pattern != own_pattern
                && let Some(ends) = best_ends(&t, pattern)
                && let Some(e) = error(&t, &palette(ends), pattern, least / weight)
            {
                offer(block(ends, pattern), e, 52.0, (far, 4), &mut least);
            }
        }
        // the colours of one block with the pattern of another
        colours.sort_by(|a, b| a.0.total_cmp(&b.0));
        colours.truncate(12);
        for (ends, bits) in colours.iter().map(|c| (c.1, 16.0)).chain([(own, 36.0)]) {
            let p = palette(ends);
            for j in from..i {
                let pattern = u32be(&out, 8 * j + 4);
                if !holes(&p, pattern)
                    && let Some(e) = error(&t, &p, pattern, least / weight)
                {
                    offer(block(ends, pattern), e, bits + 16.0, (i - j, 4), &mut least);
                }
            }
        }
        for (a, b) in decode(&best.0).iter().zip(&t).filter(|(a, b)| a[3] != 0.0 || b[3] != 0.0) {
            sum += (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>() as f64;
        }
        out.extend(best.0);
        run = best.1;
    }
    (out, sum)
}
/// Pictures of numbers into a table of colours: an earlier run may stand in for a similar one.
fn runs(src: &[u8], table: &[u8], strength: f32) -> (Vec<u8>, f64) {
    let p: Vec<C> = table.as_chunks::<2>().0.iter().map(|c| short_colour(2, u16be(c, 0)).map(|x| x as f32)).collect();
    let n = p.len();
    // colour counts as much as it shows
    let between = |a: &C, b: &C| {
        let (d, shows) = (a[3] - b[3], a[3].max(b[3]) / 255.0);
        (0..3).map(|c| SEE[c] * (a[c] - b[c]) * (a[c] - b[c])).sum::<f32>() * (shows * shows) + 3.0 * d * d
    };
    let errors: Vec<f32> = p.iter().flat_map(|a| p.iter().map(move |b| between(a, b))).collect();
    let error = |a: u8, b: u8| if a == b { 0.0 } else { errors.get(a as usize * n + b as usize).copied().unwrap_or(f32::MAX) };
    let (mut out, mut sum): (Vec<u8>, f64) = (Vec::with_capacity(src.len()), 0.0);
    while out.len() < src.len() {
        let i = out.len();
        let (mut gain, mut back, mut length) = (0.0f32, 0, 1);
        for d in 1..=i.min(2048) {
            let mut e = 0.0;
            for l in 0..17.min(src.len() - i) {
                e += 4.0 * error(src[i + l], out[i + l % d - d]);
                if e > strength * 9.0 * 17.0 {
                    break;
                }
                let g = strength * (5.5 * (l + 1) as f32 - 16.0) - e;
                if g > gain {
                    (gain, back, length) = (g, d, l + 1);
                }
            }
        }
        for l in 0..length {
            let b = if back == 0 { src[i] } else { out[i + l - back] };
            sum += error(src[i + l], b) as f64;
            out.push(b);
        }
    }
    (out, sum)
}

/// What became of the pictures.
pub struct Result {
    pub textures: Vec<u8>,
    /// The worst quality of a picture in decibels, compared with the original. From 32 on, no difference can be seen.
    pub worst: f64,
}
/// Changes every picture that has a strength.
pub fn squeeze(t: &[u8], strength: &BTreeMap<usize, f64>, go_on: &dyn Fn() -> bool) -> Res<Result> {
    let mut todo: Vec<(usize, Picture, f32)> =
        strength.iter().map(|(i, s)| (*i, Picture::read(t, *i), *s as f32)).filter(|x| x.1.format == 14 || x.1.format == 9 && x.1.palette_kind == 2).collect();
    // the big ones first, so that no thread works alone at the end
    todo.sort_by_key(|x| std::cmp::Reverse(x.1.bytes().unwrap_or(0)));
    let mut out = Result { textures: t.to_vec(), worst: 99.0 };
    let one = |(_, p, s): &(usize, Picture, f32)| {
        let src = &t[p.from..p.from + p.bytes()?];
        let (b, sum) = if p.format == 14 { blocks(src, *s) } else { runs(src, &t[p.palette..p.palette + 2 * p.colours], *s) };
        let values = src.len() * if p.format == 14 { 6 } else { 3 };
        Ok((b, if sum > 0.0 { 10.0 * libm::log10(65025.0 * values as f64 / sum) } else { 99.0 }))
    };
    workers::in_order(workers::usual(), &todo, one, |i, (b, quality)| {
        let from = todo[i].1.from;
        out.textures[from..from + b.len()].copy_from_slice(&b);
        out.worst = out.worst.min(quality);
        if go_on() { Ok(()) } else { Err(Fail::Stopped) }
    })?;
    Ok(out)
}

// ---- smaller pictures ----

/// A colour of a table or a pixel: 0 grey with transparency, 1 RGB565, 2 RGB5A3.
fn short_colour(kind: u8, c: u16) -> [u8; 4] {
    match kind {
        0 => [c as u8, c as u8, c as u8, (c >> 8) as u8],
        1 => {
            let [r, g, b] = rgb(c).map(|x| x as u8);
            [r, g, b, 255]
        }
        _ if c & 0x8000 != 0 => [c >> 10, c >> 5, c].map(|x| (x & 31) as u8).map(|x| x << 3 | x >> 2).into_iter().chain([255]).collect::<Vec<_>>().try_into().unwrap(),
        _ => {
            let a = (c >> 12 & 7) as u8;
            [(c >> 8 & 15) as u8 * 17, (c >> 4 & 15) as u8 * 17, (c & 15) as u8 * 17, a << 5 | a << 2 | a >> 1]
        }
    }
}
fn table(t: &[u8], p: &Picture) -> Vec<[u8; 4]> {
    (0..p.colours).map(|k| short_colour(p.palette_kind, u16be(t, p.palette + 2 * k))).collect()
}
/// Width and height of a tile.
fn tile(format: u8) -> (usize, usize) {
    match format {
        8 => (8, 8),
        9 => (8, 4),
        _ => (4, 4),
    }
}
/// The places of the pixels in the order of the file. Tiles may stick out.
fn order(format: u8, w: usize, h: usize) -> impl Iterator<Item = (usize, usize)> {
    let (tw, th) = tile(format);
    (0..h).step_by(th).flat_map(move |y| (0..w).step_by(tw).flat_map(move |x| (0..tw * th).map(move |k| (x + k % tw, y + k / tw))))
}
/// The pictures of these formats can be made smaller.
fn can(format: u8) -> bool {
    matches!(format, 3 | 8 | 9 | 14)
}
fn pixels(t: &[u8], p: &Picture) -> Res<Pixels> {
    if p.format == 14 {
        return Pixels::cmpr(&t[p.from..], p.w, p.h);
    }
    let (mut out, colours) = (Pixels::new(p.w, p.h), table(t, p));
    for (i, (x, y)) in order(p.format, p.w, p.h).enumerate().filter(|(_, (x, y))| *x < p.w && *y < p.h) {
        out.px[y * p.w + x] = match p.format {
            3 => short_colour(0, u16be(t, p.from + 2 * i)),
            8 => colours.get((t[p.from + i / 2] >> if i % 2 == 0 { 4 } else { 0 } & 15) as usize).copied().unwrap_or_default(),
            9 => colours.get(t[p.from + i] as usize).copied().unwrap_or_default(),
            f => return fault(format!("a picture of format {f} cannot be made smaller")),
        };
    }
    Ok(out)
}
/// Half as wide and high. Clear pixels do not count for the colour.
fn half(p: &Pixels) -> Pixels {
    let mut out = Pixels::new(p.w / 2, p.h / 2);
    for (i, px) in out.px.iter_mut().enumerate() {
        let (x, y) = (2 * (i % (p.w / 2)), 2 * (i / (p.w / 2)));
        let four = [(0, 0), (0, 1), (1, 0), (1, 1)].map(|(a, b)| p.px[(y + b) * p.w + x + a]);
        let sum: u32 = four.iter().map(|c| c[3] as u32).sum();
        *px = [0, 1, 2, 3].map(|k| match k {
            3 => ((sum + 2) / 4) as u8,
            _ if sum == 0 => four[0][k],
            _ => ((four.iter().map(|c| c[k] as u32 * c[3] as u32).sum::<u32>() + sum / 2) / sum) as u8,
        });
    }
    out
}
/// Which pictures are made smaller.
#[derive(Default, Debug)]
pub struct Smaller {
    /// Packed with 4 bits per pixel, in CMPR.
    pub short: BTreeSet<usize>,
    pub half: BTreeSet<usize>,
}
/// Chooses pictures, to save about `need` bytes: first those with a table of colours and hard edges, then those with the fewest pixels on
/// the screen for their size.
pub fn choose(t: &[u8], share: &BTreeMap<usize, u64>, used: &BTreeSet<usize>, mut need: f64) -> Res<Smaller> {
    let mut out = Smaller::default();
    let mut sizes: BTreeMap<usize, f64> = BTreeMap::new();
    for i in used {
        let p = Picture::read(t, *i);
        sizes.insert(*i, lzss::pack(&t[p.from..p.from + p.bytes()?]).len() as f64);
    }
    for (i, size) in &mut sizes {
        let p = Picture::read(t, *i);
        if *size > 5000.0 && p.indexed() {
            let px = pixels(t, &p)?.px;
            if px.iter().filter(|c| c[3] > 0 && c[3] < 255).count() * 100 < px.len() * 3 {
                out.short.insert(*i);
                need -= 0.4 * *size;
                *size *= 0.6;
            }
        }
    }
    let mut order: Vec<(f64, usize)> =
        sizes.keys().map(|i| (Picture::read(t, *i), *i)).map(|(p, i)| (share.get(&i).copied().unwrap_or(0) as f64 / (p.w * p.h) as f64, i)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (_, i) in order {
        let p = Picture::read(t, i);
        if need > 0.0 && sizes[&i] > 5000.0 && p.w.min(p.h) >= 64 && can(p.format) {
            out.half.insert(i);
            need -= 0.7 * sizes[&i];
        }
    }
    Ok(out)
}
pub fn shrink(t: &[u8], s: &Smaller) -> Res<Vec<u8>> {
    let mut out = t.to_vec();
    for i in s.short.union(&s.half) {
        let (p, r) = (Picture::read(t, *i), 32 * i);
        let mut px = pixels(t, &p)?;
        if s.half.contains(i) {
            px = half(&px);
        }
        let format = if s.short.contains(i) { 14 } else { p.format };
        let data = if format == 14 {
            pictures::compress(&(&px).into())
        } else {
            let colours = table(t, &p);
            let nearest = |c: [u8; 4]| {
                let far = |q: &[u8; 4]| {
                    let d = |k: usize| (c[k] as i64 - q[k] as i64).pow(2);
                    2 * 255 * d(3) + c[3].max(q[3]) as i64 * (d(0) + d(1) + d(2))
                };
                (0..colours.len()).min_by_key(|k| far(&colours[*k])).unwrap_or(0) as u8
            };
            // beyond the edge, the last pixel goes on
            let all: Vec<[u8; 4]> = order(format, px.w, px.h).map(|(x, y)| px.px[y.min(px.h - 1) * px.w + x.min(px.w - 1)]).collect();
            match format {
                3 => all.iter().flat_map(|c| [c[3], c[0]]).collect(),
                8 => all.chunks(2).map(|c| nearest(c[0]) << 4 | nearest(c[1])).collect(),
                _ => all.into_iter().map(nearest).collect::<Vec<u8>>(),
            }
        };
        if data.len() != size(format, px.w, px.h)? || data.len() > p.bytes()? {
            return fault(format!("picture {i} did not get smaller"));
        }
        out[p.from..p.from + data.len()].copy_from_slice(&data);
        out[r + 12..r + 14].copy_from_slice(&(px.h as u16).to_be_bytes());
        out[r + 14..r + 16].copy_from_slice(&(px.w as u16).to_be_bytes());
        // one level is left
        (out[r + 18], out[r + 26], out[r + 27]) = (out[r + 18].min(1), 0, format);
    }
    Ok(out)
}
