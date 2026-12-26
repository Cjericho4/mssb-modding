//! The program as people and agents use it, without any disc: messages, exit codes, the window's answers.
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_sluggers-characters")).args(args).output().unwrap()
}
fn json(args: &[&str]) -> (i32, Value) {
    let o = run(&[args, &["--json"]].concat());
    let v: Value = serde_json::from_slice(&o.stdout).unwrap_or_else(|_| panic!("{args:?}: {}", String::from_utf8_lossy(&o.stdout)));
    assert_eq!(v["exit_code"], o.status.code().unwrap(), "{args:?}");
    (o.status.code().unwrap(), v)
}
/// A folder of its own for a test. It goes away in every case, also when the test fails.
struct Folder(std::path::PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl std::ops::Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}
fn folder(name: &str) -> Folder {
    let d = std::env::temp_dir().join(format!("sluggers test {name} {}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    Folder(d)
}

#[test]
fn help_and_wrong_words() {
    assert!(String::from_utf8_lossy(&run(&["--help"]).stdout).contains("agent-guide"));
    for args in [&["build", "--help"][..], &["help", "build"], &["build", "a", "-h"]] {
        let o = run(args);
        let text = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && text.starts_with("  build") && text.contains("--stock-hitboxes") && text.contains("Exit codes") && !text.contains("agent-guide"), "{text}");
    }
    assert_eq!(String::from_utf8_lossy(&run(&["--version"]).stdout).trim(), env!("CARGO_PKG_VERSION"));
    let guide = String::from_utf8(run(&["agent-guide"]).stdout).unwrap();
    for word in ["Do not upload", "Exit codes", "match_code", "sluggers-characters build"] {
        assert!(guide.contains(word), "{word}");
    }
    for bad in [&["fly"][..], &["build", "x"], &["export"], &["export", "x", "74", "--colour", "red"], &["list", "--out"]] {
        assert_eq!(run(bad).status.code(), Some(2), "{bad:?}");
    }
}
#[test]
fn all_characters() {
    let (code, v) = json(&["list"]);
    let l = v["characters"].as_array().unwrap();
    assert_eq!((code, l.len(), l.iter().filter(|c| c["for_the_mod"].is_string()).count()), (0, 77, 17));
    assert_eq!(l.iter().find(|c| c["number"] == 84).unwrap()["colour_of"], "Yoshi");
}
#[test]
fn clear_refusals() {
    let d = folder("refusals");
    let p = |n: &str| d.join(n).to_str().unwrap().to_string();
    std::fs::write(d.join("rvz.iso"), [b"RVZ\x01".to_vec(), vec![0; 2000]].concat()).unwrap();
    let mut wii = vec![0; 0x440];
    wii[0x18..0x1C].copy_from_slice(&[0x5D, 0x1C, 0x9E, 0xA3]);
    wii[..6].copy_from_slice(b"RSBE01");
    std::fs::write(d.join("wii.iso"), &wii).unwrap();
    wii[..6].copy_from_slice(b"RMBE01");
    std::fs::write(d.join("sluggers.iso"), wii).unwrap();
    // an RVZ of the GameCube game with a compression that only Dolphin knows
    let mut rvz = [b"RVZ\x01".to_vec(), vec![0; 2000]].concat();
    rvz[0x4B] = 1;
    rvz[0x4F] = 4;
    rvz[0x58..0x5E].copy_from_slice(b"GYQE01");
    std::fs::write(d.join("lzma.rvz"), rvz).unwrap();
    // a tool that cannot be started
    std::fs::create_dir(d.join("tool")).unwrap();
    std::fs::write(d.join("tool/dolphin-tool"), "").unwrap();
    std::fs::write(d.join("short.iso"), "hello").unwrap();
    std::fs::write(d.join("mine.txt"), "keep").unwrap();
    let all: &[(&[&str], i32, &str)] = &[
        (&["check", &p("none.iso")], 3, "there is no file"),
        (&["check", &p("rvz.iso")], 3, "not a disc image"),
        (&["check", &p("wii.iso")], 3, "This is another game (RSBE01)"),
        (&["build", &p("wii.iso"), &p("wii.iso"), "--out", &p("o")], 3, "This is a Wii disc"),
        // the wrong way round: turned, so the GameCube image is opened first, and the missing tool is about that one
        (&["build", &p("sluggers.iso"), &p("lzma.rvz"), "--out", &p("o"), "--dolphin-tool", &p("tool/dolphin-tool")], 3, "could not be started"),
        (&["build", &p("sluggers.iso"), &p("nowhere.iso"), "--out", &p("o")], 3, "Mario Superstar Baseball: there is no file"),
        (&["build", &p("lzma.rvz"), &p("nowhere"), "--out", &p("o"), "--dolphin-tool", d.to_str().unwrap()], 3, "There is no DolphinTool at"),
        (&["export", &p("sluggers.iso"), "74", "--out", &p("o"), "--dolphin-tool", &p("tool/dolphin-tool")], 3, "could not be started"),
        (&["check", &p("short.iso")], 3, "not a disc image"),
        (&["check", d.to_str().unwrap()], 3, "main.dol is missing"),
        (&["check", &p("nowhere")], 3, "There is no folder"),
        (&["export", &p("nowhere"), "Bowserr"], 3, "There is no character"),
        (&["export", &p("nowhere"), "kong"], 3, "fits several"),
        (&["export", &p("nowhere"), "74", "--clips", "bat,foo"], 3, "no group"),
        (&["export", &p("nowhere"), "74", "--bat", "up"], 3, "left or right"),
        (&["build", &p("short.iso"), &p("nowhere"), "--characters", "mario", "--out", &p("o")], 3, "cannot be added"),
        (&["build", &p("short.iso"), &p("nowhere"), "--out", d.to_str().unwrap()], 4, "not empty"),
        (&["verify", d.to_str().unwrap()], 3, "not a mod folder"),
        (&["remove", d.to_str().unwrap()], 3, "not a mod folder"),
    ];
    for (args, code, text) in all {
        let (got, v) = json(args);
        let e = v["error"].as_str().unwrap();
        assert!(got == *code && e.contains(text), "{args:?}: {got} {e}");
    }
    // a Wii image of the right game: fine with a DolphinTool, of no use without one
    let (code, v) = json(&["check", &p("sluggers.iso"), "--dolphin-tool", &p("tool")]);
    assert!(code == 0 && v["ok"] == true && v["sluggers"]["complete"] == false && v["sluggers"]["dolphin_tool"].is_string(), "{v}");
    let empty = d.join("empty home");
    std::fs::create_dir(&empty).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_sluggers-characters"));
    c.args(["check", &p("sluggers.iso"), "--json"]).env("HOME", &empty).env("USERPROFILE", &empty).env("PATH", &empty);
    let v: Value = serde_json::from_slice(&c.output().unwrap().stdout).unwrap();
    if v["sluggers"]["dolphin_tool"].is_null() {
        assert!(v["exit_code"] == 3 && v["ok"] == false && v["error"].as_str().unwrap().contains("DolphinTool"), "{v}");
    }
    let (code, v) = json(&["verify", &p("mine.txt")]);
    assert_eq!((code, &v["ok"]), (1, &Value::Bool(false)));
    assert!(!d.join("o").exists(), "nothing stays behind after a refusal");
    assert_eq!(std::fs::read(d.join("mine.txt")).unwrap(), b"keep");
}
#[test]
fn remove_deletes_only_its_own() {
    let d = folder("remove");
    let mods = d.join("Custom characters (mod files)");
    std::fs::create_dir(&mods).unwrap();
    for f in ["custom.bin", "customs.xml", "my notes.txt"] {
        std::fs::write(mods.join(f), f).unwrap();
    }
    std::fs::write(d.join("other game.iso"), "x").unwrap();
    std::fs::write(d.join("sluggers-characters.json"), "{\"state\":\"finished\",\"files\":{}}").unwrap();
    let (code, v) = json(&["remove", d.to_str().unwrap()]);
    assert_eq!(code, 0, "{v}");
    assert!(mods.join("my notes.txt").exists() && d.join("other game.iso").exists() && !mods.join("custom.bin").exists());
    assert_eq!(v["left"].as_array().unwrap().len(), 2);
}
#[test]
fn numbers_file() {
    let d = folder("numbers");
    let p = d.join("mine.json");
    assert_eq!(json(&["numbers", p.to_str().unwrap()]).0, 0);
    let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert!(v["credit"].as_str().unwrap().contains("clutch, used with permission"));
    assert_eq!(v["characters"].as_object().unwrap().len(), 17);
    assert_eq!(json(&["numbers", p.to_str().unwrap()]).0, 4, "never overwrites");
}

/// One request to the window.
fn ask(host: &str, line: &str, headers: &str, body: &str) -> String {
    let mut s = std::net::TcpStream::connect(host).unwrap();
    write!(s, "{line} HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
    let mut out = vec![];
    s.read_to_end(&mut out).unwrap();
    String::from_utf8_lossy(&out).into()
}
#[test]
fn the_window_answers_only_its_own_page() {
    let mut p = Command::new(env!("CARGO_BIN_EXE_sluggers-characters")).arg("--no-open").stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(p.stdout.take().unwrap()).lines();
    let url = lines.find_map(|l| l.unwrap().trim().strip_prefix("http://").map(String::from)).unwrap();
    let (host, key) = url.split_once("/#").unwrap();
    let own = format!("Host: {host}\r\n");
    assert!(ask(host, "GET /", &own, "").contains("Build the mod"));
    assert!(ask(host, "GET /app.js", &own, "").starts_with("HTTP/1.1 200"));
    assert!(ask(host, "GET /", "Host: evil.example\r\n", "").starts_with("HTTP/1.1 403"));
    assert!(ask(host, "POST /api/begin", &own, "{}").starts_with("HTTP/1.1 403"));
    let with = format!("{own}x-key: {key}\r\n");
    assert!(ask(host, "POST /api/begin", &with, "{}").contains("\"number\":74"));
    assert!(ask(host, "POST /api/browse", &with, "{\"path\":\"\"}").contains("\"folders\""));
    assert!(ask(host, "POST /api/build", &with, "{}").contains("Choose at least one"));
    assert!(ask(host, "POST /api/show", &with, "{\"folder\":\"/no/such/place\"}").contains("gone"));
    assert!(ask(host, "POST /api/quit", &with, "{}").starts_with("HTTP/1.1 200"));
    assert!(p.wait().unwrap().success());
}
/// The files that go into the program hold no pieces of a game.
#[test]
fn nothing_from_a_game_inside() {
    fn walk(d: &Path, f: &mut dyn FnMut(&Path)) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() { walk(&e.path(), f) } else { f(&e.path()) }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for d in ["src", "data", "ui", "../loader"] {
        walk(&root.join(d), &mut |p| {
            let kind = p.extension().unwrap_or_default().to_str().unwrap();
            assert!(["rs", "json", "html", "css", "js", "ttf", "txt", "c", "h", "s", "py", "md", ""].contains(&kind), "{}", p.display());
            if kind == "ttf" || p.ends_with("loader.json") {
                return;
            }
            // no long runs of digits or letters, in which data could be hidden
            let text = std::fs::read_to_string(p).unwrap();
            let run = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '+' || c == '/')).map(str::len).max().unwrap();
            assert!(run <= 64, "{}: a run of {run} characters", p.display());
        });
    }
}
