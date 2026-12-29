//! An invented game: 54 box figures that wear the design's picture. For tests and for trying the window without a disc.
use crate::{
    engine::{
        Art, CharacterInfo, Design, ImageUse, LookChoice, Mesh, Painted, Part, Picture, Report,
        Result, Shared, Starter, TouchUp,
    },
    source::Source,
};
use std::{fs, path::Path, sync::Arc};

/// The file name that opens the invented game.
pub const NAME: &str = "invented game";
const SIDE: u32 = 64;

pub struct Invented;

/// Players 21 and 22 share their picture, as many characters of the real game do.
fn twin(id: usize) -> Option<usize> {
    [(20, 21), (21, 20)].iter().find(|p| p.0 == id).map(|p| p.1)
}

fn cloth(id: usize) -> [u8; 3] {
    let h = id as f32 * 0.61803;
    let f = |k: f32| (((h + k) * std::f32::consts::TAU).sin() * 90.0 + 140.0) as u8;
    [f(0.0), f(0.33), f(0.66)]
}

/// The design's color for the shirt (0) or the hem (1).
fn color(d: &Design, i: usize) -> [u8; 3] {
    let own = d.starter.as_ref().and_then(|s| s.colors.get(i).copied());
    own.or(d.cloth).unwrap_or([[16, 92, 70], [248, 184, 28]][i])
}

/// Front on the left half, back on the right half.
fn shirt(id: usize, d: Option<&Design>) -> Vec<u8> {
    let art = d.and_then(|d| {
        let i = d.art.as_ref()?;
        let (w, h) = match i.r#use {
            ImageUse::Template => (SIDE, SIDE / 2),
            _ => (SIDE / 2, SIDE),
        };
        let (pw, ph, px) = i.picture().ok()?;
        let p = image::RgbaImage::from_raw(pw, ph, px)?;
        let p = match i.r#use {
            ImageUse::Template => {
                let (pw, ph) = p.dimensions();
                image::imageops::crop_imm(&p, 0, 0, pw, (ph * 960 / 2048).max(1)).to_image()
            }
            _ => p,
        };
        Some((i.r#use, image::imageops::thumbnail(&p, w.max(1), h.max(1))))
    });
    let base = d.map_or(cloth(id), |d| color(d, 0));
    let mut out = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let mut c = base;
            if d.is_some() && y > SIDE * 7 / 8 {
                c = d.map_or(base, |d| color(d, 1));
            }
            if let Some((usage, p)) = &art {
                let back = x >= SIDE / 2;
                let q = match usage {
                    ImageUse::Template => Some((x, y / 2)),
                    ImageUse::Front | ImageUse::Logo if back => None,
                    _ => Some((x % (SIDE / 2), y)),
                };
                if let Some((px, py)) = q {
                    let q = p.get_pixel(px.min(p.width() - 1), py.min(p.height() - 1)).0;
                    let a = q[3] as u32;
                    c = std::array::from_fn(|i| {
                        ((q[i] as u32 * a + c[i] as u32 * (255 - a)) / 255) as u8
                    });
                }
            }
            out.extend([c[0], c[1], c[2], 255]);
        }
    }
    out
}

fn picture(texture: usize, far: bool, rgba: Vec<u8>) -> Picture {
    let side = ((rgba.len() / 4) as f64).sqrt() as u32;
    Picture {
        texture,
        far,
        name: format!("tex1_{side}x{side}_invented{texture}{}_14.png", far as u8),
        width: side,
        height: side,
        rgba,
    }
}

/// Four corners, the direction it faces, and its part of the picture from left to right.
type Face = ([[usize; 3]; 4], [f32; 3], [f32; 2]);

/// Six faces. Front and back show the two halves of the picture.
fn block(lo: [f32; 3], hi: [f32; 3], texture: Option<usize>, color: [u8; 3]) -> Part {
    let p = |q: [usize; 3]| {
        [
            [lo[0], hi[0]][q[0]],
            [lo[1], hi[1]][q[1]],
            [lo[2], hi[2]][q[2]],
        ]
    };
    let faces: [Face; 6] = [
        (
            [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
            [0., 0., 1.],
            [0.0, 0.5],
        ),
        (
            [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]],
            [0., 0., -1.],
            [0.5, 1.0],
        ),
        (
            [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
            [1., 0., 0.],
            [0.45, 0.5],
        ),
        (
            [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
            [-1., 0., 0.],
            [0.0, 0.05],
        ),
        (
            [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
            [0., 1., 0.],
            [0.0, 0.5],
        ),
        (
            [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
            [0., -1., 0.],
            [0.0, 0.5],
        ),
    ];
    let mut m = Part {
        positions: vec![],
        normals: vec![],
        uvs: vec![],
        texture,
        color,
        wrap: [0, 0],
        see_through: false,
    };
    for (q, n, u) in faces {
        let uv = [[u[0], 1.0], [u[1], 1.0], [u[1], 0.0], [u[0], 0.0]];
        for i in [0, 1, 2, 0, 2, 3] {
            m.positions.extend(p(q[i]));
            m.normals.extend(n);
            m.uvs.extend(uv[i]);
        }
    }
    m
}

impl Source for Invented {
    fn characters(&self) -> Vec<CharacterInfo> {
        (0..54)
            .map(|id| CharacterInfo {
                id,
                name: format!("Player {}", id + 1),
                family: format!("Group {}", id / 6 + 1),
                notes: if id % 5 == 0 {
                    vec!["The left and right side share one picture, so writing on the back reads backwards.".into()]
                } else {
                    vec![]
                },
                looks: if id % 9 == 2 {
                    [("mild", "Mild"), ("bold", "Bold")]
                        .map(|(i, l)| LookChoice { id: i.into(), label: l.into() })
                        .into()
                } else {
                    vec![]
                },
                own_part: (id % 7 == 3).then(|| "cap spots".into()),
            })
            .collect()
    }
    fn model(&self, id: usize, far: bool) -> Result<Mesh> {
        let tall = 1.0 + (id % 5) as f32 * 0.15;
        let (skin, dark) = ([236, 190, 150], [70, 74, 84]);
        let mut m = vec![
            block(
                [-0.45, 0.7, -0.25],
                [0.45, 0.7 + tall, 0.25],
                Some(0),
                [255; 3],
            ),
            block([-0.38, 0.0, -0.2], [-0.06, 0.7, 0.2], None, dark),
            block([0.06, 0.0, -0.2], [0.38, 0.7, 0.2], None, dark),
            block(
                [-0.33, 0.72 + tall, -0.3],
                [0.33, 1.35 + tall, 0.3],
                None,
                skin,
            ),
        ];
        if !far {
            m.push(block(
                [-0.33, 1.25 + tall, 0.3],
                [0.33, 1.33 + tall, 0.6],
                None,
                dark,
            ));
        }
        Ok(m)
    }
    fn stock(&self, id: usize) -> Result<Vec<Picture>> {
        Ok([false, true]
            .map(|far| picture(0, far, shirt(id, None)))
            .into())
    }
    fn paint(&self, id: usize, d: &Design) -> Result<Painted> {
        let own = d.own.get(&id);
        let mut pictures = Vec::new();
        for far in [false, true] {
            let mut rgba = shirt(id, Some(d));
            for t in own
                .into_iter()
                .flat_map(|c| &c.touch_ups)
                .filter(|t| t.far == far)
            {
                if let Ok(over) = image::load_from_memory(&t.png) {
                    let over = image::imageops::thumbnail(&over.to_rgba8(), SIDE, SIDE);
                    for (o, p) in rgba
                        .chunks_mut(4)
                        .zip(over.pixels())
                        .filter(|(_, p)| p.0[3] > 127)
                    {
                        o[..3].copy_from_slice(&p.0[..3]);
                    }
                }
            }
            pictures.push(picture(0, far, rgba));
        }
        Ok(Painted {
            pictures,
            notes: vec![],
        })
    }
    fn thumbnail(&self, id: usize, p: &[Picture], back: bool, size: u32) -> Result<Vec<u8>> {
        let own;
        let pic = match p.iter().find(|p| !p.far) {
            Some(p) => p,
            None => {
                own = picture(0, false, shirt(id, None));
                &own
            }
        };
        let tall = 1.0 + (id % 5) as f32 * 0.15;
        let wide = size * 3 / 4;
        let mut out = vec![0; (wide * size * 4) as usize];
        for y in 0..size {
            for x in 0..wide {
                let h = (1.0 - (y as f32 + 0.5) / size as f32) * 3.2 - 0.1;
                let w = ((x as f32 + 0.5) / wide as f32 - 0.5) * 2.4;
                let c = if w.abs() < 0.45 && (0.7..0.7 + tall).contains(&h) {
                    let u = (w / 0.9 + 0.5) * 0.5 + if back { 0.5 } else { 0.0 };
                    let v = 1.0 - (h - 0.7) / tall;
                    let i = ((v * SIDE as f32) as usize).min(63) * 64
                        + ((u * SIDE as f32) as usize).min(63);
                    [pic.rgba[i * 4], pic.rgba[i * 4 + 1], pic.rgba[i * 4 + 2]]
                } else if (0.06..0.38).contains(&w.abs()) && (0.0..0.7).contains(&h) {
                    [70, 74, 84]
                } else if w.hypot(h - 1.05 - tall) < 0.36 {
                    if back { [70, 74, 84] } else { [236, 190, 150] }
                } else {
                    continue;
                };
                let i = ((y * wide + x) * 4) as usize;
                out[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        Ok(out)
    }
    fn touch_up_files(&self, id: usize, d: &Design) -> Result<Vec<(String, Vec<u8>)>> {
        let p = &self.paint(id, d)?.pictures[0];
        Ok(vec![("shirt.png".into(), png(p)?)])
    }
    fn read_touch_up(&self, _: usize, _: &Design, _: &str, bytes: &[u8]) -> Result<Vec<TouchUp>> {
        // Touch-ups are kept as PNG, whatever they were painted in.
        let bytes = if bytes.starts_with(b"\x89PNG") {
            Art::read("", bytes.into())?;
            bytes.to_vec()
        } else {
            let (w, h, px) = Art::read("", bytes.into())?.picture()?;
            mssb_clone_core::custom_textures::rgba_png(w as usize, h as usize, &px)?
        };
        let bytes = Arc::new(bytes);
        Ok([false, true]
            .map(|far| TouchUp {
                texture: 0,
                far,
                png: bytes.clone(),
                ..Default::default()
            })
            .into())
    }
    fn read_named(&self, d: &Design, name: &str, bytes: &[u8]) -> Result<Vec<(usize, TouchUp)>> {
        // Player 5's picture: tex1_64x64_invented5_14.png
        let id = name
            .strip_prefix("tex1_64x64_invented")
            .and_then(|n| n.strip_suffix("_14.png"))
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|n| (1..=54).contains(n));
        let Some(id) = id else { return Ok(vec![]) };
        let list = self.read_touch_up(id - 1, d, name, bytes)?;
        let both = [Some(id - 1), twin(id - 1)].into_iter().flatten();
        Ok(both
            .flat_map(|id| list.iter().map(move |t| (id, t.clone())))
            .collect())
    }
    fn shared_touch_ups(&self, d: &Design) -> Result<Vec<Shared>> {
        let mut out = vec![];
        for (&id, o) in &d.own {
            for t in &o.touch_ups {
                let other = twin(id).filter(|v| {
                    let has = d.own.get(v).map_or(&[][..], |o| &o.touch_ups);
                    !has.iter().any(|h| h.far == t.far && h.png == t.png)
                });
                if let Some(other) = other {
                    out.push(Shared {
                        id,
                        texture: t.texture,
                        far: t.far,
                        part: "shirt".into(),
                        others: vec![other],
                    });
                }
            }
        }
        Ok(out)
    }
    fn share(&self, id: usize, t: &TouchUp) -> Result<Vec<(usize, TouchUp)>> {
        Ok(twin(id).map(|v| (v, t.clone())).into_iter().collect())
    }
    fn rio_pack_apart(&self, d: &Design, out: &Path) -> Result<Report> {
        let r = self.rio_pack(d, out)?;
        fs::write(out.join("Code for Rio.txt"), "00000000 00000000")?;
        Ok(r)
    }
    fn rio_pack(&self, d: &Design, out: &Path) -> Result<Report> {
        fs::create_dir(out)?;
        fs::write(
            out.join("pack.json"),
            r#"{"name":"Invented","game":"baseball"}"#,
        )?;
        for p in self.paint(0, d)?.pictures {
            fs::write(out.join(&p.name), png(&p)?)?;
        }
        Ok(Report {
            folder: out.into(),
            files: 2,
            characters: 54,
            notes: vec![],
        })
    }
    fn league_pictures(&self, d: &Design, out: &Path, _overlay: bool) -> Result<Report> {
        self.rio_pack(d, out)
    }

    fn read_art(&self, name: &str, bytes: Vec<u8>) -> Result<Art> {
        let mut art = Art::read(name, bytes)?;
        art.r#use = match art.picture()? {
            (2048, 2048, _) => ImageUse::Template,
            _ => ImageUse::Fabric,
        };
        Ok(art)
    }
    fn picture(&self, art: &Art) -> Result<(u32, u32, Vec<u8>)> {
        art.picture()
    }
    fn starters(&self) -> Vec<Starter> {
        ["Plain", "Two tone", "Bright"]
            .map(|name| Starter {
                id: name,
                name,
                colors: vec![("Shirt", [30, 90, 170]), ("Trim", [240, 200, 60])],
            })
            .into()
    }
    fn advice(&self, d: &Design) -> Result<Vec<String>> {
        Ok(d.logo
            .iter()
            .map(|_| "This logo is one-sided.".into())
            .collect())
    }
    fn flat(&self, d: &Design) -> Result<(u32, u32, Vec<u8>)> {
        Ok((SIDE, SIDE, shirt(0, Some(d))))
    }
    fn template(&self, d: Option<&Design>, _psd: bool) -> Result<Vec<u8>> {
        png(&picture(0, false, shirt(0, d)))
    }
}

fn png(p: &Picture) -> Result<Vec<u8>> {
    mssb_clone_core::custom_textures::rgba_png(p.width as usize, p.height as usize, &p.rgba)
}
