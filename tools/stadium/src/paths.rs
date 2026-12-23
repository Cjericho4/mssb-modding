//! Shows file paths the way people write them.
//!
//! Windows answers with paths like `\\?\C:\Users\Ann`. They are correct, but nobody types them and many programs refuse them.
use std::{
    io,
    path::{Path, PathBuf},
};

/// `\\?\C:\Users` as `C:\Users`, and `\\?\UNC\server\share` as `\\server\share`. Names that only work in the long form keep it.
fn plain_text(text: &str) -> Option<String> {
    let rest = text.strip_prefix(r"\\?\")?;
    let (start, rest) = match rest.strip_prefix(r"UNC\") {
        Some(share) => (r"\\", share),
        None => {
            let b = rest.as_bytes();
            if !(b.len() >= 3 && b[0].is_ascii_alphabetic() && &b[1..3] == br":\") {
                return None;
            }
            ("", rest)
        }
    };
    let odd = |name: &str| {
        let stem = name
            .split('.')
            .next()
            .unwrap_or(name)
            .trim_end()
            .to_ascii_uppercase();
        let port = |p: &str| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit())
        };
        name.ends_with([' ', '.'])
            || name.contains('/')
            || ["CON", "PRN", "AUX", "NUL"].contains(&&*stem)
            || port("COM")
            || port("LPT")
    };
    (!rest.split('\\').any(|n| !n.is_empty() && odd(n))).then(|| format!("{start}{rest}"))
}

/// The same path as a person would write it. Rust adds the long form again by itself when a path needs it.
pub fn plain(path: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return path;
    }
    match path.to_str().and_then(plain_text) {
        Some(text) => text.into(),
        None => path,
    }
}

/// The full path of something that exists, without links, as a person would write it.
pub fn real(path: &Path) -> io::Result<PathBuf> {
    path.canonicalize().map(plain)
}

/// The full path of something that may not exist yet.
pub fn full(path: &Path) -> io::Result<PathBuf> {
    std::path::absolute(path).map(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_windows_paths_are_shown_plainly() {
        for (long, short) in [
            (
                r"\\?\C:\Users\Ann Lee\Ébène",
                Some(r"C:\Users\Ann Lee\Ébène"),
            ),
            (r"\\?\d:\", Some(r"d:\")),
            (r"\\?\UNC\nas\games\MSSB", Some(r"\\nas\games\MSSB")),
            (r"C:\Users", None),
            (r"\\nas\games", None),
            (r"\\?\Volume{26a2}\x", None),
            (r"\\?\C:\odd.\x", None),
            (r"\\?\C:\con.txt", None),
            (r"\\?\C:\COM1", None),
            (r"\\?\C:\console\compass", Some(r"C:\console\compass")),
            ("/home/ann", None),
        ] {
            assert_eq!(plain_text(long).as_deref(), short, "{long}");
        }
    }

    /// On Windows this is the real thing: a long folder with a space and an accent that every step can still open.
    #[test]
    fn folders_can_be_opened_by_the_path_that_is_shown() {
        let temp = tempfile::tempdir().unwrap();
        let mut folder = real(temp.path()).unwrap();
        for i in 0..12 {
            folder.push(format!("Ébène folder number {i} with a long name"));
        }
        std::fs::create_dir_all(&folder).unwrap();
        let shown = real(&folder).unwrap();
        assert!(
            !shown.to_string_lossy().contains(r"\\?\"),
            "{}",
            shown.display()
        );
        assert!(shown.as_os_str().len() > 300);
        std::fs::write(shown.join("a b.txt"), b"x").unwrap();
        assert_eq!(std::fs::read(folder.join("a b.txt")).unwrap(), b"x");
        assert!(crate::copy::free_space(&shown).unwrap() > 0);
        assert_eq!(full(&shown.join("new")).unwrap(), shown.join("new"));
    }
}
