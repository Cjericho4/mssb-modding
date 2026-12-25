//! Synthetic tests run anywhere. Tests marked `ignore` need MSSB_DISC, a clean USA disc.
use base64::{Engine, engine::general_purpose::STANDARD};
use mssb_clone_core::custom_textures::{decode_png, rgba_png};
use park_editor::{
    catalog::{Draw, FILES, Facing, Fill, PARKS, Park, Surface, park},
    design::{Design, Ink, Layout, Project, chain, clean, edge},
    draw::{Cache, Scenery, approach, draw},
    export::{RECORD, build, conflicts, folder_name, save_pictures, write},
    game::{Game, about_original, file_name, layout_of},
    live::views,
};
use std::{collections::BTreeMap, fs, io::Read, path::PathBuf};

type Colour = [u8; 4];
const RED: Colour = [255, 0, 0, 255];
const BLUE: Colour = [0, 0, 255, 255];
const NONE: Colour = [0; 4];

fn png(w: usize, h: usize, f: impl Fn(usize, usize) -> Colour) -> Vec<u8> {
    let px: Vec<u8> = (0..w * h).flat_map(|i| f(i % w, i / w)).collect();
    rgba_png(w, h, &px).unwrap()
}

fn surface(id: &str) -> (&'static Park, &'static Surface) {
    PARKS
        .iter()
        .find_map(|p| p.surface(id).map(|s| (p, s)))
        .unwrap()
}

fn design(s: &Surface, image: &[u8]) -> Design {
    Design {
        key: s.key.into(),
        image: STANDARD.encode(image),
        size: 100,
        x: 0,
        y: 0,
        background: (s.draw == Draw::Solid).then(|| "#102030".into()),
        ink: (s.draw == Draw::Stencil).then_some(Ink::Shape),
        repeat: (s.fill == Fill::Tile).then_some(1),
        recolour: None,
        layout: None,
    }
}

fn project(p: &Park, designs: impl IntoIterator<Item = (&'static str, Design)>) -> Project {
    Project {
        format: "mssb-park-design".into(),
        version: 1,
        name: "Test club".into(),
        park: p.id.into(),
        designs: designs.into_iter().map(|(id, d)| (id.into(), d)).collect(),
    }
}

/// Left half red, right half blue: shows direction as well as position.
fn halves() -> Vec<u8> {
    png(64, 64, |x, _| if x < 32 { RED } else { BLUE })
}

fn all() -> impl Iterator<Item = (&'static Park, &'static Surface)> {
    PARKS
        .iter()
        .flat_map(|p| p.surfaces.iter().map(move |s| (p, s)))
}

#[test]
fn catalog_is_consistent() {
    assert_eq!(
        PARKS.iter().map(|p| p.stadium).collect::<Vec<_>>(),
        [0, 1, 2, 3, 4, 5, 6]
    );
    let mut keys = BTreeMap::new();
    for (p, s) in all() {
        assert_eq!(p.name, FILES[p.stadium * 3]);
        assert!(
            s.files.contains(&FILES[p.stadium * 3 + s.variant])
                && s.files.iter().all(|f| FILES.contains(f)),
            "{}",
            s.id
        );
        for key in s.keys() {
            assert!(keys.insert(key, s.id).is_none(), "{key} is used twice");
        }
        assert!(s.variant == 0 || p.night.is_some(), "{}", s.id);
        assert!(!s.name.is_empty() && !s.place.is_empty() && !s.group.is_empty());
        // Every park is offered the same camera spots, so a surface can name one of them.
        assert!(s.look.is_empty() || views(p).iter().any(|v| v.id == s.look));
        assert!(s.fill == Fill::Place || !s.look.is_empty(), "{}", s.id);
        assert!(s.fill == Fill::Place || s.keep_clear.is_empty(), "{}", s.id);
        assert!(s.idle.iter().all(|f| s.files.contains(f) && *f != p.name));
        // The spots are kept in the finished picture, so it must show them the right way round and only once.
        assert!(
            s.cues.is_empty()
                || s.fill == Fill::Place && s.facing == Facing::Straight && s.draw == Draw::Solid
        );
        let [top, bottom] = s.band;
        assert!((0.0..bottom).contains(&top) && bottom <= 1.0, "{}", s.id);
    }
    for p in &PARKS {
        let mut names: Vec<_> = p.surfaces.iter().map(|s| s.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), p.surfaces.len(), "{}", p.name);
        if let Some(e) = p.edge {
            assert!(p.surface(e.grass).is_some() && p.surface(e.dirt).is_some());
            assert!(!keys.contains_key(e.strip.key));
        }
    }
    assert!(PARKS.iter().all(|p| !p.surfaces.is_empty()));
}

#[test]
fn samples_match_the_catalog() {
    for (json, park, count) in [
        (
            include_str!("../samples/Moonlight Park.park.json"),
            "mario-stadium",
            31,
        ),
        (
            include_str!("../samples/Ivy Lane Grounds.park.json"),
            "peach-garden",
            17,
        ),
    ] {
        let p = Project::parse(json).unwrap();
        assert_eq!((p.park.as_str(), p.designs.len()), (park, count));
        for (id, d) in &p.designs {
            let s = p.park().unwrap().surface(id).unwrap();
            assert!(d.key == s.key && d.png(s, 64, 64).is_ok(), "{id}");
        }
    }
}

/// `geometry/hazard_plan.py` works without any other file, so it holds its own copy of these surfaces.
#[test]
fn the_hazard_planner_knows_every_surface() {
    let word = |v: serde_json::Value| v.as_str().unwrap().to_owned();
    let rows: String = all()
        .filter(|(p, _)| {
            ["yoshi-park", "bowser-castle", "wario-palace", "dk-jungle"].contains(&p.id)
        })
        .map(|(p, s)| {
            format!(
                "    (\"{}\", \"{}\", \"{}\", \"{}\", \"{}\"),\n",
                p.id,
                s.id,
                word(serde_json::to_value(s.draw).unwrap()),
                word(serde_json::to_value(s.fill).unwrap()),
                s.key
            )
        })
        .collect();
    // The planner refuses the `recolour` setting, which only a surface with play cues can have.
    assert!(
        all().all(|(p, s)| s.cues.is_empty() || p.id == "mario-stadium"),
        "teach geometry/hazard_plan.py about play cues first"
    );
    let tool = fs::read_to_string("geometry/hazard_plan.py")
        .unwrap()
        .replace("\r\n", "\n");
    assert!(
        tool.contains(&format!("\nSURFACES = [\n{rows}]\n")),
        "Copy these rows into SURFACES in geometry/hazard_plan.py:\n{rows}"
    );
}

#[test]
fn every_surface_keeps_direction_and_proportion() {
    for (_, s) in all().filter(|(_, s)| {
        s.fill == Fill::Place && s.keep_clear.is_empty() || s.draw == Draw::Stencil
    }) {
        let (w, h) = (256, 256);
        let out = design(s, &halves()).compose(s, w, h).unwrap();
        let at = |u: f32, v: f32| {
            let i = 4 * ((v * h as f32) as usize * w + (u * w as f32) as usize);
            [out[i], out[i + 1], out[i + 2], out[i + 3]]
        };
        // A square picture covers the short side of the board and stays square in the park.
        let [bw, bh] = s.size;
        let reach = bw.min(bh) / bw / 2.0;
        let (left, right) = (at(0.5 - reach * 0.5, 0.5), at(0.5 + reach * 0.5, 0.5));
        match (s.draw, s.facing) {
            (Draw::Stencil, _) => assert_eq!((left, right), ([255; 4], [255; 4])),
            (_, Facing::Mirrored) => assert_eq!((left, right), (BLUE, RED), "{}", s.id),
            _ => assert_eq!((left, right), (RED, BLUE), "{}", s.id),
        }
        if reach < 0.4 {
            let outside = match s.draw {
                Draw::Solid => [16, 32, 48, 255],
                Draw::Glow => [0, 0, 0, 255],
                _ => continue,
            };
            assert_eq!(at(0.5 - reach * 1.2, 0.5), outside, "{}", s.id);
        }
    }
}

#[test]
fn repeats_are_whole_and_keep_their_scale() {
    let (_, s) = surface("mario-wall");
    let mut d = design(s, &halves());
    // The wall repeats every 11.9 by 4 units, so a square picture fits three times across.
    assert_eq!(d.copies(s, s.size, 64, 64), (3, 1));
    d.repeat = Some(2);
    assert_eq!(d.copies(s, s.size, 64, 64), (6, 2));
    d.repeat = Some(1);
    let (w, h) = (1152, 384);
    let px = d.compose(s, w, h).unwrap();
    let red = |x: usize| px[4 * (h / 2 * w + x)] > 200;
    for copy in 0..3 {
        assert!(red(copy * 384 + 96) && !red(copy * 384 + 288));
    }
    // Both ends show the middle of the same red-blue border, so the next repeat continues it.
    let end = |x: usize| px[4 * (h / 2 * w + x)..][..4].to_vec();
    assert!(end(0)[0] > 100 && end(w - 1)[2] > 100);
    // A shift moves the pattern around without opening a gap.
    d.x = 50;
    let moved = d.compose(s, w, h).unwrap();
    assert!(moved.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    assert!(moved[4 * (h / 2 * w + 288)] > 200);

    for (repeat, size) in [(None, 100), (Some(0), 100), (Some(9), 100), (Some(1), 90)] {
        let mut bad = d.clone();
        (bad.repeat, bad.size) = (repeat, size);
        assert!(bad.check(s).is_err());
    }
    let (_, sign) = surface("dk-sign");
    let mut bad = design(sign, &halves());
    bad.repeat = Some(1);
    assert!(bad.check(sign).is_err());
}

#[test]
fn a_sky_picture_fills_the_part_that_is_seen() {
    let (_, s) = surface("mario-sky-colour");
    // Red overhead, blue at the horizon.
    let d = design(s, &png(64, 32, |_, y| if y < 16 { RED } else { BLUE }));
    let (w, h) = (64, 1000);
    let px = d.compose(s, w, h).unwrap();
    let row = |v: f32| {
        let i = 4 * ((v * h as f32) as usize * w + 7);
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    };
    let [top, bottom] = s.band;
    let middle = (top + bottom) / 2.0;
    for v in [0.0, top + 0.01, middle - 0.02] {
        assert_eq!(row(v), RED, "{v}");
    }
    for v in [middle + 0.02, bottom - 0.01, 0.99] {
        assert_eq!(row(v), BLUE, "{v}");
    }
    let changes: [fn(&mut Design); 3] = [|d| d.size = 90, |d| d.y = 5, |d| d.repeat = Some(1)];
    for change in changes {
        let mut bad = d.clone();
        change(&mut bad);
        assert!(bad.check(s).is_err());
    }
}

#[test]
fn play_cues_keep_their_colour_unless_told_otherwise() {
    let (p, s) = surface("mario-tower-boards");
    let (w, h) = (1024, 256);
    let mut d = design(s, &png(8, 2, |_, _| BLUE));
    d.background = Some("#0000ff".into());
    let kept = d.compose(s, w, h).unwrap();
    let spot = |u: f32, v: f32| 4 * ((v * h as f32) as usize * w + (u * w as f32) as usize);
    // Where the game reads the colour of the left and right foul line on the wall.
    for (u, v) in [
        (0.367, 0.22),
        (0.374, 0.245),
        (0.685, 0.271),
        (0.686, 0.274),
    ] {
        // Its neighbours too, because the game blends them in.
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let k = spot(u + dx / w as f32, v + dy / h as f32);
            assert_eq!(kept[k..k + 4], [255; 4], "{u} {v}");
        }
    }
    let changed = kept.as_chunks::<4>().0.iter().filter(|p| **p != BLUE);
    assert!((100..250).contains(&changed.count()), "only two small dots");

    d.recolour = Some(true);
    let own = d.compose(s, w, h).unwrap();
    assert!(own.as_chunks::<4>().0.iter().all(|p| *p == BLUE));
    let text = project(p, [(s.id, d.clone())]).json().unwrap();
    assert_eq!(Project::parse(&text).unwrap().designs[s.id], d);
    d.recolour = Some(false);
    assert!(
        d.check(s).is_err(),
        "leaving it out is the only way to say no"
    );
    let (_, other) = surface("dk-sign");
    let mut sign = design(other, &halves());
    sign.recolour = Some(true);
    assert!(sign.check(other).is_err());
}

#[test]
fn smaller_versions_halve_down_to_one_pixel() {
    let px = [RED, BLUE].concat().repeat(8 * 4);
    let levels = chain(px, 16, 4, true).unwrap();
    let sizes: Vec<_> = levels
        .iter()
        .map(|p| decode_png(p, "").unwrap())
        .map(|(w, h, _)| (w, h))
        .collect();
    assert_eq!(sizes, [(16, 4), (8, 2), (4, 1), (2, 1), (1, 1)]);
    let last = decode_png(&levels[4], "").unwrap().2;
    assert!(last[0].abs_diff(128) < 2 && last[2].abs_diff(128) < 2 && last[3] == 255);
    assert_eq!(chain(vec![255; 64], 4, 4, false).unwrap().len(), 1);
}

#[test]
fn the_grass_edge_only_covers_what_the_user_changed() {
    let p = park("mario-stadium").unwrap();
    let e = p.edge.unwrap();
    let (grass, dirt) = (p.surface(e.grass).unwrap(), p.surface(e.dirt).unwrap());
    let (blue, red) = (
        design(grass, &png(8, 8, |_, _| BLUE)),
        design(dirt, &png(8, 8, |_, _| RED)),
    );
    let (w, h) = (256, 64);
    let row = |px: &[u8], y: usize| -> Vec<Colour> {
        px[4 * y * w..4 * (y + 1) * w].as_chunks::<4>().0.to_vec()
    };
    let both = edge(Some((&blue, grass)), Some((&red, dirt)), e.strip.size, w, h).unwrap();
    assert!(
        row(&both, 0).iter().all(|c| c[3] == 0),
        "the dirt side fades out"
    );
    assert!(row(&both, 12).iter().all(|c| *c == RED));
    assert!(row(&both, 60).iter().all(|c| *c == BLUE));
    let one = edge(Some((&blue, grass)), None, e.strip.size, w, h).unwrap();
    assert!(row(&one, 12).iter().all(|c| c[3] == 0));
    assert!(row(&one, 60).iter().all(|c| *c == BLUE));
    let other = edge(None, Some((&red, dirt)), e.strip.size, w, h).unwrap();
    assert!(row(&other, 60).iter().all(|c| c[3] == 0));
}

#[test]
fn glow_needs_light() {
    let (_, s) = surface("mario-turf");
    let black = design(s, &png(8, 8, |_, _| [0, 0, 0, 255]));
    assert!(
        black
            .compose(s, 64, 8)
            .unwrap_err()
            .message
            .contains("black is invisible")
    );
    let half = design(s, &png(8, 8, |_, _| [200, 100, 0, 128]))
        .compose(s, 64, 8)
        .unwrap();
    let middle = 4 * (4 * 64 + 32);
    assert_eq!(
        half[middle..middle + 4],
        [100, 50, 0, 255],
        "transparency dims the light"
    );
}

#[test]
fn stencil_uses_shape_and_leaves_the_corners_empty() {
    let (_, s) = surface("yoshi-turf");
    let picture = png(
        64,
        64,
        |x, _| if x < 32 { [255; 4] } else { [0, 0, 0, 255] },
    );
    for (ink, left, right) in [
        (Ink::Shape, 255, 255),
        (Ink::Light, 255, 0),
        (Ink::Dark, 0, 255),
    ] {
        let mut d = design(s, &picture);
        d.ink = Some(ink);
        d.size = 400;
        let out = d.compose(s, 100, 100).unwrap();
        let alpha = |x: usize, y: usize| out[4 * (y * 100 + x) + 3];
        assert_eq!((alpha(30, 50), alpha(70, 50)), (left, right));
        for (x, y) in [(0, 0), (24, 19), (99, 0), (99, 99), (0, 99), (10, 88)] {
            assert_eq!(alpha(x, y), 0, "corner {x},{y}");
        }
    }
}

#[test]
fn clear_pictures_have_no_dark_edge() {
    let (_, s) = surface("peach-emblem");
    let dot = png(64, 64, |x, y| {
        if (24..40).contains(&x) && (24..40).contains(&y) {
            RED
        } else {
            NONE
        }
    });
    let out = design(s, &dot).compose(s, 128, 128).unwrap();
    let edge = out
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] < 255 && p[0] > 0);
    assert!(edge.clone().count() > 50 && edge.clone().all(|p| p[..3] == [255, 0, 0]));
}

#[test]
fn unsafe_settings_are_refused_without_panicking() {
    let (_, s) = surface("dk-sign");
    let good = design(s, &halves());
    good.check(s).unwrap();
    let bad: [fn(&mut Design); 12] = [
        |d| d.x = i16::MIN,
        |d| d.y = i16::MIN,
        |d| d.x = 101,
        |d| d.y = -101,
        |d| d.size = 0,
        |d| d.size = u16::MAX,
        |d| d.key = "tex1_256x64_0000000000000000_8".into(),
        |d| d.background = None,
        |d| d.background = Some("#12345".into()),
        |d| d.background = Some("url(x)".into()),
        |d| d.ink = Some(Ink::Shape),
        |d| d.image = "not a picture".into(),
    ];
    for (i, change) in bad.iter().enumerate() {
        let mut d = good.clone();
        change(&mut d);
        assert!(d.check(s).is_err(), "case {i}");
    }
    let mut away = good;
    (away.size, away.x, away.y) = (10, 50, 50);
    away.compose(s, 512, 128).unwrap();
    let (_, turf) = surface("mario-turf");
    let mut hidden = design(turf, &png(64, 64, |x, _| if x > 60 { RED } else { NONE }));
    hidden.x = 100;
    assert!(hidden.compose(turf, 512, 64).is_err());
}

#[test]
fn pictures_are_limited_and_stripped() {
    for bytes in [&b"GIF89a"[..], b"", &png(4, 4, |_, _| NONE)] {
        assert!(clean(bytes).is_err());
    }
    let mut wide = Vec::new();
    png::Encoder::new(&mut wide, 5000, 1)
        .write_header()
        .unwrap()
        .write_image_data(&[0; 5000])
        .unwrap();
    assert!(clean(&wide).unwrap_err().message.contains("4096"));

    let mut tagged = Vec::new();
    let mut e = png::Encoder::new(&mut tagged, 2, 2);
    e.set_color(png::ColorType::Rgba);
    e.add_text_chunk("Comment".into(), "/home/someone/secret.png".into())
        .unwrap();
    e.write_header()
        .unwrap()
        .write_image_data(&[255; 16])
        .unwrap();
    assert!(tagged.windows(6).any(|w| w == b"secret"));
    let cleaned = clean(&tagged).unwrap();
    assert!(!cleaned.windows(6).any(|w| w == b"secret"));
    assert_eq!(
        decode_png(&cleaned, "").unwrap(),
        decode_png(&tagged, "").unwrap()
    );

    let mut moving = Vec::new();
    let mut e = png::Encoder::new(&mut moving, 1, 1);
    e.set_color(png::ColorType::Rgba);
    e.set_animated(2, 0).unwrap();
    let mut writer = e.write_header().unwrap();
    writer.write_image_data(&RED).unwrap();
    writer.write_image_data(&BLUE).unwrap();
    writer.finish().unwrap();
    assert!(clean(&moving).unwrap_err().message.contains("Animated"));
}

#[test]
fn projects_round_trip_and_reject_anything_unknown() {
    let (p, s) = surface("bowser-gate");
    let saved = project(p, [(s.id, design(s, &halves()))]);
    let text = saved.json().unwrap();
    let again = Project::parse(&text).unwrap();
    assert_eq!((&again, again.json().unwrap()), (&saved, text.clone()));
    assert!(!text.contains('\\') && !text.contains("/home") && !text.contains("\"path"));

    for (from, to) in [
        ("\"version\": 1", "\"version\": 2"),
        ("mssb-park-design", "other"),
        ("\"bowser-castle\"", "\"moon-field\""),
        ("\"bowser-castle\"", "\"dk-jungle\""),
        ("\"bowser-gate\"", "\"bowser-roof\""),
        ("\"name\": \"Test club\"", "\"name\": \"  \""),
        (
            "\"version\": 1",
            "\"version\": 1, \"disc\": \"/home/me/game.iso\"",
        ),
        ("\"size\": 100", "\"size\": -5"),
        ("\"size\": 100", "\"size\": 100, \"extra\": 1"),
    ] {
        assert!(text.contains(from));
        assert!(Project::parse(&text.replacen(from, to, 1)).is_err(), "{to}");
    }
    assert!(Project::parse("{}").is_err() && Project::parse("").is_err());
}

#[test]
fn folder_names_work_on_every_computer() {
    for good in ["Harbor Foxes Yoshi Park", "a", "com10", "console"] {
        folder_name(good).unwrap();
    }
    for bad in [
        "", " a", "a ", "../x", "a/b", "a\\b", "a.b", "CON", "con", "Prn", "AUX", "nul", "COM1",
        "lpt9", "é", "a|b",
    ] {
        assert!(folder_name(bad).is_err(), "{bad}");
    }
    assert!(folder_name(&"a".repeat(61)).is_err());
}

#[test]
fn finds_competing_packs() {
    let (p, s) = surface("yoshi-turf");
    let saved = project(p, [(s.id, design(s, &halves()))]);
    let dir = tempfile::tempdir().unwrap();
    assert!(conflicts(&saved, dir.path()).unwrap().is_empty());
    let theme = dir.path().join("Red Theme/Birdo Park");
    fs::create_dir_all(&theme).unwrap();
    for name in [
        format!("{}_arb.PNG", s.key),
        format!("{}.dds", s.blank[0].key),
        "tex1_8x8_00_14.png".into(),
        format!("{}.txt", s.key),
    ] {
        fs::write(theme.join(name), b"").unwrap();
    }
    let found = conflicts(&saved, dir.path()).unwrap();
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .all(|c| c.file.starts_with("Red Theme/Birdo Park/"))
    );
}

#[test]
fn saved_originals_go_back_pixel_for_pixel() {
    let noise = |w: usize, h: usize| {
        png(w, h, |x, y| {
            let v = (x * 31 + y * 17 + x * y) as u8;
            [v, v.wrapping_mul(7), v.wrapping_mul(13), 255]
        })
    };
    for (p, s) in all().filter(|(_, s)| s.draw != Draw::Stencil) {
        let mut d = design(s, &noise(64, 32));
        d.layout = Some(Layout::Original);
        let (_, _, px) = decode_png(&noise(64, 32), "").unwrap();
        let out = d.compose(s, 64, 32).unwrap();
        for y in 0..32 {
            for x in 0..64 {
                let from = if s.facing == Facing::Mirrored {
                    63 - x
                } else {
                    x
                };
                // The foul lines on the wall keep their colour here too.
                let (u, v) = ((x as f32 + 0.5) / 64.0, (y as f32 + 0.5) / 32.0);
                let [l, t, r, b] = s.cues.first().map_or([2.0; 4], |c| c.area);
                if s.cues.len() > 1 || (l..r).contains(&u) && (t..b).contains(&v) {
                    continue;
                }
                let (a, b) = (4 * (y * 64 + x), 4 * (y * 64 + from));
                assert_eq!(out[a..a + 4], px[b..b + 4], "{} {} {x} {y}", p.id, s.id);
            }
        }
        // It lies where the original lies, so nothing may move it.
        d.x = 5;
        assert!(d.check(s).is_err(), "{}", s.id);
        assert_eq!(layout_of(s, &file_name(s, None)), Some(Layout::Original));
        assert_eq!(
            layout_of(s, &file_name(s, Some(&d))),
            Some(Layout::Original)
        );
        d.layout = Some(Layout::Finished);
        assert_eq!(
            layout_of(s, &file_name(s, Some(&d))),
            Some(Layout::Finished)
        );
        assert_eq!(
            layout_of(s, &format!("{}.original (1).png", s.id)),
            Some(Layout::Original)
        );
        assert_eq!(layout_of(s, &format!("{}.png", s.id)), None);
    }
    // No surface may take the file of another one, like mario-wall and mario-wall-top.
    for (p, s) in all() {
        let takers = p
            .surfaces
            .iter()
            .filter(|o| layout_of(o, &file_name(s, None)).is_some());
        assert_eq!(takers.count(), 1, "{}", s.id);
    }
}

// ---- With the user's own disc -------------------------------------------------------------------

fn disc() -> PathBuf {
    std::env::var_os("MSSB_DISC")
        .expect("set MSSB_DISC to a clean USA disc")
        .into()
}

fn full(p: &'static Park) -> Project {
    project(p, p.surfaces.iter().map(|s| (s.id, design(s, &halves()))))
}

fn tree(dir: &std::path::Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap())
        .map(|e| {
            (
                e.file_name().into_string().unwrap(),
                fs::read(e.path()).unwrap(),
            )
        })
        .collect()
}

fn fingerprint(root: &std::path::Path) -> Vec<(PathBuf, u64)> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(p) = pending.pop() {
        if p.is_dir() {
            pending.extend(fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
            continue;
        }
        let (mut f, mut hash, mut part) = (
            fs::File::open(&p).unwrap(),
            xxhash_rust::xxh64::Xxh64::new(0),
            vec![0; 1 << 20],
        );
        loop {
            let n = f.read(&mut part).unwrap();
            if n == 0 {
                break;
            }
            hash.update(&part[..n]);
        }
        files.push((p, hash.digest()));
    }
    files.sort();
    files
}

#[test]
#[ignore = "needs MSSB_DISC"]
fn exports_only_the_chosen_pictures_and_never_touches_the_disc() {
    let before = fingerprint(&disc());
    let game = Game::open(&disc()).unwrap();
    let out = tempfile::tempdir().unwrap();
    for p in &PARKS {
        let saved = full(p);
        let done = write(&game, &saved, out.path(), &format!("{} one", p.id)).unwrap();
        let first = done.folder;
        let second = write(&game, &saved, out.path(), &format!("{} two", p.id))
            .unwrap()
            .folder;
        let files = tree(&first);
        assert_eq!(files, tree(&second), "same design, same bytes");
        let mut expected: Vec<String> = p
            .surfaces
            .iter()
            .flat_map(|s| s.keys())
            .chain(p.edge.map(|e| e.strip.key))
            .map(|k| format!("{k}.png"))
            .chain([RECORD.to_owned()])
            .collect();
        // A name with `_m_` is also drawn from smaller versions, down to one pixel.
        for file in expected.clone().iter().filter(|f| f.contains("_m_")) {
            let (w, h, _) = decode_png(&files[file], "").unwrap();
            let stem = file.strip_suffix(".png").unwrap();
            for n in 1..=w.max(h).ilog2() {
                let name = format!("{stem}_mip{n}.png");
                let (lw, lh, _) = decode_png(&files[&name], "").unwrap();
                assert_eq!((lw, lh), ((w >> n).max(1), (h >> n).max(1)), "{name}");
                expected.push(name);
            }
        }
        expected.sort();
        assert_eq!(files.keys().cloned().collect::<Vec<_>>(), expected);
        expected.retain(|f| f != RECORD);
        assert_eq!(
            done.pictures, expected,
            "every replaced picture is reported"
        );
        let record = String::from_utf8(files[RECORD].clone()).unwrap();
        assert!(
            !record.contains(out.path().to_str().unwrap())
                && !record.contains(disc().to_str().unwrap())
        );
        for s in p.surfaces {
            let (w, h, px) = decode_png(&files[&format!("{}.png", s.key)], "").unwrap();
            assert_eq!(px, saved.designs[s.id].compose(s, w, h).unwrap());
        }

        // Rio 2.3.0 wants a whole multiple of the original size, read here from its own file name.
        for (file, png) in files
            .iter()
            .filter(|(f, _)| *f != RECORD && !f.contains("_mip"))
        {
            let (w, h, px) = decode_png(png, "").unwrap();
            let size = file.split('_').nth(1).unwrap().split_once('x').unwrap();
            let (nw, nh): (usize, usize) = (size.0.parse().unwrap(), size.1.parse().unwrap());
            assert!(w % nw == 0 && w / nw * nh == h, "{file} is {w}x{h}");
            if p.surfaces
                .iter()
                .flat_map(|s| s.blank)
                .any(|b| file.starts_with(b.key))
            {
                assert_eq!((w, h), (nw, nh));
                assert!(px.as_chunks::<4>().0.iter().all(|c| *c == [0, 0, 0, 255]));
                assert!(record.contains(file.as_str()));
            }
        }

        // One surface changes one surface.
        let s = p.surfaces.iter().find(|s| !s.key.contains("_m_")).unwrap();
        let single = write(
            &game,
            &project(p, [(s.id, design(s, &halves()))]),
            out.path(),
            &format!("{} single", p.id),
        );
        assert_eq!(tree(&single.unwrap().folder).len(), 1 + s.keys().count());
    }
    let names: Vec<String> = fs::read_dir(out.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 3 * PARKS.len(), "no leftovers: {names:?}");
    assert!(before == fingerprint(&disc()), "the disc changed");
}

#[test]
#[ignore = "needs MSSB_DISC"]
fn refused_exports_leave_everything_as_it_was() {
    let game = Game::open(&disc()).unwrap();
    let (p, s) = surface("dk-sign");
    let good = full(p);
    let out = tempfile::tempdir().unwrap();
    fs::create_dir(out.path().join("Taken")).unwrap();
    fs::write(out.path().join("Taken/keep.txt"), "mine").unwrap();
    fs::create_dir(out.path().join("Empty")).unwrap();
    fs::write(out.path().join("File"), "mine").unwrap();
    let before = fingerprint(out.path());
    for name in ["Taken", "Empty", "File", "CON", "../escape"] {
        assert!(write(&game, &good, out.path(), name).is_err(), "{name}");
    }
    assert!(write(&game, &project(p, []), out.path(), "Nothing").is_err());
    let mut wrong = good.clone();
    wrong.designs.get_mut(s.id).unwrap().key = "tex1_1x1_0_8".into();
    assert!(write(&game, &wrong, out.path(), "Wrong").is_err());
    assert!(write(&game, &good, &out.path().join("missing"), "New").is_err());
    if disc().is_dir() {
        assert!(
            write(&game, &good, &disc(), "New")
                .unwrap_err()
                .message
                .contains("outside your game")
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(out.path(), fs::Permissions::from_mode(0o555)).unwrap();
        assert!(write(&game, &good, out.path(), "Locked").is_err());
        fs::set_permissions(out.path(), fs::Permissions::from_mode(0o755)).unwrap();
        std::os::unix::fs::symlink(out.path().join("nowhere"), out.path().join("Link")).unwrap();
        assert!(write(&game, &good, out.path(), "Link").is_err());
        fs::remove_file(out.path().join("Link")).unwrap();
    }
    assert_eq!(before, fingerprint(out.path()));
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 3);
}

#[cfg(unix)]
#[test]
#[ignore = "needs MSSB_DISC as an extracted folder"]
fn other_revisions_and_patched_games_are_refused() {
    let source = disc();
    let copy = |change: fn(&str, &mut Vec<u8>)| {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("sys")).unwrap();
        std::os::unix::fs::symlink(
            source.join("files").canonicalize().unwrap(),
            dir.path().join("files"),
        )
        .unwrap();
        for f in ["main.dol", "boot.bin", "fst.bin"] {
            let mut bytes = fs::read(source.join("sys").join(f)).unwrap();
            change(f, &mut bytes);
            fs::write(dir.path().join("sys").join(f), bytes).unwrap();
        }
        dir
    };
    let same = copy(|_, _| {});
    Game::open(same.path()).unwrap();
    let changes: [fn(&str, &mut Vec<u8>); 3] = [
        |f, b| {
            if f == "boot.bin" {
                b[7] = 1
            }
        },
        |f, b| {
            if f == "boot.bin" {
                b[3] = b'P'
            }
        },
        |f, b| {
            if f == "main.dol" {
                b[0x5000] ^= 1
            }
        },
    ];
    for change in changes {
        let dir = copy(change);
        assert!(
            Game::open(dir.path())
                .err()
                .unwrap()
                .message
                .contains("revision 0")
        );
    }
    let empty = tempfile::tempdir().unwrap();
    assert!(Game::open(empty.path()).is_err());
    fs::write(empty.path().join("x.iso"), [0; 64]).unwrap();
    assert!(Game::open(&empty.path().join("x.iso")).is_err());
    assert!(Game::open(&empty.path().join("gone")).is_err());
}

#[test]
fn unknown_parks_do_not_exist() {
    assert!(park("moon-field").is_none() && park("").is_none());
    assert!(PARKS.iter().all(|p| p.minigame == (p.id == "toy-field")));
}

/// What a drawing program does to a clear pixel: the shape stays, the colour is thrown away.
fn resaved(px: &[u8]) -> Vec<u8> {
    let mut px = px.to_vec();
    for p in px.as_chunks_mut::<4>().0.iter_mut().filter(|p| p[3] == 0) {
        *p = [255, 255, 255, 0];
    }
    px
}

#[test]
#[ignore = "needs MSSB_DISC"]
fn every_original_comes_back_exactly() {
    let game = Game::open(&disc()).unwrap();
    let cache = Cache::default();
    let (mut exact, mut near) = (0, Vec::new());
    for p in &PARKS {
        let loaded = game.park(p).unwrap();
        let mut whole = project(p, []);
        for s in p.surfaces {
            let own = loaded.original(s, s.texture).unwrap();
            let saved = loaded.to_edit(s, None).unwrap();
            let back = |px: &[u8]| {
                let mut d = design(s, &clean(&rgba_png(saved.w, saved.h, px).unwrap()).unwrap());
                d.layout = layout_of(s, &file_name(s, None));
                d
            };
            for d in [back(&saved.px), back(&resaved(&saved.px))] {
                // Compared here without the shortcut that leaves an unchanged original alone.
                let made = loaded.finished(s, &d, s.texture, s.size).unwrap();
                assert!(
                    (made.w, made.h) == (own.w, own.h) && made.px == own.px,
                    "{}",
                    s.id
                );
                assert!(loaded.untouched(s, &d).unwrap(), "{}", s.id);
            }
            whole.designs.insert(s.id.into(), back(&saved.px));

            // The user's own art, saved finished, comes back the same too.
            let art = design(s, &halves());
            let made = loaded.finished(s, &art, s.texture, s.size).unwrap();
            let file = loaded.to_edit(s, Some(&art)).unwrap().png().unwrap();
            let mut again = design(s, &file);
            again.layout = layout_of(s, &file_name(s, Some(&art)));
            let again = loaded.finished(s, &again, s.texture, s.size).unwrap();
            assert_eq!((made.w, made.h), (again.w, again.h), "{}", s.id);
            let far = made
                .px
                .iter()
                .zip(&again.px)
                .map(|(a, b)| a.abs_diff(*b))
                .max();
            assert!(far <= Some(1), "{} {far:?}", s.id);

            // The park with it, from the surface's own camera.
            let night = s.variant == 1;
            let batches = &loaded.version(s.variant).unwrap().batches;
            let camera = match views(p)
                .into_iter()
                .find(|v| v.id == s.look)
                .and_then(|v| v.camera)
            {
                Some(c) => c,
                None => approach(s, batches),
            };
            let seen = |project: Option<&Project>| {
                let scenery = Scenery::new(&loaded, night, batches, project, &cache).unwrap();
                draw(&scenery, &camera, 640, 480, &[]).px
            };
            let before = seen(None);
            assert!(
                before == seen(Some(&project(p, [(s.id, back(&saved.px))]))),
                "{}",
                s.id
            );
            exact += 1;

            // One pixel changed by one step: now it counts as edited. Only what `about_original` names may look different.
            let mut px = saved.px.clone();
            let k = px
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .position(|(i, p)| {
                    let (u, v) = (
                        (i % saved.w) as f32 / saved.w as f32,
                        (i / saved.w) as f32 / saved.h as f32,
                    );
                    let free = s
                        .keep_clear
                        .iter()
                        .all(|&[l, t, r, b]| u < l || u > r || v < t || v > b);
                    free && p[3] > 100 && p[..3].iter().any(|&c| c > 0)
                })
                .unwrap();
            let lit = (0..3).find(|c| px[4 * k + c] > 0).unwrap();
            let spot = 4 * k + if s.draw == Draw::Stencil { 3 } else { lit };
            px[spot] -= 1;
            let edited = back(&px);
            assert!(!loaded.untouched(s, &edited).unwrap(), "{}", s.id);
            let after = seen(Some(&project(p, [(s.id, edited)])));
            let far = before
                .iter()
                .zip(&after)
                .map(|(a, b)| (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap());
            let changed = far.filter(|d| *d > 2).count();
            if changed > 0 {
                near.push((s.id, changed));
                assert!(
                    !s.twins.is_empty()
                        || p.edge.is_some_and(|e| [e.grass, e.dirt].contains(&s.id)),
                    "{} {changed}",
                    s.id
                );
                assert!(!about_original(p, s).is_empty(), "{}", s.id);
            }
        }
        // A design of nothing but originals has nothing to write.
        assert!(
            build(&game, &whole)
                .unwrap_err()
                .message
                .contains("unchanged original")
        );
        let out = tempfile::tempdir().unwrap();
        let all: Vec<_> = p.surfaces.iter().collect();
        let done = save_pictures(&game, &loaded, &all, None, out.path(), "All").unwrap();
        assert_eq!(done.pictures.len(), p.surfaces.len());
        assert!(save_pictures(&game, &loaded, &all, None, out.path(), "All").is_err());
    }
    eprintln!(
        "{exact} unchanged originals look the same. With one pixel edited, these change elsewhere too: {near:?}"
    );
}
