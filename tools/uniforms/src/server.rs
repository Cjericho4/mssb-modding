//! The window's own web server. It listens on this computer only and answers nobody without the key.
use crate::{
    desk::{self, CHARACTERS, Desk, LARGEST, Slot, Step, Table},
    engine::{CHARACTER_CODE, Chosen, Design, Game, ImageUse, Picture, Report, Result},
    err, folders,
    invented::{self, Invented},
    paths,
    source::Source,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

macro_rules! assets {
    ($($url:literal => $kind:literal, $path:literal;)*) => {
        fn asset(url: &str) -> Option<(&'static str, &'static [u8])> {
            match url {
                $($url => Some(($kind, include_bytes!($path))),)*
                _ => None,
            }
        }
    };
}
assets! {
    "/" => "text/html; charset=utf-8", "../ui/index.html";
    "/app.mjs" => "text/javascript", "../ui/app.mjs";
    "/talk.mjs" => "text/javascript", "../ui/talk.mjs";
    "/wall.mjs" => "text/javascript", "../ui/wall.mjs";
    "/turn.mjs" => "text/javascript", "../ui/turn.mjs";
    "/pick.mjs" => "text/javascript", "../ui/pick.mjs";
    "/send.mjs" => "text/javascript", "../ui/send.mjs";
    "/tour.mjs" => "text/javascript", "../ui/tour.mjs";
    "/style.css" => "text/css", "../ui/style.css";
    "/three.module.js" => "text/javascript", "../../clonemaker/app/ui/vendor/three.module.js";
    "/three.core.js" => "text/javascript", "../../clonemaker/app/ui/vendor/three.core.js";
    "/fonts/Inter-Regular.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Inter-Regular.ttf";
    "/fonts/Inter-Medium.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Inter-Medium.ttf";
    "/fonts/Inter-SemiBold.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Inter-SemiBold.ttf";
    "/fonts/Rajdhani-SemiBold.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Rajdhani-SemiBold.ttf";
    "/fonts/Rajdhani-Bold.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Rajdhani-Bold.ttf";
}

/// The note this program leaves in every folder it makes. Only a folder with this note is ever replaced.
pub const NOTE: &str = "Made by Uniform Maker.txt";

pub struct Server {
    listener: TcpListener,
    key: String,
    desk: Arc<Desk>,
    /// Whether a page has called since the last look.
    seen: AtomicBool,
    /// Folders this program has written, which the page may ask to show.
    made: Mutex<Vec<PathBuf>>,
    /// One export at a time.
    writing: Mutex<()>,
    remembering: Mutex<()>,
    /// Try the window with an invented game.
    pub invented: bool,
}

enum Answer {
    Json(Value),
    Bytes(&'static str, Vec<u8>),
}

fn body<T: for<'a> Deserialize<'a>>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|_| err("The page sent something unreadable."))
}

/// A JSON line's length, the JSON, then plain bytes: quicker than putting pictures into text.
fn packed(head: &Value, data: &[u8]) -> Answer {
    let mut head = head.to_string().into_bytes();
    // The numbers after it must start at a multiple of four.
    head.resize(head.len().next_multiple_of(4), b' ');
    let mut out = Vec::with_capacity(4 + head.len() + data.len());
    out.extend((head.len() as u32).to_le_bytes());
    out.extend(head);
    out.extend(data);
    Answer::Bytes("application/octet-stream", out)
}

fn pictures<'a>(list: impl Iterator<Item = &'a Picture>) -> Answer {
    let (mut head, mut data) = (Vec::new(), Vec::new());
    for p in list {
        head.push(
            json!({"texture": p.texture, "width": p.width, "height": p.height, "at": data.len()}),
        );
        data.extend(p.rgba.iter());
    }
    packed(&json!(head), &data)
}

fn state(t: &Table) -> Value {
    let d = &t.design;
    // `mark` tells the page when the picture itself is another one.
    let art = |a: &crate::engine::Art| json!({"name": a.name, "use": a.r#use, "mark": Arc::as_ptr(&a.bytes) as usize as u64 & 0xffff_ffff_ffff});
    let own: HashMap<usize, Value> = d
        .own
        .iter()
        .map(|(id, o)| (*id, json!({"look": o.look, "touched": o.touch_ups.iter().filter(|t| !t.far).count().max(!o.touch_ups.is_empty() as usize)})))
        .collect();
    json!({
        "rev": t.rev,
        "game": t.game.as_ref().map(|g| g.0.file_name().map_or_else(|| g.0.display().to_string(), |n| n.to_string_lossy().into_owned())),
        "name": d.name, "art": d.art.as_ref().map(art), "logo": d.logo.as_ref().map(art), "starter": d.starter, "cloth": d.cloth,
        "keepOnePart": d.keep_one_part, "mirroredLogo": d.mirrored_logo, "own": own, "stamps": t.stamps, "flat": t.flat, "canUndo": t.can_undo(), "canRedo": t.can_redo(), "practice": t.practicing(),
        "unsaved": t.design != t.saved, "mayHoldGameArt": d.may_hold_game_art(), "news": t.news,
        "watched": t.watched.iter().map(|w| json!({
            "slot": w.slot, "path": w.path, "file": w.path.file_name().map(|n| n.to_string_lossy().into_owned()),
            "problem": w.problem, "updates": w.updates,
        })).collect::<Vec<_>>(),
    })
}

#[derive(Deserialize)]
struct Id {
    id: usize,
}

impl Server {
    pub fn bind(port: u16, home: Option<PathBuf>) -> Result<Self> {
        let seed = std::collections::hash_map::RandomState::new();
        let key = (0..2)
            .map(|i| {
                format!(
                    "{:016x}",
                    std::hash::BuildHasher::hash_one(&seed, (i, std::process::id()))
                )
            })
            .collect();
        Ok(Self {
            listener: TcpListener::bind((Ipv4Addr::LOCALHOST, port))?,
            key,
            desk: Desk::new(home),
            seen: AtomicBool::new(true),
            made: Mutex::default(),
            writing: Mutex::default(),
            remembering: Mutex::default(),
            invented: false,
        })
    }

    /// The address to open, with the key that lets this window talk to the program.
    pub fn url(&self) -> Result<String> {
        Ok(format!(
            "http://{}/#{}",
            self.listener.local_addr()?,
            self.key
        ))
    }

    /// Return when no page has called for ten minutes. Sleep does not count, so a closed laptop keeps its window.
    pub fn wait_until_closed(&self) {
        let mut quiet = 0;
        while quiet < 40 {
            std::thread::sleep(Duration::from_secs(15));
            quiet += 1;
            if self.seen.swap(false, Ordering::Relaxed) {
                quiet = 0;
            }
        }
        self.keep();
    }
    fn keep(&self) {
        let d = self.desk.table().mine();
        self.desk.keep(&d);
    }

    fn cache(&self) -> PathBuf {
        match &self.desk.home {
            Some(h) => h.join("prepared"),
            None => std::env::temp_dir().join("uniform-maker-prepared"),
        }
    }

    pub fn open_game(&self, path: &Path) -> Result<()> {
        let game: Arc<dyn Source> = if self.invented && path.ends_with(invented::NAME) {
            Arc::new(Invented)
        } else {
            let path = paths::real(path)
                .map_err(|_| err("Your game is not where it was. Choose it again."))?;
            fs::create_dir_all(self.cache())?;
            Arc::new(Game::open(&path, &self.cache())?)
        };
        if let Some(home) = &self.desk.home {
            desk::write_whole(&home.join("game.txt"), path.to_string_lossy().as_bytes())?;
        }
        self.desk.set_game(path.into(), game);
        Ok(())
    }

    fn remembered(&self) -> serde_json::Map<String, Value> {
        let file = self.desk.home.as_ref().map(|h| h.join("window.json"));
        file.and_then(|f| fs::read(f).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    /// The game from last time.
    fn last_game(&self) -> Option<PathBuf> {
        let text = fs::read_to_string(self.desk.home.as_ref()?.join("game.txt")).ok()?;
        Some(text.trim().into())
            .filter(|p: &PathBuf| p.exists() || (self.invented && p.ends_with(invented::NAME)))
    }

    /// Write a folder and leave our note in it.
    fn write_folder(
        &self,
        target: &Path,
        text: &str,
        make: impl FnOnce(&Path) -> Result<Report>,
    ) -> Result<Value> {
        let _one = desk::lock(&self.writing);
        let ours = |p: &Path| p.join(NOTE).is_file();
        let (report, replaced) = folders::put(target, ours, |p| {
            let r = make(p)?;
            fs::write(p.join(NOTE), text.replace('\n', "\r\n"))?;
            Ok(r)
        })?;
        desk::lock(&self.made).push(target.into());
        Ok(
            json!({"folder": target, "files": report.files, "characters": report.characters, "notes": report.notes, "replaced": replaced}),
        )
    }

    fn character_folder(&self, id: usize) -> Result<PathBuf> {
        let game = self.desk.game()?;
        let who = game
            .characters()
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| err("Unknown character."))?;
        let t = self.desk.table();
        let design = folders::clean_name(&t.design.name).unwrap_or_else(|_| "My uniform".into());
        let base = folders::usual("Documents")
            .or_else(std::env::home_dir)
            .ok_or_else(|| err("There is no Documents folder."))?;
        Ok(base
            .join("Uniform Maker")
            .join(design)
            .join(folders::clean_name(&who.name)?))
    }

    fn call(&self, url: &str, name: &str, bytes: Vec<u8>) -> Result<Answer> {
        let desk = &self.desk;
        let done = || Ok(Answer::Json(Value::Null));
        Ok(Answer::Json(match url {
            "/api/state" => {
                let last = self.last_game();
                let mut s = state(&desk.table());
                s["last"] = json!(last);
                s["remembered"] = json!(self.remembered());
                s["about"] = json!({"version": crate::VERSION, "computer": format!("{} {}", match std::env::consts::OS { "macos" => "Mac", "windows" => "Windows", _ => "Linux" }, std::env::consts::ARCH)});
                s
            }
            "/api/wait" => {
                #[derive(Deserialize)]
                struct Input {
                    rev: u64,
                }
                state(&desk.wait(body::<Input>(&bytes)?.rev, Duration::from_secs(25)))
            }
            "/api/browse" => {
                #[derive(Deserialize)]
                struct Input {
                    path: String,
                    want: String,
                }
                let i: Input = body(&bytes)?;
                folders::browse(&i.path, &i.want)?
            }
            "/api/open-game" => {
                #[derive(Deserialize)]
                struct Input {
                    path: PathBuf,
                }
                self.open_game(&body::<Input>(&bytes)?.path)?;
                Value::Null
            }
            "/api/characters" => {
                let game = desk.game()?;
                json!({"characters": game.characters(), "starters": game.starters()})
            }
            "/api/art" | "/api/logo" => {
                let slot = if url == "/api/art" {
                    Slot::Art
                } else {
                    Slot::Logo
                };
                desk.take(slot, Path::new(name), bytes)?;
                desk.stop_watching(slot);
                Value::Null
            }
            // Where does the picture that was just dropped lie? Then it can be watched with one click.
            "/api/find" => {
                let slot: Slot = body(&bytes)?;
                let art = {
                    let t = desk.table();
                    match slot {
                        Slot::Art => t.design.art.clone(),
                        _ => t.design.logo.clone(),
                    }
                };
                json!(art.and_then(|a| folders::find_same(&a.name, &a.bytes)))
            }
            "/api/watch" => {
                #[derive(Deserialize)]
                struct Input {
                    slot: Slot,
                    path: PathBuf,
                }
                let i: Input = body(&bytes)?;
                desk.watch(i.slot, i.path)?;
                Value::Null
            }
            "/api/stop-watching" => {
                desk.stop_watching(body(&bytes)?);
                Value::Null
            }
            "/api/change" => {
                #[derive(Deserialize)]
                #[serde(rename_all = "camelCase", deny_unknown_fields)]
                struct Input {
                    name: Option<String>,
                    r#use: Option<ImageUse>,
                    starter: Option<Option<Chosen>>,
                    cloth: Option<Option<[u8; 3]>>,
                    keep_one_part: Option<bool>,
                    mirrored_logo: Option<bool>,
                    /// Take the image or the logo away.
                    remove: Option<Slot>,
                    /// A color being dragged: not a step for Undo.
                    #[serde(default)]
                    passing: bool,
                }
                // Tell "no color" (null) from "not mentioned".
                let v: Value = body(&bytes)?;
                let mut i: Input = body(&bytes)?;
                if v.get("starter").is_some_and(Value::is_null) {
                    i.starter = Some(None);
                }
                if v.get("cloth").is_some_and(Value::is_null) {
                    i.cloth = Some(None);
                }
                if let Some(slot) = i.remove {
                    desk.stop_watching(slot);
                }
                let step = match (i.passing, &i.name) {
                    (true, _) => Step::Passing,
                    (_, Some(_)) => Step::None,
                    _ => Step::Whole,
                };
                desk.change(step, |d| {
                    if let Some(n) = i.name {
                        d.name = n.chars().filter(|c| !c.is_control()).take(60).collect();
                    }
                    if let (Some(u), Some(a)) = (i.r#use, &mut d.art) {
                        a.r#use = u;
                    }
                    if let Some(s) = i.starter {
                        d.starter = s;
                    }
                    if let Some(c) = i.cloth {
                        d.cloth = c;
                    }
                    if let Some(k) = i.keep_one_part {
                        d.keep_one_part = k;
                    }
                    if let Some(m) = i.mirrored_logo {
                        d.mirrored_logo = m;
                    }
                    match i.remove {
                        Some(Slot::Art) => d.art = None,
                        Some(Slot::Logo) => d.logo = None,
                        _ => {}
                    }
                    Ok(())
                })?;
                Value::Null
            }
            "/api/character" => {
                #[derive(Deserialize)]
                struct Input {
                    id: usize,
                    look: Option<String>,
                    #[serde(default)]
                    forget: bool,
                }
                let i: Input = body(&bytes)?;
                if i.id >= CHARACTERS {
                    return Err(err("Unknown character."));
                }
                if i.forget {
                    desk.forget(i.id)?;
                } else {
                    desk.change(Step::Whole, |d| {
                        d.own.entry(i.id).or_default().look = i.look;
                        Ok(())
                    })?;
                }
                Value::Null
            }
            "/api/undo" => {
                desk.undo()?;
                Value::Null
            }
            "/api/redo" => {
                desk.redo()?;
                Value::Null
            }
            "/api/practice" => {
                if body::<bool>(&bytes)? {
                    desk.practice()?;
                } else {
                    desk.end_practice()?;
                }
                Value::Null
            }
            // Small things the page wants to find again next time. The browser forgets them, because the address changes at every start.
            "/api/remember" => {
                let new: serde_json::Map<String, Value> = body(&bytes)?;
                let _one = desk::lock(&self.remembering);
                let mut all = self.remembered();
                all.extend(new);
                if let Some(home) = &desk.home {
                    desk::write_whole(
                        &home.join("window.json"),
                        json!(all).to_string().as_bytes(),
                    )?;
                }
                Value::Null
            }
            // Front and back of one character, painted or original.
            "/api/card" => {
                #[derive(Deserialize)]
                struct Input {
                    id: usize,
                    size: u32,
                    #[serde(default)]
                    original: bool,
                }
                let i: Input = body(&bytes)?;
                let size = i.size.clamp(32, 640);
                let game = desk.game()?;
                let (stamp, painted) = if i.original {
                    (0, None)
                } else {
                    let (stamp, p) = desk.paint_near(i.id)?;
                    (stamp, Some(p))
                };
                let list = painted.as_ref().map_or(&[][..], |p| &p.pictures);
                let mut data = game.thumbnail(i.id, list, false, size)?;
                data.extend(game.thumbnail(i.id, list, true, size)?);
                let head = json!({"width": size * 3 / 4, "height": size, "stamp": stamp, "notes": painted.as_ref().map(|p| &p.notes)});
                return Ok(packed(&head, &data));
            }
            "/api/model" => {
                #[derive(Deserialize)]
                struct Input {
                    id: usize,
                    far: bool,
                }
                let i: Input = body(&bytes)?;
                let (mut head, mut data) = (Vec::new(), Vec::new());
                for p in desk.game()?.model(i.id, i.far)? {
                    head.push(json!({"corners": p.positions.len() / 3, "at": data.len(), "texture": p.texture, "color": p.color, "wrap": p.wrap, "seeThrough": p.see_through}));
                    for list in [&p.positions, &p.normals, &p.uvs] {
                        data.extend(list.iter().flat_map(|v| v.to_le_bytes()));
                    }
                }
                return Ok(packed(&json!(head), &data));
            }
            "/api/pictures" => {
                #[derive(Deserialize)]
                struct Input {
                    id: usize,
                    far: bool,
                    original: bool,
                }
                let i: Input = body(&bytes)?;
                return Ok(if i.original {
                    pictures(desk.game()?.stock(i.id)?.iter().filter(|p| p.far == i.far))
                } else {
                    pictures(
                        desk.paint(i.id)?
                            .1
                            .pictures
                            .iter()
                            .filter(|p| p.far == i.far),
                    )
                });
            }
            // A small picture of the uploaded image or logo, or of a starter in the artist's colors.
            "/api/preview" => {
                #[derive(Deserialize)]
                struct Input {
                    slot: Option<Slot>,
                    starter: Option<Chosen>,
                    size: u32,
                }
                let i: Input = body(&bytes)?;
                let game = desk.game()?;
                let art = {
                    let t = desk.table();
                    match i.slot {
                        Some(Slot::Art) => t.design.art.clone(),
                        Some(_) => t.design.logo.clone(),
                        None => None,
                    }
                };
                let (w, h, rgba) = match (art, i.starter) {
                    (Some(a), _) => game.picture(&a)?,
                    (_, Some(s)) => game.flat(&Design {
                        starter: Some(s),
                        ..Design::default()
                    })?,
                    _ => return Err(err("There is no picture yet.")),
                };
                let (w, h, rgba) = smaller(w, h, rgba, i.size.clamp(16, 1024));
                return Ok(packed(&json!({"width": w, "height": h}), &rgba));
            }
            "/api/advice" => {
                let d = desk.table().design.clone();
                json!(desk.game()?.advice(&d)?)
            }
            "/api/template" => {
                #[derive(Deserialize)]
                struct Input {
                    design: bool,
                    psd: bool,
                }
                let i: Input = body(&bytes)?;
                let d = desk.table().design.clone();
                let file = desk.game()?.template(i.design.then_some(&*d), i.psd)?;
                return Ok(Answer::Bytes("application/octet-stream", file));
            }
            // Save one character's pictures, open the folder and watch it.
            "/api/touch-up" => {
                let id = body::<Id>(&bytes)?.id;
                desk.table().not_practice()?;
                let game = desk.game()?;
                let design = desk.table().design.clone();
                let files = game.touch_up_files(id, &design)?;
                let folder = self.character_folder(id)?;
                fs::create_dir_all(&folder)?;
                desk.stop_watching(Slot::Character(id));
                // Files the artist may have painted are kept under another name, never lost.
                for (name, data) in &files {
                    let file = folder.join(name);
                    if fs::read(&file).is_ok_and(|old| old != *data) {
                        let kept = (1..)
                            .map(|i| folder.join(format!("Earlier {i}")).join(name))
                            .find(|p| !p.exists());
                        if let Some(kept) = kept {
                            fs::create_dir_all(kept.parent().unwrap_or(&folder))?;
                            fs::rename(&file, kept)?;
                        }
                    }
                    desk::write_whole(&file, data)?;
                }
                desk.watch(Slot::Character(id), folder.clone())?;
                desk::lock(&self.made).push(folder.clone());
                let names: Vec<&String> = files.iter().map(|f| &f.0).collect();
                json!({"folder": folder, "files": names})
            }
            // A painted file dropped onto a character.
            "/api/painted" => {
                let (id, name) = name
                    .split_once('/')
                    .ok_or_else(|| err("Unknown character."))?;
                let id = id.parse().map_err(|_| err("Unknown character."))?;
                desk.take(Slot::Character(id), Path::new(name), bytes)?;
                Value::Null
            }
            // Finished textures with Rio's own names: each goes to the characters that have it. All of them are one step for Undo.
            "/api/named" => {
                #[derive(Deserialize)]
                struct File {
                    name: String,
                    size: usize,
                }
                let bad = || err("The page sent something unreadable.");
                let from = bytes
                    .get(..4)
                    .and_then(|b| b.try_into().ok())
                    .map(|b| u32::from_le_bytes(b) as usize + 4)
                    .ok_or_else(bad)?;
                let files: Vec<File> = body(bytes.get(4..from).ok_or_else(bad)?)?;
                let game = desk.game()?;
                let design = desk.table().design.clone();
                let people = game.characters();
                let (mut at, mut groups) = (from, Vec::new());
                let (mut unknown, mut problems) = (Vec::new(), Vec::new());
                for f in files {
                    let end = at.checked_add(f.size).ok_or_else(bad)?;
                    let data = bytes.get(at..end).ok_or_else(bad)?;
                    at = end;
                    match game.read_named(&design, &f.name, data) {
                        Ok(list) if list.is_empty() => unknown.push(f.name),
                        Ok(list) => groups.push(list),
                        Err(e) => problems.push(json!({"name": f.name, "problem": e.message})),
                    }
                }
                let ids: std::collections::BTreeSet<usize> =
                    groups.iter().flatten().map(|n| n.0).collect();
                let added: Vec<&String> = people
                    .iter()
                    .filter(|p| ids.contains(&p.id))
                    .map(|p| &p.name)
                    .collect();
                let shared = if groups.is_empty() {
                    vec![]
                } else {
                    desk.drop_named(groups)?
                };
                json!({"added": added, "unknown": unknown, "problems": problems, "shared": shared})
            }
            // The last dropped pictures are for one character only.
            "/api/only" => {
                desk.only(body::<Id>(&bytes)?.id)?;
                Value::Null
            }
            // Questions about pictures that several characters share in the game, one for each touched-up character.
            "/api/shared" => {
                let (all, open) = desk.shared()?;
                let mut list: Vec<Value> = Vec::new();
                for s in &open {
                    let mut others: Vec<usize> = Vec::new();
                    let mut parts: Vec<&str> = Vec::new();
                    if list.iter().any(|l| l["id"] == s.id) {
                        continue;
                    }
                    for s in open.iter().filter(|o| o.id == s.id) {
                        others.extend(&s.others);
                        parts.push(&s.part);
                    }
                    others.sort();
                    others.dedup();
                    parts.sort();
                    parts.dedup();
                    list.push(json!({"id": s.id, "others": others, "parts": parts}));
                }
                json!({"open": list, "apart": !all.is_empty(), "dropped": desk.still_dropped()})
            }
            "/api/share" => {
                #[derive(Deserialize)]
                struct Input {
                    id: usize,
                    everyone: bool,
                }
                let i: Input = body(&bytes)?;
                desk.answer(i.id, i.everyone)?;
                Value::Null
            }
            "/api/save" => {
                return Ok(Answer::Bytes("application/json", desk.save()?.into_bytes()));
            }
            "/api/open" => {
                let text = String::from_utf8(bytes)
                    .map_err(|_| err("This file is not a Uniform Maker design."))?;
                desk.open(Design::from_json(&text)?)?;
                Value::Null
            }
            "/api/new" => {
                desk.open(Design::default())?;
                Value::Null
            }
            "/api/rio" => json!(folders::rio()),
            "/api/export" => {
                #[derive(Deserialize)]
                struct Input {
                    /// "rio" straight into Project Rio, "pack" or "league" into a new folder.
                    kind: String,
                    folder: PathBuf,
                    name: String,
                    #[serde(default)]
                    overlay: bool,
                }
                let i: Input = body(&bytes)?;
                let name = folders::clean_name(&i.name)?;
                desk.table().not_practice()?;
                let game = desk.game()?;
                let d = desk.table().design.clone();
                let own = d.own.values().any(|o| !o.touch_ups.is_empty());
                if !own
                    && d.art.is_none()
                    && d.starter.is_none()
                    && d.logo.is_none()
                    && d.cloth.is_none()
                {
                    return Err(err(
                        "There is no uniform yet. Drop an image or choose a design first.",
                    ));
                }
                match &*i.kind {
                    "rio" | "pack" => {
                        let parent = if i.kind == "rio" {
                            let p = folders::pack_folder(&i.folder)?;
                            // Rio makes this folder itself at its first use.
                            if !p.is_dir() {
                                fs::create_dir(&p)?;
                            }
                            p
                        } else {
                            paths::real(&i.folder).map_err(|_| err("That folder is not there."))?
                        };
                        // A touch-up that only one of several characters may show needs the player code in Rio.
                        if game.shared_touch_ups(&d)?.is_empty() {
                            self.write_folder(&parent.join(&name), PACK_NOTE, |p| {
                                game.rio_pack(&d, p)
                            })?
                        } else {
                            let note = format!("{PACK_NOTE}\n{CODE_NOTE}");
                            let mut r = self.write_folder(&parent.join(&name), &note, |p| {
                                game.rio_pack_apart(&d, p)
                            })?;
                            r["code"] = json!(CHARACTER_CODE);
                            r
                        }
                    }
                    "league" => {
                        let parent =
                            paths::real(&i.folder).map_err(|_| err("That folder is not there."))?;
                        let note = if i.overlay {
                            OVERLAY_NOTE
                        } else {
                            REPLACE_NOTE
                        };
                        self.write_folder(&parent.join(&name), note, |p| {
                            game.league_pictures(&d, p, i.overlay)
                        })?
                    }
                    _ => return Err(err("Choose what to export.")),
                }
            }
            "/api/show" => {
                #[derive(Deserialize)]
                struct Input {
                    path: PathBuf,
                }
                let path = body::<Input>(&bytes)?.path;
                if !desk::lock(&self.made).contains(&path) {
                    return Err(err("Only folders made here can be opened."));
                }
                show_folder(&path);
                Value::Null
            }
            "/api/clear" => {
                Game::clear_cache(&self.cache())?;
                Value::Null
            }
            "/api/quit" => {
                self.keep();
                self.desk.wake();
                std::thread::spawn(|| {
                    // Time for the answers that are on their way.
                    std::thread::sleep(Duration::from_millis(700));
                    std::process::exit(0);
                });
                return done();
            }
            _ => return Err(err("Unknown request.")),
        }))
    }

    pub fn run(self: Arc<Self>) {
        for stream in self.listener.incoming().flatten() {
            let server = self.clone();
            std::thread::spawn(move || {
                let _ = server.answer(stream);
            });
        }
    }

    fn answer(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_nodelay(true)?;
        stream.set_read_timeout(Some(Duration::from_secs(60)))?;
        let host = self.listener.local_addr()?.to_string();
        let mut r = BufReader::new(stream);
        // Several requests over one connection: a wall of 54 needs many.
        loop {
            let mut line = String::new();
            if (&mut r).take(8192).read_line(&mut line)? == 0 {
                return Ok(());
            }
            let mut words = line.split_whitespace();
            let (method, url) = (
                words.next().unwrap_or("").to_owned(),
                words.next().unwrap_or("").to_owned(),
            );
            let mut heads = HashMap::new();
            for _ in 0..100 {
                let mut l = String::new();
                (&mut r).take(16384).read_line(&mut l)?;
                match l.trim_end().split_once(':') {
                    Some((k, v)) => heads.insert(k.to_ascii_lowercase(), v.trim().to_owned()),
                    None => break,
                };
            }
            let head = |k: &str| heads.get(k).map_or("", |v| v);
            let out = r.get_ref().try_clone()?;
            // Another website cannot know the address and the key together.
            if head("host") != host || (method == "POST" && head("x-key") != self.key) {
                return reply(
                    &out,
                    "403 Forbidden",
                    "text/plain",
                    b"Open Uniform Maker again.",
                );
            }
            self.seen.store(true, Ordering::Relaxed);
            if method != "POST" {
                match asset(&url) {
                    Some((kind, data)) => reply(&out, "200 OK", kind, data)?,
                    None => reply(&out, "404 Not Found", "text/plain", b"")?,
                }
                continue;
            }
            let size: usize = head("content-length").parse().unwrap_or(0);
            if size > LARGEST {
                return reply(
                    &out,
                    "413 Too Large",
                    "application/json",
                    br#"{"error":"That file is larger than 256 MB. Save a smaller copy."}"#,
                );
            }
            let mut bytes = vec![0; size];
            r.read_exact(&mut bytes)?;
            let name = decode(head("x-name"));
            // A fault in one picture must not end the program.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.call(&url, &name, bytes)
            }))
            .unwrap_or_else(|_| {
                Err(err(
                    "Something went wrong inside Uniform Maker. Your design is safe.",
                ))
            });
            self.seen.store(true, Ordering::Relaxed);
            match result {
                Ok(Answer::Json(v)) => {
                    reply(&out, "200 OK", "application/json", v.to_string().as_bytes())?
                }
                Ok(Answer::Bytes(kind, data)) => reply(&out, "200 OK", kind, &data)?,
                Err(e) => reply(
                    &out,
                    "400 Bad Request",
                    "application/json",
                    json!({"error": e.message}).to_string().as_bytes(),
                )?,
            }
        }
    }
}

const PACK_NOTE: &str = "A uniform for every character, for Project Rio.

Each character has one look here, for both teams. For two different uniforms in one game, use League Desk.
In Rio: Textures, tick Load Custom Textures, Refresh, pick this pack on the left, Add, Apply.

This pack contains pictures made from your game, so please don't post it. To share the uniform, send the design file instead
(Save design in Uniform Maker). Each player opens it there and makes the pack from their own game.

Uniform Maker replaces this folder when you export again under the same name. Do not keep your own files in it.
";
const CODE_NOTE: &str = "Some touch-ups here are on one character only, although the game gives several characters the same picture. For that Rio needs the
code in \"Code for Rio.txt\": Mods, Mario Superstar Baseball, Add New Code, paste it, Save, and tick it. In an online game both players
need the same code and the same pack. Only in No Game Mode, never in ranked games. Use only one player code at a time.
Without the code everybody still wears the uniform, and only these touch-ups are missing.
";
const OVERLAY_NOTE: &str = "Pictures for League Desk, with only your own paint on them.

In League Desk: Artwork, choose the club and the character, Original overlay, Add PNGs, and pick the files from that character's folder.
Keep the file names. They hold your own paint, so you may share them, unless Uniform Maker warned you.
Leave the folder \"Needs the newer League Desk\" alone until you have the next League Desk: today's version refuses those files. With the
newer one, also add the files from the character's folder in there, to the same layer.
";
const REPLACE_NOTE: &str = "Complete pictures for League Desk.

In League Desk: Artwork, choose the club and the character, Private replacement, Add PNGs, and pick the files from that character's folder.
Keep the file names. These pictures contain parts of the game. Keep them on your own computer.
Leave the folder \"Needs the newer League Desk\" alone until you have the next League Desk: today's version refuses those files. With the
newer one, also add the files from the character's folder in there, to the same layer.
";

/// `%C3%89clair.png` as `Éclair.png`.
fn decode(text: &str) -> String {
    let b = text.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| {
                text.get(i + 1..i + 3)
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
            })
            .flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn smaller(w: u32, h: u32, rgba: Vec<u8>, most: u32) -> (u32, u32, Vec<u8>) {
    if w.max(h) <= most {
        return (w, h, rgba);
    }
    let k = most as f64 / w.max(h) as f64;
    let (nw, nh) = (
        ((w as f64 * k) as u32).max(1),
        ((h as f64 * k) as u32).max(1),
    );
    match image::RgbaImage::from_raw(w, h, rgba) {
        Some(p) => (nw, nh, image::imageops::thumbnail(&p, nw, nh).into_raw()),
        None => (0, 0, vec![]),
    }
}

fn show_folder(path: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = Command::new(program).arg(path).spawn();
}

fn reply(mut s: &TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)?;
    s.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(home: Option<PathBuf>) -> (Arc<Server>, String, String) {
        let mut server = Server::bind(0, home).unwrap();
        server.invented = true;
        let server = Arc::new(server);
        let url = server.url().unwrap();
        let (address, key) = url
            .strip_prefix("http://")
            .unwrap()
            .split_once("/#")
            .unwrap();
        let running = server.clone();
        std::thread::spawn(move || running.run());
        (server, address.into(), key.into())
    }
    fn ask(address: &str, request: &[u8]) -> Vec<u8> {
        let mut s = TcpStream::connect(address).unwrap();
        s.write_all(request).unwrap();
        s.shutdown(std::net::Shutdown::Write).unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        out
    }
    fn json_of(a: Answer) -> Value {
        match a {
            Answer::Json(v) => v,
            Answer::Bytes(..) => panic!("bytes"),
        }
    }

    #[test]
    fn only_the_window_can_talk_to_it() {
        let (_s, address, key) = start(None);
        let post = |host: &str, key: &str, path: &str, size: usize| {
            let r = format!(
                "POST {path} HTTP/1.1\r\nHost: {host}\r\nX-Key: {key}\r\nContent-Length: {size}\r\n\r\n"
            );
            String::from_utf8_lossy(&ask(&address, r.as_bytes())).into_owned()
        };
        assert!(post(&address, &key, "/api/state", 0).starts_with("HTTP/1.1 200"));
        assert!(post(&address, &key, "/api/state", 0).contains(crate::VERSION));
        // Git may give Windows other line ends
        assert_eq!(
            include_str!("../docs/START_HERE.txt").lines().next(),
            Some(format!("UNIFORM MAKER {}", crate::VERSION.to_uppercase()).as_str())
        );
        for denied in [
            post("evil.example", &key, "/api/state", 0),
            post(&address, "", "/api/state", 0),
            post(&address, "wrong", "/api/quit", 0),
            String::from_utf8_lossy(&ask(
                &address,
                b"GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n",
            ))
            .into_owned(),
        ] {
            assert!(denied.starts_with("HTTP/1.1 403"), "{denied}");
        }
        assert!(post(&address, &key, "/api/art", LARGEST + 1).starts_with("HTTP/1.1 413"));
        let page = ask(
            &address,
            format!("GET / HTTP/1.1\r\nHost: {address}\r\n\r\n").as_bytes(),
        );
        let page = String::from_utf8_lossy(&page);
        assert!(page.contains("Uniform Maker") && !page.contains(&key));
        assert!(post(&address, &key, "/api/characters", 0).contains("Choose your game first"));
    }

    #[test]
    fn from_an_image_to_a_pack_in_a_made_up_rio() {
        let temp = tempfile::tempdir().unwrap();
        let (s, ..) = start(Some(temp.path().join("home")).inspect(|h| fs::create_dir(h).unwrap()));
        s.open_game(Path::new(invented::NAME)).unwrap();
        let call = |url: &str, v: Value| s.call(url, "", v.to_string().into_bytes());
        let rio = temp.path().join("Rio");
        fs::create_dir_all(rio.join("Config")).unwrap();
        let export = |kind: &str, folder: &Path, name: &str| {
            call(
                "/api/export",
                json!({"kind": kind, "folder": folder, "name": name}),
            )
        };
        assert!(
            export("rio", &rio, "Reds")
                .err()
                .unwrap()
                .message
                .contains("no uniform yet")
        );
        let png = mssb_clone_core::custom_textures::rgba_png(2, 2, &[200; 16]).unwrap();
        s.call("/api/art", "My shirt.png", png).unwrap();
        let state = json_of(call("/api/state", json!({})).unwrap());
        assert_eq!(
            (&state["art"]["name"], &state["art"]["use"]),
            (&json!("My shirt.png"), &json!("fabric"))
        );
        // During the tour nothing can be saved or exported.
        call("/api/practice", json!(true)).unwrap();
        for url in ["/api/save", "/api/touch-up"] {
            let no = call(url, json!({"id": 1})).err().unwrap();
            assert!(no.message.contains("practice"));
        }
        let no = export("rio", &rio, "Reds").err().unwrap();
        assert!(no.message.contains("practice"));
        call("/api/practice", json!(false)).unwrap();
        let packs = rio.join("TexturePacks");
        fs::create_dir(&packs).unwrap();
        fs::create_dir(packs.join("Other")).unwrap();
        fs::write(packs.join("Other").join("a.png"), "x").unwrap();
        let one = json_of(export("rio", &rio, "Reds").unwrap());
        assert_eq!(one["replaced"], false);
        assert_eq!(
            json_of(export("rio", &packs, "Reds").unwrap())["replaced"],
            true
        );
        assert!(export("rio", &packs, "Other").is_err());
        assert!(export("rio", temp.path(), "Reds").is_err());
        let mut names: Vec<_> = fs::read_dir(&packs)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["Other", "Reds"]);
        assert!(packs.join("Reds").join(NOTE).is_file());
        assert_eq!(
            fs::read_dir(rio.join("Config")).unwrap().count(),
            0,
            "no setting of Rio is touched"
        );
        // Saved, forgotten and opened again.
        let Answer::Bytes(_, text) = call("/api/save", json!({})).unwrap() else {
            panic!()
        };
        call("/api/new", json!({})).unwrap();
        s.call("/api/open", "", text.clone()).unwrap();
        let Answer::Bytes(_, again) = call("/api/save", json!({})).unwrap() else {
            panic!()
        };
        assert_eq!(text, again);
        assert!(call("/api/show", json!({"path": temp.path()})).is_err());
    }

    #[test]
    fn names_from_the_page() {
        assert_eq!(decode("%C3%89clair%20100%.png"), "Éclair 100%.png");
        assert_eq!(decode("%"), "%");
        assert_eq!(decode("%é"), "%é");
    }
}
