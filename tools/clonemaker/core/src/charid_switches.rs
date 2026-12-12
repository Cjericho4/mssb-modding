//! game.rel and challenge.rel code that special-cases a character by roster ID. A clone keeps its slot's ID but
//! wears its source's body, voice and (by default) stat row, so these tests must see the source.
//!
//! A direct ID test starts at the instruction that loads the ID. It becomes a branch to a stub appended to the
//! executable section, which repeats the load and looks the ID up in the slot-to-source table
//! that `goomba.rs` writes into main.dol (`MODEL_IDS`, a fixed address, so no relocation is
//! needed). The stubs use no LR, so leaf functions are fine; every site compares again before
//! reading CR0. IDs above 53 (sentinels) keep the loaded value.
use crate::binary::{put_u32, u32_at};
use crate::goomba::MODEL_IDS;
use crate::rel_text::{CHALLENGE_TEXT, GAME_TEXT, branch, relocated_text_words};
use crate::{Error, Result};

const COUNT: usize = 54;

/// Section-relative site, retail load, register that receives the ID, free scratch register.
type Site = (usize, u32, u32, u32);

const SITES: &[Site] = &[
    // Hit by pitch (fn_3_6C4D0): 0x26 takes the Petey path, 0x30..0x33 the Dry Bones one
    // (model off, bone-pile element fn_3_6A2A4(id), which indexes elements by id - 0x1F).
    (0x6c6d8, 0x88980252, 4, 12), // lbz r4, actor.character(r24)
    (0x6c730, 0x88780252, 3, 12), // lbz r3, actor.character(r24): the element's argument
    // The Toy Field copy (fn_3_E1478).
    (0xe18e8, 0x889f0252, 4, 12),
    (0xe1928, 0x887f0252, 3, 12),
    // fn_3_6A300 places the bone pile's marker by Dry Bones colour.
    (0x6a350, 0x88050252, 0, 12),
    // Pitcher follow-up (fn_3_64BDC): no wind-up for 0xB / 0x1B, clip 0x3F for 3, 0xE, 0x25,
    // 0x26 and unique index 0x17 (read from the family row of the translated ID).
    (0x65264, 0x889c0252, 4, 12),
    (0x654a0, 0x889c0252, 4, 12),
    // Contact sound (fn_3_8CD74): DK 0x1AF, Petey 0x1B0.
    (0x8d628, 0xa87f0062, 3, 12), // lha r3, g_Batter.charID(r31)
    // Batter effect (fn_3_6AA98): skipped for DK, Diddy and Yoshi.
    (0x6aaac, 0xa8030062, 0, 12), // lha r0, g_Batter.charID(r3)
    // fn_3_21AA8 gives DK and Bowser an extra runner stage in the versus scene.
    (0x21b04, 0xa80300e2, 0, 12), // lha r0, runner.charID(r3)
    // minigameUpdateResultsScene keeps Petey at the middle depth in the winning row.
    (0xe1144, 0x881718d0, 0, 12), // lbz r0, playerSlots.charID[i](r23)
];

// Challenge captain star (fn_3_6EF1C): twelve `lha r23, stats.CharID(r3); cmpwi r23, captain`
// tests, 0x28 apart, each overwriting CaptainStarHitPitch with that captain's star if bought,
// else 0. r12 is live there (a "bought" flag); r22 is a temporary reloaded before every use.
const CAPTAIN_FIRST: usize = 0x6f2f4;
const CAPTAIN_STEP: usize = 0x28;
const CAPTAIN_LOAD: u32 = 0xaae30024;
const CAPTAIN_IDS: [u32; 12] = [0, 1, 2, 3, 4, 5, 6, 17, 10, 11, 9, 19];

// These lookups use characterStaticIndexes[id].requirementRow. The original
// ID stays live for sound playback. The runner also needs the slot's six-byte
// timing offset in r6 after the family test.
const RUNNER_ADD: u32 = 0x7c653214;
const FAMILY_SITES: &[(usize, u32, u32)] = &[
    (0x70358, 0x1c640006, 4), // Hit-by-pitch bounds
    (0x7212c, 0x1c640006, 4), // Same test inside pitchInAirFunction
    (0x27568, 0x1c000006, 0), // Magikoopa catch effect
    (0x6326c, RUNNER_ADD, 3), // Sliding classes
    (0x633a8, 0x1c000006, 0), // Koopa runner
    (0x65648, 0x1c000006, 0), // Waluigi pitcher
    (0x240c0, 0x1c030006, 3), // Home run sound frame
    (0x2455c, 0x1c030006, 3), // Replay sound frame
    (0x23098, 0x1c030006, 3), // Championship sound frame
];

fn family_lookup(entry: usize, site: usize, original: u32, id: u32) -> [u32; 10] {
    // r12 is dead at all nine sites. Each path sets CR0 again before use.
    let row = if original == RUNNER_ADD {
        0x7c656214 // add r3,r5,r12
    } else {
        0x7d806378 | ((original & 0x03e00000) >> 5) // mr destination,r12
    };
    [
        0x28000035 | (id << 16), // cmplwi id,53
        0x4181001c,              // bgt original
        0x3d800000 | (MODEL_IDS >> 16),
        0x398c0000 | (MODEL_IDS & 0xffff),
        0x7d8c00ae | (id << 11), // lbzx r12,r12,id
        0x1d8c0006,              // mulli r12,r12,6
        row,
        branch(entry + 28, site + 4),
        original,
        branch(entry + 36, site + 4),
    ]
}

fn model_lookup(entry: usize, site: usize, load: u32, reg: u32, scratch: u32) -> [u32; 7] {
    [
        load,
        0x28000035 | (reg << 16),                         // cmplwi reg, 53
        0x41810010,                                       // bgt return
        0x3c000000 | (scratch << 21) | (MODEL_IDS >> 16), // lis scratch, MODEL_IDS@ha
        0x38000000 | (scratch << 21) | (scratch << 16) | (MODEL_IDS & 0xffff), // addi
        0x7c0000ae | (reg << 21) | (scratch << 16) | (reg << 11), // lbzx reg, scratch, reg
        branch(entry + 24, site + 4),
    ]
}

const PREVIEW_LOAD: usize = 0x14018;
// The actor switch, hand selectors and Mario event check consume the body ID.
// The file selectors and actor stores still consume the original roster ID.
const PREVIEW_STUB_BYTES: usize = 7 * 4;
const PREVIEW_SITES: &[(usize, u32, &[u32])] = &[
    (
        PREVIEW_LOAD,
        0x881f0252,
        &[0x7c000774, 0x2800002f, 0x418106c8],
    ),
    // fn_1_CDC8 and fn_1_D13C select a pair at .data+0xf4e8. Neither switch
    // defines its index for an ordinary slot. Petey also takes the second pass when the flag is clear.
    (0xce68, 0x88030040, &[0x2c000027, 0x4182004c]),
    (0xd07c, 0x7c0300ae, &[0x28000026, 0x4082000c]),
    (0xd1c4, 0x88030040, &[0x2c000027, 0x4182004c]),
    (0x1413c, 0x7c1b18ae, &[0x2c000027, 0x4182004c]),
    (0x14428, 0x7c1b18ae, &[0x2c000027, 0x4182004c]),
    (
        0x17244,
        0x88050040,
        &[0x7ca63a14, 0x2c000000, 0x7cba512e, 0x41820008],
    ),
];

fn preview_error() -> Error {
    Error::new("Unrecognized Challenge preview character or hand selector.".into())
}

fn preview_code() -> Vec<u8> {
    let mut code = Vec::new();
    for &(site, load, _) in PREVIEW_SITES {
        let entry = CHALLENGE_TEXT.retail_size + code.len();
        code.extend(
            model_lookup(entry, site, load, 0, 12)
                .into_iter()
                .flat_map(u32::to_be_bytes),
        );
    }
    code
}

fn check_preview(rel: &[u8], patched: bool) -> Result<usize> {
    let (start, len) = CHALLENGE_TEXT.bounds(rel)?;
    let original = CHALLENGE_TEXT.retail_size;
    let relocated = relocated_text_words(rel)?;
    let code = preview_code();
    let growth = if patched {
        code.len().next_multiple_of(32)
    } else {
        0
    };
    if len != original + growth
        || (patched
            && (rel[start + original..start + original + code.len()] != code
                || relocated.range(original..len).next().is_some()))
    {
        return Err(preview_error());
    }
    for (i, &(site, load, following)) in PREVIEW_SITES.iter().enumerate() {
        let first = if patched {
            branch(site, original + i * PREVIEW_STUB_BYTES)
        } else {
            load
        };
        for (j, expected) in std::iter::once(first)
            .chain(following.iter().copied())
            .enumerate()
        {
            let offset = site + j * 4;
            if relocated.contains(&offset) || u32_at(rel, start + offset)? != expected {
                return Err(preview_error());
            }
        }
    }
    Ok(start)
}

pub(super) fn patch_challenge(rel: &mut Vec<u8>) -> Result<()> {
    let start = check_preview(rel, false)?;
    CHALLENGE_TEXT.append(rel, preview_code())?;
    for (i, &(site, _, _)) in PREVIEW_SITES.iter().enumerate() {
        put_u32(
            rel,
            start + site,
            branch(site, CHALLENGE_TEXT.retail_size + i * PREVIEW_STUB_BYTES),
        )?;
    }
    Ok(())
}

pub(super) fn verify_challenge(rel: &[u8]) -> Result<()> {
    check_preview(rel, true).map(|_| ())
}

fn unexpected() -> Error {
    Error::new("Unrecognized GYQE01 character special-case instructions in game.rel.".into())
}

fn sites(captain_star: bool) -> Vec<Site> {
    let mut all = SITES.to_vec();
    if captain_star {
        all.extend((0..12).map(|k| (CAPTAIN_FIRST + k * CAPTAIN_STEP, CAPTAIN_LOAD, 23, 22)));
    }
    all
}

/// Redirect the special-case tests for every clone that is not in its own slot. `captain_star`
/// is false when the stat rows were not copied: the star byte is then the slot's own, and the
/// retail test on the slot's ID is the matching one. Returns whether game.rel changed.
pub(crate) fn patch(
    rel: &mut Vec<u8>,
    slots: &[usize],
    sources: &[usize],
    captain_star: bool,
    donor_ui_gameplay: bool,
) -> Result<bool> {
    if slots
        .iter()
        .zip(sources)
        .all(|(slot, source)| slot == source)
    {
        return Ok(false);
    }
    if slots.iter().chain(sources).any(|&id| id >= COUNT) {
        return Err(unexpected());
    }
    let (text_start, text_len) = GAME_TEXT.bounds(rel)?;
    let sites = sites(captain_star);
    let relocated = relocated_text_words(rel)?;
    for &(site, load, reg, scratch) in &sites {
        if u32_at(rel, text_start + site)? != load
            || relocated.contains(&site)
            || (load >> 21) & 31 != reg
            || scratch == reg
        {
            return Err(unexpected());
        }
    }
    for (k, &id) in CAPTAIN_IDS.iter().enumerate() {
        // cmpwi r23, captain: the chain is the one this patch describes.
        if captain_star
            && u32_at(rel, text_start + CAPTAIN_FIRST + k * CAPTAIN_STEP + 4)? != 0x2c170000 | id
        {
            return Err(unexpected());
        }
    }

    let family_sites = if donor_ui_gameplay { FAMILY_SITES } else { &[] };
    for &(site, word, _) in family_sites {
        if u32_at(rel, text_start + site)? != word || relocated.contains(&site) {
            return Err(unexpected());
        }
    }
    let mut extra = Vec::new();
    for &(site, load, reg, scratch) in &sites {
        let entry = text_len + extra.len();
        let body = model_lookup(entry, site, load, reg, scratch);
        for word in body {
            extra.extend_from_slice(&word.to_be_bytes());
        }
        put_u32(rel, text_start + site, branch(site, entry))?;
    }
    for &(site, word, id) in family_sites {
        let entry = text_len + extra.len();
        for op in family_lookup(entry, site, word, id) {
            extra.extend_from_slice(&op.to_be_bytes());
        }
        put_u32(rel, text_start + site, branch(site, entry))?;
    }
    GAME_TEXT.append(rel, extra)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_preview_guards_dispatch_and_hand_selectors_before_and_after_patching() {
        let len = CHALLENGE_TEXT.retail_size;
        let start = 0xd4;
        let imports = start + len + 0x40;
        let mut clean = vec![0; imports + 56];
        for (field, value) in [
            (0, 1),
            (0xc, 17),
            (0x10, 0x4c),
            (0x1c, 3),
            (0x24, imports + 16),
            (0x28, imports),
            (0x2c, 16),
            (0x48, imports + 16),
            (0x54, start + 1),
            (0x58, len),
            (0x5c, start + len),
            (0x60, 0x40),
            (imports + 4, imports + 16),
            (imports + 8, 1),
            (imports + 12, imports + 48),
            (imports + 16, 0xca01),
            (imports + 24, 0xcb00),
            (imports + 48, 0xcb00),
        ] {
            put_u32(&mut clean, field, value as u32).unwrap();
        }
        for &(site, load, following) in PREVIEW_SITES {
            put_u32(&mut clean, start + site, load).unwrap();
            for (i, &word) in following.iter().enumerate() {
                put_u32(&mut clean, start + site + 4 * (i + 1), word).unwrap();
            }
        }
        let mut rel = clean.clone();
        patch_challenge(&mut rel).unwrap();
        verify_challenge(&rel).unwrap();
        assert_eq!(rel.len(), clean.len() + 224);
        assert_eq!(
            u32_at(&rel, start + PREVIEW_LOAD).unwrap(),
            branch(PREVIEW_LOAD, len)
        );
        assert_eq!(
            u32_at(&rel, start + len + 24).unwrap(),
            branch(len + 24, PREVIEW_LOAD + 4)
        );
        for (i, &(site, _, following)) in PREVIEW_SITES.iter().enumerate() {
            let mut wrong_lookup = rel.clone();
            wrong_lookup[start + len + i * PREVIEW_STUB_BYTES + 20] ^= 1;
            assert!(verify_challenge(&wrong_lookup).is_err());
            for j in 0..=following.len() {
                let offset = start + site + j * 4;
                let mut bad = clean.clone();
                bad[offset] ^= 1;
                let before = bad.clone();
                assert!(patch_challenge(&mut bad).is_err());
                assert_eq!(before, bad);
                let mut bad = rel.clone();
                bad[offset] ^= 1;
                assert!(verify_challenge(&bad).is_err());
            }
        }
        put_u32(&mut clean, imports + 24, 0xffff_c900).unwrap();
        put_u32(
            &mut clean,
            imports + 32,
            ((PREVIEW_LOAD - 0xffff) as u32) << 16 | 0x0100,
        )
        .unwrap();
        put_u32(&mut clean, imports + 40, 0xcb00).unwrap();
        assert!(patch_challenge(&mut clean).is_err());
    }

    const RETAIL_TEXT_SIZE: usize = 0x16e3a4;

    fn fixture(text_len: usize) -> Vec<u8> {
        let end = 0xd4 + text_len;
        let imports = end + 0x40;
        let mut rel = vec![0; imports + 16 + 72 + 8];
        for (field, value) in [
            (0, 3),
            (0x0c, 17),
            (0x10, 0x4c),
            (0x1c, 3),
            (0x24, imports + 16),
            (0x28, imports),
            (0x2c, 16),
            (0x48, imports + 16),
            (0x54, 0xd5),
            (0x58, text_len),
            (0x5c, end),
            (0x60, 0x40),
            (imports, 0),
            (imports + 4, imports + 16),
            (imports + 8, 3),
            (imports + 12, imports + 88),
        ] {
            put_u32(&mut rel, field, value as u32).unwrap();
        }
        // Module 0: SECTION 1, six NOPs to skip 6 * 0xffff bytes, a REL24 on the `bl` at
        // text+0x6c6ec (just after the first site), END. Module 3: END only.
        let mut stream = vec![(0u32, 202u32, 1u32)];
        stream.extend([(0xffff, 201, 0); 6]);
        stream.extend([(0xc6f2, 10, 0), (0, 203, 0)]);
        for (i, (delta, kind, section)) in stream.into_iter().enumerate() {
            put_u32(
                &mut rel,
                imports + 16 + i * 8,
                delta << 16 | kind << 8 | section,
            )
            .unwrap();
        }
        put_u32(&mut rel, imports + 88, 203 << 8).unwrap();
        for &(site, word, _) in FAMILY_SITES {
            put_u32(&mut rel, 0xd4 + site, word).unwrap();
        }
        for (site, word, _, _) in sites(true) {
            put_u32(&mut rel, 0xd4 + site, word).unwrap();
        }
        for (k, id) in CAPTAIN_IDS.into_iter().enumerate() {
            put_u32(
                &mut rel,
                0xd4 + CAPTAIN_FIRST + k * CAPTAIN_STEP + 4,
                0x2c170000 | id,
            )
            .unwrap();
        }
        rel
    }

    #[test]
    fn own_slots_and_no_clones_keep_the_retail_module() {
        let mut bytes = vec![];
        assert!(!patch(&mut bytes, &[], &[], true, false).unwrap());
        assert!(!patch(&mut bytes, &[29, 2], &[29, 2], true, false).unwrap());
        assert!(bytes.is_empty());
    }

    #[test]
    fn each_site_jumps_to_a_stub_that_reloads_translates_and_returns() {
        for (text_len, captain) in [
            (RETAIL_TEXT_SIZE, true),
            (RETAIL_TEXT_SIZE, false),
            // after release_points has appended its own stubs
            (RETAIL_TEXT_SIZE + 0x9c, true),
        ] {
            let mut rel = fixture(text_len);
            let original = rel.clone();
            assert!(patch(&mut rel, &[30], &[48], captain, false).unwrap());
            let sites = sites(captain);
            assert_eq!(sites.len(), if captain { 23 } else { 11 });
            let growth = (sites.len() * 28).next_multiple_of(32);
            assert_eq!(rel.len(), original.len() + growth);
            assert_eq!(u32_at(&rel, 0x58).unwrap() as usize, text_len + growth);
            assert_eq!(
                u32_at(&rel, 0x5c).unwrap() as usize,
                0xd4 + text_len + growth
            );
            for (i, &(site, load, reg, scratch)) in sites.iter().enumerate() {
                let stub = text_len + i * 28;
                assert_eq!(u32_at(&rel, 0xd4 + site).unwrap(), branch(site, stub));
                let word = |k: usize| u32_at(&rel, 0xd4 + stub + k * 4).unwrap();
                assert_eq!(word(0), load);
                assert_eq!(word(1) & 0xffe0ffff, 0x28000035);
                assert_eq!((word(1) >> 16) & 31, reg);
                assert_eq!(word(2), 0x41810010);
                assert_eq!(word(3), 0x3c00800f | (scratch << 21));
                assert_eq!(word(4), 0x380077e0 | (scratch << 21) | (scratch << 16));
                assert_eq!(word(6), branch(stub + 24, site + 4));
            }
            // The first stub in full: lbz r4; cmplwi r4,53; bgt; lis r12; addi r12; lbzx r4,r12,r4.
            let first: Vec<u32> = (0..6)
                .map(|k| u32_at(&rel, 0xd4 + text_len + k * 4).unwrap())
                .collect();
            assert_eq!(
                first,
                [
                    0x88980252, 0x28040035, 0x41810010, 0x3d80800f, 0x398c77e0, 0x7c8c20ae
                ]
            );
            if captain {
                // lha r23; cmplwi r23,53; bgt; lis r22; addi r22; lbzx r23,r22,r23
                let stub = 0xd4 + text_len + SITES.len() * 28;
                let words: Vec<u32> = (0..6)
                    .map(|k| u32_at(&rel, stub + k * 4).unwrap())
                    .collect();
                assert_eq!(
                    words,
                    [
                        0xaae30024, 0x28170035, 0x41810010, 0x3ec0800f, 0x3ad677e0, 0x7ef6b8ae
                    ]
                );
            } else {
                let site = 0xd4 + CAPTAIN_FIRST;
                assert_eq!(u32_at(&rel, site).unwrap(), CAPTAIN_LOAD);
            }
            // Everything after the text section only moved.
            let end = 0xd4 + text_len;
            let imports = u32_at(&rel, 0x28).unwrap() as usize;
            assert_eq!(imports, end + 0x40 + growth);
            assert_eq!(rel[imports + 16..], original[end + 0x40 + 16..]);
            assert_eq!(rel[..0x24], original[..0x24]);
        }
    }

    #[test]
    fn donor_menu_family_edits_require_the_original_instructions() {
        let pristine = fixture(RETAIL_TEXT_SIZE);
        for &(site, _, _) in FAMILY_SITES {
            let mut bad = pristine.clone();
            put_u32(&mut bad, 0xd4 + site, 0).unwrap();
            let before = bad.clone();
            assert!(patch(&mut bad, &[29], &[2], false, true).is_err());
            assert_eq!(bad, before);
        }
        for donor in [false, true] {
            let mut rel = pristine.clone();
            assert!(patch(&mut rel, &[29], &[2], true, donor).unwrap());
            for &(site, word, _) in FAMILY_SITES {
                let op = u32_at(&rel, 0xd4 + site).unwrap();
                if donor {
                    assert_eq!(op >> 26, 18);
                } else {
                    assert_eq!(op, word);
                }
            }
        }
    }

    #[test]
    fn refuses_changed_or_relocated_sites_without_writing() {
        for &(site, _, _, _) in SITES {
            let mut rel = fixture(RETAIL_TEXT_SIZE);
            put_u32(&mut rel, 0xd4 + site, 0).unwrap();
            let before = rel.clone();
            assert!(patch(&mut rel, &[30], &[38], false, false).is_err());
            assert_eq!(rel, before);
        }

        let mut rel = fixture(RETAIL_TEXT_SIZE);
        put_u32(
            &mut rel,
            0xd4 + CAPTAIN_FIRST + 7 * CAPTAIN_STEP + 4,
            0x2c170007,
        )
        .unwrap();
        let before = rel.clone();
        assert!(patch(&mut rel, &[30], &[38], true, false).is_err());
        assert_eq!(rel, before);
        assert!(patch(&mut rel, &[30], &[38], false, false).unwrap());

        // A relocation that lands on a site word (here the first hit-by-pitch load).
        let mut rel = fixture(RETAIL_TEXT_SIZE);
        let imports = u32_at(&rel, 0x28).unwrap() as usize;
        put_u32(&mut rel, imports + 16 + 7 * 8, 0xc6de0a00).unwrap();
        let before = rel.clone();
        assert!(patch(&mut rel, &[30], &[38], true, false).is_err());
        assert_eq!(rel, before);
    }
}
