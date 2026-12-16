use super::*;

pub(super) fn enrolled(name: &str, start: usize) -> Team {
    let mut doc = serde_json::to_value(team(name, [2; 9])).unwrap();
    doc["format"] = json!(league::FORMAT_V2);
    doc["league"] = json!({
        "teamId":format!("11111111-1234-4567-890a-{start:012}"),
        "displayName": name,"abbreviation":"ABC","uniformId":"home",
        "primaryColor":"#123456","secondaryColor":"#ffffff"
    });
    for i in 0..9 {
        doc["rows"][i]["playerId"] = json!(format!("22222222-1234-4567-890a-{:012}", start + i));
        doc["rows"][i]["number"] = json!(format!("{i:02}"));
    }
    let sheet = portable_sheet(serde_json::from_value(doc).unwrap()).unwrap();
    serde_json::from_value(serde_json::to_value(sheet).unwrap()).unwrap()
}

#[test]
fn only_complete_distinct_identities_can_form_a_league_game() {
    let mut away = enrolled("Away", 0);
    let mut home = enrolled("Home", 9);
    validate(&away).unwrap();
    league::validate_pair(&away, &home).unwrap();
    assert!(league::validate_pair(&away, &away).is_err());
    assert!(league::validate_pair(&away, &team("Home", [2; 9])).is_err());
    home.rows[2].player_id = away.rows[1].player_id.clone();
    assert!(league::validate_pair(&away, &home).is_err());
    away.rows[3].player_id = away.rows[1].player_id.clone();
    assert!(validate(&away).is_err());
    away.rows[3].player_id = None;
    assert!(validate(&away).is_err());
}

#[test]
fn exported_ids_follow_players_and_match_the_starting_hud() {
    let mut away = enrolled("Away", 0);
    let home = enrolled("Home", 9);
    let id = away.rows[1].player_id.clone().unwrap();
    away.rows.swap(1, 4);
    away.rows[4].label = "Renamed".into();
    away.rows[4].source = 1;
    let slots: Vec<_> = (0..18).rev().collect();
    let hands = vec![[1, 0]; 54];
    let start = hud(&away, &home, &slots, &hands, BASE_SHA256);
    let bytes = encode_rio_matchup(start.clone()).unwrap();
    let digest = format!("{:x}", Sha256::digest(&bytes));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("matchup.mssb.json");
    let regular = team("Legacy", [2; 9]);
    league::export(dir.path(), &regular, &regular, &start, &digest).unwrap();
    assert!(!path.exists());
    league::export(dir.path(), &away, &home, &start, &digest).unwrap();
    let doc: Value = serde_json::from_reader(File::open(path).unwrap()).unwrap();
    assert_eq!(doc["hudSha256"], digest);
    assert_eq!(doc["isoSha256"], BASE_SHA256);
    let player = &doc["away"]["players"][4];
    assert_eq!(player["displayName"], "Renamed");
    assert_eq!(player["playerId"], id);
    assert_eq!(player["number"], "01");
    assert_eq!(player["sourceCharId"], 1);
    assert_eq!(player["charId"], 13);
    assert_eq!(player["battingHand"], 1);
    assert!(!bytes.contains("playerId"));
    assert!(doc["home"].get("player").is_none());
}

#[test]
fn team_and_side_layers_survive_export_and_player_overrides_win() {
    use uniform::{Kit, Uniform};
    let mut team = enrolled("Away", 0);
    let paint = |kit, shade: u8| {
        let pixels = [shade, 0, 128, 255].repeat(128 * 128);
        let png = custom_textures::rgba_png(128, 128, &pixels).unwrap();
        Uniform {
            kit,
            source: 2,
            textures: BTreeMap::from([("t08_128x128.png".into(), STANDARD.encode(png))]),
        }
    };
    team.uniforms = vec![paint(Kit::Home, 50), paint(Kit::Shared, 20)];
    team.rows[2].textures = paint(Kit::Shared, 90).textures;
    let saved =
        portable_sheet(serde_json::from_value(serde_json::to_value(team).unwrap()).unwrap())
            .unwrap();
    let mut team: Team = serde_json::from_value(serde_json::to_value(saved).unwrap()).unwrap();
    let home = uniform::resolve(&team, Kit::Home).unwrap();
    let away = uniform::resolve(&team, Kit::Away).unwrap();
    assert_eq!(home[0].textures, team.uniforms[0].textures);
    assert_eq!(away[1].textures, team.uniforms[1].textures);
    assert_eq!(away[2].textures, home[2].textures);
    assert_ne!(home[2].textures, home[0].textures);
    assert!(team.rows[0].textures.is_empty());
    team.uniforms.push(paint(Kit::Home, 9));
    assert!(validate(&team).is_err());
}
