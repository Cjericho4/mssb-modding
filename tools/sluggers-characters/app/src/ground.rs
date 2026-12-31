//! What the ball and the players touch. Both games store it alike, in the same space. A few kinds of surface have other numbers here.
use crate::bytes::*;
use crate::fail::*;
use crate::num::*;
use std::collections::BTreeMap;

/// How far the ground goes that is added around the park.
const FAR: f64 = 260.0;
/// In foul ground, this is added to the number of a surface.
const FOUL: u16 = 0x80;
const STRUCTURE: u16 = 3;
/// Players climb this wall and jump off it.
const WALL: u16 = 2;
/// Like it for the ball, but no player can use it.
const SMOOTH: u16 = 5;
pub type Face = ([V3; 3], u16);

/// All triangles with their surfaces.
pub fn read(c: &[u8]) -> Res<Vec<Face>> {
    let mut out = vec![];
    for i in 0..*c.get(1).unwrap_or(&0) as usize {
        let mut o = at(c, 8 + 4 * i);
        while o + 4 <= c.len() {
            let (strip, n) = (u16be(c, o), u16be(c, o + 2) as usize);
            if n == 0 || strip > 1 {
                break;
            }
            let count = if strip == 1 { n + 2 } else { 3 * n };
            if o + 4 + 16 * count > c.len() {
                return fault("the ground of a stadium ends too early");
            }
            let p: Vec<(V3, u16)> = (0..count).map(|j| o + 4 + 16 * j).map(|q| ([0, 4, 8].map(|k| f32be(c, q + k)), u16be(c, q + 12))).collect();
            o += 4 + 16 * count;
            for j in 0..n {
                let k = if strip == 1 { j } else { 3 * j };
                let (a, b, d) = (p[k], p[k + 1], p[k + 2]);
                out.push((if strip == 1 && j % 2 == 1 { [d.0, b.0, a.0] } else { [a.0, b.0, d.0] }, d.1));
            }
        }
    }
    Ok(out)
}
/// Twice the area as seen from above, with a sign.
pub fn area(a: V3, b: V3, c: V3) -> f64 {
    (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2])
}
fn flat(q: &[V3; 3]) -> f64 {
    area(q[0], q[1], q[2])
}
/// The part of a shape where `keep` is not negative.
fn cut(q: &[V3], keep: impl Fn(f64, f64) -> f64) -> Vec<V3> {
    let mut out = vec![];
    for (a, b) in q.iter().zip(q.iter().cycle().skip(1)) {
        let (u, v) = (keep(a[0], a[2]), keep(b[0], b[2]));
        if u >= 0.0 {
            out.push(*a);
        }
        if u * v < 0.0 {
            let k = u / (u - v);
            out.push([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k));
        }
    }
    out
}
/// Cuts a level triangle along the foul lines, x = z and x = -z.
fn by_foul_line(q: &[V3], surface: u16) -> Vec<Face> {
    let (east, west) = (|x: f64, z: f64| z - x, |x: f64, z: f64| z + x);
    let mut out = vec![];
    for (piece, s) in [(cut(&cut(q, east), west), surface), (cut(q, |x, z| x - z), surface | FOUL), (cut(&cut(q, |x, z| -x - z), east), surface | FOUL)] {
        out.extend(piece.windows(2).skip(1).map(|w| [piece[0], w[0], w[1]]).filter(|t| flat(t).abs() > 1e-4).map(|t| (t, s)));
    }
    out
}
/// Ground from the edge of the park out to 260 m, so that the ball never falls out of the world. Seen from home base, it starts in each
/// direction where the park's own ground first has a gap, and runs on below the stands behind it. A structure: over the fence is a home run.
fn around(faces: &[Face]) -> Res<Vec<Face>> {
    let level: Vec<&[V3; 3]> = faces.iter().map(|f| &f.0).filter(|q| flat(q).abs() > 1e-3).collect();
    // how far the ground goes without a gap, along a line beside home base
    let ray = |w: f64, aside: f64| {
        let (dx, dz) = (cos(w), sin(w));
        let mut spans = vec![];
        for q in &level {
            let side = q.map(|p| p[0] * dz - p[2] * dx + aside);
            if side.iter().all(|s| *s > 0.0) || side.iter().all(|s| *s < 0.0) {
                continue;
            }
            let along = q.map(|p| p[0] * dx + p[2] * dz);
            let mut hits: Vec<f64> = (0..3).filter(|i| side[*i] == 0.0).map(|i| along[i]).collect();
            hits.extend(
                [(0, 1), (1, 2), (2, 0)].into_iter().filter(|(i, j)| side[*i] * side[*j] < 0.0).map(|(i, j)| along[i] + (along[j] - along[i]) * side[i] / (side[i] - side[j])),
            );
            if hits.len() > 1 {
                spans.push((hits.iter().copied().fold(f64::MAX, f64::min), hits.iter().copied().fold(f64::MIN, f64::max)));
            }
        }
        spans.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut end = 0.0f64;
        for (a, b) in spans {
            if a > end + 0.5 {
                break;
            }
            end = end.max(b);
        }
        end
    };
    // three side by side, to step over cracks
    let reach = |w: f64| [-0.4, 0.1, 0.4].map(|k| ray(w, k)).into_iter().fold(0.0, f64::max);
    let mut out = vec![];
    // every 3 degrees. The foul lines, at 45 and 135, are among them
    let step = |k: usize| if k.is_multiple_of(15) { PI / 4.0 * (k / 15) as f64 } else { k as f64 * PI / 60.0 };
    for (w, v) in (0..120).map(|k| (step(k), step(k + 1))) {
        let r = (0..9).map(|k| reach(w + (v - w) * k as f64 / 8.0 + 1e-6)).fold(f64::MAX, f64::min) - 3.0;
        if r <= 0.0 {
            return fault("a stadium has no ground at home base");
        }
        let point = |x: f64, k: f64| [cos(x) * k, 0.05, sin(x) * k];
        let edge = |x: f64| FAR / cos(x).abs().max(sin(x).abs());
        let q = [point(w, r), point(v, r), point(v, edge(v)), point(w, edge(w))];
        out.extend(by_foul_line(&[q[0], q[1], q[2]], STRUCTURE));
        out.extend(by_foul_line(&[q[0], q[2], q[3]], STRUCTURE));
    }
    Ok(out)
}
fn split(mut faces: Vec<Face>, depth: usize) -> Vec<Vec<Face>> {
    if depth == 0 || faces.len() < 12 {
        return vec![faces];
    }
    let mid = |f: &Face, k: usize| (f.0[0][k] + f.0[1][k] + f.0[2][k]) / 3.0;
    let wide = |k: usize| faces.iter().map(|f| mid(f, k)).fold(f64::MIN, f64::max) - faces.iter().map(|f| mid(f, k)).fold(f64::MAX, f64::min);
    let k = if snap(wide(2)) > snap(wide(0)) { 2 } else { 0 };
    faces.sort_by(|a, b| mid(a, k).partial_cmp(&mid(b, k)).expect("a number"));
    let rest = faces.split_off(faces.len() / 2);
    [split(faces, depth - 1), split(rest, depth - 1)].concat()
}
/// In the older game the field is at height 0: players run there whatever the ground says, and a ball has landed when it is that low. The
/// field of Super Sluggers' Toy Field is a plate 15 cm higher. The ball stayed that much above the ground, and some plays did not end. So
/// the top of such a plate is moved to 0. The other stadiums have their field there already.
fn level(faces: &mut [Face]) {
    let mut heights: BTreeMap<i64, f64> = BTreeMap::new();
    for (q, t) in faces.iter() {
        let near = |k: usize| (q[k][1] - q[0][1]).abs() < 0.01 && q[k][1].abs() < 0.5;
        if matches!(t & !FOUL, 1 | 6) && (0..3).all(near) {
            *heights.entry(round(q[0][1] * 1000.0) as i64).or_default() += flat(q).abs();
        }
    }
    let Some(height) = heights.into_iter().max_by(|a, b| snap(a.1).total_cmp(&snap(b.1))).map(|h| h.0 as f64 / 1000.0).filter(|h| h.abs() > 0.01) else { return };
    faces.iter_mut().flat_map(|f| &mut f.0).filter(|p| (p[1] - height).abs() < 0.005).for_each(|p| p[1] = 0.0);
}
/// The ground of a park as the older game wants it. `as_before`: without `level`, as in version 2.2.0. `open_fence`: in fair ground every wall
/// becomes one that players can climb and jump off, as in all stadiums of the older game.
pub fn convert(c: &[u8], as_before: bool, open_fence: bool) -> Res<(Vec<u8>, Vec<Face>)> {
    let mut faces = vec![];
    for (q, t) in read(c)? {
        match t & !FOUL {
            13 => faces.extend(by_foul_line(&q, STRUCTURE)), // outside the fence, with no fair and foul halves
            12 => faces.push((q, 1 | t & FOUL)),             // the roots in DK Jungle: ground to run on
            SMOOTH if open_fence && t & FOUL == 0 => faces.push((q, WALL)),
            1..=11 => faces.push((q, t)),
            s => return fault(format!("surface {s} in a stadium")),
        }
    }
    if !as_before {
        level(&mut faces);
    }
    let up = faces.iter().filter(|f| matches!(f.1, 1 | 6)).map(|f| flat(&f.0)).sum::<f64>() > 0.0;
    let more = around(&faces)?;
    faces.extend(more.into_iter().map(|(q, t)| (if (flat(&q) > 0.0) == up { q } else { [q[0], q[2], q[1]] }, t)));
    let groups = split(faces.clone(), 4);
    let n = groups.len();
    let mut o = Out::default();
    o.b(0).b(n).b(0x43).b(0).w(8 + 4 * n);
    o.zeros(4 * n);
    for g in &groups {
        let points = || g.iter().flat_map(|f| f.0);
        for (from, pick, more) in [(f64::MAX, f64::min as fn(f64, f64) -> f64, -1.0), (f64::MIN, f64::max, 1.0)] {
            (0..3).for_each(|k| {
                o.f(points().map(|p| p[k]).fold(from, pick) + more);
            });
        }
    }
    for (i, g) in groups.iter().enumerate() {
        let from = o.len();
        o.put32(8 + 4 * i, from);
        o.h(0).h(g.len());
        for (q, t) in g {
            for p in q {
                o.f(p[0]).f(p[1]).f(p[2]).h(*t as usize).h(0);
            }
        }
        o.w(0);
    }
    Ok((o.0, faces))
}
