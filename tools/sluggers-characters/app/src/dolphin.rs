//! The person's own Dolphin opens the images that this program cannot read itself: a Wii disc is locked, and only Dolphin has what unlocks it.
//! Its command line tool copies the image into an RVZ file in a work folder, which is deleted in every case.
use crate::container::{Container, is_container};
use crate::fail::*;
use crate::make::Say;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const WORK: &str = "sluggers-characters-temporary";
/// Room for the copy of either disc, with some to spare: as it is, or packed. The copies have about 1.63 and 1.25 GB.
const ROOM: u64 = 2_000_000_000;
const ROOM_PACKED: u64 = 1_600_000_000;
const NAMES: [&str; 5] = ["DolphinTool.exe", "dolphin-tool", "dolphin-emu-tool", "Contents/Helpers/dolphin-tool", "Contents/MacOS/dolphin-tool"];

/// Work folders and the running tool, for the case that the program is stopped from outside.
static OPEN: Mutex<(Vec<Folder>, Option<Child>)> = Mutex::new((vec![], None));
fn open() -> std::sync::MutexGuard<'static, (Vec<Folder>, Option<Child>)> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, PartialEq)]
struct Folder {
    path: PathBuf,
    /// Folders above it that were made for it. They go too if they are empty.
    above: Vec<PathBuf>,
}
impl Folder {
    fn delete(&self) {
        let _ = fs::remove_dir_all(&self.path);
        for a in &self.above {
            let _ = fs::remove_dir(a); // only works while it is empty
        }
    }
}
/// A work folder inside the output folder. It is deleted when this goes out of use.
pub struct Work(Folder);
impl Work {
    fn new(out: &Path) -> Res<Work> {
        static NUMBER: AtomicUsize = AtomicUsize::new(1);
        let cannot = |e: std::io::Error| Fail::Write(format!("Cannot write to {}: {e}", out.display()));
        let out = std::path::absolute(out).map_err(cannot)?;
        if !open().0.iter().any(|f| f.path.starts_with(&out)) {
            clean(&out);
        }
        let above = [out.join(WORK)].into_iter().chain(out.ancestors().take_while(|a| !a.exists()).map(PathBuf::from)).collect();
        let w = Work(Folder { path: out.join(WORK).join(NUMBER.fetch_add(1, Ordering::Relaxed).to_string()), above });
        open().0.push(w.0.clone());
        fs::create_dir_all(&w.0.path).map_err(cannot)?;
        Ok(w)
    }
}
impl Drop for Work {
    fn drop(&mut self) {
        self.0.delete();
        open().0.retain(|f| *f != self.0);
    }
}
/// The work folder of a run that was cut off, for example by a power failure.
pub fn clean(out: &Path) {
    let _ = fs::remove_dir_all(out.join(WORK));
}
pub fn is_work(name: &std::ffi::OsStr) -> bool {
    name == WORK
}
/// Ctrl+C, or the text window was closed: the tool ends, the work folders go.
pub fn guard() {
    let _ = ctrlc::set_handler(|| {
        let (folders, tool) = &mut *open();
        if let Some(mut t) = tool.take() {
            let _ = t.kill();
            let _ = t.wait();
        }
        folders.iter().for_each(Folder::delete);
        std::process::exit(130);
    });
}

/// How the tool is started.
#[derive(Debug, Clone, PartialEq)]
pub enum Tool {
    Program(PathBuf),
    Flatpak,
}
impl std::fmt::Display for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Tool::Program(p) => write!(f, "{}", p.display()),
            Tool::Flatpak => f.write_str("Dolphin from Flatpak"),
        }
    }
}
fn inside(folder: &Path) -> Option<Tool> {
    NAMES.iter().map(|n| folder.join(n)).find(|p| p.is_file()).map(Tool::Program)
}
/// The tool itself, or a Dolphin or Rio that has it: its program, its folder or its Mac app.
fn at(p: &Path) -> Option<Tool> {
    let right = p.file_name().is_some_and(|n| NAMES[..3].iter().any(|x| n.eq_ignore_ascii_case(x)));
    if p.is_file() { if right { Some(Tool::Program(p.into())) } else { inside(p.parent()?) } } else { inside(p) }
}
/// Looks where Dolphin and Rio usually are. A folder is searched together with the folders in it.
pub fn find(given: Option<&Path>) -> Res<Option<Tool>> {
    if let Some(p) = given {
        return at(p).map(Some).ok_or_else(|| {
            Fail::Input(format!("There is no DolphinTool at {}. It comes with Dolphin (https://dolphin-emu.org/download/, on a Mac version 2612 or newer). Or without it: {CONVERT} For a .wbfs or .ciso file: {EXTRACT}", p.display()))
        });
    }
    let home = std::env::home_dir().unwrap_or_default();
    let mut places: Vec<(PathBuf, usize)> = std::env::var_os("PATH").iter().flat_map(std::env::split_paths).map(|p| (p, 0)).collect();
    if cfg!(windows) {
        for v in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            places.extend(std::env::var_os(v).map(|p| (p.into(), 1)));
        }
        places.extend(["AppData/Local/Programs", "Desktop", "Downloads", "Documents", "OneDrive/Desktop", "OneDrive/Documents"].map(|d| (home.join(d), 2)));
        places.extend([("C:\\".into(), 1), ("C:\\Games".into(), 2)]);
    } else if cfg!(target_os = "macos") {
        places.extend([
            ("/Applications".into(), 1),
            (home.join("Applications"), 1),
            (home.join("Downloads"), 1),
            (home.join("Desktop"), 1),
            ("/opt/homebrew/bin".into(), 0),
            ("/usr/local/bin".into(), 0),
        ]);
    } else {
        places.extend([("/usr/games".into(), 0), ("/usr/lib/dolphin-emu".into(), 0), (home.join(".local/bin"), 0)]);
    }
    fn look(p: &Path, depth: usize) -> Option<Tool> {
        inside(p).or_else(|| {
            let mut l: Vec<PathBuf> = if depth == 0 { vec![] } else { fs::read_dir(p).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect() };
            l.sort();
            // a big folder of downloads must not take minutes
            l.iter().take(400).find_map(|p| look(p, depth - 1))
        })
    }
    let flatpak = || {
        let shared = Path::new("/var/lib/flatpak/app/org.DolphinEmu.dolphin-emu").is_dir() || home.join(".local/share/flatpak/app/org.DolphinEmu.dolphin-emu").is_dir();
        (cfg!(target_os = "linux") && shared).then_some(Tool::Flatpak)
    };
    Ok(places.iter().find_map(|(p, d)| look(p, *d)).or_else(flatpak))
}
const CONVERT: &str = "in Dolphin, right-click the game, Convert File, format RVZ, compression Zstandard, and choose the new .rvz file here.";
const EXTRACT: &str = "in Dolphin, right-click the game, Properties, Filesystem, right-click the disc, Extract Entire Disc, and choose that folder here.";
/// The way without the tool. Dolphin does not offer to convert a WBFS or CISO file.
fn by_hand(image: &Path) -> String {
    format!("Or without it: {}", if is_container(image) { EXTRACT } else { CONVERT })
}
pub fn missing(image: &Path) -> Fail {
    Fail::Input(format!(
        "To open this disc image, the program needs DolphinTool. It comes with Dolphin (https://dolphin-emu.org/download/, on a Mac version 2612 or newer) and was not found on this computer. {}",
        by_hand(image)
    ))
}
/// What the tool said last. In a fault of its own, Dolphin asks "Ignore and continue?", which nobody can answer here and which explains nothing.
fn reason(messages: &str) -> &str {
    if messages.contains("Ignore and continue") {
        return "Dolphin's converter stopped with a fault of its own";
    }
    messages.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("no message")
}

/// How the tool writes the copy, and about how many millions of bytes it gets. Reading a packed copy costs this program seconds, reading
/// a plain one almost nothing: so it is packed only if there is too little space otherwise. None: not even then is there enough.
/// `copy` = bytes of the GCZ file that is there at the same time, see container.rs.
pub fn way(free: u64, copy: u64) -> Option<(&'static [&'static str], usize)> {
    if free >= ROOM + copy {
        Some((&["-c", "none"], 1630))
    } else if free >= ROOM_PACKED + copy {
        Some((&["-c", "zstd", "-l", "1"], 1250))
    } else {
        None
    }
}

/// Copies an image into an RVZ file in a new work folder below `out`.
pub fn convert(image: &Path, out: &Path, tool: &Tool, say: Say) -> Res<(PathBuf, Work)> {
    // `OPEN` has a place for one running tool. A second caller waits until the first copy is finished
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    // a WBFS or CISO file is copied first, see container.rs
    let container = Container::open(image)?;
    let copy = container.as_ref().map_or(0, Container::room);
    let work = Work::new(out)?;
    // a system that does not say how much is free: just try
    let free = fs4::available_space(&work.0.path).unwrap_or(u64::MAX);
    let Some((packing, size)) = way(free, copy) else {
        return Err(Fail::Write(format!(
            "Not enough space: opening the disc image needs {:.1} GB for a short time, and {} has {:.1} GB free.",
            (ROOM_PACKED + copy) as f64 / 1e9,
            out.display(),
            free as f64 / 1e9
        )));
    };
    let (name, hint) = (image.display(), by_hand(image));
    // both steps in one bar, in millions of bytes. The size of the finished copy is known roughly
    let first = copy.div_ceil(1_000_000) as usize;
    let whole = first + if first > 0 { size } else { fs::metadata(image).map_or(size, |m| (m.len() / 1_000_000) as usize).clamp(1, size) };
    let mut image: PathBuf = image.canonicalize().map(crate::make::plain).unwrap_or(image.into());
    if let Some(c) = container {
        image = work.0.path.join("disc.gcz");
        let text = format!("Reading the {} file", c.kind);
        c.gcz(&image, &|done| say(((done / 1_000_000) as usize).min(first), whole, &text))?;
    }
    let (to, log) = (work.0.path.join("disc.rvz"), work.0.path.join("messages.txt"));
    let mut c = match tool {
        Tool::Program(p) => Command::new(p),
        Tool::Flatpak => {
            let mut c = Command::new("flatpak");
            c.arg("run").arg(format!("--filesystem={}", work.0.path.display())).arg(format!("--filesystem={}:ro", image.display()));
            c.args(["--command=dolphin-tool", "org.DolphinEmu.dolphin-emu"]);
            c
        }
    };
    let cannot = |e: std::io::Error| Fail::Input(format!("{tool} could not be started: {e}. {hint}"));
    let messages = fs::File::create(&log).map_err(|e| Fail::Write(format!("Cannot write to {}: {e}", out.display())))?;
    // -u keeps Dolphin's own files in the work folder too
    c.args(["convert", "-u"]).arg(work.0.path.join("user")).arg("-i").arg(&image).arg("-o").arg(&to);
    c.args(["-f", "rvz", "-b", "131072"]).args(packing).stdin(Stdio::null()).stdout(messages.try_clone().map_err(cannot)?).stderr(messages);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no black window
    open().1 = Some(c.spawn().map_err(cannot)?);
    let ended = loop {
        if let Some(t) = &mut open().1
            && let Some(s) = t.try_wait().map_err(cannot)?
        {
            break s;
        }
        let done = fs::metadata(&to).map_or(0, |m| m.len() / 1_000_000) as usize;
        if !say((first + done).min(whole - 1), whole, "Opening the disc image with your Dolphin") {
            if let Some(mut t) = open().1.take() {
                let _ = t.kill();
                let _ = t.wait();
            }
            return Err(Fail::Stopped);
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    open().1 = None;
    if !ended.success() || !to.is_file() {
        let messages = String::from_utf8_lossy(&fs::read(&log).unwrap_or_default()).into_owned();
        return input(format!("{tool} could not open the disc image {name} ({}). It may be damaged, or this Dolphin is very old. {hint}", reason(&messages)));
    }
    Ok((to, work))
}
