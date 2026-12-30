//! The stadium code on made-up data. Nothing here comes from a game.
use sluggers::park::{Object, Part, Tri};
use sluggers::{bytes::*, ground, park, sight, squeeze, stadium};
use std::collections::{BTreeMap, BTreeSet};

/// A level field of `n` x `n` squares, 2 m each, at height `y`.
fn field(n: usize, y: f64, mode: u32) -> Object {
    let points = (0..=n).flat_map(|i| (0..=n).map(move |j| [2.0 * i as f64 - n as f64, y, 2.0 * j as f64 - n as f64])).collect();
    let corner = |i: usize, j: usize| {
        let mut c = [0; 10];
        (c[0], c[1], c[2]) = ((i * (n + 1) + j) as u32, ((i + j) % 3) as u32, (i * (n + 1) + j) as u32);
        c
    };
    // seen from above: up is towards -y
    let tris: Vec<Tri> = (0..n)
        .flat_map(|i| (0..n).map(move |j| (i, j)))
        .flat_map(|(i, j)| [[corner(i, j), corner(i, j + 1), corner(i + 1, j)], [corner(i + 1, j), corner(i, j + 1), corner(i + 1, j + 1)]])
        .collect();
    let coords = (0..=n).flat_map(|i| (0..=n).map(move |j| [i as f64 / 4.0, j as f64 / 4.0])).collect();
    Object {
        parts: vec![Part { mode, shadow: true, ops: vec![0], masks: vec![false], tex: vec![5], tris }],
        points,
        colour_format: 0,
        colours: vec![[255, 255], [8, 16], [200, 1]],
        coords: vec![coords],
    }
}
/// Seven pictures of 16 x 16 in CMPR with some noise in them.
fn pictures() -> Vec<u8> {
    let mut o = Out::default();
    o.zeros(32 * 7);
    o.0[1] = 7;
    let mut x = 1u32;
    for i in 0..7 {
        let from = o.len();
        for _ in 0..32 {
            x = x.wrapping_mul(1103515245).wrapping_add(12345);
            let c = 0x8410 + (x >> 28);
            o.w((c << 16 | 0x4208) as usize).w(x as usize);
        }
        o.put32(32 * i + 4, from);
        o.put32(32 * i + 12, 16 << 16 | 16);
        o.0[32 * i + 27] = 14;
    }
    o.0
}
/// A whole file with one object in it.
fn file(o: &Object, textures: &[u8]) -> Vec<u8> {
    let made = park::convert(o, &[(&o.parts[0], o.parts[0].tris.clone())], 20, false).unwrap();
    let bones: Vec<_> = made.iter().enumerate().map(|(i, m)| (i, m.shadow, m.place)).collect();
    let items: Vec<_> = made.iter().enumerate().map(|(i, m)| (format!("c{i}"), &m.data[..])).collect();
    let parts = [(0, park::actor(&bones, "a.gpc")), (3, park::geometry(&items)), (5, park::textures(textures, &BTreeSet::from([5])).unwrap())];
    let mut f = Out::default();
    f.zeros(64);
    for (i, b) in &parts {
        let from = f.bytes(b);
        f.put32(4 * i, from);
        f.align(32);
    }
    f.0
}
/// Every triangle by what the player sees, whatever its numbers and its first corner.
fn look(o: &[Object]) -> Vec<String> {
    let mut all = vec![];
    for (o, p) in o.iter().flat_map(|o| o.parts.iter().map(move |p| (o, p))) {
        for t in &p.tris {
            let c = t.map(|c| format!("{:?} {:?} {:?}", o.points[c[0] as usize].map(|x| x + 0.0), o.colours[c[1] as usize], o.coords[0][c[2] as usize]));
            let first = (0..3).min_by_key(|i| &c[*i]).unwrap();
            all.push(format!("{} | {} | {} {}", c[first], c[(first + 1) % 3], c[(first + 2) % 3], p.shadow));
        }
    }
    all.sort();
    all
}

#[test]
fn a_park_comes_back_as_it_was() {
    // more points than one piece can number, and both ways to draw: in any order, and in the given one
    for mode in [0x374, 0x3F4] {
        let o = field(24, -1.0, mode);
        let (made, t) = park::read(&file(&o, &pictures()), true).unwrap();
        assert!(made.len() > 1, "one piece has at most 255 points");
        assert_eq!(look(&made), look(std::slice::from_ref(&o)));
        // number 5 moved behind the nine pictures of the crowd
        assert!(made.iter().flat_map(|o| &o.parts).all(|p| p.pictures().eq([14])));
        assert_eq!(park::Picture::count(&t), 16);
    }
}
#[test]
fn two_files_become_one() {
    // the sky first, then the park. Both use picture 5 of their own file
    let (sky, floor) = (field(2, -90.0, 0x374), field(4, 0.0, 0x374));
    let t = pictures();
    let n = park::Picture::count(&t);
    let (o, both) = park::join((vec![sky.clone()], t.clone()), (vec![floor.clone()], t.clone())).unwrap();
    assert_eq!((o.len(), park::Picture::count(&both)), (2, 2 * n));
    assert_eq!((look(&o[..1]), look(&o[1..])), (look(&[sky]), look(&[floor])));
    assert!(o[0].parts[0].pictures().eq([5]) && o[1].parts[0].pictures().eq([5 + n]));
    let [one, first, second] = [(&t, 5), (&both, 5), (&both, 5 + n)].map(|(t, i)| {
        let p = park::Picture::read(t, i);
        t[p.from..p.from + p.bytes().unwrap()].to_vec()
    });
    assert!(one == first && one == second);
}
#[test]
fn a_picture_that_repeats_often_harms_no_other() {
    // two parts of one object: the second repeats its picture 400 times
    let mut o = field(4, 0.0, 0x374);
    let all = o.coords[0].len() as u32;
    let much: Vec<_> = o.coords[0].iter().map(|c| c.map(|x| x * 400.0)).collect();
    o.coords[0].iter_mut().for_each(|c| *c = c.map(|x| x + 0.006));
    o.coords[0].extend(much);
    let mut p = o.parts[0].clone();
    p.tris.iter_mut().flatten().for_each(|c| c[2] += all);
    o.parts.push(p);
    assert_eq!([0, 1].map(|i| o.coarse(&o.parts[i])), [false, true]);
    let places = |i: usize| {
        let made = park::convert(&o, &[(&o.parts[i], o.parts[i].tris.clone())], 20, false).unwrap();
        made[0].data[0x34 + 16 + 6] & 15
    };
    assert_eq!((places(0), places(1)), (12, 6));
}
#[test]
fn a_shadow_takes_the_place_behind_the_layers() {
    // two layers, one that catches shadows, and the two layers again: the shadow was loaded where the second picture was
    let mut o = field(4, 0.0, 0x374);
    let mut two = o.parts[0].clone();
    (two.ops, two.masks, two.tex) = (vec![0, 0], vec![false; 2], vec![0x11_0005, 0x11_2005]);
    two.tris.iter_mut().flatten().for_each(|c| c[3] = c[2]);
    o.coords.push(o.coords[0].clone());
    let mut one = o.parts[0].clone();
    (one.shadow, one.tex) = (true, vec![0x11_0004]);
    let times = |shadow: bool, as_before: bool| {
        one.shadow = shadow;
        let parts = [&two, &one, &two].map(|p| (p, p.tris.clone()));
        let made = park::convert(&o, &parts, 20, as_before).unwrap();
        assert_eq!(made.len(), 1);
        // how often the second picture is loaded
        let d = &made[0].data;
        let word = |o: usize| u32::from_be_bytes(d[o..o + 4].try_into().unwrap()) as usize;
        let list = word(word(16) + 4);
        let count = u16::from_be_bytes(d[word(16) + 8..][..2].try_into().unwrap()) as usize;
        (0..count).filter(|k| d[list + 16 * k] == 1 && word(list + 16 * k + 4) >> 13 & 7 == 1).count()
    };
    let mut times = times;
    assert_eq!((times(true, false), times(true, true), times(false, false)), (2, 1, 1));
}
#[test]
fn chalk_stays_above_the_ground() {
    // 5 mm and 10 mm above zero, as in Wario City, and a marking that is high enough
    let mut o = [field(20, -0.005, 0x374), field(10, -0.010, 0x174), field(10, -0.030, 0x174)];
    let height = |o: &Object| {
        let (made, _) = park::read(&file(o, &pictures()), true).unwrap();
        made[0].points[0][1]
    };
    assert_eq!(height(&o[0]), height(&o[1]), "both are the same step");
    park::raise_markings(&mut o);
    assert!(height(&o[1]) < height(&o[0]) && height(&o[2]) < height(&o[1]));
    assert_eq!([0, 2].map(|i| o[i].points[0][1]), [-0.005, -0.030], "nothing else moves");
}
#[test]
fn the_same_bytes_every_time() {
    let one = || file(&field(24, 0.0, 0x374), &pictures());
    assert!(one() == one());
    assert_eq!(&sha(&one())[..16], "dbab29f1145f198e");
    let strength: BTreeMap<usize, f64> = (0..7).map(|i| (i, 300.0)).collect();
    let r = squeeze::squeeze(&pictures(), &strength, &|| true).unwrap();
    assert!(r.textures.len() == pictures().len() && r.textures != pictures() && r.worst > 20.0, "{}", r.worst);
    assert_eq!(&sha(&r.textures)[..16], "ab161a194e53ae13");
    assert!(squeeze::squeeze(&pictures(), &strength, &|| false).is_err(), "Stop stops it");
}
#[test]
fn only_what_nobody_sees_goes() {
    // two floors: from above only the upper one is seen
    let objects = [field(20, 0.0, 0x374), field(10, 2.0, 0x374)];
    let solids = sight::solids(&objects, &[&[0, 0], &[0; 30][..]].concat()).unwrap();
    let pixels = sight::pixels(&solids, &[[0.0, -10.0, 0.0], [5.0, -3.0, 5.0]], &|_, _| true).unwrap();
    let seen = sight::seen(&objects, &solids, &pixels);
    // a few may show through the seams between triangles: then they stay
    assert!(seen.hidden.iter().all(|h| h.0 == 1) && seen.hidden.len() * 100 >= objects[1].parts[0].tris.len() * 95, "{} hidden", seen.hidden.len());
}
#[test]
fn clear_pixels_hide_nothing() {
    // picture 5 with a clear pixel: two equal colours, and the pattern 3
    let mut t = pictures();
    let from = at(&t, 32 * 5 + 4);
    t[from..from + 8].copy_from_slice(&[0, 0, 0, 0, 255, 255, 255, 255]);
    // mixed by alpha with depth; solid; added; a cut-out, which does this already by its own rule
    let mut all = [0x374, 0x371, 0x378, 0x570].map(|m| field(2, 0.0, m));
    sight::skip_clear(&mut all, &t).unwrap();
    assert_eq!(all.each_ref().map(|o| o.parts[0].mode), [0x374 | park::SKIP_CLEAR, 0x371, 0x378, 0x570]);
    // the chip is told to leave them out, and to look at the depth only after that
    let has = |f: &[u8], v: [u8; 5]| f.windows(5).any(|w| w == v);
    let f = file(&all[0], &t);
    assert!(has(&f, [0x61, 0xF3, 0x3E, 0, 8]) && has(&f, [0x61, 0x43, 0, 0, 0]));
    // a picture without clear pixels stays as it is
    let mut plain = [field(2, 0.0, 0x374)];
    let mut solid = t.clone();
    (from..from + 128).step_by(8).for_each(|i| solid[i..i + 8].copy_from_slice(&[255, 255, 0, 0, 0, 0, 0, 0]));
    sight::skip_clear(&mut plain, &solid).unwrap();
    assert_eq!(plain[0].parts[0].mode, 0x374);
}
#[test]
fn ground_goes_on_around_the_park() {
    let mut c = Out::default();
    c.b(0).b(1).h(0).w(0).w(12).h(0).h(2);
    let q = [[-60.0, 0.0, -60.0], [60.0, 0.0, -60.0], [-60.0, 0.0, 120.0], [60.0, 0.0, 120.0]];
    for i in [0, 2, 1, 1, 2, 3] {
        c.f(q[i][0]).f(q[i][1]).f(q[i][2]).h(1).h(0);
    }
    c.w(0);
    let (made, faces) = ground::convert(&c.0, false, false).unwrap();
    let back = ground::read(&made).unwrap();
    assert_eq!(back.len(), faces.len());
    assert!(back.iter().flat_map(|f| f.0).any(|p| p[2] > 250.0), "it goes on far outside");
    assert!(back.iter().all(|f| matches!(f.1 & 0x7F, 1 | 3)));
    // an unknown kind of surface is refused, not guessed
    let mut odd = c.0.clone();
    (0..6).for_each(|i| odd[16 + 16 * i + 13] = 99);
    assert!(ground::convert(&odd, false, false).is_err());
}
#[test]
fn the_field_is_at_height_zero() {
    // a field with a hill on it and a wall down from its edge, as a whole 15 cm too high
    let ground = |up: f64| {
        let mut c = Out::default();
        let plate = [[-60.0, up, -60.0], [60.0, up, -60.0], [-60.0, up, 120.0], [60.0, up, 120.0]];
        let wall = [[-60.0, up, 120.0], [60.0, up, 120.0], [-60.0, 5.0, 120.0]];
        let hill = [[-1.0, up - 0.2, 18.0], [1.0, up - 0.2, 18.0], [0.0, up - 0.2, 20.0]];
        let points = [0, 2, 1, 1, 2, 3].map(|i| plate[i]).into_iter().chain(wall).chain(hill);
        c.b(0).b(1).h(0).w(0).w(12).h(0).h(4);
        points.for_each(|p| {
            c.f(p[0]).f(p[1]).f(p[2]).h(1).h(0);
        });
        c.w(0);
        c.0
    };
    let heights = |up: f64, as_before: bool| {
        let mut h: Vec<i64> = ground::convert(&ground(up), as_before, false).unwrap().1.iter().flat_map(|f| f.0).map(|p| (p[1] * 100.0).round() as i64).collect();
        h.sort();
        h.dedup();
        h
    };
    // -35 is the hill, 5 the ground that is added around, 500 the foot of the wall
    assert_eq!(heights(-0.15, true), [-35, -15, 5, 500]);
    assert_eq!(heights(-0.15, false), [-35, 0, 5, 500]);
    // everywhere else nothing changes
    assert_eq!(ground::convert(&ground(0.0), false, false).unwrap().0, ground::convert(&ground(0.0), true, false).unwrap().0);
}
#[test]
fn names() {
    for name in ["daisy-cruiser", "Daisy Cruiser", "DAISYCRUISER"] {
        assert_eq!(stadium::find(name).unwrap().name, "Daisy Cruiser");
    }
    assert_eq!(stadium::find("bowser jr playroom").unwrap().id, "bowser-jr-playroom");
    assert!(stadium::find("daisy").err().unwrap().to_string().contains("daisy-cruiser"));
}
#[test]
fn fences_that_players_can_use() {
    let mut c = Out::default();
    c.b(0).b(1).h(0).w(0).w(12).h(0).h(5);
    let mut put = |q: [[f64; 3]; 3], t: usize| {
        q.iter().for_each(|p| {
            c.f(p[0]).f(p[1]).f(p[2]).h(t).h(0);
        });
    };
    put([[-60.0, 0.0, -60.0], [-60.0, 0.0, 120.0], [60.0, 0.0, -60.0]], 1);
    put([[60.0, 0.0, -60.0], [-60.0, 0.0, 120.0], [60.0, 0.0, 120.0]], 1);
    // in fair ground, in foul ground, and one that is right already
    put([[-9.0, 0.0, 90.0], [9.0, 0.0, 90.0], [0.0, -4.0, 90.0]], 5);
    put([[-9.0, 0.0, -20.0], [9.0, 0.0, -20.0], [0.0, -4.0, -20.0]], 0x85);
    put([[20.0, 0.0, 90.0], [30.0, 0.0, 90.0], [25.0, -4.0, 90.0]], 2);
    c.w(0);
    let kinds = |open| {
        let (_, faces) = ground::convert(&c.0, false, open).unwrap();
        faces.iter().filter(|f| f.0.iter().any(|p| p[1] < -3.0)).map(|f| f.1).collect::<Vec<_>>()
    };
    assert_eq!(kinds(false), [5, 0x85, 2]);
    assert_eq!(kinds(true), [2, 0x85, 2]);
}
