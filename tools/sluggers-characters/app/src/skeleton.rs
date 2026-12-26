//! The character's skeleton in the older game, from his recipe: joints at the places of his Super Sluggers joints, axes as the older
//! game expects them.
use crate::fail::*;
use crate::job::*;
use crate::num::*;
use crate::rig::{Joint, Rig};
use crate::sluggers::Model;
use serde_json::Value;
use std::collections::BTreeMap;
use std::rc::Rc;

pub struct Skeleton {
    /// Bones in the order of the game's list.
    pub order: Vec<u16>,
    pub parent: BTreeMap<u16, Option<u16>>,
    /// Joint of Super Sluggers that drives this bone.
    pub track: BTreeMap<u16, Option<u16>>,
    /// Every bone at rest, upright.
    pub world: BTreeMap<u16, Place>,
    pub local: BTreeMap<u16, Place>,
    pub rig: Rig,
    /// The skeleton he comes from.
    pub source: Rig,
    pub model: Rc<Model>,
}

fn axes(name: &str) -> M3 {
    let rows = |a: [i8; 9]| [0, 3, 6].map(|i| [a[i] as f64, a[i + 1] as f64, a[i + 2] as f64]);
    rows(match name {
        "SPINE" => [0, -1, 0, 1, 0, 0, 0, 0, 1],
        "ARM" => [1, 0, 0, 0, -1, 0, 0, 0, -1],
        "HAND" => [1, 0, 0, 0, 0, -1, 0, 1, 0],
        "LEG" => [0, 1, 0, -1, 0, 0, 0, 0, 1],
        "FOOT" => [0, 1, 0, 0, 0, 1, 1, 0, 0],
        "TOE" => [0, 1, 0, 0, 0, -1, -1, 0, 0],
        "ROOT" => [1, 0, 0, 0, 0, 1, 0, -1, 0],
        "HIP" => [0, 0, 1, 0, -1, 0, 1, 0, 0],
        "GND" => [1, 0, 0, 0, -1, 0, 0, 0, -1],
        _ => panic!("axes {name}"),
    })
}
fn pairs(v: &Value) -> Vec<(u16, u16)> {
    list(v).iter().map(|p| (u(&p[0]) as u16, u(&p[1]) as u16)).collect()
}

impl Skeleton {
    pub fn new(job: &Job) -> Res<Skeleton> {
        let k = &job.c["skeleton"];
        let model = job.own(0)?;
        let source = Rig::sluggers(&model);
        let place = |i: usize| scale(source.rest[i].t, job.size);
        // the axes of the joint itself ("SRC" or "SRC:n"), or of the hand joint for arms that hang down at rest
        let frame = |name: &str, i: Option<usize>| match name.split_once(':') {
            _ if name == "SRCHAND" => mm(&source.rest[i.unwrap()].rot(), &TURN),
            Some((_, n)) => source.rest[n.parse::<usize>().unwrap()].rot(),
            None if name == "SRC" => source.rest[i.unwrap()].rot(),
            _ => axes(name),
        };
        let (helpers, midline) = (ids(&k["helpers"]), ids(&k["midline"]));
        let mirror = pairs(&k["mirror_pairs"]);
        let tracks = pairs(&k["right_side_tracks"]);
        let (mut world, mut parent, mut track) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        for row in list(&k["bones"]) {
            let b = u(&row[0]) as u16;
            let joint = row[3].as_u64().map(|i| i as usize);
            let mut m = Place::HOME;
            if b == 0 {
                m.r = axes("ROOT");
            } else if !helpers.contains(&b) {
                m.r = frame(row[2].as_str().unwrap(), joint);
                m.t = joint.map_or(m.t, place);
            }
            if let Some(tip) = k["hand_tips"][b.to_string()].as_f64() {
                m.t = add(place(u(&k["hand_bone"])), [tip * job.size, 0.0, 0.0]);
            }
            if b as usize == u(&k["ground_bone"]) {
                m.t = [0.0; 3];
            }
            if midline.contains(&b) {
                m.t[0] = 0.0;
            }
            world.insert(b, m);
            parent.insert(b, row[1].as_u64().map(|p| p as u16));
            track.insert(b, row[4].as_u64().map(|t| t as u16));
        }
        // the helpers take the root's axes times their own in the base character
        let base = Rig::stock(&crate::gpc::read_body(&job.stock(job.base, 0)?)?.layout);
        for b in &helpers {
            world.insert(*b, Place { r: mm(&axes("ROOT"), &base.joints[base.ix(*b)].r), t: [0.0; 3] });
        }
        let (m, y) = (diag(-1.0, 1.0, 1.0), diag(1.0, -1.0, 1.0));
        for (a, b) in &mirror {
            let w: Place = world[a];
            world.insert(*b, Place { r: mm(&mm(&m, &w.r), &y), t: mv(&m, w.t) });
            let p: Option<u16> = parent[a];
            parent.insert(*b, p.map(|p| mirror.iter().find(|x| x.0 == p).map_or(p, |x| x.1)));
            track.insert(*b, tracks.iter().find(|x| x.0 == *a).map(|x| x.1));
        }
        let order = ids(&k["order"]);
        let upright = Place { r: TURN, t: [0.0; 3] };
        let local: BTreeMap<u16, Place> = order.iter().map(|b| (*b, parent[b].map_or(upright, |p| world[&p].inverse()).then(&world[b]))).collect();
        let joints = order.iter().map(|b| Joint { id: *b, parent: parent[b].map(|p| order.iter().position(|x| *x == p).unwrap()), r: local[b].r, t: local[b].t, s: [1.0; 3] });
        let rig = Rig::new(joints.collect(), TURN);
        Ok(Skeleton { order, parent, track, world, local, rig, source, model })
    }
    /// Is `b` this bone or below it?
    pub fn below(&self, b: u16, top: u16) -> bool {
        b == top || self.parent.get(&b).copied().flatten().is_some_and(|p| self.below(p, top))
    }
}
