//! Disc images: plain ones, CISO and WBFS of a disc that is not locked, and Dolphin's RVZ format, which holds the data of a Wii disc unlocked. Only read.
//! Written after Dolphin's description of the format (docs/WiaAndRvz.md).
use crate::bytes::*;
use crate::container::Container;
use crate::fail::*;
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};

const SECTOR: u64 = 0x8000;
/// What a sector of a Wii game holds without its checksums.
const DATA: u64 = 0x7C00;

/// What a file is, by its first bytes.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// Game ID. A plain image of a GameCube disc.
    GameCube(String),
    /// Game ID. A locked Wii disc, plain or in another container that shows the ID.
    Wii(String),
    /// Game ID and whether this program can read the compression.
    Rvz {
        id: String,
        wii: bool,
        readable: bool,
    },
    /// A container that only Dolphin can open.
    Other(&'static str),
    Unknown,
}
pub fn kind(path: &Path) -> Res<Kind> {
    let mut h = vec![0; 0x8440];
    let mut f = File::open(path).map_err(|e| Fail::Input(format!("Cannot read {}: {e}", path.display())))?;
    let mut got = 0;
    while got < h.len() {
        match f.read(&mut h[got..]) {
            Ok(0) => break,
            Ok(n) => got += n,
            Err(e) => return input(format!("Cannot read {}: {e}", path.display())),
        }
    }
    let id = |o: usize| String::from_utf8_lossy(&h[o..o + 6]).into_owned();
    let disc = |o: usize| {
        if u32be(&h, o + 0x18) == 0x5D1C9EA3 {
            Some(Kind::Wii(id(o)))
        } else if u32be(&h, o + 0x1C) == 0xC2339F3D {
            Some(Kind::GameCube(id(o)))
        } else {
            None
        }
    };
    Ok(match &h[..4] {
        b"RVZ\x01" if h[0x58..0x5E].iter().all(u8::is_ascii_alphanumeric) => {
            Kind::Rvz { id: id(0x58), wii: u32be(&h, 0x48) == 2, readable: matches!(u32be(&h, 0x4C), 0 | 5) && u32be(&h, 8) <= 0x0100_0000 }
        }
        b"WIA\x01" => Kind::Other("WIA"),
        b"WBFS" => match disc(0x200) {
            Some(Kind::Wii(id)) => Kind::Wii(id),
            _ => Kind::Other("WBFS"),
        },
        b"CISO" => match disc(0x8000) {
            Some(k) => k,
            None => Kind::Other("CISO"),
        },
        [1, 0xC0, 0x0B, 0xB1] => Kind::Other("GCZ"),
        _ => disc(0).unwrap_or(Kind::Unknown),
    })
}

/// A stretch of the disc and the pieces that hold it.
struct Area {
    from: u64,
    size: u64,
    first: usize,
    /// Bytes per piece.
    step: u64,
    /// Lists of checksum differences in front of the data of each piece.
    lists: u64,
}
struct Rvz {
    pieces: Vec<[u32; 3]>,
    areas: Vec<Area>,
    /// The first bytes of the disc are kept in the header.
    head: Vec<u8>,
    /// The last pieces that were unpacked.
    last: Mutex<VecDeque<(usize, Arc<Vec<u8>>)>>,
}
/// Bytes of a disc: of the whole GameCube disc, or of the game's part of a Wii disc.
pub struct Image {
    file: Mutex<File>,
    rvz: Option<Rvz>,
    /// The disc is in a CISO or WBFS file.
    container: Option<Container>,
    /// Goes away with the image. It must stay behind `file`: Windows does not delete open files.
    _work: Option<crate::dolphin::Work>,
}
pub fn damaged() -> Fail {
    Fail::Input("This disc image is cut off or damaged.".into())
}
fn read(f: &Mutex<File>, from: u64, n: u64) -> Res<Vec<u8>> {
    let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
    let end = f.seek(SeekFrom::End(0)).map_err(|_| damaged())?;
    if from.checked_add(n).is_none_or(|e| e > end) {
        return Err(damaged());
    }
    let mut b = vec![0; n as usize];
    f.seek(SeekFrom::Start(from)).and_then(|_| f.read_exact(&mut b)).map_err(|_| damaged())?;
    Ok(b)
}
fn unzstd(b: &[u8], most: u64) -> Res<Vec<u8>> {
    let mut out = vec![];
    let d = ruzstd::decoding::StreamingDecoder::new(b).map_err(|_| damaged())?;
    d.take(most + 1).read_to_end(&mut out).map_err(|_| damaged())?;
    if out.len() as u64 > most { Err(damaged()) } else { Ok(out) }
}
/// Length of the lists of checksum differences.
fn lists(b: &[u8], n: u64) -> Res<usize> {
    let mut o = 0;
    for _ in 0..n {
        let c = b.get(o..o + 2).ok_or_else(damaged)?;
        o += 2 + 20usize.wrapping_add(2) * u16be(c, 0) as usize;
    }
    if o > b.len() { Err(damaged()) } else { Ok(o) }
}

impl Image {
    pub fn plain(path: &Path) -> Res<Image> {
        let f = File::open(path).map_err(|e| Fail::Input(format!("Cannot read {}: {e}", path.display())))?;
        Ok(Image { file: Mutex::new(f), rvz: None, container: Container::open(path)?, _work: None })
    }
    /// An RVZ file. Of a Wii disc, only the part with the game is opened.
    pub fn rvz(path: &Path, game: &str, work: Option<crate::dolphin::Work>) -> Res<Image> {
        let mut image = Image { _work: work, ..Image::plain(path)? };
        let d = read(&image.file, 0x48, 0xDC)?;
        let (wii, zstd, chunk) = (u32be(&d, 0) == 2, u32be(&d, 4) == 5, u32be(&d, 12) as u64);
        if !matches!(u32be(&d, 4), 0 | 5) || !(SECTOR..=1 << 26).contains(&chunk) || chunk % SECTOR != 0 {
            return Err(damaged());
        }
        let u64be = |o: usize| (u32be(&d, o) as u64) << 32 | u32be(&d, o + 4) as u64;
        let table = |from: u64, packed: u32, count: u32, width: u64| -> Res<Vec<u8>> {
            let size = count as u64 * width;
            if size > 1 << 28 {
                return Err(damaged());
            }
            let b = read(&image.file, from, packed as u64)?;
            let b = if zstd { unzstd(&b, size)? } else { b };
            if (b.len() as u64) < size { Err(damaged()) } else { Ok(b) }
        };
        let groups = u32be(&d, 0xC4);
        let g = table(u64be(0xC8), u32be(&d, 0xD0), groups, 12)?;
        let pieces: Vec<[u32; 3]> = (0..groups as usize).map(|i| [0, 4, 8].map(|k| u32be(&g, i * 12 + k))).collect();
        let head = if wii { vec![] } else { d[16..0x90].to_vec() };
        let new = |areas, head| Rvz { pieces: pieces.clone(), areas, head, last: Mutex::default() };
        if !wii {
            let n = u32be(&d, 0xB4);
            let r = table(u64be(0xB8), u32be(&d, 0xC0), n, 24)?;
            let mut areas = vec![];
            for i in 0..n as usize {
                let at = |k: usize| u32be(&r, i * 24 + k) as u64;
                let (from, size) = (at(0) << 32 | at(4), at(8) << 32 | at(12));
                let more = from % SECTOR;
                areas.push(Area { from: from - more, size: size.checked_add(more).ok_or_else(damaged)?, first: at(16) as usize, step: chunk, lists: 0 });
            }
            image.rvz = Some(new(areas, head));
            return Ok(image);
        }
        let (n, width) = (u32be(&d, 0x90), u32be(&d, 0x94) as u64);
        if n > 64 || !(0x30..=0x100).contains(&width) {
            return Err(damaged());
        }
        let p = read(&image.file, u64be(0x98), n as u64 * width)?;
        for i in 0..n as usize {
            let at = |j: usize, k: usize| u32be(&p, i * width as usize + 16 + j * 16 + k * 4) as u64;
            let mut areas = vec![];
            for j in 0..2 {
                let Some(from) = at(j, 0).checked_sub(at(0, 0)) else { continue };
                areas.push(Area { from: from * DATA, size: at(j, 1) * DATA, first: at(j, 2) as usize, step: chunk / SECTOR * DATA, lists: (chunk >> 21).max(1) });
            }
            image.rvz = Some(new(areas, vec![]));
            // the other parts of the disc hold system updates
            if image.read(0, 0x20).is_ok_and(|h| u32be(&h, 0x18) == 0x5D1C9EA3 && h[..6] == *game.as_bytes()) {
                return Ok(image);
            }
        }
        input(format!("This disc image does not hold the game {game}."))
    }
    fn piece(&self, r: &Rvz, a: &Area, i: u64) -> Res<Arc<Vec<u8>>> {
        let n = a.first + i as usize;
        if let Some((_, b)) = r.last.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == n) {
            return Ok(b.clone());
        }
        let size = a.step.min(a.size - i * a.step);
        let &[from, packed, junk] = r.pieces.get(n).ok_or_else(damaged)?;
        let stored = packed & 0x7FFF_FFFF;
        let mut out;
        if stored == 0 {
            out = vec![0; size as usize];
        } else {
            let b = read(&self.file, (from as u64) << 2, stored as u64)?;
            let zipped = packed >> 31 == 1;
            // room for the lists and for the marks of the padding
            let b = if zipped && u32be(&read(&self.file, 0x4C, 4)?, 0) == 5 { unzstd(&b, size * 2 + 0x20000 * (a.lists + 1))? } else { b };
            let mut o = lists(&b, a.lists)?;
            if a.lists > 0 && !zipped {
                o = align(o, 4);
            }
            let b = b.get(o..).ok_or_else(damaged)?;
            if junk == 0 {
                out = b.to_vec();
            } else {
                // padding of the disc is stored as a recipe. No file of a game is made of it, so it becomes zeros here
                out = Vec::with_capacity(size as usize);
                let mut o = 0;
                while o < b.len() && (out.len() as u64) < size {
                    let word = u32be(b.get(o..o + 4).ok_or_else(damaged)?, 0);
                    let n = (word & 0x7FFF_FFFF) as usize;
                    if out.len() + n > size as usize {
                        return Err(damaged());
                    }
                    o += 4;
                    if word >> 31 == 1 {
                        out.resize(out.len() + n, 0);
                        o += 68;
                    } else {
                        out.extend(b.get(o..o + n).ok_or_else(damaged)?);
                        o += n;
                    }
                }
            }
            if (out.len() as u64) < size {
                return Err(damaged());
            }
        }
        let out = Arc::new(out);
        let mut last = r.last.lock().unwrap_or_else(|e| e.into_inner());
        last.push_back((n, out.clone()));
        if last.len() > 24 {
            last.pop_front();
        }
        Ok(out)
    }
    pub fn read(&self, from: u64, n: usize) -> Res<Vec<u8>> {
        if let Some(c) = &self.container {
            return c.read(from, n);
        }
        let Some(r) = &self.rvz else { return read(&self.file, from, n as u64) };
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            let p = from + out.len() as u64;
            let a = r.areas.iter().find(|a| p >= a.from && p - a.from < a.size).ok_or_else(damaged)?;
            let (i, o) = ((p - a.from) / a.step, ((p - a.from) % a.step) as usize);
            let b = self.piece(r, a, i)?;
            let end = b.len().min(o + n - out.len());
            out.extend(b.get(o..end).filter(|x| !x.is_empty()).ok_or_else(damaged)?);
        }
        if let Some(h) = r.head.get(from as usize..).filter(|h| !h.is_empty()) {
            let k = h.len().min(n);
            out[..k].copy_from_slice(&h[..k]);
        }
        Ok(out)
    }
    /// Checksum of a stretch, without holding it in memory.
    pub fn sha(&self, from: u64, size: u64) -> Res<String> {
        let (mut h, mut o) = (Sha256::new(), 0);
        while o < size {
            let n = (size - o).min(1 << 21);
            h.update(self.read(from + o, n as usize)?);
            o += n;
        }
        Ok(hex(&h.finalize()))
    }
    /// The game's program, and (place, size) of the wanted files. On Wii discs all places are divided by four.
    pub fn find(&self, wii: bool, names: &[&str]) -> Res<(Vec<u8>, Vec<Option<(u64, u32)>>)> {
        let k = if wii { 2 } else { 0 };
        let h = self.read(0x420, 12)?;
        let (dol_at, fst_at, fst_size) = ((u32be(&h, 0) as u64) << k, (u32be(&h, 4) as u64) << k, (u32be(&h, 8) as u64) << k);
        let head = self.read(dol_at, 0x100)?;
        let size = (0..18).map(|i| u32be(&head, i * 4) as u64 + u32be(&head, 0x90 + i * 4) as u64).max().unwrap();
        if size > 0x100_0000 || !(12..=0x100_0000).contains(&fst_size) {
            return Err(damaged());
        }
        let (dol, fst) = (self.read(dol_at, size as usize)?, self.read(fst_at, fst_size as usize)?);
        let n = at(&fst, 8).min(fst.len() / 12);
        let find = |name: &str| {
            let name = [name.as_bytes(), b"\0"].concat();
            (1..n).find_map(|i| {
                let a = u32be(&fst, i * 12);
                let o = n * 12 + (a & 0xFFFFFF) as usize;
                (a >> 24 == 0 && fst.get(o..o + name.len()) == Some(&name[..])).then(|| ((u32be(&fst, i * 12 + 4) as u64) << k, u32be(&fst, i * 12 + 8)))
            })
        };
        Ok((dol, names.iter().map(|n| find(n)).collect()))
    }
}
