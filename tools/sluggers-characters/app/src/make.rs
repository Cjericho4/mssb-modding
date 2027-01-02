//! Builds the mod: every character in his own thread, then the pack. Also checks and removes finished mods.
use crate::baseball::{self, Entry};
use crate::body::Builder;
use crate::bytes::sha;
use crate::convert::Converter;
use crate::dolphin;
use crate::fail::*;
use crate::image::{self, Image, Kind};
use crate::job::*;
use crate::pack::{self, Parks, Row, Store};
use crate::pages::{self, Pages};
use crate::skeleton::Skeleton;
use crate::sounds::Voices;
use crate::stadium::{self, Stadium};
use crate::{edited, faces, hands, hazards, lzss, mii, music, pictures, sluggers, sounds, workers};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// In the mod folder: what belongs to this program.
pub const NOTE: &str = "sluggers-characters.json";
/// One square for a colour group. L switches the colour.
const GROUPS: [&[&str]; 3] = [
    &["kritter", "red_kritter", "blue_kritter", "brown_kritter"],
    &["red_yoshi", "blue_yoshi", "yellow_yoshi", "light_blue_yoshi", "pink_yoshi"],
    &["red_mii", "orange_mii", "yellow_mii", "light_green_mii", "green_mii", "blue_mii", "light_blue_mii", "pink_mii", "purple_mii", "brown_mii", "white_mii", "black_mii"],
];

/// Finished files of one character: near.gpc, far.gpc, t02.anm ..., hand0 ..., menu.
pub type Parts = BTreeMap<String, Vec<u8>>;

/// Everything a character needs. The three coloured Kritters have only what differs from the green one.
pub fn character(key: &str, b: &baseball::Disc, s: &sluggers::Disc) -> Res<Parts> {
    let job = Job::new(key, b, s);
    let mut out = Parts::new();
    if job.c["route"] == "recolour" {
        let [near, far] = pictures::recolour(&job)?;
        out.insert("menu".into(), faces::art(&job)?);
        out.extend([("near.gpc".into(), near), ("far.gpc".into(), far)]);
        return Ok(out);
    }
    let k = Skeleton::new(&job)?;
    let p = pictures::archives(&job)?;
    let w = Builder::new(&job, &k);
    let (near, far) = (w.build(0, &p[0])?, w.build(1, &p[1])?);
    if job.c["route"] == "full" {
        let (banks, used) = Converter::new(&job, &k, &near)?.banks()?;
        out.extend(banks.into_iter().map(|(n, b)| (format!("t{n:02}.anm"), b)));
        out.extend(hands::files(&job, &k, &used)?.into_iter().enumerate().map(|(n, b)| (format!("hand{n}"), b)));
    }
    out.insert("menu".into(), faces::art(&job)?);
    out.extend([("near.gpc".into(), near), ("far.gpc".into(), far)]);
    Ok(out)
}

/// Checksum over all files of a character.
pub fn digest(p: &Parts) -> String {
    sha(p.iter().map(|(n, b)| format!("{n} {}\n", sha(b))).collect::<String>().as_bytes())[..16].into()
}

/// (key, name) of all, in the order of the pack.
pub fn names() -> Vec<(&'static str, String)> {
    RECIPES.iter().map(|r| (r.0, recipe(r.0)["name"].as_str().unwrap().to_string())).collect()
}
pub fn known(name: &str) -> bool {
    names().iter().any(|n| n.1 == name)
}
/// "all", "none", or keys and names with commas.
pub fn pick(text: &str) -> Res<Vec<&'static str>> {
    let all = names();
    if text.trim().eq_ignore_ascii_case("none") {
        return Ok(vec![]);
    }
    if text.trim().eq_ignore_ascii_case("all") {
        return Ok(all.iter().map(|n| n.0).collect());
    }
    let mut chosen = vec![];
    for t in text.split(',').map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()) {
        let exact: Vec<_> = all.iter().filter(|n| n.0 == t || n.1.to_lowercase() == t).collect();
        let hits = if exact.is_empty() { all.iter().filter(|n| n.1.to_lowercase().contains(&t)).collect() } else { exact };
        match hits[..] {
            [one] => chosen.push(one.0),
            [] => return input(format!("\"{t}\" cannot be added. Use the names from \"list\", with commas.")),
            _ => return input(format!("\"{t}\" fits several: {}.", hits.iter().map(|n| &n.1[..]).collect::<Vec<_>>().join(", "))),
        }
    }
    if chosen.is_empty() {
        return input("Choose at least one character.");
    }
    Ok(all.iter().map(|n| n.0).filter(|n| chosen.contains(n)).collect())
}

pub const NUMBERS: &str = include_str!("../data/character_numbers.json");
pub fn numbers(file: Option<&Path>) -> Res<Value> {
    let text = match file {
        Some(p) => fs::read_to_string(p).map_err(|e| Fail::Input(format!("Cannot read {}: {e}", p.display())))?,
        None => NUMBERS.into(),
    };
    let v: Value = serde_json::from_str(&text).map_err(|e| Fail::Input(format!("The file with the numbers cannot be read: {e}")))?;
    Ok(v["characters"].clone())
}

/// How far the work is. Return false to stop.
pub type Say<'a> = &'a (dyn Fn(usize, usize, &str) -> bool + Sync);

/// Stadiums of Super Sluggers for the mod.
pub enum Stadiums {
    None,
    /// One takes the place of Mario Stadium in the day.
    Instead(&'static Stadium),
    /// They get pages of their own. No other stadium changes.
    Pages(Vec<&'static Stadium>),
}
impl Stadiums {
    pub fn list(&self) -> &[&'static Stadium] {
        match self {
            Stadiums::None => &[],
            Stadiums::Instead(s) => std::slice::from_ref(s),
            Stadiums::Pages(l) => l,
        }
    }
}
pub struct Order {
    pub baseball: PathBuf,
    pub sluggers: PathBuf,
    pub characters: Vec<&'static str>,
    pub stadiums: Stadiums,
    /// The stadiums on pages also come at night.
    pub nights: bool,
    /// They have what gets in the way of the ball in Super Sluggers.
    pub hazards: bool,
    /// The stadiums bring their music along.
    pub music: bool,
    pub hitboxes: bool,
    /// Their own voices. Without them they speak like the characters whose places they take.
    pub sounds: bool,
    /// A folder as `export` writes it, in which the person has changed voices. See `edited::folder`.
    pub edited: Option<PathBuf>,
    pub numbers: Option<PathBuf>,
    /// The person's DolphinTool, if they named one.
    pub tool: Option<PathBuf>,
    pub out: PathBuf,
    pub threads: usize,
}
impl Order {
    /// The mod that everybody gets, so that all have the same match code. Only changed sounds make another one. What a person may want
    /// differently is on the page "Mods" in the game. The parts can still be left out here, for tests.
    pub fn new(baseball: PathBuf, sluggers: PathBuf, out: PathBuf) -> Order {
        let characters = names().iter().map(|n| n.0).collect();
        let stadiums = Stadiums::Pages(stadium::ALL.iter().collect());
        let (edited, numbers, tool) = (None, None, None);
        Order {
            baseball,
            sluggers,
            characters,
            stadiums,
            nights: true,
            hazards: true,
            music: true,
            hitboxes: true,
            sounds: true,
            edited,
            numbers,
            tool,
            out,
            threads: crate::workers::usual(),
        }
    }
}

fn file_sha(p: &Path) -> Res<String> {
    use sha2::{Digest, Sha256};
    let bad = |e: std::io::Error| Fail::Input(format!("Cannot read {}: {e}", p.display()));
    let (mut f, mut h, mut b) = (fs::File::open(p).map_err(bad)?, Sha256::new(), vec![0; 1 << 20]);
    loop {
        let n = f.read(&mut b).map_err(bad)?;
        if n == 0 {
            return Ok(crate::bytes::hex(&h.finalize()));
        }
        h.update(&b[..n]);
    }
}
/// Compares the files with the known ones: per file (name, size, known, what is wrong). `sounds` is false if the file with the sounds is missing.
fn judge(d: &sluggers::Disc, path: &Path) -> Res<(bool, Value)> {
    let (mut ok, mut files) = (true, vec![]);
    for ((real, sum), (name, size, want)) in d.sums()?.into_iter().zip(sluggers::KNOWN) {
        let same = real == size && sum == want;
        ok &= same;
        let problem = if same {
            String::new()
        } else if real != size {
            format!("it has {real} bytes, expected {size}")
        } else {
            "the size is right, the content is not".into()
        };
        files.push(json!({"name": name, "size": real, "known": same, "problem": problem}));
    }
    Ok((ok, json!({"ok": ok, "complete": true, "path": path, "game": sluggers::ID, "sounds": files.len() == 3, "files": files})))
}
/// Is this the right disc? An image that needs DolphinTool is only looked at from outside: `complete` is false then.
pub fn check_sluggers(path: &Path) -> Res<(bool, Value)> {
    sluggers::only_image(path)?;
    if sluggers::look(path)? {
        return Ok((true, json!({"ok": true, "complete": false, "path": path, "game": sluggers::ID, "files": []})));
    }
    judge(&sluggers::Disc::open(path)?, path)
}
pub fn check_baseball(path: &Path) -> Res<Value> {
    let complete = !baseball::look(path)?;
    if complete {
        baseball::Disc::open(path)?.verify()?;
    }
    Ok(json!({"ok": true, "complete": complete, "path": path, "game": "GYQE01"}))
}

/// Opens what the person has: directly, or with the help of their Dolphin. The files for that go into `out` and are deleted with the disc.
pub struct Opener<'a> {
    pub out: &'a Path,
    pub tool: Option<&'a Path>,
    pub say: Say<'a>,
}
impl Opener<'_> {
    fn image(&self, path: &Path, game: &str) -> Res<Image> {
        let tool = dolphin::find(self.tool)?.ok_or_else(|| dolphin::missing(path))?;
        let (rvz, work) = dolphin::convert(path, self.out, &tool, self.say)?;
        (self.say)(0, 1, "Checking the disc");
        Image::rvz(&rvz, game, Some(work))
    }
    /// Checked completely. A changed disc would give files that fit nobody else's.
    pub fn sluggers(&self, path: &Path) -> Res<sluggers::Disc> {
        sluggers::only_image(path)?;
        let d = if sluggers::look(path)? { sluggers::Disc::from(self.image(path, sluggers::ID)?)? } else { sluggers::Disc::open(path)? };
        let (ok, v) = judge(&d, path)?;
        if ok {
            return Ok(d);
        }
        let bad: Vec<String> =
            v["files"].as_array().unwrap().iter().filter(|f| f["known"] == false).map(|f| format!("{}: {}", f["name"].as_str().unwrap(), f["problem"].as_str().unwrap())).collect();
        input(format!("Mario Super Sluggers: this is not the clean USA disc (RMBE01, revision 0). {}. It may be another version or a changed copy.", bad.join(". ")))
    }
    pub fn baseball(&self, path: &Path) -> Res<baseball::Disc> {
        let d = if baseball::look(path)? { baseball::Disc::from(path, self.image(path, "GYQE01")?)? } else { baseball::Disc::open(path)? };
        d.verify()?;
        Ok(d)
    }
}
/// Refuses folders of a disc and folders with other things in them.
pub fn may_write(out: &Path, folder: &Path, note: bool) -> Res<()> {
    let full = |p: &Path| std::path::absolute(p).ok().map(|p| p.canonicalize().unwrap_or(p));
    let (o, s) = (full(out), full(folder));
    let known = sluggers::find_files(folder).ok();
    let holds = |o: &Path| known.iter().flatten().any(|p| p.canonicalize().is_ok_and(|p| p.starts_with(o)));
    if let (Some(o), Some(s)) = (o, s)
        && (o.starts_with(&s) || holds(&o))
    {
        return Err(Fail::Write(format!("Choose another place than {}: that is the folder of the disc.", out.display())));
    }
    if note && fs::read_dir(out).is_ok_and(|d| d.flatten().any(|e| !dolphin::is_work(&e.file_name()))) && !out.join(NOTE).is_file() {
        return Err(Fail::Write(format!("{} is not empty and was not made by this program. Choose another folder.", out.display())));
    }
    Ok(())
}
fn save(p: &Path, b: &[u8]) -> Res<()> {
    fs::write(p, b).map_err(|e| Fail::Write(format!("Cannot write {}: {e}", p.display())))
}

/// A character's file with its packed form.
type Packed = BTreeMap<String, (Vec<u8>, Vec<u8>)>;

/// The two discs of a build in the right order: Superstar Baseball first. Only turned round if the files leave no doubt.
pub fn in_order(first: &Path, second: &Path) -> (PathBuf, PathBuf) {
    let wii = |p: &Path| match image::kind(p) {
        _ if p.is_dir() => Some(true),
        Ok(Kind::Wii(_) | Kind::Rvz { wii: true, .. }) => Some(true),
        Ok(Kind::GameCube(_) | Kind::Rvz { wii: false, .. }) => Some(false),
        _ => None,
    };
    let turned = matches!((wii(first), wii(second)), (Some(true), Some(false) | None) | (None, Some(false)));
    if turned { (second.into(), first.into()) } else { (first.into(), second.into()) }
}

/// The room that the mod needs at most: characters, voices and pictures of the menu, the files of the stadiums and their music.
fn size(files: usize, songs: usize) -> u64 {
    22_000_000 + files as u64 * stadium::MOST_PACKED as u64 + songs as u64 * music::SIZE as u64
}
/// Comes before the long work: a full disk at the end would be a pity. An earlier mod in the same folder makes room.
fn space(out: &Path, need: u64) -> Res<()> {
    let there = |p: &Path| p.metadata().map_or(0, |m| m.len());
    let old: u64 = ["custom.bin", "music.adp"].iter().map(|n| there(&out.join(pack::FOLDER).join(n))).sum();
    // the folder may not exist yet. A system that does not say how much is free: just try
    let full = std::path::absolute(out).unwrap_or(out.into());
    let free = full.ancestors().find(|p| p.is_dir()).and_then(|p| fs4::available_space(p).ok()).unwrap_or(u64::MAX);
    if free.saturating_add(old) >= need {
        return Ok(());
    }
    let mb = |x: u64| x.div_ceil(1_000_000);
    Err(Fail::Write(format!("Not enough space: the mod needs up to {} MB, and {} has {} MB free.", mb(need), out.display(), free / 1_000_000)))
}

fn is_mii(key: &str) -> bool {
    recipe(key)["mii"].is_u64()
}
/// A Mii bats left if she is a girl and right if he is a boy, and always throws right, as in Super Sluggers. Numbers that name a side win.
fn sides(numbers: &mut Value, girl: bool) {
    for (k, side) in [("throws", "right"), ("bats", if girl { "left" } else { "right" })] {
        if numbers[k].is_null() {
            numbers[k] = side.into();
        }
    }
}
/// The voices of a character. Miis have none, not even in Super Sluggers. They get silence, or they would speak like Mario, whose place they take.
pub fn voices(key: &str, s: &sluggers::Disc, archive: &sounds::Archive) -> Res<Voices> {
    if is_mii(key) { Ok(Voices::silent()) } else { s.voices(archive, u(&recipe(key)["sluggers_folder"])) }
}
/// The voices of a mod: per family, with the person's changes in them.
#[derive(Default)]
struct Speech {
    voices: BTreeMap<usize, Voices>,
    family: HashMap<&'static str, usize>,
    edited: edited::Edited,
    /// "Funky Kong: happy, throw"
    changed: Vec<String>,
}
/// Comes before the long work: whoever has changed sounds should know at once if one of them cannot be used.
fn speech(o: &Order, b: &baseball::Disc, s: &sluggers::Disc, more: usize) -> Res<Speech> {
    let mut v = Speech::default();
    if !o.sounds || o.characters.is_empty() {
        return Ok(v);
    }
    let a = s.archive()?;
    let folder = |k: &str| u(&recipe(k)["sluggers_folder"]);
    let speakers: Vec<&str> = o.characters.iter().copied().filter(|k| !is_mii(k)).collect();
    for key in &o.characters {
        let one = voices(key, s, &a)?;
        v.family.insert(*key, one.family);
        v.voices.entry(one.family).or_insert(one);
    }
    if let Some(dir) = &o.edited {
        v.edited = edited::read(dir, &speakers.iter().map(|k| folder(k)).collect::<Vec<_>>(), &|n| s.voices(&a, n))?;
    }
    v.voices.values_mut().for_each(|x| v.edited.put(x));
    let who = |f: usize| o.characters.iter().filter(|k| v.family[*k] == f).map(|k| recipe(k)["name"].as_str().unwrap().to_string()).collect::<Vec<_>>().join(", ");
    for f in v.voices.keys().filter(|f| !v.edited.names(**f).is_empty()) {
        v.changed.push(format!("{}: {}", who(*f), v.edited.names(*f).join(", ")));
    }
    sounds::fit(&v.voices.values().map(|x| (who(x.family), x)).collect::<Vec<_>>(), &b.voice_sizes(), more)?;
    Ok(v)
}

/// How many stadiums at a time. Four of them need up to 0.9 GB of memory. Each starts threads of its own for some of the work.
fn at_a_time(threads: usize) -> usize {
    (threads / 2).clamp(1, 4)
}
pub fn build(o: &Order, say: Say) -> Res<Value> {
    let start = std::time::Instant::now();
    if o.characters.is_empty() && o.stadiums.list().is_empty() {
        return input("Choose at least one character, or a stadium.");
    }
    may_write(&o.out, &o.sluggers, true)?;
    let numbers = numbers(o.numbers.as_deref())?;
    say(0, 1, "Checking both discs");
    let opener = Opener { out: &o.out, tool: o.tool.as_deref(), say };
    let b = opener.baseball(&o.baseball)?;
    let s = opener.sluggers(&o.sluggers)?;
    let count = o.stadiums.list().len();
    let nights = o.nights && matches!(o.stadiums, Stadiums::Pages(_));
    let versions = pages::versions(o.stadiums.list(), nights);
    let dangers: Vec<&str> =
        if o.hazards && matches!(o.stadiums, Stadiums::Pages(_)) { o.stadiums.list().iter().filter(|s| hazards::has(s)).map(|s| s.name).collect() } else { vec![] };
    space(&o.out, size(versions.len(), if o.music { count } else { 0 }))?;
    // for each stadium the sounds of its hazards, together with those of Mario Stadium. Only one of these files is in memory at a time
    let mut noise: BTreeMap<&str, Vec<u8>> = BTreeMap::new();
    if !dangers.is_empty() {
        let (own, archive) = (b.stadium_sounds()?, s.archive()?);
        for p in o.stadiums.list().iter().filter(|p| hazards::has(p)) {
            noise.insert(p.id, sounds::stadium(&own, &hazards::sounds(p, &archive)?)?);
        }
    }
    let more = match noise.values().map(Vec::len).max() {
        Some(most) => most - b.stadium_sounds()?.len(),
        None => 0,
    };
    let Speech { voices, family, edited, changed } = speech(o, &b, &s, more)?;
    let (mut parks, mut music) = (vec![], Vec::with_capacity(if o.music { count * music::SIZE } else { 0 }));
    // several at a time: much of the work on a stadium is one long calculation after another, so one alone leaves most of the processor idle
    let (ready, one) = (AtomicUsize::new(0), Mutex::new(()));
    let note = |name: &str, text: &str| {
        let _one_after_another = one.lock().unwrap();
        let n = ready.load(Ordering::Relaxed);
        say(n, versions.len(), &format!("{n} of {} stadiums are ready. {name}: {text}", versions.len()))
    };
    let stadium = |(p, night): &pages::Version| {
        let name = format!("{}{}", p.name, if *night { " at night" } else { "" });
        // in the place of Mario Stadium it stays the mod of 2.2.0, which others already have
        let made = stadium::make(p, *night, &s, &b, matches!(o.stadiums, Stadiums::Instead(_)), &|_, _, text| note(&name, text))?;
        let song = if o.music && !night {
            if !note(p.name, "writing the music") {
                return Err(Fail::Stopped);
            }
            music::stream(&music::read(&s.music(p.music)?)?, music::SIZE)?
        } else {
            vec![]
        };
        ready.fetch_add(1, Ordering::Relaxed);
        Ok((made, song))
    };
    workers::in_order(at_a_time(o.threads), &versions, stadium, |_, (made, song)| {
        parks.push(made);
        music.extend(song);
        Ok(())
    })?;
    let songs: Vec<String> = music.chunks(music::SIZE).map(|m| sha(m)[..16].into()).collect();
    let music = (!music.is_empty()).then_some(music);
    // the coloured Kritters need the green one
    let mut need = o.characters.clone();
    for k in &o.characters {
        if let Some(like) = recipe(k)["like"].as_str()
            && let Some(like) = RECIPES.iter().map(|r| r.0).find(|r| *r == like)
            && !need.contains(&like)
        {
            need.push(like);
        }
    }
    let steps = need.len() + 1;
    let (next, ready, stop) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicBool::new(!say(0, steps, "Making the characters")));
    let done: Mutex<HashMap<&str, (Packed, String)>> = Mutex::default();
    let failed: Mutex<Option<Fail>> = Mutex::default();
    std::thread::scope(|t| {
        for _ in 0..o.threads.min(need.len()) {
            t.spawn(|| {
                while let Some(key) = need.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let p = character(key, &b, &s)?;
                        let sum = digest(&p);
                        Ok((
                            p.into_iter()
                                .map(|(n, b)| {
                                    let z = if n == "menu" { vec![] } else { lzss::pack(&b) };
                                    (n, (b, z))
                                })
                                .collect(),
                            sum,
                        ))
                    }))
                    .unwrap_or_else(|_| fault("the converter stopped"));
                    match one {
                        Ok(p) => {
                            done.lock().unwrap().insert(key, p);
                            let n = ready.fetch_add(1, Ordering::Relaxed) + 1;
                            if !say(n, steps, recipe(key)["name"].as_str().unwrap()) {
                                stop.store(true, Ordering::Relaxed);
                            }
                        }
                        Err(e) => {
                            let e = if let Fail::Fault(m) = e { Fail::Fault(format!("{key}: {m}")) } else { e };
                            failed.lock().unwrap().get_or_insert(e);
                            stop.store(true, Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }
    if stop.load(Ordering::Relaxed) {
        return Err(Fail::Stopped);
    }
    let done = done.into_inner().unwrap();
    let (mut store, mut rows) = (Store::default(), vec![]);
    let speak = o.sounds && !o.characters.is_empty();
    let menu = if speak { Some(store.raw(&sounds::menu(&b.menu_sounds()?, &voices.values().collect::<Vec<_>>())?)) } else { None };
    let spoken: HashMap<usize, baseball::Entry> = voices.values().map(|v| (v.family, store.raw(&v.file()))).collect();
    let groups: Vec<Vec<&str>> = GROUPS.iter().map(|g| g.iter().copied().filter(|k| o.characters.contains(k)).collect::<Vec<_>>()).filter(|g| g.len() > 1).collect();
    for key in &o.characters {
        let r = recipe(key);
        let base = u(&r["base"]);
        let like = r["like"].as_str().unwrap_or(key);
        let mut put = |name: String| done[key].0.get(&name).or(done[like].0.get(&name)).map(|(b, z)| store.add(b, z));
        let name = |t: usize| match t {
            0 => "near.gpc".into(),
            1 => "far.gpc".into(),
            // Practice Mode reads files of its own. For the original characters they hold the same clips as these, or some of them
            10 => "t02.anm".into(),
            11 => "t03.anm".into(),
            15 => "t16.anm".into(),
            18 => "t05.anm".into(),
            _ => format!("t{t:02}.anm"),
        };
        let files = (0..19).map(|t| put(name(t)).unwrap_or_else(|| b.entry(base, t))).collect();
        let hands = (0..6).map(|k| put(format!("hand{k}")).unwrap_or_else(|| b.hand_entry(base, k))).collect();
        let group = groups.iter().enumerate().find_map(|(i, g)| g.iter().position(|k| k == key).map(|p| (i as u8 + 1, p as u8))).unwrap_or((0, 0));
        if !numbers[*key]["numbers"].is_object() {
            return input(format!("The file with the numbers has no entry \"{key}\"."));
        }
        let mut own = numbers[*key].clone();
        if let Some(n) = r["mii"].as_u64() {
            sides(&mut own["numbers"], mii::Mii::ready(&s, n as usize)?.girl);
        }
        rows.push(Row {
            name: r["name"].as_str().unwrap().into(),
            base,
            numbers: own,
            art: done[key].0["menu"].0.clone(),
            files,
            hands,
            group,
            kin: if is_mii(key) { 0 } else { group.0 },
            variant: r["route"] == "recolour",
            hitbox: o.hitboxes,
            voices: family.get(key).map(|f| pack::Speech { file: spoken[f], family: *f, iron_bat: !voices[f].bat.is_empty() }),
        });
    }
    // behind the characters: they stay where they are without it
    let parked: Vec<_> = parks.iter().map(|m| store.add(&m.file, &m.packed)).collect();
    let extra = match &o.stadiums {
        Stadiums::None => None,
        Stadiums::Instead(p) => Some(Parks::Instead(pack::Park { name: p.name, file: parked[0], props: props(&b)?, tall_grass: p.tall_grass, music })),
        Stadiums::Pages(l) => {
            let things = stadium::clear_props(&b.props()?)?;
            let things = store.add(&things, &lzss::pack(&things));
            let mut files = vec![];
            for (((p, night), file), park) in versions.iter().zip(&parked).zip(&parks) {
                let hazards = if o.hazards { hazards::file(p, *night, &s, &b, &park.file)? } else { None };
                files.push((*file, hazards.map(|h| store.add(&h, &lzss::pack(&h)))));
            }
            let mut p = Pages::new(l, nights, files, things, music, &mut store, (&b, &s))?;
            let noise: BTreeMap<&str, Entry> = noise.iter().map(|(id, n)| (*id, store.raw(n))).collect();
            p.sounds = versions.iter().map(|v| noise.get(v.0.id).copied()).collect();
            Some(Parks::Pages(p))
        }
    };
    let m = pack::assemble(&rows, &store.bin, menu.as_ref(), &b, extra.as_ref())?;
    let want: Value = serde_json::from_str(include_str!("../data/expected.json")).unwrap_or_default();
    let mut differ: Vec<String> = need.iter().filter(|k| want[**k].as_str().is_some_and(|w| w != done[*k].1)).map(|k| recipe(k)["name"].as_str().unwrap().into()).collect();
    differ.extend(voices.values().filter(|v| edited.names(v.family).is_empty() && want["voices"][v.word()] != v.digest()).map(|v| format!("the voices {}", v.word())));
    for (i, (p, night)) in versions.iter().enumerate() {
        let shot = if let Some(Parks::Pages(e)) = &extra { e.shots.get(i) } else { None };
        let file = if matches!(o.stadiums, Stadiums::Instead(_)) && want["stadiums"][p.id]["file_2.2.0"].is_string() { "file_2.2.0" } else { "file" };
        let (file, picture) = if *night { ("night_file", "night_picture") } else { (file, "picture") };
        let made = [(file, Some(&parks[i].digest())), ("music", songs.get(i)), (picture, shot)];
        if made.iter().any(|(k, d)| d.is_some_and(|d| want["stadiums"][p.id][k] != **d)) {
            differ.push(format!("the stadium {}{}", p.name, if *night { " at night" } else { "" }));
        }
    }
    say(steps - 1, steps, "Writing the mod");
    let folder = o.out.join(pack::FOLDER);
    fs::create_dir_all(&folder).map_err(|e| Fail::Write(format!("Cannot write to {}: {e}", o.out.display())))?;
    let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    // for Rio's list of games
    let shown: Vec<String> = names.iter().cloned().chain(o.stadiums.list().iter().map(|s| s.name.to_string())).collect();
    // the one that takes the place of Mario Stadium, and those with pages of their own
    let (instead, stadiums): (Option<&str>, Vec<&str>) = match &o.stadiums {
        Stadiums::Instead(s) => (Some(s.name), vec![]),
        other => (None, other.list().iter().map(|s| s.name).collect()),
    };
    let mut note = json!({"made_by": concat!("sluggers-characters ", env!("CARGO_PKG_VERSION")), "state": "not finished"});
    save(&o.out.join(NOTE), note.to_string().as_bytes())?;
    save(&folder.join("custom.bin"), &store.bin)?;
    save(&folder.join("customs.xml"), m.xml.as_bytes())?;
    let extra = match &extra {
        Some(Parks::Instead(p)) => [("props.bin", Some(&p.props)), ("music.adp", p.music.as_ref())],
        Some(Parks::Pages(p)) => [("props.bin", None), ("music.adp", p.music.as_ref())],
        None => [("props.bin", None), ("music.adp", None)],
    };
    for (name, b) in &extra {
        let p = folder.join(name);
        match b {
            Some(b) => save(&p, b)?,
            // from an earlier build
            None if p.is_file() => fs::remove_file(&p).map_err(|e| Fail::Write(format!("Cannot delete {}: {e}", p.display())))?,
            None => {}
        }
    }
    let iso = o.baseball.canonicalize().map(plain).unwrap_or(o.baseball.clone());
    save(&o.out.join(pack::ENTRY), pack::descriptor(&iso.to_string_lossy(), &shown).as_bytes())?;
    let mut files = json!({format!("{}/custom.bin", pack::FOLDER): sha(&store.bin), format!("{}/customs.xml", pack::FOLDER): sha(m.xml.as_bytes())});
    for (name, b) in &extra {
        if let Some(b) = b {
            files[format!("{}/{name}", pack::FOLDER)] = sha(b).into();
        }
    }
    note["state"] = "finished".into();
    note["match_code"] = m.code.clone().into();
    note["characters"] = names.clone().into();
    note["stadium"] = instead.into();
    note["stadiums"] = stadiums.clone().into();
    note["nights"] = nights.into();
    note["hazards"] = dangers.clone().into();
    note["stadium_music"] = extra[1].1.is_some().into();
    note["new_hitboxes"] = o.hitboxes.into();
    note["own_voices"] = speak.into();
    note["edited_sounds"] = changed.clone().into();
    note["files"] = files.clone();
    save(&o.out.join(NOTE), format!("{note:#}\n").as_bytes())?;
    say(steps, steps, "Finished");
    let place = o.out.canonicalize().map(plain).unwrap_or(o.out.clone());
    Ok(
        json!({"ok": differ.is_empty(), "folder": place, "entry": pack::ENTRY, "match_code": m.code, "characters": names, "stadium": instead, "stadium_quality": instead.map(|_| decimals(parks[0].quality)), "stadiums": stadiums, "stadium_qualities": if instead.is_none() { parks.iter().map(|p| decimals(p.quality)).collect() } else { vec![] }, "nights": nights, "hazards": dangers, "stadium_music": extra[1].1.is_some(), "new_hitboxes": o.hitboxes, "own_voices": speak, "edited_sounds": changed, "notes": edited.notes, "files": files,
        "differs_from_reference": differ, "warnings": warnings(), "seconds": decimals(start.elapsed().as_secs_f64())}),
    )
}
/// Mario Stadium's own moving things, made invisible. They replace the original in its place, so they must not be longer.
fn props(b: &baseball::Disc) -> Res<Vec<u8>> {
    let mut z = lzss::pack(&stadium::clear_props(&b.props()?)?);
    let room = baseball::PROPS[3] as usize;
    if z.len() > room {
        return fault("the cleared parts of Mario Stadium are too long");
    }
    z.resize(room, 0);
    Ok(z)
}
fn decimals(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}
/// Windows answers with paths like `\\?\C:\Users\Ann`. Nobody types them, and some programs refuse them.
pub fn plain(p: PathBuf) -> PathBuf {
    match p.to_str().and_then(|t| t.strip_prefix(r"\\?\")) {
        Some(t) if t.as_bytes().get(1) == Some(&b':') => t.into(),
        _ => p,
    }
}

fn note(folder: &Path) -> Res<Value> {
    let v = fs::read_to_string(folder.join(NOTE)).ok().and_then(|t| serde_json::from_str(&t).ok());
    v.ok_or_else(|| Fail::Input(format!("{} is not a mod folder of this program (no {NOTE} in it).", folder.display())))
}
/// Is the mod folder complete, and what is its match code?
pub fn verify(folder: &Path) -> Res<Value> {
    let v = note(folder)?;
    if v["state"] != "finished" {
        return input(format!("The last build in {} did not finish. Build again.", folder.display()));
    }
    let mut wrong: Vec<String> =
        v["files"].as_object().into_iter().flatten().filter(|(n, h)| file_sha(&folder.join(n)).ok().as_deref() != h.as_str()).map(|(n, _)| n.clone()).collect();
    let code = if wrong.is_empty() { fs::read(folder.join(pack::FOLDER).join("customs.xml")).ok().map(|b| pack::match_code(&b)) } else { None };
    let entry: Option<Value> = fs::read_to_string(folder.join(pack::ENTRY)).ok().and_then(|t| serde_json::from_str(&t).ok());
    match entry.as_ref().and_then(|e| e["base-file"].as_str()) {
        None => wrong.push(pack::ENTRY.into()),
        Some(iso) if !Path::new(iso).is_file() => wrong.push(format!("the disc image it names is gone: {iso}")),
        _ => {}
    }
    Ok(
        json!({"ok": wrong.is_empty(), "wrong": wrong, "match_code": code, "characters": v["characters"], "stadium": v["stadium"], "stadiums": v["stadiums"].as_array().cloned().unwrap_or_default(), "nights": v["nights"] == true, "hazards": v["hazards"].as_array().cloned().unwrap_or_default(), "stadium_music": v["stadium_music"] == true, "new_hitboxes": v["new_hitboxes"], "own_voices": v["own_voices"] == true, "edited_sounds": v["edited_sounds"], "warnings": warnings()}),
    )
}
/// Deletes what `build` made, nothing else.
pub fn remove(folder: &Path) -> Res<Value> {
    note(folder)?;
    let mut gone = vec![];
    let cannot = |p: &Path, e: std::io::Error| Fail::Write(format!("Cannot delete {}: {e}. Is Rio still running?", p.display()));
    let mods = folder.join(pack::FOLDER);
    for p in [mods.join("custom.bin"), mods.join("props.bin"), mods.join("music.adp"), mods.join("customs.xml"), folder.join(pack::ENTRY), folder.join(NOTE)] {
        if p.is_file() {
            fs::remove_file(&p).map_err(|e| cannot(&p, e))?;
            gone.push(p.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    // folders go only if nothing else is in them
    let _ = fs::remove_dir(&mods);
    let mut left: Vec<String> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    if left.is_empty() {
        let _ = fs::remove_dir(folder);
    }
    Ok(json!({"ok": true, "removed": gone, "left": left}))
}

// ---- Project Rio's own settings, only read ----

fn rio_folders() -> Vec<PathBuf> {
    let home = std::env::home_dir().unwrap_or_default();
    let usual = ["Documents/Project Rio", "AppData/Roaming/Project Rio", "Library/Application Support/Project Rio", ".project-rio", ".config/project-rio"];
    std::env::var_os("DOLPHIN_EMU_USERPATH").map(PathBuf::from).into_iter().chain(usual.iter().map(|d| home.join(d))).collect()
}
/// A code that is switched on in Rio and changes the same places of the game.
fn warnings() -> Vec<String> {
    let c = crate::codes::conflict(&rio_folders());
    c.map(|(name, file)| format!("In Rio, the Gecko code \"{name}\" is switched on. It changes the same places of the game, and the game will stop with a message. Switch it off: right-click the game, Properties, Gecko Codes. (Found in {file})")).into_iter().collect()
}
/// The first right disc image in the folders of Rio's game list.
pub fn guess() -> Option<PathBuf> {
    for ini in rio_folders().iter().flat_map(|u| [u.join("Config/Dolphin.ini"), u.join("Dolphin.ini")]) {
        for l in fs::read_to_string(ini).unwrap_or_default().lines().filter(|l| l.starts_with("ISOPath") && !l.starts_with("ISOPaths")) {
            let dir = l.split_once('=').map_or("", |x| x.1).trim();
            let mut f: Vec<PathBuf> = fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| ["iso", "gcm", "rvz"].iter().any(|k| x.eq_ignore_ascii_case(k))))
                .collect();
            f.sort();
            if let Some(p) = f.into_iter().find(|p| baseball::Disc::open(p).is_ok()) {
                return Some(p);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn girls_bat_left_and_every_mii_throws_right() {
        let all: Value = serde_json::from_str(NUMBERS).unwrap();
        let miis: Vec<_> = all["characters"].as_object().unwrap().iter().filter(|(k, _)| is_mii(k)).collect();
        assert_eq!(miis.len(), 12);
        for (key, m) in miis {
            for (girl, bats) in [(true, "left"), (false, "right")] {
                let mut n = m["numbers"].clone();
                sides(&mut n, girl);
                assert!(n["throws"] == "right" && n["bats"] == bats, "{key}");
            }
        }
        let mut own = json!({ "throws": "left", "bats": "right" });
        sides(&mut own, true);
        assert_eq!(own, json!({ "throws": "left", "bats": "right" }), "the player's own choice stays");
    }
    #[test]
    fn too_little_space_is_noticed_before_the_work() {
        let d = std::env::temp_dir().join(format!("sluggers space {}", std::process::id()));
        // ten stadiums with music: the real mod with all of them, six nights and all characters has 205 MB
        assert!((204_000_000..230_000_000).contains(&size(16, 10)));
        assert!(size(0, 0) < size(1, 0) && size(1, 0) < size(1, 1));
        // the folder does not exist yet: the one above counts
        assert!(space(&d.join("new"), 1).is_ok());
        let Err(Fail::Write(e)) = space(&d.join("new"), u64::MAX) else { panic!("no refusal") };
        assert!(e.starts_with("Not enough space: the mod needs up to") && e.contains("MB free"), "{e}");
    }
}
