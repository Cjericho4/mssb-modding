//! Draws a park without a graphics card, so a design can be seen from any program.
//!
//! It takes the same steps as `ui/view.mjs`: the console's colour stages, the display list's blending and depth rules, and the park's haze.
use crate::{
    catalog::{Fog, Surface},
    design::{self, Design, Project},
    game::Loaded,
    live::Camera,
    scene::{Batch, Image},
};
use mssb_clone_core::{Error, Result};
use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use xxhash_rust::xxh64::xxh64;

/// Nearest and farthest distance that is drawn, as in the window.
const NEAR: f64 = 1.0;
const FAR: f64 = 512.0;
/// Samples per pixel in each direction.
const FINE: usize = 2;

/// Straight RGBA pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    /// Width.
    pub w: usize,
    /// Height.
    pub h: usize,
    /// Rows from the top.
    pub px: Vec<[u8; 4]>,
}

impl Pixels {
    /// One colour everywhere.
    pub fn plain(w: usize, h: usize, colour: [u8; 4]) -> Self {
        Self {
            w,
            h,
            px: vec![colour; w * h],
        }
    }
    /// From rows of RGBA bytes.
    pub fn new(w: usize, h: usize, rgba: &[u8]) -> Self {
        Self {
            w,
            h,
            px: rgba.as_chunks::<4>().0.to_vec(),
        }
    }
    /// As a PNG file.
    pub fn png(&self) -> Result<Vec<u8>> {
        // A quick setting: these pictures are looked at once.
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, self.w as u32, self.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Fast);
        let bad = |e: png::EncodingError| Error::new(e.to_string());
        let rgb: Vec<u8> = self.px.iter().flat_map(|p| [p[0], p[1], p[2]]).collect();
        let mut writer = e.write_header().map_err(bad)?;
        writer.write_image_data(&rgb).map_err(bad)?;
        writer.finish().map_err(bad)?;
        Ok(out)
    }
    /// Copy another picture onto this one, blending by its alpha. Parts outside are left out.
    pub fn paste(&mut self, other: &Pixels, left: usize, top: usize) {
        for y in 0..other.h.min(self.h.saturating_sub(top)) {
            for x in 0..other.w.min(self.w.saturating_sub(left)) {
                let (p, q) = (
                    other.px[y * other.w + x],
                    &mut self.px[(y + top) * self.w + x + left],
                );
                let a = p[3] as u32;
                for k in 0..3 {
                    q[k] = ((p[k] as u32 * a + q[k] as u32 * (255 - a) + 127) / 255) as u8;
                }
            }
        }
    }
    /// The same picture at another size, each new pixel the mean of what it covers.
    pub fn scaled(&self, w: usize, h: usize) -> Self {
        let mut px = Vec::with_capacity(w * h);
        let span = |i: usize, new: usize, old: usize| {
            let from = (i * old / new).min(old - 1);
            (from, ((i + 1) * old).div_ceil(new).clamp(from + 1, old))
        };
        for y in 0..h {
            let (t, b) = span(y, h, self.h);
            for x in 0..w {
                let (l, r) = span(x, w, self.w);
                let (mut sum, mut alpha) = ([0u64; 3], 0u64);
                for p in (t..b).flat_map(|y| &self.px[y * self.w + l..y * self.w + r]) {
                    (0..3).for_each(|k| sum[k] += p[k] as u64 * p[3] as u64);
                    alpha += p[3] as u64;
                }
                let n = ((b - t) * (r - l)) as u64;
                let c = sum.map(|v| ((v + alpha / 2) / alpha.max(1)) as u8);
                px.push([c[0], c[1], c[2], ((alpha + n / 2) / n) as u8]);
            }
        }
        Self { w, h, px }
    }
}

/// A picture as the renderer reads it, with its smaller versions when the game uses them.
pub struct Texture {
    levels: Vec<Pixels>,
}

impl Texture {
    fn new(top: Pixels, smaller: bool) -> Self {
        let mut levels = vec![top];
        while smaller && levels.last().is_some_and(|l| l.w > 1 || l.h > 1) {
            let l = &levels[levels.len() - 1];
            let (px, w, h) = design::half(l.px.as_flattened(), l.w, l.h);
            levels.push(Pixels::new(w, h, &px));
        }
        Self { levels }
    }

    fn read(level: &Pixels, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * level.w as f32 - 0.5, v * level.h as f32 - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let wrap = |v: f32, n: usize| (v as i64).rem_euclid(n as i64) as usize;
        let (l, t) = (wrap(x0, level.w), wrap(y0, level.h));
        let (r, b) = ((l + 1) % level.w, (t + 1) % level.h);
        let mut out = [0.0; 4];
        for (x, y, k) in [
            (l, t, (1.0 - fx) * (1.0 - fy)),
            (r, t, fx * (1.0 - fy)),
            (l, b, (1.0 - fx) * fy),
            (r, b, fx * fy),
        ] {
            let p = level.px[y * level.w + x];
            (0..4).for_each(|c| out[c] += p[c] as f32 * k);
        }
        out.map(|v| v / 255.0)
    }

    /// `across` and `down` say how far the picture moves from one sample to the next.
    fn sample(&self, uv: [f32; 2], across: [f32; 2], down: [f32; 2]) -> [f32; 4] {
        let top = &self.levels[0];
        if self.levels.len() == 1 {
            return Self::read(top, uv[0], uv[1]);
        }
        let size = |d: [f32; 2]| (d[0] * top.w as f32).hypot(d[1] * top.h as f32);
        let (a, b) = (size(across), size(down));
        let (long, short, along) = if a > b { (a, b, across) } else { (b, a, down) };
        // Up to four samples along the stretched direction keep far ground sharp.
        let n = (long / short.max(1e-6)).ceil().clamp(1.0, 4.0);
        let level = (long / n)
            .max(1e-6)
            .log2()
            .clamp(0.0, (self.levels.len() - 1) as f32);
        let (low, part) = (level as usize, level.fract());
        let mut out = [0.0; 4];
        for i in 0..n as usize {
            let k = (i as f32 + 0.5) / n - 0.5;
            let (u, v) = (uv[0] + along[0] * k, uv[1] + along[1] * k);
            let near = Self::read(&self.levels[low], u, v);
            let far = if part > 0.0 {
                Self::read(&self.levels[low + 1], u, v)
            } else {
                near
            };
            (0..4).for_each(|c| out[c] += (near[c] + (far[c] - near[c]) * part) / n);
        }
        out
    }
}

/// Finished pictures by what they were made from, so looking again after one change is quick.
#[derive(Default)]
pub struct Cache(Mutex<HashMap<u64, (Arc<Texture>, u64)>>, AtomicUsize);

impl Cache {
    /// Pictures that are kept. More than two full designs.
    const KEEP: usize = 160;

    fn get(&self, id: u64, make: impl FnOnce() -> Result<Texture>) -> Result<Arc<Texture>> {
        let lock = || self.0.lock().unwrap_or_else(|e| e.into_inner());
        let now = self.1.fetch_add(1, Ordering::Relaxed) as u64;
        if let Some((t, used)) = lock().get_mut(&id) {
            *used = now;
            return Ok(t.clone());
        }
        let made = Arc::new(make()?);
        let mut all = lock();
        if all.len() >= Self::KEEP
            && let Some(old) = all
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(k, _)| *k)
        {
            all.remove(&old);
        }
        all.insert(id, (made.clone(), now));
        Ok(made)
    }
}

/// Run `f` on every item, on all processors. The first error wins.
pub(crate) fn each<T: Sync, R: Send>(
    items: &[T],
    f: impl Fn(&T) -> Result<R> + Sync,
) -> Result<Vec<R>> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(items.len())
        .max(1);
    let mut done: Vec<(usize, Result<R>)> = std::thread::scope(|scope| {
        let work = || {
            let mut out = Vec::new();
            while let i = next.fetch_add(1, Ordering::Relaxed)
                && let Some(item) = items.get(i)
            {
                out.push((i, f(item)));
            }
            out
        };
        let all: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        all.into_iter()
            .flat_map(|t| t.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

/// The user's picture on one texture of a surface, exactly as exported.
fn made(
    d: &Design,
    s: &Surface,
    key: &str,
    board: [f32; 2],
    (w, h): (usize, usize),
) -> Result<Texture> {
    Ok(Texture::new(
        Pixels::new(w, h, &d.compose_on(s, board, w, h)?),
        key.contains("_m_"),
    ))
}

fn text(d: &Design) -> Result<String> {
    serde_json::to_string(d).map_err(|e| Error::new(e.to_string()))
}

/// Everything needed to draw one version of a park, with or without a design on it.
pub struct Scenery<'a> {
    batches: &'a [Batch],
    textures: HashMap<usize, Arc<Texture>>,
    fog: Option<Fog>,
}

impl<'a> Scenery<'a> {
    /// `batches` are the park's own, or those of the same park with a changed wall.
    pub fn new(
        loaded: &Loaded,
        night: bool,
        batches: &'a [Batch],
        project: Option<&Project>,
        cache: &Cache,
    ) -> Result<Self> {
        let version = loaded.version(night as usize)?;
        let images = &version.scene.images;
        let mut used: Vec<usize> = batches
            .iter()
            .flat_map(|b| &b.layers)
            .map(|l| l.texture)
            .collect();
        used.sort_unstable();
        used.dedup();
        let name = |i: &Image| i.name(&version.scene.data);
        let named = each(&used, |&i| Ok((i, name(&images[i])?)))?;

        // The design's own pictures, by Rio's file name. That name decides in the game too.
        let mut own: HashMap<&str, Arc<Texture>> = HashMap::new();
        if let Some(project) = project {
            let mut parts = Vec::new();
            for (id, d) in &project.designs {
                let s = loaded
                    .park
                    .surface(id)
                    .ok_or_else(|| Error::new("Unknown surface.".into()))?;
                parts.push((d, s, s.key, s.size, loaded.pixels(s, s.texture)?));
                for t in s.twins {
                    parts.push((d, s, t.key, t.size, loaded.pixels(s, t.texture)?));
                }
                for b in s.blank {
                    let id = xxh64(b"black", 0);
                    let make = || Ok(Texture::new(Pixels::plain(1, 1, [0, 0, 0, 255]), false));
                    own.insert(b.key, cache.get(id, make)?);
                }
            }
            let finished = each(&parts, |(d, s, key, board, size)| {
                let id = xxh64(format!("{} {key} {}", s.id, text(d)?).as_bytes(), 1);
                Ok((*key, cache.get(id, || made(d, s, key, *board, *size))?))
            })?;
            own.extend(finished);
            if let Some(e) = loaded.park.edge {
                let side = |id: &str| project.designs.get(id).zip(loaded.park.surface(id));
                let (grass, dirt) = (side(e.grass), side(e.dirt));
                if grass.is_some() || dirt.is_some() {
                    let part = |s: Option<(&Design, &Surface)>| {
                        s.map(|(d, _)| text(d))
                            .transpose()
                            .map(Option::unwrap_or_default)
                    };
                    let id = xxh64(
                        format!("{}\n{}\n{}", e.strip.key, part(grass)?, part(dirt)?).as_bytes(),
                        2,
                    );
                    let t = &images_of_day(loaded)[e.strip.texture].t;
                    let (w, h) = (t.w * e.scale, t.h * e.scale);
                    let make = || {
                        let px = design::edge(grass, dirt, e.strip.size, w, h)?;
                        Ok(Texture::new(
                            Pixels::new(w, h, &px),
                            e.strip.key.contains("_m_"),
                        ))
                    };
                    own.insert(e.strip.key, cache.get(id, make)?);
                }
            }
        }
        let textures = each(&named, |(i, name)| {
            if let Some(t) = own.get(&**name) {
                return Ok((*i, t.clone()));
            }
            let image = &images[*i];
            let make = || {
                let px = image.rgba(&version.scene.data)?;
                Ok(Texture::new(
                    Pixels::new(image.t.w, image.t.h, &px),
                    name.contains("_m_"),
                ))
            };
            Ok((*i, cache.get(xxh64(name.as_bytes(), 3), make)?))
        })?;
        Ok(Self {
            batches,
            textures: textures.into_iter().collect(),
            fog: loaded.park.fog,
        })
    }
}

fn images_of_day(l: &Loaded) -> &[Image] {
    &l.day.scene.images
}

type V3 = [f64; 3];
fn minus(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(a: V3) -> V3 {
    let n = dot(a, a).sqrt().max(1e-9);
    a.map(|v| v / n)
}
/// The game's axes point right, down and out. Drawing uses right, up and toward home.
fn turned(p: [f32; 3]) -> V3 {
    [p[0] as f64, -p[1] as f64, -p[2] as f64]
}

/// A corner seen from the camera: right, up and distance, then colour and texture places.
#[derive(Clone, Copy)]
struct Corner {
    at: V3,
    values: [f32; 10],
}

/// A triangle on the screen. Places are in 1/256 of a sample, so neighbours share their edge exactly.
struct Triangle {
    batch: usize,
    at: [[i64; 2]; 3],
    /// Twice the area. Always positive here.
    area: i64,
    over_z: [f64; 3],
    /// Values divided by distance.
    values: [[f32; 10]; 3],
    top: usize,
    bottom: usize,
}

fn factor(kind: u16, src: [f32; 4], dst: f32) -> f32 {
    match kind & 7 {
        0 | 7 => 0.0,
        1 | 6 => 1.0,
        2 => dst,
        3 => 1.0 - dst,
        4 => src[3],
        _ => 1.0 - src[3],
    }
}

/// The console's colour stages, following `Custom_SetState` in C3's `DisplayObject.c`.
fn shade(b: &Batch, paint: [f32; 4], t: [[f32; 4]; 3]) -> [f32; 4] {
    let (mut prev, mut held, mut flag) = (paint, [0.0f32; 4], 0);
    let times = |a: [f32; 4], b: [f32; 4]| [a[0] * b[0], a[1] * b[1], a[2] * b[2], a[3] * b[3]];
    for (i, l) in b.layers.iter().enumerate() {
        let (tex, next) = (t[i], t[(i + 1).min(2)]);
        match l.mode {
            10 => prev = [paint[0], paint[1], paint[2], tex[3] * paint[3]],
            12 => prev = times(tex, prev),
            4 => prev = tex,
            1 => prev = times(tex, if i == 0 { paint } else { prev }),
            6 => {
                held = times(next, paint);
                held[3] *= tex[3];
                flag = 1;
            }
            7 => {
                let mut k = held[3];
                if flag != 1 {
                    held = times(tex, paint);
                    k = if l.combine == 0 { tex[3] } else { held[3] };
                }
                for c in 0..3 {
                    if l.combine == 0 {
                        prev[c] += (held[c] - prev[c]) * k;
                    } else {
                        let sign = if l.combine == 1 { 1.0 } else { -1.0 };
                        prev[c] += sign * held[c] * if flag == 1 { held[c] } else { k };
                    }
                }
                flag = 2;
            }
            _ => {}
        }
        if l.combine == 2 && [1, 4, 12].contains(&l.mode) {
            (0..3).for_each(|c| prev[c] *= prev[3]);
        }
        prev = prev.map(|v| v.clamp(0.0, 1.0));
    }
    if b.lit && flag != 0 {
        prev = times(prev, paint);
    }
    prev
}

/// Draw the park. `lit_up` marks the textures of a surface that should stand out.
pub fn draw(
    scene: &Scenery,
    camera: &Camera,
    width: usize,
    height: usize,
    lit_up: &[usize],
) -> Pixels {
    let (w, h) = (width * FINE, height * FINE);
    let (eye, target) = (turned(camera.eye), turned(camera.target));
    let ahead = unit(minus(target, eye));
    let mut right = cross(ahead, [0.0, 1.0, 0.0]);
    if dot(right, right) < 1e-12 {
        right = [1.0, 0.0, 0.0];
    }
    let right = unit(right);
    let up = cross(right, ahead);
    // The game shows 0.1875 up and down and 0.25 sideways at distance 1. Keep all of that in view.
    let half = (0.1875f64).max(0.25 * h as f64 / w as f64) / camera.zoom as f64;
    let scale = h as f64 / 2.0 / half;

    let mut triangles = Vec::new();
    for (batch, b) in scene.batches.iter().enumerate() {
        for i in (0..b.position.len()).step_by(3) {
            let corner = |k: usize| {
                let d = minus(turned(b.position[k]), eye);
                let mut values = [0.0; 10];
                (0..4).for_each(|c| values[c] = b.colour[k][c] as f32 / 255.0);
                for (n, uv) in b.uv.iter().take(3).enumerate() {
                    [values[4 + 2 * n], values[5 + 2 * n]] = uv[k];
                }
                Corner {
                    at: [dot(d, right), dot(d, up), dot(d, ahead)],
                    values,
                }
            };
            let c = [corner(i), corner(i + 1), corner(i + 2)];
            if c.iter().all(|c| c.at[2] < NEAR) || c.iter().all(|c| c.at[2] > FAR) {
                continue;
            }
            // Cut off what is behind the camera.
            let mut shape = Vec::with_capacity(4);
            for k in 0..3 {
                let (a, z) = (c[k], c[(k + 1) % 3]);
                if a.at[2] >= NEAR {
                    shape.push(a);
                }
                if (a.at[2] >= NEAR) != (z.at[2] >= NEAR) {
                    let t = (NEAR - a.at[2]) / (z.at[2] - a.at[2]);
                    let mut m = a;
                    (0..3).for_each(|j| m.at[j] += (z.at[j] - a.at[j]) * t);
                    m.at[2] = NEAR;
                    (0..10).for_each(|j| m.values[j] += (z.values[j] - a.values[j]) * t as f32);
                    shape.push(m);
                }
            }
            let place = |c: &Corner| {
                let on = |v: f64| (v * 256.0).round().clamp(-3e8, 3e8) as i64;
                [
                    on(w as f64 / 2.0 + c.at[0] / c.at[2] * scale),
                    on(h as f64 / 2.0 - c.at[1] / c.at[2] * scale),
                ]
            };
            for k in 1..shape.len().saturating_sub(1) {
                let mut s = [shape[0], shape[k], shape[k + 1]];
                let mut at = s.each_ref().map(place);
                let area = |p: [[i64; 2]; 3]| {
                    (p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                        - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1])
                };
                let mut a = area(at);
                // Counter-clockwise is the front. On a screen that counts downwards its area is negative.
                if a == 0 || a > 0 && !b.both {
                    continue;
                }
                if a < 0 {
                    s.swap(1, 2);
                    at.swap(1, 2);
                    a = -a;
                }
                let ys = at.map(|p| p[1]);
                let (low, high) = (
                    ys.into_iter().min().unwrap_or(0),
                    ys.into_iter().max().unwrap_or(0),
                );
                let xs = at.map(|p| p[0]);
                if high < 0
                    || low >= (h as i64) << 8
                    || xs.iter().all(|x| *x < 0)
                    || xs.iter().all(|x| *x >= (w as i64) << 8)
                {
                    continue;
                }
                let over_z = s.each_ref().map(|c| 1.0 / c.at[2]);
                let mut values = s.map(|c| c.values);
                for (v, z) in values.iter_mut().zip(over_z) {
                    v.iter_mut().for_each(|v| *v *= z as f32);
                }
                triangles.push(Triangle {
                    batch,
                    at,
                    area: a,
                    over_z,
                    values,
                    top: (low.max(0) >> 8) as usize,
                    bottom: ((high >> 8) as usize + 1).min(h),
                });
            }
        }
    }

    const BAND: usize = 16 * FINE;
    let bands: Vec<usize> = (0..h).step_by(BAND).collect();
    let paint = |&top: &usize| Ok(band(scene, &triangles, w, top, (top + BAND).min(h), lit_up));
    let px = each(&bands, paint).map_or_else(|_| Vec::new(), |b| b.concat());
    Pixels {
        w: width,
        h: height,
        px,
    }
}

/// Draw some rows and shrink them to the final size.
fn band(
    scene: &Scenery,
    triangles: &[Triangle],
    w: usize,
    top: usize,
    bottom: usize,
    lit_up: &[usize],
) -> Vec<[u8; 4]> {
    let mut colour = vec![[0.0f32; 3]; w * (bottom - top)];
    // Whole steps, like the depth memory of a graphics card, so surfaces in one plane share a depth.
    let mut depth = vec![u32::MAX; w * (bottom - top)];
    for t in triangles
        .iter()
        .filter(|t| t.top < bottom && t.bottom > top)
    {
        let b = &scene.batches[t.batch];
        let layers: Vec<_> = b
            .layers
            .iter()
            .take(3)
            .map(|l| (l, scene.textures.get(&l.texture)))
            .collect();
        let glow = b.layers.iter().any(|l| lit_up.contains(&l.texture));
        let fog = scene.fog.filter(|_| b.hazy);
        let used = 4 + 2 * layers.len();
        // Each edge: how it changes to the right and downwards, and whether a sample on it counts.
        let edges = [1, 2, 0].map(|i: usize| {
            let (p, q) = (t.at[i], t.at[(i + 1) % 3]);
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            (p, dx, dy, if dy < 0 || dy == 0 && dx > 0 { 0 } else { -1 })
        });
        // Values divided by distance change evenly over the screen.
        let area = t.area as f64;
        let slope = |v: [f64; 3], down: bool| {
            (0..3)
                .map(|i| v[i] * (if down { edges[i].1 } else { -edges[i].2 }) as f64)
                .sum::<f64>()
                * 256.0
                / area
        };
        let zs = [slope(t.over_z, false), slope(t.over_z, true)];
        let step: Vec<[f32; 2]> = (4..used)
            .map(|k| {
                let v = [0, 1, 2].map(|i| t.values[i][k] as f64);
                [slope(v, false) as f32, slope(v, true) as f32]
            })
            .collect();
        let xs = t.at.map(|p| p[0]);
        let from = (xs.into_iter().min().unwrap_or(0).max(0) >> 8) as usize;
        let to = ((xs.into_iter().max().unwrap_or(0).max(0) >> 8) as usize + 1).min(w);
        for y in t.top.max(top)..t.bottom.min(bottom) {
            let mut e = edges.map(|(p, dx, dy, _)| {
                dx * (((y as i64) << 8) + 128 - p[1]) - dy * (((from as i64) << 8) + 128 - p[0])
            });
            let row = (y - top) * w;
            for x in from..to {
                let inside = (0..3).all(|i| e[i] + edges[i].3 >= 0);
                let weight = e.map(|v| v as f64 / area);
                for i in 0..3 {
                    e[i] -= edges[i].2 << 8;
                }
                if !inside {
                    continue;
                }
                let over =
                    weight[0] * t.over_z[0] + weight[1] * t.over_z[1] + weight[2] * t.over_z[2];
                let z = 1.0 / over;
                if z > FAR {
                    continue;
                }
                let deep = ((1.0 - NEAR * over) * FAR / (FAR - NEAR) * 16_777_215.0).round() as u32;
                if !b.over && deep > depth[row + x] {
                    continue;
                }
                let mut v = [0.0f32; 10];
                for (k, v) in v.iter_mut().enumerate().take(used) {
                    *v = (weight[0] as f32 * t.values[0][k]
                        + weight[1] as f32 * t.values[1][k]
                        + weight[2] as f32 * t.values[2][k])
                        * z as f32;
                }
                let mut read = [[0.0f32, 0.0, 0.0, 1.0]; 3];
                for (n, (l, texture)) in layers.iter().enumerate() {
                    let k = 4 + 2 * n;
                    let mut uv = [v[k], v[k + 1]];
                    for (v, stops) in uv.iter_mut().zip(l.clamp) {
                        if stops {
                            *v = v.clamp(0.002, 0.998);
                        }
                    }
                    let change = |d: usize| {
                        [0, 1].map(|c| (step[2 * n + c][d] - v[k + c] * zs[d] as f32) * z as f32)
                    };
                    if let Some(t) = texture {
                        read[n] = t.sample(uv, change(0), change(1));
                    }
                }
                let mut c = shade(b, [v[0], v[1], v[2], v[3]], read);
                if let Some(f) = fog {
                    let mut k =
                        ((z as f32 - f.range[0]) / (f.range[1] - f.range[0])).clamp(0.0, 1.0);
                    if f.late {
                        k = (-8.0 * (1.0 - k) * (1.0 - k)).exp2();
                    }
                    (0..3).for_each(|i| c[i] += (f.colour[i] as f32 / 255.0 - c[i]) * k);
                }
                if glow {
                    (0..3).for_each(|i| c[i] += ([1.0, 0.85, 0.2][i] - c[i]) * 0.55);
                }
                if c[3] < 0.004 {
                    continue;
                }
                let behind = &mut colour[row + x];
                for i in 0..3 {
                    let d = behind[i];
                    behind[i] = (c[i] * factor(b.blend >> 8, c, d)
                        + d * factor(b.blend >> 5, c, d))
                    .clamp(0.0, 1.0);
                }
                if !b.sky {
                    depth[row + x] = deep;
                }
            }
        }
    }
    let mut out = Vec::with_capacity(colour.len() / FINE / FINE);
    for y in (0..bottom - top).step_by(FINE) {
        for x in (0..w).step_by(FINE) {
            let mut sum = [0.0; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let c = colour[(y + dy) * w + x + dx];
                (0..3).for_each(|k| sum[k] += c[k] / 4.0);
            }
            let p = sum.map(|v| (v * 255.0 + 0.5) as u8);
            out.push([p[0], p[1], p[2], 255]);
        }
    }
    out
}

/// Letters for picture labels, drawn from the Inter font. Light pixels in the first row mark where each letter starts.
static LETTERS: std::sync::LazyLock<(Vec<usize>, Pixels)> = std::sync::LazyLock::new(|| {
    let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!("label.png")))
        .read_info()
        .expect("the label font is part of the program");
    let mut px = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader
        .next_frame(&mut px)
        .expect("the label font is part of the program");
    let (w, h) = (info.width as usize, info.height as usize);
    let mut starts: Vec<usize> = (0..w).filter(|&x| px[x] > 127).collect();
    starts.push(w);
    let px = px[w..w * h].iter().map(|&a| [255, 255, 255, a]).collect();
    (starts, Pixels { w, h: h - 1, px })
});

/// Write a short text on a dark strip in the top left corner of an area.
pub fn label(on: &mut Pixels, text: &str, left: usize, top: usize) {
    let (starts, letters) = &*LETTERS;
    let glyphs: Vec<(usize, usize)> = text
        .chars()
        .map(|c| {
            if (' '..='~').contains(&c) {
                c as usize - 32
            } else {
                '?' as usize - 32
            }
        })
        .map(|i| (starts[i], starts[i + 1]))
        .collect();
    let width = glyphs.iter().map(|(a, b)| b - a).sum::<usize>() + 12;
    on.paste(
        &Pixels::plain(width, letters.h + 4, [12, 18, 30, 210]),
        left,
        top,
    );
    let mut x = left + 6;
    for (from, to) in glyphs {
        let px = (0..letters.h)
            .flat_map(|y| &letters.px[y * letters.w + from..y * letters.w + to])
            .copied()
            .collect();
        on.paste(
            &Pixels {
                w: to - from,
                h: letters.h,
                px,
            },
            x,
            top + 2,
        );
        x += to - from;
    }
}

/// Lens of the window's free camera.
const FREE: f32 = 0.452_67;

/// Look at a surface closely: the spot the window chooses for a board.
pub fn approach(s: &Surface, batches: &[Batch]) -> Camera {
    let reach = 2.0 * s.size[0].max(s.size[1]) as f64;
    let mine = |b: &&Batch| {
        b.layers
            .iter()
            .any(|l| l.texture == s.texture || s.twins.iter().any(|t| t.texture == l.texture))
    };
    // One copy only, and never a reflection under the ground.
    let mut last = None;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in batches
        .iter()
        .filter(mine)
        .rev()
        .flat_map(|b| b.position.iter().rev())
    {
        let p = turned(*p);
        if p[1] < -0.5 {
            continue;
        }
        let first = *last.get_or_insert(p);
        let d = minus(p, first);
        if dot(d, d).sqrt() < reach {
            (0..3).for_each(|k| {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            });
        }
    }
    if last.is_none() {
        return crate::live::AT_BAT;
    }
    let size = minus(high, low);
    let middle = [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0);
    let flat = matches!(
        s.draw,
        crate::catalog::Draw::Glow | crate::catalog::Draw::Stencil
    );
    let tilt: f64 = if flat || size[1] < 0.5 { 0.75 } else { 0.06 };
    let away = size[0].max(size[2]).max(size[1] * 1.6) * 1.5 + 3.0;
    // Look out from home at the field side, and back from the field at what is behind home.
    let side = if middle[2] > 20.0 { -1.0 } else { 1.0 };
    let eye = [
        middle[0],
        middle[1] + tilt.sin() * away,
        middle[2] + side * tilt.cos() * away,
    ];
    let game = |p: V3| [p[0] as f32, -p[1] as f32, -p[2] as f32];
    Camera {
        eye: game(eye),
        target: game(middle),
        zoom: FREE,
    }
}

/// Stand where a set camera stands, turn to the copy of a board that is nearest to its view, and zoom until the board fills it.
pub fn aim(s: &Surface, batches: &[Batch], from: &Camera) -> Camera {
    let eye = turned(from.eye);
    let ahead = unit(minus(turned(from.target), eye));
    // Slivers do not count: some boards also colour a thin line elsewhere.
    let large = |t: &[[f32; 3]; 3]| {
        let [a, b, c] = t.map(turned);
        let n = cross(minus(b, a), minus(c, a));
        dot(n, n).sqrt() / 2.0 > 0.01 * (s.size[0] * s.size[1]) as f64
    };
    let places: Vec<V3> = batches
        .iter()
        .filter(|b| b.layers.iter().any(|l| l.texture == s.texture))
        .flat_map(|b| b.position.as_chunks::<3>().0)
        .filter(|t| large(t))
        .flat_map(|t| t.map(turned))
        .filter(|p| p[1] > -0.5)
        .collect();
    let off = |p: &V3| dot(unit(minus(*p, eye)), ahead);
    let Some(near) = places.iter().max_by(|a, b| off(a).total_cmp(&off(b))) else {
        return *from;
    };
    let reach = 1.2 * s.size[0].max(s.size[1]) as f64;
    let (mut low, mut high) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for p in &places {
        let d = minus(*p, *near);
        if dot(d, d).sqrt() < reach {
            (0..3).for_each(|k| {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            });
        }
    }
    let middle = [0, 1, 2].map(|k| (low[k] + high[k]) / 2.0);
    let ahead = unit(minus(middle, eye));
    let right = unit(cross(ahead, [0.0, 1.0, 0.0]));
    let up = cross(right, ahead);
    // The widest corner decides. A fifth of the view stays free around it.
    let wide = places
        .iter()
        .filter(|p| (0..3).all(|k| (low[k]..=high[k]).contains(&p[k])))
        .map(|p| {
            let d = minus(*p, eye);
            let z = dot(d, ahead).max(1.0);
            (dot(d, right).abs() / z / 0.25).max(dot(d, up).abs() / z / 0.1875)
        })
        .fold(0.01, f64::max);
    Camera {
        eye: from.eye,
        target: [middle[0] as f32, -middle[1] as f32, -middle[2] as f32],
        zoom: (0.8 / wide).clamp(0.3, 8.0) as f32,
    }
}

/// Stand in the field and look at a place on the wall.
pub fn at_wall(x: f64, z: f64, top: f64) -> Camera {
    let far = x.hypot(z);
    let k = (far - (far * 0.45).min(34.0)) / far;
    Camera {
        eye: [(x * k) as f32, -9.0, (z * k) as f32],
        target: [x as f32, (-top / 2.0) as f32, z as f32],
        zoom: FREE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Layer;

    /// A square that faces home plate, `out` metres away.
    fn board(out: f32, size: f32, texture: usize, blend: u16) -> Batch {
        let (s, t) = (size, 1.0);
        let corners = [
            ([-s, s], [0.0, t]),
            ([s, s], [t, t]),
            ([s, -s], [t, 0.0]),
            ([-s, -s], [0.0, 0.0]),
        ];
        let order = [0, 1, 2, 0, 2, 3];
        Batch {
            layers: vec![Layer {
                texture,
                mode: 1,
                combine: 0,
                clamp: [false; 2],
            }],
            blend,
            sky: false,
            over: false,
            hazy: true,
            both: false,
            lit: false,
            position: order
                .iter()
                .map(|&i| [corners[i].0[0], corners[i].0[1], out])
                .collect(),
            colour: vec![[255; 4]; 6],
            uv: vec![order.iter().map(|&i| corners[i].1).collect()],
        }
    }
    const SOLID: u16 = 0x4a1;
    const HERE: Camera = Camera {
        eye: [0.0; 3],
        target: [0.0, 0.0, 10.0],
        zoom: 1.0,
    };

    fn scene(batches: &[Batch], pictures: Vec<Pixels>) -> Scenery<'_> {
        let textures = pictures
            .into_iter()
            .enumerate()
            .map(|(i, p)| (i, Arc::new(Texture::new(p, false))));
        Scenery {
            batches,
            textures: textures.collect(),
            fog: None,
        }
    }
    fn plain(c: [u8; 4]) -> Pixels {
        Pixels::plain(4, 4, c)
    }
    fn at(p: &Pixels, x: usize, y: usize) -> [u8; 3] {
        let c = p.px[y * p.w + x];
        [c[0], c[1], c[2]]
    }

    #[test]
    fn a_picture_stands_the_right_way_round() {
        // Red, green over blue, white.
        let px = vec![
            [255, 0, 0, 255],
            [0, 255, 0, 255],
            [0, 0, 255, 255],
            [255; 4],
        ];
        let b = [board(10.0, 1.0, 0, SOLID)];
        let p = draw(
            &scene(&b, vec![Pixels { w: 2, h: 2, px }]),
            &HERE,
            160,
            120,
            &[],
        );
        let near = |x, y, c: [u8; 3]| {
            let got = at(&p, x, y);
            assert!(
                (0..3).all(|k| got[k].abs_diff(c[k]) < 70),
                "{x} {y}: {got:?}"
            );
        };
        // The game shows 0.25 sideways and 0.1875 up at distance 1, so a metre at 10 metres is 32 pixels.
        near(80 - 16, 60 - 16, [255, 0, 0]);
        near(80 + 16, 60 - 16, [0, 255, 0]);
        near(80 - 16, 60 + 16, [0, 0, 255]);
        near(80 + 16, 60 + 16, [255, 255, 255]);
        assert_eq!(at(&p, 80 - 34, 60), [0, 0, 0]);
        assert_ne!(at(&p, 80 - 30, 60), [0, 0, 0]);
    }

    #[test]
    fn near_things_hide_far_ones_and_light_is_added() {
        let (red, dim) = (plain([200, 0, 0, 255]), plain([0, 0, 90, 255]));
        let half = plain([255, 255, 255, 128]);
        let scene = |b: &[Batch]| {
            at(
                &draw(
                    &scene(b, vec![red.clone(), dim.clone(), half.clone()]),
                    &HERE,
                    64,
                    48,
                    &[],
                ),
                32,
                24,
            )
        };
        let (front, back) = (board(5.0, 2.0, 0, SOLID), board(9.0, 4.0, 1, SOLID));
        assert_eq!(scene(&[front.clone(), back.clone()]), [200, 0, 0]);
        assert_eq!(scene(&[back.clone(), front.clone()]), [200, 0, 0]);
        // `over` ignores what stands in front, as marks on the ground do.
        assert_eq!(
            scene(&[
                front.clone(),
                Batch {
                    over: true,
                    ..back.clone()
                }
            ]),
            [0, 0, 90]
        );
        assert_eq!(
            scene(&[front.clone(), board(4.0, 2.0, 1, 0x421)]),
            [200, 0, 90]
        );
        assert_eq!(
            scene(&[front.clone(), board(4.0, 2.0, 2, SOLID)]),
            [228, 128, 128]
        );
        // Seen from behind there is nothing, unless both sides are drawn.
        let turned = Batch {
            position: front.position.iter().map(|p| [-p[0], p[1], p[2]]).collect(),
            ..front.clone()
        };
        assert_eq!(scene(std::slice::from_ref(&turned)), [0, 0, 0]);
        assert_eq!(
            scene(&[Batch {
                both: true,
                ..turned
            }]),
            [200, 0, 0]
        );
    }

    #[test]
    fn ground_that_runs_under_the_camera_is_cut_cleanly() {
        let mut ground = board(0.0, 1.0, 0, SOLID);
        ground.position = [
            [-50.0, 2.0, -50.0],
            [50.0, 2.0, -50.0],
            [50.0, 2.0, 200.0],
            [-50.0, 2.0, -50.0],
            [50.0, 2.0, 200.0],
            [-50.0, 2.0, 200.0],
        ]
        .into();
        ground.both = true;
        let b = [ground];
        let scene = scene(&b, vec![plain([0, 90, 0, 255])]);
        let p = draw(&scene, &HERE, 64, 48, &[0]);
        assert!((25..48).all(|y| (0..64).all(|x| at(&p, x, y) != [0, 0, 0])));
        assert!((0..23).all(|y| (0..64).all(|x| at(&p, x, y) == [0, 0, 0])));
        // A marked surface turns yellow.
        let c = at(&p, 32, 40);
        assert!(c[0] > 130 && c[1] > 150 && c[2] < 60, "{c:?}");
        // Straight down is a direction too.
        let down = Camera {
            eye: [0.0, -10.0, 20.0],
            target: [0.0, 0.0, 20.0],
            zoom: 1.0,
        };
        assert_eq!(at(&draw(&scene, &down, 64, 48, &[]), 32, 24), [0, 90, 0]);
    }

    #[test]
    fn neighbours_leave_no_gap_and_no_double_edge() {
        // Half-clear squares: a gap would be black and an overlap would be brighter.
        let b = [board(7.3, 3.0, 0, SOLID)];
        let p = draw(
            &scene(&b, vec![plain([255, 255, 255, 128])]),
            &HERE,
            640,
            480,
            &[],
        );
        let inside: Vec<_> = (0..480)
            .flat_map(|y| (0..640).map(move |x| (x, y)))
            .map(|(x, y)| at(&p, x, y))
            .collect();
        assert!(inside.iter().all(|c| *c == [128; 3]));
    }

    #[test]
    fn labels_shrinking_and_files() {
        let mut p = Pixels::plain(200, 40, [255; 4]);
        label(&mut p, "home, yours é", 4, 4);
        assert!(p.px.iter().any(|c| c[0] < 60) && p.px[0] == [255; 4]);
        label(&mut p, "cut off at the edge of a small picture", 190, 30);
        let small = Pixels::new(
            4,
            2,
            &[0, 0, 0, 0, 200, 100, 0, 255, 0, 0, 0, 0, 200, 100, 0, 255].repeat(2),
        )
        .scaled(2, 1);
        assert_eq!(small.px, [[200, 100, 0, 128]; 2]);
        let png = p.png().unwrap();
        assert_eq!(design::picture(&png).unwrap().0, 200);
    }
}
