//! Characters without a shirt wear the team on their own best-known part: Donkey Kong's tie, Bowser's shell and belly, Bowser Jr.'s bandana,
//! Petey's flower, Boo's headband, the Piantas' skirt, a cap for the Goombas, shell plates for the Koopas. Pictures only, never the models.
use super::body::*;
use super::cover::Cover;
use super::flat::{Ink, Plain};
use super::img::*;
use super::plan::{Layer, Sheet};
use super::read::{Model, Tex};
use super::shirt::{Actor, stock};
use Plain::*;
use std::f32::consts::PI;

type Cols<'a> = &'a [[u8; 3]];
/// Ink, light, and how much shows.
type Dab = (Ink, f32, f32);

/// A picture being planned, with the enlarged original at hand.
struct Work<'a> {
    m: &'a Model,
    t: &'a Tex,
    far: bool,
    /// Size of one original pixel.
    k: usize,
    w: usize,
    h: usize,
    rgb: Vec<u8>,
    lum: Vec<f32>,
    layers: Vec<Layer>,
    bleed: Vec<[u32; 2]>,
}
fn flat(p: Plain) -> Ink {
    Ink::plain(p)
}
impl<'a> Work<'a> {
    fn new(actor: &'a Actor, far: bool, i: usize, k: usize) -> Option<Self> {
        let m = actor.model(far);
        let t = m.pic(i)?;
        let rgb = stock(t, k, true);
        let lum = rgb
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| luma([c[0], c[1], c[2]].map(f32::from)))
            .collect();
        Some(Self {
            m,
            t,
            far,
            k,
            w: t.w * k,
            h: t.h * k,
            rgb,
            lum,
            layers: vec![],
            bleed: vec![],
        })
    }
    fn done(self) -> Sheet {
        Sheet {
            texture: self.t.index,
            far: self.far,
            w: self.w,
            h: self.h,
            layers: self.layers,
            bleed: self.bleed,
        }
    }
    fn n(&self) -> usize {
        self.w * self.h
    }
    fn px(&self, j: usize) -> Rgb {
        [
            self.rgb[j * 4] as f32,
            self.rgb[j * 4 + 1] as f32,
            self.rgb[j * 4 + 2] as f32,
        ]
    }
    /// Center of a spot in enlarged pixels.
    fn xy(&self, j: usize) -> [f32; 2] {
        [(j % self.w) as f32 + 0.5, (j / self.w) as f32 + 0.5]
    }
    /// 1 inside a box given in original pixels.
    fn rect(&self, b: [usize; 4]) -> impl Fn(usize) -> f32 + use<> {
        let (k, w) = (self.k, self.w);
        move |j| {
            let (x, y) = (j % w, j / w);
            (x >= b[0] * k && x < b[2] * k && y >= b[1] * k && y < b[3] * k) as u8 as f32
        }
    }
    /// How much a spot is one of these original colors. Light and shadow hardly count.
    fn near(&self, cols: Cols, tol: f32, soft: f32) -> Vec<f32> {
        let k = Known::new(cols, 0.30);
        (0..self.n())
            .map(|j| ease((tol + soft / 2. - k.nearest(self.px(j)).0) / soft))
            .collect()
    }
    fn level(&self, mask: &dyn Fn(usize) -> f32, p: f64) -> f32 {
        percentile(
            (0..self.n())
                .filter(|&j| mask(j) > 0.5)
                .map(|j| self.lum[j] as f64)
                .collect(),
            p,
        ) as f32
    }
    /// The folds and shadows of the original inside a mask.
    fn shade(
        &self,
        mask: &dyn Fn(usize) -> f32,
        power: f32,
        lo: f32,
        hi: f32,
    ) -> impl Fn(usize) -> f32 {
        let some = (0..self.n()).any(|j| mask(j) > 0.5);
        let level = if some { self.level(mask, 60.) } else { 128. }.max(6.);
        move |j| (self.lum[j] / level).clamp(lo, hi).powf(power)
    }
    /// Put one layer on: `f` gives ink, light and strength of each spot.
    fn lay(&mut self, f: impl Fn(usize) -> Dab) {
        let mut l = Layer::default();
        for j in 0..self.w * self.h {
            let (ink, shade, show) = f(j);
            l.push(j, ink, shade, show, None);
        }
        self.layers.push(l);
    }
    /// Several layers that show together through one mask.
    fn group(&mut self, mask: impl Fn(usize) -> f32, dabs: &[&dyn Fn(usize) -> Dab]) {
        for (i, f) in dabs.iter().enumerate() {
            self.lay(|j| {
                let (ink, shade, show) = f(j);
                let m = mask(j);
                if m <= 0. || show <= 0. {
                    return (ink, shade, 0.);
                }
                // what this layer keeps after the ones above it, and what those take together
                let above: f32 = dabs[i + 1..]
                    .iter()
                    .map(|g| 1. - g(j).2.clamp(0., 1.))
                    .product();
                (
                    ink,
                    shade,
                    m * show.clamp(0., 1.) * above / (1. - m * (1. - above)).max(1e-6),
                )
            });
        }
    }
    /// One plain color with the original's folds, through a mask.
    fn tint(&mut self, p: Plain, mask: &dyn Fn(usize) -> f32, power: f32, lo: f32, hi: f32) {
        let s: Vec<f32> = {
            let s = self.shade(mask, power, lo, hi);
            (0..self.n()).map(s).collect()
        };
        self.lay(|j| (flat(p), s[j], mask(j)));
    }
    /// One place on the body for each spot, and whether the spot is used at all.
    fn places(
        &self,
        prefer: impl Fn([f32; 3], u8) -> bool,
        bone: Option<usize>,
    ) -> (Vec<[f32; 3]>, Vec<bool>) {
        let mut c = Cover::new(self.w, self.h);
        let (lo, hi) = bounds(self.m, |_| true);
        let main = |v: usize| {
            let (js, ws) = (&self.m.joints[v], &self.m.weights[v]);
            self.m.bones[js[(1..8).fold(0, |b, k| if ws[k] > ws[b] { k } else { b })] as usize].id
        };
        c.add(self.m, self.t, hi[1] - lo[1], 1., |t| {
            bone.is_none_or(|b| t.iter().all(|&v| main(v) == b))
        });
        (c.first(prefer), c.n.iter().map(|n| *n > 0).collect())
    }
    /// One shell plate: dark gap, ring, field and a star.
    fn plate(&mut self, center: [f32; 2], radius: [f32; 2], mask: impl Fn(usize) -> f32) {
        let w = self.w;
        let at = move |j: usize| {
            let (dx, dy) = (
                ((j % w) as f32 + 0.5 - center[0]).abs() / radius[0],
                ((j / w) as f32 + 0.5 - center[1]).abs() / radius[1],
            );
            dy.max(dx + 0.5 * dy)
        };
        let small = 0.5 * radius[0].min(radius[1]);
        let points: Vec<f32> = (0..self.n())
            .map(|j| star(self.xy(j), center, small) as u8 as f32)
            .collect();
        let points = blur(&points, self.w, self.h, 1.2);
        self.group(
            mask,
            &[
                &|_| (flat(Dark), 1., 1.),
                &|j| (flat(Light), 1., ease((0.95 - at(j)) / 0.05 + 0.5)),
                &|j| (flat(Main), 1., ease((0.80 - at(j)) / 0.05 + 0.5)),
                &|j| (flat(Main), 1.18, ease((0.5 - at(j)) / 0.5) * 0.6),
                &|j| (flat(Accent), 1., points[j]),
            ],
        );
    }
    /// One small three-cornered plate in a box of enlarged pixels.
    fn corner_plate(&mut self, b: [f32; 4], mask: impl Fn(usize) -> f32) {
        let w = self.w;
        let d = move |j: usize| {
            let (u, v) = (
                ((j % w) as f32 + 0.5 - b[0]) / (b[2] - b[0]),
                ((j / w) as f32 + 0.5 - b[1]) / (b[3] - b[1]),
            );
            v.min((1. - v) * 0.5 - (u - 0.5).abs()) * 1.6
        };
        self.group(
            mask,
            &[
                &|_| (flat(Dark), 1., 1.),
                &|j| (flat(Light), 1., ease(d(j) / 0.06)),
                &|j| (flat(Accent), 1., ease((d(j) - 0.16) / 0.06)),
            ],
        );
    }
}
fn star(p: [f32; 2], c: [f32; 2], r: f32) -> bool {
    let (dx, dy) = (p[0] - c[0], p[1] - c[1]);
    let k = PI / 5.;
    let b = ((dx.atan2(-dy) + k).rem_euclid(2. * k) - k).abs();
    let i = 0.42;
    dx.hypot(dy) / r < i * k.sin() / (b.sin() * (1. - i * k.cos()) + i * k.sin() * b.cos())
}
/// The front of the shirt as a picture: 0 to 1 across the part x0 to x1, heights `lo` to `hi`.
fn front(x: f32, y: f32, lo: f32, hi: f32, x0: f32, x1: f32) -> Ink {
    Ink::torso(hi - (hi - lo) * y, (x0 + (x1 - x0) * x) - 0.5)
}

pub fn has_look(id: usize) -> bool {
    matches!(id, 2 | 6 | 9 | 12 | 14 | 19 | 20..=27 | 37 | 38 | 40..=43 | 48..=53)
}
pub fn is_shell(id: usize) -> bool {
    matches!(id, 12 | 20 | 27 | 42 | 43 | 48..=53)
}
/// Characters with a mild and a bold version.
pub fn has_bold(id: usize) -> bool {
    matches!(id, 14 | 37 | 38)
}
/// `shirt`: the normal uniform's pictures, which the shell families wear on the belly.
pub fn sheets(a: &Actor, id: usize, bold: bool, shirt: Vec<Sheet>) -> Vec<Sheet> {
    let draw = |far: bool| -> Vec<Sheet> {
        match id {
            2 => donkey_kong(a, far),
            6 => yoshi(a, far),
            9 => bowser(a, far),
            14 => boo(a, far, bold, false),
            37 => boo(a, far, bold, true),
            19 => bowser_jr(a, far),
            21..=23 => pianta(a, far),
            24..=26 => noki(a, far, id),
            38 => petey(a, far, bold),
            40 | 41 => goomba(a, far, id == 41),
            _ => shell(a, far, id, &shirt),
        }
    };
    let mut out = draw(false);
    if is_shell(id) || a.far.pics.iter().any(|t| !a.shared(t.index)) {
        out.extend(draw(true).into_iter().filter(|s| !a.shared(s.texture)));
    }
    out
}

fn donkey_kong(a: &Actor, far: bool) -> Vec<Sheet> {
    let mut out = vec![];
    if let Some(mut g) = Work::new(a, far, 8, 8) {
        let n = g.n();
        let red = g.near(&[[183, 41, 12], [236, 215, 0], [200, 120, 0]], 0.30, 0.12);
        let (side, top, back) = (
            g.rect([64, 0, 128, 64]),
            g.rect([96, 0, 128, 16]),
            g.rect([64, 16, 128, 64]),
        );
        let red: Vec<f32> = (0..n)
            .map(|j| {
                if back(j) > 0. {
                    1.
                } else {
                    red[j] * side(j) * (1. - top(j))
                }
            })
            .collect();
        g.tint(Accent, &|j| red[j], 1., 0.45, 1.25); // knot, band round the neck, back of the tie
        // the blade: the long triangles in the right half of the picture
        let mut blade = vec![false; n];
        for (t, _) in g.m.tri.iter().zip(&g.m.tex).filter(|(_, t)| **t == Some(8)) {
            let uv = t.map(|v| g.m.uv[v]);
            let (x0, x1) = uv
                .iter()
                .fold((9f64, -9f64), |(a, b), p| (a.min(p[0]), b.max(p[0])));
            if x1 - x0 <= 0.12 || x0 <= 0.49 || uv.iter().any(|p| !(0.05..0.52).contains(&p[1])) {
                continue;
            }
            let p = uv.map(|p| [p[0] * g.w as f64, p[1] * g.h as f64]);
            let side = |a: [f64; 2], b: [f64; 2], x: f64, y: f64| {
                (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
            };
            for (j, on) in blade.iter_mut().enumerate() {
                let (x, y) = ((j % g.w) as f64, (j / g.w) as f64);
                let s = [
                    side(p[0], p[1], x, y),
                    side(p[1], p[2], x, y),
                    side(p[2], p[0], x, y),
                ];
                // half a pixel of margin, as a polygon with its outline
                let edge = [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])]
                    .map(|(a, b)| 0.5 * ((b[0] - a[0]).abs().max((b[1] - a[1]).abs())));
                if (0..3).all(|q| s[q] >= -edge[q]) || (0..3).all(|q| s[q] <= edge[q]) {
                    *on |= j % g.w >= 512;
                }
            }
        }
        let on: Vec<[usize; 2]> = (0..n)
            .filter(|&j| blade[j])
            .map(|j| [j % g.w, j / g.w])
            .collect();
        if let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
            on.iter().map(|p| p[0]).min(),
            on.iter().map(|p| p[0]).max(),
            on.iter().map(|p| p[1]).min(),
            on.iter().map(|p| p[1]).max(),
        ) {
            let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
            let w = g.w;
            g.lay(|j| {
                let (x, y) = (
                    (j % w) as f32 + 0.5 - x0 as f32,
                    (j / w) as f32 + 0.5 - y0 as f32,
                );
                (
                    front(x / bw, y / bh, 0.30, 0.94, 0.3, 0.7),
                    1.,
                    blade[j] as u8 as f32,
                )
            });
            let edge = nearest(|j| !blade[j], g.w, g.h);
            g.lay(|j| {
                (
                    flat(Accent),
                    1.,
                    if blade[j] {
                        ease((22. - edge[j].0) / 4.)
                    } else {
                        0.
                    },
                )
            });
            let letters = g.near(&[[236, 215, 0], [200, 150, 0]], 0.2, 0.1);
            let place = g.rect([72, 30, 122, 58]);
            g.lay(|j| (flat(Light), 1., letters[j] * place(j)));
            for (j, (d, from)) in nearest(|j| blade[j], g.w, g.h).into_iter().enumerate() {
                let (x, y) = (j % g.w, j / g.w);
                if !blade[j] && d < 14. && x >= 512 && (120..512).contains(&y) {
                    g.bleed.push([j as u32, from]);
                }
            }
        }
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 5, 8) {
        let white = g.near(&[[230, 230, 230], [190, 190, 190]], 0.16, 0.1);
        g.tint(Main, &|j| 1. - white[j], 0.8, 0.45, 1.25);
        let letters = g.rect([31, 2, 60, 26]);
        g.lay(|j| (flat(Main), 1., letters(j)));
        out.push(g.done());
    }
    out
}

fn bowser(a: &Actor, far: bool) -> Vec<Sheet> {
    let Some(mut g) = Work::new(a, far, 8, 8) else {
        return vec![];
    };
    let n = g.n();
    let k = 8.;
    let r = g.rect([0, 64, 32, 88]);
    g.plate([16. * k, 65. * k], [15.5 * k * 1.25, 22.5 * k], r);
    let r = g.rect([0, 88, 32, 128]);
    let lum = g.lum.clone();
    g.group(
        r,
        &[&|_| (flat(Dark), 0.8, 1.), &|j| {
            (flat(Spike), 1., ease((lum[j] - 90.) / 110.))
        }],
    );
    for (b, ink, power, lo, hi) in [
        ([32, 64, 48, 80], Accent, 0.8, 0.45, 1.25),
        ([48, 64, 64, 80], Main, 0.9, 0.45, 1.25),
        ([40, 0, 64, 32], Main, 0.8, 0.35, 1.6),
        ([48, 80, 64, 96], Accent, 0.8, 0.45, 1.25),
    ] {
        let r = g.rect(b);
        g.tint(ink, &r, power, lo, hi);
    }
    let (p, cov) = g.places(|p, r| r == TORSO && p[2] > 0.2, None);
    let part = g.rect([64, 0, 82, 38]);
    let belly = g.near(
        &[
            [206, 190, 140],
            [178, 160, 94],
            [222, 205, 150],
            [150, 130, 70],
        ],
        0.13,
        0.08,
    );
    let belly = blur(
        &(0..n).map(|j| belly[j] * part(j)).collect::<Vec<_>>(),
        g.w,
        g.h,
        2.,
    );
    let belly: Vec<f32> = (0..n)
        .map(|j| {
            if part(j) > 0. {
                ease((belly[j] - 0.35) / 0.3)
            } else {
                0.
            }
        })
        .collect();
    let on: Vec<usize> = (0..n).filter(|&j| belly[j] > 0.5 && cov[j]).collect();
    let ys: Vec<f64> = on.iter().map(|&j| p[j][1] as f64).collect();
    let (y0, y1) = (
        percentile(ys.clone(), 2.) as f32,
        percentile(ys, 98.) as f32,
    );
    let half = percentile(on.iter().map(|&j| p[j][0].abs() as f64).collect(), 98.) as f32;
    let level = g.level(&|j| belly[j], 70.);
    let cx = a.body.cx as f32;
    g.lay(|j| {
        let h = (p[j][1] - y0) / (y1 - y0);
        let x = (p[j][0] - cx).abs() / half;
        (
            Ink::torso(0.02 + 0.95 * h, x.clamp(0., 1.) * 0.42),
            (0.55 + 0.45 * lum[j] / level).clamp(0.55, 1.1),
            belly[j],
        )
    });
    vec![g.done()]
}

fn bowser_jr(a: &Actor, far: bool) -> Vec<Sheet> {
    let mut out = vec![];
    if let Some(mut g) = Work::new(a, far, 3, 8) {
        let (w, lum) = (g.w, g.lum.clone());
        // soft shadow at both edges of the bandana
        let edge: Vec<f32> = (0..512)
            .map(|x| (x.min(511 - x) < 90) as u8 as f32)
            .collect();
        let edge = blur(&edge, 512, 1, 25.);
        let part = g.rect([64, 0, 128, 64]);
        g.lay(|j| {
            if part(j) == 0. {
                return (flat(Main), 1., 0.);
            }
            let (x, y) = (j % w - 512, j / w);
            let ink = front(
                (x as f32 + 0.5) / 512.,
                ((y as f32 - 84.).clamp(0., 359.) + 0.5) / 360.,
                0.02,
                0.98,
                0.,
                1.,
            );
            if (88..106).contains(&y) || (424..444).contains(&y) {
                return (flat(Accent), 1., 1.);
            }
            (
                ink,
                1. - (1. - (lum[j] / 240.).clamp(0.6, 1.)) * edge[x],
                1.,
            )
        });
        let (r, cloth) = (
            g.rect([64, 64, 96, 90]),
            g.near(&[[240, 244, 248], [180, 185, 190]], 0.16, 0.1),
        );
        g.tint(Small, &|j| r(j) * cloth[j], 1., 0.45, 1.25);
        let r = g.rect([96, 64, 128, 128]);
        g.group(
            r,
            &[&|_| (flat(Dark), 1., 1.), &|j| {
                (flat(Spike), 1., ease((lum[j] - 95.) / 90.))
            }],
        );
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 5, 8) {
        let r = g.rect([96, 0, 128, 32]);
        g.plate([112. * 8., 16. * 8.], [15. * 8. * 1.12, 15. * 8.], r);
        for (b, ink, lo, hi) in [
            ([80, 0, 96, 16], Accent, 0.45, 1.25),
            ([80, 24, 96, 32], Light, 0.45, 1.25),
            ([96, 64, 128, 96], Main, 0.35, 1.6),
        ] {
            let r = g.rect(b);
            g.tint(ink, &r, 0.8, lo, hi);
        }
        out.push(g.done());
    }
    out
}

fn petey(a: &Actor, far: bool, bold: bool) -> Vec<Sheet> {
    let mut out = vec![];
    if let Some(mut g) = Work::new(a, far, 4, 8) {
        // the stem: the shirt goes round once, turned so that its front faces forward
        let (w, h) = (g.w, g.h);
        let (y0, high, turn) = (
            (h as f32 * 0.42) as usize,
            (h as f32 * 0.50) as usize,
            ((0.57 - 0.5) * w as f32) as usize,
        );
        g.lay(|j| {
            let (x, y) = (j % w, j / w);
            if y + 14 < y0 {
                return (flat(Main), 1., 0.);
            }
            if y < y0 + 8 || y >= (h as f32 * 0.90) as usize {
                return (flat(Accent), 1., 1.);
            }
            let x = ((x + w - turn) % w) as f32 + 0.5;
            let y = (y - y0).min(high - 1) as f32 + 0.5;
            (
                front(x / w as f32, y / high as f32, 0.02, 0.98, 0., 1.),
                1.,
                1.,
            )
        });
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 5, 8) {
        let size = g.h as f32;
        let w = g.w;
        let r = move |j: usize| {
            ((j % w) as f32 + 0.5 - size / 2.).hypot((j / w) as f32 + 0.5 - size / 2.) / size
        };
        let dot = move |j: usize| ease((0.172 - r(j)) / 0.015);
        g.lay(|_| (flat(Main), 1., 1.));
        g.lay(|j| (flat(Light), 1., dot(j)));
        if bold {
            g.lay(|j| {
                (
                    flat(Accent),
                    1.,
                    ease((0.215 - r(j)) / 0.012) * (1. - dot(j)),
                )
            });
            let mid = [size / 2.; 2];
            g.lay(|j| {
                (
                    flat(Main),
                    1.,
                    star(
                        [(j % w) as f32 + 0.5, (j / w) as f32 + 0.5],
                        mid,
                        0.135 * size,
                    ) as u8 as f32,
                )
            });
        }
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 3, 8) {
        let t: Vec<f32> = (0..g.n()).map(|j| g.px(j)[1] / 255.).collect();
        if bold {
            g.lay(|_| (flat(Main), 1.15, 1.));
            g.lay(|j| (flat(Light), 1., ease((t[j] - 0.12) / 0.5)));
            g.lay(|j| (flat(Accent), 1., ease((t[j] - 0.72) / 0.22)));
        } else {
            g.lay(|j| (flat(Main), 1.1, 1. - ease((t[j] - 0.10) / 0.45))); // only the petal tips
        }
        out.push(g.done());
    }
    if bold {
        if let Some(mut g) = Work::new(a, far, 2, 8) {
            g.tint(Accent, &|_| 1., 0.75, 0.35, 1.35);
            out.push(g.done());
        }
        if let Some(mut g) = Work::new(a, far, 1, 8) {
            let solid: Vec<bool> = (0..g.n()).map(|j| g.rgb[j * 4 + 3] > 0).collect();
            let s: Vec<f32> = {
                let mask = |j: usize| solid[j] as u8 as f32;
                let s = g.shade(&mask, 0.7, 0.4, 1.8);
                (0..g.n()).map(|j| s(j) * 1.15).collect()
            };
            g.lay(|j| (flat(Main), s[j], 1.));
            out.push(g.done());
        }
        if let Some(mut g) = Work::new(a, far, 8, 8) {
            let (red, green) = (
                g.near(&[[228, 45, 75]], 0.2, 0.1),
                g.near(&[[0, 160, 10]], 0.2, 0.1),
            );
            g.lay(|j| (flat(Main), 1., red[j]));
            g.lay(|j| (flat(Accent), 1., green[j]));
            out.push(g.done());
        }
    }
    out
}

/// The ghost's plain 8 x 8 picture lies over the whole body, so a larger picture can carry a real pattern. Left and right are mirrored.
fn boo(a: &Actor, far: bool, bold: bool, king: bool) -> Vec<Sheet> {
    let m = a.model(far);
    let [skin, eyes, mouth, tongue, gums, bat] = if king {
        [11, 12, 13, 14, 15, 2]
    } else {
        [6, 7, 8, 9, 10, 1]
    };
    let cx = a.body.cx as f32;
    let (mut lo, mut hi, mut mid) = (f64::MAX, f64::MIN, [f64::MAX, f64::MIN]);
    let (mut e0, mut e1, mut ew) = (f64::MAX, f64::MIN, 0f64);
    for (t, tex) in m.tri.iter().zip(&m.tex) {
        for p in t.map(|v| m.pos[v]) {
            if *tex == Some(skin) {
                (lo, hi) = (lo.min(p[1]), hi.max(p[1]));
                if p[0].abs() < 0.05 {
                    mid = [mid[0].min(p[1]), mid[1].max(p[1])];
                }
            }
            if *tex == Some(eyes) {
                (e0, e1, ew) = (e0.min(p[1]), e1.max(p[1]), ew.max(p[0].abs()));
            }
        }
    }
    let (cy, rad) = (((mid[0] + mid[1]) / 2.) as f32, ((hi - lo) / 2.) as f32);
    let mut out = vec![];
    for (i, k) in [(skin, 64), (eyes, 8)] {
        let Some(mut g) = Work::new(a, far, i, k) else {
            continue;
        };
        let (p, _) = g.places(|_, r| !matches!(r, ARML | ARMR | HANDL | HANDR), None);
        let up = |j: usize| (p[j][1] - cy) / rad;
        // the ink lines of the face stay on top
        let lum = g.lum.clone();
        let clear = move |j: usize| {
            if i == eyes {
                ease((lum[j] - 60.) / 140.)
            } else {
                1.
            }
        };
        let face = |j: usize| {
            let (x, z) = ((p[j][0] - cx).abs() / rad, p[j][2] / rad);
            (x / 0.74).hypot((up(j) - 0.10) / 0.80) + if z < 0.15 { 9. } else { 0. }
        };
        let band =
            |j: usize, lo: f32, hi: f32| ease((up(j) - lo) / 0.02) * ease((hi - up(j)) / 0.02);
        let mark = |j: usize| {
            if i != eyes {
                return 0.;
            }
            let (y, x) = (
                (p[j][1] - e0 as f32) / (e1 - e0) as f32,
                (p[j][0] - cx).abs() / ew as f32,
            );
            ease((0.022 - (y - 0.27 - 0.06 * (x - 0.4)).abs()) / 0.012)
                * ease((x - 0.30) / 0.03)
                * ease((0.60 - x) / 0.03)
        };
        let base = |_: usize| (flat(Ghost), 1., 1.);
        let line = |j: usize| (flat(Main), 1., mark(j));
        if bold {
            // a full ghost suit with an opening for the face
            let wear = |j: usize| ease((face(j) - 1.) / 0.03);
            let hem = |j: usize| ease((1.13 - face(j)) / 0.03);
            g.group(
                clear,
                &[
                    &base,
                    &|j| {
                        (
                            Ink::torso(0.5 + up(j) * 0.5, (p[j][0] - cx).atan2(p[j][2]) / PI),
                            1.,
                            wear(j) * (hem(j) < 1.) as u8 as f32,
                        )
                    },
                    &|j| (flat(Accent), 1., hem(j) * wear(j)),
                    &line,
                ],
            );
        } else {
            g.group(
                clear,
                &[
                    &base,
                    &|j| (flat(Accent), 1., band(j, 0.555, 0.845)),
                    &|j| (flat(Main), 1., band(j, 0.60, 0.80)),
                    &line,
                ],
            );
        }
        out.push(g.done());
    }
    for (i, dim) in [(tongue, 1.), (gums, 0.6)] {
        if let Some(mut g) = Work::new(a, far, i, 8) {
            let s: Vec<f32> = {
                let s = g.shade(&|_| 1., 0.9, 0.35, 1.5);
                (0..g.n()).map(|j| s(j) * dim).collect()
            };
            g.lay(|j| (flat(Accent), s[j], 1.));
            out.push(g.done());
        }
    }
    if let Some(mut g) = Work::new(a, far, mouth, 8) {
        let red = g.near(&[[150, 1, 0], [76, 0, 0]], 0.3, 0.1);
        let s: Vec<f32> = {
            let s = g.shade(&|_| 1., 0.8, 0.3, 1.6);
            (0..g.n()).map(|j| s(j) * 0.55).collect()
        };
        g.lay(|j| (flat(Main), s[j], red[j]));
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, bat, 8) {
        g.lay(|_| (flat(Main), 1., 1.));
        out.push(g.done());
    }
    if king {
        if let Some(mut g) = Work::new(a, far, 3, 8) {
            let w = g.w;
            let d = move |j: usize| {
                (((j % w) as f32 + 0.5 - 256.).abs() + ((j / w) as f32 + 0.5 - 288.).abs()) / 160.
            };
            g.tint(Accent, &|_| 1., 0.9, 0.4, 1.2);
            g.lay(|j| (flat(Main), 1., ease((0.62 - d(j)) / 0.03)));
            g.lay(|j| (flat(Light), 1., ease((0.16 - (d(j) - 0.78).abs()) / 0.04)));
            g.lay(|j| (flat(Main), 1., (j / w >= 456) as u8 as f32));
            out.push(g.done());
        }
        for (i, ink) in [(4, Main), (5, Light)] {
            if let Some(mut g) = Work::new(a, far, i, 16) {
                g.lay(|_| (flat(ink), 1., 1.));
                out.push(g.done());
            }
        }
    }
    out
}

fn yoshi(a: &Actor, far: bool) -> Vec<Sheet> {
    let mut out = vec![];
    if let Some(mut g) = Work::new(a, far, 5, 8) {
        let n = g.n();
        let masked = |g: &Work, b: [usize; 4], cols: Cols, tol: f32, soft: f32| -> Vec<f32> {
            let (r, c) = (g.rect(b), g.near(cols, tol, soft));
            (0..n).map(|j| r(j) * c[j]).collect()
        };
        let spikes = masked(
            &g,
            [32, 0, 64, 64],
            &[[222, 80, 10], [205, 45, 15]],
            0.24,
            0.1,
        );
        g.tint(Accent, &|j| spikes[j], 0.6, 0.45, 1.25);
        // the saddle
        let (p, cov) = g.places(|_, _| false, Some(69));
        let part = g.rect([48, 64, 64, 96]);
        let (y0, y1) = (0..n)
            .filter(|&j| part(j) > 0. && cov[j])
            .fold((f32::MAX, f32::MIN), |(a, b), j| {
                (a.min(p[j][1]), b.max(p[j][1]))
            });
        let (cx, cy, rad) = (a.body.cx as f32, (y0 + y1) / 2., (y1 - y0) / 2.);
        let red = masked(
            &g,
            [48, 64, 64, 96],
            &[[200, 30, 25], [225, 120, 120]],
            0.3,
            0.12,
        );
        g.group(
            |j| red[j],
            &[&|_| (flat(Main), 1., 1.), &|j| {
                (
                    flat(Accent),
                    1.,
                    ease(((p[j][0] - cx).hypot(p[j][1] - cy) / rad - 0.66) / 0.05),
                )
            }],
        );
        g.tint(Light, &|j| part(j) * (1. - red[j]), 1., 0.45, 1.25);
        for b in [[64, 64, 96, 96], [16, 112, 64, 128]] {
            let shoe = masked(
                &g,
                b,
                &[[212, 94, 4], [150, 68, 6], [120, 55, 5]],
                0.22,
                0.1,
            );
            g.tint(Main, &|j| shoe[j], 0.8, 0.4, 1.4);
        }
        let (x, y) = (
            masked(&g, [64, 56, 82, 64], &[[225, 205, 0]], 0.25, 0.1),
            masked(
                &g,
                [80, 112, 96, 128],
                &[[212, 197, 0], [170, 158, 0]],
                0.25,
                0.1,
            ),
        );
        g.tint(Accent, &|j| (x[j] + y[j]).min(1.), 1., 0.45, 1.25);
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 0, 8) {
        let r = g.near(&[[40, 155, 0]], 0.25, 0.1);
        g.lay(|j| (flat(Main), 1., r[j]));
        out.push(g.done());
    }
    out
}

fn pianta(a: &Actor, far: bool) -> Vec<Sheet> {
    let mut out = vec![];
    if let Some(mut g) = Work::new(a, far, 2, 8) {
        // the grass skirt
        let (w, h) = (g.w, g.h);
        let solid: Vec<bool> = (0..g.n()).map(|j| g.rgb[j * 4 + 3] > 0).collect();
        g.lay(|j| {
            let (x, y) = ((j % w) as f32 + 0.5, (j / w) as f32 + 0.5);
            let mid = x > w as f32 * 0.25 && x < w as f32 * 0.75;
            (
                flat(if mid { Main } else { Light }),
                (0.55 + 0.45 * y / (h as f32 * 0.22)).clamp(0.55, 1.),
                1.,
            )
        });
        let edge = nearest(|j| j >= w * h || !solid[j], w, h + 40);
        g.lay(|j| {
            (
                flat(Accent),
                1.,
                (edge[j].0 < 16. && (j / w) as f32 + 0.5 > h as f32 * 0.7) as u8 as f32,
            )
        });
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 1, 8) {
        let (corner, band) = (g.rect([36, 34, 9999, 9999]), g.rect([24, 34, 36, 64]));
        let green: Vec<f32> = (0..g.n()).map(|j| g.px(j)[1]).collect();
        let lum = g.lum.clone();
        let t = |j: usize| ease((green[j] - 150.) / 30.);
        g.group(
            |j| (1. - corner(j)) * (1. - band(j)),
            &[
                &|_| (flat(Main), 1., 1.),
                &|j| (flat(Light), 1., t(j)),
                &|j| {
                    (
                        flat(White),
                        1.,
                        ((lum[j] - 150.) / 90.).clamp(0., 1.) * 0.6 * (1. - t(j)),
                    )
                },
            ],
        );
        g.tint(Accent, &band, 0.7, 0.45, 1.25);
        out.push(g.done());
    }
    out
}

fn noki(a: &Actor, far: bool, id: usize) -> Vec<Sheet> {
    let mut out = vec![];
    if let Some(mut g) = Work::new(a, far, 7, 8) {
        let (w, h) = (g.w as f32, g.h as f32);
        let row = g.w;
        g.lay(|j| {
            (
                front(
                    0.5 + ((j % row) as f32 + 0.5) / w / 2.,
                    ((j / row) as f32 + 0.5) / h,
                    0.,
                    0.96,
                    0.,
                    1.,
                ),
                1.,
                1.,
            )
        });
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 6, 8) {
        let skin: Cols = match id {
            24 => &[[236, 208, 119], [205, 173, 100]],
            25 => &[
                [238, 194, 197],
                [236, 187, 192],
                [205, 155, 158],
                [178, 117, 120],
                [162, 91, 96],
            ],
            _ => &[[225, 185, 130], [195, 155, 105]],
        };
        let skin = g.near(skin, 0.10, 0.08);
        let horn = g.rect([0, 0, 72, 41]);
        let lum = g.lum.clone();
        for (ink, part, k, lo, hi) in [
            (Main, 0., [0.6, 0.5], 0.5, 1.2),
            (Accent, 1., [0.6, 0.4], 0.6, 1.1),
        ] {
            let mask = |j: usize| if horn(j) == part { 1. - skin[j] } else { 0. };
            let level = g.level(&mask, 80.);
            g.lay(|j| {
                (
                    flat(ink),
                    (k[0] + k[1] * lum[j] / level).clamp(lo, hi),
                    mask(j),
                )
            });
        }
        out.push(g.done());
    }
    out
}

/// The head is one sheet from front to back, so a painted team cap fits; the stem takes a small shirt.
fn goomba(a: &Actor, far: bool, wings: bool) -> Vec<Sheet> {
    let mut out = vec![];
    let m = a.model(far);
    let top = bounds(m, |t| m.tex[t] == Some(4)).1[1] as f32;
    let high = bounds(m, |t| m.tex[t] == Some(5)).1[1] as f32;
    for i in [5, 6] {
        let Some(mut g) = Work::new(a, far, i, 16) else {
            continue;
        };
        let (p, _) = g.places(|_, _| false, None);
        let d = |j: usize| {
            (p[j][1] - (top + 0.03 - 0.42 * ((0.22 - p[j][2]) / 0.65).clamp(0., 1.))) / (high - top)
        };
        g.lay(|j| (flat(Accent), 1., ease((d(j) + 0.02) / 0.04)));
        g.lay(|j| {
            (
                Ink::cap(
                    p[j][0].atan2(p[j][2]) / PI,
                    ((d(j) - 0.16) / 0.84).clamp(0., 1.),
                ),
                1.,
                ease((d(j) - 0.16) / 0.03),
            )
        });
        out.push(g.done());
    }
    if let Some(mut g) = Work::new(a, far, 0, 32) {
        let (p, _) = g.places(|p, _| p[2] > 0., None);
        g.lay(|j| {
            (
                Ink::torso(
                    0.95 * ((p[j][1] - 0.13) / 0.37).clamp(0., 1.),
                    (p[j][0] / 0.27).clamp(-1., 1.) * 0.45,
                ),
                1.,
                1.,
            )
        });
        out.push(g.done());
    }
    for i in [1, 2] {
        if let Some(mut g) = Work::new(a, far, i, 8) {
            let shoe = g.near(&[[90, 60, 34]], 0.2, 0.1);
            g.tint(Main, &|j| shoe[j], 1., 0.45, 1.25);
            out.push(g.done());
        }
    }
    if wings && let Some(mut g) = Work::new(a, far, 9, 8) {
        let lum = g.lum.clone();
        g.lay(|j| (flat(Accent), 1., (1. - ease((lum[j] - 205.) / 22.)) * 0.75));
        out.push(g.done());
    }
    out
}

/// The normal pattern on the belly, plus shell plates with a ring and a star.
fn shell(a: &Actor, far: bool, id: usize, shirt: &[Sheet]) -> Vec<Sheet> {
    // pictures of the normal uniform on this model: its own, or the shared near ones
    let mut out: Vec<Sheet> = shirt
        .iter()
        .filter(|s| s.far == far || far && !s.far && a.shared(s.texture))
        .cloned()
        .collect();
    let put = |out: &mut Vec<Sheet>,
               i: usize,
               k: usize,
               plate: Option<[f32; 6]>,
               corner: Option<[f32; 4]>| {
        let old = out.iter().position(|s| s.texture == i);
        let Some(t) = a.model(far).pic(i) else { return };
        let k = old.map_or(k, |o| out[o].w / t.w);
        let Some(mut g) = Work::new(a, far, i, k) else {
            return;
        };
        if let Some(o) = old {
            let s = out.remove(o);
            (g.layers, g.bleed) = (s.layers, s.bleed);
        }
        let k = k as f32;
        if let Some([x0, y0, x1, y1, rx, ry]) = plate {
            let r = g.rect([x0, y0, x1, y1].map(|v| v as usize));
            g.plate(
                [(x0 + x1) / 2. * k, (y0 + y1) / 2. * k],
                [rx * k, ry * k],
                r,
            );
        }
        if let Some(b) = corner {
            let r = g.rect(b.map(|v| v as usize));
            g.corner_plate(b.map(|v| v * k), r);
        }
        out.push(g.done());
    };
    match id {
        12 | 42 | 20 | 43 => {
            let koopa = matches!(id, 12 | 42);
            if far {
                put(
                    &mut out,
                    if koopa { 8 } else { 9 },
                    8,
                    Some([24., 64., 64., 105., 21.5, 17.5]),
                    Some([64., 64., 96., 96.]),
                );
            } else {
                let (big, small) = if koopa { (10, 9) } else { (9, 10) };
                put(&mut out, big, 8, Some([0., 0., 64., 64., 36., 28.]), None);
                put(&mut out, small, 16, None, Some([0., 0., 32., 32.]));
            }
        }
        27 | 52 | 53 => {
            out.retain(|s| s.texture != 26 && s.texture != 27);
            if let Some(mut g) = Work::new(a, far, 26, 16) {
                let w = g.w;
                g.plate([256., 256.], [15.5 * 16., 12.5 * 16.], move |j| {
                    let (dx, dy) = (
                        ((j % w) as f32 + 0.5 - 256.).abs() / 240.,
                        ((j / w) as f32 + 0.5 - 16.6 * 16.).abs() / (12.2 * 16.),
                    );
                    ease((1. - dy.max(dx + 0.5 * dy)) / 0.06)
                });
                out.push(g.done());
            }
            if let Some(mut g) = Work::new(a, far, 27, 16) {
                let w = g.w;
                g.corner_plate([48., 88., 432., 480.], move |j| {
                    let (u, v) = (
                        (((j % w) as f32 + 0.5) / 16. - 3.) / 24.,
                        (((j / w) as f32 + 0.5) / 16. - 5.5) / 24.5,
                    );
                    ease(v.min((1. - v) * 0.5 - (u - 0.5).abs()) / 0.03 + 0.3)
                });
                out.push(g.done());
            }
        }
        _ => {
            put(&mut out, 6, 8, Some([24., 64., 66., 103., 21., 18.5]), None);
            put(&mut out, 6, 8, None, Some([65., 67., 96., 97.]));
        }
    }
    out.iter_mut().for_each(|s| s.far = far);
    out
}
