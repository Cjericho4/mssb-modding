//! Native file pickers for sharing team submissions and building both sides of a tournament game.
use crate::rio_teams::save_json_dialog;
use crate::tournament::{self, package::BuildPlan, Team, TeamSheet};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub(crate) async fn save_season_backup(
    app: AppHandle,
    json: String,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if json.len() > 128 * 1024 * 1024 {
            return Err("The season exceeds the 128 MiB backup limit.".into());
        }
        let value: serde_json::Value = serde_json::from_str(&json).map_err(|e| e.to_string())?;
        if value["format"] != "mssb-league-season-v1" {
            return Err("Invalid season format.".into());
        }
        save_json_dialog(&app, json.as_bytes(), "League.season.json")
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub(crate) async fn save_tournament_team(
    app: AppHandle,
    team: TeamSheet,
    side: Option<String>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let team = tournament::portable_sheet(team)?;
        let mut json = serde_json::to_vec_pretty(&team).map_err(|e| e.to_string())?;
        json.push(b'\n');
        let name = if team.player.trim().is_empty() {
            side.as_deref().filter(|s| matches!(*s, "Away" | "Home")).unwrap_or("Team")
        } else {
            &team.player
        };
        let filename = crate::tournament_library::suggested_filename(name);
        let saved = save_json_dialog(&app, &json, &filename)?;
        if let Some(path) = &saved {
            crate::tournament_library::remember_export(&app, path, &json).map_err(|error| {
                format!("Your team was exported to {path}. The team picker could not save a library copy: {error}")
            })?;
        }
        Ok(saved)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct MatchupSheet<'a> {
    format: &'static str,
    away: &'a TeamSheet,
    home: &'a TeamSheet,
}

fn matchup_sheet(away: TeamSheet, home: TeamSheet) -> Result<Vec<u8>, String> {
    let away = tournament::portable_sheet(away)?;
    let home = tournament::portable_sheet(home)?;
    let mut json = serde_json::to_vec_pretty(&MatchupSheet {
        format: "mssb-tournament-matchup-v1",
        away: &away,
        home: &home,
    })
    .map_err(|e| e.to_string())?;
    json.push(b'\n');
    Ok(json)
}

#[tauri::command]
pub(crate) async fn save_tournament_matchup_sheet(
    app: AppHandle,
    away: TeamSheet,
    home: TeamSheet,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let filename = crate::tournament_library::matchup_filename(&away.player, &home.player);
        save_json_dialog(&app, &matchup_sheet(away, home)?, &filename)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub(crate) struct BuildLocation {
    folder: PathBuf,
    sha256: String,
    #[serde(rename = "hudSha256")]
    hud_sha256: String,
    #[serde(rename = "broadcastSha256")]
    broadcast_sha256: Option<String>,
    #[serde(rename = "nativeSha256")]
    native_sha256: Option<String>,
    #[serde(rename = "modelsPath")]
    models_path: Option<PathBuf>,
    #[serde(rename = "startingHud")]
    starting_hud: String,
}

// Each build gets a new directory. A retry leaves a previous completed build available for play.
fn next_output(parent: &Path) -> Result<PathBuf, String> {
    for n in 1..=9999 {
        let name = if n == 1 {
            "Tournament matchup".into()
        } else {
            format!("Tournament matchup {n}")
        };
        let path = parent.join(name);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(path),
            Err(e) => return Err(e.to_string()),
            Ok(_) => continue,
        }
    }
    Err("Choose an output folder with room for another tournament matchup.".into())
}

#[tauri::command]
pub(crate) async fn build_tournament_matchup(
    app: AppHandle,
    away: Team,
    home: Team,
    native: bool,
) -> Result<Option<BuildLocation>, String> {
    let plan = if native {
        BuildPlan::Native
    } else {
        BuildPlan::Standard
    };
    build_game(app, away, home, plan).await
}

#[tauri::command]
pub(crate) async fn build_league_game(
    app: AppHandle,
    package: tournament::package::PlayerPackage,
) -> Result<Option<BuildLocation>, String> {
    let (away, home, plan) = package.into_game()?;
    build_game(app, away, home, plan).await
}

async fn build_game(
    app: AppHandle,
    away: Team,
    home: Team,
    plan: BuildPlan,
) -> Result<Option<BuildLocation>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        plan.validate_teams(&away, &home)?;
        let Some(base) = app
            .dialog()
            .file()
            .set_title("Choose the original USA Mario Superstar Baseball ISO")
            .add_filter("GameCube ISO", &["iso"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let Some(parent) = app
            .dialog()
            .file()
            .set_title("Choose a folder for the tournament game and Rio lineup")
            .blocking_pick_folder()
        else {
            return Ok(None);
        };
        let base = base.into_path().map_err(|e| e.to_string())?;
        let output = next_output(&parent.into_path().map_err(|e| e.to_string())?)?;
        let result = tournament::build(&away, &home, &base, &output, &plan, |step| {
            let _ = app.emit("tournament-progress", step);
        })?;
        if let Some(digest) = &result.native_sha256 {
            crate::native_launch::remember(&app, output.join("models"), digest.clone());
        }
        Ok(Some(BuildLocation {
            models_path: result.native_sha256.as_ref().map(|_| output.join("models")),
            native_sha256: result.native_sha256,
            folder: output,
            sha256: result.sha256,
            hud_sha256: result.hud_sha256,
            broadcast_sha256: result.broadcast_sha256,
            starting_hud: result.starting_hud,
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn portable_matchup_preserves_both_partial_sheets_and_completed_team_files() {
        let mut document = json!({"format":"mssb-tournament-team-v1","player":"", "rows":
            (0..9).map(|i| json!({"source":null,"pos":i,"captain":false,"star":false})).collect::<Vec<_>>()});
        document["rows"][5]["source"] = json!(2);
        document["rows"][5]["label"] = json!("Our second DK");
        let away: TeamSheet = serde_json::from_value(document.clone()).unwrap();
        let mut home = away.clone();
        home.rows.swap(2, 5);
        let packed: Value =
            serde_json::from_slice(&matchup_sheet(away.clone(), home.clone()).unwrap()).unwrap();
        assert_eq!(packed["away"], document);
        assert_eq!(packed["home"]["rows"][2]["label"], "Our second DK");
        assert!(serde_json::from_value::<Team>(packed["away"].clone()).is_err());
        home.rows[1].star = true;
        assert!(matchup_sheet(away, home).is_err());
        let full = json!({"format":"mssb-tournament-team-v1", "player":"Visitor", "rows":
            (0..9).map(|i| json!({"source":i,"pos":i,"captain":i==0,"star":false})).collect::<Vec<_>>()});
        tournament::validate(&serde_json::from_value(full.clone()).unwrap()).unwrap();
        assert_eq!(
            serde_json::to_value(serde_json::from_value::<TeamSheet>(full.clone()).unwrap())
                .unwrap(),
            full
        );
    }
}
