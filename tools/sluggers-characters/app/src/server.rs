//! The window: a page in the browser, served by this program to this computer only.
#[cfg(unix)]
use crate::change;
use crate::dialog::{self, Answer, Ask};
use crate::fail::*;
use crate::{dolphin, edited, export, make, names, sluggers, update, workers};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const LIMIT: usize = 1 << 20;
const QUIET: Duration = Duration::from_secs(2 * 60 * 60);

fn asset(url: &str) -> Option<(&'static str, &'static [u8])> {
    Some(match url {
        "/" => ("text/html; charset=utf-8", include_bytes!("../ui/index.html")),
        "/app.js" => ("text/javascript", include_bytes!("../ui/app.js")),
        "/style.css" => ("text/css", include_bytes!("../ui/style.css")),
        "/Inter-Regular.ttf" => ("font/ttf", include_bytes!("../ui/Inter-Regular.ttf")),
        "/Inter-SemiBold.ttf" => ("font/ttf", include_bytes!("../ui/Inter-SemiBold.ttf")),
        "/Rajdhani-Bold.ttf" => ("font/ttf", crate::font::RAJDHANI),
        _ => return None,
    })
}

/// The work that is running, or the last one.
#[derive(Default)]
struct Job {
    running: bool,
    stop: bool,
    done: usize,
    of: usize,
    note: String,
    error: Option<String>,
    result: Option<Value>,
}
struct Server {
    door: Arc<Door>,
    job: Arc<Mutex<Job>>,
    /// Where this program is. After an update, the system may give another answer.
    #[cfg(unix)]
    program: Option<PathBuf>,
    /// The versions that GitHub has, as the window has seen them.
    versions: Mutex<Vec<update::Release>>,
    /// Look for a newer version at the start?
    updates: bool,
    show: bool,
    /// The system's own window for choosing files, not a list in the page.
    dialogs: bool,
}
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("").trim()
}

/// Opens the window and stays until nobody has used it for two hours. `show`: in the browser. `updates`: the window looks for a newer version.
pub fn open(port: u16, show: bool, updates: bool, dialogs: bool) -> Res<()> {
    let cannot = |e: std::io::Error| Fail::Write(format!("Cannot open the window: {e}"));
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(cannot)?;
    let host = listener.local_addr().map_err(cannot)?.to_string();
    let seed = std::collections::hash_map::RandomState::new();
    let key = (0..2).map(|i| format!("{:016x}", std::hash::BuildHasher::hash_one(&seed, (i, std::process::id())))).collect::<String>();
    let url = format!("http://{host}/#{key}");
    println!("MSSB + Sluggers DLC is open in your browser:\n  {url}\nLeave this window open while you use it. Close it when you are done.");
    if show {
        start(&url);
    }
    let program = std::env::current_exe().ok();
    if let Some(p) = &program {
        update::tidy(p);
    }
    let door = Arc::new(Door::new(host, key));
    let server = Arc::new(Server {
        door: door.clone(),
        job: Arc::default(),
        #[cfg(unix)]
        program,
        versions: Mutex::default(),
        updates,
        show,
        dialogs,
    });
    let watch = server.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(60));
            if watch.door.quiet() > QUIET && !lock(&watch.job).running {
                std::process::exit(0);
            }
        }
    });
    door.serve(listener, move |url, v| server.call(url, v));
    Ok(())
}
/// Hands an address or a folder to the system.
pub(crate) fn start(what: &str) {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        if what.starts_with("http") { ("rundll32", &["url.dll,FileProtocolHandler"]) } else { ("explorer", &[]) }
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let _ = Command::new(program).args(args).arg(what).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}
/// What stands between the page and the program: only the page that the program opened gets in.
pub(crate) struct Door {
    host: String,
    key: String,
    called: Mutex<Instant>,
}
impl Door {
    pub fn new(host: String, key: String) -> Door {
        Door { host, key, called: Mutex::new(Instant::now()) }
    }
    /// So long nobody has asked anything.
    pub fn quiet(&self) -> Duration {
        lock(&self.called).elapsed()
    }
    pub fn serve(self: &Arc<Self>, listener: TcpListener, call: impl Fn(&str, &Value) -> Res<Value> + Send + Sync + 'static) {
        let call = Arc::new(call);
        for stream in listener.incoming().flatten() {
            let (door, call) = (self.clone(), call.clone());
            std::thread::spawn(move || {
                let _ = door.answer(stream, &*call);
            });
        }
    }
    fn answer(&self, stream: TcpStream, call: &dyn Fn(&str, &Value) -> Res<Value>) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(20)))?;
        let mut from = BufReader::new(stream.try_clone()?).take(LIMIT as u64 + 65536);
        let mut line = String::new();
        from.read_line(&mut line)?;
        let mut words = line.split_whitespace();
        let (method, url) = (words.next().unwrap_or("").to_owned(), words.next().unwrap_or("").to_owned());
        let mut headers = HashMap::new();
        loop {
            let mut h = String::new();
            if from.read_line(&mut h)? == 0 || h.trim().is_empty() || headers.len() > 100 {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        let n = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
        if n > LIMIT {
            return reply(stream, "413 Content Too Large", "text/plain", b"Too large");
        }
        // read everything before any answer: otherwise the system may cut the connection before the answer has arrived
        let mut b = vec![0; n];
        from.read_exact(&mut b)?;
        // other websites cannot reach the program, even by pointing their own name at this computer
        let closed = b"Open the address that the program shows.";
        if headers.get("host") != Some(&self.host) {
            return reply(stream, "403 Forbidden", "text/plain", closed);
        }
        if method == "GET" {
            return match asset(&url) {
                Some((kind, b)) => reply(stream, "200 OK", kind, b),
                None => reply(stream, "404 Not Found", "text/plain", b"Not found"),
            };
        }
        if method != "POST" || headers.get("x-key") != Some(&self.key) {
            return reply(stream, "403 Forbidden", "text/plain", closed);
        }
        *lock(&self.called) = Instant::now();
        let (status, v) = match serde_json::from_slice(&b).map_err(|_| Fail::Input("The window sent an unreadable request.".into())).and_then(|v| call(&url, &v)) {
            Ok(v) => ("200 OK", v),
            Err(e) => ("400 Bad Request", json!({"error": e.to_string()})),
        };
        reply(stream, status, "application/json", v.to_string().as_bytes())
    }
}
fn reply(mut s: TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data:; frame-ancestors 'none'\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)
}

/// The system's own window for choosing. `null` = closed without a choice, `"list": true` = there is none, so the page shows its list.
fn choose(what: &str, from: &str) -> Res<Value> {
    const DISCS: (&str, &str) = ("Disc images", "*.iso;*.rvz;*.wbfs;*.ciso;*.gcm;*.gcz;*.wia");
    let (title, folder, kinds) = match what {
        "sluggers" => ("Mario Super Sluggers: choose your disc image", false, Some(DISCS)),
        "baseball" => ("Mario Superstar Baseball: choose your disc image", false, Some(DISCS)),
        "tool" if cfg!(windows) => ("Choose DolphinTool.exe. It is beside Dolphin.exe or Rio's program", false, Some(("DolphinTool", "DolphinTool.exe"))),
        "tool" if cfg!(target_os = "macos") => ("Choose the Dolphin app, version 2612 or newer", false, None),
        "tool" => ("Choose dolphin-tool", false, None),
        "exports" => ("Choose the folder for the Blender files", true, None),
        "mod" => ("Choose the folder for the mod", true, None),
        "edited" => ("Your edited sounds: choose the folder with the exported characters", true, None),
        _ => return input("Unknown request."),
    };
    // where the last choice is, or the next folder above it that exists
    let from = Path::new(from).ancestors().find(|p| p.is_dir() && !p.as_os_str().is_empty()).unwrap_or(Path::new(""));
    Ok(match dialog::choose(&Ask { title, folder, kinds, from })? {
        // the mod needs a folder of its own
        Answer::Chosen(p) if what == "mod" && !p.join(make::NOTE).is_file() && std::fs::read_dir(&p).is_ok_and(|mut d| d.next().is_some()) => json!({"path": p.join(MOD)}),
        Answer::Chosen(p) => json!({"path": p}),
        Answer::Nothing => json!({"path": null}),
        Answer::NoWindow => json!({"path": null, "list": true}),
    })
}
/// Folders, disc images, and programs called DolphinTool.
fn browse(path: &str) -> Res<Value> {
    let from = if path.is_empty() { std::env::home_dir().unwrap_or_else(|| "/".into()) } else { path.into() };
    let mut dir = from.canonicalize().map(make::plain).map_err(|_| Fail::Input("That folder does not exist.".into()))?;
    if !dir.is_dir() {
        dir = dir.parent().unwrap_or(Path::new("/")).into();
    }
    let list = std::fs::read_dir(&dir).map_err(|_| Fail::Input("That folder cannot be opened.".into()))?;
    let (mut folders, mut images, mut tools) = (vec![], vec![], vec![]);
    for e in list.flatten() {
        let (name, p) = (e.file_name().to_string_lossy().into_owned(), e.path());
        if name.starts_with('.') || name.starts_with('$') {
            continue;
        }
        // a Mac app is a folder too. Here it is chosen as a whole
        if p.is_dir() && !name.ends_with(".app") {
            folders.push(name);
        } else if p.extension().is_some_and(|x| ["iso", "gcm", "rvz", "wbfs", "ciso", "gcz", "wia"].iter().any(|k| x.eq_ignore_ascii_case(k))) {
            images.push(name);
        } else if dolphin::find(Some(&p)).is_ok() {
            tools.push(name);
        }
    }
    folders.sort_by_key(|n| n.to_lowercase());
    images.sort_by_key(|n| n.to_lowercase());
    tools.sort();
    let drives: Vec<String> = if cfg!(windows) { ('A'..='Z').map(|c| format!("{c}:\\")).filter(|d| Path::new(d).is_dir()).collect() } else { vec![] };
    Ok(json!({"path": dir, "parent": dir.parent(), "folders": folders, "images": images, "tools": tools, "drives": drives, "separator": std::path::MAIN_SEPARATOR.to_string()}))
}
/// Where the program puts its things unless somebody chooses another place.
const PLACE: &str = "MSSB + Sluggers DLC";
const EXPORTS: &str = "Blender files";
const MOD: &str = "Custom characters";
/// ... and up to version 1.0. What is in there stays: only the person knows what is still needed.
const PLACE_BEFORE: &str = "Sluggers Characters";
/// A mod and exported files that are still in the old place.
fn before(home: &Path) -> (Option<PathBuf>, Option<PathBuf>) {
    let old = home.join(PLACE_BEFORE);
    (Some(old.join(MOD)).filter(|m| m.join(make::NOTE).is_file()), Some(old.join(EXPORTS)).filter(|e| e.is_dir()))
}
/// What the window shows first.
fn begin() -> Value {
    let mods = make::names();
    let all: Vec<Value> = names::NAMES
        .iter()
        .map(|(n, name)| {
            let m = mods.iter().find(|m| m.1.replace('.', "") == *name);
            json!({"number": n, "name": m.map_or(*name, |m| &m.1), "mod": m.map(|m| m.0), "unused": name.starts_with("Unused")})
        })
        .collect();
    let home = std::env::home_dir().unwrap_or_default();
    let (old_mod, old_exports) = before(&home);
    let home = home.join(PLACE);
    json!({"version": env!("CARGO_PKG_VERSION"), "characters": all, "baseball": make::guess(), "exports": home.join(EXPORTS), "mod": home.join(MOD), "old_mod": old_mod, "old_exports": old_exports})
}
fn check(v: &Value) -> Value {
    const RIGHT: &str = "The right disc: USA. Everything used from it is unchanged.";
    let named = Some(text(v, "tool")).filter(|t| !t.is_empty()).map(Path::new);
    // an image that only Dolphin can open: which Dolphin will do it?
    let later = |path: &Path| match dolphin::find(named).and_then(|t| t.ok_or_else(|| dolphin::missing(path))) {
        Ok(t) => json!({"ok": true, "text": "Looks right. It is checked completely when you start.", "tool": t.to_string()}),
        Err(e) => json!({"ok": false, "text": e.to_string(), "tool": ""}),
    };
    let one = |path: &Path, r: Res<Value>| match r {
        Ok(c) if c["complete"] == false => later(path),
        // the models are fine, so the person may go on
        Ok(c) if c["sounds"] == false => json!({"ok": true, "sounds": false, "text": format!("Models complete, sounds missing. {}", sluggers::NO_SOUNDS)}),
        Ok(c) if c["sounds"] == true => json!({"ok": true, "text": format!("{RIGHT} Models complete, sounds complete.")}),
        Ok(_) => json!({"ok": true, "text": RIGHT}),
        Err(e) => json!({"ok": false, "text": e.to_string()}),
    };
    let mut out = json!({});
    if !text(v, "sluggers").is_empty() {
        out["sluggers"] = one(
            text(v, "sluggers").as_ref(),
            make::check_sluggers(text(v, "sluggers").as_ref())
                .and_then(|(ok, d)| if ok { Ok(d) } else { input("This is not the clean USA disc, or a changed copy. Needed: Mario Super Sluggers, USA (RMBE01).") }),
        );
    }
    if !text(v, "baseball").is_empty() {
        out["baseball"] = one(text(v, "baseball").as_ref(), make::check_baseball(text(v, "baseball").as_ref()));
    }
    out
}

impl Server {
    /// Slow work beside the page, which asks for progress with `/api/job`.
    fn work(&self, f: impl FnOnce(make::Say) -> Res<Value> + Send + 'static) -> Res<Value> {
        let mut j = lock(&self.job);
        if j.running {
            return input("Something is still running. Wait for it, or stop it first.");
        }
        *j = Job { running: true, of: 1, note: "Starting".into(), ..Job::default() };
        drop(j);
        let job = self.job.clone();
        std::thread::spawn(move || {
            let say = |done: usize, of: usize, note: &str| {
                let mut j = lock(&job);
                (j.done, j.of, j.note) = (done, of, note.into());
                !j.stop
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&say))).unwrap_or_else(|_| fault("an unexpected value"));
            let mut j = lock(&job);
            match r {
                Ok(v) => j.result = Some(v),
                Err(e) => j.error = Some(e.to_string()),
            }
            j.running = false;
        });
        Ok(Value::Null)
    }
    fn export(&self, v: &Value) -> Res<Value> {
        let mut who: Vec<usize> = vec![];
        for n in v["characters"].as_array().into_iter().flatten().filter_map(|x| x.as_u64()).map(|x| x as usize) {
            // nobody twice: two threads must not write the same files
            if names::NAMES.iter().any(|x| x.0 == n) && !who.contains(&n) {
                who.push(n);
            }
        }
        if who.is_empty() {
            return input("Choose at least one character.");
        }
        let (folder, out) = (PathBuf::from(text(v, "sluggers")), PathBuf::from(text(v, "out")));
        if out.as_os_str().is_empty() {
            return input("Choose where the files should go.");
        }
        let clips = if v["clips"] == false { vec![] } else { (6..15).collect() };
        // only the sounds, models with sounds, or models alone
        let only = v["only_sounds"] == true;
        let sounds = only || v["sounds"] != false;
        let tool = Some(text(v, "tool")).filter(|t| !t.is_empty()).map(PathBuf::from);
        self.work(move |say| {
            make::may_write(&out, &folder, false)?;
            let disc = make::Opener { out: &out, tool: tool.as_deref(), say }.sluggers(&folder)?;
            let archive = if sounds { Some(disc.archive()?) } else { None };
            let (mut done, mut count, mut kept) = (vec![], 0, vec![]);
            // the name is the first one that is not finished
            let go_on = |i: usize| if who.get(i).is_none_or(|n| say(i, who.len(), names::name(*n))) { Ok(()) } else { Err(Fail::Stopped) };
            let options = export::Options { clips, ..Default::default() };
            let one = |n: &usize| -> Res<Value> {
                match &archive {
                    Some(a) if only => {
                        let (list, stayed) = export::sounds(&disc, a, *n, &out)?;
                        Ok(json!({"sounds": list.as_array().map_or(0, Vec::len), "kept_sounds": stayed}))
                    }
                    a => export::write(&disc, a.as_ref(), *n, &out, &options),
                }
            };
            go_on(0)?;
            workers::in_order(workers::usual(), &who, one, |i, d| {
                count += d["sounds"].as_u64().unwrap_or(0);
                kept.extend(d["kept_sounds"].as_array().into_iter().flatten().filter_map(|f| Some(format!("{}: {}", names::name(who[i]), f.as_str()?))));
                done.push(d);
                go_on(i + 1)
            })?;
            let bad: Vec<&Value> = done.iter().filter(|d| d["faults"].as_array().is_some_and(|f| !f.is_empty())).collect();
            Ok(json!({"kind": "export", "folder": out, "count": done.len(), "sounds": count, "kept_sounds": kept, "faults": bad}))
        })
    }
    fn build(&self, v: &Value) -> Res<Value> {
        let mut o = make::Order::new(text(v, "baseball").into(), text(v, "sluggers").into(), text(v, "out").into());
        o.edited = edited::folder(Some(text(v, "edited_sounds")), true)?;
        o.tool = Some(text(v, "tool")).filter(|t| !t.is_empty()).map(PathBuf::from);
        if o.out.as_os_str().is_empty() {
            return input("Choose where the mod should go.");
        }
        self.work(move |say| {
            let mut r = make::build(&o, say)?;
            r["kind"] = "build".into();
            Ok(r)
        })
    }
    /// Lets the browser get another version, and ends this program. It stays where it is. Windows Defender takes a program without a
    /// signature for something bad if it fetches and replaces programs by itself, and then it takes the version that worked as well.
    #[cfg(not(unix))]
    fn update(&self, version: &str) -> Res<Value> {
        if lock(&self.job).running {
            return input("Something is still running. Wait for it, or stop it first.");
        }
        let Some(r) = lock(&self.versions).iter().find(|r| r.name() == version).cloned() else { return input("Look for the versions again, please.") };
        if self.show {
            start(r.url());
        }
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(1000));
            std::process::exit(0);
        });
        Ok(json!({"url": r.url(), "page": r.page()}))
    }
    /// Ends this program and lets the helper put another version in its place. Which file that is, the window does not say: it stands in the list.
    #[cfg(unix)]
    fn update(&self, version: &str) -> Res<Value> {
        if lock(&self.job).running {
            return input("Something is still running. Wait for it, or stop it first.");
        }
        let Some(r) = lock(&self.versions).iter().find(|r| r.name() == version).cloned() else { return input("Look for the versions again, please.") };
        let Some(program) = self.program.clone() else { return fault("the program does not know where it is") };
        let helper = change::prepare(&program)?;
        let args: Vec<String> = [(self.show, "--no-open"), (self.updates, "--no-updates"), (self.dialogs, "--own-list")].iter().filter(|a| !a.0).map(|a| a.1.into()).collect();
        let door = self.door.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            eprintln!("STOP: {}", change::hand_over(&helper, &program, &r, (&door.host, &door.key), &args));
        });
        Ok(Value::Null)
    }
    fn call(&self, url: &str, v: &Value) -> Res<Value> {
        Ok(match url {
            "/api/begin" => {
                let mut b = begin();
                b["updates"] = self.updates.into();
                // another version comes with the browser
                b["by_hand"] = cfg!(not(unix)).into();
                b
            }
            "/api/versions" => {
                let all = update::list()?;
                let answer = json!({"page": update::PAGE, "versions": all.iter().map(update::Release::json).collect::<Vec<_>>()});
                *lock(&self.versions) = all;
                answer
            }
            "/api/update" => self.update(text(v, "version"))?,
            // without a screen of its own, and for tests: the list in the page
            "/api/choose" if !self.dialogs => json!({"path": null, "list": true}),
            "/api/choose" => choose(text(v, "what"), text(v, "from"))?,
            "/api/browse" => browse(text(v, "path"))?,
            "/api/check" => check(v),
            "/api/export" => self.export(v)?,
            "/api/build" => self.build(v)?,
            "/api/verify" => make::verify(text(v, "folder").as_ref())?,
            "/api/remove" => make::remove(text(v, "folder").as_ref())?,
            "/api/job" => {
                let j = lock(&self.job);
                json!({"running": j.running, "done": j.done, "of": j.of, "note": j.note, "error": j.error, "result": j.result})
            }
            "/api/stop" => {
                lock(&self.job).stop = true;
                Value::Null
            }
            "/api/show" => {
                let p = Path::new(text(v, "folder"));
                if !p.is_dir() {
                    return input("That folder is gone.");
                }
                start(&p.to_string_lossy());
                Value::Null
            }
            "/api/quit" => {
                if lock(&self.job).running {
                    return input("Something is still running. Stop it first.");
                }
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(300));
                    std::process::exit(0);
                });
                Value::Null
            }
            _ => return input("Unknown request."),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_still_in_the_old_place() {
        let home = std::env::temp_dir().join(format!("sluggers-place-{}", std::process::id()));
        let (old_mod, old_exports) = (home.join(PLACE_BEFORE).join(MOD), home.join(PLACE_BEFORE).join(EXPORTS));
        std::fs::create_dir_all(&old_mod).unwrap();
        // a folder alone is no mod
        assert_eq!(before(&home), (None, None));
        std::fs::write(old_mod.join(make::NOTE), "{}").unwrap();
        assert_eq!(before(&home), (Some(old_mod), None));
        std::fs::create_dir_all(&old_exports).unwrap();
        assert_eq!(before(&home).1, Some(old_exports));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
