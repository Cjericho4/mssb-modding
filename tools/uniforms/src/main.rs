//! Starts the window. A double click starts a hidden server, opens the page in the browser and ends; a second double click
//! brings the page of the running server back.
#![forbid(unsafe_code)]
#![cfg_attr(windows, windows_subsystem = "windows")]
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};
use uniform_maker::{engine::Result, server::Server};

const HELP: &str = "Uniform Maker

  mssb-uniform-maker                 Open the window in your browser. It works offline.
  mssb-uniform-maker --stay [--game ISO_OR_FOLDER] [--port N] [--home FOLDER] [--no-open] [--invented]
      Run in this terminal. --home: where the app keeps its things. --invented: offer an invented game to try the window.";

/// The app's own folder for this user.
fn home() -> Option<PathBuf> {
    let user = std::env::home_dir()?;
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map_or_else(|| user.join("AppData").join("Local"), Into::into)
    } else if cfg!(target_os = "macos") {
        user.join("Library/Application Support")
    } else {
        std::env::var_os("XDG_DATA_HOME").map_or_else(|| user.join(".local/share"), Into::into)
    };
    Some(base.join("Uniform Maker"))
}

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

/// The address of a server that is still running and answers with our page.
fn running(note: &Path) -> Option<String> {
    let url = fs::read_to_string(note).ok()?;
    let (address, key) = url.strip_prefix("http://")?.split_once("/#")?;
    let mut s =
        TcpStream::connect_timeout(&address.parse().ok()?, Duration::from_millis(800)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let ask = format!(
        "POST /api/state HTTP/1.1\r\nHost: {address}\r\nX-Key: {key}\r\nContent-Length: 0\r\n\r\n"
    );
    s.write_all(ask.as_bytes()).ok()?;
    let mut start = [0; 12];
    s.read_exact(&mut start).ok()?;
    (&start == b"HTTP/1.1 200").then_some(url.clone())
}

fn serve(args: &[String]) -> Result<()> {
    let (mut game, mut port, mut open, mut folder, mut invented, mut stay) =
        (None, 0, true, home(), false, false);
    let mut rest = args.iter();
    while let Some(w) = rest.next() {
        match w.as_str() {
            "--stay" => stay = true,
            "--hidden" => open = false,
            "--no-open" => open = false,
            "--invented" => invented = true,
            "--game" => game = rest.next(),
            "--port" => port = rest.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--home" => folder = rest.next().map(PathBuf::from),
            _ => {
                println!("{HELP}");
                return Ok(());
            }
        }
    }
    if let Some(f) = &folder {
        fs::create_dir_all(f)?;
    }
    let mut server = Server::bind(port, folder.clone())?;
    server.invented = invented;
    let server = Arc::new(server);
    if let Some(path) = game {
        server.open_game(Path::new(path))?;
    }
    let url = server.url()?;
    if let Some(f) = &folder {
        fs::write(f.join("window.txt"), &url)?;
    }
    if stay {
        println!("Uniform Maker is open at {url}\nPress Ctrl+C to close it.");
    }
    if open {
        show(&url);
    }
    if !stay {
        let server = server.clone();
        std::thread::spawn(move || {
            server.wait_until_closed();
            std::process::exit(0);
        });
    }
    server.run();
    Ok(())
}

/// Start a hidden copy of this program that lives on after this one has ended.
fn start_hidden() -> std::io::Result<()> {
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("--hidden")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0000_0208); // detached, own group
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    c.spawn().map(drop)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Finder may add an argument of its own.
    let plain = args.is_empty() || args[0].starts_with("-psn");
    if !plain {
        if let Err(e) = serve(&args) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let Some(note) = home().map(|h| h.join("window.txt")) else {
        return;
    };
    if let Some(url) = running(&note) {
        return show(&url);
    }
    let _ = fs::remove_file(&note);
    if start_hidden().is_err() {
        return;
    }
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(100));
        if let Some(url) = running(&note) {
            return show(&url);
        }
    }
}
