//! Folders on the artist's computer: the usual places, a picture's own folder, and Project Rio's pack folder.
use crate::{desk::is_picture, engine::Result, err, paths};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// A folder that Windows may have moved, for example into OneDrive. Its real place is in the registry.
#[cfg(windows)]
fn moved(name: &str) -> Option<PathBuf> {
    let key = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders")
        .ok()?;
    let id = match name {
        "Documents" => "Personal",
        "Pictures" => "My Pictures",
        "Downloads" => "{374DE290-123F-4565-9164-39C4925E467B}",
        other => other,
    };
    let text: String = key.get_value(id).ok()?;
    Some(expand(&text, |n| std::env::var(n).ok()))
}
#[cfg(not(windows))]
fn moved(_name: &str) -> Option<PathBuf> {
    None
}

/// `%USERPROFILE%\Desktop` with the variables filled in.
#[cfg_attr(not(windows), allow(dead_code))]
fn expand(text: &str, var: impl Fn(&str) -> Option<String>) -> PathBuf {
    let mut out = String::new();
    for (i, piece) in text.split('%').enumerate() {
        match (i % 2, var(piece)) {
            (1, Some(v)) => out += &v,
            _ => out += piece,
        }
    }
    out.into()
}

/// Desktop, Downloads, Documents or Pictures.
pub fn usual(name: &str) -> Option<PathBuf> {
    moved(name)
        .or_else(|| Some(std::env::home_dir()?.join(name)))
        .filter(|p| p.is_dir())
}

/// Shortcuts beside the folder list.
fn places() -> Vec<Value> {
    let mut out: Vec<Value> = ["Desktop", "Downloads", "Documents", "Pictures"]
        .into_iter()
        .filter_map(|n| usual(n).map(|p| json!({"name": n, "path": p})))
        .collect();
    if let Some(home) = std::env::home_dir() {
        out.push(json!({"name": "Home", "path": home}));
    }
    if cfg!(windows) {
        for letter in 'A'..='Z' {
            let drive = PathBuf::from(format!("{letter}:\\"));
            // Asking an empty card reader is slow and may open a message, so A and B are left out.
            if letter > 'B' && drive.is_dir() {
                out.push(json!({"name": format!("Drive {letter}:"), "path": drive}));
            }
        }
    } else if cfg!(target_os = "macos") {
        out.push(json!({"name": "Drives", "path": "/Volumes"}));
    }
    out
}

/// Folders, and the files that fit what is being chosen: "game", "picture" or "folder".
pub fn browse(path: &str, want: &str) -> Result<Value> {
    let start = match path.trim().trim_matches('"') {
        "" => usual(if want == "game" {
            "Downloads"
        } else {
            "Desktop"
        })
        .or_else(std::env::home_dir)
        .unwrap_or_else(|| "/".into()),
        p => p.into(),
    };
    let real = paths::real(&start).map_err(|_| err("That folder is not there."))?;
    // A pasted path of a file opens its folder and picks the file.
    let picked = real.is_file().then(|| real.clone());
    let dir = match &picked {
        Some(f) => f.parent().unwrap_or(Path::new("/")).to_path_buf(),
        None => real,
    };
    let list = fs::read_dir(&dir).map_err(|_| {
        err(if cfg!(target_os = "macos") {
            "This folder cannot be opened. On a Mac, allow it in System Settings, Privacy & Security, Files and Folders."
        } else {
            "That folder cannot be opened."
        })
    })?;
    let (mut folders, mut files) = (Vec::new(), Vec::new());
    for entry in list.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with(['.', '$', '~']) {
            continue;
        }
        let p = entry.path();
        if p.is_dir() {
            folders.push(name);
        } else if match want {
            "game" => p.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso")),
            "picture" => is_picture(&p),
            _ => false,
        } {
            files.push(name);
        }
    }
    folders.sort_by_key(|n| n.to_lowercase());
    files.sort_by_key(|n| n.to_lowercase());
    Ok(json!({
        "path": dir, "parent": dir.parent(), "folders": folders, "files": files, "picked": picked,
        "places": places(), "extracted": dir.join("sys").join("main.dol").is_file(), "separator": std::path::MAIN_SEPARATOR,
    }))
}

/// The browser does not say where a dropped file lies. Look for the same file in the usual places, for at most two seconds.
pub fn find_same(name: &str, bytes: &[u8]) -> Option<PathBuf> {
    let roots = ["Desktop", "Downloads", "Pictures", "Documents"];
    find_in(roots.into_iter().filter_map(usual).collect(), name, bytes)
}
fn find_in(roots: Vec<PathBuf>, name: &str, bytes: &[u8]) -> Option<PathBuf> {
    let start = Instant::now();
    let mut level = roots;
    for _ in 0..5 {
        let mut next = Vec::new();
        for dir in level {
            if start.elapsed() > Duration::from_secs(2) {
                return None;
            }
            let file = dir.join(name);
            if fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() == bytes.len() as u64)
                && fs::read(&file).is_ok_and(|b| b == bytes)
            {
                return paths::real(&file).ok();
            }
            for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let hidden = e.file_name().to_string_lossy().starts_with('.');
                if !hidden && e.file_type().is_ok_and(|t| t.is_dir()) {
                    next.push(e.path());
                }
            }
        }
        level = next;
    }
    None
}

/// Where Project Rio 2.3.0 keeps its things, in the order its own code looks (UICommon.cpp, SetUserDirectory).
/// A portable Rio keeps them beside the program and cannot be found this way.
pub fn rio() -> Option<PathBuf> {
    rio_places().into_iter().find(|p| p.is_dir())
}
#[cfg(windows)]
fn rio_places() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let set: Option<String> = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Project Rio")
        .and_then(|k| k.get_value("UserConfigPath"))
        .ok();
    out.extend(set.map(PathBuf::from));
    out.extend(usual("Documents").map(|d| d.join("Project Rio")));
    out.extend(std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("Project Rio")));
    out
}
#[cfg(not(windows))]
fn rio_places() -> Vec<PathBuf> {
    let Some(home) = std::env::home_dir() else {
        return vec![];
    };
    if cfg!(target_os = "macos") {
        return vec![home.join("Library/Application Support/Project Rio")];
    }
    vec![
        home.join(".project-rio"),
        home.join(".local/share/project-rio"),
    ]
}

/// The pack folder for what the person picked: Rio's user folder, its TexturePacks folder, or a portable Rio's program folder.
pub fn pack_folder(picked: &Path) -> Result<PathBuf> {
    let picked = paths::real(picked).map_err(|_| err("That folder is not there."))?;
    if picked
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("TexturePacks"))
    {
        return Ok(picked);
    }
    let is_user = |p: &Path| p.join("Config").is_dir() || p.join("TexturePacks").is_dir();
    // The program's own "Sys" folder holds the built-in packs. An update of Rio would delete ours there.
    let portable = ["User", "user"].map(|n| picked.join(n));
    portable
        .into_iter()
        .chain([picked.clone()])
        .find(|p| is_user(p) && !p.ends_with("Sys"))
        .map(|p| p.join("TexturePacks"))
        .ok_or_else(|| {
            err("This is not Project Rio's folder. In Rio, press Textures, then Open Texture Packs Folder, and choose the folder that opens.")
        })
}

/// A folder name that works on Windows, Mac and in Rio's pack list, where `|` separates the names.
pub fn clean_name(name: &str) -> Result<String> {
    let name = name.trim().trim_end_matches('.');
    let odd = |c: char| c.is_control() || r#"<>:"/\|?*"#.contains(c);
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&&*stem)
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if name.is_empty()
        || name.len() > 80
        || name.starts_with(['.', '~'])
        || name.contains("..")
        || name.contains(odd)
        || device
    {
        return Err(err("Give it a simple name: letters, numbers and spaces."));
    }
    Ok(name.into())
}

/// Put a finished folder at `target`. `make` writes it at the path it is given. What was at `target` is only replaced when
/// `ours` says that this program made it, and it stays in place when anything goes wrong.
pub fn put<T>(
    target: &Path,
    ours: impl Fn(&Path) -> bool,
    make: impl FnOnce(&Path) -> Result<T>,
) -> Result<(T, bool)> {
    let parent = target.parent().ok_or_else(|| err("Choose a folder."))?;
    let old = fs::symlink_metadata(target).is_ok();
    if old && !ours(target) {
        return Err(err(format!(
            "There is already a folder called \"{}\" that Uniform Maker did not make. Choose another name.",
            target.file_name().unwrap_or_default().to_string_lossy()
        )));
    }
    let desk = tempfile::Builder::new()
        .prefix(".uniform-maker-")
        .tempdir_in(parent)?;
    let new = desk.path().join("new");
    let result = make(&new)?;
    if old {
        let aside = desk.path().join("old");
        let busy = |_| err("The old pack is in use. Stop the game in Project Rio and try again.");
        fs::rename(target, &aside).map_err(busy)?;
        if let Err(e) = fs::rename(&new, target) {
            fs::rename(&aside, target)?;
            return Err(e.into());
        }
    } else {
        fs::rename(&new, target)?;
    }
    Ok((result, old))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_work_everywhere() {
        for good in ["Harbor Reds", "Reds 2", "Éclair"] {
            assert_eq!(clean_name(good).unwrap(), good);
        }
        assert_eq!(clean_name(" Reds. ").unwrap(), "Reds");
        for bad in [
            "",
            "a/b",
            "a|b",
            "..",
            ".x",
            "CON",
            "com1.x",
            "a..b",
            &"x".repeat(90),
        ] {
            assert!(clean_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_pack_is_swapped_whole_or_not_at_all() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("Reds");
        let ours = |p: &Path| p.join("mark").is_file();
        let make = |text: &'static str| {
            move |p: &Path| {
                fs::create_dir(p)?;
                fs::write(p.join("mark"), text)?;
                Ok(())
            }
        };
        let read = || fs::read_to_string(target.join("mark")).unwrap();
        assert!(!put(&target, ours, make("one")).unwrap().1);
        fs::write(target.join("left over"), "x").unwrap();
        assert!(put(&target, ours, make("two")).unwrap().1);
        assert_eq!(read(), "two");
        assert!(!target.join("left over").exists());
        let failed: Result<((), bool)> = put(&target, ours, |p| {
            fs::create_dir(p)?;
            Err(err("no"))
        });
        assert!(failed.is_err());
        assert_eq!(read(), "two");
        let other = temp.path().join("Somebody's pack");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("a.png"), "x").unwrap();
        assert!(put(&other, ours, make("three")).is_err());
        assert_eq!(fs::read_dir(&other).unwrap().count(), 1);
        assert_eq!(
            fs::read_dir(temp.path()).unwrap().count(),
            2,
            "nothing is left behind"
        );
    }

    #[test]
    fn rio_folders_people_may_pick() {
        let temp = tempfile::tempdir().unwrap();
        let user = temp.path().join("Rio").join("User");
        fs::create_dir_all(user.join("Config")).unwrap();
        fs::create_dir_all(temp.path().join("other")).unwrap();
        let want = paths::real(&user).unwrap().join("TexturePacks");
        assert_eq!(pack_folder(&user).unwrap(), want);
        assert_eq!(pack_folder(&temp.path().join("Rio")).unwrap(), want);
        fs::create_dir(&want).unwrap();
        assert_eq!(pack_folder(&want).unwrap(), want);
        assert!(pack_folder(&temp.path().join("other")).is_err());
    }

    #[test]
    fn the_same_file_is_found_and_others_are_not() {
        let temp = tempfile::tempdir().unwrap();
        let deep = temp.path().join("work").join("team");
        fs::create_dir_all(&deep).unwrap();
        fs::write(temp.path().join("a.png"), b"other").unwrap();
        fs::write(deep.join("a.png"), b"right").unwrap();
        let found = find_in(vec![temp.path().into()], "a.png", b"right").unwrap();
        assert_eq!(found, paths::real(&deep.join("a.png")).unwrap());
        assert!(find_in(vec![temp.path().into()], "a.png", b"nothing").is_none());
    }

    #[test]
    fn windows_variables() {
        let var = |n: &str| (n == "USERPROFILE").then(|| r"C:\Users\Ann".into());
        assert_eq!(
            expand(r"%USERPROFILE%\OneDrive\Desktop", var),
            PathBuf::from(r"C:\Users\Ann\OneDrive\Desktop")
        );
        assert_eq!(expand(r"D:\Art", var), PathBuf::from(r"D:\Art"));
    }
}
