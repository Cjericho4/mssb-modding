//! The six hand files of a character: his own hands, bat and glove, posed as in single frames of his own clips, and the scripts that say
//! when which shape shows. A character without hands (Blooper) gets files that hold only what is held.
use crate::convert::Used;
use crate::fail::*;
use crate::gpc::*;
use crate::job::*;
use crate::lists::{draw, whole};
use crate::num::*;
use crate::rig::*;
use crate::skeleton::Skeleton;
use crate::sluggers::{Corner, Mesh, Model};
use crate::table::{Bank, Source, releases, table};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

const FLIP: M3 = TURN; // axes of a Super Sluggers hand -> of a hand in the older game
const SIDE: M3 = [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]]; // left hand <-> right hand
const STEP: f64 = 2048.0;
const LIMIT: usize = 41904;

// ---- scripts: key lists, where the ball shows, the glove ----

/// Per row of a script: the animation file and its number of clips.
const ROWS: [(usize, usize); 6] = [(2, 30), (3, 16), (4, 45), (5, 12), (6, 2), (7, 12)];
const HOLD: usize = 0x4000;
const BALL: usize = 0x2000; // the game puts the ball there if he has it
const END: f64 = 9999.0;

fn flat(flag: usize, shape: u8) -> Entry {
    Entry { length: 100, keys: vec![(flag, 100, shape), (100 | flag, 100, shape)] }
}
struct Scripts {
    script: Script,
    known: HashMap<(u8, usize), i8>,
}
impl Scripts {
    fn new() -> Scripts {
        Scripts { script: Script { entries: vec![], rows: ROWS.iter().map(|r| vec![0; r.1]).collect() }, known: HashMap::new() }
    }
    fn put(&mut self, row: usize, i: usize, e: Entry) {
        let (shape, flag) = (e.keys[0].2, e.keys[0].0 & 0xF000);
        let next = self.script.entries.len() as i8;
        self.script.rows[row][i] = if e.keys.iter().all(|k| (k.2, k.0 & 0xF000) == (shape, flag)) {
            // one shape all the time: shared
            let entries = &mut self.script.entries;
            *self.known.entry((shape, flag)).or_insert_with(|| {
                entries.push(flat(flag & BALL, shape));
                next
            })
        } else {
            self.script.entries.push(e);
            next
        };
    }
    fn done(self) -> Res<Script> {
        if self.script.entries.len() > 127 { fault("a hand script is too long") } else { Ok(self.script) }
    }
}
/// `path`: shape per unit of time. `windows`: (from, to, true = the ball's shape, false = a flag for the game).
fn keys(path: &[u8], length: f64, looped: bool, windows: &[(f64, f64, bool)]) -> Entry {
    let mut l = round(length) as usize;
    let mut k: Vec<(usize, u8, usize)> = vec![(0, path[0], 0)];
    for t in 1..path.len() {
        if path[t] != path[t - 1] {
            let a = t.saturating_sub(2).max(k.last().unwrap().0 + 1);
            if a < t {
                k.push((a, path[t - 1], 0));
            }
            k.push((t, path[t], 0));
        }
    }
    if k.last().unwrap().0 < l {
        k.push((l, *path.last().unwrap(), 0));
    }
    for (from, to, ball) in windows {
        let (a, z) = (round(*from) as usize, round(to.min(l as f64)) as usize);
        let at = |t: usize| path[t.min(path.len() - 1)];
        let flag = if *ball { 0 } else { BALL };
        let mut out: Vec<_> = k.iter().copied().filter(|x| x.0 < a).collect();
        out.push((a, if *ball { 1 } else { at(a) }, if a > 0 { HOLD } else { 0 } | flag));
        if !ball {
            out.extend(k.iter().filter(|x| x.0 > a && x.0 < z).map(|x| (x.0, x.1, x.2 | BALL)));
        }
        if z >= l {
            let last = *out.last().unwrap();
            out.push((l, last.1, last.2 & !HOLD));
        } else {
            out.push((z, at(z), HOLD));
            out.extend(k.iter().filter(|x| x.0 > z));
        }
        k = out;
    }
    if !looped {
        // hold the last pose: scripts always repeat, clips do not
        let last = *k.last().unwrap();
        k.push((l + 600, last.1, last.2 & BALL));
        l += 600;
    }
    Entry { length: l, keys: k.into_iter().map(|(t, s, f)| (t | f, 100, s)).collect() }
}
/// When the throwing hand holds the ball.
fn hold(row: usize, i: usize, release: &[f64; 3]) -> Vec<(f64, f64, bool)> {
    match (row, i) {
        (3, 0 | 7 | 8 | 9) => vec![(0.0, END, true)],
        (3, 1) => vec![(0.0, 50.0, true)],
        (3, 3) => vec![(0.0, 30.0, true)],
        (2, 0..=11) => vec![(0.0, END, false)],
        (2, 17..=25) => vec![(10.0, END, false)],
        (2, 29..=31) => vec![(0.0, release[i - 29], true)],
        _ => vec![],
    }
}
fn glove_entry(row: usize, i: usize, length: f64, looped: bool) -> Entry {
    let l = round(length) as usize;
    let k = |t: usize, s: u8| (t, 100, s);
    match (row, i) {
        (2, 17..=25) => {
            let mut keys = vec![k(0, 0), k(3 | HOLD | BALL, 1), k(10 | HOLD, 1), k(l, 0)];
            if !looped {
                keys.push(k(l + 600, 0));
            }
            Entry { length: if looped { l } else { l + 600 }, keys }
        }
        (2, 27) => Entry { length: if looped { l } else { l + 600 }, keys: vec![k(0, 0), k(10 | HOLD | BALL, 1), k(l | BALL, 1), k((l + 600) | BALL, 1)] },
        (2, 12 | 13 | 14 | 26 | 33 | 34 | 37..=44) => flat(BALL, 0),
        (3, _) => flat(0, 1),
        _ => flat(0, 0),
    }
}

// ---- pieces ----

type Ids = (usize, usize, usize); // point, direction, picture place
#[derive(Clone)]
struct Piece {
    shapes: Vec<Vec<V3>>,
    n: Vec<V3>,
    uv: Vec<[f64; 2]>,
    t: Vec<[Ids; 3]>,
    slot: u32,
    repeat: bool,
    highlight: Option<u32>,
}
impl Piece {
    fn mirrored(&self, flip: bool) -> Piece {
        let side = |v: &V3| [v[0], -v[1], v[2]];
        Piece {
            shapes: self.shapes.iter().map(|s| s.iter().map(side).collect()).collect(),
            n: self.n.iter().map(side).collect(),
            uv: self.uv.iter().map(|u| if flip { [1.0 - u[0], u[1]] } else { *u }).collect(),
            t: self.t.iter().map(|t| [t[2], t[1], t[0]]).collect(),
            ..self.clone()
        }
    }
    fn scaled(mut self, k: f64) -> Piece {
        self.shapes.iter_mut().flatten().for_each(|v| *v = scale(*v, k));
        self
    }
}
fn hidden(at: V3, n: usize) -> Vec<V3> {
    vec![at.map(|x| round(x * STEP) / STEP); n]
}
fn short(x: f64) -> i32 {
    whole(x * 16384.0).clamp(-32768, 32767)
}
/// The game's own ball, as the stock hand file holds it -> centred points, directions, picture places, triangles, centre.
fn stock_ball(h: &HandFile, shape: usize) -> Res<(Piece, V3)> {
    let s = &h.shape;
    let mut rows = s.points.rows.clone();
    let mut i = 0;
    for (a, n) in &h.target.runs {
        for j in 0..*n {
            rows[a + j] = h.target.shapes[shape][i].to_vec();
            i += 1;
        }
    }
    let k = 1.0 / (1u32 << s.points.shift()) as f64;
    let ball: Vec<[Ids; 3]> = drawn(std::slice::from_ref(s))?.iter().filter(|d| d.picture == 0).flat_map(|d| d.corners.iter().map(|t| [t[1], t[2], t[0]])).collect();
    let used = |f: &dyn Fn(&Ids) -> usize| ball.iter().flatten().map(f).collect::<BTreeSet<usize>>().into_iter().collect::<Vec<usize>>();
    let (ps, ns, us) = (used(&|v| v.0), used(&|v| v.1), used(&|v| v.2));
    let p: Vec<V3> = ps.iter().map(|i| [0, 1, 2].map(|c| rows[*i][c] as f64 * k)).collect();
    let end = |f: fn(f64, f64) -> f64, from: f64| p.iter().fold([from; 3], |a, v| [0, 1, 2].map(|c| f(a[c], v[c])));
    let centre = scale(add(end(f64::min, f64::MAX), end(f64::max, f64::MIN)), 0.5);
    let at = |l: &[usize], x: usize| l.binary_search(&x).unwrap();
    let normals = &s.normals.as_ref().ok_or(Fail::Fault("a ball without directions".into()))?.array.rows;
    let piece = Piece {
        shapes: vec![p.iter().map(|v| sub(*v, centre)).collect()],
        n: ns.iter().map(|i| [0, 1, 2].map(|c| normals[*i][c] as f64)).collect(),
        uv: us.iter().map(|i| [s.uv[0].rows[*i][0] as f64 / 16384.0, s.uv[0].rows[*i][1] as f64 / 16384.0]).collect(),
        t: ball.iter().map(|t| t.map(|v| (at(&ps, v.0), at(&ns, v.1), at(&us, v.2)))).collect(),
        slot: 0,
        repeat: true,
        highlight: None,
    };
    Ok((piece, centre))
}
/// The ball in the glove comes from Donkey Kong's file, and there it is as big as his glove needs it. Every other glove gets it in proportion:
/// how much smaller, for a glove with these points.
fn ball_for<'a>(glove: impl Iterator<Item = &'a V3>) -> f64 {
    const DONKEY_KONG: f64 = 1.108; // length of his closed glove
    let (lo, hi) = glove.fold((f64::MAX, f64::MIN), |a, v| (a.0.min(v[0]), a.1.max(v[0])));
    ((hi - lo) / DONKEY_KONG).min(1.0)
}
/// One hand file from pieces, on the pattern of a stock one. `every`: also store directions that no triangle uses.
fn assemble(name: &str, pieces: &[Piece], script: &Script, pattern: &HandFile, every: bool) -> Res<Vec<u8>> {
    let mut s = pattern.shape.clone();
    let shapes = pieces[0].shapes.len();
    let (mut points, mut normals, mut uvs): (Vec<Vec<i32>>, Vec<Vec<i32>>, Vec<Vec<i32>>) = Default::default();
    let id = |list: &mut Vec<Vec<i32>>, known: &mut HashMap<Vec<i32>, usize>, v: Vec<i32>| {
        *known.entry(v.clone()).or_insert_with(|| {
            list.push(v);
            list.len() - 1
        })
    };
    let (mut known_n, mut known_u) = (HashMap::new(), HashMap::new());
    let mut targets = vec![];
    let mut placed = vec![];
    for p in pieces {
        let first = points.len();
        let raw: Vec<Vec<[i32; 3]>> = p.shapes.iter().map(|s| s.iter().map(|v| v.map(|x| whole(x * STEP))).collect()).collect();
        points.extend(raw[0].iter().map(|v| v.to_vec()));
        let used: BTreeSet<usize> = p.t.iter().flatten().map(|v| v.1).collect();
        let n: Vec<usize> =
            (0..p.n.len()).map(|i| if every || used.contains(&i) { id(&mut normals, &mut known_n, unit(p.n[i]).map(short).to_vec()) } else { usize::MAX }).collect();
        // points that are not at the same place in every shape
        let moving: Vec<usize> = (0..raw[0].len()).filter(|i| raw.iter().any(|v| v[*i] != raw[0][*i])).collect();
        if !moving.is_empty() {
            let mut runs: Vec<(usize, usize)> = vec![];
            for i in &moving {
                match runs.last_mut() {
                    Some(r) if r.0 + r.1 == first + i => r.1 += 1,
                    _ => runs.push((first + i, 1)),
                }
            }
            targets.push(Target { runs, shapes: raw.iter().map(|v| moving.iter().map(|i| v[*i]).collect()).collect() });
        }
        placed.push((p, first, n));
    }
    let mut corners: Vec<Vec<[Vec<u32>; 3]>> = vec![];
    for (p, first, n) in &placed {
        let mut one = |v: Ids| {
            let u = id(&mut uvs, &mut known_u, p.uv[v.2].map(short).to_vec());
            let mut c = vec![(v.0 + first) as u32, n[v.1] as u32, 0, u as u32];
            if p.highlight.is_some() {
                c.push(0);
            }
            c
        };
        corners.push(p.t.iter().map(|t| [one(t[0]), one(t[1]), one(t[2])]).collect());
    }
    let wide = |n: usize| if n > 256 { 3 } else { 2 };
    s.states.clear();
    for ((p, first, _), t) in placed.iter().zip(&corners) {
        let repeat = if p.repeat { 0x110000 } else { 0 };
        s.states.push(State::new(1, 0x15000000 | repeat | p.slot));
        if let Some(h) = p.highlight {
            s.states.push(State::new(1, 0x15002000 | h));
        }
        s.states.push(State { pad8: if p.highlight.is_some() { 228 } else { 0 }, ..State::new(3, 1) });
        // the console skips a point with the number 255 if the numbers have 8 bits. Directions and picture places may use it
        let points = if first + p.shapes[0].len() > 255 { 3 } else { 2 };
        let vcd = points << 2 | wide(normals.len()) << 4 | 2 << 6 | wide(uvs.len()) << 10 | if p.highlight.is_some() { 2 << 12 } else { 0 };
        let mut c = [0xFE00C000, 0x4000, 0xFE00FFE3].map(Cmd::Bp).to_vec();
        c.extend(draw(t));
        s.states.push(State { commands: Some(c), ..State::new(2, vcd) });
    }
    let b = &pieces[0].shapes[0];
    s.bounds = std::array::from_fn(|k| b.iter().map(|v| v[k / 2]).fold(if k % 2 == 0 { f64::MAX } else { f64::MIN }, if k % 2 == 0 { f64::min } else { f64::max }));
    s.points = Array { packed: 0x30 | 11, width: 3, rows: points };
    s.normals.as_mut().ok_or(Fail::Fault("a pattern without directions".into()))?.array = Array { packed: 0x3E, width: 3, rows: normals };
    s.colours.iter_mut().for_each(|c| c.2.truncate(1));
    s.uv[0] = Array { packed: 0x3E, width: s.uv[0].width, rows: uvs };
    s.uv[1].rows = vec![vec![0, 0]];
    s.name = name.into();
    s.palette = s.palette.map(|p| (format!("{name}.tpl"), p.1));
    complete(&s, corners.iter().flatten().map(|t| [0, 1, 2].map(|k| t[k][0])))?;
    let layout = Layout { name: format!("{name}.gpc"), ..pattern.layout.clone() };
    let out = write_hand(&layout, &s, shapes, &targets, script)?;
    if out.len() > LIMIT { fault("a hand file is too big") } else { Ok(out) }
}

/// Points, directions and triangles of a baked hand or glove.
#[derive(Clone)]
struct Baked {
    p: Vec<V3>,
    n: Vec<V3>,
    uv: Vec<[f64; 2]>,
    t: Vec<[Ids; 3]>,
}

pub struct Hands<'a> {
    job: &'a Job<'a>,
    c: &'a Value,
    rig: &'a Rig,
    far: Rc<Model>,
    /// Hand joint, the joints below it, and those that clips move: left and right.
    root: [usize; 2],
    below: [Vec<usize>; 2],
    moved: [Vec<usize>; 2],
    table: BTreeMap<usize, Bank>,
}

impl<'a> Hands<'a> {
    fn new(job: &'a Job<'a>, k: &'a Skeleton) -> Res<Self> {
        let rig = &k.source;
        let root = [0x13, 0x19].map(|t| rig.ix(t));
        let below = root.map(|r| {
            let mut o: Vec<usize> = vec![];
            for (i, j) in rig.joints.iter().enumerate() {
                if j.parent.is_some_and(|p| p == r || o.contains(&p)) && j.id != 2 && j.id != 3 {
                    o.push(i);
                }
            }
            o
        });
        let fingers = |first: u16, from: std::ops::Range<u16>| std::iter::once(first).chain(from).filter_map(|t| rig.find(t)).collect::<Vec<usize>>();
        Ok(Hands { c: &job.c["hands"], far: job.own(1)?, table: table(job)?, job, rig, root, below, moved: [fingers(0x14, 0x50..0x5E), fingers(0x1A, 0x5E..0x6C)] })
    }
    /// Turns of the finger joints at a moment of a clip.
    fn fingers(&self, file: usize, clip: usize, time: f64, side: usize) -> Res<Vec<M3>> {
        let p = poses(self.job.clips(file)?[clip].at(time));
        Ok(self.moved[side].iter().map(|i| p.get(&self.rig.joints[*i].id).and_then(|c| c.turn).map_or(self.rig.joints[*i].r, qmat)).collect())
    }
    fn turn(&self, side: usize, fingers: &[M3], i: usize) -> M3 {
        self.moved[side].iter().position(|x| *x == i).map_or(self.rig.joints[i].r, |k| fingers[k])
    }
    /// The turns that give the mirrored hand on the other side.
    fn mirrored(&self, f: &[M3]) -> Vec<M3> {
        let n = self.rig.joints.len();
        let (mut wr, mut wl, mut rr, mut rl) = (vec![EYE; n], vec![EYE; n], vec![EYE; n], vec![EYE; n]);
        let mut out = vec![];
        for (r, l) in self.below[1].iter().zip(&self.below[0]) {
            let (pr, pl) = (self.rig.joints[*r].parent.unwrap(), self.rig.joints[*l].parent.unwrap());
            rr[*r] = mm(&rr[pr], &self.rig.joints[*r].r);
            rl[*l] = mm(&rl[pl], &self.rig.joints[*l].r);
            wr[*r] = mm(&wr[pr], &self.turn(1, f, *r));
            let away = mm(&wr[*r], &t(&rr[*r]));
            wl[*l] = mm(&mm(&mm(&SIDE, &away), &SIDE), &rl[*l]);
            if self.moved[0].contains(l) {
                out.push(mm(&t(&wl[pl]), &wl[*l]));
            }
        }
        out
    }
    /// The recipe's shape: (0 left or 1 right hand, finger turns).
    fn shape(&self, k: usize) -> Res<(usize, Vec<M3>)> {
        let s = &self.c["shapes"][k.to_string()];
        let (side, file, clip, frame) = (usize::from(s[0] == "R"), u(&s[1]), u(&s[2]), u(&s[3]));
        let l = self.job.clips(file)?[clip].length();
        let n = 2.max(l as usize + 1);
        Ok((side, self.fingers(file, clip, l * frame as f64 / (n - 1) as f64, side)?))
    }
    /// The left hand of a model with these finger turns, in the axes of the older game's hand bone.
    fn bake(&self, m: &Model, fingers: &[M3]) -> Baked {
        let mut w: Vec<Place> = vec![];
        for (i, j) in self.rig.joints.iter().enumerate() {
            let local = Place { r: self.turn(0, fingers, i), t: j.t };
            w.push(j.parent.map_or(local, |p| w[p].then(&local)));
        }
        let inv = w[self.root[0]].inverse();
        let k: Vec<Place> = w.iter().zip(&self.rig.rest).map(|(w, r)| inv.then(w).then(&r.inverse())).collect();
        let mesh = &m.meshes[0];
        let hands: Vec<_> = mesh.groups.iter().filter(|g| g.hand().is_some()).collect();
        let kinds: BTreeSet<_> = hands.iter().map(|g| g.hand()).collect();
        let left = hands.iter().find(|g| g.hand() == Some('L'));
        let faces: Vec<[Corner; 3]> = match left {
            Some(g) if kinds.len() == 2 => g.faces.clone(),
            _ => {
                // one group for both hands: the triangles that hang on this side
                let mine = |c: &Corner| m.skin[c.p as usize].iter().any(|(b, a)| *a > 0 && (*b == self.root[0] || self.below[0].contains(b)));
                hands.iter().flat_map(|g| g.faces.iter().copied()).filter(|t| t.iter().all(mine)).collect()
            }
        };
        self.baked(mesh, &faces, |v| {
            let total: u32 = m.skin[v].iter().map(|x| x.1).sum();
            let (mut p, mut n) = ([0.0; 3], [0.0; 3]);
            for (b, a) in &m.skin[v] {
                let a = *a as f64 / total as f64;
                p = add(p, scale(k[*b].point(mesh.points[v]), a));
                n = add(n, scale(mv(&k[*b].r, mesh.normals[v]), a));
            }
            (mv(&FLIP, p), unit(mv(&FLIP, n)))
        })
    }
    fn baked(&self, mesh: &Mesh, faces: &[[Corner; 3]], at: impl Fn(usize) -> (V3, V3)) -> Baked {
        let used: Vec<usize> = faces.iter().flatten().flat_map(|c| [c.p as usize, c.n.unwrap_or(c.p) as usize]).collect::<BTreeSet<_>>().into_iter().collect();
        let (p, n) = used.iter().map(|v| at(*v)).unzip();
        let ix = |v: u16| used.binary_search(&(v as usize)).unwrap();
        let t = faces.iter().map(|t| t.map(|c| (ix(c.p), ix(c.n.unwrap_or(c.p)), c.t.unwrap_or(0) as usize))).collect();
        Baked { p, n, uv: mesh.uv[0].clone(), t }
    }
    /// Shape `k` as a left hand. Always from the left hand's mesh, so that all shapes have the same triangles.
    fn left(&self, k: usize) -> Res<Baked> {
        let (side, f) = self.shape(k)?;
        Ok(self.bake(&self.far, &if side == 1 { self.mirrored(&f) } else { f }))
    }
    /// Places of all finger joints in the hand, the right hand mirrored onto the left.
    fn joints(&self, side: usize, f: &[M3]) -> Vec<V3> {
        let mut w = vec![Place::HOME; self.rig.joints.len()];
        self.below[side]
            .iter()
            .map(|i| {
                let j = &self.rig.joints[*i];
                w[*i] = w[j.parent.unwrap()].then(&Place { r: self.turn(side, f, *i), t: j.t });
                let p = mv(&FLIP, w[*i].t);
                if side == 1 { [p[0], -p[1], p[2]] } else { p }
            })
            .collect()
    }

    // ---- which shape when ----

    /// What fills a clip: length, repeats, and at a time: (file, clip, time), or None for the base character's movement.
    #[allow(clippy::type_complexity)]
    fn clip(&self, row: usize, i: usize) -> Res<(f64, bool, Vec<Option<(usize, usize, f64)>>)> {
        let file = ROWS[row].0;
        let bank = self.job.bank(if file == 7 { 15 } else { file })?;
        let stock = bank[i].length();
        let Some(e) = self.table[&if file == 7 { 16 } else { file }].get(&i).cloned().flatten() else {
            let l = if stock == 0.0 { 40.0 } else { stock };
            return Ok((l.max(1.0), true, vec![Some((12, 0, 0.0)); round(l.max(1.0)) as usize + 1]));
        };
        let source = |s: Source| -> Res<f64> {
            Ok(match s {
                Source::Own(f, c) => self.job.clips(f)?[c].length(),
                Source::Base(..) => stock,
                Source::Mix(..) => 30.0,
            })
        };
        let l = match e.length {
            Some(l) if l != 0.0 => l,
            _ => source(e.parts[0].src)?,
        };
        let mut maps = vec![];
        for p in &e.parts {
            maps.push(if p.map.is_empty() { vec![(0.0, 0.0), (l, source(p.src)?)] } else { p.map.clone() });
        }
        let at = |d: f64| {
            let i = (0..maps.len()).rev().find(|i| *i == 0 || maps[*i][0].0 <= d).unwrap();
            let (x, y): (Vec<f64>, Vec<f64>) = maps[i].iter().copied().unzip();
            match e.parts[i].src {
                Source::Own(f, c) | Source::Mix((f, c), ..) => Some((f, c, interp(d, &x, &y))),
                Source::Base(..) => None,
            }
        };
        let long = l.max(1.0);
        Ok((long, e.looped, (0..=round(long) as usize).map(|d| at(d as f64)).collect()))
    }
    /// The best shape for every unit of time: distance of the joints, plus a price for changing.
    fn track(&self, at: &[Option<(usize, usize, f64)>], side: usize, shapes: &[Vec<V3>]) -> Res<Vec<u8>> {
        const FREE: [u8; 9] = [0, 4, 5, 6, 7, 8, 9, 10, 11];
        if at[0].is_none() {
            return Ok(vec![7; at.len()]);
        }
        let mut cost: Vec<f64> = vec![];
        let mut back: Vec<Vec<usize>> = vec![];
        let first = |c: &[f64]| (0..c.len()).fold(0, |b, i| if c[i] < c[b] { i } else { b });
        for x in at {
            let (f, c, t) = x.ok_or(Fail::Fault("a clip mixes own and base movement".into()))?;
            let j = self.joints(side, &self.fingers(f, c, t, side)?);
            let e = FREE.map(|s| {
                let d: f64 = j
                    .iter()
                    .zip(&shapes[s as usize])
                    .map(|(a, b)| {
                        let d = sub(*a, *b);
                        dot(d, d)
                    })
                    .sum();
                snap((d / j.len() as f64).sqrt())
            });
            if cost.is_empty() {
                cost = e.to_vec();
                continue;
            }
            let j = first(&cost);
            let change = cost[j] + 0.05;
            back.push((0..9).map(|i| if cost[i] <= change { i } else { j }).collect());
            cost = (0..9).map(|i| snap(cost[i].min(change) + e[i])).collect();
        }
        let mut k = first(&cost);
        let mut path = vec![FREE[k]];
        for b in back.iter().rev() {
            k = b[k];
            path.push(FREE[k]);
        }
        path.reverse();
        Ok(path)
    }
    /// A = the left hand, B = the right one, which throws in the field; the other way round for left-handers. G = the glove. In the batting
    /// clips most hold the bat with the left hand, Wiggler and Tiny Kong with the right one (`"hand": "R"` in the recipe): the hand whose
    /// fingers stay closed in all of them.
    fn scripts(&self) -> Res<[Script; 3]> {
        let c = &self.c["bat"];
        let release = if self.c["release"].is_array() { v3(&self.c["release"]) } else { releases(self.job) };
        let shapes: Vec<Vec<V3>> = (0..12).map(|k| self.shape(k).map(|(s, f)| self.joints(s, &f))).collect::<Res<_>>()?;
        let loose: Vec<(usize, usize)> = list(&c["loose_clips"]).iter().map(|x| (u(&x[0]), u(&x[1]))).collect();
        let (mut a, mut b, mut g) = (Scripts::new(), Scripts::new(), Scripts::new());
        a.put(0, 0, flat(0, 0));
        for (row, (_, n)) in ROWS.into_iter().enumerate() {
            for i in 0..n {
                let (l, looped, at) = self.clip(row, i)?;
                if row == 0 {
                    // the bat in one hand, the fingers of the other one as they are
                    let held = at.iter().map(|s| if s.is_some_and(|s| loose.contains(&(s.0, s.1)) && s.2 < f(&c["loose_until"])) { 3 } else { 2 }).collect::<Vec<u8>>();
                    let mut e = keys(&held, l, looped, &[]);
                    if held.contains(&3) {
                        // the bat slides from the loose place into the grip
                        let when = |k: usize| at.iter().position(|s| s.is_some_and(|s| s.2 >= f(&c["slide"][k]))).unwrap();
                        let end = round(l) as usize + 600;
                        e = Entry { length: end, keys: vec![(0, 100, 3), (when(0), 100, 3), (when(1), 100, 2), (end, 100, 2)] };
                    }
                    let side = self.bat_side();
                    let free = keys(&self.track(&at, 1 - side, &shapes)?, l, looped, &[]);
                    let (left, right) = if side == 1 { (free, e) } else { (e, free) };
                    b.put(row, i, right);
                    a.put(row, i, left);
                    g.put(row, i, glove_entry(row, i, l, looped));
                    continue;
                }
                let right = self.track(&at, 1, &shapes)?;
                if (2..=4).contains(&row) {
                    b.put(row, i, keys(&right, l, looped, &hold(row, i, &release)));
                    a.put(row, i, flat(0, 0));
                } else {
                    b.put(row, i, keys(&right, l, looped, &[]));
                    a.put(row, i, keys(&self.track(&at, 0, &shapes)?, l, looped, &[]));
                }
                g.put(row, i, glove_entry(row, i, l, looped));
            }
        }
        Ok([a.done()?, b.done()?, g.done()?])
    }

    // ---- the pieces ----

    fn slot(&self, name: &str) -> u32 {
        u(&self.c["texture_slots"][name]) as u32
    }
    fn round(&self) -> bool {
        self.c["wrist"]["style"] == "round"
    }
    /// How big the wrist is, compared with Funky Kong's, for whom the round end was made.
    fn wrist_size(&self) -> f64 {
        self.c["wrist"]["size"].as_f64().unwrap_or(1.0)
    }
    /// The hand with the bat: 0 left, 1 right.
    fn bat_side(&self) -> usize {
        usize::from(self.c["bat"]["hand"] == "R")
    }
    /// The bat in the hand, as in a moment of a batting clip. From the right hand it is mirrored onto the left, like the fingers.
    fn bat(&self, m: &Model, v: &Value) -> Res<(Vec<V3>, Vec<V3>)> {
        let joint = 2 + self.bat_side() as u16;
        let p = poses(self.job.clips(7)?[u(&v[0])].at(f(&v[1]))).get(&joint).copied().unwrap_or_default();
        let j = &self.rig.joints[self.rig.ix(joint)];
        let at = Place { r: p.turn.map_or(j.r, qmat), t: p.place.unwrap_or(j.t) };
        let x = &m.meshes[0];
        let side = |p: V3| if joint == 3 { [p[0], -p[1], p[2]] } else { p };
        Ok((x.points.iter().map(|p| side(mv(&FLIP, at.point(*p)))).collect(), x.normals.iter().map(|n| side(mv(&FLIP, mv(&at.r, *n)))).collect()))
    }
    /// A hand of Super Sluggers reaches 0.25 behind the wrist, blended onto the forearm. A stiff hand cannot do that: once the wrist
    /// bends, the open end sticks out of the sleeve. So the hidden ring goes on a ball about the wrist that carries on the hand's own wrist.
    fn trimmed(&self, p: &[V3]) -> Vec<V3> {
        if !self.round() {
            return p.to_vec();
        }
        // smaller inside a wrist that belongs to the body
        let hidden = if self.job.c["body"]["wrist"].is_u64() { 0.75 } else { 1.0 };
        let z = self.wrist_size();
        let mut ring: Vec<(f64, f64)> = p.iter().filter(|v| v[0] > -0.05 * z && v[0] < 0.05 * z).map(|v| (atan2(v[2], v[1]), norm(*v))).collect();
        ring.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (first, last) = (ring[0], ring[ring.len() - 1]);
        let mut x = vec![last.0 - 2.0 * PI];
        let mut y = vec![last.1];
        ring.iter().chain([&(first.0 + 2.0 * PI, first.1)]).for_each(|r| {
            x.push(r.0);
            y.push(r.1);
        });
        p.iter()
            .map(|v| {
                if v[0] >= -0.15 * z {
                    return *v;
                }
                let a = atan2(v[2], v[1]);
                let r = interp(a, &x, &y);
                let k = (r * r - 0.09 * z * (0.09 * z)).max(0.04 * z * (0.04 * z)).sqrt() * hidden;
                [-0.09 * z, k * cos(a), k * sin(a)]
            })
            .collect()
    }
    /// The hand's picture fades to black at the hidden end. With that end pulled in, only the first part of the fade is kept.
    fn trimmed_uv(&self, h: &Baked) -> Vec<[f64; 2]> {
        let rear = |v: &Ids| h.p[v.0][0] < -0.15 * self.wrist_size();
        let hidden: BTreeSet<usize> = h.t.iter().flatten().filter(|v| rear(v)).map(|v| v.2).collect();
        let edge: Vec<f64> = h.t.iter().filter(|t| t.iter().any(rear)).flat_map(|t| t.iter().filter(|v| !rear(v)).map(|v| h.uv[v.2][1])).collect();
        let near = edge.iter().sum::<f64>() / edge.len() as f64;
        h.uv.iter().enumerate().map(|(i, x)| if hidden.contains(&i) { [x[0], near + (x[1] - near) * 0.2] } else { *x }).collect()
    }
    /// Closes the open end with one more ring and a tip.
    fn closed(&self, shapes: &mut [Vec<V3>], n: &mut Vec<V3>, uv: &mut Vec<[f64; 2]>, t: &mut Vec<[Ids; 3]>, before: &[V3]) {
        let (b, z) = (shapes[0].clone(), self.wrist_size());
        let mut rear: Vec<usize> = (0..before.len()).filter(|i| before[*i][0] < -0.15 * z).collect();
        rear.sort_by(|i, j| atan2(b[*i][2], b[*i][1]).total_cmp(&atan2(b[*j][2], b[*j][1])));
        let place: HashMap<usize, usize> = t.iter().flatten().map(|v| (v.0, v.2)).collect();
        let (v0, n0, u0, k) = (b.len(), n.len(), uv.len(), rear.len());
        let mut add_: Vec<V3> = rear
            .iter()
            .map(|i| {
                let (v, r) = (b[*i], norm(b[*i]));
                let flat = (v[1] * v[1] + v[2] * v[2]).sqrt();
                let w = (r * r - 0.15 * z * (0.15 * z)).max(0.03 * z * (0.03 * z)).sqrt();
                [-0.15 * z, v[1] / flat * w, v[2] / flat * w]
            })
            .collect();
        n.iter_mut().for_each(|x| *x = unit(*x));
        for v in t.iter().flatten().filter(|v| rear.contains(&v.0)) {
            n[v.1] = unit(b[v.0]);
        }
        n.extend(add_.iter().map(|q| unit(*q)));
        add_.push([-0.18 * z, 0.0, 0.0]);
        n.push([-1.0, 0.0, 0.0]);
        let ring: Vec<[f64; 2]> = rear.iter().map(|i| uv[place[i]]).collect();
        uv.extend(&ring);
        uv.push([0, 1].map(|c| ring.iter().map(|x| x[c]).sum::<f64>() / k as f64));
        let all: Vec<V3> = b.iter().chain(&add_).copied().collect();
        let own: Vec<Ids> = rear.iter().map(|i| *t.iter().flatten().find(|v| v.0 == *i).unwrap()).collect();
        let new = |i: usize| (v0 + i, n0 + i, u0 + i);
        let mut tri = |a: Ids, b: Ids, c: Ids| {
            let [p, q, r] = [a, b, c].map(|v| all[v.0]);
            let out = scale(add(add(p, q), r), 1.0 / 3.0);
            t.push(if dot(cross(sub(q, p), sub(r, p)), out) < 0.0 { [a, b, c] } else { [a, c, b] });
        };
        for i in 0..k {
            let j = (i + 1) % k;
            tri(own[i], own[j], new(i));
            tri(own[j], new(j), new(i));
            tri(new(i), new(j), new(k));
        }
        shapes.iter_mut().for_each(|s| s.extend(&add_));
    }
    fn hand_pieces(&self) -> Res<Vec<Piece>> {
        let h: Vec<Baked> = (0..12).map(|k| self.left(k)).collect::<Res<_>>()?;
        let weights: Vec<f64> = list(&self.c["normal_weights"]).iter().map(f).collect();
        let mut n: Vec<V3> = (0..h[0].n.len()).map(|i| h.iter().zip(&weights).fold([0.0; 3], |a, (h, w)| add(a, scale(h.n[i], *w)))).collect();
        let mut shapes: Vec<Vec<V3>> = h.iter().map(|h| self.trimmed(&h.p)).collect();
        let (mut uv, mut t) = (h[0].uv.clone(), h[0].t.clone());
        if self.round() {
            uv = self.trimmed_uv(&h[0]);
            self.closed(&mut shapes, &mut n, &mut uv, &mut t, &h[0].p);
        }
        let (size, soft) = (self.job.size, Some(self.slot("soft")));
        let mut out = vec![Piece { shapes, n, uv, t, slot: self.slot("hand"), repeat: false, highlight: soft }.scaled(size)];
        let m = self.job.own(2)?;
        let c = &self.c["bat"];
        let ((held, normals), (loose, _)) = (self.bat(&m, &c["hold"])?, self.bat(&m, &c["loose"])?);
        // a bat drawn with several pictures becomes several pieces
        let several = list(&self.c["texture_slots"]["bat_groups"]);
        let slots: Vec<u32> = if several.is_empty() { vec![self.slot("bat")] } else { several.iter().map(|x| u(x) as u32).collect() };
        for (g, slot) in slots.iter().enumerate() {
            let mut t: Vec<[Ids; 3]> = m.meshes[0].groups[g].faces.iter().map(|t| t.map(|c| (c.p as usize, c.n.unwrap_or(0) as usize, c.t.unwrap_or(0) as usize))).collect();
            if self.bat_side() == 1 {
                // mirrored: the other way round
                t.iter_mut().for_each(|t| t.swap(0, 2));
            }
            let mut used: Vec<usize> = (0..held.len()).collect();
            if slots.len() > 1 {
                used = t.iter().flatten().map(|v| v.0).collect::<BTreeSet<_>>().into_iter().collect();
                t.iter_mut().flatten().for_each(|v| v.0 = used.binary_search(&v.0).unwrap());
            }
            let pick = |l: &[V3]| used.iter().map(|i| l[*i]).collect::<Vec<V3>>();
            let shapes = (0..12)
                .map(|k| match k {
                    2 => pick(&held),
                    3 => pick(&loose),
                    _ => hidden(v3(&c["hide"]), used.len()),
                })
                .collect();
            out.push(Piece { shapes, n: normals.clone(), uv: m.meshes[0].uv[0].clone(), t, slot: *slot, repeat: false, highlight: soft }.scaled(size));
        }
        let (mut ball, _) = stock_ball(&self.job.hand(0)?, 1)?;
        let c = &self.c["ball"];
        let held: Vec<V3> = ball.shapes[0].iter().map(|v| add(*v, scale(v3(&c["held"]), size))).collect();
        ball.shapes = (0..12).map(|k| if k == 1 { held.clone() } else { hidden(v3(&c["hide"]), held.len()) }).collect();
        ball.slot = self.slot("ball");
        out.push(ball);
        Ok(out)
    }
    /// The glove with thumb and little finger turned by these angles (degrees), about these axes.
    fn glove(&self, m: &Model, v: &Value) -> Res<Baked> {
        let c = &self.c["glove"];
        let inv = self.rig.rest[self.root[0]].inverse();
        let turns = [("thumb_bone_track", 0), ("pinky_bone_track", 1)].map(|(name, k)| {
            let j = self.rig.ix(hex(&c[name]) as u16);
            let axis = if v[k + 2].is_array() { v3(&v[k + 2]) } else { [1.0, 0.0, 0.0] };
            let (a, x) = (radians(f(&v[k])), unit(axis));
            let kk = [[0.0, -x[2], x[1]], [x[2], 0.0, -x[0]], [-x[1], x[0], 0.0]];
            let k2 = mm(&kk, &kk);
            let r = [0, 1, 2].map(|i| [0, 1, 2].map(|l| EYE[i][l] + sin(a) * kk[i][l] + (1.0 - cos(a)) * k2[i][l]));
            (j, r, mv(&FLIP, inv.then(&self.rig.rest[j]).t))
        });
        let mesh = &m.meshes[0];
        Ok(self.baked(mesh, &mesh.groups[0].faces, |v| {
            let (x, n) = (mv(&FLIP, inv.point(mesh.points[v])), mv(&FLIP, mv(&inv.r, mesh.normals[v])));
            let total: u32 = m.skin[v].iter().map(|x| x.1).sum();
            let (mut p, mut q) = ([0.0; 3], [0.0; 3]);
            for (b, a) in &m.skin[v] {
                let a = *a as f64 / total as f64;
                let (r, at) = turns.iter().find(|t| t.0 == *b).map_or((EYE, [0.0; 3]), |t| (t.1, t.2));
                p = add(p, scale(add(mv(&r, sub(x, at)), at), a));
                q = add(q, scale(mv(&r, n), a));
            }
            (p, unit(q))
        }))
    }
    /// A short wrist inside the glove's cuff, so that no gap shows between sleeve and glove.
    fn wrist(&self) -> Res<Piece> {
        let h = self.trimmed(&self.left(u(&self.c["wrist"]["shape"]))?.p);
        let z = self.wrist_size();
        let ring: Vec<&V3> = h.iter().filter(|v| v[0] > -0.05 * z && v[0] < 0.06 * z).collect();
        let end = |k: usize, f: fn(f64, f64) -> f64, from: f64| ring.iter().map(|v| v[k]).fold(from, f);
        let [(c1, e1), (c2, e2)] = [1, 2].map(|k| {
            let (a, z) = (end(k, f64::min, f64::MAX), end(k, f64::max, f64::MIN));
            ((a + z) / 2.0, (z - a) / 2.0)
        });
        let round = self.round();
        let rings: &[(f64, f64, f64)] = if round {
            &[(-0.18, 0.66, 0.05), (-0.15, 0.66, 0.58), (-0.09, 0.66, 0.88), (0.03, 0.65, 1.0), (0.22, 0.60, 1.0)]
        } else {
            &[(-0.10, 0.68, 1.0), (0.03, 0.65, 1.0), (0.22, 0.60, 1.0)]
        };
        let n = 10usize;
        let (mut p, mut q, mut uv, mut t) = (vec![], vec![], vec![], vec![]);
        for (x, v, k) in rings {
            for i in 0..=n {
                let a = 2.0 * PI * i as f64 / n as f64;
                let (c, s) = (cos(a), sin(a));
                p.push([*x * z, k * (c1 + e1 * c), k * (c2 + e2 * s)]);
                q.push(if round { [-(1.0 - k * k).max(0.0).sqrt(), k * c, k * s] } else { [0.0, c, s] });
                uv.push([0.05 + 0.4 * (2.0 * i as f64 / n as f64 - 1.0).abs(), *v]);
            }
        }
        for j in 0..rings.len() - 1 {
            for i in 0..n {
                let (a, d) = (j * (n + 1) + i, (j + 1) * (n + 1) + i);
                t.extend([[a, d, a + 1], [a + 1, d, d + 1]].map(|t| t.map(|v| (v, v, v))));
            }
        }
        Ok(Piece { shapes: vec![p; 3], n: q, uv, t, slot: self.slot("hand"), repeat: false, highlight: Some(self.slot("soft")) })
    }
    fn glove_pieces(&self) -> Res<Vec<Piece>> {
        let c = &self.c["glove"];
        let m = self.job.own(3)?;
        let g: Vec<Baked> = ["open", "half", "closed"].iter().map(|k| self.glove(&m, &c[*k])).collect::<Res<_>>()?;
        let shift = v3(&c["shift"]);
        let glove = Piece {
            shapes: g.iter().map(|g| g.p.iter().map(|p| sub(*p, shift)).collect()).collect(),
            n: (0..g[0].n.len()).map(|i| g.iter().fold([0.0; 3], |a, g| add(a, g.n[i]))).collect(),
            uv: g[0].uv.clone(),
            t: g[0].t.clone(),
            slot: self.slot("glove"),
            repeat: false,
            highlight: Some(self.slot("soft")),
        };
        let (mut ball, centre) = stock_ball(&self.job.hand(2)?, 2)?;
        let size = self.job.size;
        // as big as the glove needs it, in its pocket
        let glove = glove.scaled(size);
        let k = ball_for(glove.shapes[2].iter());
        let caught: Vec<V3> = ball.shapes[0].iter().map(|v| scale(add(*v, centre), k)).collect();
        let away = hidden(v3(&self.c["ball"]["glove_hide"]), caught.len());
        ball.shapes = vec![away.clone(), away, caught];
        ball.slot = self.slot("ball");
        Ok(vec![glove, self.wrist()?.scaled(size), ball])
    }
}

/// The six hand files: 0 and 4 left hand, 1 and 5 right hand, 2 left glove, 3 right glove.
pub fn files(job: &Job, k: &Skeleton, used: &Used) -> Res<Vec<Vec<u8>>> {
    let c = &job.c["hands"];
    let bare = c["none"] == true;
    let every = c["wrist"]["style"] != "none";
    let (hands, gloves, [a, b, g]);
    if bare {
        (hands, gloves) = held_only(job, k)?;
        [a, b, g] = held_scripts(job, used)?;
    } else {
        let h = Hands::new(job, k)?;
        (hands, gloves) = (h.hand_pieces()?, h.glove_pieces()?);
        [a, b, g] = h.scripts()?;
    }
    let (ph, pg) = (job.hand(0)?, job.hand(2)?);
    let flips = c["bat"]["mirror_flips_u"] == true;
    let bats = if bare { 0..0 } else { 1..hands.len() - 1 };
    let right: Vec<Piece> = hands.iter().enumerate().map(|(i, p)| p.mirrored(flips && bats.contains(&i))).collect();
    let right_glove: Vec<Piece> = gloves.iter().map(|p| p.mirrored(false)).collect();
    let name = |s: &str| format!("{}_{s}", c["prefix"].as_str().unwrap());
    let hand = |side: &str, p: &[Piece], s: &Script| assemble(&name(side), p, s, &ph, every);
    let glove = |side: &str, p: &[Piece]| assemble(&name(side), p, &g, &pg, every);
    Ok(vec![
        hand("L_hand", &hands, &a)?,
        hand("R_hand", &right, &b)?,
        glove("L_glove", &gloves)?,
        glove("R_glove", &right_glove)?,
        hand("L_hand", &hands, &b)?,
        hand("R_hand", &right, &a)?,
    ])
}

// ---- a character without hands: bat, ball and glove hang on joints of his body ----

fn held_only(job: &Job, k: &Skeleton) -> Res<(Vec<Piece>, Vec<Piece>)> {
    let (c, rig) = (&job.c["hands"], &k.source);
    let round6 = |v: V3| v.map(|x| round(x * 1e6) / 1e6);
    let hand = Place { r: k.world[&19].r.map(round6), t: round6(k.world[&19].t) }.inverse();
    let place = |joint: &Value, p: V3| hand.point(scale(rig.rest[rig.ix(hex(joint) as u16)].point(p), job.size));
    let slots = &c["texture_slots"];
    let soft = Some(u(&slots["soft"]) as u32);
    // a mesh of a model that hangs on this joint, or on the joint that carries it
    let mesh = |m: &Model, i: usize, joint: &Value, by: V3, slot: &Value, on: Vec<bool>| -> Vec<Piece> {
        let x = &m.meshes[i];
        let rest = rig.rest[if joint.is_null() { m.owner(i) } else { rig.ix(hex(joint) as u16) }];
        let r = &rest.r;
        let place = |p: V3| hand.point(scale(rest.point(add(p, by)), job.size));
        x.groups
            .iter()
            .enumerate()
            .map(|(g, group)| {
                let ids = |f: &dyn Fn(&Corner) -> u16| group.faces.iter().flatten().map(|c| f(c) as usize).collect::<BTreeSet<_>>().into_iter().collect::<Vec<usize>>();
                let (ps, ns) = (ids(&|c| c.p), ids(&|c| c.n.unwrap_or(c.p)));
                let p: Vec<V3> = ps.iter().map(|i| place(x.points[*i])).collect();
                Piece {
                    shapes: on.iter().map(|on| if *on { p.clone() } else { hidden([0.0; 3], p.len()) }).collect(),
                    n: ns.iter().map(|i| mv(&hand.r, mv(r, x.normals[*i]))).collect(),
                    uv: x.uv[0].clone(),
                    t: group
                        .faces
                        .iter()
                        .map(|t| t.map(|c| (ps.binary_search(&(c.p as usize)).unwrap(), ns.binary_search(&(c.n.unwrap_or(c.p) as usize)).unwrap(), c.t.unwrap_or(0) as usize)))
                        .collect(),
                    slot: u(if slot.is_array() { &slot[g] } else { slot }) as u32,
                    repeat: false,
                    highlight: soft,
                }
            })
            .collect()
    };
    let ball = |file: usize, shape: usize, at: &str, on: usize, n: usize| -> Res<Piece> {
        let (mut b, _) = stock_ball(&job.hand(file)?, shape)?;
        let at = place(&c["ball"]["joint"], v3(&c["ball"][at]));
        let there: Vec<V3> = b.shapes[0].iter().map(|v| add(*v, at)).collect();
        b.shapes = (0..n).map(|k| if k == on { there.clone() } else { vec![[0.0; 3]; there.len()] }).collect();
        b.slot = u(&slots["ball"]) as u32;
        Ok(b)
    };
    let bats = if slots["bat_groups"].is_array() { &slots["bat_groups"] } else { &slots["bat"] };
    // Super Sluggers puts a Mii's bat through his palm, beside the hole that his fingers leave for it
    let grip = if c["bat"]["grip"].is_array() { v3(&c["bat"]["grip"]) } else { [0.0; 3] };
    let mut hands = mesh(&*job.own(2)?, 0, &c["bat"]["joint"], grip, bats, (0..12).map(|k| k == 2).collect());
    if let Some(i) = c["hand_mesh"].as_u64() {
        // a hand without fingers that move, like a Mii's: the same in all twelve shapes
        hands.extend(mesh(&*job.own(0)?, i as usize, &Value::Null, [0.0; 3], &slots["hand"], vec![true; 12]));
    }
    hands.push(ball(0, 1, "at", 1, 12)?);
    let mut gloves = mesh(&*job.own(3)?, 0, &c["glove"]["joint"], [0.0; 3], &slots["glove"], vec![true; 3]);
    let k = ball_for(gloves.iter().flat_map(|g| &g.shapes[2]));
    let mut caught = ball(2, 2, "glove_at", 2, 3)?;
    let middle = place(&c["ball"]["joint"], v3(&c["ball"]["glove_at"]));
    caught.shapes[2].iter_mut().for_each(|v| *v = add(middle, scale(sub(*v, middle), k)));
    gloves.push(caught);
    Ok((hands, gloves))
}
fn held_scripts(job: &Job, used: &Used) -> Res<[Script; 3]> {
    let c = &job.c["hands"];
    let release = if c["release"].is_array() { v3(&c["release"]) } else { releases(job) };
    let (mut a, mut b, mut g) = (Scripts::new(), Scripts::new(), Scripts::new());
    a.put(0, 0, flat(0, 0));
    for (row, (file, n)) in ROWS.into_iter().enumerate() {
        for i in 0..n {
            let (l, looped) = *used.get(&(file, i)).or(used.get(&(16, i))).ok_or(Fail::Fault("a clip is missing".into()))?;
            let l = l.max(1.0);
            a.put(row, i, flat(0, if row == 0 { 2 } else { 0 }));
            b.put(row, i, if (2..=4).contains(&row) { keys(&vec![0; round(l) as usize + 1], l, looped, &hold(row, i, &release)) } else { flat(0, 0) });
            g.put(row, i, glove_entry(row, i, l, looped));
        }
    }
    Ok([a.done()?, b.done()?, g.done()?])
}
