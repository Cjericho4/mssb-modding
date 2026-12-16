//! Resolution-independent club colors and a fixed block alphabet keep the PNGs host-independent.
use super::{custom_textures, LeagueTeam};

type Color = [u8; 4];
const SIZE: usize = 256;
const SCALE: usize = 2;

pub(super) fn color(hex: &str) -> Color {
    let channel = |offset| u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap();
    [channel(1), channel(3), channel(5), 255]
}

fn ink([r, g, b, _]: Color) -> Color {
    if 299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b) > 146000 {
        [12, 20, 36, 255]
    } else {
        [255; 4]
    }
}

struct Canvas(Vec<u8>);

impl Canvas {
    fn new() -> Self {
        Self(vec![0; 4 * (SIZE * SCALE).pow(2)])
    }

    fn fill(&mut self, color: Color, includes: impl Fn(i32, i32) -> bool) {
        let width = SIZE * SCALE;
        for (i, pixel) in self.0.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = (i % width) as i32;
            let y = (i / width) as i32;
            if includes(x, y) {
                pixel.copy_from_slice(&color);
            }
        }
    }

    fn text(&mut self, text: &str, center_y: usize, cell: usize, color: Color) {
        let x0 = (SIZE * SCALE - (6 * text.len() - 1) * cell) / 2;
        let y0 = center_y * SCALE - 7 * cell / 2;
        for (i, ch) in text.bytes().enumerate() {
            for (x, column) in glyph(ch).into_iter().enumerate() {
                for y in 0..7 {
                    if column & (1 << y) == 0 {
                        continue;
                    }
                    for row in y0 + y * cell..y0 + (y + 1) * cell {
                        let start = 4 * (row * SIZE * SCALE + x0 + (6 * i + x) * cell);
                        for pixel in self.0[start..start + 4 * cell]
                            .as_chunks_mut::<4>()
                            .0
                            .iter_mut()
                        {
                            pixel.copy_from_slice(&color);
                        }
                    }
                }
            }
        }
    }

    fn png(self) -> Result<Vec<u8>, String> {
        let pixels = custom_textures::shrink(&self.0, SIZE * SCALE, SCALE);
        custom_textures::rgba_png(SIZE, SIZE, &pixels).map_err(|e| e.to_string())
    }
}

pub(super) fn draw(team: &LeagueTeam, number: Option<&str>) -> Result<Vec<u8>, String> {
    let base = color(&team.primary_color);
    let trim = color(&team.secondary_color);
    let mut c = Canvas::new();
    let name = &team.abbreviation;
    let label_size = |max: usize, width: usize| max.min(width / (6 * name.len() - 1));
    if let Some(n) = number {
        c.fill(base, |x, y| {
            let dx = (x - 256).abs();
            (35..=474).contains(&y)
                && y >= 35 + ((64 - dx).max(0) / 2)
                && (dx <= 136
                    || (y >= 35 + (dx - 100) * 2 / 3
                        && y < 216 + (dx - 136) / 3
                        && dx * 2 + y <= 615))
        });
        for (i, pixel) in c.0.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if pixel[3] == 0 {
                continue;
            }
            let dx = (i % 512).abs_diff(256);
            let y = i / 512;
            let seam = y + dx / 2;
            if (dx < 81 && seam < 83)
                || (dx > 136 && (198..=214).contains(&(y - (dx - 136) / 3)))
                || (419..=434).contains(&y)
                || (443..=448).contains(&y)
                || (dx > 119 && y > 238)
            {
                pixel.copy_from_slice(&trim);
            }
        }
        c.text(name, 70, label_size(9, 220), ink(base));
        c.text(n, 147, 24.min(234 / (6 * n.len() - 1)), ink(base));
    } else {
        for (r, shade) in [(239, trim), (218, base)] {
            c.fill(shade, |x, y| {
                let dx = (x - 256).abs();
                let dy = (y - 256).abs();
                dx <= r && dy <= r && dx + dy <= r * 3 / 2
            });
        }
        c.fill(trim, |x, y| {
            (x - 256).abs() < 78 && ((99..=108).contains(&y) || (403..=412).contains(&y))
        });
        c.text(name, 128, label_size(28, 390), ink(base));
    }
    c.png()
}

// Five columns per glyph, low bit at the top. League validation limits text to A-Z and 0-9.
fn glyph(ch: u8) -> [u8; 5] {
    match ch {
        b'0' => [62, 65, 65, 65, 62],
        b'1' => [0, 66, 127, 64, 0],
        b'2' => [98, 81, 73, 73, 70],
        b'3' => [34, 65, 73, 73, 54],
        b'4' => [24, 20, 18, 127, 16],
        b'5' => [39, 69, 69, 69, 57],
        b'6' => [62, 73, 73, 73, 50],
        b'7' => [1, 113, 9, 5, 3],
        b'8' => [54, 73, 73, 73, 54],
        b'9' => [38, 73, 73, 73, 62],
        b'A' => [126, 9, 9, 9, 126],
        b'B' => [127, 73, 73, 73, 54],
        b'C' => [62, 65, 65, 65, 34],
        b'D' => [127, 65, 65, 65, 62],
        b'E' => [127, 73, 73, 73, 65],
        b'F' => [127, 9, 9, 9, 1],
        b'G' => [62, 65, 73, 73, 58],
        b'H' => [127, 8, 8, 8, 127],
        b'I' => [65, 65, 127, 65, 65],
        b'J' => [32, 64, 65, 63, 1],
        b'K' => [127, 8, 20, 34, 65],
        b'L' => [127, 64, 64, 64, 64],
        b'M' => [127, 2, 12, 2, 127],
        b'N' => [127, 4, 8, 16, 127],
        b'O' => [62, 65, 65, 65, 62],
        b'P' => [127, 9, 9, 9, 6],
        b'Q' => [62, 65, 81, 33, 94],
        b'R' => [127, 9, 25, 41, 70],
        b'S' => [38, 73, 73, 73, 50],
        b'T' => [1, 1, 127, 1, 1],
        b'U' => [63, 64, 64, 64, 63],
        b'V' => [31, 32, 64, 32, 31],
        b'W' => [127, 32, 24, 32, 127],
        b'X' => [99, 20, 8, 20, 99],
        b'Y' => [3, 4, 120, 4, 3],
        b'Z' => [97, 81, 73, 69, 67],
        _ => unreachable!("validated league text"),
    }
}
