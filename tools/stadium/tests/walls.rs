//! The wall tool against the Python reference in `geometry/`, and against parks broken on purpose.
use park_editor::{
    game::Game,
    wallcheck::{build, build_files, verify},
    walls::{self, Changes, asked, describe, design, overview, parse, problems, wall, walls},
};
use serde_json::{Value, json};
use std::path::Path;

fn game() -> Game {
    Game::open(Path::new(
        &std::env::var_os("MSSB_DISC").expect("set MSSB_DISC to a clean USA disc"),
    ))
    .unwrap()
}

fn changes(v: &Value) -> Changes {
    let rows: Vec<(usize, f64, f64)> = serde_json::from_value(v.clone()).unwrap();
    rows.into_iter()
        .map(|(i, top, inward)| (i, (top, inward)))
        .collect()
}

fn rows(c: &Changes) -> Value {
    json!(
        c.iter()
            .map(|(i, (top, inward))| json!([i, top, inward]))
            .collect::<Vec<_>>()
    )
}

/// Same words, same numbers. 7 and 7.0 are the same number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// Every answer of the Python tool, word for word and byte for byte. Make the file with `geometry/wall_cases.py`.
#[test]
#[ignore = "needs MSSB_DISC and WALL_CASES"]
fn agrees_with_the_python_reference() {
    let text =
        std::fs::read_to_string(std::env::var_os("WALL_CASES").expect("set WALL_CASES")).unwrap();
    let cases: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(cases["parks"], overview());
    for w in walls() {
        assert_eq!(cases["shown"][&w.slug], describe(w));
    }
    for c in cases["files"].as_array().unwrap() {
        let raw = c["raw"].as_str().map_or_else(
            || " ".repeat(c["raw"].as_u64().unwrap() as usize),
            Into::into,
        );
        match parse(raw.as_bytes()) {
            Ok((park, name, changes)) => {
                assert_eq!(c["error"], Value::Null, "{raw}");
                assert_eq!(
                    (c["park"].as_str(), c["name"].as_str()),
                    (Some(&*park.slug), Some(&*name))
                );
                assert!(same(&c["points"], &rows(&changes)), "{raw}");
                assert_eq!(c["design"], design(park, &name, &changes));
            }
            Err(e) => assert_eq!(c["error"], e.message, "{raw}"),
        }
    }
    for c in cases["words"].as_array().unwrap() {
        let words: Vec<&str> = c["words"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        match asked(wall(c["park"].as_str().unwrap()).unwrap(), &words) {
            Ok(found) => assert_eq!(found, changes(&c["points"]), "{words:?}"),
            Err(e) => assert_eq!(c["error"], e.message),
        }
    }

    let game = game();
    let files: std::collections::HashMap<_, _> = walls()
        .iter()
        .flat_map(|w| w.files())
        .map(|w| (w.slot, game.stadium(w.slot).unwrap()))
        .collect();
    let list = cases["walls"].as_array().unwrap();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some(c) =
                    list.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let park = wall(c["park"].as_str().unwrap()).unwrap();
                    let changes = changes(&c["points"]);
                    let bad = |what: &str, ours: String| {
                        wrong.lock().unwrap().push(format!(
                            "{} {} {}: {what}\n  ours: {ours}",
                            park.slug, c["kind"], c["points"]
                        ));
                    };
                    if c["design"] != design(park, c["kind"].as_str().unwrap(), &changes) {
                        bad("design", design(park, "", &changes));
                    }
                    if c["problems"] != json!(problems(park, &changes)) {
                        bad(
                            &c["problems"].to_string(),
                            json!(problems(park, &changes)).to_string(),
                        );
                    }
                    match build_files(|slot| Ok(&files[&slot]), park, &changes) {
                        Ok(b) if same(&c["report"], &b.report) => {}
                        Ok(b) => bad(
                            &format!("{} {}", c["error"], c["report"]),
                            b.report.to_string(),
                        ),
                        Err(e) if c["error"] == e.message => {}
                        Err(e) => bad(&format!("{} {}", c["error"], c["report"]), e.message),
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    let refused = list.iter().filter(|c| c["error"].is_string()).count();
    println!("{} walls compared, {refused} of them refused", list.len());
    assert!(
        wrong.is_empty(),
        "{} differ\n{}",
        wrong.len(),
        wrong[..wrong.len().min(12)].join("\n")
    );
}

#[test]
#[ignore = "needs MSSB_DISC"]
fn no_change_gives_the_same_bytes() {
    let game = game();
    for w in walls().iter().flat_map(|w| w.files()) {
        let bytes = game.stadium(w.slot).unwrap();
        let mut file = park_editor::parkfile::ParkFile::read(&bytes).unwrap();
        assert!(file.bytes().unwrap() == bytes, "{}", w.slug);
        if w.editable {
            walls::edit(&mut file, w, &Changes::new()).unwrap();
            assert!(file.bytes().unwrap() == bytes, "{}", w.slug);
        }
        let failed = |b: &[u8]| {
            verify(&bytes, b, w, &Changes::new(), 3.0)
                .unwrap()
                .0
                .iter()
                .filter(|c| !c.passed)
                .count()
        };
        assert_eq!(
            failed(&bytes),
            2,
            "an unchanged wall has nothing to look at"
        );
    }
}

/// Each real park, broken in six ways. The made-up park in `src/wallcheck.rs` does the same without a game.
#[test]
#[ignore = "needs MSSB_DISC"]
fn broken_real_parks_are_caught() {
    use park_editor::parkfile::{ParkFile, kind};
    let game = game();
    for w in walls()
        .iter()
        .filter(|w| w.editable)
        .flat_map(|w| w.files())
    {
        let (stock, changes) = (
            game.stadium(w.slot).unwrap(),
            w.example(&w.examples[0].0).unwrap(),
        );
        let bytes = build(&stock, w, &changes).unwrap().bytes;
        let caught = |data: &[u8], title: &str| {
            let failed: Vec<_> = verify(&stock, data, w, &changes, 3.0)
                .unwrap()
                .0
                .into_iter()
                .filter(|c| !c.passed)
                .collect();
            assert!(
                failed.iter().any(|c| c.title.contains(title)),
                "{}: {title}: {failed:?}",
                w.slug
            );
        };
        let (good, original) = (
            ParkFile::read(&bytes).unwrap(),
            ParkFile::read(&stock).unwrap(),
        );
        for (base, drawing) in [(&good, &original), (&original, &good)] {
            let mut file = base.clone();
            for (a, b) in file.models.iter_mut().zip(&drawing.models) {
                a.raw.clone_from(&b.raw);
            }
            caught(&file.bytes().unwrap(), "fielders and balls");
        }
        let mut file = good.clone();
        file.collision.boxes[0][4] += 1.0;
        caught(&file.bytes().unwrap(), "every box fits");
        let paint = |file: &mut ParkFile, infield: bool| {
            for v in file
                .collision
                .groups
                .iter_mut()
                .flatten()
                .flat_map(|p| &mut p.vertices)
            {
                let ground = [1, 6, 9, 10].contains(&(v.kind & 0x7f));
                if !infield && v.kind == kind::STRUCTURE {
                    v.kind = kind::GRASS;
                } else if infield && ground && v.at[0].hypot(v.at[2]) < 45.0 {
                    v.kind = kind::WALL;
                }
            }
        };
        let mut file = good.clone();
        paint(&mut file, false);
        caught(&file.bytes().unwrap(), "fielders and balls");
        let mut file = good.clone();
        paint(&mut file, true);
        caught(&file.bytes().unwrap(), "ground and surface types");
        let mut data = bytes.clone();
        data[good.header[5] + 0x4000] ^= 1;
        caught(&data, "pictures, colours");
    }
}

/// A wall that is fine by day but folds a drawn piece of the night park. Neither file may be built then.
#[test]
#[ignore = "needs MSSB_DISC"]
fn a_wall_that_fails_only_at_night_is_refused() {
    let (game, park) = (game(), wall("mario-stadium").unwrap());
    let rows = [
        (0, 8.62, 0.0),
        (1, 8.75, 0.0),
        (2, 7.69, 4.0),
        (3, 7.28, 5.82),
        (4, 7.22, 3.98),
        (5, 8.54, 4.27),
        (7, 9.52, 4.65),
        (8, 9.3, 6.01),
        (10, 10.12, 4.25),
        (11, 10.86, 6.23),
        (13, 10.29, 0.0),
    ];
    let changes: Changes = rows
        .into_iter()
        .map(|(i, top, inward)| (i, (top, inward)))
        .collect();
    assert!(problems(park, &changes).is_empty());
    build(&game.stadium(0).unwrap(), park, &changes).unwrap();
    let refused = build_files(|slot| game.stadium(slot), park, &changes);
    assert!(refused.is_err_and(|e| e.message.starts_with("At night: The change is too sharp")));
}
