use super::*;
use mssb_clone_core::{texture::Gpc, texture_encode::decode_texture_rgba};

const DK: usize = 2;
const PAINT: &str = "t08_128x128.png";

fn colour(player: usize) -> [u8; 4] {
    [
        32 + 80 * (player % 3) as u8,
        32 + 80 * (player / 3 % 3) as u8,
        if player < 9 { 48 } else { 208 },
        255,
    ]
}

fn painted_team(side: &str, start: usize) -> Team {
    let mut team = league_export::enrolled(side, start);
    for (index, row) in team.rows.iter_mut().enumerate() {
        let player = start + index;
        row.label = format!("{side} #{index}");
        row.stats.insert("batting_hand".into(), (player % 2) as u8);
        row.stats
            .insert("throwing_hand".into(), (player / 2 % 2) as u8);
        let png = custom_textures::rgba_png(128, 128, &colour(player).repeat(128 * 128)).unwrap();
        row.textures.insert(PAINT.into(), STANDARD.encode(png));
    }
    let sheet =
        portable_sheet(serde_json::from_value(serde_json::to_value(team).unwrap()).unwrap())
            .unwrap();
    serde_json::from_value(serde_json::to_value(sheet).unwrap()).unwrap()
}

#[test]
fn painted_lineups_keep_their_own_slots_across_both_sides() {
    let away = painted_team("Away", 0);
    let home = painted_team("Home", 9);
    validate(&away).unwrap();
    validate(&home).unwrap();
    let rows: Vec<_> = away.rows.iter().chain(&home.rows).collect();
    let donors = BTreeMap::from([(DK, (0..54).collect())]);
    let slots = plan(&rows, &donors).unwrap();
    assert_eq!(slots, plan(&rows, &donors).unwrap());
    assert_eq!(slots.iter().collect::<BTreeSet<_>>().len(), 18);
    assert!(!slots.contains(&DK));
    assert_eq!(
        rows.iter()
            .map(|row| &row.textures[PAINT])
            .collect::<BTreeSet<_>>()
            .len(),
        18
    );
    assert!(CAPTAINS.contains(&slots[0]) && CAPTAINS.contains(&slots[9]));
    let short = BTreeMap::from([(DK, (0..18).collect())]);
    assert!(plan(&rows, &short).is_err());
}

#[test]
#[ignore = "requires the clean USA ISO at MSSB_TOURNAMENT_BASE"]
fn painted_dks_survive_the_finished_disc_and_rio_lineup() {
    let away = painted_team("Away", 0);
    let home = painted_team("Home", 9);
    let mut away = away;
    let mut home = home;
    for (team, kit) in [
        (&mut away, uniform::Kit::Away),
        (&mut home, uniform::Kit::Home),
    ] {
        team.uniforms = vec![
            uniform::Uniform {
                kit: uniform::Kit::Shared,
                source: DK,
                textures: team.rows[1].textures.clone(),
            },
            uniform::Uniform {
                kit,
                source: DK,
                textures: std::mem::take(&mut team.rows[0].textures),
            },
        ];
    }
    let tmp = tempfile::tempdir().unwrap();
    let base = PathBuf::from(std::env::var_os("MSSB_TOURNAMENT_BASE").unwrap());
    let result = build(
        &away,
        &home,
        &base,
        &tmp.path().join("match"),
        &package::BuildPlan::Standard,
        |s| println!("{s}"),
    )
    .unwrap();
    assert_eq!(result.clone_count, 18);
    let manifest: Value =
        serde_json::from_reader(File::open(tmp.path().join("match/matchup.mssb.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["away"]["uniformId"], "away");
    assert_eq!(manifest["home"]["uniformId"], "home");
    let disc = Disc::iso(&result.iso_path).unwrap();
    let dol = Dol::new(disc.system("main.dol").unwrap()).unwrap();
    let retail = Disc::iso(&base).unwrap();
    let original = Dol::new(retail.system("main.dol").unwrap()).unwrap();
    let before = retail.load_rel(&original, 1).unwrap();
    let after = disc.load_rel(&dol, 1).unwrap();
    assert_eq!(before.len(), after.len());
    assert_eq!(&before[..0x84], &after[..0x84]);
    assert_eq!(&before[0x8c..0xd4], &after[0x8c..0xd4]);
    let layout = mssb_clone_core::binary::rel_header(&after).unwrap();
    let (start, size) = layout.sections[7];
    assert!(size > 0 && (start + size) as usize <= after.len());
    let doc: Value = serde_json::from_reader(File::open(&result.hud_path).unwrap()).unwrap();
    assert_eq!(doc["Clone Maker SHA256"], result.sha256);
    let mut slots = BTreeSet::new();
    for player in 0..18 {
        let side = if player < 9 { "Away" } else { "Home" };
        let index = player % 9;
        let row = &doc[format!("{side} Roster {index}")];
        let slot = row["CharID"].as_u64().unwrap() as usize;
        assert!(slot != DK && slots.insert(slot));
        assert_eq!(row["Clone Maker Label"], format!("{side} #{index}"));
        assert_eq!(row["Batting Hand"], player % 2);
        assert_eq!(row["Fielding Hand"], player / 2 % 2);
        assert_eq!(row["Captain"], u8::from(index == 0));
        assert_eq!(row["Superstar"], u8::from(index == 3));
        assert_eq!(row["Fielding Position"], (index + 2) % 9);
        assert_eq!(dol.pair(slot).unwrap().0, dol.pair(DK).unwrap().0);
        let copies = [
            disc.load_subfile(&dol, slot * 19).unwrap(),
            disc.load_subfile(&dol, slot * 19 + 1).unwrap(),
            disc.effective_body(&dol, slot).unwrap(),
        ];
        for (copy, bytes) in copies.into_iter().enumerate() {
            let model = Gpc::new(bytes).unwrap();
            let texture = &model.textures[8];
            assert_eq!(custom_textures::file_name(texture), PAINT);
            let pixels =
                decode_texture_rgba(&texture.bytes(&model.data).unwrap(), texture).unwrap();
            let expected = colour(player);
            let (rgba, remainder) = pixels.as_chunks::<4>();
            assert!(!rgba.is_empty() && remainder.is_empty());
            assert!(
                rgba.iter()
                    .all(|p| p.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 8)),
                "{side} #{index}, slot {slot}, copy {copy}: expected {expected:?}, got {:?}",
                &pixels[..4]
            );
        }
    }
}

pub(super) fn check_number(bytes: &[u8], number: &str, source: usize, far: bool) {
    const GLYPHS: [u64; 10] = [
        0b11111_10001_10001_10001_10001_10001_11111,
        0b00110_01110_00110_00110_00110_00110_11111,
        0b11111_00001_00001_11111_10000_10000_11111,
        0b11111_00001_00001_01111_00001_00001_11111,
        0b10001_10001_10001_11111_00001_00001_00001,
        0b11111_10000_10000_11111_00001_00001_11111,
        0b11111_10000_10000_11111_10001_10001_11111,
        0b11111_00001_00010_00100_01000_01000_01000,
        0b11111_10001_10001_11111_10001_10001_11111,
        0b11111_10001_10001_11111_00001_00001_11111,
    ];
    let model = Gpc::new(bytes.to_vec()).unwrap();
    let (texture, dx, dy, w, h) = match (source, far) {
        (1, false) => (8, 0, 0, 128, 64),
        (1, true) => (8, 0, 0, 64, 32),
        (2, _) => (8, 0, 0, 64, 20),
        (5, _) => (1, 0, 0, 64, 64),
        (15, _) => (9, 0, 0, 64, 64),
        (29, false) => (12, 0, 0, 64, 64),
        (29, true) => (8, 64, 0, 64, 64),
        (37, _) => (11, 0, 0, 64, 64),
        (38, _) => (4, 0, 64, 128, 64),
        (39, _) => (9, 0, 0, 64, 64),
        _ => panic!("No jersey for source {source}"),
    };
    let shirt = &model.textures[texture];
    let pixels = decode_texture_rgba(&shirt.bytes(&model.data).unwrap(), shirt).unwrap();
    let (left, step) = match (source, number.len()) {
        (2, 1) => (30, 1),
        (2, 2) => (26, 1),
        (2, 3) => (23, 1),
        (_, 1) => (25, 3),
        (_, 2) => (16, 3),
        (_, 3) => (15, 2),
        _ => panic!("invalid number"),
    };
    for (index, digit) in number.bytes().enumerate() {
        let mut bits = 0u64;
        for row in 0..7 {
            for col in 0..5 {
                let (x, y) = if source == 2 {
                    (left + index * 7 + col, 5 + row)
                } else {
                    (
                        dx + (left + (index * 6 + col) * step + step / 2) * w / 64,
                        dy + (15 + row * 5) * h / 64,
                    )
                };
                let at = 4 * (y * shirt.w + x);
                let [r, g, b] = [pixels[at], pixels[at + 1], pixels[at + 2]].map(u32::from);
                bits = (bits << 1) | u64::from(299 * r + 587 * g + 114 * b < 180000);
            }
        }
        assert_eq!(
            bits,
            GLYPHS[(digit - b'0') as usize],
            "source {source}, distant {far}, jersey {number} digit {index}"
        );
    }
}
