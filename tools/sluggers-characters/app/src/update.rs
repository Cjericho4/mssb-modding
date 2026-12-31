//! Other versions of this program: looks for them on GitHub, downloads one and puts it in the place of this one. This is the only part that
//! goes online. The window asks for the list at each start, everything else needs a click. Nothing about the person or the discs is sent.
#[cfg(any(unix, test))]
use crate::bytes::sha;
use crate::fail::*;
#[cfg(unix)]
use crate::make::Say;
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
pub(crate) const MOST: u64 = 60_000_000;
/// The last version that cannot look for others.
const WITHOUT: Version = [1, 0, 0];

const WINDOWS: &[&str] = &["-Windows-x64.zip", "-Windows.zip"];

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
    pub fn url(&self) -> &str {
        &self.url
    }
    pub fn page(&self) -> &str {
        &self.page
    }
    /// For the helper of an update, see `change`.
    #[cfg(any(unix, test))]
    pub fn whole(&self) -> Value {
        json!({"version": self.name(), "page": self.page, "url": self.url, "size": self.size, "hash": self.hash})
    }
    #[cfg(any(unix, test))]
    pub fn again(v: &Value) -> Option<Release> {
        let text = |k: &str| v[k].as_str().map(str::to_owned);
        let r = Release {
            version: version(v["version"].as_str()?)?,
            test: true,
            date: String::new(),
            page: text("page")?,
            url: text("url")?,
            size: v["size"].as_u64()?,
            hash: text("hash")?,
        };
        r.right().then_some(r)
    }
    fn right(&self) -> bool {
        self.url.starts_with(FROM)
            && self.page.starts_with(PAGE)
            && (1..=MOST).contains(&self.size)
            && self.hash.len() == 64
            && self.hash.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f'))
    }
    /// The options that this version knows, out of those of the window.
    #[cfg(any(unix, test))]
    pub fn knows(&self, args: &[String]) -> Vec<String> {
        let since = |a: &str| match a {
            "--no-updates" => [1, 0, 1],
            "--own-list" => [2, 1, 0],
            _ => [0; 3],
        };
        args.iter().filter(|a| self.version >= since(a)).cloned().collect()
    }
}

/// How the names of the files for this system end. On Windows the name is another one since 2.1.1: the updaters of 2.0.0 and 2.1.0 put a
/// new version in place by themselves, and must not find it.
fn ending() -> Res<&'static [&'static str]> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Ok(WINDOWS)
    } else if cfg!(target_os = "macos") {
        Ok(&["-Mac.tar.gz"])
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Ok(&["-Linux.tar.gz"])
    } else {
        input("There are no finished downloads for this kind of computer.")
    }
}
/// The releases of this program in GitHub's answer, the newest first. One that cannot be checked is left out.
fn releases(answer: &[u8], endings: &[&str]) -> Res<Vec<Release>> {
    let all: Vec<Value> = serde_json::from_slice(answer).map_err(|_| Fail::Input("GitHub gave an answer that this program does not understand.".into()))?;
    let one = |r: &Value| -> Option<Release> {
        let version = version(r["tag_name"].as_str()?.strip_prefix(TAG)?)?;
        let file = endings.iter().find_map(|e| {
            let wanted = format!("{FILE}{}{e}", name(version));
            r["assets"].as_array()?.iter().find(|a| a["name"] == wanted.as_str())
        })?;
        let (url, size) = (file["browser_download_url"].as_str()?, file["size"].as_u64()?);
        let hash = file["digest"].as_str()?.strip_prefix("sha256:")?;
        let page = r["html_url"].as_str().filter(|p| p.starts_with(PAGE)).unwrap_or(PAGE);
        let r = Release {
            version,
            test: r["prerelease"] != false,
            date: r["published_at"].as_str().and_then(|d| d.get(..10)).unwrap_or("").into(),
            page: page.into(),
            url: url.into(),
            size,
            hash: hash.into(),
        };
        r.right().then_some(r)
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
#[cfg(unix)]
/// The archive of a release. It has to be exactly the file that GitHub names.
pub fn download(r: &Release, say: Say) -> Res<Vec<u8>> {
    let b = get(&r.url, 900, r.size, &|n| say(n, r.size as usize, "Downloading"))?;
    right(&b, r)?;
    Ok(b)
}
#[cfg(any(unix, test))]
fn right(b: &[u8], r: &Release) -> Res<()> {
    if b.len() as u64 != r.size || sha(b) != r.hash { input("The download did not arrive complete. Nothing was changed. Please try again.") } else { Ok(()) }
}

/// The program under another name beside it. Windows starts only what ends in .exe.
pub(crate) fn beside(program: &Path, mark: &str) -> PathBuf {
    let mut n: OsString = program.file_stem().unwrap_or_default().into();
    n.push(mark);
    if let Some(e) = program.extension() {
        n.push(".");
        n.push(e);
    }
    program.with_file_name(n)
}
/// The version before, until the new one was started twice.
pub(crate) const OLD: &str = "~old";
pub(crate) const NEW: &str = "~new";
/// The helper of an update, see `change`.
pub(crate) const UPDATE: &str = "~update";

/// Deletes what an update left behind. At the first start after an update the helper is still there, and watches: then the version before
/// stays, for the next start to delete.
pub fn tidy(program: &Path) {
    let helper = beside(program, UPDATE);
    let left = if helper.is_file() { [helper, beside(program, NEW)] } else { [beside(program, OLD), beside(program, NEW)] };
    std::thread::spawn(move || {
        for _ in 0..240 {
            if left.iter().filter(|p| p.is_file()).filter(|p| fs::remove_file(p).is_err()).count() == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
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
        releases(Value::from(all.to_vec()).to_string().as_bytes(), WINDOWS).unwrap().iter().map(Release::name).collect()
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
        assert!(releases(b"{\"message\":\"no\"}", WINDOWS).is_err());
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
        let r = releases(Value::from(vec![good]).to_string().as_bytes(), WINDOWS).unwrap().remove(0);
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

    #[test]
    fn the_new_name_for_windows() {
        let all = |file: &str| Value::from(vec![release("sluggers-characters-2.1.01", file, true, "2027-01-01")]).to_string();
        let new = all("MSSB-Sluggers-DLC-2.1.1-Windows-x64.zip");
        assert_eq!(releases(new.as_bytes(), WINDOWS).unwrap()[0].name(), "2.1.1");
        // so 2.0.0 and 2.1.0 look, and they must not find it
        assert!(releases(new.as_bytes(), &["-Windows.zip"]).unwrap().is_empty());
        assert_eq!(releases(all("MSSB-Sluggers-DLC-2.1.1-Windows.zip").as_bytes(), WINDOWS).unwrap().len(), 1);
    }
    #[test]
    fn the_helper_gets_the_same_release() {
        let r = releases(Value::from(vec![release("sluggers-characters-2.1.01", "MSSB-Sluggers-DLC-2.1.1-Windows.zip", true, "2027-01-01")]).to_string().as_bytes(), WINDOWS)
            .unwrap()
            .remove(0);
        // a zero more in the tag: the plain numbers belong to releases with the old name
        assert_eq!(r.name(), "2.1.1");
        let again = Release::again(&r.whole()).unwrap();
        assert_eq!((again.name(), &again.url, again.size, &again.hash), (r.name(), &r.url, r.size, &r.hash));
        let mut other = r.whole();
        other["url"] = "https://example.com/x.zip".into();
        assert!(Release::again(&other).is_none());
        let args = ["--no-open", "--no-updates", "--own-list"].map(String::from);
        let known = |v: &str| {
            let mut w = r.whole();
            w["version"] = v.into();
            Release::again(&w).unwrap().knows(&args).len()
        };
        assert_eq!(["1.0.0", "2.0.0", "2.1.0"].map(known), [1, 2, 3]);
    }
}
