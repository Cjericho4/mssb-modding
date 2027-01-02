//! Mario Super Sluggers: the player's disc image, and the models in it. Only read. A folder with its files works too, but only for our tests.
use crate::bytes::*;
use crate::container::{Container, LATER_PART, is_later_part};
use crate::fail::*;
use crate::image::{self, Image, Kind};
use crate::names::NO_TRACK;
use crate::num::*;
use crate::sounds::{Archive, Voices};
use std::path::{Path, PathBuf};

/// Mario Super Sluggers, USA.
pub const ID: &str = "RMBE01";
/// The files that matter, as they are on the USA disc.
pub const KNOWN: [(&str, u64, &str); 3] = [
    ("main.dol", 7434016, "3018e262480ccbf0daa04fc96f1c3dfb340dc4007a13f007f9423751c1346151"),
    ("dt_na.dat", 715046144, "810a0ee7928a8a2f23aee7e74d56d9b7eb8b218dfe9353fe85efcc07b8163705"),
    ("MY2.brsar", 14745728, "f4d68b695e5d21739ab3a30f2960ad265b16e571ba17837e8c46338b61afed1c"),
];
/// The models work without the sounds. Whoever wants the sounds gets this answer.
pub const NO_SOUNDS: &str = "The file sound_NA/MY2.brsar is missing. The models are complete. Use a complete disc image, or leave the sounds out.";
const LIST: u32 = 0x806A0728; // one word per folder
const FOLDERS: u32 = 172;
const MARK: u32 = 0x8067F658; // every file record starts with it
const FAMILY: u32 = 0x80631550; // 8 bytes per character: the third one is the family of his voice
const VOICES: u32 = 0x80631FD0; // 12 words per family: numbers of sounds

/// The files anywhere below the folder of the unpacked disc. The third one, with the sounds, may be missing.
pub fn find_files(folder: &Path) -> Res<Vec<PathBuf>> {
    if !folder.is_dir() {
        return input(format!("There is no folder {}.", folder.display()));
    }
    let mut found: [Vec<PathBuf>; 3] = Default::default();
    walk(folder, 0, &mut found);
    let mut pick = |i: usize| -> Res<PathBuf> {
        let (name, size, _) = KNOWN[i];
        found[i].sort();
        let right = found[i].iter().find(|p| p.metadata().is_ok_and(|m| m.len() == size));
        right
            .or(found[i].first())
            .cloned()
            .map_or_else(|| input(format!("{} is not the folder of an unpacked Mario Super Sluggers disc: {name} is missing.", folder.display())), Ok)
    };
    let mut files = vec![pick(0)?, pick(1)?];
    files.extend(pick(2).ok());
    Ok(files)
}
fn walk(dir: &Path, depth: usize, found: &mut [Vec<PathBuf>; 3]) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    for e in list.flatten() {
        let p = e.path();
        if p.is_dir() && !p.is_symlink() {
            if depth < 6 {
                walk(&p, depth + 1, found);
            }
        } else if let Some(i) = KNOWN.iter().position(|k| e.file_name() == k.0) {
            found[i].push(p);
        }
    }
}

/// For what a person chooses: only a disc image, as for the other game.
pub fn only_image(path: &Path) -> Res<()> {
    if path.is_dir() {
        return input("This is a folder. Choose the disc image of Mario Super Sluggers (.iso, .rvz, .wbfs or .ciso).");
    }
    if path.is_file() { Ok(()) } else { input(format!("Mario Super Sluggers: there is no file {}.", path.display())) }
}
/// A first look: is it this game? True if DolphinTool is needed to open it.
pub fn look(path: &Path) -> Res<bool> {
    if !path.is_file() {
        return find_files(path).map(|_| false);
    }
    let (id, tool) = match image::kind(path)? {
        Kind::GameCube(_) | Kind::Rvz { wii: false, .. } => {
            return input("This is a GameCube disc. Here Mario Super Sluggers (Wii) is needed. Mario Superstar Baseball belongs in the other place.");
        }
        Kind::Wii(id) => {
            Container::open(path)?; // is all of it there?
            (id, true)
        }
        Kind::Rvz { id, readable, .. } => (id, !readable),
        Kind::Other(_) => return Ok(true),
        Kind::Unknown if is_later_part(path) => return input(LATER_PART),
        Kind::Unknown => return input("This file is not a disc image."),
    };
    if id != ID {
        return input(format!("This is another game ({id}). Needed: Mario Super Sluggers, USA ({ID})."));
    }
    Ok(tool)
}

pub struct Disc {
    dol: Vec<u8>,
    dat: Image,
    /// Place of dt_na.dat in it, and its size.
    from: u64,
    size: u64,
    lists: Vec<u32>,
    /// The sound archive, if it is there: another file, or a place in the same image.
    sounds: Option<(Option<Image>, u64, u64)>,
    /// The folder of an unpacked disc.
    folder: Option<PathBuf>,
}

impl Disc {
    /// An unpacked folder, or an image that this program can read itself.
    pub fn open(path: &Path) -> Res<Disc> {
        if look(path)? {
            return Err(crate::dolphin::missing(path));
        }
        if path.is_file() {
            return Disc::from(Image::rvz(path, ID, None)?);
        }
        let files = find_files(path)?;
        let (dol, dat) = (&files[0], &files[1]);
        let cannot = |p: &Path, e: std::io::Error| Fail::Input(format!("Cannot read {}: {e}", p.display()));
        let size = |p: &Path| p.metadata().map(|m| m.len()).map_err(|e| cannot(p, e));
        let archive = files.get(2).map(|p| Ok((Some(Image::plain(p)?), 0, size(p)?))).transpose()?;
        let d = Disc::new(std::fs::read(dol).map_err(|e| cannot(dol, e))?, Image::plain(dat)?, 0, size(dat)?, archive)?;
        Ok(Disc { folder: Some(path.into()), ..d })
    }
    pub fn from(image: Image) -> Res<Disc> {
        let (dol, files) = image.find(true, &["dt_na.dat", "MY2.brsar"])?;
        let [Some((from, size)), Some(sounds)] = files[..] else {
            return input("This disc image of Mario Super Sluggers has no file dt_na.dat or MY2.brsar. Needed is the USA version.");
        };
        Disc::new(dol, image, from, size as u64, Some((None, sounds.0, sounds.1 as u64)))
    }
    fn new(dol: Vec<u8>, dat: Image, from: u64, size: u64, sounds: Option<(Option<Image>, u64, u64)>) -> Res<Disc> {
        let mut d = Disc { dol, dat, from, size, lists: Vec::new(), sounds, folder: None };
        let other = || Fail::Input("This main.dol is not the USA version of Mario Super Sluggers.".into());
        d.lists = (0..FOLDERS).map(|i| d.place(LIST + 4 * i).map(|o| u32be(&d.dol, o))).collect::<Option<_>>().ok_or_else(other)?;
        if d.records(18).is_none_or(|r| r.len() != 15) {
            return Err(other());
        }
        Ok(d)
    }
    /// Size and checksum of the files, in the order of `KNOWN`. Without the sounds only two.
    pub fn sums(&self) -> Res<Vec<(u64, String)>> {
        let sum = |i: usize, image: &Image, from: u64, size: u64| Ok((size, if size == KNOWN[i].1 { image.sha(from, size)? } else { String::new() }));
        let mut sums = vec![(self.dol.len() as u64, sha(&self.dol)), sum(1, &self.dat, self.from, self.size)?];
        if let Some((image, from, size)) = &self.sounds {
            sums.push(sum(2, image.as_ref().unwrap_or(&self.dat), *from, *size)?);
        }
        Ok(sums)
    }
    /// The sound archive. Reads 14 MB.
    pub fn archive(&self) -> Res<Archive> {
        let Some((image, from, size)) = &self.sounds else { return input(NO_SOUNDS) };
        Archive::read(image.as_ref().unwrap_or(&self.dat).read(*from, *size as usize)?)
    }
    /// A music file, `name.brstm`.
    pub fn music(&self, name: &str) -> Res<Vec<u8>> {
        fn look(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
            let mut l: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).collect();
            l.sort();
            let here = l.iter().find(|p| p.is_file() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))).cloned();
            here.or_else(|| l.iter().filter(|p| depth > 0 && p.is_dir() && !p.is_symlink()).find_map(|p| look(p, name, depth - 1)))
        }
        let name = format!("{name}.brstm");
        if let Some(f) = &self.folder {
            let Some(p) = look(f, &name, 6) else {
                return input(format!(
                    "This folder has no music: the file {name} is missing. Use the disc image or unpack the whole disc again, or build without the music of the stadium."
                ));
            };
            return std::fs::read(&p).map_err(|e| Fail::Input(format!("Cannot read {}: {e}", p.display())));
        }
        let Some((from, size)) = self.dat.find(true, &[&name])?.1[0] else { return input(format!("This disc image of Mario Super Sluggers has no file {name}.")) };
        self.dat.read(from, size as usize)
    }
    /// The voices of a character. Colours share those of their family.
    pub fn voices(&self, a: &Archive, folder: usize) -> Res<Voices> {
        let place = |x: u32| self.place(x).ok_or_else(|| Fail::Fault("the table of the voices is missing".into()));
        let c = folder.checked_sub(18).filter(|c| *c < 77).ok_or_else(|| Fail::Fault(format!("folder {folder} is no character")))?;
        let family = self.dol[place(FAMILY)? + 8 * c + 2] as usize;
        let row = place(VOICES + 48 * family as u32)?;
        Voices::read(a, family, &(0..12).map(|i| at(&self.dol, row + 4 * i)).collect::<Vec<_>>())
    }
    fn place(&self, address: u32) -> Option<usize> {
        (self.dol.len() >= 0xD8).then_some(())?;
        (0..18).find_map(|i| {
            let (o, a, n) = (at(&self.dol, i * 4), u32be(&self.dol, 0x48 + i * 4), u32be(&self.dol, 0x90 + i * 4));
            let p = o + address.checked_sub(a).filter(|d| *d < n)? as usize;
            (p + 48 <= self.dol.len()).then_some(p)
        })
    }
    /// A few bytes out of the game's program.
    pub fn program(&self, address: u32, size: usize) -> Option<&[u8]> {
        let o = self.place(address)?;
        self.dol.get(o..o + size)
    }
    /// (place in dt_na.dat, size) of all files of a folder.
    pub fn records(&self, folder: usize) -> Option<Vec<(u64, usize)>> {
        let mut a = *self.lists.get(folder)?;
        let mut out = Vec::new();
        loop {
            let o = self.place(a)?;
            if u32be(&self.dol, o) != MARK {
                return Some(out);
            }
            out.push((u32be(&self.dol, o + 8) as u64, at(&self.dol, o + 4)));
            a += 48;
            if self.lists.iter().enumerate().any(|(i, l)| i != folder && *l == a) {
                return Some(out);
            }
        }
    }
    pub fn file(&self, folder: usize, number: usize) -> Res<Vec<u8>> {
        let r = self.records(folder).unwrap_or_default();
        let Some(&(from, size)) = r.get(number) else { return fault(format!("folder {folder} has no file {number}")) };
        let whole = from + size as u64 <= self.size;
        let b = if whole { self.dat.read(self.from + from, size).ok() } else { None };
        b.ok_or_else(|| Fail::Input("dt_na.dat is too short. The disc image is cut off, or the disc was not unpacked completely.".into()))
    }
    pub fn model(&self, folder: usize, number: usize) -> Res<Model> {
        Model::read(self.file(folder, number)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Corner {
    pub p: u16,
    pub n: Option<u16>,
    pub t: Option<u16>,
}
/// One draw list: triangles with the same pictures.
#[derive(Clone, Debug)]
pub struct Group {
    /// Per layer: (picture, repeat sideways, repeat upwards). Layer 0 is the picture, layer 1 the highlight.
    pub layers: Vec<(u32, [u32; 3])>,
    pub shader: [u8; 4],
    /// Corners in the console's order: clockwise from outside.
    pub faces: Vec<[Corner; 3]>,
}
impl Group {
    pub fn layer(&self, n: u32) -> Option<[u32; 3]> {
        self.layers.iter().find(|l| l.0 == n).map(|l| l.1)
    }
    pub fn picture(&self) -> usize {
        self.layer(0).map_or(0, |l| l[0] as usize)
    }
    /// 'R' or 'L' for the hands, which are drawn on their own.
    pub fn hand(&self) -> Option<char> {
        match &self.shader {
            b"RhSp" => Some('R'),
            b"LhSp" => Some('L'),
            _ => None,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Mesh {
    pub name: String,
    /// A bending mesh hangs on several joints. A stiff one is stored in the space of the joint that carries it.
    pub skinned: bool,
    pub points: Vec<V3>,
    pub normals: Vec<V3>,
    pub uv: Vec<Vec<[f64; 2]>>,
    pub groups: Vec<Group>,
}
#[derive(Clone, Debug)]
pub struct Bone {
    pub parent: Option<usize>,
    pub mesh: u16,
    pub scale: V3,
    pub turn: Quat,
    pub place: V3,
    pub track: u16,
}
#[derive(Clone, Debug)]
pub struct Texture {
    pub w: usize,
    pub h: usize,
    pub format: u8,
    image: usize,
    palette: usize,
    entries: usize,
    palette_kind: u8,
}
pub struct Model {
    data: Vec<u8>,
    pub bones: Vec<Bone>,
    pub meshes: Vec<Mesh>,
    pub textures: Vec<Texture>,
    /// Per point of the bending mesh: (joint, weight out of 256).
    pub skin: Vec<Vec<(usize, u32)>>,
    pub face_shapes: bool,
}

fn numbers(b: &[u8], o: usize, count: usize, width: usize, packed: u8) -> Vec<Vec<f64>> {
    let k = 1.0 / (1u32 << (packed & 15)) as f64;
    let (size, kind) = match packed >> 4 {
        1 => (1, 1),
        2 => (2, 2),
        0 | 3 => (2, 3),
        _ => (4, 4),
    };
    let one = |p: usize| match kind {
        1 => b[p] as i8 as f64 * k,
        2 => u16be(b, p) as f64 * k,
        3 => i16be(b, p) as f64 * k,
        _ => f32be(b, p),
    };
    (0..count).map(|i| (0..width).map(|j| one(o + (i * width + j) * size)).collect()).collect()
}
fn text(b: &[u8], o: usize) -> String {
    b[o..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
}
fn v3(v: &[f64]) -> V3 {
    [v[0], v[1], v[2]]
}

impl Model {
    pub fn read(mut b: Vec<u8>) -> Res<Model> {
        if b.len() >= 8 && u32be(&b, 0) != 0 {
            b.drain(..at(&b, 4)); // bat and gloves: a small container around the model
        }
        if b.len() < 0x40 {
            return fault("empty model file");
        }
        let [meshes, bones, textures, skin] = [4, 8, 12, 16].map(|o| at(&b, o));
        let mut m = Model { face_shapes: at(&b, 24) != 0, data: b, bones: vec![], meshes: vec![], textures: vec![], skin: vec![] };
        m.read_bones(bones)?;
        if textures != 0 {
            m.read_textures(textures);
        }
        m.read_meshes(meshes)?;
        if skin != 0 {
            m.read_skin(skin);
        }
        Ok(m)
    }
    fn read_bones(&mut self, base: usize) -> Res<()> {
        let b = &self.data;
        let (count, size, extra) = (u16be(b, base + 6) as usize, at(b, base + 24), at(b, base + 28));
        for i in 0..count {
            let o = base + 0x20 + 0x1C * i;
            let (control, parent) = (at(b, o), at(b, o + 12));
            let mut bone = Bone {
                parent: (parent != 0).then(|| (parent - 0x20) / 0x1C),
                mesh: u16be(b, o + 20),
                scale: [1.0; 3],
                turn: [0.0, 0.0, 0.0, 1.0],
                place: [0.0; 3],
                track: NO_TRACK,
            };
            if bone.parent.is_some_and(|p| p >= i) {
                return fault("joints are not in parent-first order");
            }
            if control != 0 {
                let kind = b[base + control];
                let v = |k: usize| f32be(b, base + control + 4 + 4 * k);
                bone.scale = [v(0), v(1), v(2)];
                if kind & 4 != 0 {
                    bone.turn = qunit([v(3), v(4), v(5), v(6)]);
                }
                if kind & 8 != 0 {
                    bone.place = [v(7), v(8), v(9)];
                }
            }
            self.bones.push(bone);
        }
        let mut o = extra;
        while size != 0 && o < extra + size {
            let (len, kind) = (at(b, base + o), u16be(b, base + o + 4));
            if len == 0 {
                break;
            }
            if kind == 3 {
                for (i, bone) in self.bones.iter_mut().enumerate() {
                    bone.track = u16be(b, base + o + 12 + 2 * i);
                }
            }
            o += len;
        }
        Ok(())
    }
    fn read_textures(&mut self, base: usize) {
        let b = &self.data;
        self.textures = (0..u16be(b, base) as usize)
            .map(|i| {
                let o = base + 4 + 0x20 * i;
                Texture {
                    w: u16be(b, o + 10) as usize,
                    h: u16be(b, o + 8) as usize,
                    format: b[o + 0x17],
                    image: base + at(b, o),
                    palette: base + at(b, o + 4),
                    entries: u16be(b, o + 0x18) as usize,
                    palette_kind: b[o + 0x1A],
                }
            })
            .collect();
    }
    fn read_meshes(&mut self, base: usize) -> Res<()> {
        let b = &self.data;
        let (count, table) = (at(b, base + 12), at(b, base + 16));
        for i in 0..count {
            let o = base + at(b, base + table + 8 * i);
            let name = at(b, base + table + 8 * i + 4);
            let [pos, _, tex, light, draw] = [0, 4, 8, 12, 16].map(|k| at(b, o + k));
            let array = |h: usize| -> Vec<Vec<f64>> {
                let (from, n) = (at(b, h), u16be(b, h + 4) as usize);
                if from == 0 { vec![] } else { numbers(b, o + from, n, b[h + 7] as usize, b[h + 6]) }
            };
            let points = array(o + pos);
            let skinned = b[o + pos + 7] == 6;
            let mut mesh = Mesh {
                name: if name != 0 { text(b, base + name) } else { format!("mesh{i}") },
                skinned,
                points: points.iter().map(|v| v3(v)).collect(),
                normals: vec![],
                uv: vec![],
                groups: vec![],
            };
            if skinned {
                mesh.normals = points.iter().map(|v| v3(&v[3..])).collect();
            } else if light != 0 {
                mesh.normals = array(o + light).iter().map(|v| v3(v)).collect();
            }
            mesh.uv = (0..b[o + 20] as usize).map(|t| array(o + tex + 16 * t).iter().map(|v| [v[0], v[1]]).collect()).collect();
            let (states, n) = (at(b, o + draw + 4), u16be(b, o + draw + 8) as usize);
            let (mut layers, mut fields, mut shader): (Vec<(u32, [u32; 3])>, _, _) = (vec![], 0, *b"    ");
            for j in 0..n {
                let s = o + states + 16 * j;
                let (kind, value, from, size) = (b[s], u32be(b, s + 4), at(b, s + 8), at(b, s + 12));
                match kind {
                    1 => {
                        let l = (value >> 13 & 7, [value & 0x1FFF, value >> 16 & 15, value >> 20 & 15]);
                        layers.retain(|x| x.0 != l.0);
                        layers.push(l);
                    }
                    3 => fields = value,
                    7 => shader = value.to_be_bytes(),
                    _ => {}
                }
                if size != 0 {
                    mesh.groups.push(Group { layers: layers.clone(), shader, faces: faces(&b[o + from..o + from + size], fields)? });
                }
            }
            self.meshes.push(mesh);
        }
        Ok(())
    }
    fn read_skin(&mut self, k: usize) {
        let b = &self.data;
        let (one, two, more) = (u16be(b, k) as usize, u16be(b, k + 2) as usize, u16be(b, k + 4) as usize);
        let z = if b[k + 6] >> 4 == 1 {
            6
        } else if b[k + 6] >> 4 == 4 {
            24
        } else {
            12
        };
        let [p1, p2, p3] = [8, 12, 16].map(|o| k + at(b, k + o));
        let points = self.meshes.iter().filter(|m| m.skinned).map(|m| m.points.len()).max().unwrap_or(0);
        let mut out = vec![vec![]; points];
        let mut add = |p: usize, bone: u16, w: u32| {
            if w > 0 && p < points {
                out[p].push((bone as usize, w));
            }
        };
        for i in 0..one {
            let o = p1 + 0x40 * i + 0x30;
            for j in 0..u16be(b, o + 10) as usize {
                add((at(b, o + 4) + b[o + 12] as usize) / z + j, u16be(b, o + 8), 256);
            }
        }
        for i in 0..two {
            let o = p2 + 0x74 * i + 0x60;
            for j in 0..u16be(b, o + 16) as usize {
                let (p, w) = ((at(b, o + 8) + b[o + 18] as usize) / z + j, k + at(b, o + 4) + 2 * j);
                add(p, u16be(b, o + 12), b[w] as u32);
                add(p, u16be(b, o + 14), b[w + 1] as u32);
            }
        }
        for i in 0..more {
            let o = p3 + 0x44 * i + 0x30;
            for j in 0..u16be(b, o + 18) as usize {
                add(at(b, o + 8) / z + u16be(b, k + at(b, o + 4) + 2 * j) as usize, u16be(b, o + 16), b[k + at(b, o + 12) + j] as u32);
            }
        }
        self.skin = out;
    }
    /// Adds so much of the other shapes to the points: how much moves comes from `clips::shapes`. For each shape the file has, of some points,
    /// how far they are from the first shape.
    pub fn reshape(&mut self, much: &[(usize, f64)]) -> Res<()> {
        let b = &self.data;
        let base = at(b, 24);
        for g in (0..u16be(b, base + 2) as usize).map(|g| base + at(b, base + 8) + 12 * g) {
            let (shapes, lists, size, first) = (u16be(b, g) as usize, u16be(b, g + 2) as usize, at(b, g + 4), at(b, g + 8));
            for l in (0..lists).map(|i| base + first + size * i) {
                let (count, mesh) = (at(b, l), b[l + 4] as usize);
                // kind 1 are places, three numbers of two bytes each
                if mesh >= self.meshes.len() || b[l + 5..l + 8] != [1, 3, 2] {
                    return fault("a shape of an unknown kind");
                }
                // runs of points: the first one and how many
                let mut points = vec![];
                let mut run = base + at(b, l + 8);
                while points.len() < count {
                    let (from, n) = (u16be(b, run) as usize, u16be(b, run + 2) as usize);
                    points.extend(from..from + n);
                    run += 4;
                }
                let places = at(b, 4) + at(b, at(b, 4) + at(b, at(b, 4) + 16) + 8 * mesh);
                let packed = b[places + at(b, places) + 6];
                for (shape, k) in much {
                    if *shape >= shapes || points.iter().any(|p| *p >= self.meshes[mesh].points.len()) {
                        return fault("a shape that is not there");
                    }
                    for (p, v) in points.iter().zip(numbers(b, base + at(b, l + 12 + 4 * shape), count, 3, packed)) {
                        self.meshes[mesh].points[*p] = add(self.meshes[mesh].points[*p], scale(v3(&v), *k));
                    }
                }
            }
        }
        Ok(())
    }
    pub fn joint(&self, track: u16) -> Option<usize> {
        self.bones.iter().position(|b| b.track == track)
    }
    /// The joint that carries this stiff mesh.
    pub fn owner(&self, mesh: usize) -> usize {
        self.bones.iter().position(|b| b.mesh as usize == mesh).unwrap_or(0)
    }
    /// The picture as rows of RGBA.
    pub fn picture(&self, i: usize) -> Res<Picture> {
        let t = &self.textures[i];
        Picture::decode(&self.data, t.w, t.h, t.format, t.image, (t.palette, t.entries, t.palette_kind))
    }
}

fn faces(d: &[u8], fields: u32) -> Res<Vec<[Corner; 3]>> {
    let mut out = vec![];
    let mut o = 0;
    while o + 3 <= d.len() && d[o] != 0 {
        let (op, n) = (d[o] & 0xF8, u16be(d, o + 1) as usize);
        o += 3;
        let mut c = Vec::with_capacity(n);
        for _ in 0..n {
            let mut v = Corner { p: 0, n: None, t: None };
            for k in 0..12 {
                let x = match fields >> (2 + 2 * k) & 3 {
                    0 => continue,
                    1 => return fault("a mesh with numbers inside the draw list"),
                    2 => {
                        o += 1;
                        d[o - 1] as u16
                    }
                    _ => {
                        o += 2;
                        u16be(d, o - 2)
                    }
                };
                match k {
                    0 => v.p = x,
                    1 => v.n = Some(x),
                    4 => v.t = Some(x),
                    _ => {}
                }
            }
            c.push(v);
        }
        match op {
            0x90 => out.extend(c.as_chunks::<3>().0.iter().map(|t| [t[0], t[1], t[2]])),
            0x98 => out.extend((0..n.saturating_sub(2)).map(|j| if j % 2 == 0 { [c[j], c[j + 1], c[j + 2]] } else { [c[j + 1], c[j], c[j + 2]] })),
            0xA0 => out.extend((0..n.saturating_sub(2)).map(|j| [c[0], c[j + 1], c[j + 2]])),
            0x80 => c.as_chunks::<4>().0.iter().for_each(|q| out.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]])),
            _ => return fault(format!("draw command {op:02x}")),
        }
    }
    Ok(out)
}

/// A picture as RGBA, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

fn rgb565(v: u16) -> [u16; 3] {
    let (r, g, b) = (v >> 11, v >> 5 & 63, v & 31);
    [r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2]
}
fn rgb5a3(v: u16) -> [u8; 4] {
    if v & 0x8000 != 0 {
        let e = |x: u16| ((x & 31) << 3 | (x & 31) >> 2) as u8;
        return [e(v >> 10), e(v >> 5), e(v), 255];
    }
    let a = v >> 12 & 7;
    [(v >> 8 & 15) as u8 * 17, (v >> 4 & 15) as u8 * 17, (v & 15) as u8 * 17, (a << 5 | a << 2 | a >> 1) as u8]
}

impl Picture {
    pub fn new(w: usize, h: usize) -> Picture {
        Picture { w, h, px: vec![[0; 4]; w * h] }
    }
    fn put(&mut self, x: usize, y: usize, c: [u8; 4]) {
        if x < self.w && y < self.h {
            self.px[y * self.w + x] = c;
        }
    }
    /// CMPR: blocks of 4 x 4 with two colours and two mixed ones, four blocks to a tile.
    pub fn cmpr(d: &[u8], w: usize, h: usize) -> Res<Picture> {
        Picture::decode(d, w, h, 14, 0, (0, 0, 0))
    }
    pub(crate) fn decode(b: &[u8], w: usize, h: usize, format: u8, mut o: usize, palette: (usize, usize, u8)) -> Res<Picture> {
        let mut p = Picture::new(w, h);
        match format {
            14 => {
                for (ty, tx) in tiles(w, h, 8, 8) {
                    for (by, bx) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
                        let (c0, c1, bits) = (u16be(b, o), u16be(b, o + 2), u32be(b, o + 4));
                        o += 8;
                        let (a, z) = (rgb565(c0), rgb565(c1));
                        let mix = |f: &dyn Fn(u16, u16) -> u16, alpha: u8| [f(a[0], z[0]) as u8, f(a[1], z[1]) as u8, f(a[2], z[2]) as u8, alpha];
                        let (first, last) = (mix(&|p, _| p, 255), mix(&|_, q| q, 255));
                        let pal = if c0 > c1 {
                            [first, last, mix(&|p, q| (2 * p + q) / 3, 255), mix(&|p, q| (p + 2 * q) / 3, 255)]
                        } else {
                            [first, last, mix(&|p, q| (p + q) / 2, 255), mix(&|p, q| (p + q) / 2, 0)]
                        };
                        for i in 0..16 {
                            p.put(tx + bx + i % 4, ty + by + i / 4, pal[(bits >> (30 - 2 * i) & 3) as usize]);
                        }
                    }
                }
            }
            5 => {
                for (ty, tx) in tiles(w, h, 4, 4) {
                    for i in 0..16 {
                        p.put(tx + i % 4, ty + i / 4, rgb5a3(u16be(b, o)));
                        o += 2;
                    }
                }
            }
            8 | 9 => {
                let (from, n, kind) = palette;
                let one = |v: u16| {
                    if kind == 2 {
                        rgb5a3(v)
                    } else {
                        let c = rgb565(v);
                        [c[0] as u8, c[1] as u8, c[2] as u8, 255]
                    }
                };
                let pal: Vec<[u8; 4]> = (0..n).map(|i| one(u16be(b, from + 2 * i))).collect();
                // 8: two dots in a byte
                let (high, dots) = if format == 8 { (8, 2) } else { (4, 1) };
                for (ty, tx) in tiles(w, h, 8, high) {
                    for i in 0..8 * high {
                        let v = b[o + i / dots] as usize;
                        let v = if dots == 1 { v } else { v >> (4 * (1 - i % 2)) & 15 };
                        p.put(tx + i % 8, ty + i / 8, *pal.get(v).unwrap_or(&[0; 4]));
                    }
                    o += 32;
                }
            }
            _ => return fault(format!("picture format {format}")),
        }
        Ok(p)
    }
}
fn tiles(w: usize, h: usize, tw: usize, th: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..h).step_by(th).flat_map(move |y| (0..w).step_by(tw).map(move |x| (y, x)))
}
