//! Holes: are the finished meshes as closed as those of Super Sluggers? With real discs:
//! MSSB=.../baseball.iso SLUGGERS=.../sluggers.rvz cargo test --release --test closed -- --ignored --nocapture
//! Every build also checks that the console draws each triangle, see rig::complete.
use sluggers::rig::drawn;
use sluggers::{baseball, gpc, job::recipe, make, sluggers as wii};
use std::collections::HashMap;

type Point = [i64; 3];
/// Triangles, and edges that have no second triangle on the other side.
fn count(t: &[[Point; 3]]) -> (usize, usize) {
    (t.len(), open(t).len())
}
fn open(t: &[[Point; 3]]) -> Vec<(Point, Point)> {
    let mut e: HashMap<(Point, Point), i32> = HashMap::new();
    for k in t.iter().filter(|k| k[0] != k[1] && k[1] != k[2] && k[0] != k[2]) {
        for j in 0..3 {
            let (p, q) = (k[j], k[(j + 1) % 3]);
            if p < q { *e.entry((p, q)).or_default() += 1 } else { *e.entry((q, p)).or_default() -= 1 }
        }
    }
    e.into_iter().filter(|v| v.1 != 0).map(|v| v.0).collect()
}
/// How many openings these edges go around, or None if they are not all clean rings.
fn rings(edges: &[(Point, Point)]) -> Option<usize> {
    let mut next: HashMap<Point, Vec<Point>> = HashMap::new();
    for (a, b) in edges {
        next.entry(*a).or_default().push(*b);
        next.entry(*b).or_default().push(*a);
    }
    if next.values().any(|n| n.len() != 2) {
        return None;
    }
    let mut n = 0;
    while let Some(start) = next.keys().next().copied() {
        let mut todo = vec![start];
        while let Some(p) = todo.pop() {
            todo.extend(next.remove(&p).into_iter().flatten());
        }
        n += 1;
    }
    Some(n)
}
fn at(v: &[f64], size: f64) -> Point {
    [0, 1, 2].map(|i| (v[i] * size * 1000.0).round() as i64)
}

#[test]
#[ignore = "needs your own discs"]
fn as_closed_as_the_original() {
    let own = |v: &str| std::env::var(v).unwrap_or_else(|_| panic!("{v} is not set"));
    let (b, s) = (baseball::Disc::open(own("MSSB").as_ref()).unwrap(), wii::Disc::open(own("SLUGGERS").as_ref()).unwrap());
    for (key, name) in make::names() {
        let r = recipe(key);
        // the bodies of the Miis have no head there: ours is put together from open pieces, so there is nothing to compare
        if r["route"] != "full" || r["mii"].is_u64() {
            continue;
        }
        let p = make::character(key, &b, &s).unwrap();
        let size = r["model_scale"].as_f64().unwrap_or(1.0);
        for (i, file) in ["near.gpc", "far.gpc"].iter().enumerate() {
            let m = s.model(r["sluggers_folder"].as_u64().unwrap() as usize, i).unwrap();
            let mut old = vec![];
            for x in &m.meshes {
                old.extend(x.groups.iter().filter(|g| g.hand().is_none()).flat_map(|g| &g.faces).map(|t| t.map(|c| at(&x.points[c.p as usize], size))));
            }
            let body = gpc::read_body(&p[*file]).unwrap();
            let (mut new, mut wrists) = (vec![], vec![]);
            for d in drawn(&body.shapes).unwrap() {
                // the end of a hand that reaches into the sleeve has the hand's picture
                let wrist = r["body"]["wrist"].is_u64() && r["hands"]["texture_slots"]["hand"].as_u64() == Some(d.picture as u64);
                if wrist { &mut wrists } else { &mut new }.extend(d.corners.iter().map(|t| t.map(|c| at(&body.shapes[d.mesh].points.row(c.0), 1.0))));
            }
            let (old, new, pieces) = (count(&old), count(&new), body.shapes.len());
            println!("{name:12} {file}: {} of {} triangles, {} open edges, {} in the original, {pieces} pieces", new.0, old.0, new.1, old.1);
            // these have a part of the skin in the stiff piece: where it was cut off, both sides have an open edge
            let cut = ["Kritter", "King K. Rool", "Blooper", "Wiggler"].contains(&&name[..]);
            // open sleeves that were closed
            let closed = r["body"]["close"].is_object();
            assert!(new.1 == old.1 || cut && new.1 > old.1 || closed && new.1 < old.1, "{name} {file} has new holes");
            if r["body"]["wrist"].is_u64() {
                assert_eq!(rings(&open(&wrists)), Some(2), "{name} {file}: each wrist is open towards the hand, and nowhere else");
            }
            // some near models are thinned, no far one
            assert!(new.0 == old.0 || closed && new.0 > old.0 || i == 0 && new.0 * 10 > old.0 * 9, "{name} {file} lost triangles");
        }
        // bat, or the like: with the hand in the first hand file, in the shape for batting
        let bat = s.model(r["sluggers_folder"].as_u64().unwrap() as usize, 2).unwrap();
        let wanted: usize = bat.meshes[0].groups.iter().map(|g| g.faces.len()).sum();
        for k in 0..2 {
            let h = gpc::read_hand(&p[&format!("hand{k}")]).unwrap();
            let slots = &r["hands"]["texture_slots"];
            let slot = |v: &serde_json::Value| v.as_u64().unwrap() as usize;
            let own: Vec<usize> = slots["bat_groups"].as_array().map_or_else(|| vec![slot(&slots["bat"])], |a| a.iter().map(slot).collect());
            let got: usize = drawn(std::slice::from_ref(&h.shape)).unwrap().iter().filter(|d| own.contains(&d.picture)).map(|d| d.corners.len()).sum();
            assert_eq!(got, wanted, "{name}: triangles of the bat in hand file {k}");
        }
    }
}
