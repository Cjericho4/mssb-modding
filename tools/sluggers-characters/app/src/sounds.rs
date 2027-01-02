//! The voices. Mario Super Sluggers keeps every sound in one archive, MY2.brsar. Each character family has twelve voices there, and the
//! program of the game says which: a table of families per character, and a table of sounds per family. Both games store voices as
//! DSP-ADPCM (8 bytes = 14 samples), so the packed bytes go into Mario Superstar Baseball as they are.
use crate::adpcm;
use crate::bytes::*;
use crate::fail::*;
use serde_json::{Value, json};

/// The twelve voices of a family in the order of the Wii program's table: number in the sound's name, our name for it, and the number that
/// Superstar Baseball uses for the same moment. How they were matched: DEVELOPING.md.
pub const VOICES: [(u8, &str, Option<usize>); 12] = [
    (1, "happy", Some(0)),
    (3, "charge", Some(2)),
    (4, "annoyed", Some(3)),
    (5, "strikeout_cheer", Some(4)),
    (6, "throw", Some(5)),
    (7, "perfect_pitch", Some(6)),
    (8, "win", Some(7)),
    (10, "lose", Some(9)),
    (11, "hurt", Some(10)),
    (12, "burnt", Some(11)),
    (13, "picked", None),
    (14, "unused", None),
];
const PICKED: usize = 10;
/// The ball on the bat of characters with an iron bat: bunt, normal hit, perfect hit.
const IRON: [&str; 3] = ["bb_hit_iron_b", "bb_hit_iron_m", "bb_hit_iron_l"];
/// Families that play them in Super Sluggers and are new in Superstar Baseball: Kritter and King K. Rool.
const WITH_IRON: [&str; 2] = ["kurittar", "Kk"];

/// Numbers of our groups, FX, macros and samples. The game's own end at 0x36, 0x330 and 0x810.
const GROUP: usize = 0x100;
const FIRST: usize = 0x2000;
/// FX, macro and sample number of a voice: the same for all three. `code` = the game's number for the moment, 0 to 11.
pub fn number(family: usize, code: usize) -> usize {
    FIRST + family * 32 + code
}
/// ... of the voice on the team screen, and the first of the iron bat.
pub const PICK: usize = 12;
pub const BAT: usize = 13;

/// Leaves what is below 85 Hz, at 32000 samples a second (Butterworth, second order).
fn low_pass(samples: &mut [f64]) {
    const B: f64 = 6.882282812428994e-05;
    const A: [f64; 2] = [-1.976398260952622, 0.9766735522651192];
    let ([mut x1, mut x2], [mut y1, mut y2]) = ([0.0; 2], [0.0; 2]);
    for s in samples {
        let y = B * (*s + 2.0 * x1 + x2) - A[0] * y1 - A[1] * y2;
        (x2, x1, y2, y1) = (x1, *s, y1, y);
        *s = y;
    }
}

/// One recording: packed bytes, and what is needed to unpack them.
#[derive(Clone, Debug)]
pub struct Wave {
    pub name: String,
    /// The archive's own group.
    pub group: String,
    pub rate: usize,
    pub samples: usize,
    pub coefficients: [i16; 16],
    pub data: Vec<u8>,
}
impl Wave {
    pub fn unpack(&self) -> Vec<i16> {
        let (mut out, mut h1, mut h2) = (Vec::with_capacity(self.samples + 14), 0i64, 0i64);
        for f in self.data.chunks(8) {
            let (scale, k) = (f[0] & 15, (f[0] >> 4 & 7) as usize);
            let (c1, c2) = (self.coefficients[k * 2] as i64, self.coefficients[k * 2 + 1] as i64);
            for i in 0..14 {
                let b = f.get(1 + i / 2).copied().unwrap_or(0);
                let n = (if i % 2 == 0 { b as i8 >> 4 } else { (b << 4) as i8 >> 4 }) as i64;
                let v = (((n << scale) << 11) + 1024 + c1 * h1 + c2 * h2) >> 11;
                let v = v.clamp(-32768, 32767);
                out.push(v as i16);
                (h2, h1) = (h1, v);
            }
        }
        out.truncate(self.samples);
        out
    }
    /// The same recording with less deep bass (below 85 Hz a quarter of `times`) and more of the rest (`times`). A slow gain keeps the peaks
    /// below the limit, so nothing is cut off. After 0.14 s it fades, half every 0.08 s: beats that overlap would reach the limit together.
    /// For 32000 samples a second. Only + - * / and written-out numbers, so every computer finds the same bytes.
    pub fn rebalanced(&self, times: f64) -> Wave {
        const PEAK: f64 = 31500.0;
        /// 5 ms
        const NEAR: usize = 160;
        const HOLD: usize = 4480;
        const FADE: f64 = 0.9997292760349417;
        let dry: Vec<f64> = self.unpack().into_iter().map(f64::from).collect();
        // forwards and backwards, so that the bass stays where it was in time
        let mut bass = dry.clone();
        bass.resize(dry.len() + 400, 0.0);
        for _ in 0..2 {
            low_pass(&mut bass);
            bass.reverse();
        }
        let wet: Vec<f64> = dry.iter().zip(&bass).map(|(x, b)| times * (x - b + b / 4.0)).collect();
        let near = |i: usize| i.saturating_sub(NEAR)..(i + NEAR + 1).min(wet.len());
        let gain: Vec<f64> = (0..wet.len()).map(|i| PEAK / wet[near(i)].iter().fold(PEAK, |m, x| m.max(x.abs()))).collect();
        let mut fade = 1.0;
        let level = |(i, x): (usize, &f64)| {
            if i > HOLD {
                fade *= FADE;
            }
            (x * fade * gain[near(i)].iter().sum::<f64>() / near(i).len() as f64).round() as i16
        };
        let pcm: Vec<i16> = wet.iter().enumerate().map(level).collect();
        let (coefficients, data) = adpcm::encode(&pcm, &self.coefficients);
        Wave { name: self.name.clone(), group: self.group.clone(), coefficients, data, ..*self }
    }
    /// A .wav file, 16 bits, one channel.
    pub fn wav(&self) -> Vec<u8> {
        let pcm = self.unpack();
        let le = |v: usize| (v as u32).to_le_bytes();
        let mut o =
            [&b"RIFF"[..], &le(36 + pcm.len() * 2), b"WAVEfmt ", &le(16), &[1, 0, 1, 0], &le(self.rate), &le(self.rate * 2), &[2, 0, 16, 0], b"data", &le(pcm.len() * 2)].concat();
        o.extend(pcm.iter().flat_map(|v| v.to_le_bytes()));
        o
    }
}

/// Sound memory for the voices of 18 characters: 8,387,328 bytes, without the sounds of every match (174,144 and 4,254,368) and those of the
/// biggest stadium (294,112).
const MATCH: usize = 3_664_704;
/// Room for new voices in the menus. Free are 3 MB of sound memory and 6 MB of main memory.
const MENU: usize = 1 << 20;
/// Do these voices fit, whoever plays? `new`: with the names of the characters. `stock`: sizes of the game's own voice files. The worst match has 18 characters with the biggest files.
/// `more`: bytes that the sounds of the stadiums need on top.
pub fn fit(new: &[(String, &Voices)], stock: &[usize], more: usize) -> Res<()> {
    let room = MATCH - more;
    let largest = stock.iter().copied().max().unwrap_or(0);
    let mut sizes = vec![];
    for (who, v) in new {
        let size = v.file().len();
        if size > largest {
            return input(format!(
                "The voices of {} are too long: {} KB together, and there is room for {} KB (about {} seconds). Shorten your edited sounds.",
                who,
                size / 1024,
                largest / 1024,
                largest / 8 * 14 / 32000
            ));
        }
        sizes.push(size);
    }
    sizes.extend(stock);
    sizes.sort_unstable_by(|a, b| b.cmp(a));
    let (all, picked) = (sizes.iter().take(18).sum::<usize>(), new.iter().map(|v| v.1.waves[PICKED].data.len()).sum::<usize>());
    if all > room {
        return input(format!("Your edited sounds are too long: together, the voices of a match would be {} KB too big for the game's sound memory.", (all - room).div_ceil(1024)));
    }
    if picked > MENU {
        return input("Your edited sounds for the team screen (\"picked\") are too long: together they may have about 55 seconds.");
    }
    Ok(())
}

/// The sound archive of Super Sluggers (a "BRSAR" file).
pub struct Archive {
    b: Vec<u8>,
    symbols: usize,
    info: usize,
    /// Per file number: the group, the places of its description and of its recordings.
    files: Vec<Option<(String, usize, usize)>>,
}
impl Archive {
    pub fn read(b: Vec<u8>) -> Res<Archive> {
        let start = |i: usize| b.get(0x10 + 8 * i..0x14 + 8 * i).map(|x| u32be(x, 0) as usize + 8).filter(|x| x + 64 < b.len());
        let (Some(symbols), Some(info), true) = (start(0), start(1), b.starts_with(b"RSAR")) else {
            return input("MY2.brsar is not the sound archive of Mario Super Sluggers.");
        };
        let mut a = Archive { symbols, info, files: vec![], b };
        a.files = vec![None; a.table(3).len()];
        for g in a.table(4) {
            let (name, from, waves) = (a.name(a.at(g)), a.at(g + 16), a.at(g + 24));
            for item in a.list(a.reference(g + 32)) {
                let (file, head, wave) = (a.at(item), a.at(item + 4), a.at(item + 12));
                if let Some(f @ None) = a.files.get_mut(file) {
                    *f = Some((name.clone(), from + head, waves + wave));
                }
            }
        }
        Ok(a)
    }
    /// Reading outside of the archive gives zeros: a damaged file is found by its checksum, not here.
    fn at(&self, o: usize) -> usize {
        self.b.get(o..o + 4).map_or(0, |b| u32be(b, 0) as usize)
    }
    fn reference(&self, o: usize) -> usize {
        self.info + self.at(o + 4)
    }
    fn list(&self, o: usize) -> Vec<usize> {
        (0..self.at(o).min(0x10000)).map(|i| self.reference(o + 4 + 8 * i)).collect()
    }
    /// 0 sounds, 3 files, 4 groups
    fn table(&self, n: usize) -> Vec<usize> {
        self.list(self.reference(self.info + 8 * n))
    }
    fn name(&self, i: usize) -> String {
        let o = self.symbols + self.at(self.symbols + self.at(self.symbols) + 4 + 4 * i);
        self.b.get(o..).unwrap_or(&[]).iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
    }
    pub fn find(&self, name: &str) -> Res<Wave> {
        let n = self.table(0).iter().position(|s| self.name(self.at(*s)) == name);
        n.map_or_else(|| fault(format!("there is no sound {name}")), |n| self.wave(n))
    }
    /// The recording of sound number `n`.
    pub fn wave(&self, n: usize) -> Res<Wave> {
        let Some(&s) = self.table(0).get(n) else { return fault(format!("there is no sound {n}")) };
        let name = self.name(self.at(s));
        let Some(Some((group, data, waves))) = self.files.get(self.at(s + 4)) else { return fault(format!("the sound {name} has no file")) };
        let index = self.at(self.reference(s + 24));
        // the description (RWSD): sound -> note -> number of the recording; then the recordings (RWAR) -> one of them (RWAV)
        let d = data + self.at(data + 16) + 8;
        let sound = d + self.at(d + 8 + 8 * index);
        let note = d + self.at(d + self.at(sound + 20) + 8);
        let t = waves + self.at(waves + 16) + 8;
        let w = waves + self.at(waves + 24) + self.at(t + 8 + 12 * self.at(note));
        let (i, data) = (w + self.at(w + 16) + 8, w + self.at(w + 24) + 8);
        let head = self.b.get(i..i + 16).ok_or_else(|| Fail::Fault(format!("the sound {name} is cut off")))?;
        // the second one says if it repeats. That is lost here
        if (head[0], head[2]) != (2, 1) || head[1] > 1 {
            return fault(format!("the sound {name} has another form than expected"));
        }
        let (rate, nibbles) = ((head[3] as usize) << 16 | u16be(head, 4) as usize, at(head, 12));
        let samples = nibbles / 16 * 14 + (nibbles % 16).saturating_sub(2);
        let channel = i + self.at(i + self.at(i + 16));
        let (from, k) = (data + self.at(channel), i + self.at(channel + 4));
        let bytes = self.b.get(from..from + samples.div_ceil(14) * 8).filter(|_| samples > 0 && k + 32 <= self.b.len());
        let Some(bytes) = bytes else { return fault(format!("the sound {name} is cut off")) };
        Ok(Wave { name, group: group.clone(), rate, samples, coefficients: std::array::from_fn(|j| i16be(&self.b, k + 2 * j)), data: bytes.to_vec() })
    }
}

/// The family of the Miis. In the Wii program it is one without sounds of its own.
pub const MII: usize = 41;
/// The voices of one family.
pub struct Voices {
    /// Its number in the Wii program, 0 to 40.
    pub family: usize,
    /// In the order of `VOICES`.
    pub waves: Vec<Wave>,
    /// The iron bat, if they have one.
    pub bat: Vec<Wave>,
}
impl Voices {
    /// `sounds`: the row of the Wii program's table, one sound number per voice.
    pub fn read(a: &Archive, family: usize, sounds: &[usize]) -> Res<Voices> {
        let waves = sounds.iter().map(|n| a.wave(*n)).collect::<Res<Vec<_>>>()?;
        let word = waves[0].name.rsplit_once("_v").map_or("", |x| x.0);
        for (w, v) in waves.iter().zip(VOICES) {
            if w.name != format!("{word}_v{}", v.0) {
                return fault(format!("voice {} of {word} is called {}", v.0, w.name));
            }
        }
        let bat = if WITH_IRON.contains(&word) { IRON.iter().map(|n| a.find(n)).collect::<Res<_>>()? } else { vec![] };
        Ok(Voices { family, waves, bat })
    }
    /// For characters without a voice: twelve times a moment of silence.
    pub fn silent() -> Voices {
        let wave = |n: u8| Wave { name: format!("mii_v{n}"), group: String::new(), rate: 32000, samples: 448, coefficients: [0; 16], data: vec![0; 256] };
        Voices { family: MII, waves: VOICES.iter().map(|v| wave(v.0)).collect(), bat: vec![] }
    }
    /// Nintendo's word for the family, such as "kurittar".
    pub fn word(&self) -> &str {
        self.waves[0].name.rsplit_once("_v").map_or("", |x| x.0)
    }
    /// Checksum of the file for a match and of the voice for the team screen.
    pub fn digest(&self) -> String {
        sha(&[&self.file()[..], &self.waves[PICKED].data].concat())[..16].into()
    }
    /// For the exported .json, and the files next to it: (name, content).
    pub fn export(&self) -> (Value, Vec<(String, Vec<u8>)>) {
        let named = self.waves.iter().zip(VOICES.map(|v| v.1)).chain(self.bat.iter().zip(["iron_bat_bunt", "iron_bat_hit", "iron_bat_perfect_hit"]));
        let (mut list, mut files) = (vec![], vec![]);
        for (w, event) in named {
            let file = format!("{event}.wav");
            list.push(
                json!({"file": format!("sounds/{file}"), "event": event, "name_in_game": w.name, "group": w.group, "sample_rate": w.rate, "samples": w.samples, "loop": false}),
            );
            files.push((file, w.wav()));
        }
        (list.into(), files)
    }
    /// The sound file for a match, in the form of the game's own character files.
    pub fn file(&self) -> Vec<u8> {
        let voices = self.waves.iter().zip(VOICES).filter_map(|(w, v)| Some((v.2?, w)));
        let all: Vec<(usize, &Wave)> = voices.chain(self.bat.iter().enumerate().map(|(i, w)| (BAT + i, w))).collect();
        let all: Vec<(usize, &Wave)> = all.into_iter().map(|(c, w)| (number(self.family, c), w)).collect();
        let empty = Bank { id: GROUP + self.family, macros: vec![0xFFFF], samples: vec![0xFFFF], other: [vec![0xFFFF], vec![0xFFFF], vec![0xFFFF, 0]], ..Bank::default() };
        empty.with(&all, 40).write()
    }
}

/// A sound file of Superstar Baseball with one group. (MusyX, the sound program in the game, calls the parts project, sample directory,
/// pool and samples.)
#[derive(Default)]
struct Bank {
    id: usize,
    /// Lists of numbers that the group needs, with the 0xFFFF at their end.
    macros: Vec<u16>,
    samples: Vec<u16>,
    /// Curves, keymaps, layers.
    other: [Vec<u16>; 3],
    /// 10 bytes each: number, macro, voices at once, priority, volume, place, note, group.
    fx: Vec<[u8; 10]>,
    /// The pool: macros one after the other, and the other three tables as they are.
    steps: Vec<u8>,
    tables: [Vec<u8>; 3],
    /// Sample directory, 32 bytes each, and what stands behind it.
    directory: Vec<[u8; 32]>,
    extra: Vec<u8>,
    sound: Vec<u8>,
}
impl Bank {
    /// Adds sounds. Their numbers must be higher than all others in the group.
    fn with(mut self, sounds: &[(usize, &Wave)], priority: u8) -> Bank {
        for l in [&mut self.macros, &mut self.samples] {
            let end = l.iter().position(|x| *x == 0xFFFF).unwrap();
            l.truncate(end);
            l.extend(sounds.iter().map(|s| s.0 as u16));
            l.push(0xFFFF);
        }
        for (n, w) in sounds {
            let mut o = Out::default();
            o.h(*n).h(*n).b(1).b(priority as usize).b(127).b(64).b(60).b(0);
            self.fx.push(o.0.try_into().unwrap());
            // six steps: envelope, note 60, start the sample, wait until it ends, stop, end of the list
            let mut o = Out::default();
            o.w(56).h(*n).h(0).w(0x38).w(0x107AC0).w(0x3C19).w(0x100).b(0).h(*n).b(0x10).w(0).w(0x0100_0007).w(0xFFFF_0000).w(0x31).w(0).w(0).w(0);
            self.steps.extend(o.0);
            let from = self.sound.len();
            let mut o = Out::default();
            o.h(*n).h(0).w(from).w(0).w(60 << 24 | w.rate).w(w.samples).w(0).w(0).w(self.extra.len());
            self.directory.push(o.0.try_into().unwrap());
            let mut o = Out::default();
            o.h(8).b(w.data[0] as usize).b(0).w(0);
            w.coefficients.iter().for_each(|c| {
                o.h(*c as u16 as usize);
            });
            self.extra.extend(o.0);
            self.sound.extend(&w.data);
            self.sound.resize(align(self.sound.len(), 32), 0);
        }
        self
    }
    fn write(&self) -> Vec<u8> {
        let mut p = Out::default();
        p.zeros(40);
        let mut places = vec![];
        for l in [&self.macros, &self.samples, &self.other[0], &self.other[1], &self.other[2]] {
            places.push(p.len());
            l.iter().for_each(|x| {
                p.h(*x as usize);
            });
        }
        places.push(p.align(4));
        p.h(self.fx.len()).h(0);
        self.fx.iter().for_each(|f| {
            p.bytes(f);
        });
        let next = p.align(4);
        p.w(0xFFFF_FFFF);
        p.put32(0, next);
        p.put32(4, self.id << 16 | 1);
        places.iter().enumerate().for_each(|(i, v)| p.put32(8 + 4 * i, *v));
        let mut d = Out::default();
        let behind = self.directory.len() * 32 + 4;
        for s in &self.directory {
            let o = d.bytes(s);
            let e = at(s, 28);
            d.put32(o + 28, if e == NONE { 0 } else { behind + e });
        }
        d.w(0xFFFF_FFFF);
        d.bytes(&self.extra);
        let mut q = Out::default();
        q.w(16).zeros(12);
        q.bytes(&self.steps);
        q.w(0xFFFF_FFFF);
        for (i, t) in self.tables.iter().enumerate().filter(|t| !t.1.is_empty()) {
            let o = q.bytes(t);
            q.put32(4 + 4 * i, o);
        }
        let mut o = Out::default();
        o.zeros(32);
        let mut head = vec![];
        for part in [&p.0, &d.0, &q.0] {
            head.extend([o.align(32), part.len()]);
            o.bytes(part);
        }
        head.extend([o.align(32), self.sound.len()]);
        o.bytes(&self.sound);
        head.iter().enumerate().for_each(|(i, v)| o.put32(4 * i, *v));
        o.0
    }
}
/// "No extra data" in our own copy of a sample directory.
const NONE: usize = 0xFFFF_FFFF;

/// The game's sound file of the menus (one group, read from the player's disc) with the voices of the team screen added.
pub fn menu(b: &[u8], families: &[&Voices]) -> Res<Vec<u8>> {
    let mut picks: Vec<(usize, &Wave)> = families.iter().map(|v| (number(v.family, PICK), &v.waves[PICKED])).collect();
    picks.sort_by_key(|x| x.0);
    more(b, &picks)
}
/// The number of the first sound that a stadium brings along. `loader/hazards` knows it.
const STADIUM: usize = 0x3000;
/// The game's sound file of a stadium with other sounds added, numbered from `STADIUM`.
pub fn stadium(b: &[u8], sounds: &[Wave]) -> Res<Vec<u8>> {
    more(b, &sounds.iter().enumerate().map(|(i, w)| (STADIUM + i, w)).collect::<Vec<_>>())
}
/// A sound file of the game with more sounds.
fn more(b: &[u8], sounds: &[(usize, &Wave)]) -> Res<Vec<u8>> {
    let bank = parse(b).ok_or_else(|| Fail::Fault("a sound file of the game has another form than expected".into()))?;
    if bank.write() != b {
        return fault("a sound file of the game is not understood completely");
    }
    Ok(bank.with(sounds, 40).write())
}
fn parse(b: &[u8]) -> Option<Bank> {
    let word = |o: usize| b.get(o..o + 4).map(|x| u32be(x, 0) as usize);
    let half = |o: usize| b.get(o..o + 2).map(|x| u16be(x, 0));
    let (p, d, q, s) = (word(0)?, word(8)?, word(16)?, word(24)?);
    let list = |i: usize| -> Option<Vec<u16>> {
        let from = p + word(p + 8 + 4 * i)?;
        let to = p + word(p + 12 + 4 * i)?;
        (from..to).step_by(2).map(half).collect()
    };
    let mut m = Bank { id: half(p + 4)? as usize, macros: list(0)?, samples: list(1)?, other: [list(2)?, list(3)?, list(4)?], ..Bank::default() };
    let f = p + word(p + 28)?;
    m.fx = (0..half(f)? as usize).map(|i| b.get(f + 4 + 10 * i..f + 14 + 10 * i)?.try_into().ok()).collect::<Option<_>>()?;
    let mut n = 0;
    while half(d + 32 * n)? != 0xFFFF {
        m.directory.push(b.get(d + 32 * n..d + 32 * n + 32)?.try_into().ok()?);
        n += 1;
    }
    let behind = 32 * n + 4;
    for e in &mut m.directory {
        let o = at(e, 28);
        e[28..].copy_from_slice(&(if o == 0 { NONE } else { o.checked_sub(behind)? } as u32).to_be_bytes());
    }
    m.extra = b.get(d + behind..d + word(12)?)?.to_vec();
    let mut o = q + word(q)?;
    let from = o;
    while word(o)? != NONE {
        o += word(o)?.max(8);
    }
    m.steps = b.get(from..o)?.to_vec();
    let mut ends: Vec<usize> = (1..4).map(|i| word(q + 4 * i)).collect::<Option<_>>()?;
    ends.push(word(20)?);
    for i in 0..3 {
        if ends[i] != 0 {
            let to = ends[i + 1..].iter().copied().find(|x| *x != 0)?;
            m.tables[i] = b.get(q + ends[i]..q + to)?.to_vec();
        }
    }
    m.sound = b.get(s..)?.to_vec();
    Some(m)
}
