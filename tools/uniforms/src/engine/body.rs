//! Body addresses: where a point of the surface sits on the shirt, a sleeve or a leg, measured from the game's own skeleton.
//! All 54 skeletons use the same bone numbers.
use super::img::percentile;
use super::read::{Model, V3};
use std::collections::HashMap;

pub const HEAD: u8 = 0;
pub const TORSO: u8 = 1;
pub const ARML: u8 = 2;
pub const ARMR: u8 = 3;
pub const HANDL: u8 = 4;
pub const HANDR: u8 = 5;
pub const LEGL: u8 = 6;
pub const LEGR: u8 = 7;
pub const FOOT: u8 = 8;
pub const TAIL: u8 = 9;

fn group(id: usize) -> Option<u8> {
    Some(match id {
        4..=8 | 46 | 16 | 22 => TORSO,
        9 | 47..=59 => HEAD,
        17 | 18 => ARML,
        23 | 24 => ARMR,
        19 | 20 | 37 => HANDL,
        25 | 26 | 38 => HANDR,
        28 | 29 => LEGL,
        32 | 33 => LEGR,
        30 | 31 | 34 | 35 | 39 | 40 => FOOT,
        41..=45 => TAIL,
        _ => return None,
    })
}
/// Body part of every joint, and whether it is an extra such as a shell or a wing.
fn joints(m: &Model) -> Vec<(u8, bool)> {
    m.bones
        .iter()
        .map(|b| {
            let (mut c, mut extra) = (b, false);
            while group(c.id).is_none()
                && let Some(p) = c.parent
            {
                c = &m.bones[p];
                extra = true;
            }
            let other = if c.parent.is_none() && matches!(b.id, 70 | 71 | 72 | 62 | 63) {
                HEAD
            } else {
                TORSO
            };
            (group(c.id).unwrap_or(other), extra)
        })
        .collect()
}
/// Main body part of every corner, and whether its main bone is an extra.
pub fn regions(m: &Model) -> Vec<(u8, bool)> {
    let j = joints(m);
    m.joints
        .iter()
        .zip(&m.weights)
        .map(|(js, ws)| {
            let mut sum = [0f64; 10];
            let mut top = 0;
            for k in 0..8 {
                sum[j[js[k] as usize].0 as usize] += ws[k];
                if ws[k] > ws[top] {
                    top = k;
                }
            }
            let mut best = 0;
            for (i, v) in sum.iter().enumerate() {
                if *v > sum[best] {
                    best = i;
                }
            }
            (best as u8, j[js[top] as usize].1)
        })
        .collect()
}
pub fn area(q: [V3; 3]) -> f64 {
    let (e, f): (V3, V3) = (
        std::array::from_fn(|i| q[1][i] - q[0][i]),
        std::array::from_fn(|i| q[2][i] - q[0][i]),
    );
    ((e[1] * f[2] - e[2] * f[1]).powi(2)
        + (e[2] * f[0] - e[0] * f[2]).powi(2)
        + (e[0] * f[1] - e[1] * f[0]).powi(2))
    .sqrt()
        / 2.
}
/// Lowest and highest corner that a triangle uses, in each direction.
pub fn bounds(m: &Model, keep: impl Fn(usize) -> bool) -> (V3, V3) {
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for (t, tri) in m.tri.iter().enumerate() {
        if keep(t) {
            for &v in tri {
                for q in 0..3 {
                    lo[q] = lo[q].min(m.pos[v][q]);
                    hi[q] = hi[q].max(m.pos[v][q]);
                }
            }
        }
    }
    (lo, hi)
}

pub struct Body {
    pub height: f64,
    pub cx: f64,
    pub hip: f64,
    pub neck: f64,
    pub width: f64,
    shoulder: [V3; 2],
    wrist: [V3; 2],
    leg: [(V3, V3); 2],
    y: [f64; 9],
    cz: [f64; 9],
    a: [f64; 9],
    b: [f64; 9],
}
fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len();
    if x <= xs[0] {
        return ys[0];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    let i = xs.partition_point(|&v| v <= x) - 1;
    ys[i] + (ys[i + 1] - ys[i]) * (x - xs[i]) / (xs[i + 1] - xs[i])
}
impl Body {
    pub fn new(m: &Model) -> Self {
        let mut h: HashMap<usize, V3> = HashMap::new();
        for b in m.bones.iter().rev() {
            h.insert(b.id, b.head);
        }
        let at = |ids: &[usize]| {
            ids.iter()
                .find_map(|i| h.get(i).copied())
                .unwrap_or([0.; 3])
        };
        let (lo, hi) = bounds(m, |_| true);
        let height = hi[1] - lo[1];
        let mid: Vec<f64> = [5, 6, 8]
            .iter()
            .filter_map(|i| h.get(i))
            .map(|p| p[0])
            .collect();
        let cx = percentile(mid, 50.);
        let mut hip = at(&[5, 4])[1];
        let base = at(&[8, 9])[1];
        let mut neck = match h.get(&9) {
            Some(head) => (base + 0.35 * (head[1] - base)).min(head[1]),
            None => base,
        };
        let r = regions(m);
        let torso = |extras: bool| -> Vec<V3> {
            (0..m.pos.len())
                .filter(|&i| r[i].0 == TORSO && (extras || !r[i].1))
                .map(|i| m.pos[i])
                .collect()
        };
        let all = torso(true);
        if all.len() > 30 {
            let side: Vec<f64> = all.iter().map(|p| (p[0] - cx).abs()).collect();
            if neck - hip < 0.55 * (percentile(side.clone(), 95.) - percentile(side, 0.)) {
                // round bodies: the bones sit in one place
                let ys: Vec<f64> = all.iter().map(|p| p[1]).collect();
                (hip, neck) = (percentile(ys.clone(), 14.), percentile(ys, 92.));
            }
        }
        let shoulder = [at(&[17]), at(&[23])];
        let mut p = torso(false);
        if p.len() <= 30 {
            p = all;
        }
        let th = neck - hip;
        let y: [f64; 9] = std::array::from_fn(|i| hip + th * i as f64 / 8.);
        let rows: Vec<Option<[f64; 3]>> = y
            .iter()
            .map(|yy| {
                let q: Vec<&V3> = p
                    .iter()
                    .filter(|p| {
                        (p[1] - yy).abs() < 0.12 * th + 0.01
                            && (p[0] - cx).abs() < (shoulder[0][0] - cx).abs() * 1.6 + 0.05
                    })
                    .collect();
                if q.len() < 6 {
                    return None;
                }
                let z: Vec<f64> = q.iter().map(|p| p[2]).collect();
                let (z0, z1) = (percentile(z.clone(), 2.), percentile(z, 98.));
                Some([
                    (z0 + z1) / 2.,
                    percentile(q.iter().map(|p| (p[0] - cx).abs()).collect(), 98.),
                    (z1 - z0) / 2.,
                ])
            })
            .collect();
        let known: Vec<usize> = (0..9).filter(|&i| rows[i].is_some()).collect();
        let fill = |k: usize| -> [f64; 9] {
            if known.is_empty() {
                return [0.2 * height; 9];
            }
            let xs: Vec<f64> = known.iter().map(|&i| y[i]).collect();
            let ys: Vec<f64> = known
                .iter()
                .map(|&i| rows[i].map_or(0., |r| r[k]))
                .collect();
            y.map(|v| interp(v, &xs, &ys))
        };
        let a = fill(1);
        Self {
            height,
            cx,
            hip,
            neck,
            width: 2. * percentile(a[2..8].to_vec(), 50.),
            shoulder,
            wrist: [at(&[19]), at(&[25])],
            leg: [(at(&[28]), at(&[30])), (at(&[32]), at(&[34]))],
            y,
            cz: fill(0),
            a,
            b: fill(2),
        }
    }
    pub fn mean_z(&self) -> f64 {
        self.cz.iter().sum::<f64>() / 9.
    }
    /// h: 0 belt, 1 collar. t: -1 to 1 around the body, 0 front, + the player's left. Then plain distance sideways and forward.
    pub fn torso(&self, p: [f32; 3]) -> [f32; 4] {
        let p = p.map(f64::from);
        let h = (p[1] - self.hip) / (self.neck - self.hip);
        let y = p[1].clamp(self.y[0], self.y[8]);
        let (x, z) = (p[0] - self.cx, p[2] - interp(y, &self.y, &self.cz));
        let t = (x / interp(y, &self.y, &self.a)).atan2(z / interp(y, &self.y, &self.b))
            / std::f64::consts::PI;
        [h as f32, t as f32, x as f32, z as f32]
    }
    /// 0 shoulder to 1 wrist, and -1 to 1 around: 0 top, + front.
    pub fn arm(&self, p: [f32; 3]) -> [f32; 2] {
        let p = p.map(f64::from);
        let s = (p[0] < self.cx) as usize;
        let (a, e) = (self.shoulder[s], self.wrist[s]);
        let d: V3 = std::array::from_fn(|q| e[q] - a[q]);
        let k = (0..3).map(|q| (p[q] - a[q]) * d[q]).sum::<f64>()
            / d.iter().map(|v| v * v).sum::<f64>().max(1e-9);
        let q: V3 = std::array::from_fn(|q| a[q] + d[q] * k);
        [
            k as f32,
            ((p[2] - q[2]).atan2(p[1] - q[1]) / std::f64::consts::PI) as f32,
        ]
    }
    /// 0 hip to 1 ankle, and -1 to 1 around: 0 outer side, + front.
    pub fn legs(&self, p: [f32; 3]) -> [f32; 2] {
        let p = p.map(f64::from);
        let s = (p[0] < self.cx) as usize;
        let (a, e) = self.leg[s];
        let k = (a[1] - p[1]) / (a[1] - e[1]).max(1e-6);
        let c = k.clamp(0., 1.);
        let q: V3 = std::array::from_fn(|q| a[q] + (e[q] - a[q]) * c);
        let side = if s == 0 { 1. } else { -1. };
        [
            k as f32,
            ((p[2] - q[2]).atan2((p[0] - q[0]) * side) / std::f64::consts::PI) as f32,
        ]
    }
}
