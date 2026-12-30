//! Other versions of this program: looks for them on GitHub, downloads one and puts it in the place of this one. This is the only part that
//! goes online. The window asks for the list at each start, everything else needs a click. Nothing about the person or the discs is sent.
use crate::bytes::sha;
use crate::fail::*;
use crate::make::Say;
use miniz_oxide::inflate::decompress_to_vec_with_limit as inflate;
use serde_json::{Value, json};
use std::ffi::OsString;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The repository holds other programs too, so its "latest" release is not always ours.
const LIST: &str = "https://api.github.com/repos/Cjericho4/mssb-modding/releases?per_page=100";
/// For people, if something does not work.
pub const PAGE: &str = "https://github.com/Cjericho4/mssb-modding/releases";
/// A download from anywhere else is refused.
const FROM: &str = "https://github.com/Cjericho4/mssb-modding/releases/download/";
const TAG: &str = "sluggers-characters-";
/// Up to 3.1.0 the files had another name. Those versions are older than 1.0.0, so they must not be found.
const FILE: &str = "MSSB-Sluggers-DLC-";
/// Bytes of a download, and of everything in it. 1.0.0 has 2.6 and 6.4 million.
const MOST: u64 = 60_000_000;
/// The last version that cannot look for others.
const WITHOUT: Version = [1, 0, 0];

type Version = [u32; 3];
fn version(s: &str) -> Option<Version> {
    let parts: Vec<u32> = s.split('.').map(|p| if p.len() <= 6 && p.bytes().all(|c| c.is_ascii_digit()) { p.parse().ok() } else { None }).collect::<Option<_>>()?;
    parts.try_into().ok()
}
fn name(v: Version) -> String {
    v.map(|n| n.to_string()).join(".")
}
fn mine() -> Version {
    version(env!("CARGO_PKG_VERSION")).expect("the version of this program")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    version: Version,
    /// Marked as "pre-release" on GitHub.
    test: bool,
    date: String,
    /// Its page, with what is new.
    page: String,
    url: String,
    size: u64,
    hash: String,
}
impl Release {
    pub fn name(&self) -> String {
        name(self.version)
    }
    pub fn json(&self) -> Value {
        json!({"version": self.name(), "test": self.test, "date": self.date, "page": self.page, "size": self.size,
            "mine": self.version == mine(), "newer": self.version > mine(), "updater": self.version > WITHOUT})
    }
}

/// How the names of the files for this system end.
fn ending() -> Res<&'static str> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Ok("-Windows.zip")
    } else if cfg!(target_os = "macos") {
        Ok("-Mac.tar.gz")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Ok("-Linux.tar.gz")
    } else {
        input("There are no finished downloads for this kind of computer.")
    }
}
/// The releases of this program in GitHub's answer, the newest first. One that cannot be checked is left out.
fn releases(answer: &[u8], ending: &str) -> Res<Vec<Release>> {
    let all: Vec<Value> = serde_json::from_slice(answer).map_err(|_| Fail::Input("GitHub gave an answer that this program does not understand.".into()))?;
    let one = |r: &Value| -> Option<Release> {
        let version = version(r["tag_name"].as_str()?.strip_prefix(TAG)?)?;
        let wanted = format!("{FILE}{}{ending}", name(version));
        let file = r["assets"].as_array()?.iter().find(|a| a["name"] == wanted.as_str())?;
        let (url, size) = (file["browser_download_url"].as_str()?, file["size"].as_u64()?);
        let hash = file["digest"].as_str()?.strip_prefix("sha256:")?;
        let page = r["html_url"].as_str().filter(|p| p.starts_with(PAGE)).unwrap_or(PAGE);
        let right = url.starts_with(FROM) && (1..=MOST).contains(&size) && hash.len() == 64 && hash.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'));
        right.then(|| Release {
            version,
            test: r["prerelease"] != false,
            date: r["published_at"].as_str().and_then(|d| d.get(..10)).unwrap_or("").into(),
            page: page.into(),
            url: url.into(),
            size,
            hash: hash.into(),
        })
    };
    let mut found: Vec<Release> = all.iter().filter(|r| r["draft"] != true).filter_map(one).collect();
    found.sort_by_key(|r| std::cmp::Reverse(r.version));
    Ok(found)
}

/// Reads an address with the curl of the system: it knows the certificates and proxies of this computer.
fn get(url: &str, seconds: u32, most: u64, say: &dyn Fn(usize) -> bool) -> Res<Vec<u8>> {
    let curl = match std::env::var_os("SystemRoot").filter(|_| cfg!(windows)) {
        Some(w) => Path::new(&w).join("System32").join("curl.exe"),
        None => "curl".into(),
    };
    let mut c = Command::new(curl);
    // -q: not the person's own settings for curl
    c.args(["-q", "--proto", "=https", "--proto-redir", "=https", "-fsSL", "--connect-timeout", "10", "--speed-limit", "100", "--speed-time", "20"]);
    c.args(["--max-time", &seconds.to_string(), "--max-filesize", &most.to_string(), "-A", "MSSB-Sluggers-DLC", "--url", url]);
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // no black window
    let mut child = c.spawn().map_err(|_| Fail::Input("This computer has no \"curl\", which the program needs to go online.".into()))?;
    let mut out = vec![];
    let mut from = child.stdout.take().expect("the answer of curl");
    let mut part = vec![0; 1 << 16];
    let stopped = loop {
        match from.read(&mut part) {
            Ok(0) | Err(_) => break None,
            Ok(n) => out.extend(&part[..n]),
        }
        if out.len() as u64 > most {
            break Some(Fail::Input("GitHub sent more than expected.".into()));
        }
        if !say(out.len()) {
            break Some(Fail::Stopped);
        }
    };
    if let Some(e) = stopped {
        let _ = child.kill();
        let _ = child.wait();
        return Err(e);
    }
    match child.wait().ok().and_then(|s| s.code()) {
        Some(0) => Ok(out),
        Some(22) => input("GitHub did not give an answer. It allows only so many questions per hour: please try again later."),
        _ => input("GitHub could not be reached. Are you online?"),
    }
}
/// All versions for this system, the newest first.
pub fn list() -> Res<Vec<Release>> {
    let ending = ending()?;
    releases(&get(LIST, 20, 20_000_000, &|_| true)?, ending)
}
/// The archive of a release. It has to be exactly the file that GitHub names.
pub fn download(r: &Release, say: Say) -> Res<Vec<u8>> {
    let b = get(&r.url, 900, r.size, &|n| say(n, r.size as usize, "Downloading"))?;
    right(&b, r)?;
    Ok(b)
}
fn right(b: &[u8], r: &Release) -> Res<()> {
    if b.len() as u64 != r.size || sha(b) != r.hash { input("The download did not arrive complete. Nothing was changed. Please try again.") } else { Ok(()) }
}

// ---- archives ----

fn broken() -> Fail {
    Fail::Input("The download is not a release of this program. Nothing was changed.".into())
}
fn number<const N: usize>(b: &[u8], o: usize) -> Res<usize> {
    let v = b.get(o..o.checked_add(N).ok_or_else(broken)?).ok_or_else(broken)?;
    Ok(v.iter().rev().fold(0, |n, c| n << 8 | *c as usize))
}
fn piece(b: &[u8], from: usize, size: usize) -> Res<&[u8]> {
    b.get(from..from.checked_add(size).ok_or_else(broken)?).ok_or_else(broken)
}
type Files = Vec<(String, Vec<u8>)>;
fn zip(b: &[u8]) -> Res<Files> {
    // the list stands at the end, before a comment of at most 65,535 bytes
    let end = (b.len().saturating_sub(65_557)..=b.len().saturating_sub(22)).rev().find(|o| b[*o..].starts_with(b"PK\x05\x06")).ok_or_else(broken)?;
    let (count, mut o) = (number::<2>(b, end + 10)?, number::<4>(b, end + 16)?);
    let (mut out, mut all) = (vec![], 0);
    for _ in 0..count {
        if !piece(b, o, 46)?.starts_with(b"PK\x01\x02") {
            return Err(broken());
        }
        let (how, packed, size) = (number::<2>(b, o + 10)?, number::<4>(b, o + 20)?, number::<4>(b, o + 24)?);
        let (title, extra, comment, start) = (number::<2>(b, o + 28)?, number::<2>(b, o + 30)?, number::<2>(b, o + 32)?, number::<4>(b, o + 42)?);
        let path = String::from_utf8(piece(b, o + 46, title)?.into()).map_err(|_| broken())?;
        o += 46 + title + extra + comment;
        all += size;
        if all as u64 > MOST {
            return Err(broken());
        }
        let data = piece(b, start + 30 + number::<2>(b, start + 26)? + number::<2>(b, start + 28)?, packed)?;
        let data = match how {
            0 => data.to_vec(),
            8 => inflate(data, size).map_err(|_| broken())?,
            _ => return Err(broken()),
        };
        if data.len() != size {
            return Err(broken());
        }
        if !path.ends_with('/') {
            out.push((path, data));
        }
    }
    Ok(out)
}
fn tar_gz(b: &[u8]) -> Res<Files> {
    if !b.starts_with(&[0x1F, 0x8B, 8]) {
        return Err(broken());
    }
    let (flags, mut o) = (piece(b, 3, 1)?[0], 10);
    if flags & 4 != 0 {
        o += 2 + number::<2>(b, o)?;
    }
    for flag in [8, 16] {
        if flags & flag != 0 {
            o += b.get(o..).ok_or_else(broken)?.iter().position(|c| *c == 0).ok_or_else(broken)? + 1;
        }
    }
    if flags & 2 != 0 {
        o += 2;
    }
    let t = inflate(b.get(o..).ok_or_else(broken)?, MOST as usize).map_err(|_| broken())?;
    let text = |b: &[u8]| String::from_utf8(b.iter().copied().take_while(|c| *c != 0).collect()).map_err(|_| broken());
    let (mut out, mut o) = (vec![], 0);
    while let Some(h) = t.get(o..o + 512).filter(|h| h[0] != 0) {
        let size = usize::from_str_radix(text(&h[124..136])?.trim(), 8).map_err(|_| broken())?;
        // plain files; folders and notes of the packer are not needed
        if matches!(h[156], b'0' | 0) {
            out.push((text(&h[..100])?.trim_start_matches("./").into(), piece(&t, o + 512, size)?.to_vec()));
        }
        o += 512 + size.next_multiple_of(512);
    }
    Ok(out)
}
/// What is taken out of an archive: the program, and the texts beside it.
fn unpack(b: &[u8]) -> Res<(Vec<u8>, Files)> {
    let mut all = if b.starts_with(b"PK") { zip(b)? } else { tar_gz(b)? };
    // everything may stand in one folder, as in 1.0.0
    let top = all.first().and_then(|f| f.0.split_once('/')).map(|p| format!("{}/", p.0));
    if let Some(top) = top.filter(|t| all.iter().all(|f| f.0.starts_with(&t[..]))) {
        all.iter_mut().for_each(|f| f.0 = f.0[top.len()..].into());
    }
    let (mut program, mut texts) = (vec![], vec![]);
    for (path, data) in all {
        match &path[..] {
            "MSSB + Sluggers DLC" | "MSSB + Sluggers DLC.exe" | "sluggers-characters" | "sluggers-characters.exe" => program.push(data),
            "AGENTS.md" | "GUIDE.md" | "LICENSE" | "README.md" | "THIRD-PARTY.md" => texts.push((path, data)),
            _ => {
                let list = path.strip_prefix("checksums/").is_some_and(|n| !n.starts_with('.') && n.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-' | b'_')));
                if list {
                    texts.push((path, data));
                }
            }
        }
    }
    match <[Vec<u8>; 1]>::try_from(program) {
        Ok([p]) if !p.is_empty() => Ok((p, texts)),
        _ => Err(broken()),
    }
}

// ---- the change ----

/// The program under another name beside it. Windows starts only what ends in .exe.
fn beside(program: &Path, mark: &str) -> PathBuf {
    let mut n: OsString = program.file_stem().unwrap_or_default().into();
    n.push(mark);
    if let Some(e) = program.extension() {
        n.push(".");
        n.push(e);
    }
    program.with_file_name(n)
}
const OLD: &str = "~old";
const NEW: &str = "~new";

/// Puts another version in the place of `program`, which may be running. If anything goes wrong, everything is as before.
pub fn put(program: &Path, archive: &[u8], want: &str) -> Res<()> {
    let (new, texts) = unpack(archive)?;
    let (coming, old) = (beside(program, NEW), beside(program, OLD));
    let cannot = |e: std::io::Error| Fail::Write(format!("Cannot replace the program in {}: {e}. Nothing was changed.", program.parent().unwrap_or(Path::new("")).display()));
    let undo = |f: Fail| {
        let _ = fs::remove_file(&coming);
        f
    };
    fs::write(&coming, new).map_err(|e| undo(cannot(e)))?;
    #[cfg(unix)]
    fs::set_permissions(&coming, std::os::unix::fs::PermissionsExt::from_mode(0o755)).map_err(|e| undo(cannot(e)))?;
    // does it start here at all, and is it what it should be?
    let says = Command::new(&coming).arg("--version").stdin(Stdio::null()).output();
    if !says.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == want) {
        return Err(undo(Fail::Input(format!("Version {want} does not start on this computer, or something like a virus scanner stopped it. Nothing was changed."))));
    }
    let _ = fs::remove_file(&old);
    // Windows cannot overwrite a running program, but it can give it another name
    fs::rename(program, &old).map_err(|e| undo(cannot(e)))?;
    if let Err(e) = fs::rename(&coming, program) {
        let _ = fs::rename(&old, program);
        return Err(undo(cannot(e)));
    }
    // the texts too, if those beside it are the ones of this version. In other folders they are not wanted
    let folder = program.parent().unwrap_or(Path::new(""));
    let own = fs::read_to_string(folder.join("AGENTS.md")).is_ok_and(|t| t.replace('\r', "") == include_str!("../../AGENTS.md").replace('\r', ""));
    if own {
        let _ = fs::create_dir_all(folder.join("checksums"));
        for (path, data) in texts {
            let _ = fs::write(folder.join(path), data);
        }
    }
    Ok(())
}
/// Deletes what an update left behind. On Windows the old program may still be ending.
pub fn tidy(program: &Path) {
    let left = [beside(program, OLD), beside(program, NEW)];
    std::thread::spawn(move || {
        for _ in 0..20 {
            if left.iter().filter(|p| p.is_file()).filter(|p| fs::remove_file(p).is_err()).count() == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}
/// Starts the program anew after a change and ends this one. `args`: those that every version knows, `more`: those of the newer ones.
pub fn restart(program: &Path, want: &str, args: &[&str], more: &[&str]) -> Res<()> {
    let mut c = Command::new(program);
    c.args(args);
    if version(want).is_some_and(|v| v > WITHOUT) {
        c.args(more);
    }
    #[cfg(unix)]
    let failed = std::os::unix::process::CommandExt::exec(&mut c);
    #[cfg(not(unix))]
    let failed = match c.spawn() {
        Ok(_) => std::process::exit(0),
        Err(e) => e,
    };
    Err(Fail::Write(format!("The new version is in place, but could not be started: {failed}. Please start it yourself.")))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(tag: &str, file: &str, test: bool, date: &str) -> Value {
        let url = format!("{FROM}{tag}/{file}");
        json!({"tag_name": tag, "draft": false, "prerelease": test, "published_at": format!("{date}T10:00:00Z"), "html_url": format!("{PAGE}/tag/{tag}"),
            "assets": [{"name": "other.txt"}, {"name": file, "size": 5, "digest": format!("sha256:{}", sha(b"right")), "browser_download_url": url}]})
    }
    fn found(all: &[Value]) -> Vec<String> {
        releases(Value::from(all.to_vec()).to_string().as_bytes(), "-Windows.zip").unwrap().iter().map(Release::name).collect()
    }
    #[test]
    fn finds_only_this_program() {
        let own = |v: &str| release(&format!("{TAG}{v}"), &format!("{FILE}{v}-Windows.zip"), true, "2026-12-30");
        let all = [
            own("1.9.0"),
            release("v0.9.0", "MSSB-Clone-Maker.exe", false, "2026-12-30"),
            // newer by its number, but older than 1.0.0
            release("sluggers-characters-3.1.0", "Sluggers-Characters-3.1.0-Windows.zip", true, "2026-12-29"),
            own("1.0.0"),
            own("1.10.0"),
            release("sluggers-characters-1.11.0", "MSSB-Sluggers-DLC-1.11.0-Mac.tar.gz", true, "2026-12-30"),
        ];
        assert_eq!(found(&all), ["1.10.0", "1.9.0", "1.0.0"]);
        assert!(releases(b"{\"message\":\"no\"}", "-Windows.zip").is_err());
    }
    #[test]
    fn leaves_out_what_cannot_be_checked() {
        let good = release("sluggers-characters-1.7.0", "MSSB-Sluggers-DLC-1.7.0-Windows.zip", false, "2027-01-02");
        let with = |k: &str, v: Value| {
            let mut r = good.clone();
            r["assets"][1][k] = v;
            r
        };
        for bad in [
            with("browser_download_url", "https://example.com/MSSB-Sluggers-DLC-1.7.0-Windows.zip".into()),
            with("browser_download_url", "https://github.com/Cjericho4/mssb-modding/releases/download.example.com/x".into()),
            with("digest", Value::Null),
            with("digest", "sha256:12".into()),
            with("size", 0.into()),
            with("size", (MOST + 1).into()),
        ] {
            assert!(found(&[bad]).is_empty());
        }
        let r = releases(Value::from(vec![good]).to_string().as_bytes(), "-Windows.zip").unwrap().remove(0);
        assert_eq!((r.test, &r.date[..], r.json()["updater"].as_bool()), (false, "2027-01-02", Some(true)));
        assert!(right(b"right", &r).is_ok() && right(b"wrong", &r).is_err() && right(b"right!", &r).is_err());
    }
    #[test]
    fn versions_are_numbers() {
        assert!(version("1.10.0") > version("1.9.12"));
        for bad in ["1.2", "1.2.3.4", "1.2.x", "1..2", "", "1.2.3-test", "1.2.+3", "1.2.3000000000"] {
            assert_eq!(version(bad), None, "{bad}");
        }
    }

    /// Small archives, as the two programs that make our downloads write them.
    fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut list) = (vec![], vec![]);
        for (i, (n, d)) in files.iter().enumerate() {
            let packed = if i % 2 == 0 { miniz_oxide::deflate::compress_to_vec(d, 6) } else { d.to_vec() };
            let how = if i % 2 == 0 { 8u16 } else { 0 };
            let start = out.len() as u32;
            let mut middle = vec![20, 0, 0, 0];
            middle.extend(how.to_le_bytes());
            middle.extend([0; 8]);
            middle.extend((packed.len() as u32).to_le_bytes());
            middle.extend((d.len() as u32).to_le_bytes());
            middle.extend((n.len() as u16).to_le_bytes());
            middle.extend([0; 2]);
            out.extend(b"PK\x03\x04");
            out.extend(&middle);
            out.extend(n.as_bytes());
            out.extend(packed);
            list.extend(b"PK\x01\x02\x14\x00");
            list.extend(&middle);
            list.extend([0; 10]);
            list.extend(start.to_le_bytes());
            list.extend(n.as_bytes());
        }
        let start = out.len() as u32;
        out.extend(&list);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((list.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0; 2]);
        out
    }
    fn tarred(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut t = vec![];
        for (n, d) in files {
            let mut h = [0u8; 512];
            h[..n.len()].copy_from_slice(n.as_bytes());
            h[124..136].copy_from_slice(format!("{:011o}\0", d.len()).as_bytes());
            h[156] = b'0';
            t.extend(h);
            t.extend(*d);
            t.resize(t.len().next_multiple_of(512), 0);
        }
        t.extend([0; 1024]);
        let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 3];
        out.extend(miniz_oxide::deflate::compress_to_vec(&t, 6));
        out.extend([0; 8]);
        out
    }
    const SOME: [(&str, &[u8]); 6] = [
        ("GUIDE.md", b"guide"),
        ("MSSB + Sluggers DLC", b"program program program"),
        ("../GUIDE.md", b"outside"),
        ("checksums/mod.sha256", b"sums"),
        ("checksums/../../x", b"outside"),
        ("other.dll", b"unknown"),
    ];
    #[test]
    fn takes_only_known_files_out() {
        let inside = SOME.map(|(n, d)| (format!("MSSB + Sluggers DLC/{n}"), d));
        let inside: Vec<(&str, &[u8])> = inside.iter().map(|(n, d)| (&n[..], *d)).collect();
        for archive in [zipped(&SOME), tarred(&SOME), zipped(&inside), tarred(&inside)] {
            let (program, texts) = unpack(&archive).unwrap();
            assert_eq!(program, SOME[1].1);
            assert_eq!(texts.iter().map(|t| &t.0[..]).collect::<Vec<_>>(), ["GUIDE.md", "checksums/mod.sha256"]);
            // a piece of it is refused, wherever it ends
            for n in (0..archive.len() - 30).step_by(7) {
                assert!(unpack(&archive[..n]).is_err(), "{n}");
            }
        }
        assert!(unpack(&zipped(&SOME[..1])).is_err(), "no program in it");
        assert!(unpack(&zipped(&[SOME[1], ("sluggers-characters", b"two")])).is_err(), "two programs");
    }
    #[test]
    fn a_wrong_program_changes_nothing() {
        let folder = std::env::temp_dir().join(format!("sluggers-update-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let program = folder.join(if cfg!(windows) { "any name.exe" } else { "any name" });
        fs::write(&program, "old").unwrap();
        // it does not start
        assert!(put(&program, &zipped(&SOME), "1.7.0").unwrap_err().to_string().contains("Nothing was changed"));
        assert_eq!(fs::read_to_string(&program).unwrap(), "old");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_dir_all(&folder).unwrap();
    }
}
