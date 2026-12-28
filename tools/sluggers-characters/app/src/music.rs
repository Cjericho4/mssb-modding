//! The music of a stadium. Super Sluggers has BRSTM files: DSP-ADPCM at 32,000 samples per second, with an intro and a part that repeats.
//! Superstar Baseball plays its music straight from the disc, as the GameCube's stream format at 48,000. It knows no loop: at the end the
//! file starts again. So the repeating part is written several times.
//!
//! The same steps in the same order on every computer: only sums, products, square roots and `libm`.
use crate::bytes::*;
use crate::fail::*;
use crate::num::{PI, round, sin};
use std::array::from_fn;

/// Samples per second of the GameCube's streams.
pub const RATE: usize = 48000;
/// Samples and bytes of a frame of a stream, with both sides in it.
const FRAME: usize = 28;
const BYTES: usize = 32;
/// The disc drive reads streams in pieces of this size.
const PIECE: usize = 0x8000;

/// Music with two sides.
pub struct Music {
    pub sides: [Vec<i16>; 2],
    pub rate: usize,
    /// Where the part that repeats starts. It ends at the end.
    pub again: Option<usize>,
}

fn cut() -> Fail {
    Fail::Input("A music file of Mario Super Sluggers is cut off or damaged.".into())
}
/// Reads a BRSTM file.
pub fn read(b: &[u8]) -> Res<Music> {
    let part = |o: usize, n: usize| b.get(o..o.checked_add(n)?);
    let word = |o: usize| part(o, 4).map(|x| u32be(x, 0) as usize).ok_or_else(cut);
    if part(0, 4) != Some(b"RSTM") {
        return Err(cut());
    }
    let head = word(0x10)? + 8;
    let info = head + word(head + 4)?;
    let i = part(info, 0x34).ok_or_else(cut)?;
    let (kind, again, sides, rate) = (i[0], i[1] != 0, i[2], u16be(i, 4) as usize);
    let [start, total, data, blocks, size, count, last, last_count, last_room] = [8, 12, 16, 20, 24, 28, 32, 36, 40].map(|o| at(i, o));
    if kind != 2 || sides != 2 || rate == 0 || size == 0 || blocks == 0 || count != size / 8 * 14 || (blocks - 1) * count + last_count != total || start >= total {
        return fault("a music file of Super Sluggers has another form than expected");
    }
    let channels = head + word(head + 20)?;
    let mut out: [Vec<i16>; 2] = [vec![], vec![]];
    for (side, out) in out.iter_mut().enumerate() {
        let c = head + word(channels + 8 + 8 * side)?;
        let k = part(head + word(c + 4)?, 0x20).ok_or_else(cut)?;
        // the two samples before the start
        let (mut h1, mut h2) = (0, 0);
        for n in 0..blocks {
            let end = n + 1 == blocks;
            let (from, bytes, samples) = if end { (data + n * 2 * size + side * last_room, last, last_count) } else { (data + (2 * n + side) * size, size, count) };
            let d = part(from, bytes).ok_or_else(cut)?;
            for s in 0..samples {
                let f = &d[s / 14 * 8..];
                let (Some(h), Some(x)) = (f.first(), f.get(1 + s % 14 / 2)) else { return Err(cut()) };
                let v = (if s % 2 == 0 { x >> 4 } else { x & 15 }) as i64;
                let (c, v) = ((h >> 4 & 7) as usize, if v > 7 { v - 16 } else { v });
                let y = ((v << (h & 15) << 11) + 1024 + i16be(k, 4 * c) as i64 * h1 + i16be(k, 4 * c + 2) as i64 * h2) >> 11;
                (h1, h2) = (y.clamp(-32768, 32767), h1);
                out.push(h1 as i16);
            }
        }
    }
    Ok(Music { sides: out, rate, again: again.then_some(start) })
}

/// What a frame's filter expects next, from the two values before. All values here have six more bits than a sample.
fn guess(filter: usize, h1: i32, h2: i32) -> i32 {
    let x = match filter {
        0 => 0,
        1 => h1 as i64 * 0x3C,
        2 => h1 as i64 * 0x73 - h2 as i64 * 0x34,
        _ => h1 as i64 * 0x62 - h2 as i64 * 0x37,
    };
    ((x + 0x20) >> 6).clamp(-0x200000, 0x1FFFFF) as i32
}
/// Unpacks a stream of the GameCube.
pub fn unpack(b: &[u8]) -> [Vec<i16>; 2] {
    from_fn(|side| {
        let (mut h1, mut h2, mut out) = (0, 0, vec![]);
        for f in b.as_chunks::<BYTES>().0 {
            let (filter, shift) = ((f[side] >> 4) as usize, f[side] & 15);
            for x in &f[4..] {
                let v = ((x >> (4 * side) & 15) as i16) << 12 >> shift;
                let y = ((v as i32) << 6) + guess(filter, h1, h2);
                (h2, h1) = (h1, y);
                out.push(((y + 0x20) >> 6).clamp(-32768, 32767) as i16);
            }
        }
        out
    })
}

/// How long a stream gets: as long as that of Mario Stadium, 5 minutes and 14 seconds. So the file keeps its size on the disc.
pub const SIZE: usize = 0x1070000;
/// Mean loudness of the music of Mario Stadium. That of Super Sluggers is up to 45 % louder and would drown the players.
const LOUD: f64 = 6284.0;
/// Seconds at the end in which the music fades, as in the game's own files. Then it starts again.
const FADE: usize = 6;
/// Samples of the old rate on each side that make a new one.
const REACH: usize = 16;

/// One side at the new rate, repeated until it is long enough, with the fade.
fn stretch(m: &Music, side: usize, samples: usize, gain: f64) -> Vec<i16> {
    let (x, from) = (&m.sides[side], m.again.unwrap_or(0));
    let long = x.len() - from;
    // before the start there is silence; behind the end it goes on where the repeating part starts
    let get = |i: i64| match usize::try_from(i) {
        Err(_) => 0.0,
        Ok(i) if i < x.len() => x[i] as f64,
        Ok(i) => x[from + (i - from) % long] as f64,
    };
    // three new samples for two old ones: they lie at 0, 2/3 and 1 1/3. For each of the three the weights of the old samples
    let weights: [[f64; 2 * REACH]; 3] = from_fn(|p| {
        let at = [0.0, 2.0 / 3.0, 1.0 / 3.0][p];
        let w: [f64; 2 * REACH] = from_fn(|k| {
            let d = k as f64 - (REACH - 1) as f64 - at;
            let window = sin(PI * (d + REACH as f64) / (2 * REACH) as f64);
            if d == 0.0 { 1.0 } else { sin(PI * d) / (PI * d) * window * window }
        });
        let sum: f64 = w.iter().sum();
        w.map(|w| w / sum)
    });
    let fade = FADE * RATE;
    (0..samples)
        .map(|n| {
            let first = (2 * n / 3) as i64 - (REACH as i64 - 1);
            let v: f64 = weights[n % 3].iter().enumerate().map(|(k, w)| w * get(first + k as i64)).sum();
            let left = samples - n;
            let fall = if left < fade { left as f64 / fade as f64 } else { 1.0 };
            round(v * gain * fall).clamp(-32768.0, 32767.0) as i16
        })
        .collect()
}
/// One side as a stream: per frame the byte that starts it, and 28 numbers of four bits.
fn pack(x: &[i16]) -> Vec<(u8, [u8; FRAME])> {
    let (mut h1, mut h2) = (0i32, 0i32);
    let mut out = vec![];
    for f in x.as_chunks::<FRAME>().0 {
        let mut best: Option<(i64, u8, [u8; FRAME], i32, i32)> = None;
        for filter in 0..4 {
            // the largest miss with the true samples says about how coarse the steps must be
            let (mut a, mut b, mut most) = (h1, h2, 0);
            for v in f {
                let want = (*v as i32) << 6;
                most = most.max((want - guess(filter, a, b)).abs() >> 6);
                (b, a) = (a, want);
            }
            let near = (0i32..=12).rev().find(|s| most <= 7 << (12 - s)).unwrap_or(0);
            for shift in (near - 1).max(0)..=(near + 1).min(12) {
                let (step, mut a, mut b, mut miss, mut bits) = (1i32 << (18 - shift), h1, h2, 0i64, [0; FRAME]);
                for (v, bit) in f.iter().zip(&mut bits) {
                    let g = guess(filter, a, b);
                    let k = (((*v as i32) << 6) - g + step / 2).div_euclid(step).clamp(-8, 7);
                    let y = k * step + g;
                    let d = (((y + 0x20) >> 6).clamp(-32768, 32767) - *v as i32) as i64;
                    miss += d * d;
                    *bit = (k & 15) as u8;
                    (b, a) = (a, y);
                }
                if best.as_ref().is_none_or(|x| miss < x.0) {
                    best = Some((miss, (filter as u8) << 4 | shift as u8, bits, a, b));
                }
            }
        }
        let (_, start, bits, a, b) = best.expect("a way to pack a frame");
        (h1, h2) = (a, b);
        out.push((start, bits));
    }
    out
}
/// The music as a stream of `size` bytes, at the loudness of the older game.
pub fn stream(m: &Music, size: usize) -> Res<Vec<u8>> {
    if m.rate * 3 != RATE * 2 || m.sides[0].len() != m.sides[1].len() || m.sides[0].is_empty() || !size.is_multiple_of(PIECE) {
        return fault("a music file of Super Sluggers has another form than expected");
    }
    let squares: f64 = m.sides.iter().flatten().map(|x| (*x as f64) * (*x as f64)).sum();
    let mean = (squares / (2 * m.sides[0].len()) as f64).sqrt();
    let gain = (LOUD / mean.max(1.0)).min(1.0);
    let samples = size / BYTES * FRAME;
    let sides: Vec<_> = std::thread::scope(|s| {
        let work = [0, 1].map(|side| s.spawn(move || pack(&stretch(m, side, samples, gain))));
        work.map(|w| w.join().expect("the music")).into()
    });
    let mut out = Vec::with_capacity(size);
    for ((l, a), (r, b)) in sides[0].iter().zip(&sides[1]) {
        out.extend([*l, *r, *l, *r]);
        out.extend(a.iter().zip(b).map(|(a, b)| b << 4 | a));
    }
    Ok(out)
}
