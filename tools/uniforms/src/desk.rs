//! The open design: what changed since when, undo, the saved copy for next time, and the files that are being watched.
use crate::{
    engine::{Art, Chosen, Design, ImageUse, Own, Painted, Result, Shared, TouchUp},
    err,
    source::Source,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime},
};

pub const CHARACTERS: usize = 54;
/// Painted characters kept in memory.
const KEEP: usize = 6;
/// Largest file the window accepts.
pub const LARGEST: usize = 256 << 20;

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a watched file is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Slot {
    Art,
    Logo,
    /// A folder with one character's pictures.
    Character(usize),
}

pub struct Watched {
    pub slot: Slot,
    pub path: PathBuf,
    /// Size and time of every file as last read, or as last seen while it was still changing.
    known: HashMap<PathBuf, Stamp>,
    /// Why the last save could not be read.
    pub problem: Option<String>,
    /// Times a save was taken over.
    pub updates: u32,
}
type Stamp = (u64, SystemTime);

#[derive(Default)]
pub struct Table {
    pub game: Option<(PathBuf, Arc<dyn Source>)>,
    pub design: Arc<Design>,
    /// Counts every change the page should hear about.
    pub rev: u64,
    /// When each character last changed.
    pub stamps: Vec<u64>,
    /// When the flat picture of the design last changed.
    pub flat: u64,
    undo: Vec<Arc<Design>>,
    redo: Vec<Arc<Design>>,
    /// A color is being dragged: its start is already in `undo`.
    dragging: bool,
    pub watched: Vec<Watched>,
    painted: Vec<(usize, u64, Arc<Painted>)>,
    /// The design as last written to or read from a file by the user.
    pub saved: Arc<Design>,
    /// Pictures that several characters share in the game: character, picture, far. True: a touch-up goes to everybody who has it, also when it
    /// is saved again. False: only to this one. Not in the list: not asked yet.
    answers: HashMap<(usize, usize, bool), bool>,
    /// What the last drop of finished pictures did, for "only this one" afterwards.
    dropped: Option<Dropped>,
    /// The person's own work while the tour uses a practice design.
    shelf: Option<Shelf>,
    /// Said once to the page, such as the reason a design could not be restored.
    pub news: Option<String>,
}

/// Lets only as many characters be painted at once as this computer can take. More would only cost memory and make each one late.
#[derive(Default)]
struct Gate {
    inside: Mutex<usize>,
    out: Condvar,
}
struct Busy<'a>(&'a Gate);
impl Gate {
    fn enter(&self) -> Busy<'_> {
        let most = std::thread::available_parallelism()
            .map_or(2, |n| n.get())
            .clamp(3, 5)
            - 1;
        let n = lock(&self.inside);
        let n = self.out.wait_while(n, |n| *n >= most);
        *n.unwrap_or_else(|e| e.into_inner()) += 1;
        Busy(self)
    }
    fn free(&self) -> bool {
        *lock(&self.inside) == 0
    }
}
impl Drop for Busy<'_> {
    fn drop(&mut self) {
        *lock(&self.0.inside) -= 1;
        self.0.out.notify_one();
    }
}

struct Dropped {
    /// One picture each, for every character that has it.
    groups: Vec<Vec<(usize, TouchUp)>>,
    before: HashMap<usize, Vec<TouchUp>>,
}

struct Shelf {
    answers: HashMap<(usize, usize, bool), bool>,
    design: Arc<Design>,
    saved: Arc<Design>,
    undo: Vec<Arc<Design>>,
    redo: Vec<Arc<Design>>,
    watched: Vec<Watched>,
}

/// How a change counts for Undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Whole,
    /// One of many while a color is being dragged. All of them together are one step.
    Passing,
    None,
}

pub struct Desk {
    table: Mutex<Table>,
    bell: Condvar,
    painting: Gate,
    /// The app's own folder. None: nothing is remembered (tests).
    pub home: Option<PathBuf>,
}

impl Desk {
    pub fn new(home: Option<PathBuf>) -> Arc<Self> {
        let design = Arc::new(Design::default());
        let desk = Arc::new(Self {
            table: Mutex::new(Table {
                saved: design.clone(),
                design,
                rev: 1,
                stamps: vec![1; CHARACTERS],
                flat: 1,
                ..Table::default()
            }),
            bell: Condvar::new(),
            painting: Gate::default(),
            home,
        });
        desk.restore();
        let weak = Arc::downgrade(&desk);
        std::thread::spawn(move || {
            let mut kept = 0;
            let mut since = Instant::now();
            loop {
                std::thread::sleep(Duration::from_millis(400));
                let Some(desk) = weak.upgrade() else { return };
                desk.look_at_files();
                let (rev, design) = {
                    let t = lock(&desk.table);
                    (t.rev, t.mine())
                };
                // Remember the design a moment after the last change, not at every step of a color slider.
                if kept == 0 {
                    kept = rev;
                }
                if rev != kept && since.elapsed() > Duration::from_secs(2) {
                    desk.keep(&design);
                    kept = rev;
                    since = Instant::now();
                }
            }
        });
        desk
    }

    pub fn table(&self) -> MutexGuard<'_, Table> {
        lock(&self.table)
    }
    fn file(&self, name: &str) -> Option<PathBuf> {
        self.home.as_ref().map(|h| h.join(name))
    }
    /// Write the open design into the app's folder, for the next start.
    pub fn keep(&self, design: &Design) {
        let Some(file) = self.file("last.uniform") else {
            return;
        };
        if let Ok(text) = design.to_json() {
            let _ = write_whole(&file, text.as_bytes());
        }
    }
    fn restore(&self) {
        let Some(text) = self
            .file("last.uniform")
            .and_then(|f| fs::read_to_string(f).ok())
        else {
            return;
        };
        let mut t = self.table();
        match Design::from_json(&text) {
            Ok(d) => {
                t.answers = settled(&d);
                t.design = Arc::new(d);
                t.saved = t.design.clone();
            }
            Err(e) => {
                t.news = Some(format!(
                    "Your last design could not be opened again. {}",
                    e.message
                ))
            }
        }
    }

    pub fn game(&self) -> Result<Arc<dyn Source>> {
        let t = self.table();
        t.game
            .as_ref()
            .map(|g| g.1.clone())
            .ok_or_else(|| err("Choose your game first."))
    }
    /// Prepare the characters in the order of the wall while nobody asks for one. The first uniform then appears much sooner.
    fn warm_up(self: &Arc<Self>, game: &Arc<dyn Source>) {
        let (desk, game) = (Arc::downgrade(self), Arc::downgrade(game));
        std::thread::spawn(move || {
            let list: Vec<usize> = game
                .upgrade()
                .map_or(vec![], |g| g.characters().iter().map(|c| c.id).collect());
            for id in list {
                // Another game, or the program ends.
                let (Some(desk), Some(game)) = (desk.upgrade(), game.upgrade()) else {
                    return;
                };
                while !desk.painting.free() {
                    std::thread::sleep(Duration::from_millis(15));
                }
                let _ = game.warm(id);
            }
        });
    }
    pub fn set_game(self: &Arc<Self>, path: PathBuf, game: Arc<dyn Source>) {
        self.warm_up(&game);
        let mut t = self.table();
        t.rev += 1;
        let rev = t.rev;
        t.stamps = vec![rev; CHARACTERS];
        t.flat = rev;
        t.painted.clear();
        t.game = Some((path, game));
        self.bell.notify_all();
    }

    /// Answer everybody who waits for news, before the program ends.
    pub fn wake(&self) {
        self.table().rev += 1;
        self.bell.notify_all();
    }

    /// Wait until something newer than `rev` has happened, or for `at_most`.
    pub fn wait(&self, rev: u64, at_most: Duration) -> MutexGuard<'_, Table> {
        let t = self.table();
        self.bell
            .wait_timeout_while(t, at_most, |t| t.rev <= rev)
            .map_or_else(|e| e.into_inner().0, |r| r.0)
    }

    /// Change the design. Only characters that look different afterwards get a new stamp.
    pub fn change(&self, step: Step, f: impl FnOnce(&mut Design) -> Result<()>) -> Result<()> {
        let game = self.game()?;
        let mut t = self.table();
        let mut new = (*t.design).clone();
        f(&mut new)?;
        t.put(new, step, &*game);
        self.bell.notify_all();
        Ok(())
    }
    pub fn open(&self, d: Design) -> Result<()> {
        let game = self.game()?;
        let mut t = self.table();
        t.watched.clear();
        t.answers = settled(&d);
        t.put(d, Step::Whole, &*game);
        t.saved = t.design.clone();
        t.rev += 1;
        self.bell.notify_all();
        Ok(())
    }
    /// Start with an empty practice design for the tour. The person's own work waits on the shelf and stays the one that is kept.
    pub fn practice(&self) -> Result<()> {
        let game = self.game()?;
        let mut t = self.table();
        if t.shelf.is_none() {
            t.shelf = Some(Shelf {
                answers: std::mem::take(&mut t.answers),
                design: t.design.clone(),
                saved: t.saved.clone(),
                undo: std::mem::take(&mut t.undo),
                redo: std::mem::take(&mut t.redo),
                watched: std::mem::take(&mut t.watched),
            });
            t.put(Design::default(), Step::None, &*game);
            t.rev += 1;
        }
        self.bell.notify_all();
        Ok(())
    }
    /// The tour is over: everything is as it was before.
    pub fn end_practice(&self) -> Result<()> {
        let game = self.game()?;
        let mut t = self.table();
        if let Some(own) = t.shelf.take() {
            t.put((*own.design).clone(), Step::None, &*game);
            (t.design, t.saved) = (own.design, own.saved);
            t.answers = own.answers;
            (t.undo, t.redo, t.watched) = (own.undo, own.redo, own.watched);
            t.rev += 1;
        }
        self.bell.notify_all();
        Ok(())
    }

    /// The open design as a file. From now on it counts as saved.
    pub fn save(&self) -> Result<String> {
        let mut t = self.table();
        t.not_practice()?;
        let text = t.design.to_json()?;
        t.saved = t.design.clone();
        t.rev += 1;
        self.bell.notify_all();
        Ok(text)
    }
    pub fn undo(&self) -> Result<()> {
        let game = self.game()?;
        let mut t = self.table();
        if let Some(d) = t.undo.pop() {
            let now = t.design.clone();
            t.redo.push(now);
            t.put((*d).clone(), Step::None, &*game);
        }
        self.bell.notify_all();
        Ok(())
    }

    pub fn redo(&self) -> Result<()> {
        let game = self.game()?;
        let mut t = self.table();
        if let Some(d) = t.redo.pop() {
            let now = t.design.clone();
            t.undo.push(now);
            t.put((*d).clone(), Step::None, &*game);
        }
        self.bell.notify_all();
        Ok(())
    }

    /// The near pictures of a character, for the wall. Not kept: the wall keeps what it shows.
    pub fn paint_near(&self, id: usize) -> Result<(u64, Arc<Painted>)> {
        let game = self.game()?;
        let (stamp, design) = {
            let t = self.table();
            let stamp = *t.stamps.get(id).ok_or_else(|| err("Unknown character."))?;
            (stamp, t.design.clone())
        };
        let _busy = self.painting.enter();
        Ok((stamp, Arc::new(game.paint_near(id, &design)?)))
    }
    /// A character painted with the open design, from memory when nothing changed.
    pub fn paint(&self, id: usize) -> Result<(u64, Arc<Painted>)> {
        let game = self.game()?;
        let (stamp, design) = {
            let t = self.table();
            let stamp = *t.stamps.get(id).ok_or_else(|| err("Unknown character."))?;
            if let Some(p) = t.painted.iter().find(|p| p.0 == id && p.1 == stamp) {
                return Ok((stamp, p.2.clone()));
            }
            (stamp, t.design.clone())
        };
        let _busy = self.painting.enter();
        let done = Arc::new(game.paint(id, &design)?);
        let mut t = self.table();
        t.painted.retain(|p| p.0 != id);
        if t.painted.len() >= KEEP {
            t.painted.remove(0);
        }
        t.painted.push((id, stamp, done.clone()));
        Ok((stamp, done))
    }

    pub fn watch(&self, slot: Slot, path: PathBuf) -> Result<()> {
        // Read it once now, so that watching starts with the picture that is on the disk.
        let known = stamps(&path)
            .ok_or_else(|| err("That file is not there any more. Choose it again."))?;
        if let Slot::Art | Slot::Logo = slot {
            let bytes = read(&path)?;
            self.take(slot, &path, bytes)?;
        }
        let mut t = self.table();
        t.watched.retain(|w| w.slot != slot);
        t.watched.push(Watched {
            slot,
            path,
            known,
            problem: None,
            updates: 0,
        });
        t.rev += 1;
        self.bell.notify_all();
        Ok(())
    }
    pub fn stop_watching(&self, slot: Slot) {
        let mut t = self.table();
        t.watched.retain(|w| w.slot != slot);
        t.rev += 1;
        self.bell.notify_all();
    }

    /// Use the bytes of a file for its place in the design.
    pub fn take(&self, slot: Slot, path: &Path, bytes: Vec<u8>) -> Result<()> {
        let game = self.game()?;
        let name = path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        match slot {
            Slot::Art => {
                let mut art = game.read_art(&name, bytes)?;
                self.change(Step::Whole, |d| {
                    // The same file keeps the answer the artist gave to "Use it as".
                    if let Some(old) = d.art.as_ref().filter(|o| o.name == art.name) {
                        art.r#use = old.r#use;
                    }
                    d.art = Some(art);
                    Ok(())
                })
            }
            Slot::Logo => {
                let mut art = game.read_art(&name, bytes)?;
                art.r#use = ImageUse::Logo;
                self.change(Step::Whole, |d| {
                    d.logo = Some(art);
                    Ok(())
                })
            }
            Slot::Character(id) => {
                let design = self.table().design.clone();
                let new = game.read_touch_up(id, &design, &name, &bytes)?;
                let answers = self.table().answers.clone();
                let mut copies = vec![];
                for t in &new {
                    if answers.get(&(id, t.texture, t.far)) == Some(&true) {
                        copies.extend(game.share(id, t)?);
                    }
                }
                self.change(Step::Whole, |d| {
                    // The new list also holds what was there before and still counts.
                    d.own.entry(id).or_default().touch_ups = new;
                    lay(d, copies);
                    Ok(())
                })
            }
        }
    }

    /// Touch-ups that others would show too in a plain pack: all of them, and those that nobody was asked about yet.
    pub fn shared(&self) -> Result<(Vec<Shared>, Vec<Shared>)> {
        let game = self.game()?;
        let (design, answers) = {
            let t = self.table();
            (t.design.clone(), t.answers.clone())
        };
        let all = game.shared_touch_ups(&design)?;
        let new = all.iter();
        // "Everybody" that was undone is an open question again.
        let new = new.filter(|s| answers.get(&(s.id, s.texture, s.far)) != Some(&false));
        let new = new.cloned().collect();
        Ok((all, new))
    }
    /// The answer for every open question about one character.
    pub fn answer(&self, id: usize, everyone: bool) -> Result<()> {
        let game = self.game()?;
        let open = self.shared()?.1;
        let design = self.table().design.clone();
        let mine = design.own.get(&id).map_or(&[][..], |o| &o.touch_ups);
        let mut copies = vec![];
        let mut keys = vec![];
        for s in open.iter().filter(|s| s.id == id) {
            keys.push((id, s.texture, s.far));
            let t = mine
                .iter()
                .find(|t| (t.texture, t.far) == (s.texture, s.far));
            if let (true, Some(t)) = (everyone, t) {
                copies.extend(game.share(id, t)?);
            }
        }
        {
            let mut t = self.table();
            t.answers.extend(keys.into_iter().map(|k| (k, everyone)));
            t.rev += 1;
        }
        self.change(Step::Whole, |d| {
            lay(d, copies);
            Ok(())
        })
    }
    /// Take the paint off one character, and off everybody who got a copy of it.
    pub fn forget(&self, id: usize) -> Result<()> {
        self.stop_watching(Slot::Character(id));
        let game = self.game()?;
        let (design, answers) = {
            let t = self.table();
            (t.design.clone(), t.answers.clone())
        };
        let mut copies = vec![];
        for t in design.own.get(&id).iter().flat_map(|o| &o.touch_ups) {
            if answers.get(&(id, t.texture, t.far)) == Some(&true) {
                copies.extend(game.share(id, t)?);
            }
        }
        self.table().answers.retain(|k, _| k.0 != id);
        self.change(Step::Whole, |d| {
            d.own.entry(id).or_default().touch_ups.clear();
            for (other, c) in &copies {
                if let Some(o) = d.own.get_mut(other) {
                    o.touch_ups.retain(|t| !same_paint(t, c));
                }
            }
            Ok(())
        })
    }
    /// Finished pictures under Rio's names, each for everybody who has it. Tells who has all of the shared ones, for "only this one".
    pub fn drop_named(&self, groups: Vec<Vec<(usize, TouchUp)>>) -> Result<Vec<usize>> {
        let mut both: Option<Vec<usize>> = None;
        for g in &groups {
            let ids = people(g);
            if ids.len() > 1 {
                both = Some(match both {
                    Some(b) => b.into_iter().filter(|i| ids.contains(i)).collect(),
                    None => ids,
                });
            }
        }
        let before = {
            let t = self.table();
            let own = t.design.own.iter();
            own.map(|(id, o)| (*id, o.touch_ups.clone())).collect()
        };
        self.change(Step::Whole, |d| {
            lay(d, groups.iter().flatten().cloned().collect());
            Ok(())
        })?;
        self.table().dropped = Some(Dropped { groups, before });
        Ok(both.unwrap_or_default())
    }
    /// Whether the last dropped pictures are still where they were put: then "only this one" can be offered.
    pub fn still_dropped(&self) -> bool {
        let t = self.table();
        let has = |(id, c): &(usize, TouchUp)| {
            let own = t.design.own.get(id);
            own.is_some_and(|o| o.touch_ups.iter().any(|t| same_paint(t, c)))
        };
        t.dropped
            .as_ref()
            .is_some_and(|d| d.groups.iter().flatten().all(has))
    }
    /// The last dropped pictures belong to this character only. The others get back what they had.
    pub fn only(&self, id: usize) -> Result<()> {
        let Some(last) = self.table().dropped.take() else {
            return Ok(());
        };
        let mine = |g: &&Vec<(usize, TouchUp)>| people(g).len() > 1 && people(g).contains(&id);
        let groups: Vec<_> = last.groups.iter().filter(mine).collect();
        {
            let mut t = self.table();
            for (_, c) in groups.iter().flat_map(|g| g.iter()).filter(|c| c.0 == id) {
                t.answers.insert((id, c.texture, c.far), false);
            }
            t.rev += 1;
        }
        self.change(Step::Whole, |d| {
            for (other, c) in groups.into_iter().flatten().filter(|c| c.0 != id) {
                let own = d.own.entry(*other).or_default();
                own.touch_ups.retain(|t| !same_paint(t, c));
                let old = last.before.get(other).into_iter().flatten();
                let old = old.filter(|t| (t.texture, t.far) == (c.texture, c.far));
                own.touch_ups.extend(old.cloned());
            }
            Ok(())
        })
    }

    /// One look at every watched file. A save counts once size and time stand still between two looks: Photoshop writes in
    /// steps, may lock the file meanwhile, or puts a new file in place of the old one.
    fn look_at_files(&self) {
        let list: Vec<(Slot, PathBuf)> = {
            let t = self.table();
            t.watched.iter().map(|w| (w.slot, w.path.clone())).collect()
        };
        for (slot, path) in list {
            // Gone for a moment while it is being replaced: look again later.
            let Some(now) = stamps(&path) else { continue };
            let mut ready = Vec::new();
            {
                let mut t = self.table();
                let Some(w) = t
                    .watched
                    .iter_mut()
                    .find(|w| w.slot == slot && w.path == path)
                else {
                    continue;
                };
                if w.pending(&now, &mut ready) {
                    continue;
                }
            }
            for (file, stamp) in ready {
                // Locked: try again at the next look.
                let Ok(bytes) = read(&file) else { continue };
                if stamps(&file).and_then(|s| s.get(&file).copied()) != Some(stamp) {
                    continue;
                }
                let result = self.take(slot, &file, bytes);
                let mut t = self.table();
                if let Some(w) = t
                    .watched
                    .iter_mut()
                    .find(|w| w.slot == slot && w.path == path)
                {
                    // In GIMP people save the .xcf and export beside it. Once an export arrived, the .xcf is no problem.
                    let both = w.updates > 0 && path.is_dir() && has_ending(&file, "xcf");
                    w.known.insert(file, stamp);
                    w.updates += result.is_ok() as u32;
                    if !both {
                        w.problem = result.err().map(|e| e.message);
                    }
                }
                t.rev += 1;
                self.bell.notify_all();
            }
        }
    }
}

/// Give characters touch-ups. A new one takes the place of an older one on the same picture.
fn lay(d: &mut Design, list: Vec<(usize, TouchUp)>) {
    for (id, t) in list {
        let own = d.own.entry(id).or_default();
        own.touch_ups
            .retain(|o| (o.texture, o.far) != (t.texture, t.far));
        own.touch_ups.push(t);
    }
}
/// The characters in a list of touch-ups, each once.
fn people(list: &[(usize, TouchUp)]) -> Vec<usize> {
    let mut ids: Vec<usize> = list.iter().map(|t| t.0).collect();
    ids.sort();
    ids.dedup();
    ids
}
fn same_paint(a: &TouchUp, b: &TouchUp) -> bool {
    (a.texture, a.far) == (b.texture, b.far) && a.png == b.png
}
/// A design that is opened was finished before: each touch-up is where the person wanted it, and nobody is asked again.
fn settled(d: &Design) -> HashMap<(usize, usize, bool), bool> {
    let own = d.own.iter();
    own.flat_map(|(id, o)| o.touch_ups.iter().map(|t| ((*id, t.texture, t.far), false)))
        .collect()
}

impl Watched {
    /// Files that changed and now stand still. True when there is nothing to do.
    fn pending(
        &mut self,
        now: &HashMap<PathBuf, Stamp>,
        ready: &mut Vec<(PathBuf, Stamp)>,
    ) -> bool {
        // `known` under a marker name holds what the last look saw of a file that was changing.
        for (file, stamp) in now {
            if self.known.get(file) == Some(stamp) {
                continue;
            }
            let mut seen = file.clone().into_os_string();
            seen.push(".being-saved");
            if self.known.insert(seen.into(), *stamp) == Some(*stamp) {
                ready.push((file.clone(), *stamp));
            }
        }
        ready.is_empty()
    }
}

/// Size and time of a file, or of every picture in a folder. None when it cannot be seen.
fn stamps(path: &Path) -> Option<HashMap<PathBuf, Stamp>> {
    let one = |p: &Path| {
        let m = fs::metadata(p).ok()?;
        (m.is_file() && m.len() > 0)
            .then(|| (m.len(), m.modified().unwrap_or(SystemTime::UNIX_EPOCH)))
    };
    if !path.is_dir() {
        return Some([(path.to_path_buf(), one(path)?)].into());
    }
    let list = fs::read_dir(path).ok()?.flatten().map(|e| e.path());
    let out: HashMap<PathBuf, Stamp> = list
        .filter(|p| is_picture(p))
        .filter_map(|p| one(&p).map(|s| (p, s)))
        .collect();
    Some(out)
}

/// Everything the engine reads, and GIMP's own file, because that one deserves an answer too. Not the copies that Krita keeps while
/// somebody paints: ".Mario.psd-autosave.kra" and "Mario.kra~".
pub fn is_picture(p: &Path) -> bool {
    let hidden = p
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.'));
    let known = ["png", "jpg", "jpeg", "psd", "webp", "kra", "ora", "xcf"];
    !hidden && known.iter().any(|k| has_ending(p, k))
}
fn has_ending(p: &Path, ending: &str) -> bool {
    p.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ending))
}

pub fn read(path: &Path) -> Result<Vec<u8>> {
    if fs::metadata(path)?.len() > LARGEST as u64 {
        return Err(err("That file is larger than 256 MB. Save a smaller copy."));
    }
    Ok(fs::read(path)?)
}

/// Write a file in one step: a half-written one never takes its place.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let folder = path.parent().ok_or_else(|| err("Choose a folder."))?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    std::io::Write::write_all(&mut file, bytes)?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

impl Table {
    fn put(&mut self, mut new: Design, step: Step, game: &dyn Source) {
        new.own.retain(|_, o| *o != Own::default());
        let old = self.design.clone();
        let started = std::mem::replace(&mut self.dragging, step == Step::Passing);
        if *old == new {
            return;
        }
        self.rev += 1;
        let rev = self.rev;
        let (paint_old, paint_new) = (look(&old), look(&new));
        let all = paint_old != paint_new;
        if all {
            self.flat = rev;
        }
        let part = old.keep_one_part != new.keep_one_part;
        let keeps: Vec<usize> = if part && !all {
            game.characters()
                .iter()
                .filter(|c| c.own_part.is_some())
                .map(|c| c.id)
                .collect()
        } else {
            vec![]
        };
        for (id, stamp) in self.stamps.iter_mut().enumerate() {
            if all || keeps.contains(&id) || old.own.get(&id) != new.own.get(&id) {
                *stamp = rev;
            }
        }
        if step != Step::None {
            self.redo.clear();
        }
        if step != Step::None && !started {
            self.undo.push(old);
            if self.undo.len() > 40 {
                self.undo.remove(0);
            }
        }
        self.design = Arc::new(new);
    }
    /// The person's own design, also during the tour.
    pub fn mine(&self) -> Arc<Design> {
        self.shelf
            .as_ref()
            .map_or(&self.design, |s| &s.design)
            .clone()
    }
    pub fn practicing(&self) -> bool {
        self.shelf.is_some()
    }
    pub fn not_practice(&self) -> Result<()> {
        if self.practicing() {
            return Err(err(
                "This is the practice uniform of the tour. End the tour to go on with your own.",
            ));
        }
        Ok(())
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

type Look<'a> = (
    Option<&'a Art>,
    Option<&'a Art>,
    Option<&'a Chosen>,
    Option<[u8; 3]>,
    bool,
);
/// The parts of a design that show on every character.
fn look(d: &Design) -> Look<'_> {
    (
        d.art.as_ref(),
        d.logo.as_ref(),
        d.starter.as_ref(),
        d.cloth,
        d.mirrored_logo,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invented::Invented;

    fn desk() -> Arc<Desk> {
        let d = Desk::new(None);
        d.set_game("invented".into(), Arc::new(Invented));
        d
    }
    fn png(c: u8) -> Vec<u8> {
        mssb_clone_core::custom_textures::rgba_png(4, 4, &[c; 64]).unwrap()
    }
    fn until(what: &str, f: impl Fn() -> bool) {
        let start = Instant::now();
        while !f() {
            assert!(start.elapsed() < Duration::from_secs(8), "{what}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn only_what_changed_is_drawn_again() {
        let d = desk();
        let stamps = || d.table().stamps.clone();
        let differ = |a: &[u64], b: &[u64]| (0..54).filter(|&i| a[i] != b[i]).collect::<Vec<_>>();
        let a = stamps();
        d.change(Step::Whole, |x| {
            x.name = "Reds".into();
            Ok(())
        })
        .unwrap();
        assert!(
            differ(&a, &stamps()).is_empty(),
            "a name changes no picture"
        );
        d.change(Step::Whole, |x| {
            x.own.entry(2).or_default().look = Some("bold".into());
            Ok(())
        })
        .unwrap();
        let b = stamps();
        assert_eq!(differ(&a, &b), [2]);
        d.change(Step::Whole, |x| {
            x.keep_one_part = false;
            Ok(())
        })
        .unwrap();
        let c = stamps();
        assert_eq!(
            differ(&b, &c),
            (0..54).filter(|i| i % 7 == 3).collect::<Vec<_>>()
        );
        d.change(Step::Whole, |x| {
            x.cloth = Some([1, 2, 3]);
            Ok(())
        })
        .unwrap();
        assert_eq!(differ(&c, &stamps()).len(), 54);
        for _ in 0..4 {
            d.undo().unwrap();
        }
        assert_eq!(*d.table().design, Design::default());
        for (c, step) in [
            (1, Step::Passing),
            (2, Step::Passing),
            (3, Step::Passing),
            (3, Step::Whole),
        ] {
            d.change(step, |x| {
                x.cloth = Some([c; 3]);
                Ok(())
            })
            .unwrap();
        }
        d.undo().unwrap();
        assert_eq!(d.table().design.cloth, None, "a dragged color is one step");
        d.redo().unwrap();
        assert_eq!(d.table().design.cloth, Some([3; 3]));
        d.undo().unwrap();
        d.change(Step::Whole, |x| {
            x.cloth = Some([5; 3]);
            Ok(())
        })
        .unwrap();
        assert!(!d.table().can_redo(), "a new step ends the way forward");
        d.undo().unwrap();
        assert!(!d.table().can_undo());
        d.undo().unwrap();
    }

    #[test]
    fn the_tour_gives_everything_back() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("Mine.png");
        fs::write(&file, png(10)).unwrap();
        let d = desk();
        d.watch(Slot::Art, file.clone()).unwrap();
        d.change(Step::Whole, |x| {
            x.name = "Mine".into();
            Ok(())
        })
        .unwrap();
        d.save().unwrap();
        let before = d.table().design.clone();
        d.practice().unwrap();
        d.practice().unwrap();
        assert_eq!(*d.table().design, Design::default());
        d.take(Slot::Art, Path::new("Sample.png"), png(200))
            .unwrap();
        // The person's own file is saved meanwhile. The practice design does not take it, and it is not lost either.
        fs::write(&file, png(20)).unwrap();
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(*d.table().design.art.as_ref().unwrap().bytes, png(200));
        assert!(d.save().is_err(), "the practice design is never saved");
        assert_eq!(d.table().mine(), before);
        let stamps = d.table().stamps.clone();
        d.end_practice().unwrap();
        {
            let t = d.table();
            assert_eq!((&t.design, &t.saved), (&before, &before));
            assert!(t.can_undo() && t.watched.len() == 1 && t.stamps != stamps);
        }
        until("the save during the tour", || {
            *d.table().design.art.as_ref().unwrap().bytes == png(20)
        });
        d.end_practice().unwrap();
    }

    #[test]
    fn a_shared_picture_is_asked_about_once() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("shirt.png");
        fs::write(&file, png(1)).unwrap();
        let d = desk();
        let paint = |id: usize| {
            let t = d.table();
            let o = t.design.own.get(&id);
            o.and_then(|o| o.touch_ups.first().map(|t| t.png[..] == png(9)[..]))
        };
        let open = || d.shared().unwrap().1.len();
        d.watch(Slot::Character(20), temp.path().into()).unwrap();
        fs::write(&file, png(2)).unwrap();
        until("painted", || d.table().design.own.contains_key(&20));
        assert!(open() > 0);
        assert_eq!(paint(21), None, "nothing is shared before the answer");
        d.answer(20, true).unwrap();
        assert_eq!((open(), d.shared().unwrap().0.len()), (0, 0));
        d.undo().unwrap();
        assert!(open() > 0, "undone, so it is open again");
        d.answer(20, true).unwrap();
        // The next save goes to both, without another question.
        fs::write(&file, png(9)).unwrap();
        until("saved again", || paint(20) == Some(true));
        assert_eq!((paint(21), open()), (Some(true), 0));
        d.forget(20).unwrap();
        assert_eq!((paint(20), paint(21)), (None, None));
        // Only this one: it stays different, the export knows, and nobody asks again.
        d.take(Slot::Character(20), &file, png(9)).unwrap();
        d.answer(20, false).unwrap();
        assert_eq!((paint(20), paint(21), open()), (Some(true), None, 0));
        assert!(!d.shared().unwrap().0.is_empty());
        d.take(Slot::Character(20), &file, png(9)).unwrap();
        assert_eq!(open(), 0);
        // Opened again later: not asked either.
        let design = (*d.table().design).clone();
        d.open(design).unwrap();
        assert_eq!(open(), 0);
    }

    #[test]
    fn a_dropped_picture_goes_to_everybody_or_to_one() {
        let d = desk();
        let game = d.game().unwrap();
        let name = "tex1_64x64_invented21_14.png";
        let read = |c: u8| {
            let design = d.table().design.clone();
            game.read_named(&design, name, &png(c)).unwrap()
        };
        let has = |id: usize, c: u8| {
            let t = d.table();
            let o = t.design.own.get(&id);
            o.is_some_and(|o| o.touch_ups.iter().all(|t| t.png[..] == png(c)[..]))
        };
        // One group for each picture, near and far.
        let groups = |list: Vec<(usize, TouchUp)>| {
            let (far, near): (Vec<_>, Vec<_>) = list.into_iter().partition(|t| t.1.far);
            vec![near, far]
        };
        assert_eq!(d.drop_named(groups(read(5))).unwrap(), [20, 21]);
        assert!(has(20, 5) && has(21, 5) && d.still_dropped());
        d.undo().unwrap();
        assert!(!d.still_dropped());
        d.redo().unwrap();
        // Near and far of one character are not two characters.
        let design = d.table().design.clone();
        let own = "tex1_64x64_invented9_14.png";
        let one = game.read_named(&design, own, &png(1)).unwrap();
        assert!(d.drop_named(vec![one]).unwrap().is_empty());
        d.undo().unwrap();
        d.drop_named(groups(read(6))).unwrap();
        d.only(20).unwrap();
        assert!(
            has(20, 6) && has(21, 5),
            "the other one gets back what it had"
        );
        assert_eq!(
            d.shared().unwrap().1.iter().filter(|s| s.id == 20).count(),
            0
        );
    }

    /// The three ways a program saves: over the old file, a new file put in its place, and a half-written file first.
    #[test]
    fn a_watched_file_is_taken_after_every_kind_of_save() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("My shirt.png");
        fs::write(&file, png(10)).unwrap();
        let d = desk();
        d.watch(Slot::Art, file.clone()).unwrap();
        let has = |c: u8| {
            d.table()
                .design
                .art
                .as_ref()
                .is_some_and(|a| *a.bytes == png(c))
        };
        assert!(has(10));
        d.change(Step::Whole, |x| {
            x.art.as_mut().unwrap().r#use = ImageUse::Front;
            Ok(())
        })
        .unwrap();
        fs::write(&file, png(20)).unwrap();
        until("saved over", || has(20));
        let other = temp.path().join("~tmp");
        fs::write(&other, png(30)).unwrap();
        fs::remove_file(&file).unwrap();
        std::thread::sleep(Duration::from_millis(900));
        assert!(has(20), "a missing file changes nothing");
        fs::rename(&other, &file).unwrap();
        until("replaced", || has(30));
        fs::write(&file, &png(40)[..20]).unwrap();
        until("a broken file is reported", || {
            d.table().watched[0].problem.is_some()
        });
        assert!(has(30), "a broken file changes nothing");
        fs::write(&file, png(40)).unwrap();
        until("complete again", || has(40));
        let t = d.table();
        assert!(t.watched[0].problem.is_none());
        assert_eq!(t.design.art.as_ref().unwrap().r#use, ImageUse::Front);
    }

    #[test]
    fn a_character_folder_is_watched() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("shirt.png");
        fs::write(&file, png(1)).unwrap();
        let d = desk();
        let before = d.table().stamps.clone();
        d.watch(Slot::Character(7), temp.path().into()).unwrap();
        fs::write(&file, png(2)).unwrap();
        until("painted", || d.table().design.own.contains_key(&7));
        let after = d.table().stamps.clone();
        assert_eq!(
            (0..54)
                .filter(|&i| before[i] != after[i])
                .collect::<Vec<_>>(),
            [7]
        );
    }

    /// Files as GIMP and Krita leave them in the folder. Krita keeps the older one and a copy of the work in progress beside it.
    #[test]
    fn a_folder_painted_in_gimp_or_krita() {
        let from = |n: &str| {
            fs::read(format!("{}/tests/editors/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        };
        let temp = tempfile::tempdir().unwrap();
        let put = |name: &str, bytes: &[u8]| fs::write(temp.path().join(name), bytes).unwrap();
        put("Mario touch-up.png", &png(1));
        let d = desk();
        d.watch(Slot::Character(7), temp.path().into()).unwrap();
        let problem = || d.table().watched[0].problem.clone();
        let updates = || d.table().watched[0].updates;
        // GIMP: Ctrl+S first, then the export
        put("Mario touch-up.xcf", &from("gimp.xcf"));
        until("an .xcf is answered", || {
            problem().is_some_and(|p| p.contains("Export As"))
        });
        put("Mario touch-up.psd", &from("gimp.psd"));
        until("the export", || updates() == 1 && problem().is_none());
        put("Mario touch-up.xcf", &[from("gimp.xcf"), vec![0]].concat());
        put(".Mario touch-up.psd-autosave.kra", &from("krita.kra")[..99]);
        put("Mario touch-up.psd~", &from("krita.psd"));
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!((updates(), problem()), (1, None));
        for (i, end) in ["psd", "kra", "ora"].iter().enumerate() {
            put(
                &format!("Mario touch-up.{end}"),
                &from(&format!("krita.{end}")),
            );
            until(end, || updates() == 2 + i as u32);
        }
        assert_eq!(problem(), None);
        assert!(d.table().design.own.contains_key(&7));
    }

    #[test]
    fn the_design_comes_back_next_time() {
        let temp = tempfile::tempdir().unwrap();
        let d = Desk::new(Some(temp.path().into()));
        let mut design = Design {
            name: "Reds".into(),
            ..Design::default()
        };
        design.cloth = Some([9, 8, 7]);
        d.keep(&design);
        let again = Desk::new(Some(temp.path().into()));
        assert_eq!(*again.table().design, design);
        fs::write(temp.path().join("last.uniform"), "{").unwrap();
        let broken = Desk::new(Some(temp.path().into()));
        assert!(broken.table().news.is_some());
    }
}
