//! The menu pictures: two heads drawn from the finished model, and the name in the letters of the stock names on the player's disc.
use crate::bytes::*;
use crate::clips::{self, Game};
use crate::fail::*;
use crate::gpc;
use crate::job::*;
use crate::num::*;
use crate::pictures::*;
use crate::rig::*;
use crate::sluggers::Picture;
use std::collections::{BTreeMap, HashMap};

// ---- drawing ----

/// Triangles with one picture, ready to be drawn.
struct Draw {
    p: Vec<[V3; 3]>,
    n: Vec<[V3; 3]>,
    uv: Vec<[[f64; 2]; 3]>,
    picture: usize,
    repeat: [u32; 2],
    highlight: Option<usize>,
    cull: u32,
}
/// Rows: to the right, up, towards the viewer.
fn look(side: f64, up: f64) -> M3 {
    let (a, e) = (radians(side), radians(up));
    let f = [sin(a) * cos(e), -sin(e), -cos(a) * cos(e)];
    let r = unit(cross([0.0, -1.0, 0.0], f));
    [r, cross(f, r), f]
}
fn wrap(i: i64, n: i64, mode: u32) -> usize {
    (match mode {
        0 => i.clamp(0, n - 1),
        2 => {
            let i = i.rem_euclid(2 * n);
            if i >= n { 2 * n - 1 - i } else { i }
        }
        _ => i.rem_euclid(n),
    }) as usize
}
/// The colour at a place of a picture, mixed from the four nearest pixels.
fn colour(t: &Picture, u: f64, v: f64, mode: [u32; 2]) -> [f64; 4] {
    let (x, y) = (u * t.w as f64 - 0.5, v * t.h as f64 - 0.5);
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let g = |dx: i64, dy: i64| t.px[wrap(y0 as i64 + dy, t.h as i64, mode[1]) * t.w + wrap(x0 as i64 + dx, t.w as i64, mode[0])].map(|c| c as f64);
    let (a, b, c, d) = (g(0, 0), g(1, 0), g(0, 1), g(1, 1));
    [0, 1, 2, 3].map(|k| (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy)
}
/// Draws on one plain colour, `size` pixels wide and high.
fn render(g: &[Draw], pictures: &[Picture], view: &M3, size: usize, scale_: f64, centre: V3, ground: f64) -> Vec<[u8; 3]> {
    let s = size as f64;
    let centre = mv(view, centre);
    let light = unit(mv(&t(view), [0.35, 0.55, 0.76]));
    let mut depth = vec![-1e9; size * size];
    let mut out = vec![[ground; 3]; size * size];
    for d in g {
        for k in 0..d.p.len() {
            let q = d.p[k].map(|p| {
                let v = sub(mv(view, p), centre);
                [v[0] / scale_ * s + s / 2.0, s / 2.0 - v[1] / scale_ * s, v[2] / scale_ * s]
            });
            let area = (q[1][0] - q[0][0]) * (q[2][1] - q[0][1]) - (q[2][0] - q[0][0]) * (q[1][1] - q[0][1]);
            if area.abs() < 1e-6 || (matches!(d.cull, 1 | 2) && area <= 0.0) {
                continue;
            }
            let range = |c: usize| {
                let (a, z) = (q[0][c].min(q[1][c]).min(q[2][c]), q[0][c].max(q[1][c]).max(q[2][c]));
                (a.max(0.0) as usize, ((z + 2.0).max(0.0) as usize).min(size))
            };
            let ((x0, x1), (y0, y1)) = (range(0), range(1));
            let n = d.n[k].map(|n| scale(n, 1.0 / norm(n).max(1e-9)));
            for y in y0..y1 {
                for x in x0..x1 {
                    let (gx, gy) = (x as f64 + 0.5, y as f64 + 0.5);
                    let b = ((q[1][0] - gx) * (q[2][1] - gy) - (q[2][0] - gx) * (q[1][1] - gy)) / area;
                    let c = ((q[2][0] - gx) * (q[0][1] - gy) - (q[0][0] - gx) * (q[2][1] - gy)) / area;
                    let w = [b, c, 1.0 - b - c].map(snap);
                    let z = snap(w[0] * q[0][2] + w[1] * q[1][2] + w[2] * q[2][2]);
                    let i = y * size + x;
                    if w.iter().any(|w| *w < 0.0) || z <= depth[i] {
                        continue;
                    }
                    let mix = |f: &dyn Fn(usize) -> f64| w[0] * f(0) + w[1] * f(1) + w[2] * f(2);
                    let c = colour(&pictures[d.picture], mix(&|j| d.uv[k][j][0]), mix(&|j| d.uv[k][j][1]), d.repeat);
                    if snap(c[3]) < 128.0 {
                        continue;
                    }
                    let m = [0, 1, 2].map(|a| mix(&|j| n[j][a]));
                    let m = scale(m, 1.0 / norm(m).max(1e-9));
                    let bright = 0.52 + 0.5 * dot(m, light).clamp(0.0, 1.0);
                    let mut rgb = [c[0] * bright, c[1] * bright, c[2] * bright];
                    if let Some(h) = d.highlight {
                        let e = mv(view, m);
                        let h = colour(&pictures[h], 0.5 + 0.5 * e[0], 0.5 - 0.5 * e[1], [0, 0]);
                        rgb = [rgb[0] + h[0], rgb[1] + h[1], rgb[2] + h[2]];
                    }
                    depth[i] = z;
                    out[i] = rgb.map(|x| x.clamp(0.0, 255.0));
                }
            }
        }
    }
    out.into_iter().map(|c| c.map(|x| snap(x) as u8)).collect()
}

/// Round head 52 x 60 and square face 50 x 50, head only, on clear ground.
fn heads(job: &Job, near: &[u8], results: Option<&[u8]>) -> Res<[Picture; 2]> {
    let body = gpc::read_body(near)?;
    let rig = Rig::stock(&body.layout);
    let order = body.layout.order();
    let skin = body.layout.skin as usize;
    let weights = gpc::weights(near, body.shapes[skin].points.rows.len());
    let pictures: Vec<Picture> = gpc::pictures(near).into_iter().map(|(w, h, at)| Picture::cmpr(&near[at..at + w * h / 2], w, h)).collect::<Res<_>>()?;
    let top = rig.ix(job.c["face_from_bone"].as_u64().unwrap_or(9) as u16); // a body that is all head (Blooper) is shown whole
    let mut head = vec![false; rig.joints.len()];
    for i in 0..head.len() {
        head[i] = i == top || rig.joints[i].parent.is_some_and(|p| head[p]);
    }
    // long hair hangs as in the waiting clip instead of sticking out as at rest; the head itself stays straight
    let hang = &job.c["clips"]["hang"];
    let hair = ids(&hang["bones"]);
    let mut pose = Poses::new();
    if let (Some(b), false) = (results, hair.is_empty()) {
        pose = clips::read(b, Game::Baseball)?[0].at(0.0).into_iter().filter(|p| hair.contains(&p.0)).collect();
    }
    let world = rig.pose(&pose);
    let moved: Vec<Place> = world.iter().zip(&rig.rest).map(|(w, r)| w.then(&r.inverse())).collect();
    let flip = Place { r: TURN, t: [0.0; 3] };
    let (mut skins, mut stiff) = (vec![], vec![]);
    for d in drawn(&body.shapes)? {
        let s = &body.shapes[d.mesh];
        let owner = order.iter().position(|i| body.layout.bones[*i].mesh as usize == d.mesh);
        if d.mesh != skin && owner.is_none() {
            continue;
        }
        let point = |i: usize| -> V3 {
            let r = s.points.row(i);
            let p = [r[0], r[1], r[2]];
            if d.mesh != skin {
                return flip.then(&world[owner.unwrap()]).point(p);
            }
            let q = mv(&TURN, p);
            let v = weights[i].iter().fold([0.0; 3], |a, (b, w)| add(a, scale(moved[*b].point(q), *w)));
            let mut v = mv(&TURN, v);
            if !pose.is_empty() {
                // for the small picture only: hanging hair at half length, so the face fills it
                for side in hair.chunks(3) {
                    let w: f64 = side.iter().map(|b| weights[i].iter().filter(|x| x.0 == rig.ix(*b)).map(|x| x.1).sum::<f64>()).sum();
                    let root = mv(&TURN, world[rig.ix(side[0])].t);
                    v = add(v, scale(sub(root, v), 0.5 * w));
                }
            }
            v
        };
        let normal = |i: usize| -> V3 {
            if d.mesh != skin {
                let r = &s.normals.as_ref().unwrap().array.rows[i];
                let m = flip.then(&world[owner.unwrap()]).r;
                return mv(&t(&inv3(&m)), [r[0] as f64, r[1] as f64, r[2] as f64]);
            }
            let r = &s.points.rows[i];
            let q = mv(&TURN, [r[3] as f64, r[4] as f64, r[5] as f64]);
            mv(&TURN, weights[i].iter().fold([0.0; 3], |a, (b, w)| add(a, scale(mv(&moved[*b].r, q), *w))))
        };
        let on = |i: usize| snap(weights[i].iter().filter(|x| head[x.0]).map(|x| x.1).sum::<f64>()) > 0.5;
        let keep: Vec<_> = d.corners.iter().filter(|c| d.mesh != skin || c.iter().all(|v| on(v.0))).collect();
        if keep.is_empty() {
            continue;
        }
        let u = 1.0 / (1u32 << s.uv[0].shift()) as f64;
        let one = Draw {
            p: keep.iter().map(|c| c.map(|v| point(v.0))).collect(),
            n: keep.iter().map(|c| c.map(|v| normal(v.1))).collect(),
            uv: keep.iter().map(|c| c.map(|v| [s.uv[0].rows[v.2][0] as f64 * u, s.uv[0].rows[v.2][1] as f64 * u])).collect(),
            picture: d.picture,
            repeat: d.repeat,
            highlight: d.highlight,
            cull: d.cull,
        };
        if d.mesh == skin { skins.push(one) } else { stiff.push(one) }
    }
    skins.append(&mut stiff);
    if skins.iter().map(|d| d.p.len()).sum::<usize>() < 200 {
        return fault("hardly any head found");
    }
    let clear = |view: M3, w: usize, h: usize| {
        let all: Vec<V3> = skins.iter().flat_map(|d| d.p.iter().flatten()).map(|p| mv(&view, *p)).collect();
        let end = |f: fn(f64, f64) -> f64, from: f64| all.iter().fold([from; 3], |a, v| [0, 1, 2].map(|c| f(a[c], v[c])));
        let (lo, hi) = (end(f64::min, f64::MAX), end(f64::max, f64::MIN));
        let n = 8;
        let size = w.max(h) * n;
        let s = ((hi[0] - lo[0]) / (w as f64 * 0.86)).max((hi[1] - lo[1]) / (h as f64 * 0.86)) * w.max(h) as f64;
        let centre = mv(&t(&view), scale(add(lo, hi), 0.5));
        // on black and on white: the difference shows where nothing is
        let [black, white] = [0.0, 255.0].map(|g| render(&skins, &pictures, &view, size, s, centre, g));
        let (x0, y0) = ((size - w * n) / 2, (size - h * n) / 2);
        let mut p = Picture::new(w * n, h * n);
        for (i, px) in p.px.iter_mut().enumerate() {
            let j = (y0 + i / (w * n)) * size + x0 + i % (w * n);
            let (b, v) = (black[j].map(|x| x as f64), white[j].map(|x| x as f64));
            let a = snap(1.0 - ((v[0] - b[0]) + (v[1] - b[1]) + (v[2] - b[2])) / 3.0 / 255.0);
            let c = |x: f64| if a > 0.01 { (x / a.max(0.01)).clamp(0.0, 255.0) as u8 } else { 0 };
            *px = [c(b[0]), c(b[1]), c(b[2]), (a * 255.0).clamp(0.0, 255.0) as u8];
        }
        // a dark line around
        let ring = spread(&p.px.iter().map(|c| c[3]).collect::<Vec<u8>>(), p.w, (1.2 * n as f64) as usize);
        let back = Picture { px: ring.iter().map(|a| [20, 20, 20, *a]).collect(), ..p };
        resize_rgba(&over(&p, &back), w, h)
    };
    Ok([clear(look(0.0, 3.0), 52, 60), clear(look(35.0, 6.0), 50, 50)])
}

// ---- names ----

const NAMES: &str = "Mario|Luigi|Donkey Kong|Diddy Kong|Peach|Daisy|Yoshi|Baby Mario|Baby Luigi|Bowser|Wario|Waluigi|Koopa Troopa|Toad|Boo|Toadette|Shy Guy|Birdo|Monty Mole|Bowser Jr.|Koopa Paratroopa|Blue Pianta|Red Pianta|Yellow Pianta|Blue Noki|Red Noki|Green Noki|Hammer Bro|Toadsworth|Blue Toad|Yellow Toad|Green Toad|Purple Toad|Magikoopa|Red Magikoopa|Green Magikoopa|Yellow Magikoopa|King Boo|Petey Piranha|Dixie Kong|Goomba|Paragoomba|Red Koopa Troopa|Green Koopa Paratroopa|Blue Shy Guy|Yellow Shy Guy|Green Shy Guy|Black Shy Guy|Dry Bones|Green Dry Bones|Red Dry Bones|Blue Dry Bones|Fire Bro|Boomerang Bro";
const WIDE: usize = 111;
const HIGH: usize = 18;
/// Rows of 16 steps of brightness.
type Ink = Vec<Vec<u8>>;

struct Record {
    pixels: usize,
    table: usize,
    w: usize,
    h: usize,
}
fn record(b: &[u8], i: usize) -> Record {
    let t = at(b, 0);
    let r = t + 4 + i * 32;
    Record { pixels: t + at(b, r), table: t + at(b, r + 4), h: u16be(b, r + 8) as usize, w: u16be(b, r + 10) as usize }
}
fn read_name(b: &[u8], c: usize) -> Ink {
    let r = record(b, if c < 29 { c } else { c + 28 });
    let mut g = vec![vec![0; r.w]; r.h];
    let mut o = r.pixels * 2;
    for (by, bx) in (0..r.h).step_by(8).flat_map(|y| (0..r.w).step_by(8).map(move |x| (y, x))) {
        for (y, x) in (by..by + 8).flat_map(|y| (bx..bx + 8).map(move |x| (y, x))) {
            let v = if o.is_multiple_of(2) { b[o / 2] >> 4 } else { b[o / 2] & 15 };
            o += 1;
            if x < r.w && y < r.h {
                g[y][x] = v;
            }
        }
    }
    g
}
fn usual(c: char) -> f64 {
    match c {
        'i' | 'l' | '.' | 'I' => 3.0,
        'j' => 5.0,
        'r' | 't' => 7.0,
        's' => 8.0,
        'M' | 'w' => 13.0,
        'W' | 'm' => 14.0,
        _ => 9.0,
    }
}
/// Splits a word's columns into its letters: cut where there is least ink, near the usual widths.
fn cuts(ink: &[u32], word: &str) -> Option<Vec<(usize, usize)>> {
    let w = ink.len();
    let letters: Vec<char> = word.chars().collect();
    let k = w as f64 / (letters.iter().map(|c| usual(*c) + 1.0).sum::<f64>() - 1.0);
    type Way = (f64, Option<(usize, usize)>);
    // insertion order matters for equal costs, so a list instead of a map
    let mut best: Vec<Vec<(usize, Way)>> = vec![vec![(0, (0.0, None))]];
    for (n, c) in letters.iter().enumerate() {
        let want = usual(*c) * k;
        let mut next: Vec<(usize, Way)> = vec![];
        for (a, (cost, _)) in best.last().unwrap() {
            for z in a + 2..=w.min(a + (want * 1.6) as usize + 4) {
                if n == letters.len() - 1 && z != w {
                    continue;
                }
                let d = (z - a) as f64 - want;
                let c = cost + d * d * 0.35 + if z == w { 0.0 } else { ink[z] as f64 };
                let to = if z == w { z } else { z + 1 };
                match next.iter_mut().find(|x| x.0 == to) {
                    Some(x) if c < x.1.0 => x.1 = (c, Some((*a, z))),
                    Some(_) => {}
                    None => next.push((to, (c, Some((*a, z))))),
                }
            }
        }
        best.push(next);
    }
    let mut out = vec![];
    let mut b = w;
    for l in best[1..].iter().rev() {
        let cut = l.iter().find(|x| x.0 == b)?.1.1?;
        out.push(cut);
        b = cut.0;
    }
    out.reverse();
    Some(out)
}
/// The best copy of each letter: from names of full size only, the one with the cleanest edges.
fn letters(b: &[u8]) -> HashMap<char, Ink> {
    let mut found: BTreeMap<char, (f64, Ink)> = BTreeMap::new();
    for (c, name) in NAMES.split('|').enumerate() {
        let g = read_name(b, c);
        let ink: Vec<u32> = (0..WIDE).map(|x| g.iter().map(|r| r[x] as u32).sum()).collect();
        let first = ink.iter().position(|x| *x > 0).unwrap();
        let last = ink.iter().rposition(|x| *x > 0).unwrap();
        let words: Vec<&str> = name.split(' ').collect();
        let need: f64 = words.iter().flat_map(|w| w.chars()).map(|c| usual(c) + 1.0).sum();
        if ((last - first + 1) as f64) < need * 0.93 {
            continue; // squeezed names have thinner letters
        }
        let mut gaps: Vec<(usize, usize, usize)> = vec![];
        let mut x = first;
        while x <= last {
            if ink[x] == 0 {
                let e = (x..).find(|e| ink[*e] > 0).unwrap();
                gaps.push((e - x, x, e));
                x = e;
            }
            x += 1;
        }
        gaps.sort_by(|a, b| b.cmp(a));
        gaps.truncate(words.len() - 1);
        gaps.sort_by_key(|g| g.1);
        let mut from = first;
        for (n, word) in words.iter().enumerate() {
            let to = gaps.get(n).map_or(last + 1, |g| g.1);
            for (ch, (p, q)) in word.chars().zip(cuts(&ink[from..to], word).unwrap_or_default()) {
                let side = |x: Option<usize>| x.and_then(|x| ink.get(x)).copied().unwrap_or(0) as f64;
                let edge = side((from + p).checked_sub(1)) + side(Some(from + q)) + ((q - p) as f64 - usual(ch)).abs() * 2.0;
                if found.get(&ch).is_none_or(|f| edge < f.0) {
                    found.insert(ch, (edge, g.iter().map(|r| r[from + p..from + q].to_vec()).collect()));
                }
            }
            from = gaps.get(n).map_or(0, |g| g.2);
        }
    }
    let mut out: HashMap<char, Ink> = found.into_iter().map(|(k, v)| (k, v.1)).collect();
    out.insert(
        '-',
        (0..HIGH)
            .map(|y| {
                vec![
                    if y == 8 || y == 9 {
                        15
                    } else if y == 7 || y == 10 {
                        7
                    } else {
                        0
                    };
                    5
                ]
            })
            .collect(),
    ); // no stock name has one
    out
}
fn write_name(name: &str, font: &HashMap<char, Ink>) -> Res<Ink> {
    let mut g: Ink = vec![vec![]; HIGH];
    for (i, c) in name.chars().enumerate() {
        if c == ' ' {
            g.iter_mut().for_each(|r| r.extend([0; 5]));
            continue;
        }
        let l = font.get(&c).ok_or(Fail::Fault(format!("no letter \"{c}\" in the stock names")))?;
        for (r, l) in g.iter_mut().zip(l) {
            r.extend(l);
            if i + 1 < name.chars().count() {
                r.push(0);
            }
        }
    }
    let w = g[0].len();
    if w > WIDE {
        // too long: squeezed, as the game does with its longest names
        let flat: Vec<u8> = g.iter().flatten().map(|v| v * 17).collect();
        return Ok(resize8(&flat, w, (WIDE, HIGH), Kind::Box).chunks(WIDE).map(|r| r.iter().map(|v| round(*v as f64 / 17.0) as u8).collect()).collect());
    }
    let a = (WIDE - w) / 2;
    Ok(g.into_iter().map(|r| [vec![0; a], r, vec![0; WIDE - w - a]].concat()).collect())
}
/// Two pixels per byte, in tiles of 8 x 8.
fn packed(g: &Ink) -> Vec<u8> {
    let v = |x: usize, y: usize| g.get(y).and_then(|r| r.get(x)).copied().unwrap_or(0);
    let mut out = vec![];
    for (by, bx) in (0..24).step_by(8).flat_map(|y| (0..112).step_by(8).map(move |x| (y, x))) {
        for (y, x) in (by..by + 8).flat_map(|y| (bx..bx + 8).step_by(2).map(move |x| (y, x))) {
            out.push(v(x, y) << 4 | v(x + 1, y));
        }
    }
    out
}

/// Head, name and face in one file, in the form of the game's own menu pictures.
pub fn art(job: &Job, near: &[u8], results: Option<&[u8]>) -> Res<Vec<u8>> {
    let [head, face] = heads(job, near, results)?;
    let b = job.baseball.menu()?;
    let name = write_name(job.c["name"].as_str().unwrap(), &letters(&b))?;
    let r = record(&b, 2);
    let (a1, p1) = with_table(&head);
    let (a2, p2) = with_table(&face);
    let list: [(Vec<u8>, &[u8], usize, usize, usize, usize, usize); 3] =
        [(a1, &p1, 60, 52, 9, 256, 2), (packed(&name), &b[r.table..r.table + 32], HIGH, WIDE, 8, 16, 0), (a2, &p2, 50, 50, 9, 256, 2)];
    let mut o = Out::default();
    o.h(3).h(0).zeros(96);
    for (i, (pixels, table, h, w, kind, colours, table_kind)) in list.into_iter().enumerate() {
        o.align(32);
        let t = o.bytes(table);
        o.align(32);
        let p = o.bytes(&pixels);
        let mut n = Out::default();
        n.w(p).w(t).h(h).h(w).b(0).b(0).b(1).b(1).f(0.0).b(0).b(0).b(0).b(kind).h(colours).b(table_kind).b(0).w(0);
        o.put(4 + 32 * i, &n.0);
    }
    Ok(o.0)
}
