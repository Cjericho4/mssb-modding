//! The system's own window for choosing a file or a folder. No library: Windows has it as a COM object, macOS has `osascript`, and on Linux
//! the desktops bring `zenity` or `kdialog`. Where there is none, the page shows its own list.
use crate::fail::*;
use std::path::{Path, PathBuf};

/// What is asked for.
pub struct Ask<'a> {
    pub title: &'a str,
    pub folder: bool,
    /// Which files are shown at first: a name for them, and patterns such as `*.iso;*.rvz`.
    pub kinds: Option<(&'a str, &'a str)>,
    /// Where it starts, if that is a folder that exists.
    pub from: &'a Path,
}
#[derive(Debug, PartialEq)]
pub enum Answer {
    Chosen(PathBuf),
    /// The person has closed it.
    Nothing,
    /// This system has no such window that we know.
    NoWindow,
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod system {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr::{null, null_mut};

    type Object = *mut *const usize;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    const DIALOG: Guid = Guid(0xDC1C5A9C, 0xE88A, 0x4DDE, [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7]);
    const OPEN: Guid = Guid(0xD57C7288, 0xD4AD, 0x4768, [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60]);
    const ITEM: Guid = Guid(0x43826D1E, 0xE718, 0x42EE, [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE]);
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, how: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(class: *const Guid, outer: *const c_void, context: u32, what: *const Guid, out: *mut Object) -> i32;
        fn CoTaskMemFree(p: *const c_void);
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(path: *const u16, bind: *const c_void, what: *const Guid, out: *mut Object) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        #[rustfmt::skip]
        fn CreateWindowExW(
            more: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: *const c_void,
            menu: *const c_void,
            program: *const c_void,
            own: *const c_void,
        ) -> *mut c_void;
        fn DestroyWindow(window: *mut c_void) -> i32;
        fn SetForegroundWindow(window: *mut c_void) -> i32;
    }
    // the places of the functions in the objects' tables
    const RELEASE: usize = 2;
    const SHOW: usize = 3;
    const SET_FILE_TYPES: usize = 4;
    const SET_OPTIONS: usize = 9;
    const GET_OPTIONS: usize = 10;
    const SET_FOLDER: usize = 12;
    const SET_TITLE: usize = 17;
    const GET_RESULT: usize = 20;
    const GET_DISPLAY_NAME: usize = 5;
    /// Calls function number `$n` of an object.
    macro_rules! ask {
        ($o:expr, $n:expr $(, $t:ty = $v:expr)*) => {{
            let f: unsafe extern "system" fn(Object $(, $t)*) -> i32 = std::mem::transmute(*(*$o).add($n));
            f($o $(, $v)*)
        }};
    }
    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }
    const CANCELLED: i32 = 0x8007_04C7_u32 as i32;

    pub fn choose(a: &Ask) -> Answer {
        // SAFETY: the calls are those that the Windows headers describe; every object is released once, and only after it was made
        unsafe {
            let ready = CoInitializeEx(null(), 2 | 4); // one thread, no DDE
            if ready < 0 {
                return Answer::NoWindow;
            }
            let r = show(a);
            CoUninitialize();
            r
        }
    }
    unsafe fn show(a: &Ask) -> Answer {
        unsafe {
            let mut d: Object = null_mut();
            if CoCreateInstance(&DIALOG, null(), 1, &OPEN, &mut d) < 0 || d.is_null() {
                return Answer::NoWindow;
            }
            let mut options = 0u32;
            ask!(d, GET_OPTIONS, *mut u32 = &mut options);
            // real files only, which exist. 0x20: a folder. 8: the folder of this program stays as it is
            ask!(d, SET_OPTIONS, u32 = options | 0x1840 | 8 | if a.folder { 0x20 } else { 0 });
            let title = wide(a.title);
            ask!(d, SET_TITLE, *const u16 = title.as_ptr());
            let all = [wide("All files"), wide("*.*")];
            let kinds = a.kinds.map(|k| [wide(k.0), wide(k.1)]);
            if let Some(k) = &kinds {
                let list = [k[0].as_ptr(), k[1].as_ptr(), all[0].as_ptr(), all[1].as_ptr()];
                ask!(d, SET_FILE_TYPES, u32 = 2, *const *const u16 = list.as_ptr());
            }
            let mut from: Object = null_mut();
            if a.from.is_dir() && SHCreateItemFromParsingName(wide(a.from).as_ptr(), null(), &ITEM, &mut from) >= 0 && !from.is_null() {
                ask!(d, SET_FOLDER, Object = from);
                ask!(from, RELEASE);
            }
            // the browser is in front, not this program. A window that stays on top as the owner brings the other one to the front too
            let owner = CreateWindowExW(8 | 0x80, wide("Static").as_ptr(), title.as_ptr(), 0x8000_0000, 0, 0, 0, 0, null(), null(), null(), null());
            SetForegroundWindow(owner);
            let shown = ask!(d, SHOW, *mut c_void = owner);
            let mut answer = if shown == CANCELLED { Answer::Nothing } else { Answer::NoWindow };
            let mut item: Object = null_mut();
            if shown >= 0 && ask!(d, GET_RESULT, *mut Object = &mut item) >= 0 && !item.is_null() {
                let mut name: *mut u16 = null_mut();
                if ask!(item, GET_DISPLAY_NAME, u32 = 0x8005_8000, *mut *mut u16 = &mut name) >= 0 && !name.is_null() {
                    let n = (0..).take_while(|i| *name.add(*i) != 0).count();
                    answer = Answer::Chosen(std::ffi::OsString::from_wide(std::slice::from_raw_parts(name, n)).into());
                    CoTaskMemFree(name.cast());
                }
                ask!(item, RELEASE);
            }
            DestroyWindow(owner);
            ask!(d, RELEASE);
            answer
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::*;
    const SCRIPT: [&str; 14] = [
        "on run argv",
        "activate",
        "set t to item 1 of argv",
        "set f to item 3 of argv",
        "if item 2 of argv is \"folder\" then",
        "if f is \"\" then return POSIX path of (choose folder with prompt t)",
        "return POSIX path of (choose folder with prompt t default location (POSIX file f))",
        "end if",
        "if f is \"\" then return POSIX path of (choose file with prompt t)",
        "return POSIX path of (choose file with prompt t default location (POSIX file f))",
        "end run",
        "",
        "",
        "",
    ];
    pub fn choose(a: &Ask) -> Answer {
        let mut c = std::process::Command::new("/usr/bin/osascript");
        SCRIPT.iter().filter(|l| !l.is_empty()).for_each(|l| {
            c.args(["-e", l]);
        });
        c.arg("--").arg(a.title).arg(if a.folder { "folder" } else { "file" });
        c.arg(if a.from.is_dir() { a.from.as_os_str() } else { "".as_ref() });
        match super::run(c) {
            // "User canceled. (-128)"
            Some((false, _, e)) if e.contains("-128") => Answer::Nothing,
            Some((true, p, _)) => super::path(&p),
            _ => Answer::NoWindow,
        }
    }
}
#[cfg(all(unix, not(target_os = "macos")))]
mod system {
    use super::*;
    pub fn choose(a: &Ask) -> Answer {
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Answer::NoWindow;
        }
        let from = if a.from.is_dir() { a.from.to_path_buf() } else { std::env::home_dir().unwrap_or_else(|| "/".into()) };
        let mut z = std::process::Command::new("zenity");
        z.args(["--file-selection", "--title", a.title]).arg("--filename").arg(from.join(""));
        if a.folder {
            z.arg("--directory");
        }
        // on Linux capital letters count
        let both = |p: &str| p.split(';').flat_map(|p| [p.to_lowercase(), p.to_uppercase()]).collect::<Vec<_>>().join(" ");
        if let Some((n, p)) = a.kinds {
            z.args(["--file-filter", &format!("{n} | {}", both(p)), "--file-filter", "All files | *"]);
        }
        let mut k = std::process::Command::new("kdialog");
        k.args(["--title", a.title, if a.folder { "--getexistingdirectory" } else { "--getopenfilename" }]).arg(&from);
        if let Some((n, p)) = a.kinds {
            k.arg(format!("{n} ({})\nAll files (*)", both(p)));
        }
        for c in [z, k] {
            match super::run(c) {
                None => {}
                Some((true, p, _)) => return super::path(&p),
                Some((false, _, e)) if e.contains("cannot open display") || e.contains("could not connect to display") => {}
                Some(_) => return Answer::Nothing,
            }
        }
        Answer::NoWindow
    }
}
/// Did it end well, what did it print, and what as an error. None: there is no such program.
#[cfg(unix)]
fn run(mut c: std::process::Command) -> Option<(bool, String, String)> {
    let o = c.stdin(std::process::Stdio::null()).output().ok()?;
    Some((o.status.success(), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into()))
}
#[cfg(unix)]
fn path(p: &str) -> Answer {
    let p = p.trim_end_matches(['\n', '\r']);
    let p = if p.len() > 1 { p.trim_end_matches('/') } else { p };
    if p.is_empty() { Answer::Nothing } else { Answer::Chosen(p.into()) }
}

/// Only one at a time. Waits until the person has chosen.
pub fn choose(a: &Ask) -> Res<Answer> {
    static OPEN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_one) = OPEN.try_lock() else { return input("The window for choosing is already open. It may be behind the browser.") };
    Ok(system::choose(a))
}
