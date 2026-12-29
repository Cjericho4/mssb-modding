//! One list of tools for programs and agents. `mcp.rs` and `mssb-park-editor call` both use it, so they always agree.
use crate::{
    catalog::{PARKS, Park},
    design::Project,
    draw::{Cache, Pixels},
    export::folder_name,
    game::{Game, Loaded},
    paths,
    scene::{Batch, Scene},
    tools,
    walls::{self, Changes, Wall},
};
use mssb_clone_core::{Error, Result};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

pub(crate) fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// Told how far a long job is. An error from it stops the job.
pub type Say<'a> = &'a mut dyn FnMut(&str, f64) -> Result<()>;

/// What a tool gives back.
pub struct Reply {
    /// Short facts, the same for every way of calling.
    pub data: Value,
    /// Pictures to look at.
    pub pictures: Vec<Pixels>,
}

impl From<Value> for Reply {
    fn from(data: Value) -> Self {
        Self {
            data,
            pictures: Vec::new(),
        }
    }
}

/// How careful a client should be with a tool.
#[derive(Clone, Copy)]
pub enum Effect {
    /// Changes nothing.
    Reads,
    /// Changes the design in the work folder, and can be changed back.
    Edits,
    /// Adds new files to the work folder and replaces none.
    Adds,
    /// Also starts another program on the person's computer.
    Starts,
}

/// One thing an agent can do.
pub struct Tool {
    /// Name used in calls.
    pub name: &'static str,
    /// Name for people.
    pub title: &'static str,
    /// What it does and when to use it.
    pub about: &'static str,
    /// What it touches.
    pub effect: Effect,
    /// Whether the clean game is needed.
    pub game: bool,
    pub(crate) input: fn() -> Value,
    pub(crate) run: fn(&Desk, &Value, Say) -> Result<Reply>,
}

impl Tool {
    /// JSON Schema of the input.
    pub fn schema(&self) -> Value {
        let mut s = (self.input)();
        s["type"] = "object".into();
        s["additionalProperties"] = false.into();
        s
    }

    /// The tool as MCP lists it.
    pub fn listing(&self) -> Value {
        let (reads, repeats, outside) = match self.effect {
            Effect::Reads => (true, true, false),
            Effect::Edits => (false, true, false),
            Effect::Adds => (false, false, false),
            Effect::Starts => (false, false, true),
        };
        json!({
            "name": self.name, "title": self.title, "description": self.about, "inputSchema": self.schema(),
            "annotations": {
                "title": self.title, "readOnlyHint": reads, "destructiveHint": false, "idempotentHint": repeats, "openWorldHint": outside,
            },
        })
    }
}

/// Every tool, in the order an agent needs them.
pub fn tools() -> &'static [Tool] {
    tools::ALL
}

/// Find a tool.
pub fn tool(name: &str) -> Option<&'static Tool> {
    tools().iter().find(|t| t.name == name)
}

/// Check an input against the part of JSON Schema that the tools use, and say in words what is wrong.
pub fn problem(schema: &Value, v: &Value, at: &str) -> Option<String> {
    let kind = schema["type"].as_str().unwrap_or("object");
    let whole = |v: &Value| {
        v.as_f64()
            .is_some_and(|f| f.fract() == 0.0 && f.abs() < 1e9)
    };
    let fits = match kind {
        "object" => v.is_object(),
        "array" => v.is_array(),
        "string" => v.is_string(),
        "boolean" => v.is_boolean(),
        "integer" => whole(v),
        _ => v.is_number(),
    };
    let place = if at.is_empty() { "The input" } else { at };
    if !fits {
        let article = if "aio".contains(&kind[..1]) {
            "an"
        } else {
            "a"
        };
        return Some(format!("{place} must be {article} {kind}."));
    }
    if let Some(all) = schema["enum"].as_array()
        && !all.contains(v)
    {
        let all: Vec<_> = all.iter().filter_map(Value::as_str).collect();
        return Some(format!("{place} must be one of: {}.", all.join(", ")));
    }
    if let Some(n) = v.as_f64() {
        let (low, high) = (schema["minimum"].as_f64(), schema["maximum"].as_f64());
        if low.is_some_and(|l| n < l) || high.is_some_and(|h| n > h) {
            let bound = |b: Option<f64>| b.map_or("any".into(), |b| b.to_string());
            return Some(format!(
                "{place} must be from {} to {}.",
                bound(low),
                bound(high)
            ));
        }
    }
    if let Some(s) = v.as_str() {
        let long = schema["maxLength"].as_u64().unwrap_or(4096) as usize;
        if s.is_empty() || s.chars().count() > long {
            return Some(format!("{place} must have 1 to {long} characters."));
        }
    }
    if let Some(a) = v.as_array() {
        let (low, high) = (
            schema["minItems"].as_u64().unwrap_or(0) as usize,
            schema["maxItems"].as_u64().unwrap_or(100) as usize,
        );
        if a.len() < low || a.len() > high {
            return Some(if low == high {
                format!("{place} must have {low} entries.")
            } else {
                format!("{place} must have {low} to {high} entries.")
            });
        }
        return a
            .iter()
            .enumerate()
            .find_map(|(i, v)| problem(&schema["items"], v, &format!("{at}[{i}]")));
    }
    let object = v.as_object()?;
    let known = schema["properties"].as_object();
    let names = || {
        known.map_or(String::new(), |k| {
            k.keys().map(String::as_str).collect::<Vec<_>>().join(", ")
        })
    };
    for need in schema["required"].as_array().into_iter().flatten() {
        if let Some(need) = need.as_str().filter(|n| !object.contains_key(*n)) {
            return Some(format!("{place} needs \"{need}\"."));
        }
    }
    object.iter().find_map(|(k, v)| {
        let inner = if at.is_empty() {
            k.clone()
        } else {
            format!("{at}.{k}")
        };
        match known.and_then(|p| p.get(k)) {
            Some(s) => problem(s, v, &inner),
            None if known.is_none_or(|k| k.is_empty()) => {
                Some(format!("Unknown field \"{inner}\". This takes no input."))
            }
            None => Some(format!("Unknown field \"{inner}\". Use: {}.", names())),
        }
    })
}

/// Run a tool. A wrong input and a refusal both come back as an error with the next step in it.
pub fn call(desk: &Desk, tool: &Tool, input: &Value, say: Say) -> Result<Reply> {
    if let Some(p) = problem(&tool.schema(), input, "") {
        return err(format!("{p} Nothing was changed."));
    }
    (tool.run)(desk, input, say)
}

/// A design as it is kept in the work folder.
pub struct Kept {
    /// The pictures.
    pub project: Project,
    /// The changed wall, if there is one.
    pub changes: Changes,
}

impl Kept {
    /// The design's park.
    pub fn park(&self) -> Result<&'static Park> {
        self.project.park()
    }
    /// The park's wall.
    pub fn wall(&self) -> Result<&'static Wall> {
        walls::wall(&self.project.park).ok_or_else(|| Error::new("Unknown park.".into()))
    }
}

type Shaped = (String, Arc<Vec<Batch>>);

/// The clean game, opened once.
pub struct Opened {
    /// The game.
    pub game: Game,
    parks: Mutex<HashMap<&'static str, Arc<Loaded>>>,
    /// The last changed wall by day and at night, with what it was made from.
    shaped: Mutex<HashMap<bool, Shaped>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Opened {
    /// A checked park.
    pub fn park(&self, p: &'static Park) -> Result<Arc<Loaded>> {
        let mut parks = lock(&self.parks);
        if let Some(l) = parks.get(p.id) {
            return Ok(l.clone());
        }
        let loaded = Arc::new(self.game.park(p)?);
        parks.insert(p.id, loaded.clone());
        Ok(loaded)
    }

    /// Everything drawn in a park with a changed wall, from the real changed file.
    pub fn shaped(
        &self,
        l: &Loaded,
        wall: &Wall,
        changes: &Changes,
        night: bool,
    ) -> Result<Arc<Vec<Batch>>> {
        let id = format!("{} {changes:?}", wall.slug);
        if let Some((old, b)) = lock(&self.shaped).get(&night)
            && *old == id
        {
            return Ok(b.clone());
        }
        let Some(wall) = wall.files().nth(night as usize) else {
            return err("This park has no night version.");
        };
        let stock = &l.version(night as usize)?.scene.data;
        let file = crate::wallcheck::shaped(stock, wall, changes)?;
        let batches = Arc::new(Scene::new(file)?.batches()?);
        lock(&self.shaped).insert(night, (id, batches.clone()));
        Ok(batches)
    }
}

/// Where the tools work: one game that is only read, and one folder for everything that is written.
pub struct Desk {
    game: Option<PathBuf>,
    rio: Option<PathBuf>,
    work: PathBuf,
    /// Save pictures as files, for callers that cannot receive them.
    save: bool,
    opened: Mutex<Option<Arc<Opened>>>,
    pub(crate) cache: Cache,
}

/// Folder for designs when none is named: in the person's own folder, never wherever the program was started.
pub fn default_work() -> Result<PathBuf> {
    match std::env::home_dir().filter(|h| h.is_dir()) {
        Some(home) => Ok(home.join("MSSB Park Editor")),
        None => err("Your own folder was not found. Name a work folder with --work."),
    }
}

fn is_link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

const PICTURES: &str = ".park.json";
const WALL: &str = ".park-walls.json";
/// Largest design file: a full park of large pictures.
const LARGEST: u64 = 256 << 20;

/// Read a file up to a size, never more.
pub(crate) fn read_file(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut out)?;
    if out.len() as u64 > limit {
        return err(format!("{} is too large.", path.display()));
    }
    Ok(out)
}

impl Desk {
    /// `work` may be new, in an existing folder. `save` keeps every picture as a file.
    pub fn new(
        game: Option<PathBuf>,
        rio: Option<PathBuf>,
        work: &Path,
        save: bool,
    ) -> Result<Self> {
        let work = paths::full(work)?;
        if is_link(&work) {
            return err("The work folder is a link. Name the real folder with --work.");
        }
        if work.exists() && !work.is_dir() {
            return err("The work folder is a file. Name a folder with --work.");
        }
        // The folder itself is made when the first file is saved, so only looking leaves nothing behind.
        let work = match (work.parent().map(paths::real), work.file_name()) {
            _ if work.is_dir() => paths::real(&work)?,
            (Some(Ok(parent)), Some(name)) if parent.is_dir() => parent.join(name),
            _ => {
                return err(format!(
                    "The work folder {} cannot be made. Its parent folder must exist.",
                    work.display()
                ));
            }
        };
        let game = game.map(|g| paths::full(&g)).transpose()?;
        if let Some(root) = game.as_ref().and_then(|g| paths::real(g).ok())
            && root.is_dir()
            && work.starts_with(&root)
        {
            return err("The work folder is inside your game. Name another folder with --work.");
        }
        Ok(Self {
            game,
            rio,
            work,
            save,
            opened: Mutex::default(),
            cache: Cache::default(),
        })
    }

    /// The folder everything is written to.
    pub fn work(&self) -> &Path {
        &self.work
    }

    pub(crate) fn rio(&self) -> Result<&Path> {
        self.rio.as_deref().ok_or_else(|| {
            Error::new("No Project Rio was named. Start this program with --rio and the path of Project Rio 2.3.0, or use look, which needs no emulator.".into())
        })
    }

    pub(crate) fn game_path(&self) -> Result<&Path> {
        self.game.as_deref().ok_or_else(|| {
            Error::new("This tool needs the person's clean USA game. Start this program with --game and the path of the ISO.".into())
        })
    }

    pub(crate) fn has_game(&self) -> bool {
        self.game.is_some()
    }

    /// The game, checked and opened the first time it is needed.
    pub(crate) fn open(&self) -> Result<Arc<Opened>> {
        let path = self.game_path()?;
        let mut opened = lock(&self.opened);
        if let Some(o) = &*opened {
            return Ok(o.clone());
        }
        let game = Game::open(path)?;
        game.sharing()?;
        let new = Arc::new(Opened {
            game,
            parks: Mutex::default(),
            shaped: Mutex::default(),
        });
        *opened = Some(new.clone());
        Ok(new)
    }

    /// Make the work folder when the first file needs it.
    fn begin(&self) -> Result<()> {
        if !self.work.is_dir() {
            // Another call may make it at the same moment.
            let _ = fs::create_dir(&self.work);
        }
        if is_link(&self.work) || !self.work.is_dir() {
            return err(format!(
                "The work folder {} could not be made.",
                self.work.display()
            ));
        }
        Ok(())
    }

    /// A folder inside the work folder, made when it is new.
    pub(crate) fn folder(&self, name: &str) -> Result<PathBuf> {
        self.begin()?;
        let path = self.work.join(name);
        if fs::symlink_metadata(&path).is_err() {
            // Another call may make it at the same moment.
            let _ = fs::create_dir(&path);
        }
        if is_link(&path) || !path.is_dir() {
            return err(format!(
                "{} is a link or a file. Move it away, then try again.",
                path.display()
            ));
        }
        Ok(path)
    }

    fn files(&self, name: &str) -> Result<[PathBuf; 2]> {
        folder_name(name).map_err(|_| {
            Error::new(
                "A design's name has up to 60 letters, numbers, spaces, dashes or underscores."
                    .into(),
            )
        })?;
        let both = [PICTURES, WALL].map(|end| self.work.join(format!("{name}{end}")));
        if both.iter().any(|p| is_link(p)) {
            return err("The design's file is a link. Links are never followed.");
        }
        Ok(both)
    }

    /// Paths of a design's two files. The second exists only with a changed wall.
    pub(crate) fn paths(&self, name: &str) -> Result<(PathBuf, Option<PathBuf>)> {
        let [pictures, wall] = self.files(name)?;
        let wall = wall.is_file().then_some(wall);
        Ok((pictures, wall))
    }

    /// Names of the designs in the work folder.
    pub(crate) fn names(&self) -> Result<Vec<String>> {
        if !self.work.exists() {
            return Ok(Vec::new());
        }
        let mut names: Vec<String> = fs::read_dir(&self.work)?
            .flatten()
            .filter_map(|e| {
                e.file_name()
                    .to_str()?
                    .strip_suffix(PICTURES)
                    .map(Into::into)
            })
            .filter(|n: &String| folder_name(n).is_ok())
            .collect();
        names.sort_by_key(|n| n.to_lowercase());
        Ok(names)
    }

    /// Open a design.
    pub(crate) fn design(&self, name: &str) -> Result<Kept> {
        let [pictures, wall] = self.files(name)?;
        if !pictures.is_file() {
            let names = self.names()?;
            return err(if names.is_empty() {
                format!("There is no design called \"{name}\" yet. Make it with start_design.")
            } else {
                format!(
                    "There is no design called \"{name}\". Make it with start_design, or use one of these: {}.",
                    names.join(", ")
                )
            });
        }
        let text = String::from_utf8(read_file(&pictures, LARGEST)?)
            .map_err(|_| Error::new("The design file is damaged.".into()))?;
        let project = Project::parse(&text)?;
        let mut changes = Changes::new();
        if wall.is_file() {
            let (park, _, found) = walls::parse(&read_file(&wall, walls::MAX_BYTES as u64)?)?;
            if park.slug != project.park {
                return err(
                    "The design's wall file belongs to another park. Move it out of the work folder.",
                );
            }
            changes = walls::real(park, &found);
        }
        Ok(Kept { project, changes })
    }

    /// One change at a time, also between programs that share the folder.
    pub(crate) fn hold(&self) -> Result<fs::File> {
        self.begin()?;
        let path = self.work.join(".lock");
        if is_link(&path) {
            return err("The work folder's .lock is a link. Remove it, then try again.");
        }
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        file.lock()?;
        Ok(file)
    }

    /// Save a design. A half-written file is never left behind. `new` refuses a name that is taken.
    pub(crate) fn keep(&self, name: &str, kept: &Kept, new: bool) -> Result<()> {
        let [pictures, wall] = self.files(name)?;
        if new && (pictures.exists() || wall.exists()) {
            return err(format!(
                "There is already a design called \"{name}\". Continue it with show_design, or choose another name. Nothing was changed."
            ));
        }
        let place = |text: &str, path: &Path| -> Result<()> {
            let mut t = tempfile::Builder::new()
                .prefix(".saving-")
                .tempfile_in(&self.work)?;
            t.write_all(text.as_bytes())?;
            t.as_file().sync_all()?;
            t.persist(path).map_err(|e| Error::from(e.error))?;
            Ok(())
        };
        if !kept.changes.is_empty() {
            let text = walls::design(kept.wall()?, name, &kept.changes);
            walls::parse(text.as_bytes())?;
            place(&text, &wall)?;
        }
        place(&kept.project.json()?, &pictures)?;
        if kept.changes.is_empty() && wall.is_file() {
            fs::remove_file(&wall)?;
        }
        Ok(())
    }

    /// Describe pictures for the reply, and save them for callers that cannot receive them, or `always`.
    pub(crate) fn show(
        &self,
        subject: &str,
        pictures: &[(String, Pixels)],
        always: bool,
    ) -> Result<Value> {
        let mut rows = Vec::new();
        for (view, p) in pictures {
            let mut row = json!({"view": view, "width": p.w, "height": p.h});
            if self.save || always {
                row["file"] = json!(self.picture(&format!("{subject} {view}"), &p.png()?)?);
            }
            rows.push(row);
        }
        Ok(rows.into())
    }

    /// Save a picture under the next free number.
    fn picture(&self, name: &str, png: &[u8]) -> Result<PathBuf> {
        let folder = self.folder("pictures")?;
        let plain: String = name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || " -_".contains(c) {
                    c
                } else {
                    ' '
                }
            })
            .collect();
        for n in 1..100_000 {
            let path = folder.join(format!("{} {n}.png", plain.trim()));
            match fs::File::create_new(&path) {
                Ok(mut f) => {
                    f.write_all(png)?;
                    return Ok(path);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
        err("The pictures folder is full. Move old pictures away.")
    }
}

/// Every park's short name.
pub(crate) fn park_ids() -> Vec<&'static str> {
    PARKS.iter().map(|p| p.id).collect()
}

/// JSON that is short and still easy to read: one line for each field, and for each entry of a list.
pub fn print(v: &Value) -> String {
    let row = |k: &str, v: &Value| {
        let head = if k.is_empty() {
            String::new()
        } else {
            format!("{}: ", json!(k))
        };
        match v.as_array().filter(|a| a.iter().any(Value::is_object)) {
            Some(a) => {
                let rows: Vec<_> = a.iter().map(|v| format!("    {v}")).collect();
                format!("  {head}[\n{}\n  ]", rows.join(",\n"))
            }
            None => format!("  {head}{v}"),
        }
    };
    let (open, rows, close) = match v {
        Value::Object(o) if !o.is_empty() => (
            "{",
            o.iter().map(|(k, v)| row(k, v)).collect::<Vec<_>>(),
            "}",
        ),
        Value::Array(a) if !a.is_empty() => ("[", a.iter().map(|v| row("", v)).collect(), "]"),
        _ => return v.to_string(),
    };
    format!("{open}\n{}\n{close}", rows.join(",\n"))
}

/// The list of tools for `AGENTS.md`, written from the registry.
pub fn reference() -> String {
    let mut out = String::new();
    for t in tools() {
        let effect = match t.effect {
            Effect::Reads => "Changes nothing.",
            Effect::Edits => "Changes the design.",
            Effect::Adds => "Adds new files.",
            Effect::Starts => "Opens another program.",
        };
        let game = if t.game { " Needs `--game`." } else { "" };
        out += &format!("### {}\n\n{} {effect}{game}\n\n", t.name, t.about);
        let schema = t.schema();
        let need = |k: &str| {
            schema["required"]
                .as_array()
                .is_some_and(|r| r.iter().any(|v| v == k))
        };
        let mut lines = |prefix: &str, properties: &Value, need: &dyn Fn(&str) -> bool| {
            for (k, v) in properties.as_object().into_iter().flatten() {
                let kind = v["type"].as_str().unwrap_or_default();
                let mut facts = vec![kind.to_owned()];
                if need(k) {
                    facts.push("required".into());
                }
                if let (Some(a), Some(b)) = (v["minimum"].as_f64(), v["maximum"].as_f64()) {
                    facts.push(format!("{a} to {b}"));
                }
                let about = v["description"].as_str().unwrap_or_default();
                let choice: Vec<_> = v["enum"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let choice = if choice.is_empty() {
                    String::new()
                } else {
                    format!(" One of: {}.", choice.join(", "))
                };
                out += &format!("- `{prefix}{k}` ({}): {about}{choice}\n", facts.join(", "));
            }
        };
        lines("", &schema["properties"], &need);
        for (k, v) in schema["properties"].as_object().into_iter().flatten() {
            let inner = &v["items"];
            if inner["type"] == "object" {
                let need = |k: &str| {
                    inner["required"]
                        .as_array()
                        .is_some_and(|r| r.iter().any(|v| v == k))
                };
                lines(&format!("{k}[]."), &inner["properties"], &need);
            }
        }
        if out.ends_with(")\n") || !out.ends_with("\n\n") {
            out.push('\n');
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod guide {
    /// `UPDATE_GUIDE=1 cargo test the_guide` writes the list again after a tool has changed.
    #[test]
    fn the_guide_lists_every_tool_as_it_is() {
        let text = include_str!("../AGENTS.md").replace("\r\n", "\n");
        let (start, end) = (
            "<!-- tools: written by the program, see the end of this file -->\n\n",
            "\n\n<!-- end of tools -->",
        );
        let (before, rest) = text.split_once(start).expect("the start mark");
        let (old, after) = rest.split_once(end).expect("the end mark");
        let new = super::reference();
        if std::env::var_os("UPDATE_GUIDE").is_some() {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/AGENTS.md");
            std::fs::write(path, format!("{before}{start}{new}{end}{after}")).unwrap();
        } else {
            assert!(
                old == new,
                "AGENTS.md differs from the tools. Run: UPDATE_GUIDE=1 cargo test the_guide"
            );
        }
        assert!(text.matches("<!-- code -->").count() == 1);
        for t in super::tools() {
            assert!(
                text.contains(&format!("### {}\n", t.name))
                    || std::env::var_os("UPDATE_GUIDE").is_some()
            );
        }
    }
}
