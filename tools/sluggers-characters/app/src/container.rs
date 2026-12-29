//! WBFS and CISO: disc images that leave out the unused parts of the disc. They hold pieces of the disc and a list of where each one is.
//!
//! These files do not say how big the disc was, so Dolphin's converter asks a question about them that nobody can answer without a window,
//! and "no" makes it crash. So a locked Wii disc in one of them is copied into a GCZ file first, another format of Dolphin, which does say
//! it. A GameCube disc is not locked: it is read straight from the container.
use crate::fail::*;
use crate::image::damaged;
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The sizes of whole discs: GameCube, Wii with one layer, Wii with two.
const GAMECUBE: u64 = 1_459_978_240;
const WII: [u64; 2] = [4_699_979_776, 8_511_160_320];
/// Bytes per block of the GCZ file. All sizes of discs above are a multiple of it.
const BLOCK: u64 = 0x2_0000;

pub struct Container {
    pub kind: &'static str,
    /// The file and its later parts (.wbf1 to .wbf9), each with its first byte and its size.
    files: Vec<(Mutex<File>, u64, u64)>,
    /// Bytes per piece of the disc.
    step: u64,
    /// Where each piece is. None: it was left out, because the game does not use it.
    pieces: Vec<Option<u64>>,
    /// The whole disc.
    size: u64,
}

fn open(path: &Path) -> Res<(File, u64)> {
    let cannot = |e: std::io::Error| Fail::Input(format!("Cannot read {}: {e}", path.display()));
    let f = File::open(path).map_err(cannot)?;
    let n = f.metadata().map_err(cannot)?.len();
    Ok((f, n))
}
/// "game.wbfs" -> "game.wbf1"
fn part(path: &Path, n: usize) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let mut end = name.char_indices().rev();
    let (last, _) = end.next()?;
    Some(path.with_file_name(format!("{}{n}", &name[..last])))
}
pub const LATER_PART: &str = "This is a later part of a split disc image. Choose the first part, the file that ends in .wbfs.";
/// The later part of a split WBFS file, chosen instead of the first one.
pub fn is_later_part(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        let e = e.to_ascii_lowercase();
        e.len() == 4 && e.starts_with("wbf") && e.ends_with(|c: char| c.is_ascii_digit())
    })
}

/// By its first bytes only.
pub fn is_container(path: &Path) -> bool {
    let mut magic = [0; 4];
    File::open(path).and_then(|mut f| f.read_exact(&mut magic)).is_ok() && matches!(&magic, b"WBFS" | b"CISO")
}

impl Container {
    /// None if the file is something else.
    pub fn open(path: &Path) -> Res<Option<Container>> {
        let (mut f, n) = open(path)?;
        let mut magic = [0; 4];
        if n < 0x8000 || f.read_exact(&mut magic).is_err() {
            return Ok(None);
        }
        let mut c = Container { kind: "WBFS", files: vec![(Mutex::new(f), 0, n)], step: 0, pieces: vec![], size: 0 };
        match &magic {
            b"WBFS" => {
                for i in 1..10 {
                    let Some(p) = part(path, i).filter(|p| p.is_file()) else { break };
                    let (f, n) = open(&p)?;
                    let from = c.files.last().map_or(0, |x| x.1 + x.2);
                    c.files.push((Mutex::new(f), from, n));
                }
                // sizes of the parts of the hard disk it was made for, and of the pieces, as powers of two; then which discs are there
                let h = c.at(0, 16)?;
                let (sector, step) = (h[8] as u32, h[9] as u32);
                if !(9..=12).contains(&sector) || !(15..=27).contains(&step) || h[12] == 0 {
                    return Err(damaged());
                }
                c.step = 1 << step;
                let count = (143_432 * 2 * 0x8000u64).div_ceil(c.step);
                let table = c.at((1 << sector) + 256, count * 2)?;
                c.pieces = table.chunks(2).map(|x| u16::from_be_bytes([x[0], x[1]]) as u64).map(|x| (x > 0).then_some(x * c.step)).collect();
            }
            b"CISO" => {
                c.kind = "CISO";
                let h = c.at(0, 0x8000)?;
                c.step = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64;
                if !(0x800..=1 << 28).contains(&c.step) {
                    return Err(damaged());
                }
                let mut next = 0x8000;
                for used in &h[8..] {
                    c.pieces.push((*used == 1).then_some(next));
                    next += u64::from(*used == 1) * c.step;
                }
            }
            _ => return Ok(None),
        }
        // the disc is as big as its kind says
        let last = c.pieces.iter().rposition(Option::is_some).ok_or_else(damaged)? as u64 * c.step;
        c.size = u64::MAX;
        let head = c.read(0, 0x20)?;
        c.size = if head[0x1C..] == [0xC2, 0x33, 0x9F, 0x3D] {
            GAMECUBE
        } else if head[0x18..0x1C] == [0x5D, 0x1C, 0x9E, 0xA3] {
            WII[usize::from(last >= WII[0])]
        } else {
            return Err(damaged());
        };
        if last >= c.size {
            return Err(damaged());
        }
        // cut off? The last piece may end with the disc
        let end = c.files.last().map_or(0, |x| x.1 + x.2);
        let whole = |(i, p): (usize, &Option<u64>)| p.is_none_or(|p| p + c.step.min(c.size - i as u64 * c.step) <= end);
        let pieces = c.size.div_ceil(c.step) as usize;
        if !c.pieces.iter().enumerate().take(pieces).all(whole) {
            return Err(Fail::Input(match c.kind {
                "WBFS" => {
                    "This disc image is cut off: a part of the .wbfs file is missing. If it was split, all parts must be in the same folder: .wbfs, .wbf1, .wbf2 and so on.".into()
                }
                _ => "This disc image is cut off: the end of the .ciso file is missing.".into(),
            }));
        }
        Ok(Some(c))
    }
    /// Bytes of the container itself.
    fn at(&self, mut from: u64, n: u64) -> Res<Vec<u8>> {
        let mut out = vec![0; n as usize];
        let mut done = 0;
        while done < out.len() {
            let (f, first, size) = self.files.iter().find(|f| from >= f.1 && from - f.1 < f.2).ok_or_else(damaged)?;
            let k = (size - (from - first)).min((out.len() - done) as u64) as usize;
            let mut f = f.lock().unwrap_or_else(|e| e.into_inner());
            f.seek(SeekFrom::Start(from - first)).and_then(|_| f.read_exact(&mut out[done..done + k])).map_err(|_| damaged())?;
            done += k;
            from += k as u64;
        }
        Ok(out)
    }
    /// Bytes of the disc. What was left out is zero.
    pub fn read(&self, from: u64, n: usize) -> Res<Vec<u8>> {
        if from.checked_add(n as u64).is_none_or(|e| e > self.size) {
            return Err(damaged());
        }
        let mut out = Vec::with_capacity(n);
        while out.len() < n {
            let p = from + out.len() as u64;
            let (i, o) = ((p / self.step) as usize, p % self.step);
            let k = (self.step - o).min((n - out.len()) as u64);
            match self.pieces.get(i) {
                Some(Some(at)) => out.extend(self.at(at + o, k)?),
                _ => out.resize(out.len() + k as usize, 0),
            }
        }
        Ok(out)
    }
    fn blocks(&self) -> u64 {
        self.size / BLOCK
    }
    /// Is there anything in this block?
    fn used(&self, block: u64) -> bool {
        (block * BLOCK / self.step..=(block * BLOCK + BLOCK - 1) / self.step).any(|i| self.pieces.get(i as usize).is_some_and(Option::is_some))
    }
    /// The most that `gcz` can write.
    pub fn room(&self) -> u64 {
        32 + self.blocks() * 12 + (0..self.blocks()).map(|b| if self.used(b) { BLOCK } else { 200 }).sum::<u64>()
    }
    /// Writes the disc as a GCZ file: blocks as they are, only the empty ones packed. `say` gets the bytes written so far; false stops.
    pub fn gcz(&self, to: &Path, say: &dyn Fn(u64) -> bool) -> Res<()> {
        let cannot = |e: std::io::Error| Fail::Write(format!("Cannot write to {}: {e}", to.display()));
        let empty = miniz_oxide::deflate::compress_to_vec_zlib(&vec![0; BLOCK as usize], 9);
        let n = self.blocks();
        let mut f = BufWriter::with_capacity(1 << 20, File::create(to).map_err(cannot)?);
        // where each block is and its checksum come first, and are only known at the end
        f.write_all(&vec![0; (32 + n * 12) as usize]).map_err(cannot)?;
        let (mut places, mut sums, mut at) = (vec![], vec![], 0u64);
        for i in 0..n {
            let b = if self.used(i) { self.read(i * BLOCK, BLOCK as usize)? } else { vec![] };
            let packed = b.iter().all(|x| *x == 0);
            let b = if packed { &empty } else { &b };
            places.push(at | if packed { 0 } else { 1 << 63 });
            sums.push(adler32(b));
            f.write_all(b).map_err(cannot)?;
            at += b.len() as u64;
            if i % 64 == 0 && !say(at) {
                return Err(Fail::Stopped);
            }
        }
        let mut head = vec![];
        head.extend(0xB10B_C001u32.to_le_bytes());
        head.extend(1u32.to_le_bytes()); // a Wii disc
        head.extend(at.to_le_bytes());
        head.extend(self.size.to_le_bytes());
        head.extend((BLOCK as u32).to_le_bytes());
        head.extend((n as u32).to_le_bytes());
        head.extend(places.iter().flat_map(|x| x.to_le_bytes()));
        head.extend(sums.iter().flat_map(|x| x.to_le_bytes()));
        f.seek(SeekFrom::Start(0)).map_err(cannot)?;
        f.write_all(&head).map_err(cannot)?;
        f.flush().map_err(cannot)
    }
}

/// The checksum of the GCZ format.
pub fn adler32(b: &[u8]) -> u32 {
    let (mut a, mut s) = (1u32, 0u32);
    // so many bytes fit before the sums must be cut
    for c in b.chunks(5552) {
        for x in c {
            a += *x as u32;
            s += a;
        }
        a %= 65521;
        s %= 65521;
    }
    s << 16 | a
}
