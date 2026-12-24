//! What the window asks a game. The real engine answers, or an invented game for trying the window without a disc.
use crate::engine::{
    self, Art, CharacterInfo, Design, Game, Mesh, Painted, Picture, Report, Result, Shared,
    Starter, TouchUp,
};
use std::path::Path;

pub trait Source: Send + Sync {
    fn characters(&self) -> Vec<CharacterInfo>;
    fn model(&self, id: usize, far: bool) -> Result<Mesh>;
    fn stock(&self, id: usize) -> Result<Vec<Picture>>;
    fn paint(&self, id: usize, d: &Design) -> Result<Painted>;
    /// Do the slow part for one character ahead of time.
    fn warm(&self, _id: usize) -> Result<()> {
        Ok(())
    }
    /// Only what the near model needs, for the wall.
    fn paint_near(&self, id: usize, d: &Design) -> Result<Painted> {
        self.paint(id, d)
    }
    fn thumbnail(&self, id: usize, p: &[Picture], back: bool, size: u32) -> Result<Vec<u8>>;
    fn touch_up_files(&self, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>>;
    fn read_touch_up(
        &self,
        id: usize,
        d: &Design,
        name: &str,
        bytes: &[u8],
    ) -> Result<Vec<TouchUp>>;
    /// Every character and picture that has this Rio name. Empty: nobody has it.
    fn read_named(&self, d: &Design, name: &str, bytes: &[u8]) -> Result<Vec<(usize, TouchUp)>>;
    fn rio_pack(&self, d: &Design, out: &Path) -> Result<Report>;
    fn league_pictures(&self, d: &Design, out: &Path, overlay: bool) -> Result<Report>;
    /// Touch-ups that a plain pack would also show on others. See PLAN.md, "Shared pictures".
    fn shared_touch_ups(&self, d: &Design) -> Result<Vec<Shared>>;
    fn share(&self, id: usize, t: &TouchUp) -> Result<Vec<(usize, TouchUp)>>;
    fn rio_pack_apart(&self, d: &Design, out: &Path) -> Result<Report>;
    fn read_art(&self, name: &str, bytes: Vec<u8>) -> Result<Art> {
        Art::read(name, bytes)
    }
    fn picture(&self, art: &Art) -> Result<(u32, u32, Vec<u8>)> {
        art.picture()
    }
    fn starters(&self) -> Vec<Starter> {
        engine::starters()
    }
    fn advice(&self, d: &Design) -> Result<Vec<String>> {
        engine::advice(d)
    }
    fn flat(&self, d: &Design) -> Result<(u32, u32, Vec<u8>)> {
        engine::flat(d)
    }
    fn template(&self, d: Option<&Design>, psd: bool) -> Result<Vec<u8>> {
        engine::template(d, psd)
    }
}

impl Source for Game {
    fn characters(&self) -> Vec<CharacterInfo> {
        Game::characters(self)
    }
    fn model(&self, id: usize, far: bool) -> Result<Mesh> {
        Game::model(self, id, far)
    }
    fn stock(&self, id: usize) -> Result<Vec<Picture>> {
        Game::stock(self, id)
    }
    fn paint(&self, id: usize, d: &Design) -> Result<Painted> {
        Game::paint(self, id, d)
    }
    fn warm(&self, id: usize) -> Result<()> {
        Game::warm(self, id)
    }
    fn paint_near(&self, id: usize, d: &Design) -> Result<Painted> {
        Game::paint_near(self, id, d)
    }
    fn thumbnail(&self, id: usize, p: &[Picture], back: bool, size: u32) -> Result<Vec<u8>> {
        Game::thumbnail(self, id, p, back, size)
    }
    fn touch_up_files(&self, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>> {
        Game::touch_up_files(self, id, d)
    }
    fn read_touch_up(
        &self,
        id: usize,
        d: &Design,
        name: &str,
        bytes: &[u8],
    ) -> Result<Vec<TouchUp>> {
        Game::read_touch_up(self, id, d, name, bytes)
    }
    fn read_named(&self, d: &Design, name: &str, bytes: &[u8]) -> Result<Vec<(usize, TouchUp)>> {
        Game::read_named(self, d, name, bytes)
    }
    fn rio_pack(&self, d: &Design, out: &Path) -> Result<Report> {
        Game::rio_pack(self, d, out)
    }
    fn shared_touch_ups(&self, d: &Design) -> Result<Vec<Shared>> {
        Game::shared_touch_ups(self, d)
    }
    fn share(&self, id: usize, t: &TouchUp) -> Result<Vec<(usize, TouchUp)>> {
        Game::share(self, id, t)
    }
    fn rio_pack_apart(&self, d: &Design, out: &Path) -> Result<Report> {
        Game::rio_pack_apart(self, d, out)
    }
    fn league_pictures(&self, d: &Design, out: &Path, overlay: bool) -> Result<Report> {
        Game::league_pictures(self, d, out, overlay)
    }
}
