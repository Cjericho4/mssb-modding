//! Challenge's actor-preview loader indexes two banks by (character × 19 + track).
//! GYQE01 challenge.rel .data+0x2398, as identified in mssb-dtk's rep_0610_assets.inc.
use crate::binary::{Descriptor, Dol, put_u32, rel_header, rel_self_relocs, u16_at};
use crate::constants::ADDR_SUBFILES;
use crate::{Error, Result};

pub(super) const CHARACTERS: usize = 54;
pub(super) const TRACKS: usize = 19;
const BANK_SIZE: usize = CHARACTERS * TRACKS;
const ROWS: usize = 2 * BANK_SIZE;
const TABLE: usize = 0x2398;
const FIXED: usize = 32; // actor archive, secondary file, auxiliary file and files 3..31
const EXTRA: usize = TABLE + (ROWS + FIXED) * 16;
const EXTRA_SELECTOR: usize = 0xa978;
const CAPTAIN_ORDER: u32 = 0x80108ec4;
const GROUPS: usize = 12;
const PRESETS: u64 = crate::stats::OFFSET + 0x4380;
const PRESETS_PER_GROUP: usize = 4;
const PRESET_BYTES: usize = 18;
const ROSTER_BYTES: usize = GROUPS * PRESETS_PER_GROUP * PRESET_BYTES;
const DATA: u8 = 5;
const RODATA: u8 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Resource {
    desc: Descriptor,
    // ADDR32 targets a NUL-terminated relative DVD path. Include its contents in comparisons.
    path: Option<(u32, String)>,
}

pub(super) struct Catalog {
    base: usize,
    files: Vec<Resource>,
    reloc_entries: Vec<Option<usize>>,
    fixed: Vec<Descriptor>,
    extras: Vec<Descriptor>,
}

#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub slot: usize,
    pub body: usize,
    pub anims: usize,
}

// A correct extra-file descriptor still selects the wrong file if this index moves.
fn verify_extra_selectors(data: &[u8]) -> Result<()> {
    for slot in 0..CHARACTERS {
        if usize::from(u16_at(data, EXTRA_SELECTOR + slot * 2)?) != slot {
            return Err(Error::new(format!(
                "Challenge slot {slot}: wrong extra file selector"
            )));
        }
    }
    Ok(())
}

// The first player can differ from the captain. Preserve both the group order
// and every preset byte, including empty slots and the nine trailing bytes.
pub(super) fn verify_rosters(
    source: &crate::disc::Disc,
    finished: &crate::disc::Disc,
    clean: &Dol,
    patched: &Dol,
) -> Result<()> {
    if clean.read(CAPTAIN_ORDER, GROUPS)? != patched.read(CAPTAIN_ORDER, GROUPS)? {
        return Err(Error::new("Challenge captain order changed".into()));
    }
    verify_presets(
        &source.read("ZZZZ.dat", PRESETS, ROSTER_BYTES)?,
        &finished.read("ZZZZ.dat", PRESETS, ROSTER_BYTES)?,
    )
}

fn verify_presets(expected: &[u8], actual: &[u8]) -> Result<()> {
    if expected.len() != ROSTER_BYTES || actual.len() != ROSTER_BYTES {
        return Err(Error::new("Truncated Challenge roster table".into()));
    }
    if let Some(i) = expected.iter().zip(actual).position(|(a, b)| a != b) {
        let preset = i / PRESET_BYTES;
        return Err(Error::new(format!(
            "Challenge roster changed in group {}, preset {}, byte {}",
            preset / PRESETS_PER_GROUP,
            preset % PRESETS_PER_GROUP,
            i % PRESET_BYTES
        )));
    }
    Ok(())
}

impl Catalog {
    pub fn read(rel: &[u8]) -> Result<Self> {
        let hdr = rel_header(rel)?;
        let err = || Error::new("Challenge preview catalog does not match GYQE01".into());
        let section = |i: u8| -> Result<(usize, &[u8])> {
            let &(off, size) = hdr.sections.get(i as usize).ok_or_else(err)?;
            Ok((
                off as usize,
                rel.get(off as usize..off as usize + size as usize)
                    .ok_or_else(err)?,
            ))
        };
        let (base, data) = section(DATA)?;
        let (_, rodata) = section(RODATA)?;
        if hdr.module != 1 || data.len() < EXTRA + 16 * CHARACTERS {
            return Err(err());
        }
        verify_extra_selectors(data)?;
        let mut reloc_entries = vec![None; ROWS];
        let mut files = (0..ROWS)
            .map(|i| {
                Ok(Resource {
                    desc: Descriptor::parse(data, TABLE + i * 16)?,
                    path: None,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        for r in rel_self_relocs(rel)? {
            let off = r.offset as usize;
            if r.section != Some(DATA) || !(TABLE..TABLE + ROWS * 16).contains(&off) {
                continue;
            }
            let i = (off - TABLE) / 16;
            if !(off - TABLE).is_multiple_of(16)
                || r.kind != 1
                || r.target_section != RODATA
                || reloc_entries[i].is_some()
            {
                return Err(err());
            }
            let tail = rodata.get(r.addend as usize..).ok_or_else(err)?;
            let end = tail.iter().position(|&b| b == 0).ok_or_else(err)?;
            let path = std::str::from_utf8(&tail[..end]).map_err(|_| err())?;
            files[i].path = Some((r.addend, path.to_owned()));
            reloc_entries[i] = Some(r.entry);
        }
        let descriptors = |start, count| {
            (0..count)
                .map(|i| Descriptor::parse(data, start + i * 16))
                .collect::<Result<Vec<_>>>()
        };
        Ok(Self {
            base,
            files,
            reloc_entries,
            fixed: descriptors(TABLE + ROWS * 16, FIXED)?,
            extras: descriptors(EXTRA, CHARACTERS)?,
        })
    }

    // Bank 1 names the smaller retail tracks (motb2 etc.). Bank 0 also names full-size
    // development files absent from the retail FST. Preserve that bank's distinct files.
    fn expected(
        &self,
        bank: usize,
        row: Choice,
        track: usize,
        retail: &Dol,
        patched: &Dol,
    ) -> Result<Resource> {
        let packed = |desc| Resource { desc, path: None };
        if track < 2 {
            return Ok(packed(
                patched.desc(ADDR_SUBFILES, row.slot * TRACKS + track)?,
            ));
        }
        let idx = row.anims * TRACKS + track;
        let wanted = &self.files[bank * BANK_SIZE + idx];
        let retail_desc = retail.desc(ADDR_SUBFILES, idx)?;
        if wanted == &self.files[BANK_SIZE + idx]
            && wanted.desc.0[1] == retail_desc.0[1]
            && wanted.desc.0[3] == retail_desc.0[3]
        {
            return Ok(packed(retail_desc));
        }
        Ok(wanted.clone())
    }

    pub fn patch(
        &self,
        rel: &mut [u8],
        choices: &[Choice],
        retail: &Dol,
        patched: &Dol,
    ) -> Result<()> {
        for &row in choices {
            for bank in 0..2 {
                for track in 0..TRACKS {
                    let idx = bank * BANK_SIZE + row.slot * TRACKS + track;
                    let entry = self.reloc_entries[idx].ok_or_else(|| Error::new(format!("missing retail path relocation for Challenge bank {bank}, slot {}, track {track}", row.slot)))?;
                    let resource = self.expected(bank, row, track, retail, patched)?;
                    let pos = self.base + TABLE + idx * 16;
                    rel[pos..pos + 16].copy_from_slice(&resource.desc.bytes());
                    if let Some((addend, _)) = resource.path {
                        put_u32(rel, entry + 4, addend)?;
                    } else {
                        // The offset delta still advances the loader to the next relocation.
                        rel[entry + 2] = 201; // R_DOLPHIN_NOP leaves the packed descriptor intact
                    }
                }
            }
            let pos = self.base + EXTRA + row.slot * 16;
            rel[pos..pos + 16].copy_from_slice(&self.extras[row.body].bytes());
        }
        Ok(())
    }

    pub fn verify_payloads(
        &self,
        source: &crate::disc::Disc,
        finished: &crate::disc::Disc,
    ) -> Result<()> {
        for (index, &d) in self.fixed.iter().enumerate() {
            crate::asset_verification::compare_packed(
                source,
                finished,
                d,
                (0, 0),
                &format!("Challenge shared file {index}"),
            )?;
        }
        for (slot, &d) in self.extras.iter().enumerate() {
            crate::asset_verification::compare_packed(
                source,
                finished,
                d,
                (0, 0),
                &format!("Challenge extra file for slot {slot}"),
            )?;
        }
        Ok(())
    }

    pub fn verify(
        &self,
        disk: &Self,
        choices: &[Choice],
        retail: &Dol,
        patched: &Dol,
    ) -> Result<()> {
        if self.fixed != disk.fixed {
            return Err(Error::new(
                "Challenge shared actor or auxiliary file changed".into(),
            ));
        }
        for slot in 0..CHARACTERS {
            let choice = choices.iter().find(|r| r.slot == slot);
            for bank in 0..2 {
                for track in 0..TRACKS {
                    let i = bank * BANK_SIZE + slot * TRACKS + track;
                    let expected = match choice {
                        Some(&r) => self.expected(bank, r, track, retail, patched)?,
                        None => self.files[i].clone(),
                    };
                    if disk.files[i] != expected {
                        return Err(Error::new(format!(
                            "Challenge bank {bank}, slot {slot}, track {track}: expected {expected:?}, read {:?}",
                            disk.files[i]
                        )));
                    }
                }
            }
            if disk.extras[slot] != self.extras[choice.map_or(slot, |r| r.body)] {
                return Err(Error::new(format!(
                    "Challenge slot {slot}: wrong extra resource"
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::{fst_paths, u32_at};
    use crate::clone::{CloneArgs, clone};
    use crate::disc::Disc;
    use std::fs::OpenOptions;
    use std::io::{Seek, SeekFrom, Write};
    use std::path::{Path, PathBuf};

    #[test]
    fn checks_every_preset_byte_even_in_empty_rows() {
        let original = [0xff; ROSTER_BYTES];
        verify_presets(&original, &original).unwrap();
        let short = &original[..ROSTER_BYTES - 1];
        assert!(verify_presets(&original, short).is_err());
        assert!(verify_presets(short, &original).is_err());
        let mut changed = original;
        changed[ROSTER_BYTES - 1] = 0;
        let err = verify_presets(&original, &changed).unwrap_err();
        assert!(err.message.contains("group 11, preset 3, byte 17"));
    }

    #[test]
    fn rejects_missing_or_redirected_extra_file_selectors() {
        let mut data = vec![0; EXTRA_SELECTOR];
        for id in 0..CHARACTERS {
            data.extend_from_slice(&(id as u16).to_be_bytes());
        }
        verify_extra_selectors(&data).unwrap();
        assert!(verify_extra_selectors(&data[..data.len() - 1]).is_err());
        for slot in [0, 29, 53] {
            let low = EXTRA_SELECTOR + 2 * slot + 1;
            data[low] ^= 1;
            let err = verify_extra_selectors(&data).unwrap_err();
            assert!(err.message.contains(&format!("slot {slot}:")));
            data[low] ^= 1;
        }
    }

    #[test]
    fn preserves_the_full_size_bank_when_retail_uses_other_animations() {
        // A tiny DOL section and synthetic assets keep this check independent of game data.
        let mut bytes = vec![0; 0x100 + 4 * TRACKS * 16];
        put_u32(&mut bytes, 0, 0x100).unwrap();
        put_u32(&mut bytes, 0x48, ADDR_SUBFILES).unwrap();
        put_u32(&mut bytes, 0x90, (4 * TRACKS * 16) as u32).unwrap();
        let mut dol = Dol::new(bytes).unwrap();
        let retail = Descriptor([0x40b, 0x4000_0050, 0x4000, 0x28]);
        let model = Descriptor([0x40b, 0x4000_0080, 0x6000, 0x44]);
        dol.set_desc(ADDR_SUBFILES, 2 * TRACKS + 3, retail).unwrap();
        dol.set_desc(ADDR_SUBFILES, 3 * TRACKS, model).unwrap();
        let distinct = Resource {
            path: Some((0x100, "char/nin02/motr.dat".into())),
            desc: Descriptor([0, 0x4000_0080, 0, 0x40]),
        };
        let mut files = vec![distinct.clone(); ROWS];
        files[BANK_SIZE + 2 * TRACKS + 3] = Resource {
            path: Some((0x200, "char/nin02/motr2.dat".into())),
            desc: Descriptor([0, retail.0[1], 0, retail.0[3]]),
        };
        let catalog = Catalog {
            base: 0,
            files,
            reloc_entries: vec![],
            fixed: vec![],
            extras: vec![],
        };
        let row = Choice {
            slot: 3,
            body: 1,
            anims: 2,
        };
        assert_eq!(catalog.expected(0, row, 3, &dol, &dol).unwrap(), distinct);
        assert_eq!(
            catalog.expected(1, row, 3, &dol, &dol).unwrap(),
            Resource {
                path: None,
                desc: retail
            }
        );
        for bank in 0..2 {
            assert_eq!(
                catalog.expected(bank, row, 0, &dol, &dol).unwrap(),
                Resource {
                    path: None,
                    desc: model
                }
            );
        }
    }

    // Deliberately swap two valid descriptors in bank 1 of the on-disc, compressed
    // Challenge REL. The extraction and the DOL's clone model descriptors stay correct.
    fn swap_finished_models(path: &Path) -> Result<()> {
        let finished = Disc::iso(path)?;
        let boot = finished.system("boot.bin")?;
        let dol = Dol::new(finished.system("main.dol")?)?;
        let address = 0x800e8ac8;
        let descriptor = dol.desc(address, 0)?;
        let mut rel = finished.load_rel(&dol, 2)?;
        let catalog = Catalog::read(&rel)?;
        let pos = |slot: usize| catalog.base + TABLE + (BANK_SIZE + slot * TRACKS) * 16;
        let first = Descriptor::parse(&rel, pos(29))?;
        let second = Descriptor::parse(&rel, pos(30))?;
        assert_ne!(first, second);
        rel[pos(29)..pos(29) + 16].copy_from_slice(&second.bytes());
        rel[pos(30)..pos(30) + 16].copy_from_slice(&first.bytes());
        let packed = crate::lzss::compress_optimal(&rel, 11, 4, 256)?;
        let files = fst_paths(&finished.system("fst.bin")?)?;
        let archive = &files.iter().find(|(_, p)| p == "aaaa.dat").unwrap().0;
        assert!(u64::from(descriptor.0[2]) + packed.len() as u64 <= u64::from(archive.size));
        let mut file = OpenOptions::new().write(true).open(path)?;
        file.seek(SeekFrom::Start(
            u64::from(archive.offset) + u64::from(descriptor.0[2]),
        ))?;
        file.write_all(&packed)?;
        let len_pos = u64::from(u32_at(&boot, 0x420)?) + dol.off(address, 16)? as u64 + 12;
        file.seek(SeekFrom::Start(len_pos))?;
        file.write_all(&(packed.len() as u32).to_be_bytes())?;
        Ok(())
    }

    #[test]
    #[ignore = "requires the owner's extracted GYQE01 at MSSB_RETAIL_DISC"]
    fn finished_iso_rejects_an_altered_challenge_preset() {
        let tmp = tempfile::tempdir().unwrap();
        let iso = tmp.path().join("preset.iso");
        let opts = CloneArgs {
            disc: PathBuf::from(std::env::var_os("MSSB_RETAIL_DISC").unwrap()),
            out: tmp.path().join("disc"),
            iso: Some(iso.clone()),
            source: "DK".into(),
            slots: vec!["49".into()],
            ..Default::default()
        };
        let mut progress = |_, label: &str| {
            if label == "Checking finished clone assets" {
                let disc = Disc::iso(&iso)?;
                let mut dol = Dol::new(disc.system("main.dol")?)?;
                let original = Disc::folder(&opts.disc)?;
                let clean = Dol::new(original.system("main.dol")?)?;
                verify_rosters(&original, &disc, &clean, &dol)?;
                dol.write(CAPTAIN_ORDER, &[0xff])?;
                assert!(
                    verify_rosters(&original, &disc, &clean, &dol)
                        .unwrap_err()
                        .message
                        .contains("captain order")
                );
                let files = fst_paths(&disc.system("fst.bin")?)?;
                let archive = files
                    .iter()
                    .find(|(_, path)| path == "ZZZZ.dat")
                    .unwrap()
                    .0
                    .offset;
                let entry = PRESETS + (11 * PRESETS_PER_GROUP * PRESET_BYTES) as u64;
                assert_eq!(disc.read("ZZZZ.dat", entry, 1)?, [48]);
                let mut file = OpenOptions::new().write(true).open(&iso)?;
                file.seek(SeekFrom::Start(u64::from(archive) + entry))?;
                file.write_all(&[19])?;
            }
            Ok(())
        };
        let err = clone(&opts, &mut |_| {}, Some(&mut progress)).unwrap_err();
        assert!(err.message.contains("group 11, preset 0, byte 0"), "{err}");
    }

    #[test]
    #[ignore = "requires the owner's extracted GYQE01 at MSSB_RETAIL_DISC"]
    fn finished_iso_rejects_swapped_challenge_models() {
        let tmp = tempfile::tempdir().unwrap();
        let iso = tmp.path().join("bad.iso");
        let opts = CloneArgs {
            disc: PathBuf::from(std::env::var_os("MSSB_RETAIL_DISC").unwrap()),
            out: tmp.path().join("disc"),
            iso: Some(iso.clone()),
            source: "DK".into(),
            slots: vec!["29:hue=blue".into(), "30:hue=green".into()],
            ..Default::default()
        };
        let mut damaged = false;
        let mut progress = |_, label: &str| {
            if label == "Checking finished clone assets" {
                swap_finished_models(&iso)?;
                damaged = true;
            }
            Ok(())
        };
        let err = clone(&opts, &mut |_| {}, Some(&mut progress)).unwrap_err();
        assert!(damaged);
        assert!(
            err.message.contains("Challenge bank 1, slot 29, track 0"),
            "{err}"
        );
        println!("{err}");
    }
}
