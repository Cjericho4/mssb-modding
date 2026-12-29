//! Writes a character as a .glb file (glTF 2.0) that Blender opens, and checks such files.
use crate::clips::{self, Clip, Game, Pose};
use crate::fail::*;
use crate::names::{self, NO_TRACK};
use crate::num::*;
use crate::pictures::png;
use crate::sluggers::{Disc, Mesh, Model, Picture};
use crate::sounds::Archive;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

const FLOAT: usize = 5126;
const SHORT: usize = 5123;
const LONG: usize = 5125;

#[derive(Clone, Debug)]
pub struct Options {
    /// Clip files to include, 6 to 14.
    pub clips: Vec<usize>,
    /// Keys per second. The game moves at 60.
    pub fps: f64,
    /// Bat and glove: in the left hand (true) or the right one.
    pub bat: Option<bool>,
    pub glove: Option<bool>,
}
impl Default for Options {
    fn default() -> Self {
        Options { clips: (6..15).collect(), fps: 30.0, bat: None, glove: None }
    }
}

/// Collects numbers and pictures for one file.
#[derive(Default)]
struct Glb {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    nodes: Vec<Value>,
    meshes: Vec<Value>,
    materials: Vec<Value>,
    textures: Vec<Value>,
    images: Vec<Value>,
    samplers: Vec<Value>,
    skins: Vec<Value>,
    animations: Vec<Value>,
}
fn width(shape: &str) -> usize {
    match shape {
        "SCALAR" => 1,
        "VEC2" => 2,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => 16,
    }
}
impl Glb {
    fn view(&mut self, b: &[u8], target: usize) -> usize {
        self.data.resize(self.data.len().div_ceil(4) * 4, 0);
        let mut v = json!({"buffer": 0, "byteOffset": self.data.len(), "byteLength": b.len()});
        if target != 0 {
            v["target"] = target.into();
        }
        self.data.extend(b);
        self.views.push(v);
        self.views.len() - 1
    }
    fn floats(&mut self, v: &[f64], shape: &str, target: usize, limits: bool) -> usize {
        let v: Vec<f32> = v.iter().map(|x| *x as f32).collect();
        let n = width(shape);
        let view = self.view(&v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(), target);
        let mut a = json!({"bufferView": view, "componentType": FLOAT, "count": v.len() / n, "type": shape});
        if limits {
            let end = |f: fn(f32, f32) -> f32| (0..n).map(|k| v.iter().skip(k).step_by(n).copied().reduce(f).unwrap_or(0.0) as f64).collect::<Vec<f64>>();
            a["min"] = end(f32::min).into();
            a["max"] = end(f32::max).into();
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }
    fn whole(&mut self, v: &[usize], shape: &str, kind: usize, target: usize) -> usize {
        let b: Vec<u8> = v.iter().flat_map(|x| if kind == SHORT { (*x as u16).to_le_bytes().to_vec() } else { (*x as u32).to_le_bytes().to_vec() }).collect();
        let view = self.view(&b, target);
        self.accessors.push(json!({"bufferView": view, "componentType": kind, "count": v.len() / width(shape), "type": shape}));
        self.accessors.len() - 1
    }
    fn finish(mut self, scene: Value) -> Vec<u8> {
        self.data.resize(self.data.len().div_ceil(4) * 4, 0);
        // without our version number: the same content gives the same file, and the lists in checksums/ stay valid
        let mut doc = json!({"asset": {"version": "2.0", "generator": "Sluggers Characters"}, "scene": 0});
        for (k, v) in [
            ("nodes", self.nodes),
            ("meshes", self.meshes),
            ("materials", self.materials),
            ("textures", self.textures),
            ("images", self.images),
            ("samplers", self.samplers),
            ("skins", self.skins),
            ("animations", self.animations),
            ("accessors", self.accessors),
            ("bufferViews", self.views),
        ] {
            if !v.is_empty() {
                doc[k] = v.into();
            }
        }
        doc["scenes"] = json!([scene]);
        doc["buffers"] = json!([{"byteLength": self.data.len()}]);
        let mut text = doc.to_string().into_bytes();
        text.resize(text.len().div_ceil(4) * 4, b' ');
        let mut o = b"glTF\x02\0\0\0".to_vec();
        o.extend(((28 + text.len() + self.data.len()) as u32).to_le_bytes());
        for (b, kind) in [(&text, b"JSON"), (&self.data, b"BIN\0")] {
            o.extend((b.len() as u32).to_le_bytes());
            o.extend(kind);
            o.extend(b);
        }
        o
    }
}

fn joint_names(m: &Model) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (i, b) in m.bones.iter().enumerate() {
        let n = match names::joint(b.track) {
            Some(n) => n.to_string(),
            None if b.track != NO_TRACK => format!("track_{}", b.track),
            None => format!("bone_{i}"),
        };
        out.push(if out.contains(&n) { format!("{n}_{i}") } else { n });
    }
    out
}
fn local(scale_: V3, turn: Quat, place: V3) -> Place {
    Place { r: qmat(turn).map(|r| [r[0] * scale_[0], r[1] * scale_[1], r[2] * scale_[2]]), t: place }
}
fn rest(m: &Model) -> Vec<Place> {
    let mut out: Vec<Place> = vec![];
    for b in &m.bones {
        let l = local(b.scale, b.turn, b.place);
        out.push(b.parent.map_or(l, |p| out[p].then(&l)));
    }
    out
}

/// Every picture, whether it is see-through, and what the report says about it.
fn add_pictures(g: &mut Glb, m: &Model, prefix: &str) -> Res<(Vec<(usize, &'static str)>, Vec<(String, Vec<u8>, Value)>)> {
    let (mut index, mut files) = (vec![], vec![]);
    for (i, t) in m.textures.iter().enumerate() {
        let p = m.picture(i)?;
        let alpha = if p.px.iter().all(|c| c[3] == 255) {
            "OPAQUE"
        } else if p.px.iter().all(|c| c[3] == 0 || c[3] == 255) {
            "MASK"
        } else {
            "BLEND"
        };
        let (name, b) = (format!("{prefix}texture_{i:02}"), png(&p));
        let view = g.view(&b, 0);
        g.images.push(json!({"name": name, "mimeType": "image/png", "bufferView": view}));
        index.push((g.images.len() - 1, alpha));
        let format = match t.format {
            5 => "RGB5A3",
            9 => "C8",
            _ => "CMPR",
        };
        files.push((format!("{name}.png"), b, json!({"file": format!("{name}.png"), "width": t.w, "height": t.h, "format": format, "alpha": alpha})));
    }
    Ok((index, files))
}

/// The meshes of a model: every draw list becomes one object with one material.
#[allow(clippy::too_many_arguments)]
fn add_meshes(g: &mut Glb, m: &Model, rest: &[Place], pictures: &[(usize, &str)], prefix: &str, to_joint: Option<&[usize]>, rename: Option<&str>) -> Vec<(usize, Value)> {
    let (mut out, mut materials) = (vec![], HashMap::new());
    for (mi, mesh) in m.meshes.iter().enumerate() {
        for (number, group) in mesh.groups.iter().enumerate().filter(|x| !x.1.faces.is_empty()) {
            let owner = m.owner(mi);
            let mut seen: HashMap<(u16, u16, Option<u16>), usize> = HashMap::new();
            let (mut p, mut n, mut uv, mut j, mut w): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<[usize; 8]>, Vec<[f64; 8]>) = Default::default();
            let mut faces = vec![];
            for f in &group.faces {
                // the console's front side is clockwise, other programs want the opposite
                let ids = [f[0], f[2], f[1]].map(|c| {
                    *seen.entry((c.p, c.n.unwrap_or(c.p), c.t)).or_insert_with(|| {
                        let (q, d, share) = vertex(m, mesh, rest, owner, c.p as usize, c.n.unwrap_or(c.p) as usize);
                        let total: f64 = share.iter().map(|x| x.1).sum();
                        let mut s: Vec<(usize, f64)> = share.iter().map(|(b, x)| (to_joint.map_or(*b, |t| t[*b]), x / total)).collect();
                        s.sort_by(|a, b| b.1.total_cmp(&a.1));
                        s.resize(8, (0, 0.0));
                        p.extend(q);
                        n.extend(if d == [0.0; 3] { [0.0, 1.0, 0.0] } else { unit(d) });
                        uv.extend(c.t.and_then(|t| mesh.uv.first().map(|u| u[t as usize])).unwrap_or([0.0; 2]));
                        j.push(std::array::from_fn(|k| s[k].0));
                        w.push(std::array::from_fn(|k| s[k].1));
                        j.len() - 1
                    })
                });
                if ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2] {
                    faces.extend(ids);
                }
            }
            let part =
                |from: usize| (j.iter().flat_map(|x| x[from..from + 4].to_vec()).collect::<Vec<usize>>(), w.iter().flat_map(|x| x[from..from + 4].to_vec()).collect::<Vec<f64>>());
            let mut a = Map::new();
            a.insert("POSITION".into(), g.floats(&p, "VEC3", 34962, true).into());
            a.insert("NORMAL".into(), g.floats(&n, "VEC3", 34962, false).into());
            a.insert("TEXCOORD_0".into(), g.floats(&uv, "VEC2", 34962, false).into());
            let more = w.iter().any(|x| x[4] != 0.0); // some points hang on five joints: glTF keeps the rest in a second set
            for k in 0..if more { 2 } else { 1 } {
                let (j, w) = part(4 * k);
                a.insert(format!("JOINTS_{k}"), g.whole(&j, "VEC4", SHORT, 34962).into());
                a.insert(format!("WEIGHTS_{k}"), g.floats(&w, "VEC4", 34962, false).into());
            }
            let mut primitive = json!({"attributes": a, "indices": g.whole(&faces, "SCALAR", LONG, 34963)});
            let texture = group.layer(0);
            if let Some(t) = texture.filter(|t| (t[0] as usize) < pictures.len()) {
                let material = *materials.entry(t).or_insert_with(|| {
                    let (index, alpha) = pictures[t[0] as usize];
                    let wrap = |m: u32| match m {
                        0 => 33071,
                        2 => 33648,
                        _ => 10497,
                    };
                    let s = json!({"wrapS": wrap(t[1]), "wrapT": wrap(t[2]), "magFilter": 9729, "minFilter": 9987});
                    let at = g.samplers.iter().position(|x| *x == s).unwrap_or_else(|| {
                        g.samplers.push(s);
                        g.samplers.len() - 1
                    });
                    g.textures.push(json!({"source": index, "sampler": at}));
                    let mut m = json!({"name": format!("{prefix}texture_{:02}", t[0]), "doubleSided": true, "alphaMode": alpha,
                        "pbrMetallicRoughness": {"baseColorTexture": {"index": g.textures.len() - 1}, "metallicFactor": 0.0, "roughnessFactor": 0.9}});
                    if alpha == "MASK" {
                        m["alphaCutoff"] = 0.5.into();
                    }
                    g.materials.push(m);
                    g.materials.len() - 1
                });
                primitive["material"] = material.into();
            }
            let name = format!("{prefix}{}_{number:02}", rename.unwrap_or(&mesh.name));
            g.meshes.push(json!({"name": name, "primitives": [primitive]}));
            g.nodes.push(json!({"name": name, "mesh": g.meshes.len() - 1, "skin": 0}));
            let shader: String = group.shader.iter().map(|c| *c as char).collect();
            out.push((
                g.nodes.len() - 1,
                json!({"name": name, "triangles": faces.len() / 3, "vertices": j.len(), "stiff": !mesh.skinned, "texture": texture.map(|t| t[0]),
                    "shader": shader.trim(), "highlight_texture": group.layer(1).map(|t| t[0])}),
            ));
        }
    }
    out
}
/// Place, direction and weights of a corner. A stiff piece is stored in the space of the joint that carries it.
fn vertex(m: &Model, mesh: &Mesh, rest: &[Place], owner: usize, p: usize, n: usize) -> (V3, V3, Vec<(usize, f64)>) {
    if mesh.skinned {
        let mut s: Vec<(usize, f64)> = vec![];
        for (b, w) in m.skin.get(p).filter(|x| !x.is_empty()).unwrap_or(&vec![(0, 256)]) {
            match s.iter_mut().find(|x| x.0 == *b) {
                Some(x) => x.1 += *w as f64,
                None => s.push((*b, *w as f64)),
            }
        }
        (mesh.points[p], mesh.normals[n], s)
    } else {
        let d = mesh.normals.get(n).copied().unwrap_or([0.0, 1.0, 0.0]);
        (rest[owner].point(mesh.points[p]), mv(&rest[owner].r, d), vec![(owner, 1.0)])
    }
}

/// Which parts (turn, place, scale) of every joint any of these clips moves.
fn moved(m: &Model, clips: &[(usize, Vec<Clip>)]) -> Vec<[bool; 3]> {
    let mut by_track: BTreeMap<u16, [bool; 3]> = BTreeMap::new();
    for t in clips.iter().flat_map(|c| &c.1).flat_map(|c| &c.tracks) {
        let (p, e) = (t.at(0.0), by_track.entry(t.joint).or_default());
        for (e, on) in e.iter_mut().zip([p.turn.is_some() || p.euler.is_some(), p.place.is_some(), p.scale.is_some()]) {
            *e |= on;
        }
    }
    m.bones.iter().map(|b| if b.track == NO_TRACK { [false; 3] } else { by_track.get(&b.track).copied().unwrap_or_default() }).collect()
}
/// The game's curves are written as one key per frame, because other programs do not know them. A joint that only other clips move gets one
/// key with its rest pose, or it would keep the pose of the clip played before.
fn add_clip(g: &mut Glb, m: &Model, c: &Clip, name: &str, fps: f64, moved: &[[bool; 3]], still: &mut HashMap<(usize, usize), usize>) {
    let length = c.length();
    let frames = (round(length * fps / 30.0) as usize).max(1);
    let times: Vec<f64> = (0..=frames).map(|i| length * i as f64 / frames as f64).collect();
    let clock = g.floats(&times.iter().map(|t| t / 30.0).collect::<Vec<_>>(), "SCALAR", 0, true);
    let (mut samplers, mut channels) = (vec![], vec![]);
    for (i, bone) in m.bones.iter().enumerate() {
        let track = c.tracks.iter().rev().find(|t| t.joint == bone.track && bone.track != NO_TRACK);
        let poses: Vec<Pose> = track.map_or(vec![], |t| times.iter().map(|x| t.at(x.min(t.length))).collect());
        for (k, path) in ["rotation", "translation", "scale"].into_iter().enumerate().filter(|x| moved[i][x.0]) {
            let shape = if k == 0 { "VEC4" } else { "VEC3" };
            let one = |p: &Pose| match k {
                0 => p.turn.or(p.euler.map(crate::rig::euler)).map(|q| qunit(q).to_vec()),
                1 => p.place.map(|v| v.to_vec()),
                _ => p.scale.map(|v| v.to_vec()),
            };
            let rows: Option<Vec<Vec<f64>>> = if poses.is_empty() { None } else { poses.iter().map(one).collect() };
            let (input, output) = if let Some(mut rows) = rows {
                // q and -q are the same turn; neighbours stay on one side, or viewers spin the joint round
                for f in 1..rows.len() {
                    if k == 0 && rows[f].iter().zip(&rows[f - 1]).map(|(a, b)| a * b).sum::<f64>() < 0.0 {
                        rows[f].iter_mut().for_each(|x| *x = -*x);
                    }
                }
                let at = if rows.iter().all(|r| r.iter().zip(&rows[0]).all(|(a, b)| (a - b).abs() < 1e-9)) {
                    rows.truncate(1);
                    g.floats(&[0.0], "SCALAR", 0, true)
                } else {
                    clock
                };
                (at, g.floats(&rows.concat(), shape, 0, false))
            } else {
                let zero = *still.entry((usize::MAX, 0)).or_insert_with(|| g.floats(&[0.0], "SCALAR", 0, true));
                let v = match k {
                    0 => bone.turn.to_vec(),
                    1 => bone.place.to_vec(),
                    _ => bone.scale.to_vec(),
                };
                (zero, *still.entry((i, k)).or_insert_with(|| g.floats(&v, shape, 0, false)))
            };
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
            channels.push(json!({"sampler": samplers.len() - 1, "target": {"node": i, "path": path}}));
        }
    }
    if !channels.is_empty() {
        g.animations.push(json!({"name": name, "samplers": samplers, "channels": channels}));
    }
}

/// The finished file, its pictures, and a report.
pub struct Made {
    pub glb: Vec<u8>,
    pub pictures: Vec<(String, Vec<u8>)>,
    pub report: Value,
}
pub fn make(disc: &Disc, folder: usize, near: bool, o: &Options) -> Res<Made> {
    let m = disc.model(folder, if near { 0 } else { 1 })?;
    let own; // the far model has no pictures of its own
    let source = if near {
        &m
    } else {
        own = disc.model(folder, 0)?;
        &own
    };
    let mut g = Glb::default();
    let (pictures, mut files) = add_pictures(&mut g, source, "")?;
    let names = joint_names(&m);
    let world = rest(&m);
    let track = |t: u16| if t == NO_TRACK { Value::Null } else { t.into() };
    for (n, b) in names.iter().zip(&m.bones) {
        g.nodes.push(json!({"name": n, "rotation": b.turn, "translation": b.place, "scale": b.scale, "extras": {"track": track(b.track)}}));
    }
    let children = |p: Option<usize>| (0..m.bones.len()).filter(|i| m.bones[*i].parent == p).collect::<Vec<usize>>();
    for i in 0..m.bones.len() {
        let c = children(Some(i));
        if !c.is_empty() {
            g.nodes[i]["children"] = c.into();
        }
    }
    let binds: Vec<f64> = world
        .iter()
        .flat_map(|w| {
            let i = w.inverse();
            let c = t(&i.r);
            [c[0][0], c[0][1], c[0][2], 0.0, c[1][0], c[1][1], c[1][2], 0.0, c[2][0], c[2][1], c[2][2], 0.0, i.t[0], i.t[1], i.t[2], 1.0]
        })
        .collect();
    let bind = g.floats(&binds, "MAT4", 0, false);
    let name = names::name(folder);
    g.skins.push(json!({"name": name, "joints": (0..names.len()).collect::<Vec<_>>(), "inverseBindMatrices": bind}));
    let mut meshes = add_meshes(&mut g, &m, &world, &pictures, "", None, None);
    if let Some(left) = o.bat.filter(|_| near) {
        let b = disc.model(folder, 2)?;
        let (p, f) = add_pictures(&mut g, &b, "bat_")?;
        files.extend(f);
        // one stiff piece, stored in the space of the hand's item joint
        let hold = m.joint(if left { 2 } else { 3 }).ok_or(Fail::Fault("no joint for the bat".into()))?;
        let n = b.bones.len().max(1);
        meshes.extend(add_meshes(&mut g, &b, &vec![world[hold]; n], &p, "bat_", Some(&vec![hold; n]), Some("bat")));
    }
    if let Some(left) = o.glove.filter(|_| near) {
        let b = disc.model(folder, if left { 3 } else { 4 })?;
        let (p, f) = add_pictures(&mut g, &b, "glove_")?;
        files.extend(f);
        // a glove brings a copy of the skeleton: it hangs on the joints with the same track
        let to: Vec<usize> = (0..b.bones.len())
            .map(|i| {
                let mut k = Some(i);
                while let Some(x) = k {
                    if let Some(j) = m.joint(b.bones[x].track).filter(|_| b.bones[x].track != NO_TRACK) {
                        return j;
                    }
                    k = b.bones[x].parent;
                }
                0
            })
            .collect();
        meshes.extend(add_meshes(&mut g, &b, &rest(&b), &p, "glove_", Some(&to), Some("glove")));
    }
    let nodes: Vec<usize> = children(None).into_iter().chain(meshes.iter().map(|x| x.0)).collect();
    g.nodes.push(json!({"name": name, "children": nodes}));
    let scene = json!({"name": name, "nodes": [g.nodes.len() - 1]});
    let mut banks = vec![];
    for f in o.clips.iter().filter(|_| near) {
        banks.push((*f, clips::read(&disc.file(folder, *f)?, Game::Sluggers)?));
    }
    let parts = moved(&m, &banks);
    let (mut listed, mut still) = (vec![], HashMap::new());
    for (f, bank) in &banks {
        for (i, c) in bank.iter().enumerate() {
            let (n, guess) = names::clip(*f, i);
            add_clip(&mut g, &m, c, &n, o.fps, &parts, &mut still);
            let tracks: BTreeSet<u16> = c.tracks.iter().map(|t| t.joint).collect();
            listed.push(json!({"name": n, "file": f, "index": i, "frames_at_30": decimals(c.length(), 3), "joints_moved": tracks.len(), "name_is_a_guess": guess}));
        }
    }
    let used = m.meshes.iter().filter(|x| x.skinned).flat_map(|x| x.groups.iter().flat_map(|g| g.faces.iter().flatten()).map(|c| x.points[c.p as usize][1]));
    let height = used.reduce(f64::max).map(|h| decimals(h, 3));
    let meshes: Vec<Value> = meshes.into_iter().map(|x| x.1).collect();
    let bones: Vec<Value> = names.iter().zip(&m.bones).map(|(n, b)| json!({"name": n, "track": track(b.track), "parent": b.parent.map(|p| &names[p])})).collect();
    let report = json!({
        "folder": folder, "name": name, "model": if near { "near" } else { "far" }, "bones": bones, "meshes": meshes,
        "textures": files.iter().map(|f| f.2.clone()).collect::<Vec<_>>(), "clips": listed, "triangles": meshes.iter().map(|m| m["triangles"].as_u64().unwrap()).sum::<u64>(),
        "height": height, "face_shapes_in_game_file": m.face_shapes,
    });
    Ok(Made { glb: g.finish(scene), pictures: files.into_iter().map(|f| (f.0, f.1)).collect(), report })
}

/// "74_funky_kong"
pub fn key(folder: usize) -> String {
    format!("{folder:02}_{}", names::name(folder).to_lowercase().replace([' ', '-'], "_"))
}
/// The sounds of one character: `out`/74_funky_kong/sounds/happy.wav and so on, the same place and names with and without the models.
/// A file that is there already with other contents is somebody's own work and stays. -> the list for the report, names of files that stayed
pub fn sounds(disc: &Disc, archive: &Archive, folder: usize, out: &Path) -> Res<(Value, Vec<String>)> {
    let (list, files) = disc.voices(archive, folder)?.export();
    let to = out.join(key(folder)).join("sounds");
    let cannot = |e: std::io::Error| Fail::Write(format!("Cannot write to {}: {e}", to.display()));
    std::fs::create_dir_all(&to).map_err(cannot)?;
    let mut kept = vec![];
    for (name, b) in files {
        match std::fs::read(to.join(&name)) {
            Ok(old) if old == b => {}
            Ok(_) => kept.push(name),
            Err(_) => std::fs::write(to.join(name), b).map_err(cannot)?,
        }
    }
    Ok((list, kept))
}
/// One character into `out`: near model with clips, far model, pictures, sounds if there is an archive, report. -> summary with `faults`
pub fn write(disc: &Disc, archive: Option<&Archive>, folder: usize, out: &Path, o: &Options) -> Res<Value> {
    let key = key(folder);
    let to = out.join(&key);
    let near = make(disc, folder, true, o)?;
    let far = make(disc, folder, false, o)?;
    let mut report = near.report;
    report["far"] = json!({"triangles": far.report["triangles"], "meshes": far.report["meshes"], "height": far.report["height"]});
    let cannot = |e: std::io::Error| Fail::Write(format!("Cannot write to {}: {e}", to.display()));
    std::fs::create_dir_all(to.join("textures")).map_err(cannot)?;
    let glb = to.join(format!("{key}.glb"));
    std::fs::write(&glb, &near.glb).map_err(cannot)?;
    std::fs::write(to.join(format!("{key}_far.glb")), &far.glb).map_err(cannot)?;
    for (name, b) in &near.pictures {
        std::fs::write(to.join("textures").join(name), b).map_err(cannot)?;
    }
    let mut kept = vec![];
    if let Some(a) = archive {
        (report["sounds"], kept) = sounds(disc, a, folder, out)?;
    }
    std::fs::write(to.join(format!("{key}.json")), format!("{report:#}\n")).map_err(cannot)?;
    let (faults, facts) = verify(&near.glb);
    let mut v = json!({"number": folder, "name": names::name(folder), "folder": to, "glb": glb, "faults": faults, "sounds": report["sounds"].as_array().map_or(0, |s| s.len()), "kept_sounds": kept});
    v.as_object_mut().unwrap().extend(facts.as_object().unwrap().clone());
    Ok(v)
}

/// Does an exported file hold together? -> faults, facts
pub fn verify(raw: &[u8]) -> (Vec<String>, Value) {
    check(raw).unwrap_or_else(|| (vec!["not a complete .glb file of this program".into()], json!({})))
}
fn check(raw: &[u8]) -> Option<(Vec<String>, Value)> {
    let le = |o: usize| raw.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if raw.get(..4)? != b"glTF" || le(8)? != raw.len() {
        return None;
    }
    let n = le(12)?;
    let doc: Value = serde_json::from_slice(raw.get(20..20 + n)?).ok()?;
    let data = raw.get(28 + n..)?;
    let size = |v: &Value| v.as_u64().map(|x| x as usize);
    let mut faults = BTreeSet::new();
    let read = |i: &Value| -> Option<Vec<Vec<f64>>> {
        let a = &doc["accessors"][size(i)?];
        let from = size(&doc["bufferViews"][size(&a["bufferView"])?]["byteOffset"])?;
        let (count, w, kind) = (size(&a["count"])?, width(a["type"].as_str()?), size(&a["componentType"])?);
        let step = if kind == SHORT { 2 } else { 4 };
        let b = data.get(from..from + count * w * step)?;
        let v: Vec<f64> = b
            .chunks(step)
            .map(|b| match kind {
                SHORT => u16::from_le_bytes([b[0], b[1]]) as f64,
                LONG => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            })
            .collect();
        Some(v.chunks(w).map(|c| c.to_vec()).collect())
    };
    let empty = vec![];
    let list = |v: &'_ Value| v.as_array().cloned().unwrap_or_default();
    let nodes = doc["nodes"].as_array()?;
    let mut parent = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        n["children"].as_array().unwrap_or(&empty).iter().filter_map(size).for_each(|c| parent[c] = Some(i));
    }
    let numbers = |v: &Value, or: &[f64]| v.as_array().map_or(or.to_vec(), |a| a.iter().filter_map(Value::as_f64).collect::<Vec<f64>>());
    let place = |mut i: usize| {
        let mut w = Place::HOME;
        loop {
            let (n, s, q) = (&nodes[i], numbers(&nodes[i]["scale"], &[1.0; 3]), numbers(&nodes[i]["rotation"], &[0.0, 0.0, 0.0, 1.0]));
            let p = numbers(&n["translation"], &[0.0; 3]);
            w = local([s[0], s[1], s[2]], [q[0], q[1], q[2], q[3]], [p[0], p[1], p[2]]).then(&w);
            match parent[i] {
                Some(p) => i = p,
                None => return w,
            }
        }
    };
    let joints: Vec<usize> = list(&doc["skins"][0]["joints"]).iter().filter_map(size).collect();
    if !joints.is_empty() {
        for (j, b) in joints.iter().zip(read(&doc["skins"][0]["inverseBindMatrices"])?) {
            let m = place(*j).then(&Place { r: [[b[0], b[4], b[8]], [b[1], b[5], b[9]], [b[2], b[6], b[10]]], t: [b[12], b[13], b[14]] });
            let off = m.r.iter().flatten().zip(EYE.iter().flatten()).map(|(a, b)| (a - b).abs()).chain(m.t.iter().map(|x| x.abs())).fold(0.0, f64::max);
            if off > 1e-3 {
                faults.insert(format!("joint {}: rest pose and skin do not fit", nodes[*j]["name"]));
            }
        }
    }
    let (mut triangles, mut outward, mut judged, mut top) = (0, 0, 0, 0.0f64);
    for m in doc["meshes"].as_array()? {
        let p = &m["primitives"][0];
        let a = &p["attributes"];
        let (pos, nrm, face) = (read(&a["POSITION"])?, read(&a["NORMAL"])?, read(&p["indices"])?.concat());
        let name = m["name"].as_str().unwrap_or("?");
        top = pos.iter().map(|v| v[1]).fold(top, f64::max);
        if pos.iter().flatten().chain(nrm.iter().flatten()).any(|x| !x.is_finite()) {
            faults.insert(format!("{name}: numbers that are not finite"));
        }
        if face.iter().any(|i| *i as usize >= pos.len()) {
            faults.insert(format!("{name}: a face uses a point that is not there"));
            continue;
        }
        let mut sum = vec![0.0; pos.len()];
        for k in 0..2 {
            if a[format!("WEIGHTS_{k}")].is_null() {
                continue;
            }
            read(&a[format!("WEIGHTS_{k}")])?.iter().zip(&mut sum).for_each(|(w, s)| *s += w.iter().sum::<f64>());
            if read(&a[format!("JOINTS_{k}")])?.iter().flatten().any(|j| *j as usize >= joints.len()) {
                faults.insert(format!("{name}: a point hangs on a joint that is not there"));
            }
        }
        if sum.iter().any(|s| (s - 1.0).abs() > 1e-3) {
            faults.insert(format!("{name}: weights do not add up to 1"));
        }
        for f in face.as_chunks::<3>().0 {
            let v3 = |l: &Vec<Vec<f64>>, k: usize| {
                let v = &l[f[k] as usize];
                [v[0], v[1], v[2]]
            };
            let (a, b, c) = (v3(&pos, 0), v3(&pos, 1), v3(&pos, 2));
            let s = dot(cross(sub(b, a), sub(c, a)), add(add(v3(&nrm, 0), v3(&nrm, 1)), v3(&nrm, 2)));
            if s != 0.0 {
                judged += 1;
                outward += usize::from(s > 0.0);
            }
        }
        triangles += face.len() / 3;
    }
    if judged > 0 && outward * 10 < judged * 9 {
        faults.insert(format!("only {outward} of {judged} faces look outward"));
    }
    let mut longest = 0.0f64;
    let clips = list(&doc["animations"]);
    for c in &clips {
        let name = c["name"].as_str().unwrap_or("?");
        for s in list(&c["samplers"]) {
            let (time, out) = (read(&s["input"])?.concat(), read(&s["output"])?);
            longest = time.iter().copied().fold(longest, f64::max);
            if time.windows(2).any(|w| w[1] <= w[0]) || time.first().is_some_and(|t| *t < 0.0) {
                faults.insert(format!("{name}: times out of order"));
            }
            if out.len() != time.len() {
                faults.insert(format!("{name}: keys and values do not match"));
            }
            if out.iter().any(|v| v.len() == 4 && (v.iter().map(|x| x * x).sum::<f64>() - 1.0).abs() > 1e-3) {
                faults.insert(format!("{name}: a turn that is not a turn"));
            }
        }
    }
    let share = (judged > 0).then(|| decimals(100.0 * outward as f64 / judged as f64, 1));
    let facts = json!({"joints": joints.len(), "meshes": list(&doc["meshes"]).len(), "triangles": triangles, "pictures": list(&doc["images"]).len(), "clips": clips.len(),
        "longest_clip_seconds": decimals(longest, 2), "height": decimals(top, 3), "faces_outward_percent": share});
    Some((faults.into_iter().collect(), facts))
}

/// For tests: a picture as it is in the file.
pub fn picture(p: &Picture) -> Vec<u8> {
    png(p)
}
