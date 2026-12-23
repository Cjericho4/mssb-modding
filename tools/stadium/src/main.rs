//! Starts the editor window, or exports a saved design from the command line.
#![forbid(unsafe_code)]
use mssb_clone_core::{Error, Result};
use park_editor::{design::Project, export, game::Game, live, server::Server};
use std::{collections::BTreeMap, path::Path, process::Command, sync::Arc};

const HELP: &str = "MSSB Park Editor

  mssb-park-editor [--game ISO_OR_FOLDER] [--rio PROGRAM] [--port N] [--no-open]
      Open the editor in your browser. It works offline.
  mssb-park-editor check GAME
      Verify every editable surface against your disc.
  mssb-park-editor export GAME DESIGN.json PARENT_FOLDER NEW_NAME
      Export a saved design to a new texture pack folder.
  mssb-park-editor photograph GAME RIO PARK_OR_DESIGN.json NEW_FOLDER [--night] [--shots FILE.json] [--pack FOLDER]
      Play an offline demo in your own Project Rio and save pictures of the park.";

fn show(url: &str) {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    let _ = Command::new(program).args(args).arg(url).spawn();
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
        _ => {
            let (mut game, mut rio, mut port, mut open) = (None, None, 0, true);
            let mut rest = words.iter();
            while let Some(w) = rest.next() {
                match (*w, &mut rest) {
                    ("--game", r) => game = r.next(),
                    ("--rio", r) => rio = r.next(),
                    ("--port", r) => port = r.next().and_then(|v| v.parse().ok()).unwrap_or(0),
                    ("--no-open", _) => open = false,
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
            let url = server.url()?;
            println!("Park Editor is open at {url}\nPress Ctrl+C to close it.");
            if open {
                show(&url);
            }
            server.run();
        }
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
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
