//! CharacterStats in GYQE01 stats.0. Offsets follow tools/datamap/stats.py.
use crate::{Error, Result};
use serde::Serialize;
use std::collections::BTreeMap;

pub(crate) const OFFSET: u64 = 0x6cf8800;
pub(crate) const ROW: usize = 0xa0;
pub(crate) const COUNT: usize = 54;
pub(crate) const SIZE: usize = COUNT * ROW;
/// Sparse edits keyed by the field names in stats.0.
pub type Overrides = BTreeMap<String, u8>;

/// Editable baseline values for one character in the selected game.
#[derive(Debug, Serialize)]
pub struct CharacterStats {
    /// Editable fields in display order.
    pub fields: Vec<StatField>,
}

/// One control and its inherited value from the selected input disc.
#[derive(Debug, Serialize)]
pub struct StatField {
    /// Field name used for saved overrides and command line edits.
    pub key: &'static str,
    /// Human-readable name for the editor.
    pub label: &'static str,
    /// Lowest accepted override.
    pub min: u8,
    /// Highest accepted override.
    pub max: u8,
    /// Current value in the selected character row.
    pub value: u8,
}

#[derive(Clone, Copy)]
enum Storage {
    Byte(usize),
    MagicalCatch,
}

// FieldingStats is a big-endian u32 at 0x20. Magical Catch is bit 7.
const FIELDING_FLAGS_LOW: usize = 0x23;
const MAGICAL_CATCH: u8 = 1 << 7;

impl Storage {
    fn read(self, row: &[u8]) -> u8 {
        match self {
            Self::Byte(offset) => row[offset],
            Self::MagicalCatch => u8::from(row[FIELDING_FLAGS_LOW] & MAGICAL_CATCH != 0),
        }
    }

    fn write(self, row: &mut [u8], value: u8) {
        match self {
            Self::Byte(offset) => row[offset] = value,
            Self::MagicalCatch => {
                row[FIELDING_FLAGS_LOW] = (row[FIELDING_FLAGS_LOW] & !MAGICAL_CATCH) | (value << 7);
            }
        }
    }
}

use Storage::Byte;

// Both speed fields feed the same trajectory predictor. The slowest retail pitch
// is 110. Leave room in the game's bytes for a +20 star and a 1.05 fastball boost.
// Challenge's separate 1.5x arm purchase must stay on the rising/flat curve (0..210).
const SLOWEST_RETAIL_PITCH: u8 = 110;
// These ability bytes gain 50 in Exhibition and minigames.
const MAX_BEFORE_STAR: u8 = u8::MAX - 50;
const FIELDS: &[(&str, &str, Storage, u8, u8)] = &[
    (
        "slap_contact",
        "Slap contact",
        Byte(0x28),
        0,
        MAX_BEFORE_STAR,
    ),
    (
        "charge_contact",
        "Charge contact",
        Byte(0x29),
        0,
        MAX_BEFORE_STAR,
    ),
    ("slap_power", "Slap power", Byte(0x2a), 0, MAX_BEFORE_STAR),
    (
        "charge_power",
        "Charge power",
        Byte(0x2b),
        0,
        MAX_BEFORE_STAR,
    ),
    (
        "bunt_contact",
        "Bunt contact",
        Byte(0x2c),
        0,
        MAX_BEFORE_STAR,
    ),
    (
        "trajectory_push_pull",
        "Pull / push trajectory",
        Byte(0x2d),
        0,
        2,
    ),
    (
        "trajectory_high_low",
        "High / low trajectory",
        Byte(0x2e),
        0,
        2,
    ),
    (
        "curveball_speed",
        "Curveball speed",
        Byte(0x00),
        SLOWEST_RETAIL_PITCH,
        235,
    ),
    (
        "fastball_speed",
        "Fastball speed",
        Byte(0x01),
        SLOWEST_RETAIL_PITCH,
        223,
    ),
    (
        "cursed_ball",
        "Cursed ball strength",
        Byte(0x02),
        0,
        MAX_BEFORE_STAR,
    ),
    ("curve", "Curve", Byte(0x03), 0, MAX_BEFORE_STAR),
    (
        "curve_control",
        "Curve control",
        Byte(0x04),
        0,
        MAX_BEFORE_STAR,
    ),
    ("speed", "Running speed", Byte(0x2f), 0, MAX_BEFORE_STAR),
    ("throwing_arm", "Throwing arm strength", Byte(0x30), 0, 140),
    (
        "throwing_hand",
        "Throwing hand (0 right, 1 left)",
        Byte(0x26),
        0,
        1,
    ),
    (
        "batting_hand",
        "Batting hand (0 right, 1 left)",
        Byte(0x27),
        0,
        1,
    ),
    (
        "character_class",
        "Class (0 balanced, 1 power, 2 speed, 3 technique)",
        Byte(0x31),
        0,
        3,
    ),
    (
        "magical_catch",
        "Magical Catch",
        Storage::MagicalCatch,
        0,
        1,
    ),
    ("weight", "Weight class", Byte(0x32), 0, 4),
    ("batting_bar", "Batting display bar", Byte(0x37), 1, 10),
    ("pitching_bar", "Pitching display bar", Byte(0x38), 1, 10),
    ("running_bar", "Running display bar", Byte(0x39), 1, 10),
    ("fielding_bar", "Fielding display bar", Byte(0x3a), 1, 10),
];

fn legacy_byte(key: &str) -> bool {
    matches!(
        key,
        "fastball_speed"
            | "curveball_speed"
            | "throwing_arm"
            | "slap_contact"
            | "charge_contact"
            | "slap_power"
            | "charge_power"
            | "bunt_contact"
            | "speed"
            | "cursed_ball"
            | "curve"
            | "curve_control"
    )
}

/// The editable range of a tournament stat before a player selects a disc.
#[derive(Serialize)]
pub struct StatDefinition {
    key: &'static str,
    label: &'static str,
    min: u8,
    max: u8,
    legacy_byte: bool,
}

/// Return the same fields and bounds used to validate and apply clone edits.
pub fn schema() -> Vec<StatDefinition> {
    FIELDS
        .iter()
        .map(|&(key, label, _, min, max)| StatDefinition {
            key,
            label,
            min,
            max,
            legacy_byte: legacy_byte(key),
        })
        .collect()
}

/// Check that each override names an editable stat and fits its supported range.
pub fn validate(edits: &Overrides) -> Result<()> {
    validate_edits(edits, false)
}

/// Earlier team sheets allowed all byte values for stats affected by character bonuses. Preserve
/// those edits when opening a sheet so the player can correct them before building.
pub fn validate_saved(edits: &Overrides) -> Result<()> {
    validate_edits(edits, true)
}

fn validate_edits(edits: &Overrides, saved: bool) -> Result<()> {
    for (key, &value) in edits {
        let &(_, label, _, min, max) = FIELDS
            .iter()
            .find(|f| f.0 == key)
            .ok_or_else(|| Error::new(format!("Unknown clone stat '{key}'.")))?;
        if !(min..=max).contains(&value) && !(saved && legacy_byte(key)) {
            return Err(range_error(key, label, value, min, max));
        }
    }
    Ok(())
}

fn range_error(key: &str, label: &str, value: u8, min: u8, max: u8) -> Error {
    let reason = match key {
        "throwing_arm" => " Higher arm edits can lose throwing power with a character bonus.",
        "curveball_speed" | "fastball_speed" if value < min => {
            " The minimum uses the slowest stock pitch so tired pitchers can still reach the plate."
        }
        "curveball_speed" | "fastball_speed" => {
            " Higher speeds can wrap around when Star Player or a charged pitch boosts them."
        }
        _ if max == MAX_BEFORE_STAR => {
            " Star Player adds 50; a higher edit would wrap back to a low value."
        }
        _ => "",
    };
    Error::new(format!(
        "{label} is {value}. Choose a value from {min} to {max}.{reason}"
    ))
}

/// Read [batting hand, throwing hand] for all 54 roster IDs from the caller's open final ISO.
pub fn roster_hands(file: &mut std::fs::File, path: &std::path::Path) -> Result<Vec<[u8; 2]>> {
    hands_from_table(&crate::disc::read_usa_iso_range(
        file, path, "ZZZZ.dat", OFFSET, SIZE,
    )?)
}

fn hands_from_table(table: &[u8]) -> Result<Vec<[u8; 2]>> {
    validate_table(table)?;
    table
        .as_chunks::<ROW>()
        .0
        .iter()
        .enumerate()
        .map(|(id, row)| {
            let hands = [row[0x27], row[0x26]];
            if hands.into_iter().any(|hand| hand > 1) {
                return Err(Error::new(format!(
                    "Invalid handedness in stats.0 row {id}."
                )));
            }
            Ok(hands)
        })
        .collect()
}

fn validate_table(table: &[u8]) -> Result<()> {
    if table.len() != SIZE
        || table
            .as_chunks::<ROW>()
            .0
            .iter()
            .enumerate()
            .any(|(id, r)| r[0x24..0x26] != (id as u16).to_be_bytes())
    {
        return Err(Error::new(
            "Unexpected character IDs or length in stats.0.".into(),
        ));
    }
    Ok(())
}

pub(crate) fn describe(row: &[u8], id: usize) -> Result<CharacterStats> {
    if row.len() != ROW || row[0x24..0x26] != (id as u16).to_be_bytes() {
        return Err(Error::new(format!(
            "Invalid stats.0 row for character {id}."
        )));
    }
    Ok(CharacterStats {
        fields: FIELDS
            .iter()
            .map(|&(key, label, storage, min, max)| StatField {
                key,
                label,
                min,
                max,
                value: storage.read(row),
            })
            .collect(),
    })
}

pub(crate) fn validate_slots(slots: &[usize], edits: &BTreeMap<usize, Overrides>) -> Result<()> {
    for (&slot, fields) in edits {
        if !slots.contains(&slot) {
            return Err(Error::new(format!(
                "Stat overrides target slot {slot}, which is not a clone."
            )));
        }
        validate(fields).map_err(|error| Error::new(format!("Clone slot {slot}: {error}")))?;
    }
    Ok(())
}

pub(crate) fn patch(
    table: &mut [u8],
    slots: &[usize],
    sources: &[usize],
    copy_stats: bool,
    edits: &BTreeMap<usize, Overrides>,
) -> Result<()> {
    validate_table(table)?;
    validate_slots(slots, edits)?;
    // Check the values the clone will actually inherit as well. Do this before
    // writing any row so a bad later slot leaves the whole table untouched.
    for (&slot, &source) in slots.iter().zip(sources) {
        let baseline = if copy_stats { source } else { slot };
        let row = &table[baseline * ROW..(baseline + 1) * ROW];
        for &(key, label, storage, min, max) in FIELDS {
            if legacy_byte(key)
                && !edits
                    .get(&slot)
                    .is_some_and(|fields| fields.contains_key(key))
            {
                let value = storage.read(row);
                if !(min..=max).contains(&value) {
                    return Err(Error::new(format!(
                        "Clone slot {slot}: {}",
                        range_error(key, label, value, min, max)
                    )));
                }
            }
        }
    }
    if copy_stats {
        // Sources cannot also be donors. Copy all rows before incoming chemistry columns.
        for (&slot, &source) in slots.iter().zip(sources) {
            table.copy_within(source * ROW..(source + 1) * ROW, slot * ROW);
            table[slot * ROW + 0x24..slot * ROW + 0x26]
                .copy_from_slice(&(slot as u16).to_be_bytes());
        }
        for (&slot, &source) in slots.iter().zip(sources) {
            for row in table.as_chunks_mut::<ROW>().0 {
                row[0x3b + slot] = row[0x3b + source];
            }
        }
    }
    for (&slot, fields) in edits {
        let row = &mut table[slot * ROW..(slot + 1) * ROW];
        for &(key, _, storage, _, _) in FIELDS {
            if let Some(&value) = fields.get(key) {
                storage.write(row, value);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> Vec<u8> {
        let mut result = vec![0; SIZE];
        for (id, row) in result.as_chunks_mut::<ROW>().0.iter_mut().enumerate() {
            row.fill(id as u8);
            row[0] = 120;
            row[1] = 165;
            row[0x24..0x26].copy_from_slice(&(id as u16).to_be_bytes());
            for j in 0..COUNT {
                row[0x3b + j] = (id + j) as u8;
            }
        }
        result
    }
    #[test]
    fn two_clones_keep_independent_stats_and_identity() {
        let mut data = table();
        let edits = BTreeMap::from([
            (29, Overrides::from([("speed".into(), 88)])),
            (30, Overrides::from([("speed".into(), 31)])),
        ]);
        patch(&mut data, &[29, 30], &[4, 4], true, &edits).unwrap();
        for (id, speed) in [(29, 88), (30, 31), (4, 4)] {
            let row = &data[id * ROW..(id + 1) * ROW];
            assert_eq!(row[0x2f], speed);
            assert_eq!(row[0x2b], 4);
            assert_eq!(row[0x3b + 29], 8);
            assert_eq!(row[0x25], id as u8);
        }
    }
    #[test]
    fn magical_catch_preserves_other_flags_and_respects_inheritance() {
        let mut baseline = table();
        // The source has the ability. Each donor starts with a different ability mask.
        for (id, flags) in [
            (4, [0x12, 0x34, 0x56, 0xc9]),
            (29, [3, 2, 1, 0x05]),
            (30, [6, 5, 4, 0xed]),
            (31, [9, 8, 7, 0x01]),
        ] {
            baseline[id * ROW + 0x20..id * ROW + 0x24].copy_from_slice(&flags);
        }
        let edits = BTreeMap::from([
            (29, Overrides::from([("magical_catch".into(), 1)])),
            (30, Overrides::from([("magical_catch".into(), 0)])),
        ]);
        for copy in [true, false] {
            let mut output = baseline.clone();
            patch(&mut output, &[29, 30, 31], &[4, 4, 4], copy, &edits).unwrap();
            for id in [4, 28, 29, 30, 31, 32] {
                let source = if copy && (29..=31).contains(&id) {
                    4
                } else {
                    id
                };
                let mut expected = baseline[source * ROW + 0x20..source * ROW + 0x24].to_vec();
                match id {
                    29 => expected[3] |= 0x80,
                    30 => expected[3] &= 0x7f,
                    _ => (),
                }
                let row = &output[id * ROW..(id + 1) * ROW];
                assert_eq!(&row[0x20..0x24], expected, "slot {id}, copy {copy}");
                let view = describe(row, id).unwrap();
                let value = view
                    .fields
                    .iter()
                    .find(|f| f.key == "magical_catch")
                    .unwrap()
                    .value;
                assert_eq!(value, expected[3] >> 7);
            }
        }
    }

    #[test]
    fn stat_limits_apply_to_new_games_and_preserve_legacy_team_sheets() {
        for (key, min, max) in [
            ("throwing_arm", 0, 140),
            ("fastball_speed", 110, 223),
            ("curveball_speed", 110, 235),
            ("slap_contact", 0, 205),
            ("charge_contact", 0, 205),
            ("slap_power", 0, 205),
            ("charge_power", 0, 205),
            ("bunt_contact", 0, 205),
            ("speed", 0, 205),
            ("cursed_ball", 0, 205),
            ("curve", 0, 205),
            ("curve_control", 0, 205),
        ] {
            for value in 0..=u8::MAX {
                let fields = Overrides::from([(key.to_owned(), value)]);
                assert!(validate_saved(&fields).is_ok());
                assert_eq!(validate(&fields).is_ok(), (min..=max).contains(&value));
            }
        }
        assert!(validate_saved(&Overrides::from([("weight".into(), 5)])).is_err());
        assert!(validate_saved(&Overrides::from([("unknown".into(), 0)])).is_err());
    }

    #[test]
    fn inherited_stats_are_checked_before_writing_and_can_be_corrected() {
        for copy in [false, true] {
            let mut baseline = table();
            baseline[(if copy { 5 } else { 30 }) * ROW + 0x30] = 170;
            let mut data = baseline.clone();
            assert!(patch(&mut data, &[29, 30], &[4, 5], copy, &BTreeMap::new()).is_err());
            assert_eq!(data, baseline);
            let edits = BTreeMap::from([(30, Overrides::from([("throwing_arm".into(), 140)]))]);
            patch(&mut data, &[29, 30], &[4, 5], copy, &edits).unwrap();
            assert_eq!(data[30 * ROW + 0x30], 140);
        }
    }

    #[test]
    fn team_hands_use_batting_then_throwing_from_each_final_slot() {
        let mut input = table();
        for row in input.as_chunks_mut::<ROW>().0 {
            row[0x26] = 0;
            row[0x27] = 0;
        }
        input[29 * ROW + 0x26] = 1;
        input[30 * ROW + 0x27] = 1;
        let hands = hands_from_table(&input).unwrap();
        assert_eq!(hands.len(), 54);
        assert_eq!((hands[29], hands[30]), ([0, 1], [1, 0]));
        input[29 * ROW + 0x27] = 2;
        assert!(hands_from_table(&input).is_err());
        input[29 * ROW + 0x27] = 0;
        input[30 * ROW + 0x25] = 33;
        assert!(hands_from_table(&input).is_err());
    }
    #[test]
    fn donor_baseline_changes_only_specified_bytes() {
        let before = table();
        let mut edited = before.clone();
        let edits = BTreeMap::from([(29, Overrides::from([("batting_bar".into(), 9)]))]);
        patch(&mut edited, &[29], &[4], false, &edits).unwrap();
        let mut expected = before;
        expected[29 * ROW + 0x37] = 9;
        assert_eq!(edited, expected);
    }
    #[test]
    fn invalid_edit_cannot_change_any_row() {
        let baseline = table();
        for (field, value, slot) in [
            ("magical_catch", 2, 29),
            ("char_id", 0, 29),
            ("pitching_bar", 0, 29),
            ("speed", 20, 4),
        ] {
            let mut data = baseline.clone();
            let edits = BTreeMap::from([(slot, Overrides::from([(field.into(), value)]))]);
            assert!(patch(&mut data, &[29], &[4], true, &edits).is_err());
            assert_eq!(data, baseline);
        }
    }
}
