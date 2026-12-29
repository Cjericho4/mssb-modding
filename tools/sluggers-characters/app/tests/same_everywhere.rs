//! The parts of the converter that calculate with fractions, on made-up data. The checksums were written down on Linux with an Intel/AMD
//! processor. If Windows or a Mac with its own processor got other digits, two players would get different mods, and this test would fail.
use sluggers::bytes::sha;
use sluggers::clips::{Clip, Pose};
use sluggers::gpc::{Array, Cmd, Normals, Shape, Skin, State};
use sluggers::lists::{Tri, Vert, bending, stiff};
use sluggers::num::*;
use sluggers::pictures::{Img, Kind, compress, over, png, resize_rgba, resize8, spread, with_table};
use sluggers::sluggers::Picture;
use sluggers::thin::Thin;
use std::collections::BTreeMap;

/// Numbers that look random but are the same everywhere.
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }
}
fn bits(v: impl IntoIterator<Item = f64>) -> String {
    sha(&v.into_iter().flat_map(|x| x.to_bits().to_be_bytes()).collect::<Vec<u8>>())[..16].into()
}
fn is(what: &str, got: String, want: &str) {
    assert_eq!(got, want, "{what}: this computer calculates differently");
}

#[test]
fn angles() {
    let mut d = Dice(1);
    let v: Vec<f64> = (0..20000).map(|_| (d.next() - 0.5) * 20.0).collect();
    is("sin", bits(v.iter().map(|x| sin(*x))), "a7ac38b4684fca25");
    is("cos", bits(v.iter().map(|x| cos(*x))), "f5d9e96e63d02870");
    is("acos", bits(v.iter().map(|x| acos(x / 10.0))), "39f9cb4ba206bd0d");
    is("atan2", bits(v.windows(2).map(|x| atan2(x[0], x[1]))), "33f91c29f2ed6500");
    is("root", bits(v.iter().map(|x| x.abs().sqrt())), "29b5522a1f1885fa");
}
#[test]
fn turns() {
    let mut d = Dice(2);
    let mut out = vec![];
    for _ in 0..4000 {
        let mut q = || qunit([0; 4].map(|_| d.next() - 0.5));
        let (a, b) = (q(), q());
        let u = d.next();
        out.extend(slerp(&a, &b, u));
        let m = mm(&qmat(a), &t(&qmat(b)));
        out.extend(matq(&m).map(snap));
        out.extend(inv3(&m).iter().flatten().map(|x| snap(*x)));
    }
    is("turns", bits(out), "db505d429bf53592");
}
fn picture(w: usize, h: usize, seed: u64) -> Picture {
    let mut d = Dice(seed);
    let c: Vec<[f64; 3]> = (0..6).map(|_| [0; 3].map(|_| d.next())).collect();
    let mut p = Picture::new(w, h);
    for (i, px) in p.px.iter_mut().enumerate() {
        let (x, y) = ((i % w) as f64 / w as f64, (i / w) as f64 / h as f64);
        let mut k = |j: usize| ((c[j][0] * x + c[j][1] * y) * 380.0 + c[j][2] * 60.0 + d.next() * 12.0) as u64 as u8;
        let edge = (x - 0.5) * (x - 0.5) + (y - 0.5) * (y - 0.5) < 0.2;
        *px = [k(0), k(1), k(2), if edge { 255 } else { (d.next() * 256.0) as u8 }];
    }
    p
}
#[test]
fn pictures() {
    let p = picture(64, 64, 3);
    is("compression", sha(&compress(&Img::from(&p)))[..16].into(), "0ec4f21499f839d6");
    let small = resize_rgba(&p, 23, 31);
    is("reduction", sha(&small.px.concat())[..16].into(), "071d5fa77f623235");
    is("stretch", sha(&resize8(&p.px.iter().map(|c| c[0]).collect::<Vec<u8>>(), 64, (41, 64), Kind::Box))[..16].into(), "c42a38f2b881faec");
    let ring = spread(&small.px.iter().map(|c| c[3]).collect::<Vec<u8>>(), 23, 2);
    let back = Picture { px: ring.iter().map(|a| [20, 20, 20, *a]).collect(), ..small };
    is("laying over", sha(&over(&small, &back).px.concat())[..16].into(), "6d785e2081d095e2");
    let (px, table) = with_table(&p);
    is("colour table", sha(&[px, table].concat())[..16].into(), "6b91702bb9b49d88");
    assert_eq!(&png(&p)[1..4], b"PNG");
}

/// A bumpy ball with two bones.
fn ball(rings: usize, around: usize) -> Vec<Tri> {
    let at = |i: usize, j: usize| {
        let (a, b) = (PI * i as f64 / rings as f64, 2.0 * PI * (j % around) as f64 / around as f64);
        let r = 1.0 + 0.06 * sin(5.0 * a) * cos(3.0 * b);
        let n = [sin(a) * cos(b), cos(a), sin(a) * sin(b)];
        let share = (0.5 + 0.5 * n[1] * 1.3).clamp(0.0, 1.0);
        let mut bones = vec![];
        if share > 0.0 {
            bones.push((4, share));
        }
        if share < 1.0 {
            bones.push((5, 1.0 - share));
        }
        Vert { pos: scale(n, r), nrm: n, uv: [j as f64 / around as f64, i as f64 / rings as f64], bones }
    };
    let mut out = vec![];
    for i in 0..rings {
        for j in 0..around {
            if i > 0 {
                out.push((1, [at(i, j), at(i, j + 1), at(i + 1, j)]));
            }
            if i + 1 < rings {
                out.push((1, [at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)]));
            }
        }
    }
    out
}
fn all(t: &[Tri]) -> String {
    bits(t.iter().flat_map(|t| &t.1).flat_map(|v| [v.pos.to_vec(), v.nrm.to_vec(), v.uv.to_vec(), v.bones.iter().map(|b| b.1).collect()].concat()))
}
#[test]
fn thinning() {
    let mut t = Thin::new([ball(24, 32), vec![]], &|_, uv| if uv[0] < 0.3 { 3.0 } else { 1.0 }, Place::HOME);
    let before = t.corners();
    t.run(before * 2 / 3);
    let [left, _] = t.parts();
    assert!(t.corners() <= before * 2 / 3 && left.len() > 500);
    is("thinning", all(&left), "5ed13e148500dff9");
}
#[test]
fn lists() {
    let pattern = |width: usize, vcd: u32| Shape {
        name: "x".into(),
        pad8: 0,
        pad16: 0,
        bounds: [0.0; 6],
        points: Array { packed: 0x3A, width, rows: vec![] },
        colours: None,
        uv: vec![Array { packed: 0x3E, width: 2, rows: vec![] }],
        normals: Some(Normals { ambient: 0, array: Array { packed: 0x3E, width, rows: vec![] }, joined: width == 6 }),
        states: vec![State::new(2, vcd)],
        palette: None,
    };
    let looks = |_: usize, _: bool, vcd: u32| vec![State { commands: Some(vec![Cmd::Bp(1)]), ..State::new(2, vcd) }];
    let print = |s: &Shape| sha(format!("{:?}{:?}{:?}{:?}", s.points.rows, s.uv[0].rows, s.normals.as_ref().unwrap().array.rows, s.states).as_bytes())[..16].to_string();
    let t = ball(14, 20);
    let (s, w) = bending(&pattern(6, 2 << 2 | 2 << 4 | 2 << 10), &Skin { shift: 10, ..Default::default() }, &t, &BTreeMap::from([(4, 0), (5, 1)]), &looks).unwrap();
    is("bending mesh", print(&s) + &sha(format!("{w:?}").as_bytes())[..8], "4b7a0ef9c1895032fa413381");
    is("stiff mesh", print(&stiff(&pattern(3, 2 << 2 | 2 << 4 | 2 << 10), &t, &looks).unwrap()), "c6f2fc6e246164b6");
}
#[test]
fn text_of_numbers() {
    // Python and this program must round the same way
    assert_eq!([2.125, 2.375, 0.625, 1.005].map(|x| decimals(x, 2)), [2.12, 2.38, 0.62, 1.0]);
    assert_eq!([0.5, 1.5, 2.5, -0.5].map(round), [0.0, 2.0, 2.0, 0.0]);
    assert_eq!(Clip::default().length(), 0.0);
    assert_eq!(Pose::default().turn, None);
}
/// The functions of the system's own mathematics give other last digits on other systems.
#[test]
fn letters_and_views() {
    use sluggers::font::{Font, Ink, RAJDHANI};
    use sluggers::park::{Object, Part, Picture as Entry};
    use sluggers::view::{Camera, take};
    let mut ink = Ink::new(200, 24);
    ink.write(&Font::new(RAJDHANI), "Luigi's Mansion", [100.0, 18.0], 22.0, 1.3, 194.0);
    is("letters", bits(ink.px.iter().map(|x| snap(*x))), "b900ea9feb1a8262");
    // a level floor with a picture on it, looked at from above
    let mut o = sluggers::bytes::Out::default();
    let p = picture(16, 16, 9);
    o.h(1).zeros(30);
    o.put32(4, 32);
    o.put32(12, 16 << 16 | 16);
    o.0[27] = 14;
    o.bytes(&compress(&Img::from(&p)));
    assert_eq!(Entry::read(&o.0, 0).pixels(&o.0).unwrap().w, 16);
    let corner = |i: u32| {
        let mut c = [0; 10];
        (c[0], c[1], c[2]) = (i, i % 2, i);
        c
    };
    let floor = Object {
        parts: vec![Part {
            mode: 0x374,
            shadow: false,
            ops: vec![0],
            masks: vec![false],
            tex: vec![0],
            tris: vec![[corner(0), corner(1), corner(2)], [corner(2), corner(1), corner(3)]],
        }],
        points: vec![[-20.0, 0.0, -20.0], [-20.0, 0.0, 60.0], [20.0, 0.0, -20.0], [20.0, 0.0, 60.0]],
        colour_format: 0,
        colours: vec![[255, 255], [0x84, 0x10]],
        coords: vec![vec![[0.0, 0.0], [0.0, 8.0], [4.0, 0.0], [4.0, 8.0]]],
    };
    let v = take(&[floor], &o.0, &Camera { eye: [0.0, -10.0, -10.0], look: [0.0, 0.0, 20.0], half: 1.0 }, 64, 40).unwrap();
    // the floor is seen from above, and nothing is above the horizon
    assert!(v.px[36 * 64 + 32] != [0, 0, 0, 255] && v.px[32] == [0, 0, 0, 255]);
    is("view", sha(v.px.as_flattened())[..16].into(), "35f700e739e7eba0");
}
#[test]
fn no_mathematics_from_the_system() {
    for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() {
        let text = std::fs::read_to_string(f.path()).unwrap();
        for name in ["sin", "cos", "tan", "asin", "acos", "atan", "atan2", "sin_cos", "exp", "exp2", "ln", "log2", "log10", "powf", "powi", "cbrt", "hypot", "mul_add"] {
            assert!(!text.contains(&format!(".{name}(")), "{}: use the function from num.rs instead of .{name}()", f.path().display());
        }
    }
}
#[test]
fn no_holes_at_any_number_of_points() {
    // the console leaves out point 255 if the numbers have 8 bits: around that size a mesh must still be complete
    use sluggers::rig::{complete, drawn};
    let pattern = Shape {
        name: "x".into(),
        pad8: 0,
        pad16: 0,
        bounds: [0.0; 6],
        points: Array { packed: 0x3A, width: 3, rows: vec![] },
        colours: None,
        uv: vec![Array { packed: 0x3E, width: 2, rows: vec![] }],
        normals: Some(Normals { ambient: 0, array: Array { packed: 0x3E, width: 3, rows: vec![] }, joined: false }),
        states: vec![State::new(2, 2 << 2 | 2 << 4 | 2 << 10)],
        palette: None,
    };
    let looks = |_: usize, _: bool, vcd: u32| vec![State { commands: Some(vec![]), ..State::new(2, vcd) }];
    let corner = |x: usize, y: usize| Vert { pos: [x as f64 / 256.0, y as f64 / 8.0, 0.0], nrm: [0.0, 0.0, 1.0], uv: [0.0; 2], bones: vec![] };
    for points in [254, 255, 256, 257, 258] {
        // a band of triangles with exactly so many points
        let t: Vec<Tri> = (0..points - 2).map(|i| (0, if i % 2 == 0 { [i, i + 1, i + 2] } else { [i + 1, i, i + 2] }.map(|k| corner(k / 2, k % 2)))).collect();
        let mut s = stiff(&pattern, &t, &looks).unwrap();
        assert_eq!((s.points.rows.len(), drawn(std::slice::from_ref(&s)).unwrap().iter().map(|d| d.corners.len()).sum::<usize>()), (points, points - 2));
        // with short numbers in spite of that, it is noticed
        if points > 255 {
            let all: Vec<[u32; 3]> = drawn(std::slice::from_ref(&s)).unwrap()[0].corners.iter().map(|t| t.map(|c| c.0 as u32)).collect();
            s.states.iter_mut().for_each(|x| x.setting = x.setting & !(3 << 2) | 2 << 2);
            assert!(complete(&s, all.into_iter()).unwrap_err().to_string().contains("holes"), "{points}");
        }
    }
}
