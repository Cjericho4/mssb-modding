//! The template as the artist sees it: every area of the flat template with room around it for labels. Nothing is ever drawn on an area,
//! so the finished picture of the file can be used as it is. Lines inside an area are Photoshop ruler guides, which are not part of a picture.
use super::art::Image;
use super::flat::{BODY, CAP, LEG, LOGO, SIZE, SLEEVE, SWATCH};
use super::img::{Filter, resize};
use super::psd;
use std::sync::LazyLock;

pub const W: usize = 2400;
pub const H: usize = 2700;
const FRAME: [u8; 3] = [38, 43, 54];
const INK: [u8; 3] = [236, 240, 246];
const SOFT: [u8; 3] = [158, 168, 184];
const GOLD: [u8; 3] = [255, 214, 64];
/// Where each area lies on the labeled file: (area on the flat template, left, top).
fn places() -> Vec<([usize; 4], usize, usize)> {
    let mut v = vec![
        (BODY, 176, 270),
        (SLEEVE, 120, 1410),
        (LEG, 1256, 1410),
        (CAP, 120, 2076),
        (LOGO, 1768, 2076),
    ];
    for i in 0..8 {
        v.push((
            [
                SWATCH[0] + 128 * (i % 4),
                SWATCH[1] + 128 * (i / 4),
                128,
                128,
            ],
            760 + 230 * (i % 4),
            2106 + 240 * (i / 4),
        ));
    }
    v
}
/// The flat template inside an uploaded picture: the labeled file or the bare form, also when it was made smaller or saved as JPEG.
pub fn find(i: &Image) -> Option<Vec<u8>> {
    let mut out = super::art::canvas();
    let mut put = |area: [usize; 4], part: Image| {
        let [x, y, w, h] = area;
        let part = part.to(w, h);
        for r in 0..h {
            out[((y + r) * SIZE + x) * 4..][..w * 4]
                .copy_from_slice(&part.px[r * w * 4..][..w * 4]);
        }
    };
    let k = i.w as f64 / W as f64;
    if k > 0.2 && (i.h as f64 - H as f64 * k).abs() <= 2. {
        // the frame has its own color in all the gaps
        let gaps = [
            (60, 60),
            (2340, 60),
            (60, 1300),
            (2340, 1300),
            (60, 2650),
            (2340, 2650),
            (1200, 1700),
            (60, 2300),
            (2340, 2300),
            (700, 2640),
        ];
        let framed = gaps
            .iter()
            .filter(|&&(x, y)| {
                let p = i.at(
                    ((x as f64 * k) as usize).min(i.w - 1),
                    ((y as f64 * k) as usize).min(i.h - 1),
                );
                (0..3).all(|c| p[c].abs_diff(FRAME[c]) < 26)
            })
            .count();
        if framed >= 7 || (i.w, i.h) == (W, H) {
            let s = |v: usize| (v as f64 * k).round() as usize;
            for (area, x, y) in places() {
                let (x0, y0, x1, y1) =
                    (s(x), s(y), s(x + area[2]).min(i.w), s(y + area[3]).min(i.h));
                put(area, i.crop(x0, y0, x1 - x0, y1 - y0));
            }
            return Some(out);
        }
    }
    // the bare form: square, with one plain strip along the bottom and eight plain squares
    if i.w == i.h && i.w >= 512 {
        let k = i.w as f64 / SIZE as f64;
        let s = |v: usize| (v as f64 * k) as usize;
        let plain = |x: usize, y: usize, w: usize, h: usize| {
            let c = i.at(s(x + w / 2), s(y + h / 2));
            (0..40).all(|q| {
                let p = i.at(
                    s(x + 6 + (w - 12) * (q % 8) / 7).min(i.w - 1),
                    s(y + 6 + (h - 12) * (q / 8) / 4).min(i.h - 1),
                );
                p[3] < 16 && c[3] < 16 || (0..4).all(|k| p[k].abs_diff(c[k]) < 20)
            })
        };
        if plain(0, 1984, 2048, 64)
            && plain(1536, 1472, 512, 512)
            && (0..8).all(|q| {
                plain(
                    SWATCH[0] + 128 * (q % 4),
                    SWATCH[1] + 128 * (q / 4),
                    128,
                    128,
                )
            })
        {
            put([0, 0, SIZE, SIZE], i.clone());
            return Some(out);
        }
    }
    None
}

#[allow(clippy::type_complexity)] // starts of the letters, width, height, pixels
static FONT: LazyLock<(Vec<usize>, usize, usize, Vec<u8>)> = LazyLock::new(|| {
    let i = image::load_from_memory(include_bytes!("font.png"))
        .expect("font.png is part of the program")
        .into_luma8();
    let (w, h) = (i.width() as usize, i.height() as usize);
    let px = i.into_raw();
    let mut starts: Vec<usize> = (0..w).filter(|&x| px[x] > 127).collect();
    starts.push(w);
    (starts, w, h - 1, px[w..].to_vec())
});
/// Write a line of text. `anchor` 0 starts at x, 1 is centered on it, 2 ends there. Returns its width.
#[allow(clippy::too_many_arguments)]
pub fn text(
    on: &mut [u8],
    cw: usize,
    s: &str,
    x: usize,
    y: usize,
    size: usize,
    color: [u8; 3],
    anchor: usize,
) -> usize {
    let (starts, w, h, px) = &*FONT;
    let letters: Vec<(usize, usize)> = s
        .bytes()
        .map(|c| {
            if (32..127).contains(&c) {
                c as usize - 32
            } else {
                '?' as usize - 32
            }
        })
        .map(|i| (starts[i], starts[i + 1]))
        .collect();
    let wide: usize = letters.iter().map(|l| l.1 - l.0).sum();
    let mut line = vec![0u8; wide * h];
    let mut at = 0;
    for (a, b) in letters {
        for r in 0..*h {
            line[r * wide + at..][..b - a].copy_from_slice(&px[r * w + a..r * w + b]);
        }
        at += b - a;
    }
    let nw = (wide * size / h).max(1);
    let line = resize::<1>(
        &line,
        wide.max(1),
        *h,
        nw,
        size,
        if size < *h {
            Filter::Lanczos
        } else {
            Filter::Bicubic
        },
    );
    let x = x.saturating_sub(nw * anchor / 2);
    for (j, a) in line.iter().enumerate() {
        let o = ((y + j / nw) * cw + x + j % nw) * 4;
        if *a > 0 && x + j % nw < cw && o + 4 <= on.len() {
            let a = *a as f32 / 255.;
            let p = &mut on[o..o + 4];
            let k = p[3] as f32 / 255.;
            (0..3).for_each(|c| p[c] = (p[c] as f32 * k * (1. - a) + color[c] as f32 * a) as u8);
            let all = k + a - k * a;
            (0..3).for_each(|c| p[c] = (p[c] as f32 / all.max(1e-3)).min(255.) as u8);
            p[3] = (all * 255.) as u8;
        }
    }
    nw
}
pub fn fill(on: &mut [u8], cw: usize, [x, y, w, h]: [usize; 4], c: [u8; 4]) {
    for r in y..y + h {
        on[(r * cw + x) * 4..][..w * 4]
            .as_chunks_mut::<4>()
            .0
            .fill(c);
    }
}
/// Heights on the shirt that matter, as rows of its area.
const COLLAR: usize = 77;
const BELT: usize = 845;

/// The frame with holes where the areas are.
fn frame() -> Vec<u8> {
    let mut f = vec![0u8; W * H * 4];
    let solid = [FRAME[0], FRAME[1], FRAME[2], 255];
    fill(&mut f, W, [0, 0, W, H], solid);
    for (a, x, y) in places() {
        fill(
            &mut f,
            W,
            [x - 3, y - 3, a[2] + 6, a[3] + 6],
            [SOFT[0], SOFT[1], SOFT[2], 255],
        );
        fill(&mut f, W, [x, y, a[2], a[3]], [0; 4]);
    }
    let mut t = |s: &str, x: usize, y: usize, size: usize, c: [u8; 3], a: usize| {
        text(&mut f, W, s, x, y, size, c, a);
    };
    t("UNIFORM TEMPLATE", 120, 36, 58, GOLD, 0);
    t(
        "Paint inside the frames. Everything outside is ignored, so nothing has to be hidden before you save. Save as PSD, PNG or JPEG.",
        120,
        104,
        32,
        INK,
        0,
    );
    t(
        "Empty parts take the main color of what you painted.",
        120,
        142,
        32,
        SOFT,
        0,
    );
    let (bx, by) = (176, 270);
    t("SHIRT, FRONT", bx + 512, by - 72, 44, GOLD, 1);
    t("SHIRT, BACK", bx + 1536, by - 72, 44, GOLD, 1);
    for (s, x) in [
        ("side", 0),
        ("player's right", 256),
        ("middle", 512),
        ("player's left", 768),
        ("side", 1024),
        ("middle", 1536),
        ("side", 2048),
    ] {
        t(s, bx + x, by + 966, 28, SOFT, 1);
    }
    for (s, y) in [("collar", COLLAR), ("belt", BELT)] {
        t(s, bx - 12, by + y - 16, 30, INK, 2);
        t(s, bx + 2048 + 12, by + y - 16, 30, INK, 0);
    }
    t(
        "Most characters show only the player's left half of the front and back, mirrored to the other side.",
        1200,
        by + 1000,
        30,
        SOFT,
        1,
    );
    t("SLEEVE", 120, 1352, 44, GOLD, 0);
    t(
        "top: shoulder, bottom: wrist, middle: top of the arm",
        340,
        1364,
        28,
        SOFT,
        0,
    );
    t("TROUSERS", 1256, 1352, 44, GOLD, 0);
    t(
        "top: hip, bottom: ankle, middle: outer side",
        1530,
        1364,
        28,
        SOFT,
        0,
    );
    for x in [120, 1256] {
        t("back", x, 1928, 28, SOFT, 0);
        t(
            if x == 120 {
                "top of the arm"
            } else {
                "outer side"
            },
            x + 512,
            1928,
            28,
            SOFT,
            1,
        );
        t("front", x + 768, 1928, 28, SOFT, 1);
    }
    t("CAP", 120, 2018, 44, GOLD, 0);
    t("middle: front, bottom: rim", 230, 2030, 28, SOFT, 0);
    t("COLORS", 760, 2018, 44, GOLD, 0);
    t(
        "for small parts. One flat color in each square.",
        960,
        2030,
        28,
        SOFT,
        0,
    );
    let names = [
        "shirt",
        "sleeve",
        "trousers",
        "trim, shoes",
        "light part",
        "dark part",
        "cap",
        "ghosts",
    ];
    for (i, s) in names.iter().enumerate() {
        t(
            s,
            760 + 64 + 230 * (i % 4),
            2106 + 134 + 240 * (i / 4),
            28,
            INK,
            1,
        );
    }
    t("LOGO", 1768, 2018, 44, GOLD, 0);
    t("leave the rest empty", 1920, 2030, 28, SOFT, 0);
    f
}
/// The labeled file. `art`: a flat template to go on painting.
pub fn labeled(art: Option<&[u8]>, as_psd: bool) -> crate::engine::Result<Vec<u8>> {
    let mut a = vec![0u8; W * H * 4];
    if let Some(art) = art {
        for ([ax, ay, w, h], x, y) in places() {
            for r in 0..h {
                a[((y + r) * W + x) * 4..][..w * 4]
                    .copy_from_slice(&art[((ay + r) * SIZE + ax) * 4..][..w * 4]);
            }
        }
    }
    let f = frame();
    if as_psd {
        let (bx, by) = (176, 270);
        let mut lines = vec![(true, by + COLLAR), (true, by + BELT)];
        lines.extend([0, 512, 1024, 1536, 2048].map(|x| (false, bx + x)));
        let layers = [
            psd::Layer {
                name: "PAINT HERE",
                rgba: &a,
                multiply: false,
                locked: false,
                color: 5,
            },
            psd::Layer {
                name: "Frame and labels (locked)",
                rgba: &f,
                multiply: false,
                locked: true,
                color: 7,
            },
        ];
        return Ok(psd::write(W, H, &layers, &lines));
    }
    for (a, f) in a
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(f.as_chunks::<4>().0)
    {
        if f[3] > 0 {
            *a = *f;
        }
    }
    mssb_clone_core::custom_textures::rgba_png(W, H, &a)
}
