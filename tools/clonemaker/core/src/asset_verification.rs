//! Verify the actual finished disc against the requested characters and their clean inputs.
use crate::binary::{Descriptor, Dol};
use crate::challenge_catalog::{CHARACTERS, Catalog, Choice, TRACKS};
use crate::colour::Recolour;
use crate::constants::{ADDR_MASTER, ADDR_SUBFILES};
use crate::custom_textures::Painted;
use crate::disc::Disc;
use crate::texture::Gpc;
use crate::{Error, Result};
use std::collections::HashSet;

struct Fingerprint {
    size: usize,
    digest: md5::Digest,
}
impl Fingerprint {
    fn of(bytes: &[u8]) -> Self {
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
        overlay: bool,
    ) -> Result<Self> {
        let make = |original: &Gpc| -> Result<Fingerprint> {
            let mut target = original.clone();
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

pub(super) fn verify(
    source_disc: &Disc,
    disc: &Disc,
    clean: &Dol,
    catalog: &Catalog,
    choices: &[Choice],
    assets: &[SlotAssets],
) -> Result<()> {
    let dol = Dol::new(disc.system("main.dol")?)?;
    let limit = disc.file_size("ZZZZ.dat")?;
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
            if dol.pair(slot)? != (source_body, overlay) {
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
            for part in 0..7 {
                if dol.desc(ADDR_MASTER, 54 + slot * 7 + part)?
                    != clean.desc(ADDR_MASTER, 54 + r.choice.body * 7 + part)?
                {
                    return Err(Error::new(format!(
                        "slot {slot}: wrong ARAM body resource {part}"
                    )));
                }
            }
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
    written.verify_payloads(source_disc, disc)
}
