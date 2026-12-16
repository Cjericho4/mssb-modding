//! Low-detail GYQE01 models combine independent garments with unrelated body parts.
use super::*;

#[derive(Clone, Copy, Debug)]
struct Panel {
    source: usize,
    target: usize,
    source_width: usize,
    rect: [usize; 4],
}

const fn panel(source: usize, target: usize, source_width: usize, rect: [usize; 4]) -> Panel {
    Panel {
        source,
        target,
        source_width,
        rect,
    }
}

const TOAD: &[Panel] = &[
    panel(12, 8, 64, [64, 0, 64, 64]),
    panel(13, 8, 8, [0, 96, 16, 32]),
];
const KOOPA: &[Panel] = &[
    panel(7, 7, 96, [0, 0, 32, 64]),
    panel(10, 8, 64, [24, 64, 40, 40]),
    panel(9, 8, 32, [64, 64, 32, 32]),
];
const PARATROOPA: &[Panel] = &[
    panel(7, 8, 96, [0, 0, 32, 64]),
    panel(9, 9, 64, [24, 64, 40, 40]),
    panel(10, 9, 32, [64, 64, 32, 32]),
];

fn panels(body: &Gpc, copy: &Gpc) -> &'static [Panel] {
    if !matches!(
        (body.textures.len(), copy.textures.len()),
        (20, 10) | (21, 11)
    ) {
        return &[];
    }
    // Match the original in-game body followed by track 1. The texture counts alone are ambiguous.
    let mut signature = md5::Context::new();
    signature.consume(&body.data);
    signature.consume(&copy.data);
    match format!("{:x}", signature.finalize()).as_str() {
        "d2d24123ca1cce4c92805a468a3986ec"
        | "c251188534fb2f4b7fc1833741c42003"
        | "6316e92f7e3a6b23376e604592863ab6"
        | "12fe24b101aef701494b37f4db0bf5a6"
        | "63d5a719852230249e13c7f616db8381" => TOAD,
        "7ee94b8fb5d9ea2eb998d4491f42bd56" | "50607c23b4895e5941f97adced463376" => KOOPA,
        "56d8f3d28fe1b32c7e21d31d68044b24" | "66d6badfb6e7a78c0d6a21d16885a0fc" => PARATROOPA,
        _ => &[],
    }
}

// Use integer pixel coverage for the non-integral 64-to-40 shell reduction.
fn resize(src: &[u8], stride: usize, width: usize, height: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 4);
    let area = width * height;
    for y in 0..h {
        let (top, bottom) = (y * height, (y + 1) * height);
        for x in 0..w {
            let (left, right) = (x * width, (x + 1) * width);
            let mut sums = [0usize; 4];
            for sy in top / h..bottom.div_ceil(h) {
                let dy = bottom.min((sy + 1) * h) - top.max(sy * h);
                for sx in left / w..right.div_ceil(w) {
                    let dx = right.min((sx + 1) * w) - left.max(sx * w);
                    let start = (sy * stride + sx) * 4;
                    for (i, sum) in sums.iter_mut().enumerate() {
                        *sum += usize::from(src[start + i]) * dx * dy;
                    }
                }
            }
            out.extend(sums.map(|v| ((v + area / 2) / area) as u8));
        }
    }
    out
}

fn insert(target: &mut Gpc, dest: &Texture, [x, y, w, h]: [usize; 4], pixels: &[u8]) -> Result<()> {
    if dest.fmt != 14
        || [x, y, w, h, dest.w].iter().any(|n| n % 8 != 0)
        || x + w > dest.w
        || y + h > dest.h
    {
        return Err(Error::new("Invalid packed uniform region".into()));
    }
    let tile = Texture {
        w,
        h,
        size: w * h / 2,
        ..dest.clone()
    };
    let (encoded, _) = encode_texture(pixels, &tile)?;
    // Each CMPR tile is 8 by 8 pixels. Keep neighboring compressed bytes intact.
    for (i, row) in encoded.chunks_exact(w * 4).enumerate() {
        let off = dest.data + ((y / 8 + i) * dest.w + x) * 4;
        target.data[off..off + row.len()].copy_from_slice(row);
    }
    Ok(())
}

pub(super) fn paint(
    kit: &Painted,
    body: &Gpc,
    orig: &Gpc,
    target: &mut Gpc,
) -> Result<Vec<(usize, usize)>> {
    let mut painted = vec![];
    for &Panel {
        source,
        target: index,
        source_width,
        rect,
    } in panels(body, orig)
    {
        let Some(pixels) = kit.edited.get(&source) else {
            continue;
        };
        let t = &body.textures[source];
        if source_width > t.w || pixels.len() != t.w * t.h * 4 {
            return Err(Error::new("Invalid source for a packed uniform".into()));
        }
        let [_, _, w, h] = rect;
        let out = resize(pixels, t.w, source_width, t.h, w, h);
        insert(target, &orig.textures[index], rect, &out)?;
        painted.push((index, source));
    }
    Ok(painted)
}

#[cfg(test)]
mod tests {
    use super::super::tests::synthetic_gpc;
    use super::*;

    #[test]
    fn crop_resample_and_enlarge() {
        let pixels: Vec<_> = [0, 60, 120, 240].into_iter().flat_map(|v| [v; 4]).collect();
        assert_eq!(resize(&pixels, 4, 3, 1, 2, 1), [[20; 4], [100; 4]].concat());
        assert_eq!(
            resize(&pixels, 4, 2, 1, 4, 2),
            [[0; 8], [60; 8]].concat().repeat(2)
        );
    }
    #[test]
    fn packed_panels_preserve_all_other_pixels_and_headers() {
        for mapping in [TOAD, KOOPA, PARATROOPA] {
            let original = synthetic_gpc(&[(128, 128, 14)]);
            let t = &original.textures[0];
            let before = decode(&original, t).unwrap();
            let mut target = original.clone();
            let mut expected = before;
            for p in mapping.iter().filter(|p| p.target == mapping[1].target) {
                let [x, y, w, h] = p.rect;
                let color = if p.source == mapping[1].source {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                };
                insert(&mut target, t, p.rect, &color.repeat(w * h)).unwrap();
                for row in y..y + h {
                    let a = 4 * (row * 128 + x);
                    expected[a..a + 4 * w].copy_from_slice(&color.repeat(w));
                }
            }
            assert_eq!(decode(&target, t).unwrap(), expected);
            assert_eq!(target.data[..t.data], original.data[..t.data]);
            assert_eq!(
                target.data[t.data + t.size..],
                original.data[t.data + t.size..]
            );
        }
    }

    #[test]
    fn unknown_archives_do_not_match_by_texture_count() {
        let body = synthetic_gpc(&[(8, 8, 14); 20]);
        let low = synthetic_gpc(&[(8, 8, 14); 10]);
        assert!(panels(&body, &low).is_empty());
    }

    #[test]
    #[ignore = "uses the owner's clean USA disc"]
    fn retail_packed_uniforms() -> Result<()> {
        use crate::{binary::Dol, disc::Disc};
        let d = Disc::iso(std::env::var_os("MSSB_TOURNAMENT_BASE").expect("USA ISO"))?;
        let dol = Dol::new(d.system("main.dol")?)?;
        for id in 0..54 {
            let body = Gpc::new(d.effective_body(&dol, id)?)?;
            let lo = Gpc::new(d.load_subfile(&dol, id * 19 + 1)?)?;
            let mappings = panels(&body, &lo);
            let count = match id {
                13 | 29..=32 => 2,
                12 | 20 | 42 | 43 => 3,
                _ => 0,
            };
            assert_eq!(mappings.len(), count, "slot {id}");
            if count == 0 {
                continue;
            }
            assert!(panels(&body, &body).is_empty());
            let mut kit = Painted {
                folder: PathBuf::new(),
                files: count,
                edited: BTreeMap::new(),
            };
            for panel in mappings {
                let t = &body.textures[panel.source];
                let color = if panel.source % 2 == 0 {
                    [255, 0, 0, 255]
                } else {
                    [0, 255, 0, 255]
                };
                kit.edited.insert(t.index, color.repeat(t.w * t.h));
            }
            let mut result = lo.clone();
            let summary = kit.paint(&body, &lo, &mut result)?;
            assert_eq!(summary.matches("panel from").count(), count);
            result.check()?;
            for t in &lo.textures {
                let mut expected = decode(&lo, t)?;
                for panel in mappings.iter().filter(|p| p.target == t.index) {
                    let [x, y, w, h] = panel.rect;
                    let color = &kit.edited[&panel.source][..4];
                    for row in y..y + h {
                        let a = 4 * (row * t.w + x);
                        expected[a..a + w * 4].copy_from_slice(&color.repeat(w));
                    }
                }
                assert!(
                    decode(&result, t)? == expected,
                    "unexpected pixels on slot {id}, texture {}",
                    t.index
                );
            }
        }
        Ok(())
    }
}
