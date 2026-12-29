//! Cross-check a league approval against the player's actual Matchup.json and park folder.
use crate::{
    export,
    game::Game,
    release::{self, Ticket},
};
use mssb_clone_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

fn require(condition: bool, message: &str) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(Error::new(message.into()))
    }
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "lowercase")]
/// Controller's club in the confirmed lineup.
pub enum Side {
    /// Bats first.
    Away,
    /// Bats second.
    Home,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
/// Files provided by a local streamer. The destination is always local.
pub struct Request {
    /// The exact release file.
    pub text: String,
    /// Approval from Front Office.
    pub ticket: Ticket,
    /// Stock Front Office matchup.
    pub matchup: Value,
    /// Club that ran this check.
    pub side: Side,
    /// Absolute local texture pack parent.
    pub folder: String,
    /// Other streamer's previous check, for comparison.
    #[serde(default)]
    pub peer: Option<Receipt>,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
/// A path-free record that two streamers can compare.
pub struct Receipt {
    format: String,
    version: u8,
    side: Side,
    book_id: String,
    game_id: String,
    team: String,
    park: String,
    release_sha256: String,
    matchup_sha256: String,
    files_sha256: String,
}

fn fingerprint(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    })
}

fn check_matchup(m: &Value, t: &Ticket, stadium: &str) -> Result<String> {
    let l = &m["lineup"];
    let (hash, other) = match l.get("startMethod") {
        None => ("hudSha256", "lineupSha256"),
        Some(v) if v == "menu" => ("lineupSha256", "hudSha256"),
        _ => return Err(Error::new("Unknown matchup start method.".into())),
    };
    require(
        m["format"] == "mssb-stock-matchup-v1"
            && m.as_object().is_some_and(|o| o.len() == 4)
            && fingerprint(&m["packSha256"])
            && fingerprint(&m[hash])
            && m.get(other).is_none()
            && l["format"] == "mssb-stock-lineup-v1"
            && l["version"] == "2.3.0"
            && l["confirmed"] == true,
        "Choose a confirmed Front Office Matchup.json.",
    )?;
    require(
        l["bookId"] == t.book_id && l["gameId"] == t.game_id && l["startGameId"] == t.start_game_id,
        "The ticket is for a different game or an earlier confirmation. Ask for this matchup’s ticket.",
    )?;
    let away = &l["away"]["teamId"];
    let home = &l["home"]["teamId"];
    require(
        away.as_str().is_some_and(|v| !v.is_empty())
            && home.as_str().is_some_and(|v| !v.is_empty())
            && home != away
            && (away == &t.team || home == &t.team)
            && l["stadium"] == stadium,
        "The approved club or stadium does not match this game.",
    )?;
    Ok(release::digest(
        &serde_json::to_string(m).map_err(|e| Error::new(e.to_string()))?,
    ))
}

/// Validate a league handoff without opening the player's disc.
pub fn validate_handoff(text: &str, ticket: &Ticket, matchup: &Value) -> Result<()> {
    let release = release::approved(text, ticket)?;
    check_matchup(matchup, ticket, release.project.park()?.name)?;
    Ok(())
}

/// Successful local verification, with optional comparison.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// Portable check for the other streamer.
    pub receipt: Receipt,
    /// Folder name inside the selected parent.
    pub name: String,
    /// Both checks match.
    pub paired: bool,
    /// The operation wrote a new pack.
    pub created: bool,
}

/// Build only into an unused directory, or re-read the previously installed pack.
pub fn check(game: &Game, req: Request, install: bool) -> Result<Outcome> {
    let t = &req.ticket;
    let release = release::approved(&req.text, t)?;
    let stadium = release.project.park()?.name;
    let matchup_sha256 = check_matchup(&req.matchup, t, stadium)?;
    let root = Path::new(&req.folder);
    require(
        root.is_dir() && root.is_absolute(),
        "Choose the full path to your texture packs folder.",
    )?;
    let name = format!("League Park {}", &t.release_sha256[..16]);
    let target = root.join(&name);
    let conflicts = export::conflicts(&release.project, root)?;
    if let Some(c) = conflicts
        .iter()
        .find(|c| c.file.split('/').next() != Some(name.as_str()))
    {
        return Err(Error::new(format!(
            "Another pack replaces {} ({}). Use a separate folder or move the competing pack outside this folder and check again.",
            c.surface, c.file
        )));
    }
    let created = install && !target.try_exists()?;
    if created {
        require(req.peer.is_none(), "Prepare this computer first.")?;
        export::write(game, &release.project, root, &name)?;
    }
    let files_sha256 = release::verify_folder(game, &release, &target)?;
    let mut receipt = Receipt {
        format: "mssb-park-check".into(),
        version: 1,
        side: req.side,
        book_id: t.book_id.clone(),
        game_id: t.game_id.clone(),
        team: t.team.clone(),
        park: t.park.clone(),
        release_sha256: t.release_sha256.clone(),
        matchup_sha256,
        files_sha256,
    };
    let paired = req.peer.is_some();
    if let Some(peer) = req.peer {
        require(
            peer.side != req.side,
            "That check is for the same side. Get the other streamer’s check.",
        )?;
        receipt.side = peer.side;
        require(
            peer == receipt,
            "The other check differs. Confirm the same matchup, ticket, release and built files.",
        )?;
        receipt.side = req.side;
    }
    Ok(Outcome {
        receipt,
        name,
        paired,
        created,
    })
}
