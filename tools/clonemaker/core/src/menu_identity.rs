//! Preview actors need the identity of the model the menu loaded.
use crate::binary::{put_u32, u32_at};
use crate::rel_text::{MENUS_TEXT, branch, relocated_text_words};
use crate::{Error, Result};

// Text offset of the actor store, preceding zero-extending load, store.
// Only mode 2 in fn_2_8D9DC and its inline copy loads menu_char_c.
const STORES: [(usize, u32, u32); 3] = [
    (0x181cc, 0x89080018, 0x99040252), // captain or teammate, r8 -> slot(r4)
    (0x8dad0, 0x7c0428ae, 0x98030252), // selected row, r0 -> object(r3)
    (0x8e82c, 0x7c1a00ae, 0x98040252), // selected row, r0 -> object(r4)
];

fn unexpected() -> Error {
    Error::new("Unrecognized GYQE01 menu preview instructions or layout.".into())
}

/// Only pass rows that actually switched models. The input IDs still select the roster
/// slot and file descriptor. The actor's byte at +0x252 selects hand bones and model hooks.
pub(crate) fn patch(rel: &mut Vec<u8>, redirected: &[(usize, usize)]) -> Result<()> {
    if redirected.is_empty() {
        return Ok(());
    }
    let (start, size) = MENUS_TEXT.bounds(rel)?;
    if size != MENUS_TEXT.retail_size {
        return Err(unexpected());
    }
    let relocated = relocated_text_words(rel)?;
    for &(site, load, store) in &STORES {
        if u32_at(rel, start + site - 4)? != load
            || u32_at(rel, start + site)? != store
            || relocated.contains(&(site - 4))
            || relocated.contains(&site)
        {
            return Err(unexpected());
        }
    }

    // All three loads are unsigned bytes. An identity entry for every non-roster value
    // preserves sentinels without changing the condition register.
    let mut extra: Vec<u8> = (0..=u8::MAX).collect();
    for &(slot, source) in redirected {
        if slot >= 54 || source >= 54 {
            return Err(unexpected());
        }
        extra[slot] = source as u8;
    }

    // Each caller saved LR. Only r12 is scratch. The local bl locates the table at any
    // OSLink load address, and neither the input register nor the selection changes.
    let mut redirects = Vec::new();
    for &(site, _, store) in &STORES {
        let reg = (store >> 21) & 31;
        let entry = size + extra.len();
        let displacement = (size as isize - (entry + 4) as isize) as u16;
        let body = [
            0x48000005,                           // bl .+4
            0x7d8802a6,                           // mflr r12
            0x398c0000 | u32::from(displacement), // addi r12,r12,table-pc
            0x7d8c00ae | (reg << 11),             // lbzx r12,r12,reg
            (store & !(31 << 21)) | (12 << 21),   // stb r12,0x252(actor)
            branch(entry + 20, site + 4),
        ];
        for word in body {
            extra.extend_from_slice(&word.to_be_bytes());
        }
        redirects.push((start + site, branch(site, entry)));
    }
    MENUS_TEXT.append(rel, extra)?;
    for (offset, jump) in redirects {
        put_u32(rel, offset, jump)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::rel_header;

    fn fixture() -> Vec<u8> {
        let end = 0xd4 + MENUS_TEXT.retail_size;
        let imports = end + 0x40;
        let mut rel = vec![0; imports + 0x40];
        for (field, value) in [
            (0, 2),
            (0x0c, 17),
            (0x10, 0x4c),
            (0x1c, 3),
            (0x24, imports + 16),
            (0x28, imports),
            (0x2c, 16),
            (0x48, imports + 16),
            (0x54, 0xd5),
            (0x58, MENUS_TEXT.retail_size),
            (0x74, end),
            (0x78, 0x40),
            (imports, 2),
            (imports + 4, imports + 16),
            (imports + 12, imports + 24),
            (imports + 16, 203 << 8),
            (imports + 24, 203 << 8),
        ] {
            put_u32(&mut rel, field, value as u32).unwrap();
        }
        rel[end..imports].fill(0xa5);
        for (site, load, store) in STORES {
            put_u32(&mut rel, 0xd4 + site - 4, load).unwrap();
            put_u32(&mut rel, 0xd4 + site, store).unwrap();
        }
        rel
    }

    #[test]
    fn preview_ids_follow_only_redirected_models() {
        let mut rel = fixture();
        let original = rel.clone();
        patch(&mut rel, &[]).unwrap();
        assert_eq!(rel, original);
        // Luigi keeps his preview. Red Pianta uses the Pianta archive but ID 22.
        patch(&mut rel, &[(2, 38), (21, 9), (29, 22)]).unwrap();
        let size = MENUS_TEXT.retail_size;
        let end = 0xd4 + size;
        let growth = rel.len() - original.len();
        let hdr = rel_header(&rel).unwrap();
        assert_eq!(growth % 32, 0);
        assert_eq!(hdr.sections[1], (0xd4, (size + growth) as u32));
        assert_eq!(hdr.sections[5], ((end + growth) as u32, 0x40));
        assert_eq!(
            rel[end + growth..end + growth + 0x40],
            original[end..end + 0x40]
        );
        assert_eq!(rel[end + growth + 0x50..], original[end + 0x50..]);
        for id in 0..=u8::MAX {
            let wanted = match id {
                2 => 38,
                21 => 9,
                29 => 22,
                _ => id,
            };
            assert_eq!(rel[end + id as usize], wanted);
        }
        for (i, (site, load, store)) in STORES.into_iter().enumerate() {
            let entry = size + 256 + i * 24;
            assert_eq!(u32_at(&rel, 0xd4 + site - 4).unwrap(), load);
            assert_eq!(u32_at(&rel, 0xd4 + site).unwrap(), branch(site, entry));
            let word = |off| u32_at(&rel, 0xd4 + entry + off).unwrap();
            assert_eq!(word(0), 0x48000005);
            assert_eq!(word(4), 0x7d8802a6);
            assert_eq!(word(8) as i16 as isize + entry as isize + 4, size as isize);
            assert_eq!(word(12), if i == 0 { 0x7d8c40ae } else { 0x7d8c00ae });
            assert_eq!(word(16), 0x99800000 | (store & 0x1fffff));
            assert_eq!(word(20), branch(entry + 20, site + 4));
        }
    }

    #[test]
    fn refuses_unexpected_or_relocated_menu_sites_before_writing() {
        let refuse = |mut rel: Vec<u8>| {
            let before = rel.clone();
            assert!(patch(&mut rel, &[(29, 38)]).is_err());
            assert_eq!(rel, before);
        };
        for (site, _, _) in STORES {
            for off in [site - 4, site] {
                let mut rel = fixture();
                put_u32(&mut rel, 0xd4 + off, 0).unwrap();
                refuse(rel);
            }
        }
        let mut rel = fixture();
        let stream = rel_header(&rel).unwrap().imports[1].1 as usize;
        // A DOL relocation hits the low halfword of the captain store.
        for (i, w) in [0x0000ca01, 0xffffc900, 0x81cf0400, 0x0000cb00]
            .into_iter()
            .enumerate()
        {
            put_u32(&mut rel, stream + i * 8, w).unwrap();
        }
        refuse(rel);
        for off in [0, 0x54, 0x58, 0x74] {
            let mut rel = fixture();
            put_u32(&mut rel, off, 1).unwrap();
            refuse(rel);
        }
    }
}
