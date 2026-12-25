//! A small HTTP server for the editor window. It listens on this computer only.
use crate::{
    catalog::{PARKS, Park, park},
    copy,
    design::{Design, MAX_PICTURE, Project, clean, picture},
    export::{self, conflicts, save_pictures, write},
    game::{Game, Loaded, Version, about_original, file_name},
    live,
    parkfile::ParkFile,
    paths, preflight, release,
    scene::{Batch, Scene},
    wallcheck,
    walls::{self, Changes, Shape},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mssb_clone_core::{Error, Result, custom_textures::rgba_png};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

const LIMIT: usize = 8 * MAX_PICTURE;

macro_rules! assets {
    ($($url:literal => $kind:literal, $path:literal;)*) => {
        fn asset(url: &str) -> Option<(&'static str, &'static [u8])> {
            match url {
                $($url => Some(($kind, include_bytes!($path))),)*
                _ => None,
            }
        }
    };
}
assets! {
    "/" => "text/html; charset=utf-8", "../ui/index.html";
    "/app.mjs" => "text/javascript", "../ui/app.mjs";
    "/match.mjs" => "text/javascript", "../ui/match.mjs";
    "/layout.mjs" => "text/javascript", "../ui/layout.mjs";
    "/layout.css" => "text/css", "../ui/layout.css";
    "/walls.mjs" => "text/javascript", "../ui/walls.mjs";
    "/walls.css" => "text/css", "../ui/walls.css";
    "/view.mjs" => "text/javascript", "../ui/view.mjs";
    "/style.css" => "text/css", "../ui/style.css";
    "/three.module.js" => "text/javascript", "../../clonemaker/app/ui/vendor/three.module.js";
    "/three.core.js" => "text/javascript", "../../clonemaker/app/ui/vendor/three.core.js";
    "/fonts/Inter-Regular.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Inter-Regular.ttf";
    "/fonts/Inter-Medium.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Inter-Medium.ttf";
    "/fonts/Inter-SemiBold.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Inter-SemiBold.ttf";
    "/fonts/Rajdhani-Bold.ttf" => "font/ttf", "../../clonemaker/app/ui/fonts/Rajdhani-Bold.ttf";
}

fn sample(url: &str) -> Option<(&'static str, &'static [u8])> {
    let i = match url {
        "/samples/moonlight.json" => 0,
        "/samples/ivy.json" => 1,
        _ => return None,
    };
    Some(("application/json", crate::tools::SAMPLES[i].1.as_bytes()))
}

#[derive(Default)]
struct State {
    game: Option<Game>,
    parks: HashMap<&'static str, Arc<Loaded>>,
    /// Original stadium files, for the walls.
    files: HashMap<usize, Arc<Vec<u8>>>,
}

/// A private copy that is being made or compared, or the last one.
#[derive(Default)]
struct Job {
    running: bool,
    stop: bool,
    note: String,
    part: f64,
    error: Option<String>,
    done: Option<Value>,
}

/// One visit to the real game, running or finished.
#[derive(Default)]
struct Photos {
    running: bool,
    stop: bool,
    note: String,
    error: Option<String>,
    /// The original park and the design, when both were asked for.
    pictures: BTreeMap<&'static str, Vec<String>>,
}

/// The editor's server.
pub struct Server {
    listener: TcpListener,
    token: String,
    state: Mutex<State>,
    photos: Arc<Mutex<Photos>>,
    rio: Mutex<Option<PathBuf>>,
    job: Arc<Mutex<Job>>,
    /// Design files to show when the page opens.
    start: Mutex<Vec<String>>,
    /// Whether a page has called since the last look.
    seen: AtomicBool,
}

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

fn body<T: for<'a> Deserialize<'a>>(bytes: &[u8]) -> Result<T> {
    serde_json::from_slice(bytes)
        .map_err(|_| Error::new("The editor sent an unreadable request.".into()))
}

#[derive(Deserialize)]
struct PathInput {
    path: String,
}
#[derive(Deserialize)]
struct ParkInput {
    park: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseInput {
    team: String,
    project: Project,
    rules: release::Rules,
}
#[derive(Deserialize)]
struct RenderInput {
    park: String,
    surface: String,
    design: Design,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhotoInput {
    project: Project,
    rio: String,
    shots: Vec<live::Shot>,
    /// Also visit the original park, for comparison.
    original: bool,
    night: bool,
}
/// A wall as the window holds it: point number, height and move toward home.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WallInput {
    park: String,
    #[serde(default)]
    name: String,
    points: Vec<(usize, f64, f64)>,
}

impl WallInput {
    fn read(&self) -> Result<(&'static walls::Wall, Changes)> {
        let wall =
            walls::wall(&self.park).ok_or_else(|| Error::new("Choose one of the parks.".into()))?;
        let mut changes = Changes::new();
        for &(i, top, inward) in &self.points {
            let known = i < wall.points.len() && top.is_finite() && inward.is_finite();
            if !known || changes.insert(i, (top, inward)).is_some() {
                return err("The wall has an unknown point.");
            }
        }
        Ok((wall, changes))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CopyInput {
    wall: WallInput,
    folder: String,
    name: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompareInput {
    folder: String,
    check: String,
}
#[derive(Deserialize)]
struct ArtInput {
    park: String,
    surface: String,
    /// The finished picture of this design. Left out: the original.
    design: Option<Design>,
}
#[derive(Deserialize)]
struct SaveInput {
    project: Project,
    /// The design's finished pictures instead of the originals.
    #[serde(default)]
    mine: bool,
    folder: String,
    name: String,
}
#[derive(Deserialize)]
struct ProjectInput {
    project: Project,
    #[serde(default)]
    folder: String,
    #[serde(default)]
    name: String,
}

fn floats(values: impl Iterator<Item = f32>) -> String {
    STANDARD.encode(values.flat_map(f32::to_le_bytes).collect::<Vec<_>>())
}

/// `texture` numbers point into the version's own list of picture names.
fn version_json(v: &Version, textures: &mut serde_json::Map<String, Value>) -> Result<Value> {
    let used: BTreeSet<usize> = v
        .batches
        .iter()
        .flat_map(|b| &b.layers)
        .map(|l| l.texture)
        .collect();
    let mut names = HashMap::new();
    for i in used {
        let image = &v.scene.images[i];
        let name = image.name(&v.scene.data)?;
        if !textures.contains_key(&name) {
            let png = rgba_png(image.t.w, image.t.h, &image.rgba(&v.scene.data)?)?;
            textures.insert(name.clone(), STANDARD.encode(png).into());
        }
        names.insert(i, name);
    }
    let batch = |b: &Batch| {
        json!({
            "layers": b.layers.iter().map(|l| json!({
                "texture": names[&l.texture], "mode": l.mode, "combine": l.combine, "clamp": l.clamp,
            })).collect::<Vec<_>>(),
            "blend": b.blend, "sky": b.sky, "lit": b.lit, "over": b.over, "both": b.both, "hazy": b.hazy,
            "position": floats(b.position.iter().flatten().copied()),
            "colour": STANDARD.encode(b.colour.concat()),
            "uv": b.uv.iter().map(|u| floats(u.iter().flatten().copied())).collect::<Vec<_>>(),
        })
    };
    Ok(v.batches.iter().map(batch).collect())
}

fn scene_json(l: &Loaded) -> Result<Value> {
    let mut textures = serde_json::Map::new();
    let mut versions = vec![version_json(&l.day, &mut textures)?];
    if let Some(night) = &l.night {
        versions.push(version_json(night, &mut textures)?);
    }
    let surfaces = l
        .park
        .surfaces
        .iter()
        .map(|s| {
            let mut v = json!(s);
            let (w, h) = l.pixels(s, s.texture)?;
            v["pixels"] = json!([w, h]);
            v["original"] = json!(about_original(l.park, s));
            v["keys"] = json!(s.keys().collect::<Vec<_>>());
            Ok(v)
        })
        .collect::<Result<Vec<Value>>>()?;
    Ok(json!({
        "park": l.park.id, "name": l.park.name, "minigame": l.park.minigame, "surfaces": surfaces, "held": l.park.held,
        "edge": l.park.edge.map(|e| json!({
            "id": "edge", "key": e.strip.key, "twins": [], "blank": [], "from": [e.grass, e.dirt],
        })),
        "fog": l.park.fog, "views": views(l.park), "textures": textures, "versions": versions,
    }))
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Programs that look like Project Rio or Dolphin, by name only.
fn looks_like_rio(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    ["rio", "dolphin"].iter().any(|n| name.contains(n))
        && ![".ini", ".zip", ".dmg", ".txt", ".png", ".dll", ".desktop"]
            .iter()
            .any(|e| name.ends_with(e))
}

/// The camera spots, with a stand-in for the preview where the game uses its own camera.
fn views(park: &Park) -> Vec<Value> {
    live::views(park)
        .iter()
        .map(|v| {
            let mut j = json!(v);
            j["preview"] = json!(v.camera.unwrap_or(live::AT_BAT));
            j
        })
        .collect()
}

/// List folders, ISO files when choosing a game, and programs when choosing Rio.
fn browse(path: &str) -> Result<Value> {
    let start = if path.is_empty() {
        std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    } else {
        PathBuf::from(path)
    };
    let Ok(dir) = paths::real(&start) else {
        return err("That folder does not exist.");
    };
    let dir = if dir.is_dir() {
        dir
    } else {
        dir.parent().unwrap_or(Path::new("/")).to_path_buf()
    };
    let mut folders = Vec::new();
    let (mut games, mut programs) = (Vec::new(), Vec::new());
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return err("That folder cannot be opened.");
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let p = entry.path();
        if looks_like_rio(&name) && (p.is_file() || name.ends_with(".app")) {
            programs.push(name.clone());
        }
        if p.is_dir() {
            folders.push(name);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("iso")) {
            games.push(name);
        }
    }
    folders.sort_by_key(|n| n.to_lowercase());
    games.sort_by_key(|n| n.to_lowercase());
    Ok(json!({
        "path": dir, "parent": dir.parent(), "folders": folders, "games": games, "programs": programs,
        "extracted": dir.join("sys/main.dol").is_file(), "separator": std::path::MAIN_SEPARATOR,
    }))
}

impl Server {
    /// Bind a free port on the loopback address.
    pub fn bind(port: u16) -> Result<Self> {
        let seed = std::collections::hash_map::RandomState::new();
        let token = (0..2)
            .map(|i| {
                format!(
                    "{:016x}",
                    std::hash::BuildHasher::hash_one(&seed, (i, std::process::id()))
                )
            })
            .collect();
        Ok(Self {
            listener: TcpListener::bind((Ipv4Addr::LOCALHOST, port))?,
            token,
            state: Mutex::default(),
            photos: Arc::default(),
            rio: Mutex::default(),
            job: Arc::default(),
            start: Mutex::default(),
            seen: AtomicBool::new(true),
        })
    }

    /// Show a design when the page opens: pictures first, then a wall.
    pub fn show(&self, text: &str) -> Result<()> {
        if walls::parse(text.as_bytes()).is_err() {
            Project::parse(text)?;
        }
        lock(&self.start).push(text.into());
        Ok(())
    }

    /// Return when no page has called for two hours. Minutes are counted while the computer is awake, so a
    /// sleeping laptop does not lose its editor.
    pub fn wait_until_closed(&self) {
        let mut quiet = 0;
        while quiet < 120 {
            std::thread::sleep(Duration::from_secs(60));
            quiet += 1;
            if self.seen.swap(false, Ordering::Relaxed) {
                quiet = 0;
            }
        }
    }

    /// Address to open, including the key that lets this window talk to the editor.
    pub fn url(&self) -> Result<String> {
        Ok(format!(
            "http://{}/#{}",
            self.listener.local_addr()?,
            self.token
        ))
    }

    /// Open a game before the window loads.
    pub fn open(&self, path: &Path) -> Result<Value> {
        let game = Game::open(path)?;
        game.sharing()?;
        let mut state = lock(&self.state);
        *state = State {
            game: Some(game),
            ..State::default()
        };
        Ok(parks())
    }

    /// Remember which Project Rio to use for pictures from the game.
    pub fn use_rio(&self, path: &Path) {
        *lock(&self.rio) = Some(path.to_path_buf());
    }

    /// Visit the park in the background. The window asks for progress with `/api/photos`.
    fn photograph(&self, input: PhotoInput) -> Result<Value> {
        let park = input.project.park()?;
        if input.night && park.night.is_none() {
            return err("This park has no night version.");
        }
        let state = lock(&self.state);
        let Some(game) = &state.game else {
            return err("Choose your game first.");
        };
        let edited = export::build(game, &input.project)?;
        let disc = game.root().clone();
        drop(state);
        let job = |pack| live::Job {
            stadium: park.stadium,
            variant: input.night as usize,
            shots: input.shots.clone(),
            pack,
        };
        let mut visits = vec![("edited", job(edited))];
        if input.original {
            visits.insert(0, ("original", job(BTreeMap::new())));
        }
        let mut photos = lock(&self.photos);
        if photos.running {
            return err("The game is already open for another set of pictures.");
        }
        *photos = Photos {
            running: true,
            ..Photos::default()
        };
        drop(photos);
        let rio = PathBuf::from(input.rio);
        self.use_rio(&rio);
        let photos = self.photos.clone();
        std::thread::spawn(move || {
            let scratch = std::env::temp_dir();
            for (name, job) in visits {
                let result = live::photograph(&rio, &disc, &job, &scratch, &mut |note| {
                    let mut p = lock(&photos);
                    p.note = if name == "original" {
                        format!("Original park. {note}")
                    } else {
                        note.into()
                    };
                    !p.stop
                });
                let mut p = lock(&photos);
                match result {
                    Ok(done) => {
                        let done = done.iter().map(|png| STANDARD.encode(png)).collect();
                        p.pictures.insert(name, done);
                    }
                    Err(e) => {
                        p.error = Some(e.message);
                        break;
                    }
                }
            }
            lock(&photos).running = false;
        });
        Ok(Value::Null)
    }

    /// An original stadium file, by its place in the game's table.
    fn stadium(&self, slot: usize) -> Result<Arc<Vec<u8>>> {
        let mut state = lock(&self.state);
        if let Some(file) = state.files.get(&slot) {
            return Ok(file.clone());
        }
        let Some(game) = &state.game else {
            return err("Choose your game first.");
        };
        let file = Arc::new(game.stadium(slot)?);
        state.files.insert(slot, file.clone());
        Ok(file)
    }

    /// Everything the window needs to show a park's wall and its limits.
    fn wall(&self, id: &str) -> Result<Value> {
        let Some(wall) = walls::wall(id) else {
            return err("Choose one of the parks.");
        };
        let mut field = Vec::new();
        for t in ParkFile::read(&self.stadium(wall.slot)?)?
            .collision
            .triangles()
        {
            let low = t.iter().map(|v| v.at[1]).fold(f64::NEG_INFINITY, f64::max);
            if t.iter().all(|v| v.at[0].abs() < 95.0 && v.at[2] < 130.0) {
                let place = |v: f64| (v * 10.0).round() / 10.0;
                let spots: Vec<_> = t
                    .iter()
                    .flat_map(|v| [place(v.at[0]), place(v.at[2])])
                    .collect();
                field.push((-low, t[2].kind & 0x7f, spots));
            }
        }
        // The highest surfaces last, so they cover what is under them.
        field.sort_by(|a, b| a.0.total_cmp(&b.0));
        let iso = lock(&self.state)
            .game
            .as_ref()
            .is_some_and(|g| g.root().is_file());
        Ok(json!({
            "park": wall.slug, "editable": wall.editable, "why": wall.why, "notes": wall.notes, "points": wall.points,
            "sideways": wall.points.iter().map(walls::sideways).collect::<Vec<_>>(),
            "examples": wall.examples.iter().map(|(name, e)| json!({
                "name": name, "about": e.about, "points": e.points.iter().map(|r| (r.point, r.top, r.inward)).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "original": Shape::new(wall, &Changes::new()).corners(), "fixed": wall.fixed, "iso": iso, "night": wall.night.is_some(),
            "field": field.into_iter().map(|(_, kind, spots)| (kind, spots)).collect::<Vec<_>>(),
        }))
    }

    /// The changed wall: every problem, the full check, and the real new places of everything drawn that moved.
    fn shape(&self, input: &WallInput) -> Result<Value> {
        let (wall, changes) = input.read()?;
        let changes = walls::real(wall, &changes);
        let corners = Shape::new(wall, &changes).corners();
        let problems = walls::problems(wall, &changes);
        if changes.is_empty() || !wall.editable {
            return Ok(
                json!({"corners": corners, "problems": problems, "changed": false, "drawn": [], "night": []}),
            );
        }
        let (mut error, mut checks) = (None, 0);
        if problems.is_empty() {
            match wallcheck::build_files(|slot| Ok(self.stadium(slot)?.to_vec()), wall, &changes) {
                Ok(built) => {
                    checks = built.report["validation"]["checks"]
                        .as_array()
                        .map_or(0, Vec::len)
                }
                Err(e) => error = Some(e.message),
            }
        }
        // Shown even when it is refused, so the user sees what is wrong with it.
        let mut moved = [Vec::new(), Vec::new()];
        if let Some(p) = park(&wall.slug) {
            let loaded = self.park(p.id)?;
            for (variant, w) in wall.files().enumerate() {
                let version = loaded.version(variant)?;
                let Ok(file) = wallcheck::shaped(&version.scene.data, w, &changes) else {
                    continue;
                };
                let batches = Scene::new(file)?.batches()?;
                for (i, (new, old)) in batches.iter().zip(&version.batches).enumerate() {
                    if new.position != old.position {
                        moved[variant].push(json!({"batch": i, "position": floats(new.position.iter().flatten().copied())}));
                    }
                }
            }
        }
        let [drawn, night] = moved;
        Ok(json!({
            "corners": corners, "problems": problems, "error": error, "checks": checks, "changed": true, "drawn": drawn, "night": night,
        }))
    }

    /// Run slow work beside the window. `/api/job` tells how far it is.
    fn start(
        &self,
        work: impl FnOnce(&mut copy::Progress) -> Result<Value> + Send + 'static,
    ) -> Result<Value> {
        let mut job = lock(&self.job);
        if job.running {
            return err("The editor is still busy with another copy.");
        }
        *job = Job {
            running: true,
            ..Job::default()
        };
        drop(job);
        let job = self.job.clone();
        std::thread::spawn(move || {
            let result = work(&mut |note, part| {
                let mut j = lock(&job);
                (j.note, j.part) = (note.into(), part);
                if j.stop {
                    return err("Stopped. Nothing was kept.");
                }
                Ok(())
            });
            let mut j = lock(&job);
            match result {
                Ok(v) => j.done = Some(v),
                Err(e) => j.error = Some(e.message),
            }
            j.running = false;
        });
        Ok(Value::Null)
    }

    /// Make a private copy of the user's game with a changed wall.
    fn copy(&self, input: CopyInput) -> Result<Value> {
        let (wall, changes) = input.wall.read()?;
        export::folder_name(&input.name)?;
        let raw = walls::design(wall, &input.wall.name, &changes);
        walls::parse(raw.as_bytes())?;
        let source = match &lock(&self.state).game {
            Some(game) => game.root().clone(),
            None => return err("Choose your game first."),
        };
        if !source.is_file() {
            return err(
                "A private copy needs your game as one .iso file. You opened an extracted folder. Restart the editor and choose the .iso.",
            );
        }
        let Ok(parent) = paths::real(Path::new(&input.folder)) else {
            return err("Choose an existing folder for the copy.");
        };
        let folder = parent.join(&input.name);
        if std::fs::symlink_metadata(&folder).is_ok() {
            return err(format!(
                "\"{}\" already exists there. Choose a new name. Nothing was changed.",
                input.name
            ));
        }
        self.start(move |say| {
            let record = copy::make(&source, raw.as_bytes(), &folder, say)?;
            Ok(json!({"folder": folder, "game": folder.join(copy::COPY), "record": record}))
        })
    }

    /// Serve until the process ends.
    pub fn run(self: Arc<Self>) {
        for stream in self.listener.incoming().flatten() {
            let server = self.clone();
            std::thread::spawn(move || {
                let _ = server.answer(stream);
            });
        }
    }

    fn answer(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(Duration::from_secs(20)))?;
        let host = self.listener.local_addr()?.to_string();
        let mut input = BufReader::new(stream.try_clone()?).take(LIMIT as u64 + 65536);
        let mut line = String::new();
        input.read_line(&mut line)?;
        let mut words = line.split_whitespace();
        let (method, url) = (
            words.next().unwrap_or("").to_owned(),
            words.next().unwrap_or("").to_owned(),
        );
        let mut headers = HashMap::new();
        loop {
            let mut h = String::new();
            if input.read_line(&mut h)? == 0 || h.trim().is_empty() || headers.len() > 100 {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
            }
        }
        // Other websites cannot reach the editor, even by pointing their own name at this computer.
        if headers.get("host") != Some(&host) {
            return reply(
                stream,
                "403 Forbidden",
                "text/plain",
                b"Open the address shown by the editor.",
            );
        }
        if method == "GET" {
            return match sample(&url).or_else(|| asset(&url)) {
                Some((kind, bytes)) => reply(stream, "200 OK", kind, bytes),
                None => reply(stream, "404 Not Found", "text/plain", b"Not found"),
            };
        }
        if method != "POST" || headers.get("x-editor-key") != Some(&self.token) {
            return reply(
                stream,
                "403 Forbidden",
                "text/plain",
                b"Open the address shown by the editor.",
            );
        }
        let length = headers
            .get("content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        if length > LIMIT {
            return reply(stream, "413 Content Too Large", "text/plain", b"Too large");
        }
        let mut bytes = vec![0; length];
        input.read_exact(&mut bytes)?;
        let result = self.call(&url, &bytes);
        let (status, value) = match result {
            Ok(v) => ("200 OK", v),
            Err(e) => ("400 Bad Request", json!({"error": e.message})),
        };
        reply(
            stream,
            status,
            "application/json",
            value.to_string().as_bytes(),
        )
    }

    fn park(&self, id: &str) -> Result<Arc<Loaded>> {
        let Some(p) = park(id) else {
            return err("Choose one of the parks.");
        };
        let mut state = lock(&self.state);
        if let Some(l) = state.parks.get(p.id) {
            return Ok(l.clone());
        }
        let Some(game) = &state.game else {
            return err("Choose your game first.");
        };
        let loaded = Arc::new(game.park(p)?);
        state.parks.insert(p.id, loaded.clone());
        Ok(loaded)
    }

    fn call(&self, url: &str, bytes: &[u8]) -> Result<Value> {
        self.seen.store(true, Ordering::Relaxed);
        match url {
            "/api/here" => Ok(Value::Null),
            "/api/start" => Ok(json!(*lock(&self.start))),
            "/api/state" => {
                let state = lock(&self.state);
                Ok(if state.game.is_some() {
                    parks()
                } else {
                    Value::Null
                })
            }
            "/api/browse" => browse(&body::<PathInput>(bytes)?.path),
            "/api/open" => self.open(Path::new(&body::<PathInput>(bytes)?.path)),
            "/api/park" => scene_json(&*self.park(&body::<ParkInput>(bytes)?.park)?),
            "/api/picture" => {
                let png = clean(bytes)?;
                let (w, h, _) = picture(&png)?;
                Ok(json!({"image": STANDARD.encode(png), "width": w, "height": h}))
            }
            "/api/render" => {
                let r: RenderInput = body(bytes)?;
                let l = self.park(&r.park)?;
                let Some(s) = l.park.surface(&r.surface) else {
                    return err("Choose a surface.");
                };
                r.design.check(s)?;
                let png = l.finished(s, &r.design, s.texture, s.size)?.png()?;
                Ok(json!({"png": STANDARD.encode(png), "untouched": l.untouched(s, &r.design)?}))
            }
            "/api/art" => {
                let r: ArtInput = body(bytes)?;
                let l = self.park(&r.park)?;
                let Some(s) = l.park.surface(&r.surface) else {
                    return err("Choose a surface.");
                };
                let d = r.design.as_ref();
                d.map_or(Ok(()), |d| d.check(s))?;
                Ok(
                    json!({"png": STANDARD.encode(l.to_edit(s, d)?.png()?), "name": file_name(s, d)}),
                )
            }
            "/api/save-pictures" => {
                let r: SaveInput = body(bytes)?;
                let l = self.park(r.project.park()?.id)?;
                let state = lock(&self.state);
                let Some(game) = &state.game else {
                    return err("Choose your game first.");
                };
                let all: Vec<_> = l.park.surfaces.iter().collect();
                let mine = r.mine.then_some(&r.project);
                let done = save_pictures(game, &l, &all, mine, Path::new(&r.folder), &r.name)?;
                Ok(json!(done))
            }
            "/api/edge" => {
                let project = body::<ProjectInput>(bytes)?.project;
                let l = self.park(&project.park)?;
                let png =
                    export::edge(&l, &project)?.map(|(_, mut p)| STANDARD.encode(p.swap_remove(0)));
                Ok(json!({"png": png}))
            }
            "/api/project" => {
                let text = std::str::from_utf8(bytes).unwrap_or("");
                Ok(json!(Project::parse(text)?))
            }
            "/api/save" => Ok(json!({"text": body::<ProjectInput>(bytes)?.project.json()?})),
            "/api/release" => {
                let input: ReleaseInput = body(bytes)?;
                let text = release::create(input.team, input.project, input.rules)?;
                Ok(json!({"sha256":release::digest(&text),"text":text}))
            }
            "/api/inspect" => {
                let text = std::str::from_utf8(bytes)
                    .map_err(|_| Error::new("Choose a UTF-8 release file.".into()))?;
                let release = release::parse(text)?;
                Ok(json!({"release":release,"sha256":release::digest(text)}))
            }
            "/api/prepare" | "/api/verify" => {
                let request = body::<preflight::Request>(bytes)?;
                let state = lock(&self.state);
                let Some(game) = &state.game else {
                    return err("Choose your game first.");
                };
                Ok(json!(preflight::check(
                    game,
                    request,
                    url == "/api/prepare"
                )?))
            }
            "/api/conflicts" => {
                let r: ProjectInput = body(bytes)?;
                Ok(json!(conflicts(&r.project, Path::new(&r.folder))?))
            }
            "/api/photograph" => self.photograph(body(bytes)?),
            "/api/photos" => {
                let p = lock(&self.photos);
                Ok(json!({
                    "running": p.running, "note": p.note, "error": p.error,
                    "pictures": if p.running { json!({}) } else { json!(p.pictures) },
                    "rio": *lock(&self.rio),
                }))
            }
            "/api/walls" => self.wall(&body::<ParkInput>(bytes)?.park),
            "/api/shape" => self.shape(&body(bytes)?),
            "/api/wall-open" => {
                let (wall, name, changes) = walls::parse(bytes)?;
                let points: Vec<_> = changes
                    .iter()
                    .map(|(i, (top, inward))| (i, top, inward))
                    .collect();
                Ok(json!({"park": wall.slug, "name": name, "points": points}))
            }
            "/api/wall-save" => {
                let input: WallInput = body(bytes)?;
                let (wall, changes) = input.read()?;
                let text = walls::design(wall, &input.name, &changes);
                walls::parse(text.as_bytes())?;
                Ok(json!({"text": text}))
            }
            "/api/space" => {
                let folder = body::<PathInput>(bytes)?.path;
                Ok(json!({"free": copy::free_space(Path::new(&folder))?, "needed": copy::NEEDED}))
            }
            "/api/copy" => self.copy(body(bytes)?),
            "/api/compare" => {
                let input: CompareInput = body(bytes)?;
                self.start(move |say| {
                    copy::compare_text(Path::new(&input.folder), input.check.as_bytes(), say)
                })
            }
            "/api/job" => {
                let j = lock(&self.job);
                Ok(
                    json!({"running": j.running, "note": j.note, "part": j.part, "error": j.error, "done": j.done}),
                )
            }
            "/api/job-stop" => {
                lock(&self.job).stop = true;
                Ok(Value::Null)
            }
            "/api/stop" => {
                lock(&self.photos).stop = true;
                Ok(Value::Null)
            }
            "/api/export" => {
                let r: ProjectInput = body(bytes)?;
                let state = lock(&self.state);
                let Some(game) = &state.game else {
                    return err("Choose your game first.");
                };
                let done = write(game, &r.project, Path::new(&r.folder), &r.name)?;
                Ok(json!(done))
            }
            _ => err("Unknown request."),
        }
    }
}

fn parks() -> Value {
    let row = |p: &Park| json!({"id": p.id, "name": p.name, "surfaces": p.surfaces.len()});
    json!(PARKS.iter().map(row).collect::<Vec<_>>())
}

fn reply(mut s: TcpStream, status: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        s,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'self'; img-src 'self' data: blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'\r\n\r\n",
        body.len()
    )?;
    s.write_all(body)?;
    s.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(address: &str, request: &str) -> String {
        let mut s = TcpStream::connect(address).unwrap();
        s.write_all(request.as_bytes()).unwrap();
        let mut out = Vec::new();
        s.read_to_end(&mut out).unwrap();
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn only_the_editor_window_can_talk_to_it() {
        let server = Arc::new(Server::bind(0).unwrap());
        let url = server.url().unwrap();
        let (address, key) = url
            .strip_prefix("http://")
            .unwrap()
            .split_once("/#")
            .unwrap();
        let running = server.clone();
        std::thread::spawn(move || running.run());
        let post = |host: &str, key: &str, path: &str, body: &str| {
            ask(
                address,
                &format!(
                    "POST {path} HTTP/1.1\r\nHost: {host}\r\nX-Editor-Key: {key}\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                ),
            )
        };
        assert!(post(address, key, "/api/state", "").starts_with("HTTP/1.1 200"));
        for denied in [
            post("evil.example", key, "/api/state", ""),
            post(address, "", "/api/browse", "{\"path\":\"\"}"),
            post(address, "wrong", "/api/export", "{}"),
            ask(address, "GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n"),
        ] {
            assert!(denied.starts_with("HTTP/1.1 403"), "{denied}");
        }
        let page = ask(
            address,
            &format!("GET / HTTP/1.1\r\nHost: {address}\r\n\r\n"),
        );
        assert!(page.contains("Park Editor") && !page.contains(key));
        let large = format!(
            "POST /api/state HTTP/1.1\r\nHost: {address}\r\nX-Editor-Key: {key}\r\nContent-Length: 999999999\r\n\r\n"
        );
        assert!(ask(address, &large).starts_with("HTTP/1.1 413"));
        assert!(
            post(address, key, "/api/park", "{\"park\":\"mario-stadium\"}")
                .contains("Choose your game first")
        );
    }

    /// Windows answers with `\\?\\` paths. Nobody should see one, and what is shown must open again.
    #[test]
    fn the_folder_list_shows_paths_people_can_use() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path().join("Ébène games");
        std::fs::create_dir_all(folder.join("inside")).unwrap();
        std::fs::write(folder.join("a game.iso"), b"").unwrap();
        for ask in [folder.clone(), folder.join("a game.iso")] {
            let answer = browse(ask.to_str().unwrap()).unwrap();
            for key in ["path", "parent"] {
                assert!(!answer[key].as_str().unwrap().contains(r"\\?\"), "{answer}");
            }
            assert_eq!(
                (&answer["games"][0], &answer["folders"][0]),
                (&json!("a game.iso"), &json!("inside"))
            );
            assert_eq!(browse(answer["path"].as_str().unwrap()).unwrap(), answer);
        }
        assert!(
            !browse("").unwrap()["path"]
                .as_str()
                .unwrap()
                .contains(r"\\?\")
        );
        assert!(browse("no such folder").is_err());
    }

    #[test]
    fn wall_requests_without_a_game() {
        let server = Server::bind(0).unwrap();
        let call = |url: &str, body: &str| server.call(url, body.as_bytes());
        let text = walls::design(
            walls::wall("yoshi-park").unwrap(),
            "Porch",
            &[(4, (8.0, 5.0))].into(),
        );
        let opened = call("/api/wall-open", &text).unwrap();
        assert_eq!(
            opened,
            json!({"park": "yoshi-park", "name": "Porch", "points": [[4, 8.0, 5.0]]})
        );
        assert_eq!(
            call("/api/wall-save", &opened.to_string()).unwrap()["text"],
            text
        );
        let refused = |url: &str, body: Value| call(url, &body.to_string()).unwrap_err().message;
        for points in [json!([[99, 5, 0]]), json!([[1, 5, 0], [1, 5, 0]])] {
            assert!(
                refused(
                    "/api/shape",
                    json!({"park": "yoshi-park", "points": points})
                )
                .contains("unknown point")
            );
        }
        assert!(
            refused(
                "/api/shape",
                json!({"park": "yoshi-park", "points": [[1, 5, 0]]})
            )
            .contains("Choose your game first")
        );
        assert!(refused("/api/walls", json!({"park": "moon"})).contains("Choose one of the parks"));
        let wall = json!({"park": "yoshi-park", "name": "Porch", "points": [[4, 8, 5]]});
        assert!(
            refused(
                "/api/copy",
                json!({"wall": wall, "folder": "", "name": "x/y"})
            )
            .contains("Name the folder")
        );
        assert!(
            refused(
                "/api/copy",
                json!({"wall": wall, "folder": "", "name": "x"})
            )
            .contains("Choose your game first")
        );
        assert!(
            call(
                "/api/space",
                &json!({"path": std::env::temp_dir()}).to_string()
            )
            .unwrap()["free"]
                .as_u64()
                .unwrap()
                > 0
        );
        // A failed comparison ends the job and leaves its reason.
        call(
            "/api/compare",
            &json!({"folder": "no such folder", "check": "{}"}).to_string(),
        )
        .unwrap();
        let job = loop {
            let job = call("/api/job", "").unwrap();
            if job["running"] == false {
                break job;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(
            job["error"].as_str().unwrap().contains("could not be read"),
            "{job}"
        );
    }
}
