//! Read-only parsing of a stadium file: textures, Rio texture names and drawn geometry.
//! Layouts follow `updateStadiumFileHeaders` and C3's `DisplayObject.c` in the decompilation.
use mssb_clone_core::{
    Error, Result, align,
    binary::{u16_at, u32_at},
    texture::{Texture, rgb565},
    texture_encode::decode_texture_rgba,
};
use xxhash_rust::xxh64::xxh64;

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// One texture of an archive.
#[derive(Clone, Debug)]
pub struct Image {
    /// Header shared with the character tools, with `size` filled in for every GX format.
    pub t: Texture,
    /// GX minification filter. 2 to 5 use mipmaps.
    pub min_filter: u8,
}

fn data_size(format: u8, w: usize, h: usize) -> Option<usize> {
    let (bits, bw, bh) = match format {
        0 | 8 | 14 => (4, 8, 8),
        1 | 2 | 9 => (8, 8, 4),
        3 | 4 | 5 | 10 => (16, 4, 4),
        6 => (32, 4, 4),
        _ => return None,
    };
    Some(align(w, bw) * align(h, bh) * bits / 8)
}

/// Read every texture header of the archive at `base`.
pub fn images(data: &[u8], base: usize) -> Result<Vec<Image>> {
    (0..u16_at(data, base)? as usize)
        .map(|i| {
            let mut t = Texture::parse(data, base, i)?;
            let (w, h) = (t.w, t.h);
            t.size = match data_size(t.fmt, w, h) {
                Some(n) if (1..=1024).contains(&w) && (1..=1024).contains(&h) => n,
                _ => return err(format!("Unknown texture {i} in the stadium file.")),
            };
            t.colours = if matches!(t.fmt, 8 | 9) {
                u16_at(data, t.hdr + 0x18)? as usize
            } else {
                0
            };
            t.bytes(data)?;
            Ok(Image {
                min_filter: data[t.hdr + 14],
                t,
            })
        })
        .collect()
}

/// Block-compressed pixels as the console and Rio show them: the two middle colours are mixed 5 to 3, and a clear
/// pixel keeps the mean colour of its block, which smoothing needs at an edge.
fn blocks(data: &[u8], w: usize, h: usize) -> Result<Vec<u8>> {
    let mut out = vec![0; w * h * 4];
    let mut o = 0;
    for ty in (0..h).step_by(8) {
        for tx in (0..w).step_by(8) {
            for (by, bx) in [(0, 0), (0, 4), (4, 0), (4, 4)] {
                let (c0, c1, picks) =
                    (u16_at(data, o)?, u16_at(data, o + 2)?, u32_at(data, o + 4)?);
                o += 8;
                let (a, b) = (rgb565(c0), rgb565(c1));
                let mix = |x: u16, y: u16| {
                    [0, 1, 2].map(|k| ((a[k] as u16 * x + b[k] as u16 * y) / 8) as u8)
                };
                let (third, fourth, clear) = if c0 > c1 {
                    (mix(5, 3), mix(3, 5), 255)
                } else {
                    (mix(4, 4), mix(4, 4), 0)
                };
                let colours = [(a, 255), (b, 255), (third, 255), (fourth, clear)];
                for i in 0..16 {
                    let (x, y) = (tx + bx + i % 4, ty + by + i / 4);
                    if x < w && y < h {
                        let ([r, g, b], alpha) = colours[(picks >> (30 - 2 * i) & 3) as usize];
                        out[4 * (y * w + x)..][..4].copy_from_slice(&[r, g, b, alpha]);
                    }
                }
            }
        }
    }
    Ok(out)
}

impl Image {
    /// The file name Rio 2.3.0 looks up for these untouched bytes (`TextureInfo.cpp`).
    pub fn name(&self, data: &[u8]) -> Result<String> {
        let t = &self.t;
        let bytes = t.bytes(data)?;
        let (pixels, palette) = bytes.split_at(t.size);
        let palette = if t.colours == 0 {
            String::new()
        } else {
            // Rio hashes the palette from the lowest to the highest index in use.
            let split = |b: u8| if t.fmt == 8 { [b >> 4, b & 15] } else { [b, b] };
            let low = pixels.iter().flat_map(|&b| split(b)).min().unwrap_or(0) as usize;
            let high = pixels.iter().flat_map(|&b| split(b)).max().unwrap_or(0) as usize;
            let Some(used) = palette.get(2 * low..2 * high + 2) else {
                return err(format!(
                    "Texture {} uses colours outside its palette.",
                    t.index
                ));
            };
            format!("_{:016x}", xxh64(used, 0))
        };
        let mip = if (2..=5).contains(&self.min_filter) {
            "_m"
        } else {
            ""
        };
        Ok(format!(
            "tex1_{}x{}{mip}_{:016x}{palette}_{}",
            t.w,
            t.h,
            xxh64(pixels, 0),
            t.fmt
        ))
    }

    /// Straight RGBA pixels for the on-screen preview.
    pub fn rgba(&self, data: &[u8]) -> Result<Vec<u8>> {
        let t = &self.t;
        let bytes = t.bytes(data)?;
        match t.fmt {
            // GX gives an intensity texture the same value in colour and alpha.
            0 => {
                let across = align(t.w, 8) / 8;
                let mut out = Vec::with_capacity(t.w * t.h * 4);
                for y in 0..t.h {
                    for x in 0..t.w {
                        let k = (y / 8 * across + x / 8) * 64 + y % 8 * 8 + x % 8;
                        out.extend([((bytes[k / 2] >> (4 * (1 - k % 2))) & 15) * 17; 4]);
                    }
                }
                Ok(out)
            }
            14 => blocks(&bytes, t.w, t.h),
            8 | 9 => {
                let mut px = decode_texture_rgba(&bytes, t)?;
                if t.tlut_fmt == 2 {
                    // Three bits of transparency, filled up by repeating them as the console does.
                    for p in px.as_chunks_mut::<4>().0 {
                        let a = (p[3] as u16 * 7 + 127) / 255;
                        p[3] = (a << 5 | a << 2 | a >> 1) as u8;
                    }
                }
                Ok(px)
            }
            f => err(format!(
                "Texture {} has format {f}, which has no preview.",
                t.index
            )),
        }
    }
}

/// A texture layer of a batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Layer {
    /// Texture number.
    pub texture: usize,
    /// The library's colour mode for this layer.
    pub mode: u8,
    /// How a detail layer combines: 0 blend, 1 add, 2 subtract.
    pub combine: u16,
    /// Whether the picture stops at its edge instead of repeating, sideways and downwards.
    pub clamp: [bool; 2],
}

/// Triangles drawn with one state, in world units (the game's axes: +Y is down, +Z is outfield).
#[derive(Clone, Debug)]
pub struct Batch {
    /// Up to three layers in drawing order.
    pub layers: Vec<Layer>,
    /// The GPU blend word set by the display list, or by the group when it sets none.
    pub blend: u16,
    /// Whether this belongs to the sky model.
    pub sky: bool,
    /// Drawn over whatever is there, without a depth test. Marks and shadows on the ground use this.
    pub over: bool,
    /// Whether the park's haze covers it.
    pub hazy: bool,
    /// Seen from both sides.
    pub both: bool,
    /// Whether the baked light darkens detail layers a second time.
    pub lit: bool,
    /// Three corners per triangle.
    pub position: Vec<[f32; 3]>,
    /// Vertex colour per corner.
    pub colour: Vec<[u8; 4]>,
    /// Texture coordinates per corner, for each layer.
    pub uv: Vec<Vec<[f32; 2]>>,
}

fn f32_at(d: &[u8], o: usize) -> Result<f32> {
    Ok(f32::from_bits(u32_at(d, o)?))
}

fn u8_at(d: &[u8], o: usize) -> Result<u8> {
    d.get(o)
        .copied()
        .ok_or_else(|| Error::new("The stadium file is cut short.".into()))
}

type Placement = ([f32; 3], [f32; 3], u16);

/// Translation, scale and draw flags of each display object, from the actor layout.
fn placements(d: &[u8], actor: usize, count: usize) -> Result<Vec<Placement>> {
    let mut out = vec![([0.0; 3], [1.0; 3], 0); count];
    for i in 0..u16_at(d, actor + 6)? as usize {
        let bone = actor + 0x20 + i * 0x1c;
        let (object, flags) = (u16_at(d, bone + 0x14)?, u16_at(d, bone + 0x1a)?);
        if object == 0xffff {
            continue;
        }
        let Some(slot) = out.get_mut(object as usize) else {
            return err("The stadium layout names a missing model.");
        };
        slot.2 = flags;
        let control = u32_at(d, bone)? as usize;
        if control != 0 {
            let c = actor + control;
            let kind = u8_at(d, c)?;
            for k in 0..3 {
                if kind & 8 != 0 {
                    slot.0[k] = f32_at(d, c + 32 + 4 * k)?;
                }
                if kind & 1 != 0 {
                    slot.1[k] = f32_at(d, c + 4 + 4 * k)?;
                }
            }
        }
    }
    Ok(out)
}

fn colour(d: &[u8], at: usize, format: u8, i: usize) -> Result<[u8; 4]> {
    Ok(match format {
        0 => {
            let [r, g, b] = rgb565(u16_at(d, at + 2 * i)?);
            [r, g, b, 255]
        }
        3 => {
            let v = u16_at(d, at + 2 * i)?;
            [12, 8, 4, 0].map(|s| ((v >> s) & 15) as u8 * 17)
        }
        5 => u32_at(d, at + 4 * i)?.to_be_bytes(),
        f => return err(format!("Unknown vertex colour format {f}.")),
    })
}

/// (layer, mode) pairs that a colour setting really reads, as in `Custom_SetState`.
fn layers_of(setting: u32, channels: usize) -> Vec<(usize, u8)> {
    let mut out = Vec::new();
    let mut map = 0;
    for shift in (0..32).step_by(4) {
        let mode = (setting >> shift & 15) as u8;
        if mode == 0 || mode == 5 || map >= channels {
            break;
        }
        out.push((map, mode));
        map += if mode == 8 { 2 } else { 1 };
    }
    out
}

fn model(d: &[u8], actor: usize, geo: usize, sky: bool, out: &mut Vec<Batch>) -> Result<()> {
    let count = u32_at(d, geo + 12)? as usize;
    let table = geo + u32_at(d, geo + 16)? as usize;
    if count > 64 {
        return err("The stadium geometry is not valid.");
    }
    for (i, (move_by, size, flags)) in placements(d, actor, count)?.into_iter().enumerate() {
        let l = geo + u32_at(d, table + 8 * i)? as usize;
        let at = |o: usize| -> Result<usize> { Ok(u32_at(d, l + o)? as usize) };
        let (pos, col, tex, display) = (l + at(0)?, at(4)?, at(8)?, l + at(16)?);
        let channels = u8_at(d, l + 0x14)? as usize;
        let lit = u32_at(d, l + 12)? != 0;
        let (points, quant, parts) = (
            l + u32_at(d, pos)? as usize,
            u8_at(d, pos + 6)?,
            u8_at(d, pos + 7)?,
        );
        if quant >> 4 != 3 || parts != 3 {
            return err("Unknown vertex position format.");
        }
        let point = |n: usize| -> Result<[f32; 3]> {
            let mut p = [0.0; 3];
            for (k, v) in p.iter_mut().enumerate() {
                *v = u16_at(d, points + 6 * n + 2 * k)? as i16 as f32
                    / (1u32 << (quant & 15)) as f32
                    * size[k]
                    + move_by[k];
            }
            Ok(p)
        };
        let mut coords = Vec::new();
        for c in 0..channels {
            let u = l + tex + 16 * c;
            let q = u8_at(d, u + 6)?;
            if q >> 4 != 3 || u8_at(d, u + 7)? != 2 {
                return err("Unknown texture coordinate format.");
            }
            coords.push((l + u32_at(d, u)? as usize, (1u32 << (q & 15)) as f32));
        }
        let paint = if col == 0 {
            None
        } else {
            let c = l + col;
            Some((
                l + u32_at(d, c)? as usize,
                u8_at(d, c + 6)? >> 4,
                u16_at(d, c + 4)?,
            ))
        };
        let states = l + u32_at(d, display + 4)? as usize;
        let mut bound = [None; 8];
        let (mut widths, mut setting) = ([0usize; 16], 0);
        let mut blend = match flags & 6 {
            2 => 0x121,
            4 => 0x201,
            _ => 0x4a1,
        };
        let (mut over, mut both, mut hazy) = (false, false, !sky);
        for s in 0..u16_at(d, display + 8)? as usize {
            let state = states + 16 * s;
            let value = u32_at(d, state + 4)?;
            match u8_at(d, state)? {
                1 => {
                    let clamp = [16, 20].map(|s| value >> s & 15 == 0);
                    bound[(value >> 13 & 7) as usize] =
                        Some((value as usize & 0x1fff, u16_at(d, state + 2)?, clamp))
                }
                2 => {
                    for (k, w) in widths.iter_mut().enumerate() {
                        *w = match value >> (2 * k) & 3 {
                            0 => 0,
                            2 => 1,
                            3 => 2,
                            _ => return err("Unknown vertex layout."),
                        };
                    }
                }
                3 => {
                    setting = value;
                    hazy = !sky && u16_at(d, state + 2)? & 0x10 == 0;
                }
                _ => {}
            }
            let (list, length) = (
                u32_at(d, state + 8)? as usize,
                u32_at(d, state + 12)? as usize,
            );
            if list == 0 || length == 0 {
                continue;
            }
            let mut batch = Batch {
                layers: Vec::new(),
                blend,
                sky,
                over,
                both,
                hazy,
                lit,
                position: Vec::new(),
                colour: Vec::new(),
                uv: Vec::new(),
            };
            let mut used = Vec::new();
            for (map, mode) in layers_of(setting, channels) {
                if let Some((texture, combine, clamp)) = bound[map] {
                    batch.layers.push(Layer {
                        texture,
                        mode,
                        combine,
                        clamp,
                    });
                    used.push(map);
                }
            }
            batch.uv = vec![Vec::new(); used.len()];
            let (mut p, end) = (l + list, l + list + length);
            while p < end {
                let op = u8_at(d, p)?;
                match op {
                    0 => p += 1,
                    0x61 => {
                        let word = u32_at(d, p + 1)?;
                        match word >> 24 {
                            0x00 => {
                                both = word >> 14 & 3 == 0;
                                batch.both = both;
                            }
                            0x40 => {
                                over = word >> 1 & 7 == 7;
                                batch.over = over;
                            }
                            0x41 => {
                                blend = word as u16;
                                batch.blend = blend;
                            }
                            _ => {}
                        }
                        p += 5;
                    }
                    0x08 => p += 6,
                    0x80 | 0x90 | 0x98 | 0xa0 => {
                        let n = u16_at(d, p + 1)? as usize;
                        p += 3;
                        let stride: usize = widths.iter().sum();
                        if p + n * stride > end {
                            return err("A drawing list runs past its end.");
                        }
                        let corners = corners(op, n);
                        for v in corners {
                            let mut o = p + v * stride;
                            let mut index = [0usize; 16];
                            for k in 0..16 {
                                index[k] = match widths[k] {
                                    1 => u8_at(d, o)? as usize,
                                    2 => u16_at(d, o)? as usize,
                                    _ => 0,
                                };
                                o += widths[k];
                            }
                            batch.position.push(point(index[1])?);
                            batch.colour.push(match paint {
                                None => [255; 4],
                                Some((a, f, n)) => {
                                    colour(d, a, f, if n == 1 { 0 } else { index[3] })?
                                }
                            });
                            for (slot, &map) in batch.uv.iter_mut().zip(&used) {
                                let (a, unit) = coords[map];
                                let read = |k: usize| -> Result<f32> {
                                    Ok(u16_at(d, a + 4 * index[5 + map] + 2 * k)? as i16 as f32
                                        / unit)
                                };
                                slot.push([read(0)?, read(1)?]);
                            }
                        }
                        p += n * stride;
                    }
                    _ => return err(format!("Unknown drawing command {op:#x}.")),
                }
            }
            if !batch.position.is_empty() {
                out.push(batch);
            }
        }
    }
    Ok(())
}

/// Corner order of a GX primitive, counter-clockwise from the front.
fn corners(op: u8, n: usize) -> Vec<usize> {
    let mut out = Vec::new();
    match op {
        0x80 => (0..n / 4).for_each(|q| out.extend([0, 2, 1, 0, 3, 2].map(|k| 4 * q + k))),
        0x90 => (0..n / 3).for_each(|t| out.extend([0, 2, 1].map(|k| 3 * t + k))),
        0x98 => (2..n).for_each(|i| {
            out.extend(if i % 2 == 0 {
                [i - 2, i, i - 1]
            } else {
                [i - 1, i, i - 2]
            })
        }),
        _ => (2..n).for_each(|i| out.extend([0, i, i - 1])),
    }
    out
}

impl Batch {
    /// Area seen straight and mirrored from the field, for one layer. Reflections under the ground
    /// and faces turned away do not count.
    pub fn facing(&self, layer: usize) -> [f32; 2] {
        const EYE: [f32; 3] = [0.0, -3.0, 20.0];
        let mut area = [0.0; 2];
        let minus = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        for (p, t) in self
            .position
            .as_chunks::<3>()
            .0
            .iter()
            .zip(self.uv[layer].as_chunks::<3>().0)
        {
            let (a, b) = (minus(p[1], p[0]), minus(p[2], p[0]));
            let normal = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            let eye = minus(EYE, p[0]);
            if p.iter().all(|c| c[1] > 0.5)
                || (0..3).map(|k| normal[k] * eye[k]).sum::<f32>() <= 0.0
            {
                continue;
            }
            let turn = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1])
                - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]);
            // Rims smear one line of the picture and have no direction.
            if turn.abs() < 1e-5 {
                continue;
            }
            area[(turn > 0.0) as usize] += normal.iter().map(|v| v * v).sum::<f32>().sqrt() / 2.0;
        }
        area
    }
}

/// A parsed stadium file.
pub struct Scene {
    /// The unpacked file. Never written anywhere.
    pub data: Vec<u8>,
    /// The scene's textures.
    pub images: Vec<Image>,
}

impl Scene {
    /// Check the header and read the scene textures.
    pub fn new(data: Vec<u8>) -> Result<Self> {
        if u32_at(&data, 0)? != 0x40 {
            return err("This is not a stadium file.");
        }
        let images = images(&data, u32_at(&data, 0x14)? as usize)?;
        Ok(Self { data, images })
    }

    /// Everything the field and sky models draw. Moving props are separate files and are left out.
    pub fn batches(&self) -> Result<Vec<Batch>> {
        let d = &self.data;
        let mut out = Vec::new();
        for (actor, geo, sky) in [(4, 0x10, true), (0, 0x0c, false)] {
            model(
                d,
                u32_at(d, actor)? as usize,
                u32_at(d, geo)? as usize,
                sky,
                &mut out,
            )?;
        }
        if out
            .iter()
            .flat_map(|b| &b.layers)
            .any(|l| l.texture >= self.images.len())
        {
            return err("The scene uses a missing texture.");
        }
        Ok(out)
    }

    /// Names of the scene and effect textures, for finding shared ones.
    pub fn names(&self) -> Result<Vec<String>> {
        let effects = images(&self.data, u32_at(&self.data, 0x28)? as usize)?;
        self.images
            .iter()
            .chain(&effects)
            .map(|i| i.name(&self.data))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::blocks;

    #[test]
    fn blocks_are_mixed_like_the_console() {
        let block = |c0: u16, c1: u16| {
            let mut b = [c0.to_be_bytes(), c1.to_be_bytes()].concat();
            b.extend([0x1b; 4]); // every row uses the four colours in order
            b.repeat(4)
        };
        let row = |b: &[u8]| blocks(b, 8, 8).unwrap()[..16].to_vec();
        // Red to blue: 5 to 3 and 3 to 5.
        assert_eq!(
            row(&block(0xf800, 0x001f)),
            [
                255, 0, 0, 255, 0, 0, 255, 255, 159, 0, 95, 255, 95, 0, 159, 255
            ]
        );
        // The other order has one mixed colour, and a clear one with the same colour.
        assert_eq!(
            row(&block(0x001f, 0xf800))[8..],
            [127, 0, 127, 255, 127, 0, 127, 0]
        );
    }
}
