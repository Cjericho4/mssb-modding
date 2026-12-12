//! game.rel voice selection and handedness for clones outside their retail families.
use crate::binary::{put_u32, u32_at};
use crate::{Error, Result};

// The loader and cleanup must deduplicate the same active participants by voice bank. Keep the
// raw ID in r3 for the DOL's bank resolver, as the asynchronous callback already does. The
// original family-table relocations stay at their original instruction immediates.
const VOICES: &[(usize, u32, u32)] = &[
    (0x90d08, 0x38e818d0, 0x888818d0), // lbz r4,participantID(r8)
    (0x90d0c, 0x39400000, 0x1c840006), // mulli r4,r4,6
    (0x90d14, 0x7d2903a6, 0x7c852214), // add r4,r5,r4
    (0x90d18, 0x2c090000, 0x88840002), // lbz r4,unique(r4)
    (0x90d1c, 0x4081003c, 0x7d2903a6), // mtctr r9
    (0x90d20, 0x88670000, 0x2c090000), // cmpwi r9,0
    (0x90d24, 0x880618d0, 0x4182004c), // beq release
    (0x90d28, 0x1c630006, 0x880618cc), // lbz r0,playerIndex(r6)
    (0x90d2c, 0x1c000006, 0x7c000775), // extsb. r0,r0
    (0x90d30, 0x7c651a14, 0x41800020), // blt next
    (0x90d34, 0x88830001, 0x880618d0), // lbz r0,participantID(r6)
    (0x90d38, 0x7c650214, 0x1c000006), // mulli r0,r0,6
    (0x90d3c, 0x88030001, 0x7c650214), // add r3,r5,r0
    (0x90d40, 0x7c040040, 0x88030002), // lbz r0,unique(r3)
    (0x90d44, 0x4082000c, 0x7c040040), // cmplw r4,r0
    (0x90d48, 0x39400001, 0x41820018), // beq skip
    (0x90d4c, 0x4800000c, 0x60000000), // nop
    (0x90d54, 0x4200ffcc, 0x4200ffd4), // bdnz previous
    (0x90d58, 0x2c0a0000, 0x48000018), // b release
    (0x90d5c, 0x41820014, 0x60000000), // nop
    (0x90d78, 0xa87e0024, 0x886818d0), // lbz r3,participantID(r8)
    (0x90e50, 0x880318d0, 0x886318d0), // lbz r3,participantID(r3)
    (0x90e54, 0x3c600000, 0x3ca00000), // lis r5,family@ha
    (0x90e58, 0x38a30000, 0x38a50000), // addi r5,r5,family@l
    (0x90e5c, 0x2c040000, 0x7c8903a6), // mtctr r4
    (0x90e60, 0x1c000006, 0x1c030006), // mulli r0,r3,6
    (0x90e64, 0x7c650214, 0x7ce50214), // add r7,r5,r0
    (0x90e68, 0x88630001, 0x88e70002), // lbz r7,unique(r7)
    (0x90e6c, 0x41820064, 0x2c040000), // cmpwi r4,0
    (0x90e70, 0x7c8903a6, 0x41820060), // beq request
    (0x90e74, 0x4081005c, 0x880618cc), // lbz r0,playerIndex(r6)
    (0x90e78, 0x880618d0, 0x7c000775), // extsb. r0,r0
    (0x90e7c, 0x1c000006, 0x4180004c), // blt next
    (0x90e80, 0x7c850214, 0x880618d0), // lbz r0,participantID(r6)
    (0x90e84, 0x88040001, 0x1c000006), // mulli r0,r0,6
    (0x90e88, 0x7c030000, 0x7c850214), // add r4,r5,r0
    (0x90e8c, 0x4082003c, 0x88040002), // lbz r0,unique(r4)
    (0x90e90, 0x887f002c, 0x7c070040), // cmplw r7,r0
    (0x90e94, 0x38630002, 0x40820034), // bne next
    (0x90e98, 0x5460063e, 0x887f002c), // lbz r3,state(r31)
    (0x90e9c, 0x987f002c, 0x38630002), // addi r3,r3,2
    (0x90ea0, 0x28000008, 0x987f002c), // stb r3,state(r31)
    (0x90ea4, 0x4180001c, 0x28030008), // cmplwi r3,8
    (0x90eac, 0x38000001, 0x41800014), // blt pending
    (0x90eb8, 0x980419ab, 0x986419ab), // stb r3,loaded(r4)
    (0x90ecc, 0x4200ffac, 0x4200ffa8), // bdnz previous
];

// Practice compares voice banks by unique index. Cache the raw ID for both
// request and release, so findCharacterID sees the same row as the comparison.
// r29 holds the selection and r7 the old second slot on the single-player path.
const PRACTICE_VOICES: &[(usize, u32, u32)] = &[
    (0xb3e78, 0x7c7a00ae, 0x7ce33b78), // mr r3,r7 — release
    (0xb3e84, 0x7c1a00ae, 0x7fa0eb78), // mr r0,r29 — replace second
    (0xb3ea8, 0x88030001, 0x7fa0eb78), // mr r0,r29 — fill first
    (0xb3ec4, 0x88030001, 0x7fa0eb78), // mr r0,r29 — fill second
    (0xb3edc, 0x88030001, 0x7fa0eb78), // mr r0,r29 — request
];

fn unexpected() -> Error {
    Error::new("Unrecognized GYQE01 voice or roster handedness instructions.".into())
}

pub(crate) fn patch(
    rel: &mut [u8],
    slots: &[usize],
    sources: &[usize],
    voices: bool,
) -> Result<()> {
    const FIRST_MAGE: usize = 33;
    let is_mage = |id: &usize| (FIRST_MAGE..FIRST_MAGE + 4).contains(id);
    let hands = slots.iter().chain(sources).any(is_mage);
    if !voices && !hands {
        return Ok(());
    }
    if u32_at(rel, 0)? != 3
        || u32_at(rel, 0x10)? != 0x4c
        || u32_at(rel, 0x54)? != 0xd5
        || u32_at(rel, 0x58)? != 0x16e3a4
    {
        return Err(unexpected());
    }
    let mut edits = Vec::new();
    if voices {
        edits.extend_from_slice(VOICES);
        let relocated = crate::rel_text::relocated_text_words(rel)?;
        for &(site, _, _) in PRACTICE_VOICES {
            if relocated.contains(&site) {
                return Err(unexpected());
            }
        }
        edits.extend_from_slice(PRACTICE_VOICES);
    }
    if hands {
        // Game state 9 forces retail Magikoopas to throw right and bat left. Source UI can
        // give a non-Magikoopa slot the Magikoopa voice index, and Donor UI can retain that
        // index after replacing a Magikoopa. Only untouched retail Magikoopa slots qualify.
        let mask = slots
            .iter()
            .filter(|id| is_mage(id))
            .fold(15u32, |bits, &id| bits & !(1 << (id - FIRST_MAGE)));
        for (load, orig, start) in [
            (0x6bdf0, 0xa8060024, 0x6bdf4),
            (0x6be10, 0xa80600c4, 0x6be18),
            (0x6be34, 0xa80600c4, 0x6be3c),
        ] {
            edits.push((load, orig, orig | 0x00600000)); // lha r3, roster ID
            edits.extend([
                (start, 0x1c000006, 0x3803ffdf),            // addi r0,r3,-33
                (start + 4, 0x7c640214, 0x38600000 | mask), // li r3, untouched mask
                (start + 8, 0x88030002, 0x7c600430),        // srw r0,r3,r0
                (start + 12, 0x28000019, 0x70000001),       // andi. r0,r0,1
                (start + 16, 0x4082000c, 0x4182000c),       // beq past hand stores
            ]);
        }
    }
    for &(site, expected, _) in &edits {
        if u32_at(rel, 0xd4 + site)? != expected {
            return Err(unexpected());
        }
    }
    for (site, _, replacement) in edits {
        put_u32(rel, 0xd4 + site, replacement)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_retail_code_for_unaffected_clones() {
        // Donor menus with no Magikoopa relationship need neither patch.
        let mut bytes = *b"untouched";
        patch(&mut bytes, &[29], &[2], false).unwrap();
        assert_eq!(&bytes, b"untouched");
    }

    #[test]
    fn reject_unknown_voice_code_without_partial_edits() {
        let mut rel = vec![0; 0xd4 + 0xb4000];
        for (field, value) in [(0, 3), (0x10, 0x4c), (0x54, 0xd5), (0x58, 0x16e3a4)] {
            put_u32(&mut rel, field, value).unwrap();
        }
        for &(site, expected, _) in VOICES.iter().chain(PRACTICE_VOICES) {
            put_u32(&mut rel, 0xd4 + site, expected).unwrap();
        }
        let mut damaged = rel.clone();
        put_u32(&mut damaged, 0xd4 + 0x90ecc, 0).unwrap();
        let before = damaged.clone();
        assert!(patch(&mut damaged, &[29], &[2], true).is_err());
        assert_eq!(damaged, before);
        for &(site, _, _) in PRACTICE_VOICES {
            let mut damaged = rel.clone();
            put_u32(&mut damaged, 0xd4 + site, 0).unwrap();
            let before = damaged.clone();
            assert!(patch(&mut damaged, &[29], &[2], true).is_err());
            assert_eq!(damaged, before);
        }
        let mut relocated = rel.clone();
        let stream = relocated.len();
        put_u32(&mut relocated, 0x28, 0x80).unwrap();
        put_u32(&mut relocated, 0x2c, 8).unwrap();
        put_u32(&mut relocated, 0x84, stream as u32).unwrap();
        relocated.extend_from_slice(&0xca01_0000_0000u64.to_be_bytes());
        for _ in 0..11 {
            relocated.extend_from_slice(&0xffff_c900_0000_0000u64.to_be_bytes());
        }
        let last_delta = 0xb3e78u64 - 11 * 0xffff;
        relocated.extend_from_slice(&((last_delta << 48) | 0x0100_0000_0000).to_be_bytes());
        relocated.extend_from_slice(&0xcb00_0000_0000u64.to_be_bytes());
        let before = relocated.clone();
        assert!(patch(&mut relocated, &[29], &[2], true).is_err());
        assert_eq!(relocated, before);
        patch(&mut rel, &[29], &[2], true).unwrap();
        assert_eq!(u32_at(&rel, 0xd4 + 0xb3e78).unwrap(), 0x7ce33b78);
        assert_eq!(u32_at(&rel, 0xd4 + 0xb3edc).unwrap(), 0x7fa0eb78);
        assert_eq!(u32_at(&rel, 0xd4 + 0x90d78).unwrap(), 0x886818d0);
        assert_eq!(u32_at(&rel, 0xd4 + 0x90e68).unwrap(), 0x88e70002);
    }
}
