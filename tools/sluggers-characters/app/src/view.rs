//! Draws a picture of a stadium from its model, for the menu. Only for stadiums of which Super Sluggers has no picture of its own.
use crate::fail::*;
use crate::num::*;
use crate::park::{self, Object, SKIP_CLEAR};
use crate::sluggers::Picture;
use std::collections::BTreeMap;

/// Where the picture is taken from, and what is in its middle. In the older game's space: up is towards -y, the outfield towards +z.
pub struct Camera {
    pub eye: V3,
    pub look: V3,
    /// Half the width of the picture, seen from one metre away.
    pub half: f64,
}
/// Points per pixel, in each direction.
const FINE: usize = 3;
const NEAR: f64 = 0.5;

/// A corner: place seen from the camera, colour, texture points per layer.
#[derive(Clone)]
struct Point {
    p: V3,
    c: [f64; 4],
    uv: Vec<[f64; 2]>,
}
fn between(a: &Point, b: &Point, t: f64) -> Point {
    let m = |x: f64, y: f64| x + (y - x) * t;
    Point { p: [0, 1, 2].map(|k| m(a.p[k], b.p[k])), c: [0, 1, 2, 3].map(|k| m(a.c[k], b.c[k])), uv: a.uv.iter().zip(&b.uv).map(|(a, b)| [m(a[0], b[0]), m(a[1], b[1])]).collect() }
}
/// The colour at a place of a picture that repeats. Mixed from the four nearest pixels.
fn texel(t: &Picture, [u, v]: [f64; 2]) -> [f64; 4] {
    let (x, y) = (u * t.w as f64 - 0.5, v * t.h as f64 - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let g = |dx: i64, dy: i64| t.px[(y0 as i64 + dy).rem_euclid(t.h as i64) as usize * t.w + (x0 as i64 + dx).rem_euclid(t.w as i64) as usize];
    let (a, b, c, d) = (g(0, 0), g(1, 0), g(0, 1), g(1, 1));
    [0, 1, 2, 3].map(|k| ((a[k] as f64 * (1.0 - fx) + b[k] as f64 * fx) * (1.0 - fy) + (c[k] as f64 * (1.0 - fx) + d[k] as f64 * fx) * fy) / 255.0)
}
fn colour(format: u8, c: [u8; 2]) -> [f64; 4] {
    let v = u16::from_be_bytes(c) as u32;
    let x = |shift: u32, most: u32| (v >> shift & most) as f64 / most as f64;
    if format == 3 { [x(12, 15), x(8, 15), x(4, 15), x(0, 15)] } else { [x(11, 31), x(5, 63), x(0, 31), 1.0] }
}
/// The picture, `w` x `h` pixels.
pub fn take(objects: &[Object], textures: &[u8], at: &Camera, w: usize, h: usize) -> Res<Picture> {
    let mut pictures: BTreeMap<usize, Picture> = BTreeMap::new();
    for i in objects.iter().flat_map(|o| &o.parts).flat_map(|p| p.pictures()) {
        if let std::collections::btree_map::Entry::Vacant(e) = pictures.entry(i) {
            e.insert(park::Picture::read(textures, i).pixels(textures)?);
        }
    }
    let ahead = unit(sub(at.look, at.eye));
    let right = unit(cross([0.0, 1.0, 0.0], ahead));
    let down = cross(ahead, right);
    let seen: M3 = [right, down, ahead];
    let (fw, fh) = (w * FINE, h * FINE);
    let k = fw as f64 / 2.0 / at.half;
    let (mut depth, mut out) = (vec![0.0f64; fw * fh], vec![[0.0f64; 3]; fw * fh]);
    // the skies first, as in the game
    let order = [true, false].into_iter().flat_map(|sky| objects.iter().flat_map(move |o| o.parts.iter().filter(move |p| o.sky(p) == sky).map(move |p| (o, p))));
    for (o, p) in order {
        let (blend, how, test, write) = (p.mode >> 2 & 3, p.mode >> 5 & 7, p.mode >> 4 & 1 == 1, p.mode >> 8 & 1 == 1);
        let least = if p.mode >> 10 & 1 == 1 {
            128.0 / 255.0
        } else if p.mode & SKIP_CLEAR != 0 {
            8.0 / 255.0
        } else {
            0.0
        };
        let layers: Vec<&Picture> = p.pictures().map(|i| &pictures[&i]).collect();
        for t in &p.tris {
            let v = t.map(|c| Point {
                p: mv(&seen, sub(o.points[c[0] as usize], at.eye)),
                c: colour(o.colour_format, o.colours[c[1] as usize]),
                uv: (0..p.ops.len()).map(|k| o.coords[k][c[2 + k] as usize]).collect(),
            });
            // the front runs clockwise
            if p.mode & 1 == 0 && dot(cross(sub(v[1].p, v[0].p), sub(v[2].p, v[0].p)), v[0].p) <= 0.0 {
                continue;
            }
            let mut cut: Vec<Point> = vec![];
            for i in 0..3 {
                let (a, b) = (&v[i], &v[(i + 1) % 3]);
                if a.p[2] >= NEAR {
                    cut.push(a.clone());
                }
                if (a.p[2] >= NEAR) != (b.p[2] >= NEAR) {
                    cut.push(between(a, b, (NEAR - a.p[2]) / (b.p[2] - a.p[2])));
                }
            }
            for i in 1..cut.len().saturating_sub(1) {
                let c = [&cut[0], &cut[i], &cut[i + 1]];
                let q = c.map(|c| [c.p[0] / c.p[2] * k + fw as f64 / 2.0, c.p[1] / c.p[2] * k + fh as f64 / 2.0, 1.0 / c.p[2]]);
                let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let range = |k: usize, most: usize| {
                    let (a, z) = (q[0][k].min(q[1][k]).min(q[2][k]), q[0][k].max(q[1][k]).max(q[2][k]));
                    a.max(0.0) as usize..((z + 1.0).max(0.0) as usize).min(most)
                };
                for y in range(1, fh) {
                    for x in range(0, fw) {
                        let (gx, gy) = (x as f64 + 0.5, y as f64 + 0.5);
                        let a = ((q[1][0] - gx) * (q[2][1] - gy) - (q[2][0] - gx) * (q[1][1] - gy)) / area;
                        let b = ((q[2][0] - gx) * (q[0][1] - gy) - (q[0][0] - gx) * (q[2][1] - gy)) / area;
                        let s = [a, b, 1.0 - a - b].map(snap);
                        if s.iter().any(|s| *s < 0.0) {
                            continue;
                        }
                        let i = y * fw + x;
                        let z = s[0] * q[0][2] + s[1] * q[1][2] + s[2] * q[2][2];
                        // 7: always; else nearer or as near
                        if test && how != 7 && snap(z) < snap(depth[i] * 0.99999) {
                            continue;
                        }
                        let s = [0, 1, 2].map(|k| s[k] * q[k][2] / z);
                        let mix = |f: &dyn Fn(&Point) -> f64| s[0] * f(c[0]) + s[1] * f(c[1]) + s[2] * f(c[2]);
                        let mut now = [0, 1, 2, 3].map(|k| mix(&|p| p.c[k]));
                        let mut strength = 1.0;
                        for (n, op) in p.ops.iter().enumerate() {
                            let t = texel(layers[n], [0, 1].map(|k| mix(&|p| p.uv[n][k])));
                            let by = if p.masks[n] { strength } else { t[3] };
                            match op {
                                1 => (0..3).for_each(|k| now[k] = now[k] * (1.0 - by) + t[k] * by),
                                5 => (0..3).for_each(|k| now[k] = (now[k] + t[k] * by).min(1.0)),
                                6 => strength = t[3],
                                7 => (0..3).for_each(|k| now[k] = (now[k] - t[k] * by).max(0.0)),
                                _ => (0..4).for_each(|k| now[k] *= t[k]),
                            }
                        }
                        if snap(now[3]) < least {
                            continue;
                        }
                        if write {
                            depth[i] = z;
                        }
                        let old = out[i];
                        out[i] = [0, 1, 2].map(|k| match blend {
                            0 => now[k],
                            1 => old[k] + (now[k] - old[k]) * now[3],
                            2 => (old[k] + now[k] * now[3]).min(1.0),
                            _ => (old[k] - now[k]).max(0.0),
                        });
                    }
                }
            }
        }
    }
    let mut picture = Picture::new(w, h);
    for (i, px) in picture.px.iter_mut().enumerate() {
        let sum = |k: usize| (0..FINE * FINE).map(|n| out[(i / w * FINE + n / FINE) * fw + i % w * FINE + n % FINE][k]).sum::<f64>() / (FINE * FINE) as f64;
        *px = [round(snap(sum(0) * 255.0)) as u8, round(snap(sum(1) * 255.0)) as u8, round(snap(sum(2) * 255.0)) as u8, 255];
    }
    Ok(picture)
}
