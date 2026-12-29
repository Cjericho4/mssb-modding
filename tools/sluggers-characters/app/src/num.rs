//! Vectors, turns and placements. Angles go through the `libm` crate, so that every computer gets the same digits.
pub type V3 = [f64; 3];
pub type Quat = [f64; 4];
pub type M3 = [[f64; 3]; 3];
pub use std::f64::consts::PI;

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}
pub fn acos(x: f64) -> f64 {
    libm::acos(x.clamp(-1.0, 1.0))
}
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
/// To the nearest whole number, halves to the even one, as Python and numpy round.
pub fn round(x: f64) -> f64 {
    x.round_ties_even()
}
/// Values that should be equal become equal. Without this the last digit decides which way a value halfway between two steps goes.
pub fn snap(x: f64) -> f64 {
    round(x * 1e9) / 1e9 + 0.0
}
/// Rounded to `d` decimals.
pub fn decimals(x: f64, d: usize) -> f64 {
    format!("{x:.d$}").parse().unwrap()
}

pub const EYE: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
/// Upright space and the older game's space differ by half a turn about X.
pub const TURN: M3 = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, -1.0]];

pub fn diag(a: f64, b: f64, c: f64) -> M3 {
    [[a, 0.0, 0.0], [0.0, b, 0.0], [0.0, 0.0, c]]
}
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn scale(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn norm(a: V3) -> f64 {
    dot(a, a).sqrt()
}
pub fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn unit(a: V3) -> V3 {
    let n = norm(a);
    if n == 0.0 { a } else { [a[0] / n, a[1] / n, a[2] / n] }
}
pub fn mv(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}
pub fn t(m: &M3) -> M3 {
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}
pub fn mm(a: &M3, b: &M3) -> M3 {
    let c = t(b);
    let row = |r: V3| [dot(r, c[0]), dot(r, c[1]), dot(r, c[2])];
    [row(a[0]), row(a[1]), row(a[2])]
}
pub fn trace(m: &M3) -> f64 {
    m[0][0] + m[1][1] + m[2][2]
}
pub fn inv3(m: &M3) -> M3 {
    let c = [cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])];
    let d = dot(m[0], c[0]);
    let mut r = t(&c);
    r.iter_mut().flatten().for_each(|x| *x /= d);
    r
}

/// A placement: turn (and scale), then move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub r: M3,
    pub t: V3,
}
impl Place {
    pub const HOME: Place = Place { r: EYE, t: [0.0; 3] };
    pub fn then(&self, o: &Place) -> Place {
        Place { r: mm(&self.r, &o.r), t: add(mv(&self.r, o.t), self.t) }
    }
    pub fn point(&self, p: V3) -> V3 {
        add(mv(&self.r, p), self.t)
    }
    pub fn inverse(&self) -> Place {
        let r = inv3(&self.r);
        Place { r, t: scale(mv(&r, self.t), -1.0) }
    }
    /// The turn alone: each axis brought to length 1.
    pub fn rot(&self) -> M3 {
        let mut c = t(&self.r);
        for a in &mut c {
            let n = norm(*a).max(1e-9);
            a.iter_mut().for_each(|x| *x /= n);
        }
        t(&c)
    }
}

pub fn qdot(a: &Quat, b: &Quat) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}
pub fn qunit(q: Quat) -> Quat {
    let n = qdot(&q, &q).sqrt();
    if n == 0.0 { q } else { q.map(|x| x / n) }
}
pub fn qmat(q: Quat) -> M3 {
    let [x, y, z, w] = qunit(q);
    [
        [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
        [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
        [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
    ]
}
pub fn matq(m: &M3) -> Quat {
    let tr = trace(m);
    let mut q = [0.0; 4];
    if snap(tr) > 0.0 {
        let s = 2.0 * (tr + 1.0).sqrt();
        q = [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4.0];
    } else {
        let mut i = 0;
        for k in 1..3 {
            if snap(m[k][k]) > snap(m[i][i]) {
                i = k;
            }
        }
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let s = 2.0 * (1.0 + m[i][i] - m[j][j] - m[k][k]).max(1e-12).sqrt();
        q[i] = s / 4.0;
        q[j] = (m[j][i] + m[i][j]) / s;
        q[k] = (m[k][i] + m[i][k]) / s;
        q[3] = (m[k][j] - m[j][k]) / s;
    }
    qunit(q)
}
/// From one turn to another at an even speed. The game does not look for the shorter way round.
pub fn slerp(a: &Quat, b: &Quat, u: f64) -> Quat {
    let d = qdot(a, b);
    let mix = |p: f64, q: f64, b: &Quat, by: f64| [0, 1, 2, 3].map(|i| (p * a[i] + q * b[i]) / by);
    if 1.0 + d <= 1e-6 {
        let side = [-b[1], b[0], -b[3], b[2]];
        return mix(sin((1.0 - u) * PI / 2.0), sin(u * PI / 2.0), &side, 1.0);
    }
    if 1.0 - d <= 1e-6 {
        return [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * u);
    }
    let angle = acos(d);
    mix(sin((1.0 - u) * angle), sin(u * angle), b, sin(angle))
}
pub fn degrees(x: f64) -> f64 {
    x * (180.0 / PI)
}
pub fn radians(x: f64) -> f64 {
    x * (PI / 180.0)
}
/// Straight lines between points (x rising). Outside, the end values hold.
pub fn interp(x: f64, xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len();
    if x <= xs[0] {
        // numpy takes the last of several points at the same place
        let mut i = 0;
        while i + 1 < n && xs[i + 1] <= x {
            i += 1;
        }
        return ys[i];
    }
    if x >= xs[n - 1] {
        return ys[n - 1];
    }
    let mut i = 0;
    while i + 1 < n && xs[i + 1] <= x {
        i += 1;
    }
    if x == xs[i] {
        return ys[i];
    }
    (ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]) * (x - xs[i]) + ys[i]
}
