//! Animation clips. Both games store them almost the same way: per joint a row of keys, with several kinds of curves between them.
use crate::bytes::*;
use crate::fail::*;
use crate::num::*;

/// What a joint does at one moment: only the parts that move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub turn: Option<Quat>,
    pub euler: Option<V3>,
    pub place: Option<V3>,
    pub scale: Option<V3>,
}
#[derive(Clone, Copy, Debug, Default)]
struct Curve<T> {
    before: T,
    after: T,
    ease: [f64; 2],
}
#[derive(Clone, Debug, Default)]
pub struct Key {
    pub time: f64,
    pub pose: Pose,
    turn: Option<Curve<Quat>>,
    euler: Option<Curve<V3>>,
    place: Option<Curve<V3>>,
    scale: Option<Curve<V3>>,
}
#[derive(Clone, Debug)]
pub struct Track {
    /// Number of the joint: the track number in Super Sluggers, the bone number in Superstar Baseball.
    pub joint: u16,
    pub length: f64,
    /// Two bits for the place, two for the scale, three for the turn.
    pub mix: u8,
    pub keys: Vec<Key>,
}
#[derive(Clone, Debug, Default)]
pub struct Clip {
    pub tracks: Vec<Track>,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Game {
    Sluggers,
    Baseball,
}

/// Numbers in one of the consoles' packed forms, as fractions, and how many bytes they took.
fn numbers<const N: usize>(b: &[u8], o: usize, packed: u8) -> Res<([f64; N], usize)> {
    let k = 1.0 / (1u32 << (packed & 15)) as f64;
    let size = match packed >> 4 {
        0 | 1 => 1,
        2 | 3 => 2,
        4 => 4,
        _ => return fault(format!("number format {packed:02x}")),
    };
    if o + N * size > b.len() {
        return fault("a clip points outside its file");
    }
    let mut v = [0.0; N];
    for (i, x) in v.iter_mut().enumerate() {
        let p = o + i * size;
        *x = match packed >> 4 {
            0 => b[p] as f64 * k,
            1 => b[p] as i8 as f64 * k,
            2 => u16be(b, p) as f64 * k,
            3 => i16be(b, p) as f64 * k,
            _ => f32be(b, p),
        };
    }
    Ok((v, N * size))
}

fn curve<const N: usize>(b: &[u8], o: &mut usize, packed: u8, eased: bool) -> Res<Curve<[f64; N]>> {
    let (before, n) = numbers::<N>(b, *o, packed)?;
    let (after, _) = numbers::<N>(b, *o + n, packed)?;
    *o += 2 * n;
    let mut ease = [0.0; 2];
    if eased {
        ease = numbers::<2>(b, *o, 0x3E)?.0;
        *o += 4;
    }
    Ok(Curve { before, after, ease })
}

/// All clips of one file.
pub fn read(b: &[u8], game: Game) -> Res<Vec<Clip>> {
    if b.len() < 24 {
        return fault("an animation file is empty");
    }
    let (first, count) = (at(b, 4), u16be(b, 10) as usize);
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = first + 12 * i;
        let (tracks, n) = (at(b, s + 4), u16be(b, s + 8) as usize);
        let mut clip = Clip::default();
        for j in 0..n {
            let o = tracks + 16 * j;
            let (length, keys, total) = (f32be(b, o), at(b, o + 4), u16be(b, o + 8) as usize);
            let (joint, packed, mut kind, mut mix) = (u16be(b, o + 10), b[o + 12], b[o + 13], b[o + 14]);
            if game == Game::Sluggers {
                // the rows of 0xC000 and up fade a colour, they move no joint
                if kind & 0x1F == 0 || joint >= 0xC000 {
                    continue;
                }
                kind &= 0x1F;
                if (0..total).any(|k| u32be(b, keys + 12 * k + 8) == 0) {
                    // no curves stored: the joint goes straight from key to key
                    mix = u8::from(mix & 3 != 0) | if mix >> 2 & 3 != 0 { 4 } else { 0 } | if mix >> 4 & 7 != 0 { 0x60 } else { 0 };
                }
            }
            let mut track = Track { joint, length, mix, keys: Vec::with_capacity(total) };
            for k in 0..total {
                let q = keys + 12 * k;
                track.keys.push(key(b, f32be(b, q), at(b, q + 4), at(b, q + 8), packed, kind, mix, game)?);
            }
            clip.tracks.push(track);
        }
        out.push(clip);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn key(b: &[u8], time: f64, mut o: usize, mut c: usize, packed: u8, kind: u8, mix: u8, game: Game) -> Res<Key> {
    let mut k = Key { time, ..Default::default() };
    if kind & 0x10 != 0 {
        return Ok(k);
    }
    if kind & 2 != 0 {
        let (v, n) = numbers(b, o, packed)?;
        k.pose.scale = Some(v);
        o += n;
        if kind & 0x20 != 0 {
            o += numbers::<4>(b, o, packed)?.1; // the axes of the scale; no character of ours uses them
        }
    }
    if kind & 8 != 0 {
        let (v, n) = numbers(b, o, 0x3E)?;
        k.pose.turn = Some(v);
        o += n;
    } else if kind & 4 != 0 {
        let (v, n) = numbers(b, o, packed)?;
        k.pose.euler = Some(v);
        o += n;
    }
    if kind & 1 != 0 {
        k.pose.place = Some(numbers(b, o, packed)?.0);
    }
    let modes = (mix & 3, mix >> 2 & 3, mix >> 4 & 7);
    // Super Sluggers stores the scale's curve even for some joints without scale keys. It is then unused.
    if modes.1 >= 2 && (kind & 2 != 0 || game == Game::Sluggers) {
        let v = curve(b, &mut c, packed, modes.1 == 3)?;
        k.scale = (kind & 2 != 0).then_some(v);
    }
    if kind & 8 != 0 && matches!(modes.2, 4 | 5) {
        k.turn = Some(curve(b, &mut c, 0x3E, modes.2 == 5)?);
    } else if kind & 4 != 0 && modes.2 == 2 {
        k.euler = Some(curve(b, &mut c, packed, false)?);
    }
    if kind & 1 != 0 && modes.0 >= 2 {
        k.place = Some(curve(b, &mut c, packed, modes.0 == 3)?);
    }
    Ok(k)
}

/// Some models of Super Sluggers' stadiums change their shape without joints: how much of each other shape is added at this time of a clip.
pub fn shapes(b: &[u8], clip: usize, time: f64) -> Res<Vec<(usize, f64)>> {
    if b.len() < 24 || clip >= u16be(b, 10) as usize {
        return fault("there is no such animation");
    }
    let s = at(b, 4) + 12 * clip;
    let mut out = vec![];
    for o in (0..u16be(b, s + 8) as usize).map(|j| at(b, s + 4) + 16 * j) {
        let (keys, total, id, mode) = (at(b, o + 4), u16be(b, o + 8) as usize, u16be(b, o + 10), b[o + 14] & 15);
        // 0x4000 + the number of the shape, from 1. 0x8000 and up move pictures and colours
        if id >> 8 != 0x40 || total == 0 {
            continue;
        }
        if mode > 2 {
            return fault(format!("a shape moves in the way {mode}"));
        }
        // of each key: how much, and the handles of the curve before and after it
        let part = |k: usize, at: usize| u16be(b, keys + 12 * k + at) as i16 as f64 / (1u32 << (b[o + 12] & 15)) as f64;
        let when = |k: usize| f32be(b, keys + 12 * k);
        let after = (0..total).find(|k| time < when(*k)).unwrap_or(total);
        let v = if after == 0 || after == total || mode == 0 {
            part(after.max(1) - 1, 4)
        } else {
            let k = after - 1;
            let (p, q, u) = (part(k, 4), part(after, 4), (time - when(k)) / (when(after) - when(k)));
            let (r, s) = if mode == 2 { (p + part(k, 10), q + part(after, 8)) } else { (p + (q - p) / 3.0, q - (q - p) / 3.0) };
            let w = 1.0 - u;
            w * w * w * p + 3.0 * u * w * w * r + 3.0 * u * u * w * s + u * u * u * q
        };
        out.push((id as usize & 0xFF, v));
    }
    Ok(out)
}

/// The game's own way of easing in and out, with its odd step in the middle.
fn eased(u: f64, mut a: f64, mut b: f64) -> f64 {
    if u == 0.0 || u == 1.0 || a + b == 0.0 {
        return u;
    }
    let total = a + b;
    if total > 1.0 {
        a /= total;
        b /= total;
    }
    let c = 0.5 - 1.0 / total;
    if u < a {
        u * u * c / a
    } else if u < 1.0 - b {
        c * (2.0 * u - a)
    } else {
        1.0 - (1.0 - u) * (1.0 - u) * c / b
    }
}

fn between(mode: u8, a: V3, b: V3, ca: Option<&Curve<V3>>, cb: Option<&Curve<V3>>, u: f64) -> V3 {
    let v = 1.0 - u;
    match (mode, ca, cb) {
        (0, ..) => a,
        (2, Some(ca), Some(cb)) => [0, 1, 2].map(|i| v * v * v * a[i] + 3.0 * u * (v * v) * (a[i] + ca.after[i]) + 3.0 * u * u * v * (b[i] + cb.before[i]) + u * u * u * b[i]),
        (3, Some(ca), Some(cb)) => {
            let u = eased(u, ca.ease[1], cb.ease[0]);
            let (u2, u3) = (u * u, u * u * u);
            [0, 1, 2].map(|i| (2.0 * u3 - 3.0 * u2 + 1.0) * a[i] + (3.0 * u2 - 2.0 * u3) * b[i] + (u3 - 2.0 * u2 + u) * ca.after[i] + (u3 - u2) * cb.before[i])
        }
        _ => [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u), // equal ends stay exactly equal
    }
}

impl Track {
    /// The pose of this joint. After the last key it stays as it is.
    pub fn at(&self, time: f64) -> Pose {
        let k = &self.keys;
        if k.len() == 1 || time <= k[0].time {
            return k[0].pose;
        }
        let Some(i) = (0..k.len() - 1).find(|&i| time < k[i + 1].time) else { return k[k.len() - 1].pose };
        let (a, b) = (&k[i], &k[i + 1]);
        let span = b.time - a.time;
        let u = if span != 0.0 { (time - a.time) / span } else { 0.0 };
        let (mp, ms, mt) = (self.mix & 3, self.mix >> 2 & 3, self.mix >> 4 & 7);
        let mut p = Pose::default();
        if let (Some(x), Some(y)) = (a.pose.scale, b.pose.scale) {
            p.scale = Some(between(ms, x, y, a.scale.as_ref(), b.scale.as_ref(), u));
        }
        if let (Some(mut x), Some(mut y)) = (a.pose.euler, b.pose.euler) {
            if mt == 1 {
                for i in 0..3 {
                    if x[i] - y[i] > 180.0 {
                        x[i] -= 360.0;
                    } else if x[i] - y[i] < -180.0 {
                        y[i] -= 360.0;
                    }
                }
            }
            p.euler = Some(between(mt, x, y, a.euler.as_ref(), b.euler.as_ref(), u));
        }
        if let (Some(x), Some(y)) = (a.pose.place, b.pose.place) {
            p.place = Some(between(mp, x, y, a.place.as_ref(), b.place.as_ref(), u));
        }
        if let (Some(x), Some(y)) = (a.pose.turn, b.pose.turn) {
            p.turn = Some(match (mt, &a.turn, &b.turn) {
                (0, ..) => x,
                (4 | 5, Some(ca), Some(cb)) => {
                    let u = if mt == 5 { eased(u, ca.ease[1], cb.ease[0]) } else { u };
                    slerp(&slerp(&x, &y, u), &slerp(&ca.after, &cb.before, u), 2.0 * u * (1.0 - u))
                }
                _ => slerp(&x, &y, u),
            });
        }
        p
    }
}

impl Clip {
    pub fn length(&self) -> f64 {
        self.tracks.iter().map(|t| t.length).fold(0.0, f64::max)
    }
    /// (joint, pose) of every moving joint. If a joint has two tracks, the later one counts.
    pub fn at(&self, time: f64) -> Vec<(u16, Pose)> {
        self.tracks.iter().map(|t| (t.joint, t.at(time.min(t.length)))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_shape_comes_and_goes() {
        let mut o = Out::default();
        // one clip with a track of a colour and one of shape 1: nothing at 0, all of it at 4, nothing at 8
        o.w(0).w(24).w(1).zeros(12);
        o.w(0).w(36).w(2 << 16);
        for (track, kind) in [(0xC008, 0x3701_0000u32), (0x4001, 0x3E60_0200)] {
            o.w(8.0f32.to_bits() as usize).w(68).w(3 << 16 | track).w(kind as usize);
        }
        for (time, much) in [(0.0f32, 0), (4.0, 0x4000), (8.0, 0)] {
            o.w(time.to_bits() as usize).w(much << 16).w(0);
        }
        let much = |t: f64| shapes(&o.0, 0, t).unwrap();
        assert_eq!([0.0, 1.0, 2.0, 4.0, 6.0, 9.0].map(much), [0.0, 0.15625, 0.5, 1.0, 0.5, 0.0].map(|v| vec![(1, v)]));
        assert!(shapes(&o.0, 1, 0.0).is_err());
        // the joints do not see it
        assert!(read(&o.0, Game::Sluggers).is_err() || read(&o.0, Game::Sluggers).unwrap()[0].tracks.is_empty());
    }
}
