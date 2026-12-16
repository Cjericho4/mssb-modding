mod art;
use super::*;
use uuid::{Uuid, Variant, Version};

pub(super) const FORMAT_V2: &str = "mssb-tournament-team-v2";

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct LeagueTeam {
    team_id: String,
    display_name: String,
    abbreviation: String,
    uniform_id: String,
    primary_color: String,
    secondary_color: String,
}

pub(super) fn jersey(
    team: &Team,
    row: &Batter,
    home: bool,
) -> Result<Option<mssb_clone_core::jersey::Jersey>, String> {
    if !team.fitted(row.source) {
        return Ok(None);
    }
    let info = team
        .league
        .as_ref()
        .ok_or("Choose a league team for fitted jerseys.")?;
    let rgb = |v: &str| {
        let [r, g, b, _] = art::color(v);
        [r, g, b]
    };
    Ok(Some(mssb_clone_core::jersey::Jersey {
        home,
        primary: rgb(&info.primary_color),
        secondary: rgb(&info.secondary_color),
        number: row
            .number
            .clone()
            .ok_or("Give each fitted player a jersey number.")?,
    }))
}

fn valid_id(value: &str) -> bool {
    Uuid::parse_str(value).is_ok_and(|id| {
        id.get_version() == Some(Version::Random)
            && id.get_variant() == Variant::RFC4122
            && id.to_string() == value
    })
}

fn color(value: &str) -> bool {
    value.len() == 7 && value.starts_with('#') && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn validate_team<S: Copy + Into<Option<usize>>>(team: &Team<S>) -> Result<(), String> {
    match (team.format.as_str(), &team.league) {
        (FORMAT, None)
            if team
                .rows
                .iter()
                .all(|row| row.player_id.is_none() && row.number.is_none()) =>
        {
            return Ok(())
        }
        (FORMAT_V2, Some(info)) => {
            if !valid_id(&info.team_id)
                || info.display_name.trim().is_empty()
                || info.display_name.encode_utf16().count() > 64
                || info.display_name.chars().any(char::is_control)
                || !(2..=5).contains(&info.abbreviation.len())
                || !info
                    .abbreviation
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
                || !(1..=32).contains(&info.uniform_id.len())
                || !info.uniform_id.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-')
                })
                || !color(&info.primary_color)
                || !color(&info.secondary_color)
            {
                return Err(
                    "Check the league team ID, name, abbreviation, uniform and colors.".into(),
                );
            }
        }
        _ => {
            return Err(
                "Choose an original team sheet or a complete version 2 league sheet.".into(),
            )
        }
    }
    let mut ids = BTreeSet::new();
    for (i, row) in team.rows.iter().enumerate() {
        match (row.source.into(), &row.player_id) {
            (None, None) if row.number.is_none() => continue,
            (Some(_), Some(id)) if valid_id(id) && ids.insert(id) => (),
            _ => {
                return Err(format!(
                    "Check the unique league player ID at batting spot {}.",
                    i + 1
                ))
            }
        }
        if row
            .number
            .as_ref()
            .is_some_and(|n| !(1..=3).contains(&n.len()) || !n.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(format!(
                "Use one to three digits for the jersey number at batting spot {}.",
                i + 1
            ));
        }
    }
    Ok(())
}

pub(crate) fn validate_pair(away: &Team, home: &Team) -> Result<(), String> {
    match (&away.league, &home.league) {
        (None, None) => Ok(()),
        (Some(a), Some(h)) => {
            if a.team_id == h.team_id {
                return Err("Choose two different league teams.".into());
            }
            if away
                .rows
                .iter()
                .any(|a| home.rows.iter().any(|h| a.player_id == h.player_id))
            {
                return Err("A league player appears on both teams. Check the player IDs.".into());
            }
            Ok(())
        }
        _ => {
            Err("Enable league identities for both teams before building a league matchup.".into())
        }
    }
}

pub(super) fn export(
    folder: &Path,
    away: &Team,
    home: &Team,
    starting: &Value,
    hud_hash: &str,
) -> Result<(), String> {
    let (Some(a), Some(h)) = (&away.league, &home.league) else {
        return Ok(());
    };
    let broadcast = folder.join("Broadcast");
    fs::create_dir(&broadcast).map_err(message)?;
    let save_art = |info: &LeagueTeam, number: Option<&str>| -> Result<Value, String> {
        let png = art::draw(info, number)?;
        let digest = format!("{:x}", Sha256::digest(&png));
        let mut file = File::create(broadcast.join(format!("{digest}.png"))).map_err(message)?;
        file.write_all(&png).map_err(message)?;
        file.sync_all().map_err(message)?;
        Ok(Value::String(digest))
    };
    let mut used = BTreeSet::new();
    let mut side = |name: &str, team: &Team, info: &LeagueTeam| -> Result<Value, String> {
        let mut value = serde_json::to_value(info).map_err(message)?;
        let side = if name == "Away" {
            uniform::Kit::Away
        } else {
            uniform::Kit::Home
        };
        if team
            .rows
            .iter()
            .any(|r| r.source != 2 && team.fitted(r.source))
        {
            value["uniformId"] = json!(if name == "Away" {
                "fitted-away"
            } else {
                "fitted-home"
            });
        } else if team.fitted(2) && team.rows.iter().any(|r| r.source == 2) {
            value["uniformId"] = json!(if name == "Away" { "dk-away" } else { "dk-home" });
        } else if team.uniforms.iter().any(|u| u.kit == side) {
            value["uniformId"] = json!(side);
        } else if team.uniforms.iter().any(|u| u.kit == uniform::Kit::Shared) {
            value["uniformId"] = json!(uniform::Kit::Shared);
        }
        let mut players = Vec::with_capacity(9);
        for (i, row) in team.rows.iter().enumerate() {
            let entry = &starting[format!("{name} Roster {i}")];
            let slot = entry["CharID"].as_u64().ok_or("Missing Rio roster slot.")?;
            if slot >= 54 || !used.insert(slot) {
                return Err("Invalid or duplicate Rio roster slot.".into());
            }
            let label = row.label.trim();
            let mut player = json!({
                "playerId":row.player_id,
                "displayName": if label.is_empty(){format!("{} {}",api::pretty_name(row.source),i+1)}else{label.to_owned()},
                "charId":slot,"sourceCharId":row.source,
                "fieldingPosition":entry["Fielding Position"],
                "battingHand":entry["Batting Hand"],"fieldingHand":entry["Fielding Hand"],
                "captain":row.captain,"star":row.star
            });
            if let Some(number) = &row.number {
                player["number"] = json!(number);
            }
            players.push(player);
        }
        value["players"] = Value::Array(players);
        Ok(value)
    };
    let doc = json!({"format":"mssb-matchup-v1","isoSha256":starting["Clone Maker SHA256"],"hudSha256":hud_hash,
        "away":side("Away",away,a)?,"home":side("Home",home,h)?});
    write_manifest(folder, &doc)?;
    let mut with_art = doc;
    for (side, team, info) in [("away", away, a), ("home", home, h)] {
        let club = &mut with_art[side];
        club["logoSha256"] = save_art(info, None)?;
        for (player, row) in club["players"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(&team.rows)
        {
            if let Some(n) = &row.number {
                player["portraitSha256"] = save_art(info, Some(n))?;
            }
        }
    }
    write_manifest(&broadcast, &with_art)
}

fn write_manifest(folder: &Path, doc: &Value) -> Result<(), String> {
    let mut file = File::create(folder.join("matchup.mssb.json")).map_err(message)?;
    serde_json::to_writer_pretty(&mut file, doc).map_err(message)?;
    file.write_all(b"\n").map_err(message)?;
    file.sync_all().map_err(message)
}
