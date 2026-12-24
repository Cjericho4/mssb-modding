//! The user's disc and everything the app asks about it.
use super::body::Body;
use super::flat::Flat;
use super::plan::Sheet;
use super::read::{Tex, read};
use super::shirt::{self, Actor, stock};
use super::spec::{ROWS, Row};
use super::{Design, Result, TouchUp, bad, body, look, shot};
use mssb_clone_core::{api::friendly_preflight, binary::Dol, disc};
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// One look a character can wear, for example "mild" and "bold".
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LookChoice {
    pub id: String,
    pub label: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterInfo {
    pub id: usize,
    pub name: String,
    pub family: String,
    /// What to expect, in plain words: mirrored back, repeated shell plates and so on.
    pub notes: Vec<String>,
    /// Empty when there is nothing to choose. The first one is the default.
    pub looks: Vec<LookChoice>,
    /// The part a color variant keeps in its original color, such as "cap spots".
    pub own_part: Option<String>,
}
/// Unindexed triangles with one picture. Y up, facing +Z, units of the game, V runs down (three.js: flipY = false).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    /// Three numbers for each corner.
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    /// Two numbers for each corner.
    pub uvs: Vec<f32>,
    /// `Picture::texture`. None: a plain piece in `color`.
    pub texture: Option<usize>,
    pub color: [u8; 3],
    /// Across and down: 0 clamp, 1 repeat, 2 mirror.
    pub wrap: [u8; 2],
    /// The picture has holes: use an alpha test at one half.
    pub see_through: bool,
}
pub type Mesh = Vec<Part>;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub texture: usize,
    pub far: bool,
    /// The file name Rio asks for.
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
/// Only the pictures that differ from the game. Show the stock picture for the others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Painted {
    pub pictures: Vec<Picture>,
    /// About this design on this character, in plain words.
    pub notes: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub folder: PathBuf,
    pub files: usize,
    pub characters: usize,
    pub notes: Vec<String>,
}

/// The pictures of one character in one look, ready to take any design.
struct Prepared {
    sheets: Vec<Sheet>,
    /// Which sheet each picture of the game shows.
    uses: Vec<Use>,
    /// May the chest mark be shown: only when it reads the same mirrored, or always.
    mark: Mark,
}
struct Use {
    texture: usize,
    far: bool,
    name: String,
    sheet: usize,
}
#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Never,
    Even,
    Always,
}
/// Character, bold look, original-color part kept.
type Key = (usize, bool, bool);

pub struct Game {
    disc: disc::Disc,
    dol: Dol,
    actors: [OnceLock<Arc<Actor>>; 54],
    ready: Mutex<HashMap<Key, Arc<OnceLock<Arc<Prepared>>>>>,
    flat: Mutex<Option<(u64, Arc<Flat>)>>,
}

const MIRRORED: &str = "The game mirrors this chest, so the logo shows one half and its mirror image. Letters do not work here.";
const LEFT_OFF: &str = "The game mirrors this chest. The logo is one-sided, so it is left off.";
const LATER: &str = "Not built yet";
fn check(id: usize) -> Result<&'static Row> {
    ROWS.get(id)
        .ok_or_else(|| bad("There are 54 characters, 0 to 53."))
}
impl Game {
    /// Open a clean USA game: an .iso or a folder extracted by Dolphin. `cache` is a folder of the app; it is made if needed.
    pub fn open(path: &Path, cache: &Path) -> Result<Self> {
        let _ = cache;
        let disc = if path.is_file() {
            disc::Disc::iso(path)?
        } else {
            disc::Disc::folder(path)?
        };
        let dol = Dol::new(disc.system("main.dol")?)?;
        let mut lines = Vec::new();
        if disc::preflight(&disc, &dol, &mut |s| lines.push(s.to_owned())).is_err() {
            return Err(bad(friendly_preflight(&lines)));
        }
        Ok(Self {
            disc,
            dol,
            actors: [const { OnceLock::new() }; 54],
            ready: Mutex::default(),
            flat: Mutex::default(),
        })
    }
    /// Delete what the engine prepared in this cache folder, and nothing else.
    pub fn clear_cache(cache: &Path) -> Result<()> {
        let _ = cache;
        Ok(())
    }
    pub(super) fn actor(&self, id: usize) -> Result<Arc<Actor>> {
        check(id)?;
        if let Some(a) = self.actors[id].get() {
            return Ok(a.clone());
        }
        let load = |far: usize| read(self.disc.load_subfile(&self.dol, id * 19 + far)?);
        let (near, far) = (load(0)?, load(1)?);
        let body = Body::new(&near);
        let a = Arc::new(Actor {
            height: body.height,
            near,
            far,
            body,
        });
        Ok(self.actors[id].get_or_init(|| a).clone())
    }
    fn prepared(&self, key: Key) -> Result<Arc<Prepared>> {
        let slot = self
            .ready
            .lock()
            .map_err(|_| bad("The engine stopped after an error. Please start the app again."))?
            .entry(key)
            .or_default()
            .clone();
        if let Some(p) = slot.get() {
            return Ok(p.clone());
        }
        let a = self.actor(key.0)?;
        Ok(slot.get_or_init(|| Arc::new(prepare(&a, key))).clone())
    }
    pub fn characters(&self) -> Vec<CharacterInfo> {
        super::people::all()
    }
    pub fn model(&self, id: usize, far: bool) -> Result<Mesh> {
        let a = self.actor(id)?;
        let m = a.model(far);
        let mut out: Mesh = Vec::new();
        let mut place: HashMap<(Option<usize>, [u8; 3]), usize> = HashMap::new();
        for (t, tri) in m.tri.iter().enumerate() {
            if shot::is_shadow(m, t) {
                continue;
            }
            let pic = m.tex[t].and_then(|i| m.pic(i));
            let color = if pic.is_some() { [255; 3] } else { m.color[t] };
            let i = *place
                .entry((pic.map(|p| p.index), color))
                .or_insert_with(|| {
                    out.push(Part {
                        positions: vec![],
                        normals: vec![],
                        uvs: vec![],
                        texture: pic.map(|p| p.index),
                        color,
                        wrap: pic.map_or([0; 2], |p| p.wrap),
                        see_through: pic
                            .is_some_and(|p| p.rgba.iter().skip(3).step_by(4).any(|&a| a < 128)),
                    });
                    out.len() - 1
                });
            for &v in tri {
                out[i].positions.extend(m.pos[v].map(|x| x as f32));
                out[i].normals.extend(m.nrm[v].map(|x| x as f32));
                out[i].uvs.extend(m.uv[v].map(|x| x as f32));
            }
        }
        Ok(out)
    }
    /// Every original picture, near and far.
    pub fn stock(&self, id: usize) -> Result<Vec<Picture>> {
        let a = self.actor(id)?;
        let one = |far: bool, t: &Tex| Picture {
            texture: t.index,
            far,
            name: t.name.clone(),
            width: t.w as u32,
            height: t.h as u32,
            rgba: t.rgba.clone(),
        };
        Ok(a.near
            .pics
            .iter()
            .map(|t| one(false, t))
            .chain(a.far.pics.iter().map(|t| one(true, t)))
            .collect())
    }
    pub fn paint(&self, id: usize, d: &Design) -> Result<Painted> {
        let row = check(id)?;
        let flat = self.flat(d)?;
        let bold =
            look::has_bold(id) && d.own.get(&id).and_then(|o| o.look.as_deref()) == Some("bold");
        self.paint_flat(
            id,
            &flat,
            bold,
            d.keep_one_part && row.own.is_some(),
            d.mirrored_logo,
        )
    }
    fn flat(&self, d: &Design) -> Result<Arc<Flat>> {
        let key = super::design::fingerprint(d);
        let mut slot = self
            .flat
            .lock()
            .map_err(|_| bad("The engine stopped after an error. Please start the app again."))?;
        if let Some((k, f)) = &*slot
            && *k == key
        {
            return Ok(f.clone());
        }
        let f = Arc::new(Flat::new(super::design::flat(d)?.2));
        *slot = Some((key, f.clone()));
        Ok(f)
    }
    /// `paint` with a finished template.
    pub(super) fn paint_flat(
        &self,
        id: usize,
        flat: &Flat,
        bold: bool,
        keep: bool,
        mirrored: bool,
    ) -> Result<Painted> {
        let p = self.prepared((id, bold, keep))?;
        let a = self.actor(id)?;
        let logo = flat.has_logo
            && (p.mark == Mark::Always || p.mark == Mark::Even && (mirrored || flat.even_logo));
        let mut done: Vec<Option<Vec<u8>>> = vec![None; p.sheets.len()];
        let mut pictures = Vec::new();
        for u in &p.uses {
            let s = &p.sheets[u.sheet];
            if done[u.sheet].is_none() {
                let t = a
                    .model(s.far)
                    .pic(s.texture)
                    .ok_or_else(|| bad("A prepared picture is missing."))?;
                let mut px = stock(t, s.w / t.w, look::has_look(id));
                s.paint(&mut px, flat, logo);
                done[u.sheet] = Some(px);
            }
            if let Some(rgba) = &done[u.sheet] {
                pictures.push(Picture {
                    texture: u.texture,
                    far: u.far,
                    name: u.name.clone(),
                    width: s.w as u32,
                    height: s.h as u32,
                    rgba: rgba.as_slice().to_vec(),
                });
            }
        }
        let mut notes = vec![];
        if flat.has_logo && !flat.even_logo && p.mark == Mark::Even {
            notes.push(if mirrored { MIRRORED } else { LEFT_OFF }.to_string());
        }
        if flat.has_logo && p.mark == Mark::Never {
            notes.push(
                "There is no free place for a logo on this character, so it is left off.".into(),
            );
        }
        Ok(Painted { pictures, notes })
    }
    /// The near model, upright and centered: RGBA, `size` high and `size * 3 / 4` wide, transparent background, one scale for front and back.
    /// `p`: painted pictures; an empty slice shows the original.
    pub fn thumbnail(&self, id: usize, p: &[Picture], back: bool, size: u32) -> Result<Vec<u8>> {
        let a = self.actor(id)?;
        if !(16..=2048).contains(&size) {
            return Err(bad("A small picture is 16 to 2048 pixels high."));
        }
        let find = |i: usize| {
            p.iter()
                .find(|p| p.texture == i && !p.far)
                .map(|p| (p.width as usize, p.height as usize, p.rgba.as_slice()))
        };
        Ok(shot::shot(&a.near, find, back, size as usize).2)
    }
    /// (file name, bytes) to save for the artist.
    pub fn touch_up_files(&self, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>> {
        let _ = (id, d);
        Err(bad(LATER))
    }
    /// Read one painted file back. `d` is the design it was painted on: only what the artist changed is kept.
    pub fn read_touch_up(
        &self,
        id: usize,
        d: &Design,
        name: &str,
        bytes: &[u8],
    ) -> Result<Vec<TouchUp>> {
        let _ = (id, d, name, bytes);
        Err(bad(LATER))
    }
    pub fn rio_pack(&self, d: &Design, out: &Path) -> Result<Report> {
        let _ = (d, out);
        Err(bad(LATER))
    }
    pub fn league_pictures(&self, d: &Design, out: &Path, overlay: bool) -> Result<Report> {
        let _ = (d, out, overlay);
        Err(bad(LATER))
    }
}

fn prepare(a: &Actor, (id, bold, keep): Key) -> Prepared {
    let row = if keep {
        ROWS[id].keeping()
    } else {
        ROWS[id].clone()
    };
    let special = look::has_look(id);
    let shirt = if !special || look::is_shell(id) {
        shirt::sheets(a, &row)
    } else {
        vec![]
    };
    let sheets = if special {
        look::sheets(a, id, bold, shirt)
    } else {
        shirt
    };
    let mark = match row.front.as_str() {
        _ if !row.carries || row.nologo || special && !look::is_shell(id) => Mark::Never,
        "clean" => Mark::Always,
        "mirror" => Mark::Even,
        _ => Mark::Never,
    };
    // pictures with the same bytes in the game have one file name, so they must get one picture: the one that covers most of the body
    let area = |far: bool, i: usize| -> f64 {
        let m = a.model(far);
        m.tri
            .iter()
            .zip(&m.tex)
            .filter(|(_, t)| **t == Some(i))
            .map(|(t, _)| body::area(t.map(|v| m.pos[v])))
            .sum()
    };
    let own = |far: bool, i: usize| {
        sheets
            .iter()
            .position(|s| s.texture == i && s.far == far)
            .or_else(|| {
                (far && a.shared(i))
                    .then(|| sheets.iter().position(|s| s.texture == i && !s.far))?
            })
    };
    let all: Vec<(bool, &Tex)> = a
        .near
        .pics
        .iter()
        .map(|t| (false, t))
        .chain(a.far.pics.iter().map(|t| (true, t)))
        .collect();
    let mut uses = Vec::new();
    for &(far, t) in &all {
        let best = all
            .iter()
            .filter(|(_, o)| o.name == t.name)
            .filter_map(|&(f, o)| Some((!f, area(f, o.index), own(f, o.index)?)))
            .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let sheet = best.map(|b| b.2).or_else(|| own(far, t.index));
        if let Some(sheet) = sheet {
            uses.push(Use {
                texture: t.index,
                far,
                name: t.name.clone(),
                sheet,
            });
        }
    }
    Prepared { sheets, uses, mark }
}
