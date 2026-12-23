//! Small pictures for answers. Some programs refuse an answer over 1 MB, and a view of a park as PNG comes close to that.
//! This is plain baseline JPEG with the example tables of the standard (ITU T.81, Annex K).
use crate::draw::Pixels;

/// Order in which a block's values are stored.
#[rustfmt::skip]
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63,
];
/// Step sizes for light and for colour.
#[rustfmt::skip]
const STEPS: [[u16; 64]; 2] = [
    [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62,
        18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
    ],
    [
        17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
    ],
];

const COSINES: [f32; 9] = [
    1.0,
    0.980_785_25,
    0.923_879_5,
    0.831_469_6,
    0.707_106_77,
    0.555_570_24,
    0.382_683_43,
    0.195_090_32,
    0.0,
];

/// How many codes there are of each length, and what they stand for.
struct Table {
    id: u8,
    lengths: [u8; 16],
    values: Vec<u8>,
    codes: [(u16, u8); 256],
}

impl Table {
    fn new(id: u8, lengths: [u8; 16], values: Vec<u8>) -> Self {
        let mut codes = [(0, 0); 256];
        let (mut code, mut next) = (0u16, values.iter());
        for (n, count) in lengths.iter().enumerate() {
            for v in next.by_ref().take(*count as usize) {
                codes[*v as usize] = (code, n as u8 + 1);
                code += 1;
            }
            code <<= 1;
        }
        Self {
            id,
            lengths,
            values,
            codes,
        }
    }
}

/// The rest of a table: every run of zeros with every size that the start leaves out, in order.
fn filled(start: &[u8]) -> Vec<u8> {
    let mut out = start.to_vec();
    let all = (0..16u8).flat_map(|run| (1..=10u8).map(move |size| run << 4 | size));
    let rest: Vec<u8> = all.filter(|v| !start.contains(v)).collect();
    out.extend(rest);
    out
}

fn tables() -> [Table; 4] {
    let light = [
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61,
        0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52,
        0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82,
    ];
    let colour = [
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61,
        0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33,
        0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1,
    ];
    let first = (0..12).collect::<Vec<u8>>();
    [
        Table::new(
            0x00,
            [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0],
            first.clone(),
        ),
        Table::new(
            0x10,
            [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 125],
            filled(&light),
        ),
        Table::new(
            0x01,
            [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0],
            first,
        ),
        Table::new(
            0x11,
            [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 119],
            filled(&colour),
        ),
    ]
}

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    held: u32,
    count: u32,
}

impl Bits {
    fn put(&mut self, code: u32, length: u32) {
        self.held = self.held << length | code & ((1 << length) - 1);
        self.count += length;
        while self.count >= 8 {
            self.count -= 8;
            let byte = (self.held >> self.count) as u8;
            self.out.push(byte);
            if byte == 0xff {
                self.out.push(0);
            }
        }
    }
    /// A number as its size and that many bits.
    fn value(&mut self, table: &Table, run: u8, v: i32) {
        let size = 32 - v.unsigned_abs().leading_zeros();
        let (code, length) = table.codes[(run << 4) as usize | size as usize];
        self.put(code as u32, length as u32);
        if size > 0 {
            self.put(if v < 0 { v - 1 } else { v } as u32, size);
        }
    }
}

/// Write one block of eight by eight values and return its mean step for the next one.
fn block(
    px: &[f32; 64],
    steps: &[u16; 64],
    waves: &[[f32; 8]; 8],
    last: i32,
    tables: [&Table; 2],
    bits: &mut Bits,
) -> i32 {
    let mut rows = [0.0f32; 64];
    for y in 0..8 {
        for u in 0..8 {
            rows[y * 8 + u] = (0..8).map(|x| px[y * 8 + x] * waves[u][x]).sum();
        }
    }
    let mut values = [0i32; 64];
    for v in 0..8 {
        for u in 0..8 {
            let sum: f32 = (0..8).map(|y| rows[y * 8 + u] * waves[v][y]).sum();
            values[v * 8 + u] = (sum / steps[v * 8 + u] as f32).round() as i32;
        }
    }
    bits.value(tables[0], 0, values[0] - last);
    let end = (1..64).rev().find(|k| values[ZIGZAG[*k]] != 0).unwrap_or(0);
    let mut run = 0;
    for k in 1..=end {
        let v = values[ZIGZAG[k]];
        if v == 0 {
            run += 1;
            continue;
        }
        while run > 15 {
            let (code, length) = tables[1].codes[0xf0];
            bits.put(code as u32, length as u32);
            run -= 16;
        }
        bits.value(tables[1], run, v);
        run = 0;
    }
    if end < 63 {
        let (code, length) = tables[1].codes[0];
        bits.put(code as u32, length as u32);
    }
    values[0]
}

/// A picture as JPEG. `quality` is 1 to 100, with colour at half the detail of light.
pub fn encode(p: &Pixels, quality: u16) -> Vec<u8> {
    let scale = if quality < 50 {
        5000 / quality.max(1)
    } else {
        200 - 2 * quality.min(100)
    };
    let scale = scale as u32;
    let steps = STEPS.map(|t| t.map(|s| ((s as u32 * scale + 50) / 100).clamp(1, 255) as u16));
    let tables = tables();
    let mut out = vec![0xff, 0xd8];
    let mut part = |kind: u8, body: &[u8]| {
        out.extend([0xff, kind]);
        out.extend((body.len() as u16 + 2).to_be_bytes());
        out.extend(body);
    };
    part(0xe0, b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    for (i, t) in steps.iter().enumerate() {
        let body: Vec<u8> = std::iter::once(i as u8)
            .chain(ZIGZAG.map(|k| t[k] as u8))
            .collect();
        part(0xdb, &body);
    }
    let ([a, b], [c, d]) = ((p.h as u16).to_be_bytes(), (p.w as u16).to_be_bytes());
    part(
        0xc0,
        &[8, a, b, c, d, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1],
    );
    for t in &tables {
        part(0xc4, &[&[t.id][..], &t.lengths, &t.values].concat());
    }
    part(0xda, &[3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);

    // Cosines of whole sixteenths of a half turn, written out so that every computer makes the same file.
    let cosine = |k: usize| {
        let k = k % 32;
        let k = if k > 16 { 32 - k } else { k };
        if k > 8 { -COSINES[16 - k] } else { COSINES[k] }
    };
    let waves: [[f32; 8]; 8] = std::array::from_fn(|u| {
        std::array::from_fn(|x| {
            if u == 0 {
                COSINES[4] / 2.0
            } else {
                cosine((2 * x + 1) * u) / 2.0
            }
        })
    });
    let at = |x: usize, y: usize| p.px[y.min(p.h - 1) * p.w + x.min(p.w - 1)].map(f32::from);
    let mut bits = Bits::default();
    let mut last = [0i32; 3];
    for top in (0..p.h).step_by(16) {
        for left in (0..p.w).step_by(16) {
            for i in 0..4 {
                let px = std::array::from_fn(|k| {
                    let [r, g, b, _] = at(left + i % 2 * 8 + k % 8, top + i / 2 * 8 + k / 8);
                    0.299 * r + 0.587 * g + 0.114 * b - 128.0
                });
                last[0] = block(
                    &px,
                    &steps[0],
                    &waves,
                    last[0],
                    [&tables[0], &tables[1]],
                    &mut bits,
                );
            }
            for (c, k) in [
                (1, [-0.168_736, -0.331_264, 0.5]),
                (2, [0.5, -0.418_688, -0.081_312]),
            ] {
                let px = std::array::from_fn(|i| {
                    let (x, y) = (left + i % 8 * 2, top + i / 8 * 2);
                    [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(dx, dy)| {
                            let q = at(x + dx, y + dy);
                            (q[0] * k[0] + q[1] * k[1] + q[2] * k[2]) / 4.0
                        })
                        .sum()
                });
                last[c] = block(
                    &px,
                    &steps[1],
                    &waves,
                    last[c],
                    [&tables[2], &tables[3]],
                    &mut bits,
                );
            }
        }
    }
    bits.put(0x7f, 7);
    out.extend(bits.out);
    out.extend([0xff, 0xd9]);
    out
}

/// The best picture that fits into some bytes.
pub fn within(p: &Pixels, most: usize) -> Vec<u8> {
    let mut out = Vec::new();
    for quality in [90, 80, 65, 45, 25] {
        out = encode(p, quality);
        if out.len() <= most {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_tables_are_whole() {
        for t in tables() {
            assert_eq!(
                t.lengths.iter().map(|n| *n as usize).sum::<usize>(),
                t.values.len()
            );
            let mut sorted = t.values.clone();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), t.values.len());
        }
    }

    /// The bytes were read back by another program (Pillow) when this was written. See `docs/PARK_TESTS.md`.
    #[test]
    fn a_known_picture_gives_the_same_file() {
        let px = (0..40 * 24).map(|i| {
            let (x, y) = (i % 40, i / 40);
            [
                (x * 6) as u8,
                (y * 10) as u8,
                if (x / 5 + y / 5) % 2 == 0 { 220 } else { 30 },
                255,
            ]
        });
        let p = Pixels {
            w: 40,
            h: 24,
            px: px.collect(),
        };
        let made = encode(&p, 90);
        assert!(made.starts_with(&[0xff, 0xd8, 0xff, 0xe0]) && made.ends_with(&[0xff, 0xd9]));
        assert_eq!(
            format!("{:016x}", xxhash_rust::xxh64::xxh64(&made, 0)),
            "039af0c0352ec2bc"
        );
        assert!(within(&p, 900).len() < made.len());
    }
}
