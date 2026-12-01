//! Retail Goomba hand callbacks select the model by character ID during setup and frame updates.
//! Translate the ID only at those model decisions. Roster identity and stats stay intact.
use crate::{Error, Result, binary::Dol};

const COUNT: usize = 54;
const OPPOSITE_HAND: u32 = 0x800f77a8;
const SAME_HAND: u32 = 0x800f7720;
// Each retail hand-mask table is 34 words. The replacement needs just 54 signed bytes.
// The first table also holds the 54 model IDs, without extending any DOL section.
const MODEL_IDS: u32 = OPPOSITE_HAND + 56;
const TRANSLATE: u32 = 0x80024cc4;
const OPPOSITE_LOOKUP: u32 = 0x80024ca4;
const SAME_LOOKUP: u32 = 0x80024ce8;
const RANGE_CHECK: u32 = 0x28000035; // cmplwi r0, 53

pub(crate) fn is_goomba(id: usize) -> bool {
    matches!(id, 40 | 41)
}

pub(crate) fn hand_model(dol: &Dol, slot: usize) -> Result<usize> {
    if slot >= COUNT {
        return Err(Error::new(format!("Invalid hand-model slot {slot}.")));
    }
    if dol.u32(OPPOSITE_LOOKUP + 4)? == RANGE_CHECK {
        let id = usize::from(dol.u8(MODEL_IDS + slot as u32)?);
        if id >= COUNT {
            return Err(Error::new(format!(
                "Invalid hand model {id} for slot {slot}."
            )));
        }
        Ok(id)
    } else {
        Ok(slot)
    }
}

fn branch(from: u32, to: u32) -> u32 {
    0x48000001 | (to.wrapping_sub(from) & 0x03fffffc) // bl
}

fn expect(dol: &Dol, addr: u32, expected: u32) -> Result<()> {
    if dol.u32(addr)? != expected {
        return Err(Error::new(format!(
            "Unrecognized Goomba hand logic at 0x{addr:08X}."
        )));
    }
    Ok(())
}

fn words(dol: &mut Dol, addr: u32, instructions: &[u32]) -> Result<()> {
    for (i, word) in instructions.iter().enumerate() {
        dol.write(addr + i as u32 * 4, &word.to_be_bytes())?;
    }
    Ok(())
}

// Retail fn_80024C6C branches to a two-instruction constant return for each hand.
// Materialize the exact signed result by roster ID, including IDs outside its 14..47 switch.
fn hand_masks(dol: &Dol, table: u32, fallback: u32, models: &[u8; COUNT]) -> Result<Vec<u8>> {
    models
        .iter()
        .map(|&id| {
            let addr = if (14..48).contains(&id) {
                dol.u32(table + u32::from(id - 14) * 4)?
            } else {
                fallback
            };
            if !(0x80024cd0..=0x80024d24).contains(&addr) || addr % 4 != 0 {
                return Err(Error::new("Unexpected subitem hand-mask switch.".into()));
            }
            let instruction = dol.u32(addr)?;
            expect(dol, addr + 4, 0x4e800020)?; // blr
            let value = instruction as i16;
            if instruction >> 16 != 0x3860 || !(-1..=2).contains(&value) {
                return Err(Error::new("Unexpected subitem hand-mask value.".into()));
            }
            Ok(value as u8)
        })
        .collect()
}

fn install_lookup(dol: &mut Dol, site: u32, table: u32, fallback: u32, masks: &[u8]) -> Result<()> {
    dol.write(table, masks)?;
    words(
        dol,
        site,
        &[
            0x88030252, // lbz r0, actor.character(r3)
            RANGE_CHECK,
            0x41810000 | (fallback - (site + 8)), // bgt retail fallback
            0x3c60800f,                           // lis r3, table@ha
            0x38630000 | (table & 0xffff),        // addi r3, r3, table@l
            0x7c6300ae,                           // lbzx r3, r3, r0
            0x7c630774,                           // extsb r3, r3
            0x4e800020,                           // blr
        ],
    )
}

pub(crate) fn patch(dol: &mut Dol, slots: &[usize], sources: &[usize]) -> Result<()> {
    let mut models: [u8; COUNT] = std::array::from_fn(|i| i as u8);
    let mut needed = false;
    for (&slot, &source) in slots.iter().zip(sources) {
        if is_goomba(slot) || is_goomba(source) {
            models[slot] = source as u8;
            needed = true;
        }
    }
    if !needed {
        return Ok(());
    }

    // These callers save LR and leave r12 unused. Their next comparison sets CR0.
    let hooks = [
        (0x800114b0, 0x7c040774), // standalone frame update
        (0x8001d358, 0x7c040774), // Exhibition frame update inside fn_8001D2D4
        (0x80017c3c, 0x7c000774), // initial model setup
        (0x80017f50, 0x7c000774), // model setup after reattachment
        (0x8004b818, 0x7c000774), // Goomba vs Paragoomba hand pair
        (0x8004bd88, 0x7c000774), // setup callback's bone/item selection
    ];
    for (site, instruction) in hooks {
        expect(dol, site, instruction)?;
    }
    let frame_indices = [0x800114b4, 0x8001d35c];
    for site in frame_indices {
        expect(dol, site, 0x3804fffa)?;
    }
    for site in [OPPOSITE_LOOKUP, SAME_LOOKUP] {
        expect(dol, site, 0x88030252)?;
        expect(dol, site + 4, 0x7c030774)?;
    }
    let opposite_end = 0x80024ce0;
    let same_end = 0x80024d24;
    let opposite = hand_masks(dol, OPPOSITE_HAND, opposite_end, &models)?;
    let same = hand_masks(dol, SAME_HAND, same_end, &models)?;
    install_lookup(dol, OPPOSITE_LOOKUP, OPPOSITE_HAND, opposite_end, &opposite)?;
    install_lookup(dol, SAME_LOOKUP, SAME_HAND, same_end, &same)?;
    dol.write(MODEL_IDS, &models)?;

    // Reuse the retired branches between the opposite-hand return and its fallback.
    words(
        dol,
        TRANSLATE,
        &[
            RANGE_CHECK,
            0x41810010, // bgt sign_extend (preserve retail sentinel IDs)
            0x3d80800f, // lis r12, MODEL_IDS@ha
            0x398c0000 | (MODEL_IDS & 0xffff), // addi r12, r12, MODEL_IDS@l
            0x7c0c00ae, // lbzx r0, r12, r0
            0x7c0c0774, // extsb r12, r0
            0x4e800020, // blr (r0 unsigned, r12 signed)
        ],
    )?;
    for (site, _) in hooks {
        words(dol, site, &[branch(site, TRANSLATE)])?;
    }
    for site in frame_indices {
        words(dol, site, &[0x380cfffa])?;
    } // subi r0, r12, 6
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::Section;

    fn retail_fixture() -> Dol {
        let mut dol = Dol {
            data: vec![0; 0x100000],
            sections: vec![Section {
                offset: 0,
                address: 0x80000000,
                size: 0x100000,
            }],
        };
        for (addr, instruction) in [
            (0x800114b0, 0x7c040774),
            (0x800114b4, 0x3804fffa),
            (0x8001d358, 0x7c040774),
            (0x8001d35c, 0x3804fffa),
            (0x80017c3c, 0x7c000774),
            (0x80017f50, 0x7c000774),
            (0x8004b818, 0x7c000774),
            (0x8004bd88, 0x7c000774),
        ] {
            words(&mut dol, addr, &[instruction]).unwrap();
        }
        for (base, table, default, special, normal) in [
            (OPPOSITE_LOOKUP, OPPOSITE_HAND, 0x80024ce0, 0x80024cd0, 2),
            (SAME_LOOKUP, SAME_HAND, 0x80024d24, 0x80024d14, 1),
        ] {
            words(&mut dol, base, &[0x88030252, 0x7c030774]).unwrap();
            words(&mut dol, special, &[0x3860ffff, 0x4e800020]).unwrap();
            words(&mut dol, default, &[0x38600000 | normal, 0x4e800020]).unwrap();
            for id in 14..48 {
                let target = if matches!(id, 40 | 41) {
                    special
                } else {
                    default
                };
                words(&mut dol, table + 4 * (id - 14), &[target]).unwrap();
            }
        }
        dol
    }

    #[test]
    fn routes_hand_masks_in_both_directions_and_preserves_other_slots() {
        let mut dol = retail_fixture();
        assert_eq!(hand_model(&dol, 40).unwrap(), 40);
        patch(&mut dol, &[1, 48, 40], &[41, 41, 2]).unwrap();
        for slot in 0..COUNT {
            let model = match slot {
                1 | 48 => 41,
                40 => 2,
                _ => slot,
            };
            assert_eq!(hand_model(&dol, slot).unwrap(), model);
            for (table, default) in [(OPPOSITE_HAND, 2), (SAME_HAND, 1)] {
                let expected = if is_goomba(model) { 0xff } else { default };
                assert_eq!(dol.u8(table + slot as u32).unwrap(), expected);
            }
        }
        for addr in [
            0x800114b0, 0x8001d358, 0x80017c3c, 0x80017f50, 0x8004b818, 0x8004bd88,
        ] {
            assert_eq!(dol.u32(addr).unwrap(), branch(addr, TRANSLATE));
        }
    }

    #[test]
    fn unrelated_models_leave_retail_code_intact_and_mismatches_fail_before_writing() {
        let mut dol = retail_fixture();
        let before = dol.data.clone();
        patch(&mut dol, &[29, 30], &[2, 2]).unwrap();
        assert_eq!(dol.data, before);
        words(&mut dol, 0x800114b0, &[0]).unwrap();
        let before = dol.data.clone();
        assert!(patch(&mut dol, &[30], &[40]).is_err());
        assert_eq!(dol.data, before);
    }
}
