//! Compares the engine with the pictures of the reference tool. Needs the game and the reference, so it only runs when both are named:
//! UNIFORM_GAME=(folder or iso) UNIFORM_REFERENCE=(folder of raw pictures) cargo test --release parity -- --ignored --nocapture
use super::flat::Flat;
use super::game::Game;
use std::path::PathBuf;
use std::time::Instant;

#[test]
#[ignore]
fn parity() {
    let get = |k: &str| PathBuf::from(std::env::var(k).unwrap_or_else(|_| panic!("set {k}")));
    let (game, reference) = (
        Game::open(&get("UNIFORM_GAME"), &std::env::temp_dir()).unwrap(),
        get("UNIFORM_REFERENCE"),
    );
    let only: Option<Vec<usize>> = std::env::var("UNIFORM_ONLY")
        .ok()
        .map(|v| v.split(',').map(|v| v.parse().unwrap()).collect());
    let mut sets: Vec<_> = std::fs::read_dir(&reference)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    sets.sort();
    let mut worst = (0f64, String::new());
    for set in sets {
        let set_name = set.file_name().unwrap().to_string_lossy().into_owned();
        let flat = Flat::new(std::fs::read(set.join("flat.rgba")).unwrap());
        for id in 0..54 {
            if only.as_ref().is_some_and(|o| !o.contains(&id))
                || !set.join(format!("{id:02}.txt")).exists()
            {
                continue;
            }
            let t = Instant::now();
            let own = !set_name.ends_with("team");
            let p = game
                .paint_flat(
                    id,
                    &flat,
                    set_name.ends_with("bold"),
                    own && super::spec::ROWS[id].own.is_some(),
                    false,
                    false,
                )
                .unwrap();
            let first = t.elapsed().as_secs_f64();
            let t = Instant::now();
            game.paint_flat(
                id,
                &flat,
                set_name.ends_with("bold"),
                own && super::spec::ROWS[id].own.is_some(),
                false,
                false,
            )
            .unwrap();
            let again = t.elapsed().as_secs_f64();
            let list = std::fs::read_to_string(set.join(format!("{id:02}.txt"))).unwrap();
            let raw = std::fs::read(set.join(format!("{id:02}.bin"))).unwrap();
            let (mut at, mut sum, mut n, mut most, mut off, mut say) =
                (0, 0u64, 0u64, 0u8, 0u64, String::new());
            let mut seen = vec![];
            for l in list.lines() {
                let v: Vec<usize> = l.split(' ').map(|v| v.parse().unwrap()).collect();
                let (i, far, w, h) = (v[0], v[1] == 1, v[2], v[3]);
                let want = &raw[at..at + w * h * 5];
                at += w * h * 5;
                seen.push((i, far));
                let Some(got) = p.pictures.iter().find(|p| p.texture == i && p.far == far) else {
                    say += &format!(" MISSING t{i}{}", if far { " far" } else { "" });
                    continue;
                };
                if (got.width as usize, got.height as usize) != (w, h) {
                    say += &format!(" SIZE t{i}");
                    continue;
                }
                if let Ok(d) = std::env::var("UNIFORM_DUMP") {
                    std::fs::write(
                        PathBuf::from(d)
                            .join(format!("{set_name}-{id:02}-{i}-{}-{w}x{h}.rgba", far as u8)),
                        &got.rgba,
                    )
                    .unwrap();
                }
                let (mut s1, mut n1, mut m1) = (0u64, 0u64, 0u8);
                for (j, g) in got.rgba.chunks(4).enumerate() {
                    if want[w * h * 4 + j] == 0 {
                        continue; // not on the body: no picture ever shows it
                    }
                    let d = (0..4)
                        .map(|c| g[c].abs_diff(want[j * 4 + c]))
                        .max()
                        .unwrap();
                    (s1, n1, m1) = (s1 + d as u64, n1 + 1, m1.max(d));
                    off += (d > 8) as u64;
                }
                if s1 as f64 / n1.max(1) as f64 > 1. {
                    say += &format!(
                        " t{i}{}:{:.1}",
                        if far { "far" } else { "" },
                        s1 as f64 / n1 as f64
                    );
                }
                (sum, n, most) = (sum + s1, n + n1, most.max(m1));
            }
            for p in &p.pictures {
                if !seen.contains(&(p.texture, p.far)) {
                    say += &format!(" EXTRA t{}{}", p.texture, if p.far { " far" } else { "" });
                }
            }
            let (mean, share) = (
                sum as f64 / n.max(1) as f64,
                off as f64 / n.max(1) as f64 * 100.,
            );
            if share > worst.0 {
                worst = (share, format!("{set_name} {id}"));
            }
            println!(
                "{set_name:15} {id:2} mean {mean:.2} most {most:3} over8 {share:.3}%  first {first:.2}s again {again:.3}s{say}"
            );
        }
    }
    println!("worst: {worst:?}");
}
