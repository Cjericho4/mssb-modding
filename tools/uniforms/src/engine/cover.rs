//! Which places of the body each spot of a picture covers. One spot can be used in several places: mirrored halves, repeated plates.
use super::body::regions;
use super::img::nearest;
use super::read::{Model, Tex};

pub const MOST: usize = 6;
pub struct Cover {
    pub w: usize,
    pub h: usize,
    pub n: Vec<u8>,
    pub p: Vec<[[f32; 3]; MOST]>,
    pub r: Vec<[u8; MOST]>,
    /// Surface area behind each place.
    pub a: Vec<[f32; MOST]>,
}
fn fold(v: i64, n: i64, wrap: u8) -> usize {
    (match wrap {
        0 => v.clamp(0, n - 1),
        1 => v.rem_euclid(n),
        _ => {
            let k = v.rem_euclid(2 * n);
            if k < n { k } else { 2 * n - 1 - k }
        }
    }) as usize
}
impl Cover {
    pub fn new(w: usize, h: usize) -> Self {
        let k = w * h;
        Self {
            w,
            h,
            n: vec![0; k],
            p: vec![[[0.; 3]; MOST]; k],
            r: vec![[0; MOST]; k],
            a: vec![[0.; MOST]; k],
        }
    }
    /// Add the triangles of `m` that use picture `t` and pass `keep`.
    pub fn add(
        &mut self,
        m: &Model,
        t: &Tex,
        height: f64,
        weight: f64,
        keep: impl Fn(&[usize; 3]) -> bool,
    ) {
        let region = regions(m);
        let (w, h) = (self.w as f64, self.h as f64);
        let tol = (0.03 * height) as f32;
        for (tri, tex) in m.tri.iter().zip(&m.tex) {
            if *tex != Some(t.index) || !keep(tri) {
                continue;
            }
            let [a, b, c] = tri.map(|v| [m.uv[v][0] * w, m.uv[v][1] * h]);
            let q = tri.map(|v| m.pos[v]);
            let r = tri.map(|v| region[v].0);
            let area = super::body::area(q);
            let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            let lo = |k: usize| (a[k].min(b[k]).min(c[k]) - 0.5).floor() as i64;
            let hi = |k: usize| (a[k].max(b[k]).max(c[k]) + 0.5).ceil() as i64;
            let (x0, x1, y0, y1) = (lo(0), hi(0), lo(1), hi(1));
            if x1 - x0 > 40 * self.w as i64 || y1 - y0 > 40 * self.h as i64 {
                continue;
            }
            let den = (area * weight / (d.abs() / 2.).max(0.25)) as f32;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (px, py) = (x as f64 + 0.5, y as f64 + 0.5);
                    let (w1, w2) = if d.abs() < 1e-6 {
                        (1. / 3., 1. / 3.)
                    } else {
                        (
                            ((px - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (py - a[1])) / d,
                            ((b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])) / d,
                        )
                    };
                    let w0 = 1. - w1 - w2;
                    if w0 < -0.02 || w1 < -0.02 || w2 < -0.02 {
                        continue;
                    }
                    let i = fold(y, self.h as i64, t.wrap[1]) * self.w
                        + fold(x, self.w as i64, t.wrap[0]);
                    let p: [f32; 3] = std::array::from_fn(|k| {
                        (w0 * q[0][k] + w1 * q[1][k] + w2 * q[2][k]) as f32
                    });
                    let reg = if w0 >= w1 && w0 >= w2 {
                        r[0]
                    } else if w1 >= w2 {
                        r[1]
                    } else {
                        r[2]
                    };
                    let n = self.n[i] as usize;
                    let (ps, rs, ws) = (&mut self.p[i], &mut self.r[i], &mut self.a[i]);
                    if let Some(k) = (0..n)
                        .find(|&k| rs[k] == reg && (0..3).all(|c| (ps[k][c] - p[c]).abs() < tol))
                    {
                        ws[k] += den;
                        continue;
                    }
                    let k = if n < MOST {
                        self.n[i] += 1;
                        n
                    } else {
                        let k = (1..MOST).fold(0, |b, k| if ws[k] < ws[b] { k } else { b });
                        if den <= ws[k] {
                            continue;
                        }
                        k
                    };
                    (ps[k], rs[k], ws[k]) = (p, reg, den);
                }
            }
        }
    }
    /// One place for each spot: the preferred ones first, then the biggest. Unused spots copy their neighbor.
    pub fn first(&self, prefer: impl Fn([f32; 3], u8) -> bool) -> Vec<[f32; 3]> {
        let pick = |i: usize| {
            let s = |k: usize| {
                self.a[i][k]
                    * if prefer(self.p[i][k], self.r[i][k]) {
                        1001.
                    } else {
                        1.
                    }
            };
            self.p[i][(1..MOST).fold(0, |b, k| if s(k) > s(b) { k } else { b })]
        };
        let mut out: Vec<[f32; 3]> = (0..self.n.len()).map(pick).collect();
        if self.n.contains(&0) {
            for (i, (_, from)) in nearest(|i| self.n[i] > 0, self.w, self.h)
                .into_iter()
                .enumerate()
            {
                if self.n[i] == 0 {
                    out[i] = pick(from as usize);
                }
            }
        }
        out
    }
}
