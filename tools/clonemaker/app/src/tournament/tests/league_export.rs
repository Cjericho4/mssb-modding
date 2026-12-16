use super::*;

fn enrolled(name: &str, start: usize) -> Team {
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
