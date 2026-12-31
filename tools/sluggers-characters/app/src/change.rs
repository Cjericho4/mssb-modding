//! The change to another version, on Mac and Linux. On Windows the browser fetches it, see `server`: Windows Defender deletes programs
//! without a signature that fetch and replace programs, and with them the version that worked.
//! The program copies itself as a helper into its own folder, starts it and ends. The helper keeps the page
//! in the browser alive, downloads the new version, puts it in place, starts it and watches it for a while: a virus scanner may take it
//! away only after some seconds. If anything is in the way, the helper puts itself back, for it is the version that worked, and the page
//! says what the person can do. Nothing is allowed or switched off for the person: this only opens the right page of the system.
use crate::fail::*;
use crate::server::{self, Door, lock};
use crate::update::{self, NEW, OLD, Release, UPDATE, beside};
use miniz_oxide::inflate::decompress_to_vec_with_limit as inflate;
use serde_json::{Value, json};
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The hidden command that makes this program the helper.
pub const COMMAND: &str = "change";
/// What the helper has to know, for this one start.
const TOLD: &str = "SLUGGERS_CHANGE";
/// So long the new version is watched. A scanner on Windows took 14 seconds.
const WATCH: Duration = Duration::from_secs(30);
/// Without an answer for so long, the new version does not work.
const ANSWER: Duration = Duration::from_secs(20);
/// After a snag, the page waits so long for the person.
const PATIENCE: Duration = Duration::from_secs(30 * 60);

/// Something is in the way.
#[derive(Clone, Debug, PartialEq)]
pub enum Snag {
    /// A virus scanner took the file or does not let it start.
    Blocked,
    /// It cannot be read, does not start or ends at once.
    Broken(String),
    /// The folder or the disk.
    Write(String),
    /// Offline, or the download is not what GitHub names.
    Download(String),
    /// The person pressed Stop.
    Stopped,
}
impl Snag {
    /// Title, what happened, what the person can do, and what the button for the settings says.
    fn words(&self, v: &str) -> (String, String, Vec<String>, &'static str) {
        let check = format!(
            "First make sure that you want this file: look at the release page for version {v}. The file came from there and has the checksum that GitHub shows. That says that it is our file. It does not say that your computer is wrong, so if you are not sure, keep your version and ask there."
        );
        let again = "Then come back here and press \"Try again\".".to_owned();
        match self {
            Snag::Blocked if cfg!(target_os = "macos") => (
                format!("Your Mac blocked version {v}"),
                "macOS did not let the new version start.".into(),
                vec![
                    check,
                    "If you trust it: open System Settings, \"Privacy & Security\", and scroll down to \"Security\". Press \"Open Anyway\" beside the name of the program.".into(),
                    again,
                ],
                "Open Privacy & Security",
            ),
            Snag::Blocked => (
                format!("Version {v} was blocked"),
                "Something on this computer took the new version away.".into(),
                vec![check, "If you trust it, allow it in your virus scanner.".into(), again],
                "",
            ),
            Snag::Broken(m) => (format!("Version {v} does not work here"), m.clone(), vec!["Try again, or look at the release page.".into()], ""),
            Snag::Write(m) => (
                "The new version could not be put in place".into(),
                m.clone(),
                vec![
                    "Is the disk full, or is this a folder where you may not write? Then move the program into a folder of your own, such as Documents, and start it there.".into(),
                ],
                "",
            ),
            Snag::Download(m) => ("The download did not work".into(), m.clone(), vec!["Look at your connection, then try again.".into()], ""),
            Snag::Stopped => ("Stopped".into(), "The update was stopped.".into(), vec![], ""),
        }
    }
    fn json(&self, v: &str) -> Value {
        let (title, text, steps, settings) = self.words(v);
        json!({"title": title, "text": text, "steps": steps, "settings": settings})
    }
}

/// What to change, and how. The tests use other files and shorter times.
pub struct Change {
    /// The place of the program.
    pub program: PathBuf,
    /// The version that worked: this program itself.
    pub before: Vec<u8>,
    /// The number that the new version must say.
    pub want: String,
    /// The options for the start of the new version, without the port.
    pub args: Vec<String>,
    pub watch: Duration,
}
/// Where it is: the step, how far of what, and the number of the process that is watched. False: stop.
pub type Say<'a> = &'a (dyn Fn(&str, usize, usize, Option<u32>) -> bool + Sync);

/// Does a window of this program answer at this port?
fn answers(port: u16) -> bool {
    let ask = || -> std::io::Result<bool> {
        let mut s = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500))?;
        s.set_read_timeout(Some(Duration::from_secs(2)))?;
        write!(s, "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n")?;
        let mut b = [0; 12];
        s.read_exact(&mut b)?;
        Ok(&b == b"HTTP/1.1 200")
    };
    ask().unwrap_or(false)
}
/// Starts a program that was written a moment ago. If some other program starts just then, the system calls the file busy for a short time.
fn when_free<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let from = Instant::now();
    loop {
        match f() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && from.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
    }
}
/// Repeats what fails while the old program or a scanner still holds the file.
fn patiently<T>(f: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    let from = Instant::now();
    loop {
        match f() {
            Err(_) if from.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(250)),
            r => return r,
        }
    }
}

impl Change {
    /// The new version in place, running and watched. After an error, `go_back` has to follow.
    pub fn forward(&self, fetch: &dyn Fn() -> Res<Vec<u8>>, say: Say) -> Result<Child, Snag> {
        let go = |step: &str| if say(step, 0, 0, None) { Ok(()) } else { Err(Snag::Stopped) };
        go("get")?;
        let archive = fetch().map_err(|e| if e == Fail::Stopped { Snag::Stopped } else { Snag::Download(e.to_string()) })?;
        go("place")?;
        let (new, texts) = unpack(&archive).map_err(|e| Snag::Broken(e.to_string()))?;
        self.put(&new)?;
        let mut child = self.start()?;
        match self.look_after(&mut child.0, child.1, say) {
            Ok(()) => {
                put_texts(&self.program, texts);
                Ok(child.0)
            }
            Err(s) => {
                let _ = child.0.kill();
                let _ = child.0.wait();
                Err(s)
            }
        }
    }
    /// There is always a whole program in its place: the new one comes under another name and takes the place in one move.
    fn put(&self, new: &[u8]) -> Result<(), Snag> {
        let coming = beside(&self.program, NEW);
        fs::write(&coming, new).map_err(|e| Snag::Write(e.to_string()))?;
        fs::set_permissions(&coming, fs::Permissions::from_mode(0o755)).map_err(|e| Snag::Write(e.to_string()))?;
        // does it start here at all, and is it what it should be?
        let gone = |s: Snag| if coming.is_file() { s } else { Snag::Blocked };
        let out = when_free(|| Command::new(&coming).arg("--version").stdin(Stdio::null()).output()).map_err(|e| gone(Snag::Broken(format!("It does not start: {e}"))))?;
        if out.status.signal() == Some(9) {
            return Err(Snag::Blocked); // so macOS ends what it does not trust
        }
        if String::from_utf8_lossy(&out.stdout).trim() != self.want {
            return Err(gone(Snag::Broken("It does not say the right version.".into())));
        }
        fs::write(beside(&self.program, OLD), &self.before).map_err(|e| Snag::Write(e.to_string()))?;
        let _ = fs::set_permissions(beside(&self.program, OLD), fs::Permissions::from_mode(0o755));
        patiently(|| fs::rename(&coming, &self.program)).map_err(|e| gone(Snag::Write(e.to_string())))
    }
    fn start(&self) -> Result<(Child, u16), Snag> {
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|l| l.local_addr()).map_err(|e| Snag::Broken(e.to_string()))?.port();
        let gone = |s: Snag| if self.program.is_file() { s } else { Snag::Blocked };
        let child = when_free(|| Command::new(&self.program).args(["--port", &port.to_string()]).args(&self.args).env_remove(TOLD).stdin(Stdio::null()).spawn());
        Ok((child.map_err(|e| gone(Snag::Broken(format!("It does not start: {e}"))))?, port))
    }
    fn look_after(&self, child: &mut Child, port: u16, say: Say) -> Result<(), Snag> {
        let (from, mut answered, mut ended) = (Instant::now(), false, None);
        loop {
            let past = from.elapsed();
            say("watch", past.min(self.watch).as_secs() as usize, self.watch.as_secs() as usize, Some(child.id()));
            // opening it lets a scanner say what it thinks
            match fs::File::open(&self.program) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Snag::Blocked),
                _ => {}
            }
            match (&ended, child.try_wait()) {
                (None, Ok(Some(status))) if status.success() => return Ok(()), // the person closed it
                (None, Ok(Some(status))) => {
                    #[cfg(target_os = "macos")]
                    if status.signal() == Some(9) {
                        return Err(Snag::Blocked);
                    }
                    ended = Some((Instant::now(), status.to_string()));
                }
                // first the scanner ends it, some seconds later the file is gone
                (Some((when, status)), _) if when.elapsed() > Duration::from_secs(8) => return Err(Snag::Broken(format!("It ended by itself ({status})."))),
                _ => {}
            }
            if ended.is_none() {
                answered = answered || answers(port);
                if past >= self.watch && answered {
                    return Ok(());
                }
                if past >= ANSWER.max(self.watch) && !answered {
                    return Err(Snag::Broken("It started, but does not answer.".into()));
                }
            }
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    /// The version that worked is in its place again.
    pub fn go_back(&self) -> Res<()> {
        let _ = fs::remove_file(beside(&self.program, NEW));
        if fs::read(&self.program).is_ok_and(|b| b == self.before) {
            return Ok(());
        }
        let (coming, cannot) = (beside(&self.program, OLD), |e: std::io::Error| {
            Fail::Write(format!("Your version could not be put back: {e}. It is still in the same folder, with ~update in its name."))
        });
        patiently(|| fs::write(&coming, &self.before)).map_err(cannot)?;
        fs::set_permissions(&coming, fs::Permissions::from_mode(0o755)).map_err(cannot)?;
        patiently(|| fs::rename(&coming, &self.program)).map_err(cannot)
    }
}

/// Makes the helper, still from the running program: if that fails, nothing has happened yet.
pub fn prepare(program: &Path) -> Res<PathBuf> {
    let helper = beside(program, UPDATE);
    let cannot = |e: std::io::Error| {
        Fail::Write(format!(
            "Cannot write in {}: {e}. Nothing was changed. Move the program into a folder of your own, such as Documents, and start it there.",
            program.parent().unwrap_or(Path::new("")).display()
        ))
    };
    fs::copy(program, &helper).map_err(cannot)?;
    Ok(helper)
}
/// Starts the helper and ends this program. Comes back only if that did not work.
pub fn hand_over(helper: &Path, program: &Path, r: &Release, door: (&str, &str), args: &[String]) -> Fail {
    let told = json!({"program": program, "release": r.whole(), "host": door.0, "key": door.1, "args": args});
    let mut c = Command::new(helper);
    c.arg(COMMAND).env(TOLD, told.to_string()).stdin(Stdio::null());
    // it takes the place of this process: the terminal waits for it
    let failed = c.exec();
    let _ = fs::remove_file(helper);
    Fail::Write(format!("The update could not be started: {failed}. Nothing was changed."))
}

#[derive(Default)]
struct State {
    step: String,
    done: usize,
    of: usize,
    snag: Option<Snag>,
    stop: bool,
    finished: bool,
    /// The page knows that it is finished.
    seen: bool,
    choice: Option<&'static str>,
}
/// The helper.
pub fn help() -> Res<()> {
    let nothing = || Fail::Input("This command is only for updates from the window.".into());
    let told: Value = std::env::var(TOLD).ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or_else(nothing)?;
    let text = |k: &str| told[k].as_str().unwrap_or("").to_owned();
    let r = Release::again(&told["release"]).ok_or_else(nothing)?;
    let me = std::env::current_exe().map_err(|e| Fail::Fault(e.to_string()))?;
    let program = PathBuf::from(text("program"));
    if beside(&program, UPDATE) != me {
        return Err(nothing());
    }
    let args: Vec<String> = told["args"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(str::to_owned)).collect();
    let before = fs::read(&me).map_err(|e| Fail::Write(e.to_string()))?;
    let c = Change { program, before, want: r.name(), args: r.knows(&args), watch: WATCH };
    let state = Arc::new(Mutex::new(State { step: "close".into(), ..State::default() }));
    let door = Arc::new(Door::new(text("host"), text("key")));

    // the same address as before, as soon as the program has left it
    let listener = text("host").parse::<std::net::SocketAddr>().ok().and_then(|a| patiently(|| TcpListener::bind(a)).ok());
    let attended = listener.is_some();
    if let Some(l) = listener {
        let (door, state, version, page) = (door.clone(), state.clone(), r.name(), r.page().to_owned());
        std::thread::spawn(move || door.serve(l, move |url, _| call(url, &state, &version, &page)));
    }
    let say = |step: &str, done: usize, of: usize, _: Option<u32>| {
        let mut s = lock(&state);
        if s.step != step {
            println!(
                "{}",
                match step {
                    "get" => "Getting the new version",
                    "place" => "Putting it in place",
                    _ => "Starting it, and watching if the system lets it run",
                }
            );
        }
        (s.step, s.done, s.of) = (step.into(), done, of);
        !s.stop
    };
    println!("Changing to version {}. Please leave this window open.", c.want);
    loop {
        let snag = match c.forward(&|| update::download(&r, &|n, of, _| say("get", n, of, None)), &say) {
            Ok(child) => {
                println!("Version {} is running.", c.want);
                lock(&state).finished = true;
                leave(&state, child, &me);
                return Ok(());
            }
            Err(s) => s,
        };
        c.go_back()?;
        let (title, what, steps, _) = snag.words(&c.want);
        println!("\n{title}. {what} Your version is in its place again.\n{}", steps.join("\n"));
        let wait = attended && snag != Snag::Stopped;
        lock(&state).snag = Some(snag);
        let choice = loop {
            if !wait {
                break Some("keep");
            }
            if let Some(c) = lock(&state).choice.take() {
                break Some(c);
            }
            if door.quiet() > PATIENCE {
                break None;
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        match choice {
            Some("again") => *lock(&state) = State { step: "get".into(), ..State::default() },
            Some(_) => {
                let child = when_free(|| Command::new(&c.program).args(&args).env_remove(TOLD).stdin(Stdio::null()).spawn())
                    .map_err(|e| Fail::Write(format!("Please start the program yourself: {e}")))?;
                lock(&state).finished = true;
                leave(&state, child, &me);
                return Ok(());
            }
            None => return Ok(()),
        }
    }
}
/// The page gets the news, then the helper is no longer needed. It stays until the program ends, for the terminal waits for it.
fn leave(state: &Mutex<State>, mut child: Child, me: &Path) {
    let from = Instant::now();
    while !lock(state).seen && from.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = fs::remove_file(me);
    let _ = child.wait();
}
/// What the page can ask the helper.
fn call(url: &str, state: &Mutex<State>, version: &str, page: &str) -> Res<Value> {
    let mut s = lock(state);
    match url {
        // the page was loaded again
        "/api/begin" => return Ok(json!({"changing": version})),
        "/api/step" => {
            s.seen |= s.finished;
            return Ok(
                json!({"step": s.step, "done": s.done, "of": s.of, "finished": s.finished, "kept": s.snag.is_some(), "version": version, "page": page, "snag": s.snag.as_ref().map(|x| x.json(version))}),
            );
        }
        "/api/stop" if s.step != "watch" => s.stop = true,
        "/api/again" if s.snag.is_some() => s.choice = Some("again"),
        "/api/keep" if s.snag.is_some() => s.choice = Some("keep"),
        "/api/settings" if s.snag.is_some() => server::start("x-apple.systempreferences:com.apple.preference.security?Security"),
        _ => return input("The program is changing its version. Please wait."),
    }
    Ok(Value::Null)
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
    let t = inflate(b.get(o..).ok_or_else(broken)?, update::MOST as usize).map_err(|_| broken())?;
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
    let mut all = tar_gz(b)?;
    // everything may stand in one folder, as in 1.0.0
    let top = all.first().and_then(|f| f.0.split_once('/')).map(|p| format!("{}/", p.0));
    if let Some(top) = top.filter(|t| all.iter().all(|f| f.0.starts_with(&t[..]))) {
        all.iter_mut().for_each(|f| f.0 = f.0[top.len()..].into());
    }
    let (mut program, mut texts) = (vec![], vec![]);
    for (path, data) in all {
        match &path[..] {
            "MSSB + Sluggers DLC" | "sluggers-characters" => program.push(data),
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
/// The texts too, if those beside the program are the ones of this version. In other folders they are not wanted.
fn put_texts(program: &Path, texts: Files) {
    let folder = program.parent().unwrap_or(Path::new(""));
    if fs::read_to_string(folder.join("AGENTS.md")).is_ok_and(|t| t.replace('\r', "") == include_str!("../../AGENTS.md").replace('\r', "")) {
        let _ = fs::create_dir_all(folder.join("checksums"));
        for (path, data) in texts {
            let _ = fs::write(folder.join(path), data);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Small archives, as the program that makes our downloads writes them.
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
        for archive in [tarred(&SOME), tarred(&inside)] {
            let (program, texts) = unpack(&archive).unwrap();
            assert_eq!(program, SOME[1].1);
            assert_eq!(texts.iter().map(|t| &t.0[..]).collect::<Vec<_>>(), ["GUIDE.md", "checksums/mod.sha256"]);
            // a piece of it is refused, wherever it ends
            for n in (0..archive.len() - 30).step_by(7) {
                assert!(unpack(&archive[..n]).is_err(), "{n}");
            }
        }
        assert!(unpack(&tarred(&SOME[..1])).is_err(), "no program in it");
        assert!(unpack(&tarred(&[SOME[1], ("sluggers-characters", b"two")])).is_err(), "two programs");
    }
}
