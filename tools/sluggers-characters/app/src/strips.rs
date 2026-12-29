//! Joins triangles into strips, which the console draws from fewer bytes. Keeps the best of many random orders. The random numbers are
//! our own and always the same.
use crate::workers;
use std::collections::HashMap;

/// Triangles as three numbers of corners.
pub type List = Vec<[u32; 3]>;

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as u32 as usize % n
    }
}
/// How many bytes the strips need, with corners of three bytes.
fn bytes(s: &[Vec<u32>]) -> usize {
    let single = s.iter().any(|s| s.len() == 3);
    s.iter().map(|s| if s.len() == 3 { 9 } else { 3 + 3 * s.len() }).sum::<usize>() + if single { 3 } else { 0 }
}
struct Mesh<'a> {
    list: &'a [[u32; 3]],
    /// Per triangle and side k (from corner k to k + 1): the triangles behind it.
    near: Vec<[Vec<u32>; 3]>,
}
impl Mesh<'_> {
    fn new(list: &[[u32; 3]]) -> Mesh<'_> {
        let mut sides: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        for (i, t) in list.iter().enumerate() {
            (0..3).for_each(|k| sides.entry((t[k], t[(k + 1) % 3])).or_default().push(i as u32));
        }
        let behind = |i: usize, a, b| sides.get(&(b, a)).into_iter().flatten().copied().filter(|j| *j as usize != i).collect();
        Mesh { list, near: list.iter().enumerate().map(|(i, t)| [0, 1, 2].map(|k| behind(i, t[k], t[(k + 1) % 3]))).collect() }
    }
    fn free_sides(&self, i: usize, left: &[bool]) -> usize {
        self.near[i].iter().filter(|n| n.iter().any(|j| left[*j as usize])).count()
    }
    /// The side of a triangle between two corners.
    fn side(&self, i: usize, a: u32, b: u32) -> Option<usize> {
        let t = &self.list[i];
        (0..3).find(|k| (t[*k], t[(k + 1) % 3]) == (a, b) || (t[*k], t[(k + 1) % 3]) == (b, a))
    }
    /// A strip from triangle `i` that leaves through its side `k` first.
    fn walk(&self, i: usize, k: usize, left: &mut [bool], random: &mut Random, turns: usize) -> (Vec<u32>, Vec<u32>) {
        let t = &self.list[i];
        let (mut s, mut used, mut now) = (vec![t[(k + 2) % 3], t[k], t[(k + 1) % 3]], vec![i as u32], i);
        left[i] = false;
        loop {
            let n = s.len();
            let (first, before, last) = (s[n - 3], s[n - 2], s[n - 1]);
            let find = |a, b| {
                let k = self.side(now, a, b)?;
                self.near[now][k].iter().copied().filter(|j| left[*j as usize]).min_by_key(|j| self.free_sides(*j as usize, left))
            };
            let (straight, round) = (find(before, last), find(first, last));
            let (next, turn) = match (straight, round) {
                (None, None) => break,
                (Some(a), None) => (a, false),
                (None, Some(b)) => {
                    if random.below(100) >= turns {
                        break;
                    }
                    (b, true)
                }
                (Some(a), Some(b)) => {
                    let turn = self.free_sides(b as usize, left) < self.free_sides(a as usize, left) && random.below(100) < 40;
                    (if turn { b } else { a }, turn)
                }
            };
            if turn {
                s[n - 1] = first;
                s.push(last);
            }
            now = next as usize;
            let k = self.side(now, s[s.len() - 2], s[s.len() - 1]).expect("a common side");
            s.push(self.list[now][(k + 2) % 3]);
            left[now] = false;
            used.push(next);
        }
        (s, used)
    }
    fn go(&self, random: &mut Random, turns: usize) -> Vec<Vec<u32>> {
        let n = self.list.len();
        let (mut left, mut out, mut todo) = (vec![true; n], vec![], vec![vec![]; 4]);
        let mut order: Vec<u32> = (0..n as u32).collect();
        for i in (1..n).rev() {
            order.swap(i, random.below(i + 1));
        }
        for i in order {
            todo[self.free_sides(i as usize, &left)].push(i);
        }
        // the lonely ones first
        while let Some(d) = (0..4).find(|d| !todo[*d].is_empty()) {
            let i = todo[d].pop().unwrap() as usize;
            if !left[i] {
                continue;
            }
            let now = self.free_sides(i, &left);
            if now < d {
                todo[now].push(i as u32);
                continue;
            }
            let mut best: Option<(f32, Vec<u32>, Vec<u32>)> = None;
            for k in 0..3 {
                let (s, used) = self.walk(i, k, &mut left, random, turns);
                used.iter().for_each(|j| left[*j as usize] = true);
                let saved = if s.len() == 3 { 0.0 } else { 9.0 * used.len() as f32 - 3.0 - 3.0 * s.len() as f32 };
                let saved = saved + random.below(100) as f32 * 0.02;
                if best.as_ref().is_none_or(|b| saved > b.0) {
                    best = Some((saved, s, used));
                }
            }
            let (_, s, used) = best.unwrap();
            used.iter().for_each(|j| left[*j as usize] = false);
            for m in used.iter().flat_map(|j| &self.near[*j as usize]).flatten().filter(|m| left[**m as usize]) {
                todo[self.free_sides(*m as usize, &left)].push(*m);
            }
            out.push(s);
        }
        out
    }
}
/// The best strips of each list. A strip of three corners is a single triangle.
pub fn best(lists: &[List], tries: usize) -> Vec<Vec<Vec<u32>>> {
    let numbered: Vec<(usize, &List)> = lists.iter().enumerate().collect();
    let mut out = vec![];
    let one = |(k, list): &(usize, &List)| {
        let (mesh, mut random) = (Mesh::new(list), Random(0x9E3779B97F4A7C15 ^ (*k as u64 * 7919 + 1)));
        let all = (0..tries.max(1)).map(|t| mesh.go(&mut random, [100, 100, 80, 50][t % 4]));
        // of equal ones the first
        Ok(all.min_by_key(|s| bytes(s)).unwrap())
    };
    workers::in_order(workers::usual(), &numbered, one, |_, s| {
        out.push(s);
        Ok(())
    })
    .expect("strips cannot fail");
    out
}
