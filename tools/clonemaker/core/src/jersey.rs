//! Numbered DK uniforms for the original USA model.
use crate::{
    Error, Result, gltf,
    texture::Gpc,
    texture_encode::{decode_texture_rgba, encode_texture},
};
use serde::{Deserialize, Serialize};

/// Fitted uniform for one DK clone. The number is text to preserve leading zeros.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DkJersey {
    /// White at home and gray on the road.
    pub home: bool,
    /// Team color for piping and digits.
    pub primary: [u8; 3],
    /// Team accent for the cuff and belt.
    pub secondary: [u8; 3],
    /// The same digits shown by the broadcast.
    pub number: String,
}

const DIGITS: [[u8; 7]; 10] = [
    [31, 17, 17, 17, 17, 17, 31],
    [6, 14, 6, 6, 6, 6, 31],
    [31, 1, 1, 31, 16, 16, 31],
    [31, 1, 1, 15, 1, 1, 31],
    [17, 17, 17, 31, 1, 1, 1],
    [31, 16, 16, 31, 1, 1, 31],
    [31, 16, 16, 31, 17, 17, 31],
    [31, 1, 2, 4, 8, 8, 8],
    [31, 17, 17, 31, 17, 17, 31],
    [31, 17, 17, 31, 1, 1, 31],
];

impl DkJersey {
    pub(crate) fn validate_for(&self, source: usize, painted: bool) -> Result<()> {
        if source != 2 || painted {
            return Err(Error::new(
                "A fitted jersey requires DK without painted textures.".into(),
            ));
        }
        self.validate()
    }
    fn validate(&self) -> Result<()> {
        if !(1..=3).contains(&self.number.len()) || !self.number.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(Error::new(
                "Give each fitted DK a number of one to three digits.".into(),
            ));
        }
        Ok(())
    }

    fn ink(&self) -> [u8; 3] {
        let [r, g, b] = self.primary.map(u32::from);
        if 299 * r + 587 * g + 114 * b > 155000 {
            [18, 31, 50]
        } else {
            self.primary
        }
    }

    fn paint(&self, index: usize, original: &[u8], w: usize) -> Vec<u8> {
        let base = if self.home {
            [255, 251, 239]
        } else {
            [205, 211, 219]
        };
        let mut out = original.to_vec();
        let mut rect = |x: usize, y: usize, width: usize, height: usize, color: [u8; 3]| {
            for j in y..y + height {
                for i in x..x + width {
                    let start = (j * w + i) * 4;
                    out[start..start + 3].copy_from_slice(&color);
                    out[start + 3] = 255;
                }
            }
        };
        rect(0, 0, 64, 20, base);
        if index == 7 {
            rect(0, 11, 64, 2, self.primary);
            rect(0, 14, 64, 2, self.secondary);
            rect(0, 17, 64, 3, self.primary);
            return out;
        }
        rect(0, 20, 16, 13, base);
        rect(0, 33, 16, 3, self.primary);
        rect(0, 36, 16, 2, self.secondary);
        rect(0, 38, 16, 3, self.primary);
        for x in [0, 63] {
            rect(x, 0, 1, 16, self.primary);
            for y in (4..16).step_by(4) {
                rect(x, y, 1, 1, self.secondary);
            }
        }
        rect(0, 0, 64, 2, self.primary);
        rect(0, 2, 64, 1, self.secondary);
        rect(0, 14, 64, 2, self.primary);
        rect(0, 16, 64, 1, self.secondary);
        rect(0, 17, 64, 3, self.primary);
        for x in [13, 50] {
            rect(x, 3, 1, 11, self.primary);
        }
        let start = 32 - (7 * self.number.len() - 2) / 2;
        for (i, digit) in self.number.bytes().enumerate() {
            for (y, bits) in DIGITS[usize::from(digit - b'0')].iter().enumerate() {
                for x in 0..5 {
                    if bits & (16 >> x) != 0 {
                        rect(start + i * 7 + x, 5 + y, 1, 1, self.ink());
                    }
                }
            }
        }
        for y in 0..23 {
            let a = (y + 41) * w * 4;
            let b = ((y + 27) * w + 30) * 4;
            out[a..a + 64].copy_from_slice(&original[b..b + 64]);
        }
        out
    }

    pub(crate) fn apply(&self, model: &mut Gpc) -> Result<()> {
        self.validate()?;
        let far = gltf::fit_dk(&mut model.data)?;
        for index in if far { 8..=8 } else { 7..=8 } {
            let t = &model.textures[index];
            let original = decode_texture_rgba(&t.bytes(&model.data)?, t)?;
            let pixels = self.paint(index, &original, t.w);
            let (encoded, _) = encode_texture(&pixels, t)?;
            // Keep the original CMPR blocks for face, hands, tie and fur outside the kit.
            for y in (0..t.h).step_by(8) {
                for x in (0..t.w).step_by(8) {
                    let tile = (y / 8 * t.w + x) * 4;
                    for (block, (dx, dy)) in
                        [(0, 0), (4, 0), (0, 4), (4, 4)].into_iter().enumerate()
                    {
                        if (0..4).any(|r| {
                            let a = ((y + dy + r) * t.w + x + dx) * 4;
                            original[a..a + 16] != pixels[a..a + 16]
                        }) {
                            let a = tile + block * 8;
                            model.data[t.data + a..t.data + a + 8]
                                .copy_from_slice(&encoded[a..a + 8]);
                        }
                    }
                }
            }
        }
        model.check()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kit(number: &str) -> DkJersey {
        DkJersey {
            home: true,
            primary: [10, 40, 80],
            secondary: [255, 160, 0],
            number: number.into(),
        }
    }

    #[test]
    fn jersey_requires_a_number_and_an_unpainted_dk() {
        for n in ["0", "07", "123"] {
            kit(n).validate_for(2, false).unwrap();
        }
        for n in ["", "1234", "-1", "🧢", " 2", "a"] {
            assert!(kit(n).validate_for(2, false).is_err());
        }
        assert!(kit("07").validate_for(0, false).is_err());
        assert!(kit("07").validate_for(2, true).is_err());
        assert!(gltf::fit_dk(&mut [0; 128]).is_err());
    }

    #[test]
    fn two_digits_read_left_to_right_and_preserve_the_original_outside_the_kit() {
        let orig = vec![61; 128 * 128 * 4];
        let shirt = kit("07");
        let pixels = shirt.paint(8, &orig, 128);
        let dark = |x: usize, y: usize| pixels[(128 * y + x) * 4] == 10;
        assert!(dark(26, 8) && dark(30, 8));
        assert!(!dark(27, 8) && !dark(31, 8) && !dark(32, 8));
        assert!(dark(33, 5) && dark(37, 5) && dark(35, 8));
        assert!(!dark(33, 8) && !dark(37, 8));
        for y in 0..128 {
            let a = (128 * y + 64) * 4;
            assert_eq!(&pixels[a..a + 256], &orig[a..a + 256]);
        }
    }
}
