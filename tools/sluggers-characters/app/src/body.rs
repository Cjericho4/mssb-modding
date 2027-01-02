//! Near and far body: the Super Sluggers mesh on the new skeleton, in the picture places of the recipe.
use crate::fail::*;
use crate::gpc::*;
use crate::job::*;
use crate::lists::*;
use crate::mii;
use crate::num::*;
use crate::skeleton::Skeleton;
use crate::sluggers::{Corner, Group, Mesh, Model};
use crate::thin::Thin;
use serde_json::Value;
use std::collections::BTreeMap;

fn turned(v: V3) -> V3 {
    [v[0], -v[1], -v[2]]
}

/// The recipe's first rule that fits this triangle -> (material, stretch and shift of the picture place).
fn rule(rules: &[Value], picture: usize, second: usize, triangles: usize, stiff: bool, mid: [f64; 2]) -> Res<(usize, Option<[f64; 4]>)> {
    for r in rules {
        let is = |k: &str, v: usize| r[k].as_u64().is_none_or(|x| x as usize == v);
        let low = |k: &str, v: f64| r[k].as_f64().is_none_or(|x| v >= x);
        let high = |k: &str, v: f64| r[k].as_f64().is_none_or(|x| v < x);
        if is("texture", picture)
            && is("second_texture", second)
            && r["max_triangles"].as_u64().is_none_or(|x| triangles as u64 <= x)
            && r["rigid"].as_bool().is_none_or(|x| x == stiff)
            && low("v_min", mid[1])
            && high("v_max", mid[1])
            && low("u_min", mid[0])
            && high("u_max", mid[0])
        {
            let uv = &r["uv"];
            return Ok((u(&r["material"]), uv.is_array().then(|| [f(&uv[0]), f(&uv[1]), f(&uv[2]), f(&uv[3])])));
        }
    }
    fault("no rule of the recipe fits a triangle")
}

pub struct Builder<'a> {
    job: &'a Job<'a>,
    k: &'a Skeleton,
    b: &'a Value,
    head: Place,
}
impl<'a> Builder<'a> {
    pub fn new(job: &'a Job<'a>, k: &'a Skeleton) -> Self {
        let b = &job.c["body"];
        Builder { job, k, b, head: k.world[&(u(&b["rigid_bone"]) as u16)] }
    }
    /// Triangles of the bending mesh and of the stiff head.
    fn neutral(&self, file: usize) -> Res<[Vec<Tri>; 2]> {
        let m = self.job.own(file)?;
        let (b, size, sl) = (self.b, self.job.size, &self.k.source);
        let to_head = self.head.inverse();
        // {joint: [(bone, share)]}, and joints whose weight slides along the limb
        let maps: BTreeMap<usize, Vec<(u16, f64)>> =
            b["weights"].as_object().unwrap().iter().map(|(k, w)| (k.parse().unwrap(), w.as_object().unwrap().iter().map(|(x, y)| (x.parse().unwrap(), f(y))).collect())).collect();
        let ramps: BTreeMap<usize, (u16, u16, V3, V3)> = b["weight_ramps"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.parse().unwrap(), (u(&v[0]) as u16, u(&v[1]) as u16, sl.rest[u(&v[2])].t, sl.rest[u(&v[3])].t)))
            .collect();
        let cut = b["rigid_from_bone"].as_u64().map(|x| x as u16);
        let (mut skin, mut head): (Vec<Tri>, Vec<Tri>) = Default::default();
        for (mi, mesh) in m.meshes.iter().enumerate() {
            if list(&b["without"]).iter().any(|x| u(x) == mi) {
                continue; // his hands are in the hand files
            }
            let owner = m.owner(mi);
            let to = b["rigid_to_skin"][mi.to_string()].as_u64().map(|x| x as u16);
            for g in &mesh.groups {
                let second = g.layer(1).map_or(0, |l| l[0] as usize);
                let wrist = b["wrist"].as_u64().map(|w| (w as usize, self.sleeved(&m, mesh, g)));
                let faces = match &wrist {
                    _ if g.hand().is_none() => &g.faces,
                    Some((_, (faces, _))) => faces,
                    None => continue,
                };
                for t in faces {
                    // the converter was written for the other winding: corners 0, 2, 1
                    let t = [t[0], t[2], t[1]];
                    let mut uv = t.map(|c| mesh.uv[0][c.t.unwrap_or(0) as usize]);
                    let mid = [0, 1].map(|k| snap((uv[0][k] + uv[1][k] + uv[2][k]) / 3.0));
                    let (material, change) = match &wrist {
                        Some((w, (_, places))) if g.hand().is_some() => {
                            uv = t.map(|c| places[&(c.p, c.t.unwrap_or(0))]);
                            (*w, None)
                        }
                        _ => rule(list(&b["rules"]), g.picture(), second, g.faces.len(), !mesh.skinned, mid)?,
                    };
                    if let Some(c) = change {
                        uv = uv.map(|p| [p[0] * c[0] + c[1], p[1] * c[2] + c[3]]);
                    }
                    let mut out = vec![];
                    for (c, uv) in t.iter().zip(uv) {
                        let (p, n) = (mesh.points[c.p as usize], direction(mesh, c));
                        let (mut pos, nrm, mut bones);
                        if mesh.skinned {
                            pos = scale(turned(p), size);
                            nrm = turned(n);
                            let mut w: BTreeMap<u16, f64> = BTreeMap::new();
                            let total: u32 = m.skin[c.p as usize].iter().map(|x| x.1).sum();
                            for (joint, a) in &m.skin[c.p as usize] {
                                let a = *a as f64 / total as f64;
                                let mut give = |b: u16, share: f64| {
                                    if share != 0.0 {
                                        *w.entry(b).or_insert(0.0) += a * share;
                                    }
                                };
                                if let Some((x0, x1, p0, p1)) = ramps.get(joint) {
                                    let d = sub(*p1, *p0);
                                    let h = round(snap((dot(sub(p, *p0), d) / dot(d, d)).clamp(0.0, 1.0) * 8.0)) / 8.0;
                                    if x0 == x1 {
                                        give(*x1, h);
                                    } else {
                                        give(*x0, 1.0 - h);
                                        give(*x1, h);
                                    }
                                } else {
                                    maps.get(joint).ok_or(Fail::Fault(format!("joint {joint} has no bone in the recipe")))?.iter().for_each(|(b, s)| give(*b, *s));
                                }
                            }
                            bones = w.into_iter().collect::<Vec<_>>();
                            // the inner end of a wrist stays in the sleeve, however far the hand bends, and fills its opening
                            if g.hand().is_some() && self.on_arm(&m, c) {
                                let (arm, hand) = if g.hand() == Some('L') { (18, 19) } else { (24, 25) };
                                bones = vec![(arm, 1.0)];
                                let end = turned(self.k.world[&hand].t);
                                let along = unit(sub(end, turned(self.k.world[&arm].t)));
                                let d = sub(pos, end);
                                let x = dot(d, along);
                                pos = add(end, add(scale(along, x + 0.09), scale(sub(d, scale(along, x)), 0.95)));
                            }
                        } else if let Some(bone) = to {
                            // a second stiff piece can ride in the skin on a bone of its own
                            let r = &sl.rest[owner];
                            pos = turned(scale(r.point(p), size));
                            nrm = turned(mv(&r.r, n));
                            bones = vec![(bone, 1.0)];
                        } else {
                            let r = &sl.rest[u(&b["rigid_source_bone"])];
                            pos = to_head.point(scale(r.point(p), size));
                            nrm = mv(&to_head.r, mv(&r.r, n));
                            bones = vec![];
                        }
                        bones.shrink_to_fit();
                        out.push(Vert { pos, nrm, uv, bones });
                    }
                    let is_head = (mesh.skinned || to.is_some()) && cut.is_some_and(|c| out.iter().all(|v| v.bones.len() == 1 && v.bones[0].0 == c));
                    if is_head {
                        for v in &mut out {
                            v.pos = to_head.point(turned(v.pos));
                            v.nrm = mv(&to_head.r, turned(v.nrm));
                            v.bones.clear();
                        }
                    }
                    let [a, b, c]: [Vert; 3] = out.try_into().unwrap();
                    if is_head || (!mesh.skinned && to.is_none()) { &mut head } else { &mut skin }.push((material, [a, c, b]));
                }
            }
        }
        if let Some(mii) = self.job.mii()? {
            let place = sl.rest[u(&b["rigid_source_bone"])];
            let [solid, clear] = [0, 1].map(|k| u(&b["mii_materials"][k]));
            for (line, corners) in &mii.faces {
                let [x, y, z] = corners.map(|c| Vert {
                    pos: to_head.point(scale(place.point(scale(c.pos, mii::UNIT)), size)),
                    nrm: mv(&to_head.r, mv(&place.r, c.nrm)),
                    uv: c.uv,
                    bones: vec![],
                });
                head.push((if *line { clear } else { solid }, [x, y, z]));
            }
        }
        self.close(&mut skin);
        let order: Vec<usize> = list(&b["order"]).iter().map(u).collect();
        for l in [&mut skin, &mut head] {
            l.sort_by_key(|t| order.iter().position(|x| *x == t.0));
        }
        Ok([skin, head])
    }
    /// Does this point hang on the arm rather than on the hand or its fingers?
    fn on_arm(&self, m: &Model, c: &Corner) -> bool {
        let joints = &self.k.source.joints;
        let of_hand = |j: usize| std::iter::successors(Some(j), |j| joints[*j].parent).any(|j| matches!(joints[j].id, 0x13 | 0x19));
        let all = &m.skin[c.p as usize];
        2 * all.iter().filter(|x| !of_hand(x.0)).map(|x| x.1).sum::<u32>() > all.iter().map(|x| x.1).sum()
    }
    /// The end of a hand that hangs on the forearm and reaches into the sleeve: its triangles and picture places. The hand itself is one stiff
    /// piece, so this part belongs to the body, where it bends as in Super Sluggers and joins hand and arm. The hand's picture gets black
    /// towards the hidden end, which is less hidden here, so only the first part of that is kept.
    #[allow(clippy::type_complexity)]
    fn sleeved(&self, m: &Model, mesh: &Mesh, g: &Group) -> (Vec<[Corner; 3]>, BTreeMap<(u16, u16), [f64; 2]>) {
        let arm = |c: &Corner| self.on_arm(m, c);
        let faces: Vec<[Corner; 3]> = g.faces.iter().filter(|t| g.hand().is_some() && t.iter().any(arm)).copied().collect();
        let place = |c: &Corner| mesh.uv[0][c.t.unwrap_or(0) as usize];
        let edge: Vec<f64> = faces.iter().flatten().filter(|c| !arm(c)).map(|c| place(c)[1]).collect();
        let near = edge.iter().sum::<f64>() / edge.len().max(1) as f64;
        let new = |c: &Corner| if arm(c) { [place(c)[0], near + (place(c)[1] - near) * 0.2] } else { place(c) };
        let places = faces.iter().flatten().map(|c| ((c.p, c.t.unwrap_or(0)), new(c))).collect();
        (faces, places)
    }
    /// Closes the open ends of sleeves. A hand or foot here is one stiff piece: where it bends, one could look into the sleeve beside it. So
    /// every end gets a lid in its own colours. The middle of it goes half with the sleeve's bone and half with that of the hand or foot.
    fn close(&self, skin: &mut Vec<Tri>) {
        type Spot = [i64; 3];
        let spot = |v: &Vert| -> Spot { v.pos.map(|x| round(x * 2000.0) as i64) };
        for (bone, next) in self.b["close"].as_object().into_iter().flatten() {
            let (bone, next): (u16, u16) = (bone.parse().unwrap(), u(next) as u16);
            let mut edges: BTreeMap<(Spot, Spot), Vec<(usize, Vert, Vert)>> = BTreeMap::new();
            for (material, t) in skin.iter() {
                for k in 0..3 {
                    let (p, q) = (&t[k], &t[(k + 1) % 3]);
                    let (x, y) = (spot(p), spot(q));
                    edges.entry((x.min(y), x.max(y))).or_default().push((*material, p.clone(), q.clone()));
                }
            }
            let only = |v: &Vert| v.bones.len() == 1 && v.bones[0].0 == bone;
            let rim: Vec<(usize, Vert, Vert)> = edges.into_values().filter(|e| e.len() == 1 && only(&e[0].1) && only(&e[0].2)).flatten().collect();
            if rim.is_empty() {
                continue;
            }
            let part = 1.0 / rim.len() as f64;
            let out = unit(turned(sub(self.k.world[&next].t, self.k.world[&bone].t)));
            let mut middle = rim.iter().fold([0.0; 3], |a, e| add(a, scale(e.1.pos, part)));
            // with a wrist in it, the lid lies deep in the sleeve
            let deep = self.b["wrist"].is_u64() && [0x13, 0x19].contains(&next);
            if deep {
                middle = sub(middle, scale(out, 0.2));
            }
            for (material, p, q) in rim {
                let uv = [0, 1].map(|k| (p.uv[k] + q.uv[k]) / 2.0);
                let centre = Vert { pos: middle, nrm: out, uv, bones: if deep { vec![(bone, 1.0)] } else { vec![(bone, 0.5), (next, 0.5)] } };
                skin.push((material, [Vert { nrm: out, ..q }, Vert { nrm: out, ..p }, centre]));
            }
        }
    }
    fn layout(&self, old: &Layout, head: u16) -> Layout {
        let k = self.k;
        let ix = |b: u16| k.order.iter().position(|x| *x == b).unwrap();
        let kids = |p: Option<u16>| k.order.iter().copied().filter(|b| k.parent[b] == p).collect::<Vec<u16>>();
        let bones = k.order.iter().map(|b| {
            let siblings = kids(k.parent[b]);
            let j = siblings.iter().position(|x| x == b).unwrap();
            let (q, t) = (matq(&k.local[b].r).map(snap), k.local[b].t.map(snap));
            Bone {
                id: *b,
                parent: k.parent[b].map(ix),
                previous: j.checked_sub(1).map(|j| ix(siblings[j])),
                next: siblings.get(j + 1).map(|b| ix(*b)),
                child: kids(Some(*b)).first().map(|b| ix(*b)),
                mesh: if *b as usize == u(&self.b["rigid_bone"]) { head } else { 0xFFFF },
                inherit: 1,
                priority: 0,
                control: Some((12, [1.0, 1.0, 1.0, q[0], q[1], q[2], q[3], t[0], t[1], t[2], 0.0, 0.0])),
            }
        });
        Layout { root: ix(0), name: format!("{}00.gpc", self.job.c["model_name"].as_str().unwrap()), bones: bones.collect(), ..old.clone() }
    }
    fn pack(&self, file: usize, skin: &[Tri], head: &[Tri], pictures: &[u8]) -> Res<Vec<u8>> {
        let stock = self.job.stock(self.b["template"].as_u64().map_or(self.job.base, |t| t as usize), file)?;
        let old = read_body(&stock)?;
        let s = old.layout.skin as usize;
        let h = 1 - s;
        let layout = self.layout(&old.layout, h as u16);
        let rank: BTreeMap<u16, usize> = layout.order().iter().enumerate().map(|(i, b)| (layout.bones[*b].id, i)).collect();
        // material -> picture place, highlight, and how the triangles are drawn
        let looks = |material: usize, first: bool, vcd: u32| {
            let m = &self.b["materials"][material.to_string()];
            let picture = hex(&self.b["texture_words"][u(&m[0]).to_string()]);
            let light = hex(&self.b[if m[1] == "GLINT" { "glint" } else { "soft" }]);
            let open = [0xFE00C000, hex(&m[2]), 0xFE00FFE3, 0x410004A1, 0x40000017].map(Cmd::Bp).to_vec();
            let mut v = vec![State::new(1, picture), State::new(1, light), State { pad8: 228, ..State::new(3, 1) }];
            if first {
                v.push(State::new(2, vcd));
            }
            v.last_mut().unwrap().commands = Some(open);
            v
        };
        let (mut body, lists) = bending(&old.shapes[s], &old.skin, skin, &rank, &looks)?;
        let mut stiff = stiff(&old.shapes[h], head, &looks)?;
        let name = self.job.c["model_name"].as_str().unwrap();
        body.name = format!("{name}_body");
        stiff.name = format!("{name}_head");
        let shapes = if s == 0 { [body, stiff] } else { [stiff, body] };
        if workspace(&layout, &shapes) > 0x86A0 {
            return fault("too many bones for the memory of one player");
        }
        write_body(pictures, &layout, &shapes, &lists)
    }
    /// File 0 (near) or 1 (far).
    pub fn build(&self, file: usize, pictures: &[u8]) -> Res<Vec<u8>> {
        let [skin, head] = self.neutral(file)?;
        let mut b = self.pack(file, &skin, &head, pictures)?;
        let thin = &self.b["thin"][file.to_string()];
        let Some(most) = thin["max_bytes"].as_u64().map(|m| m as usize).filter(|m| b.len() > *m) else { return Ok(b) };
        // materials and picture areas that must keep their shape
        let protect = |material: usize, uv: [f64; 2]| {
            let hit = |q: &&Value| {
                let a = &q["uv"];
                list(&q["materials"]).iter().any(|m| u(m) == material) && (a.is_null() || (f(&a[0]) <= uv[0] && uv[0] <= f(&a[2]) && f(&a[1]) <= uv[1] && uv[1] <= f(&a[3])))
            };
            list(&thin["protect"]).iter().filter(hit).fold(1.0, |r: f64, q| r.max(f(&q["factor"])))
        };
        let head_place = Place { r: mm(&TURN, &self.head.r), t: mv(&TURN, self.head.t) };
        let mut t = Thin::new([skin, head], &protect, head_place);
        let mut n = t.corners();
        while b.len() > most {
            let before = t.corners();
            n = before.min(n) - 6.max((b.len() - most) / 46);
            t.run(n);
            let [s, h] = t.parts();
            b = self.pack(file, &s, &h, pictures)?;
            if t.corners() >= before {
                return fault("the body cannot be made small enough");
            }
        }
        Ok(b)
    }
}
fn direction(m: &Mesh, c: &Corner) -> V3 {
    unit(m.normals.get(c.n.unwrap_or(c.p) as usize).copied().unwrap_or([0.0, 0.0, 1.0]))
}
