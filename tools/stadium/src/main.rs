//! Starts the editor window, or exports a saved design from the command line.
#![forbid(unsafe_code)]
use mssb_clone_core::{Error, Result};
use park_editor::{
    agent, copy, design::Project, export, game::Game, live, mcp, server::Server, wallcheck, walls,
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
};

/// The part of `AGENTS.md` about using the program.
fn guide() -> &'static str {
    let all = include_str!("../AGENTS.md");
    all.split_once("<!-- code -->")
        .map_or(all, |(using, _)| using)
        .trim_end()
}

const HELP: &str = "MSSB Park Editor

  mssb-park-editor [--game ISO_OR_FOLDER] [--design FILE.park.json] [--walls FILE.park-walls.json] [--rio PROGRAM] [--port N] [--no-open]
      Open the editor in your browser. It works offline.
  mssb-park-editor check GAME
      Verify every editable surface against your disc.
  mssb-park-editor export GAME DESIGN.json PARENT_FOLDER NEW_NAME
      Export a saved design to a new texture pack folder.
  mssb-park-editor photograph GAME RIO PARK_OR_DESIGN.json NEW_FOLDER [--night] [--shots FILE.json] [--pack FOLDER]
      Play an offline demo in your own Project Rio and save pictures of the park.

For agents and scripts:
  mssb-park-editor agent-guide
      How an agent uses this program. Start here.
  mssb-park-editor mcp --game GAME [--rio PROGRAM] [--work FOLDER]
      Serve the tools to an MCP client over standard input and output.
  mssb-park-editor call [TOOL] ['{JSON}' | @FILE.json | -] --game GAME [--rio PROGRAM] [--work FOLDER]
      Run one tool and print its result as JSON. - reads the JSON from standard input. Without a tool: list them.

Outfield walls, for private offline games only:
  mssb-park-editor walls parks
      What can change in each park, and why not.
  mssb-park-editor walls show PARK
      The points of a park's wall, with their limits and reasons.
  mssb-park-editor walls check GAME DESIGN.park-walls.json
  mssb-park-editor walls check GAME --park PARK 3:top=7.5 4:in=2      (or an example's name)
      Build a wall in memory and prove it. Nothing is saved.
  mssb-park-editor walls build GAME.iso NEW_FOLDER DESIGN.park-walls.json
      Make a private copy of your game with this wall. It needs about 1.5 GB.
  mssb-park-editor walls compare MY_FOLDER OTHER.check.json
      Read your copy again and compare it with another computer's check.";

fn show(url: &str) {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let _ = Command::new(program)
        .args(args)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

fn run(args: &[String]) -> Result<()> {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words[..] {
        ["--help" | "-h", ..] => println!("{HELP}"),
        ["check", game] => {
            let game = Game::open(Path::new(game))?;
            for p in &park_editor::catalog::PARKS {
                game.park(p)?;
                for s in p.surfaces {
                    println!("{:14} {:28} {}", p.name, s.name, s.key);
                }
            }
            println!(
                "Checked {} texture names across every stadium file.",
                game.sharing()?.len()
            );
        }
        ["export", game, design, parent, name] => {
            let project = Project::parse(&std::fs::read_to_string(design)?)?;
            let done = export::write(
                &Game::open(Path::new(game))?,
                &project,
                Path::new(parent),
                name,
            )?;
            println!("Exported to {}", done.folder.display());
            for picture in done.pictures {
                println!("  {picture}");
            }
        }
        ["photograph", game, rio, what, out, ref rest @ ..] => {
            photograph(game, rio, what, out, rest)?
        }
        ["walls", ref rest @ ..] => wall(rest)?,
        ["agent-guide"] => println!("{}", guide()),
        ["mcp", ref rest @ ..] => {
            let (desk, left) = desk(rest, false)?;
            if !left.is_empty() {
                return Err(Error::new(HELP.into()));
            }
            mcp::serve(&desk, std::io::stdin().lock(), std::io::stdout())?;
        }
        _ => {
            let (mut game, mut rio, mut port, mut open) = (None, None, 0, true);
            let (mut design, mut walls, mut until_closed) = (None, None, false);
            let mut rest = words.iter();
            while let Some(w) = rest.next() {
                match (*w, &mut rest) {
                    ("--game", r) => game = r.next(),
                    ("--rio", r) => rio = r.next(),
                    ("--port", r) => port = r.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                    ("--no-open", _) => open = false,
                    ("--design", r) => design = r.next(),
                    ("--walls", r) => walls = r.next(),
                    ("--until-closed", _) => until_closed = true,
                    _ => return Err(Error::new(HELP.into())),
                }
            }
            let server = Arc::new(Server::bind(port)?);
            if let Some(path) = game {
                server.open(Path::new(path))?;
            }
            if let Some(path) = rio {
                server.use_rio(Path::new(path));
            }
            for file in [design, walls].into_iter().flatten() {
                server.show(&std::fs::read_to_string(file)?)?;
            }
            let url = server.url()?;
            println!("Park Editor is open at {url}\nPress Ctrl+C to close it.");
            if open {
                show(&url);
            }
            if until_closed {
                let server = server.clone();
                std::thread::spawn(move || {
                    server.wait_until_closed();
                    std::process::exit(0);
                });
            }
            server.run();
        }
    }
    Ok(())
}

/// Take `--game`, `--rio` and `--work` out of the words, wherever they stand.
fn desk<'a>(words: &[&'a str], save: bool) -> Result<(agent::Desk, Vec<&'a str>)> {
    let (mut game, mut rio, mut work, mut left) = (None, None, None, Vec::new());
    let mut words = words.iter().copied();
    while let Some(w) = words.next() {
        let slot = match w {
            "--game" => &mut game,
            "--rio" => &mut rio,
            "--work" => &mut work,
            _ => {
                left.push(w);
                continue;
            }
        };
        let Some(value) = words.next() else {
            return Err(Error::new(format!("{w} needs a path after it.")));
        };
        *slot = Some(PathBuf::from(value));
    }
    let work = work.map_or_else(agent::default_work, Ok)?;
    Ok((agent::Desk::new(game, rio, &work, save)?, left))
}

/// Run one tool for a script. 0 is success, 1 a refusal with its reason, 2 a call that was written wrong.
fn call(words: &[&str]) -> i32 {
    let say = |v: serde_json::Value| {
        let text = agent::print(&v);
        let _ = writeln!(std::io::stdout(), "{text}");
    };
    let fail = |code: i32, message: String| {
        say(serde_json::json!({"error": message}));
        code
    };
    let mut left = Vec::new();
    let mut options = Vec::new();
    let mut rest = words.iter().copied();
    while let Some(w) = rest.next() {
        if ["--game", "--rio", "--work"].contains(&w) {
            options.extend(std::iter::once(w).chain(rest.next()));
        } else {
            left.push(w);
        }
    }
    let (name, input) = match left[..] {
        [] => {
            say(agent::tools()
                .iter()
                .map(|t| serde_json::json!({"name": t.name, "about": t.about}))
                .collect());
            return 0;
        }
        [name] => (name, "{}"),
        [name, input] => (name, input),
        _ => {
            return fail(2, "Too many words. Put the JSON in one pair of quotes, in a file as @FILE.json, or on standard input as -.".into());
        }
    };
    let Some(tool) = agent::tool(name) else {
        let all: Vec<_> = agent::tools().iter().map(|t| t.name).collect();
        return fail(
            2,
            format!("Unknown tool \"{name}\". Use one of: {}.", all.join(", ")),
        );
    };
    if input == "--help" {
        say(tool.listing());
        return 0;
    }
    let mut text = String::new();
    let read = match input.strip_prefix('@') {
        Some(file) => std::fs::File::open(file).and_then(|mut f| f.read_to_string(&mut text)),
        None if input == "-" => std::io::stdin().read_to_string(&mut text),
        None => {
            text = input.into();
            Ok(0)
        }
    };
    if let Err(e) = read {
        return fail(2, format!("The input could not be read. {e}"));
    }
    let input: serde_json::Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(e) => {
            return fail(
                2,
                format!(
                    "The input is not JSON: {e}. If your shell removes quotes, put the JSON in a file and use @FILE.json."
                ),
            );
        }
    };
    if let Some(p) = agent::problem(&tool.schema(), &input, "") {
        return fail(
            2,
            format!("{p} See the fields with: mssb-park-editor call {name} --help"),
        );
    }
    let done = desk(&options, true).and_then(|(desk, _)| {
        let mut last = String::new();
        agent::call(&desk, tool, &input, &mut |note, part| {
            let line = format!("{:3.0}%  {note}", (part * 10.0).floor() * 10.0);
            if line != last {
                eprintln!("{line}");
                last = line;
            }
            Ok(())
        })
    });
    match done {
        Ok(r) => {
            say(r.data);
            0
        }
        Err(e) => fail(1, e.message),
    }
}

fn wall(words: &[&str]) -> Result<()> {
    let pretty = |v: &serde_json::Value| {
        serde_json::to_string_pretty(v).map_err(|e| Error::new(e.to_string()))
    };
    let read = |path: &str| -> Result<Vec<u8>> {
        let mut raw = Vec::new();
        std::io::Read::read_to_end(
            &mut std::io::Read::take(std::fs::File::open(path)?, walls::MAX_BYTES as u64 + 1),
            &mut raw,
        )?;
        Ok(raw)
    };
    let park = |name: &str| {
        walls::wall(name)
            .ok_or_else(|| Error::new(format!("Choose one of these parks:\n{}", walls::overview())))
    };
    let mut last = String::new();
    let mut say = |note: &str, part: f64| {
        let line = format!("{:3.0}%  {note}", (part * 10.0).floor() * 10.0);
        if line != last {
            eprintln!("{line}");
            last = line;
        }
        Ok(())
    };
    match words {
        ["parks"] => println!("{}", walls::overview()),
        ["show", name] => println!("{}", walls::describe(park(name)?)),
        ["check", game, rest @ ..] if !rest.is_empty() => {
            let (park, name, changes) = match rest {
                ["--park", name, words @ ..] if !words.is_empty() => {
                    let park = park(name)?;
                    (park, words.join(" "), walls::asked(park, words)?)
                }
                [file] => walls::parse(&read(file)?)?,
                _ => return Err(Error::new(HELP.into())),
            };
            let game = Game::open(Path::new(game))?;
            let mut report =
                wallcheck::build_files(|slot| game.stadium(slot), park, &changes)?.report;
            report["name"] = name.into();
            println!("{}", pretty(&report)?);
        }
        ["build", game, folder, file] => {
            let done = copy::make(Path::new(game), &read(file)?, Path::new(folder), &mut say)?;
            println!("{}", pretty(&done)?);
        }
        ["compare", folder, peer] => {
            println!(
                "{}",
                pretty(&copy::compare(
                    Path::new(folder),
                    Path::new(peer),
                    &mut say
                )?)?
            );
        }
        _ => return Err(Error::new(HELP.into())),
    }
    Ok(())
}

fn photograph(game: &str, rio: &str, what: &str, out: &str, rest: &[&str]) -> Result<()> {
    let game = Game::open(Path::new(game))?;
    let (mut night, mut shots, mut pack) = (false, None, BTreeMap::new());
    let mut rest = rest.iter();
    while let Some(w) = rest.next() {
        match *w {
            "--night" => night = true,
            "--shots" => shots = rest.next(),
            "--pack" => {
                let folder = rest.next().copied().unwrap_or_default();
                for e in std::fs::read_dir(folder)?.flatten() {
                    if e.path().is_file() {
                        pack.insert(
                            e.file_name().to_string_lossy().into_owned(),
                            std::fs::read(e.path())?,
                        );
                    }
                }
            }
            _ => return Err(Error::new(HELP.into())),
        }
    }
    let park = if let Some(p) = park_editor::catalog::park(what) {
        p
    } else {
        let project = Project::parse(&std::fs::read_to_string(what)?)?;
        pack = export::build(&game, &project)?;
        project.park()?
    };
    let shots: Vec<live::Shot> = match shots {
        Some(f) => serde_json::from_str(&std::fs::read_to_string(f)?)
            .map_err(|e| Error::new(e.to_string()))?,
        None => live::views(park),
    };
    let out = Path::new(out);
    std::fs::create_dir(out)?;
    let job = live::Job {
        stadium: park.stadium,
        variant: night as usize,
        shots,
        pack,
    };
    let done = live::photograph(Path::new(rio), game.root(), &job, out, &mut |m| {
        println!("{m}");
        true
    })?;
    for (s, png) in job.shots.iter().zip(done) {
        std::fs::write(out.join(format!("{}.png", s.id)), png)?;
    }
    println!("{} pictures in {}", job.shots.len(), out.display());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(("call", rest)) = args.split_first().map(|(a, b)| (a.as_str(), b)) {
        let words: Vec<&str> = rest.iter().map(String::as_str).collect();
        std::process::exit(call(&words));
    }
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
