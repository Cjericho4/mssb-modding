//! The user's disc and everything the app asks about it.
use super::{Design, Result, TouchUp, bad};
use serde::Serialize;
use std::path::{Path, PathBuf};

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

pub struct Game;

const LATER: &str = "Not built yet";
impl Game {
    /// Open a clean USA game: an .iso or a folder extracted by Dolphin. `cache` is a folder of the app; it is made if needed.
    pub fn open(path: &Path, cache: &Path) -> Result<Self> {
        let _ = (path, cache);
        Err(bad(LATER))
    }
    /// Delete what the engine prepared in this cache folder, and nothing else.
    pub fn clear_cache(cache: &Path) -> Result<()> {
        let _ = cache;
        Err(bad(LATER))
    }
    pub fn characters(&self) -> Vec<CharacterInfo> {
        Vec::new()
    }
    pub fn model(&self, id: usize, far: bool) -> Result<Mesh> {
        let _ = (id, far);
        Err(bad(LATER))
    }
    /// Every original picture, near and far.
    pub fn stock(&self, id: usize) -> Result<Vec<Picture>> {
        let _ = id;
        Err(bad(LATER))
    }
    pub fn paint(&self, id: usize, d: &Design) -> Result<Painted> {
        let _ = (id, d);
        Err(bad(LATER))
    }
    /// The near model, upright and centered: RGBA, `size` high and `size * 3 / 4` wide, transparent background, one scale for front and back.
    /// `p`: painted pictures; an empty slice shows the original.
    pub fn thumbnail(&self, id: usize, p: &[Picture], back: bool, size: u32) -> Result<Vec<u8>> {
        let _ = (id, p, back, size);
        Err(bad(LATER))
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
