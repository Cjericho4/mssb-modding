//! Numbered uniforms for original USA models.
use crate::{
    Error, Result, gltf,
    texture::Gpc,
    texture_encode::{decode_texture_rgba, encode_texture},
};
use serde::{Deserialize, Serialize};

/// Fitted uniform for one clone. The number is text to preserve leading zeros.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jersey {
    /// White at home and gray on the road.
    pub home: bool,
    /// Team color for piping and digits.
    pub primary: [u8; 3],
    /// Team accent for the cuff and belt.
    pub secondary: [u8; 3],
    /// The same digits shown by the broadcast.
    pub number: String,
}

/// Character IDs with both near and distant jersey patterns.
pub const SOURCES: [usize; 8] = [1, 2, 5, 15, 29, 37, 38, 39];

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

impl Jersey {
    pub(crate) fn validate_for(&self, source: usize, painted: bool) -> Result<()> {
        if !SOURCES.contains(&source) || painted {
            return Err(Error::new(
                "A fitted jersey requires a supported character without painted textures.".into(),
            ));
        }
        self.validate()
    }
    fn validate(&self) -> Result<()> {
        if !(1..=3).contains(&self.number.len()) || !self.number.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(Error::new(
                "Give each fitted player a number of one to three digits.".into(),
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
        let base = self.fabric();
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

    fn fabric(&self) -> [u8; 3] {
        if self.home {
            [255, 251, 239]
        } else {
            [205, 211, 219]
        }
    }

    fn shirt(&self, source: usize, x: usize, y: usize) -> [u8; 3] {
        let base = self.fabric();
        if source == 37 && !(5..=58).contains(&y) {
            return [255; 3];
        }
        let trim = if source == 37 { 5 } else { 0 };
        if (trim..trim + 4).contains(&y) || y >= 59 || source == 37 && (54..56).contains(&y) {
            return self.primary;
        }
        if y == trim + 5 || y == 57 || y == 56 {
            return self.secondary;
        }
        if source != 37 && (x <= 2 || x >= 61) {
            return self.primary;
        }
        if source != 37 && (x == 4 || x == 59) && (y % 10 < 3) {
            return self.secondary;
        }
        let step = if self.number.len() == 3 { 2 } else { 3 };
        let left = 32 - (6 * self.number.len() - 1) * step / 2;
        let top = 13;
        if x >= left && y >= top && y < top + 35 {
            let col = (x - left) / step;
            if let Some(d) = self.number.as_bytes().get(col / 6)
                && col % 6 < 5
                && DIGITS[(d - b'0') as usize][(y - top) / 5] & (16 >> (col % 6)) != 0
            {
                return self.ink();
            }
        }
        base
    }

    fn panel(&self, model: &mut Gpc, source: usize, p: gltf::Panel, far: bool) -> Result<()> {
        if source == 37 {
            // The ghost body uses a single 8x8 swatch. Allocate a full CMPR
            // panel before the actor layout. All nested offsets are section-relative.
            let t = &model.textures[p.texture];
            let start = model.layout;
            let size = p.width * p.height / 2;
            let offset = (start - model.texture) as u32;
            model.data[t.hdr..t.hdr + 4].copy_from_slice(&offset.to_be_bytes());
            model.data[t.hdr + 8..t.hdr + 10].copy_from_slice(&(p.height as u16).to_be_bytes());
            model.data[t.hdr + 10..t.hdr + 12].copy_from_slice(&(p.width as u16).to_be_bytes());
            crate::texture::insert_model_data(&mut model.data, start, vec![0; size])?;
            *model = Gpc::new(std::mem::take(&mut model.data))?;
        }
        let mut targets = vec![p.texture];
        match source {
            15 => targets.extend([10, 14]),
            29 if !far => targets.push(13),
            _ => {}
        }
        for index in targets {
            let t = &model.textures[index];
            let original = decode_texture_rgba(&t.bytes(&model.data)?, t)?;
            let mut pixels = original.clone();
            for (i, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (x, y) = (i % t.w, i / t.w);
                let color = if index != p.texture {
                    if index == 14 {
                        if y < 6 { self.secondary } else { self.primary }
                    } else {
                        self.primary
                    }
                } else if (p.x..p.x + p.width).contains(&x) && (p.y..p.y + p.height).contains(&y) {
                    self.shirt(source, (x - p.x) * 64 / p.width, (y - p.y) * 64 / p.height)
                } else if source == 1
                    && y >= 3 * t.h / 4
                    && (t.w / 4..3 * t.w / 4).contains(&x)
                    && pixel[1] > pixel[0].saturating_add(12)
                {
                    let u = x * 64 / t.w;
                    match u {
                        18..=20 | 43..=45 => self.primary,
                        21 | 42 => self.secondary,
                        _ => self.fabric(),
                    }
                } else if source == 1
                    && x < t.w / 4
                    && (t.h / 4..t.h / 2).contains(&y)
                    && pixel[1] > pixel[0].saturating_add(10)
                {
                    self.fabric()
                } else if source == 29
                    && far
                    && x < 64
                    && y >= 64
                    && pixel[0] > 155
                    && pixel[1] > 80
                    && pixel[2] < 90
                {
                    self.primary
                } else if source == 5 && x < 64 && y >= 64 {
                    match y {
                        64..=68 | 119..=122 => self.primary,
                        69..=70 | 123..=125 => self.secondary,
                        _ => self.fabric(),
                    }
                } else {
                    continue;
                };
                pixel[..3].copy_from_slice(&color);
                pixel[3] = 255;
            }
            let (data, palette) = encode_texture(&pixels, t)?;
            if let Some(pal) = palette {
                model.data[t.tlut..t.tlut + pal.len()].copy_from_slice(&pal);
                model.data[t.data..t.data + data.len()].copy_from_slice(&data);
            } else {
                copy_changed(&mut model.data, t, &original, &pixels, &data);
            }
        }
        model.check()
    }

    /// Fit and paint one original model.
    pub fn apply(&self, source: usize, model: &mut Gpc) -> Result<()> {
        self.validate()?;
        let (far, pattern) = gltf::fit(&mut model.data, source)?;
        model.skn = crate::binary::u32_at(&model.data, 12)? as usize;
        if let Some(p) = pattern {
            return self.panel(model, source, p, far);
        }
        for index in if far { 8..=8 } else { 7..=8 } {
            let t = &model.textures[index];
            let original = decode_texture_rgba(&t.bytes(&model.data)?, t)?;
            let pixels = self.paint(index, &original, t.w);
            let (encoded, _) = encode_texture(&pixels, t)?;
            copy_changed(&mut model.data, t, &original, &pixels, &encoded);
        }
        model.check()
    }
}
fn copy_changed(
    data: &mut [u8],
    t: &crate::texture::Texture,
    original: &[u8],
    pixels: &[u8],
    encoded: &[u8],
) {
    // Keep the original CMPR blocks for face, hands, tie and fur outside the kit.
    for y in (0..t.h).step_by(8) {
        for x in (0..t.w).step_by(8) {
            let tile = (y / 8 * t.w + x) * 4;
            for (block, (dx, dy)) in [(0, 0), (4, 0), (0, 4), (4, 4)].into_iter().enumerate() {
                if (0..4).any(|r| {
                    let a = ((y + dy + r) * t.w + x + dx) * 4;
                    original[a..a + 16] != pixels[a..a + 16]
                }) {
                    let a = tile + block * 8;
                    data[t.data + a..t.data + a + 8].copy_from_slice(&encoded[a..a + 8]);
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larger_panels_and_texcoords_preserve_optional_actor_effects() {
        for effects in [0u32, 160] {
            let mut data = vec![0; 192];
            for (field, offset) in data
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip([32, 64, 96, 128, effects])
            {
                field.copy_from_slice(&offset.to_be_bytes());
            }
            data[160..].fill(0xab);
            crate::texture::insert_model_data(&mut data, 128, vec![0; 64]).unwrap();
            crate::texture::insert_model_data(&mut data, 64, vec![0; 32]).unwrap();
            let roots: Vec<_> = data[..20]
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .map(u32::from_be_bytes)
                .collect();
            assert_eq!(
                roots,
                [32, 96, 128, 224, if effects == 0 { 0 } else { 256 }]
            );
            assert_eq!(&data[256..], &[0xab; 32]);
        }
    }

    fn kit(number: &str) -> Jersey {
        Jersey {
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
        assert!(gltf::fit(&mut vec![0; 128], 2).is_err());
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
