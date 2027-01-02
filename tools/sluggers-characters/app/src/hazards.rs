//! The moving things of Super Sluggers' stadiums that get in the way: Freezies, manholes and so on. A stadium with hazards gets a file of its
//! own for them: the code, the pictures, and the models. The code is in `loader/hazards`, and knows the models by their order here.
use crate::baseball::{self, cut};
use crate::bytes::*;
use crate::clips;
use crate::fail::*;
use crate::num::{PI, Place, V3, add, atan2, cos, cross, dot, mm, norm, round, scale, sin, sub, t, unit};
use crate::park::{self, Object, Tri};
use crate::rig::{self, Rig};
use crate::sluggers;
use crate::sounds::{Archive, Wave};
use crate::stadium::Stadium;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The folder of Super Sluggers with these things.
const THINGS: usize = 137;
enum Model {
    /// A file of that folder.
    File(usize),
    /// The same, but every object in it is a model of its own.
    Pieces(usize, usize),
    /// Only these of its objects.
    Only(usize, &'static [usize]),
    /// A thing with joints or without shades of its own, in one of its animations, at this time. Only these of its objects.
    Posed(usize, (usize, f64), &'static [usize]),
    /// A thing that moves smoothly, with these of its objects and these parts of its animations: see `Clip`.
    Alive(usize, &'static [usize], &'static [Clip]),
    /// The same thing in two files: the first animation is in the first one, the others are in the second one.
    Both((usize, usize), &'static [usize], &'static [Clip]),
    /// The model with this number in the list once more, for another thing that moves for itself. Pictures and poses are there only once.
    Again(usize),
    /// The same with the pictures of another one.
    Borrows(usize, usize),
    /// The scent of the flowers, an effect of Super Sluggers, at this time.
    Scent(&'static str, f64),
    /// A column of water, 1 m high. Super Sluggers draws it with particles.
    Water,
    /// A black box of 300 m, seen from within, that lies on everything drawn before it. With a picture of this file, the game wants one.
    Dark(usize),
}
use Model::*;
/// What is kept of an animation: its number in the file, the time it starts at, how many poses, the time between two, and if the last one goes over
/// into the first. Time is that of the file: most of Super Sluggers' clips have 30 units a second. `loader/hazards` slides between the poses.
struct Clip(usize, f64, usize, f32, bool);
/// A Piranha Plant: snapping (until the mouth is down), going down, chewing (the beginning), coming up, waiting, spitting (until the ball leaves).
const PLANT: &[Clip] = &[
    Clip(0, 0.0, 12, 1.5, false),
    Clip(1, 0.0, 9, 1.5, false),
    Clip(2, 0.0, 6, 4.0, false),
    Clip(3, 0.0, 11, 2.5, false),
    Clip(4, 0.0, 15, 4.0, true),
    Clip(5, 0.0, 12, 3.0, false),
];
/// King Bob-omb: flying, and throwing until the Bob-omb leaves his hand. The first animation has 120 units, but he does the same three times in it.
const BOMBER: &[Clip] = &[Clip(0, 0.0, 4, 10.0, true), Clip(0, 0.0, 16, 2.0, false)];
/// A Podoboo: of its two discs the front one shrinks from 1.1 to 0.8 and grows again.
const PODOBOO: &[Clip] = &[Clip(0, 0.0, 20, 5.0, true)];
/// The wheels of a train, once round.
const WHEELS: &[Clip] = &[Clip(0, 0.0, 12, 5.0, true)];
/// A ghost of Luigi's Mansion: waving, going up. Their poses stand close together where much happens, so "time" here only counts them.
const GHOST: &[Clip] = &[Clip(0, 0.0, 10, 1.0, true), Clip(1, 0.0, 9, 1.0, false)];
/// When they are. The same numbers are in `POSES` in loader/hazards, there in frames of the game. The second animation has 53 units, but he is gone
/// after 50.
const GHOST_TIMES: [&[f64]; 2] = [&[0.0, 4.5, 8.5, 12.0, 14.0, 16.5, 20.5, 24.0, 26.5, 28.0], &[0.0, 2.5, 5.0, 9.5, 13.5, 18.0, 23.0, 29.5, 49.5]];
/// A manhole of Wario City: the lid that rattles in its rim, and the one that reels on the water.
const RATTLE: &[Clip] = &[Clip(0, 0.0, 50, 1.0, true)];
const REEL: &[Clip] = &[Clip(0, 0.0, 12, 1.0, true)];
/// A flower of DK Jungle in the day: closing (until it puffs, after 48 frames of the game), opening. At night: blowing itself up. The clip with
/// which it goes down again is the same one backwards.
const FLOWER: &[Clip] = &[Clip(0, 0.0, 11, 2.5, false), Clip(1, 0.0, 17, 2.5, false)];
const NIGHT_FLOWER: &[Clip] = &[Clip(0, 0.0, 9, 2.5, false)];
/// The two arms of Blooper: waving and coming down on the deck (Super Sluggers stops there), lying there, letting go (until they are hidden),
/// coming up. The animations 1 and 2 begin where the one before ends.
const ARMS: &[Clip] = &[Clip(0, 0.0, 37, 2.5, false), Clip(1, 0.0, 1, 1.0, false), Clip(2, 0.0, 19, 2.5, false), Clip(3, 0.0, 21, 2.5, false)];
/// His long arm: swaying, coming up. Animation 2 is the second one backwards.
const LONG_ARM: &[Clip] = &[Clip(0, 0.0, 16, 5.0, true), Clip(1, 0.0, 21, 2.5, false)];
/// The number that the code has for the kind of stadium, and its models.
fn models(s: &Stadium, night: bool) -> Option<(usize, Vec<Model>)> {
    match s.id {
        "peach-ice-garden" if night => Some((1, vec![File(97), Pieces(99, 14), File(98), File(100), Dark(98)])),
        "peach-ice-garden" => Some((1, vec![File(97), Pieces(99, 14)])),
        "wario-city" => Some((2, vec![File(66), File(70), Alive(71, &[0], REEL), Water, File(67), File(72), Alive(69, &[1], RATTLE), Again(2), Again(2), Again(2), Again(2)])),
        "bowser-jr-playroom" => {
            let chomp = Alive(163, &[0], &[Clip(0, 0.0, 10, 1.0, true)]);
            Some((3, vec![File(160), File(161), File(164), Pieces(165, 10), Posed(162, (0, 0.0), &[0]), chomp, File(167)]))
        }
        // King Bob-omb, whose cup has its propeller for itself
        "bowser-castle" => Some((
            4,
            vec![
                Both((59, 60), &[0, 2], BOMBER),
                Posed(59, (0, 0.0), &[1]),
                Posed(58, (0, 0.0), &[0, 1]),
                Posed(61, (0, 0.0), &[0]),
                File(62),
                // the Podoboos that jump onto the field, each at a time of its own; those behind the wall; the drops
                Alive(62, &[0, 1], PODOBOO),
                Again(5),
                Again(5),
                Again(5),
                Again(5),
                Alive(64, &[0, 1], PODOBOO),
            ],
        )),
        // Of the train only the wheels move, so they are models of their own. Those of all cars are alike
        "yoshi-park" if night => {
            let mut all = vec![Posed(73, (0, 0.0), &[0]), Alive(74, &[0], PLANT), Again(1), Again(1), Again(1), Again(1), Again(1)];
            all.extend([Only(83, &[0, 3, 4, 5]), Only(84, &[0]), Alive(83, &[1, 2], WHEELS), Alive(84, &[1, 2], WHEELS), Again(10), Again(10), Again(10)]);
            Some((5, all))
        }
        "yoshi-park" => {
            let mut all = vec![Posed(73, (0, 0.0), &[0])];
            all.extend([80, 81, 82].map(|n| Only(n, &[0])));
            all.extend([Alive(80, &[1, 2], WHEELS), Alive(81, &[1, 2], WHEELS), Again(5)]);
            Some((5, all))
        }
        "dk-jungle" => {
            let barrel = if night { 135 } else { 112 };
            let flower = if night { Alive(128, &[0, 1, 2], NIGHT_FLOWER) } else { Alive(122, &[0, 1, 2], FLOWER) };
            let mut all = vec![flower, Alive(116, &[0, 1], &[Clip(0, 0.0, 17, 1.0, false)]), File(barrel), Pieces(113, 7)];
            if night {
                all.extend([File(134), File(117), Borrows(118, 117), Borrows(119, 117), File(121), File(120)]);
            }
            // it lasts for 30 frames: a picture for every second one
            all.extend((0..15).map(|i| Scent(if night { "aroma_a" } else { "aroma_b" }, 2.0 * i as f64 + 1.0)));
            // the other cannon, and the other five flowers: the files of all six are the same
            all.push(Again(1));
            all.extend((1..6).map(|_| Again(0)));
            Some((6, all))
        }
        "luigis-mansion" => Some((7, vec![File(136), Alive(139, &[0], GHOST), Alive(141, &[0], GHOST), Alive(143, &[0], GHOST)])),
        "daisy-cruiser" if night => Some((
            8,
            vec![
                // the Cheep Cheeps: one that came back flaps behind the others, so a model for each
                Alive(152, &[0, 1, 2], &[Clip(0, 0.0, 12, 23.0 / 12.0, true)]),
                Again(0),
                Alive(150, &[0], &[Clip(0, 0.0, 16, 5.0, true)]),
                Alive(151, &[0], ARMS),
                Again(3),
                Alive(154, &[0], LONG_ARM),
                Alive(156, &[0], &[Clip(0, 0.0, 20, 5.0, true)]),
                Again(0),
                Again(0),
            ],
        )),
        // a table, three that can break at the same time, and one whose pieces lie. They lie still from 31 to the end of the animation at 40
        "daisy-cruiser" => Some((8, vec![File(147), Alive(148, &[0, 1, 2, 3, 4, 5, 6, 7], &[Clip(0, 0.0, 32, 1.0, false)]), Again(1), Again(1), Again(1)])),
        _ => None,
    }
}
pub fn has(s: &Stadium) -> bool {
    models(s, false).is_some()
}

/// The sounds of a stadium, in the order of their numbers in the code.
fn sounds_of(s: &Stadium) -> &'static [&'static str] {
    match s.id {
        "peach-ice-garden" => &["stpc_bnd_freez", "stpc_br_freez", "stpc_ring", "stpc_switch", "stpc_spot", "stpc_spot_ball"],
        "wario-city" => &["stwa_water", "stwa_manhall_hit", "stwa_ball_accel"],
        "bowser-jr-playroom" => {
            &["stjr_cokkie1", "stjr_cokkie2", "stjr_wan_bark01", "stjr_wan_chainb", "stjr_move", "stjr_killer_fly", "stjr_killer_out", "stjr_solid", "stjr_dis", "bnd_iron_obj"]
        }
        "bowser-castle" => &["stkp_bom_out", "stkp_kpfire", "stkp_bomk_fall", "stkp_kpcrown_hit", "stkp_bubble_exp", "bb_bom_exp"],
        "yoshi-park" => &["stys_dokan_in", "bnd_iron_obj", "stys_train1", "stys_packn_app", "stys_bpack_eat", "stys_bpack_out"],
        "dk-jungle" => &[
            "stdk_smell_bust",
            "stdk_smell_dam",
            "stdk_smell_pup",
            "stdk_taru_shot",
            "stdk_taru_round",
            "stdk_taru_bhit",
            "stdk_taru_br",
            "stdk_conga_l",
            "stdk_e_quake",
            "stdk_conga_m",
        ],
        "luigis-mansion" => &["stlu_br_tomb", "stlu_bad", "stlu_obake_ma", "stlu_obake_mo", "stlu_obake_ya"],
        "daisy-cruiser" => &["stdy__br_table", "bnd_wood", "stdy_puku_out", "stdy_wave_m", "stdy__ship1", "stdy__hit_hand"],
        _ => &[],
    }
}
pub fn sounds(s: &Stadium, a: &Archive) -> Res<Vec<Wave>> {
    // Nearly everything in Donkey Kong's drums is at 56 to 60 Hz. An ear hardly notices that, small speakers do not play it, and louder than
    // here the game cannot play. So they get less of it and more of the rest of the same recording.
    let more = |n: &str| [("stdk_conga_l", 8.0), ("stdk_conga_m", 4.0)].iter().find(|d| d.0 == n).map(|d| d.1);
    sounds_of(s).iter().map(|n| a.find(n).map(|w| more(n).map_or(w.clone(), |k| w.rebalanced(k)))).collect()
}

/// Super Sluggers lights some things while it draws them, the older game does not. So they get their light here, from above and in front.
/// `turns`: its pieces turn over as they move, and their light goes with them. So what is below is as light as what is above, and that as light as
/// the whole table of Daisy Cruiser, which is white.
fn lit(objects: &mut [Object], turns: bool) {
    // a thing with its own shades has more than one colour besides white
    for o in objects.iter_mut().filter(|o| o.colours.len() <= 2) {
        let mut normals = vec![[0.0; 3]; o.points.len()];
        let corners = |t: &Tri| t.map(|c| c[0] as usize);
        let middle = scale(o.points.iter().fold([0.0; 3], |sum, p| add(sum, *p)), 1.0 / o.points.len().max(1) as f64);
        let mut outside = 0.0;
        for p in o.parts.iter().flat_map(|p| &p.tris).map(corners) {
            let [a, b, c] = p.map(|i| o.points[i]);
            let n = cross(sub(b, a), sub(c, a));
            outside += dot(n, sub(a, middle));
            p.iter().for_each(|i| normals[*i] = add(normals[*i], n));
        }
        // some models have their corners the other way round
        let sign = f64::signum(outside);
        o.colour_format = 0;
        o.colours = normals
            .iter()
            .map(|n| {
                // up is -y
                let above = sign * dot(*n, unit([0.3, -0.8, -0.5])) / norm(*n).max(1e-9);
                let light = if turns { 0.8 + 0.25 * above.abs() } else { 0.62 + 0.38 * above };
                let k = |most: f64| round(light.clamp(0.0, 1.0) * most) as u16;
                (k(31.0) << 11 | k(63.0) << 5 | k(31.0)).to_be_bytes()
            })
            .collect();
        o.parts.iter_mut().flat_map(|p| &mut p.tris).flatten().for_each(|c| c[1] = c[0]);
    }
}
/// A thing with joints, as it stands at a time of one of its own animations, with light.
pub fn posed(d: &[u8], clip: usize, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    let (mut objects, textures) = pose(d, clip, time)?;
    lit(&mut objects, false);
    Ok((objects, textures))
}
/// The same for file `n` of the hazards, with the light that this one needs while it moves.
fn posed_as(n: usize, d: &[u8], clip: usize, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    match n {
        // the lids of the manholes have none where they stand still either
        69 | 71 => pose(d, clip, time),
        62 | 64 => shining(d, clip, time),
        139 | 141 | 143 => ghost(d, clip, GHOST_TIMES[clip][time as usize]),
        148 => {
            let (mut objects, textures) = pose(d, clip, time)?;
            lit(&mut objects, true);
            Ok((objects, textures))
        }
        _ => posed(d, clip, time),
    }
}
/// A ghost. As he goes up he turns round twice as a whole: that is left to the code (`SPIN` in loader/hazards), and only how he moves besides is kept.
fn ghost(d: &[u8], clip: usize, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    let (mut objects, textures) = posed(d, clip, time)?;
    if clip == 1 {
        let (now, start) = (first_joint(d, clip, time)?, first_joint(d, clip, 0.0)?);
        let m = mm(&now.r, &t(&start.r));
        // up is -y in the points, so they turn the other way than the joint
        let (a, up) = (atan2(m[0][2] - m[2][0], m[0][0] + m[2][2]), now.t[1] - start.t[1]);
        objects.iter_mut().flat_map(|o| &mut o.points).for_each(|p| *p = [cos(a) * p[0] + sin(a) * p[2], p[1] + up, cos(a) * p[2] - sin(a) * p[0]]);
    }
    Ok((objects, textures))
}
/// Where the first joint of a thing is at a time of an animation. All others hang on it.
fn first_joint(d: &[u8], clip: usize, time: f64) -> Res<Place> {
    let rig = Rig::sluggers(&sluggers::Model::read(d.to_vec())?);
    let Some(clip) = clips::read(&d[at(d, 20)..], clips::Game::Sluggers)?.into_iter().nth(clip) else { return fault("there is no such animation") };
    Ok(rig.pose(&rig::poses(clip.at(time))).remove(0))
}
/// The two flat discs of a Podoboo or of a drop that falls off it. They shine by themselves. The front one is mirrored in the file, but not in the
/// animation: what it shows is on the side of the other one.
fn shining(d: &[u8], clip: usize, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    let (mut objects, textures) = pose(d, clip, time)?;
    let front = |o: &Object, t: &Tri| {
        let [a, b, c] = t.map(|c| o.points[c[0] as usize]);
        cross(sub(b, a), sub(c, a))[2] > 0.0
    };
    let Some(way) = objects.first().and_then(|o| o.parts.first().map(|p| front(o, &p.tris[0]))) else { return fault("a Podoboo without a disc") };
    for o in &mut objects {
        let turned = o.parts.first().is_some_and(|p| front(o, &p.tris[0]) != way);
        o.parts.iter_mut().flat_map(|p| &mut p.tris).filter(|_| turned).for_each(|t| t.swap(0, 1));
    }
    Ok((objects, textures))
}
fn pose(d: &[u8], clip: usize, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    let mut m = sluggers::Model::read(d.to_vec())?;
    if m.face_shapes && at(d, 20) != 0 {
        m.reshape(&clips::shapes(&d[at(d, 20)..], clip, time)?)?;
    }
    let mut rig = Rig::sluggers(&m);
    // without a list of tracks, its animation counts the joints as they come in the file
    if rig.joints.iter().all(|j| j.id == u16::MAX) {
        rig.joints.iter_mut().enumerate().for_each(|(i, j)| j.id = i as u16);
    }
    let clip = if at(d, 20) != 0 { clips::read(&d[at(d, 20)..], clips::Game::Sluggers)?.into_iter().nth(clip) } else { None };
    let now = rig.pose(&clip.map(|c| rig::poses(c.at(time))).unwrap_or_default());
    let moved: Vec<_> = now.iter().zip(&rig.rest).map(|(n, r)| n.then(&r.inverse())).collect();
    let skins: Vec<usize> = (0..m.meshes.len()).filter(|i| m.meshes[*i].skinned && m.bones.iter().all(|b| b.mesh as usize != *i)).collect();
    park::read_posed(d, false, &skins, |bone, mesh| {
        let mesh = &m.meshes[mesh];
        Some(match mesh.skinned {
            false => mesh.points.iter().map(|p| now[bone].point(*p)).collect(),
            true => mesh.points.iter().zip(&m.skin).map(|(p, s)| s.iter().fold([0.0; 3], |sum, (b, w)| add(sum, scale(moved[*b].point(*p), *w as f64 / 256.0)))).collect(),
        })
    })
}
/// The effects of Super Sluggers, a file per stadium in the day and at night. This is that of DK Jungle.
const EFFECTS: (usize, usize) = (160, 10);
/// One of these effects at a time of its animation. It glows by itself. All its leaves with the same pictures become one object.
fn scent(disc: &sluggers::Disc, name: &str, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    let all = disc.file(EFFECTS.0, EFFECTS.1)?;
    let mut starts: Vec<usize> = (0..at(&all, 0) / 4).map(|i| at(&all, 4 * i)).filter(|s| *s > 0).collect();
    starts.push(all.len());
    let title = format!("{name}.gpl");
    let own = starts.windows(2).filter_map(|w| all.get(w[0]..w[1])).find(|p| p.windows(title.len()).any(|t| t == title.as_bytes()));
    let Some(own) = own else { return fault(format!("there is no effect {name}")) };
    let (objects, textures) = pose(&own[at(own, 20)..], 0, time)?;
    let mut out: Vec<Object> = vec![];
    for mut o in objects {
        // the second layer is no picture: with it the Wii makes a cloud softer where it meets the ground
        for p in &mut o.parts {
            p.ops.truncate(1);
            p.masks.truncate(1);
            p.tex.truncate(1);
        }
        let same = |x: &&mut Object| (&x.parts[0].tex, x.parts[0].mode, x.colour_format) == (&o.parts[0].tex, o.parts[0].mode, o.colour_format);
        let Some(to) = out.iter_mut().find(same) else {
            out.push(o);
            continue;
        };
        let (points, colours) = (to.points.len() as u32, to.colours.len() as u32);
        let coords: Vec<u32> = to.coords.iter().map(|c| c.len() as u32).collect();
        to.points.extend(o.points);
        to.colours.extend(o.colours);
        to.coords.iter_mut().zip(o.coords).for_each(|(a, b)| a.extend(b));
        for mut t in o.parts.into_iter().flat_map(|p| p.tris) {
            for c in &mut t {
                (c[0], c[1]) = (c[0] + points, c[1] + colours);
                coords.iter().enumerate().for_each(|(k, n)| c[2 + k] += n);
            }
            to.parts[0].tris.push(t);
        }
    }
    Ok((out, textures))
}
/// A highlight comes on top of the picture. If its own picture has no clear parts, the layer would hide what is below.
fn shine(objects: &mut [Object], textures: &[u8]) {
    let opaque = |tex: u32| park::Picture::read(textures, tex as usize & 0x1FFF).pixels(textures).is_ok_and(|p| p.px.iter().all(|c| c[3] == 255));
    for p in objects.iter_mut().flat_map(|o| &mut o.parts) {
        p.ops.iter_mut().zip(&p.tex).skip(1).filter(|(op, tex)| **op == 1 && opaque(**tex)).for_each(|(op, _)| *op = 5);
    }
}
/// The picture of the water: that of the ponds in Super Sluggers' adventure.
const POND: (usize, usize) = (127, 24);
fn water(disc: &sluggers::Disc) -> Res<(Vec<Object>, Vec<u8>)> {
    let (mut objects, textures) = park::read(&disc.file(POND.0, POND.1)?, false)?;
    objects.truncate(1);
    let Some(part) = objects.first_mut().and_then(|o| o.parts.first().cloned()) else { return fault("the water has no picture") };
    const SIDES: usize = 16;
    let mut o = Object { parts: vec![], points: vec![], colour_format: 3, colours: vec![[0xBD, 0xFB], [0xFF, 0xFE]], coords: vec![vec![]] };
    for i in 0..=SIDES {
        let a = 2.0 * PI * (i % SIDES) as f64 / SIDES as f64;
        for (k, (r, y)) in [(2.5, 0.0), (2.9, -1.0)].into_iter().enumerate() {
            o.points.push([r * sin(a), y, r * cos(a)]);
            o.coords[0].push([3.0 * i as f64 / SIDES as f64, 1.5 * k as f64]);
        }
    }
    let corner = |p: usize| {
        let mut c = [0; 10];
        (c[0], c[1], c[2]) = (p as u32, p as u32 % 2, p as u32);
        c
    };
    let tris: Vec<Tri> = (0..SIDES).flat_map(|i| [[2 * i, 2 * i + 1, 2 * i + 2], [2 * i + 2, 2 * i + 1, 2 * i + 3]].map(|t| t.map(corner))).collect();
    // both sides, mixed by alpha, and no depth: one looks into it
    let mut p = part;
    (p.mode, p.shadow, p.tris) = (0x75, false, tris);
    p.ops.truncate(1);
    p.masks.truncate(1);
    p.tex.truncate(1);
    o.parts.push(p);
    Ok((vec![o], textures))
}
fn dark(d: &[u8]) -> Res<(Vec<Object>, Vec<u8>)> {
    let (objects, textures) = park::read(d, false)?;
    let whole = |p: &&park::Part| p.ops == [0] && park::Picture::read(&textures, p.tex[0] as usize & 0x1FFF).pixels(&textures).is_ok_and(|q| q.px.iter().all(|c| c[3] == 255));
    let Some(part) = objects.iter().flat_map(|o| &o.parts).find(whole).cloned() else { return fault("the darkness has no picture") };
    let points = (0..8).map(|i| [0, 1, 2].map(|k| if i >> k & 1 == 1 { 150.0 } else { -150.0 })).collect();
    let corner = |p: u32| [p, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let sides = [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]];
    let tris = sides.iter().flat_map(|s| [[s[0], s[1], s[2]], [s[0], s[2], s[3]]].map(|t| t.map(corner))).collect();
    // both sides, mixed by alpha, whatever the depth is, and no depth of its own
    let part = park::Part { mode: 0xF5, shadow: false, tris, ..part };
    Ok((vec![Object { parts: vec![part], points, colour_format: 3, colours: vec![[0x00, 0x0F]], coords: vec![vec![[0.0, 0.0]]] }], textures))
}

/// The code with its list of places, and in front of it: where it starts, how many places, the kind of stadium and the number of models, its size.
fn code(kind: usize, models: usize) -> Vec<u8> {
    let made: Value = serde_json::from_str(include_str!("../data/hazards.json")).expect("the code of the hazards");
    let part = |k: &str| STANDARD.decode(made[k].as_str().unwrap()).unwrap();
    let (places, code) = (part("places"), part("code"));
    let mut o = Out::default();
    o.w(made["start"].as_u64().unwrap() as usize).w(places.len() / 8).w(kind << 16 | models).w(code.len());
    o.bytes(&places);
    assert_eq!(o.len() % 32, 0, "the code starts at a multiple of 32");
    o.bytes(&code);
    o.0
}
/// The pictures of the explosion in Piranha Panic: smoke and fire. The game's code for it asks for these numbers.
const BLAST: [usize; 2] = [5, 6];
/// Only these pictures, with their numbers. The game writes the number of each into the row behind it, so there is one row more.
fn some(t: &[u8], wanted: &[usize]) -> Res<Vec<u8>> {
    let n = wanted.iter().max().map_or(0, |i| i + 1);
    let mut o = Out::default();
    o.zeros(32 * (n + 1));
    o.put(0, &(n as u16).to_be_bytes());
    for i in wanted {
        let p = park::Picture::read(t, *i);
        o.put(32 * i + 4, t.get(32 * i + 4..32 * i + 32).ok_or_else(cut)?);
        let from = o.bytes(t.get(p.from..p.from + p.bytes()?).ok_or_else(cut)?);
        o.put32(32 * i + 4, from);
        o.align(32);
        if p.indexed() {
            let palette = o.bytes(t.get(p.palette..p.palette + 2 * p.colours).ok_or_else(cut)?);
            o.put32(32 * i + 8, palette);
            o.align(32);
        }
    }
    Ok(o.0)
}
/// For the flames of the glowing lines: how many pieces they have. For each piece, where its texture points are in the park, how many there are,
/// what is one width of the picture, and the points as they are at the start.
fn flames(park: &[u8]) -> Res<Vec<u8>> {
    let pieces = park::last_coords(park)?;
    let mut o = Out::default();
    o.w(pieces.len());
    for (place, places, points) in pieces {
        let one = 1 << places;
        if points.iter().any(|p| p[0] as i32 + one > i16::MAX as i32) {
            return fault("the glowing lines cannot move so far");
        }
        o.w(place).w(points.len()).w(one as usize);
        o.bytes(&points.iter().flatten().flat_map(|v| v.to_be_bytes()).collect::<Vec<_>>());
    }
    Ok(o.0)
}
/// The pieces of a thing, of each its points in every pose.
type Poses = Vec<Vec<Vec<[i16; 3]>>>;
/// A model that moves smoothly: its number, its clips, its geometry, its poses.
type Alives<'a> = (usize, &'a [Clip], &'a [u8], Poses);
/// For `pose` in loader/hazards. First for each model where its entry starts, 0 for one that stands still. Then the entries: how many clips, for
/// each its first pose, how many, the time between them and if it is a circle; how many pieces and poses; for each piece where its points are in
/// the geometry, how many, and all its poses. `again`: models that share the entry of another one.
fn moving(models: usize, things: &[Alives], again: &[(usize, usize)]) -> Res<Vec<u8>> {
    let mut o = Out::default();
    o.zeros(4 * models);
    for (model, clips, geometry, pieces) in things {
        let entry = o.len();
        o.put32(4 * model, entry);
        o.w(clips.len());
        let mut first = 0;
        for Clip(_, _, n, step, circle) in *clips {
            o.w(first).w(*n).w(step.to_bits() as usize).w(*circle as usize);
            first += n;
        }
        // a piece that stands still in all of them needs no poses
        let moves = |p: &[Vec<[i16; 3]>]| p.iter().any(|q| *q != p[0]);
        o.w(pieces.iter().filter(|p| moves(p)).count()).w(first);
        for (k, poses) in pieces.iter().enumerate() {
            let points = places(geometry, k);
            let bytes = |p: &Vec<[i16; 3]>| p.iter().flatten().flat_map(|v| v.to_be_bytes()).collect::<Vec<_>>();
            if poses.len() != first || geometry.get(points..points + 6 * poses[0].len()) != Some(&bytes(&poses[0])[..]) {
                return fault("the points of a moving thing are not where they should be");
            }
            if !moves(poses) {
                continue;
            }
            o.w(points).w(poses[0].len());
            poses.iter().for_each(|p| {
                o.bytes(&bytes(p));
            });
            o.align(4);
        }
    }
    for (model, from) in again {
        let entry = at(&o.0, 4 * from);
        o.put32(4 * model, entry);
    }
    Ok(o.0)
}
/// Where the points of a piece are in a geometry.
fn places(geometry: &[u8], piece: usize) -> usize {
    let item = at(geometry, 0x14 + 8 * piece);
    item + at(geometry, item + 0x34)
}
/// The file with the hazards of a stadium. None: it has none. `park`: the finished file of the stadium.
pub fn file(s: &Stadium, night: bool, disc: &sluggers::Disc, old: &baseball::Disc, park: &[u8]) -> Res<Option<Vec<u8>>> {
    let Some((kind, list)) = models(s, night) else { return Ok(None) };
    let mut all: Option<(Vec<Object>, Vec<u8>)> = None;
    let mut ends = vec![];
    // what each model comes from: of `Pieces` there are several
    let mut from_list: Vec<&Model> = vec![];
    // the other poses of each object, for what moves smoothly
    let mut poses: BTreeMap<usize, Vec<Vec<V3>>> = BTreeMap::new();
    for m in &list {
        if let (Again(n), Some(all)) = (m, &mut all) {
            let (from, to) = (if *n == 0 { 0 } else { ends[n - 1] }, ends[*n]);
            for i in from..to {
                poses.insert(all.0.len(), poses[&i].clone());
                all.0.push(all.0[i].clone());
            }
            ends.push(all.0.len());
            from_list.push(m);
            continue;
        }
        let mut one = match m {
            File(n) | Pieces(n, _) => park::read(&disc.file(THINGS, *n)?, false)?,
            Borrows(n, from) => (park::read(&disc.file(THINGS, *n)?, false)?.0, park::read(&disc.file(THINGS, *from)?, false)?.1),
            Posed(n, (clip, time), some) => {
                let (objects, textures) = posed(&disc.file(THINGS, *n)?, *clip, *time)?;
                // a mark on the ground without a picture is left out
                let seen = objects.into_iter().filter(|o| o.parts.iter().any(|p| !p.ops.is_empty()));
                (seen.enumerate().filter(|(i, _)| some.contains(i)).map(|x| x.1).collect(), textures)
            }
            Only(n, some) => {
                let (objects, textures) = park::read(&disc.file(THINGS, *n)?, false)?;
                (objects.into_iter().enumerate().filter(|(i, _)| some.contains(i)).map(|x| x.1).collect(), textures)
            }
            Alive(n, some, clips) | Both((n, _), some, clips) => {
                let other = if let Both((_, n), ..) = m { n } else { n };
                let files = [(*n, disc.file(THINGS, *n)?), (*other, disc.file(THINGS, *other)?)];
                // a mark on the ground without a picture is left out
                let at = |k: usize, time: f64| {
                    let (n, d) = &files[k.min(1)];
                    posed_as(*n, d, clips[k].0, time).map(|(o, t)| {
                        let seen = o.into_iter().filter(|o| o.parts.iter().any(|p| !p.ops.is_empty()));
                        (seen.enumerate().filter(|(i, _)| some.contains(i)).map(|x| x.1).collect::<Vec<_>>(), t)
                    })
                };
                let first = ends.last().copied().unwrap_or(0);
                let times = clips.iter().enumerate().flat_map(|(k, c)| (0..c.2).map(move |i| (k, c.1 + i as f64 * c.3 as f64)));
                for (k, time) in times.skip(1) {
                    for (i, o) in at(k, time)?.0.into_iter().enumerate() {
                        poses.entry(first + i).or_default().push(o.points);
                    }
                }
                at(0, clips[0].1)?
            }
            Again(_) => return fault("there is nothing to show again"),
            Water => water(disc)?,
            Dark(n) => dark(&disc.file(THINGS, *n)?)?,
            Scent(name, time) => scent(disc, name, *time)?,
        };
        shine(&mut one.0, &one.1);
        let sum = match all {
            None => one,
            Some(all) => park::join(all, one)?,
        };
        let end = sum.0.len();
        match m {
            Pieces(_, n) if end != ends.last().unwrap_or(&0) + n => return fault("something breaks into another number of pieces"),
            Pieces(_, n) => ends.extend(end - n + 1..=end),
            _ => ends.push(end),
        }
        from_list.resize(ends.len(), m);
        all = Some(sum);
    }
    let (objects, textures) = all.unwrap();
    let used: BTreeSet<usize> = objects.iter().flat_map(|o| &o.parts).flat_map(|p| p.pictures()).collect();
    let count = ends.len();
    let mut parts = vec![code(kind | (night as usize) << 8, count), park::textures(&textures, &used)?];
    let (mut from, mut moves) = (0, vec![]);
    for (i, end) in ends.into_iter().enumerate() {
        let mut made = vec![];
        for (k, o) in objects[from..end].iter().enumerate() {
            let more = poses.get(&(from + k)).map_or(&[][..], |m| m);
            made.extend(park::convert_moving(o, more, &o.parts.iter().map(|p| (p, p.tris.clone())).collect::<Vec<_>>(), 200, false)?);
        }
        if poses.contains_key(&from) {
            moves.push((i, parts.len() + 1, made.iter().map(|m| m.poses.clone()).collect::<Poses>()));
        }
        let bones: Vec<_> = made.iter().enumerate().map(|(i, m)| (i, m.shadow, m.place)).collect();
        let items: Vec<_> = made.iter().enumerate().map(|(k, m)| (format!("h{i}p{k}"), &m.data[..])).collect();
        parts.extend([park::actor(&bones, "hazard.gpc"), park::geometry(&items)]);
        from = end;
    }
    let (mut things, mut again): (Vec<Alives>, _) = (vec![], vec![]);
    for (i, part, pieces) in moves {
        let geometry = &parts[part][..];
        match from_list[i] {
            Alive(_, _, clips) | Both(_, _, clips) => things.push((i, clips, geometry, pieces)),
            Again(n) => {
                // the same points in the same places
                let first = things.iter().find(|t| t.0 == *n);
                if !first.is_some_and(|t| t.3 == pieces && (0..pieces.len()).all(|k| places(t.2, k) == places(geometry, k))) {
                    return fault("two things that should be alike are not");
                }
                again.push((i, *n));
            }
            _ => return fault("something moves that should not"),
        }
    }
    let made = moving(count, &things, &again)?;
    parts.push(made);
    // what the code of a stadium wants besides comes behind that
    if s.id == "bowser-castle" {
        parts.push(some(&old.effects()?, &BLAST)?);
    }
    if s.glowing_lines() {
        parts.push(flames(park)?);
    }
    let mut o = Out::default();
    o.zeros(align(4 * parts.len(), 32));
    for (i, p) in parts.iter().enumerate() {
        let from = o.bytes(p);
        o.put32(4 * i, from);
        o.align(32);
    }
    Ok(Some(o.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_code_fits_to_the_loader() {
        let b = code(2, 6);
        let (start, places, kind, size) = (at(&b, 0), at(&b, 4), at(&b, 8), at(&b, 12));
        let from = 16 + 8 * places;
        assert_eq!((from % 32, size % 32, b.len(), kind), (0, 0, from + size, 2 << 16 | 6));
        assert!(start < size && start % 4 == 0);
        for p in b[16..from].chunks(8) {
            let (kind, place, value) = (at(p, 0) >> 28, at(p, 0) & 0xFFF_FFFF, at(p, 4));
            // three kinds of addresses inside the code, and branches to the game
            assert!(place < size && kind <= 3 && if kind == 3 { (0x8000_3100..0x80B0_0000).contains(&value) } else { value <= size }, "{kind} {place:#x} {value:#x}");
            if kind == 3 {
                assert_eq!(b[from + place] >> 2, 18, "a branch");
            }
        }
    }
    #[test]
    fn flames_know_their_texture_points() {
        let corner = |p: u32| [p, 0, p, 0, 0, 0, 0, 0, 0, 0];
        let part = park::Part { mode: 0x79, shadow: false, ops: vec![0], masks: vec![false], tex: vec![0], tris: vec![[0, 1, 2].map(corner)] };
        let points = vec![[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [0.0, 0.0, 9.0]];
        let park = |far: f64| {
            let o =
                Object { parts: vec![part.clone()], points: points.clone(), colour_format: 0, colours: vec![[255; 2]], coords: vec![vec![[-2.0, 0.0], [far, 0.5], [1.0, 1.0]]] };
            let made = park::convert(&o, &[(&part, part.tris.clone())], 200, false).unwrap().remove(0);
            let mut f = Out::default();
            f.zeros(64);
            let from = f.bytes(&park::geometry(&[("o0c0".into(), &made.data), ("o1c1".into(), &made.data)]));
            f.put32(12, from);
            f.0
        };
        let (file, one) = (park(3.0), 4096);
        let b = flames(&file).unwrap();
        // one piece: that of the first object does not count
        assert_eq!((at(&b, 0), at(&b, 8), at(&b, 12), b.len()), (1, 3, one, 16 + 12));
        assert_eq!(file[at(&b, 4)..][..12], b[16..]);
        assert_eq!(i16::from_be_bytes([b[16], b[17]]), -2 * one as i16);
        // there must be room for one more width
        assert!(flames(&park(7.5)).is_err());
    }
    #[test]
    fn moving_things_know_their_points() {
        let corner = |p: u32| [p, 0, p, 0, 0, 0, 0, 0, 0, 0];
        let part = park::Part { mode: 0x79, shadow: false, ops: vec![0], masks: vec![false], tex: vec![0], tris: vec![[0, 1, 2].map(corner)] };
        let points = vec![[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [0.0, 0.0, 9.0]];
        // two points with the same place at first, which part later, stay two
        let still = vec![[0.0, 0.0, 0.0], [9.0, 0.0, 0.0], [0.0, 0.0, 40.0]];
        let o = Object { parts: vec![part.clone()], points: points.clone(), colour_format: 0, colours: vec![[255; 2]], coords: vec![vec![[0.0, 0.0], [1.0, 0.5], [1.0, 1.0]]] };
        let made = park::convert_moving(&o, &[still], &[(&part, part.tris.clone())], 200, false).unwrap();
        let geometry = park::geometry(&[("h0p0".into(), &made[0].data)]);
        let clips = [Clip(0, 0.0, 2, 5.0, true)];
        let b = moving(3, &[(1, &clips, &geometry, vec![made[0].poses.clone()])], &[(2, 1)]).unwrap();
        // three models, the first stands still and the others share their entry: one clip, one piece, two poses, three points
        assert_eq!([0, 4, 8, 12, 16, 20, 28, 32, 36, 44].map(|i| at(&b, i)), [0, 12, 12, 1, 0, 2, 1, 1, 2, 3]);
        assert_eq!((f32::from_bits(at(&b, 24) as u32), b.len()), (5.0, 48 + 36));
        assert_eq!(geometry[at(&b, 40)..][..18], b[48..66]);
        assert_ne!(b[48..66], b[66..84]);
        assert!(moving(1, &[(0, &[Clip(0, 0.0, 3, 5.0, true)], &geometry, vec![made[0].poses.clone()])], &[]).is_err());
        assert!(park::convert_moving(&o, &[vec![]], &[(&part, part.tris.clone())], 200, false).is_err());
    }
    #[test]
    fn only_some_stadiums_have_hazards() {
        let with: Vec<&str> = crate::stadium::ALL.iter().filter(|s| has(s)).map(|s| s.id).collect();
        assert_eq!(with, ["bowser-castle", "wario-city", "yoshi-park", "peach-ice-garden", "dk-jungle", "luigis-mansion", "daisy-cruiser", "bowser-jr-playroom"]);
    }
}
