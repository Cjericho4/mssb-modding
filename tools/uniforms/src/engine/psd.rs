//! Photoshop files: writes named layers with locks and ruler guides, and reads the finished picture that Photoshop stores in a file.
use super::{Result, bad};

pub struct Layer<'a> {
    pub name: &'a str,
    /// Whole canvas, RGBA.
    pub rgba: &'a [u8],
    pub multiply: bool,
    pub locked: bool,
    /// Photoshop's label colors, 0 none to 7 gray.
    pub color: u16,
}
fn pack(row: &[u8], out: &mut Vec<u8>) {
    let mut i = 0;
    while i < row.len() {
        let run = row[i..]
            .iter()
            .take(128)
            .take_while(|v| **v == row[i])
            .count();
        if run >= 3 {
            out.extend([(257 - run) as u8, row[i]]);
            i += run;
            continue;
        }
        let start = i;
        while i < row.len()
            && i - start < 128
            && !(i + 2 < row.len() && row[i] == row[i + 1] && row[i] == row[i + 2])
        {
            i += 1;
        }
        out.push((i - start - 1) as u8);
        out.extend(&row[start..i]);
    }
}
fn u16be(o: &mut Vec<u8>, v: u16) {
    o.extend(v.to_be_bytes());
}
fn u32be(o: &mut Vec<u8>, v: usize) {
    o.extend((v as u32).to_be_bytes());
}
/// One packed channel of a part of the canvas: row lengths, then rows.
fn channel(rgba: &[u8], w: usize, [x0, y0, x1, y1]: [usize; 4], c: usize) -> (Vec<u8>, Vec<u8>) {
    let (mut sizes, mut rows) = (Vec::new(), Vec::new());
    for y in y0..y1 {
        let row: Vec<u8> = (x0..x1).map(|x| rgba[(y * w + x) * 4 + c]).collect();
        let before = rows.len();
        pack(&row, &mut rows);
        u16be(&mut sizes, (rows.len() - before) as u16);
    }
    (sizes, rows)
}
/// Layers from the bottom up. `guides`: (true for a level line, position in pixels).
pub fn write(w: usize, h: usize, layers: &[Layer], guides: &[(bool, usize)]) -> Vec<u8> {
    let (mut records, mut data) = (Vec::new(), Vec::new());
    let mut merged = vec![0f32; w * h * 4]; // colors times transparency
    for l in layers {
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (i, p) in l.rgba.as_chunks::<4>().0.iter().enumerate() {
            if p[3] > 0 {
                let (x, y) = (i % w, i / w);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                let a = p[3] as f32 / 255.;
                let m = &mut merged[i * 4..][..4];
                for c in 0..3 {
                    let v = if l.multiply && m[3] > 0. {
                        p[c] as f32 * m[c] / m[3] / 255.
                    } else {
                        p[c] as f32
                    };
                    m[c] = m[c] * (1. - a) + v * a;
                }
                m[3] = m[3] * (1. - a) + a;
            }
        }
        let area = if x1 == 0 {
            [0, 0, 1, 1]
        } else {
            [x0, y0, x1, y1]
        };
        [area[1], area[0], area[3], area[2]]
            .iter()
            .for_each(|&v| u32be(&mut records, v));
        u16be(&mut records, 4);
        for (id, c) in [(-1i16, 3), (0, 0), (1, 1), (2, 2)] {
            let (sizes, rows) = channel(l.rgba, w, area, c);
            u16be(&mut records, id as u16);
            u32be(&mut records, 2 + sizes.len() + rows.len());
            u16be(&mut data, 1);
            data.extend(sizes);
            data.extend(rows);
        }
        records.extend(b"8BIM");
        records.extend(if l.multiply { b"mul " } else { b"norm" });
        records.extend([255, 0, 8, 0]);
        let mut extra = vec![0u8; 8];
        let short: Vec<u8> = l.name.bytes().take(255).collect();
        extra.push(short.len() as u8);
        extra.extend(&short);
        while !(extra.len() - 8).is_multiple_of(4) {
            extra.push(0);
        }
        let mut block = |key: &[u8; 4], v: Vec<u8>| {
            extra.extend(b"8BIM");
            extra.extend(key);
            u32be(&mut extra, v.len().next_multiple_of(4));
            let end = extra.len() + v.len().next_multiple_of(4);
            extra.extend(v);
            extra.resize(end, 0);
        };
        let wide: Vec<u8> = l.name.encode_utf16().flat_map(u16::to_be_bytes).collect();
        block(
            b"luni",
            [((wide.len() / 2) as u32).to_be_bytes().as_slice(), &wide].concat(),
        );
        block(
            b"lspf",
            (if l.locked { 0x8000_0007u32 } else { 0 })
                .to_be_bytes()
                .into(),
        );
        block(
            b"lclr",
            [l.color.to_be_bytes().as_slice(), &[0; 6]].concat(),
        );
        u32be(&mut records, extra.len());
        records.extend(extra);
    }
    // a negative count: the first extra channel of the finished picture is its transparency
    let mut info = (-(layers.len() as i16)).to_be_bytes().to_vec();
    info.extend(records);
    info.extend(data);
    info.resize(info.len().next_multiple_of(4), 0);

    let mut out = b"8BPS\0\x01\0\0\0\0\0\0".to_vec();
    u16be(&mut out, 4);
    u32be(&mut out, h);
    u32be(&mut out, w);
    u16be(&mut out, 8);
    u16be(&mut out, 3);
    u32be(&mut out, 0);
    let mut res = Vec::new();
    let mut resource = |id: u16, v: Vec<u8>| {
        res.extend(b"8BIM");
        u16be(&mut res, id);
        u16be(&mut res, 0);
        u32be(&mut res, v.len());
        let end = (res.len() + v.len()).next_multiple_of(2);
        res.extend(v);
        res.resize(end, 0);
    };
    resource(
        1005,
        [0u8, 72, 0, 0, 0, 1, 0, 1, 0, 72, 0, 0, 0, 1, 0, 1].into(),
    );
    let mut lines = Vec::new();
    [1, 576, 576, guides.len()]
        .iter()
        .for_each(|&v| u32be(&mut lines, v));
    for (level, at) in guides {
        u32be(&mut lines, at * 32);
        lines.push(*level as u8);
    }
    resource(1032, lines);
    u32be(&mut out, res.len());
    out.extend(res);
    u32be(&mut out, info.len() + 8);
    u32be(&mut out, info.len());
    out.extend(info);
    u32be(&mut out, 0);
    // the finished picture lies on white, as Photoshop writes it
    let flat: Vec<u8> = merged
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|m| {
            [m[0], m[1], m[2], 0.]
                .map(|v| (v + 255. * (1. - m[3]) + 0.5) as u8)
                .into_iter()
                .take(3)
                .chain([(m[3] * 255. + 0.5) as u8])
        })
        .collect();
    u16be(&mut out, 1);
    let parts: Vec<_> = (0..4).map(|c| channel(&flat, w, [0, 0, w, h], c)).collect();
    parts.iter().for_each(|p| out.extend(&p.0));
    parts.iter().for_each(|p| out.extend(&p.1));
    out
}

struct In<'a>(&'a [u8], usize);
impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let v = self
            .1
            .checked_add(n)
            .and_then(|e| self.0.get(self.1..e))
            .ok_or_else(|| bad("This Photoshop file is cut short. Please save it again."))?;
        self.1 += n;
        Ok(v)
    }
    fn u16(&mut self) -> Result<usize> {
        let v = self.take(2)?;
        Ok(u16::from_be_bytes([v[0], v[1]]) as usize)
    }
    fn u32(&mut self) -> Result<usize> {
        let v = self.take(4)?;
        Ok(u32::from_be_bytes([v[0], v[1], v[2], v[3]]) as usize)
    }
}
/// Most pixels an uploaded picture may have.
pub const MOST: usize = 100_000_000;
/// The finished picture of a Photoshop file: width, height, RGBA.
pub fn read(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    let mut r = In(bytes, 4);
    if r.u16()? != 1 {
        return Err(bad(
            "This is a large Photoshop file (PSB). In Photoshop choose File > Save As, pick Photoshop (PSD), and try again.",
        ));
    }
    r.take(6)?;
    let (channels, h, w, depth, mode) = (r.u16()?, r.u32()?, r.u32()?, r.u16()?, r.u16()?);
    if mode != 3 {
        let name = match mode {
            0 | 1 | 8 => "grayscale",
            2 => "indexed color",
            4 => "CMYK (print colors)",
            9 => "Lab color",
            _ => "a special color mode",
        };
        return Err(bad(format!(
            "This Photoshop file is in {name}. In Photoshop choose Image > Mode > RGB Color, save, and try again."
        )));
    }
    if depth != 8 {
        return Err(bad(format!(
            "This Photoshop file has {depth} bits per channel. In Photoshop choose Image > Mode > 8 Bits/Channel, save, and try again."
        )));
    }
    if w == 0 || h == 0 || w.saturating_mul(h) > MOST || !(3..=56).contains(&channels) {
        return Err(bad(
            "This Photoshop file is too large. Please make it 8000 pixels wide or less.",
        ));
    }
    let n = r.u32()?;
    r.take(n)?;
    let n = r.u32()?;
    let mut res = In(r.take(n)?, 0);
    while res.1 + 12 <= n {
        res.take(4)?;
        let id = res.u16()?;
        let name = res.take(1)?[0] as usize;
        res.take(name + (name + 1) % 2)?;
        let size = res.u32()?;
        let v = res.take(size)?;
        if size % 2 == 1 && res.1 < n {
            res.take(1)?;
        }
        if id == 1057 && v.get(4) == Some(&0) {
            return Err(bad(
                "Photoshop did not store the finished picture in this file. In Photoshop choose Edit > Preferences > File Handling, set \"Maximize PSD and PSB File Compatibility\" to Always, and save again. Or save a PNG instead.",
            ));
        }
    }
    let n = r.u32()?;
    let mut layers = In(r.take(n)?, 0);
    let clear = n > 6 && layers.u32()? > 0 && layers.u16()? as u16 as i16 >= 0;
    let see_through = n > 6 && !clear && channels > 3;
    let packed = match r.u16()? {
        0 => false,
        1 => true,
        _ => {
            return Err(bad(
                "This Photoshop file is stored in an unusual way. Please save a PNG instead.",
            ));
        }
    };
    let sizes: Vec<usize> = if packed {
        (0..channels * h).map(|_| r.u16()).collect::<Result<_>>()?
    } else {
        vec![w; channels * h]
    };
    let mut out = vec![255u8; w * h * 4];
    let mut row = Vec::with_capacity(w);
    for c in 0..if see_through { 4 } else { 3 } {
        for y in 0..h {
            let from = r.take(sizes[c * h + y])?;
            row.clear();
            if packed {
                let mut i = 0;
                while i < from.len() && row.len() < w {
                    let k = from[i] as i8 as i32;
                    i += 1;
                    if k >= 0 {
                        let end = (i + k as usize + 1).min(from.len());
                        row.extend(&from[i..end]);
                        i = end;
                    } else if k != -128 && i < from.len() {
                        row.resize(row.len() + (1 - k) as usize, from[i]);
                        i += 1;
                    }
                }
            } else {
                row.extend(from);
            }
            row.resize(w, 0);
            for (x, v) in row.iter().enumerate() {
                out[(y * w + x) * 4 + c] = *v;
            }
        }
    }
    if see_through {
        // half-transparent colors are stored mixed with white
        for p in out.as_chunks_mut::<4>().0 {
            let a = p[3] as f32 / 255.;
            if p[3] > 0 && p[3] < 255 {
                for c in 0..3 {
                    p[c] = ((p[c] as f32 - 255. * (1. - a)) / a + 0.5).clamp(0., 255.) as u8;
                }
            }
        }
    }
    Ok((w, h, out))
}
