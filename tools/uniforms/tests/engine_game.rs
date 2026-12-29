//! The whole engine with the real game. Only runs when asked:
//! UNIFORM_GAME=(folder or iso) UNIFORM_OUT=(new folder) cargo test --release --test engine_game -- --ignored --nocapture
use std::{fs, path::PathBuf, time::Instant};
use uniform_maker::engine::*;

#[test]
#[ignore]
fn export_and_touch_up() {
    let get = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
    let (out, g) = (
        get("UNIFORM_OUT"),
        Game::open(&get("UNIFORM_GAME"), &std::env::temp_dir()).unwrap(),
    );
    fs::create_dir(&out).unwrap();
    let mut d = Design {
        name: "Test".into(),
        starter: Some(Chosen {
            id: "sash".into(),
            colors: vec![],
        }),
        ..Design::default()
    };
    let done = |what: &str, t: Instant| println!("{what}: {:.2}s", t.elapsed().as_secs_f64());

    // touch up Mario: a red dot on the paint layer's picture, through the PNG
    let t = Instant::now();
    let files = g.touch_up_files(0, &d).unwrap();
    done("touch-up files", t);
    for (n, b) in &files {
        fs::write(out.join(n), b).unwrap();
    }
    let e = g
        .read_touch_up(0, &d, &files[0].0, &files[0].1)
        .unwrap_err()
        .message;
    assert!(e.contains("no paint"), "{e}");
    let mut i = image::load_from_memory(&files[1].1).unwrap().into_rgba8();
    for y in 0..60 {
        for x in 0..60 {
            i.put_pixel(260 + x, 700 + y, image::Rgba([255, 0, 0, 255]));
        }
    }
    let mut painted = vec![];
    i.write_to(
        &mut std::io::Cursor::new(&mut painted),
        image::ImageFormat::Png,
    )
    .unwrap();
    let t = Instant::now();
    let list = g.read_touch_up(0, &d, "x.png", &painted).unwrap();
    done("read touch-up", t);
    assert_eq!(list.len(), 1);
    let solid = Art::read("t", list[0].png.to_vec())
        .unwrap()
        .picture()
        .unwrap()
        .2
        .chunks(4)
        .filter(|p| p[3] > 0)
        .count();
    assert!((3000..=3600).contains(&solid), "{solid}"); // only the dot, nothing from the game
    let before = g.paint(0, &d).unwrap();
    d.own.insert(
        0,
        Own {
            look: None,
            touch_ups: list,
        },
    );
    let after = g.paint(0, &d).unwrap();
    // near and far
    let changed = before
        .pictures
        .iter()
        .zip(&after.pictures)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(changed, 2);
    // the paint comes back on its own layer
    let again = g.touch_up_files(0, &d).unwrap();
    assert_eq!(
        g.read_touch_up(0, &d, "x.psd", &again[0].1).unwrap().len(),
        1
    );
    assert!(g.read_touch_up(1, &d, "x.psd", &again[0].1).is_err());

    // packs
    let t = Instant::now();
    let r = g.rio_pack(&d, &out.join("rio")).unwrap();
    done("Rio pack", t);
    println!("{r:?}");
    for (name, overlay) in [("replace", false), ("overlay", true)] {
        let t = Instant::now();
        let r = g.league_pictures(&d, &out.join(name), overlay).unwrap();
        done(name, t);
        println!("{} pictures, {:?}", r.files, r.notes);
    }

    // finished pictures by name
    let p = after.pictures.iter().find(|p| !p.far).unwrap();
    let file = format!("{}.png", p.name);
    let bytes = fs::read(out.join("rio").join(&file)).unwrap();
    let t = Instant::now();
    let list = g.read_named(&d, &file, &bytes).unwrap();
    done("first named picture", t);
    assert!(
        list.iter()
            .any(|(id, t)| *id == 0 && t.on_original.is_some() && !t.unsure)
    );
    assert!(
        g.read_named(&d, "tex1_64x64_0123456789abcdef_14.png", &bytes)
            .unwrap()
            .is_empty()
    );
    assert!(
        g.read_named(&d, &file.replace(".png", "_mip1.png"), &bytes)
            .unwrap()
            .is_empty()
    );
    // on the original it looks like the file again, and nobody else changes
    let mut plain = Design::default();
    for (id, t) in list {
        plain.own.entry(id).or_default().touch_ups.push(t);
    }
    assert!(!plain.may_hold_game_art());
    let q = g.paint(0, &plain).unwrap();
    let q = q.pictures.iter().find(|q| q.name == p.name).unwrap();
    let off = q
        .rgba
        .iter()
        .zip(&p.rgba)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    println!("finished picture comes back within {off}");
    assert!(off <= 10);
    assert!(g.paint(1, &plain).unwrap().pictures.is_empty());
    if let Ok(name) = std::env::var("UNIFORM_TAGGED") {
        let t = Instant::now();
        println!("{}", g.read_named(&d, &name, &bytes).unwrap_err().message);
        done("tagged name", t);
    }
}

/// One picture that Luigi and Baby Luigi share (their bat), painted for Luigi only.
#[test]
#[ignore]
fn every_character_on_its_own() {
    let get = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
    let (out, g) = (
        get("UNIFORM_OUT"),
        Game::open(&get("UNIFORM_GAME"), &std::env::temp_dir()).unwrap(),
    );
    fs::create_dir(&out).unwrap();
    let mut d = Design {
        starter: Some(Chosen {
            id: "hoops".into(),
            colors: vec![],
        }),
        ..Design::default()
    };
    let bat = g.stock(1).unwrap();
    let bat = bat
        .iter()
        .find(|p| p.name.contains("_999cce2b"))
        .unwrap()
        .name
        .clone();
    let mut pink = vec![];
    image::RgbaImage::from_pixel(256, 256, image::Rgba([255, 0, 200, 255]))
        .write_to(
            &mut std::io::Cursor::new(&mut pink),
            image::ImageFormat::Png,
        )
        .unwrap();
    let file = format!("{bat}.png");
    let both = g.read_named(&d, &file, &pink).unwrap();
    assert_eq!(both.iter().map(|v| v.0).collect::<Vec<_>>(), [1, 8]);
    let t = both[0].1.clone();
    assert_eq!(
        g.share(1, &t)
            .unwrap()
            .iter()
            .map(|v| v.0)
            .collect::<Vec<_>>(),
        [8]
    );
    d.own.entry(1).or_default().touch_ups.push(t);
    let s = g.shared_touch_ups(&d).unwrap();
    println!("{s:?}");
    assert_eq!((s.len(), s[0].id, s[0].others.as_slice()), (1, 1, &[8][..]));

    let names = |p: &std::path::Path| -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(p)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    };
    let r = g.rio_pack(&d, &out.join("plain")).unwrap();
    println!("plain: {} files, {:?}", r.files, r.notes);
    assert!(names(&out.join("plain")).contains(&file));
    let t = Instant::now();
    let r = g.rio_pack_apart(&d, &out.join("apart")).unwrap();
    println!(
        "apart: {} files in {:.1}s, {:?}",
        r.files,
        t.elapsed().as_secs_f64(),
        r.notes
    );
    // without the code Baby Luigi keeps his bat, and everybody still wears what a plain pack without the touch-up has
    let apart = names(&out.join("apart"));
    assert!(!apart.contains(&file));
    for n in names(&out.join("plain")) {
        assert!(n == file || apart.contains(&n), "{n}");
        if n != file && n != "pack.json" {
            let read = |k: &str| fs::read(out.join(k).join(&n)).unwrap();
            assert_eq!(read("plain"), read("apart"), "{n}");
        }
    }
    assert!(apart.contains(&"Code for Rio.txt".to_string()));
    // the pink bat is there once, and its name finds Luigi alone
    let pinks: Vec<&String> = apart
        .iter()
        .filter(|n| {
            n.ends_with(".png")
                && image::open(out.join("apart").join(n))
                    .is_ok_and(|i| i.into_rgba8().pixels().all(|p| p.0 == [255, 0, 200, 255]))
        })
        .collect();
    assert_eq!(pinks.len(), 1);
    let found = g.read_named(&d, pinks[0], &pink).unwrap();
    assert_eq!(found.iter().map(|v| v.0).collect::<Vec<_>>(), [1]);

    // Front Office marks every place in the lineup, so its pictures are separate already
    g.league_pictures(&d, &out.join("league"), true).unwrap();
    let has = |who: &str| {
        names(&out.join("league").join(who))
            .iter()
            .filter(|n| {
                image::open(out.join("league").join(who).join(n))
                    .is_ok_and(|i| i.into_rgba8().pixels().all(|p| p.0 == [255, 0, 200, 255]))
            })
            .count()
    };
    assert_eq!((has("Luigi"), has("Baby Luigi")), (1, 0));

    // everybody who shares it: nothing is left to warn about
    for (id, t) in both {
        d.own.entry(id).or_default().touch_ups = vec![t];
    }
    assert!(g.shared_touch_ups(&d).unwrap().is_empty());
    assert_eq!(g.rio_pack(&d, &out.join("all")).unwrap().notes, [""; 0]);
}
