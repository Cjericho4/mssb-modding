//! A small picture of a model without a graphics card.
use super::body::bounds;
use super::read::Model;

/// A picture for drawing: reduced so that fine detail does not sparkle.
struct Skin {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}
fn reduce(w: usize, h: usize, rgba: &[u8], most: usize) -> Skin {
    let k = (w.max(h) / most).clamp(1, w.min(h).max(1));
    let (nw, nh) = (w / k, h / k);
    let mut px = vec![[0f32; 4]; nw * nh];
    for (i, p) in px.iter_mut().enumerate() {
        for y in 0..k {
            for x in 0..k {
                let o = ((i / nw * k + y) * w + i % nw * k + x) * 4;
                for c in 0..4 {
                    p[c] += rgba[o + c] as f32;
                }
            }
        }
        *p = p.map(|v| v / (k * k) as f32);
    }
    Skin { w: nw, h: nh, px }
}
/// Pieces without a picture right at the ground are the game's shadow plates, not the character.
pub fn is_shadow(m: &Model, t: usize) -> bool {
    m.tex[t].is_none() && m.tri[t].iter().all(|&v| m.pos[v][1] < 0.12)
}
/// RGBA, `size` high and three quarters of that wide. `paint`: pictures that replace the original ones.
pub fn shot<'a>(
    m: &Model,
    paint: impl Fn(usize) -> Option<(usize, usize, &'a [u8])>,
    back: bool,
    size: usize,
) -> (usize, usize, Vec<u8>) {
    const SS: usize = 2;
    let (ow, oh) = (size * 3 / 4, size);
    let (w, h) = (ow * SS, oh * SS);
    let (lo, hi) = bounds(m, |t| !is_shadow(m, t));
    let scale = (w as f64 * 0.95 / (hi[0] - lo[0]).max(1e-6))
        .min(h as f64 * 0.92 / (hi[1] - lo[1]).max(1e-6));
    let (yaw, pitch) = (
        (if back { 166f64 } else { -14. }).to_radians(),
        6f64.to_radians(),
    );
    let turn = |v: [f64; 3]| {
        let (x, z) = (
            yaw.cos() * v[0] + yaw.sin() * v[2],
            -yaw.sin() * v[0] + yaw.cos() * v[2],
        );
        [
            x,
            pitch.cos() * v[1] - pitch.sin() * z,
            pitch.sin() * v[1] + pitch.cos() * z,
        ]
    };
    let at: Vec<[f64; 3]> = m
        .pos
        .iter()
        .map(|p| {
            let q = turn(std::array::from_fn(|i| p[i] - (lo[i] + hi[i]) / 2.));
            [
                q[0] * scale + w as f64 / 2.,
                h as f64 / 2. - q[1] * scale,
                q[2] * scale,
            ]
        })
        .collect();
    let most = (size / 2).max(64);
    let top = m.pics.iter().map(|t| t.index + 1).max().unwrap_or(0);
    let skins: Vec<Option<Skin>> = (0..top)
        .map(|i| {
            let t = m.pic(i)?;
            Some(paint(i).map_or_else(
                || reduce(t.w, t.h, &t.rgba, most.max(t.w.max(t.h))),
                |(w, h, p)| reduce(w, h, p, most.max(t.w.max(t.h))),
            ))
        })
        .collect();
    let mut depth = vec![f64::MIN; w * h];
    let mut px = vec![[0f32; 4]; w * h];
    for (t, tri) in m.tri.iter().enumerate() {
        if is_shadow(m, t) {
            continue;
        }
        let [a, b, c] = tri.map(|v| at[v]);
        let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if d.abs() < 1e-9 {
            continue;
        }
        let light = tri.map(|v| {
            let n = turn(m.nrm[v]);
            -0.35 * n[0] + 0.45 * n[1] + 0.82 * n[2]
        });
        let skin = m.tex[t].and_then(|i| skins.get(i)?.as_ref().zip(m.pic(i)));
        let span = |k: usize, most: usize| {
            let (lo, hi) = (
                a[k].min(b[k]).min(c[k]).floor().max(0.) as usize,
                a[k].max(b[k]).max(c[k]).ceil().max(0.) as usize,
            );
            lo..(hi + 1).min(most)
        };
        for y in span(1, h) {
            for x in span(0, w) {
                let (fx, fy) = (x as f64, y as f64);
                let w1 = ((fx - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (fy - a[1])) / d;
                let w2 = ((b[0] - a[0]) * (fy - a[1]) - (fx - a[0]) * (b[1] - a[1])) / d;
                let w0 = 1. - w1 - w2;
                if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                    continue;
                }
                let i = y * w + x;
                let z = w0 * a[2] + w1 * b[2] + w2 * c[2];
                if z <= depth[i] {
                    continue;
                }
                let color = match skin {
                    None => m.color[t].map(f32::from),
                    Some((s, pic)) => {
                        let uv: [f64; 2] = std::array::from_fn(|k| {
                            w0 * m.uv[tri[0]][k] + w1 * m.uv[tri[1]][k] + w2 * m.uv[tri[2]][k]
                        });
                        let v = sample(s, uv, pic.wrap);
                        if v[3] < 128. {
                            continue;
                        }
                        [v[0], v[1], v[2]]
                    }
                };
                depth[i] = z;
                let n = w0 * light[0] + w1 * light[1] + w2 * light[2];
                let s = (0.55 + 0.45 * (0.5 + 0.5 * n).clamp(0., 1.)) as f32;
                px[i] = [color[0] * s, color[1] * s, color[2] * s, 255.];
            }
        }
    }
    let mut out = vec![0u8; ow * oh * 4];
    for (i, o) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let mut s = [0f32; 4];
        for y in 0..SS {
            for x in 0..SS {
                let p = px[(i / ow * SS + y) * w + i % ow * SS + x];
                for c in 0..4 {
                    s[c] += p[c];
                }
            }
        }
        let n = s[3] / 255.;
        if n > 0. {
            *o = [
                (s[0] / n) as u8,
                (s[1] / n) as u8,
                (s[2] / n) as u8,
                (s[3] / (SS * SS) as f32) as u8,
            ];
        }
    }
    (ow, oh, out)
}
fn sample(s: &Skin, uv: [f64; 2], wrap: [u8; 2]) -> [f32; 4] {
    let place = |u: f64, n: usize, mode: u8| {
        let u = match mode {
            0 => u.clamp(0., 0.999999),
            1 => u - u.floor(),
            _ => 1. - (u.rem_euclid(2.) - 1.).abs(),
        };
        let f = u * n as f64 - 0.5;
        let i = f.floor();
        let (a, b) = (i as i64, i as i64 + 1);
        let edge = |i: i64| {
            if mode == 1 {
                i.rem_euclid(n as i64) as usize
            } else {
                i.clamp(0, n as i64 - 1) as usize
            }
        };
        (edge(a), edge(b), (f - i) as f32)
    };
    let (x0, x1, fx) = place(uv[0], s.w, wrap[0]);
    let (y0, y1, fy) = place(uv[1], s.h, wrap[1]);
    let g = |x: usize, y: usize| s.px[y * s.w + x];
    let (a, b, c, d) = (g(x0, y0), g(x1, y0), g(x0, y1), g(x1, y1));
    std::array::from_fn(|k| {
        (a[k] * (1. - fx) + b[k] * fx) * (1. - fy) + (c[k] * (1. - fx) + d[k] * fx) * fy
    })
}
