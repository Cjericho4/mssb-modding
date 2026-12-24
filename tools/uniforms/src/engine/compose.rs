//! Turns what the artist gave into one finished flat template. Any picture gives a complete uniform: what is missing is filled with fitting colors.
use super::art::{Image, apart, bright, canvas};
use super::design::{Design, ImageUse};
use super::flat::{BODY, CAP, LEG, LOGO, SIZE, SLEEVE, SWATCH};
use super::template::fill;
use super::{Result, bad, starters, template};
use std::sync::{Arc, Mutex};

type C = [u8; 3];
fn solid(c: C) -> [u8; 4] {
    [c[0], c[1], c[2], 255]
}
fn blend(a: C, b: C, t: f32) -> C {
    std::array::from_fn(|i| (a[i] as f32 * (1. - t) + b[i] as f32 * t) as u8)
}
fn square(i: usize) -> [usize; 4] {
    [
        SWATCH[0] + 128 * (i % 4),
        SWATCH[1] + 128 * (i / 4),
        128,
        128,
    ]
}
/// Put a picture on the template. Only inside `area`.
fn lay(on: &mut [u8], area: [usize; 4], i: &Image, left: i64, top: i64) {
    for y in 0..i.h {
        for x in 0..i.w {
            let (px, py) = (left + x as i64, top + y as i64);
            if px < 0 || py < 0 || px >= area[2] as i64 || py >= area[3] as i64 {
                continue;
            }
            let p = i.at(x, y);
            let o = ((area[1] + py as usize) * SIZE + area[0] + px as usize) * 4;
            over(&mut on[o..o + 4], p);
        }
    }
}
fn over(under: &mut [u8], p: [u8; 4]) {
    if p[3] == 255 || under[3] == 0 {
        under.copy_from_slice(&p);
    } else if p[3] > 0 {
        let a = p[3] as u32;
        (0..3).for_each(|c| {
            under[c] = ((under[c] as u32 * (255 - a) + p[c] as u32 * a + 127) / 255) as u8
        });
        under[3] = under[3].max(p[3]);
    }
}
/// The eight squares from a few colors.
fn squares(main: C, others: &[C]) -> [C; 8] {
    let trim = others
        .iter()
        .copied()
        .filter(|&c| apart(c, main) > 90)
        .max_by_key(|&c| apart(c, main));
    let trim = trim.unwrap_or(if bright(main) > 128. {
        blend(main, [16, 18, 26], 0.75)
    } else {
        [246, 246, 242]
    });
    let all: Vec<C> = others.iter().copied().chain([main]).collect();
    let light = all
        .iter()
        .copied()
        .max_by(|a, b| bright(*a).total_cmp(&bright(*b)))
        .filter(|&c| bright(c) > 150.)
        .unwrap_or([246, 246, 242]);
    let dark = all
        .iter()
        .copied()
        .min_by(|a, b| bright(*a).total_cmp(&bright(*b)))
        .filter(|&c| bright(c) < 90.)
        .unwrap_or(blend(main, [0; 3], 0.65));
    // a pale shirt takes a colored cap: shells, masks and ghosts take their color from it
    let cap = if bright(main) >= 190. && bright(trim) < 190. {
        trim
    } else {
        main
    };
    [
        main,
        main,
        main,
        trim,
        light,
        dark,
        cap,
        blend(main, [255; 3], 0.7),
    ]
}
/// A plain uniform with collar, belt, cuffs and cap rim.
fn plain(sq: &[C; 8]) -> Vec<u8> {
    let mut p = canvas();
    fill(&mut p, SIZE, BODY, solid(sq[0]));
    fill(&mut p, SIZE, SLEEVE, solid(sq[1]));
    fill(&mut p, SIZE, LEG, solid(sq[2]));
    fill(&mut p, SIZE, CAP, solid(sq[6]));
    (0..8).for_each(|i| fill(&mut p, SIZE, square(i), solid(sq[i])));
    trims(&mut p, sq[3]);
    if apart(sq[3], sq[6]) < 60 {
        fill(&mut p, SIZE, [0, 1942, 512, 42], solid(sq[0]));
    }
    p
}
fn trims(p: &mut [u8], c: C) {
    for a in [
        [0, 0, 2048, 115],
        [0, 845, 2048, 115],
        [0, 960 + 410, 1024, 102],
        [1024 + 446, 960, 132, 512],
        [0, 1472 + 470, 512, 42],
    ] {
        fill(p, SIZE, a, solid(c));
    }
}
/// Repeat a picture over an area. Pictures whose edges do not meet are mirrored at every seam, so no hard line shows.
fn cloth(on: &mut [u8], area: [usize; 4], i: &Image, wide: usize, seamless: bool) {
    let [ax, ay, w, h] = area;
    // a whole number of tiles goes round, an even one when they are mirrored
    let mut n = ((w as f32 / wide as f32).round() as usize).max(1);
    if !seamless {
        n = n.next_multiple_of(2);
    }
    let tw = w / n;
    let t = i.to(tw, (tw * i.h).div_ceil(i.w).clamp(8, 4096));
    let fold = |v: usize, n: usize| {
        if !seamless && (v / n) % 2 == 1 {
            n - 1 - v % n
        } else {
            v % n
        }
    };
    for y in 0..h {
        for x in 0..w {
            let p = t.at(fold(x, t.w), fold(y, t.h));
            let o = ((ay + y) * SIZE + ax + x) * 4;
            over(&mut on[o..o + 4], p);
        }
    }
}
/// A mark in the logo square.
fn mark(on: &mut [u8], i: &Image) {
    let Some(m) = i.cut_out() else { return };
    let k = (480. / m.w as f32).min(480. / m.h as f32);
    let m = m.to((m.w as f32 * k) as usize, (m.h as f32 * k) as usize);
    fill(on, SIZE, LOGO, [0; 4]);
    lay(on, LOGO, &m, (512 - m.w as i64) / 2, (512 - m.h as i64) / 2);
}
/// The artist's template: empty parts take the design below it, or fitting colors from the rest.
fn finish(mut art: Vec<u8>, base: Option<Vec<u8>>, main: Option<C>) -> Vec<u8> {
    let part = |a: [usize; 4]| {
        Image {
            w: SIZE,
            h: SIZE,
            px: art.clone(),
        }
        .crop(a[0], a[1], a[2], a[3])
    };
    let base = base.unwrap_or_else(|| {
        let shirt = part(BODY).palette();
        let main = main.or(shirt.first().copied()).unwrap_or([200, 204, 212]);
        let mut sq = squares(main, &shirt);
        for (i, a) in [(1, SLEEVE), (2, LEG), (6, CAP)] {
            if let Some(c) = part(a).palette().first() {
                sq[i] = *c;
            }
        }
        for (i, c) in sq.iter_mut().enumerate() {
            if let Some(p) = part(square(i)).palette().first() {
                *c = *p;
            }
        }
        let mut p = canvas();
        for (a, i) in [(BODY, 0), (SLEEVE, 1), (LEG, 2), (CAP, 6)] {
            fill(&mut p, SIZE, a, solid(sq[i]));
        }
        (0..8).for_each(|i| fill(&mut p, SIZE, square(i), solid(sq[i])));
        p
    });
    // a file without transparency has a plain logo square: take the mark out of it
    let logo = part(LOGO);
    let has_logo = logo.px.iter().skip(3).step_by(4).any(|&a| a > 24);
    if has_logo && logo.px.iter().skip(3).step_by(4).all(|&a| a > 250) {
        fill(&mut art, SIZE, LOGO, [0; 4]);
        if let Some(m) = logo.cut_out()
            && (m.w, m.h) != (512, 512)
            && logo.palette().len() > 1
        {
            lay(
                &mut art,
                LOGO,
                &m,
                (512 - m.w as i64) / 2,
                (512 - m.h as i64) / 2,
            );
        }
    }
    let mut out = base;
    if has_logo {
        fill(&mut out, SIZE, LOGO, [0; 4]);
    }
    for (o, a) in out
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(art.as_chunks::<4>().0)
    {
        over(o, *a);
    }
    out
}

/// The artist's image and logo as last read. While a color is dragged neither of them changes.
fn picture(bytes: &Arc<Vec<u8>>) -> Result<Arc<Image>> {
    type Kept = Vec<(Arc<Vec<u8>>, Arc<Image>)>;
    static LAST: Mutex<Kept> = Mutex::new(vec![]);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = last.iter().find(|k| Arc::ptr_eq(&k.0, bytes)) {
        return Ok(p.1.clone());
    }
    let i = Arc::new(Image::read(bytes)?);
    // Not a huge one: that would cost more memory than it saves time.
    if i.w * i.h <= 12 << 20 {
        last.truncate(1);
        last.insert(0, (bytes.clone(), i.clone()));
    }
    Ok(i)
}
pub fn flat(d: &Design) -> Result<Vec<u8>> {
    let base = match &d.starter {
        Some(c) => Some(starters::draw(&c.id, &c.colors).ok_or_else(|| {
            bad("This design uses a ready pattern that this version does not have.")
        })?),
        None => None,
    };
    let mut out = match &d.art {
        None => base.unwrap_or_else(|| plain(&squares(d.cloth.unwrap_or([200, 204, 212]), &[]))),
        Some(a) => {
            let i = picture(&a.bytes)?;
            let colors = i.palette();
            match a.r#use {
                ImageUse::Template => {
                    let art = template::find(&i).unwrap_or_else(|| i.to(SIZE, SIZE).px);
                    finish(art, base, d.cloth)
                }
                ImageUse::Fabric => {
                    let main = d
                        .cloth
                        .or(colors.first().copied())
                        .unwrap_or([200, 204, 212]);
                    let sq = squares(main, &colors);
                    let rim = base.as_ref().map(|b| {
                        std::array::from_fn(|c| b[(square(3)[1] * SIZE + square(3)[0]) * 4 + c])
                    });
                    let mut p = base.unwrap_or_else(|| plain(&sq));
                    let seamless = i.repeats();
                    let wide = i.w.clamp(256, 1024);
                    cloth(&mut p, BODY, &i, wide, seamless);
                    cloth(&mut p, SLEEVE, &i, wide.min(512), seamless);
                    cloth(&mut p, LEG, &i, wide.min(512), seamless);
                    cloth(&mut p, CAP, &i, wide.min(256), seamless);
                    trims(&mut p, rim.unwrap_or(sq[3]));
                    p
                }
                ImageUse::Front => {
                    let mark_like = i.border();
                    let free = mark_like.is_some_and(|b| b[3] < 128);
                    let main = d
                        .cloth
                        .or(mark_like.filter(|b| b[3] > 127).map(|b| [b[0], b[1], b[2]]))
                        .or(colors.first().copied());
                    let main = main.unwrap_or([200, 204, 212]);
                    let mut p = base.unwrap_or_else(|| {
                        plain(&squares(
                            if free && d.cloth.is_none() {
                                cloth_for(&colors)
                            } else {
                                main
                            },
                            &colors,
                        ))
                    });
                    // a picture with a plain edge is shown whole; any other one fills the front from side to side
                    let (rw, rh) = if mark_like.is_some() {
                        (800., 720.)
                    } else {
                        (1024., 800.)
                    };
                    let (w, h) = (i.w as f32, i.h as f32);
                    let whole = (rw / w).min(rh / h);
                    let k = if mark_like.is_some() {
                        whole
                    } else {
                        (rw / w).max(rh / h).min(whole * 1.5)
                    };
                    let s = i.to((w * k) as usize, (h * k) as usize);
                    let place = [0, 60, 1024, 800];
                    lay(
                        &mut p,
                        place,
                        &s,
                        (1024 - s.w as i64) / 2,
                        (800 - s.h as i64) / 2,
                    );
                    p
                }
                ImageUse::Logo => {
                    let mut p = base.unwrap_or_else(|| {
                        let colors = i.cut_out().map_or(colors, |m| m.palette());
                        plain(&squares(
                            d.cloth.unwrap_or_else(|| cloth_for(&colors)),
                            &colors,
                        ))
                    });
                    mark(&mut p, &i);
                    p
                }
            }
        }
    };
    if let Some(l) = &d.logo {
        mark(&mut out, &*picture(&l.bytes)?);
    }
    Ok(out)
}
/// Cloth on which a mark with these colors shows well.
fn cloth_for(mark: &[C]) -> C {
    let Some(&first) = mark.first() else {
        return [200, 204, 212];
    };
    if bright(first) > 120. {
        // light mark: a dark cloth, from the mark's own dark color if it has one
        return mark
            .iter()
            .copied()
            .filter(|&c| bright(c) < 80. && apart(c, first) > 200)
            .map(|c| blend(c, [20, 28, 52], 0.25))
            .next()
            .unwrap_or([26, 34, 62]);
    }
    [244, 244, 240]
}
