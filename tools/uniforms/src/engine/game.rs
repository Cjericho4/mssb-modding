//! The user's disc and everything the app asks about it.
use super::art::Image;
use super::body::Body;
use super::flat::Flat;
use super::plan::Sheet;
use super::read::{Tex, read};
use super::shirt::{self, Actor, stock};
use super::spec::{ROWS, Row};
use super::{Design, Result, TouchUp, bad, body, export, look, shot, touch};
use mssb_clone_core::{api::friendly_preflight, binary::Dol, disc, texture::Gpc};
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

/// A touch-up of a picture that other characters have too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shared {
    pub id: usize,
    pub texture: usize,
    pub far: bool,
    /// Where it is on the body, in plain words.
    pub part: String,
    /// Characters that show the same picture but do not have this touch-up.
    pub others: Vec<usize>,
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
    names: OnceLock<touch::Names>,
    tagged: OnceLock<HashMap<String, usize>>,
}

const MIRRORED: &str = "The game mirrors this chest, so the logo shows one half and its mirror image. Letters do not work here.";
const LEFT_OFF: &str = "The game mirrors this chest. The logo is one-sided, so it is left off.";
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
            names: OnceLock::new(),
            tagged: OnceLock::new(),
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
        let load = |far: usize| read(self.disc.load_subfile(&self.dol, id * 19 + far)?, id);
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
    /// Do the slow part for one character ahead of time.
    pub fn warm(&self, id: usize) -> Result<()> {
        let (_, bold, keep) = Self::key(id, &Design::default())?;
        self.prepared((id, bold, keep)).map(drop)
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
    /// The character in this design. Without art, logo, starter and cloth only the touch-ups count.
    pub fn paint(&self, id: usize, d: &Design) -> Result<Painted> {
        self.painted(id, d, false)
    }
    /// The same, only for the near model: enough for `thumbnail`, and quicker.
    pub fn paint_near(&self, id: usize, d: &Design) -> Result<Painted> {
        self.painted(id, d, true)
    }
    fn painted(&self, id: usize, d: &Design, near: bool) -> Result<Painted> {
        check(id)?;
        let mut p = if d.no_uniform() {
            Painted {
                pictures: vec![],
                notes: vec![],
            }
        } else {
            let (_, bold, keep) = Self::key(id, d)?;
            self.paint_flat(id, &*self.flat(d)?, bold, keep, d.mirrored_logo, near)?
        };
        if let Some(o) = d.own.get(&id) {
            touch::apply(&*self.actor(id)?, &o.touch_ups, &mut p.pictures)?;
        }
        if near {
            p.pictures.retain(|p| !p.far);
        }
        Ok(p)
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
        near: bool,
    ) -> Result<Painted> {
        let p = self.prepared((id, bold, keep))?;
        let a = self.actor(id)?;
        let logo = p.logo(flat, mirrored);
        let mut done: Vec<Option<Vec<u8>>> = vec![None; p.sheets.len()];
        let mut pictures = Vec::new();
        for u in p.uses.iter().filter(|u| !(near && u.far)) {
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
    /// (file name, bytes) to save for the artist: one PSD, and the same as PNG. They hold game pictures.
    pub fn touch_up_files(&self, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>> {
        check(id)?;
        touch::files(self, id, d)
    }
    /// Read a painted PSD or PNG back. `d` is the design it was painted on: only what the artist changed is kept. The result replaces the
    /// character's earlier touch-ups.
    pub fn read_touch_up(
        &self,
        id: usize,
        d: &Design,
        name: &str,
        bytes: &[u8],
    ) -> Result<Vec<TouchUp>> {
        let _ = name;
        check(id)?;
        touch::read(self, id, d, bytes)
    }
    /// (near picture, far picture that is the same or a smaller copy), by the rule of Clone Maker and League Desk.
    pub(super) fn far_copies(&self, id: usize) -> Result<Vec<(usize, usize)>> {
        let near = Gpc::new(self.disc.effective_body(&self.dol, id)?)?;
        let far = Gpc::new(self.disc.load_subfile(&self.dol, id * 19 + 1)?)?;
        let plan = mssb_clone_core::custom_textures::Painted::plan(&near, &far)?;
        Ok(plan.into_iter().map(|(far, near, _)| (near, far)).collect())
    }
    /// A finished picture that the artist already has, named as Rio names it (tex1_..._14.png). The answer has one entry for each character
    /// that uses it; `paint` puts it on every near and far picture with that name. Empty: no character has this name, or it is a smaller copy
    /// (_mip1). A name from a tagged league pack is an error that says so.
    pub fn read_named(
        &self,
        d: &Design,
        name: &str,
        bytes: &[u8],
    ) -> Result<Vec<(usize, TouchUp)>> {
        let _ = d;
        let names = self.names()?;
        touch::read_named(self, names, name, bytes)
    }
    pub(super) fn names(&self) -> Result<&touch::Names> {
        if self.names.get().is_none() {
            let n = touch::names(self)?;
            let _ = self.names.set(n);
        }
        self.names
            .get()
            .ok_or_else(|| bad("The engine stopped after an error. Please start the app again."))
    }
    /// Touch-ups that would also show on other characters in a plain Rio pack, because the game gives them the same picture. Empty: a plain
    /// pack looks exactly like the wall. Otherwise offer `share` (everybody who has the picture) or `rio_pack_apart` (only this one).
    pub fn shared_touch_ups(&self, d: &Design) -> Result<Vec<Shared>> {
        touch::shared(self, d)
    }
    /// The same touch-up for every other character that has this picture, to be added to their own touch-ups.
    pub fn share(&self, id: usize, t: &TouchUp) -> Result<Vec<(usize, TouchUp)>> {
        check(id)?;
        touch::share(self, id, t)
    }
    /// Like `rio_pack`, but every character is on its own. The pack also holds `CHARACTER_CODE` as a text file; it is needed in Rio.
    pub fn rio_pack_apart(&self, d: &Design, out: &Path) -> Result<Report> {
        export::rio_pack_apart(self, d, out)
    }
    /// The character of a name that one of the known player tag codes makes. Slow the first time, so only asked for unknown names.
    pub(super) fn tagged(&self, name: &str) -> Result<Option<usize>> {
        if self.tagged.get().is_none() {
            let all = export::everyone(|id| {
                let mut v = vec![];
                for far in 0..2 {
                    v.extend(super::read::tagged_names(
                        self.disc.load_subfile(&self.dol, id * 19 + far)?,
                    )?);
                }
                Ok(v)
            })?;
            let map = all
                .into_iter()
                .enumerate()
                .flat_map(|(id, v)| v.into_iter().map(move |n| (n, id)))
                .collect();
            let _ = self.tagged.set(map);
        }
        Ok(self.tagged.get().and_then(|m| m.get(name).copied()))
    }
    /// Write a texture pack for Project Rio 2.3.0 into a new folder. Every character has one look.
    pub fn rio_pack(&self, d: &Design, out: &Path) -> Result<Report> {
        export::rio_pack(self, d, out)
    }
    /// Write pictures for League Desk into a new folder, one folder for each character.
    pub fn league_pictures(&self, d: &Design, out: &Path, overlay: bool) -> Result<Report> {
        export::league(self, d, out, overlay)
    }
    fn key(id: usize, d: &Design) -> Result<Key> {
        let bold =
            look::has_bold(id) && d.own.get(&id).and_then(|o| o.look.as_deref()) == Some("bold");
        Ok((id, bold, d.keep_one_part && check(id)?.own.is_some()))
    }
    /// The near pictures' paint alone, without anything from the game.
    pub(super) fn overlays(&self, id: usize, d: &Design) -> Result<Vec<Picture>> {
        let a = self.actor(id)?;
        let mut out: Vec<Picture> = vec![];
        if !d.no_uniform() {
            let (flat, p) = (self.flat(d)?, self.prepared(Self::key(id, d)?)?);
            let logo = p.logo(&flat, d.mirrored_logo);
            for u in p.uses.iter().filter(|u| !u.far) {
                let s = &p.sheets[u.sheet];
                let rgba = export::overlay(s, &flat, logo);
                out.push(Picture {
                    texture: u.texture,
                    far: false,
                    name: u.name.clone(),
                    width: s.w as u32,
                    height: s.h as u32,
                    rgba,
                });
            }
        }
        for t in d
            .own
            .get(&id)
            .map(|o| o.touch_ups.as_slice())
            .unwrap_or_default()
        {
            let Some(tex) = a.model(t.far).pic(t.texture) else {
                continue;
            };
            let art = Image::read(&t.png)?;
            for o in a.near.pics.iter().filter(|o| o.name == tex.name) {
                if let Some(p) = out.iter_mut().find(|p| p.texture == o.index) {
                    let art = art.to(p.width as usize, p.height as usize);
                    touch::cover_with(&mut p.rgba, &art.px, true);
                } else {
                    out.push(Picture {
                        texture: o.index,
                        far: false,
                        name: o.name.clone(),
                        width: art.w as u32,
                        height: art.h as u32,
                        rgba: art.px.clone(),
                    });
                }
            }
        }
        Ok(out)
    }
}

impl Prepared {
    fn logo(&self, flat: &Flat, mirrored: bool) -> bool {
        flat.has_logo
            && (self.mark == Mark::Always
                || self.mark == Mark::Even && (mirrored || flat.even_logo))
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
    let mut sheets = if special {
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
    // these lists stay in memory for all 54 characters
    for s in &mut sheets {
        s.bleed.shrink_to_fit();
        for l in &mut s.layers {
            l.spots.shrink_to_fit();
            l.marks.shrink_to_fit();
            l.runs.shrink_to_fit();
        }
    }
    Prepared { sheets, uses, mark }
}
