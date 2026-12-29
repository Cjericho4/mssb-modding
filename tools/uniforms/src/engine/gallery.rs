//! Pictures for looking at the result. Only runs when asked: UNIFORM_GAME=... UNIFORM_OUT=(folder) cargo test --release gallery -- --ignored
use super::*;
use mssb_clone_core::custom_textures::rgba_png;
use std::path::PathBuf;
use std::time::Instant;

/// A wall of thumbnails: front and back of each character.
fn wall(g: &Game, d: &Design, ids: &[usize], size: usize, cols: usize) -> (usize, usize, Vec<u8>) {
    let (cw, h) = (size * 3 / 2, size);
    let (w, rows) = (cw * cols, ids.len().div_ceil(cols));
    let mut px = [58u8, 64, 78, 255].repeat(w * h * rows);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&id) = ids.get(i) else { break };
                    let p = g.paint(id, d).unwrap().pictures;
                    let shots = [false, true].map(|b| g.thumbnail(id, &p, b, size as u32).unwrap());
                    done.lock().unwrap().push((i, shots));
                }
            });
        }
    });
    for (i, shots) in done.into_inner().unwrap() {
        for (b, t) in shots.iter().enumerate() {
            let tw = size * 3 / 4;
            for (j, p) in t.chunks(4).enumerate() {
                let (x, y) = (i % cols * cw + b * tw + j % tw, i / cols * h + j / tw);
                let o = (y * w + x) * 4;
                for c in 0..3 {
                    px[o + c] = ((px[o + c] as u32 * (255 - p[3] as u32)
                        + p[c] as u32 * p[3] as u32)
                        / 255) as u8;
                }
            }
        }
    }
    (w, h * rows, px)
}
#[test]
#[ignore]
fn gallery() {
    let get = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
    let (t, out) = (Instant::now(), get("UNIFORM_OUT"));
    let g = Game::open(&get("UNIFORM_GAME"), &out).unwrap();
    println!("open {:.2}s", t.elapsed().as_secs_f64());
    let save = |name: &str, (w, h, px): (usize, usize, Vec<u8>)| {
        std::fs::write(out.join(name), rgba_png(w, h, &px).unwrap()).unwrap()
    };
    let everyone: Vec<usize> = g.characters().iter().map(|c| c.id).collect();
    let some: Vec<usize> = std::env::var("UNIFORM_ONLY").map_or(everyone.clone(), |v| {
        v.split(',').map(|v| v.parse().unwrap()).collect()
    });
    let mut designs: Vec<(String, Design)> = vec![];
    if let Ok(which) = std::env::var("UNIFORM_STARTERS") {
        designs.extend(
            starters()
                .iter()
                .filter(|s| which == "all" || which.split(',').any(|w| w == s.id))
                .map(|s| {
                    (
                        s.id.to_string(),
                        Design {
                            starter: Some(Chosen {
                                id: s.id.into(),
                                colors: vec![],
                            }),
                            ..Design::default()
                        },
                    )
                }),
        );
    }
    for f in std::env::var("UNIFORM_ART")
        .unwrap_or_default()
        .split(',')
        .filter(|f| !f.is_empty())
    {
        // file, or file=use
        let (f, forced) = f.split_once('=').unwrap_or((f, ""));
        let mut a = Art::read(f, std::fs::read(f).unwrap()).unwrap();
        println!("{f}: {:?}", a.r#use);
        a.r#use = match forced {
            "fabric" => ImageUse::Fabric,
            "front" => ImageUse::Front,
            "logo" => ImageUse::Logo,
            "template" => ImageUse::Template,
            _ => a.r#use,
        };
        let name = format!(
            "{}-{:?}",
            PathBuf::from(f).file_stem().unwrap().to_string_lossy(),
            a.r#use
        )
        .to_lowercase();
        designs.push((
            name,
            Design {
                art: Some(a),
                ..Design::default()
            },
        ));
    }
    for (name, d) in &designs {
        let t = Instant::now();
        let f = flat(d).unwrap();
        let made = t.elapsed().as_secs_f64();
        save(&format!("{name}-flat.png"), (2048, 2048, f.2));
        let t = Instant::now();
        let w = wall(&g, d, &some, 220, 6);
        println!(
            "{name}: template {made:.2}s, wall of {} with 4 threads {:.2}s",
            some.len(),
            t.elapsed().as_secs_f64()
        );
        save(&format!("{name}-wall.png"), w);
    }
    for (name, d) in [("empty", None), ("first", designs.first().map(|d| &d.1))] {
        if name == "empty" || d.is_some() {
            std::fs::write(
                out.join(format!("template-{name}.psd")),
                template(d, true).unwrap(),
            )
            .unwrap();
            std::fs::write(
                out.join(format!("template-{name}.png")),
                template(d, false).unwrap(),
            )
            .unwrap();
        }
    }
}
/// Pictures that several characters share in the game: does every ready design give them the same paint? UNIFORM_GAME=...
#[test]
#[ignore]
fn shared_pictures() {
    let game = std::env::var("UNIFORM_GAME").expect("set UNIFORM_GAME");
    let g = Game::open(&PathBuf::from(game), &std::env::temp_dir()).unwrap();
    let names = touch::names(&g).unwrap();
    let mut worst = std::collections::BTreeMap::<String, (f64, String)>::new();
    for s in starters() {
        let d = Design {
            starter: Some(Chosen {
                id: s.id.into(),
                colors: vec![],
            }),
            ..Design::default()
        };
        let all: Vec<Vec<Picture>> = export::everyone(|id| Ok(g.paint(id, &d)?.pictures)).unwrap();
        for (name, users) in names.iter().filter(|(_, u)| u.len() > 1) {
            let looks: Vec<(usize, bool, usize, Option<&Picture>)> = users
                .iter()
                .map(|&(id, far, i)| (id, far, i, all[id].iter().find(|p| p.name == *name)))
                .collect();
            if looks.iter().all(|l| l.3.is_none()) {
                continue;
            }
            // against the first one that paints it, as the pack does; "stock" means only some of them paint it
            let first = looks.iter().find(|l| l.3.is_some()).unwrap();
            for l in &looks {
                let off = match l.3 {
                    None => -1.,
                    Some(p) => {
                        let f = first.3.unwrap();
                        p.rgba
                            .iter()
                            .zip(&f.rgba)
                            .map(|(a, b)| a.abs_diff(*b) as f64)
                            .sum::<f64>()
                            / p.rgba.len() as f64
                    }
                };
                if off < 0. || off > 0.5 {
                    let a = g.actor(l.0).unwrap();
                    let key = format!(
                        "{} t{} {} | as {} t{}",
                        spec::ROWS[l.0].name,
                        l.2,
                        export::parts(&a, l.1, l.2),
                        spec::ROWS[first.0].name,
                        first.2
                    );
                    let e = worst.entry(key).or_insert((f64::MIN, String::new()));
                    if off > e.0 {
                        *e = (off, s.id.into());
                    }
                }
            }
        }
    }
    for (k, (off, at)) in worst {
        println!(
            "SHARED {k}: {}",
            if off < 0. {
                "not painted here".into()
            } else {
                format!("{off:.1} in {at}")
            }
        );
    }
}
/// The names with the code against the real code: UNIFORM_NAMES holds what it leaves in memory in a PowerPC emulator, one picture in each line:
/// character, far (0 or 1), picture, name.
#[test]
#[ignore]
fn names_with_the_code() {
    let get = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
    let g = Game::open(&get("UNIFORM_GAME"), &std::env::temp_dir()).unwrap();
    let mut n = 0;
    for l in std::fs::read_to_string(get("UNIFORM_NAMES"))
        .unwrap()
        .lines()
    {
        let v: Vec<&str> = l.split(' ').collect();
        let (id, i) = (v[0].parse().unwrap(), v[2].parse().unwrap());
        let a = g.actor(id).unwrap();
        let t = a.model(v[1] == "1").pic(i).unwrap();
        assert_eq!(t.own_name.as_ref().unwrap_or(&t.name), v[3], "{l}");
        n += 1;
    }
    println!("{n} names equal");
    // a near picture and the far one that takes its paint should be shared by the same characters
    let names = g.names().unwrap();
    let who = |n: &str| -> Vec<usize> { names[n].iter().map(|v| v.0).collect() };
    for id in 0..54 {
        let a = g.actor(id).unwrap();
        for o in &a.far.pics {
            if let Some(near) = touch::source_of(&a, o).and_then(|i| a.near.pic(i))
                && who(&near.name) != who(&o.name)
            {
                println!(
                    "{}: near {} {:?}, far {} {:?}",
                    spec::ROWS[id].name,
                    near.index,
                    who(&near.name),
                    o.index,
                    who(&o.name)
                );
            }
        }
    }
}
/// Near pictures that a far picture of its own belongs with: the ones that lie on the same places of the body. Largest share first.
fn partners(a: &shirt::Actor, far: usize) -> Vec<usize> {
    let spots = |m: &read::Model, only: Option<usize>| -> Vec<(read::V3, usize, f64)> {
        let mut v = vec![];
        for (t, tex) in m.tri.iter().zip(&m.tex) {
            let Some(i) = tex.filter(|i| only.is_none_or(|o| o == *i)) else {
                continue;
            };
            let q = t.map(|k| m.pos[k]);
            for (x, y) in [(1, 1), (1, 4), (4, 1), (2, 2), (1, 2), (2, 1)] {
                let (u, w) = (x as f64 / 6., y as f64 / 6.);
                let p = std::array::from_fn(|k| q[0][k] * (1. - u - w) + q[1][k] * u + q[2][k] * w);
                v.push((p, i, body::area(q)));
            }
        }
        v
    };
    let near = spots(&a.near, None);
    let mut share: std::collections::BTreeMap<usize, f64> = Default::default();
    let mut all = 0.;
    for (p, _, size) in spots(&a.far, Some(far)) {
        let off = |q: &read::V3| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f64>();
        if let Some(n) = near.iter().min_by(|x, y| off(&x.0).total_cmp(&off(&y.0))) {
            *share.entry(n.1).or_default() += size;
            all += size;
        }
    }
    let mut v: Vec<(usize, f64)> = share.into_iter().filter(|s| s.1 > 0.03 * all).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.into_iter().map(|s| s.0).collect()
}
/// Files for Front Office with own far pictures, and which far file belongs to which near ones. UNIFORM_GAME=... UNIFORM_OUT=(new folder)
/// UNIFORM_LOGO=(picture)
#[test]
#[ignore]
fn far_files() {
    let get = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
    let out = get("UNIFORM_OUT");
    let g = Game::open(&get("UNIFORM_GAME"), &out).unwrap();
    let logo = std::fs::read(get("UNIFORM_LOGO")).unwrap();
    let d = Design {
        name: "Far files".into(),
        starter: Some(Chosen {
            id: "raglan".into(),
            colors: vec![],
        }),
        logo: Some(Art::read("Star.png", logo).unwrap()),
        ..Design::default()
    };
    std::fs::create_dir(&out).unwrap();
    std::fs::write(out.join("design.uniform"), d.to_json().unwrap()).unwrap();
    let all = Design {
        keep_one_part: false,
        ..d.clone()
    };
    std::fs::write(out.join("design-all-parts.uniform"), all.to_json().unwrap()).unwrap();
    // paint by hand: Mario's face near only, the trim of one Toad, and a picture that Front Office has no pair for
    let mut hand = d.clone();
    for (id, i, c) in [
        (0, 2, [0, 200, 60]),
        (13, 13, [0, 200, 60]),
        (13, 15, [0, 200, 60]),
        (1, 9, [255, 0, 170]),
    ] {
        let mut px = vec![0u8; 64 * 64 * 4];
        for (j, p) in px.chunks_mut(4).enumerate() {
            if i != 2 || (20..44).contains(&(j % 64)) {
                p.copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        let png = std::sync::Arc::new(export::png(64, 64, &px).unwrap());
        hand.own.entry(id).or_default().touch_ups.push(TouchUp {
            texture: i,
            png,
            ..TouchUp::default()
        });
    }
    // Luigi's face, near and far: that makes a pair outside the nine
    for far in [false, true] {
        let png =
            std::sync::Arc::new(export::png(64, 64, &[0, 200, 60, 255].repeat(64 * 64)).unwrap());
        hand.own.entry(1).or_default().touch_ups.push(TouchUp {
            texture: 1,
            far,
            png,
            ..TouchUp::default()
        });
    }
    std::fs::write(out.join("design-by-hand.uniform"), hand.to_json().unwrap()).unwrap();
    for (name, d) in [("", &d), ("-all-parts", &all), ("-by-hand", &hand)] {
        for (kind, overlay) in [("replacement", false), ("overlay", true)] {
            let r = g
                .league_pictures(d, &out.join(format!("{kind}{name}")), overlay)
                .unwrap();
            println!(
                "{kind}{name}: {} characters, {} files",
                r.characters, r.files
            );
            r.notes[1..].iter().for_each(|n| println!("   {n}"));
        }
    }
    // no ready design paints anything that Front Office cannot show
    for s in starters() {
        for keep_one_part in [true, false] {
            let d = Design {
                starter: Some(Chosen {
                    id: s.id.into(),
                    colors: vec![],
                }),
                keep_one_part,
                ..Design::default()
            };
            for overlay in [true, false] {
                let to = out.join("one");
                let r = g.league_pictures(&d, &to, overlay).unwrap();
                assert!(
                    r.characters == 54 && r.notes.len() == 2,
                    "{} {:?}",
                    s.id,
                    r.notes
                );
                std::fs::remove_dir_all(to).unwrap();
            }
        }
    }
    // which pictures this design, every starter and the switched-off kept part paint
    let mut painted = std::collections::BTreeSet::new();
    for s in starters() {
        for keep_one_part in [true, false] {
            for look in ["mild", "bold"] {
                let mut d = Design {
                    starter: Some(Chosen {
                        id: s.id.into(),
                        colors: vec![],
                    }),
                    keep_one_part,
                    ..Design::default()
                };
                for id in [14, 37, 38] {
                    d.own.insert(
                        id,
                        Own {
                            look: Some(look.into()),
                            touch_ups: vec![],
                        },
                    );
                }
                for v in export::everyone(|id| {
                    Ok(g.paint(id, &d)?
                        .pictures
                        .into_iter()
                        .map(|p| (id, p.far, p.texture, keep_one_part))
                        .collect::<Vec<_>>())
                })
                .unwrap()
                {
                    painted.extend(v);
                }
            }
        }
    }
    let is = |id, far, i| [true, false].map(|k| painted.contains(&(id, far, i, k)));
    for id in 0..54 {
        let a = g.actor(id).unwrap();
        let copies = g.far_copies(id).unwrap();
        for (far, m) in [(false, &a.near), (true, &a.far)] {
            for t in &m.pics {
                let [kept, all] = is(id, far, t.index);
                let copy: Vec<usize> = copies
                    .iter()
                    .filter(|c| if far { c.1 } else { c.0 } == t.index)
                    .map(|c| if far { c.0 } else { c.1 })
                    .collect();
                if copy.is_empty() {
                    println!(
                        "TABLE\t{id}\t{}\t{}\t{}\t{}x{}\t{}\t{}\t{}",
                        spec::ROWS[id].name,
                        if far { "far" } else { "near" },
                        t.index,
                        t.w,
                        t.h,
                        export::parts(&a, far, t.index),
                        if kept {
                            "always"
                        } else if all {
                            "without kept part"
                        } else {
                            "never"
                        },
                        if far {
                            format!("{:?}", partners(&a, t.index))
                        } else {
                            String::new()
                        }
                    );
                } else if far
                    && (kept || all)
                    && !copy.iter().any(|n| is(id, false, *n) != [false; 2])
                {
                    println!(
                        "ALONE {id} far {} painted, but not its near {copy:?}",
                        t.index
                    );
                }
            }
        }
    }
}
