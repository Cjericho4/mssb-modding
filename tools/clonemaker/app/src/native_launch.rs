use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::Mutex,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
pub(crate) struct Launcher(Mutex<Session>);

#[derive(Default)]
struct Session {
    verified: Option<Game>,
    executable: Option<PathBuf>,
    child: Option<Child>,
}

struct Game {
    models: PathBuf,
    digest: String,
}

impl Game {
    fn command(&self, executable: &Path) -> Command {
        let mut cmd = Command::new(executable);
        cmd.env_remove("RIO_NATIVE_LEAGUE")
            .arg("--native-league")
            .arg(&self.models)
            .arg("--native-sha256")
            .arg(&self.digest);
        cmd
    }
}

impl Session {
    fn game(&mut self, expected: &str) -> Result<&Game, String> {
        if let Some(child) = &mut self.child {
            if child.try_wait().map_err(|e| e.to_string())?.is_none() {
                return Err(
                    "Close the Rio window you launched before starting another game.".into(),
                );
            }
            self.child = None;
        }
        self.verified
            .as_ref()
            .filter(|g| g.digest == expected)
            .ok_or_else(|| "Build and verify this draft again before launching Rio.".into())
    }
}

pub(crate) fn remember(app: &AppHandle, models: PathBuf, digest: String) {
    let launcher = app.state::<Launcher>();
    launcher.0.lock().unwrap().verified = Some(Game { models, digest });
}

fn select_rio(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    let picker = app
        .dialog()
        .file()
        .set_title("Choose your Project Rio league fork");
    #[cfg(target_os = "macos")]
    let picker = picker.add_filter("Project Rio", &["app"]);
    #[cfg(target_os = "windows")]
    let picker = picker.add_filter("Project Rio", &["exe"]);
    let Some(file) = picker.blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let path = path.join("Contents/MacOS/ProjectRio");
    if !path.is_absolute() || !path.is_file() {
        return Err("Choose the installed Project Rio league application.".into());
    }
    Ok(Some(path))
}

#[tauri::command]
pub(crate) async fn launch_native_league(
    app: AppHandle,
    digest: String,
    choose: bool,
) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let launcher = app.state::<Launcher>();
        let cached = {
            let mut session = launcher.0.lock().unwrap();
            session.game(&digest)?;
            session.executable.clone()
        };
        let executable = match cached.filter(|p| !choose && p.is_file()) {
            Some(path) => path,
            None => match select_rio(&app)? {
                Some(path) => path,
                None => return Ok(false),
            },
        };
        let mut session = launcher.0.lock().unwrap();
        let game = session.game(&digest)?;
        if !game.models.join("league.json").is_file() {
            return Err("The models folder moved. Rebuild the draft before launching Rio.".into());
        }
        let child = game
            .command(&executable)
            .spawn()
            .map_err(|e| format!("Could not start Project Rio. Choose the league fork. {e}"))?;
        session.executable = Some(executable);
        session.child = Some(child);
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_verified_game_can_supply_arguments() {
        let mut session = Session::default();
        let digest = "a".repeat(64);
        assert!(session.game(&digest).is_err());
        session.verified = Some(Game {
            models: "Game 1 & 2/models".into(),
            digest: digest.clone(),
        });
        assert!(session.game(&"b".repeat(64)).is_err());
        let cmd = session
            .game(&digest)
            .unwrap()
            .command(Path::new("Project Rio"));
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            [
                "--native-league",
                "Game 1 & 2/models",
                "--native-sha256",
                &digest
            ]
        );
        assert_eq!(cmd.get_program(), "Project Rio");
    }

    #[test]
    #[ignore = "opens a local Rio fork with an isolated profile"]
    fn verified_draft_opens_rio() {
        use std::time::{Duration, Instant};

        let profile = tempfile::tempdir().unwrap();
        let executable = PathBuf::from(std::env::var_os("MSSB_TEST_RIO").unwrap());
        let game = Game {
            models: PathBuf::from(std::env::var_os("MSSB_TEST_NATIVE_DIR").unwrap()),
            digest: std::env::var("MSSB_TEST_NATIVE_DIGEST").unwrap(),
        };
        let mut child = game
            .command(&executable)
            .arg("-u")
            .arg(profile.path())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(20);
        let config = profile.path().join("Config");
        while !config.is_dir() && Instant::now() < deadline {
            assert!(child.try_wait().unwrap().is_none(), "Rio exited early");
            std::thread::sleep(Duration::from_millis(100));
        }
        let ready = config.is_dir() && child.try_wait().unwrap().is_none();
        let _ = child.kill();
        child.wait().unwrap();
        assert!(ready, "Rio did not initialize the verified session");
    }

    #[cfg(unix)]
    #[test]
    fn a_running_session_blocks_a_second_launch() {
        let mut s = Session {
            child: Some(
                Command::new("cat")
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                    .unwrap(),
            ),
            ..Default::default()
        };
        let busy = s.game("").err().unwrap();
        s.child.as_mut().unwrap().wait().unwrap();
        assert!(busy.contains("Close the Rio window"));
        assert!(s.game("").is_err());
        assert!(s.child.is_none());
    }
}
