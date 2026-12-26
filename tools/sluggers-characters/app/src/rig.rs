//! Skeletons of both games, posed the way the games do it, and meshes that hang on them.
use crate::clips::Pose;
use crate::fail::*;
use crate::gpc;
use crate::num::*;
use crate::sluggers::Model;
use std::collections::HashMap;

/// Pose per joint number.
pub type Poses = HashMap<u16, Pose>;

#[derive(Clone, Debug)]
pub struct Joint {
    /// Bone number (Superstar Baseball) or track (Super Sluggers).
    pub id: u16,
    pub parent: Option<usize>,
    pub r: M3,
    pub t: V3,
    pub s: V3,
}
#[derive(Clone, Debug)]
pub struct Rig {
    pub joints: Vec<Joint>,
    up: M3,
    pub rest: Vec<Place>,
}
fn scaled(r: &M3, s: V3) -> M3 {
    r.map(|row| [row[0] * s[0], row[1] * s[1], row[2] * s[2]])
}

impl Rig {
    pub fn new(joints: Vec<Joint>, up: M3) -> Rig {
        let mut r = Rig { joints, up, rest: vec![] };
        r.rest = r.pose(&Poses::new());
        r
    }
    pub fn stock(l: &gpc::Layout) -> Rig {
        let order = l.order();
        let place: HashMap<usize, usize> = order.iter().enumerate().map(|(i, b)| (*b, i)).collect();
        let joints = order.iter().map(|b| {
            let b = &l.bones[*b];
            let (kind, v) = b.control.unwrap_or((0, [0.0; 12]));
            let turn = if kind & 4 != 0 {
                [v[3], v[4], v[5], v[6]]
            } else if kind & 2 != 0 {
                euler([v[3], v[4], v[5]])
            } else {
                [0.0, 0.0, 0.0, 1.0]
            };
            Joint {
                id: b.id,
                parent: b.parent.map(|p| place[&p]),
                r: qmat(turn),
                t: if kind & 8 != 0 { [v[7], v[8], v[9]] } else { [0.0; 3] },
                s: if kind & 1 != 0 { [v[0], v[1], v[2]] } else { [1.0; 3] },
            }
        });
        Rig::new(joints.collect(), TURN)
    }
    pub fn sluggers(m: &Model) -> Rig {
        Rig::new(m.bones.iter().map(|b| Joint { id: b.track, parent: b.parent, r: qmat(b.turn), t: b.place, s: [1.0; 3] }).collect(), EYE)
    }
    /// Place of a joint in the list.
    pub fn ix(&self, id: u16) -> usize {
        self.find(id).unwrap_or_else(|| panic!("joint {id} is missing"))
    }
    pub fn find(&self, id: u16) -> Option<usize> {
        self.joints.iter().position(|j| j.id == id && id != 0xFFFF)
    }
    /// Every joint in model space.
    pub fn pose(&self, p: &Poses) -> Vec<Place> {
        let mut out: Vec<Place> = Vec::with_capacity(self.joints.len());
        for j in &self.joints {
            let (mut r, mut t, mut s) = (j.r, j.t, j.s);
            if let Some(c) = p.get(&j.id) {
                r = c.turn.map_or(r, qmat);
                t = c.place.unwrap_or(t);
                s = c.scale.unwrap_or(s);
            }
            let local = Place { r: scaled(&r, s), t };
            out.push(match j.parent {
                Some(p) => out[p].then(&local),
                None => Place { r: self.up, t: [0.0; 3] }.then(&local),
            });
        }
        out
    }
}
pub fn euler(d: V3) -> Quat {
    let [x, y, z] = d.map(|v| radians(v) / 2.0);
    let (cx, sx, cy, sy, cz, sz) = (cos(x), sin(x), cos(y), sin(y), cos(z), sin(z));
    [sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz]
}
pub fn poses(list: Vec<(u16, Pose)>) -> Poses {
    list.into_iter().collect()
}

/// Triangles of a finished body with their picture, as they are drawn.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub picture: usize,
    pub highlight: Option<usize>,
    pub repeat: [u32; 2],
    pub highlight_repeat: [u32; 2],
    /// Which side is left out: 1 or 2 = the back.
    pub cull: u32,
    /// Number of the mesh and its corners: point, direction, picture place.
    pub mesh: usize,
    pub corners: Vec<[(usize, usize, usize); 3]>,
}
/// Does the console draw exactly these triangles, given as numbers of points? A mistake in a drawing list gives holes that nobody sees in the file.
pub fn complete(shape: &gpc::Shape, wanted: impl Iterator<Item = [u32; 3]>) -> Res<()> {
    let first_lowest = |t: [u32; 3]| (0..3).map(|k| [t[k], t[(k + 1) % 3], t[(k + 2) % 3]]).min().unwrap();
    let drawn = drawn(std::slice::from_ref(shape))?;
    let mut seen: Vec<[u32; 3]> = drawn.iter().flat_map(|d| &d.corners).map(|t| first_lowest(t.map(|c| c.0 as u32))).collect();
    let mut wanted: Vec<[u32; 3]> = wanted.map(first_lowest).collect();
    // strips bring triangles without a surface with them
    seen.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    wanted.retain(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]);
    seen.sort_unstable();
    wanted.sort_unstable();
    if seen != wanted { fault(format!("the mesh {} would have holes: {} of {} triangles are drawn", shape.name, seen.len(), wanted.len())) } else { Ok(()) }
}
/// Everything a body or hand file draws, as the console sees it.
pub fn drawn(shapes: &[gpc::Shape]) -> Res<Vec<Drawn>> {
    let mut out = vec![];
    for (mesh, s) in shapes.iter().enumerate() {
        let (mut first, mut second, mut vcd) = (0u32, None, 0u32);
        for st in &s.states {
            match (st.id, st.setting >> 13 & 7) {
                (1, 0) => (first, second) = (st.setting, None),
                (1, 1) => second = Some(st.setting),
                (2, _) => vcd = st.setting,
                _ => {}
            }
            let present: Vec<u32> = (0..16).filter(|k| vcd >> (2 * k) & 3 != 0).collect();
            let place = |k: u32| present.iter().position(|x| *x == k);
            let (p, n, t) = (place(1), place(2), place(5));
            let (mut corners, mut cull) = (vec![], 1);
            for c in st.commands.iter().flatten() {
                match c {
                    gpc::Cmd::Bp(v) if v >> 24 == 0 => cull = v >> 14 & 3,
                    gpc::Cmd::Draw(op, v) => {
                        // with numbers of 8 bits, 255 means: leave this point out
                        let short = vcd >> 2 & 3 == 2;
                        let v: Vec<&Vec<u32>> = v.iter().filter(|c| !(short && p.is_some_and(|p| c[p] == 255))).collect();
                        let one = |i: usize| -> (usize, usize, usize) {
                            let g = |k: Option<usize>| k.map_or(0, |k| v[i][k] as usize);
                            (g(p), if s.points.width == 6 { g(p) } else { g(n) }, g(t))
                        };
                        let m = v.len();
                        match op & 0xF8 {
                            0x90 => (0..m / 3).for_each(|j| corners.push([3 * j, 3 * j + 1, 3 * j + 2].map(one))),
                            0x98 => (0..m.saturating_sub(2)).for_each(|j| corners.push(if j % 2 == 0 { [j, j + 1, j + 2] } else { [j + 1, j, j + 2] }.map(one))),
                            0xA0 => (0..m.saturating_sub(2)).for_each(|j| corners.push([0, j + 1, j + 2].map(one))),
                            0x80 => (0..m / 4).for_each(|j| {
                                corners.push([4 * j, 4 * j + 1, 4 * j + 2].map(one));
                                corners.push([4 * j, 4 * j + 2, 4 * j + 3].map(one));
                            }),
                            _ => return fault("unknown primitive"),
                        }
                    }
                    _ => {}
                }
            }
            if !corners.is_empty() {
                let repeat = |w: u32| [w >> 16 & 15, w >> 20 & 15];
                out.push(Drawn {
                    picture: (first & 0x1FFF) as usize,
                    highlight: second.map(|w| (w & 0x1FFF) as usize),
                    repeat: repeat(first),
                    highlight_repeat: second.map_or([0; 2], repeat),
                    cull,
                    mesh,
                    corners,
                });
            }
        }
    }
    Ok(out)
}
