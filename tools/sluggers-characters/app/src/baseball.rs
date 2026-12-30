//! Mario Superstar Baseball: the player's own disc image. Only read.
use crate::bytes::*;
use crate::fail::*;
use crate::image::{self, Image, Kind};
use crate::lzss;
use std::path::{Path, PathBuf};

pub const ZZZZ_SIZE: u32 = 450041856;
const DOL_SHA: &str = "c74e391a4c1c1d3a0781e995befd8060da489477b8291c46d990a66d6c295812";
const REL_SHA: &str = "de943d4ba0cafda88d40d16ce8d27c1f11c5555dd5d0d52c880dfa38c3c7f52b";
const ZZZZ_SHA: &str = "b80d9dd9c432e5e703cc71a36a1f5771086d4a954d526f55d14d226146c6355b";
const AAAA_SHA: &str = "bb6d63ca59149df4bbc2ac6d7a5c80318a518e93b246b984bebf4457e93cd009";

/// Where the program has the entry of Mario Stadium in the day.
pub const PARK: u32 = 0x800EFBE8;
/// ... and that of its sounds.
pub const STADIUM_SOUNDS: u32 = 0x800EF508 + 16 * 39;
/// The entry of its props is in a packed part of the program. They stay at their place.
pub const PROPS: Entry = [0x40B, 0x40022EF0, 0x07684800, 0x16B18];
/// What all minigames share, and which of its parts has the pictures of their effects.
const MINIGAMES: (Entry, usize) = ([0x40B, 0x400B2D00, 0x08EB5800, 0x6A948], 89);

/// Where a file is: how it is packed, its size, place and packed size.
pub type Entry = [u32; 4];

pub struct Disc {
    pub path: PathBuf,
    image: Image,
    zzzz: u64,
    aaaa: (u64, u32),
    pub dol: Vec<u8>,
    /// The program part of a match.
    pub rel: Vec<u8>,
}
fn changed() -> Fail {
    Fail::Input("This copy of Mario Superstar Baseball was changed, or it is another version. A clean copy of the USA disc is needed.".into())
}
pub(crate) fn cut() -> Fail {
    Fail::Input("This disc image of Mario Superstar Baseball is cut off or damaged.".into())
}

/// A first look at a file: is it this game? True if DolphinTool is needed to open it.
pub fn look(path: &Path) -> Res<bool> {
    if !path.is_file() {
        return input(format!("Mario Superstar Baseball: there is no file {}.", path.display()));
    }
    let (id, tool) = match image::kind(path)? {
        Kind::Wii(_) | Kind::Rvz { wii: true, .. } => {
            return input("This is a Wii disc. Here the disc image of Mario Superstar Baseball (GameCube) is needed. Mario Super Sluggers belongs in the other place.");
        }
        Kind::GameCube(id) => (id, false),
        Kind::Rvz { id, readable, .. } => (id, !readable),
        Kind::Other(_) => return Ok(true),
        Kind::Unknown => return input("This file is not a GameCube disc image."),
    };
    if id != "GYQE01" {
        return input(format!("This is another game ({id}). Needed: Mario Superstar Baseball, USA (GYQE01)."));
    }
    Ok(tool)
}

impl Disc {
    /// An image that this program can read itself. Only a clean USA copy is accepted. Every refusal says why.
    pub fn open(path: &Path) -> Res<Disc> {
        if look(path)? {
            return Err(crate::dolphin::missing(path));
        }
        let image = if matches!(image::kind(path)?, Kind::Rvz { .. }) { Image::rvz(path, "GYQE01", None)? } else { Image::plain(path)? };
        Disc::from(path, image)
    }
    /// `path` is the person's file, `image` what it holds.
    pub fn from(path: &Path, image: Image) -> Res<Disc> {
        if image.read(0, 6)? != b"GYQE01" {
            return Err(changed());
        }
        let (dol, files) = image.find(false, &["ZZZZ.dat", "aaaa.dat"]).map_err(|_| cut())?;
        if sha(&dol) != DOL_SHA {
            return Err(changed());
        }
        let [Some((zzzz, ZZZZ_SIZE)), Some(aaaa)] = files[..] else { return Err(changed()) };
        let mut d = Disc { path: path.into(), image, zzzz, aaaa, dol, rel: vec![] };
        let e = d.words(0x800E8AB8);
        d.rel = d.unpack(d.aaaa.0, e)?;
        if sha(&d.rel) != REL_SHA { Err(changed()) } else { Ok(d) }
    }
    /// Reads the whole archives: a mod may change them without touching the program.
    pub fn verify(&self) -> Res<()> {
        for (from, size, want) in [(self.zzzz, ZZZZ_SIZE, ZZZZ_SHA), (self.aaaa.0, self.aaaa.1, AAAA_SHA)] {
            if self.image.sha(from, size as u64).map_err(|_| cut())? != want {
                return Err(changed());
            }
        }
        Ok(())
    }
    pub fn place(&self, address: u32) -> usize {
        (0..18)
            .find_map(|i| {
                let (o, a, n) = (u32be(&self.dol, i * 4), u32be(&self.dol, 0x48 + i * 4), u32be(&self.dol, 0x90 + i * 4));
                (address >= a && address < a + n).then(|| (o + address - a) as usize)
            })
            .expect("an address of the game's program")
    }
    pub fn words(&self, address: u32) -> Entry {
        let o = self.place(address);
        [0, 4, 8, 12].map(|k| u32be(&self.dol, o + k))
    }
    /// File `t` of a stock character: 0 near body, 1 far body, 2 to 18 animations.
    pub fn entry(&self, c: usize, t: usize) -> Entry {
        self.words(0x800F1D78 + (c * 19 + t) as u32 * 16)
    }
    pub fn hand_entry(&self, c: usize, k: usize) -> Entry {
        self.words(0x800F5D98 + (c * 6 + k) as u32 * 16)
    }
    /// Sizes of the sound files of the 32 stock character families.
    pub fn voice_sizes(&self) -> Vec<usize> {
        (5..37).map(|i| (self.words(0x800EF508 + 16 * i)[1] & 0xFFFFFFF) as usize).collect()
    }
    /// The sound file of the menus: voices of the team screen, and more.
    pub fn menu_sounds(&self) -> Res<Vec<u8>> {
        self.file(self.words(0x800EF508 + 16 * 37))
    }
    /// The sound file of Mario Stadium.
    pub fn stadium_sounds(&self) -> Res<Vec<u8>> {
        self.file(self.words(STADIUM_SOUNDS))
    }
    fn unpack(&self, base: u64, e: Entry) -> Res<Vec<u8>> {
        let b = self.image.read(base + e[2] as u64, align(e[3] as usize, 4)).map_err(|_| cut())?;
        let size = (e[1] & 0xFFFFFFF) as usize;
        if e[1] >> 28 != 4 {
            return Ok(b[..size].to_vec());
        }
        lzss::unpack(&b, size, e[0]).ok_or_else(cut)
    }
    pub fn file(&self, e: Entry) -> Res<Vec<u8>> {
        self.unpack(self.zzzz, e)
    }
    /// The file of Mario Stadium in the day.
    pub fn park(&self) -> Res<Vec<u8>> {
        self.file(self.words(PARK))
    }
    /// The things that move in Mario Stadium: sea, boat, palm trees, scoreboard.
    pub fn props(&self) -> Res<Vec<u8>> {
        self.file(PROPS)
    }
    /// The pictures of the effects in the minigames.
    pub fn effects(&self) -> Res<Vec<u8>> {
        let d = self.file(MINIGAMES.0)?;
        Ok(d.get(at(&d, 4 * MINIGAMES.1)..).ok_or_else(cut)?.to_vec())
    }
    /// All flights of the camera in a match.
    pub fn cameras(&self) -> Res<Vec<u8>> {
        self.file([0x40B, 0x40073538, 0x18AC7000, 0x27344])
    }
    /// The game's row of numbers for a stock character.
    pub fn stats(&self, c: usize) -> Res<Vec<u8>> {
        self.image.read(self.zzzz + 0x06CF8800 + c as u64 * 0xA0, 0xA0).map_err(|_| cut())
    }
    /// Chemistry of a stock character with all 54.
    pub fn chemistry(&self, c: usize) -> Res<Vec<u8>> {
        Ok(self.stats(c)?[0x3B..0x3B + 54].to_vec())
    }
    /// The picture file of the menus, with the names of the stock characters.
    pub fn menu(&self) -> Res<Vec<u8>> {
        let e = (0..self.dol.len() - 16).step_by(4).map(|o| [0, 4, 8, 12].map(|k| u32be(&self.dol, o + k))).find(|e| e[2] == 0x1A9FE800 && e[0] == 0x40B && e[1] >> 28 == 4);
        self.file(e.ok_or_else(changed)?)
    }
    /// The biggest stock file number `t`: what the game's memory is made for.
    pub fn largest(&self, t: usize) -> usize {
        (0..54).map(|c| (self.entry(c, t)[1] & 0xFFFFFFF) as usize).max().unwrap()
    }
}
