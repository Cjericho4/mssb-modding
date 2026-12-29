//! Park releases that clubs share, the tickets that pin them to one game, and the check of an
//! exported folder.
//!
//! A ticket only names the exact release for a game. It does not prove who wrote it, so people must
//! get it from a commissioner they trust. Releases with changed rules are for offline research only.
use crate::{
    catalog::PARKS,
    design::{MAX_REPEAT, Project, clean},
    export,
    game::Game,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mssb_clone_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Largest accepted release file in bytes.
pub const MAX_RELEASE: usize = 32 << 20;
const FORMAT: &str = "mssb-park-release";
const TICKET: &str = "mssb-park-ticket";
const GAME: &str = "GYQE01-r0";
const WALL_PARK: &str = "mario-stadium";
const HAZARD_PARKS: [&str; 4] = ["yoshi-park", "bowser-castle", "wario-palace", "dk-jungle"];

const MINIGAME: &str = "Toy Field is a minigame, so it cannot be a league park.";

/// Raise it when Front Office must learn something new to read the list. A new surface or park does not need it.
const SURFACES_VERSION: u32 = 1;

/// Front Office's list of parks and surfaces, written from the catalog. `ui/season-park-surfaces.mjs` holds exactly this text, so
/// both programs read one source. It has what Front Office checks: names, picture keys, and which settings a surface takes.
pub fn league_surfaces() -> String {
    let text = |v: Value| v.to_string();
    let mut out = String::from(
        "// Written from tools/stadium/src/catalog.rs. Do not edit. After a change there, run in tools/stadium:\n// UPDATE_LEAGUE=1 cargo test front_office\n",
    );
    out += &format!(
        "export const format=\"mssb-park-surfaces\";\nexport const version={SURFACES_VERSION};\nexport const maxRepeat={MAX_REPEAT};\nexport const parks=[\n"
    );
    for p in PARKS.iter().filter(|p| !p.minigame) {
        let (wall, hazards) = (p.id == WALL_PARK, HAZARD_PARKS.contains(&p.id));
        out += &format!(
            "  {{id:{},name:{},wall:{wall},hazards:{hazards},surfaces:[\n",
            text(p.id.into()),
            text(p.name.into())
        );
        for s in p.surfaces {
            out += &format!(
                "    {{id:{},name:{},key:{},draw:{},fill:{},cues:{}}},\n",
                text(s.id.into()),
                text(s.name.into()),
                text(s.key.into()),
                serde_json::json!(s.draw),
                serde_json::json!(s.fill),
                !s.cues.is_empty()
            );
        }
        out += "  ]},\n";
    }
    out += "];\n// Parks that a league never uses, with the reason.\nexport const excluded=[\n";
    for p in PARKS.iter().filter(|p| p.minigame) {
        out += &format!(
            "  {{id:{},reason:{}}},\n",
            text(p.id.into()),
            text(MINIGAME.into())
        );
    }
    out + "];\n"
}

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// Outfield wall settings in whole tenths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    /// Left side, 40 to 80.
    pub left: u8,
    /// How far center field moves in, 0 to 40.
    pub center: u8,
    /// Right side, 40 to 80.
    pub right: u8,
    /// How far the wall bends in, 0 to 40.
    pub bend: u8,
}

impl Default for Wall {
    fn default() -> Self {
        Self {
            left: 40,
            center: 0,
            right: 40,
            bend: 0,
        }
    }
}

/// How many park hazards appear.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Hazards {
    /// The original hazards.
    #[default]
    Stock,
    /// No hazards.
    None,
    /// Extra hazards.
    More,
}

/// Park rules. The default is the original game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// Outfield wall. Only Mario Stadium can change it.
    pub wall: Wall,
    /// Hazards. Only Yoshi Park, Bowser Castle, Wario Palace and DK Jungle can change them.
    pub hazards: Hazards,
}

impl Rules {
    /// Whether these are the original game's rules.
    pub fn stock(&self) -> bool {
        *self == Self::default()
    }

    fn check(&self, park: &str) -> Result<()> {
        let Wall {
            left,
            center,
            right,
            bend,
        } = self.wall;
        if ![left, right].iter().all(|v| (40..=80).contains(v)) || center > 40 || bend > 40 {
            return err("The wall settings are out of range.");
        }
        // Run 5 peaks at 0.569. The center shift contributes its remaining 0.431 here.
        if u32::from(center) * 431 + u32::from(bend) * 1000 > 40_000 {
            return err(
                "The right-center corner exceeds 4 units. Reduce the bend or the center shift.",
            );
        }
        if self.wall != Wall::default() && park != WALL_PARK {
            return err("Only Mario Stadium can have a changed wall.");
        }
        if self.hazards != Hazards::Stock && !HAZARD_PARKS.contains(&park) {
            return err("This park has no hazards to change.");
        }
        Ok(())
    }
}

/// One club's park, ready to share. Fields are in file order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    /// Always `mssb-park-release`.
    pub format: String,
    /// Always 1.
    pub version: u32,
    /// Always `GYQE01-r0`.
    pub game: String,
    /// Front Office ID of the club that owns the park.
    pub team: String,
    /// The pictures. They may be left out only when the rules are changed.
    pub project: Project,
    /// The park's rules.
    pub rules: Rules,
}

impl Release {
    fn check(&self) -> Result<()> {
        if self.format != FORMAT || self.version != 1 || self.game != GAME {
            return err("This park release was made for a different version.");
        }
        if !team_id(&self.team) {
            return err("The club ID in this park release is not valid.");
        }
        let park = self.project.park()?;
        if park.minigame {
            return err(MINIGAME);
        }
        self.rules.check(park.id)?;
        if self.rules.stock() && self.project.designs.is_empty() {
            return err("Add a picture to at least one surface first.");
        }
        Ok(())
    }

    fn cosmetic(&self) -> Result<()> {
        self.check()?;
        if !self.rules.stock() {
            return err(
                "This release changes the park's rules. It is for offline research only and cannot be used in a game.",
            );
        }
        Ok(())
    }
}

/// Pins one cosmetic release to one confirmed Front Office game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ticket {
    /// Always `mssb-park-ticket`.
    pub format: String,
    /// Always 1.
    pub version: u32,
    /// Front Office book ID.
    pub book_id: String,
    /// Front Office game ID.
    pub game_id: String,
    /// Starting ID assigned when this lineup was confirmed.
    pub start_game_id: String,
    /// Club that owns the park. Must match the release.
    pub team: String,
    /// Park ID. Must match the release's design.
    pub park: String,
    /// SHA-256 of the exact release file, in lowercase hex.
    pub release_sha256: String,
}

fn team_id(s: &str) -> bool {
    (1..=80).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn lower_hex(b: u8) -> bool {
    matches!(b, b'0'..=b'9' | b'a'..=b'f')
}

/// Front Office IDs are random (version 4) UUIDs in lowercase.
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            14 => b == b'4',
            19 => b"89ab".contains(&b),
            _ => lower_hex(b),
        })
}

/// Make a release and return its exact file text: compact JSON with no newline at the end.
/// Pictures are re-encoded, so no metadata is shared.
pub fn create(team: String, mut project: Project, rules: Rules) -> Result<String> {
    for design in project.designs.values_mut() {
        let Ok(bytes) = STANDARD.decode(&design.image) else {
            return err("The saved picture is damaged.");
        };
        design.image = STANDARD.encode(clean(&bytes)?);
    }
    let release = Release {
        format: FORMAT.into(),
        version: 1,
        game: GAME.into(),
        team,
        project,
        rules,
    };
    let text = serde_json::to_string(&release).map_err(|e| Error::new(e.to_string()))?;
    parse(&text)?;
    Ok(text)
}

/// Read and validate a release. Anything missing or unknown is refused.
pub fn parse(text: &str) -> Result<Release> {
    if text.len() > MAX_RELEASE {
        return err("This park release is over 32 MB. Use smaller pictures.");
    }
    let damaged = |_| Error::new("This is not a park release, or it is damaged.".into());
    let release: Release = serde_json::from_str(text).map_err(damaged)?;
    // Serde also reads structs from arrays and drops nulls, which the file format does not allow.
    let given: Value = serde_json::from_str(text).map_err(damaged)?;
    if serde_json::to_value(&release).map_err(damaged)? != given {
        return err("This is not a park release, or it is damaged.");
    }
    release.check()?;
    Ok(release)
}

/// SHA-256 of the exact text in lowercase hex. Every space and newline counts.
pub fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// Accept a release only if the ticket names this exact file, club and park, and the rules are
/// original. The caller must still compare the ticket's book and game with the game being played.
pub fn approved(text: &str, ticket: &Ticket) -> Result<Release> {
    if ticket.format != TICKET || ticket.version != 1 {
        return err("This park ticket was made for a different version.");
    }
    if !uuid(&ticket.book_id)
        || !uuid(&ticket.game_id)
        || !(1..=13).contains(&ticket.start_game_id.len())
        || ticket.start_game_id.starts_with('0')
        || !ticket.start_game_id.bytes().all(lower_hex)
    {
        return err("The game in this park ticket is not valid.");
    }
    if ticket.release_sha256.len() != 64 || !ticket.release_sha256.bytes().all(lower_hex) {
        return err("The release code in this park ticket is not valid.");
    }
    if text.len() > MAX_RELEASE || digest(text) != ticket.release_sha256 {
        return err("This is not the exact park release named by the ticket.");
    }
    let release = parse(text)?;
    if release.team != ticket.team {
        return err("The ticket and the park release are for different clubs.");
    }
    if release.project.park != ticket.park {
        return err("The ticket and the park release are for different parks.");
    }
    release.cosmetic()?;
    Ok(release)
}

/// Check that a folder holds exactly what this release exports, including the record, and return a
/// SHA-256 for the whole folder. The folder is only read.
///
/// For each file in name order, the hash covers the name's length, the name, the content's length
/// and the content. Lengths are 64-bit little-endian byte counts.
pub fn verify_folder(game: &Game, release: &Release, folder: &Path) -> Result<String> {
    release.cosmetic()?;
    let files = export::build(game, &release.project)?;
    compare(&files, folder)?;
    Ok(aggregate(&files))
}

fn compare(expected: &BTreeMap<String, Vec<u8>>, folder: &Path) -> Result<()> {
    // A slash at the end would make the system follow a link, so rebuild the path without it.
    let folder: PathBuf = folder.components().collect();
    if !fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir()) {
        return err("The park folder is missing, or it is a link.");
    }
    let mut found = 0;
    for entry in fs::read_dir(&folder)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some((name, bytes)) = name.to_str().and_then(|n| expected.get_key_value(n)) else {
            return err(format!(
                "The park folder has an extra item: {}.",
                name.to_string_lossy()
            ));
        };
        let info = entry.metadata()?;
        if !info.is_file() {
            return err(format!("{name} in the park folder is not a normal file."));
        }
        if info.len() != bytes.len() as u64 || fs::read(entry.path())? != *bytes {
            return err(format!(
                "{name} in the park folder does not match this release."
            ));
        }
        found += 1;
    }
    if found != expected.len() {
        return err("The park folder is missing files from this release.");
    }
    Ok(())
}

fn aggregate(files: &BTreeMap<String, Vec<u8>>) -> String {
    let mut hash = Sha256::new();
    for (name, bytes) in files {
        for part in [name.as_bytes(), bytes.as_slice()] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
    }
    format!("{:x}", hash.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        catalog::{PARKS, park},
        design::Design,
    };
    use mssb_clone_core::custom_textures::rgba_png;
    use serde_json::json;

    const ID: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

    fn project(park: &str) -> Project {
        Project {
            format: "mssb-park-design".into(),
            version: 1,
            name: "Test club".into(),
            park: park.into(),
            designs: BTreeMap::new(),
        }
    }

    fn sign() -> Project {
        let s = park("dk-jungle").unwrap().surface("dk-sign").unwrap();
        let mut p = project("dk-jungle");
        let image = rgba_png(4, 4, &[255, 0, 0, 255].repeat(16)).unwrap();
        p.designs.insert(
            s.id.into(),
            Design {
                key: s.key.into(),
                image: STANDARD.encode(image),
                size: 100,
                x: -5,
                y: 0,
                background: Some("#102030".into()),
                ink: None,
                repeat: None,
                recolour: None,
                layout: None,
            },
        );
        p
    }

    fn stock() -> String {
        create("club_A-1".into(), sign(), Rules::default()).unwrap()
    }

    fn wall(left: u8, center: u8, right: u8, bend: u8) -> Rules {
        Rules {
            wall: Wall {
                left,
                center,
                right,
                bend,
            },
            hazards: Hazards::Stock,
        }
    }

    fn hazards(hazards: Hazards) -> Rules {
        Rules {
            hazards,
            ..Rules::default()
        }
    }

    fn ticket(text: &str, park: &str) -> Ticket {
        Ticket {
            format: TICKET.into(),
            version: 1,
            book_id: ID.into(),
            game_id: ID.into(),
            start_game_id: "a5".into(),
            team: "club_A-1".into(),
            park: park.into(),
            release_sha256: digest(text),
        }
    }

    /// `UPDATE_LEAGUE=1 cargo test front_office` writes the list again after the catalog has changed.
    #[test]
    fn front_office_has_the_same_surfaces() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../clonemaker/app/ui/season-park-surfaces.mjs"
        );
        let wanted = league_surfaces();
        if std::env::var_os("UPDATE_LEAGUE").is_some() {
            fs::write(path, &wanted).unwrap();
        }
        let league = PARKS
            .iter()
            .filter(|p| !p.minigame)
            .flat_map(|p| p.surfaces)
            .count();
        assert_eq!(wanted.matches("draw:").count(), league);
        assert!(!wanted.contains("toy-plastic") && wanted.contains(MINIGAME));
        if !std::path::Path::new(path).exists() {
            return; // Front Office is not in this branch yet, so there is no list to compare.
        }
        let found = fs::read_to_string(path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            found == wanted,
            "Front Office's surfaces differ from the catalog. Run: UPDATE_LEAGUE=1 cargo test front_office"
        );
    }

    #[test]
    fn releases_are_exact_and_repeatable() {
        let text = stock();
        assert_eq!(text, stock());
        assert!(text.starts_with(
            r#"{"format":"mssb-park-release","version":1,"game":"GYQE01-r0","team":"club_A-1","project":{"#
        ));
        assert!(text.ends_with(
            r#""rules":{"wall":{"left":40,"center":0,"right":40,"bend":0},"hazards":"stock"}}"#
        ));
        let release = parse(&text).unwrap();
        assert!(release.rules.stock());
        assert_eq!(
            create(release.team, release.project, release.rules).unwrap(),
            text
        );
        assert_eq!(
            digest("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn metadata_is_removed_from_pictures() {
        let mut tagged = Vec::new();
        let mut e = png::Encoder::new(&mut tagged, 1, 1);
        e.set_color(png::ColorType::Rgba);
        e.add_text_chunk("Comment".into(), "secret".into()).unwrap();
        e.write_header()
            .unwrap()
            .write_image_data(&[255; 4])
            .unwrap();
        let mut p = sign();
        p.designs.get_mut("dk-sign").unwrap().image = STANDARD.encode(&tagged);
        let release = parse(&create("a".into(), p, Rules::default()).unwrap()).unwrap();
        let image = STANDARD
            .decode(&release.project.designs["dk-sign"].image)
            .unwrap();
        assert_eq!(image, clean(&tagged).unwrap());
        assert!(!image.windows(6).any(|w| w == b"secret"));
    }

    #[test]
    fn unknown_missing_and_wrong_fields_are_refused() {
        let good: Value = serde_json::from_str(&stock()).unwrap();
        parse(&serde_json::to_string_pretty(&good).unwrap()).unwrap();
        let changes: [fn(&mut Value); 21] = [
            |v| v["extra"] = json!(1),
            |v| v["project"]["path"] = json!("/tmp"),
            |v| v["project"]["designs"]["dk-sign"]["extra"] = json!(1),
            |v| v["project"]["designs"]["dk-sign"]["ink"] = Value::Null,
            |v| v["rules"]["extra"] = json!(1),
            |v| v["rules"]["wall"]["extra"] = json!(1),
            |v| {
                v.as_object_mut().unwrap().remove("rules");
            },
            |v| {
                v["rules"]["wall"].as_object_mut().unwrap().remove("bend");
            },
            |v| v["rules"] = json!([[40, 0, 40, 0], "stock"]),
            |v| v["rules"]["hazards"] = json!({"stock": null}),
            |v| v["rules"]["hazards"] = json!("lots"),
            |v| v["rules"]["wall"]["left"] = json!(40.5),
            |v| v["rules"]["wall"]["left"] = json!(-1),
            |v| v["format"] = json!("other"),
            |v| v["version"] = json!(2),
            |v| v["game"] = json!("GYQP01-r0"),
            |v| v["team"] = json!(""),
            |v| v["team"] = json!("a b"),
            |v| v["team"] = json!("é"),
            |v| v["project"]["park"] = json!("toy-field"),
            |v| v["project"]["designs"] = json!({}),
        ];
        for (i, change) in changes.iter().enumerate() {
            let mut v = good.clone();
            change(&mut v);
            assert!(parse(&v.to_string()).is_err(), "case {i}");
        }
        assert!(parse("").is_err() && parse("[]").is_err());
        assert!(parse(&format!("{}{{}}", stock())).is_err());
        assert!(
            parse(&" ".repeat(MAX_RELEASE + 1))
                .unwrap_err()
                .message
                .contains("32 MB")
        );
        assert!(create("a".repeat(80), sign(), Rules::default()).is_ok());
        assert!(create("a".repeat(81), sign(), Rules::default()).is_err());
    }

    #[test]
    fn changed_rules_fit_only_their_parks() {
        for p in &PARKS {
            let make = |rules| create("a".into(), project(p.id), rules);
            assert!(make(Rules::default()).is_err(), "nothing to share");
            assert_eq!(make(wall(80, 40, 80, 22)).is_ok(), p.id == "mario-stadium");
            for h in [Hazards::None, Hazards::More] {
                assert_eq!(
                    make(hazards(h)).is_ok(),
                    HAZARD_PARKS.contains(&p.id),
                    "{}",
                    p.id
                );
            }
        }
        for bad in [
            wall(39, 0, 40, 0),
            wall(81, 0, 40, 0),
            wall(40, 41, 40, 0),
            wall(40, 0, 39, 0),
            wall(40, 0, 81, 0),
            wall(40, 0, 40, 41),
            wall(40, 40, 40, 23),
        ] {
            assert!(!bad.stock());
            assert!(create("a".into(), project("mario-stadium"), bad).is_err());
        }
    }

    #[test]
    fn tickets_pin_one_exact_release() {
        let text = stock();
        let good = ticket(&text, "dk-jungle");
        assert_eq!(approved(&text, &good).unwrap(), parse(&text).unwrap());
        assert!(approved(&format!("{text}\n"), &good).is_err());

        let changes: [fn(&mut Ticket); 14] = [
            |t| t.start_game_id = "0".into(),
            |t| t.format = FORMAT.into(),
            |t| t.version = 2,
            |t| t.book_id = ID.to_uppercase(),
            |t| t.game_id = String::new(),
            |t| t.game_id = ID.replace('-', ""),
            |t| t.game_id = ID.replace("-4", "-1"),
            |t| t.book_id = ID.replace("-a", "-c"),
            |t| t.book_id = format!("{{{ID}}}"),
            |t| t.release_sha256 = t.release_sha256.to_uppercase(),
            |t| t.release_sha256 = digest("other"),
            |t| t.release_sha256.truncate(63),
            |t| t.team = "club_B".into(),
            |t| t.park = "yoshi-park".into(),
        ];
        for (i, change) in changes.iter().enumerate() {
            let mut t = good.clone();
            change(&mut t);
            assert!(approved(&text, &t).is_err(), "case {i}");
        }

        let mut v = serde_json::to_value(&good).unwrap();
        let keys = [
            "format",
            "version",
            "bookId",
            "gameId",
            "startGameId",
            "team",
            "park",
            "releaseSha256",
        ];
        assert_eq!(v.as_object().unwrap().len(), keys.len());
        assert!(keys.iter().all(|k| v.get(k).is_some()));
        v["url"] = json!("x");
        assert!(serde_json::from_value::<Ticket>(v).is_err());
    }

    #[test]
    fn changed_rules_are_never_approved() {
        for (p, rules) in [
            (project("mario-stadium"), wall(41, 0, 40, 0)),
            (project("yoshi-park"), hazards(Hazards::More)),
            (sign(), hazards(Hazards::None)),
        ] {
            let t = p.park.clone();
            let text = create("club_A-1".into(), p, rules).unwrap();
            let refused = approved(&text, &ticket(&text, &t)).unwrap_err();
            assert!(refused.message.contains("offline research"));
            assert!(parse(&text).unwrap().cosmetic().is_err());
        }
    }

    fn files() -> BTreeMap<String, Vec<u8>> {
        [("a.png", "one"), (export::RECORD, "{}\n")]
            .map(|(n, b)| (n.to_owned(), b.as_bytes().to_vec()))
            .into()
    }

    fn folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, bytes) in files() {
            fs::write(dir.path().join(name), bytes).unwrap();
        }
        dir
    }

    #[test]
    fn folders_must_match_exactly() {
        compare(&files(), folder().path()).unwrap();
        let changes: [fn(&Path); 7] = [
            |d| fs::write(d.join("a.png"), "two").unwrap(),
            |d| fs::write(d.join("a.png"), "one more").unwrap(),
            |d| fs::write(d.join(export::RECORD), "{ }").unwrap(),
            |d| fs::remove_file(d.join("a.png")).unwrap(),
            |d| fs::remove_file(d.join(export::RECORD)).unwrap(),
            |d| fs::write(d.join("extra.png"), "").unwrap(),
            |d| fs::create_dir(d.join("empty")).unwrap(),
        ];
        for (i, change) in changes.iter().enumerate() {
            let dir = folder();
            change(dir.path());
            assert!(compare(&files(), dir.path()).is_err(), "case {i}");
        }
        let dir = folder();
        fs::remove_file(dir.path().join("a.png")).unwrap();
        fs::create_dir(dir.path().join("a.png")).unwrap();
        assert!(compare(&files(), dir.path()).is_err());
        assert!(compare(&files(), &dir.path().join("missing")).is_err());
        assert!(compare(&files(), &dir.path().join(export::RECORD)).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn links_are_refused() {
        use std::os::unix::fs::symlink;
        let (real, dir) = (folder(), folder());
        let picture = dir.path().join("a.png");
        fs::remove_file(&picture).unwrap();
        symlink(real.path().join("a.png"), &picture).unwrap();
        assert!(compare(&files(), dir.path()).is_err());

        let outer = tempfile::tempdir().unwrap();
        let link = outer.path().join("link");
        symlink(real.path(), &link).unwrap();
        for path in [link.clone(), link.join(""), link.join(".")] {
            assert!(compare(&files(), &path).is_err(), "{}", path.display());
        }
    }

    #[test]
    fn folder_hash_separates_names_and_contents() {
        let one = |n: &str, b: &str| aggregate(&[(n.to_owned(), b.as_bytes().to_vec())].into());
        assert_eq!(one("ab", "c"), one("ab", "c"));
        assert_ne!(one("ab", "c"), one("a", "bc"));
        assert_ne!(aggregate(&files()), aggregate(&BTreeMap::new()));
    }

    #[test]
    #[ignore = "needs MSSB_DISC"]
    fn a_real_export_is_verified() {
        let disc = std::env::var_os("MSSB_DISC").expect("set MSSB_DISC to a clean USA disc");
        let game = Game::open(Path::new(&disc)).unwrap();
        let mut release = parse(&stock()).unwrap();
        let out = tempfile::tempdir().unwrap();
        let done = export::write(&game, &release.project, out.path(), "Park").unwrap();
        let hash = verify_folder(&game, &release, &done.folder).unwrap();
        assert_eq!(
            hash,
            aggregate(&export::build(&game, &release.project).unwrap())
        );

        release.rules.hazards = Hazards::None;
        assert!(verify_folder(&game, &release, &done.folder).is_err());
        release.rules = Rules::default();
        release.project.name = "Another design".into();
        assert!(verify_folder(&game, &release, &done.folder).is_err());
    }
}
