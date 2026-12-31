//! The moving things of Super Sluggers' stadiums that get in the way: Freezies, manholes and so on. A stadium with hazards gets a file of its
//! own for them: the code, the pictures, and the models. The code is in `loader/hazards`, and knows the models by their order here.
use crate::baseball::{self, cut};
use crate::bytes::*;
use crate::clips;
use crate::fail::*;
use crate::num::{PI, V3, add, cos, cross, dot, norm, round, scale, sin, sub, unit};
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
    /// A thing with joints or without shades of its own, in one of its animations, at this time. Only these of its objects.
    Posed(usize, (usize, f64), &'static [usize]),
    /// A thing that moves smoothly: its first animation runs in a circle, with a pose every five frames. How many frames it has. Only the first
    /// object.
    Moving(usize, usize),
    /// The same with the pictures of another one.
    Borrows(usize, usize),
    /// The scent of the flowers, an effect of Super Sluggers, at this time.
    Scent(&'static str, f64),
    /// A column of water, 1 m high. Super Sluggers draws it with particles.
    Water,
}
use Model::*;
/// The number that the code has for the kind of stadium, and its models.
fn models(s: &Stadium, night: bool) -> Option<(usize, Vec<Model>)> {
    match s.id {
        "peach-ice-garden" if night => Some((1, vec![File(97), Pieces(99, 14), File(98), File(100)])),
        "peach-ice-garden" => Some((1, vec![File(97), Pieces(99, 14)])),
        "wario-city" => Some((2, vec![File(66), File(70), File(71), Water, File(67), File(72)])),
        "bowser-jr-playroom" => Some((3, vec![File(160), File(161), File(164), Pieces(165, 10), Posed(162, (0, 0.0), &[0]), File(163), File(167)])),
        // King Bob-omb: as he flies, before and after a throw. His cup has its propeller for itself
        "bowser-castle" => {
            const KING: &[usize] = &[0, 2];
            Some((
                4,
                vec![
                    Posed(59, (0, 0.0), KING),
                    Posed(60, (0, 45.0), KING),
                    Posed(60, (0, 62.0), KING),
                    Posed(59, (0, 0.0), &[1]),
                    Posed(58, (0, 0.0), &[0, 1]),
                    Posed(61, (0, 0.0), &[0]),
                    File(62),
                ],
            ))
        }
        "yoshi-park" if night => {
            let plant = |clip, time| Posed(74, (clip, time), &[0]);
            Some((5, vec![Posed(73, (0, 0.0), &[0]), plant(4, 0.0), plant(0, 8.0), plant(0, 15.0), plant(2, 30.0), plant(5, 28.0), File(83), File(84)]))
        }
        "yoshi-park" => Some((5, vec![Posed(73, (0, 0.0), &[0]), File(80), File(81), File(82)])),
        "dk-jungle" => {
            let barrel = if night { 135 } else { 112 };
            let mut all = vec![File(if night { 128 } else { 122 }), File(116), File(barrel), Pieces(113, 7)];
            if night {
                all.extend([File(134), File(117), Borrows(118, 117), Borrows(119, 117), File(121), File(120)]);
            }
            // it lasts for 30 frames: a picture for every second one
            all.extend((0..15).map(|i| Scent(if night { "aroma_a" } else { "aroma_b" }, 2.0 * i as f64 + 1.0)));
            Some((6, all))
        }
        "luigis-mansion" => {
            let ghost = |n| [(0, 5.0), (0, 20.0), (1, 25.0), (1, 40.0)].map(|at| Posed(n, at, &[0, 1, 2, 3]));
            Some((7, std::iter::once(File(136)).chain([139, 141, 143].into_iter().flat_map(ghost)).collect()))
        }
        "daisy-cruiser" if night => {
            Some((8, vec![Posed(152, (0, 0.0), &[0, 1, 2]), Posed(152, (0, 12.0), &[0, 1, 2]), Moving(150, 80), Moving(151, 100), Moving(151, 100), Moving(153, 60), File(156)]))
        }
        "daisy-cruiser" => Some((8, std::iter::once(File(147)).chain([4.0, 10.0, 45.0].map(|t| Posed(148, (0, t), &[0, 1, 2, 3, 4, 5, 6, 7]))).collect())),
        _ => None,
    }
}
pub fn has(s: &Stadium) -> bool {
    models(s, false).is_some()
}

/// The sounds of a stadium, in the order of their numbers in the code.
fn sounds_of(s: &Stadium) -> &'static [&'static str] {
    match s.id {
        "peach-ice-garden" => &["stpc_bnd_freez", "stpc_br_freez", "stpc_ring", "stpc_switch"],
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
fn lit(objects: &mut [Object]) {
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
                let light = 0.62 + 0.38 * sign * dot(*n, unit([0.3, -0.8, -0.5])) / norm(*n).max(1e-9);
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
    lit(&mut objects);
    Ok((objects, textures))
}
fn pose(d: &[u8], clip: usize, time: f64) -> Res<(Vec<Object>, Vec<u8>)> {
    let m = sluggers::Model::read(d.to_vec())?;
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
/// Frames between two poses of something that moves smoothly.
const EVERY: usize = 5;
/// The pieces of a thing, of each its points in every pose.
type Poses = Vec<Vec<Vec<[i16; 3]>>>;
/// For `morph` in loader/hazards. First where the entry of each thing starts, then the entries: how many pieces, how many poses, and for each
/// piece where its points are in the file, how many, and all its poses. `things`: where the geometry is in the file, the geometry, the poses.
fn moving(things: &[(usize, &[u8], Poses)]) -> Res<Vec<u8>> {
    let mut o = Out::default();
    o.zeros(4 * things.len());
    for (i, (place, geometry, pieces)) in things.iter().enumerate() {
        let entry = o.len();
        o.put32(4 * i, entry);
        o.w(pieces.len()).w(pieces.first().map_or(0, |p| p.len()));
        for (k, poses) in pieces.iter().enumerate() {
            let item = at(geometry, 0x14 + 8 * k);
            let points = item + at(geometry, item + 0x34);
            let bytes = |p: &Vec<[i16; 3]>| p.iter().flatten().flat_map(|v| v.to_be_bytes()).collect::<Vec<_>>();
            if geometry.get(points..points + 6 * poses[0].len()) != Some(&bytes(&poses[0])[..]) {
                return fault("the points of a moving thing are not where they should be");
            }
            o.w(place + points).w(poses[0].len());
            poses.iter().for_each(|p| {
                o.bytes(&bytes(p));
            });
            o.align(4);
        }
    }
    Ok(o.0)
}
/// The file with the hazards of a stadium. None: it has none. `park`: the finished file of the stadium.
pub fn file(s: &Stadium, night: bool, disc: &sluggers::Disc, old: &baseball::Disc, park: &[u8]) -> Res<Option<Vec<u8>>> {
    let Some((kind, list)) = models(s, night) else { return Ok(None) };
    let mut all: Option<(Vec<Object>, Vec<u8>)> = None;
    let mut ends = vec![];
    // the other poses of each object, for what moves smoothly
    let mut poses: BTreeMap<usize, Vec<Vec<V3>>> = BTreeMap::new();
    for m in &list {
        let mut one = match m {
            File(n) | Pieces(n, _) => park::read(&disc.file(THINGS, *n)?, false)?,
            Borrows(n, from) => (park::read(&disc.file(THINGS, *n)?, false)?.0, park::read(&disc.file(THINGS, *from)?, false)?.1),
            Posed(n, (clip, time), some) => {
                let (objects, textures) = posed(&disc.file(THINGS, *n)?, *clip, *time)?;
                // a mark on the ground without a picture is left out
                let seen = objects.into_iter().filter(|o| o.parts.iter().any(|p| !p.ops.is_empty()));
                (seen.enumerate().filter(|(i, _)| some.contains(i)).map(|x| x.1).collect(), textures)
            }
            Moving(n, frames) => {
                let d = disc.file(THINGS, *n)?;
                // a mark on the ground without a picture is left out
                let at = |time: usize| posed(&d, 0, time as f64).map(|(o, t)| (o.into_iter().filter(|o| o.parts.iter().any(|p| !p.ops.is_empty())).take(1).collect::<Vec<_>>(), t));
                let more = (EVERY..*frames).step_by(EVERY).map(|t| Ok(at(t)?.0.into_iter().flat_map(|o| o.points).collect())).collect::<Res<_>>()?;
                poses.insert(ends.last().copied().unwrap_or(0), more);
                at(0)?
            }
            Water => water(disc)?,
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
        all = Some(sum);
    }
    let (objects, textures) = all.unwrap();
    let used: BTreeSet<usize> = objects.iter().flat_map(|o| &o.parts).flat_map(|p| p.pictures()).collect();
    let mut parts = vec![code(kind | (night as usize) << 8, ends.len()), park::textures(&textures, &used)?];
    let (mut from, mut moves) = (0, vec![]);
    for (i, end) in ends.into_iter().enumerate() {
        let mut made = vec![];
        for (k, o) in objects[from..end].iter().enumerate() {
            let more = poses.get(&(from + k)).map_or(&[][..], |m| m);
            made.extend(park::convert_moving(o, more, &o.parts.iter().map(|p| (p, p.tris.clone())).collect::<Vec<_>>(), 200, false)?);
        }
        if poses.contains_key(&from) {
            moves.push((parts.len() + 1, made.iter().map(|m| m.poses.clone()).collect::<Vec<_>>()));
        }
        let bones: Vec<_> = made.iter().enumerate().map(|(i, m)| (i, m.shadow, m.place)).collect();
        let items: Vec<_> = made.iter().enumerate().map(|(k, m)| (format!("h{i}p{k}"), &m.data[..])).collect();
        parts.extend([park::actor(&bones, "hazard.gpc"), park::geometry(&items)]);
        from = end;
    }
    if s.id == "bowser-castle" {
        parts.push(some(&old.effects()?, &BLAST)?);
    }
    if s.glowing_lines() {
        parts.push(flames(park)?);
    }
    if !moves.is_empty() {
        // where the parts will be, with this one
        let mut start = align(4 * (parts.len() + 1), 32);
        let starts: Vec<usize> = parts.iter().map(|p| (start, start += align(p.len(), 32)).0).collect();
        parts.push(moving(&moves.into_iter().map(|(part, pieces)| (starts[part], &parts[part][..], pieces)).collect::<Vec<_>>())?);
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
        let b = moving(&[(320, &geometry, vec![made[0].poses.clone()])]).unwrap();
        // one thing, one piece, two poses, three points
        let entry = at(&b, 0);
        assert_eq!((entry, at(&b, 4), at(&b, 8), at(&b, 16), b.len()), (4, 1, 2, 3, 20 + 36));
        assert_eq!(geometry[at(&b, 12) - 320..][..18], b[20..38]);
        assert_ne!(b[20..38], b[38..56]);
        assert!(park::convert_moving(&o, &[vec![]], &[(&part, part.tris.clone())], 200, false).is_err());
    }
    #[test]
    fn only_some_stadiums_have_hazards() {
        let with: Vec<&str> = crate::stadium::ALL.iter().filter(|s| has(s)).map(|s| s.id).collect();
        assert_eq!(with, ["bowser-castle", "wario-city", "yoshi-park", "peach-ice-garden", "dk-jungle", "luigis-mansion", "daisy-cruiser", "bowser-jr-playroom"]);
    }
}
