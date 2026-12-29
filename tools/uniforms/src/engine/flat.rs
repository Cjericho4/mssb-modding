//! The flat template: 2048 x 2048 with fixed areas. Front and back on top (collar at the top, belt at the bottom), then a sleeve and a leg,
//! then the cap, eight color squares and the logo.
use super::img::{Rgb, luma};

pub const SIZE: usize = 2048;
/// x, y, width, height of each area.
pub const BODY: [usize; 4] = [0, 0, 2048, 960];
pub const SLEEVE: [usize; 4] = [0, 960, 1024, 512];
pub const LEG: [usize; 4] = [1024, 960, 1024, 512];
pub const CAP: [usize; 4] = [0, 1472, 512, 512];
pub const LOGO: [usize; 4] = [1024, 1472, 512, 512];
/// Color squares, 128 x 128, four in a row.
pub const SWATCH: [usize; 2] = [512, 1472];

/// Where a spot takes its color: a point on the flat template in 1/32 pixels, or a plain color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink(pub u16, pub u16);
const SUB: f32 = 32.;
/// Plain colors sit on a line that the template does not use.
const PLAIN: u16 = 2000 * 32;
/// Plain inks: the eight squares, then colors chosen from them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
#[allow(dead_code)] // the order is the order of the squares
pub enum Plain {
    Body,
    Sleeve,
    Leg,
    Trim,
    Number,
    Outline,
    Cap,
    Tint,
    /// The dark team color.
    Main,
    Light,
    Accent,
    Dark,
    /// Horns, claws and studs.
    Spike,
    /// Small cloth parts such as a knot.
    Small,
    White,
    Ghost,
}
impl Ink {
    pub fn plain(p: Plain) -> Self {
        Self(p as u16 * 32, PLAIN)
    }
    /// `x` 0 to 1 across (goes round), `y` 0 to 1 down.
    fn at(area: [usize; 4], x: f32, y: f32) -> Self {
        let [ax, ay, w, h] = area;
        let px = ((x * w as f32 - 0.5) * SUB).round() as i64;
        let py = ((y * h as f32 - 0.5).clamp(0., h as f32 - 1.) * SUB).round() as i64;
        Self(
            (ax as i64 * 32 + px.rem_euclid(w as i64 * 32)) as u16,
            (ay as i64 * 32 + py.min(h as i64 * 32 - 33)) as u16,
        )
    }
    /// Shirt: height (0 belt, 1 collar) and way round (0 front, half a turn is 1).
    pub fn torso(h: f32, t: f32) -> Self {
        Self::at(BODY, (t + 0.5) / 2., (1.1 - h) / 1.25)
    }
    pub fn sleeve([a, f]: [f32; 2]) -> Self {
        Self::at(SLEEVE, (f + 1.) / 2., (a + 0.1) / 1.2)
    }
    pub fn leg([a, f]: [f32; 2]) -> Self {
        Self::at(LEG, (f + 1.) / 2., (a + 0.1) / 1.2)
    }
    pub fn cap(t: f32, v: f32) -> Self {
        Self::at(CAP, (t + 1.) / 2., 1. - v)
    }
}

/// A finished template with everything painting asks for.
pub struct Flat {
    /// 2048 x 2048 RGBA.
    pub px: Vec<u8>,
    plain: [Rgb; 16],
    /// The mark, colors already multiplied by their transparency.
    logo: Vec<[f32; 4]>,
    pub has_logo: bool,
    /// The mark reads the same in a mirror.
    pub even_logo: bool,
}
impl Flat {
    pub fn new(px: Vec<u8>) -> Self {
        let get =
            |x: usize, y: usize| -> [u8; 4] { std::array::from_fn(|c| px[(y * SIZE + x) * 4 + c]) };
        let mut plain = [[0.; 3]; 16];
        for (i, p) in plain.iter_mut().enumerate().take(8) {
            let c = get(
                SWATCH[0] + 64 + 128 * (i % 4),
                SWATCH[1] + 64 + 128 * (i / 4),
            );
            *p = [c[0], c[1], c[2]].map(f32::from);
        }
        let [body, sleeve, leg, trim, number, outline, cap, _] = std::array::from_fn(|i| plain[i]);
        let apart = |a: Rgb, b: Rgb| (0..3).map(|i| (a[i] - b[i]).abs()).sum::<f32>() > 120.;
        let main = if luma(body) < 190. { body } else { cap };
        let mut light = number;
        for c in [body, outline, leg] {
            if luma(c) > luma(light) {
                light = c;
            }
        }
        let accent = [trim, outline, cap, sleeve]
            .into_iter()
            .find(|&c| apart(c, main) && apart(c, light))
            .unwrap_or(trim);
        // on a pale shirt, small parts need the stronger colors
        let pale = luma(body) >= 190.;
        plain[8..16].copy_from_slice(&[
            main,
            light,
            accent,
            main.map(|v| v * 0.35),
            if pale { accent } else { light },
            if pale { accent } else { main },
            [255.; 3],
            [238., 239., 241.],
        ]);
        let logo: Vec<[f32; 4]> = (0..512 * 512)
            .map(|i| {
                let c = get(LOGO[0] + i % 512, LOGO[1] + i / 512).map(f32::from);
                let a = c[3] / 255.;
                [c[0] * a, c[1] * a, c[2] * a, c[3]]
            })
            .collect();
        let area = logo.iter().map(|c| c[3] / 255.).sum::<f32>() / logo.len() as f32;
        let mut off = 0f64;
        for (i, a) in logo.iter().enumerate() {
            let b = logo[i / 512 * 512 + 511 - i % 512];
            off += ((0..3).map(|c| (a[c] - b[c]).abs()).sum::<f32>() / 3. + (a[3] - b[3]).abs())
                as f64;
        }
        let off = (off / logo.len() as f64) as f32 / area.max(1e-3);
        Self {
            px,
            plain,
            logo,
            has_logo: area > 0.01,
            even_logo: off < 9.,
        }
    }
    /// The color of an ink.
    #[inline]
    pub fn color(&self, ink: Ink) -> Rgb {
        if ink.1 >= PLAIN {
            return self.plain[(ink.0 / 32) as usize & 15];
        }
        let (x, y) = ((ink.0 / 32) as usize, (ink.1 / 32) as usize);
        let (fx, fy) = ((ink.0 % 32) as f32 / SUB, (ink.1 % 32) as f32 / SUB);
        let (x0, w) = if y < 960 {
            (0, 2048)
        } else if y < 1472 {
            (x & 1024, 1024)
        } else {
            (0, 512)
        };
        let x2 = if x + 1 - x0 >= w { x0 } else { x + 1 };
        let (a, b, c, d) = (
            self.texel(x, y),
            self.texel(x2, y),
            self.texel(x, y + 1),
            self.texel(x2, y + 1),
        );
        std::array::from_fn(|i| {
            (a[i] * (1. - fx) + b[i] * fx) * (1. - fy) + (c[i] * (1. - fx) + d[i] * fx) * fy
        })
    }
    #[inline]
    fn texel(&self, x: usize, y: usize) -> Rgb {
        let p = &self.px[(y * SIZE + x) * 4..][..3];
        [p[0] as f32, p[1] as f32, p[2] as f32]
    }
    /// The mark at a point, 1/64 pixels: color times transparency, and transparency 0 to 1.
    #[inline]
    pub fn mark(&self, x: u16, y: u16) -> (Rgb, f32) {
        let (i, j) = ((x / 64) as usize, (y / 64) as usize);
        let (fx, fy) = ((x % 64) as f32 / 64., (y % 64) as f32 / 64.);
        let g = |x: usize, y: usize| self.logo[y.min(511) * 512 + x.min(511)];
        let (a, b, c, d) = (g(i, j), g(i + 1, j), g(i, j + 1), g(i + 1, j + 1));
        let v: [f32; 4] = std::array::from_fn(|k| {
            (a[k] * (1. - fx) + b[k] * fx) * (1. - fy) + (c[k] * (1. - fx) + d[k] * fx) * fy
        });
        ([v[0], v[1], v[2]], v[3] / 255.)
    }
}
