//! Makes a mesh lighter: a point is moved onto a neighbour and disappears, smallest damage first. No new points are made, so every corner
//! that stays keeps its original direction, picture place and weights.
//!
//! Damage: distance of the old point from the new surface, how far the picture slides, how much direction and weights change, and the
//! collected distance from the original planes. Never moved: points across a picture seam or away from an open edge, points where two
//! pieces meet, and nothing that would flip or squash a triangle.
use crate::lists::Tri;
use crate::num::*;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap};

const SKIN: f64 = 0.35;
const NORMAL: f64 = 0.06;
type Q4 = [[f64; 4]; 4];

struct Corner {
    at: usize,
    uv: [f64; 2],
    nrm: V3,
    /// Triangle and corner it came from.
    from: (usize, usize),
}
pub struct Thin {
    tris: Vec<(usize, Tri)>,
    p: Vec<V3>,
    w: Vec<BTreeMap<u16, f64>>,
    corners: Vec<Corner>,
    /// Points and corners of every triangle.
    t: Vec<[usize; 3]>,
    c: Vec<[usize; 3]>,
    /// Which entry of `tris` each triangle is.
    of: Vec<usize>,
    live: Vec<bool>,
    at: Vec<BTreeSet<usize>>,
    lock: Vec<bool>,
    border: Vec<bool>,
    gone: Vec<bool>,
    q: Vec<Q4>,
    factor: Vec<f64>,
    version: Vec<u32>,
}

/// Damage is compared to thirteen decimals: on a flat surface it is nothing but noise.
fn fine(x: f64) -> f64 {
    round(x * 1e13) / 1e13 + 0.0
}
#[derive(PartialEq)]
struct Cost(f64);
impl PartialOrd for Cost {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Eq for Cost {}
impl Ord for Cost {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}
fn key<const N: usize>(v: [f64; N], k: f64) -> [i64; N] {
    v.map(|x| round(x * k) as i64)
}
fn plane(q: &mut Q4, n: V3, d: f64, k: f64) {
    let v = [n[0], n[1], n[2], d];
    for i in 0..4 {
        for j in 0..4 {
            q[i][j] += v[i] * v[j] * k;
        }
    }
}

/// The closest point on a triangle -> (squared distance, parts of the three corners).
fn closest(p: V3, [a, b, c]: [V3; 3]) -> (f64, V3) {
    let (ab, ac) = (sub(b, a), sub(c, a));
    let (ap, bp, cp) = (sub(p, a), sub(p, b), sub(p, c));
    let (d1, d2, d3, d4, d5, d6) = (dot(ab, ap), dot(ac, ap), dot(ab, bp), dot(ac, bp), dot(ab, cp), dot(ac, cp));
    let part = |x: f64, y: f64| x / if y.abs() < 1e-30 { 1e-30 } else { y };
    let (vc, vb, va) = (d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4);
    let w = if d1 <= 0.0 && d2 <= 0.0 {
        [1.0, 0.0, 0.0]
    } else if d3 >= 0.0 && d4 <= d3 {
        [0.0, 1.0, 0.0]
    } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = part(d1, d1 - d3);
        [1.0 - t, t, 0.0]
    } else if d6 >= 0.0 && d5 <= d6 {
        [0.0, 0.0, 1.0]
    } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = part(d2, d2 - d6);
        [1.0 - t, 0.0, t]
    } else if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let t = part(d4 - d3, (d4 - d3) + (d5 - d6));
        [0.0, 1.0 - t, t]
    } else {
        let s = va + vb + vc;
        [part(va, s), part(vb, s), part(vc, s)]
    };
    let q = add(add(scale(a, w[0]), scale(b, w[1])), scale(c, w[2]));
    let d = sub(q, p);
    (dot(d, d), w)
}

impl Thin {
    /// `parts`: the bending mesh and the stiff head, which is kept in the space of its bone (`head`).
    pub fn new(parts: [Vec<Tri>; 2], protect: &dyn Fn(usize, [f64; 2]) -> f64, head: Place) -> Thin {
        let mut s = Thin {
            tris: vec![],
            p: vec![],
            w: vec![],
            corners: vec![],
            t: vec![],
            c: vec![],
            of: vec![],
            live: vec![],
            at: vec![],
            lock: vec![],
            border: vec![],
            gone: vec![],
            q: vec![],
            factor: vec![],
            version: vec![],
        };
        let mut points: HashMap<(usize, [i64; 3]), usize> = HashMap::new();
        let mut corners: HashMap<(usize, usize, [i64; 2], [i64; 3]), usize> = HashMap::new();
        let mut keep = vec![];
        let mut part = vec![];
        for (pi, l) in parts.into_iter().enumerate() {
            for (m, cs) in l {
                let i = s.tris.len();
                let (mut t, mut c) = ([0; 3], [0; 3]);
                for (k, v) in cs.iter().enumerate() {
                    t[k] = *points.entry((pi, key(v.pos, 1e5))).or_insert_with(|| {
                        s.p.push(v.pos);
                        s.w.push(v.bones.iter().copied().collect());
                        part.push(pi);
                        s.p.len() - 1
                    });
                    c[k] = *corners.entry((t[k], m, key(v.uv, 1e5), key(v.nrm, 1e3))).or_insert_with(|| {
                        s.corners.push(Corner { at: t[k], uv: v.uv, nrm: scale(v.nrm, 1.0 / norm(v.nrm).max(1e-9)), from: (i, k) });
                        s.corners.len() - 1
                    });
                }
                if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                    keep.push(protect(m, [0, 1].map(|k| (cs[0].uv[k] + cs[1].uv[k] + cs[2].uv[k]) / 3.0)));
                    s.t.push(t);
                    s.c.push(c);
                    s.of.push(i);
                }
                s.tris.push((pi, (m, cs)));
            }
        }
        let n = s.p.len();
        s.live = vec![true; s.t.len()];
        s.at = vec![BTreeSet::new(); n];
        (s.lock, s.border, s.gone) = (vec![false; n], vec![false; n], vec![false; n]);
        (s.q, s.factor, s.version) = (vec![[[0.0; 4]; 4]; n], vec![1.0; n], vec![0; n]);
        // where two pieces meet
        let mut seen: HashMap<[i64; 3], Vec<usize>> = HashMap::new();
        for (i, p) in s.p.iter().enumerate() {
            seen.entry(key(if part[i] == 1 { head.point(*p) } else { *p }, 1e3)).or_default().push(i);
        }
        seen.values().filter(|v| v.len() > 1).flatten().for_each(|i| s.lock[*i] = true);
        let mut edges: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
        for i in 0..s.t.len() {
            let t = s.t[i];
            let [a, b, c] = t.map(|v| s.p[v]);
            let n = cross(sub(b, a), sub(c, a));
            let l = norm(n);
            for (k, v) in t.into_iter().enumerate() {
                s.at[v].insert(i);
                if l > 1e-12 {
                    let n = scale(n, 1.0 / l);
                    plane(&mut s.q[v], n, -dot(n, a), l / 2.0);
                }
                s.factor[v] = s.factor[v].max(keep[i]);
                let e = [v, t[(k + 1) % 3]];
                edges.entry([e[0].min(e[1]), e[0].max(e[1])]).or_default().push(i);
            }
        }
        for (e, l) in &edges {
            let open = l.len() == 1;
            let sides: BTreeSet<usize> = l.iter().flat_map(|i| e.map(|v| s.corner(*i, v))).collect();
            if !open && !(l.len() == 2 && sides.len() > 2) {
                continue;
            }
            if open {
                e.iter().for_each(|v| s.border[*v] = true);
            }
            let [a, b, c] = s.t[l[0]].map(|v| s.p[v]);
            let n = cross(sub(b, a), sub(c, a));
            let (x, y) = (s.p[e[0]], s.p[e[1]]);
            let along = sub(y, x);
            let d = cross(n, along);
            let w = dot(along, along) * if open { 4.0 } else { 1.5 };
            if norm(d) > 1e-12 {
                let d = unit(d);
                e.iter().for_each(|v| plane(&mut s.q[*v], d, -dot(d, x), w));
            }
        }
        s
    }
    fn slot(&self, i: usize, v: usize) -> usize {
        self.t[i].iter().position(|x| *x == v).unwrap()
    }
    fn corner(&self, i: usize, v: usize) -> usize {
        self.c[i][self.slot(i, v)]
    }
    /// Different corners that are still used.
    pub fn corners(&self) -> usize {
        let mut used = vec![false; self.corners.len()];
        self.c.iter().zip(&self.live).filter(|x| *x.1).flat_map(|x| x.0).for_each(|c| used[*c] = true);
        used.iter().filter(|x| **x).count()
    }
    fn near(&self, v: usize) -> BTreeSet<usize> {
        self.at[v].iter().flat_map(|i| self.t[*i]).filter(|x| *x != v).collect()
    }
    /// Which corner of `b` takes over from each corner of `a`, by the triangles they share.
    fn heirs(&self, on: &[usize], a: usize, b: usize) -> Vec<(usize, usize)> {
        let mut m: Vec<(usize, usize)> = vec![];
        for i in on {
            let k = self.corner(*i, a);
            if m.iter().all(|x| x.0 != k) {
                m.push((k, self.corner(*i, b)));
            }
        }
        m
    }
    /// The damage of moving point `a` onto `b`, or None if that is not allowed.
    fn cost(&self, a: usize, b: usize) -> Option<f64> {
        if self.lock[a] {
            return None;
        }
        let (on, rest): (Vec<usize>, Vec<usize>) = self.at[a].iter().partition(|i| self.t[**i].contains(&b));
        if on.is_empty() || rest.is_empty() || self.near(a).intersection(&self.near(b)).count() != on.len() {
            return None;
        }
        if self.border[a] && (!self.border[b] || on.len() != 1) {
            return None;
        }
        let heirs = self.heirs(&on, a, b);
        let heir = |c: usize| heirs.iter().find(|x| x.0 == c).map(|x| x.1);
        let p = self.p[a];
        let (mut thinnest, mut before) = ((false, f64::MAX), f64::MAX);
        let mut area = 0.0;
        let mut found: BTreeMap<usize, (f64, f64, V3, usize)> = BTreeMap::new();
        for &i in &rest {
            let own = self.corner(i, a);
            heir(own)?;
            let old = self.t[i].map(|v| self.p[v]);
            let new = self.t[i].map(|v| self.p[if v == a { b } else { v }]);
            let turn = |t: &[V3; 3]| cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let longest = |t: &[V3; 3]| {
                [(1, 0), (2, 1), (0, 2)]
                    .map(|(x, y)| {
                        let d = sub(t[x], t[y]);
                        dot(d, d)
                    })
                    .into_iter()
                    .fold(0.0, f64::max)
            };
            let (n, o) = (turn(&new), turn(&old));
            let (ln, lo) = (norm(n), norm(o));
            if ln < 1e-9 || dot(n, o) < 0.25 * ln * lo {
                return None;
            }
            let e = longest(&new);
            thinnest = (thinnest.0 || ln < 0.04 * e, thinnest.1.min(ln / e));
            before = before.min(lo / longest(&old).max(1e-12));
            area += lo;
            let (d, w) = closest(p, new);
            // each side of a picture seam on its own
            let order = snap(d * 1e3);
            if found.get(&own).is_none_or(|f| order < f.0) {
                found.insert(own, (order, d, w, i));
            }
        }
        if thinnest.0 && thinnest.1 < 0.5 * before {
            return None;
        }
        let gap = sub(p, self.p[b]);
        let gap = dot(gap, gap);
        let mut worst: f64 = 0.0;
        for (own, (_, d, w, i)) in &found {
            let cs = self.c[*i].map(|c| if c == *own && self.corners[c].at == a { heir(c).unwrap() } else { c });
            let mix = |g: &dyn Fn(usize) -> f64| w[0] * g(cs[0]) + w[1] * g(cs[1]) + w[2] * g(cs[2]);
            let uv = [0, 1].map(|k| mix(&|c| self.corners[c].uv[k]));
            let n = [0, 1, 2].map(|k| mix(&|c| self.corners[c].nrm[k]));
            let n = scale(n, 1.0 / norm(n).max(1e-9));
            let t = self.t[*i].map(|v| self.p[if v == a { b } else { v }]);
            let flat = |x: [f64; 2], y: [f64; 2]| ((x[0] - y[0]) * (x[0] - y[0]) + (x[1] - y[1]) * (x[1] - y[1])).sqrt();
            let u = cs.map(|c| self.corners[c].uv);
            let du = flat(u[1], u[0]).max(flat(u[2], u[0])).max(1e-4);
            let dp = norm(sub(t[1], t[0])).max(norm(sub(t[2], t[0])));
            let me = &self.corners[*own];
            let slide = flat(uv, me.uv) / du * dp;
            worst = worst.max(d + 0.25 * (slide * slide) + NORMAL * gap * (1.0 - dot(n, me.nrm)));
        }
        let (wa, wb) = (&self.w[a], &self.w[b]);
        let all: BTreeSet<u16> = wa.keys().chain(wb.keys()).copied().collect();
        let sk: f64 = all.iter().map(|x| (wa.get(x).unwrap_or(&0.0) - wb.get(x).unwrap_or(&0.0)).abs()).sum();
        let v = [self.p[b][0], self.p[b][1], self.p[b][2], 1.0];
        let mut planes = 0.0;
        for i in 0..4 {
            for j in 0..4 {
                planes += v[i] * (self.q[a][i][j] + self.q[b][i][j]) * v[j];
            }
        }
        let f = self.factor[a].max(1.0);
        Some(fine((worst + SKIN * 0.25 * sk * sk * gap + planes.max(0.0) / (area / 2.0 + 1e-12) * 0.5) * (f * f)))
    }
    fn collapse(&mut self, a: usize, b: usize) {
        let (on, rest): (Vec<usize>, Vec<usize>) = self.at[a].iter().partition(|i| self.t[**i].contains(&b));
        let heirs = self.heirs(&on, a, b);
        for i in on {
            self.live[i] = false;
            for v in self.t[i] {
                self.at[v].remove(&i);
            }
        }
        for i in rest {
            let k = self.slot(i, a);
            self.t[i][k] = b;
            self.c[i][k] = heirs.iter().find(|x| x.0 == self.c[i][k]).unwrap().1;
            self.at[b].insert(i);
        }
        self.at[a].clear();
        self.gone[a] = true;
        let q = self.q[a];
        self.q[b].iter_mut().flatten().zip(q.iter().flatten()).for_each(|(x, y)| *x += y);
        if self.factor[a] > 1.0 {
            self.factor[b] = self.factor[b].max(self.factor[a]);
        }
    }
    /// Collapse until at most `target` different corners are left.
    pub fn run(&mut self, target: usize) {
        let mut heap: BinaryHeap<Reverse<(Cost, usize, usize, u32)>> = BinaryHeap::new();
        let push = |s: &Thin, heap: &mut BinaryHeap<_>, a: usize| {
            let best = s.near(a).into_iter().filter_map(|b| s.cost(a, b).map(|x| (Cost(x), b))).min();
            if let Some((x, b)) = best {
                heap.push(Reverse((x, a, b, s.version[a])));
            }
        };
        (0..self.p.len()).filter(|a| !self.gone[*a]).for_each(|a| push(self, &mut heap, a));
        let (mut n, mut done) = (self.corners(), 0);
        while n > target {
            let Some(Reverse((Cost(x), a, b, v))) = heap.pop() else { break };
            if self.gone[a] || self.gone[b] || v != self.version[a] {
                continue;
            }
            if self.cost(a, b).is_none_or(|y| y > x * 1.0001 + 1e-13) {
                self.version[a] += 1;
                push(self, &mut heap, a);
                continue;
            }
            let mut ring = self.near(a);
            self.collapse(a, b);
            done += 1;
            if done % 8 == 0 || n <= target + 12 {
                n = self.corners();
            }
            ring.extend(self.near(b));
            ring.insert(b);
            for r in ring {
                if !self.gone[r] {
                    self.version[r] += 1;
                    push(self, &mut heap, r);
                }
            }
        }
    }
    /// What is left of the two meshes.
    pub fn parts(&self) -> [Vec<Tri>; 2] {
        let mut out: [Vec<Tri>; 2] = Default::default();
        for i in (0..self.t.len()).filter(|i| self.live[*i]) {
            let (part, (material, _)) = &self.tris[self.of[i]];
            let corner = |c: usize| {
                let (t, k) = self.corners[c].from;
                self.tris[t].1.1[k].clone()
            };
            out[*part].push((*material, self.c[i].map(corner)));
        }
        out
    }
}
