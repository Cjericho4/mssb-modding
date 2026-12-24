//! Finished folders: a Rio texture pack, and pictures for League Desk.
use super::apart::CODE;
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
use std::collections::{BTreeMap, BTreeSet};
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

/// The finished pictures of one character: (name in the game, name with the code, PNG).
type Named = (String, Option<String>, Vec<u8>);
fn finished(g: &Game, d: &Design) -> Result<Vec<Vec<Named>>> {
    everyone(|id| {
        let a = g.actor(id)?;
        let mut mine: Vec<Named> = vec![];
        for p in g.paint(id, d)?.pictures {
            let own = a
                .model(p.far)
                .pic(p.texture)
                .and_then(|t| t.own_name.clone());
            if !mine.iter().any(|m| m.0 == p.name && m.1 == own) {
                let data = png(p.width as usize, p.height as usize, &p.rgba)?;
                mine.push((p.name, own, data));
            }
        }
        Ok(mine)
    })
}
fn about(out: &Path, d: &Design) -> Result<()> {
    let name = if d.name.trim().is_empty() {
        "Uniforms"
    } else {
        d.name.trim()
    };
    let about = serde_json::json!({"name": name, "game": "baseball", "category": "character"});
    write(out, "pack.json", format!("{about:#}\n").as_bytes())
}
/// One picture for each name of the game. Characters that share a picture get the version of the first one.
pub fn rio_pack(g: &Game, d: &Design, out: &Path) -> Result<Report> {
    create(out)?;
    let mut taken: BTreeMap<String, (usize, Vec<u8>)> = BTreeMap::new();
    let mut notes = vec![];
    for (id, mine) in finished(g, d)?.into_iter().enumerate() {
        let mut said = vec![];
        for (name, _, data) in mine {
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
    about(out, d)?;
    Ok(Report {
        folder: out.into(),
        files: taken.len(),
        characters: 54,
        notes,
    })
}
/// Name of the code file in a pack where every character is on its own.
pub const CODE_FILE: &str = "Code for Rio.txt";
/// Every character on its own: shared pictures are there once for each character, under the names that the code makes, and once under the
/// game's name for somebody who forgot the code. That one is left as the uniform has it when only some of the characters were touched up.
pub fn rio_pack_apart(g: &Game, d: &Design, out: &Path) -> Result<Report> {
    create(out)?;
    let list = finished(g, d)?;
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut shared: BTreeMap<String, Vec<(usize, Vec<u8>)>> = BTreeMap::new();
    for (id, mine) in list.into_iter().enumerate() {
        for (name, own, data) in mine {
            let Some(own) = own else {
                files.insert(name, data);
                continue;
            };
            shared.entry(name).or_default().push((id, data.clone()));
            files.insert(own, data);
        }
    }
    // without the code: what all of them wear, or the uniform without any touch-up
    let names = g.names()?;
    let mut plain = d.clone();
    plain.own.values_mut().for_each(|o| o.touch_ups.clear());
    let mut fallback: Option<BTreeMap<String, Vec<u8>>> = None;
    for (name, looks) in shared {
        let all = names.get(&name).map_or(0, Vec::len);
        let mut same = looks.iter().map(|l| l.0).collect::<BTreeSet<_>>().len() == all;
        for (_, data) in &looks[1..] {
            same = same && (*data == looks[0].1 || alike(&looks[0].1, data)?);
        }
        if same || d.own.values().all(|o| o.touch_ups.is_empty()) {
            files.entry(name).or_insert_with(|| looks[0].1.clone());
            continue;
        }
        if fallback.is_none() {
            let list = finished(g, &plain)?.into_iter().flatten();
            fallback = Some(list.rev().map(|(name, _, data)| (name, data)).collect());
        }
        if let Some(data) = fallback.as_ref().and_then(|f| f.get(&name)) {
            files.entry(name).or_insert_with(|| data.clone());
        }
    }
    for (name, data) in &files {
        write(out, &format!("{name}.png"), data)?;
    }
    write(out, CODE_FILE, CODE.replace('\n', "\r\n").as_bytes())?;
    about(out, d)?;
    Ok(Report {
        folder: out.into(),
        files: files.len(),
        characters: 54,
        notes: vec![format!(
            "In this pack every character is on its own. It needs the code in \"{CODE_FILE}\", switched on in Rio on every computer in the game. Without the code everybody still wears the uniform, but touch-ups of shared pictures are missing."
        )],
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
/// League Desk's versions so far build the far model from the near files only and refuse any other name. Set this to true when the version
/// that takes `far_tNN_WxH.png` is out: then all 54 characters get their files.
pub const DESK_TAKES_FAR: bool = false;
/// `overlay`: only the artist's own colors on a transparent layer, without anything from the game.
///
/// League Desk paints the far model from the near file when the far picture is a copy of the near one. `with_far`: the other far pictures get
/// files of their own, `far_tNN_WxH.png` with the number and size of the far model. Without it, near pictures that have no far copy are left
/// out, because one of them stops Desk's whole build, and the characters are named.
pub fn league(g: &Game, d: &Design, out: &Path, overlay: bool, with_far: bool) -> Result<Report> {
    create(out)?;
    let list = everyone(|id| {
        let a = g.actor(id)?;
        let copies = g.far_copies(id)?;
        let pictures: Vec<Picture> = if overlay {
            g.overlays(id, d)?
        } else {
            g.paint(id, d)?.pictures
        };
        let good = |p: &Picture, under: &[&Tex]| !overlay || shows(p, under);
        // near pictures that Desk can put on the far model by itself
        let mut take: Vec<&Picture> = vec![];
        let mut single: Vec<&Picture> = vec![];
        for p in pictures.iter().filter(|p| !p.far) {
            let t = a
                .near
                .pic(p.texture)
                .ok_or_else(|| bad("A picture is missing."))?;
            let mut under: Vec<&Tex> = copies
                .iter()
                .filter(|(near, _)| *near == t.index)
                .filter_map(|(_, far)| a.far.pic(*far))
                .collect();
            if under.is_empty() {
                single.push(p);
                continue;
            }
            under.push(t);
            if good(p, &under) {
                take.push(p);
            }
        }
        let mut left = vec![];
        if with_far {
            // far pictures that are not such a copy
            let mut own: Vec<&Picture> = vec![];
            for p in pictures.iter().filter(|p| p.far) {
                let copied = copies
                    .iter()
                    .any(|(n, f)| *f == p.texture && take.iter().any(|t| t.texture == *n));
                let t = a.far.pic(p.texture);
                if !copied && t.is_some_and(|t| good(p, &[t])) {
                    own.push(p);
                }
            }
            // near and far are cut up differently, so one far file belongs to several near ones. Desk wants at least one with them.
            for p in single {
                let t = a.near.pic(p.texture);
                if !t.is_some_and(|t| good(p, &[t])) {
                    continue;
                }
                if own.is_empty() {
                    left.push(parts(&a, false, p.texture));
                } else {
                    take.push(p);
                }
            }
            take.extend(own);
        } else {
            left.extend(single.iter().map(|p| parts(&a, false, p.texture)));
        }
        left.dedup();
        let folder = out.join(ROWS[id].name.replace('.', ""));
        if !take.is_empty() {
            create(&folder)?;
        }
        for p in &take {
            let t = a
                .model(p.far)
                .pic(p.texture)
                .ok_or_else(|| bad("A picture is missing."))?;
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
            let far = if p.far { "far_" } else { "" };
            let name = format!("{far}t{:02}_{}x{}.png", t.index, t.w, t.h);
            write(&folder, &name, &png(w, h, px)?)?;
        }
        Ok((take.len(), left))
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
            "League Desk leaves out these parts, because the game draws them differently close up and far away: {}.",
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
    if out.is_empty() {
        return "bat, glove, shine or another face".into();
    }
    out.join(", ")
}
