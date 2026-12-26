//! Turns triangles into the game's drawing lists (loose triangles, quads, strips, fans) and weight lists, as the game's own tools did.
use crate::bytes::align;
use crate::fail::*;
use crate::gpc::*;
use crate::num::*;
use crate::rig::complete;
use std::collections::{BTreeMap, HashMap};

/// One corner of a new mesh.
#[derive(Clone, Debug)]
pub struct Vert {
    pub pos: V3,
    pub nrm: V3,
    pub uv: [f64; 2],
    /// (bone number, share), in rising order. Empty on a stiff piece.
    pub bones: Vec<(u16, f64)>,
}
/// (material, corners in the console's order)
pub type Tri = (usize, [Vert; 3]);

pub fn whole(x: f64) -> i32 {
    round(snap(x)) as i32
}
fn packed(v: &[f64], shift: u32) -> Res<Vec<i32>> {
    let out: Vec<i32> = v.iter().map(|x| whole(x * (1u32 << shift) as f64)).collect();
    if out.iter().any(|q| !(-32768..=32767).contains(q)) { fault("a coordinate is too large") } else { Ok(out) }
}
/// Truncated toward zero as in the original files, unless the pattern has a direction that is exactly the same.
fn packed_normal(v: V3, shift: u32, known: &HashMap<[i64; 3], Vec<i32>>) -> Vec<i32> {
    let key = v.map(|x| round(snap(x * 65536.0)) as i64);
    known.get(&key).cloned().unwrap_or_else(|| v.iter().map(|x| (snap(x * (1u32 << shift) as f64) + 1e-3f64.copysign(*x)).trunc() as i32).collect())
}
fn known_normals<'a>(rows: impl Iterator<Item = &'a [i32]>) -> HashMap<[i64; 3], Vec<i32>> {
    let mut out = HashMap::new();
    for r in rows {
        let v = [r[0] as f64, r[1] as f64, r[2] as f64];
        let n = norm(v);
        if n != 0.0 {
            out.entry(v.map(|x| round(snap(x / n * 65536.0)) as i64)).or_insert(r.to_vec());
        }
    }
    out
}
/// The wished bits after the point, or fewer if a value would not fit.
fn fitting(values: impl Iterator<Item = f64>, wish: u32) -> Res<u32> {
    let most = values.fold(0.0, |a: f64, x| a.max(x.abs()));
    (0..=wish).rev().find(|s| round(most * (1u32 << s) as f64) <= 32767.0).map_or_else(|| fault("a coordinate is too large"), Ok)
}

// ---- strips and fans. A corner is one number here ----

type T3 = [u32; 3];
const FAN: usize = 6;
const LONGEST: usize = 128;

/// The third corner, if `t` has the edge a-b in this direction.
fn third(t: &T3, a: u32, b: u32) -> Option<u32> {
    (0..3).find(|k| t[*k] == a && t[(k + 1) % 3] == b).map(|k| t[(k + 2) % 3])
}
fn next_edge(v: &[u32], fan: bool) -> (u32, u32) {
    let n = v.len();
    if fan {
        (v[0], v[n - 1])
    } else if n % 2 == 1 {
        (v[n - 1], v[n - 2])
    } else {
        (v[n - 2], v[n - 1])
    }
}
fn run_at(t: &[T3], i: usize, fan: bool) -> Vec<u32> {
    let cap = if fan { FAN } else { LONGEST };
    let mut v = t[i].to_vec();
    for n in &t[i + 1..] {
        if v.len() >= cap {
            break;
        }
        let e = next_edge(&v, fan);
        match third(n, e.0, e.1) {
            Some(x) if x != e.0 && x != e.1 => v.push(x),
            _ => break,
        }
    }
    v
}
fn quad_at(t: &[T3], i: usize) -> Option<Vec<u32>> {
    let next = t.get(i + 1)?;
    let [p, q, r] = t[i];
    [[p, q, r], [q, r, p], [r, p, q]].into_iter().find_map(|[a, b, c]| third(next, a, c).filter(|d| *d != a && *d != c).map(|d| vec![a, b, c, d]))
}
fn proper(t: &T3) -> bool {
    t[0] != t[1] && t[1] != t[2] && t[0] != t[2]
}
const PHASES: [u8; 4] = [0x90, 0x80, 0x98, 0xA0];

/// Splits the triangles, in their order, into commands with as few corners as possible.
fn in_order(t: &[T3]) -> Vec<(u8, Vec<u32>)> {
    let n = t.len();
    type Best = ((usize, usize), Option<(usize, usize, usize)>); // cost, (kind, triangles, corners taken from the run)
    let mut best: Vec<[Best; 4]> = vec![[((0, 0), None); 4]; n + 1];
    let mut runs: Vec<[Vec<u32>; 3]> = vec![Default::default(); n];
    for i in (0..n).rev() {
        let mut options = vec![(0, 1, 3)];
        if proper(&t[i]) {
            runs[i] = [quad_at(t, i).unwrap_or_default(), run_at(t, i, false), run_at(t, i, true)];
            if !runs[i][0].is_empty() {
                options.push((1, 2, 4));
            }
            for k in [1, 2] {
                options.extend((5..=runs[i][k].len()).rev().map(|l| (k + 1, l - 2, l)));
            }
        }
        for p in (0..4).rev() {
            let mut choice: Option<Best> = None;
            for o in options.iter().filter(|o| o.0 >= p) {
                let rest = best[i + o.1][o.0].0;
                let cost = if rest.0 == usize::MAX { rest } else { (o.2 + rest.0, usize::from(o.0 >= 2) + rest.1) };
                if choice.is_none_or(|c| cost < c.0) {
                    choice = Some((cost, Some(*o)));
                }
            }
            best[i][p] = choice.unwrap_or(((usize::MAX, 0), None));
        }
    }
    let (mut out, mut i, mut p) = (vec![], 0, 0);
    while i < n {
        let (kind, count, corners) = best[i][p].1.expect("a triangle can always stay loose");
        out.push((PHASES[kind], if kind == 0 { t[i].to_vec() } else { runs[i][kind - 1][..corners].to_vec() }));
        i += count;
        p = kind;
    }
    out
}
/// Joins loose triangles to strips and fans where it saves something.
fn greedy(t: &[T3]) -> Vec<(u8, Vec<u32>)> {
    let mut used = vec![false; t.len()];
    let mut by_edge: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (k, t) in t.iter().enumerate().filter(|(_, t)| proper(t)) {
        for e in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            by_edge.entry(e).or_default().push(k);
        }
    }
    let grow = |used: &[bool], start: T3, fan: bool| {
        let (mut v, mut taken) = (start.to_vec(), vec![]);
        while v.len() < if fan { FAN } else { 65535 } {
            let e = next_edge(&v, fan);
            let Some(k) = by_edge.get(&e).and_then(|l| l.iter().find(|k| !used[**k] && !taken.contains(*k))) else { break };
            v.push(third(&t[*k], e.0, e.1).unwrap());
            taken.push(*k);
        }
        (v, taken)
    };
    let mut out = vec![];
    for i in 0..t.len() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut best = (vec![], vec![], false);
        if proper(&t[i]) {
            let [p, q, r] = t[i];
            for start in [[p, q, r], [q, r, p], [r, p, q]] {
                for fan in [false, true] {
                    let (v, taken) = grow(&used, start, fan);
                    if v.len() > best.0.len() {
                        best = (v, taken, fan);
                    }
                }
            }
        }
        if best.0.len() >= 5 {
            best.1.iter().for_each(|k| used[*k] = true);
            out.push((if best.2 { 0xA0 } else { 0x98 }, best.0));
        } else {
            out.push((0x90, t[i].to_vec()));
        }
    }
    out
}
/// Triangles whose corners are rows of indices -> draw commands: first the loose triangles, then quads, then strips and fans.
pub fn draw(tris: &[[Vec<u32>; 3]]) -> Vec<Cmd> {
    let mut ids: HashMap<&Vec<u32>, u32> = HashMap::new();
    let mut rows: Vec<&Vec<u32>> = vec![];
    let t: Vec<T3> = tris
        .iter()
        .map(|t| {
            [0, 1, 2].map(|k| {
                *ids.entry(&t[k]).or_insert_with(|| {
                    rows.push(&t[k]);
                    rows.len() as u32 - 1
                })
            })
        })
        .collect();
    let ordered = in_order(&t);
    let loose: Vec<T3> = ordered.iter().filter(|c| c.0 == 0x90).map(|c| [c.1[0], c.1[1], c.1[2]]).collect();
    let mut all = greedy(&loose);
    all.extend(ordered.into_iter().filter(|c| c.0 != 0x90));
    let gather = |op: u8| all.iter().filter(|c| c.0 == op).flat_map(|c| c.1.iter().copied()).collect::<Vec<u32>>();
    let mut out = vec![];
    for (op, step) in [(0x90, 65535), (0x80, 65535 - 65535 % 4)] {
        out.extend(gather(op).chunks(step).map(|c| (op, c.to_vec())));
    }
    out.extend(all.into_iter().filter(|c| c.0 != 0x90 && c.0 != 0x80));
    out.into_iter().map(|(op, v)| Cmd::Draw(op, v.into_iter().map(|i| rows[i as usize].clone()).collect())).collect()
}

// ---- meshes on the pattern of a stock one ----

fn fields(vcd: u32) -> Vec<usize> {
    (0..16).filter(|k| vcd >> (2 * k) & 3 != 0).collect()
}
fn wide(vcd: u32, field: usize, count: usize) -> u32 {
    if count > 255 && vcd >> (2 * field) & 3 == 2 { vcd | 3 << (2 * field) } else { vcd }
}
fn vcd_of(s: &Shape) -> u32 {
    s.states.iter().find(|s| s.id == 2).map_or(0, |s| s.setting)
}
/// Every material in the order of its first triangle, with its triangles.
fn by_material<T: Clone>(tris: &[(usize, T)]) -> Vec<(usize, Vec<T>)> {
    let mut out: Vec<(usize, Vec<T>)> = vec![];
    for (m, t) in tris {
        match out.iter_mut().find(|x| x.0 == *m) {
            Some(x) => x.1.push(t.clone()),
            None => out.push((*m, vec![t.clone()])),
        }
    }
    out
}
/// What the caller wants before each material's drawing: the states, given the material, whether it is the first, and the attribute word.
pub type Looks<'a> = &'a dyn Fn(usize, bool, u32) -> Vec<State>;

fn states(draws: Vec<(usize, Vec<Cmd>)>, vcd: u32, looks: Looks) -> Vec<State> {
    let mut out = vec![];
    for (k, (material, cmds)) in draws.into_iter().enumerate() {
        out.extend(looks(material, k == 0, vcd));
        out.last_mut().unwrap().commands.get_or_insert_default().extend(cmds);
    }
    out
}
fn bounds(rows: impl Iterator<Item = [f64; 3]>) -> [f64; 6] {
    let mut b = [f64::MAX, f64::MIN, f64::MAX, f64::MIN, f64::MAX, f64::MIN];
    for v in rows {
        for k in 0..3 {
            b[2 * k] = b[2 * k].min(v[k]);
            b[2 * k + 1] = b[2 * k + 1].max(v[k]);
        }
    }
    b
}
struct Table<K>(HashMap<K, u32>, Vec<K>);
impl<K: std::hash::Hash + Eq + Clone> Table<K> {
    fn new() -> Self {
        Table(HashMap::new(), vec![])
    }
    fn id(&mut self, k: K) -> u32 {
        let (map, list) = (&mut self.0, &mut self.1);
        *map.entry(k.clone()).or_insert_with(|| {
            list.push(k);
            list.len() as u32 - 1
        })
    }
}

/// A stiff piece: points, directions and picture places each in their own list.
pub fn stiff(pattern: &Shape, tris: &[Tri], looks: Looks) -> Res<Shape> {
    let mut s = pattern.clone();
    let mut vcd = vcd_of(pattern);
    let use_ = fields(vcd);
    let corners = || tris.iter().flat_map(|t| t.1.iter());
    let shift = fitting(corners().flat_map(|c| c.pos), pattern.points.shift())?;
    let uv_shift = fitting(corners().flat_map(|c| c.uv), pattern.uv[0].shift())?;
    let nrm = pattern.normals.as_ref().ok_or(Fail::Fault("a pattern without directions".into()))?;
    let known = known_normals(nrm.array.rows.iter().map(|r| &r[..]));
    let (mut p, mut n, mut u) = (Table::new(), Table::new(), Table::new());
    let mut keyed = vec![];
    for (m, cs) in tris {
        let mut out: [Vec<u32>; 3] = Default::default();
        for (c, o) in cs.iter().zip(&mut out) {
            let ids = [p.id(packed(&c.pos, shift)?), n.id(packed_normal(c.nrm, nrm.array.shift(), &known)), u.id(packed(&c.uv, uv_shift)?)];
            *o = use_
                .iter()
                .map(|k| match k {
                    1 => ids[0],
                    2 => ids[1],
                    5 => ids[2],
                    _ => 0,
                })
                .collect();
        }
        keyed.push((*m, out));
    }
    vcd = wide(wide(wide(vcd, 1, p.1.len()), 2, n.1.len()), 5, u.1.len());
    s.points = Array { packed: pattern.points.packed & 0xF0 | shift as u8, width: 3, rows: p.1 };
    s.normals.as_mut().unwrap().array.rows = n.1;
    s.uv[0] = Array { packed: pattern.uv[0].packed & 0xF0 | uv_shift as u8, width: pattern.uv[0].width, rows: u.1 };
    s.states = states(by_material(&keyed).into_iter().map(|(m, t)| (m, draw(&t))).collect(), vcd, looks);
    s.bounds = bounds((0..s.points.rows.len()).map(|i| {
        let r = s.points.row(i);
        [r[0], r[1], r[2]]
    }));
    let place = use_.iter().position(|k| *k == 1).ok_or(Fail::Fault("a pattern without points".into()))?;
    complete(&s, keyed.iter().map(|t| [0, 1, 2].map(|k| t.1[k][place])))?;
    Ok(s)
}

/// Weights as bytes that add up to 256.
fn weight_bytes(b: &[(u16, f64)]) -> Vec<(u16, u32)> {
    for total in [256.0, 255.0, 257.0] {
        let raw: Vec<f64> = b.iter().map(|x| x.1 * total).collect();
        if raw.iter().all(|x| (x - round(*x)).abs() < 1e-3 && round(*x) >= 1.0) && raw.iter().map(|x| round(*x)).sum::<f64>() == total {
            return b.iter().zip(raw).map(|(b, x)| (b.0, round(x) as u32)).collect();
        }
    }
    let big: Vec<&(u16, f64)> = b.iter().filter(|x| x.1 * 256.0 >= 0.5).collect();
    let total: f64 = big.iter().map(|x| x.1).sum();
    let raw: Vec<f64> = big.iter().map(|x| snap(x.1 / total * 256.0)).collect();
    let mut out: Vec<f64> = raw.iter().map(|x| x.floor()).collect();
    let missing = (256.0 - out.iter().sum::<f64>()).max(0.0) as usize;
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by(|a, b| (out[*a] - raw[*a]).total_cmp(&(out[*b] - raw[*b])));
    order.into_iter().take(missing).for_each(|i| out[i] += 1.0);
    big.iter().zip(out).filter(|x| x.1 > 0.0).map(|(b, w)| (b.0, w as u32)).collect()
}
/// Even pieces of at most `cap`.
fn pieces<T: Clone>(items: &[T], cap: usize) -> Vec<Vec<T>> {
    if items.is_empty() {
        return vec![];
    }
    let n = items.len().div_ceil(cap);
    let (size, extra) = (items.len() / n, items.len() % n);
    let mut from = 0;
    (0..n)
        .map(|k| {
            let len = size + usize::from(k < extra);
            from += len;
            items[from - len..from].to_vec()
        })
        .collect()
}
/// Point and direction as stored, and the weights as (place in the bone list, byte).
type Point = (Vec<i32>, Vec<(usize, u32)>);

/// The bending mesh and its weight lists. `rank`: place of every bone in the game's list.
pub fn bending(pattern: &Shape, old: &Skin, tris: &[Tri], rank: &BTreeMap<u16, usize>, looks: Looks) -> Res<(Shape, Skin)> {
    let mut s = pattern.clone();
    let shift = old.shift as u32;
    let nrm = pattern.normals.as_ref().ok_or(Fail::Fault("a pattern without directions".into()))?.array.shift();
    let known = known_normals(pattern.points.rows.iter().map(|r| &r[3..]));
    let uv_shift = fitting(tris.iter().flat_map(|t| t.1.iter()).flat_map(|c| c.uv), pattern.uv[0].shift())?;
    let weld = (1u32 << nrm) as f64 / 64.0;
    let mut points: Table<Point> = Table::new();
    let mut near: HashMap<Point, Vec<Point>> = HashMap::new();
    let mut uvs = Table::new();
    let mut keyed = vec![];
    for (m, cs) in tris {
        let mut out = [(0, 0); 3];
        for (c, o) in cs.iter().zip(&mut out) {
            let mut w = vec![];
            for (b, x) in weight_bytes(&c.bones) {
                w.push((*rank.get(&b).ok_or(Fail::Fault(format!("bone {b} is missing")))?, x));
            }
            w.sort_unstable();
            let p = packed(&c.pos, shift)?;
            let n = packed_normal(c.nrm, nrm, &known);
            // corners of one point whose directions differ only by rounding are one
            let list = near.entry((p.clone(), w.clone())).or_default();
            let close = |o: &&Point| o.0[3..].iter().zip(&n).all(|(a, b)| ((a - b).abs() as f64) <= weld);
            let key = list.iter().find(close).cloned().unwrap_or_else(|| {
                let k = ([p, n.clone()].concat(), w);
                list.push(k.clone());
                k
            });
            *o = (points.id(key), uvs.id(packed(&c.uv, uv_shift)?));
        }
        keyed.push((*m, out));
    }
    // points on one bone, on two bones, and the rest, which is added up from separate lists
    let (mut one, mut two): (BTreeMap<usize, Vec<u32>>, BTreeMap<[usize; 2], Vec<u32>>) = Default::default();
    for (i, (_, w)) in points.1.iter().enumerate() {
        match w[..] {
            [(b, _)] => one.entry(b).or_default().push(i as u32),
            [(a, _), (b, _)] => two.entry([a, b]).or_default().push(i as u32),
            _ => {
                let mut top = w.clone();
                top.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
                let mut pair = [top[0].0, top[1].0];
                pair.sort_unstable();
                two.entry(pair).or_default().push(i as u32);
            }
        }
    }
    let mut rest = vec![];
    let (mut lists1, mut lists2) = (vec![], vec![]);
    for (b, v) in one {
        if v.len() < 3 { rest.extend(v) } else { lists1.extend(pieces(&v, 680).into_iter().map(|p| (b, p))) }
    }
    for (b, v) in two {
        if v.len() < 3 { rest.extend(v) } else { lists2.extend(pieces(&v, 338).into_iter().map(|p| (b, p))) }
    }
    let mut slot = vec![0usize; points.1.len()];
    let mut cursor = 0;
    let next_line = |i: usize| align(12 * i, 32).div_ceil(12);
    let mut skin = Skin { shift: old.shift, pad8: old.pad8, ..Default::default() };
    let mut more: BTreeMap<usize, Vec<(usize, u8)>> = BTreeMap::new();
    for (b, v) in &lists1 {
        v.iter().enumerate().for_each(|(i, k)| slot[*k as usize] = cursor + i);
        skin.one.push((*b, v.len(), cursor));
        cursor = next_line(cursor + v.len());
    }
    for (pair, v) in &lists2 {
        let mut weights = vec![];
        for (i, k) in v.iter().enumerate() {
            slot[*k as usize] = cursor + i;
            let w = &points.1[*k as usize].1;
            weights.push(pair.map(|b| w.iter().find(|x| x.0 == b).map_or(0, |x| x.1) as u8));
            w.iter().filter(|x| !pair.contains(&x.0)).for_each(|x| more.entry(x.0).or_default().push((cursor + i, x.1 as u8)));
        }
        skin.two.push((*pair, cursor, weights));
        cursor = next_line(cursor + v.len());
    }
    for (i, k) in rest.iter().enumerate() {
        slot[*k as usize] = cursor + i;
        for (b, w) in &points.1[*k as usize].1 {
            let mut w = *w;
            while w > 0 {
                more.entry(*b).or_default().push((cursor + i, w.min(255) as u8));
                w -= w.min(255);
            }
        }
    }
    let count = cursor + rest.len();
    let mut order: Vec<(usize, usize)> = more.iter().map(|(b, v)| (v.iter().map(|x| x.0).min().unwrap(), *b)).collect();
    order.sort_unstable();
    for (_, b) in order {
        let mut v = more.remove(&b).unwrap();
        v.sort_by_key(|x| x.0);
        for p in pieces(&v, 341) {
            skin.more.push((b, p.iter().map(|x| x.0).collect(), p.iter().map(|x| x.1).collect()));
        }
    }
    if skin.one.iter().any(|x| align(12 * x.2 % 32 + 12 * x.1, 32) > 0x2000) || skin.two.iter().any(|x| align(12 * x.1 % 32 + 12 * x.2.len(), 32) > 0x1000) {
        return fault("a weight list is too long");
    }
    let mut rows = vec![vec![0; 6]; count];
    points.1.iter().zip(&slot).for_each(|(p, i)| rows[*i] = p.0.clone());
    let vcd = wide(wide(wide(vcd_of(pattern), 1, count), 2, count), 5, uvs.1.len());
    let use_ = fields(vcd);
    let row = |(p, u): (u32, u32)| {
        use_.iter()
            .map(|k| match k {
                1 | 2 => slot[p as usize] as u32,
                5 => u,
                _ => 0,
            })
            .collect::<Vec<u32>>()
    };
    let draws = by_material(&keyed).into_iter().map(|(m, t)| (m, draw(&t.iter().map(|t| t.map(row)).collect::<Vec<_>>()))).collect();
    s.states = states(draws, vcd, looks);
    s.points.rows = rows;
    s.uv[0] = Array { packed: pattern.uv[0].packed & 0xF0 | uv_shift as u8, width: pattern.uv[0].width, rows: uvs.1 };
    s.bounds = bounds(slot.iter().map(|i| {
        let r = s.points.row(*i);
        [r[0], r[1], r[2]]
    }));
    complete(&s, keyed.iter().map(|t| t.1.map(|c| slot[c.0 as usize] as u32)))?;
    Ok((s, skin))
}
