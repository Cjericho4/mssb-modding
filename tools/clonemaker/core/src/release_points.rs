//! Four places in game.rel choose a ball attachment from a roster ID. The skeleton belongs to
//! the body source, even when the roster slot keeps a different name, voice, or stat row.
use crate::binary::{put_u32, u32_at};
use crate::{Error, Result};

const COUNT: usize = 54;
const RETAIL_TEXT_SIZE: usize = 0x16e3a4;
// Section-relative instruction, unmodified lha, destination register.
const READS: [(usize, u32, u32); 4] = [
    (0x0b9b4, 0xa8bf017a, 5),  // held ball, including throws and impact drops
    (0x69d3c, 0xa803017a, 0),  // separate wand-ball sprite
    (0x7335c, 0xa804011a, 0),  // Exhibition pitcher
    (0x144760, 0xa81b017a, 0), // Wall Ball player
];

fn attachment_class(id: usize) -> usize {
    match id {
        17 | 38 => id, // Birdo's vacuum and Petey's body
        33..=36 => 33, // all four Magikoopa wands
        _ => 0,        // ordinary hands
    }
}

fn branch(from: usize, to: usize) -> u32 {
    // Every target is in the same <2 MiB text section. Branch without changing LR.
    0x48000000 | (to.wrapping_sub(from) as u32 & 0x03fffffc)
}

fn unexpected() -> Error {
    Error::new("Unrecognized GYQE01 ball attachment instructions or game.rel layout.".into())
}

pub(crate) fn patch(rel: &mut Vec<u8>, slots: &[usize], sources: &[usize]) -> Result<bool> {
    let mut models: [u8; COUNT] = std::array::from_fn(|i| i as u8);
    let mut needed = false;
    for (&slot, &source) in slots.iter().zip(sources) {
        needed |= attachment_class(slot) != attachment_class(source);
        models[slot] = source as u8;
    }
    if !needed {
        return Ok(false);
    }

    let (text_start, text_len) = text_section(rel)?;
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
        let entry = text_len + extra.len();
        let pc = entry + 16; // address put in LR by the local bl
        let table_displacement = (text_len as isize - pc as isize) as u16;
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
    append_text(rel, extra)?;
    Ok(true)
}

/// File offset and size of game.rel's executable section, after checking the retail layout the
/// appended stubs rely on.
pub(crate) fn text_section(rel: &[u8]) -> Result<(usize, usize)> {
    let section_table = u32_at(rel, 0x10)? as usize;
    let text_entry = section_table + 8;
    let text_start = (u32_at(rel, text_entry)? & !1) as usize;
    let text_len = u32_at(rel, text_entry + 4)? as usize;
    let imports = u32_at(rel, 0x28)? as usize;
    let import_size = u32_at(rel, 0x2c)? as usize;
    if u32_at(rel, 0)? != 3
        || u32_at(rel, 0x1c)? != 3
        || section_table != 0x4c
        || u32_at(rel, 0x0c)? != 17
        || text_start != 0xd4
        || text_len < RETAIL_TEXT_SIZE
        || !text_len.is_multiple_of(4)
        || text_start + text_len > imports
        || imports + import_size > rel.len()
        || import_size != 16
    {
        return Err(unexpected());
    }
    Ok((text_start, text_len))
}

/// Append to executable section 1 so OSLink flushes the new instructions. Keep all existing
/// section-relative addresses, relocation records and section alignments intact.
pub(crate) fn append_text(rel: &mut Vec<u8>, mut extra: Vec<u8>) -> Result<()> {
    let (text_start, text_len) = text_section(rel)?;
    let section_table = 0x4c;
    let text_entry = section_table + 8;
    let end = text_start + text_len;
    let imports = u32_at(rel, 0x28)? as usize;
    extra.resize(extra.len().next_multiple_of(32), 0);
    let growth = extra.len() as u32;
    // Shift file offsets only. Section-relative relocation sites and addends stay valid.
    let mut fields = Vec::new();
    for index in 2..17 {
        let field = section_table + index * 8;
        let old = u32_at(rel, field)?;
        if old != 0 {
            if ((old & !1) as usize) < end {
                return Err(unexpected());
            }
            fields.push((field, old));
        }
    }
    for field in (imports + 4..imports + 16)
        .step_by(8)
        .chain([0x24, 0x28, 0x48])
    {
        let old = u32_at(rel, field)?;
        if (old as usize) < end || (old as usize) > rel.len() {
            return Err(unexpected());
        }
        fields.push((field, old));
    }
    for (field, old) in fields {
        put_u32(rel, field, old + growth)?;
    }
    put_u32(rel, text_entry + 4, text_len as u32 + growth)?;
    rel.splice(end..end, extra);
    Ok(())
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
        rel[imports + 16..].fill(0xc3);
        rel
    }

    #[test]
    fn keeps_the_retail_module_for_equivalent_attachments() {
        let mut bytes = vec![];
        assert!(!patch(&mut bytes, &[2, 33, 38], &[0, 36, 38]).unwrap());
        assert!(bytes.is_empty());
    }

    #[test]
    fn preserves_sections_and_relocations_and_routes_bodies_in_both_directions() {
        let mut rel = fixture();
        let original = rel.clone();
        assert!(patch(&mut rel, &[30, 34, 31, 38], &[38, 2, 33, 2]).unwrap());
        let delta = rel.len() - original.len();
        assert_eq!(delta % 32, 0);
        let table = 0xd4 + RETAIL_TEXT_SIZE;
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
        let old_sections = crate::binary::rel_header(&original).unwrap();
        let new_sections = crate::binary::rel_header(&rel).unwrap();
        assert_eq!(
            new_sections.sections[1].1,
            (RETAIL_TEXT_SIZE + delta) as u32
        );
        let (data, size) = new_sections.sections[2];
        assert_eq!(data as usize, table + delta);
        assert_eq!(
            &rel[data as usize..][..size as usize],
            &original[table..][..size as usize]
        );
        for ((module, before), (new_module, after)) in
            old_sections.imports.iter().zip(&new_sections.imports)
        {
            assert_eq!(new_module, module);
            assert_eq!(*after as usize, *before as usize + delta);
            assert_eq!(rel[*after as usize..], original[*before as usize..]);
        }
        for offset in [0x24, 0x28, 0x48] {
            assert_eq!(
                u32_at(&rel, offset).unwrap(),
                u32_at(&original, offset).unwrap() + delta as u32
            );
        }
    }

    #[test]
    fn refuses_an_unrecognized_release_instruction() {
        let mut rel = fixture();
        put_u32(&mut rel, 0xd4 + READS[3].0, 0).unwrap();
        let original = rel.clone();
        assert!(patch(&mut rel, &[30], &[38]).is_err());
        assert_eq!(rel, original);
    }
}
