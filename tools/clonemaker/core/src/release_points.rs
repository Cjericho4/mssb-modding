//! Four places in game.rel choose a ball attachment from a roster ID. The skeleton belongs to
//! the body source, even when the roster slot keeps a different name, voice, or stat row.
use crate::binary::{put_u32, u32_at};
use crate::rel_text::{GAME_TEXT, branch};
use crate::{Error, Result};

const COUNT: usize = 54;
const RETAIL_TEXT_SIZE: usize = GAME_TEXT.retail_size;
// Section-relative instruction, unmodified lha, destination register.
const READS: [(usize, u32, u32); 4] = [
    (0x0b9b4, 0xa8bf017a, 5),  // held ball, including throws and impact drops
    (0x69d3c, 0xa803017a, 0),  // separate wand-ball sprite
    (0x7335c, 0xa804011a, 0),  // Exhibition pitcher
    (0x144760, 0xa81b017a, 0), // Piranha Panic player
];

fn attachment_class(id: usize) -> usize {
    match id {
        17 | 38 => id, // Birdo's vacuum and Petey's body
        33..=36 => 33, // all four Magikoopa wands
        _ => 0,        // ordinary hands
    }
}

fn unexpected() -> Error {
    Error::new("Unrecognized GYQE01 ball attachment instructions or game.rel layout.".into())
}

pub(crate) fn patch(
    code: &mut crate::game_code::GameCode,
    rel: &mut [u8],
    slots: &[usize],
    sources: &[usize],
) -> Result<bool> {
    let mut models: [u8; COUNT] = std::array::from_fn(|i| i as u8);
    let mut needed = false;
    for (&slot, &source) in slots.iter().zip(sources) {
        needed |= attachment_class(slot) != attachment_class(source);
        models[slot] = source as u8;
    }
    if !needed {
        return Ok(false);
    }

    let (text_start, text_len) = GAME_TEXT.bounds(rel)?;
    if text_len != RETAIL_TEXT_SIZE {
        return Err(unexpected());
    }
    for &(site, load, _) in &READS {
        if u32_at(rel, text_start + site)? != load {
            return Err(unexpected());
        }
    }

    // PC-relative local lookup, independent of the address OSLink chooses. All four callers
    // already saved LR, do not have a live r12, and set CR0 again before using it.
    // No model ID is written to game state. Out-of-range sentinel IDs retain the retail load.
    let mut extra = Vec::new();
    extra.extend_from_slice(&models);
    extra.resize(COUNT.next_multiple_of(4), 0);
    for &(site, load, reg) in &READS {
        let entry = code.next() + extra.len();
        let pc = entry + 16; // address put in LR by the local bl
        let table_displacement = (code.next() as isize - pc as isize) as u16;
        let body = [
            load,
            0x28000035 | (reg << 16), // cmplwi reg, 53
            0x41810014,               // bgt return
            0x48000005,               // bl .+4
            0x7d8802a6,               // mflr r12
            0x398c0000 | u32::from(table_displacement),
            0x7c0c00ae | (reg << 21) | (reg << 11), // lbzx reg,r12,reg
            branch(entry + 28, site + 4),
        ];
        for word in body {
            extra.extend_from_slice(&word.to_be_bytes());
        }
        put_u32(rel, text_start + site, branch(site, entry))?;
    }
    code.push(extra);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let end = 0xd4 + RETAIL_TEXT_SIZE;
        let imports = end + 0x40;
        let mut rel = vec![0; imports + 0x20];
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
            (0x58, RETAIL_TEXT_SIZE),
            (0x5c, end),
            (0x60, 0x40),
            (imports + 4, imports + 16),
            (imports + 8, 3),
            (imports + 12, imports + 24),
        ] {
            put_u32(&mut rel, field, value as u32).unwrap();
        }
        for &(site, word, _) in &READS {
            put_u32(&mut rel, 0xd4 + site, word).unwrap();
        }
        rel[end..imports].fill(0x5a);
        put_u32(&mut rel, imports + 16, 0xcb00).unwrap();
        crate::game_code::fixture_imports(&mut rel);
        rel
    }

    #[test]
    fn keeps_the_retail_module_for_equivalent_attachments() {
        let mut bytes = fixture();
        let original = bytes.clone();
        let mut code = crate::game_code::GameCode::new(&bytes).unwrap();
        assert!(!patch(&mut code, &mut bytes, &[2, 33, 38], &[0, 36, 38]).unwrap());
        assert_eq!(bytes, original);
    }

    #[test]
    fn preserves_sections_and_relocations_and_routes_bodies_in_both_directions() {
        let mut rel = fixture();
        let original = rel.clone();
        let mut code = crate::game_code::GameCode::new(&rel).unwrap();
        let table = 0xd4 + code.next();
        assert!(patch(&mut code, &mut rel, &[30, 34, 31, 38], &[38, 2, 33, 2]).unwrap());
        code.install(&mut rel).unwrap();
        assert_eq!(rel.len(), original.len());
        for slot in 0..COUNT {
            let source = match slot {
                30 => 38,
                34 | 38 => 2,
                31 => 33,
                _ => slot,
            };
            assert_eq!(rel[table + slot], source as u8);
        }
        for &(site, load, _) in &READS {
            let jump = u32_at(&rel, 0xd4 + site).unwrap();
            let target = site + (jump & 0x03ff_fffc) as usize;
            assert_eq!(jump >> 26, 18);
            assert_eq!(u32_at(&rel, 0xd4 + target).unwrap(), load);
            assert_eq!(
                u32_at(&rel, 0xd4 + target + 28).unwrap(),
                branch(target + 28, site + 4)
            );
        }
        assert_eq!(&rel[..0x84], &original[..0x84]);
        let imports = u32_at(&rel, 0x28).unwrap() as usize;
        assert_eq!(
            &rel[0xd4 + RETAIL_TEXT_SIZE..imports + 24],
            &original[0xd4 + RETAIL_TEXT_SIZE..imports + 24]
        );
        assert_eq!(u32_at(&rel, 0xd4).unwrap(), 0x8012);
        assert_eq!(u32_at(&rel, 0xd8).unwrap(), 0x8001);
        assert_eq!(u32_at(&rel, imports + 32).unwrap(), (161 * 4) << 16 | 0xa04);
        assert_eq!(u32_at(&rel, table - 16).unwrap(), 0xca07);
        assert_eq!(u32_at(&rel, table - 8).unwrap(), 0xcb00);
    }
    #[test]
    fn refuses_an_unrecognized_release_instruction() {
        let mut rel = fixture();
        put_u32(&mut rel, 0xd4 + READS[3].0, 0).unwrap();
        let original = rel.clone();
        let mut code = crate::game_code::GameCode::new(&rel).unwrap();
        assert!(patch(&mut code, &mut rel, &[30], &[38]).is_err());
        assert_eq!(rel, original);
    }
}
