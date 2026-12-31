//! The change to another version on Mac and Linux, with this program as the new one, and somebody who takes files away like a virus
//! scanner. Only with --release: without it, the program is larger than any download that is taken.
#![cfg(unix)]
use sluggers::change::{Change, Snag};
use sluggers::fail::*;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::time::{Duration, Instant};
use std::{env, fs};

const NAME: &str = "any name";
const REAL: &str = env!("CARGO_BIN_EXE_sluggers-characters");
/// It worked before, and the file is another one than the new version.
const BEFORE: &[u8] = b"the version that worked";

/// An archive as on GitHub, only not compressed.
fn archive(program: &[u8]) -> Vec<u8> {
    let name = b"MSSB + Sluggers DLC";
    let mut t = vec![];
    let mut h = [0u8; 512];
    h[..name.len()].copy_from_slice(name);
    h[124..136].copy_from_slice(format!("{:011o}\0", program.len()).as_bytes());
    h[156] = b'0';
    t.extend(h);
    t.extend(program);
    t.resize(t.len().next_multiple_of(512) + 1024, 0);
    let mut out = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 3];
    out.extend(miniz_oxide::deflate::compress_to_vec(&t, 1));
    out.extend([0; 8]);
    out
}
struct Place(PathBuf, Change);
impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn place(name: &str, watch: u64) -> Place {
    let folder = env::temp_dir().join(format!("sluggers-change-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let program = folder.join(NAME);
    fs::write(&program, BEFORE).unwrap();
    let args = ["--no-open", "--no-updates", "--own-list"].map(String::from).to_vec();
    Place(folder, Change { program, before: BEFORE.into(), want: env!("CARGO_PKG_VERSION").into(), args, watch: Duration::from_secs(watch) })
}
fn real() -> Res<Vec<u8>> {
    Ok(archive(&fs::read(REAL).unwrap()))
}
/// The old version is back, whole, and nothing half is beside it.
fn back(p: &Place) {
    p.1.go_back().unwrap();
    assert_eq!(fs::read(&p.1.program).unwrap(), BEFORE);
    assert!(!fs::read_dir(&p.0).unwrap().flatten().any(|f| f.file_name().to_string_lossy().contains("~new")));
}
fn end(pid: u32) {
    let pid = pid.to_string();
    let mut c = Command::new("kill");
    let _ = c.args(vec!["-15", &pid]).output();
}
/// Is there a new version to end? Not if it never got so far: then the test says why.
fn started(pid: &AtomicU32) -> bool {
    let from = Instant::now();
    while pid.load(SeqCst) == 0 && from.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(20));
    }
    pid.load(SeqCst) != 0
}
/// Ends the new version after some time and takes its file away `later`, as Windows Defender does.
fn scanner(program: &Path, pid: &AtomicU32, after: Duration, later: Duration) {
    if !started(pid) {
        return;
    }
    std::thread::sleep(after);
    end(pid.load(SeqCst));
    std::thread::sleep(later);
    let from = Instant::now();
    while fs::remove_file(program).is_err() && from.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_new_version_runs_and_the_old_one_is_kept() {
    let p = place("good", 3);
    let steps = std::sync::Mutex::new(vec![]);
    let mut child =
        p.1.forward(&real, &|s, _, _, _| {
            let mut l = steps.lock().unwrap();
            if l.last().is_none_or(|x| x != s) {
                l.push(s.to_owned())
            }
            true
        })
        .unwrap();
    assert_eq!(*steps.lock().unwrap(), ["get", "place", "watch"]);
    assert!(child.try_wait().unwrap().is_none(), "it runs");
    assert_eq!(fs::read(&p.1.program).unwrap(), fs::read(REAL).unwrap());
    let old = p.0.join("any name~old");
    // without a helper beside it, this start deletes the old one: here nobody made a helper
    let from = Instant::now();
    while old.exists() && from.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!old.exists());
    child.kill().unwrap();
    child.wait().unwrap();
}
#[test]
fn the_first_start_keeps_the_old_version_and_the_second_does_not() {
    let p = place("twice", 2);
    let [old, helper] = ["old", "update"].map(|m| p.0.join(format!("any name~{m}")));
    fs::write(&helper, BEFORE).unwrap();
    let mut child = p.1.forward(&real, &|_, _, _, _| true).unwrap();
    assert_eq!(fs::read(&old).unwrap(), BEFORE);
    assert!(!helper.exists());
    child.kill().unwrap();
    child.wait().unwrap();
    let mut again = Command::new(&p.1.program).args(&p.1.args).spawn().unwrap();
    let from = Instant::now();
    while old.exists() && from.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(50));
    }
    let gone = !old.exists();
    again.kill().unwrap();
    again.wait().unwrap();
    assert!(gone);
}
#[test]
fn a_scanner_takes_it() {
    for (name, after, later) in [("at once", 0, 0), ("later", 1500, 0), ("ended first", 700, 3000)] {
        let (p, pid) = (place(name, 6), AtomicU32::new(0));
        std::thread::scope(|s| {
            s.spawn(|| scanner(&p.1.program, &pid, Duration::from_millis(after), Duration::from_millis(later)));
            let r = p.1.forward(&real, &|_, _, _, n| {
                if let Some(n) = n {
                    pid.store(n, SeqCst)
                }
                true
            });
            assert_eq!(r.err(), Some(Snag::Blocked), "{name}");
        });
        back(&p);
    }
}
#[test]
fn a_scanner_takes_it_before_it_starts() {
    let p = place("before", 3);
    let new = p.0.join("any name~new");
    // nothing that could start: like a file that is locked and then gone
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            while !done.load(SeqCst) {
                let _ = fs::remove_file(&new);
            }
        });
        let r = p.1.forward(&real, &|_, _, _, _| true);
        done.store(true, SeqCst);
        // Windows may also say that it cannot write there: the other one is as fast as this
        assert!(matches!(r.err(), Some(Snag::Blocked | Snag::Write(_) | Snag::Broken(_))));
    });
    back(&p);
}
#[test]
fn what_is_not_the_right_program() {
    let p = place("wrong", 2);
    let r = p.1.forward(&|| Ok(archive(b"no program")), &|_, _, _, _| true).err();
    assert!(matches!(r, Some(Snag::Broken(_))), "{r:?}");
    back(&p);
    let mut p = p;
    p.1.want = "9.9.9".into();
    assert_eq!(p.1.forward(&real, &|_, _, _, _| true).err(), Some(Snag::Broken("It does not say the right version.".into())));
    back(&p);
    assert!(matches!(p.1.forward(&|| Ok(b"PK no archive".into()), &|_, _, _, _| true).err(), Some(Snag::Broken(_))));
    back(&p);
}
#[test]
fn offline_or_stopped() {
    let p = place("offline", 2);
    assert_eq!(p.1.forward(&|| input("GitHub could not be reached."), &|_, _, _, _| true).err(), Some(Snag::Download("GitHub could not be reached.".into())));
    assert_eq!(p.1.forward(&|| Err(Fail::Stopped), &|_, _, _, _| true).err(), Some(Snag::Stopped));
    assert_eq!(p.1.forward(&real, &|s, _, _, _| s != "place").err(), Some(Snag::Stopped));
    back(&p);
}
#[test]
fn it_ends_by_itself() {
    let (p, pid) = (place("ends", 20), AtomicU32::new(0));
    std::thread::scope(|s| {
        s.spawn(|| {
            if !started(&pid) {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
            end(pid.load(SeqCst));
        });
        let r =
            p.1.forward(&real, &|_, _, _, n| {
                if let Some(n) = n {
                    pid.store(n, SeqCst)
                }
                true
            })
            .err();
        assert!(matches!(r, Some(Snag::Broken(_))), "{r:?}");
    });
    back(&p);
}
#[test]
fn the_helper_is_only_for_updates() {
    let o = Command::new(REAL).arg("change").env_remove("SLUGGERS_CHANGE").output().unwrap();
    assert_eq!(o.status.code(), Some(3));
}
