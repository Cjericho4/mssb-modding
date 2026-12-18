use super::package::{finish, BuildPlan, PlayerPackage};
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
    assert!(!dir.path().join("Broadcast").exists());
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

#[test]
fn broadcast_contains_only_verified_art_and_manifest() {
    let mut away = enrolled("Away", 0);
    let home = enrolled("Home", 10);
    away.rows[0].number = None;
    away.rows[1].number = Some("007".into());
    away.rows[2].number = Some("8".into());
    away.rows[3].number = Some("8".into());
    let start = hud(
        &away,
        &home,
        &(0..18).collect::<Vec<_>>(),
        &[[1, 0]; 54],
        BASE_SHA256,
    );
    let digest = format!(
        "{:x}",
        Sha256::digest(encode_rio_matchup(start.clone()).unwrap())
    );
    let dir = tempfile::tempdir().unwrap();
    league::export(dir.path(), &away, &home, &start, &digest).unwrap();
    let load = |folder: &Path| -> Value {
        serde_json::from_reader(File::open(folder.join("matchup.mssb.json")).unwrap()).unwrap()
    };
    let folder = dir.path().join("Broadcast");
    let mut broadcast = load(&folder);
    assert!(broadcast["away"]["players"][0]
        .get("portraitSha256")
        .is_none());
    let mut keys = BTreeSet::new();
    for side in ["home", "away"] {
        let club = &mut broadcast[side];
        keys.insert(
            club.as_object_mut()
                .unwrap()
                .remove("logoSha256")
                .unwrap()
                .as_str()
                .unwrap()
                .to_string(),
        );
        for row in club["players"].as_array_mut().unwrap() {
            if row.get("number").is_some() {
                keys.insert(
                    row.as_object_mut()
                        .unwrap()
                        .remove("portraitSha256")
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .to_string(),
                );
            }
        }
    }
    assert_eq!(load(dir.path()), broadcast);
    assert_eq!(keys.len() + 1, fs::read_dir(&folder).unwrap().count());
    for key in keys {
        let path = folder.join(format!("{key}.png"));
        assert_eq!(
            format!("{:x}", Sha256::digest(fs::read(&path).unwrap())),
            key
        );
        let (w, h, rgba) = custom_textures::read_png(&path).unwrap();
        assert_eq!((w, h), (256, 256));
        assert_eq!(rgba[3], 0);
        assert_eq!(rgba[(128 * 256 + 128) * 4 + 3], 255);
    }
}

#[test]
fn fitted_dks_have_private_slots_and_keep_their_numbers() {
    let mut away = enrolled("Away", 0);
    let mut home = enrolled("Home", 9);
    away.dk_jerseys = true;
    home.dk_jerseys = true;
    away.rows.swap(1, 5);
    let rows: Vec<_> = away.rows.iter().chain(&home.rows).collect();
    let jerseys: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| league::jersey(if i < 9 { &away } else { &home }, r, i >= 9).unwrap())
        .collect();
    let donors = BTreeMap::from([(2, (0..54).collect())]);
    let slots = plan_with_jerseys(&rows, &donors, &jerseys).unwrap();
    assert!(!slots.contains(&2));
    assert_eq!(slots.iter().collect::<BTreeSet<_>>().len(), 18);
    assert_eq!(jerseys[5].as_ref().unwrap().number, "01");
    assert_eq!(jerseys[5].as_ref().unwrap().primary, [18, 52, 86]);
    assert!(!jerseys[5].as_ref().unwrap().home);
    assert!(jerseys[9].as_ref().unwrap().home);
    let start = hud(&away, &home, &slots, &[[1, 0]; 54], BASE_SHA256);
    let dir = tempfile::tempdir().unwrap();
    league::export(dir.path(), &away, &home, &start, BASE_SHA256).unwrap();
    let doc: Value =
        serde_json::from_reader(File::open(dir.path().join("matchup.mssb.json")).unwrap()).unwrap();
    assert_eq!(doc["away"]["uniformId"], "dk-away");
    assert_eq!(doc["home"]["uniformId"], "dk-home");
    assert_eq!(doc["away"]["players"][5]["number"], "01");
    away.rows[1].number = None;
    assert!(validate(&away).is_err());
    assert!(league::jersey(&away, &away.rows[1], false).is_err());
    away.rows[1].source = 1;
    assert!(league::jersey(&away, &away.rows[1], false)
        .unwrap()
        .is_none());
}

pub(super) fn mixed_team(name: &str, start: usize) -> Team {
    let mut team = enrolled(name, start);
    team.fitted_jerseys = vec![1, 2, 5, 15, 29, 37, 38, 39];
    for (i, source) in [2, 2, 38, 37, 1, 5, 15, 29, 39].into_iter().enumerate() {
        team.rows[i].source = source;
        team.rows[i].captain = i == 4;
        team.rows[i].number = Some(format!("{:02}", start + i));
    }
    team
}

#[test]
fn mixed_fitted_lineup_preserves_ids_numbers_and_captain() {
    let mut team = mixed_team("Home", 0);
    let sheet =
        portable_sheet(serde_json::from_value(serde_json::to_value(&team).unwrap()).unwrap())
            .unwrap();
    let restored: Team = serde_json::from_value(serde_json::to_value(sheet).unwrap()).unwrap();
    validate(&restored).unwrap();
    let rows: Vec<_> = restored.rows.iter().collect();
    let jerseys: Vec<_> = rows
        .iter()
        .map(|r| league::jersey(&restored, r, true).unwrap())
        .collect();
    let donors = restored
        .fitted_jerseys
        .iter()
        .map(|&id| (id, (0..54).collect()))
        .collect();
    let slots = plan_with_jerseys(&rows, &donors, &jerseys).unwrap();
    assert_eq!(slots.iter().collect::<BTreeSet<_>>().len(), 9);
    assert!(CAPTAINS.contains(&slots[4]));
    for (i, shirt) in jerseys.into_iter().enumerate() {
        assert!(!team.fitted(slots[i]));
        assert_eq!(shirt.unwrap().number, format!("{i:02}"));
        assert_eq!(team.rows[i].player_id, rows[i].player_id);
    }
    team.fitted_jerseys.push(0);
    assert!(validate(&team).is_err());
    team.fitted_jerseys.pop();
    team.dk_jerseys = true;
    assert!(validate(&team).is_err());
    team.dk_jerseys = false;
    team.rows[3].number = None;
    assert!(validate(&team).is_err());
}

#[test]
fn verify_the_manifest_before_publishing_the_game() {
    let away = enrolled("Visitors", 0);
    let home = enrolled("Hosts", 9);
    let dir = tempfile::tempdir().unwrap();
    let stage = dir.path();
    let folder = stage.join("Broadcast");
    fs::create_dir(&folder).unwrap();
    let manifest = folder.join("matchup.mssb.json");
    fs::write(&manifest, b"original").unwrap();
    let digest = finish(stage, &away, &home, &BuildPlan::Standard)
        .unwrap()
        .0
        .unwrap();
    let bytes = fs::read(stage.join("Players.league.json")).unwrap();
    let package: PlayerPackage = serde_json::from_slice(&bytes).unwrap();
    let (a, h, expected) = package.into_game().unwrap();
    assert!(
        matches!(&expected, BuildPlan::Verify {broadcast, native:None} if *broadcast == digest)
    );
    assert_eq!(a.rows[0].player_id, away.rows[0].player_id);
    assert_eq!(h.rows[8].number, home.rows[8].number);
    assert_eq!(
        finish(stage, &a, &h, &expected).unwrap(),
        (Some(digest), None)
    );
    fs::write(&manifest, b"other").unwrap();
    assert!(finish(stage, &a, &h, &expected).is_err());
    for field in ["broadcastSha256", "format"] {
        let mut invalid: Value = serde_json::from_slice(&bytes).unwrap();
        invalid[field] = json!("");
        let package: PlayerPackage = serde_json::from_value(invalid).unwrap();
        assert!(package.into_game().is_err());
    }
}

#[test]
#[ignore = "requires a local clean disc and an organizer's player file"]
fn rebuild_player_package() {
    let env = |key: &str| PathBuf::from(std::env::var_os(key).expect(key));
    let package: PlayerPackage =
        serde_json::from_reader(File::open(env("MSSB_PLAYER_PACKAGE")).unwrap()).unwrap();
    let (away, home, expected) = package.into_game().unwrap();
    let out = env("MSSB_PLAYER_OUTPUT");
    let base = env("MSSB_TOURNAMENT_BASE");
    let result = build(&away, &home, &base, &out, &expected, |_| {}).unwrap();
    let BuildPlan::Verify { broadcast, native } = expected else {
        panic!()
    };
    assert_eq!(result.broadcast_sha256.as_ref(), Some(&broadcast));
    assert_eq!(result.native_sha256, native);
    let mismatch = if native.is_some() {
        BuildPlan::Verify {
            broadcast,
            native: Some("0".repeat(64)),
        }
    } else {
        BuildPlan::Verify {
            broadcast: "0".repeat(64),
            native: None,
        }
    };
    let wrong = out.with_file_name("rejected-game");
    assert!(!wrong.exists());
    assert!(build(&away, &home, &base, &wrong, &mismatch, |_| {})
        .err()
        .unwrap()
        .contains("differs"));
    assert!(!wrong.exists());
}

#[test]
fn native_draft_preflight_runs_before_disc_access() {
    let away = enrolled("Visitors", 0);
    let mut home = enrolled("Hosts", 9);
    BuildPlan::Native.validate_teams(&away, &home).unwrap();
    assert!(BuildPlan::Native
        .validate_teams(&team("A", [2; 9]), &team("B", [2; 9]))
        .is_err());
    home.rows[4].number = None;
    assert!(BuildPlan::Native
        .validate_teams(&away, &home)
        .unwrap_err()
        .contains("Home batter 5"));
    home.rows[4].number = Some("007".into());
    home.rows[4].source = 0;
    BuildPlan::Standard.validate_teams(&away, &home).unwrap();
    let error = BuildPlan::Native.validate_teams(&away, &home).unwrap_err();
    assert!(error.contains("Mario") && error.contains("Home batter 5"));
}

fn mario_paint(rgb: [u8; 3]) -> BTreeMap<String, String> {
    let [r, g, b] = rgb;
    let png = custom_textures::rgba_png(16, 16, &[r, g, b, 255].repeat(16 * 16)).unwrap();
    BTreeMap::from([("t00_16x16.png".into(), STANDARD.encode(png))])
}

#[test]
fn native_paint_requires_the_correct_side_or_player() {
    let away = enrolled("Visitors", 0);
    let mut home = enrolled("Hosts", 9);
    home.rows[4].source = 0;
    home.uniforms.push(uniform::Uniform {
        kit: uniform::Kit::Away,
        source: 0,
        textures: mario_paint([25, 55, 100]),
    });
    assert!(BuildPlan::Native.validate_teams(&away, &home).is_err());
    home.uniforms[0].kit = uniform::Kit::Home;
    BuildPlan::Native.validate_teams(&away, &home).unwrap();
    home.uniforms.clear();
    home.rows[4].textures = mario_paint([140, 60, 80]);
    BuildPlan::Native.validate_teams(&away, &home).unwrap();
}

#[test]
#[ignore = "requires the original USA ISO at MSSB_TOURNAMENT_BASE"]
fn painted_native_matchup_keeps_individual_overrides() {
    let away = enrolled("Visitors", 0);
    let mut home = enrolled("Hosts", 9);
    home.rows[4].source = 0;
    home.rows[5].source = 0;
    home.uniforms.push(uniform::Uniform {
        kit: uniform::Kit::Shared,
        source: 0,
        textures: mario_paint([25, 55, 100]),
    });
    home.rows[5].textures = mario_paint([190, 56, 80]);
    let temp = tempfile::tempdir().unwrap();
    let base = PathBuf::from(std::env::var_os("MSSB_TOURNAMENT_BASE").unwrap());
    let output = temp.path().join("matchup");
    build(&away, &home, &base, &output, &BuildPlan::Native, |_| {}).unwrap();
    for view in ["near", "far"] {
        let model = |key: &str| fs::read(output.join(format!("models/{key}.{view}"))).unwrap();
        let stock = model("source-0");
        let team = model("0-4");
        let player = model("0-5");
        assert!(team != stock && player != stock && team != player);
    }
}

#[test]
fn native_player_file_checks_every_view_and_requires_the_native_digest() {
    let away = enrolled("Visitors", 0);
    let home = enrolled("Hosts", 9);
    let dir = tempfile::tempdir().unwrap();
    let stage = dir.path();
    let models = stage.join("models");
    fs::create_dir(&models).unwrap();
    fs::create_dir(stage.join("Broadcast")).unwrap();
    fs::write(stage.join("Broadcast/matchup.mssb.json"), b"manifest").unwrap();
    let mut bytes = Vec::new();
    let mut write = |file: &str, n: u8| {
        let data = [n; 32];
        fs::write(models.join(file), data).unwrap();
        bytes.extend(32u32.to_le_bytes());
        bytes.extend(data);
    };
    write("league.json", 0);
    for i in 0..18 {
        for (j, ext) in ["far", "near"].iter().enumerate() {
            if i == 0 {
                write(&format!("source-2.{ext}"), j as u8 + 1);
            }
            write(&format!("{}-{}.{ext}", i / 9, i % 9), (3 + i * 2 + j) as u8);
        }
    }
    let (broadcast, native) = finish(stage, &away, &home, &BuildPlan::Native).unwrap();
    assert_eq!(native, Some(format!("{:x}", Sha256::digest(&bytes))));
    let path = stage.join("Players.league.json");
    let doc: Value = serde_json::from_reader(File::open(&path).unwrap()).unwrap();
    assert_eq!(doc["format"], "mssb-native-game-v1");
    assert_eq!(doc["nativeSha256"], json!(native));
    let package: PlayerPackage = serde_json::from_value(doc.clone()).unwrap();
    let (a, h, plan) = package.into_game().unwrap();
    assert_eq!(finish(stage, &a, &h, &plan).unwrap(), (broadcast, native));
    for (field, value) in [
        ("nativeSha256", Value::Null),
        ("nativeSha256", json!("x".repeat(64))),
        ("format", json!("mssb-league-game-v1")),
    ] {
        let mut bad = doc.clone();
        bad[field] = value;
        let file: PlayerPackage = serde_json::from_value(bad).unwrap();
        assert!(file.into_game().is_err());
    }
    fs::write(models.join("1-8.near"), [0; 32]).unwrap();
    assert!(finish(stage, &a, &h, &plan)
        .unwrap_err()
        .contains("native package differs"));
}

#[test]
#[ignore = "requires the local painted model matrix and the Rio NativeDraftTest binary"]
fn rio_checks_the_painted_rosters() {
    let root = PathBuf::from(std::env::var_os("MSSB_TEST_NATIVE_MATRIX").unwrap());
    let loader = PathBuf::from(std::env::var_os("MSSB_TEST_RIO_LOADER").unwrap());
    let mut seen = BTreeSet::new();
    for group in 0..3 {
        let models = root.join(format!("group-{group}"));
        let roster: Value =
            serde_json::from_reader(File::open(models.join("league.json")).unwrap()).unwrap();
        let mut home = enrolled("Home", 0);
        let mut away = enrolled("Away", 9);
        for (t, team) in [&mut home, &mut away].into_iter().enumerate() {
            for (i, row) in team.rows.iter_mut().enumerate() {
                row.source = roster["teams"][t]["players"][i]["sourceCharId"]
                    .as_u64()
                    .unwrap() as usize;
                assert!(seen.insert(row.source));
            }
        }
        let digest = package::fingerprint(&models, &home, &away).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("rio.json");
        let status = std::process::Command::new(&loader)
            .arg("--gtest_filter=NativeDraft.LocalCloneMakerPackage")
            .arg(format!("--gtest_output=json:{}", report.display()))
            .env("MSSB_TEST_NATIVE_DIR", &models)
            .env("MSSB_TEST_NATIVE_DIGEST", digest)
            .status()
            .unwrap();
        assert!(status.success(), "Rio rejected group {group}");
        let result: Value = serde_json::from_reader(File::open(report).unwrap()).unwrap();
        assert_eq!(result["tests"], 1);
        assert_eq!(
            result["testsuites"][0]["testsuite"][0]["result"],
            "COMPLETED"
        );
    }
    assert!(seen.into_iter().eq(0..54));
}
