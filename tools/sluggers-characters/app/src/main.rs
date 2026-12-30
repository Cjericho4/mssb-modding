//! Command line, and the window if nothing else is asked for.
#![forbid(unsafe_code)]
/// The Linux program is linked with musl, so that it starts everywhere. In musl's own allocator all threads wait for one lock.
#[cfg(target_env = "musl")]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

use serde_json::{Value, json};
use sluggers::fail::*;
use sluggers::image::{self, Kind};
use sluggers::{dolphin, edited, export, make, names, picks, sluggers as wii, stadium, workers};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HELP: &str = "MSSB + Sluggers DLC

Takes characters out of your own Mario Super Sluggers disc (Wii, USA), as files for Blender with their sounds,
and adds 17 of them to your own Mario Superstar Baseball (GameCube, USA) for Project Rio, with a stadium if you like.
Both discs are only read. The program never uses the internet.

  sluggers-characters                       open the window

  check   DISC [DISC]                       are these the right, unchanged discs?
  list    [SLUGGERS]                        all characters
  stadiums                                  all stadiums for \"build --stadiums\"
  export  SLUGGERS WHO [WHO ...]            files for Blender. WHO = number, name or \"all\"
             --out FOLDER                   default: sluggers_characters
             --clips all|none|bat,run,...   field, bat, run, pitch, catch, mvp, menu, file13, file14
             --bat left|right  --glove left|right  --fps 30
             --no-sounds                    leave out the sounds. Without this they come along as .wav files
             --jobs N                       characters at a time. Less memory with fewer
  sounds  SLUGGERS WHO [WHO ...]            only the sounds, as .wav files to hear or edit. Same places and names as with \"export\"
             --out FOLDER                   default: sluggers_characters
             --jobs N                       characters at a time
  build   MSSB SLUGGERS                     make the mod for Project Rio. The order of the discs does not matter
             --out FOLDER                   default: custom_characters
             --characters all|none|NAME,NAME   default: all 17. \"none\" only with a stadium or \"--picks sluggers\"
             --stadiums all|NAME,NAME       put these stadiums on extra pages of Select Ball Park. Their music comes along.
                                            The game's own stadiums stay. This changes the match code
             --stadium NAME                 instead of that: this one stadium takes the place of Mario Stadium in the day
             --no-nights                    leave out the nights of the stadiums on pages, and with them L in that menu, which changes
                                            between day and night. This changes the match code
             --no-hazards                   leave out what gets in the way of the ball in some stadiums on pages. This changes the match code
             --no-music                     the stadiums keep the music of Mario Stadium. This changes the match code
             --picks mixed|superstar|sluggers   who can be picked on the team screen, by both teams together. This changes the match code
                                            superstar: one colour of each character. sluggers: every colour once
                                            mixed (default): every colour once for the new characters, one colour for the others
             --one-yoshi                    with --picks superstar: the coloured Yoshis are colours of the game's own Yoshi, so only one
                                            of them all can be picked. This changes the match code
             --stock-hitboxes               leave out the new hitboxes. This changes the match code
             --no-sounds                    leave out their voices: they speak like the characters whose places they take.
                                            This changes the match code
             --edited-sounds FOLDER         take the sounds that you changed in this folder of \"export\" or \"sounds\".
                                            This changes the match code
             --numbers FILE                 your own character numbers instead of the built-in ones
             --jobs N                       characters at a time
  verify  FILE.glb | MODFOLDER ...          does it hold together? For a mod: its match code
  remove  MODFOLDER                         back to normal: deletes what \"build\" made, nothing else
  numbers FILE                              write the built-in character numbers into a file, to change them
  agent-guide                               instructions for an AI agent

MSSB, SLUGGERS = your disc images (.iso, .rvz and the others that Dolphin reads). SLUGGERS can also be the folder of the unpacked disc.
A Wii disc is locked. Only your own Dolphin can open it: its DolphinTool copies the image to .rvz inside the --out folder, 1.6 GB for a
short time. The program finds the tool itself, or: --dolphin-tool PATH with \"check\", \"export\", \"sounds\" and \"build\". An .rvz with Zstandard needs no tool.
--json with any command: one JSON object instead of text.
Exit codes: 0 done, 1 finished but something does not match, 2 wrong command line, 3 a disc, folder or name is not right,
4 cannot write, 5 a fault in this program.

What comes out contains Nintendo's work. It is for your own use: do not share or upload it.
";

/// The help of one command and what is true for all of them. Everything if there is no such command.
fn help(command: &str) -> String {
    let lines: Vec<&str> = HELP.lines().collect();
    let begins = |l: &str| l.starts_with("  ") && !l.starts_with("   ");
    let Some(a) = lines.iter().position(|l| begins(l) && l.split_whitespace().next() == Some(command)) else { return HELP.into() };
    let b = (a + 1..lines.len()).find(|i| begins(lines[*i]) || lines[*i].is_empty()).unwrap_or(lines.len());
    let rest = lines.iter().position(|l| l.starts_with("MSSB, SLUGGERS")).unwrap_or(lines.len());
    format!("{}\n\n{}\n", lines[a..b].join("\n"), lines[rest..].join("\n"))
}

/// Words and options of the command line.
struct Line {
    words: Vec<String>,
    options: Vec<(String, String)>,
    json: bool,
}
fn count(n: usize) -> String {
    if n == 0 {
        "no new characters".into()
    } else if n == 1 {
        "1 character".into()
    } else {
        format!("{n} characters")
    }
}
fn parse(args: &[String], known: &[&str], flags: &[&str]) -> Result<Line, String> {
    let mut l = Line { words: vec![], options: vec![], json: false };
    let mut rest = args.iter();
    while let Some(a) = rest.next() {
        if a == "--json" {
            l.json = true;
        } else if flags.contains(&&a[..]) {
            l.options.push((a.clone(), String::new()));
        } else if known.contains(&&a[..]) {
            l.options.push((a.clone(), rest.next().ok_or(format!("{a} needs a value"))?.clone()));
        } else if let Some((k, v)) = a.split_once('=').filter(|x| known.contains(&x.0)) {
            l.options.push((k.into(), v.into()));
        } else if a.starts_with("--") {
            return Err(format!("{a} is not known here"));
        } else {
            l.words.push(a.clone());
        }
    }
    Ok(l)
}
impl Line {
    fn get(&self, k: &str) -> Option<&str> {
        self.options.iter().rev().find(|o| o.0 == k).map(|o| &o.1[..])
    }
    fn say(&self, text: impl std::fmt::Display) {
        if !self.json {
            println!("{text}");
        }
    }
}
/// Progress as lines of text. Opening an image reports many times a second: one line for every tenth is enough.
#[derive(Default)]
struct Steps(std::sync::Mutex<(String, usize)>);
impl Steps {
    fn say(&self, l: &Line, n: usize, of: usize, text: &str) -> bool {
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let tenth = n * 10 / of.max(1);
        if last.0 != text || last.1 != tenth {
            l.say(if of <= 100 { format!("{n:3} of {of}  {text}") } else { format!("{:3} %   {text}", tenth * 10) });
        }
        *last = (text.into(), tenth);
        true
    }
}
const KEEP: &str = "It contains Nintendo's work and is for you alone: do not share or upload it.";

/// An image that only Dolphin can open: with which tool? Without one it cannot be used, however right it looks.
fn later(l: &Line, game: &str, v: &mut Value) -> Res<bool> {
    let tool = dolphin::find(l.get("--dolphin-tool").map(Path::new))?.map(|t| t.to_string());
    l.say(match &tool {
        Some(t) => format!("{game:<26} looks right. It is checked completely when it is used, with DolphinTool: {t}"),
        None => format!("{game:<26} looks right, but it cannot be opened yet: DolphinTool is missing"),
    });
    let found = tool.is_some();
    v["dolphin_tool"] = tool.into();
    v["ok"] = found.into();
    Ok(found)
}
fn check(l: &Line) -> Res<(i32, Value)> {
    let (mut ok, mut locked, mut out) = (true, None, json!({}));
    for d in &l.words {
        let p = Path::new(d);
        let wii = if p.is_file() {
            !matches!(image::kind(p)?, Kind::GameCube(_) | Kind::Rvz { wii: false, .. })
        } else {
            ![".iso", ".gcm", ".rvz"].iter().any(|e| d.to_lowercase().ends_with(e))
        };
        if !wii {
            let mut v = make::check_baseball(p)?;
            if v["complete"] == false {
                if !later(l, "Mario Superstar Baseball", &mut v)? {
                    locked = Some(p);
                }
            } else {
                l.say("Mario Superstar Baseball   OK, clean USA disc (GYQE01)");
            }
            out["baseball"] = v;
        } else {
            let (good, mut v) = make::check_sluggers(p)?;
            if v["complete"] == false {
                if !later(l, "Mario Super Sluggers", &mut v)? {
                    locked = Some(p);
                }
                out["sluggers"] = v;
                continue;
            }
            for f in v["files"].as_array().unwrap() {
                l.say(format!(
                    "{:<10} {}",
                    f["name"].as_str().unwrap(),
                    if f["known"] == true { "OK, the known file".into() } else { format!("NOT the known file: {}", f["problem"].as_str().unwrap()) }
                ));
            }
            if v["sounds"] == false {
                l.say(format!("NOTE: {}", wii::NO_SOUNDS));
            }
            l.say(if good && v["sounds"] == false {
                "Mario Super Sluggers       models complete, SOUNDS MISSING. Clean USA disc (RMBE01)"
            } else if good {
                "Mario Super Sluggers       OK, clean USA disc (RMBE01): models complete, sounds complete"
            } else {
                "Another version of Mario Super Sluggers, a changed copy, or a disc that was not unpacked completely."
            });
            ok &= good;
            out["sluggers"] = v;
        }
    }
    out["ok"] = (ok && locked.is_none()).into();
    if let Some(p) = locked {
        let why = dolphin::missing(p).to_string();
        if !l.json {
            eprintln!("STOP: {why}");
        }
        out["error"] = why.into();
        return Ok((3, out));
    }
    Ok((if ok { 0 } else { 1 }, out))
}
fn list(l: &Line) -> Res<(i32, Value)> {
    let disc = l.words.first().map(|d| wii::Disc::open(d.as_ref())).transpose()?;
    let mods = make::names();
    let mut rows = vec![];
    for (n, name) in names::NAMES {
        let key = mods.iter().find(|m| m.1.replace('.', "") == name).map(|m| m.0);
        let mut row = json!({"number": n, "name": name, "for_the_mod": key});
        let mut more = String::new();
        if let Some(c) = names::colour_of(n) {
            row["colour_of"] = names::name(c).into();
            more = format!("  colour of {}", names::name(c));
        }
        if let Some(d) = &disc {
            let m = d.model(n, 0)?;
            row["joints"] = m.bones.len().into();
            row["pictures"] = m.textures.len().into();
        }
        l.say(format!("{n:3}  {name:<18}{:<22}{more}", key.map_or(String::new(), |k| format!("mod: {k}"))));
        rows.push(row);
    }
    Ok((0, json!({"ok": true, "characters": rows})))
}
fn stadiums(l: &Line) -> Res<(i32, Value)> {
    stadium::ALL.iter().for_each(|s| l.say(format!("{:<20} {}", s.id, s.name)));
    Ok((0, json!({"ok": true, "stadiums": stadium::ALL.iter().map(|s| json!({"id": s.id, "name": s.name})).collect::<Vec<_>>()})))
}
/// How many characters at a time.
fn jobs(l: &Line) -> Res<usize> {
    let n = l.get("--jobs").map_or(Some(workers::usual()), |v| v.parse().ok()).filter(|n| *n > 0);
    n.ok_or_else(|| Fail::Input("--jobs must be a whole number above 0.".into()))
}
fn side(l: &Line, k: &str) -> Res<Option<bool>> {
    match l.get(k) {
        None => Ok(None),
        Some("left") => Ok(Some(true)),
        Some("right") => Ok(Some(false)),
        Some(_) => input(format!("{k} must be left or right.")),
    }
}
/// The characters after the disc: numbers, names or "all".
fn who(l: &Line) -> Res<Vec<usize>> {
    let all = l.words[1..].iter().any(|w| w.eq_ignore_ascii_case("all"));
    let mut who = vec![];
    for w in &l.words[1..] {
        if all {
            who = names::NAMES.iter().map(|n| n.0).collect();
        } else {
            let n = names::find(w).map_err(Fail::Input)?;
            if !who.contains(&n) {
                who.push(n);
            }
        }
    }
    Ok(who)
}
/// One line about sounds that were not written, because somebody has changed the files.
fn kept(l: &Line, names: &Value) {
    let names: Vec<&str> = names.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if !names.is_empty() {
        l.say(format!("   NOTE: you changed {}. Your files stay as they are. For the original sounds, move them away and export again.", names.join(", ")));
    }
}
fn sounds(l: &Line) -> Res<(i32, Value)> {
    let (folder, who, jobs) = (Path::new(&l.words[0]), who(l)?, jobs(l)?);
    let out = PathBuf::from(l.get("--out").unwrap_or("sluggers_characters"));
    make::may_write(&out, folder, false)?;
    let tool = l.get("--dolphin-tool").map(PathBuf::from);
    let steps = Steps::default();
    let disc = make::Opener { out: &out, tool: tool.as_deref(), say: &|n, of, text| steps.say(l, n, of, text) }.sluggers(folder)?;
    let archive = disc.archive()?;
    let mut done = vec![];
    let one = |n: &usize| export::sounds(&disc, &archive, *n, &out);
    workers::in_order(jobs, &who, one, |i, (list, stayed)| {
        let n = who[i];
        let to = out.join(export::key(n)).join("sounds");
        l.say(format!("{:<18} {} sounds -> {}", names::name(n), list.as_array().map_or(0, Vec::len), to.display()));
        let v = json!({"number": n, "name": names::name(n), "folder": out.join(export::key(n)), "sounds": list, "kept_sounds": stayed});
        kept(l, &v["kept_sounds"]);
        done.push(v);
        Ok(())
    })?;
    l.say(KEEP);
    Ok((0, json!({"ok": true, "exported": done})))
}
fn export_(l: &Line) -> Res<(i32, Value)> {
    let (folder, who, jobs) = (Path::new(&l.words[0]), who(l)?, jobs(l)?);
    let clips = match l.get("--clips").unwrap_or("all") {
        "all" => (6..15).collect(),
        "none" => vec![],
        text => {
            let one = |t: &str| {
                names::CLIP_FILES
                    .iter()
                    .find(|f| f.1 == t.trim())
                    .map(|f| f.0)
                    .ok_or_else(|| Fail::Input(format!("--clips: there is no group \"{t}\". Groups: {}", names::CLIP_FILES.map(|f| f.1).join(", "))))
            };
            text.split(',').map(one).collect::<Res<_>>()?
        }
    };
    let fps =
        l.get("--fps").map_or(Some(30.0), |v| v.parse().ok()).filter(|f| *f > 0.0 && *f <= 240.0).ok_or_else(|| Fail::Input("--fps must be a number from 1 to 240.".into()))?;
    let o = export::Options { clips, fps, bat: side(l, "--bat")?, glove: side(l, "--glove")? };
    let out = PathBuf::from(l.get("--out").unwrap_or("sluggers_characters"));
    make::may_write(&out, folder, false)?;
    let tool = l.get("--dolphin-tool").map(PathBuf::from);
    let steps = Steps::default();
    let say = |n: usize, of: usize, text: &str| steps.say(l, n, of, text);
    let disc = make::Opener { out: &out, tool: tool.as_deref(), say: &say }.sluggers(folder)?;
    let (mut done, mut bad) = (vec![], false);
    let sounds = if l.get("--no-sounds").is_some() { None } else { Some(disc.archive()?) };
    let one = |n: &usize| export::write(&disc, sounds.as_ref(), *n, &out, &o);
    workers::in_order(jobs, &who, one, |i, v| {
        l.say(format!(
            "{:<18} {} joints, {} triangles, {} pictures, {} clips, {} sounds, height {} -> {}",
            names::name(who[i]),
            v["joints"],
            v["triangles"],
            v["pictures"],
            v["clips"],
            v["sounds"],
            v["height"],
            v["folder"].as_str().unwrap()
        ));
        kept(l, &v["kept_sounds"]);
        for f in v["faults"].as_array().unwrap() {
            bad = true;
            l.say(format!("   WRONG: {}", f.as_str().unwrap()));
        }
        done.push(v);
        Ok(())
    })?;
    l.say(KEEP);
    Ok((i32::from(bad), json!({"ok": !bad, "exported": done})))
}
/// What makes the match codes of two mods different, besides the characters.
fn kind(v: &Value) -> String {
    let parks: Vec<&str> = v["stadiums"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let music = if v["stadium_music"] == true { "with" } else { "without" };
    let park = match (v["stadium"].as_str(), &parks[..]) {
        (Some(s), _) => format!("{s} for Mario Stadium, {music} its music"),
        (None, []) => String::new(),
        (None, [s]) => format!("{s} on a page of its own, {music} its music"),
        (None, _) => format!("{} new stadiums, {music} their music: {}", parks.len(), parks.join(", ")),
    };
    let picks = v["picks"].as_str().filter(|p| *p != "mixed").map_or(String::new(), |p| {
        format!("picks as in {}{}", if p == "sluggers" { "Super Sluggers" } else { "Superstar Baseball" }, if v["one_yoshi"] == true { " with one Yoshi" } else { "" })
    });
    let rest = [park, picks].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", ");
    if v["characters"].as_array().is_none_or(Vec::is_empty) {
        return rest;
    }
    let (h, s) = (if v["new_hitboxes"] == true { "new" } else { "stock" }, if v["own_voices"] == true { "their own" } else { "the old" });
    format!("{h} hitboxes, {s} voices{}{rest}", if rest.is_empty() { "" } else { ", " })
}
/// The voices that the person changed, one line per voice family.
fn changed(l: &Line, v: &Value) {
    let lines: Vec<&str> = v["edited_sounds"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    lines.iter().for_each(|c| l.say(format!("Changed by you: {c}")));
    if !lines.is_empty() {
        l.say("Everybody who plays with you online needs the same edited files.");
    }
}
fn build(l: &Line) -> Res<(i32, Value)> {
    let (baseball, sluggers) = make::in_order(l.words[0].as_ref(), l.words[1].as_ref());
    let o = make::Order {
        baseball,
        sluggers,
        characters: make::pick(l.get("--characters").unwrap_or("all"))?,
        stadiums: match (l.get("--stadium"), l.get("--stadiums").map(stadium::pick).transpose()?) {
            (Some(_), Some(_)) => return input("Use either --stadiums, for pages of their own, or --stadium, for the place of Mario Stadium."),
            (Some(s), None) => make::Stadiums::Instead(stadium::find(s)?),
            (None, Some(l)) if !l.is_empty() => make::Stadiums::Pages(l),
            _ => make::Stadiums::None,
        },
        nights: l.get("--no-nights").is_none(),
        hazards: l.get("--no-hazards").is_none(),
        music: l.get("--no-music").is_none(),
        picks: picks::Rule::find(l.get("--picks").unwrap_or("mixed"))?,
        one_yoshi: l.get("--one-yoshi").is_some(),
        hitboxes: l.get("--stock-hitboxes").is_none(),
        sounds: l.get("--no-sounds").is_none(),
        edited: edited::folder(l.get("--edited-sounds"), l.get("--no-sounds").is_none())?,
        numbers: l.get("--numbers").map(PathBuf::from),
        tool: l.get("--dolphin-tool").map(PathBuf::from),
        out: l.get("--out").unwrap_or("custom_characters").into(),
        threads: jobs(l)?,
    };
    let steps = Steps::default();
    let v = make::build(&o, &|n, of, text| steps.say(l, n, of, text))?;
    l.say(format!("\nMATCH CODE  {}   ({}, {})", v["match_code"].as_str().unwrap(), count(o.characters.len()), kind(&v)));
    changed(l, &v);
    match &o.stadiums {
        make::Stadiums::None => {}
        make::Stadiums::Instead(s) => l.say(format!("In the game, choose Mario Stadium in the day: it is {} now. Its name and picture in the menu stay.", s.name)),
        make::Stadiums::Pages(_) if o.nights => {
            l.say("In the game, press Down on Select Ball Park for the new stadiums, and L for day or night. The game's own Mario Stadium has a night too.")
        }
        make::Stadiums::Pages(_) => l.say("In the game, press Down on Select Ball Park for the new stadiums. The first page stays as it is."),
    }
    if o.edited.is_some() && v["edited_sounds"].as_array().is_some_and(Vec::is_empty) {
        l.say("No sound for these characters was changed in that folder: the mod has the original sounds.");
    }
    for n in v["notes"].as_array().unwrap() {
        l.say(format!("NOTE: {}", n.as_str().unwrap()));
    }
    l.say(format!("Finished in {} seconds: {}", v["seconds"], v["folder"].as_str().unwrap()));
    let differ = v["differs_from_reference"].as_array().unwrap();
    if !differ.is_empty() {
        l.say(format!(
            "NOTE: these differ from the reference of this version: {}. Playing alone is fine. For online games all match codes must be the same.",
            differ.iter().map(|x| x.as_str().unwrap()).collect::<Vec<_>>().join(", ")
        ));
    }
    for w in v["warnings"].as_array().unwrap() {
        l.say(format!("NOTE: {}", w.as_str().unwrap()));
    }
    l.say("Everybody in an online game needs the same match code. \"No Game Mode\" only, never ranked or league games.");
    l.say("Next: in Rio, Options, Configuration, Paths, Add: this folder. Then start the entry whose maker begins with \"with\".");
    l.say(KEEP);
    Ok((i32::from(v["ok"] == false), v))
}
fn verify(l: &Line) -> Res<(i32, Value)> {
    let mut out = vec![];
    for w in &l.words {
        let p = Path::new(w);
        if p.is_dir() {
            let v = make::verify(p)?;
            let bad: Vec<&str> = v["wrong"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            l.say(if bad.is_empty() { format!("OK. MATCH CODE  {}", v["match_code"].as_str().unwrap()) } else { format!("WRONG: {}. Build again.", bad.join("; ")) });
            let who: Vec<&str> = v["characters"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
            l.say(format!("{}, {}{}{}", count(who.len()), kind(&v), if who.is_empty() { "" } else { ": " }, who.join(", ")));
            changed(l, &v);
            if l.words.len() == 1 {
                return Ok((i32::from(!bad.is_empty()), v));
            }
            out.push(v);
        } else {
            let raw = std::fs::read(p).map_err(|e| Fail::Input(format!("Cannot read {w}: {e}")))?;
            let (faults, mut v) = export::verify(&raw);
            l.say(format!("{w}: {}", if faults.is_empty() { format!("OK, {v}") } else { format!("WRONG: {}", faults.join("; ")) }));
            v["file"] = w.clone().into();
            v["ok"] = faults.is_empty().into();
            v["faults"] = faults.into();
            out.push(v);
        }
    }
    let ok = out.iter().all(|v| v["ok"] == true);
    Ok((i32::from(!ok), json!({"ok": ok, "files": out})))
}
fn remove(l: &Line) -> Res<(i32, Value)> {
    let v = make::remove(l.words[0].as_ref())?;
    l.say("Removed. Rio and your discs were never changed, so nothing else is needed. The normal game in Rio is still there.");
    let left: Vec<&str> = v["left"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
    if !left.is_empty() {
        l.say(format!("Files that are not ours stay: {}", left.join(", ")));
    }
    Ok((0, v))
}
fn numbers(l: &Line) -> Res<(i32, Value)> {
    let p = Path::new(&l.words[0]);
    if p.exists() {
        return Err(Fail::Write(format!("{} exists already. Choose a new name.", p.display())));
    }
    std::fs::write(p, make::NUMBERS).map_err(|e| Fail::Write(format!("Cannot write {}: {e}", p.display())))?;
    l.say(format!("Written: {}. Change it, then: build ... --numbers {}", p.display(), p.display()));
    Ok((0, json!({"ok": true, "file": p})))
}

type Command = (&'static str, usize, usize, &'static [&'static str], &'static [&'static str], fn(&Line) -> Res<(i32, Value)>);
const COMMANDS: [Command; 10] = [
    ("check", 1, 2, &["--dolphin-tool"], &[], check),
    ("list", 0, 1, &[], &[], list),
    ("stadiums", 0, 0, &[], &[], stadiums),
    ("export", 2, 99, &["--out", "--clips", "--fps", "--bat", "--glove", "--jobs", "--dolphin-tool"], &["--no-sounds"], export_),
    ("sounds", 2, 99, &["--out", "--jobs", "--dolphin-tool"], &[], sounds),
    (
        "build",
        2,
        2,
        &["--out", "--characters", "--stadium", "--stadiums", "--picks", "--edited-sounds", "--numbers", "--jobs", "--dolphin-tool"],
        &["--stock-hitboxes", "--no-sounds", "--no-music", "--no-nights", "--no-hazards", "--one-yoshi"],
        build,
    ),
    ("verify", 1, 999, &[], &[], verify),
    ("remove", 1, 1, &[], &[], remove),
    ("numbers", 1, 1, &[], &[], numbers),
    ("window", 0, 0, &["--port"], &["--no-open"], |_| fault("handled elsewhere")),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = args.first().map_or("window", |s| &s[..]);
    match name {
        "--help" | "-h" | "help" => {
            print!("{}", help(args.get(1).map_or("", |a| a)));
            return ExitCode::SUCCESS;
        }
        _ if args.iter().any(|a| a == "--help" || a == "-h") => {
            print!("{}", help(name));
            return ExitCode::SUCCESS;
        }
        "--version" => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        "agent-guide" => {
            print!("{}", include_str!("../../AGENTS.md"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let usage = |m: String| {
        eprintln!("{m}\nTry: sluggers-characters --help");
        ExitCode::from(2)
    };
    let (name, rest) = if name.starts_with("--") { ("window", &args[..]) } else { (name, args.get(1..).unwrap_or(&[])) };
    let Some((_, least, most, known, flags, run)) = COMMANDS.iter().find(|c| c.0 == name) else { return usage(format!("There is no command \"{name}\".")) };
    let l = match parse(rest, known, flags) {
        Ok(l) if (*least..=*most).contains(&l.words.len()) => l,
        Ok(_) => return usage(format!("\"{name}\" needs other words.")),
        Err(m) => return usage(m),
    };
    dolphin::guard();
    if name == "window" {
        return match sluggers::server::open(l.get("--port").and_then(|p| p.parse().ok()).unwrap_or(0), l.get("--no-open").is_none()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("STOP: {e}");
                ExitCode::from(e.code() as u8)
            }
        };
    }
    if l.json {
        std::panic::set_hook(Box::new(|_| {})); // a fault is reported in the JSON
    }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&l))).unwrap_or_else(|_| fault("an unexpected value"));
    let (code, mut v) = match result {
        Ok(r) => r,
        Err(e) => {
            if !l.json {
                eprintln!("STOP: {e}");
            }
            (e.code(), json!({"ok": false, "error": e.to_string()}))
        }
    };
    v["exit_code"] = code.into();
    if l.json {
        println!("{v:#}");
    }
    ExitCode::from(code as u8)
}
