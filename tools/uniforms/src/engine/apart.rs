//! Every character on its own. Many characters share pictures in the game, and a texture pack names a picture after its bytes, so a plain pack
//! cannot tell them apart. The player code in `tools/player-tag/character.txt` writes the character's number into a few invisible color bits of
//! the shared pictures. This is the same arithmetic, so that the pack can hold a picture for each character.
use std::sync::LazyLock;

/// The code to paste into Rio, one pair of words in each line.
pub const CODE: &str = include_str!("../../../player-tag/character.txt");
/// Which pictures the code marks: one bit for each, by character. Read from the source of the code, so the two cannot differ.
static MARKED: LazyLock<Vec<u32>> = LazyLock::new(|| {
    include_str!("../../../player-tag/character.s")
        .lines()
        .filter_map(|l| {
            let n = l.trim().strip_prefix(".long 0x")?;
            u32::from_str_radix(n.get(..8)?, 16).ok()
        })
        .collect()
});
/// Does the code mark this picture of this character? The top bit goes on for the few models with more than 32 pictures.
pub fn marked(id: usize, picture: usize) -> bool {
    MARKED
        .get(id)
        .is_some_and(|m| m >> picture.min(31) & 1 == 1)
}
/// What the code does to a picture's bytes (CMPR).
pub fn mark(data: &mut [u8], id: usize) {
    let id = id as u32;
    let bits = id & 1 | (id & 6) << 4 | (id & 8) << 13 | (id & 0x30) << 17;
    for (at, bits) in [(0, bits), (8, bits ^ 0x0061_0061)] {
        let Some(v) = data.get_mut(at..at + 4) else {
            return;
        };
        let w = u32::from_be_bytes([v[0], v[1], v[2], v[3]]);
        let order = if w >> 16 > w & 0xFFFF {
            0x0800_0000
        } else {
            0x800
        };
        v.copy_from_slice(&(w & !0x0861_0861 | bits | order).to_be_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn code_and_table_belong_together() {
        assert_eq!(MARKED.len(), 54);
        let words: Vec<u32> = CODE
            .split_whitespace()
            .map(|w| u32::from_str_radix(w, 16).unwrap())
            .collect();
        assert_eq!(words[..2], [0xC201_7814, words.len() as u32 / 2 - 1]);
        assert!(words.windows(54).any(|w| w == MARKED.as_slice()));
    }
}
