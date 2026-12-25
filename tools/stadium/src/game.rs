//! Opens the user's own disc read-only and proves each surface before it can be used.
use crate::{
    catalog::{DOL, Draw, FILES, Facing, PARKS, Park, STADIUM_FILES, Surface},
    design::{Design, Layout, stretch},
    scene::{Batch, Scene},
};
use mssb_clone_core::{Error, Result, binary::Dol, custom_textures::rgba_png, disc::Disc};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use xxhash_rust::xxh64::xxh64;

fn err<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::new(message.into()))
}

/// A clean USA revision 0 game.
pub struct Game {
    disc: Disc,
    dol: Dol,
}

impl Game {
    /// Open an ISO or an extracted disc folder. Nothing is ever written to it.
    pub fn open(path: &Path) -> Result<Self> {
        if !path.exists() {
            return err("That game does not exist. Choose your ISO or extracted disc folder.");
        }
        let disc = if path.is_dir() {
            Disc::folder(path)
        } else {
            Disc::iso(path)
        }
        .map_err(|_| {
            Error::new(
                "Choose a Mario Superstar Baseball ISO or a folder extracted by Dolphin.".into(),
            )
        })?;
        let boot = disc.system("boot.bin")?;
        let dol = disc.system("main.dol")?;
        if !boot.starts_with(b"GYQE01") || boot.get(7) != Some(&0) || xxh64(&dol, 0) != DOL {
            return err(
                "This is not the clean USA version (GYQE01, revision 0). Other regions, revisions and patched games draw different files, so nothing can be exported from it.",
            );
        }
        Ok(Self {
            disc,
            dol: Dol::new(dol)?,
        })
    }

    /// Where the game was opened from.
    pub fn root(&self) -> &PathBuf {
        &self.disc.root
    }

    /// Any stadium file, by `stadium * 3 + variant`.
    pub fn scene(&self, slot: usize) -> Result<Scene> {
        Scene::new(self.file(slot)?)
    }

    /// An unpacked stadium file, for the wall tool, which checks it itself.
    pub fn stadium(&self, slot: usize) -> Result<Vec<u8>> {
        self.file(slot)
    }

    fn file(&self, slot: usize) -> Result<Vec<u8>> {
        self.disc
            .load("ZZZZ.dat", self.dol.desc(STADIUM_FILES, slot)?, 0)
    }

    /// Load a park's normal-game file and check every catalog fact about it.
    pub fn park(&self, park: &'static Park) -> Result<Loaded> {
        let load = |variant: usize, hash: u64| -> Result<Version> {
            let data = self.file(park.stadium * 3 + variant)?;
            if xxh64(&data, 0) != hash {
                return err(format!(
                    "The {} file on this disc has been changed. Use a clean disc.",
                    park.name
                ));
            }
            let scene = Scene::new(data)?;
            let batches = scene.batches()?;
            check(park, variant, &scene, &batches)?;
            Ok(Version { scene, batches })
        };
        Ok(Loaded {
            park,
            day: load(0, park.file)?,
            night: park.night.map(|hash| load(1, hash)).transpose()?,
        })
    }

    /// Texture name to stadium files, across every variant including minigames, practice and Toy Field.
    pub fn sharing(&self) -> Result<BTreeMap<String, Vec<&'static str>>> {
        let mut out = BTreeMap::<String, Vec<&'static str>>::new();
        let mut drawn = BTreeSet::new();
        for (slot, file) in FILES.iter().enumerate() {
            if FILES[..slot].contains(file) {
                continue;
            }
            let scene = Scene::new(self.file(slot)?)?;
            let names = scene.names()?;
            for l in scene.batches()?.iter().flat_map(|b| &b.layers) {
                drawn.insert((names[l.texture].clone(), *file));
            }
            for name in names {
                let files = out.entry(name).or_default();
                if !files.contains(file) {
                    files.push(file);
                }
            }
        }
        for e in PARKS.iter().filter_map(|p| p.edge) {
            if !out.contains_key(e.strip.key) {
                return err("The grass edge is different on this disc.");
            }
        }
        for s in PARKS.iter().flat_map(|p| p.surfaces) {
            if s.keys()
                .any(|k| out.get(k).map(Vec::as_slice) != Some(s.files))
            {
                return err(format!("{} is shared differently on this disc.", s.name));
            }
            let shown = |f| s.keys().any(|k| drawn.contains(&(k.to_owned(), f)));
            if s.files.iter().any(|f| shown(*f) == s.idle.contains(f)) {
                return err(format!("{} is drawn in other places on this disc.", s.name));
            }
        }
        Ok(out)
    }
}

/// Compare the catalog with what the disc really draws. Any difference blocks the park.
fn check(park: &Park, variant: usize, scene: &Scene, batches: &[Batch]) -> Result<()> {
    let mut keys = Vec::new();
    if let (Some(e), 0) = (park.edge, variant) {
        let drawn: usize = batches
            .iter()
            .filter(|b| {
                b.layers
                    .first()
                    .is_some_and(|l| l.texture == e.strip.texture)
            })
            .map(|b| b.position.len() / 3)
            .sum();
        let name = scene
            .images
            .get(e.strip.texture)
            .map(|i| i.name(&scene.data))
            .transpose()?;
        if name.as_deref() != Some(e.strip.key) || drawn != e.strip.triangles {
            return err("The grass edge on this disc is different.");
        }
    }
    for s in park.surfaces.iter().filter(|s| s.variant == variant) {
        let wrong = |what: &str| err(format!("{} on this disc has a different {what}.", s.name));
        let mut seen = [0.0; 2];
        for (texture, key, expected) in std::iter::once((s.texture, s.key, s.triangles))
            .chain(s.twins.iter().map(|t| (t.texture, t.key, t.triangles)))
        {
            let Some(image) = scene.images.get(texture) else {
                return wrong("texture");
            };
            if image.name(&scene.data)? != key {
                return wrong("picture");
            }
            if keys.contains(&key) {
                return err("Two surfaces use the same picture.");
            }
            keys.push(key);
            let mut triangles = 0;
            let mut uses = BTreeSet::new();
            for b in batches {
                for (i, l) in b
                    .layers
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l.texture == texture)
                {
                    triangles += b.position.len() / 3;
                    uses.insert((i, l.mode, b.blend));
                    if texture == s.texture {
                        let part = b.facing(i);
                        seen = [seen[0] + part[0], seen[1] + part[1]];
                    }
                }
            }
            if !uses.iter().all(|u| s.uses.contains(u)) || uses.is_empty() {
                return wrong("drawing method");
            }
            if triangles != expected {
                return wrong("shape");
            }
        }
        let mirrored = seen[1] / (seen[0] + seen[1]);
        let facing = match mirrored {
            m if m < 0.05 => Facing::Straight,
            m if m > 0.95 => Facing::Mirrored,
            _ => Facing::Both,
        };
        if facing != s.facing {
            return wrong(&format!("direction ({:.0}% mirrored)", mirrored * 100.0));
        }
        for cue in s.cues {
            let image = &scene.images[s.texture];
            let ([l, t, r, b], px) = (cue.area, image.rgba(&scene.data)?);
            let (w, h) = (image.t.w as f32, image.t.h as f32);
            // The thing takes its whole colour from inside the spot, and the spot has one colour.
            let inside = |uv: &[f32; 2]| (l..r).contains(&uv[0]) && (t..b).contains(&uv[1]);
            let used = batches.iter().any(|q| {
                q.layers.iter().zip(&q.uv).any(|(layer, uv)| {
                    layer.texture == s.texture
                        && uv.as_chunks::<3>().0.iter().any(|t| t.iter().all(inside))
                })
            });
            let plain = ((t * h) as usize..(b * h).ceil() as usize).all(|y| {
                ((l * w) as usize..(r * w).ceil() as usize).all(|x| {
                    let k = 4 * (y * image.t.w + x);
                    px[k..k + 3] == cue.colour
                })
            });
            if !used || !plain {
                return wrong("foul line");
            }
        }
        for blank in s.blank {
            let same = scene
                .images
                .get(blank.texture)
                .map(|i| i.name(&scene.data))
                .transpose()?;
            let drawn: Vec<_> = batches
                .iter()
                .filter(|b| b.layers.iter().any(|l| l.texture == blank.texture))
                .collect();
            let count: usize = drawn.iter().map(|b| b.position.len() / 3).sum();
            if same.as_deref() != Some(blank.key)
                || count != blank.triangles
                || drawn
                    .iter()
                    .any(|b| ![0x421, 0xc23].contains(&b.blend) || b.layers.len() != 1)
            {
                return wrong("second picture");
            }
        }
    }
    Ok(())
}

/// One version of a park: by day, or Mario Stadium at night.
pub struct Version {
    /// Parsed stadium file.
    pub scene: Scene,
    /// Drawn geometry.
    pub batches: Vec<Batch>,
}

/// Finished pixels, four bytes each.
pub struct Picture {
    /// Width.
    pub w: usize,
    /// Height.
    pub h: usize,
    /// Red, green, blue and alpha.
    pub px: Vec<u8>,
}

impl Picture {
    /// As a PNG file.
    pub fn png(&self) -> Result<Vec<u8>> {
        rgba_png(self.w, self.h, &self.px)
    }
}

/// File name of a saved picture. `layout_of` reads it back.
pub fn file_name(s: &Surface, d: Option<&Design>) -> String {
    let kind = match d.map(|d| d.layout) {
        None => "original",
        Some(Some(Layout::Original)) => "original-edited",
        Some(_) => "finished",
    };
    format!("{}.{kind}.png", s.id)
}

/// What a file name says about a picture for this surface. Copies like `dk-grass.original (1).png` count too.
pub fn layout_of(s: &Surface, file: &str) -> Option<Layout> {
    let rest = file.strip_prefix(s.id)?;
    if rest.starts_with(".original") {
        Some(Layout::Original)
    } else {
        rest.starts_with(".finished").then_some(Layout::Finished)
    }
}

/// What to know before editing the original of a surface and bringing it back.
pub fn about_original(p: &Park, s: &Surface) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |yes: bool, text: String| {
        if yes {
            out.push(text);
        }
    };
    say(
        !s.twins.is_empty(),
        format!(
            "The game has {} different pictures here, and the main one is saved. When you edit it, it replaces all of them.",
            1 + s.twins.len()
        ),
    );
    say(
        !s.blank.is_empty(),
        match s.draw {
            Draw::Stencil => {
                "The game also lays a soft tint over this mark. The tint keeps its original shape."
            }
            _ => "The game also draws a shadow behind it. The shadow keeps its original shape.",
        }
        .into(),
    );
    say(
        !s.keep_clear.is_empty(),
        "The game uses the parts named above in another place too, so they always stay original."
            .into(),
    );
    say(
        p.edge.is_some_and(|e| [e.grass, e.dirt].contains(&s.id)),
        "When you edit it, the ragged edge between grass and dirt is drawn again from your picture.".into(),
    );
    say(
        s.draw == Draw::Stencil,
        "Only the shape is saved, in white. The game has no colours in it.".into(),
    );
    say(
        s.draw == Draw::Glow,
        "The game adds this picture's light to the grass, so the file looks dark or strange on its own.".into(),
    );
    out
}

/// A verified park.
pub struct Loaded {
    /// Catalog entry.
    pub park: &'static Park,
    /// The park of a normal game.
    pub day: Version,
    /// The night version, which Rio offers for Mario Stadium only.
    pub night: Option<Version>,
}

impl Loaded {
    /// The version a surface belongs to.
    pub fn version(&self, variant: usize) -> Result<&Version> {
        match (variant, &self.night) {
            (0, _) => Ok(&self.day),
            (1, Some(night)) => Ok(night),
            _ => err("This park has no night version."),
        }
    }

    /// The game's own pixels of one of a surface's textures. A grass mark is white, because only its shape is used.
    pub fn original(&self, s: &Surface, texture: usize) -> Result<Picture> {
        let scene = &self.version(s.variant)?.scene;
        let image = &scene.images[texture];
        let mut px = image.rgba(&scene.data)?;
        if s.draw == Draw::Stencil {
            for p in px.as_chunks_mut::<4>().0 {
                p[..3].fill(255);
            }
        }
        Ok(Picture {
            w: image.t.w,
            h: image.t.h,
            px,
        })
    }

    /// Whether this is the game's own picture without any change. Then nothing is replaced at all, so the surface, its
    /// other pictures and the grass edge stay exactly as they are.
    pub fn untouched(&self, s: &Surface, d: &Design) -> Result<bool> {
        if d.layout.is_none() {
            return Ok(false);
        }
        let own = self.original(s, s.texture)?;
        Ok(d.pixels()? == (own.w, own.h) && self.finished(s, d, s.texture, s.size)?.px == own.px)
    }

    /// The exact picture that is exported for one of a surface's textures. `board` is the size of one repeat of it.
    pub fn finished(
        &self,
        s: &Surface,
        d: &Design,
        texture: usize,
        board: [f32; 2],
    ) -> Result<Picture> {
        let (w, h) = self.pixels(s, texture)?;
        if d.layout.is_none() {
            let px = d.compose_on(s, board, w, h)?;
            return Ok(Picture { w, h, px });
        }
        // As many pixels as the picture has, in whole steps of the original, up to the usual size.
        let own = self.original(s, texture)?;
        let (sw, sh) = d.pixels()?;
        let k = (1..s.scale)
            .find(|k| own.w * k >= sw && own.h * k >= sh)
            .unwrap_or(s.scale);
        let (w, h) = (own.w * k, own.h * k);
        let mut px = d.compose_on(s, board, w, h)?;
        if d.layout == Some(Layout::Finished) {
            return Ok(Picture { w, h, px });
        }
        let base = stretch(&own.px, (own.w, own.h), (w, h));
        for (i, (p, own)) in (px.as_chunks_mut::<4>().0.iter_mut())
            .zip(base.as_chunks::<4>().0)
            .enumerate()
        {
            let (u, v) = (
                ((i % w) as f32 + 0.5) / w as f32,
                ((i / w) as f32 + 0.5) / h as f32,
            );
            // The game uses these spots somewhere else, so they always stay as they are. And a clear pixel has a
            // colour too, which most drawing programs throw away.
            let reused = |[l, t, r, b]: &[f32; 4]| (*l..*r).contains(&u) && (*t..*b).contains(&v);
            if s.keep_clear.iter().any(reused) || p[3] == 0 && own[3] == 0 {
                *p = *own;
            }
        }
        Ok(Picture { w, h, px })
    }

    /// A picture to save for editing: the original, or the finished picture of a design. It has the size of the texture
    /// and is turned the way it is seen in the park.
    pub fn to_edit(&self, s: &Surface, d: Option<&Design>) -> Result<Picture> {
        let mut p = match d {
            Some(d) => self.finished(s, d, s.texture, s.size)?,
            None => self.original(s, s.texture)?,
        };
        if s.facing == Facing::Mirrored {
            for row in p.px.chunks_exact_mut(4 * p.w) {
                row.as_chunks_mut::<4>().0.reverse();
            }
        }
        Ok(p)
    }

    /// Exported size in pixels of one of a surface's textures.
    pub fn pixels(&self, s: &Surface, texture: usize) -> Result<(usize, usize)> {
        let t = &self.version(s.variant)?.scene.images[texture].t;
        Ok((t.w * s.scale, t.h * s.scale))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        Game::open(Path::new(
            &std::env::var_os("MSSB_DISC").expect("set MSSB_DISC to a clean USA disc"),
        ))
        .unwrap()
    }

    #[test]
    #[ignore = "needs MSSB_DISC"]
    fn any_changed_fact_blocks_a_park() {
        let game = game();
        for park in &PARKS {
            let loaded = game.park(park).unwrap();
            for s in park.surfaces {
                let Version { scene, batches } = loaded.version(s.variant).unwrap();
                let blocked = |scene: &Scene, batches: &[Batch]| {
                    check(park, s.variant, scene, batches).unwrap_err().message
                };
                let at = scene.images[s.texture].t.data;
                let mut pixels = Scene {
                    data: scene.data.clone(),
                    images: scene.images.clone(),
                };
                pixels.data[at] ^= 0x11;
                assert!(blocked(&pixels, batches).contains("different picture"));

                let used = |b: &Batch| b.layers.iter().any(|l| l.texture == s.texture);
                let mut fewer = batches.clone();
                fewer.retain(|b| !used(b));
                blocked(scene, &fewer);
                let mut blend = batches.clone();
                blend
                    .iter_mut()
                    .filter(|b| used(b))
                    .for_each(|b| b.blend = 0x121);
                assert!(blocked(scene, &blend).contains("drawing method"));
                if s.facing != Facing::Both {
                    let mut turned = batches.clone();
                    turned.iter_mut().filter(|b| used(b)).for_each(|b| {
                        let k = b
                            .layers
                            .iter()
                            .position(|l| l.texture == s.texture)
                            .unwrap();
                        b.uv[k].iter_mut().for_each(|t| t[0] = 1.0 - t[0]);
                    });
                    assert!(blocked(scene, &turned).contains("direction"));
                }
            }
        }
    }

    /// The board sizes keep imported art in proportion, so they must match the drawn triangles.
    #[test]
    #[ignore = "needs MSSB_DISC"]
    fn board_sizes_match_the_triangles() {
        let game = game();
        for park in &PARKS {
            let l = game.park(park).unwrap();
            for s in park.surfaces {
                let mut parts = Vec::new();
                for (b, layer) in l
                    .version(s.variant)
                    .unwrap()
                    .batches
                    .iter()
                    .flat_map(|b| (0..b.layers.len()).map(move |i| (b, i)))
                    .filter(|(b, i)| b.layers[*i].texture == s.texture)
                {
                    for (p, t) in b
                        .position
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .zip(b.uv[layer].as_chunks::<3>().0)
                    {
                        let e = |i: usize| [0, 1, 2].map(|k| p[i][k] - p[0][k]);
                        let ((a, c), (d, f)) = (
                            (t[1][0] - t[0][0], t[1][1] - t[0][1]),
                            (t[2][0] - t[0][0], t[2][1] - t[0][1]),
                        );
                        let area = a * f - c * d;
                        if area.abs() > 1e-5 {
                            let length = |x: f32, y: f32| {
                                (0..3)
                                    .map(|k| ((x * e(1)[k] + y * e(2)[k]) / area).powi(2))
                                    .sum::<f32>()
                                    .sqrt()
                            };
                            parts.push((area.abs(), [length(f, -c), length(-d, a)]));
                        }
                    }
                }
                let total: f32 = parts.iter().map(|p| p.0).sum();
                for side in 0..2 {
                    parts.sort_by(|x, y| x.1[side].total_cmp(&y.1[side]));
                    let mut sum = 0.0;
                    let middle = parts
                        .iter()
                        .find(|p| {
                            sum += p.0;
                            sum >= total / 2.0
                        })
                        .unwrap()
                        .1[side];
                    assert!(
                        (middle / s.size[side] - 1.0).abs() < 0.01,
                        "{} {middle} {:?}",
                        s.id,
                        s.size
                    );
                }
            }
        }
    }
}
