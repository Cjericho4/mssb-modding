//! MSSB Clone Maker: the window. The page (`ui/`) calls the commands below; they forward to the
//! core (`tools/clonemaker/core`, `api::Core`) as described in `tools/clonemaker/API.md`.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod native_launch;
mod planner_textures;
mod portrait_assets;
mod portraits;
mod rio_teams;
mod selftest;
mod tournament;
mod tournament_files;
mod tournament_library;

use std::path::PathBuf;

use mssb_clone_core::api::{
    AnimChoice, ApiError, Core, Event, ExportedGltf, ExportedTextures, Job, OpenGame, Preview,
    PreviewRequest, Source, SourceInfo,
};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State};

/// Runs slow core work (reading the disc, unpacking textures) off the main thread so the window
/// keeps painting.
async fn blocking<T: Send + 'static>(
    f: impl FnOnce(&Core) -> T + Send + 'static,
    app: AppHandle,
) -> T {
    tauri::async_runtime::spawn_blocking(move || f(&app.state::<Core>()))
        .await
        .expect("core task panicked")
}

#[tauri::command]
async fn open_game(app: AppHandle, path: PathBuf) -> OpenGame {
    blocking(move |core| core.open_game(&path), app).await
}

#[tauri::command]
fn native_draft_sources() -> &'static [usize] {
    mssb_clone_core::native_league::SOURCES
}

#[tauri::command]
fn sources(core: State<Core>) -> Vec<Source> {
    core.sources()
}

#[tauri::command]
async fn source_info(app: AppHandle, source: usize) -> Result<SourceInfo, ApiError> {
    blocking(move |core| core.source_info(source), app).await
}

#[tauri::command]
fn stat_schema() -> Vec<mssb_clone_core::stats::StatDefinition> {
    mssb_clone_core::stats::schema()
}

#[tauri::command]
async fn character_stats(
    app: AppHandle,
    character: usize,
) -> Result<mssb_clone_core::api::CharacterStats, ApiError> {
    blocking(move |core| core.character_stats(character), app).await
}

#[tauri::command]
async fn anim_choices(app: AppHandle, source: usize) -> Result<Vec<AnimChoice>, ApiError> {
    blocking(move |core| core.anim_choices(source), app).await
}

#[tauri::command]
fn next_free_slot(
    core: State<Core>,
    source: usize,
    used: Vec<usize>,
) -> Result<Option<usize>, ApiError> {
    core.next_free_slot(source, &used)
}

#[tauri::command]
async fn preview(app: AppHandle, request: PreviewRequest) -> Result<Preview, ApiError> {
    blocking(move |core| core.preview(&request), app).await
}

/// The 3D stage's model of `source` as .glb bytes (an ArrayBuffer on the page).
#[tauri::command]
async fn stage_model(app: AppHandle, source: usize) -> Result<tauri::ipc::Response, ApiError> {
    blocking(move |core| core.stage_model(source), app)
        .await
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
fn default_output(core: State<Core>, game_path: PathBuf) -> PathBuf {
    core.default_output(&game_path)
}

#[tauri::command]
async fn validate_job(app: AppHandle, job: Job) -> Option<ApiError> {
    blocking(move |core| core.validate_job(&job), app).await
}

/// Starts the job; its events reach the page as `log`, `progress`, `done` and `error`.
#[tauri::command]
fn create(app: AppHandle, core: State<Core>, job: Job) -> Result<(), ApiError> {
    core.create(job, move |event: Event| {
        // the core serialises events as { event, payload }
        if let Ok(value) = serde_json::to_value(&event) {
            if let Some(name) = value["event"].as_str() {
                // the window may already be closing; nothing left to tell then
                let _ = app.emit(name, &value["payload"]);
            }
        }
    })
    .map(drop)
    .map_err(ApiError::from)
}

/// Writes the source's body textures as PNGs into a new "<Name> textures" folder in `folder`.
#[tauri::command]
async fn export_textures(
    app: AppHandle,
    source: usize,
    folder: PathBuf,
) -> Result<ExportedTextures, ApiError> {
    blocking(move |core| core.export_textures(source, &folder), app).await
}

/// Writes a character as a .gltf file for Blender (off the main thread: about a second).
#[tauri::command]
async fn export_gltf(
    app: AppHandle,
    source: usize,
    all_animations: bool,
    path: PathBuf,
    textures: Option<PathBuf>,
) -> Result<ExportedGltf, ApiError> {
    blocking(
        move |core| core.export_gltf(source, all_animations, &path, textures.as_deref()),
        app,
    )
    .await
}

#[tauri::command]
fn cancel(core: State<Core>) {
    core.cancel();
}

/// Window-side helper (not core): the "already exists. Replace it?" question.
#[tauri::command]
fn path_exists(path: PathBuf) -> bool {
    path.exists()
}

/// What "Version and help" shows for a report: the version and the kind of computer.
#[tauri::command]
fn about(app: AppHandle) -> serde_json::Value {
    let system = match std::env::consts::OS {
        "macos" => "Mac",
        "windows" => "Windows",
        _ => "Linux",
    };
    serde_json::json!({
        "version": app.package_info().version.to_string(),
        "computer": format!("{system} {}", std::env::consts::ARCH),
    })
}

/// Shows a finished game in the file manager. Only a file that exists, and never by opening it.
#[tauri::command]
fn show_file(path: PathBuf) {
    if !path.is_file() {
        return;
    }
    #[cfg(windows)]
    let cmd = {
        use std::os::windows::process::CommandExt;
        // explorer wants /select,"path" as one raw argument
        let mut cmd = std::process::Command::new("explorer");
        cmd.raw_arg(format!("/select,\"{}\"", path.display()));
        Some(cmd)
    };
    #[cfg(target_os = "macos")]
    let cmd = {
        let mut cmd = std::process::Command::new("open");
        cmd.arg("-R").arg(&path);
        Some(cmd)
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let cmd = path.parent().map(|folder| {
        let mut cmd = std::process::Command::new("xdg-open");
        cmd.arg(folder);
        cmd
    });
    if let Some(mut cmd) = cmd {
        let _ = cmd.spawn();
    }
}

/// Opens at 1320 x 780, or the screen minus a taskbar's height if that is smaller.
fn fit_to_screen(window: &tauri::WebviewWindow) -> tauri::Result<()> {
    if let Some(monitor) = window.current_monitor()? {
        let screen = monitor.size().to_logical::<f64>(monitor.scale_factor());
        let size = LogicalSize::new(screen.width.min(1320.0), (screen.height - 80.0).min(780.0));
        window.set_size(size)?;
        window.center()?;
    }
    Ok(())
}

/// Opens the releases page in the browser (fixed URL: the page cannot open anything else).
#[tauri::command]
fn open_releases() {
    open_url("https://github.com/Cjericho4/mssb-modding/releases/latest");
}

/// Opens the user guide's "Open a character in Blender" section.
#[tauri::command]
fn open_blender_guide() {
    open_url(
        "https://github.com/Cjericho4/mssb-modding/blob/main/tools/clonemaker/README.md#open-a-character-in-blender",
    );
}

/// Opens the GitHub page for a bug report or an idea.
#[tauri::command]
fn open_feedback() {
    open_url("https://github.com/Cjericho4/mssb-modding/issues/new/choose");
}

/// Fixed URLs only: the window never asks Rust to open a link it chose itself.
fn open_url(url: &str) {
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    let _ = cmd.arg(url).spawn();
}

fn main() {
    let options = selftest::Options::from_args();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Core::default())
        .manage(native_launch::Launcher::default())
        .manage(options)
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                fit_to_screen(&window)?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            rio_teams::rio_team_image,
            portraits::load_roster_portraits,
            portrait_assets::prepare_custom_portraits,
            portrait_assets::load_custom_portrait_asset,
            tournament::encode_rio_matchup,
            rio_teams::save_rio_roster,
            rio_teams::install_rio_matchup,
            planner_textures::pick_tournament_texture_folder,
            tournament_files::save_tournament_team,
            tournament_files::save_tournament_matchup_sheet,
            tournament_files::save_season_backup,
            tournament_library::list_tournament_teams,
            tournament_library::load_tournament_team,
            tournament_library::remember_imported_team,
            tournament::prepare_team_sheet,
            tournament_files::build_tournament_matchup,
            tournament_files::build_league_game,
            open_game,
            sources,
            native_draft_sources,
            native_launch::launch_native_league,
            source_info,
            stat_schema,
            character_stats,
            anim_choices,
            next_free_slot,
            preview,
            stage_model,
            default_output,
            validate_job,
            create,
            cancel,
            export_textures,
            export_gltf,
            path_exists,
            about,
            show_file,
            open_releases,
            open_blender_guide,
            open_feedback,
            selftest::launch_options,
            selftest::selftest_mark,
            selftest::selftest_report,
            selftest::selftest_edit_png,
            selftest::selftest_check_gltf,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Clone Maker window");
}
