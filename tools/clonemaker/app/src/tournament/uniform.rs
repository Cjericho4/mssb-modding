use super::*;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kit {
    Shared,
    Away,
    Home,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Uniform {
    pub(super) kit: Kit,
    pub(super) source: usize,
    pub(super) textures: BTreeMap<String, String>,
}

pub(super) fn validate<S>(team: &Team<S>) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for item in &team.uniforms {
        if team.league.is_none()
            || item.source >= 54
            || item.textures.is_empty()
            || !seen.insert((item.kit, item.source))
        {
            return Err("Use one painted folder per league uniform and character.".into());
        }
    }
    Ok(())
}

pub(super) fn resolve(team: &Team, side: Kit) -> Result<Vec<Batter>, String> {
    let mut rows = team.rows.clone();
    for row in &mut rows {
        let mut merged = BTreeMap::new();
        for kit in [Kit::Shared, side] {
            if let Some(item) = team
                .uniforms
                .iter()
                .find(|item| item.kit == kit && item.source == row.source)
            {
                merged.extend(item.textures.clone());
            }
        }
        merged.append(&mut row.textures);
        if merged.len() > 64 {
            return Err("Use at most 64 combined textures per player.".into());
        }
        row.textures = merged;
    }
    Ok(rows)
}
