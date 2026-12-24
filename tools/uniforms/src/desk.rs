//! The open design: what changed since when, undo, the saved copy for next time, and the files that are being watched.
use crate::{
    engine::{Art, Chosen, Design, ImageUse, Own, Painted, Result},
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

struct Shelf {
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
                self.change(Step::Whole, |d| {
                    // The new list also holds what was there before and still counts.
                    d.own.entry(id).or_default().touch_ups = new;
                    Ok(())
                })
            }
        }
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
                    w.known.insert(file, stamp);
                    w.updates += result.is_ok() as u32;
                    w.problem = result.err().map(|e| e.message);
                }
                t.rev += 1;
                self.bell.notify_all();
            }
        }
    }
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

pub fn is_picture(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["png", "jpg", "jpeg", "psd", "webp"].contains(&e.to_ascii_lowercase().as_str())
    })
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
                "This is the practice uniform of the tour. End the tour to save or export your own.",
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
