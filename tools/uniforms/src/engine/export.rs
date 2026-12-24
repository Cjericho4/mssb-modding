//! Finished folders: a Rio texture pack, and pictures for League Desk.
use super::art::Image;
use super::body::regions;
use super::design::Design;
use super::flat::Flat;
use super::game::{Game, Picture, Report};
use super::plan::Sheet;
use super::read::Tex;
use super::shirt::Actor;
use super::spec::ROWS;
use super::{Result, bad};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub fn png(w: usize, h: usize, rgba: &[u8]) -> Result<Vec<u8>> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::{ExtendedColorType, ImageEncoder};
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Default, FilterType::Adaptive)
        .write_image(rgba, w as u32, h as u32, ExtendedColorType::Rgba8)
        .map_err(|e| bad(e.to_string()))?;
    Ok(out)
}
/// Do something for all 54 characters on four threads. Stops at the first problem.
pub fn everyone<T: Send>(f: impl Fn(usize) -> Result<T> + Sync) -> Result<Vec<T>> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let id = next.fetch_add(1, Ordering::Relaxed);
                    if id >= 54 {
                        break;
                    }
                    let r = f(id);
                    if r.is_err() {
                        next.store(54, Ordering::Relaxed);
                    }
                    if let Ok(mut d) = done.lock() {
                        d.push((id, r));
                    }
                }
            });
        }
    });
    let mut list = done
        .into_inner()
        .map_err(|_| bad("The engine stopped after an error. Please start the app again."))?;
    list.sort_by_key(|v| v.0);
    let list: Vec<T> = list.into_iter().map(|v| v.1).collect::<Result<_>>()?;
    if list.len() == 54 {
        Ok(list)
    } else {
        Err(bad(
            "Not every character could be painted. Nothing was saved.",
        ))
    }
}
fn write(folder: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    std::fs::write(folder.join(name), bytes)
        .map_err(|e| mssb_clone_core::Error::from(e).at_path(&folder.join(name)))
}
fn create(folder: &Path) -> Result<()> {
    std::fs::create_dir(folder).map_err(|e| mssb_clone_core::Error::from(e).at_path(folder))
}
/// Same picture to the eye: only folds and shadows differ a little.
fn alike(a: &[u8], b: &[u8]) -> Result<bool> {
    let (a, b) = (Image::read(a)?, Image::read(b)?);
    let off =
        a.px.iter()
            .zip(&b.px)
            .map(|(x, y)| x.abs_diff(*y) as u64)
            .sum::<u64>();
    Ok(a.px.len() == b.px.len() && off <= 4 * a.px.len() as u64)
}

pub fn rio_pack(g: &Game, d: &Design, out: &Path) -> Result<Report> {
    create(out)?;
    let list = everyone(|id| {
        let mut mine: Vec<(String, Vec<u8>)> = vec![];
        for p in g.paint(id, d)?.pictures {
            if !mine.iter().any(|m| m.0 == p.name) {
                mine.push((p.name, png(p.width as usize, p.height as usize, &p.rgba)?));
            }
        }
        Ok(mine)
    })?;
    // some characters share a picture in the game: the first one's version is used
    let mut taken: BTreeMap<String, (usize, Vec<u8>)> = BTreeMap::new();
    let mut notes = vec![];
    for (id, mine) in list.into_iter().enumerate() {
        let mut said = vec![];
        for (name, data) in mine {
            let Some((owner, first)) = taken.get(&name) else {
                taken.insert(name, (id, data));
                continue;
            };
            if *first != data && !said.contains(owner) && !alike(first, &data)? {
                said.push(*owner);
                let a = g.actor(id)?;
                let place = [(false, &a.near), (true, &a.far)]
                    .into_iter()
                    .find_map(|(far, m)| {
                        Some((far, m.pics.iter().find(|t| t.name == name)?.index))
                    });
                let part = place.map_or(String::new(), |(far, i)| parts(&a, far, i));
                notes.push(format!(
                    "{} and {} share one picture in the game ({part}), so there {} looks like {}.",
                    ROWS[id].name, ROWS[*owner].name, ROWS[id].name, ROWS[*owner].name
                ));
            }
        }
    }
    for (name, (_, data)) in &taken {
        write(out, &format!("{name}.png"), data)?;
    }
    let name = if d.name.trim().is_empty() {
        "Uniforms"
    } else {
        d.name.trim()
    };
    let about = serde_json::json!({"name": name, "game": "baseball", "category": "character"});
    write(out, "pack.json", format!("{about:#}\n").as_bytes())?;
    let files = taken.len();
    Ok(Report {
        folder: out.into(),
        files,
        characters: 54,
        notes,
    })
}

/// Smaller by a whole number.
fn reduce(w: usize, h: usize, px: &[u8], k: usize) -> Vec<u8> {
    let (nw, nh) = (w / k, h / k);
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        for x in 0..nw {
            let mut s = [0u32; 4];
            for q in 0..k * k {
                let o = ((y * k + q / k) * w + x * k + q % k) * 4;
                let a = px[o + 3] as u32;
                (0..3).for_each(|c| s[c] += px[o + c] as u32 * a);
                s[3] += a;
            }
            out.extend((0..3).map(|c| (s[c] / s[3].max(1)) as u8));
            out.push((s[3] / (k * k) as u32) as u8);
        }
    }
    out
}
/// Is there paint that shows on the original? League Desk refuses a layer without any.
fn shows(p: &Picture, under: &[&Tex]) -> bool {
    let (w, h) = (p.width as usize, p.height as usize);
    under.iter().all(|t| {
        p.rgba
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, c)| {
                let o = &t.rgba[((i / w * t.h / h) * t.w + i % w * t.w / w) * 4..][..4];
                c[3] >= 64 && o[3] >= 128 && (0..3).any(|k| c[k].abs_diff(o[k]) > 8)
            })
            .take(16)
            .count()
            >= 16
    })
}
/// `overlay`: only the artist's own colors on a transparent layer, without anything from the game.
///
/// League Desk paints the far model from the same file, so it takes only near pictures that the far model has too, and one other picture
/// stops its whole build. Those are left out here, by its own rule, and named.
pub fn league(g: &Game, d: &Design, out: &Path, overlay: bool) -> Result<Report> {
    create(out)?;
    let list = everyone(|id| {
        let a = g.actor(id)?;
        let far = g.far_copies(id)?;
        let pictures: Vec<Picture> = if overlay {
            g.overlays(id, d)?
        } else {
            g.paint(id, d)?
                .pictures
                .into_iter()
                .filter(|p| !p.far)
                .collect()
        };
        let (mut files, mut left) = (0, vec![]);
        let folder = out.join(ROWS[id].name.replace('.', ""));
        for p in &pictures {
            let t = a
                .near
                .pic(p.texture)
                .ok_or_else(|| bad("A picture is missing."))?;
            let copies: Vec<&Tex> = far
                .iter()
                .filter(|(near, _)| *near == t.index)
                .filter_map(|(_, far)| a.far.pic(*far))
                .collect();
            if copies.is_empty() {
                let part = parts(&a, false, t.index);
                if !part.is_empty() && !left.contains(&part) {
                    left.push(part);
                }
                continue;
            }
            if overlay && !shows(p, &[&[t], copies.as_slice()].concat()) {
                continue;
            }
            let (mut w, mut h) = (p.width as usize, p.height as usize);
            let k = w / t.w;
            let small;
            // League Desk takes up to 16 times the original size
            let px = if k > 16 {
                small = reduce(w, h, &p.rgba, k / 16);
                (w, h) = (w / (k / 16), h / (k / 16));
                &small
            } else {
                &p.rgba
            };
            if files == 0 {
                create(&folder)?;
            }
            write(
                &folder,
                &format!("t{:02}_{}x{}.png", t.index, t.w, t.h),
                &png(w, h, px)?,
            )?;
            files += 1;
        }
        Ok((files, left))
    })?;
    let mut notes = vec![if overlay {
        "Original overlay: only your own colors, without the game's folds and shadows. In League Desk add these with \"Original overlay\". They may be shared.".to_string()
    } else {
        "Private replacement: complete pictures with the game's folds and shadows. In League Desk add these with \"Private replacement\". They contain game pictures, so do not pass them on.".to_string()
    }];
    let names = |all: bool| -> Vec<String> {
        let left = list.iter().enumerate();
        left.filter(|(_, (files, left))| !left.is_empty() && (*files == 0) == all)
            .map(|(id, (_, left))| match all {
                true => ROWS[id].name.clone(),
                false => format!("{} ({})", ROWS[id].name, left.join("; ")),
            })
            .collect()
    };
    let (whole, some) = (names(true), names(false));
    if !whole.is_empty() {
        notes.push(format!(
            "League Desk cannot dress these characters yet, because the game draws them differently close up and far away. They stay as in the game: {}. A pack for Project Rio does dress them.",
            whole.join(", ")
        ));
    }
    if !some.is_empty() {
        notes.push(format!(
            "For the same reason League Desk leaves out these parts: {}.",
            some.join(", ")
        ));
    }
    Ok(Report {
        folder: out.into(),
        files: list.iter().map(|l| l.0).sum(),
        characters: list.iter().filter(|l| l.0 > 0).count(),
        notes,
    })
}
/// The paint of one sheet alone, flat and transparent.
pub fn overlay(s: &Sheet, f: &Flat, logo: bool) -> Vec<u8> {
    let mut out = vec![[0f32; 4]; s.w * s.h];
    s.each(f, logo, |i, c, _, a| {
        let o = &mut out[i];
        (0..3).for_each(|k| o[k] = o[k] * (1. - a) + c[k] * a);
        o[3] = o[3] * (1. - a) + a;
    });
    for [to, from] in &s.bleed {
        out[*to as usize] = out[*from as usize];
    }
    out.iter()
        .flat_map(|p| {
            [p[0], p[1], p[2]]
                .map(|v| (v / p[3].max(1e-3) + 0.5) as u8)
                .into_iter()
                .chain([(p[3] * 255. + 0.5) as u8])
        })
        .collect()
}

/// Body parts that show a picture, in plain words.
pub fn parts(a: &Actor, far: bool, i: usize) -> String {
    let m = a.model(far);
    let r = regions(m);
    let mut n = [0usize; 10];
    m.tri
        .iter()
        .zip(&m.tex)
        .filter(|(_, t)| **t == Some(i))
        .for_each(|(t, _)| t.iter().for_each(|&v| n[r[v].0 as usize] += 1));
    let all: usize = n.iter().sum();
    let names = [
        "head", "body", "sleeves", "sleeves", "hands", "hands", "legs", "legs", "shoes", "tail",
    ];
    let mut out: Vec<&str> = vec![];
    for (k, name) in names.iter().enumerate() {
        if n[k] * 12 > all && !out.contains(name) {
            out.push(name);
        }
    }
    out.join(", ")
}
