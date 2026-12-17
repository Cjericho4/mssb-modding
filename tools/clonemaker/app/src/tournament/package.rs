use super::*;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlayerPackage<T = Team> {
    format: String,
    away: T,
    home: T,
    broadcast_sha256: String,
}

impl PlayerPackage {
    pub(crate) fn into_game(self) -> Result<(Team, Team, String), String> {
        if self.format != "mssb-league-game-v1"
            || self.away.league.is_none()
            || self.home.league.is_none()
            || self.broadcast_sha256.len() != 64
            || !self
                .broadcast_sha256
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        {
            return Err("Choose the original Players.league.json from the organizer.".into());
        }
        validate(&self.away)?;
        validate(&self.home)?;
        league::validate_pair(&self.away, &self.home)?;
        Ok((self.away, self.home, self.broadcast_sha256))
    }
}

pub(super) fn finish(
    stage: &Path,
    away: &Team,
    home: &Team,
    expected: Option<&str>,
) -> Result<Option<String>, String> {
    if away.league.is_none() && expected.is_none() {
        return Ok(None);
    }
    let path = stage.join("Broadcast/matchup.mssb.json");
    let actual = hash(&mut File::open(path).map_err(message)?)?;
    if let Some(digest) = expected {
        if digest != actual {
            return Err("The game, lineup or broadcast artwork differs from the organizer's build. Get the original player file and use the same Clone Maker version. No game was published.".into());
        }
    }
    let package = PlayerPackage {
        format: "mssb-league-game-v1".into(),
        away,
        home,
        broadcast_sha256: actual.clone(),
    };
    let mut out = File::create(stage.join("Players.league.json")).map_err(message)?;
    serde_json::to_writer(&mut out, &package).map_err(message)?;
    out.sync_all().map_err(message)?;
    Ok(Some(actual))
}
