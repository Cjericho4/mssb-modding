//! What no camera ever sees can be left out of a park. The park is looked at from every place where the older game puts its camera, and
//! from many places over the field.
use crate::bytes::*;
use crate::fail::*;
use crate::num::V3;
use crate::park::{Object, Picture, SKIP_CLEAR, size};
use crate::workers;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Pixels along the side of a view of 90 degrees: finer than the game.
const N: usize = 1024;
type P = [f32; 3];

/// Where a triangle is: object, part, number.
pub type Place = (usize, usize, usize);
pub struct Solid {
    pub points: [P; 3],
    /// Hides nothing: cut-outs, see-through pictures, layers that add or subtract.
    pub clear: bool,
    two_sided: bool,
    pub place: Place,
}
/// The pictures with clear or half-clear places.
fn see_through(t: &[u8]) -> Res<BTreeSet<usize>> {
    let mut out = BTreeSet::new();
    for i in 0..Picture::count(t) {
        let p = Picture::read(t, i);
        let clear = match p.format {
            14 => t[p.from..p.from + size(14, p.w, p.h)?].chunks(8).any(|b| u16be(b, 0) <= u16be(b, 2) && u32be(b, 4) & u32be(b, 4) >> 1 & 0x55555555 != 0),
            8 | 9 => (0..p.colours).map(|k| u16be(t, p.palette + 2 * k)).any(|c| match p.palette_kind {
                0 => c >> 8 != 255,
                2 => c & 0x8000 == 0 && c >> 12 < 7,
                _ => false,
            }),
            _ => true,
        };
        if clear {
            out.insert(i);
        }
    }
    Ok(out)
}
/// Marks the parts whose fully clear pixels would hide what is drawn behind them later: mixed by their alpha, but with depth.
pub fn skip_clear(objects: &mut [Object], t: &[u8]) -> Res<()> {
    let clear = see_through(t)?;
    for o in objects {
        let (faint, colours) = (o.colour_format == 3, &o.colours);
        for p in o.parts.iter_mut().filter(|p| p.mode >> 2 & 3 == 1 && p.mode >> 8 & 1 == 1) {
            if p.pictures().any(|i| clear.contains(&i)) || faint && p.tris.iter().flatten().any(|c| colours[c[1] as usize][1] & 15 == 0) {
                p.mode |= SKIP_CLEAR;
            }
        }
    }
    Ok(())
}
/// Every triangle of the park, and what it hides.
pub fn solids(objects: &[Object], t: &[u8]) -> Res<Vec<Solid>> {
    let (clear, mut out) = (see_through(t)?, vec![]);
    for (oi, o) in objects.iter().enumerate() {
        let faint = |c: u32| o.colour_format == 3 && o.colours[c as usize][1] & 15 != 15;
        for (pi, p) in o.parts.iter().enumerate() {
            let (blend, always) = (p.mode >> 2 & 3, p.mode >> 5 & 7 == 7);
            // painted over its own reflection: only its level ground hides things
            let floor = always && blend < 2;
            let weak = p.mode >> 10 & 1 == 1 || p.mode >> 8 & 1 == 0 || blend > 1 || p.pictures().next().is_some_and(|n| clear.contains(&n));
            for (ti, tri) in p.tris.iter().enumerate() {
                let v = tri.map(|c| o.points[c[0] as usize]);
                if floor && v.iter().any(|v| v[1].abs() >= 0.35) {
                    continue;
                }
                let clear = !floor && (weak || tri.iter().any(|c| faint(c[1])));
                out.push(Solid { points: v.map(|v| v.map(|x| x as f32)), clear, two_sided: p.mode & 1 == 1, place: (oi, pi, ti) });
            }
        }
    }
    Ok(out)
}

/// A place on one of the older game's camera flights.
fn eye(d: &[u8], flight: usize, frame: usize) -> Option<V3> {
    let word = |o: usize| (o + 4 <= d.len()).then(|| at(d, o));
    let half = |o: usize| (o + 2 <= d.len()).then(|| u16be(d, o) as usize);
    let o = flight + word(flight + 12)?;
    let (n, step) = (half(o + 4)?, *[52, 56, 48].get(*d.get(o + 6)? as usize)?);
    let mut k = o + 12;
    let place = |k: usize| (k + 16 <= d.len()).then(|| [4, 8, 12].map(|i| f32be(d, k + i)));
    let last = (k + n * step).checked_sub(step)?;
    if n < 2 || frame >= half(last)? {
        return place(last);
    }
    while half(k + step)? <= frame {
        k += step;
    }
    let (a, b, from, to) = (half(k)? as f64, half(k + step)? as f64, place(k)?, place(k + step)?);
    Some([0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * (frame as f64 - a) / (b - a)))
}
/// Where cameras are: along every flight of the camera file, and 450 places in a box over the field.
pub fn eyes(cameras: &[u8]) -> Vec<P> {
    let mut places: BTreeSet<[i32; 3]> = BTreeSet::new();
    for (i, flight) in (0..cameras.len() / 4).map(|i| at(cameras, 4 * i)).take_while(|m| *m != 0).enumerate() {
        // 288 to 303 are those of the older game's Toy Field
        if (288..=303).contains(&i) || flight + 16 > cameras.len() {
            continue;
        }
        let Some(all) = (0..=u16be(cameras, flight + 4) as usize).step_by(30).map(|f| eye(cameras, flight, f)).collect::<Option<Vec<_>>>() else { continue };
        for [x, h, z] in all.into_iter().filter(|v| v.iter().all(|x| x.abs() < 400.0)) {
            let near = |x: f64, step: f64| (step * (x / step).round_ties_even()) as i32;
            places.insert([near(x, 3.0), -near(h.abs(), 2.0).max(1), near(z, 3.0)]);
        }
    }
    let spread = |mut i: usize, b: usize| {
        let (mut f, mut r) = (1.0f32, 0.0);
        while i > 0 {
            f /= b as f32;
            r += f * (i % b) as f32;
            i /= b;
        }
        r
    };
    let over = (1..=450).map(|i| [-60.0 + 120.0 * spread(i, 2), -60.0 + (-0.6 - -60.0) * spread(i, 3), -60.0 + 175.0 * spread(i, 5)]);
    places.iter().map(|p| p.map(|x| x as f32)).chain(over).collect()
}

/// How many pixels each triangle fills in all views together. 0: nobody ever sees it.
pub fn pixels(solids: &[Solid], eyes: &[P], go_on: &(dyn Fn(usize, usize) -> bool + Sync)) -> Res<Vec<u64>> {
    // few big pieces of work: each has its own long list of numbers
    let lots: Vec<&[P]> = eyes.chunks(16).collect();
    let mut sum = vec![0u64; solids.len()];
    workers::in_order(
        workers::usual(),
        &lots,
        |lot| Ok(look(solids, lot)),
        |i, seen| {
            sum.iter_mut().zip(seen).for_each(|(a, b)| *a += b);
            if go_on(i + 1, lots.len()) { Ok(()) } else { Err(Fail::Stopped) }
        },
    )?;
    Ok(sum)
}
fn look(solids: &[Solid], eyes: &[P]) -> Vec<u64> {
    let (mut depth, mut top, mut seen) = (vec![0f32; N * N], vec![u32::MAX; N * N], vec![0u64; solids.len()]);
    for (e, face) in eyes.iter().flat_map(|e| (0..6).map(move |f| (e, f))) {
        depth.fill(0.0);
        top.fill(u32::MAX);
        for pass in [false, true] {
            for (i, s) in solids.iter().enumerate().filter(|s| s.1.clear == pass) {
                let p = s.points.map(|v| [v[0] - e[0], v[1] - e[1], v[2] - e[2]]);
                let ([a, b, c], sub) = (p, |a: P, b: P| [a[0] - b[0], a[1] - b[1], a[2] - b[2]]);
                let (u, w) = (sub(b, a), sub(c, a));
                let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                // the front runs clockwise: its normal points away from the eye
                if !s.two_sided && n[0] * -a[0] + n[1] * -a[1] + n[2] * -a[2] >= 0.0 {
                    continue;
                }
                let q = p.map(|v| match face {
                    0 => [v[1], v[2], v[0]],
                    1 => [v[1], v[2], -v[0]],
                    2 => [v[0], v[2], v[1]],
                    3 => [v[0], v[2], -v[1]],
                    4 => v,
                    _ => [v[0], v[1], -v[2]],
                });
                draw(&q, |o, d| {
                    if d < depth[o] * if pass { 0.9999 } else { 1.0 } {
                        return;
                    }
                    if pass {
                        seen[i] += 1;
                    } else {
                        (depth[o], top[o]) = (d, i as u32);
                    }
                });
            }
        }
        top.iter().filter(|i| **i != u32::MAX).for_each(|i| seen[*i as usize] += 1);
    }
    seen
}
/// Calls `put` for every pixel of a triangle, with its place and its nearness.
fn draw(q: &[P; 3], mut put: impl FnMut(usize, f32)) {
    // cut off what is nearer than 0.3 m
    let (mut c, mut n) = ([[0f32; 3]; 4], 0);
    for j in 0..3 {
        let (a, b) = (q[j], q[(j + 1) % 3]);
        let (u, v) = (a[2] - 0.3, b[2] - 0.3);
        if u >= 0.0 {
            c[n] = a;
            n += 1;
        }
        if u * v < 0.0 {
            let k = u / (u - v);
            c[n] = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, 0.3];
            n += 1;
        }
    }
    if n < 3 {
        return;
    }
    let half = N as f32 / 2.0;
    let s = c.map(|v| if v[2] > 0.0 { [v[0] / v[2] * half + half, v[1] / v[2] * half + half, 1.0 / v[2]] } else { [0.0; 3] });
    for j in 1..n - 1 {
        let (a, b, c) = (s[0], s[j], s[j + 1]);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area == 0.0 {
            continue;
        }
        let from = |k: usize| (a[k].min(b[k]).min(c[k]) - 0.5).ceil().clamp(0.0, N as f32) as usize;
        let to = |k: usize| ((a[k].max(b[k]).max(c[k]) - 0.5).floor() + 1.0).clamp(0.0, N as f32) as usize;
        for y in from(1)..to(1) {
            for x in from(0)..to(0) {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let g = ((fx - a[0]) * (c[1] - a[1]) - (fy - a[1]) * (c[0] - a[0])) / area;
                let h = ((b[0] - a[0]) * (fy - a[1]) - (b[1] - a[1]) * (fx - a[0])) / area;
                if g < 0.0 || h < 0.0 || g + h > 1.0 {
                    continue;
                }
                put(y * N + x, a[2] + (b[2] - a[2]) * g + (c[2] - a[2]) * h);
            }
        }
    }
}

/// What a program before this one has found out: `data/seen.json`, made by `examples/seen.rs`. To look from everywhere takes more than half of
/// the time of a stadium, and the discs are the same for everybody, so the answer is too. Only numbers of ours, nothing of the game. One entry
/// per stadium: `from`, a checksum of what it was calculated from; `triangles`, how many there are; `hidden`, those that nobody sees, always the
/// first number of a row and how many follow; `pixels`, for each picture its number and how many pixels it fills.
static KNOWN: &str = include_str!("../data/seen.json");
/// The checksum of everything that the answer depends on. Raise the first number if the way of looking changes.
fn question(objects: &[Object], solids: &[Solid], eyes: &[P]) -> String {
    let mut b: Vec<u8> = vec![1];
    let point = |b: &mut Vec<u8>, p: &P| p.iter().for_each(|x| b.extend(x.to_be_bytes()));
    eyes.iter().for_each(|e| point(&mut b, e));
    for s in solids {
        s.points.iter().for_each(|p| point(&mut b, p));
        let (o, p, _) = s.place;
        b.extend([s.clear as u8, s.two_sided as u8, objects[o].parts[p].ordered() as u8]);
        objects[o].parts[p].pictures().for_each(|i| b.extend((i as u16).to_be_bytes()));
    }
    sha(&b)[..16].into()
}
/// Pairs of numbers.
fn pairs(v: &Value) -> Option<Vec<(u64, u64)>> {
    let v: Vec<u64> = v.as_array()?.iter().map(Value::as_u64).collect::<Option<_>>()?;
    Some(v.as_chunks::<2>().0.iter().map(|p| (p[0], p[1])).collect())
}
fn find_in(file: &str, solids: &[Solid], question: &str) -> Option<Seen> {
    let all: Value = serde_json::from_str(file).ok()?;
    let e = all.as_object()?.values().find(|e| e["from"] == question && e["triangles"] == solids.len())?;
    let mut hidden = BTreeSet::new();
    for (from, n) in pairs(&e["hidden"])? {
        hidden.extend(solids.get(from as usize..(from + n) as usize)?.iter().map(|s| s.place));
    }
    Some(Seen { hidden, share: pairs(&e["pixels"])?.into_iter().map(|(i, n)| (i as usize, n)).collect() })
}
/// An entry for the file.
fn entry(seen: &Seen, solids: &[Solid], question: &str) -> Value {
    let mut hidden: Vec<[usize; 2]> = vec![];
    for (i, _) in solids.iter().enumerate().filter(|(_, s)| seen.hidden.contains(&s.place)) {
        match hidden.last_mut() {
            Some(l) if l[0] + l[1] == i => l[1] += 1,
            _ => hidden.push([i, 1]),
        }
    }
    json!({"from": question, "triangles": solids.len(), "hidden": hidden.concat(), "pixels": seen.share.iter().flat_map(|(i, n)| [*i as u64, *n]).collect::<Vec<_>>()})
}
/// What nobody sees. From the file if it is known there, else by looking. `new`: look in every case, and give the entry for the file.
pub fn find(objects: &[Object], solids: &[Solid], eyes: &[P], new: bool, go_on: &(dyn Fn(usize, usize) -> bool + Sync)) -> Res<(Seen, Value)> {
    let question = question(objects, solids, eyes);
    if let Some(s) = find_in(KNOWN, solids, &question).filter(|_| !new) {
        return Ok((s, Value::Null));
    }
    let s = seen(objects, solids, &pixels(solids, eyes, go_on)?);
    let e = if new { entry(&s, solids, &question) } else { Value::Null };
    Ok((s, e))
}

/// What the views say about a park.
#[derive(PartialEq)]
pub struct Seen {
    /// Triangles that nobody sees, except in parts whose order counts.
    pub hidden: BTreeSet<Place>,
    /// Pixels that each picture fills.
    pub share: BTreeMap<usize, u64>,
}
pub fn seen(objects: &[Object], solids: &[Solid], pixels: &[u64]) -> Seen {
    let mut s = Seen { hidden: BTreeSet::new(), share: BTreeMap::new() };
    for (solid, n) in solids.iter().zip(pixels) {
        let p = &objects[solid.place.0].parts[solid.place.1];
        if *n == 0 && !p.ordered() {
            s.hidden.insert(solid.place);
        }
        p.pictures().for_each(|i| *s.share.entry(i).or_default() += n);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The file is complete, and an entry comes back as it was. That it fits the discs is seen in the checksums of a build, which is fast only then.
    #[test]
    fn what_is_known() {
        let all: Value = serde_json::from_str(KNOWN).unwrap();
        let versions = crate::pages::versions(&crate::stadium::ALL.iter().collect::<Vec<_>>(), true);
        assert_eq!(all.as_object().unwrap().len(), versions.len());
        assert!(all.as_object().unwrap().values().all(|e| pairs(&e["hidden"]).unwrap().iter().all(|(a, n)| a + n <= e["triangles"].as_u64().unwrap())));
        let solids: Vec<Solid> = (0..19).map(|i| Solid { points: [[i as f32; 3]; 3], clear: false, two_sided: false, place: (0, i / 7, i % 7) }).collect();
        let s = Seen { hidden: [2, 3, 4, 9, 18].iter().map(|i| solids[*i].place).collect(), share: [(0, 5), (300, 1 << 40)].into() };
        let e = entry(&s, &solids, "7");
        assert_eq!(e["hidden"], json!([2, 3, 9, 1, 18, 1]));
        let f = json!({"a": e}).to_string();
        assert!(find_in(&f, &solids, "7") == Some(s) && find_in(&f, &solids, "8").is_none() && find_in(&f, &solids[1..], "7").is_none());
    }
}
