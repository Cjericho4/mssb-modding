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
