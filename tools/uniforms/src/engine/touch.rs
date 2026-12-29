//! Touching up one character: a file with all of its pictures side by side to paint on, and the way back. Only what the artist changed is
//! kept, so a saved design never holds a picture of the game.
use super::art::Image;
use super::cover::Cover;
use super::design::{Design, Enlarge, TouchUp};
use super::export::{everyone, parts, png};
use super::game::{Game, Picture, Shared};
use super::img::{Filter, blur, luma, resize};
use super::read::Tex;
use super::shirt::{Actor, stock};
use super::spec::ROWS;
use super::template::{fill, text};
use super::{Result, archive, bad, layers, psd};
use std::collections::HashMap;
use std::sync::Arc;

const FRAME: [u8; 4] = [38, 43, 54, 255];
const INK: [u8; 3] = [236, 240, 246];
const SOFT: [u8; 3] = [158, 168, 184];
const GOLD: [u8; 3] = [255, 214, 64];
/// How often a spot of the picture shows on the character.
const CLASSES: [([u8; 3], &str); 5] = [
    ([0, 158, 115], "shows once"),
    ([0, 114, 220], "mirrored: shows on both sides"),
    ([240, 150, 0], "shows 2 or 3 times"),
    (
        [214, 39, 60],
        "shows 4 times or more: a dot becomes polka dots",
    ),
    ([90, 94, 104], "not on the body"),
];
struct Place {
    texture: usize,
    far: bool,
    name: String,
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}
/// Always the same for one character, whatever the design.
fn scale(t: &Tex) -> usize {
    match t.w.max(t.h) {
        256.. => 4,
        64.. => 8,
        32.. => 16,
        16.. => 32,
        _ => 64,
    }
}
/// The near picture that a far one was made from: the same drawing, a little different or smaller. Paint on the near one goes on both.
pub(super) fn source_of(a: &Actor, far: &Tex) -> Option<usize> {
    if a.near.pics.iter().any(|n| n.name == far.name) {
        return None;
    }
    let off = |n: &Tex| {
        let f = resize::<4>(&far.rgba, far.w, far.h, n.w, n.h, Filter::Bilinear);
        f.iter()
            .zip(&n.rgba)
            .map(|(x, y)| x.abs_diff(*y) as u64)
            .sum::<u64>() as f32
            / f.len() as f32
    };
    a.near
        .pics
        .iter()
        .filter(|n| {
            n.w * far.h == n.h * far.w && n.w >= far.w && a.near.tex.contains(&Some(n.index))
        })
        .map(|n| (off(n), n.index))
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .filter(|b| b.0 < 12.)
        .map(|b| b.1)
}
/// `held`: also the pictures that the standing model does not show, such as the bat and the glove. Files from before 24 December lack them.
fn layout(a: &Actor, held: bool) -> (usize, usize, Vec<Place>) {
    let mut list: Vec<(bool, &Tex, usize)> = vec![];
    for (far, m) in [(false, &a.near), (true, &a.far)] {
        for t in &m.pics {
            if (held && !far || m.tex.contains(&Some(t.index)))
                && !list.iter().any(|(_, o, _)| o.name == t.name)
                && !(far && source_of(a, t).is_some())
            {
                list.push((far, t, scale(t)));
            }
        }
    }
    // near before far, large before small
    let worn = |far: bool, i: usize| a.model(far).tex.contains(&Some(i));
    list.sort_by_key(|(far, t, k)| {
        let last = !worn(*far, t.index);
        (last, *far, std::cmp::Reverse(t.h * k), t.index)
    });
    const GAP: usize = 60;
    // beside every picture there is room for its map
    let side = |w: usize| w / 2 + 24;
    let width = list
        .iter()
        .map(|(_, t, k)| t.w * k + side(t.w * k) + 2 * GAP)
        .max()
        .unwrap_or(0)
        .max(3400);
    let (mut x, mut y, mut row) = (GAP, 330, 0);
    let mut out = vec![];
    for (far, t, k) in list {
        let (w, h) = (t.w * k, t.h * k);
        if x + w + side(w) + GAP > width {
            (x, y, row) = (GAP, y + row + 110, 0);
        }
        out.push(Place {
            texture: t.index,
            far,
            name: t.name.clone(),
            x,
            y,
            w,
            h,
        });
        x += w + side(w) + GAP;
        row = row.max(h);
    }
    (width, y + row + GAP, out)
}
/// A small map of a picture in the colors of `CLASSES`.
fn map(a: &Actor, far: bool, t: &Tex, w: usize, h: usize) -> Vec<u8> {
    let mut c = Cover::new(w, h);
    c.add(a.model(far), t, a.height, 1., |_| true);
    let (cx, near) = (a.body.cx as f32, 0.05 * a.height as f32);
    (0..w * h)
        .flat_map(|i| {
            let p = &c.p[i];
            let mirrored = c.n[i] == 2
                && (2. * cx - p[0][0] - p[1][0]).abs() < near
                && (p[0][1] - p[1][1]).abs() < near
                && (p[0][2] - p[1][2]).abs() < near;
            let k = match c.n[i] {
                0 => 4,
                1 => 0,
                _ if mirrored => 1,
                2 | 3 => 2,
                _ => 3,
            };
            let c = CLASSES[k].0;
            [c[0], c[1], c[2], 255]
        })
        .collect()
}
fn sized(p: &Picture, w: usize, h: usize) -> Image {
    Image {
        w: p.width as usize,
        h: p.height as usize,
        px: p.rgba.clone(),
    }
    .to(w, h)
}
/// The character as it is without touch-ups, on the canvas of the file.
fn base(
    g: &Game,
    id: usize,
    d: &Design,
    a: &Actor,
    w: usize,
    h: usize,
    places: &[Place],
) -> Result<Vec<u8>> {
    let mut plain = d.clone();
    if let Some(o) = plain.own.get_mut(&id) {
        o.touch_ups.retain(|t| t.on_original.is_some());
    }
    let painted = g.paint(id, &plain)?.pictures;
    let mut out = vec![0u8; w * h * 4];
    for p in places {
        let t = a
            .model(p.far)
            .pic(p.texture)
            .ok_or_else(|| bad("A picture is missing."))?;
        let px = match painted.iter().find(|q| q.name == p.name) {
            Some(q) => sized(q, p.w, p.h).px,
            None => stock(t, scale(t), false),
        };
        for r in 0..p.h {
            out[((p.y + r) * w + p.x) * 4..][..p.w * 4]
                .copy_from_slice(&px[r * p.w * 4..][..p.w * 4]);
        }
    }
    Ok(out)
}
pub fn files(g: &Game, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>> {
    let a = g.actor(id)?;
    let (w, h, places) = layout(&a, true);
    let under = base(g, id, d, &a, w, h, &places)?;
    // what was painted before goes on the paint layer again
    let mut paint = vec![0u8; w * h * 4];
    for t in d
        .own
        .get(&id)
        .map(|o| o.touch_ups.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|t| t.on_original.is_none())
    {
        let Some(name) = a.model(t.far).pic(t.texture).map(|t| &t.name) else {
            continue;
        };
        if let Some(p) = places.iter().find(|p| p.name == *name) {
            let i = Image::read(&t.png)?.to(p.w, p.h);
            for r in 0..p.h {
                paint[((p.y + r) * w + p.x) * 4..][..p.w * 4]
                    .copy_from_slice(&i.px[r * p.w * 4..][..p.w * 4]);
            }
        }
    }
    let mut f = vec![0u8; w * h * 4];
    fill(&mut f, w, [0, 0, w, h], FRAME);
    for p in &places {
        fill(
            &mut f,
            w,
            [p.x - 3, p.y - 3, p.w + 6, p.h + 6],
            [SOFT[0], SOFT[1], SOFT[2], 255],
        );
        fill(&mut f, w, [p.x, p.y, p.w, p.h], [0; 4]);
        let t = a
            .model(p.far)
            .pic(p.texture)
            .ok_or_else(|| bad("A picture is missing."))?;
        let worn = a.model(p.far).tex.contains(&Some(p.texture));
        let (mw, mh) = if worn { (p.w / 2, p.h / 2) } else { (0, 0) };
        let m = map(&a, p.far, t, mw, mh);
        for r in 0..mh {
            f[((p.y + r) * w + p.x + p.w + 16) * 4..][..mw * 4]
                .copy_from_slice(&m[r * mw * 4..][..mw * 4]);
        }
        let title = format!(
            "{}{}",
            parts(&a, p.far, p.texture),
            if p.far { " (seen from far away)" } else { "" }
        );
        text(
            &mut f,
            w,
            &title,
            p.x,
            p.y - 44,
            if p.w < 400 { 26 } else { 34 },
            INK,
            0,
        );
    }
    text(
        &mut f,
        w,
        &format!("TOUCH UP: {}", ROWS[id].name.to_uppercase()),
        60,
        30,
        58,
        GOLD,
        0,
    );
    text(
        &mut f,
        w,
        "Paint on the pictures, on the layer PAINT HERE. Save as PSD, KRA, ORA or PNG, and drop the file back into the app. Everything outside the pictures is ignored. Keep the size of the file.",
        60,
        100,
        32,
        INK,
        0,
    );
    text(
        &mut f,
        w,
        "This file holds pictures from your game. Keep it to yourself. Only your own paint goes into a saved design.",
        60,
        140,
        32,
        SOFT,
        0,
    );
    let mut x = 60;
    for (c, s) in CLASSES {
        fill(&mut f, w, [x, 200, 34, 34], [c[0], c[1], c[2], 255]);
        x += 48 + text(&mut f, w, s, x + 46, 202, 30, INK, 0) + 50;
    }
    let name = ROWS[id].name.replace('.', "");
    let layers = [
        psd::Layer {
            name: "Team design (locked)",
            rgba: &under,
            multiply: false,
            locked: true,
            color: 7,
        },
        psd::Layer {
            name: "PAINT HERE",
            rgba: &paint,
            multiply: false,
            locked: false,
            color: 5,
        },
        psd::Layer {
            name: "Frame and maps (locked)",
            rgba: &f,
            multiply: false,
            locked: true,
            color: 7,
        },
    ];
    let file = psd::write(w, h, &layers, &[]);
    let mut flat = under;
    for l in [&paint, &f] {
        for (o, p) in flat
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(l.as_chunks::<4>().0)
        {
            if p[3] > 0 {
                let k = p[3] as u32;
                (0..3)
                    .for_each(|c| o[c] = ((o[c] as u32 * (255 - k) + p[c] as u32 * k) / 255) as u8);
                o[3] = o[3].max(p[3]);
            }
        }
    }
    Ok(vec![
        (format!("{name} touch-up.psd"), file),
        (format!("{name} touch-up.png"), png(w, h, &flat)?),
    ])
}
pub fn read(g: &Game, id: usize, d: &Design, bytes: &[u8]) -> Result<Vec<TouchUp>> {
    let a = g.actor(id)?;
    if bytes.starts_with(&[0xFF, 0xD8]) || lossy_webp(bytes) {
        return Err(bad(
            "JPEG and small WebP files change every color a little, so the app cannot see what you painted. Please save a PSD or PNG.",
        ));
    }
    let i = Image::read(bytes)?;
    let (mut w, mut h, mut places) = layout(&a, true);
    if (i.w, i.h) != (w, h) {
        let old = layout(&a, false);
        if (i.w, i.h) == (old.0, old.1) {
            (w, h, places) = old;
        }
    }
    if (i.w, i.h) != (w, h) {
        let who = (0..54).find(|&o| {
            o != id
                && g.actor(o)
                    .is_ok_and(|a| layout(&a, true).0 == i.w && layout(&a, true).1 == i.h)
        });
        return Err(bad(match who {
            Some(o) if ROWS[o].name != ROWS[id].name => format!(
                "This looks like the file of another character, for example {}. This page is for {}.",
                ROWS[o].name, ROWS[id].name
            ),
            _ => format!(
                "This file is {} x {}. The touch-up file of {} is {w} x {h}: please undo any crop or resize.",
                i.w, i.h, ROWS[id].name
            ),
        }));
    }
    let under = base(g, id, d, &a, w, h, &places)?;
    // the artist's own layers, when they are simple enough to be read one by one: that keeps soft edges soft
    let own = layers::own(
        bytes,
        w,
        h,
        "Team design (locked)",
        "Frame and maps (locked)",
    );
    // layers that are more than plain paint: filters, masks or blend modes may have mixed the picture below into the paint
    let mixed = own.is_none() && (bytes.starts_with(b"8BPS") || archive::is(bytes));
    let mut out = vec![];
    for p in &places {
        let mut px = vec![0u8; p.w * p.h * 4];
        let mut any = 0usize;
        for y in 0..p.h {
            for x in 0..p.w {
                let (j, o) = ((p.y + y) * w + p.x + x, (y * p.w + x) * 4);
                let at = |of: &[u8]| [of[j * 4], of[j * 4 + 1], of[j * 4 + 2], of[j * 4 + 3]];
                let own = own.as_deref().map(at);
                if let Some(c) = painted(at(&under), at(&i.px), own) {
                    any += 1;
                    px[o..o + 4].copy_from_slice(&c);
                }
            }
        }
        if any > 8 {
            let below: Vec<u8> = (0..p.h)
                .flat_map(|y| &under[((p.y + y) * w + p.x) * 4..][..p.w * 4])
                .copied()
                .collect();
            out.push(TouchUp {
                texture: p.texture,
                far: p.far,
                unsure: mixed || follows(&px, &below, p.w, p.h),
                png: Arc::new(png(p.w, p.h, &px)?),
                ..TouchUp::default()
            });
        }
    }
    if out.is_empty() {
        return Err(bad(
            "There is no paint of yours in this file yet. If the design changed since you saved the file, save a new one first.",
        ));
    }
    // finished pictures stay below the new paint
    if let Some(o) = d.own.get(&id) {
        out.splice(
            0..0,
            o.touch_ups
                .iter()
                .filter(|t| t.on_original.is_some())
                .cloned(),
        );
    }
    Ok(out)
}
/// The artist's paint on one spot. `under`: our picture as it was, `seen`: the finished picture of the file, `own`: the artist's layers.
fn painted(under: [u8; 4], seen: [u8; 4], own: Option<[u8; 4]>) -> Option<[u8; 4]> {
    let changed = (0..3).any(|c| seen[c].abs_diff(under[c]) > 4);
    if under[3] < 128 || seen[3] == 0 || !changed {
        return None;
    }
    // GIMP and Krita do not know our locks. Whoever painted on our layer by mistake keeps the paint too.
    own.filter(|o| o[3] > 0).or(Some(seen))
}
/// WebP comes in two kinds. The usual one changes colors, as JPEG does.
fn lossy_webp(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"RIFF") || bytes.get(8..12) != Some(b"WEBP") {
        return false;
    }
    let mut at = 12;
    while let Some(head) = bytes.get(at..).and_then(|b| b.first_chunk::<8>()) {
        if head.starts_with(b"VP8 ") {
            return true;
        }
        let n = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        at = at.saturating_add(8).saturating_add(n.next_multiple_of(2));
    }
    false
}
/// Does the paint repeat the fine detail of the picture below it? Then it is that picture, made darker, tinted or blurred, and not new paint.
fn follows(paint: &[u8], below: &[u8], w: usize, h: usize) -> bool {
    let on: Vec<f32> = paint
        .iter()
        .skip(3)
        .step_by(4)
        .map(|a| (*a > 200) as u8 as f32)
        .collect();
    if on.iter().sum::<f32>() < 200. {
        return false;
    }
    // brightness against the average around it, looking only at painted spots
    let near = blur(&on, w, h, 6.);
    let detail = |px: &[u8]| -> Vec<f32> {
        let l: Vec<f32> = px
            .as_chunks::<4>()
            .0
            .iter()
            .zip(&on)
            .map(|(p, o)| luma([p[0], p[1], p[2]].map(f32::from)) * o)
            .collect();
        let around = blur(&l, w, h, 6.);
        (0..w * h)
            .map(|i| {
                if on[i] > 0. {
                    l[i] - around[i] / near[i].max(1e-3)
                } else {
                    0.
                }
            })
            .collect()
    };
    let (a, b) = (detail(paint), detail(below));
    let sum = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(x, y)| (x * y) as f64).sum::<f64>();
    let (aa, bb, n) = (sum(&a, &a), sum(&b, &b), on.iter().sum::<f32>() as f64);
    // flat paint, or nothing to see below: no way to tell, and nothing to give away
    aa > 0.5 * n && bb > 0.5 * n && sum(&a, &b) > 0.5 * (aa * bb).sqrt()
}
/// Put the artist's paint on the finished pictures. Every picture with the same bytes in the game gets it. Finished pictures come first, so
/// that later paint lies on them. `alone`: the pictures hold only paint on a transparent layer, nothing from the game.
pub fn apply(a: &Actor, list: &[TouchUp], pictures: &mut Vec<Picture>, alone: bool) -> Result<()> {
    let (whole, dabs): (Vec<&TouchUp>, Vec<&TouchUp>) =
        list.iter().partition(|t| t.on_original.is_some());
    // position of a picture, made from the game's own one when nobody painted it yet
    let place = |pictures: &mut Vec<Picture>, o: &Tex, far: bool| -> usize {
        let at = pictures
            .iter()
            .position(|p| p.texture == o.index && p.far == far);
        at.unwrap_or_else(|| {
            let k = scale(o);
            let rgba = if alone {
                vec![0; o.w * k * o.h * k * 4]
            } else {
                stock(o, k, false)
            };
            pictures.push(picture(o, far, o.w * k, o.h * k, rgba));
            pictures.len() - 1
        })
    };
    for t in whole.into_iter().chain(dabs) {
        let Some(tex) = a.model(t.far).pic(t.texture) else {
            continue;
        };
        let art = Image::read(&t.png)?;
        for (far, m) in [(false, &a.near), (true, &a.far)] {
            for o in m.pics.iter().filter(|o| o.name == tex.name) {
                if let Some(how) = t.on_original {
                    let mut px = if alone {
                        vec![0; art.px.len()]
                    } else {
                        enlarged(o, art.w, art.h, how)
                    };
                    cover_with(&mut px, &art.px, alone);
                    pictures.retain(|q| (q.texture, q.far) != (o.index, far));
                    pictures.push(picture(o, far, art.w, art.h, px));
                    continue;
                }
                let at = place(pictures, o, far);
                let p = &mut pictures[at];
                let art = art.to(p.width as usize, p.height as usize);
                cover_with(&mut p.rgba, &art.px, alone);
            }
        }
    }
    // the far model's version of a painted near picture, unless it has paint of its own
    for o in &a.far.pics {
        if list
            .iter()
            .any(|t| t.far && a.far.pic(t.texture).is_some_and(|x| x.name == o.name))
        {
            continue;
        }
        let Some(from) = source_of(a, o).and_then(|i| a.near.pic(i)) else {
            continue;
        };
        for t in list.iter().filter(|t| {
            !t.far
                && t.on_original.is_none()
                && a.near.pic(t.texture).is_some_and(|x| x.name == from.name)
        }) {
            let at = place(pictures, o, true);
            let p = &mut pictures[at];
            let art = Image::read(&t.png)?.to(p.width as usize, p.height as usize);
            cover_with(&mut p.rgba, &art.px, alone);
        }
    }
    Ok(())
}
fn picture(o: &Tex, far: bool, w: usize, h: usize, rgba: Vec<u8>) -> Picture {
    Picture {
        texture: o.index,
        far,
        name: o.name.clone(),
        width: w as u32,
        height: h as u32,
        rgba,
    }
}
/// The game's own picture at another size, made in one of the usual ways. Holes stay hard.
fn enlarged(t: &Tex, w: usize, h: usize, how: Enlarge) -> Vec<u8> {
    let near = |x: usize, y: usize| (y * t.h / h * t.w + x * t.w / w) * 4;
    let mut px = match how {
        Enlarge::Blocks => (0..w * h)
            .flat_map(|i| t.rgba[near(i % w, i / w)..][..4].to_vec())
            .collect(),
        Enlarge::Smooth => resize::<4>(&t.rgba, t.w, t.h, w, h, Filter::Bilinear),
        Enlarge::Sharp => resize::<4>(&t.rgba, t.w, t.h, w, h, Filter::Bicubic),
        Enlarge::Sharper => resize::<4>(&t.rgba, t.w, t.h, w, h, Filter::Lanczos),
    };
    (0..w * h).for_each(|i| px[i * 4 + 3] = t.rgba[near(i % w, i / w) + 3]);
    px
}
/// `grow`: the picture below may be transparent and becomes solid where there is paint.
pub fn cover_with(on: &mut [u8], paint: &[u8], grow: bool) {
    for (o, p) in on
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(paint.as_chunks::<4>().0)
    {
        if p[3] == 0 {
            continue;
        }
        let (a, b) = (
            p[3] as f32 / 255.,
            if grow { o[3] as f32 / 255. } else { 1. },
        );
        let all = a + b * (1. - a);
        (0..3).for_each(|c| {
            o[c] = ((p[c] as f32 * a + o[c] as f32 * b * (1. - a)) / all + 0.5) as u8
        });
        if grow {
            o[3] = (all * 255. + 0.5) as u8;
        }
    }
}

/// Which characters use a picture: name -> (character, far, picture), one entry for each character.
pub type Names = HashMap<String, Vec<(usize, bool, usize)>>;
pub fn names(g: &Game) -> Result<Names> {
    let mut out = Names::new();
    for (id, a) in everyone(|id| g.actor(id))?.iter().enumerate() {
        for (far, m) in [(false, &a.near), (true, &a.far)] {
            for t in &m.pics {
                let list = out.entry(t.name.clone()).or_default();
                if !list.iter().any(|l| l.0 == id) {
                    list.push((id, far, t.index));
                }
                // with the code a picture belongs to one character only
                if let Some(own) = &t.own_name {
                    out.entry(own.clone())
                        .or_insert_with(|| vec![(id, far, t.index)]);
                }
            }
        }
    }
    Ok(out)
}
/// Everybody else with this picture, or with the far version that takes its paint.
pub fn share(g: &Game, id: usize, t: &TouchUp) -> Result<Vec<(usize, TouchUp)>> {
    let a = g.actor(id)?;
    let Some(pic) = a.model(t.far).pic(t.texture) else {
        return Ok(vec![]);
    };
    let mut reach = vec![&pic.name];
    if !t.far && t.on_original.is_none() {
        let far = a.far.pics.iter();
        reach.extend(
            far.filter(|o| source_of(&a, o) == Some(t.texture))
                .map(|o| &o.name),
        );
    }
    let mut out: Vec<(usize, TouchUp)> = vec![];
    for name in reach {
        for &(other, far, texture) in g.names()?.get(name).map_or(&[][..], Vec::as_slice) {
            if other != id && !out.iter().any(|o| o.0 == other) {
                let copy = TouchUp {
                    texture,
                    far,
                    ..t.clone()
                };
                out.push((other, copy));
            }
        }
    }
    Ok(out)
}
pub fn shared(g: &Game, d: &Design) -> Result<Vec<Shared>> {
    let mut out = vec![];
    for (&id, o) in &d.own {
        for t in &o.touch_ups {
            let others: Vec<usize> = share(g, id, t)?
                .into_iter()
                .filter(|(other, want)| {
                    !d.own.get(other).is_some_and(|o| {
                        o.touch_ups.iter().any(|have| {
                            let name = |t: &TouchUp| {
                                let a = g.actor(*other).ok()?;
                                Some(a.model(t.far).pic(t.texture)?.name.clone())
                            };
                            have.png == want.png && name(have) == name(want)
                        })
                    })
                })
                .map(|v| v.0)
                .collect();
            if !others.is_empty() {
                out.push(Shared {
                    id,
                    texture: t.texture,
                    far: t.far,
                    part: parts(&*g.actor(id)?, t.far, t.texture),
                    others,
                });
            }
        }
    }
    Ok(out)
}
/// A finished picture with a Rio name.
pub fn read_named(
    g: &Game,
    names: &Names,
    name: &str,
    bytes: &[u8],
) -> Result<Vec<(usize, TouchUp)>> {
    let file = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .to_lowercase();
    let stem = file.rsplit_once('.').map_or(file.as_str(), |s| s.0);
    if !stem.starts_with("tex1_") {
        return Err(bad(
            "This file does not have a Rio picture name. Those begin with tex1_.",
        ));
    }
    if stem.contains("_mip") {
        return Ok(vec![]);
    }
    let stem = stem.trim_end_matches("_arb");
    let Some(list) = names.get(stem) else {
        return match g.tagged(stem)? {
            Some(who) => Err(bad(format!(
                "This picture of {} is from a tagged league pack. Such names are only right for one place in one lineup. Please drop in the same picture from the pack without tags.",
                ROWS[who].name
            ))),
            None => Ok(vec![]),
        };
    };
    let i = Image::read(bytes)?;
    let (id, far, index) = list[0];
    let a = g.actor(id)?;
    let t = a
        .model(far)
        .pic(index)
        .ok_or_else(|| bad("A picture is missing."))?;
    if i.w * t.h != i.h * t.w {
        return Err(bad(format!(
            "{file} is {} x {}, but the game's picture is {} x {}. The shape must stay the same.",
            i.w, i.h, t.w, t.h
        )));
    }
    // more than 2048 pixels is never seen in the game and makes a design very large
    let k = (i.w.max(i.h) as f32 / 2048.).max(1.);
    let mut i = i.to((i.w as f32 / k) as usize, (i.h as f32 / k) as usize);
    // keep only what differs from the game's own picture, enlarged in the way that fits best
    let same = |px: &[u8]| -> Vec<bool> {
        i.px.as_chunks::<4>()
            .0
            .iter()
            .zip(px.as_chunks::<4>().0)
            .map(|(a, b)| b[3] < 128 || (0..3).all(|c| a[c].abs_diff(b[c]) <= 10))
            .collect()
    };
    let solid = |px: &[u8]| px.iter().skip(3).step_by(4).filter(|a| **a >= 128).count();
    let (mut best, mut count, mut how, mut all) = (vec![], 0, Enlarge::Sharp, 1);
    for e in [
        Enlarge::Sharp,
        Enlarge::Smooth,
        Enlarge::Sharper,
        Enlarge::Blocks,
    ] {
        let px = enlarged(t, i.w, i.h, e);
        let s = same(&px);
        let n = s.iter().filter(|v| **v).count();
        if best.is_empty() || n > count {
            (best, count, how, all) = (s, n, e, solid(&px));
        }
    }
    let clear = i.w * i.h - all;
    // almost nothing fits: painted from edge to edge, or enlarged in some other way
    let unsure = (count - clear.min(count)) * 100 < all * 5;
    for (p, s) in i.px.as_chunks_mut::<4>().0.iter_mut().zip(best) {
        *p = if s { [0; 4] } else { [p[0], p[1], p[2], 255] };
    }
    let png = Arc::new(png(i.w, i.h, &i.px)?);
    Ok(list
        .iter()
        .map(|&(id, far, texture)| {
            (
                id,
                TouchUp {
                    texture,
                    far,
                    on_original: Some(how),
                    unsure,
                    png: png.clone(),
                },
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::{follows, lossy_webp, painted};
    /// A picture of 64 x 64 from a brightness for each spot; `None` is not painted.
    fn picture(f: impl Fn(usize, usize) -> Option<f32>) -> Vec<u8> {
        (0..64 * 64)
            .flat_map(|i| {
                f(i % 64, i / 64)
                    .map_or([0; 4], |v| [v as u8, (v * 0.8) as u8, (v * 0.6) as u8, 255])
            })
            .collect()
    }
    #[test]
    fn a_filter_is_told_from_new_paint() {
        let old = |x: usize, y: usize| 120. + 60. * ((x as f32 / 5.).sin() * (y as f32 / 7.).cos());
        let below = picture(|x, y| Some(old(x, y)));
        let part = |x: usize| (10..50).contains(&x);
        let check = |f: &dyn Fn(usize, usize) -> f32| {
            follows(&picture(|x, y| part(x).then(|| f(x, y))), &below, 64, 64)
        };
        assert!(check(&|x, y| old(x, y) * 0.6)); // darker
        assert!(check(&|x, y| old(x, y) * 0.5 + 90.)); // half-transparent color over it
        assert!(!check(&|_, _| 200.)); // flat paint
        assert!(!check(&|x, y| if (x / 4 + y / 4) % 2 == 0 {
            220.
        } else {
            60.
        })); // a new pattern
    }

    #[test]
    fn paint_is_kept_from_whichever_layer_it_is_on() {
        let (under, red) = ([10, 20, 30, 255], [200, 0, 0, 255]);
        assert_eq!(painted(under, under, None), None);
        assert_eq!(painted(under, [12, 20, 30, 255], None), None);
        // one flat picture
        assert_eq!(painted(under, red, None), Some(red));
        // soft paint on the layer for it
        let soft = [255, 0, 0, 90];
        assert_eq!(painted(under, [99, 9, 19, 255], Some(soft)), Some(soft));
        // on our own layer by mistake
        assert_eq!(painted(under, red, Some([0; 4])), Some(red));
        // our layer was switched off
        assert_eq!(painted(under, [0; 4], Some([0; 4])), None);
        // not a part of the picture
        assert_eq!(painted([0; 4], red, Some(red)), None);
    }
    #[test]
    fn webp_that_changes_colors_is_known() {
        let file = |parts: &[(&[u8; 4], usize)]| {
            let mut v = b"RIFF\0\0\0\0WEBP".to_vec();
            for (name, n) in parts {
                v.extend(*name);
                v.extend((*n as u32).to_le_bytes());
                v.resize(v.len() + n.next_multiple_of(2), 0);
            }
            v
        };
        assert!(lossy_webp(&file(&[(b"VP8 ", 9)])));
        assert!(lossy_webp(&file(&[
            (b"VP8X", 10),
            (b"ALPH", 3),
            (b"VP8 ", 9)
        ])));
        assert!(!lossy_webp(&file(&[(b"VP8X", 10), (b"VP8L", 9)])));
        assert!(!lossy_webp(b"RIFF") && !lossy_webp(b"\x89PNG"));
    }
}
