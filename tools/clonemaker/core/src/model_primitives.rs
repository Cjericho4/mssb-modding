//! Retail converter command shape, matching import_model.py's stable tie breaking.
use std::collections::{BTreeMap, BTreeSet};
const TRIANGLES: u8 = 0x90;
const QUADS: u8 = 0x80;
const STRIP: u8 = 0x98;
const FAN: u8 = 0xa0;
const PHASES: [u8; 4] = [TRIANGLES, QUADS, STRIP, FAN];
const MAX_VERTICES: usize = 65535;
const FAN_MAX: usize = 6;
type Triangle = [usize; 3];
type Draw = (u8, Vec<usize>);
fn turn_from(t: &Triangle, a: usize, b: usize) -> Option<usize> {
    (0..3)
        .find(|&k| t[k] == a && t[(k + 1) % 3] == b)
        .map(|k| t[(k + 2) % 3])
}
fn next_edge(v: &[usize], fan: bool) -> (usize, usize) {
    let n = v.len();
    if fan {
        (v[0], v[n - 1])
    } else if n % 2 == 1 {
        (v[n - 1], v[n - 2])
    } else {
        (v[n - 2], v[n - 1])
    }
}
fn distinct(t: &Triangle) -> bool {
    t[0] != t[1] && t[1] != t[2] && t[2] != t[0]
}
fn run_at(tris: &[Triangle], i: usize, fan: bool) -> Vec<usize> {
    let cap = if fan { FAN_MAX } else { 128 };
    let mut v = tris[i].to_vec();
    for t in &tris[i + 1..] {
        if v.len() >= cap {
            break;
        }
        let (a, b) = next_edge(&v, fan);
        let Some(x) = turn_from(t, a, b) else {
            break;
        };
        if x == a || x == b {
            break;
        }
        v.push(x);
    }
    v
}
fn quad_at(tris: &[Triangle], i: usize) -> Option<Vec<usize>> {
    let next = tris.get(i + 1)?;
    let t = tris[i];
    for k in 0..3 {
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        if let Some(d) = turn_from(next, a, c)
            && d != a
            && d != c
        {
            return Some(vec![a, b, c, d]);
        }
    }
    None
}
#[derive(Clone, Default)]
struct Best {
    cost: (usize, usize),
    choice: Option<(usize, usize, Vec<usize>)>,
}
fn in_order_commands(tris: &[Triangle]) -> Vec<Draw> {
    let n = tris.len();
    let mut best = vec![vec![Best::default(); 4]; n + 1];
    for i in (0..n).rev() {
        let mut options = vec![(0, 1, tris[i].to_vec())];
        if distinct(&tris[i]) {
            let strip = run_at(tris, i, false);
            let fan = run_at(tris, i, true);
            if let Some(q) = quad_at(tris, i) {
                options.push((1, 2, q));
            }
            for length in (5..=strip.len()).rev() {
                options.push((2, length - 2, strip[..length].to_vec()));
            }
            for length in (5..=fan.len()).rev() {
                options.push((3, length - 2, fan[..length].to_vec()));
            }
        }
        for p in (0..4).rev() {
            let mut chosen = Best {
                cost: (usize::MAX / 2, 0),
                choice: None,
            };
            for (phase, count, verts) in &options {
                if *phase < p {
                    continue;
                }
                let rest = best[i + count][*phase].cost;
                let cost = (verts.len() + rest.0, usize::from(*phase >= 2) + rest.1);
                if chosen.choice.is_none() || cost < chosen.cost {
                    chosen = Best {
                        cost,
                        choice: Some((*phase, *count, verts.clone())),
                    };
                }
            }
            best[i][p] = chosen;
        }
    }
    let (mut i, mut p) = (0, 0);
    let mut out = Vec::new();
    while i < n {
        let (phase, count, verts) = best[i][p].choice.take().unwrap();
        out.push((PHASES[phase], verts));
        i += count;
        p = phase;
    }
    out
}
fn greedy_commands(tris: &[Triangle]) -> Vec<Draw> {
    let mut used = vec![false; tris.len()];
    let mut edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (i, t) in tris.iter().enumerate() {
        if distinct(t) {
            for k in 0..3 {
                edges.entry((t[k], t[(k + 1) % 3])).or_default().push(i);
            }
        }
    }
    let mut out = Vec::new();
    for (i, t) in tris.iter().enumerate() {
        if used[i] {
            continue;
        }
        used[i] = true;
        let mut best = (Vec::new(), BTreeSet::new(), false);
        if distinct(t) {
            for rotation in 0..3 {
                for fan in [false, true] {
                    let mut v = vec![t[rotation], t[(rotation + 1) % 3], t[(rotation + 2) % 3]];
                    let mut taken = BTreeSet::new();
                    let cap = if fan { FAN_MAX } else { MAX_VERTICES };
                    while v.len() < cap {
                        let (a, b) = next_edge(&v, fan);
                        let k = edges
                            .get(&(a, b))
                            .and_then(|ks| ks.iter().find(|&&k| !used[k] && !taken.contains(&k)))
                            .copied();
                        let Some(k) = k else {
                            break;
                        };
                        v.push(turn_from(&tris[k], a, b).unwrap());
                        taken.insert(k);
                    }
                    if v.len() > best.0.len() {
                        best = (v, taken, fan);
                    }
                }
            }
        }
        let (v, taken, fan) = best;
        if v.len() >= 5 {
            for k in taken {
                used[k] = true;
            }
            out.push((if fan { FAN } else { STRIP }, v));
        } else {
            out.push((TRIANGLES, t.to_vec()));
        }
    }
    out
}
pub(super) fn gx_primitives(tris: &[Triangle]) -> Vec<Draw> {
    let ordered = in_order_commands(tris);
    let loose: Vec<_> = ordered
        .iter()
        .filter(|(op, _)| *op == TRIANGLES)
        .flat_map(|(_, v)| v.as_chunks::<3>().0.iter().copied())
        .collect();
    let mut commands = greedy_commands(&loose);
    commands.extend(ordered.into_iter().filter(|(op, _)| *op != TRIANGLES));
    let mut out = Vec::new();
    for (op, multiple) in [(TRIANGLES, 3), (QUADS, 4)] {
        let vertices: Vec<_> = commands
            .iter()
            .filter(|(o, _)| *o == op)
            .flat_map(|(_, v)| v.iter().copied())
            .collect();
        for part in vertices.chunks(MAX_VERTICES - MAX_VERTICES % multiple) {
            out.push((op, part.to_vec()));
        }
    }
    out.extend(
        commands
            .into_iter()
            .filter(|(op, _)| *op != TRIANGLES && *op != QUADS),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flatten(commands: &[Draw]) -> Vec<Triangle> {
        let mut out = Vec::new();
        for (op, v) in commands {
            match *op {
                TRIANGLES => out.extend(v.as_chunks::<3>().0.iter().copied()),
                QUADS => {
                    for q in v.as_chunks::<4>().0 {
                        out.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
                    }
                }
                STRIP | FAN => {
                    for k in 2..v.len() {
                        out.push(if *op == FAN {
                            [v[0], v[k - 1], v[k]]
                        } else if k % 2 == 0 {
                            [v[k - 2], v[k - 1], v[k]]
                        } else {
                            [v[k - 1], v[k - 2], v[k]]
                        });
                    }
                }
                _ => panic!("unexpected opcode"),
            }
        }
        out
    }
    fn canonical(tris: &[Triangle]) -> Vec<Triangle> {
        let mut out: Vec<_> = tris
            .iter()
            .map(|t| {
                let k = (0..3).min_by_key(|&k| t[k]).unwrap();
                [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]
            })
            .collect();
        out.sort();
        out
    }
    #[test]
    fn retail_shape_comes_back() {
        let commands = vec![
            (TRIANGLES, vec![1, 2, 3, 4, 5, 6]),
            (QUADS, vec![7, 8, 9, 10, 11, 12, 13, 14]),
            (STRIP, vec![20, 21, 22, 23, 24, 25, 26]),
            (STRIP, vec![30, 31, 32, 33, 34]),
            (FAN, vec![40, 41, 42, 43, 44, 45]),
            (FAN, vec![50, 51, 52, 53, 54]),
        ];
        assert_eq!(gx_primitives(&flatten(&commands)), commands);
    }
    #[test]
    fn scrambled_grid_preserves_winding_and_strips() {
        let n = 6;
        let v = |x: usize, y: usize| y * (n + 1) + x;
        let mut tris = Vec::new();
        for y in 0..n {
            for x in 0..n {
                tris.extend([
                    [v(x, y), v(x + 1, y), v(x, y + 1)],
                    [v(x + 1, y), v(x + 1, y + 1), v(x, y + 1)],
                ]);
            }
        }
        let tris: Vec<_> = (0..3)
            .flat_map(|offset| tris.iter().skip(offset).step_by(3).copied())
            .collect();
        let commands = gx_primitives(&tris);
        assert_eq!(canonical(&flatten(&commands)), canonical(&tris));
        assert!(commands.iter().map(|(_, v)| v.len()).sum::<usize>() < 3 * tris.len() * 2 / 3);
        for op in [TRIANGLES, QUADS] {
            assert!(commands.iter().filter(|(o, _)| *o == op).count() <= 1);
        }
        assert!(
            commands
                .iter()
                .filter(|(op, _)| *op == FAN)
                .all(|(_, v)| v.len() <= FAN_MAX)
        );
    }
    #[test]
    fn degenerates_stay_loose() {
        let tris = [[1, 1, 2], [1, 2, 3], [3, 2, 4], [3, 4, 5]];
        let commands = gx_primitives(&tris);
        assert_eq!(commands[0], (TRIANGLES, vec![1, 1, 2]));
        assert_eq!(canonical(&flatten(&commands)), canonical(&tris));
    }
    #[test]
    fn long_strip_splits_at_u16_count() {
        let tris: Vec<_> = (0..70000)
            .map(|k| {
                if k % 2 == 0 {
                    [k, k + 1, k + 2]
                } else {
                    [k + 1, k, k + 2]
                }
            })
            .collect();
        let tris: Vec<_> = (0..2)
            .flat_map(|offset| tris.iter().skip(offset).step_by(2).copied())
            .collect();
        let commands = gx_primitives(&tris);
        assert_eq!(commands.iter().filter(|(op, _)| *op == STRIP).count(), 2);
        assert!(commands.iter().all(|(_, v)| v.len() <= MAX_VERTICES));
        assert_eq!(canonical(&flatten(&commands)), canonical(&tris));
    }
    #[test]
    fn quad_count_splits_on_quad_boundary() {
        let tris: Vec<_> = (0..16384)
            .flat_map(|i| {
                let a = i * 4;
                [[a, a + 1, a + 2], [a, a + 2, a + 3]]
            })
            .collect();
        let commands = gx_primitives(&tris);
        assert_eq!(
            commands
                .iter()
                .map(|(op, v)| (*op, v.len()))
                .collect::<Vec<_>>(),
            vec![(QUADS, 65532), (QUADS, 4)]
        );
        assert_eq!(canonical(&flatten(&commands)), canonical(&tris));
    }
}
