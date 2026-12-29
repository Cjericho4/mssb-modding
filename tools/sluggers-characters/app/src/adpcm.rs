//! Packs a recording as DSP-ADPCM: 14 samples in 8 bytes. A frame starts with a scale and the number of one of eight pairs of factors.
//! The factors guess each sample from the two before it, and four bits say how far the guess was off. Unpacking is `sounds::Wave::unpack`.
//!
//! Only whole numbers and one fixed order, so every computer finds the same bytes. The game has silence before the first sample.
use std::array::from_fn;

pub const FRAME: usize = 14;
/// Scales 0 to 12, as powers of two. The four bits could say 15; the games use no more than 12.
const SCALES: u32 = 13;
/// So many ways to pack the recording are followed at once.
const WAYS: usize = 8;

type Pair = [i64; 2];

/// Sums over some samples x0 with x1 and x2 before them: enough to know how badly any pair of factors guesses x0.
#[derive(Clone, Copy, Default)]
struct Sums([i128; 6]);
impl Sums {
    fn add(&mut self, x0: i64, x1: i64, x2: i64) {
        let all = [x1 * x1, x1 * x2, x2 * x2, x0 * x1, x0 * x2, x0 * x0];
        self.0.iter_mut().zip(all).for_each(|(s, x)| *s += x as i128);
    }
    fn join(&mut self, o: &Sums) {
        self.0.iter_mut().zip(o.0).for_each(|(a, b)| *a += b);
    }
    /// The squares of what a pair leaves over, times 2048 twice.
    fn left(&self, c: &Pair) -> i128 {
        let ([a, b, d, p, q, e], c1, c2) = (self.0, c[0] as i128, c[1] as i128);
        c1 * c1 * a + 2 * c1 * c2 * b + c2 * c2 * d - 4096 * (c1 * p + c2 * q) + (e << 22)
    }
    /// The pair that leaves the least.
    fn best(&self) -> Pair {
        let [a, b, d, p, q, _] = self.0;
        let ratio = |n: i128, by: i128| (n * 4096 + by).div_euclid(2 * by).clamp(-32767, 32767) as i64;
        match a * d - b * b {
            det if det > 0 => [ratio(p * d - q * b, det), ratio(q * a - p * b, det)],
            _ if a > 0 => [ratio(p, a), 0],
            _ => [0, 0],
        }
    }
}

/// Eight pairs from the recording itself: one for all frames, then each split in two, three times.
fn first(pcm: &[i16]) -> [Pair; 8] {
    let x = |i: usize, back: usize| if i < back { 0 } else { pcm[i - back] as i64 };
    let sums = |f: usize| {
        let mut s = Sums::default();
        (f * FRAME..pcm.len().min(f * FRAME + FRAME)).for_each(|i| s.add(x(i, 0), x(i, 1), x(i, 2)));
        s
    };
    let frames: Vec<Sums> = (0..pcm.len().div_ceil(FRAME)).map(sums).collect();
    let mut pairs = vec![[0, 0]];
    for round in 0..4 {
        if round > 0 {
            pairs = pairs.iter().flat_map(|c| [[c[0] - 64, c[1] + 64], [c[0] + 64, c[1] - 64]]).collect();
        }
        for _ in 0..12 {
            let mut groups = vec![Sums::default(); pairs.len()];
            for f in &frames {
                let near = (0..pairs.len()).min_by_key(|i| f.left(&pairs[*i])).unwrap();
                groups[near].join(f);
            }
            pairs = groups.iter().map(Sums::best).collect();
        }
    }
    from_fn(|i| pairs[i])
}

/// A way to pack everything up to here.
#[derive(Clone, Copy)]
struct Way {
    /// The last two samples as the game will hear them, the newer one first.
    heard: Pair,
    error: i64,
    /// The way of the frame before that this one goes on from.
    from: usize,
    frame: [u8; 8],
}
/// One frame with one pair and one scale. None if it gets as bad as `limit`.
fn pack(pcm: &[i16], c: &Pair, k: usize, scale: u32, before: (usize, &Way), limit: i64) -> Option<Way> {
    let (from, w) = before;
    let ([mut h1, mut h2], mut error, mut frame) = (w.heard, w.error, [0; 8]);
    frame[0] = (k as u8) << 4 | scale as u8;
    for (i, x) in pcm.iter().enumerate() {
        let x = *x as i64;
        let guess = (1024 + c[0] * h1 + c[1] * h2) >> 11;
        let n = ((x - guess + (1 << scale >> 1)) >> scale).clamp(-8, 7);
        let v = (guess + (n << scale)).clamp(-32768, 32767);
        error += (x - v) * (x - v);
        if error >= limit {
            return None;
        }
        frame[1 + i / 2] |= (n as u8 & 15) << if i % 2 == 0 { 4 } else { 0 };
        (h2, h1) = (h1, v);
    }
    Some(Way { heard: [h1, h2], error, from, frame })
}
/// Tries every pair and scale for every frame. Follows the `keep` best ways, because the best frame alone can spoil the next one.
/// -> the squares of all errors, the bytes
fn search(pcm: &[i16], pairs: &[Pair; 8], keep: usize) -> (i64, Vec<u8>) {
    let mut all = vec![vec![Way { heard: [0, 0], error: 0, from: 0, frame: [0; 8] }]];
    for part in pcm.chunks(FRAME) {
        let mut next: Vec<Way> = Vec::with_capacity(keep + 1);
        for before in all[all.len() - 1].iter().enumerate() {
            for (k, c) in pairs.iter().enumerate() {
                for scale in 0..SCALES {
                    let limit = if next.len() < keep { i64::MAX } else { next[keep - 1].error };
                    let Some(n) = pack(part, c, k, scale, before, limit) else { continue };
                    // two ways that sound the same from here on: the better one is enough
                    if let Some(i) = next.iter().position(|o| o.heard == n.heard) {
                        if next[i].error <= n.error {
                            continue;
                        }
                        next.remove(i);
                    }
                    next.insert(next.partition_point(|o| o.error <= n.error), n);
                    next.truncate(keep);
                }
            }
        }
        all.push(next);
    }
    let (error, mut i, mut out) = (all[all.len() - 1][0].error, 0, vec![]);
    for step in all[1..].iter().rev() {
        out.push(step[i].frame);
        i = step[i].from;
    }
    out.reverse();
    (error, out.concat())
}
/// Better pairs for the choices that were made: now with what the game really hears in front of each sample.
fn better(pcm: &[i16], pairs: &[Pair; 8], data: &[u8]) -> [Pair; 8] {
    let (mut sums, mut h1, mut h2) = ([Sums::default(); 8], 0, 0);
    for (part, f) in pcm.chunks(FRAME).zip(data.chunks(8)) {
        let (k, scale) = ((f[0] >> 4) as usize, f[0] & 15);
        for (i, x) in part.iter().enumerate() {
            sums[k].add(*x as i64, h1, h2);
            let b = f[1 + i / 2];
            let n = (if i % 2 == 0 { b as i8 >> 4 } else { (b << 4) as i8 >> 4 }) as i64;
            let v = ((1024 + pairs[k][0] * h1 + pairs[k][1] * h2) >> 11) + (n << scale);
            (h2, h1) = (h1, v.clamp(-32768, 32767));
        }
    }
    from_fn(|k| if sums[k].0[5] == 0 { pairs[k] } else { sums[k].best() })
}

/// -> the factors, the packed bytes. `original`: the factors of the voice that this one replaces. Where the person changed nothing, they
/// give the old samples back without a new error.
pub fn encode(pcm: &[i16], original: &[i16; 16]) -> ([i16; 16], Vec<u8>) {
    let tries = [first(pcm), from_fn(|k| [original[2 * k] as i64, original[2 * k + 1] as i64])].map(|mut pairs| {
        let (mut error, mut data) = search(pcm, &pairs, 1);
        for _ in 0..12 {
            let other = better(pcm, &pairs, &data);
            let (e, d) = search(pcm, &other, 1);
            if e >= error {
                break;
            }
            (pairs, error, data) = (other, e, d);
        }
        let (e, d) = search(pcm, &pairs, WAYS);
        if e < error { (e, pairs, d) } else { (error, pairs, data) }
    });
    let (_, pairs, data) = tries.into_iter().min_by_key(|t| t.0).unwrap();
    (from_fn(|i| pairs[i / 2][i % 2] as i16), data)
}
