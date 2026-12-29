//! Writes text into pictures with a TrueType font: the shapes of the letters, nothing else. Only sums, products and quotients, so every
//! computer draws the same.
use crate::bytes::*;
use std::collections::HashMap;

/// The font of the program's own window. Its licence is in `ui/OFL-Rajdhani.txt`.
pub const RAJDHANI: &[u8] = include_bytes!("../ui/Rajdhani-Bold.ttf");
/// Rows per pixel.
const FINE: usize = 8;

type P = [f64; 2];
pub struct Font {
    b: &'static [u8],
    tables: HashMap<&'static [u8], usize>,
    /// Units per em.
    em: f64,
}
/// How much of each pixel is covered, 0 to 1.
pub struct Ink {
    pub w: usize,
    pub h: usize,
    pub px: Vec<f64>,
}

impl Font {
    pub fn new(b: &'static [u8]) -> Font {
        let tables: HashMap<_, _> = (0..u16be(b, 4) as usize).map(|i| 12 + 16 * i).map(|o| (&b[o..o + 4], at(b, o + 8))).collect();
        Font { em: u16be(b, tables[&b"head"[..]] + 18) as f64, b, tables }
    }
    fn table(&self, name: &[u8; 4]) -> usize {
        self.tables[&name[..]]
    }
    /// The number of a letter's shape. 0: the font has none.
    fn number(&self, c: char) -> usize {
        let (b, map) = (self.b, self.table(b"cmap"));
        let parts = (0..u16be(b, map + 2) as usize).map(|i| map + 4 + 8 * i).filter(|o| u16be(b, *o) == 3).map(|o| map + at(b, o + 4));
        let Some(m) = parts.into_iter().find(|m| u16be(b, *m) == 4) else { return 0 };
        let (c, n) = (c as usize, u16be(b, m + 6) as usize);
        let get = |k: usize, i: usize| u16be(b, m + 14 + k * n + if k > 0 { 2 } else { 0 } + i) as usize;
        let Some(i) = (0..n).step_by(2).find(|i| get(0, *i) >= c).filter(|i| get(1, *i) <= c) else { return 0 };
        match get(3, i) {
            0 => (c + get(2, i)) & 0xFFFF,
            far => u16be(b, m + 16 + 3 * n + i + far + 2 * (c - get(1, i))) as usize,
        }
    }
    fn advance(&self, glyph: usize) -> f64 {
        let last = u16be(self.b, self.table(b"hhea") + 34) as usize - 1;
        u16be(self.b, self.table(b"hmtx") + 4 * glyph.min(last)) as f64
    }
    /// The lines around a letter. Curves become eight straight pieces.
    fn lines(&self, glyph: usize) -> Vec<[P; 2]> {
        let (b, loca) = (self.b, self.table(b"loca"));
        let place = |i: usize| if u16be(b, self.table(b"head") + 50) == 0 { 2 * u16be(b, loca + 2 * i) as usize } else { at(b, loca + 4 * i) };
        if place(glyph) == place(glyph + 1) {
            return vec![];
        }
        let g = self.table(b"glyf") + place(glyph);
        let outlines = i16be(b, g);
        if outlines < 0 {
            // made of other letters
            let (mut o, mut out) = (g + 10, vec![]);
            loop {
                let (flags, part) = (u16be(b, o), u16be(b, o + 2) as usize);
                let (dx, dy, more) = if flags & 1 != 0 { (i16be(b, o + 4) as f64, i16be(b, o + 6) as f64, 8) } else { (b[o + 4] as i8 as f64, b[o + 5] as i8 as f64, 6) };
                out.extend(self.lines(part).into_iter().map(|l| l.map(|p| [p[0] + dx, p[1] + dy])));
                o += more + if flags & 8 != 0 { 2 } else { 0 } + if flags & 0x40 != 0 { 4 } else { 0 } + if flags & 0x80 != 0 { 8 } else { 0 };
                if flags & 0x20 == 0 {
                    return out;
                }
            }
        }
        let ends: Vec<usize> = (0..outlines as usize).map(|i| u16be(b, g + 10 + 2 * i) as usize).collect();
        let n = ends.last().map_or(0, |e| e + 1);
        let mut o = g + 10 + 2 * ends.len();
        o += 2 + u16be(b, o) as usize;
        let mut flags = vec![];
        while flags.len() < n {
            let f = b[o];
            o += 1;
            let times = if f & 8 != 0 {
                o += 1;
                b[o - 1] as usize + 1
            } else {
                1
            };
            flags.extend(std::iter::repeat_n(f, times));
        }
        let mut axis = |short: u8, same: u8| -> Vec<f64> {
            let mut v = 0i32;
            flags[..n]
                .iter()
                .map(|f| {
                    if f & short != 0 {
                        v += if f & same != 0 { b[o] as i32 } else { -(b[o] as i32) };
                        o += 1;
                    } else if f & same == 0 {
                        v += i16be(b, o) as i32;
                        o += 2;
                    }
                    v as f64
                })
                .collect()
        };
        let (x, y) = (axis(2, 16), axis(4, 32));
        let (mut out, mut from) = (vec![], 0);
        for end in ends {
            // a point between two bends is implied
            let mut p: Vec<(P, bool)> = vec![];
            for i in from..=end {
                let next = if i == end { from } else { i + 1 };
                let on = |i: usize| flags[i] & 1 != 0;
                p.push(([x[i], y[i]], on(i)));
                if !on(i) && !on(next) {
                    p.push(([(x[i] + x[next]) / 2.0, (y[i] + y[next]) / 2.0], true));
                }
            }
            from = end + 1;
            let Some(first) = p.iter().position(|q| q.1) else { continue };
            p.rotate_left(first);
            p.push(p[0]);
            let mut i = 0;
            while i + 1 < p.len() {
                let a = p[i].0;
                if p[i + 1].1 {
                    out.push([a, p[i + 1].0]);
                    i += 1;
                    continue;
                }
                let (m, z) = (p[i + 1].0, p[i + 2].0);
                let on = |k: usize| {
                    let t = k as f64 / 8.0;
                    [0, 1].map(|c| (1.0 - t) * (1.0 - t) * a[c] + 2.0 * t * (1.0 - t) * m[c] + t * t * z[c])
                };
                out.extend((0..8).map(|k| [on(k), on(k + 1)]));
                i += 2;
            }
        }
        out
    }
    /// Pixels from the first letter to the end of the last. `size`: pixels per em; `wide`: how much the letters are stretched.
    pub fn width(&self, text: &str, size: f64, wide: f64) -> f64 {
        text.chars().map(|c| self.advance(self.number(c))).sum::<f64>() * size / self.em * wide
    }
}
impl Ink {
    pub fn new(w: usize, h: usize) -> Ink {
        Ink { w, h, px: vec![0.0; w * h] }
    }
    /// One line of text around the middle `x`, standing on `base`. Too long for `most` pixels: squeezed.
    pub fn write(&mut self, font: &Font, text: &str, [x, base]: P, size: f64, wide: f64, most: f64) {
        let full = font.width(text, size, wide);
        let wide = if full > most { wide * most / full } else { wide };
        let mut pen = x - full.min(most) / 2.0;
        for c in text.chars() {
            let (glyph, k) = (font.number(c), size / font.em);
            let lines: Vec<[P; 2]> = font.lines(glyph).into_iter().map(|l| l.map(|p| [pen + p[0] * k * wide, base - p[1] * k])).collect();
            self.fill(&lines);
            pen += font.advance(glyph) * k * wide;
        }
    }
    fn fill(&mut self, lines: &[[P; 2]]) {
        for row in 0..self.h * FINE {
            let y = (row as f64 + 0.5) / FINE as f64;
            let mut cuts: Vec<(f64, i32)> = lines
                .iter()
                .filter(|l| (l[0][1] <= y) != (l[1][1] <= y))
                .map(|[a, b]| (a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]), if a[1] < b[1] { 1 } else { -1 }))
                .collect();
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut turns = 0;
            for i in 1..cuts.len() {
                turns += cuts[i - 1].1;
                if turns != 0 {
                    self.span(row / FINE, cuts[i - 1].0, cuts[i].0);
                }
            }
        }
    }
    fn span(&mut self, y: usize, from: f64, to: f64) {
        let (from, to) = (from.max(0.0), to.min(self.w as f64));
        for x in from as usize..self.w.min(to.ceil().max(0.0) as usize) {
            let part = (to.min(x as f64 + 1.0) - from.max(x as f64)).max(0.0);
            let p = &mut self.px[y * self.w + x];
            *p = (*p + part / FINE as f64).min(1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn letters_have_their_shapes() {
        let f = Font::new(RAJDHANI);
        let mut ink = Ink::new(40, 40);
        ink.write(&f, "I", [20.0, 35.0], 40.0, 1.0, 40.0);
        // one upright bar: full in the middle, nothing beside it, nothing below the line
        assert!(ink.px[20 * 40 + 20] > 0.99 && ink.px[20 * 40 + 8] == 0.0 && ink.px[37 * 40 + 20] == 0.0);
        // a ring has a hole
        let mut ink = Ink::new(40, 40);
        ink.write(&f, "O", [20.0, 35.0], 40.0, 1.0, 40.0);
        assert!(ink.px[21 * 40 + 20] == 0.0 && ink.px.iter().sum::<f64>() > 100.0);
        // every letter that the names and texts need is there, also those made of two parts
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,-'!/".chars() {
            assert!(f.number(c) > 0 && !f.lines(f.number(c)).is_empty(), "{c}");
        }
        assert!(f.width("Peach Ice Garden", 20.0, 1.0) > f.width("Toy Field", 20.0, 1.0));
        assert_eq!(f.number('\u{10FFFF}'), 0);
    }
    #[test]
    fn long_text_is_squeezed() {
        let f = Font::new(RAJDHANI);
        let mut ink = Ink::new(50, 20);
        ink.write(&f, "Bowser Jr. Playroom", [25.0, 15.0], 16.0, 1.0, 44.0);
        let used = |x: usize| (0..20).any(|y| ink.px[y * 50 + x] > 0.0);
        assert!(!used(1) && !used(48) && used(6) && used(44));
    }
}
