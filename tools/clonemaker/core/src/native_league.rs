//! Build the private native draft package from a Clone Maker league matchup.
use crate::{Error, binary::Dol, disc::Disc, jersey::Jersey, texture::Gpc};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

/// Every fitted pattern uses the game pool sized by the Rio league fork.
pub const SOURCES: &[usize] = &crate::jersey::SOURCES;
/// Maximum extra bytes for aligned texture panels and coordinate tables.
pub const MAX_MODEL_GROWTH: usize = 16 * 1024;

/// Check the growth limit and alignment used by the Rio actor pool.
pub fn valid_size(original: usize, fitted: usize) -> bool {
    fitted >= original
        && fitted - original <= MAX_MODEL_GROWTH
        && (fitted - original).is_multiple_of(32)
}

#[derive(Deserialize)]
struct Matchup {
    format: String,
    home: Club,
    away: Club,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Club {
    team_id: String,
    display_name: String,
    abbreviation: String,
    primary_color: String,
    secondary_color: String,
    players: Vec<Player>,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    player_id: String,
    display_name: String,
    number: String,
    source_char_id: usize,
}

fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            14 => c == b'4',
            19 => matches!(c, b'8' | b'9' | b'a' | b'b'),
            _ => c.is_ascii_hexdigit() && !c.is_ascii_uppercase(),
        })
}
fn color(s: &str) -> Result<[u8; 3], String> {
    let hex = s
        .strip_prefix('#')
        .filter(|x| x.len() == 6 && x.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Expected #RRGGBB")?;
    let [_, r, g, b] = u32::from_str_radix(hex, 16)
        .map_err(|e| e.to_string())?
        .to_be_bytes();
    Ok([r, g, b])
}
fn validate(m: &Matchup, artwork: &HashMap<String, PathBuf>) -> Result<(), String> {
    if m.format != "mssb-matchup-v1" || m.home.team_id == m.away.team_id {
        return Err("Use a league matchup with two different clubs".into());
    }
    let mut seen = HashSet::from([&m.home.team_id, &m.away.team_id]);
    for club in [&m.home, &m.away] {
        if !uuid(&club.team_id)
            || club.players.len() != 9
            || !(2..=5).contains(&club.abbreviation.len())
            || !club
                .abbreviation
                .bytes()
                .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit())
            || club.display_name.trim().is_empty()
        {
            return Err("Check club identity and all nine picks".into());
        }
        color(&club.primary_color)?;
        color(&club.secondary_color)?;
        for p in &club.players {
            if !uuid(&p.player_id)
                || !seen.insert(&p.player_id)
                || p.display_name.trim().is_empty()
                || p.display_name.chars().count() > 64
                || p.display_name.chars().any(char::is_control)
                || !(1..=3).contains(&p.number.len())
                || !p.number.bytes().all(|b| b.is_ascii_digit())
            {
                return Err(format!("Invalid or repeated player {}", p.display_name));
            }
            if p.source_char_id >= crate::constants::CHAR_NAMES.len()
                || (!SOURCES.contains(&p.source_char_id) && !artwork.contains_key(&p.player_id))
            {
                return Err(format!(
                    "No native draft pattern for {} (character {}). Use Fast Reset or choose a compatible character.",
                    p.display_name, p.source_char_id
                ));
            }
        }
    }
    Ok(())
}

/// Fit both roster views for a private Rio draft. Leave the retail disc unchanged.
pub fn export(image: &Path, manifest: &Path, output: &Path) -> crate::Result<()> {
    export_with_artwork(image, manifest, output, &HashMap::new())
}

/// Resolve checked Studio folders by permanent player ID. Use the fitted pattern for unpainted players.
pub fn export_with_artwork(
    image: &Path,
    manifest: &Path,
    output: &Path,
    artwork: &HashMap<String, PathBuf>,
) -> crate::Result<()> {
    let m: Matchup = serde_json::from_slice(&fs::read(manifest)?)
        .map_err(|e| Error::new(format!("Invalid league matchup: {e}")))?;
    validate(&m, artwork).map_err(Error::new)?;
    if output.try_exists()? {
        return Err(Error::new("Choose a new output directory".into()));
    }
    let stage = tempfile::tempdir_in(
        output
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?;
    let dir = stage.path();
    let disc = Disc::iso(image)?;
    let dol = Dol::new(disc.system("main.dol")?)?;
    let clubs = [m.home, m.away];
    let mut sources = HashMap::new();
    for (t, club) in clubs.iter().enumerate() {
        for (i, p) in club.players.iter().enumerate() {
            let c = p.source_char_id;
            let jersey = Jersey {
                home: t == 0,
                primary: color(&club.primary_color).map_err(Error::new)?,
                secondary: color(&club.secondary_color).map_err(Error::new)?,
                number: p.number.clone(),
            };
            if let std::collections::hash_map::Entry::Vacant(entry) = sources.entry(c) {
                let views = [
                    ("near", Gpc::new(disc.effective_body(&dol, c)?)?),
                    ("far", Gpc::new(disc.load_subfile(&dol, c * 19 + 1)?)?),
                ];
                for (view, source) in &views {
                    fs::write(dir.join(format!("source-{c}.{view}")), &source.data)?;
                }
                entry.insert(views);
            }
            let body = &sources[&c][0].1;
            let painted = artwork
                .get(&p.player_id)
                .map(|dir| {
                    crate::custom_textures::Painted::load(
                        dir,
                        body,
                        crate::constants::CHAR_NAMES[c],
                    )
                })
                .transpose()?;
            for (view, source) in &sources[&c] {
                let mut model = source.clone();
                if let Some(paint) = &painted {
                    paint.paint(body, source, &mut model)?;
                    if model.data == source.data {
                        return Err(Error::new(format!(
                            "{} has no visible texture change in the {view} model. Edit a Studio texture shared by both views.",
                            p.display_name
                        )));
                    }
                } else {
                    jersey.apply(c, &mut model)?;
                }
                model.check()?;
                if !valid_size(source.data.len(), model.data.len()) {
                    return Err(Error::new(format!(
                        "Invalid {view} model growth for character {c}"
                    )));
                }
                fs::write(dir.join(format!("{t}-{i}.{view}")), model.data)?;
            }
        }
    }
    fs::write(
        dir.join("league.json"),
        serde_json::to_vec(&serde_json::json!({"format":"mssb-native-league-v1","teams":clubs}))
            .map_err(|e| Error::new(e.to_string()))?,
    )?;
    fs::rename(dir, output)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires the original USA ISO at MSSB_TOURNAMENT_BASE"]
    fn native_patterns_fit_pool_budget() {
        let image = std::path::PathBuf::from(std::env::var_os("MSSB_TOURNAMENT_BASE").unwrap());
        let disc = Disc::iso(&image).unwrap();
        let dol = Dol::new(disc.system("main.dol").unwrap()).unwrap();
        let jersey = Jersey {
            home: true,
            primary: [20, 60, 80],
            secondary: [190, 210, 25],
            number: "07".into(),
        };
        let mut expanded = Vec::new();
        for c in crate::jersey::SOURCES {
            let mut grew = false;
            for data in [
                disc.effective_body(&dol, c).unwrap(),
                disc.load_subfile(&dol, c * 19 + 1).unwrap(),
            ] {
                let mut model = Gpc::new(data.clone()).unwrap();
                jersey.apply(c, &mut model).unwrap();
                let n = model.data.len();
                assert!(valid_size(data.len(), n));
                let rebuilt = Gpc::new(model.data).unwrap();
                rebuilt.check().unwrap();
                grew |= n > data.len();
            }
            if grew {
                expanded.push(c);
            }
        }
        assert_eq!(expanded, [1, 5, 15, 29, 37, 39]);
    }

    #[test]
    fn model_growth_is_aligned_and_bounded() {
        assert!(valid_size(127612, 129884));
        assert!(valid_size(153396, 156564));
        assert!(valid_size(68448, 68448));
        assert!(!valid_size(68448, 68447));
        assert!(!valid_size(68448, 68449));
        assert!(!valid_size(68448, 68448 + MAX_MODEL_GROWTH + 32));
    }

    #[test]
    fn rejects_invalid_ids_and_colors() {
        assert!(uuid("5e00b2c3-08ac-4393-93f3-48d4b44e1734"));
        assert!(!uuid("native-dk-07"));
        assert_eq!(color("#0AfF21").unwrap(), [10, 255, 33]);
        assert!(color("123456").is_err());
    }
}

#[cfg(test)]
mod roster_tests {
    use super::*;

    fn club(team: usize) -> Club {
        Club {
            team_id: format!("dd034d7e-9dc9-457e-a16f-b88d5ca2b65{team}"),
            display_name: format!("Club {team}"),
            abbreviation: format!("C{team}"),
            primary_color: "#123456".into(),
            secondary_color: "#ffffff".into(),
            players: (0..9)
                .map(|n| Player {
                    player_id: format!("aba833ca-259e-46b8-a70e-55ce53e213{team}{n}"),
                    display_name: format!("Player {n}"),
                    number: format!("{n:02}"),
                    source_char_id: 2,
                })
                .collect(),
        }
    }

    fn matchup() -> Matchup {
        Matchup {
            format: "mssb-matchup-v1".into(),
            home: club(0),
            away: club(1),
        }
    }

    #[test]
    #[ignore = "requires the original USA ISO at MSSB_TOURNAMENT_BASE"]
    fn painted_native_rosters_cover_every_character() {
        use crate::{
            constants::CHAR_NAMES,
            custom_textures::{file_name, write_png},
        };
        let image = PathBuf::from(std::env::var_os("MSSB_TOURNAMENT_BASE").unwrap());
        let disc = Disc::iso(&image).unwrap();
        let dol = Dol::new(disc.system("main.dol").unwrap()).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let output = std::env::var_os("MSSB_TEST_NATIVE_MATRIX")
            .map(PathBuf::from)
            .unwrap_or_else(|| temp.path().to_owned());
        assert_eq!(CHAR_NAMES.len(), 54);
        for group in 0..3 {
            // Keep a captain in the first slot of each club.
            let character = |i: usize| (i % 9) * 6 + (i / 9) * 3 + group;
            let mut m = matchup();
            let mut art = HashMap::new();
            for (i, p) in m
                .home
                .players
                .iter_mut()
                .chain(&mut m.away.players)
                .enumerate()
            {
                let c = character(i);
                p.source_char_id = c;
                let model = Gpc::new(disc.effective_body(&dol, c).unwrap()).unwrap();
                let t = &model.textures[0];
                let dir = temp.path().join(c.to_string());
                fs::create_dir(&dir).unwrap();
                let pixels = [35 + c as u8, 46, 175, 255].repeat(t.w * t.h);
                write_png(&dir.join(file_name(t)), t.w, t.h, &pixels).unwrap();
                art.insert(p.player_id.clone(), dir);
            }
            let manifest = temp.path().join("matchup.json");
            fs::write(
                &manifest,
                serde_json::to_vec(
                    &serde_json::json!({"format":m.format,"home":m.home,"away":m.away}),
                )
                .unwrap(),
            )
            .unwrap();
            let models = output.join(format!("group-{group}"));
            export_with_artwork(&image, &manifest, &models, &art).unwrap();
            for i in 0..18 {
                let c = character(i);
                for view in ["near", "far"] {
                    let source = fs::read(models.join(format!("source-{c}.{view}"))).unwrap();
                    let kit = fs::read(models.join(format!("{}-{}.{view}", i / 9, i % 9))).unwrap();
                    assert!(source != kit, "{c} {view}");
                    assert_eq!(source.len(), kit.len());
                    Gpc::new(kit).unwrap().check().unwrap();
                }
            }
        }
    }

    #[test]
    fn repeated_character_and_number_do_not_merge_players() {
        let mut m = matchup();
        validate(&m, &HashMap::new()).unwrap();
        m.away.players[7]
            .player_id
            .clone_from(&m.home.players[7].player_id);
        assert!(validate(&m, &HashMap::new()).is_err());
    }

    #[test]
    fn incomplete_and_unfitted_clubs_fail_before_export() {
        let mut m = matchup();
        m.home.players[5].source_char_id = 0;
        assert!(validate(&m, &HashMap::new()).is_err());
        m.home.players[5].source_char_id = 1;
        validate(&m, &HashMap::new()).unwrap();
        m.home.players[5].source_char_id = 38;
        validate(&m, &HashMap::new()).unwrap();
        m.away.players.pop();
        assert!(validate(&m, &HashMap::new()).is_err());
    }
}
