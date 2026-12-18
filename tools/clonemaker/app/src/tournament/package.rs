use super::*;

const STANDARD: &str = "mssb-league-game-v1";
const NATIVE: &str = "mssb-native-game-v1";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PlayerPackage<T = Team> {
    format: String,
    away: T,
    home: T,
    broadcast_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    native_sha256: Option<String>,
}

pub(crate) enum BuildPlan {
    Standard,
    Native,
    Verify {
        broadcast: String,
        native: Option<String>,
    },
}

impl BuildPlan {
    pub(super) fn native(&self) -> bool {
        matches!(
            self,
            Self::Native
                | Self::Verify {
                    native: Some(_),
                    ..
                }
        )
    }

    pub(crate) fn validate_teams(&self, away: &Team, home: &Team) -> Result<(), String> {
        validate(away)?;
        validate(home)?;
        league::validate_pair(away, home)?;
        if away.player.trim() == home.player.trim() {
            return Err("Choose two different human Rio lobby names.".into());
        }
        if self.native() {
            for (side, team, kit) in [
                ("Away", away, uniform::Kit::Away),
                ("Home", home, uniform::Kit::Home),
            ] {
                if team.league.is_none() {
                    return Err("Set up league IDs for both teams before a native draft.".into());
                }
                for (i, row) in team.rows.iter().enumerate() {
                    let spot = i + 1;
                    let painted = !row.textures.is_empty()
                        || team.uniforms.iter().any(|u| {
                            u.source == row.source
                                && (u.kit == uniform::Kit::Shared || u.kit == kit)
                        });
                    if !painted && !mssb_clone_core::native_league::SOURCES.contains(&row.source) {
                        return Err(format!("{side} batter {spot} has no native draft pattern for {}. Add a painted uniform for this side or select a fitted character.", api::pretty_name(row.source)));
                    }
                    if row.number.is_none() {
                        return Err(format!(
                            "Set a jersey number for {side} batter {spot} in League setup."
                        ));
                    }
                }
            }
        }
        Ok(())
    }
}

fn valid_digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

impl PlayerPackage {
    pub(crate) fn into_game(self) -> Result<(Team, Team, BuildPlan), String> {
        let valid = match (self.format.as_str(), &self.native_sha256) {
            (STANDARD, None) => true,
            (NATIVE, Some(hash)) => valid_digest(hash),
            _ => false,
        };
        if !valid
            || self.away.league.is_none()
            || self.home.league.is_none()
            || !valid_digest(&self.broadcast_sha256)
        {
            return Err("Choose the original Players.league.json from the organizer.".into());
        }
        let plan = BuildPlan::Verify {
            broadcast: self.broadcast_sha256,
            native: self.native_sha256,
        };
        plan.validate_teams(&self.away, &self.home)?;
        Ok((self.away, self.home, plan))
    }
}

// Rio's NativePackage.h hashes length-prefixed files in loader order, once per source view.
pub(super) fn fingerprint(models: &Path, home: &Team, away: &Team) -> Result<String, String> {
    let mut digest = Sha256::new();
    let mut add = |name: &str, limit: usize| -> Result<usize, String> {
        let bytes = fs::read(models.join(name)).map_err(message)?;
        let len = bytes.len();
        if !(20..=limit).contains(&len) {
            return Err(format!(
                "Rio cannot load {name}. Check the native package size."
            ));
        }
        digest.update((len as u32).to_le_bytes());
        digest.update(bytes);
        Ok(len)
    };
    add("league.json", 65536)?;
    let mut sizes = BTreeMap::new();
    for (t, team) in [home, away].iter().enumerate() {
        for (i, row) in team.rows.iter().enumerate() {
            let c = row.source;
            for view in ["far", "near"] {
                let size = match sizes.entry((c, view)) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        *entry.insert(add(&format!("source-{c}.{view}"), 1024 * 1024)?)
                    }
                    std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
                };
                let fitted = add(
                    &format!("{t}-{i}.{view}"),
                    size + mssb_clone_core::native_league::MAX_MODEL_GROWTH,
                )?;
                if !mssb_clone_core::native_league::valid_size(size, fitted) {
                    return Err("Native model size differs from its source.".into());
                }
            }
        }
    }
    Ok(format!("{:x}", digest.finalize()))
}

pub(super) fn finish(
    stage: &Path,
    away: &Team,
    home: &Team,
    plan: &BuildPlan,
) -> Result<(Option<String>, Option<String>), String> {
    if away.league.is_none() {
        return Ok((None, None));
    }
    let path = stage.join("Broadcast/matchup.mssb.json");
    let actual = hash(&mut File::open(path).map_err(message)?)?;
    let native_sha256 = plan
        .native()
        .then(|| fingerprint(&stage.join("models"), home, away))
        .transpose()?;
    if let BuildPlan::Verify { broadcast, native } = plan {
        if *broadcast != actual {
            return Err("The game, lineup or broadcast artwork differs from the organizer's build. Get the original player file and use the same Clone Maker version. No game was published.".into());
        }
        if *native != native_sha256 {
            return Err("The native package differs from the organizer's build. Use the original player file and the same Clone Maker version. No game was published.".into());
        }
    }
    let package = PlayerPackage {
        format: if plan.native() { NATIVE } else { STANDARD }.into(),
        away,
        home,
        broadcast_sha256: actual.clone(),
        native_sha256: native_sha256.clone(),
    };
    let mut out = File::create(stage.join("Players.league.json")).map_err(message)?;
    serde_json::to_writer(&mut out, &package).map_err(message)?;
    out.sync_all().map_err(message)?;
    Ok((Some(actual), native_sha256))
}
