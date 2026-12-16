//! Retail model code picks per-character behaviour from the roster ID: the setup and per-frame
//! model hooks, their re-tests, the hand masks, the mirror bone pairs and a few effect callbacks.
//! A clone wears its source's body, so translate the ID to the source's at those model decisions
//! only. Roster identity and stats stay intact. (The module began with the Goomba hand callbacks.)
use crate::{Error, Result, binary::Dol};

const COUNT: usize = 54;
const OPPOSITE_HAND: u32 = 0x800f77a8;
const SAME_HAND: u32 = 0x800f7720;
// Each retail hand-mask table is 34 words. The replacement needs just 54 signed bytes.
// The first table also holds the 54 model IDs, without extending any DOL section.
pub(crate) const MODEL_IDS: u32 = OPPOSITE_HAND + 56;
const TRANSLATE: u32 = 0x80024cc4;
const OPPOSITE_LOOKUP: u32 = 0x80024ca4;
const SAME_LOOKUP: u32 = 0x80024ce8;
const RANGE_CHECK: u32 = 0x28000035; // cmplwi r0, 53
// The words between the same-hand lookup and its retail fallback are free once the lookup is a
// table read: two small stubs for callers that cannot use `bl TRANSLATE` directly.
const FADE_STUB: u32 = 0x80024d08; // lbz r0, actor.character(r31); b TRANSLATE
const MIRROR_STUB: u32 = 0x80024d10; // leaf caller: keep LR in r5 around TRANSLATE
const MIRROR_SITE: u32 = 0x8001fd20;

/// `(site, retail word)`: an `extsb` of the roster ID that becomes `bl TRANSLATE`. Each caller
/// has saved LR, leaves r12 unused and compares again before reading CR0.
const HOOKS: [(u32, u32); 11] = [
    (0x800114b0, 0x7c040774), // fn_80011468: standalone frame update
    (0x8001d358, 0x7c040774), // fn_8001D2D4: Exhibition frame update
    (0x80017c3c, 0x7c000774), // fn_80017814: initial model setup
    (0x80017f50, 0x7c000774), // fn_80017DBC: model setup after reattachment
    (0x8004b818, 0x7c000774), // fn_8004B7F4: Goomba vs Paragoomba hand pair
    (0x8004bd88, 0x7c000774), // fn_8004BD6C: setup callback's bone/item selection
    (0x8004bb3c, 0x7c000774), // fn_8004BAEC: Petey vs Monty row of lbl_800FC388
    (0x8004ad04, 0x7c000774), // fn_8004ACF4: Dry Bones hit-by-pitch animation event
    (0x8004af1c, 0x7c000774), // fn_8004AE18: Boos skip the bone 30/34 effects
    (0x8004afec, 0x7c000774), // fn_8004AFA8: the same test
    (0x8004b0d8, 0x7c000774), // fn_8004AFA8: its inlined copy of fn_8004AE18
];
/// `(site, retail word, replacement)` for the sites that need more than the plain hook.
const EDITS: [(u32, u32, u32); 9] = [
    (0x800114b4, 0x3804fffa, 0x380cfffa), // subi r0, r12, 6
    (0x8001d35c, 0x3804fffa, 0x380cfffa),
    // fn_8004AC00 (Mario and Monty animation events) keeps the raw ID in r6 for a second test.
    (0x8004ac20, 0x88c30252, 0x88030252), // lbz r0, actor.character(r3)
    (0x8004ac24, 0x7cc00775, 0),          // extsb. r0, r6 -> bl TRANSLATE (sets CR0)
    (0x8004aca4, 0x7cc00774, 0x7d806378), // extsb r0, r6 -> mr r0, r12
    // fn_800521B0 / fn_8005240C: the Boo fade's key row (Boo row 0, anyone else row 1).
    (0x80052248, 0x881f0252, 1),
    (0x80052470, 0x881f0252, 1),
    // fn_8001FC4C (extra mirror bone pairs) is a leaf.
    (MIRROR_SITE, 0x7c050774, 2),
    (0x8001fd24, 0x3805fff0, 0x380cfff0), // subi r0, r12, 16
];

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

fn jump(from: u32, to: u32) -> u32 {
    0x48000000 | (to.wrapping_sub(from) & 0x03fffffc) // b
}

fn expect(dol: &Dol, addr: u32, expected: u32) -> Result<()> {
    if dol.u32(addr)? != expected {
        return Err(Error::new(format!(
            "Unrecognized character model logic at 0x{addr:08X}."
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

// The player card's secondary frame selector is a local switch with six constant
// returns. A byte per roster slot fits in its jump table, including IDs 52 and 53
// which share the retail default. The retired case bodies hold two fielder lookups.
const CARD: u32 = 0x80064918;
const FRAMES: u32 = 0x80109124;
const SWITCH: [u32; 9] = [
    0x7c600734, 0x28000033, 0x41810044, 0x3c608011, 0x5400103a, 0x38639124, 0x7c03002e, 0x7c0903a6,
    0x4e800420,
];
const FRAME_VALUES: [u8; 6] = [4, 1, 2, 5, 3, 0];
const SPLASH: [u32; 11] = [
    0x80063a14, 0x80063a8c, 0x80063ac0, 0x80063ae0, 0x80063b00, 0x80063b20, 0x80063b58, 0x80063b78,
    0x80063b98, 0x80063bb8, 0x80063bd8,
];
const DEPTH: u32 = 0x80063e0c;

fn patch_field_effects(dol: &mut Dol, models: &[u8; COUNT], ui_source: bool) -> Result<()> {
    for (i, op) in SWITCH.iter().enumerate() {
        expect(dol, CARD + 4 * i as u32, *op)?;
    }
    let cases = CARD + 4 * SWITCH.len() as u32;
    for (i, &frame) in FRAME_VALUES.iter().enumerate() {
        let addr = cases + 8 * i as u32;
        expect(dol, addr, 0x38600000 | u32::from(frame))?;
        expect(dol, addr + 4, 0x4e800020)?;
    }
    let mut frames = [0u8; COUNT];
    for (i, frame) in frames[..52].iter_mut().enumerate() {
        let addr = FRAMES + i as u32 * 4;
        let offset = dol.u32(addr)?.wrapping_sub(cases);
        if offset % 8 != 0 || offset / 8 >= FRAME_VALUES.len() as u32 {
            return Err(Error::new(format!(
                "Unrecognized player card frame at 0x{addr:08X}."
            )));
        }
        *frame = FRAME_VALUES[(offset / 8) as usize];
    }
    for site in SPLASH {
        expect(dol, site, 0x887b0252)?;
    }
    expect(dol, DEPTH, 0x88bb0252)?;

    let selected = if ui_source {
        models.map(|id| frames[id as usize])
    } else {
        frames
    };
    dol.write(FRAMES, &selected)?;
    words(
        dol,
        CARD,
        &[
            0x7c600734, // extsh r0,r3
            0x38600000, // li r3,0
            RANGE_CHECK,
            0x4d810020, // bgtlr
            0x3c608011, // lis r3,FRAMES@ha
            0x38639124, // addi r3,r3,FRAMES@l
            0x7c6300ae, // lbzx r3,r3,r0
            0x4e800020,
        ],
    )?;

    // fn_800639BC saves LR and sets CR0 after each load. Its unrolled scale
    // loop needs CTR and r0 intact. The Toad depth branch reads r5 twice.
    for (dst, sites, stub) in [(3, &SPLASH[..], CARD + 32), (5, &[DEPTH][..], CARD + 56)] {
        words(
            dol,
            stub,
            &[
                0x881b0252 | (dst << 21), // lbz dst,actor.character(r27)
                RANGE_CHECK | (dst << 16),
                0x4d810020,                                      // bgtlr
                0x3d80800f | (dst << 16),                        // addis r12,dst,MODEL_IDS@ha
                0x880c0000 | (dst << 21) | (MODEL_IDS & 0xffff), // lbz dst,MODEL_IDS@l(r12)
                0x4e800020,
            ],
        )?;
        for &site in sites {
            words(dol, site, &[branch(site, stub)])?;
        }
    }
    Ok(())
}

pub(crate) fn patch(
    dol: &mut Dol,
    slots: &[usize],
    sources: &[usize],
    ui_source: bool,
) -> Result<()> {
    let mut models: [u8; COUNT] = std::array::from_fn(|i| i as u8);
    let mut needed = false;
    for (&slot, &source) in slots.iter().zip(sources) {
        if slot >= COUNT || source >= COUNT {
            return Err(Error::new(format!(
                "Invalid model translation {slot} -> {source}."
            )));
        }
        models[slot] = source as u8;
        needed |= slot != source;
    }
    if !needed {
        return Ok(());
    }

    for (site, instruction) in HOOKS {
        expect(dol, site, instruction)?;
    }
    for (site, instruction, _) in EDITS {
        expect(dol, site, instruction)?;
    }
    for site in [OPPOSITE_LOOKUP, SAME_LOOKUP] {
        expect(dol, site, 0x88030252)?;
        expect(dol, site + 4, 0x7c030774)?;
    }
    let opposite_end = 0x80024ce0;
    let same_end = 0x80024d24;
    let opposite = hand_masks(dol, OPPOSITE_HAND, opposite_end, &models)?;
    let same = hand_masks(dol, SAME_HAND, same_end, &models)?;
    patch_field_effects(dol, &models, ui_source)?;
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
            0x7c0c0775, // extsb. r12, r0
            0x4e800020, // blr (r0 unsigned, r12 signed, CR0 = r12 against 0)
        ],
    )?;
    words(
        dol,
        FADE_STUB,
        &[0x881f0252, jump(FADE_STUB + 4, TRANSLATE)],
    )?;
    words(
        dol,
        MIRROR_STUB,
        &[
            0x7ca802a6, // mflr r5 (r5 is the dead copy this site was about to write)
            branch(MIRROR_STUB + 4, TRANSLATE),
            0x7ca803a6, // mtlr r5
            jump(MIRROR_STUB + 12, MIRROR_SITE + 4),
        ],
    )?;
    for (site, _) in HOOKS {
        words(dol, site, &[branch(site, TRANSLATE)])?;
    }
    for (site, _, replacement) in EDITS {
        let word = match replacement {
            0 => branch(site, TRANSLATE),
            1 => branch(site, FADE_STUB),
            2 => jump(site, MIRROR_STUB),
            word => word,
        };
        words(dol, site, &[word])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::Section;

    fn retail_fixture() -> Dol {
        let mut dol = Dol {
            data: vec![0; 0x110000],
            sections: vec![Section {
                offset: 0,
                address: 0x80000000,
                size: 0x110000,
            }],
        };
        for (addr, instruction) in HOOKS {
            words(&mut dol, addr, &[instruction]).unwrap();
        }
        for (addr, instruction, _) in EDITS {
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
        for &site in &SPLASH {
            words(&mut dol, site, &[0x887b0252]).unwrap();
        }
        words(&mut dol, DEPTH, &[0x88bb0252]).unwrap();
        words(&mut dol, CARD, &SWITCH).unwrap();
        for (i, &frame) in FRAME_VALUES.iter().enumerate() {
            words(
                &mut dol,
                CARD + 36 + 8 * i as u32,
                &[0x38600000 | u32::from(frame), 0x4e800020],
            )
            .unwrap();
        }
        for id in 0..52 {
            words(&mut dol, FRAMES + 4 * id, &[CARD + 36 + 8 * (id % 6)]).unwrap();
        }
        dol
    }

    #[test]
    fn routes_hand_masks_in_both_directions_and_preserves_other_slots() {
        let mut dol = retail_fixture();
        assert_eq!(hand_model(&dol, 40).unwrap(), 40);
        patch(&mut dol, &[1, 48, 40], &[41, 41, 2], true).unwrap();
        for slot in 0..COUNT {
            let model = match slot {
                1 | 48 => 41,
                40 => 2,
                _ => slot,
            };
            assert_eq!(hand_model(&dol, slot).unwrap(), model);
            for (table, default) in [(OPPOSITE_HAND, 2), (SAME_HAND, 1)] {
                let expected = if matches!(model, 40 | 41) {
                    0xff
                } else {
                    default
                };
                assert_eq!(dol.u8(table + slot as u32).unwrap(), expected);
            }
        }
        for (addr, _) in HOOKS {
            assert_eq!(dol.u32(addr).unwrap(), branch(addr, TRANSLATE));
        }
    }

    #[test]
    fn every_clone_gets_its_source_in_the_table_and_all_switch_sites_are_redirected() {
        let mut dol = retail_fixture();
        // Petey in a Toad slot, Boo in King Boo's slot, Mario in Monty's slot.
        patch(&mut dol, &[29, 37, 18], &[38, 14, 0], true).unwrap();
        for slot in 0..COUNT {
            let model = match slot {
                29 => 38,
                37 => 14,
                18 => 0,
                _ => slot,
            };
            assert_eq!(dol.u8(MODEL_IDS + slot as u32).unwrap(), model as u8);
        }
        let read = |addr: u32, n: u32| -> Vec<u32> {
            (0..n).map(|i| dol.u32(addr + i * 4).unwrap()).collect()
        };
        assert_eq!(
            read(TRANSLATE, 7),
            [
                0x28000035, 0x41810010, 0x3d80800f, 0x398c77e0, 0x7c0c00ae, 0x7c0c0775, 0x4e800020
            ]
        );
        // bl TRANSLATE from each plain hook; b/bl offsets are relative to the site.
        assert_eq!(dol.u32(0x8004bb3c).unwrap(), 0x4bfd9189);
        assert_eq!(dol.u32(0x8004ad04).unwrap(), 0x4bfd9fc1);
        // fn_8004AC00: lbz r0; bl TRANSLATE; ...; mr r0, r12
        assert_eq!(read(0x8004ac20, 2), [0x88030252, 0x4bfda0a1]);
        assert_eq!(dol.u32(0x8004aca4).unwrap(), 0x7d806378);
        // Boo fade rows: bl FADE_STUB, which loads the ID and falls into TRANSLATE.
        assert_eq!(dol.u32(0x80052248).unwrap(), 0x4bfd2ac1);
        assert_eq!(dol.u32(0x80052470).unwrap(), 0x4bfd2899);
        assert_eq!(read(FADE_STUB, 2), [0x881f0252, 0x4bffffb8]);
        // Mirror pairs: b MIRROR_STUB; the stub returns to the patched subi.
        assert_eq!(read(MIRROR_SITE, 2), [0x48004ff0, 0x380cfff0]);
        assert_eq!(
            read(MIRROR_STUB, 4),
            [0x7ca802a6, 0x4bffffb1, 0x7ca803a6, 0x4bffb008]
        );
        // The retail fallback returns on either side of the stubs are untouched.
        assert_eq!(read(0x80024ce0, 2), [0x38600002, 0x4e800020]);
        assert_eq!(read(0x80024d24, 2), [0x38600001, 0x4e800020]);
        assert_eq!(dol.u32(0x80024d20).unwrap(), 0); // not written (retail: a blr)
    }

    #[test]
    fn field_effects_follow_the_body_but_card_frames_follow_the_ui_setting() {
        for ui_source in [true, false] {
            let mut dol = retail_fixture();
            let before = dol.data.clone();
            patch(&mut dol, &[0, 52, 53], &[53, 3, 1], ui_source).unwrap();
            assert_eq!(before.len(), dol.data.len());
            for slot in 0..COUNT {
                let source = match slot {
                    0 => 53,
                    52 => 3,
                    53 => 1,
                    _ => slot,
                };
                let icon = if ui_source { source } else { slot };
                let expected = if icon < 52 { FRAME_VALUES[icon % 6] } else { 0 };
                assert_eq!(dol.u8(FRAMES + slot as u32).unwrap(), expected);
                assert_eq!(dol.u8(MODEL_IDS + slot as u32).unwrap(), source as u8);
            }
            for site in SPLASH {
                assert_eq!(dol.u32(site).unwrap(), branch(site, CARD + 32));
            }
            assert_eq!(dol.u32(DEPTH).unwrap(), branch(DEPTH, CARD + 56));
            assert_eq!(dol.u32(CARD + 80).unwrap(), 0x4e800020);
            assert_eq!(dol.u32(FRAMES + 56).unwrap(), CARD + 36 + 8 * (14 % 6));
        }
    }

    #[test]
    fn own_slots_leave_retail_code_intact_and_mismatches_fail_before_writing() {
        let mut dol = retail_fixture();
        let before = dol.data.clone();
        patch(&mut dol, &[], &[], true).unwrap();
        patch(&mut dol, &[29, 30], &[29, 30], true).unwrap();
        assert_eq!(dol.data, before);
        for addr in [
            0x800114b0,
            0x8004bb3c,
            0x8004ac24,
            0x80052470,
            0x8001fd24,
            CARD,
            CARD + 76,
            FRAMES,
            FRAMES + 204,
            DEPTH,
            SPLASH[10],
        ] {
            let mut damaged = retail_fixture();
            words(&mut damaged, addr, &[0]).unwrap();
            let before = damaged.data.clone();
            assert!(
                patch(&mut damaged, &[30], &[2], true).is_err(),
                "{addr:08X}"
            );
            assert_eq!(damaged.data, before);
        }
        assert!(patch(&mut dol, &[54], &[2], true).is_err());
    }
}
