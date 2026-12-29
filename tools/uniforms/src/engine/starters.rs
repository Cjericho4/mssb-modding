//! Ready designs, drawn here in code. Original simple patterns: no real team, no marks.
use super::design::Starter;
use super::flat::{CAP, LEG, SIZE, SLEEVE, SWATCH};
use std::f32::consts::PI;
use std::sync::{Arc, Mutex};

/// A place on the uniform.
#[derive(Clone, Copy)]
enum Spot {
    /// Height 0 belt to 1 collar; way round -1 to 1, 0 is the front, 1 the back.
    Shirt(f32, f32),
    /// 0 shoulder to 1 wrist; way round, 0 is the top.
    Sleeve(f32, f32),
    /// 0 hip to 1 ankle; way round, 0 is the outer side.
    Leg(f32, f32),
    /// Way round, 0 is the front; height 0 rim to 1 top.
    Cap(f32, f32),
}
use Spot::*;
/// Which of the design's colors a place has.
type Draw = fn(Spot) -> usize;
struct Make {
    id: &'static str,
    name: &'static str,
    colors: &'static [(&'static str, [u8; 3])],
    /// Colors of the eight squares: shirt, sleeve, leg, trim, light, dark, cap, tint.
    squares: [usize; 8],
    draw: Draw,
}

/// Collar, belt, cuffs and cap rim.
fn trim(s: Spot) -> bool {
    match s {
        Shirt(h, _) => !(0. ..=0.95).contains(&h),
        Sleeve(a, _) => a > 0.86,
        Leg(..) => false,
        Cap(_, v) => v < 0.08,
    }
}
fn stripe(f: f32) -> bool {
    f.abs() < 0.13
}
/// Distance from the middle of the front or the back: 0 to 0.5.
fn off(t: f32) -> f32 {
    t.abs().min(1. - t.abs())
}
fn star(x: f32, y: f32, r: f32) -> bool {
    let k = PI / 5.;
    let b = ((x.atan2(-y) + k).rem_euclid(2. * k) - k).abs();
    x.hypot(y) < r * 0.42 * k.sin() / (b.sin() * (1. - 0.42 * k.cos()) + 0.42 * k.sin() * b.cos())
}
/// Smooth noise that closes around the body.
fn noise(x: f32, y: f32, n: i32, seed: u32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let s = |v: f32| v * v * (3. - 2. * v);
    let (u, v) = (s(x - i), s(y - j));
    let at = |a: i32, b: i32| {
        let mut h = (a.rem_euclid(n) as u32).wrapping_mul(0x9E37_79B1)
            ^ (b as u32).wrapping_mul(0x85EB_CA77)
            ^ seed;
        h = (h ^ (h >> 15)).wrapping_mul(0xC2B2_AE3D);
        ((h ^ (h >> 13)).wrapping_mul(0x27D4_EB2F) >> 8) as f32 / (1 << 24) as f32
    };
    let (i, j) = (i as i32, j as i32);
    (at(i, j) * (1. - u) + at(i + 1, j) * u) * (1. - v)
        + (at(i, j + 1) * (1. - u) + at(i + 1, j + 1) * u) * v
}

const MAKES: [Make; 12] = [
    Make {
        id: "chest-band",
        name: "Chest band",
        colors: &[
            ("Shirt", [16, 92, 70]),
            ("Band and trousers", [248, 248, 244]),
            ("Trim", [248, 184, 28]),
        ],
        squares: [0, 0, 1, 2, 1, 0, 0, 1],
        draw: |s| match s {
            _ if trim(s) => 2,
            Shirt(h, _) if (0.40..0.78).contains(&h) => 1,
            Shirt(h, _) if (0.36..0.82).contains(&h) => 2,
            Sleeve(a, _) if (0.34..0.60).contains(&a) => 1,
            Leg(a, f) if !stripe(f) && a < 0.93 => 1,
            _ => 0,
        },
    },
    Make {
        id: "pinstripes",
        name: "Pinstripes",
        colors: &[
            ("Cloth", [246, 241, 226]),
            ("Stripes and cap", [22, 36, 84]),
            ("Trim", [214, 160, 40]),
        ],
        squares: [0, 0, 0, 1, 1, 2, 1, 0],
        draw: |s| match s {
            Shirt(h, _) if (0. ..0.035).contains(&h) || (0.89..0.93).contains(&h) => 2,
            Shirt(h, t)
                if !(0. ..0.93).contains(&h)
                    || (t * 14.).rem_euclid(1.) < 0.07
                    || (t * 14.).rem_euclid(1.) > 0.93 =>
            {
                1
            }
            Sleeve(a, _) if a > 0.92 => 1,
            Sleeve(a, _) if a > 0.86 => 2,
            Sleeve(_, f) if (f * 6.).rem_euclid(1.) < 0.12 => 1,
            Leg(_, f) if f.abs() < 0.035 => 2,
            Leg(_, f) if f.abs() < 0.09 => 1,
            Cap(_, v) => 1 + (v < 0.08) as usize,
            _ => 0,
        },
    },
    Make {
        id: "sash",
        name: "Sash",
        colors: &[
            ("Shirt", [84, 36, 140]),
            ("Sash and cap", [255, 122, 20]),
            ("Edge", [246, 244, 250]),
            ("Trousers and trim", [30, 18, 52]),
        ],
        squares: [0, 1, 3, 1, 2, 3, 1, 2],
        draw: |s| match s {
            _ if trim(s) => 3,
            Shirt(h, t) => {
                let t = if t.abs() < 0.5 {
                    t
                } else {
                    t.signum() * (t.abs() - 1.)
                };
                let d = (h - 0.48) * 0.42 + t;
                if d.abs() < 0.11 {
                    1
                } else if d.abs() < 0.135 {
                    2
                } else {
                    0
                }
            }
            Leg(_, f) => {
                if stripe(f) {
                    1
                } else {
                    3
                }
            }
            _ => 1,
        },
    },
    Make {
        id: "hoops",
        name: "Hoops",
        colors: &[
            ("Shirt", [178, 32, 44]),
            ("Hoops and trousers", [250, 246, 238]),
            ("Trim", [32, 32, 40]),
        ],
        squares: [0, 0, 1, 2, 1, 2, 0, 1],
        draw: |s| match s {
            _ if trim(s) => 2,
            Shirt(h, _) => ((h * 7.4).rem_euclid(2.) > 1.) as usize,
            Sleeve(a, _) => ((a * 5.8).rem_euclid(2.) > 1.) as usize,
            Leg(_, f) => {
                if stripe(f) {
                    0
                } else {
                    1
                }
            }
            _ => 0,
        },
    },
    Make {
        id: "raglan",
        name: "Raglan sleeves",
        colors: &[
            ("Shirt", [240, 242, 244]),
            ("Sleeves and cap", [28, 98, 176]),
            ("Trim", [20, 34, 66]),
        ],
        squares: [0, 1, 0, 1, 0, 2, 1, 0],
        draw: |s| match s {
            _ if trim(s) => 2,
            Shirt(h, t) => {
                let d = off(t) - (0.10 + (0.95 - h) * 0.42);
                if h > 0.40 && d > 0.012 {
                    1
                } else if h > 0.39 && d > -0.012 {
                    2
                } else {
                    0
                }
            }
            Leg(_, f) => {
                if stripe(f) {
                    1
                } else {
                    0
                }
            }
            _ => 1,
        },
    },
    Make {
        id: "side-panels",
        name: "Side panels",
        colors: &[
            ("Shirt", [26, 28, 34]),
            ("Sides", [0, 158, 150]),
            ("Piping", [244, 246, 246]),
        ],
        squares: [0, 0, 0, 1, 2, 0, 0, 2],
        draw: |s| match s {
            Cap(_, v) if v < 0.08 => 1,
            Shirt(h, _) if h > 0.95 => 1,
            Shirt(h, t) => {
                let d = off(t) - 0.27 + 0.08 * (PI * h.clamp(0., 1.)).sin();
                if d > 0.02 {
                    1
                } else if d > 0. {
                    2
                } else {
                    0
                }
            }
            Sleeve(a, f) => {
                if a > 0.86 || f.abs() > 0.62 {
                    1
                } else if f.abs() > 0.56 {
                    2
                } else {
                    0
                }
            }
            Leg(_, f) => {
                if f.abs() < 0.16 {
                    1
                } else if f.abs() < 0.20 {
                    2
                } else {
                    0
                }
            }
            _ => 0,
        },
    },
    Make {
        id: "solid",
        name: "One color with trim",
        colors: &[
            ("Shirt", [204, 38, 40]),
            ("Trim", [252, 250, 244]),
            ("Trousers", [40, 44, 58]),
        ],
        squares: [0, 0, 2, 1, 1, 2, 0, 1],
        draw: |s| match s {
            _ if trim(s) => 1,
            Leg(_, f) => {
                if stripe(f) {
                    1
                } else {
                    2
                }
            }
            _ => 0,
        },
    },
    Make {
        id: "checks",
        name: "Checks",
        colors: &[
            ("Dark squares", [30, 74, 58]),
            ("Light squares", [150, 196, 120]),
            ("Trim and trousers", [250, 244, 220]),
        ],
        squares: [0, 0, 2, 2, 2, 0, 0, 2],
        draw: |s| match s {
            _ if trim(s) => 2,
            Shirt(h, t) => (((t * 8.).floor() + (h * 6.).floor()).rem_euclid(2.) > 0.) as usize,
            Sleeve(a, f) => (((f * 4.).floor() + (a * 4.6).floor()).rem_euclid(2.) > 0.) as usize,
            Leg(_, f) => {
                if stripe(f) {
                    0
                } else {
                    2
                }
            }
            _ => 0,
        },
    },
    Make {
        id: "stars",
        name: "Stars",
        colors: &[
            ("Shirt", [24, 32, 92]),
            ("Stars", [255, 236, 150]),
            ("Trim and trousers", [236, 240, 248]),
        ],
        squares: [0, 0, 2, 2, 1, 0, 0, 2],
        draw: |s| match s {
            _ if trim(s) => 2,
            Shirt(h, t) => {
                let row = (h * 5.).floor();
                let x = (t * 5. + 0.5 * row.rem_euclid(2.) + 0.5).rem_euclid(1.) - 0.5;
                star(x * 204.8, ((h * 5.).rem_euclid(1.) - 0.5) * -153.6, 56.) as usize
            }
            Sleeve(a, f) => star(
                ((f * 3. + 0.5).rem_euclid(1.) - 0.5) * 170.,
                ((a * 2.4).rem_euclid(1.) - 0.5) * 178.,
                58.,
            ) as usize,
            Leg(_, f) => {
                if stripe(f) {
                    0
                } else {
                    2
                }
            }
            Cap(..) => 0,
        },
    },
    Make {
        id: "camo",
        name: "Camouflage",
        colors: &[
            ("Cloth", [150, 148, 104]),
            ("Patches", [84, 100, 62]),
            ("Dark patches", [46, 52, 40]),
            ("Trim", [226, 120, 30]),
        ],
        squares: [1, 1, 1, 3, 0, 2, 1, 0],
        draw: |s| {
            if trim(s) {
                return 3;
            }
            let (x, y, n) = match s {
                Shirt(h, t) => (t * 5., h * 3.8, 10),
                Sleeve(a, f) => (f * 3., a * 3. + 20., 6),
                Leg(a, f) => (f * 3., a * 3. + 40., 6),
                Cap(t, v) => (t * 3., v * 2.6 + 60., 6),
            };
            let a = 0.7 * noise(x, y, n, 7) + 0.3 * noise(x * 2., y * 2., n * 2, 11);
            let b = 0.7 * noise(x, y * 1.2, n, 23) + 0.3 * noise(x * 2., y * 2., n * 2, 31);
            if b > 0.60 {
                2
            } else if a > 0.52 {
                1
            } else {
                0
            }
        },
    },
    Make {
        id: "chevrons",
        name: "Chevrons",
        colors: &[
            ("Shirt", [244, 244, 240]),
            ("Chevrons", [208, 40, 88]),
            ("Trim and trousers", [44, 30, 62]),
        ],
        squares: [0, 0, 2, 1, 0, 2, 2, 0],
        draw: |s| match s {
            Cap(_, v) if v >= 0.08 => 2,
            Cap(..) => 1,
            _ if trim(s) => 2,
            Shirt(h, t) => {
                let y = h - 1.5 * off(t);
                if (0.40..0.56).contains(&y) {
                    1
                } else if (0.27..0.34).contains(&y) {
                    2
                } else {
                    0
                }
            }
            Sleeve(a, f) => ((a - 0.25 * f.abs() - 0.35).abs() < 0.09) as usize,
            Leg(_, f) => {
                if stripe(f) {
                    1
                } else {
                    2
                }
            }
        },
    },
    Make {
        id: "zigzag",
        name: "Zigzag",
        colors: &[
            ("Shirt", [38, 150, 160]),
            ("Zigzag", [250, 244, 226]),
            ("Trim and trousers", [40, 40, 66]),
        ],
        squares: [0, 0, 2, 1, 1, 2, 0, 1],
        draw: |s| {
            let wave = |x: f32| ((x.rem_euclid(1.) - 0.5).abs() * 2. - 0.5) * 0.17;
            match s {
                Cap(_, v) => {
                    if v < 0.08 {
                        1
                    } else {
                        0
                    }
                }
                _ if trim(s) => 1,
                Shirt(h, t) => {
                    let d = h - 0.5 - wave(t * 6.);
                    if d.abs() < 0.075 {
                        1
                    } else if d.abs() < 0.11 {
                        2
                    } else {
                        0
                    }
                }
                Sleeve(a, f) => ((a - 0.5 - wave(f * 3.)).abs() < 0.10) as usize,
                Leg(_, f) => {
                    if stripe(f) {
                        1
                    } else {
                        2
                    }
                }
            }
        },
    },
];
pub fn all() -> Vec<Starter> {
    MAKES
        .iter()
        .map(|m| Starter {
            id: m.id,
            name: m.name,
            colors: m.colors.to_vec(),
        })
        .collect()
}
/// For every pixel the color numbers of four looks inside it, two bits each. It does not depend on the colors, so a color that is being
/// dragged needs only a lookup. The last design is kept.
fn numbers(m: &Make) -> Arc<Vec<u8>> {
    type Kept = Option<(&'static str, Arc<Vec<u8>>)>;
    static LAST: Mutex<Kept> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((id, n)) = &*last
        && *id == m.id
    {
        return n.clone();
    }
    let spot = |x: f32, y: f32| -> Spot {
        if y < 960. {
            let t = (x / 1024. - 0.5 + 1.).rem_euclid(2.) - 1.;
            return Shirt(1.1 - y / 960. * 1.25, t);
        }
        let limb = |a: [usize; 4]| {
            (
                (y - a[1] as f32) / 512. * 1.2 - 0.1,
                (x - a[0] as f32) / 512. - 1.,
            )
        };
        if y < 1472. {
            return if x < 1024. {
                let (a, f) = limb(SLEEVE);
                Sleeve(a, f)
            } else {
                let (a, f) = limb(LEG);
                Leg(a, f)
            };
        }
        Cap(x / 256. - 1., 1. - (y - CAP[1] as f32) / 512.)
    };
    let mut n = vec![0u8; SIZE * HIGH];
    for y in 0..HIGH {
        for x in 0..if y < 1472 { SIZE } else { 512 } {
            for (i, (dx, dy)) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)]
                .into_iter()
                .enumerate()
            {
                let c = (m.draw)(spot(x as f32 + dx, y as f32 + dy));
                n[y * SIZE + x] |= (c as u8 & 3) << (2 * i);
            }
        }
    }
    let n = Arc::new(n);
    *last = Some((m.id, n.clone()));
    n
}
/// The painted part of the template ends here.
const HIGH: usize = 1984;

/// Draw a ready design on the flat template. None: no such design.
pub fn draw(id: &str, chosen: &[[u8; 3]]) -> Option<Vec<u8>> {
    let m = MAKES.iter().find(|m| m.id == id)?;
    let color = |i: usize| {
        chosen
            .get(i)
            .copied()
            .unwrap_or(m.colors[i.min(m.colors.len() - 1)].1)
    };
    let mixed: [[u8; 4]; 256] = std::array::from_fn(|n| {
        let four: [[u8; 3]; 4] = std::array::from_fn(|i| color(n >> (2 * i) & 3));
        let one = |c: usize| (four.iter().map(|p| p[c] as u32).sum::<u32>() / 4) as u8;
        [one(0), one(1), one(2), 255]
    });
    let mut px = super::art::canvas();
    let n = numbers(m);
    for y in 0..HIGH {
        let wide = if y < 1472 { SIZE } else { 512 };
        let row = &mut px[y * SIZE * 4..][..wide * 4];
        for (p, n) in row.as_chunks_mut::<4>().0.iter_mut().zip(&n[y * SIZE..]) {
            *p = mixed[*n as usize];
        }
    }
    for (i, &c) in m.squares.iter().enumerate() {
        let c = color(c);
        super::template::fill(
            &mut px,
            SIZE,
            [
                SWATCH[0] + 128 * (i % 4),
                SWATCH[1] + 128 * (i / 4),
                128,
                128,
            ],
            [c[0], c[1], c[2], 255],
        );
    }
    Some(px)
}
