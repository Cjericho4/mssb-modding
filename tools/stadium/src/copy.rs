//! Puts a changed park into a new private copy of the user's clean game. For offline play only.
//!
//! The game itself is only read. The park is packed to exactly the space it has now, so nothing on the disc moves, and every other
//! byte is compared with the original before the copy gets its name. This follows `geometry/disc_writer.py`,
//! `geometry/workshop.py` and `geometry/pair_check.py`, which stay the reference.
use crate::{
    parkfile::{refuse, u32_at},
    paths::full,
    strict::{self, Json},
    wallcheck::{self, hex, sha256},
    walls::{self, Wall},
};
use mssb_clone_core::{
    Error, Result,
    binary::{Descriptor, Dol, fst_paths},
    disc::Disc,
    lzss,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

/// SHA-256 of the whole clean disc.
const SOURCE: &str = "e3cd4dc92dd85f72b3dd10a95f2e075f612c197862b94c86466c64970f4efae9";

/// The exact game a copy is made from.
struct Original {
    sha256: String,
    bytes: u64,
}
/// Bytes of a full GameCube disc.
pub const DISC_BYTES: u64 = 0x5705_8000;
/// Free space a new copy needs.
pub const NEEDED: u64 = DISC_BYTES + (64 << 20);
const STADIUM_FILES: u32 = 0x800e_fbe8;
const RELS: [(&str, u32, usize); 3] = [
    ("menus", 0x800e_8aa8, 0),
    ("game", 0x800e_8ab8, 1),
    ("challenge", 0x800e_8ac8, 3),
];
const SIZE: u32 = 0x0fff_ffff;
const PACKED: u32 = 0x4000_0000;
/// The game's loading buffer.
const PRELOAD: u32 = 0xf0000 - 0x2bc0;
const CHUNK: usize = 4 << 20;

/// The finished game inside a build folder.
pub const COPY: &str = "Private park.iso";
/// The small file to exchange with another player.
pub const REPORT: &str = "Park.check.json";
/// The design inside a build folder.
pub const DESIGN: &str = "Design.park-walls.json";
const LOG: &str = "Build.json";

/// Called with what is going on and how far it is, from 0 to 1. An error stops the work, and nothing is kept.
pub type Progress<'a> = dyn FnMut(&str, f64) -> Result<()> + 'a;

// ---- Packing to an exact size -----------------------------------------------------------------------------------------
/// One step of a packed stream.
#[derive(Clone, Copy)]
enum Token {
    Plain(u8),
    /// Distance back and length.
    Repeat(usize, usize),
}

fn tokens(stream: &[u8], size: usize, look: u32, repeat: u32) -> Result<Vec<Token>> {
    let (mut held, mut count, mut at, mut done) = (0u32, 0, 0, 0);
    let mut read = |bits: u32| -> Result<usize> {
        if count >= bits {
            let v = held & ((1 << bits) - 1);
            held >>= bits;
            count -= bits;
            return Ok(v as usize);
        }
        // A value that crosses words has its high bits in the old word and its low bits in the new one.
        let need = bits - count;
        let word = u32_at(stream, at)? as u32;
        at += 4;
        let v = held << need | word & ((1 << need) - 1);
        (held, count) = (word >> need, 32 - need);
        Ok(v as usize)
    };
    let mut out = Vec::new();
    while done < size {
        if read(1)? != 0 {
            out.push(Token::Plain(read(8)? as u8));
            done += 1;
        } else {
            let distance = read(look)? + 1;
            let length = read(repeat)? + 2;
            out.push(Token::Repeat(distance, length));
            done += length;
        }
    }
    Ok(out)
}

fn encode(tokens: &[Token], look: u32, repeat: u32) -> Vec<u8> {
    let (mut out, mut word, mut used) = (Vec::new(), 0u32, 0);
    let mut write = |value: usize, bits: u32| {
        let value = value as u32;
        let room = 32 - used;
        if bits < room {
            word |= value << used;
            used += bits;
        } else {
            let rest = bits - room;
            out.extend((word | (value >> rest) << used).to_be_bytes());
            word = value & ((1 << rest) - 1);
            used = rest;
        }
    };
    for t in tokens {
        match *t {
            Token::Plain(b) => {
                write(1, 1);
                write(b as usize, 8);
            }
            Token::Repeat(distance, length) => {
                write(0, 1);
                write(distance - 1, look);
                write(length - 2, repeat);
            }
        }
    }
    if used > 0 {
        out.extend(word.to_be_bytes());
    }
    out
}

/// Pack to exactly `target` bytes by storing some repeats as plain bytes. Also gives the smallest size this packer reaches.
pub(crate) fn pack_exact(data: &[u8], target: usize, flags: u32) -> Result<(Vec<u8>, usize)> {
    if target == 0 || !target.is_multiple_of(4) {
        return refuse("The space for a packed file must be a multiple of 4 bytes.");
    }
    let (look, repeat) = (flags & 0xff, flags >> 8 & 0xff);
    let pair = (1 + look + repeat) as usize;
    let start = tokens(
        &lzss::compress_optimal(data, look, repeat, 256)?,
        data.len(),
        look,
        repeat,
    )?;
    let mut bits: usize = start
        .iter()
        .map(|t| {
            if matches!(t, Token::Repeat(..)) {
                pair
            } else {
                9
            }
        })
        .sum();
    let smallest = bits.div_ceil(32) * 4;
    if smallest > target {
        return refuse(format!(
            "The packed file needs {smallest} bytes, but only {target} are available."
        ));
    }
    // The stream fills the space when its last bit falls in the last 32-bit word.
    let (low, high) = (8 * target - 32, 8 * target);

    // Whole repeats first.
    let (mut spread, mut at) = (Vec::with_capacity(start.len()), 0);
    for t in start {
        let length = match t {
            Token::Repeat(_, n) => n,
            Token::Plain(_) => 1,
        };
        let more = 9 * length as i64 - pair as i64;
        if matches!(t, Token::Repeat(..)) && bits <= low && more > 0 && bits + more as usize <= high
        {
            spread.extend(data[at..at + length].iter().map(|b| Token::Plain(*b)));
            bits += more as usize;
        } else {
            spread.push(t);
        }
        at += length;
    }
    // Then single bytes from the front of longer repeats. Each adds 9 bits, so it cannot jump over the last word.
    if bits <= low {
        let start = std::mem::take(&mut spread);
        at = 0;
        for t in start {
            match t {
                Token::Plain(_) => {
                    spread.push(t);
                    at += 1;
                }
                Token::Repeat(distance, mut length) => {
                    while length > 2 && bits <= low {
                        spread.push(Token::Plain(data[at]));
                        at += 1;
                        length -= 1;
                        bits += 9;
                    }
                    spread.push(Token::Repeat(distance, length));
                    at += length;
                }
            }
        }
    }
    if bits <= low {
        return refuse("The packed file cannot be made large enough to fill its space.");
    }
    let packed = encode(&spread, look, repeat);
    if packed.len() != target {
        return refuse(format!(
            "The packed file is {} bytes instead of {target}.",
            packed.len()
        ));
    }
    let (back, used) = lzss::decompress(&packed, data.len(), look, repeat)?;
    if back != data || used != target {
        return refuse("The packed file does not unpack to the same bytes.");
    }
    Ok((packed, smallest))
}

fn unpack(desc: Descriptor, raw: &[u8]) -> Result<Vec<u8>> {
    let size = (desc.0[1] & SIZE) as usize;
    if desc.0[1] & PACKED == 0 {
        return Ok(raw[..size.min(raw.len())].to_vec());
    }
    Ok(lzss::decompress(raw, size, desc.0[0] & 0xff, desc.0[0] >> 8 & 0xff)?.0)
}

// ---- The disc --------------------------------------------------------------------------------------------------------------
/// Everything in a disc image that names a park file.
struct Image {
    disc: Disc,
    dol: Dol,
    boot: Vec<u8>,
    zzzz: u64,
    aaaa: u64,
    rels: Vec<(Descriptor, Vec<u8>)>,
}

impl Image {
    fn open(path: &Path) -> Result<Self> {
        let disc = Disc::iso(path)?;
        let (boot, dol) = (
            disc.system("boot.bin")?,
            Dol::new(disc.system("main.dol")?)?,
        );
        let files = fst_paths(&disc.system("fst.bin")?)?;
        let base = |name: &str| match files.iter().find(|(_, p)| p == name) {
            Some((e, _)) => Ok(e.offset as u64),
            None => refuse(format!(
                "The disc has no {name}: not Mario Superstar Baseball."
            )),
        };
        let (zzzz, aaaa) = (base("ZZZZ.dat")?, base("aaaa.dat")?);
        let rels = RELS
            .iter()
            .map(|(_, address, _)| {
                let desc = dol.desc(*address, 0)?;
                Ok((
                    desc,
                    disc.read("aaaa.dat", desc.0[2] as u64, desc.0[3] as usize)?,
                ))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            disc,
            dol,
            boot,
            zzzz,
            aaaa,
            rels,
        })
    }

    /// `main.dol` and the unpacked game modules, in a fixed order.
    fn programs(&self) -> Result<Vec<Vec<u8>>> {
        let mut out = vec![self.dol.data.clone()];
        for (desc, raw) in &self.rels {
            out.push(unpack(*desc, raw)?);
        }
        Ok(out)
    }

    /// The park's packed and unpacked file.
    fn park(&self, slot: usize) -> Result<(Descriptor, Vec<u8>, Vec<u8>)> {
        let desc = self.dol.desc(STADIUM_FILES, slot)?;
        let raw = self
            .disc
            .read("ZZZZ.dat", desc.0[2] as u64, desc.0[3] as usize)?;
        let data = unpack(desc, &raw)?;
        Ok((desc, raw, data))
    }
}

fn find(data: &[u8], wanted: &[u8]) -> Vec<usize> {
    data.windows(wanted.len())
        .enumerate()
        .filter(|(_, w)| *w == wanted)
        .map(|(i, _)| i)
        .collect()
}

/// How often a park's size entry belongs in each program, when one table entry holds it.
fn copies() -> impl Iterator<Item = usize> {
    std::iter::once(1).chain(RELS.iter().map(|r| r.2))
}

struct Change {
    name: String,
    offset: u64,
    old: Vec<u8>,
    new: Vec<u8>,
}

struct Plan {
    changes: Vec<Change>,
    programs: Vec<Vec<u8>>,
    /// Smallest packed size of each park file.
    smallest: Vec<usize>,
}

/// Which bytes of the disc have to change for these park files. Changes nothing.
fn plan(disc: &Image, files: &[(&Wall, &[u8])]) -> Result<Plan> {
    let clean = disc.programs()?;
    let mut programs = clean.clone();
    let (mut changes, mut smallest) = (Vec::new(), Vec::new());
    let place = |slot: usize| disc.dol.off(STADIUM_FILES + 16 * slot as u32, 16);
    let start = u32_at(&disc.boot, 0x420)? as u64;
    for (park, stadium) in files {
        let (desc, packed, stock) = disc.park(park.slot)?;
        if sha256(&stock) != park.sha256 {
            return refuse(format!("The disc does not have the stock {}.", park.name));
        }
        let before = desc.bytes();
        let found: Vec<_> = clean.iter().map(|data| find(data, &before)).collect();
        // Some parks use one file for their minigames or practice too.
        let mut entries = Vec::new();
        for slot in park.slot / 3 * 3..park.slot / 3 * 3 + 3 {
            if disc.dol.desc(STADIUM_FILES, slot)? == desc {
                entries.push(place(slot)?);
            }
        }
        let right = found
            .iter()
            .zip(copies())
            .all(|(f, n)| f.len() == n * entries.len());
        if !entries.contains(&place(park.slot)?) || found[0] != entries || !right {
            return refuse("The stadium's descriptors are not where they should be.");
        }
        if desc.0[3] >= PRELOAD {
            return refuse("The packed stadium does not fit the game's loading buffer.");
        }
        let mut least = packed.len();
        if *stadium != stock {
            let new;
            (new, least) = pack_exact(stadium, packed.len(), desc.0[0])?;
            changes.push(Change {
                name: park.name.clone(),
                offset: disc.zzzz + desc.0[2] as u64,
                old: packed,
                new,
            });
        }
        smallest.push(least);
        if stadium.len() != stock.len() {
            let new = (desc.0[1] & !SIZE | stadium.len() as u32).to_be_bytes();
            for (program, places) in programs.iter_mut().zip(&found) {
                for at in places {
                    program[at + 4..at + 8].copy_from_slice(&new);
                }
            }
            changes.extend(found[0].iter().map(|at| Change {
                name: "main.dol stadium size".into(),
                offset: start + *at as u64 + 4,
                old: before[4..8].to_vec(),
                new: new.to_vec(),
            }));
        }
    }
    // Every size is changed by now, so a module that holds several of them is packed once.
    for (i, (rel, raw)) in disc.rels.iter().enumerate() {
        if programs[i + 1] != clean[i + 1] {
            let (new, _) = pack_exact(&programs[i + 1], raw.len(), rel.0[0])?;
            changes.push(Change {
                name: format!("{} module stadium size", RELS[i].0),
                offset: disc.aaaa + rel.0[2] as u64,
                old: raw.clone(),
                new,
            });
        }
    }
    changes.sort_by_key(|c| c.offset);
    let mut end = 0;
    for c in &changes {
        if c.offset < end || c.old.len() != c.new.len() {
            return refuse("The planned changes overlap or change size.");
        }
        end = c.offset + c.new.len() as u64;
    }
    Ok(Plan {
        changes,
        programs,
        smallest,
    })
}

// ---- Reading and writing large files ---------------------------------------------------------------------------------------
/// Moves the progress bar through several passes over the disc.
struct Passes<'a, 'b> {
    original: &'a Original,
    say: &'a mut Progress<'b>,
    note: &'static str,
    done: u64,
    total: u64,
}

impl Passes<'_, '_> {
    fn step(&mut self, bytes: usize) -> Result<()> {
        self.done += bytes as u64;
        (self.say)(self.note, (self.done as f64 / self.total as f64).min(1.0))
    }
    fn start(&mut self, note: &'static str) -> Result<()> {
        self.note = note;
        self.step(0)
    }
}

fn fill(f: &mut File, buffer: &mut [u8]) -> Result<usize> {
    let mut n = 0;
    while n < buffer.len() {
        match f.read(&mut buffer[n..])? {
            0 => break,
            more => n += more,
        }
    }
    Ok(n)
}

fn hash_file(f: &mut File, passes: &mut Passes) -> Result<(String, u64)> {
    let (mut digest, mut buffer, mut total) = (Sha256::new(), vec![0; CHUNK], 0);
    loop {
        let n = fill(f, &mut buffer)?;
        if n == 0 {
            return Ok((hex(&digest.finalize()), total));
        }
        digest.update(&buffer[..n]);
        total += n as u64;
        passes.step(n)?;
    }
}

/// The user's game must be the exact clean disc.
fn source_check(path: &Path, passes: &mut Passes) -> Result<()> {
    let iso = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("iso"));
    if !iso || !fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == passes.original.bytes) {
        return refuse("Select your full, clean USA revision 0 ISO.");
    }
    if hash_file(&mut File::open(path)?, passes)?.0 != passes.original.sha256 {
        return refuse("The source differs from the clean USA revision 0 ISO.");
    }
    Ok(())
}

fn new_file(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    Ok(options.open(path)?)
}

/// Copy the whole disc, checking the original once more on the way.
fn copy_disc(source: &Path, work: &mut File, passes: &mut Passes) -> Result<()> {
    let (mut old, mut digest, mut buffer) = (File::open(source)?, Sha256::new(), vec![0; CHUNK]);
    loop {
        let n = fill(&mut old, &mut buffer)?;
        if n == 0 {
            break;
        }
        let (bytes, digest) = (&buffer[..n], &mut digest);
        std::thread::scope(|s| {
            s.spawn(move || digest.update(bytes));
            work.write_all(bytes)
        })?;
        passes.step(n)?;
    }
    if hex(&digest.finalize()) != passes.original.sha256 {
        return refuse("The source disc changed while it was being copied.");
    }
    Ok(())
}

fn apply(work: &mut File, changes: &[Change]) -> Result<()> {
    for c in changes {
        let mut old = vec![0; c.old.len()];
        work.seek(SeekFrom::Start(c.offset))?;
        if fill(work, &mut old)? != old.len() || old != c.old {
            return refuse(format!("{} is not where it should be.", c.name));
        }
        work.seek(SeekFrom::Start(c.offset))?;
        work.write_all(&c.new)?;
    }
    Ok(work.sync_all()?)
}

/// Check every byte of the copy against the original and the plan. Gives the copy's SHA-256.
fn compare_disc(
    source: &Path,
    work: &Path,
    changes: &[Change],
    passes: &mut Passes,
) -> Result<String> {
    let (mut old, mut new) = (File::open(source)?, File::open(work)?);
    let (mut clean, mut made) = (Sha256::new(), Sha256::new());
    let (mut a, mut b) = (vec![0; CHUNK], vec![0; CHUNK]);
    let (mut at, mut next) = (0, changes.iter().peekable());
    loop {
        // Stop a piece where a planned change begins, so that change is compared on its own.
        let planned = next.next_if(|c| c.offset == at);
        let size = match (planned, next.peek()) {
            (Some(c), _) => c.new.len(),
            (None, Some(c)) => CHUNK.min((c.offset - at) as usize),
            (None, None) => CHUNK,
        };
        if a.len() < size {
            (a, b) = (vec![0; size], vec![0; size]);
        }
        let n = fill(&mut old, &mut a[..size])?;
        if fill(&mut new, &mut b[..size])? != n {
            return refuse("The copy differs from the source outside the planned changes.");
        }
        let (x, y) = (&a[..n], &b[..n]);
        if let Some(c) = planned {
            if x != c.old || y != c.new {
                return refuse(format!("{} was not written correctly.", c.name));
            }
        } else if x != y {
            return refuse("The copy differs from the source outside the planned changes.");
        }
        if n == 0 && next.peek().is_none() {
            break;
        }
        if n < size && next.peek().is_some() {
            return refuse("The disc ends too early.");
        }
        let (clean, made) = (&mut clean, &mut made);
        std::thread::scope(|s| {
            s.spawn(move || clean.update(x));
            made.update(y);
        });
        at += n as u64;
        passes.step(2 * n)?;
    }
    if hex(&clean.finalize()) != passes.original.sha256 {
        return refuse("The source disc changed while the copy was being made.");
    }
    Ok(hex(&made.finalize()))
}

fn read_back(work: &Path, files: &[(&Wall, &[u8])], programs: &[Vec<u8>]) -> Result<()> {
    let disc = Image::open(work)?;
    if disc.programs()? != programs {
        return refuse("The copy's modules do not read back correctly.");
    }
    for (park, stadium) in files {
        if disc.park(park.slot)?.2 != *stadium {
            return refuse("The copy's stadium does not read back correctly.");
        }
    }
    Ok(())
}

// ---- One small report per copy, for comparing two computers --------------------------------------------------------------------
const FIXED: [(&str, &str); 6] = [
    ("format", "mssb-park-copy"),
    ("version", ""),
    ("game", "GYQE01-r0"),
    ("proof", "iso-contents-only"),
    ("approval", "none"),
    ("use", "offline-research-only"),
];
/// The last two are only in the report of a park with a night file.
const HASHES: [&str; 5] = [
    "isoSha256",
    "stadiumSha256",
    "collisionSha256",
    "nightStadiumSha256",
    "nightCollisionSha256",
];
const SIZES: [&str; 5] = [
    "isoBytes",
    "stadiumBytes",
    "collisionBytes",
    "nightStadiumBytes",
    "nightCollisionBytes",
];

/// Table entry of the file that Rio's night option loads. A changed wall is in both files, so a report covers both.
fn night(park: &str) -> Option<usize> {
    (park == "mario-stadium").then_some(1)
}
/// Version of a park's report, and how many hashes and sizes it has.
fn form(park: &str) -> (u32, usize) {
    if night(park).is_some() {
        (2, 5)
    } else {
        (1, 3)
    }
}

/// Table entries that share the park's file.
fn shared(park: &str) -> Option<usize> {
    Some(match park {
        "mario-stadium" | "bowser-castle" => 1,
        "yoshi-park" | "peach-garden" => 2,
        "wario-palace" | "dk-jungle" | "toy-field" => 3,
        _ => return None,
    })
}

/// Every program must hold the size entry that was just used to read the park.
fn check_copies(disc: &Image, desc: Descriptor, times: usize) -> Result<()> {
    if disc.boot.get(..8) != Some(b"GYQE01\0\0") {
        return refuse("this is not the first USA version of the game");
    }
    let entry = desc.bytes();
    for (i, (data, count)) in disc.programs()?.iter().zip(copies()).enumerate() {
        let mut found = 0;
        for (start, size) in data_sections(data, i == 0)? {
            let end = (start + size).min(data.len());
            found += (start..end.saturating_sub(15))
                .step_by(4)
                .filter(|at| data[*at..at + 16] == entry)
                .count();
        }
        if found != count * times {
            return refuse("the game modules do not all point to the same park file");
        }
    }
    Ok(())
}

/// Start and size of a program's data parts.
fn data_sections(data: &[u8], dol: bool) -> Result<Vec<(usize, usize)>> {
    let mut out = Vec::new();
    if dol {
        for i in 7..18 {
            let (start, size) = (u32_at(data, 4 * i)?, u32_at(data, 0x90 + 4 * i)?);
            if size != 0 {
                out.push((start, size));
            }
        }
    } else {
        let (count, table) = (u32_at(data, 0x0c)?, u32_at(data, 0x10)?);
        for i in 0..count.min(64) {
            let (start, size) = (
                u32_at(data, table + 8 * i)?,
                u32_at(data, table + 8 * i + 4)?,
            );
            if size != 0 && start & !1 != 0 && start & 1 == 0 {
                out.push((start, size));
            }
        }
    }
    Ok(out)
}

/// The solid park, up to the next section.
fn collision(data: &[u8]) -> Result<&[u8]> {
    if data.len() < 0x40 {
        return refuse("the park file is too short");
    }
    let roots = (0..16)
        .map(|i| u32_at(data, 4 * i))
        .collect::<Result<Vec<_>>>()?;
    let used: Vec<_> = roots.iter().copied().filter(|o| *o != 0).collect();
    if roots[2] == 0
        || !used.is_sorted_by(|a, b| a < b)
        || used[0] < 0x40
        || used[used.len() - 1] >= data.len()
    {
        return refuse("the park file has damaged section offsets");
    }
    let end = used
        .iter()
        .copied()
        .find(|o| *o > roots[2])
        .unwrap_or(data.len());
    Ok(&data[roots[2]..end])
}

/// What must stay the same while a file is read.
fn identity(f: &File) -> Result<(u64, std::time::SystemTime)> {
    let m = f.metadata()?;
    Ok((m.len(), m.modified()?))
}

/// Read a finished copy, check its exact length and SHA-256, then read the park from it again.
fn inspect(
    path: &Path,
    expected: &str,
    bytes: u64,
    park: &str,
    passes: &mut Passes,
) -> Result<Value> {
    let wall = walls::wall(park).filter(|w| shared(&w.slug).is_some());
    let Some((wall, times)) = wall.zip(shared(park)) else {
        return refuse("the park is not one of the game's parks");
    };
    let mut f = match File::open(path) {
        Ok(f) if f.metadata().is_ok_and(|m| m.is_file()) => f,
        Ok(_) => return refuse("choose a finished .iso file, not a folder"),
        Err(_) => return refuse("the ISO could not be read"),
    };
    let before = identity(&f)?;
    if before.0 != bytes {
        return refuse(format!("the ISO is {} bytes, expected {bytes}", before.0));
    }
    let (found, total) = hash_file(&mut f, passes)?;
    if total != bytes || found != expected {
        return refuse("the ISO does not have the expected SHA-256");
    }
    let disc = Image::open(path)?;
    let (mut hashes, mut sizes) = (vec![expected.to_owned()], vec![bytes]);
    for (slot, times) in
        std::iter::once((wall.slot, times)).chain(night(park).map(|slot| (slot, 1)))
    {
        let (desc, _, data) = disc.park(slot)?;
        if data.len() != (desc.0[1] & SIZE) as usize {
            return refuse("the park file does not match its size entry");
        }
        let field = collision(&data)?;
        check_copies(&disc, desc, times)?;
        hashes.extend([sha256(&data), sha256(field)]);
        sizes.extend([data.len() as u64, field.len() as u64]);
    }
    if before != identity(&f)? || before != identity(&File::open(path)?)? {
        return refuse("the ISO changed during the check");
    }
    let files = times + night(park).iter().count();
    let mut out = json!({
        "format": "mssb-park-copy", "version": form(park).0, "game": "GYQE01-r0", "park": park,
        "descriptorCopies": copies().sum::<usize>() * files, "proof": "iso-contents-only", "approval": "none",
        "use": "offline-research-only",
    });
    for (k, (hash, size)) in hashes.into_iter().zip(sizes).enumerate() {
        (out[HASHES[k]], out[SIZES[k]]) = (hash.into(), size.into());
    }
    Ok(out)
}

/// Largest report file.
const MOST: u64 = 4096;

/// A checked report: its park, hashes and sizes.
#[derive(Clone, Debug, PartialEq)]
struct Report {
    park: String,
    hashes: Vec<String>,
    sizes: Vec<u64>,
}

impl Report {
    fn read(path: &Path, name: &str) -> Result<Self> {
        let mut raw = Vec::new();
        let read = File::open(path).and_then(|f| {
            if !f.metadata()?.is_file() {
                return Err(std::io::ErrorKind::InvalidInput.into());
            }
            f.take(MOST + 1).read_to_end(&mut raw)
        });
        if read.is_err() {
            return refuse(format!("the {name} report could not be read"));
        }
        Self::parse(&raw, name)
    }

    fn parse(raw: &[u8], name: &str) -> Result<Self> {
        if raw.len() as u64 > MOST {
            return refuse(format!("the {name} report is too large"));
        }
        match std::str::from_utf8(raw)
            .ok()
            .and_then(|t| strict::read(t).ok())
        {
            Some(value) => Self::new(&value, name),
            None => refuse(format!("the {name} report is not valid JSON")),
        }
    }

    fn new(value: &Json, name: &str) -> Result<Self> {
        let field = |key: &str| match value {
            Json::Object(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        };
        let park = field("park").and_then(Json::text).unwrap_or_default();
        let (version, count) = form(park);
        if version > 1 && field("version") == Some(&Json::Int("1".into())) {
            return refuse(format!(
                "the {name} report is from an older version of this tool, which left the night park alone. Build that copy again, then compare"
            ));
        }
        let names: Vec<&str> = FIXED
            .iter()
            .map(|(key, _)| *key)
            .chain(["park", "descriptorCopies"])
            .chain(HASHES[..count].iter().copied())
            .chain(SIZES[..count].iter().copied())
            .collect();
        let found: Option<Vec<&Json>> = names.iter().map(|key| field(key)).collect();
        let many = matches!(value, Json::Object(fields) if fields.len() == names.len());
        let Some(fields) = found.filter(|_| many) else {
            return refuse(format!("the {name} report has missing or extra fields"));
        };
        let Some(times) = shared(park) else {
            return refuse(format!("the {name} report has an unsupported park"));
        };
        let files = times + night(park).iter().count();
        let copies = Json::Int((copies().sum::<usize>() * files).to_string());
        for (i, (key, wanted)) in FIXED.iter().enumerate() {
            let right = if *key == "version" {
                *fields[i] == Json::Int(version.to_string())
            } else {
                fields[i].text() == Some(wanted)
            };
            if !right {
                return refuse(format!("the {name} report has an unsupported {key}"));
            }
        }
        if *fields[7] != copies {
            return refuse(format!(
                "the {name} report has an unsupported descriptorCopies"
            ));
        }
        let (mut hashes, mut sizes) = (Vec::new(), Vec::new());
        for (k, key) in HASHES[..count].iter().enumerate() {
            let text = fields[8 + k].text().unwrap_or_default();
            if text.len() != 64 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                return refuse(format!(
                    "{key} in the {name} report must be 64 lowercase hex digits"
                ));
            }
            hashes.push(text.to_owned());
        }
        for (k, key) in SIZES[..count].iter().enumerate() {
            let size = match fields[8 + count + k] {
                Json::Int(t) => t.parse().ok().filter(|n| *n > 0),
                _ => None,
            };
            let Some(size) = size else {
                return refuse(format!(
                    "{key} in the {name} report must be a whole number above 0"
                ));
            };
            sizes.push(size);
        }
        let falls = |a: usize, b: usize| sizes[0] > sizes[a] && sizes[a] > sizes[b];
        if !falls(1, 2) || count > 3 && !falls(3, 4) {
            return refuse(format!("the {name} report has impossible sizes"));
        }
        Ok(Self {
            park: park.into(),
            hashes,
            sizes,
        })
    }

    fn matches(&self, other: &Self) -> Result<()> {
        let mut wrong = Vec::new();
        if self.park != other.park {
            wrong.push("park");
        }
        let count = self.hashes.len();
        wrong.extend(
            (0..count)
                .filter(|k| Some(&self.hashes[*k]) != other.hashes.get(*k))
                .map(|k| HASHES[k]),
        );
        wrong.extend(
            (0..count)
                .filter(|k| Some(&self.sizes[*k]) != other.sizes.get(*k))
                .map(|k| SIZES[k]),
        );
        if wrong.is_empty() {
            Ok(())
        } else {
            refuse(format!("the two copies differ: {}", wrong.join(", ")))
        }
    }
}

/// Read this computer's copy again and compare it with another computer's report. A match says that both files are identical. It
/// does not allow online play.
pub fn compare(folder: &Path, peer: &Path, say: &mut Progress) -> Result<Value> {
    let own = folder.join(REPORT);
    if let (Ok(a), Ok(b)) = (own.canonicalize(), peer.canonicalize())
        && a == b
    {
        return refuse("Choose the check from the other build.");
    }
    let local = Report::read(&own, "local")?;
    compare_reports(folder, local, Report::read(peer, "peer")?, say)
}

/// The same with the text of the other computer's report.
pub fn compare_text(folder: &Path, peer: &[u8], say: &mut Progress) -> Result<Value> {
    let local = Report::read(&folder.join(REPORT), "local")?;
    compare_reports(folder, local, Report::parse(peer, "peer")?, say)
}

fn compare_reports(
    folder: &Path,
    local: Report,
    other: Report,
    say: &mut Progress,
) -> Result<Value> {
    local.matches(&other)?;
    // The copy differs from the original game, so only its own size counts here.
    let original = Original {
        sha256: String::new(),
        bytes: local.sizes[0],
    };
    let mut passes = Passes {
        original: &original,
        say,
        note: "",
        done: 0,
        total: local.sizes[0],
    };
    passes.start("Reading your complete game…")?;
    let actual = inspect(
        &folder.join(COPY),
        &local.hashes[0],
        local.sizes[0],
        &local.park,
        &mut passes,
    )?;
    let actual = Report::new(
        &strict::read(&actual.to_string()).map_err(|_| Error::new("unreadable report".into()))?,
        "first",
    )?;
    actual.matches(&other)?;
    let mut out = json!({
        "format": "mssb-park-pair", "version": 1, "match": true, "park": local.park,
        "proof": "matching-reports-only", "approval": "none", "onlinePlay": "not-authorized", "use": "offline-research-only",
    });
    for (k, (hash, size)) in actual.hashes.into_iter().zip(actual.sizes).enumerate() {
        (out[HASHES[k]], out[SIZES[k]]) = (hash.into(), size.into());
    }
    Ok(out)
}

// ---- The whole build -------------------------------------------------------------------------------------------------------------
/// Free space on the drive that holds a folder.
pub fn free_space(folder: &Path) -> Result<u64> {
    // Unlike the standard library, this call needs a long Windows path in its long form.
    let long = folder.canonicalize().unwrap_or_else(|_| folder.into());
    Ok(fs2::available_space(long)?)
}

/// Where the new folder goes, and that it does not exist yet.
fn target(folder: &Path) -> Result<(PathBuf, PathBuf)> {
    let folder = full(folder)?;
    let parent = folder
        .parent()
        .filter(|p| p.is_dir())
        .map(Path::to_path_buf);
    match parent {
        Some(parent) if fs::symlink_metadata(&folder).is_err() && folder.file_name().is_some() => {
            Ok((folder, parent))
        }
        _ => refuse("Use a new folder inside an existing directory."),
    }
}

#[cfg(windows)]
fn on_a_share(folder: &Path) -> bool {
    use std::path::{Component, Prefix};
    matches!(folder.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::UNC(..) | Prefix::VerbatimUNC(..)))
}
#[cfg(not(windows))]
fn on_a_share(_: &Path) -> bool {
    false
}

/// Give the finished files their place in one new folder. Nothing that exists is ever replaced.
fn publish(stage: &Path, folder: &Path) -> Result<()> {
    if fs::create_dir(folder).is_err() {
        return refuse("Use a new folder inside an existing directory.");
    }
    #[cfg(unix)]
    let _ = fs::set_permissions(folder, std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let mut names: Vec<_> = fs::read_dir(stage)?
        .map(|e| e.map(|e| e.file_name()))
        .collect::<std::io::Result<_>>()?;
    names.sort_by_key(|n| (n == COPY, n.clone()));
    let mut placed = Vec::new();
    let result = names.iter().try_for_each(|name| {
        let (from, to) = (stage.join(name), folder.join(name));
        // The folder is new and ours. A hard link cannot replace a file. Drives without links, like many USB sticks, need a move.
        if fs::hard_link(&from, &to).is_err() {
            if fs::symlink_metadata(&to).is_ok() {
                return Err(Error::new(
                    "Something else is writing into the new folder.".into(),
                ));
            }
            fs::rename(&from, &to)?;
        }
        placed.push(to);
        Ok(())
    });
    if let Err(e) = result {
        for file in placed.iter().rev() {
            let _ = fs::remove_file(file);
        }
        let _ = fs::remove_dir(folder);
        return refuse(format!(
            "The finished copy could not be saved. {} Nothing was kept.",
            e.message
        ));
    }
    Ok(())
}

/// Build a wall design into `folder`, which must be new. Gives the build record.
pub fn make(source: &Path, raw: &[u8], folder: &Path, say: &mut Progress) -> Result<Value> {
    let (park, name, changes) = walls::parse(raw)?;
    let changes = walls::real(park, &changes);
    let found = walls::problems(park, &changes);
    if !found.is_empty() {
        return refuse(found.join("\n"));
    }
    if changes.is_empty() {
        return refuse("The wall is stock, so there is nothing to build.");
    }
    let original = Original {
        sha256: SOURCE.into(),
        bytes: DISC_BYTES,
    };
    let design = Design {
        park,
        name: &name,
        changes: &changes,
        raw,
    };
    write_copy(&original, source, &design, folder, say)
}

/// A wall that may be built.
struct Design<'a> {
    park: &'a Wall,
    name: &'a str,
    changes: &'a walls::Changes,
    raw: &'a [u8],
}

fn write_copy(
    original: &Original,
    source: &Path,
    design: &Design,
    folder: &Path,
    say: &mut Progress,
) -> Result<Value> {
    let Design {
        park,
        name,
        changes,
        raw,
    } = *design;
    let (folder, parent) = target(folder)?;
    if on_a_share(&folder) {
        return refuse("Choose a folder on this computer for the new disc.");
    }
    if free_space(&parent)? < original.bytes + (64 << 20) {
        return refuse("Free at least 1.6 GB on the destination drive.");
    }
    let mut passes = Passes {
        original,
        say,
        note: "",
        done: 0,
        total: 5 * original.bytes,
    };
    passes.start("Checking your clean game…")?;
    source_check(source, &mut passes)?;
    let disc = Image::open(source)?;
    passes.start("Building the stadium and checking every wall section…")?;
    let built = wallcheck::build_files(|slot| Ok(disc.park(slot)?.2), park, changes)?;
    let files: Vec<(&Wall, &[u8])> = park
        .files()
        .zip(built.files.iter().map(Vec::as_slice))
        .collect();
    passes.start("Writing a separate game copy and checking the changes…")?;
    let plan = plan(&disc, &files)?;
    drop(disc);

    // A private folder beside the destination, so the last step stays on one drive. It disappears if anything fails.
    let temp = tempfile::Builder::new()
        .prefix(".park-")
        .tempdir_in(&parent)?;
    let work = temp.path().join(COPY);
    let mut file = new_file(&work)?;
    copy_disc(source, &mut file, &mut passes)?;
    apply(&mut file, &plan.changes)?;
    drop(file);
    let iso = compare_disc(source, &work, &plan.changes, &mut passes)?;
    read_back(&work, &files, &plan.programs)?;
    passes.start("Reading back the complete ISO, stadium and collision data…")?;
    let check = inspect(&work, &iso, original.bytes, &park.slug, &mut passes)?;
    let made: Vec<_> = built.files.iter().map(|data| sha256(data)).collect();
    if check["stadiumSha256"] != made[0] {
        return refuse("The stadium on disc does not match the validated design.");
    }
    if made
        .get(1)
        .is_some_and(|hash| check["nightStadiumSha256"] != *hash)
    {
        return refuse("The night stadium on disc does not match the validated design.");
    }
    let mut summary = json!({
        "format": "mssb-offline-build", "version": 1, "use": "offline-only",
        "designSha256": sha256(raw), "park": park.slug, "name": name, "stockSha256": original.sha256, "backdrop": "original",
        "artworkInstalled": false, "copy": check, "geometry": built.report,
        "disc": {
            "isoSha256": iso, "stadiumSha256": made[0], "propsSha256": null,
            "changes": plan.changes.iter().map(|c| json!({"name": c.name, "offset": c.offset, "size": c.new.len()})).collect::<Vec<_>>(),
            "packedBytes": plan.smallest[0],
        },
    });
    if let Some(hash) = made.get(1) {
        summary["disc"]["nightSha256"] = hash.clone().into();
        summary["disc"]["nightPackedBytes"] = plan.smallest[1].into();
    }
    for (name, value) in [(REPORT, &summary["copy"]), (LOG, &summary)] {
        let text =
            serde_json::to_string_pretty(value).map_err(|e| Error::new(e.to_string()))? + "\n";
        new_file(&temp.path().join(name))?.write_all(text.as_bytes())?;
    }
    new_file(&temp.path().join(DESIGN))?.write_all(raw)?;
    publish(temp.path(), &folder)?;
    // It is finished, so stopping now changes nothing.
    let _ = (passes.say)("Verified.", 1.0);
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{made_up, parkfile::ParkFile, paths::real, walls::Changes};

    #[test]
    fn a_file_is_packed_to_exactly_its_space() {
        let data: Vec<u8> = (0..20_000u32)
            .map(|i| if i % 40 < 33 { 3 } else { ((i * i) >> 9) as u8 })
            .collect();
        let smallest = pack_exact(&data, 16_000, 0x40b).unwrap().1;
        for target in [smallest, smallest + 4, smallest + 40, smallest + 1000] {
            let (packed, least) = pack_exact(&data, target / 4 * 4, 0x40b).unwrap();
            assert_eq!((packed.len(), least), (target / 4 * 4, smallest));
        }
        let refused = |target| pack_exact(&data, target, 0x40b).unwrap_err().message;
        assert!(refused(smallest - 4).contains(&format!("needs {smallest} bytes")));
        assert!(refused(1 << 20).contains("cannot be made large enough"));
        assert!(refused(smallest + 2).contains("multiple of 4"));
        assert!(refused(0).contains("multiple of 4"));
    }

    /// A made-up game in a folder with a space and an accent.
    struct Bench {
        _temp: tempfile::TempDir,
        folder: PathBuf,
        source: PathBuf,
        original: Original,
        park: Wall,
        changes: Changes,
    }

    impl Bench {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let folder = real(temp.path()).unwrap().join("Ébène games");
            fs::create_dir(&folder).unwrap();
            let (disc, source, park) = (
                made_up::disc(),
                folder.join("clean gäme.ISO"),
                made_up::wall(),
            );
            fs::write(&source, &disc).unwrap();
            let original = Original {
                sha256: sha256(&disc),
                bytes: disc.len() as u64,
            };
            let changes = park.example("Tall and close").unwrap();
            Self {
                _temp: temp,
                folder,
                source,
                original,
                park,
                changes,
            }
        }
        fn make(&self, name: &str, say: &mut Progress) -> Result<Value> {
            let raw = walls::design(&self.park, "Test", &self.changes);
            let design = Design {
                park: &self.park,
                name: "Test",
                changes: &self.changes,
                raw: raw.as_bytes(),
            };
            write_copy(
                &self.original,
                &self.source,
                &design,
                &self.folder.join(name),
                say,
            )
        }
        fn names(&self) -> Vec<String> {
            let mut names: Vec<_> = fs::read_dir(&self.folder)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    #[test]
    fn a_whole_copy_is_made_read_back_and_compared() {
        let bench = Bench::new();
        let (mut notes, mut last) = (Vec::new(), 0.0);
        let record = bench
            .make("first copy", &mut |note, part| {
                assert!(part >= last && part <= 1.0);
                last = part;
                if notes.last().is_none_or(|n| n != note) {
                    notes.push(note.to_owned());
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(notes.len(), 5, "{notes:?}");
        assert_eq!(last, 1.0);
        let folder = bench.folder.join("first copy");
        let mut files: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        assert_eq!(files, [LOG, DESIGN, REPORT, COPY]);

        // Only the planned places differ from the clean game, and the new wall really is in there.
        let (old, new) = (
            fs::read(&bench.source).unwrap(),
            fs::read(folder.join(COPY)).unwrap(),
        );
        assert_eq!(
            (sha256(&old), sha256(&new)),
            (
                bench.original.sha256.clone(),
                record["copy"]["isoSha256"].as_str().unwrap().into()
            )
        );
        let planned: Vec<(usize, usize)> = record["disc"]["changes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c["offset"].as_u64().unwrap() as usize,
                    c["size"].as_u64().unwrap() as usize,
                )
            })
            .collect();
        assert_eq!(
            planned.len(),
            6,
            "the park by day and at night, main.dol twice, and two modules"
        );
        for (i, _) in old
            .iter()
            .zip(&new)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
        {
            assert!(
                planned
                    .iter()
                    .any(|(at, size)| (*at..at + size).contains(&i)),
                "byte {i}"
            );
        }
        for slot in [0, 1] {
            let park = Image::open(&folder.join(COPY))
                .unwrap()
                .park(slot)
                .unwrap()
                .2;
            let triangles = ParkFile::read(&park).unwrap().collision;
            let top = triangles
                .triangles()
                .flatten()
                .map(|v| -v.at[1])
                .fold(0.0, f64::max);
            assert_eq!(top, 7.5, "file {slot}");
        }
        assert_eq!(
            (
                &record["copy"]["version"],
                &record["copy"]["descriptorCopies"]
            ),
            (&json!(2), &json!(10))
        );
        assert_eq!(
            record["geometry"]["night"]["stadiumSha256"],
            record["copy"]["nightStadiumSha256"]
        );
        assert_eq!(
            record["disc"]["nightSha256"],
            record["copy"]["nightStadiumSha256"]
        );
        assert_ne!(
            record["copy"]["stadiumSha256"],
            record["copy"]["nightStadiumSha256"]
        );

        // Two computers with the same wall agree. Any change is noticed.
        bench.make("second copy", &mut |_, _| Ok(())).unwrap();
        let other = bench.folder.join("second copy");
        let quiet: &mut Progress = &mut |_, _| Ok(());
        assert_eq!(
            compare(&folder, &other.join(REPORT), quiet).unwrap()["match"],
            true
        );
        assert!(
            compare(&folder, &folder.join(REPORT), quiet)
                .unwrap_err()
                .message
                .contains("other build")
        );
        let report = fs::read_to_string(other.join(REPORT)).unwrap();
        let refused = |text: &str, quiet: &mut Progress| {
            compare_text(&folder, text.as_bytes(), quiet)
                .unwrap_err()
                .message
        };
        assert_eq!(
            refused(
                &report.replace(
                    record["copy"]["stadiumSha256"].as_str().unwrap(),
                    &"0".repeat(64)
                ),
                quiet
            ),
            "the two copies differ: stadiumSha256"
        );
        for (from, to, why) in [
            ("mario-stadium", "moon", "missing or extra"),
            ("mario-stadium", "yoshi-park", "missing or extra"),
            (": 10,", ": 5,", "unsupported descriptorCopies"),
            ("nightStadiumBytes", "nightBytes", "missing or extra"),
            ("\"none\"", "\"approved\"", "unsupported approval"),
            ("\"version\": 2", "\"version\": true", "unsupported version"),
            ("\"version\": 2", "\"version\": 1", "Build that copy again"),
            ("isoBytes", "bytes", "missing or extra"),
            ("{", "{\"park\": \"x\",", "not valid JSON"),
        ] {
            assert!(
                refused(&report.replacen(from, to, 1), quiet).contains(why),
                "{why}"
            );
        }
        assert_eq!(
            refused(
                &report.replace(
                    record["copy"]["nightStadiumSha256"].as_str().unwrap(),
                    &"0".repeat(64)
                ),
                quiet
            ),
            "the two copies differ: nightStadiumSha256"
        );
        assert!(refused(&" ".repeat(5000), quiet).contains("too large"));
        let mut broken = new.clone();
        *broken.last_mut().unwrap() ^= 1;
        fs::write(folder.join(COPY), &broken).unwrap();
        assert!(
            compare(&folder, &other.join(REPORT), quiet)
                .unwrap_err()
                .message
                .contains("SHA-256")
        );
    }

    #[test]
    fn nothing_is_replaced_and_failures_leave_nothing() {
        let bench = Bench::new();
        let before = bench.names();
        let quiet: &mut Progress = &mut |_, _| Ok(());
        fs::create_dir(bench.folder.join("taken")).unwrap();
        assert!(
            bench
                .make("taken", quiet)
                .unwrap_err()
                .message
                .contains("new folder")
        );
        assert!(
            bench
                .make("no/such/place", quiet)
                .unwrap_err()
                .message
                .contains("new folder")
        );
        assert!(
            bench
                .make("clean gäme.ISO", quiet)
                .unwrap_err()
                .message
                .contains("new folder")
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(bench.folder.join("nowhere"), bench.folder.join("link"))
                .unwrap();
            assert!(
                bench
                    .make("link", quiet)
                    .unwrap_err()
                    .message
                    .contains("new folder")
            );
            fs::remove_file(bench.folder.join("link")).unwrap();
        }
        fs::remove_dir(bench.folder.join("taken")).unwrap();

        // Stopping at any moment, or a game that is not clean, keeps nothing.
        for stop in [0.0, 0.25, 0.5, 0.7, 0.95] {
            let result = bench.make("stopped", &mut |_, part| {
                if part >= stop {
                    refuse("Stopped.")
                } else {
                    Ok(())
                }
            });
            assert_eq!(result.unwrap_err().message, "Stopped.");
            assert_eq!(bench.names(), before);
        }
        let clean = fs::read(&bench.source).unwrap();
        let mut dirty = clean.clone();
        dirty[0xb400] ^= 1;
        fs::write(&bench.source, &dirty).unwrap();
        assert!(
            bench
                .make("x", quiet)
                .unwrap_err()
                .message
                .contains("differs from the clean")
        );
        fs::write(&bench.source, &clean[1..]).unwrap();
        assert!(
            bench
                .make("x", quiet)
                .unwrap_err()
                .message
                .contains("Select your full, clean")
        );
        fs::write(&bench.source, &clean).unwrap();
        // A game that changes while it is copied is noticed too.
        let source = bench.source.clone();
        let result = bench.make("x", &mut |note, part| {
            if note.starts_with("Writing") && (0.2..0.21).contains(&part) {
                fs::write(&source, &dirty)?;
            }
            Ok(())
        });
        assert!(result.unwrap_err().message.contains("changed while"));
        fs::write(&bench.source, &clean).unwrap();
        assert_eq!(bench.names(), before);
        assert_eq!(
            sha256(&fs::read(&bench.source).unwrap()),
            bench.original.sha256
        );
    }

    /// Reports as an older version wrote them, before a wall was changed at night too.
    #[test]
    fn older_reports_say_what_to_do() {
        let hash = |c: &str| c.repeat(64);
        let old = |park: &str, copies: usize| {
            json!({
                "format": "mssb-park-copy", "version": 1, "game": "GYQE01-r0", "park": park, "descriptorCopies": copies,
                "proof": "iso-contents-only", "approval": "none", "use": "offline-research-only", "isoSha256": hash("a"), "isoBytes": 9000,
                "stadiumSha256": hash("b"), "stadiumBytes": 900, "collisionSha256": hash("c"), "collisionBytes": 90,
            })
            .to_string()
        };
        let read = |text: String| Report::parse(text.as_bytes(), "peer");
        let refused = read(old("mario-stadium", 5)).unwrap_err().message;
        assert_eq!(
            refused,
            "the peer report is from an older version of this tool, which left the night park alone. Build that copy again, then compare"
        );
        // Every other park has one file, so its older reports stay good.
        let yoshi = read(old("yoshi-park", 10)).unwrap();
        assert!(yoshi.matches(&yoshi).is_ok() && yoshi.hashes.len() == 3);
        assert!(read(old("yoshi-park", 10).replace("\"version\":1", "\"version\":2")).is_err());
        for w in walls::walls() {
            assert_eq!(
                night(&w.slug),
                w.night.as_ref().map(|n| n.slot),
                "{}",
                w.slug
            );
        }
    }

    #[test]
    fn a_wrong_byte_in_the_copy_is_noticed() {
        let bench = Bench::new();
        let disc = Image::open(&bench.source).unwrap();
        let read = |slot| Ok(disc.park(slot)?.2);
        let built = wallcheck::build_files(read, &bench.park, &bench.changes).unwrap();
        let files: Vec<_> = bench
            .park
            .files()
            .zip(built.files.iter().map(Vec::as_slice))
            .collect();
        let plan = plan(&disc, &files).unwrap();
        let clean = fs::read(&bench.source).unwrap();
        let work = bench.folder.join("work.iso");
        let quiet: &mut Progress = &mut |_, _| Ok(());
        let mut passes = Passes {
            original: &bench.original,
            say: quiet,
            note: "",
            done: 0,
            total: 1,
        };
        let mut good = clean.clone();
        for c in &plan.changes {
            good[c.offset as usize..c.offset as usize + c.new.len()].copy_from_slice(&c.new);
        }
        fs::write(&work, &good).unwrap();
        assert_eq!(
            compare_disc(&bench.source, &work, &plan.changes, &mut passes).unwrap(),
            sha256(&good)
        );
        read_back(&work, &files, &plan.programs).unwrap();
        // A night file that kept its old wall is noticed.
        let stale = [files[0], (files[1].0, &read(1).unwrap()[..])];
        assert!(read_back(&work, &stale, &plan.programs).is_err());
        let inside = plan.changes[0].offset as usize;
        for at in [0, inside - 1, inside, inside + 9, clean.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 0x40;
            fs::write(&work, &bad).unwrap();
            assert!(
                compare_disc(&bench.source, &work, &plan.changes, &mut passes).is_err(),
                "byte {at}"
            );
        }
        fs::write(&work, &good[..good.len() - 1]).unwrap();
        assert!(compare_disc(&bench.source, &work, &plan.changes, &mut passes).is_err());

        // An entry that is missing or found once too often means the disc is not what it seems.
        let mut odd = clean.clone();
        let entry = disc.dol.desc(STADIUM_FILES, 0).unwrap().bytes();
        let place = find(&odd, &entry)[0];
        odd[place + 32..place + 48].copy_from_slice(&entry);
        fs::write(&work, &odd).unwrap();
        let odd = Image::open(&work).unwrap();
        assert!(super::plan(&odd, &files).is_err_and(|e| e.message.contains("descriptors")));
    }
}
