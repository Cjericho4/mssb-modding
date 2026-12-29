//! Small picture tools. They give the same numbers as Pillow and SciPy, which the reference tool uses.
pub type Rgb = [f32; 3];

#[derive(Clone, Copy, PartialEq)]
pub enum Filter {
    Bilinear,
    Bicubic,
    Lanczos,
}
fn kernel(f: Filter, x: f64) -> f64 {
    let x = x.abs();
    match f {
        Filter::Bilinear => (1. - x).max(0.),
        Filter::Bicubic => {
            const A: f64 = -0.5;
            if x < 1. {
                ((A + 2.) * x - (A + 3.)) * x * x + 1.
            } else if x < 2. {
                (((x - 5.) * x + 8.) * x - 4.) * A
            } else {
                0.
            }
        }
        Filter::Lanczos => {
            let sinc = |x: f64| {
                if x == 0. {
                    1.
                } else {
                    (x * std::f64::consts::PI).sin() / (x * std::f64::consts::PI)
                }
            };
            if x < 3. { sinc(x) * sinc(x / 3.) } else { 0. }
        }
    }
}
fn weights(from: usize, to: usize, f: Filter) -> Vec<(usize, Vec<f32>)> {
    let scale = from as f64 / to as f64;
    let fs = scale.max(1.);
    let support = fs
        * match f {
            Filter::Bilinear => 1.,
            Filter::Bicubic => 2.,
            Filter::Lanczos => 3.,
        };
    (0..to)
        .map(|x| {
            let c = (x as f64 + 0.5) * scale;
            let lo = ((c - support + 0.5).max(0.)) as usize;
            let hi = ((c + support + 0.5) as usize).min(from).max(lo + 1);
            let w: Vec<f64> = (lo..hi)
                .map(|i| kernel(f, (i as f64 + 0.5 - c) / fs))
                .collect();
            let sum: f64 = w.iter().sum();
            (lo, w.iter().map(|v| (v / sum) as f32).collect())
        })
        .collect()
}
/// Resize `N` interleaved 8-bit channels, across first and then down, rounding in between like Pillow.
pub fn resize<const N: usize>(
    px: &[u8],
    w: usize,
    h: usize,
    nw: usize,
    nh: usize,
    f: Filter,
) -> Vec<u8> {
    let round = |v: f32| (v + 0.5).clamp(0., 255.) as u8;
    let mut mid = vec![0u8; nw * h * N];
    let across = weights(w, nw, f);
    for y in 0..h {
        for (x, (lo, k)) in across.iter().enumerate() {
            let mut s = [0f32; N];
            for (i, k) in k.iter().enumerate() {
                let o = (y * w + lo + i) * N;
                for c in 0..N {
                    s[c] += k * px[o + c] as f32;
                }
            }
            for c in 0..N {
                mid[(y * nw + x) * N + c] = round(s[c]);
            }
        }
    }
    let mut out = vec![0u8; nw * nh * N];
    let mut row = vec![0f32; nw * N];
    for (y, (lo, k)) in weights(h, nh, f).iter().enumerate() {
        row.fill(0.);
        for (i, k) in k.iter().enumerate() {
            let from = &mid[(lo + i) * nw * N..][..nw * N];
            for (r, v) in row.iter_mut().zip(from) {
                *r += k * *v as f32;
            }
        }
        for (o, v) in out[y * nw * N..][..nw * N].iter_mut().zip(&row) {
            *o = round(*v);
        }
    }
    out
}

/// Gaussian blur with mirrored edges.
pub fn blur(a: &[f32], w: usize, h: usize, sigma: f32) -> Vec<f32> {
    let r = (4. * sigma + 0.5) as isize;
    let mut k: Vec<f32> = (-r..=r)
        .map(|i| (-0.5 * (i * i) as f32 / (sigma * sigma)).exp())
        .collect();
    let sum: f32 = k.iter().sum();
    k.iter_mut().for_each(|v| *v /= sum);
    let reflect = |i: isize, n: usize| {
        let m = i.rem_euclid(2 * n as isize) as usize;
        if m < n { m } else { 2 * n - 1 - m }
    };
    let mut mid = vec![0f32; w * h];
    for y in 0..h {
        let row = &mut mid[y * w..][..w];
        for (j, k) in k.iter().enumerate() {
            let from = &a[reflect(y as isize + j as isize - r, h) * w..][..w];
            for (o, v) in row.iter_mut().zip(from) {
                *o += k * v;
            }
        }
    }
    let mut out = vec![0f32; w * h];
    let mut wide = vec![0f32; w + 2 * r as usize];
    for y in 0..h {
        for (i, v) in wide.iter_mut().enumerate() {
            *v = mid[y * w + reflect(i as isize - r, w)];
        }
        let row = &mut out[y * w..][..w];
        for (j, k) in k.iter().enumerate() {
            for (o, v) in row.iter_mut().zip(&wide[j..j + w]) {
                *o += k * v;
            }
        }
    }
    out
}

/// For every spot: distance to the nearest spot where `goal` is true, and which one. Infinite without any.
pub fn nearest(goal: impl Fn(usize) -> bool, w: usize, h: usize) -> Vec<(f32, u32)> {
    const FAR: i64 = 1 << 40;
    // nearest in the same column, then across the rows (Felzenszwalb and Huttenlocher)
    let mut col = vec![(FAR, 0u32); w * h];
    for x in 0..w {
        for down in [true, false] {
            let mut last: Option<usize> = None;
            for k in 0..h {
                let y = if down { k } else { h - 1 - k };
                let i = y * w + x;
                if goal(i) {
                    last = Some(y);
                }
                if let Some(l) = last {
                    let d = (y as i64 - l as i64).pow(2);
                    if d < col[i].0 {
                        col[i] = (d, (l * w + x) as u32);
                    }
                }
            }
        }
    }
    let mut out = vec![(f32::INFINITY, 0); w * h];
    let (mut v, mut z) = (Vec::new(), Vec::new());
    for y in 0..h {
        let f = &col[y * w..][..w];
        v.clear();
        z.clear();
        for q in 0..w {
            if f[q].0 >= FAR {
                continue;
            }
            let mut s = f64::NEG_INFINITY;
            while let Some(&p) = v.last() {
                let p: usize = p;
                s = ((f[q].0 + (q * q) as i64) - (f[p].0 + (p * p) as i64)) as f64
                    / (2 * (q - p)) as f64;
                if s > *z.last().unwrap_or(&f64::NEG_INFINITY) {
                    break;
                }
                v.pop();
                z.pop();
                s = f64::NEG_INFINITY;
            }
            v.push(q);
            z.push(s);
        }
        if v.is_empty() {
            continue;
        }
        let mut k = 0;
        for q in 0..w {
            while k + 1 < v.len() && z[k + 1] < q as f64 {
                k += 1;
            }
            let p = v[k];
            let d = f[p].0 + (q as i64 - p as i64).pow(2);
            out[y * w + q] = ((d as f64).sqrt() as f32, f[p].1);
        }
    }
    out
}

/// Percentile with linear interpolation. Empty input gives 0.
pub fn percentile(mut v: Vec<f64>, p: f64) -> f64 {
    if v.is_empty() {
        return 0.;
    }
    let at = p / 100. * (v.len() - 1) as f64;
    let (i, t) = (at.floor() as usize, at.fract());
    let (_, a, rest) = v.select_nth_unstable_by(i, f64::total_cmp);
    let a = *a;
    let b = rest.iter().copied().min_by(f64::total_cmp).unwrap_or(a);
    a + (b - a) * t
}

pub fn luma(c: Rgb) -> f32 {
    c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11
}
/// Smooth step from 0 to 1.
pub fn ease(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
/// A color without most of its brightness, so that folds and shadows count as the same cloth.
fn feature(c: Rgb, bright: f32) -> [f32; 4] {
    let m = c[0].max(c[1]).max(c[2]);
    [
        c[0] / (m + 40.),
        c[1] / (m + 40.),
        c[2] / (m + 40.),
        bright * m / 255.,
    ]
}
/// Compares colors with a short list of known ones.
pub struct Known {
    list: Vec<[f32; 4]>,
    bright: f32,
}
impl Known {
    pub fn new(cols: &[[u8; 3]], bright: f32) -> Self {
        Self {
            list: cols
                .iter()
                .map(|c| feature(c.map(f32::from), bright))
                .collect(),
            bright,
        }
    }
    /// Distance to the nearest known color, and which. 9 when there is none.
    pub fn nearest(&self, c: Rgb) -> (f32, usize) {
        let f = feature(c, self.bright);
        let mut best = (81., 0);
        for (i, k) in self.list.iter().enumerate() {
            let d: f32 = (0..4).map(|q| (f[q] - k[q]).powi(2)).sum();
            if d < best.0 {
                best = (d, i);
            }
        }
        (best.0.sqrt(), best.1)
    }
}
