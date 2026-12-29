//! Uploaded pictures: any PNG, JPEG, WebP, PSD, KRA or ORA of any size.
use super::design::ImageUse;
use super::flat::SIZE;
use super::img::{Filter, luma, resize};
use super::{Result, archive, bad, psd, template};
use image::{DynamicImage, ImageDecoder, ImageReader};

#[derive(Clone)]
pub struct Image {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}
impl Image {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        if bytes.starts_with(b"8BPS") {
            let (w, h, px) = psd::read(bytes)?;
            return Ok(Self { w, h, px });
        }
        if archive::is(bytes) {
            return archive::read(bytes);
        }
        if bytes.starts_with(b"gimp xcf") {
            return Err(bad(
                "This is GIMP's own file (.xcf), and only GIMP can read it. In GIMP choose File > Export As, let the name end in .psd, and use that file here. After that, Ctrl+E in GIMP updates it.",
            ));
        }
        Self::plain(bytes)
    }
    /// PNG, JPEG or WebP.
    pub fn plain(bytes: &[u8]) -> Result<Self> {
        let strange = |_| {
            bad(
                "This file is not a picture that the app can read. Please use a PSD, PNG, JPEG, KRA or ORA file.",
            )
        };
        let mut r = ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| bad(e.to_string()))?;
        if r.format().is_none() {
            return Err(strange(()));
        }
        let mut limits = image::Limits::default();
        limits.max_alloc = Some(900 << 20);
        r.limits(limits);
        let broken = |_| {
            bad(
                "This picture is damaged or too large. Please save it again, 8000 pixels wide or less.",
            )
        };
        let mut d = r.into_decoder().map_err(broken)?;
        let (w, h) = d.dimensions();
        if w == 0 || h == 0 || w as usize * h as usize > psd::MOST {
            return Err(bad(
                "This picture is too large. Please make it 8000 pixels wide or less.",
            ));
        }
        let turn = d.orientation().ok();
        let mut i = DynamicImage::from_decoder(d).map_err(broken)?;
        if let Some(t) = turn {
            i.apply_orientation(t);
        }
        let i = i.into_rgba8();
        Ok(Self {
            w: i.width() as usize,
            h: i.height() as usize,
            px: i.into_raw(),
        })
    }
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        let o = (y * self.w + x) * 4;
        [self.px[o], self.px[o + 1], self.px[o + 2], self.px[o + 3]]
    }
    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Self {
        let px = (y..y + h)
            .flat_map(|r| &self.px[(r * self.w + x) * 4..][..w * 4])
            .copied()
            .collect();
        Self { w, h, px }
    }
    /// Smooth resize that keeps transparent edges clean.
    pub fn to(&self, w: usize, h: usize) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.h) {
            return self.clone();
        }
        let f = if w >= self.w {
            Filter::Bicubic
        } else {
            Filter::Lanczos
        };
        if self.px.iter().skip(3).step_by(4).all(|&a| a == 255) {
            return Self {
                w,
                h,
                px: resize::<4>(&self.px, self.w, self.h, w, h, f),
            };
        }
        let mut px = self.px.clone();
        px.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|p| (0..3).for_each(|c| p[c] = (p[c] as u16 * p[3] as u16 / 255) as u8));
        let mut px = resize::<4>(&px, self.w, self.h, w, h, f);
        px.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .filter(|p| p[3] > 0)
            .for_each(|p| {
                (0..3).for_each(|c| p[c] = (p[c] as u16 * 255 / p[3] as u16).min(255) as u8)
            });
        Self { w, h, px }
    }
    /// The color of the outer edge when it is one color, or transparent.
    pub fn border(&self) -> Option<[u8; 4]> {
        let edge: Vec<[u8; 4]> = (0..self.w)
            .flat_map(|x| [(x, 0), (x, self.h - 1)])
            .chain((0..self.h).flat_map(|y| [(0, y), (self.w - 1, y)]))
            .map(|(x, y)| self.at(x, y))
            .collect();
        let mid = |c: usize| {
            let mut v: Vec<u8> = edge.iter().map(|p| p[c]).collect();
            let k = v.len() / 2;
            *v.select_nth_unstable(k).1
        };
        let m = [mid(0), mid(1), mid(2), mid(3)];
        let same = edge.iter().filter(|p| close(**p, m, 14)).count();
        (same * 100 >= edge.len() * 96).then_some(m)
    }
    /// A mark without its background, cut to size. None when nothing is left.
    pub fn cut_out(&self) -> Option<Self> {
        let mut i = self.clone();
        if let Some(back) = self.border()
            && back[3] > 16
        {
            // clear the background from the edge inward, softly where the mark begins
            let (w, h) = (i.w, i.h);
            let mut seen = vec![false; w * h];
            let mut todo: Vec<usize> = (0..w)
                .flat_map(|x| [x, (h - 1) * w + x])
                .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]))
                .collect();
            while let Some(j) = todo.pop() {
                let p = self.at(j % w, j / w);
                if seen[j] {
                    continue;
                }
                let d = (0..3)
                    .map(|c| p[c].abs_diff(back[c]) as u32)
                    .max()
                    .unwrap_or(0);
                if d > 60 {
                    continue;
                }
                seen[j] = true;
                i.px[j * 4 + 3] = if d < 14 {
                    0
                } else {
                    ((d - 14) * 255 / 46) as u8
                };
                if d >= 40 {
                    continue;
                }
                let (x, y) = (j % w, j / w);
                todo.extend(
                    [
                        (x > 0).then(|| j - 1),
                        (x + 1 < w).then(|| j + 1),
                        (y > 0).then(|| j - w),
                        (y + 1 < h).then(|| j + w),
                    ]
                    .into_iter()
                    .flatten(),
                );
            }
        }
        let (mut x0, mut y0, mut x1, mut y1) = (i.w, i.h, 0, 0);
        for (j, p) in i.px.as_chunks::<4>().0.iter().enumerate() {
            if p[3] > 24 {
                let (x, y) = (j % i.w, j / i.w);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
        (x1 > x0).then(|| i.crop(x0, y0, x1 - x0, y1 - y0))
    }
    /// Up to four clearly different colors of the picture itself, never a mixture. The main one comes first.
    pub fn palette(&self) -> Vec<[u8; 3]> {
        let step = (self.w * self.h / 60_000).max(1);
        let mut bins = std::collections::HashMap::<[u8; 3], (u64, [u64; 3])>::new();
        for p in self
            .px
            .as_chunks::<4>()
            .0
            .iter()
            .step_by(step)
            .filter(|p| p[3] > 127)
        {
            let b = bins.entry([p[0] >> 5, p[1] >> 5, p[2] >> 5]).or_default();
            b.0 += 1;
            (0..3).for_each(|c| b.1[c] += p[c] as u64);
        }
        let mut list: Vec<(u64, [u8; 3])> = bins
            .values()
            .map(|(n, s)| (*n, s.map(|v| (v / n) as u8)))
            .collect();
        // common first, and of two equally common colors the stronger one
        let weight = |(n, c): &(u64, [u8; 3])| {
            let chroma = c.iter().max().unwrap_or(&0) - c.iter().min().unwrap_or(&0);
            *n as f64 * (0.7 + 0.3 * chroma as f64 / 255.)
        };
        list.sort_by(|a, b| weight(b).total_cmp(&weight(a)).then(b.cmp(a)));
        let all: u64 = list.iter().map(|l| l.0).sum();
        let mut out: Vec<[u8; 3]> = vec![];
        for (n, c) in list {
            if out.len() < 4
                && (out.is_empty() || n * 100 >= all)
                && out.iter().all(|o| apart(*o, c) > 90)
            {
                out.push(c);
            }
        }
        out
    }
    /// Left and right edge, and top and bottom, continue each other.
    pub fn repeats(&self) -> bool {
        let diff = |a: [u8; 4], b: [u8; 4]| (0..3).map(|c| a[c].abs_diff(b[c]) as u64).sum::<u64>();
        let (w, h) = (self.w, self.h);
        let seam = (0..h)
            .map(|y| diff(self.at(0, y), self.at(w - 1, y)))
            .sum::<u64>()
            / h as u64
            + (0..w)
                .map(|x| diff(self.at(x, 0), self.at(x, h - 1)))
                .sum::<u64>()
                / w as u64;
        let inner = if w > 2 && h > 2 {
            (0..h)
                .map(|y| diff(self.at(w / 2, y), self.at(w / 2 - 1, y)))
                .sum::<u64>()
                / h as u64
                + (0..w)
                    .map(|x| diff(self.at(x, h / 2), self.at(x, h / 2 - 1)))
                    .sum::<u64>()
                    / w as u64
        } else {
            0
        };
        seam <= inner * 2 + 24
    }
    /// Our template, a mark on a transparent background, or cloth. The front of the shirt is only ever chosen by hand.
    pub fn guess(&self) -> ImageUse {
        if template::find(self).is_some() {
            ImageUse::Template
        } else if self.border().is_some_and(|b| b[3] < 128) {
            ImageUse::Logo
        } else {
            ImageUse::Fabric
        }
    }
}
fn close(a: [u8; 4], b: [u8; 4], tol: u8) -> bool {
    a[3] < 16 && b[3] < 16 || (0..4).all(|c| a[c].abs_diff(b[c]) <= tol)
}
pub fn apart(a: [u8; 3], b: [u8; 3]) -> u32 {
    (0..3).map(|c| a[c].abs_diff(b[c]) as u32).sum()
}
pub fn bright(c: [u8; 3]) -> f32 {
    luma(c.map(f32::from))
}
/// A square canvas of the flat template.
pub fn canvas() -> Vec<u8> {
    vec![0; SIZE * SIZE * 4]
}
