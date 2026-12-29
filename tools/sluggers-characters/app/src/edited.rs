//! Voices that a person changed: reads their .wav files, finds out which voice each one replaces, and brings it into the form of the game.
//! Only whole numbers, because every player of an online game must get the same bytes from the same files.
use crate::adpcm;
use crate::bytes::*;
use crate::export;
use crate::fail::*;
use crate::names::NAMES;
use crate::sounds::{VOICES, Voices, Wave};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The longest voice of Super Sluggers has 2.4 seconds.
pub const LONGEST: usize = 5;
/// No five seconds of any form that we read are bigger.
const BIGGEST: u64 = 64 << 20;
/// Shorter ones get silence at the end.
const SHORTEST: usize = 448;
/// Names of the iron bat's sounds, as `Voices::export` writes them.
const IRON: [&str; 3] = ["iron_bat_bunt", "iron_bat_hit", "iron_bat_perfect_hit"];
/// The last of `VOICES`: exported, but Superstar Baseball has no moment for it.
const UNUSED: usize = 11;

/// Samples of one channel. Full scale is 1 << 23.
#[derive(Debug, PartialEq)]
pub struct Sound {
    pub rate: usize,
    pub x: Vec<i32>,
}

fn le(b: &[u8], o: usize, n: usize) -> usize {
    b[o..o + n].iter().rev().fold(0, |v, x| v << 8 | *x as usize)
}
/// Reads a .wav file. The messages go behind the name of the file.
pub fn wav(b: &[u8]) -> Res<Sound> {
    let starts = |t: &[u8]| b.starts_with(t);
    let other = match b {
        [] => return input("the file is empty."),
        _ if starts(b"ID3") || (b.len() > 1 && b[0] == 0xFF && b[1] >= 0xE0) => "an MP3 file",
        _ if starts(b"OggS") => "an Ogg file",
        _ if starts(b"fLaC") => "a FLAC file",
        _ if starts(b"FORM") => "an AIFF file",
        _ if b.get(4..8) == Some(b"ftyp") => "an MP4 or M4A file",
        _ if starts(b"RF64") || starts(b"BW64") => "a WAV file of the kind for more than 4 GB",
        _ if starts(b"RIFF") && b.get(8..12) == Some(b"WAVE") => "",
        _ => return input("this is not a WAV file."),
    };
    if !other.is_empty() {
        return input(format!("this is {other}, whatever its name says. Save it as WAV, 16 bits."));
    }
    let (mut form, mut data, mut o) = (None, None, 12);
    while o + 8 <= b.len() {
        let (id, size, from) = (&b[o..o + 4], le(b, o + 4, 4), o + 8);
        // programs that write into a pipe do not know the size
        let size = if id == b"data" && size == 0xFFFF_FFFF { b.len() - from } else { size };
        if size > b.len() - from {
            if id == b"data" || form.is_none() {
                return input("the file is cut off or damaged. Save it again.");
            }
            break;
        }
        let part = &b[from..from + size];
        match id {
            b"fmt " => form = form.or(Some(part)),
            b"data" => data = data.or(Some(part)),
            _ => {}
        }
        o = from + size;
        // a part of odd size has a zero behind it. Some programs forget that
        let forgotten = b.get(o..o + 4).is_some_and(|x| x.iter().all(|c| (0x20..0x7F).contains(c)));
        if size % 2 == 1 && !forgotten {
            o += 1;
        }
    }
    let (Some(f), Some(data)) = (form.filter(|f| f.len() >= 16), data) else { return input("the file has no complete header or no sound in it. Save it again.") };
    let (mut kind, channels, rate, step, bits) = (le(f, 0, 2), le(f, 2, 2), le(f, 4, 4), le(f, 12, 2), le(f, 14, 2));
    if kind == 0xFFFE {
        // "extensible": the kind is the start of a long number
        if f.len() < 40 || f[26..40] != [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71] {
            return input("the header of the file is damaged or of an unknown kind. Save it as WAV, 16 bits.");
        }
        kind = le(f, 24, 2);
    }
    if !matches!((kind, bits), (1, 8 | 16 | 24 | 32) | (3, 32 | 64)) {
        let what = if matches!(kind, 1 | 3) { format!("it has {bits} bits per sample") } else { format!("the sound inside is compressed (kind {kind})") };
        return input(format!("{what}, which this program does not read. Save it as WAV, 16 bits (\"PCM\")."));
    }
    if !(1..=2).contains(&channels) {
        return input(format!("it has {channels} channels. Save it as mono or stereo."));
    }
    if step != channels * bits / 8 || !(4000..=384_000).contains(&rate) {
        return input("the header of the file is damaged. Save it again.");
    }
    let count = data.len() / step;
    if count == 0 {
        return input("there is no sound in the file.");
    }
    if count > LONGEST * rate {
        let tenths = count * 10 / rate;
        return input(format!("it is {}.{} seconds long. A voice may have {LONGEST} seconds at most.", tenths / 10, tenths % 10));
    }
    let one = |b: &[u8]| -> Option<i32> {
        Some(match (kind, b.len()) {
            (1, 1) => (b[0] as i32 - 128) << 16,
            (1, 2) => (i16::from_le_bytes([b[0], b[1]]) as i32) << 8,
            (1, 3) => i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8,
            (1, _) => ((le(b, 0, 4) as u32 as i32 as i64 + 128) >> 8) as i32,
            (_, 4) => fraction(le(b, 0, 4) as u64, 8, 23)?,
            _ => fraction(le(b, 0, 8) as u64, 11, 52)?,
        })
    };
    let mut x = Vec::with_capacity(count);
    for frame in data.chunks_exact(step) {
        let mut sum = 0;
        for s in frame.chunks_exact(bits / 8) {
            let Some(v) = one(s) else { return input("there are values in the file that are no sound (infinite or \"not a number\"). Save it again.") };
            sum += v;
        }
        x.push(if channels == 2 { (sum + 1) >> 1 } else { sum });
    }
    Ok(Sound { rate, x })
}
/// The bits of a floating-point number, as a whole number with 1.0 = 1 << 23. At most eight times full scale.
fn fraction(v: u64, exponent: u32, mantissa: u32) -> Option<i32> {
    let top = (1u64 << exponent) - 1;
    let e = v >> mantissa & top;
    if e == top {
        return None;
    }
    let m = v & ((1 << mantissa) - 1) | if e > 0 { 1 << mantissa } else { 0 };
    let down = (top >> 1) as i64 + mantissa as i64 - 23 - e.max(1) as i64;
    let n = match down {
        ..=0 => m.checked_shl(-down as u32).filter(|n| -down < 8 && n >> -down == m).unwrap_or(u64::MAX),
        1..=60 => (m + (1 << (down - 1))) >> down,
        _ => 0,
    };
    let n = n.min(1 << 26) as i32;
    Some(if v >> (mantissa + exponent) & 1 == 1 { -n } else { n })
}

/// The filter reaches over so many zeros of the sine on each side, with so many steps between two of them.
const ZEROS: usize = 64;
const STEPS: usize = 512;
/// pi and 1, times 2^60
const PI: i128 = 3_622_009_729_038_561_421;
const UNIT: i128 = 1 << 60;
/// Cosine of pi * n / d, times 2^60.
fn cosine(n: usize, d: usize) -> i128 {
    let n = n % (2 * d);
    let n = if n > d { 2 * d - n } else { n };
    if 2 * n > d {
        return -cosine(d - n, d);
    }
    let a = PI * n as i128 / d as i128;
    let square = (a * a) >> 60;
    let (mut term, mut sum) = (UNIT, UNIT);
    for i in 1..14 {
        term = -((term * square) >> 60) / ((2 * i - 1) * 2 * i);
        sum += term;
    }
    sum
}
/// One half of the filter: sin(x)/x under a Blackman-Harris window, times 2^30.
fn filter() -> &'static [i64] {
    static TABLE: OnceLock<Vec<i64>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let all = ZEROS * STEPS;
        let value = |k: usize| {
            // the sine is the cosine a quarter turn earlier
            let sine = cosine(2 * k + 3 * STEPS, 2 * STEPS);
            let wave = if k == 0 { 1 << 30 } else { (sine << 30) * STEPS as i128 / (PI * k as i128) };
            let window = (35875 * UNIT + 48829 * cosine(k, all) + 14128 * cosine(2 * k, all) + 1168 * cosine(3 * k, all)) / 100_000;
            ((wave * window) >> 60) as i64
        };
        (0..all).map(value).chain([0, 0]).collect()
    })
}
/// Another number of samples per second. Keeps everything up to 0.44 of the lower rate and nothing above half of it.
pub fn resample(x: &[i32], from: usize, to: usize) -> Vec<i32> {
    if from == to {
        return x.to_vec();
    }
    let t = filter();
    // how far one sample is in the table, times 2^32
    let step = ((STEPS as u128 * 94 * from.min(to) as u128) << 32) / (100 * from as u128);
    let (step, end) = (step as u64, ((ZEROS * STEPS) as u64) << 32);
    let one = |n: usize| {
        let (at, rest) = (n * from / to, (n * from % to) as u64);
        let near = rest * step / to as u64;
        let (mut sum, mut weight) = (0i128, 0i64);
        for (mut p, mut i, by) in [(near, at as isize, -1), (step - near, at as isize + 1, 1)] {
            while p < end {
                let (k, part) = ((p >> 32) as usize, (p >> 16 & 0xFFFF) as i64);
                let w = t[k] + (((t[k + 1] - t[k]) * part) >> 16);
                weight += w;
                if let Some(v) = usize::try_from(i).ok().and_then(|i| x.get(i)) {
                    sum += (w * *v as i64) as i128;
                }
                p += step;
                i += by;
            }
        }
        (sum + weight as i128 / 2).div_euclid(weight as i128) as i32
    };
    (0..(x.len() * to).div_ceil(from)).map(one).collect()
}
/// The samples as the game has them, and how many were too loud for 16 bits.
pub fn samples(s: &Sound, rate: usize) -> (Vec<i16>, usize) {
    let all = resample(&s.x, s.rate, rate).into_iter().map(|v| (v + 128) >> 8);
    let mut over = 0;
    let pcm = all.map(|v| {
        i16::try_from(v).unwrap_or_else(|_| {
            over += 1;
            if v < 0 { i16::MIN } else { i16::MAX }
        })
    });
    (pcm.collect(), over)
}
/// A sound that starts or stops at full height clicks. Such an end gets a short fade: 2 ms at the start, 5 ms at the end.
fn soften(pcm: &mut [i16], rate: usize) {
    let n = pcm.len();
    let loud = |p: &[i16]| p.iter().any(|v| v.unsigned_abs() > 300);
    let (first, last) = (loud(&pcm[..n.min(8)]), loud(&pcm[n - n.min(8)..]));
    let fade = |v: &mut i16, i: usize, of: usize| *v = (*v as i64 * i as i64 / of as i64) as i16;
    if first {
        let of = (rate / 500).min(n / 2);
        (0..of).for_each(|i| fade(&mut pcm[i], i, of));
    }
    if last {
        let of = (rate / 200).min(n / 2);
        (0..of).for_each(|i| fade(&mut pcm[n - 1 - i], i, of));
    }
}
/// How loud the loudest tenth of a second is: the mean of the squares.
pub fn loudness(pcm: &[i16], rate: usize) -> u64 {
    let square = |i: usize| (pcm[i] as i64 * pcm[i] as i64) as u64;
    let n = (rate / 10).clamp(1, pcm.len().max(1));
    let (mut sum, mut most) = (0, 0);
    for i in 0..pcm.len() {
        sum += square(i);
        if i >= n {
            sum -= square(i - n);
        }
        most = most.max(sum);
    }
    most / n as u64
}
/// How many decibels `a` is above `b`, rounded down.
fn decibels(a: u64, b: u64) -> usize {
    let (a, mut b, mut n) = (a as u128 * 1_000_000, b.max(1) as u128 * 1_000_000, 0);
    while b * 1259 / 1000 <= a {
        b = b * 1259 / 1000;
        n += 1;
    }
    n
}
/// What the person should know about a changed voice.
fn warn(old: &[i16], new: &[i16], over: usize, rate: usize) -> Vec<String> {
    let (a, b) = (loudness(old, rate), loudness(new, rate));
    let mut out = vec![];
    if b == 0 {
        out.push("is silent.".into());
    } else if decibels(b, a) >= 6 {
        out.push(format!("is much louder than the original, by about {} decibels.", decibels(b, a)));
    } else if decibels(a, b) >= 6 {
        out.push(format!("is much quieter than the original, by about {} decibels.", decibels(a, b)));
    }
    if over > 9 {
        out.push(format!("is too loud for the game: {over} samples were cut off, which can crackle. Make it quieter."));
    }
    out
}

/// Which voice a file name stands for.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    /// "74_funky_kong/sounds/throw.wav"
    pub file: String,
    pub character: usize,
    pub family: usize,
    /// 0 to 11 in `Voices::waves`, from 12 on in `Voices::bat`.
    pub voice: usize,
}
/// The names that `export` gives to the voices of a character.
pub fn places(character: usize, v: &Voices) -> Vec<Place> {
    let names = VOICES.iter().map(|x| x.1).chain(IRON.into_iter().take(v.bat.len()));
    names.enumerate().map(|(voice, n)| Place { file: format!("{}/sounds/{n}.wav", export::key(character)), character, family: v.family, voice }).collect()
}
/// The place of every file. Big and small letters are the same. A name that fits nowhere is an error.
pub fn assign(found: &[String], places: &[Place]) -> Res<Vec<usize>> {
    let (mut out, mut wrong, mut seen) = (vec![], vec![], BTreeMap::new());
    for f in found {
        let low = f.to_lowercase();
        if let Some(other) = seen.insert(low.clone(), f) {
            return input(format!("{other} and {f} are the same name for Windows and macOS. Delete one of them."));
        }
        match places.iter().position(|p| p.file == low) {
            Some(i) => out.push(i),
            None => wrong.push(format!("{f}: {}", hint(&low, places))),
        }
    }
    let more = wrong.len().saturating_sub(5);
    wrong.truncate(5);
    match (wrong.is_empty(), more) {
        (true, _) => Ok(out),
        (_, 0) => input(wrong.join("\n")),
        _ => input(format!("{}\nand {more} more.", wrong.join("\n"))),
    }
}
fn hint(f: &str, places: &[Place]) -> String {
    if places.iter().any(|p| p.file.ends_with(&format!("/{f}"))) {
        return "choose the folder that holds the characters' folders, not a folder inside it.".into();
    }
    if let Some(p) = places.iter().find(|p| f.ends_with(&format!("/{}", p.file))) {
        return format!("choose the folder {} inside the one that you chose.", &f[..f.len() - p.file.len() - 1]);
    }
    match places.iter().map(|p| (distance(f, &p.file), &p.file)).min() {
        Some((d, name)) if d <= 12 => format!("no voice has this name. Did you mean {name}? Other .wav files must not be in this folder."),
        _ => "no voice has this name. Names look like 74_funky_kong/sounds/throw.wav, exactly as the export writes them. Other .wav files must not be in this folder.".into(),
    }
}
/// How many letters must be put in, taken out or changed.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut before = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let same = before + (x != *y) as usize;
            before = row[j + 1];
            row[j + 1] = same.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
/// All .wav files under `dir`, with / between folders, in a fixed order.
fn files(dir: &Path) -> Res<Vec<String>> {
    let (mut out, mut left, mut seen) = (vec![], vec![(dir.to_path_buf(), String::new(), 0)], 0);
    while let Some((folder, name, depth)) = left.pop() {
        let cannot = |e: std::io::Error| Fail::Input(format!("Cannot read {}: {e}", folder.display()));
        for e in std::fs::read_dir(&folder).map_err(cannot)? {
            let e = e.map_err(cannot)?;
            let n = e.file_name().to_string_lossy().into_owned();
            seen += 1;
            if seen > 20_000 {
                return input(format!("There are too many files in {}. Choose the folder with the exported characters.", dir.display()));
            }
            // macOS and others put hidden files next to ours
            if n.starts_with('.') {
                continue;
            }
            let path = format!("{name}{n}");
            if e.file_type().map_err(cannot)?.is_dir() {
                if depth < 5 {
                    left.push((e.path(), format!("{path}/"), depth + 1));
                }
                continue;
            }
            match n.to_lowercase().rsplit_once('.').map_or("", |x| x.1) {
                "wav" => out.push(path),
                "mp3" | "ogg" | "opus" | "flac" | "m4a" | "aac" | "wma" | "aif" | "aiff" | "wave" => {
                    return input(format!("{path}: only files with the ending .wav are used. Save it as WAV, 16 bits."));
                }
                _ => {}
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The folder that the person named, before anything slow starts.
pub fn folder(name: Option<&str>, own_voices: bool) -> Res<Option<PathBuf>> {
    let Some(dir) = name.filter(|n| !n.is_empty()).map(PathBuf::from) else { return Ok(None) };
    if !own_voices {
        return input("Edited sounds need the characters' own voices. Leave out one of the two: the edited sounds, or the mod without voices.");
    }
    if !dir.is_dir() {
        return input(format!("There is no folder {} with edited sounds.", dir.display()));
    }
    Ok(Some(dir))
}

/// What a folder of voices gives.
#[derive(Default, Debug)]
pub struct Edited {
    /// The changed voices: (family, number as in `Place`).
    pub waves: BTreeMap<(usize, usize), Wave>,
    /// The files they come from.
    pub files: Vec<String>,
    /// Files that are the same as the original.
    pub same: usize,
    /// For the person.
    pub notes: Vec<String>,
}
impl Edited {
    /// Puts the changed voices of this family in. All others stay as they are on the disc.
    pub fn put(&self, v: &mut Voices) {
        for ((_, n), w) in self.waves.range((v.family, 0)..(v.family + 1, 0)) {
            let old = if *n < VOICES.len() { v.waves.get_mut(*n) } else { v.bat.get_mut(n - VOICES.len()) };
            if let Some(old) = old {
                *old = w.clone();
            }
        }
    }
    /// Names of the changed voices of a family, such as "happy".
    pub fn names(&self, family: usize) -> Vec<&'static str> {
        let all: Vec<&str> = VOICES.iter().map(|x| x.1).chain(IRON).collect();
        self.waves.range((family, 0)..(family + 1, 0)).map(|((_, n), _)| all[*n]).collect()
    }
    /// Eight signs that are the same for two players with the same changed voices. None if nothing was changed.
    pub fn code(&self) -> Option<String> {
        let mut o = Out::default();
        for ((family, voice), w) in &self.waves {
            o.w(*family).w(*voice).w(w.rate).w(w.samples).w(w.data.len());
            w.coefficients.iter().for_each(|c| {
                o.h(*c as u16 as usize);
            });
            o.bytes(&w.data);
        }
        (!o.is_empty()).then(|| sha(&o.0)[..8].to_uppercase())
    }
}

/// Reads a folder as `export` writes it. `chosen`: the characters of the mod, as folder numbers of Super Sluggers. `voices` gives the
/// originals of a character. Files that are missing or equal to the original change nothing.
pub fn read(dir: &Path, chosen: &[usize], voices: &dyn Fn(usize) -> Res<Voices>) -> Res<Edited> {
    let found = files(dir)?;
    if found.is_empty() {
        return input(format!("There are no .wav files in {}. Export the characters with their sounds first, then change the files there.", dir.display()));
    }
    let tops: BTreeSet<String> = found.iter().filter_map(|f| Some(f.split_once('/')?.0.to_lowercase())).collect();
    let there = NAMES.iter().map(|n| n.0).filter(|n| tops.contains(&export::key(*n)));
    let originals: BTreeMap<usize, Voices> = there.chain(chosen.iter().copied()).collect::<BTreeSet<_>>().into_iter().map(|n| Ok((n, voices(n)?))).collect::<Res<_>>()?;
    let families: BTreeSet<usize> = chosen.iter().map(|n| originals[n].family).collect();
    let list: Vec<Place> = originals.iter().flat_map(|(n, v)| places(*n, v)).collect();
    let mut out = Edited::default();
    // where a changed voice came from, and its samples
    let mut taken: BTreeMap<(usize, usize), (&str, Vec<i16>)> = BTreeMap::new();
    for (f, at) in found.iter().zip(assign(&found, &list)?) {
        let p = &list[at];
        let path = dir.join(f);
        let cannot = |e: std::io::Error| Fail::Input(format!("Cannot read {}: {e}", path.display()));
        if std::fs::metadata(&path).map_err(cannot)?.len() > BIGGEST {
            return input(format!("{f}: the file is too big. A voice may have {LONGEST} seconds at most."));
        }
        let sound = wav(&std::fs::read(&path).map_err(cannot)?).map_err(|e| if let Fail::Input(m) = e { Fail::Input(format!("{f}: {m}")) } else { e })?;
        let v = &originals[&p.character];
        let old = v.waves.iter().chain(&v.bat).nth(p.voice).ok_or_else(|| Fail::Fault(format!("{f} has no original")))?;
        let (mut pcm, over) = samples(&sound, old.rate);
        let before = old.unpack();
        if pcm == before {
            out.same += 1;
            continue;
        }
        if !families.contains(&p.family) {
            out.notes.push(format!("{f} was changed, but this character is not in the mod. It is left out."));
            continue;
        }
        if p.voice == UNUSED {
            out.notes.push(format!("{f} was changed, but Mario Superstar Baseball never plays this voice. It is left out."));
            continue;
        }
        if let Some((other, theirs)) = taken.get(&(p.family, p.voice)) {
            if *theirs == pcm {
                continue;
            }
            return input(format!("{other} and {f} are different, but these characters share one voice. Change only one of them, or make both the same."));
        }
        taken.insert((p.family, p.voice), (f, pcm.clone()));
        out.notes.extend(warn(&before, &pcm, over, old.rate).into_iter().map(|w| format!("{f} {w}")));
        soften(&mut pcm, old.rate);
        pcm.resize(pcm.len().max(SHORTEST), 0);
        let (coefficients, data) = adpcm::encode(&pcm, &old.coefficients);
        out.waves.insert((p.family, p.voice), Wave { name: old.name.clone(), group: old.group.clone(), rate: old.rate, samples: pcm.len(), coefficients, data });
        out.files.push(f.clone());
    }
    Ok(out)
}
