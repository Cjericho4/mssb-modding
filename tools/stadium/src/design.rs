//! Portable projects and the exact picture each surface receives.
use crate::catalog::{Draw, Facing, Fill, Park, Surface, park};
use base64::{Engine, engine::general_purpose::STANDARD};
use mssb_clone_core::{
    Error, Result,
    custom_textures::{decode_png, rgba_png},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Largest accepted picture side.
pub const MAX_SIDE: usize = 4096;
/// Largest accepted picture file.
pub const MAX_PICTURE: usize = 16 << 20;
/// Most copies of a picture across one repeat of a surface, top to bottom.
pub const MAX_REPEAT: u8 = 8;
const FORMAT: &str = "mssb-park-design";

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// Which parts of a picture make the shape of a stencil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ink {
    /// Everything that is not transparent.
    #[default]
    Shape,
    /// Dark areas, for black drawings on white.
    Dark,
    /// Light areas, for white drawings on black.
    Light,
}

/// Pictures that already have the layout of the game's own texture. They go back pixel for pixel, without the usual fitting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    /// The game's own picture, unchanged or edited. It is the game's art.
    Original,
    /// A finished picture that this editor saved from the user's own art.
    Finished,
}

/// One picture placed on one surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Design {
    /// Rio name of the texture this was made for. Must still match the catalog.
    pub key: String,
    /// The user's picture as a base64 PNG, stripped of metadata.
    pub image: String,
    /// Size in percent. 100 fits the whole picture on the surface.
    pub size: u16,
    /// Sideways position in percent of the surface, from the middle.
    pub x: i16,
    /// Vertical position in percent of the surface, from the middle.
    pub y: i16,
    /// Board colour, `#rrggbb`. Required on solid boards and refused elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Stencil source. Only for grass marks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ink: Option<Ink>,
    /// Copies from top to bottom in one repeat. Only for surfaces that repeat, where `size` stays 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<u8>,
    /// `true` lets the picture also colour the play cues that share a spot of it. Left out, those spots keep
    /// their original colour. Only for surfaces with such spots.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recolour: Option<bool>,
    /// Set for a picture saved from the game or from this editor. Left out, the picture is fitted to the surface.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Layout>,
}

/// A saved design for one park. It holds the user's pictures, and no paths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    /// Always `mssb-park-design`.
    pub format: String,
    /// Always 1.
    pub version: u32,
    /// Name shown to people.
    pub name: String,
    /// Park ID from the catalog.
    pub park: String,
    /// Designs by surface ID.
    pub designs: BTreeMap<String, Design>,
}

fn rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s
        .strip_prefix('#')
        .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    let v = u32::from_str_radix(hex, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// Decode a user's PNG with size limits checked before any pixels are unpacked.
pub fn picture(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>)> {
    if bytes.len() > MAX_PICTURE {
        return err("This picture is over 16 MB. Save a smaller PNG.");
    }
    let Ok(reader) = png::Decoder::new(std::io::Cursor::new(bytes)).read_info() else {
        return err("This is not a PNG picture. Save it as PNG and try again.");
    };
    let info = reader.info();
    if info.animation_control.is_some() {
        return err("Animated PNGs do not work here. Save a single picture.");
    }
    if info.width as usize > MAX_SIDE || info.height as usize > MAX_SIDE {
        return err(format!(
            "This picture is {}x{}. Use at most {MAX_SIDE} pixels per side.",
            info.width, info.height
        ));
    }
    let out = decode_png(bytes, "This file")?;
    if out.2.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        return err("This picture is completely transparent.");
    }
    Ok(out)
}

/// Re-encode a picture so that text, colour profiles and other metadata are dropped.
pub fn clean(bytes: &[u8]) -> Result<Vec<u8>> {
    let (w, h, rgba) = picture(bytes)?;
    rgba_png(w, h, &rgba)
}

impl Project {
    /// Parse and validate a saved project.
    pub fn parse(json: &str) -> Result<Self> {
        let p: Self = serde_json::from_str(json).map_err(|_| {
            Error::new("This is not a park design made by this editor, or it is damaged.".into())
        })?;
        p.park()?;
        Ok(p)
    }

    /// Validate everything except the disc, and return the park.
    pub fn park(&self) -> Result<&'static Park> {
        if self.format != FORMAT || self.version != 1 {
            return err("This design was made by a different version of the editor.");
        }
        let name = self.name.trim();
        if name.is_empty() || name.len() > 60 || name.chars().any(char::is_control) {
            return err("Give the design a name of up to 60 characters.");
        }
        let Some(park) = park(&self.park) else {
            return err("This design is for an unknown park.");
        };
        for (id, d) in &self.designs {
            let Some(s) = park.surface(id) else {
                return err(format!(
                    "{} has no editable surface called {id}.",
                    park.name
                ));
            };
            d.check(s)?;
        }
        Ok(park)
    }

    /// Stable text for saving and for the export record.
    pub fn json(&self) -> Result<String> {
        let mut out = serde_json::to_string_pretty(self).map_err(|e| Error::new(e.to_string()))?;
        out.push('\n');
        Ok(out)
    }
}

struct Source {
    w: usize,
    h: usize,
    /// Colour multiplied by alpha, 0 to 1.
    px: Vec<[f32; 4]>,
}

impl Source {
    fn half(&self) -> Self {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let px = (0..w * h)
            .map(|i| {
                let (x, y) = (2 * (i % w), 2 * (i / w));
                let mut sum = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = self.px[(y + dy).min(self.h - 1) * self.w + (x + dx).min(self.w - 1)];
                    (0..4).for_each(|k| sum[k] += p[k] / 4.0);
                }
                sum
            })
            .collect();
        Self { w, h, px }
    }

    /// Bilinear sample at `u`, `v` from 0 to 1. Outside is transparent, or the next copy when `wrap` is set.
    fn sample(&self, u: f32, v: f32, wrap: bool) -> [f32; 4] {
        let (x, y) = (u * self.w as f32 - 0.5, v * self.h as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let mut out = [0.0; 4];
        for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let (mut px, mut py) = (x0 + dx, y0 + dy);
            let weight = (1.0 - (x - px).abs()) * (1.0 - (y - py).abs());
            if wrap {
                (px, py) = (px.rem_euclid(self.w as f32), py.rem_euclid(self.h as f32));
            }
            if px < 0.0 || py < 0.0 || px >= self.w as f32 || py >= self.h as f32 {
                continue;
            }
            let p = self.px[py as usize * self.w + px as usize];
            (0..4).for_each(|k| out[k] += p[k] * weight);
        }
        out
    }
}

impl Design {
    /// Check the settings against the surface.
    pub fn check(&self, s: &Surface) -> Result<()> {
        if self.key != s.key {
            return err(format!(
                "The design for {} was made for a different texture.",
                s.name
            ));
        }
        let tile = s.fill == Fill::Tile;
        if self.repeat.is_some() != tile
            || self.repeat.is_some_and(|n| !(1..=MAX_REPEAT).contains(&n))
            || tile && self.size != 100
        {
            return err("The repeat setting does not fit this surface.");
        }
        if self.layout.is_some()
            && (self.size, self.x, self.y, self.repeat.unwrap_or(1)) != (100, 0, 0, 1)
        {
            return err("A picture with the original's layout cannot be moved, sized or repeated.");
        }
        if s.fill == Fill::Sky && (self.size, self.x, self.y) != (100, 0, 0) {
            return err("A sky picture always covers the whole sky.");
        }
        let place = -100..=100;
        if !(10..=400).contains(&self.size) || !place.contains(&self.x) || !place.contains(&self.y)
        {
            return err("The size or position is out of range.");
        }
        let solid = s.draw == Draw::Solid;
        if self.background.is_some() != solid
            || self.background.as_deref().is_some_and(|b| rgb(b).is_none())
        {
            return err(if solid {
                "Choose a board colour."
            } else {
                "This surface has no board colour."
            });
        }
        if self.ink.is_some() != (s.draw == Draw::Stencil) {
            return err("The shape setting does not fit this surface.");
        }
        if self.recolour.is_some_and(|on| !on || s.cues.is_empty()) {
            return err("The play cue setting does not fit this surface.");
        }
        self.source().map(|_| ())
    }

    fn source(&self) -> Result<(usize, usize, Vec<u8>)> {
        if self.image.len() > MAX_PICTURE * 4 / 3 + 4 {
            return err("This picture is over 16 MB. Save a smaller PNG.");
        }
        let Ok(bytes) = STANDARD.decode(&self.image) else {
            return err("The saved picture is damaged.");
        };
        picture(&bytes)
    }

    /// Width and height of the picture, without unpacking it.
    pub fn pixels(&self) -> Result<(usize, usize)> {
        let bytes = STANDARD.decode(&self.image).unwrap_or_default();
        match png::Decoder::new(std::io::Cursor::new(&bytes)).read_info() {
            Ok(r) => Ok((r.info().width as usize, r.info().height as usize)),
            Err(_) => err("The saved picture is damaged."),
        }
    }

    /// Whole copies of the picture across and down one repeat of the surface, as close to its real
    /// proportions as whole numbers allow, so the edges always meet.
    pub fn copies(&self, s: &Surface, tile: [f32; 2], sw: usize, sh: usize) -> (usize, usize) {
        let copy = s.size[1] / self.repeat.unwrap_or(1).max(1) as f32;
        let whole = |v: f32| v.round().clamp(1.0, 32.0) as usize;
        (
            whole(tile[0] / (copy * sw as f32 / sh as f32)),
            whole(tile[1] / copy),
        )
    }

    /// The exact pixels to export. Proportions are kept as seen in the park, not in the texture.
    pub fn compose(&self, s: &Surface, w: usize, h: usize) -> Result<Vec<u8>> {
        self.compose_on(s, s.size, w, h)
    }

    /// `compose` for a twin, whose one repeat may cover a different size.
    pub fn compose_on(&self, s: &Surface, board: [f32; 2], w: usize, h: usize) -> Result<Vec<u8>> {
        self.check(s)?;
        let (sw, sh, rgba) = self.source()?;
        let ink = self.ink;
        let mut source = Source {
            w: sw,
            h: sh,
            px: rgba
                .as_chunks::<4>()
                .0
                .iter()
                .map(|p| {
                    let c = [0, 1, 2].map(|k| p[k] as f32 / 255.0);
                    let mut a = p[3] as f32 / 255.0;
                    if let Some(ink) = ink {
                        let light = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                        a *= match ink {
                            Ink::Shape => 1.0,
                            Ink::Light => light,
                            Ink::Dark => 1.0 - light,
                        };
                        return [a; 4];
                    }
                    [c[0] * a, c[1] * a, c[2] * a, a]
                })
                .collect(),
        };
        let laid = self.layout.is_some();
        let (tile, sky) = (s.fill == Fill::Tile, s.fill == Fill::Sky && !laid);
        let [board_w, board_h] = board;
        let fit = (board_w / sw as f32).min(board_h / sh as f32) * self.size as f32 / 100.0;
        let (mut art_w, mut art_h) = (fit * sw as f32, fit * sh as f32);
        if laid {
            (art_w, art_h) = (board_w, board_h);
        } else if tile {
            let (across, down) = self.copies(s, board, sw, sh);
            (art_w, art_h) = (board_w / across as f32, board_h / down as f32);
        }
        // Only a band of a sky texture is ever seen. The picture fills it, and its first and last
        // lines go on beyond.
        let [band_top, band_bottom] = s.band;
        if sky {
            (art_w, art_h) = (board_w, board_h * (band_bottom - band_top));
        }
        while source.w as f32 / art_w * board_w / w as f32 > 2.0
            && source.h as f32 / art_h * board_h / h as f32 > 2.0
        {
            source = source.half();
        }
        let (left, top) = if sky {
            (0.0, board_h * band_top)
        } else if tile {
            (art_w * self.x as f32 / 100.0, art_h * self.y as f32 / 100.0)
        } else {
            (
                board_w * (0.5 + self.x as f32 / 100.0) - art_w / 2.0,
                board_h * (0.5 + self.y as f32 / 100.0) - art_h / 2.0,
            )
        };
        let board = self
            .background
            .as_deref()
            .and_then(rgb)
            .map(|c| c.map(|v| v as f32 / 255.0));
        let mut out = Vec::with_capacity(w * h * 4);
        let mut visible = false;
        // The same size and the same layout: no pixel needs mixing.
        let exact = laid && (source.w, source.h) == (w, h);
        for y in 0..h {
            for x in 0..w {
                let mut p = [0.0; 4];
                let inside = self.layout == Some(Layout::Original)
                    || s.keep_clear.iter().all(|&[l, t, r, b]| {
                        let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                        u < l || u >= r || v < t || v >= b
                    });
                if exact && inside {
                    let column = if s.facing == Facing::Mirrored {
                        w - 1 - x
                    } else {
                        x
                    };
                    p = source.px[y * w + column];
                } else if inside {
                    for i in 0..4 {
                        let (dx, dy) = (0.25 + 0.5 * (i % 2) as f32, 0.25 + 0.5 * (i / 2) as f32);
                        let column = if s.facing == Facing::Mirrored {
                            w - 1 - x
                        } else {
                            x
                        };
                        let u = ((column as f32 + dx) / w as f32 * board_w - left) / art_w;
                        let v = ((y as f32 + dy) / h as f32 * board_h - top) / art_h;
                        let v = if sky {
                            let edge = 0.5 / source.h as f32;
                            v.clamp(edge, 1.0 - edge)
                        } else {
                            v
                        };
                        let q = if laid && !tile {
                            let (a, b) = (0.5 / source.w as f32, 0.5 / source.h as f32);
                            source.sample(u.clamp(a, 1.0 - a), v.clamp(b, 1.0 - b), false)
                        } else {
                            source.sample(u, v, tile || sky)
                        };
                        (0..4).for_each(|k| p[k] += q[k] / 4.0);
                    }
                }
                // Added light is the only thing a glow shows, so black counts as nothing.
                visible |= if s.draw == Draw::Glow {
                    p[..3].iter().any(|&c| c > 0.02)
                } else {
                    p[3] > 0.02
                };
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                out.extend(match s.draw {
                    Draw::Solid => {
                        let c = board.unwrap_or_default();
                        let q = [0, 1, 2].map(|k| byte(p[k] + c[k] * (1.0 - p[3])));
                        [q[0], q[1], q[2], 255]
                    }
                    Draw::Glow => [byte(p[0]), byte(p[1]), byte(p[2]), 255],
                    Draw::Stencil => [255, 255, 255, byte(p[3])],
                    Draw::Clear if p[3] > 0.0 => [
                        byte(p[0] / p[3]),
                        byte(p[1] / p[3]),
                        byte(p[2] / p[3]),
                        byte(p[3]),
                    ],
                    Draw::Clear => [0; 4],
                });
            }
        }
        // An original may be a faint light, or a shape that is nearly empty.
        if !visible && !laid {
            return err(match s.draw {
                Draw::Glow => format!(
                    "Nothing would show on {}. The game adds this picture's light to the grass, so black is invisible. Use bright colours, or move the picture back into view.",
                    s.name
                ),
                _ => format!(
                    "Nothing would show on {}. Move the picture back into view, or change which parts are used.",
                    s.name
                ),
            });
        }
        if s.draw == Draw::Clear {
            bleed(&mut out, w);
        }
        for cue in s.cues.iter().filter(|_| self.recolour.is_none()) {
            let [l, t, r, b] = cue.area;
            for (i, p) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let (u, v) = (
                    ((i % w) as f32 + 0.5) / w as f32,
                    ((i / w) as f32 + 0.5) / h as f32,
                );
                if (l..r).contains(&u) && (t..b).contains(&v) {
                    p[..3].copy_from_slice(&cue.colour);
                    p[3] = 255;
                }
            }
        }
        Ok(out)
    }

    /// The exported PNG.
    pub fn png(&self, s: &Surface, w: usize, h: usize) -> Result<Vec<u8>> {
        rgba_png(w, h, &self.compose(s, w, h)?)
    }
}

/// The ragged strip between grass and dirt, from whichever of the two the user has changed. The other
/// side stays clear, because the original ground lies under the strip and shows through.
pub fn edge(
    grass: Option<(&Design, &Surface)>,
    dirt: Option<(&Design, &Surface)>,
    size: [f32; 2],
    w: usize,
    h: usize,
) -> Result<Vec<u8>> {
    // The user's ground at the strip's own scale: its picture for one repeat, sampled by distance.
    let ground = |side: Option<(&Design, &Surface)>| -> Result<Option<Vec<u8>>> {
        side.map(|(d, s)| {
            const N: usize = 512;
            let px = d.compose(s, N, N)?;
            let mut out = Vec::with_capacity(w * h * 4);
            for y in 0..h {
                for x in 0..w {
                    let at = |i: usize, n: usize, k: usize, whole: bool| {
                        // Across, a whole number of copies keeps the strip's ends meeting.
                        let turns = size[k] / s.size[k];
                        let turns = if whole { turns.round().max(1.0) } else { turns };
                        ((i as f32 / n as f32 * turns).fract() * N as f32) as usize % N
                    };
                    let k = 4 * (at(y, h, 1, false) * N + at(x, w, 0, true));
                    out.extend_from_slice(&px[k..k + 4]);
                }
            }
            Ok(out)
        })
        .transpose()
    };
    let (grass, dirt) = (ground(grass)?, ground(dirt)?);
    let line = |u: f32| {
        // Whole waves per repeat, so the ends meet.
        [
            (3.0, 0.9, 0.35),
            (7.0, 2.1, 0.3),
            (17.0, 4.0, 0.2),
            (41.0, 0.3, 0.15),
        ]
        .iter()
        .map(|(n, phase, size)| (std::f32::consts::TAU * n * u + phase).sin() * size)
        .sum::<f32>()
    };
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let k = 4 * (y * w + x);
            let border = (0.42 + 0.07 * line((x as f32 + 0.5) / w as f32)) * h as f32;
            let grassy = (y as f32 + 0.5 - border + 0.5).clamp(0.0, 1.0);
            let top = (y as f32 + 0.5 - 0.1 * h as f32).clamp(0.0, 1.0);
            let pick = |p: &Option<Vec<u8>>| p.as_ref().map(|p| [p[k], p[k + 1], p[k + 2]]);
            let (g, d) = (pick(&grass), pick(&dirt));
            let (alpha_g, alpha_d) = (
                if g.is_some() { grassy } else { 0.0 },
                if d.is_some() {
                    (1.0 - grassy) * top
                } else {
                    0.0
                },
            );
            let alpha = alpha_g + alpha_d;
            let (g, d) = (g.or(d).unwrap_or_default(), d.or(g).unwrap_or_default());
            let share = if alpha > 0.0 { alpha_g / alpha } else { grassy };
            out.extend(
                [0, 1, 2].map(|c| (g[c] as f32 * share + d[c] as f32 * (1.0 - share) + 0.5) as u8),
            );
            out.push((alpha * 255.0 + 0.5) as u8);
        }
    }
    Ok(out)
}

/// Every version of a finished picture, largest first.
pub fn chain(px: Vec<u8>, w: usize, h: usize, smaller: bool) -> Result<Vec<Vec<u8>>> {
    let (mut px, mut w, mut h) = (px, w, h);
    let mut out = vec![rgba_png(w, h, &px)?];
    while smaller && (w > 1 || h > 1) {
        (px, w, h) = half(&px, w, h);
        out.push(rgba_png(w, h, &px)?);
    }
    Ok(out)
}

/// A picture stretched to another size, smoothly. The same size gives the same pixels.
pub(crate) fn stretch(px: &[u8], from: (usize, usize), (w, h): (usize, usize)) -> Vec<u8> {
    if from == (w, h) {
        return px.to_vec();
    }
    let source = Source {
        w: from.0,
        h: from.1,
        px: px
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p.map(f32::from))
            .collect(),
    };
    (0..w * h)
        .flat_map(|i| {
            let at = |v: usize, n: usize, m: usize| {
                let edge = 0.5 / m as f32;
                ((v as f32 + 0.5) / n as f32).clamp(edge, 1.0 - edge)
            };
            source
                .sample(at(i % w, w, from.0), at(i / w, h, from.1), false)
                .map(|v| (v + 0.5) as u8)
        })
        .collect()
}

/// Average each two by two block, weighting colour by how solid it is.
pub(crate) fn half(px: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = Vec::with_capacity(nw * nh * 4);
    for i in 0..nw * nh {
        let (x, y) = (i % nw, i / nw);
        let (mut sum, mut alpha) = ([0u32; 3], 0u32);
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let k = 4 * ((2 * y + dy).min(h - 1) * w + (2 * x + dx).min(w - 1));
            let a = px[k + 3] as u32;
            (0..3).for_each(|c| sum[c] += px[k + c] as u32 * a);
            alpha += a;
        }
        let colour = |c: u32| ((c + alpha / 2) / alpha.max(1)) as u8;
        out.extend([
            colour(sum[0]),
            colour(sum[1]),
            colour(sum[2]),
            ((alpha + 2) / 4) as u8,
        ]);
    }
    (out, nw, nh)
}

/// Give fully transparent pixels a neighbour's colour, so the game's smoothing draws no dark edge.
fn bleed(px: &mut [u8], w: usize) {
    let h = px.len() / 4 / w;
    let mut known: Vec<bool> = px.as_chunks::<4>().0.iter().map(|p| p[3] != 0).collect();
    for _ in 0..8 {
        let before = known.clone();
        for i in 0..w * h {
            if before[i] {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then_some(i + 1),
                (y > 0).then(|| i - w),
                (y + 1 < h).then_some(i + w),
            ];
            if let Some(n) = near.into_iter().flatten().find(|&n| before[n]) {
                let c = [px[4 * n], px[4 * n + 1], px[4 * n + 2]];
                px[4 * i..4 * i + 3].copy_from_slice(&c);
                known[i] = true;
            }
        }
    }
}
