//! Super Sluggers clips -> the animation files of Superstar Baseball, on the new skeleton.
use crate::bytes::*;
use crate::clips::{Clip, Pose};
use crate::fail::*;
use crate::gpc;
use crate::job::*;
use crate::lists::whole;
use crate::num::*;
use crate::rig::*;
use crate::skeleton::Skeleton;
use crate::table::*;
use std::collections::{BTreeMap, HashMap};

/// The animation files that an exhibition match loads.
pub const LOADED: [usize; 7] = [2, 3, 4, 5, 6, 16, 17];
/// Length of every clip and whether it repeats, for the hand scripts: by (file, clip).
pub type Used = HashMap<(usize, usize), (f64, bool)>;
/// The game moves the player to wherever his hips go. In these clips they follow the base character's path over the ground, because the
/// distance counts: dives, a dropped ball, jumps and climbing in the field, and slides into a base. In all others he keeps his own steps.
const PATHS: [(usize, &[usize]); 2] = [(4, &[26, 27, 28, 38, 41]), (3, &[5, 6, 7])];
/// The two pitches: clip, the way back, waiting where he landed, and when the ball leaves the hand. See `mound`.
const PITCHES: [(usize, usize, usize, f64); 2] = [(1, 2, 10, 50.0), (3, 4, 11, 30.0)];
/// The back foot stands on the pitcher's rubber: from the middle this far to the side, and this far in front or behind.
const RUBBER: (f64, [f64; 2]) = (0.25, [-0.12, 0.05]);
/// Clips of the pitcher on the rubber, besides the pitches themselves: waiting, tired, the stretch, taking the mound. Tired and the stretch
/// begin and end where he waits.
const WAITS: [usize; 4] = [0, 7, 8, 9];
const BACK: [usize; 2] = [7, 8];
/// After a strikeout, and after a walk. The game puts the pitcher where he stands at that moment, so these start in the middle, or he jumps.
const VERDICTS: [usize; 2] = [5, 6];
const CORE: [u16; 18] = [5, 6, 8, 9, 16, 17, 18, 19, 22, 23, 24, 25, 28, 29, 30, 32, 33, 34];

/// One moment of a finished clip. Bones are in the order of `Converter::bones`.
#[derive(Clone)]
struct Frame {
    turn: Vec<Quat>,
    /// Only if this character stretches.
    size: Option<Vec<V3>>,
    /// Places of the few bones that move on their own, by their position in `moves`.
    moves: Option<Vec<V3>>,
    hip: V3,
}
type Frames = Vec<(f64, Frame)>;
/// Extra track: bone, number format, kind, curve, keys.
type Extra = (u16, u8, u8, u8, Vec<(f64, Vec<u8>)>);

/// Weighted points of the finished body, to see how deep it sinks into the ground.
struct Floor {
    rig: Rig,
    inverse: Vec<Place>,
    points: Vec<(V3, Vec<(usize, f64)>)>,
}
impl Floor {
    fn new(body: &[u8], ignore: &[u16]) -> Res<Floor> {
        let b = gpc::read_body(body)?;
        let rig = Rig::stock(&b.layout);
        let order = b.layout.order();
        let s = b.layout.skin as usize;
        let weights = gpc::weights(body, b.shapes[s].points.rows.len());
        let ignore: Vec<usize> = ignore.iter().map(|b| rig.ix(*b)).collect();
        let mut points = vec![];
        for d in drawn(&b.shapes)? {
            let mut seen: Vec<usize> = d.corners.iter().flatten().map(|c| c.0).collect();
            seen.sort_unstable();
            seen.dedup();
            let shape = &b.shapes[d.mesh];
            let owner = order.iter().position(|i| b.layout.bones[*i].mesh as usize == d.mesh);
            for i in seen {
                let r = shape.points.row(i);
                let p = [r[0], r[1], r[2]];
                let (p, w) = if d.mesh == s { (mv(&TURN, p), weights[i].clone()) } else { (rig.rest[owner.unwrap()].point(p), vec![(owner.unwrap(), 1.0)]) };
                if w.iter().filter(|x| ignore.contains(&x.0)).map(|x| x.1).sum::<f64>() < 0.2 {
                    points.push((p, w));
                }
            }
        }
        let inverse = rig.rest.iter().map(Place::inverse).collect();
        Ok(Floor { rig, inverse, points })
    }
    fn lowest(&self, p: &Poses) -> f64 {
        let w = self.rig.pose(p);
        let up: Vec<(V3, f64)> = w
            .iter()
            .zip(&self.inverse)
            .map(|(a, b)| {
                let m = a.then(b);
                (m.r[1], m.t[1])
            })
            .collect();
        self.points.iter().map(|(p, w)| w.iter().map(|(b, s)| s * (dot(up[*b].0, *p) + up[*b].1)).sum::<f64>()).fold(f64::MAX, f64::min)
    }
}

pub struct Converter<'a> {
    job: &'a Job<'a>,
    k: &'a Skeleton,
    base: Rig,
    bones: Vec<u16>,
    parent: Vec<Option<usize>>,
    /// Joint of Super Sluggers and joint of the base for every bone.
    track: Vec<usize>,
    base_joint: Vec<usize>,
    rest: Vec<M3>,
    parent_rest: Vec<M3>,
    source_rest: Vec<M3>,
    base_rest: Vec<M3>,
    /// {file: [(bone, joint)]}: a bone that follows another joint in these clips.
    track_in: HashMap<usize, Vec<(usize, usize)>>,
    /// Joint scale -> bone scale.
    stretch: Option<Vec<M3>>,
    moves: Vec<usize>,
    hang: Option<((usize, usize, f64), Vec<usize>)>,
    hip_scale: f64,
    top: f64,
    yaw: [Vec<bool>; 2],
    arms: Vec<bool>,
    table: BTreeMap<usize, Bank>,
    aims: std::cell::RefCell<HashMap<usize, f64>>,
    floor: Floor,
}

fn smooth(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}
/// Between two turns, the shorter way round.
fn between(a: &Quat, b: &Quat, u: f64) -> Quat {
    let d = qdot(a, b);
    let b = if snap(d) >= 0.0 { *b } else { b.map(|x| -x) };
    let angle = acos(d.abs().min(1.0));
    let q = if angle < 1e-4 {
        [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * u)
    } else {
        let (p, q, s) = (sin((1.0 - u) * angle), sin(u * angle), sin(angle));
        [0, 1, 2, 3].map(|i| (p * a[i] + q * b[i]) / s)
    };
    qunit(q)
}
fn about(axis: V3, angle: f64) -> M3 {
    let [x, y, z] = scale(axis, 1.0 / norm(axis));
    let k = [[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]];
    let (s, c, k2) = (sin(radians(angle)), 1.0 - cos(radians(angle)), mm(&k, &k));
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| EYE[i][j] + s * k[i][j] + c * k2[i][j]))
}
fn line3(a: V3, b: V3, u: f64) -> V3 {
    [0, 1, 2].map(|i| a[i] * (1.0 - u) + b[i] * u)
}
fn mix(a: &Frame, b: &Frame, u: f64) -> Frame {
    let both = |x: &Option<Vec<V3>>, y: &Option<Vec<V3>>| x.as_ref().map(|x| x.iter().zip(y.as_ref().unwrap_or(x)).map(|(p, q)| line3(*p, *q, u)).collect());
    Frame { turn: a.turn.iter().zip(&b.turn).map(|(x, y)| between(x, y, u)).collect(), size: both(&a.size, &b.size), moves: both(&a.moves, &b.moves), hip: line3(a.hip, b.hip, u) }
}
fn without_scale(p: Vec<(u16, Pose)>) -> Poses {
    p.into_iter().map(|(k, v)| (k, Pose { scale: None, ..v })).collect()
}

impl<'a> Converter<'a> {
    pub fn new(job: &'a Job<'a>, k: &'a Skeleton, near: &[u8]) -> Res<Self> {
        let c = &job.c["clips"];
        let bones = ids(&c["output_bones"]);
        let base = Rig::stock(&gpc::read_body(&job.stock(job.base, 0)?)?.layout);
        let ix = |b: u16| bones.iter().position(|x| *x == b);
        let track: Vec<usize> = bones.iter().map(|b| k.source.ix(k.track[b].unwrap())).collect();
        let base_joint: Vec<usize> = bones.iter().map(|b| base.find(c["base_bone_for"][b.to_string()].as_u64().map_or(*b, |x| x as u16)).unwrap_or(0)).collect();
        let rest: Vec<M3> = bones.iter().map(|b| k.world[b].rot()).collect();
        let source_rest: Vec<M3> = track.iter().map(|j| t(&k.source.rest[*j].rot())).collect();
        let stretch = (c["scale"].is_string() || c["scale"] == true).then(|| (0..bones.len()).map(|i| mm(&source_rest[i], &rest[i]).map(|r| r.map(f64::abs))).collect());
        let by_file = |(f, v): (&String, &serde_json::Value)| {
            (f.parse().unwrap(), v.as_object().unwrap().iter().map(|(b, t)| (ix(b.parse().unwrap()).unwrap(), k.source.ix(u(t) as u16))).collect())
        };
        let hang = &c["hang"];
        let below = |top: u16| bones.iter().map(|b| k.below(*b, top)).collect::<Vec<bool>>();
        let yaw = ids(&c["yaw_from"]);
        Ok(Converter {
            floor: Floor::new(near, &ids(&c["floor_ignore_bones"]))?,
            table: table(job)?,
            parent: bones.iter().map(|b| k.parent[b].and_then(ix)).collect(),
            parent_rest: bones.iter().map(|b| k.world[&k.parent[b].unwrap()].rot()).collect(),
            base_rest: base_joint.iter().map(|j| t(&base.rest[*j].rot())).collect(),
            track_in: c["track_in"].as_object().into_iter().flatten().map(by_file).collect(),
            moves: ids(&c["moves"]).iter().map(|b| ix(*b).unwrap()).collect(),
            hang: hang.is_object().then(|| ((u(&hang["clip"][0]), u(&hang["clip"][1]), f(&hang["clip"][2])), ids(&hang["bones"]).iter().map(|b| ix(*b).unwrap()).collect())),
            hip_scale: k.world[&4].t[1] / base.rest[base.ix(4)].t[1],
            top: k.world[&4].t[1] * 1.02,
            yaw: [below(yaw[0]), below(yaw[1])],
            arms: bones.iter().map(|b| k.below(*b, 16) || k.below(*b, 22)).collect(),
            aims: Default::default(),
            job,
            k,
            base,
            bones,
            track,
            base_joint,
            rest,
            source_rest,
            stretch,
        })
    }
    fn length(&self, s: Source) -> Res<f64> {
        Ok(match s {
            Source::Own(f, c) => self.job.clips(f)?[c].length(),
            Source::Base(f, c) => self.job.bank(f)?[c].length(),
            Source::Mix(..) => 30.0,
        })
    }
    /// Hips of the base character.
    fn base_hip(&self, c: &Clip, t: f64) -> V3 {
        self.base.pose(&poses(c.at(t.min(c.length()))))[self.base.ix(4)].t
    }
    /// Turn of every bone in upright space, and the hips.
    fn world(&self, s: Source, time: f64) -> Res<(Vec<M3>, V3)> {
        match s {
            Source::Own(f, c) => {
                let p = self.job.clips(f)?[c].at(time);
                let w = self.k.source.pose(&if self.stretch.is_some() { without_scale(p) } else { poses(p) });
                let other = self.track_in.get(&f);
                let turns = (0..self.bones.len()).map(|i| match other.and_then(|o| o.iter().find(|x| x.0 == i)) {
                    Some((_, j)) => mm(&mm(&w[*j].rot(), &t(&self.k.source.rest[*j].rot())), &self.rest[i]),
                    None => mm(&mm(&w[self.track[i]].rot(), &self.source_rest[i]), &self.rest[i]),
                });
                Ok((turns.collect(), scale(w[self.k.source.ix(4)].t, self.job.size)))
            }
            Source::Base(f, c) => {
                let w = self.base.pose(&poses(self.job.bank(f)?[c].at(time)));
                let mut o: Vec<M3> = (0..self.bones.len()).map(|i| mm(&mm(&w[self.base_joint[i]].rot(), &self.base_rest[i]), &self.rest[i])).collect();
                if let Some(((f, c, at), bones)) = &self.hang {
                    // bones the base has nothing for (pigtails): as in the character's own idle clip, on the base's moving head
                    let own = self.local(&self.world(Source::Own(*f, *c), *at)?.0);
                    for b in bones {
                        o[*b] = mm(&self.above(&o, *b), &qmat(own[*b]));
                    }
                }
                Ok((o, scale(w[self.base.ix(4)].t, self.hip_scale)))
            }
            Source::Mix(..) => fault("a mixture has no pose of its own"),
        }
    }
    fn above(&self, o: &[M3], b: usize) -> M3 {
        self.parent[b].map_or(self.parent_rest[b], |p| o[p])
    }
    fn local(&self, o: &[M3]) -> Vec<Quat> {
        (0..o.len()).map(|b| matq(&mm(&t(&self.above(o, b)), &o[b]))).collect()
    }
    /// Where a bone is, given the turns.
    fn place(&self, o: &[M3], hip: V3, b: u16) -> V3 {
        let mut chain = vec![];
        let mut x = b;
        while x != 4 {
            chain.push(x);
            x = self.k.parent[&x].unwrap();
        }
        let (mut p, mut q) = (hip, 4);
        for x in chain.into_iter().rev() {
            let step = self.k.world[&q].inverse().then(&self.k.world[&x]).t;
            p = add(p, mv(&o[self.bones.iter().position(|b| *b == q).unwrap()], step));
            q = x;
        }
        p
    }
    fn arms_turned(&self, o: &[M3], hip: V3, angle: f64) -> Vec<M3> {
        let s = add(scale(self.place(o, hip, 16), 0.5), scale(self.place(o, hip, 22), 0.5));
        let mut v = sub(self.place(o, hip, 19), s);
        v[1] = 0.0;
        let r = about(cross(v, [0.0, 1.0, 0.0]), angle);
        o.iter().zip(&self.arms).map(|(m, arm)| if *arm { mm(&r, m) } else { *m }).collect()
    }
    /// Both arms raised or lowered, so that the glove meets the height that the base character's has at the catch (time 2.5).
    fn reach(&self, part: &Part, like: usize, o: &[M3], hip: V3, d: f64) -> Res<Vec<M3>> {
        let known = self.aims.borrow().get(&like).copied();
        let angle = match known {
            Some(a) => a,
            None => {
                let (o1, h1) = self.world(part.src, 2.5)?;
                let w = self.base.pose(&poses(self.job.bank(4)?[like].at(2.5)));
                let want = w[self.base.ix(19)].t[1] * (self.k.world[&16].t[1] / self.base.rest[self.base.ix(16)].t[1]);
                let mut best = (f64::MAX, 0.0);
                for a in -75..=75 {
                    let a = a as f64;
                    let e = snap((self.place(&self.arms_turned(&o1, h1, a), h1, 19)[1] - want).abs() + a.abs() * 0.002);
                    if e < best.0 {
                        best = (e, a);
                    }
                }
                self.aims.borrow_mut().insert(like, best.1);
                best.1
            }
        };
        let e = if d < 2.5 {
            smooth(d / 2.5)
        } else if d < 5.0 {
            1.0
        } else {
            1.0 - smooth((d - 5.0) / 6.0)
        };
        Ok(self.arms_turned(o, hip, angle * e))
    }
    fn pose(&self, part: &Part, d: f64, length: f64) -> Res<Frame> {
        if let Source::Mix(a, b, w0, w1) = part.src {
            let u = d / length;
            let one = |c: (usize, usize)| -> Res<Frame> {
                let s = Source::Own(c.0, c.1);
                let (o, hip) = self.world(s, if w0 == w1 { u * self.length(s)? } else { 0.0 })?;
                Ok(Frame { turn: self.local(&o), size: None, moves: None, hip })
            };
            return Ok(mix(&one(a)?, &one(b)?, w0 + (w1 - w0) * smooth(u)));
        }
        let time = if part.map.is_empty() {
            interp(d, &[0.0, length], &[0.0, self.length(part.src)?])
        } else {
            let (x, y): (Vec<f64>, Vec<f64>) = part.map.iter().copied().unzip();
            interp(d, &x, &y)
        };
        let (mut o, mut hip) = self.world(part.src, time)?;
        let upright = o.clone();
        if let Some((chest, head)) = part.yaw {
            for (angle, on) in [chest, head].into_iter().zip(&self.yaw) {
                let (c, s) = (cos(radians(angle)), sin(radians(angle)));
                let r = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
                o.iter_mut().zip(on).filter(|x| *x.1).for_each(|(m, _)| *m = mm(&r, m));
            }
        }
        if hip[1] > self.top {
            match &part.rise {
                Rise::Full => {}
                Rise::Part(k) => hip[1] = self.top + (hip[1] - self.top) * k,
                Rise::From(v) if d >= v[0].0 => {
                    let (x, y): (Vec<f64>, Vec<f64>) = v.iter().copied().unzip();
                    hip[1] = self.top + (hip[1] - self.top) * interp(d, &x, &y);
                }
                Rise::From(_) => {}
            }
        }
        if let Some((f, c, from, to, share)) = part.air
            && (from..=to).contains(&d)
        {
            let h = self.base_hip(&self.job.bank(f)?[c], d)[1] - self.base.rest[self.base.ix(4)].t[1] * 1.02;
            hip[1] = hip[1].min(self.top) + share * h.max(0.0);
        }
        if let Some(like) = part.reach {
            o = self.reach(part, like, &o, hip, d)?;
        }
        let own = if let Source::Own(f, c) = part.src { Some(self.job.clips(f)?[c].at(time)) } else { None };
        let size = self.stretch.as_ref().map(|axes| {
            let p = own.clone().map(poses);
            (0..self.bones.len())
                .map(|i| match &p {
                    Some(p) => mv(&t(&axes[i]), p.get(&self.k.source.joints[self.track[i]].id).and_then(|c| c.scale).unwrap_or([1.0; 3])),
                    None => [1.0; 3],
                })
                .collect()
        });
        let moves = (!self.moves.is_empty()).then(|| {
            let w = own.map(|p| self.k.source.pose(&without_scale(p)));
            self.moves
                .iter()
                .map(|b| {
                    let (id, p) = (self.bones[*b], self.k.parent[&self.bones[*b]].unwrap());
                    let Some(w) = &w else { return mv(&self.k.world[&p].inverse().r, sub(self.k.world[&id].t, self.k.world[&p].t)) };
                    // exactly where the joint of Super Sluggers is
                    let at = |x: u16| {
                        let j = self.k.source.ix(self.k.track[&x].unwrap());
                        scale(w[j].then(&self.k.source.rest[j].inverse()).point(scale(self.k.world[&x].t, 1.0 / self.job.size)), self.job.size)
                    };
                    mv(&t(&self.above(&upright, *b)), sub(at(id), at(p)))
                })
                .collect()
        });
        Ok(Frame { turn: self.local(&o), size, moves, hip })
    }
    fn still(&self) -> Res<Frame> {
        let (f, c) = idle(self.job);
        let idle = Part { src: Source::Own(f, c), map: vec![(0.0, 0.0)], fade: 2.0, yaw: None, rise: Rise::Full, air: None, reach: None };
        self.pose(&idle, 0.0, 1.0)
    }
    /// Two moments per unit of time -> (length, repeats, moments).
    fn build(&self, e: &Entry, length: f64) -> Res<(f64, bool, Frames)> {
        let Some(e) = e else {
            let p = self.still()?;
            return Ok((length, true, vec![(0.0, p.clone()), (length, p)]));
        };
        let l = match e.length {
            Some(l) if l != 0.0 => l,
            _ => self.length(e.parts[0].src)?,
        };
        let start: Vec<f64> = e.parts.iter().enumerate().map(|(i, p)| if i > 0 { p.map.first().map_or(0.0, |m| m.0) } else { 0.0 }).collect();
        let mut offset = vec![[0.0; 3]; e.parts.len()];
        for i in 1..e.parts.len() {
            // carry the ground covered so far over a join
            let a = add(self.pose(&e.parts[i - 1], start[i], l)?.hip, offset[i - 1]);
            offset[i] = sub(a, self.pose(&e.parts[i], start[i], l)?.hip);
            offset[i][1] = 0.0;
        }
        let part = |i: usize, d: f64| -> Res<Frame> {
            let mut p = self.pose(&e.parts[i], d, l)?;
            p.hip = add(p.hip, offset[i]);
            Ok(p)
        };
        let mut out = vec![];
        for k in 0..=round(l / 0.5) as usize {
            let d = l.min(k as f64 * 0.5);
            let i = (0..start.len()).rev().find(|i| start[*i] <= d + 1e-9).unwrap();
            let mut p = part(i, d)?;
            let fade = e.parts[i].fade;
            if i > 0 && d < start[i] + fade {
                p = mix(&part(i - 1, d)?, &p, smooth((d - start[i]) / fade));
            }
            out.push((d, p));
        }
        Ok((l, e.looped, out))
    }
    /// The hips follow the base character's ground path. The correction is smoothed, so the feet keep their own small movements.
    fn follow(&self, f: usize, c: usize, frames: &mut Frames) -> Res<()> {
        let bank = self.job.bank(f)?;
        let d: Vec<V3> = frames
            .iter()
            .map(|(time, p)| {
                let mut d = sub(self.base_hip(&bank[c], *time), p.hip);
                d[1] = 0.0;
                d
            })
            .collect();
        let (n, k) = (d.len(), 8usize);
        let g: Vec<f64> = (0..=2 * k)
            .map(|i| {
                let x = (i as f64 - k as f64) / 4.0;
                libm::exp(-0.5 * x * x)
            })
            .collect();
        let total: f64 = g.iter().sum();
        let twice = |end: V3, v: V3| sub(scale(end, 2.0), v);
        let mut pad: Vec<V3> = (1..=k).rev().map(|i| twice(d[0], d[i.min(n - 1)])).collect();
        pad.extend(&d);
        pad.extend((1..=k).map(|i| twice(d[n - 1], d[(n - 1).saturating_sub(i)])));
        for (i, (_, p)) in frames.iter_mut().enumerate() {
            let s = g.iter().enumerate().fold([0.0; 3], |a, (j, w)| add(a, scale(pad[i + j], w / total)));
            p.hip = add(p.hip, s);
        }
        Ok(())
    }
    /// Where he stands to pitch, as a distance from where he stands in Super Sluggers: with the back foot on the rubber, and there as close as
    /// possible to where the ball leaves the base character's hand. He stands there from the start and strides as in Super Sluggers, so no
    /// foot slides. The ball starts at his hand, a little nearer to the batter or further away than for the base character.
    fn stand(&self, shift: Option<V3>) -> Res<V3> {
        let (mut foot, mut away) = ([0.0; 3], 0.0);
        for (i, (s, _, _, release)) in PITCHES.into_iter().enumerate() {
            let e = self.table[&5].get(&s).cloned().flatten();
            let mut frames = self.build(&e, self.job.bank(5)?[s].length())?.2;
            frames.iter_mut().for_each(|x| x.1.hip = add(x.1.hip, shift.unwrap_or([0.0; 3])));
            let index = |t: f64| frames.iter().position(|x| x.0 >= t - 1e-9).unwrap_or(frames.len() - 1);
            away += (self.base_hip(&self.job.bank(5)?[s], release)[2] - frames[index(release)].1.hip[2]) / 2.0;
            if i == 0 {
                // the wind-up: the lower foot is the one on the rubber
                let feet: Vec<[V3; 2]> = frames[index(release * 0.3)..index(release - 6.0)].iter().map(|f| self.feet(&f.1)).collect();
                let height = |k: usize| feet.iter().map(|f| f[k][1]).sum::<f64>();
                let back = usize::from(snap(height(1)) < snap(height(0)));
                foot = scale(feet.iter().fold([0.0; 3], |a, f| add(a, f[back])), 1.0 / feet.len() as f64);
            }
        }
        Ok([foot[0].clamp(-RUBBER.0, RUBBER.0) - foot[0], 0.0, away.clamp(RUBBER.1[0] - foot[2], RUBBER.1[1] - foot[2])])
    }
    /// Hops until the ball leaves the hand are lowered, but not the one with which he lands: in the air he covers ground. Gives where his hips
    /// are at the end.
    fn mound(&self, release: f64, frames: &mut Frames) -> V3 {
        let feet: Vec<[V3; 2]> = frames.iter().map(|f| self.feet(&f.1)).collect();
        let floor = feet[0][0][1].min(feet[0][1][1]);
        for ((t, p), f) in frames.iter_mut().zip(&feet) {
            let low = 0.8 * (1.0 - smooth((*t - release) / 4.0));
            p.hip[1] -= (f[0][1].min(f[1][1]) - floor).max(0.0) * low;
        }
        frames[frames.len() - 1].1.hip
    }
    /// From where he landed to where this clip starts, on the ground.
    fn away(landed: V3, frames: &Frames) -> V3 {
        let d = sub(landed, frames[0].1.hip);
        [d[0], 0.0, d[2]]
    }
    /// The way back to the rubber starts where he landed. He is moved in the air, or between two steps.
    fn walk_back(&self, landed: V3, frames: &mut Frames) {
        let from = Self::away(landed, frames);
        let feet: Vec<[V3; 2]> = frames.iter().map(|f| self.feet(&f.1)).collect();
        let length = frames[frames.len() - 1].0;
        let moved: Vec<f64> = (0..frames.len())
            .map(|i| if i == 0 { 0.0 } else { norm(sub(frames[i].1.hip, frames[i - 1].1.hip)) * if feet[i][0][1].min(feet[i][1][1]) > self.top * 0.08 { 4.0 } else { 1.0 } })
            .collect();
        let total: f64 = moved.iter().sum();
        let mut done = 0.0;
        for (i, (t, p)) in frames.iter_mut().enumerate() {
            done += moved[i];
            let u = if total > 1e-6 { done / total } else { *t / length };
            p.hip = add(p.hip, scale(from, 1.0 - u.clamp(0.0, 1.0)));
        }
    }
    /// Left and right foot: where they are on the ground, and how far above it.
    fn feet(&self, p: &Frame) -> [V3; 2] {
        let w = self.floor.rig.pose(&self.poses(p));
        [30, 34].map(|b: u16| {
            let (foot, toes) = (self.floor.rig.ix(b), self.floor.rig.ix(b + 1));
            let rest = &self.floor.rig.rest;
            [w[foot].t[0], (w[foot].t[1] - rest[foot].t[1]).min(w[toes].t[1] - rest[toes].t[1]), w[foot].t[2]]
        })
    }
    fn poses(&self, p: &Frame) -> Poses {
        let mut poses = Poses::new();
        for (i, b) in self.bones.iter().enumerate() {
            let mut c = Pose { turn: Some(p.turn[i]), scale: p.size.as_ref().map(|s| s[i]), ..Default::default() };
            if let (Some(k), Some(m)) = (self.moves.iter().position(|m| *m == i), &p.moves) {
                c.place = Some(m[k]);
            }
            if *b == 4 {
                c.place = Some(self.hip_local(p.hip));
            }
            poses.insert(*b, c);
        }
        poses
    }
    fn hip_local(&self, h: V3) -> V3 {
        self.k.world[&0].inverse().point(h)
    }
    /// Raises the hips where the body would sink more than `allow` into the ground.
    fn lift(&self, frames: &mut Frames, allow: f64) {
        let lowest = |p: &Frame| self.floor.lowest(&self.poses(p));
        let need: Vec<f64> = frames.iter().map(|f| (-allow - lowest(&f.1)).max(0.0)).collect();
        if snap(need.iter().copied().fold(0.0, f64::max)) < 0.01 {
            return;
        }
        let (n, k) = (need.len() as isize, 6isize);
        let near = |v: &[f64], i: isize| v[i.clamp(0, n - 1) as usize];
        let most: Vec<f64> = (0..n).map(|i| (-k..=k).map(|j| near(&need, i + j)).fold(0.0, f64::max)).collect();
        let bell: Vec<f64> = (-k..=k).map(|j| 0.5 + 0.5 * cos(PI * (2 * j) as f64 / (2 * k + 2) as f64)).collect();
        let total: f64 = bell.iter().sum();
        for (i, (_, p)) in frames.iter_mut().enumerate() {
            let s: f64 = (-k..=k).zip(&bell).map(|(j, w)| near(&most, i as isize + j) * (w / total)).sum();
            p.hip[1] += s.max(need[i]);
        }
    }
    /// Does the base character move in this clip of the results file?
    fn base_moves(&self, c: &Clip) -> bool {
        if c.tracks.is_empty() {
            return true;
        }
        let l = c.length();
        let joints: Vec<usize> = CORE.iter().filter_map(|b| self.base.find(*b)).collect();
        let at = |i: usize| {
            let w = self.base.pose(&poses(c.at(l * i as f64 / 8.0)));
            joints.iter().map(|j| w[*j].rot()).collect::<Vec<M3>>()
        };
        let all: Vec<Vec<M3>> = (0..9).map(at).collect();
        let total: f64 = all.windows(2).flat_map(|w| w[0].iter().zip(&w[1]).map(|(a, b)| degrees(acos((trace(&mm(&t(a), b)) - 1.0) / 2.0))).collect::<Vec<_>>()).sum();
        total / CORE.len() as f64 >= 0.5
    }
    /// All animation files -> {number: bytes}, and what was used.
    pub fn banks(&self) -> Res<(BTreeMap<usize, Vec<u8>>, Used)> {
        let c = &self.job.c["clips"];
        let (mut out, mut used) = (BTreeMap::new(), Used::new());
        type Done = (Entry, Option<f64>, Option<V3>, (bool, usize, bool), (f64, bool, Frames));
        let mut done: Vec<Done> = vec![];
        let (mut landed, mut stand) = ([[0.0; 3]; 2], [0.0; 3]);
        for f in LOADED {
            let shift = c["shift"][f.to_string()].is_array().then(|| v3(&c["shift"][f.to_string()]));
            let mut path: Vec<usize> = PATHS.iter().find(|p| p.0 == f).map_or(vec![], |p| p.1.to_vec());
            path.extend(ids(&c["base_path"][f.to_string()]).iter().map(|x| *x as usize));
            if f == 5 {
                stand = self.stand(shift)?;
            }
            let mut clips = vec![];
            for (s, clip) in self.job.bank(f)?.iter().enumerate() {
                let mut e = self.table[&f].get(&s).cloned().flatten();
                let mut length = clip.length();
                if f >= 7 && !self.base_moves(clip) {
                    e = None;
                }
                if e.is_none() && f >= 7 && length < 1.0 {
                    length = 20.0;
                }
                // which part of which pitch it is
                let pitch = if f == 5 { PITCHES.iter().enumerate().find_map(|(i, p)| [p.0, p.1, p.2].iter().position(|c| *c == s).map(|k| (i, k))) } else { None };
                let (still, on_path) = (
                    e.is_none().then_some(length),
                    (
                        path.contains(&s),
                        pitch.map_or(
                            if f != 5 || !WAITS.contains(&s) {
                                0
                            } else if BACK.contains(&s) {
                                8
                            } else {
                                7
                            },
                            |p| 1 + 3 * p.0 + p.1,
                        ),
                        f == 5 && VERDICTS.contains(&s),
                    ),
                );
                let known = done.iter().position(|d| d.0 == e && d.1 == still && d.2 == shift && d.3 == on_path);
                let i = match known {
                    Some(i) => i,
                    None => {
                        let mut b = self.build(&e, length)?;
                        if e.is_some() {
                            if let Some(by) = shift {
                                b.2.iter_mut().for_each(|x| x.1.hip = add(x.1.hip, by));
                            }
                            if on_path.0 {
                                self.follow(f, s, &mut b.2)?;
                            }
                            if on_path.1 > 0 {
                                b.2.iter_mut().for_each(|x| x.1.hip = add(x.1.hip, stand));
                            }
                            if on_path.1 == 8 {
                                // the steps of some clips do not quite lead back
                                let by = Self::away(b.2[0].1.hip, &b.2[b.2.len() - 1..].to_vec());
                                b.2.iter_mut().for_each(|x| x.1.hip = add(x.1.hip, scale(by, x.0 / length)));
                            }
                            if on_path.2 {
                                let by = Self::away([0.0; 3], &b.2);
                                b.2.iter_mut().for_each(|x| x.1.hip = add(x.1.hip, by));
                            }
                            match pitch {
                                Some((i, 0)) => landed[i] = self.mound(PITCHES[i].3, &mut b.2),
                                Some((i, 1)) => self.walk_back(landed[i], &mut b.2),
                                Some((i, _)) => {
                                    let by = Self::away(landed[i], &b.2);
                                    b.2.iter_mut().for_each(|x| x.1.hip = add(x.1.hip, by));
                                }
                                None => {}
                            }
                        }
                        self.lift(&mut b.2, crate::job::f(&c["floor_allow"][usize::from(f == 5)]));
                        done.push((e.clone(), still, shift, on_path, b));
                        done.len() - 1
                    }
                };
                let trophy = e.as_ref().is_some_and(|e| matches!(e.parts[0].src, Source::Base(17, _)));
                clips.push((i, if trophy { self.trophy()? } else { vec![] }));
                used.insert((f, s), (done[i].4.0, done[i].4.1));
            }
            let b = self.write(f, &clips.into_iter().map(|(i, x)| (done[i].4.0, &done[i].4.2, x)).collect::<Vec<_>>());
            if b.len() > self.job.baseball.largest(f) {
                return fault(format!("animation file {f} is too big for the memory of a match"));
            }
            out.insert(f, b);
        }
        Ok((out, used))
    }
    /// The base character's movement of the trophy, written again as straight lines.
    fn trophy(&self) -> Res<Vec<Extra>> {
        let bank = self.job.bank(17)?;
        let mut out = vec![];
        for k in bank[5].tracks.iter().filter(|t| t.joint == 36) {
            let times: Vec<f64> = (0..((k.length + 0.01) / 0.5).ceil() as usize).map(|i| i as f64 * 0.5).collect();
            let at: Vec<Pose> = times.iter().map(|x| k.at(*x)).collect();
            let place: Vec<V3> = at.iter().map(|p| p.place.unwrap_or([0.0; 3])).collect();
            let mut turn: Vec<Quat> = at.iter().map(|p| p.turn.unwrap_or([0.0, 0.0, 0.0, 1.0])).collect();
            continuous(&mut turn);
            let mut keep = reduce_turn(&times, &turn, 0.35);
            keep.extend(reduce(&times, &place, 0.004));
            keep.sort_unstable();
            keep.dedup();
            let shift = shift_for(&place);
            let keys = keep.into_iter().map(|i| (times[i], [turn_bytes(&turn[i]), place_bytes(place[i], shift)].concat())).collect();
            out.push((36, 0x30 | shift, 9, 0x61, keys));
        }
        Ok(out)
    }
    fn write(&self, file: usize, clips: &[(f64, &Frames, Vec<Extra>)]) -> Vec<u8> {
        // allowed error: an angle for all, or a distance at the far end of what the bone moves
        let e = &self.job.c["clips"]["key_error"];
        let error = if e.is_object() { e[file.to_string()].as_f64().or(e["default"].as_f64()) } else { e.as_f64() }.filter(|e| *e != 0.0);
        let angle = |b: u16| {
            error.map_or(0.35, |e| {
                let far = self.bones.iter().filter(|x| self.k.below(**x, b)).map(|x| norm(sub(self.k.world[x].t, self.k.world[&b].t))).fold(0.0, f64::max);
                degrees(e / (0.35 + far)).clamp(0.35, 3.0)
            })
        };
        let angles: Vec<f64> = self.bones.iter().map(|b| angle(*b)).collect();
        let near = 0.004f64.max(error.unwrap_or(0.0) / 2.0);
        struct Row {
            length: f64,
            first: usize,
            count: usize,
            bone: u16,
            format: u8,
            kind: u8,
            curve: u8,
        }
        let (mut tracks, mut keys, mut pool, mut seen): (Vec<Row>, Vec<(f64, usize)>, Vec<u8>, HashMap<Vec<u8>, usize>) = Default::default();
        let mut put = |b: Vec<u8>| {
            *seen.entry(b).or_insert_with_key(|b| {
                pool.resize(align(pool.len(), 4), 0);
                pool.extend(b);
                pool.len() - b.len()
            })
        };
        let mut firsts = vec![];
        for (length, frames, extra) in clips {
            let first = tracks.len();
            let times: Vec<f64> = frames.iter().map(|f| f.0).collect();
            for (i, bone) in self.bones.iter().enumerate() {
                let mut turn: Vec<Quat> = frames.iter().map(|f| f.1.turn[i]).collect();
                continuous(&mut turn);
                let mut keep = reduce_turn(&times, &turn, angles[i]);
                let (mut kind, mut format, mut curve) = (8, 0x30, 0x60);
                let own = self.moves.iter().position(|m| *m == i).filter(|_| frames[0].1.moves.is_some());
                let place: Option<Vec<V3>> = if *bone == 4 {
                    Some(frames.iter().map(|f| self.hip_local(f.1.hip)).collect())
                } else {
                    own.map(|k| frames.iter().map(|f| f.1.moves.as_ref().unwrap()[k]).collect())
                };
                let mut shift = 0;
                if let Some(p) = &place {
                    keep.extend(reduce(&times, p, near));
                    shift = shift_for(p);
                    (kind, format, curve) = (9, 0x30 | shift, 0x61);
                }
                let size: Option<Vec<V3>> = frames[0].1.size.is_some().then(|| frames.iter().map(|f| f.1.size.as_ref().unwrap()[i]).collect());
                let size = size.filter(|s| snap(s.iter().flatten().map(|x| (x - 1.0).abs()).fold(0.0, f64::max)) >= 0.01);
                let mut size_shift = 13;
                if let Some(s) = &size {
                    // the scale comes first in a key and shares its number format with the place
                    keep.extend(reduce(&times, s, 0.01));
                    if place.is_some() {
                        shift = shift.min(13);
                        size_shift = shift;
                        format = 0x30 | shift;
                    } else {
                        format = 0x30 | 13;
                    }
                    kind |= 2;
                    curve |= 4;
                }
                keep.sort_unstable();
                keep.dedup();
                if size.is_none() && keep.len() == 2 {
                    let (a, b) = (turn[keep[0]], turn[keep[1]]);
                    if a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= 1e-9 + 1e-5 * y.abs()) {
                        turn[keep[1]] = a;
                    }
                }
                let from = keys.len();
                for k in &keep {
                    let mut b = size.as_ref().map_or(vec![], |s| place_bytes(s[*k], size_shift));
                    b.extend(turn_bytes(&turn[*k]));
                    if let Some(p) = &place {
                        b.extend(place_bytes(p[*k], shift));
                    }
                    keys.push((times[*k], put(b)));
                }
                tracks.push(Row { length: *length, first: from, count: keep.len(), bone: *bone, format, kind, curve });
            }
            for (bone, format, kind, curve, list) in extra {
                tracks.push(Row { length: *length, first: keys.len(), count: list.len(), bone: *bone, format: *format, kind: *kind, curve: *curve });
                keys.extend(list.iter().map(|(time, b)| (*time, put(b.clone()))));
            }
            firsts.push((first, tracks.len() - first));
        }
        let (t0, n) = (0x18 + 12 * clips.len(), tracks.len());
        let k0 = t0 + 16 * n;
        let p0 = k0 + 12 * keys.len();
        let name = align(p0 + pool.len(), 4);
        let mut o = Out::default();
        o.w(0x007B7960).w(0x18).h(0).h(clips.len()).h(n).h(keys.len()).w(0).w(0);
        for (first, count) in firsts {
            o.w(name).w(t0 + 16 * first).h(count).h(0);
        }
        for r in &tracks {
            o.f(r.length).w(k0 + 12 * r.first).h(r.count).h(r.bone as usize).b(r.format as usize).b(r.kind as usize).b(r.curve as usize).b(1);
        }
        for (time, at) in &keys {
            o.f(*time).w(p0 + at).w(0);
        }
        o.bytes(&pool);
        o.align(4);
        o.w(0);
        o.0
    }
}

/// A turn and its opposite numbers mean the same: neighbours stay on one side.
fn continuous(q: &mut [Quat]) {
    for k in 1..q.len() {
        if snap(qdot(&q[k], &q[k - 1])) < 0.0 {
            q[k] = q[k].map(|x| -x);
        }
    }
}
fn turn_bytes(q: &Quat) -> Vec<u8> {
    q.iter().flat_map(|x| (whole(x.clamp(-1.0, 1.0) * 16384.0) as i16).to_be_bytes()).collect()
}
fn place_bytes(v: V3, shift: u8) -> Vec<u8> {
    v.iter().flat_map(|x| (whole(x * (1u32 << shift) as f64) as i16).to_be_bytes()).collect()
}
fn shift_for(p: &[V3]) -> u8 {
    let most = p.iter().flatten().fold(0.0, |a: f64, x| a.max(x.abs()));
    (0..=14).rev().find(|s| most * (1u32 << s) as f64 <= 32700.0).unwrap_or(0)
}
/// Keys that are enough: everything between two of them lies on the way within the error.
fn keep(n: usize, ok: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let (mut out, mut i) = (vec![0], 0);
    while i + 1 < n {
        let mut j = i + 1;
        while j < n - 1 && ok(i, j + 1) {
            j += 1;
        }
        out.push(j);
        i = j;
    }
    out
}
fn reduce(t: &[f64], v: &[V3], error: f64) -> Vec<usize> {
    keep(t.len(), |a, b| {
        (a + 1..b).all(|i| {
            let u = (t[i] - t[a]) / (t[b] - t[a]);
            (0..3).all(|k| snap((v[a][k] + u * (v[b][k] - v[a][k]) - v[i][k]).abs()) <= error)
        })
    })
}
fn reduce_turn(t: &[f64], v: &[Quat], error: f64) -> Vec<usize> {
    keep(t.len(), |a, b| {
        let (p, q) = (&v[a], &v[b]);
        let angle = acos(qdot(p, q));
        (a + 1..b).all(|i| {
            let u = (t[i] - t[a]) / (t[b] - t[a]);
            let r: Quat = if angle < 1e-4 {
                [0, 1, 2, 3].map(|k| p[k] + u * (q[k] - p[k]))
            } else {
                let (x, y, s) = (sin((1.0 - u) * angle), sin(u * angle), sin(angle));
                [0, 1, 2, 3].map(|k| (x * p[k] + y * q[k]) / s)
            };
            snap(2.0 * degrees(acos(qdot(&r, &v[i]).abs().min(1.0)))) <= error
        })
    })
}
