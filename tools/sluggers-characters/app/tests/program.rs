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
    for command in ["export", "sounds", "build"] {
        assert!(String::from_utf8(run(&[command, "--help"]).stdout).unwrap().contains("--jobs N"), "{command}");
    }
    let text = String::from_utf8(run(&["sounds", "--help"]).stdout).unwrap();
    assert!(text.starts_with("  sounds") && text.contains(".wav") && !text.contains("--clips"), "{text}");
    assert_eq!(String::from_utf8_lossy(&run(&["--version"]).stdout).trim(), env!("CARGO_PKG_VERSION"));
    let guide = String::from_utf8(run(&["agent-guide"]).stdout).unwrap();
    for word in ["Do not upload", "Exit codes", "match_code", "sluggers-characters build"] {
        assert!(guide.contains(word), "{word}");
    }
    for bad in [
        &["fly"][..],
        &["build", "x"],
        &["export"],
        &["export", "x", "74", "--colour", "red"],
        &["sounds", "x"],
        &["sounds", "x", "74", "--no-sounds"],
        &["sounds", "x", "74", "--clips", "all"],
        &["list", "--out"],
    ] {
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
fn all_stadiums() {
    let (code, v) = json(&["stadiums"]);
    let l = v["stadiums"].as_array().unwrap();
    assert_eq!((code, l.len(), l.iter().filter(|s| s["id"] == "daisy-cruiser" && s["name"] == "Daisy Cruiser").count()), (0, 10, 1));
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
        (&["sounds", &p("nowhere"), "Bowserr"], 3, "There is no character"),
        (&["sounds", &p("nowhere"), "74", "--out", &p("o")], 3, "There is no folder"),
        (&["sounds", &p("wii.iso"), "all", "--out", &p("o")], 3, "This is another game (RSBE01)"),
        (&["export", &p("nowhere"), "kong"], 3, "fits several"),
        (&["export", &p("nowhere"), "74", "--clips", "bat,foo"], 3, "no group"),
        (&["export", &p("nowhere"), "74", "--bat", "up"], 3, "left or right"),
        (&["export", &p("nowhere"), "74", "--jobs", "0"], 3, "above 0"),
        (&["sounds", &p("nowhere"), "74", "--jobs", "two"], 3, "above 0"),
        (&["build", &p("short.iso"), &p("nowhere"), "--edited-sounds", d.to_str().unwrap(), "--no-sounds", "--out", &p("o")], 3, "Leave out one of the two"),
        (&["build", &p("short.iso"), &p("nowhere"), "--edited-sounds", &p("none"), "--out", &p("o")], 3, "with edited sounds"),
        (&["build", &p("short.iso"), &p("nowhere"), "--stadium", "daisy", "--out", &p("o")], 3, "There is no stadium"),
        (&["build", &p("short.iso"), &p("nowhere"), "--stadiums", "toy-field,daisy", "--out", &p("o")], 3, "There is no stadium"),
        (&["build", &p("short.iso"), &p("nowhere"), "--stadiums", ",", "--out", &p("o")], 3, "Choose at least one stadium"),
        (&["build", &p("short.iso"), &p("nowhere"), "--stadiums", "all", "--stadium", "toy-field", "--out", &p("o")], 3, "Use either --stadiums"),
        (&["build", &p("short.iso"), &p("nowhere"), "--stadiums", "none", "--characters", "none", "--out", &p("o")], 3, "or a stadium"),
        (&["build", &p("short.iso"), &p("nowhere"), "--characters", "none", "--out", &p("o")], 3, "or a stadium"),
        (&["build", &p("short.iso"), &p("nowhere"), "--picks", "pink", "--out", &p("o")], 3, "There is no rule"),
        (&["build", &p("short.iso"), &p("nowhere"), "--characters", "none", "--picks", "superstar", "--out", &p("o")], 3, "or a stadium"),
        (&["build", &p("short.iso"), &p("nowhere"), "--one-yoshi", "--out", &p("o")], 3, "only works together"),
        // enough for a mod: the first complaint is about the disc
        (&["build", &p("short.iso"), &p("nowhere"), "--characters", "none", "--picks", "sluggers", "--out", &p("o")], 3, "not a GameCube disc"),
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
/// A made-up folder with the two files that the models need: enough to be opened, nothing from a game.
fn small_disc(d: &Path) {
    let mut dol = vec![0; 0xC0100];
    let mut put = |o: usize, v: usize| dol[o..o + 4].copy_from_slice(&(v as u32).to_be_bytes());
    let place = |address: usize| address - 0x80600000 + 0x100;
    [(0, 0x100), (0x48, 0x80600000), (0x90, 0xC0000)].iter().for_each(|(o, v)| put(*o, *v));
    for i in 0..172 {
        put(place(0x806A0728) + 4 * i, 0x80610000 + if i == 18 { 0 } else { 0x1000 });
    }
    (0..15).for_each(|i| put(place(0x80610000) + 48 * i, 0x8067F658));
    std::fs::write(d.join("main.dol"), dol).unwrap();
    std::fs::write(d.join("dt_na.dat"), "models").unwrap();
}
#[test]
fn the_models_open_without_the_file_of_the_sounds() {
    let d = folder("no sounds");
    small_disc(&d);
    let disc = sluggers::sluggers::Disc::open(&d).unwrap();
    assert_eq!(disc.sums().unwrap().len(), 2);
    let why = disc.archive().err().unwrap();
    assert_eq!(why.code(), 3);
    for word in ["MY2.brsar is missing", "disc image", "unpack the whole disc again", "leave the sounds out"] {
        assert!(why.to_string().contains(word), "{why}");
    }
    // there, but empty or something else: that is a changed disc, not a missing file
    for text in ["", "other sounds"] {
        std::fs::write(d.join("MY2.brsar"), text).unwrap();
        let disc = sluggers::sluggers::Disc::open(&d).unwrap();
        assert_eq!((disc.sums().unwrap().len(), disc.archive().is_err()), (3, true));
        let (code, v) = json(&["check", d.to_str().unwrap()]);
        assert_eq!((code, &v["sluggers"]["sounds"], &v["sluggers"]["files"][2]["known"]), (1, &Value::Bool(true), &Value::Bool(false)), "{v}");
    }
    // the models are needed in every case
    std::fs::remove_file(d.join("dt_na.dat")).unwrap();
    assert!(json(&["check", d.to_str().unwrap()]).1["error"].as_str().unwrap().contains("dt_na.dat is missing"));
}
/// Your own discs, for the tests that need them: SLUGGERS_FOLDER = the unpacked Wii disc, SLUGGERS = its image, MSSB = the other game.
/// Then: cargo test --release -- --ignored
#[cfg(unix)]
fn own(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("this test needs a disc: set {name}"))
}
/// The unpacked disc once more, as links, without the file of the sounds.
#[cfg(unix)]
fn without_sounds(d: &Path) -> std::path::PathBuf {
    let files = sluggers::sluggers::find_files(own("SLUGGERS_FOLDER").as_ref()).unwrap();
    let to = d.join("disc");
    std::fs::create_dir(&to).unwrap();
    for f in &files[..2] {
        std::os::unix::fs::symlink(f.canonicalize().unwrap(), to.join(f.file_name().unwrap())).unwrap();
    }
    to
}
#[cfg(unix)]
#[test]
#[ignore = "needs your own discs"]
fn a_real_disc_without_the_file_of_the_sounds() {
    let d = folder("real, no sounds");
    let disc = without_sounds(&d);
    let (disc_, out, sound) = (disc.to_str().unwrap(), d.join("out"), disc.join("MY2.brsar"));
    let o = out.to_str().unwrap();
    let (code, v) = json(&["check", disc_]);
    assert_eq!((code, &v["ok"], &v["sluggers"]["sounds"]), (0, &Value::Bool(true), &Value::Bool(false)), "{v}");
    let text = String::from_utf8(run(&["check", disc_]).stdout).unwrap();
    assert!(text.contains("models complete, SOUNDS MISSING") && !text.contains("sounds complete"), "{text}");
    let text = String::from_utf8(run(&["check", &own("SLUGGERS_FOLDER")]).stdout).unwrap();
    assert!(text.contains("models complete, sounds complete"), "{text}");
    let refused = |args: &[&str], text: &str| {
        let (code, v) = json(args);
        assert!(code == 3 && v["error"].as_str().unwrap().contains(text), "{args:?}: {v}");
        assert_eq!(std::fs::read_dir(&out).map_or(0, |l| l.count()), 0, "{args:?}: nothing half done stays");
    };
    refused(&["export", disc_, "84", "--out", o], "leave the sounds out");
    refused(&["sounds", disc_, "84", "--out", o], "leave the sounds out");
    refused(&["build", &own("MSSB"), disc_, "--characters", "red yoshi", "--out", o], "leave the sounds out");
    let (code, v) = json(&["build", &own("MSSB"), disc_, "--characters", "red yoshi", "--no-sounds", "--out", d.join("mod").to_str().unwrap()]);
    assert_eq!((code, &v["own_voices"]), (0, &Value::Bool(false)), "{v}");
    // changed sounds are a changed disc, also if nobody asks for them
    std::fs::write(&sound, "other").unwrap();
    refused(&["export", disc_, "84", "--out", o, "--no-sounds"], "MY2.brsar: it has 5 bytes");
    std::fs::remove_file(&sound).unwrap();
    let (code, v) = json(&["export", disc_, "84", "--clips", "none", "--out", o, "--no-sounds"]);
    assert_eq!((code, &v["exported"][0]["sounds"]), (0, &Value::from(0)), "{v}");
    assert!(out.join("84_red_yoshi/84_red_yoshi.glb").is_file() && !out.join("84_red_yoshi/sounds").exists());
}
#[test]
fn remove_deletes_only_its_own() {
    let d = folder("remove");
    let mods = d.join("Custom characters (mod files)");
    std::fs::create_dir(&mods).unwrap();
    for f in ["custom.bin", "customs.xml", "props.bin", "music.adp", "my notes.txt"] {
        std::fs::write(mods.join(f), f).unwrap();
    }
    std::fs::write(d.join("other game.iso"), "x").unwrap();
    std::fs::write(d.join("sluggers-characters.json"), "{\"state\":\"finished\",\"files\":{}}").unwrap();
    let (code, v) = json(&["remove", d.to_str().unwrap()]);
    assert_eq!(code, 0, "{v}");
    assert!(
        mods.join("my notes.txt").exists()
            && d.join("other game.iso").exists()
            && !mods.join("custom.bin").exists()
            && !mods.join("props.bin").exists()
            && !mods.join("music.adp").exists()
    );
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

/// All files below a folder, with their contents.
#[cfg(unix)]
fn files(d: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let (mut all, mut todo) = (std::collections::BTreeMap::new(), vec![d.to_path_buf()]);
    while let Some(f) = todo.pop() {
        for e in std::fs::read_dir(f).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                all.insert(p.strip_prefix(d).unwrap().to_str().unwrap().into(), std::fs::read(&p).unwrap());
            }
        }
    }
    all
}
#[cfg(unix)]
#[test]
#[ignore = "needs your own discs"]
fn sounds_come_along_and_alone_from_folder_and_image() {
    let d = folder("sounds");
    let p = |n: &str| d.join(n).to_str().unwrap().to_string();
    let (folder_, image) = (own("SLUGGERS_FOLDER"), own("SLUGGERS"));
    // Kritter has an iron bat, Red Yoshi the voice of all Yoshis
    let get = |args: &[&str], out: &str, sounds: [usize; 2]| {
        let (code, v) = json(&[args, &["76", "Red Yoshi", "--out", &p(out)]].concat());
        assert_eq!(code, 0, "{v}");
        let n = |i: usize| v["exported"][i]["sounds"].as_array().map_or_else(|| v["exported"][i]["sounds"].as_u64().unwrap() as usize, Vec::len);
        assert_eq!([n(0), n(1)], sounds, "{v}");
        files(&d.join(out))
    };
    let all = get(&["export", &folder_], "all", [15, 12]);
    assert!(all == get(&["export", &image], "image", [15, 12]), "the image gives other files than the folder");
    let none = get(&["export", &folder_, "--no-sounds"], "none", [0, 0]);
    let sounds: Vec<&String> = all.keys().filter(|n| n.contains("/sounds/")).collect();
    assert_eq!((sounds.len(), all.len() - none.len(), none.keys().any(|n| n.ends_with(".wav"))), (27, 27, false));
    let glb = "76_kritter/76_kritter.glb";
    assert!(all[glb] == none[glb]);
    let alone = get(&["sounds", &folder_], "alone", [15, 12]);
    assert!(alone.keys().eq(sounds.iter().copied()) && alone.iter().all(|(n, b)| all[n] == *b), "the sounds alone are other files");
    assert!(alone == get(&["sounds", &image], "alone image", [15, 12]));
    // every file: 32,000 Hz, one channel, 16 bits, and as long as it says. The list tells whose it is
    for (dir, word) in [("76_kritter", "kurittar_v"), ("84_red_yoshi", "yossy_v")] {
        let v: Value = serde_json::from_slice(&all[&format!("{dir}/{dir}.json")]).unwrap();
        for s in v["sounds"].as_array().unwrap() {
            let b = &all[&format!("{dir}/{}", s["file"].as_str().unwrap())];
            let le = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
            assert_eq!((&b[..4], le(4) + 8, le(20), le(24), le(32), le(40) + 44), (&b"RIFF"[..], b.len(), 0x10001, 32000, 0x100002, b.len()), "{s}");
            let name = s["name_in_game"].as_str().unwrap();
            assert!(le(40) == 2 * s["samples"].as_u64().unwrap() as usize && (name.starts_with(word) || name.starts_with("bb_hit_iron_")), "{s}");
        }
    }
    // an edited sound is never overwritten, a missing one comes back
    let (mine, gone) = (d.join("all/76_kritter/sounds/win.wav"), d.join("all/76_kritter/sounds/lose.wav"));
    for command in ["export", "sounds"] {
        std::fs::write(&mine, "edited").unwrap();
        std::fs::remove_file(&gone).unwrap();
        let (code, v) = json(&[command, &folder_, "76", "--out", &p("all")]);
        assert_eq!((code, &v["exported"][0]["kept_sounds"]), (0, &serde_json::json!(["win.wav"])), "{command}");
        assert!(std::fs::read(&mine).unwrap() == b"edited" && std::fs::read(&gone).unwrap() == all["76_kritter/sounds/lose.wav"], "{command}");
    }
}

/// Whether one character at a time or eight: the same files, the same text in the same order, the same error.
#[cfg(unix)]
#[test]
#[ignore = "needs your own discs"]
fn an_export_with_many_threads_is_the_same_as_with_one() {
    let d = folder("threads");
    let out = d.join("out");
    let (disc, to) = (own("SLUGGERS_FOLDER"), out.to_str().unwrap().to_string());
    // big and small ones mixed; Blooper and the Kritters take different times
    let who = ["74", "Red Yoshi", "76", "18", "Blooper", "Tiny Kong", "19", "Wiggler", "Baby DK", "91"];
    let go = |command: &str, jobs: &str, before: &dyn Fn()| {
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir(&out).unwrap();
        before();
        let o = run(&[&[command, &disc][..], &who, &["--jobs", jobs, "--out", &to]].concat());
        (o.status.code(), String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap(), files(&out))
    };
    for command in ["export", "sounds"] {
        let one = go(command, "1", &|| {});
        let names: Vec<&str> = one.1.lines().filter_map(|l| l.split("  ").next()).take(3).collect();
        assert!(one.0 == Some(0) && names == ["Funky Kong", "Red Yoshi", "Kritter"], "{}", one.1);
        for jobs in ["3", "8"] {
            let many = go(command, jobs, &|| {});
            assert_eq!((many.0, &many.1, &many.2), (one.0, &one.1, &one.2), "{command} with {jobs}");
            assert!(many.3 == one.3, "{command} with {jobs} threads writes other files");
        }
        // two folders cannot be made: the first one in the order counts, and everybody before it is complete
        let block = || ["18_mario", "19_luigi"].iter().for_each(|n| std::fs::write(out.join(n), "in the way").unwrap());
        let (one, many) = (go(command, "1", &block), go(command, "8", &block));
        assert!(one.0 == Some(4) && one.2.contains("18_mario"), "{}", one.2);
        assert_eq!((many.0, &many.1, &many.2), (one.0, &one.1, &one.2), "{command}: the same error");
        assert!(one.3.iter().all(|(n, b)| many.3.get(n) == Some(b)), "{command}: what one thread had finished is there");
    }
}

/// The match code with two made-up sounds for Funky Kong: the same on every computer.
#[cfg(unix)]
const EDITED: &str = "1707AE50";
/// The fixed rule: without changed sounds the match codes of this version stay, whatever way the sounds go. Then changed ones.
#[cfg(unix)]
#[test]
#[ignore = "needs your own discs"]
fn edited_sounds_go_into_the_mod() {
    let d = folder("edited");
    let p = |n: &str| d.join(n).to_str().unwrap().to_string();
    let (mssb, wii, dir, out) = (own("MSSB"), own("SLUGGERS_FOLDER"), p("sounds"), p("mod"));
    let build = |more: &[&str]| json(&[&["build", &mssb, &wii, "--out", &out], more].concat());
    let good = |more: &[&str], changed: Value| {
        let (code, v) = build(more);
        assert_eq!((code, &v["ok"], &v["differs_from_reference"], &v["edited_sounds"]), (0, &Value::Bool(true), &serde_json::json!([]), &changed), "{v}");
        v["match_code"].as_str().unwrap().to_string()
    };
    let refused = |more: &[&str], text: &str| {
        let _ = std::fs::remove_dir_all(&out);
        let (code, v) = build(more);
        assert!(code == 3 && v["error"].as_str().unwrap().contains(text), "{more:?}: {v}");
        assert!(!Path::new(&out).join("sluggers-characters.json").exists(), "{more:?}: no half mod stays");
    };
    let none = || serde_json::json!([]);
    for (more, code) in [(&[][..], "669D015C"), (&["--stock-hitboxes"], "C705729B"), (&["--no-sounds"], "1771A6B1")] {
        assert_eq!(good(more, none()), code, "{more:?}");
    }
    let sounds = || assert_eq!(json(&["sounds", &wii, "all", "--out", &dir]).0, 0);
    sounds();
    let with = ["--edited-sounds", &dir];
    assert_eq!(good(&with, none()), "669D015C", "exported and built again");

    // a made-up sound: a tone that jumps between two heights
    let wav = |seconds_tenths: usize, height: i16| {
        let x: Vec<u8> = (0..3200 * seconds_tenths).flat_map(|i| (if i / 40 % 2 == 0 { height } else { -height }).to_le_bytes()).collect();
        let n = |v: usize| (v as u32).to_le_bytes();
        [&b"RIFF"[..], &n(36 + x.len()), b"WAVEfmt ", &n(16), &[1, 0, 1, 0], &n(32000), &n(64000), &[2, 0, 16, 0], b"data", &n(x.len()), &x].concat()
    };
    let put = |name: &str, b: &[u8]| std::fs::write(d.join("sounds").join(name), b).unwrap();
    let back = |names: &[&str]| {
        names.iter().for_each(|n| std::fs::remove_file(d.join("sounds").join(n)).unwrap());
        sounds();
    };
    put("74_funky_kong/sounds/happy.wav", &wav(8, 9000));
    put("74_funky_kong/sounds/picked.wav", &wav(9, 9000));
    let funky = serde_json::json!(["Funky Kong: happy, picked"]);
    assert_eq!(good(&with, funky.clone()), EDITED, "this computer packs the changed sounds differently");
    assert_eq!(json(&["verify", &out]).1["edited_sounds"], funky);
    let text = String::from_utf8(run(&["verify", &out]).stdout).unwrap();
    assert!(text.contains("Changed by you: Funky Kong: happy, picked") && text.contains("same edited files"), "{text}");
    // for others than the changed one nothing is different
    let (code, v) = build(&["--characters", "wiggler", "--edited-sounds", &dir]);
    assert!(code == 0 && v["edited_sounds"] == none() && v["notes"][0].as_str().unwrap().contains("not in the mod"), "{v}");
    back(&["74_funky_kong/sounds/happy.wav", "74_funky_kong/sounds/picked.wav"]);
    assert_eq!(good(&with, none()), "669D015C", "the changed files deleted and exported again");

    // all Kritters have one voice
    put("78_red_kritter/sounds/win.wav", &wav(5, 9000));
    good(&with, serde_json::json!(["Kritter, Blue Kritter, Red Kritter, Brown Kritter: win"]));
    put("76_kritter/sounds/win.wav", &wav(6, 9000));
    refused(&with, "share one voice");
    back(&["76_kritter/sounds/win.wav", "78_red_kritter/sounds/win.wav"]);

    put("74_funky_kong/sounds/hapy.wav", &wav(5, 9000));
    refused(&with, "Did you mean 74_funky_kong/sounds/happy.wav?");
    back(&["74_funky_kong/sounds/hapy.wav"]);
    put("74_funky_kong/sounds/win.wav", &wav(51, 9000));
    refused(&with, "may have 5 seconds at most");
    ["win", "happy", "charge", "hurt"].iter().for_each(|n| put(&format!("74_funky_kong/sounds/{n}.wav"), &wav(49, 9000)));
    refused(&with, "Shorten your edited sounds");
    refused(&["--no-sounds", "--edited-sounds", &dir], "need the characters' own voices");
    refused(&["--edited-sounds", &p("nowhere")], "There is no folder");
    refused(&["--edited-sounds", &p("sounds/74_funky_kong")], "not a folder inside it");
}

#[cfg(unix)]
#[test]
#[ignore = "needs your own discs"]
fn a_stadium_with_a_page_and_one_without() {
    let d = folder("stadium");
    let out = d.join("mod");
    let build = |more: &[&str]| {
        let (code, v) = json(&[&["build", &own("MSSB"), &own("SLUGGERS_FOLDER"), "--characters", "none", "--out", out.to_str().unwrap()], more].concat());
        assert_eq!((code, &v["ok"]), (0, &Value::Bool(true)), "{v}");
        let same = json(&["verify", out.to_str().unwrap()]).1;
        assert!(same["ok"] == true && ["match_code", "stadium", "stadiums"].iter().all(|k| same[*k] == v[*k]), "{same}");
        v
    };
    // toy-field is the quickest: its pictures need no work
    let page = build(&["--stadiums", "toy-field"]);
    assert_eq!((&page["stadium"], &page["stadiums"][0], &page["match_code"]), (&Value::Null, &Value::from("Toy Field"), &Value::from("C4268282")));
    assert!(out.join("Custom characters (mod files)/music.adp").exists() && !out.join("Custom characters (mod files)/props.bin").exists());
    // the way of 2.2.0, with its match code
    let instead = build(&["--stadium", "toy-field"]);
    assert_eq!((&instead["stadium"], instead["stadiums"].as_array().unwrap().len(), &instead["match_code"]), (&Value::from("Toy Field"), 0, &Value::from("CA3CEE2F")));
    assert!(out.join("Custom characters (mod files)/props.bin").exists());
    // nothing of the earlier build stays
    build(&["--stadiums", "toy-field", "--no-music"]);
    assert_eq!(std::fs::read_dir(out.join("Custom characters (mod files)")).unwrap().count(), 2);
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
    assert!(ask(host, "POST /api/export", &with, "{\"only_sounds\":true}").contains("Choose at least one character"));
    assert!(ask(host, "POST /api/build", &with, "{}").contains("Choose at least one"));
    assert!(ask(host, "POST /api/show", &with, "{\"folder\":\"/no/such/place\"}").contains("gone"));
    // a version that no list has, and no version in place
    assert!(ask(host, "POST /api/update", &with, "{\"version\":\"9.9.9\"}").contains("Look for the versions again"));
    assert!(ask(host, "POST /api/restart", &with, "{}").contains("no new version in place"));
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
            // the two .json files are our own machine code. Their source is in loader/
            if kind == "ttf" || p.ends_with("loader.json") || p.ends_with("pages.json") {
                return;
            }
            // no long runs of digits or letters, in which data could be hidden
            let text = std::fs::read_to_string(p).unwrap();
            let run = text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '+' || c == '/')).map(str::len).max().unwrap();
            assert!(run <= 64, "{}: a run of {run} characters", p.display());
        });
    }
}
