//! Verify the actual finished disc against the requested characters and their clean inputs.
use crate::binary::{Descriptor, Dol};
use crate::challenge_catalog::{CHARACTERS, Catalog, Choice, TRACKS};
use crate::colour::Recolour;
use crate::constants::{
    ADDR_GLOVE, ADDR_HAND_EVENTS, ADDR_HAND_PATTERNS, ADDR_MASTER, ADDR_MODELMAP, ADDR_ROWKIND,
    ADDR_SUBFILES, ADDR_SUBITEM_FILES,
};
use crate::custom_textures::Painted;
use crate::disc::Disc;
use crate::texture::Gpc;
use crate::{Error, Result};
use std::collections::HashSet;

pub(super) const REL_NAMES: [&str; 3] = ["menus.rel", "game.rel", "challenge.rel"];

pub(super) struct Fingerprint {
    size: usize,
    digest: md5::Digest,
}
impl Fingerprint {
    pub(super) fn of(bytes: &[u8]) -> Self {
        Self {
            size: bytes.len(),
            digest: md5::compute(bytes),
        }
    }
    fn matches(&self, bytes: &[u8]) -> bool {
        self.size == bytes.len() && self.digest == md5::compute(bytes)
    }
}
pub(super) struct SlotAssets {
    choice: Choice,
    models: [Fingerprint; 2],
    body: Fingerprint,
    fitted: bool,
    overlay: bool,
}
impl SlotAssets {
    // Generate expectations directly from clean models, desired colour/paint and animation
    // choices. No patched descriptor, appendix offset or packed output enters this calculation.
    pub fn requested(
        choice: Choice,
        tracks: &[Gpc; 2],
        body: &Gpc,
        colour: &Recolour,
        paint: Option<&Painted>,
        jersey: Option<&crate::jersey::Jersey>,
        overlay: bool,
    ) -> Result<Self> {
        let make = |original: &Gpc| -> Result<Fingerprint> {
            let mut target = original.clone();
            if let Some(kit) = jersey {
                kit.apply(choice.body, &mut target)?;
                return Ok(Fingerprint::of(&target.data));
            }
            match paint {
                Some(p) => {
                    p.paint(body, original, &mut target)?;
                }
                None => colour.clone().recolour_gpc(&mut target)?,
            }
            Ok(Fingerprint::of(&target.data))
        };
        Ok(Self {
            choice,
            models: [make(&tracks[0])?, make(&tracks[1])?],
            body: if overlay {
                make(body)?
            } else {
                Fingerprint::of(&body.data)
            },
            fitted: jersey.is_some(),
            overlay,
        })
    }
}

// The descriptor already identifies the expected retail file. Compare the packed bytes as
// well: a correct offset in a truncated or corrupted ISO is insufficient.
pub(super) fn compare_packed(
    source: &Disc,
    finished: &Disc,
    desc: Descriptor,
    bases: (u32, u32),
    label: &str,
) -> Result<()> {
    let size = desc.0[3] as usize;
    let read = |disc: &Disc, base: u32| -> Result<Vec<u8>> {
        let offset = u64::from(base) + u64::from(desc.0[2]);
        if offset + size as u64 > disc.file_size("ZZZZ.dat")? {
            return Err(Error::new(format!(
                "{label}: resource extends past ZZZZ.dat"
            )));
        }
        disc.read("ZZZZ.dat", offset, size)
    };
    let original = read(source, bases.0)?;
    let actual = read(finished, bases.1)?;
    if actual.len() != size || actual != original {
        return Err(Error::new(format!(
            "{label}: packed resource differs from the clean source"
        )));
    }
    Ok(())
}

fn verify_preview_parts(
    archive: &[u8],
    indices: &[u8],
    no_effects: bool,
    label: &str,
) -> Result<()> {
    use crate::binary::u32_at;
    // Both viewer paths test only word 5 before binding both four-part records.
    for &index in indices {
        let offset = u32_at(archive, usize::from(index) * 4)? as usize;
        // actRelated accepts null effect headers. Both are absent in retail preview A[44].
        if no_effects && matches!(index, 11 | 12) {
            if offset != 0 {
                return Err(Error::new(format!(
                    "{label}: expected null effect at word {index}"
                )));
            }
            continue;
        }
        if offset < 15 * 4 || offset > archive.len().saturating_sub(4) {
            return Err(Error::new(format!(
                "{label}: invalid archive word {index} at {offset:#x}"
            )));
        }
    }
    Ok(())
}

fn menu_data(rel: &[u8]) -> Result<&[u8]> {
    let header = crate::binary::rel_header(rel)?;
    let &(start, size) = header
        .sections
        .get(5)
        .ok_or_else(|| Error::new("menus.rel: missing data section".into()))?;
    rel.get(start as usize..start as usize + size as usize)
        .ok_or_else(|| Error::new("menus.rel: truncated data section".into()))
}

fn verify_menu_archives(
    source: &Disc,
    finished: &Disc,
    clean: &Dol,
    rel: &[u8],
    choices: &[Choice],
) -> Result<()> {
    use crate::menu::{MENU_MODELS, MENU_MODELS_C};
    let clean_menu = source.load_rel(clean, 0)?;
    let no_effects = Descriptor::parse(menu_data(&clean_menu)?, MENU_MODELS + 44 * 16)?;
    let data = menu_data(rel)?;
    let mut checked = HashSet::new();
    for (name, table, parts) in [("A", MENU_MODELS, 0x278c), ("C", MENU_MODELS_C, 0x2fe7c)] {
        let indices = data
            .get(parts..parts + 8)
            .filter(|indices| *indices == [5, 6, 9, 11, 7, 8, 10, 12])
            .ok_or_else(|| Error::new(format!("menus.rel: unknown preview {name} part indices")))?;
        for choice in choices {
            let slot = choice.slot;
            let descriptor = Descriptor::parse(data, table + slot * 16)?;
            if !checked.insert((table, descriptor.0)) {
                continue;
            }
            let label = format!("slot {slot}, menu preview {name}");
            compare_packed(source, finished, descriptor, (0, 0), &label)?;
            let archive = finished.load("ZZZZ.dat", descriptor, 0)?;
            verify_preview_parts(
                &archive,
                indices,
                table == MENU_MODELS && descriptor == no_effects,
                &label,
            )?;
        }
    }
    Ok(())
}

fn verify_hand_files(
    original: &Disc,
    finished: &Disc,
    clean: &Dol,
    dol: &Dol,
    choice: Choice,
) -> Result<()> {
    let Choice { slot, body, .. } = choice;
    let base = dol.u16(ADDR_GLOVE + 2 * slot as u32)? as usize;
    let pattern = dol.u8(ADDR_ROWKIND + slot as u32)?;
    let event = dol.u16(ADDR_MODELMAP + 2 * slot as u32)? as i16;
    if base != body * 6 || pattern > 1 || pattern != clean.u8(ADDR_ROWKIND + body as u32)? {
        return Err(Error::new(format!(
            "slot {slot}: wrong hand file base or part pattern"
        )));
    }
    if !(-1..29).contains(&event) || event != clean.u16(ADDR_MODELMAP + 2 * body as u32)? as i16 {
        return Err(Error::new(format!(
            "slot {slot}: wrong hand pose event selector"
        )));
    }
    let aram = (
        clean.desc(ADDR_MASTER, 515)?.0[2],
        dol.desc(ADDR_MASTER, 515)?.0[2],
    );
    let check = |table, target, source, bases, kind: &str| -> Result<()> {
        let expected = clean.desc(table, source)?;
        let label = format!("slot {slot}, {kind} {target}");
        if dol.desc(table, target)? != expected {
            return Err(Error::new(format!("{label}: wrong descriptor")));
        }
        compare_packed(original, finished, expected, bases, &label)
    };
    // loadCharacterHandItem reads slot * 6 on disc and slot * 7 in ARAM.
    for part in 0..6 {
        check(
            ADDR_SUBITEM_FILES,
            slot * 6 + part,
            base + part,
            (0, 0),
            "disc hand file",
        )?;
    }
    for part in 0..7 {
        check(
            ADDR_MASTER,
            54 + slot * 7 + part,
            54 + body * 7 + part,
            aram,
            "ARAM hand file",
        )?;
    }
    if event >= 0 {
        let id = event as usize;
        check(ADDR_HAND_EVENTS, id, id, (0, 0), "disc pose event")?;
        check(ADDR_MASTER, 486 + id, 486 + id, aram, "ARAM pose event")?;
    }
    Ok(())
}

pub(super) fn verify(
    source_disc: &Disc,
    disc: &Disc,
    clean: &Dol,
    catalog: &Catalog,
    choices: &[Choice],
    assets: &[SlotAssets],
    modules: &[(usize, Fingerprint)],
) -> Result<()> {
    let dol = Dol::new(disc.system("main.dol")?)?;
    let limit = disc.file_size("ZZZZ.dat")?;
    if dol.read(ADDR_HAND_PATTERNS, 24)? != clean.read(ADDR_HAND_PATTERNS, 24)? {
        return Err(Error::new(
            "Changed hand item part pairs in main.dol.".into(),
        ));
    }
    let mut checked = HashSet::new();
    for slot in 0..CHARACTERS {
        let selection = assets.iter().find(|r| r.choice.slot == slot);
        for track in 0..TRACKS {
            let desc = dol.desc(ADDR_SUBFILES, slot * TRACKS + track)?;
            if let Some(r) = selection
                && track < 2
            {
                let fingerprint = &r.models[track];
                let label = format!("slot {slot}, model track {track}");
                if desc.0[0] != 0x40b
                    || desc.0[1] != (0x4000_0000 | fingerprint.size as u32)
                    || desc.0[3] == 0
                    || u64::from(desc.0[2]) + u64::from(desc.0[3]) > limit
                {
                    return Err(Error::new(format!(
                        "{label}: invalid packed model descriptor"
                    )));
                }
                let bytes = disc
                    .load_subfile(&dol, slot * TRACKS + track)
                    .map_err(|e| Error::new(format!("{label}: {e}")))?;
                if !fingerprint.matches(&bytes) {
                    return Err(Error::new(format!(
                        "{label}: model or textures differ from the requested clone"
                    )));
                }
            } else {
                let source = selection.map_or(slot, |r| r.choice.anims);
                if desc != clean.desc(ADDR_SUBFILES, source * TRACKS + track)? {
                    return Err(Error::new(format!(
                        "slot {slot}, track {track}: expected the descriptor from slot {source}"
                    )));
                }
                if selection.is_some() && checked.insert(desc.0) {
                    compare_packed(
                        source_disc,
                        disc,
                        desc,
                        (0, 0),
                        &format!("slot {slot}, animation track {track}"),
                    )?;
                }
            }
        }
        if let Some(r) = selection {
            let (source_body, source_overlay) = clean.pair(r.choice.body)?;
            let overlay = if r.overlay {
                clean.private_entry(slot)?.ok_or_else(|| {
                    Error::new(format!("slot {slot}: expected a private ARAM entry"))
                })? as i8
            } else {
                source_overlay
            };
            let expected = if r.fitted {
                let [kind, raw, offset, packed] = dol.desc(ADDR_MASTER, overlay as usize)?.0;
                let limit = dol.desc(ADDR_MASTER, 515)?.0[3];
                if kind != 0x40b
                    || raw != (0x40000000 | r.body.size as u32)
                    || packed == 0
                    || offset.checked_add(packed).is_none_or(|end| end > limit)
                {
                    return Err(Error::new(format!(
                        "slot {slot}: invalid fitted ARAM body descriptor"
                    )));
                }
                (overlay, -1)
            } else {
                (source_body, overlay)
            };
            if dol.pair(slot)? != expected {
                return Err(Error::new(format!(
                    "slot {slot}: wrong ARAM body or overlay index"
                )));
            }
            let bytes = disc
                .effective_body(&dol, slot)
                .map_err(|e| Error::new(format!("slot {slot}, ARAM body: {e}")))?;
            if !r.body.matches(&bytes) {
                return Err(Error::new(format!(
                    "slot {slot}: ARAM body or textures differ from the requested clone"
                )));
            }
            if dol.desc(ADDR_MASTER, 432 + slot)?
                != clean.desc(ADDR_MASTER, 432 + r.choice.anims)?
            {
                return Err(Error::new(format!("slot {slot}: wrong ARAM track 15")));
            }
            compare_packed(
                source_disc,
                disc,
                clean.desc(ADDR_MASTER, 432 + r.choice.anims)?,
                (
                    clean.desc(ADDR_MASTER, 515)?.0[2],
                    dol.desc(ADDR_MASTER, 515)?.0[2],
                ),
                &format!("slot {slot}, ARAM track 15"),
            )?;
            verify_hand_files(source_disc, disc, clean, &dol, r.choice)?;
        }
    }
    let challenge = disc.load_rel(&dol, 2)?;
    if choices.iter().any(|row| row.slot != row.body) {
        crate::charid_switches::verify_challenge(&challenge)?;
        let mut models: [u8; CHARACTERS] = std::array::from_fn(|i| i as u8);
        for row in choices {
            models[row.slot] = row.body as u8;
        }
        if dol.read(crate::goomba::MODEL_IDS, CHARACTERS)? != models {
            return Err(Error::new("Wrong character model map in main.dol.".into()));
        }
    }
    crate::challenge_catalog::verify_rosters(source_disc, disc, clean, &dol)?;
    let written = Catalog::read(&challenge)?;
    catalog.verify(&written, choices, clean, &dol)?;
    written.verify_payloads(source_disc, disc)?;
    for (index, expected) in modules {
        let name = REL_NAMES[*index];
        let loaded;
        let bytes = if *index == 2 {
            &challenge
        } else {
            loaded = disc.load_rel(&dol, *index).map_err(|e| {
                Error::new(format!("{name}: cannot reload the finished module: {e}"))
            })?;
            &loaded
        };
        if !expected.matches(bytes) {
            return Err(Error::new(format!(
                "{name}: the finished module differs from the prepared patch"
            )));
        }
        if *index == 0 {
            verify_menu_archives(source_disc, disc, clean, bytes, choices)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::{fst_paths, u32_at};
    use crate::clone::{CloneArgs, clone};
    use std::fs::OpenOptions;
    use std::io::{Seek, SeekFrom, Write};
    use std::path::PathBuf;

    #[test]
    #[ignore = "requires the owner's extracted GYQE01 at MSSB_RETAIL_DISC"]
    fn finished_iso_rejects_an_altered_aram_hand_file() {
        let tmp = tempfile::tempdir().unwrap();
        let iso = tmp.path().join("hands.iso");
        let opts = CloneArgs {
            disc: PathBuf::from(std::env::var_os("MSSB_RETAIL_DISC").unwrap()),
            out: tmp.path().join("disc"),
            iso: Some(iso.clone()),
            source: "Goomba".into(),
            slots: vec!["29".into()],
            ..Default::default()
        };
        let mut progress = |_, label: &str| {
            if label == "Checking finished clone assets" {
                let original = Disc::folder(&opts.disc)?;
                let clean = Dol::new(original.system("main.dol")?)?;
                let disc = Disc::iso(&iso)?;
                let mut dol = Dol::new(disc.system("main.dol")?)?;
                let choice = Choice {
                    slot: 29,
                    body: 40,
                    anims: 40,
                };
                verify_hand_files(&original, &disc, &clean, &dol, choice)?;
                let selector = ADDR_MODELMAP + 29 * 2;
                dol.write(selector, &(-1i16).to_be_bytes())?;
                let err = verify_hand_files(&original, &disc, &clean, &dol, choice).unwrap_err();
                assert!(
                    err.message.contains("wrong hand pose event selector"),
                    "{err}"
                );

                let files = fst_paths(&disc.system("fst.bin")?)?;
                let archive = files
                    .iter()
                    .find(|(_, path)| path == "ZZZZ.dat")
                    .unwrap()
                    .0
                    .offset;
                let base = dol.desc(ADDR_MASTER, 515)?.0[2];
                let hand = dol.desc(ADDR_MASTER, 54 + 29 * 7)?.0[2];
                let offset = u64::from(base) + u64::from(hand);
                let byte = disc.read("ZZZZ.dat", offset, 1)?[0];
                let mut file = OpenOptions::new().write(true).open(&iso)?;
                file.seek(SeekFrom::Start(u64::from(archive) + offset))?;
                file.write_all(&[byte ^ 1])?;
            }
            Ok(())
        };
        let err = clone(&opts, &mut |_| {}, Some(&mut progress)).unwrap_err();
        assert!(
            err.message
                .contains("slot 29, ARAM hand file 257: packed resource differs"),
            "{err}"
        );
    }

    #[test]
    fn effectless_preview_still_requires_both_layouts_geometry_and_tracks() {
        let indices = [5, 6, 9, 11, 7, 8, 10, 12];
        let mut archive = [0u8; 128];
        for index in 5..=10 {
            archive[index * 4..index * 4 + 4].copy_from_slice(&64u32.to_be_bytes());
        }
        verify_preview_parts(&archive, &indices, true, "A").unwrap();
        assert!(verify_preview_parts(&archive, &indices, false, "C").is_err());
        for index in 5..=12 {
            let mut broken = archive;
            let invalid = if index < 11 { 0u32 } else { 64 };
            broken[index * 4..index * 4 + 4].copy_from_slice(&invalid.to_be_bytes());
            assert!(verify_preview_parts(&broken, &indices, true, "A").is_err());
        }
    }

    #[test]
    fn a_valid_first_part_does_not_excuse_a_missing_second_part() {
        let indices = [5, 6, 9, 11, 7, 8, 10, 12];
        let mut archive = [0u8; 128];
        for index in indices {
            let start = usize::from(index) * 4;
            archive[start..start + 4].copy_from_slice(&64u32.to_be_bytes());
        }
        verify_preview_parts(&archive, &indices, false, "test").unwrap();
        for missing in [0u32, 20, 127, u32::MAX] {
            archive[48..52].copy_from_slice(&missing.to_be_bytes());
            let error = verify_preview_parts(&archive, &indices, false, "test").unwrap_err();
            assert!(error.message.contains("word 12"), "{error}");
        }
    }

    #[test]
    #[ignore = "requires the owner's extracted GYQE01 at MSSB_RETAIL_DISC"]
    fn finished_iso_rejects_altered_menu_archives() {
        for table in [crate::menu::MENU_MODELS, crate::menu::MENU_MODELS_C] {
            let tmp = tempfile::tempdir().unwrap();
            let iso = tmp.path().join("preview.iso");
            let opts = CloneArgs {
                disc: PathBuf::from(std::env::var_os("MSSB_RETAIL_DISC").unwrap()),
                out: tmp.path().join("disc"),
                iso: Some(iso.clone()),
                source: "Goomba".into(),
                slots: vec!["29".into()],
                ..Default::default()
            };
            let mut progress = |_, label: &str| {
                if label == "Checking finished clone assets" {
                    let disc = Disc::iso(&iso)?;
                    let dol = Dol::new(disc.system("main.dol")?)?;
                    let rel = disc.load_rel(&dol, 0)?;
                    let data = crate::binary::rel_header(&rel)?.sections[5].0 as usize;
                    let desc = Descriptor::parse(&rel, data + table + 29 * 16)?;
                    let files = fst_paths(&disc.system("fst.bin")?)?;
                    let archive = files
                        .iter()
                        .find(|(_, p)| p == "ZZZZ.dat")
                        .unwrap()
                        .0
                        .offset;
                    let offset = u64::from(desc.0[2]) + 16;
                    let byte = disc.read("ZZZZ.dat", offset, 1)?[0];
                    let mut file = OpenOptions::new().write(true).open(&iso)?;
                    file.seek(SeekFrom::Start(u64::from(archive) + offset))?;
                    file.write_all(&[byte ^ 1])?;
                }
                Ok(())
            };
            let err = clone(&opts, &mut |_| {}, Some(&mut progress)).unwrap_err();
            assert!(
                err.message.contains("slot 29, menu preview")
                    && err.message.contains("packed resource differs"),
                "{err}"
            );
        }
    }

    #[test]
    #[ignore = "requires the owner's extracted GYQE01 at MSSB_RETAIL_DISC"]
    fn finished_iso_rejects_a_redirected_menu_or_game_module() {
        for (address, name) in [(0x800e8aa8, "menus.rel"), (0x800e8ab8, "game.rel")] {
            let tmp = tempfile::tempdir().unwrap();
            let iso = tmp.path().join("module.iso");
            let opts = CloneArgs {
                disc: PathBuf::from(std::env::var_os("MSSB_RETAIL_DISC").unwrap()),
                out: tmp.path().join("disc"),
                iso: Some(iso.clone()),
                source: "Goomba".into(),
                slots: vec!["29".into()],
                ..Default::default()
            };
            let mut progress = |_, label: &str| {
                if label == "Checking finished clone assets" {
                    let disc = Disc::iso(&iso)?;
                    let dol = Dol::new(disc.system("main.dol")?)?;
                    let pos = u64::from(u32_at(&disc.system("boot.bin")?, 0x420)?)
                        + dol.off(address, 16)? as u64;
                    // The Challenge module decompresses cleanly, but belongs to another slot.
                    let mut file = OpenOptions::new().write(true).open(&iso)?;
                    file.seek(SeekFrom::Start(pos))?;
                    file.write_all(&dol.desc(0x800e8ac8, 0)?.bytes())?;
                }
                Ok(())
            };
            let err = clone(&opts, &mut |_| {}, Some(&mut progress)).unwrap_err();
            assert!(
                err.message
                    .contains(&format!("{name}: the finished module differs")),
                "{err}"
            );
        }
    }
}
