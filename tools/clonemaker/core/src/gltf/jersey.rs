use super::{Reader, geometry_descriptors};
use crate::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
struct Vertex {
    at: usize,
    width: usize,
    position: [f64; 3],
    uv: [f64; 2],
    texture: usize,
}

fn coordinate(vertex: Vertex, neighbors: &[Vertex], far: bool) -> Option<[i16; 2]> {
    let [x, down, z] = vertex.position.map(|v| (v * 1000.).round() / 1000.);
    let h = -down;
    if vertex.texture == 7 {
        let [a, b] = if h < 1.87 {
            [
                4. + (x.abs() * 10.).round_ties_even() * 5.,
                (60. - 12. * h).clamp(42., 62.),
            ]
        } else {
            [
                4. + (z.abs() * 12.).round_ties_even() * 5.,
                (1. + (x.abs() - 0.53) * 36.).clamp(1., 62.),
            ]
        };
        return Some([
            a.round_ties_even() as i16 * 256,
            b.round_ties_even() as i16 * 256,
        ]);
    }
    let [mut u, v] = vertex.uv.map(|a| (a * 12800.).round() / 100.);
    if vertex.texture != 8 || u >= 63.5 || v >= 64. {
        return None;
    }
    // The distant mesh places arms and legs in the same fur swatch as the torso.
    if x.abs() > 0.84 || far && (h < 1.21 || (v < 48. && h < 1.66) || (h > 2.29 && v > 30.)) {
        return Some(if far && h > 2. && x.abs() < 1.8 {
            [
                8 * 128,
                (22. + (x.abs() - 0.55).max(0.) * 36.)
                    .min(50.)
                    .round_ties_even() as i16
                    * 128,
            ]
        } else {
            [
                (40 + (x.abs() * 5.).round_ties_even() as i16) * 128,
                (41 + (h * 3.).round_ties_even() as i16) * 128,
            ]
        });
    }
    // Split mirrored back coordinates at the spine. A center-front vertex uses
    // its own strip's side of the opening, so a triangle never spans the placket.
    if u < 3. {
        u = 0.;
    } else if u > 61. {
        u = 62.34;
    }
    let side = if x == 0. && u == 0. {
        neighbors
            .iter()
            .filter(|p| {
                p.texture == 8
                    && p.position[0].abs() >= 0.0005
                    && p.at.abs_diff(vertex.at) <= 24
                    && p.uv[0] < 0.25
            })
            .min_by_key(|p| p.at.abs_diff(vertex.at))
            .map_or(1., |p| p.position[0].signum())
    } else if x < 0. {
        -1.
    } else {
        1.
    };
    let col = 32. - side * (1. - u / 62.34) * 30.8;
    let row = (1. + (2.86 - h) * 11.).clamp(0.8, 19.2);
    Some([
        col.round_ties_even() as i16 * 128,
        (row * 2.).round_ties_even() as i16 * 64,
    ])
}

#[derive(Clone, Copy)]
pub(crate) struct Panel {
    pub texture: usize,
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

pub(crate) fn fit(data: &mut Vec<u8>, source: usize) -> Result<(bool, Option<Panel>)> {
    let digest = format!("{:x}", md5::compute(&*data));
    let (near, distant) = match source {
        1 => (
            "6803c89d5bc123687f8cfe657fc02be7",
            "eedae16e3b50c830b2514d234e6ae2f2",
        ),
        2 => (
            "f40ef0523a79c79f8acb60cf6913d72e",
            "8ff8420f23f3bdc7fbec0b0ae512d58c",
        ),
        5 => (
            "7f858048f9593e923507f8a07fd9ddb4",
            "ce2ed255b6243735291ce7cd2a0d1011",
        ),
        15 => (
            "0812b9e79080b8cfadeb5c7d91931185",
            "c9de7ef0885819310476023c69dc21c7",
        ),
        29 => (
            "3a8058d3be716476427017d786066c2c",
            "41675d92bdd6851db4b537f5db2fd84f",
        ),
        37 => (
            "6ea3bad52841d3a72ed73914e7052aa8",
            "de3028a6044f58746bd0f9223e258b83",
        ),
        38 => (
            "1a3aaf2b5424c63de1c884aea77b8a7a",
            "73f62f8cf930a4daa44f866ef29918e3",
        ),
        39 => (
            "0e0b9e2c6d5fceaf07838de377aa182e",
            "9479636828638edce83a1f9aa76afa4f",
        ),

        _ => return Err(Error::new("No jersey pattern for this character.".into())),
    };
    let far = digest == distant;
    if !far && digest != near {
        return Err(Error::new(format!(
            "Jerseys require the original USA model for source {source}."
        )));
    }
    let (descriptor, texture, x, y, width, height) = match source {
        1 => (
            usize::from(!far),
            8,
            0,
            0,
            if far { 64 } else { 128 },
            if far { 32 } else { 64 },
        ),
        2 => (1, 8, 0, 0, 64, 20),
        5 => (usize::from(far), 1, 0, 0, 64, 64),
        15 => (8, 9, 0, 0, 64, 64),
        29 if far => (2, 8, 64, 0, 64, 64),
        29 => (2, 12, 0, 0, 64, 64),
        37 => (3, 11, 0, 0, 64, 64),
        38 => (0, 4, 0, 64, 128, 64),
        39 => (3, 9, 0, 0, 64, 64),
        _ => unreachable!(),
    };
    let panel = Panel {
        texture,
        x,
        y,
        width,
        height,
    };
    let r = Reader(data);
    let geo = r.us(8)?;
    let layout = geo + r.us(geo + r.us(geo + 16)? + descriptor * 8)?;
    let tex = layout + r.us(layout + 8)?;
    let scale = (1u32 << (r.u8(tex + 6)? & 15)) as f64;
    let mut array = layout + r.us(tex)?;
    let count = r.u16(tex + 4)? as usize;

    r.check(array, count * 4)?;
    let groups = geometry_descriptors(data, None)?
        .into_iter()
        .find(|d| d.0 == descriptor)
        .ok_or_else(|| Error::new("Missing jersey torso.".into()))?
        .1;
    let mut vertices = Vec::new();
    for group in groups {
        let mut sides = vec![0.; group.positions.len()];
        for triangle in &group.triangles {
            let sum = triangle.iter().map(|&j| group.positions[j][0]).sum::<f64>();
            for &j in triangle {
                sides[j] += sum;
            }
        }
        for (side, (reference, (mut position, uv))) in sides.into_iter().zip(
            group
                .uv_refs
                .into_iter()
                .zip(group.positions.into_iter().zip(group.uvs)),
        ) {
            if source != 2 && position[0].abs() < 0.001 {
                position[0] = side.signum() * 0.001;
            }
            let super::TexRef {
                index,
                offset: at,
                width,
            } = reference;
            vertices.push((
                index,
                Vertex {
                    at,
                    width,
                    position,
                    uv,
                    texture: group.texture_id.unwrap_or(usize::MAX),
                },
            ));
        }
    }
    let points: Vec<_> = vertices.iter().map(|(_, v)| *v).collect();
    let mut keep = BTreeSet::new();
    let mut changes = BTreeMap::new();
    for (index, vertex) in vertices {
        let coord = if source == 2 {
            coordinate(vertex, &points, far)
        } else {
            project(source, far, texture, scale, vertex)
        };
        if let Some(coord) = coord {
            changes.insert(vertex.at, (coord, vertex.width));
        } else {
            keep.insert(index);
        }
    }
    let coords: BTreeSet<_> = changes.values().map(|v| v.0).collect();
    let required = coords.len() + keep.len();
    if coords.is_empty() || required > usize::from(u16::MAX) {
        return Err(Error::new(format!(
            "Jersey {source} exceeds its coordinate index range ({required})"
        )));
    }
    if required > count {
        // Relocate only TEX0 at the end of geometry. Skin offsets are relative to SKN.
        let end = r.us(12)?;
        let mut storage = vec![0u8; crate::align(required * 4, 32)];
        let old = count * 4;
        storage[..old].copy_from_slice(&data[array..array + old]);
        crate::texture::insert_model_data(data, end, storage)?;
        data[tex..tex + 4].copy_from_slice(&((end - layout) as u32).to_be_bytes());
        data[tex + 4..tex + 6].copy_from_slice(&(required as u16).to_be_bytes());
        array = end;
    }
    let remap: BTreeMap<_, _> = coords
        .into_iter()
        .zip((0..count.max(required)).filter(|i| !keep.contains(i)))
        .collect();
    for (&[u, v], &index) in &remap {
        let offset = array + index * 4;
        data[offset..offset + 2].copy_from_slice(&u.to_be_bytes());
        data[offset + 2..offset + 4].copy_from_slice(&v.to_be_bytes());
    }
    for (at, (coord, width)) in changes {
        if remap[&coord] >= 1usize << (width * 8) {
            return Err(Error::new(format!(
                "Jersey {source} exceeds the GX TEX0 index width"
            )));
        }
        data[at..at + width].copy_from_slice(&(remap[&coord] as u16).to_be_bytes()[2 - width..]);
    }
    Ok((far, (source != 2).then_some(panel)))
}

fn project(
    source: usize,
    far: bool,
    texture: usize,
    scale: f64,
    vertex: Vertex,
) -> Option<[i16; 2]> {
    if vertex.texture != texture {
        return None;
    }
    let [x, down, z] = vertex.position;
    let h = -down;
    let [u, v] = vertex.uv;
    let sign = x.signum();
    let wrap = |a: f64| 0.5 - sign * (1. - a.clamp(0., 1.)) * 0.47;
    let (a, b) = match source {
        1 if u <= 0.501 && v <= 0.25 && h > 0.64 => (wrap(u * 2.), (1.31 - h) / 0.55),
        5 if u < 0.5 && h >= 1.30 => (wrap((u - 0.02) / 0.46), (1.74 - h) / 0.44),
        5 if u < 0.5 => {
            return Some([
                (u * scale).round() as i16,
                ((0.5 + 0.48 * ((1.30 - h) / 0.27).clamp(0., 1.)) * scale).round() as i16,
            ]);
        }
        15 | 29 if !far || source == 15 => (wrap(u), (0.58 - h) / 0.20),
        29 if u >= 0.49 && v <= 0.504 && h > 0.35 => (wrap((u - 0.5) * 2.), (0.58 - h) / 0.20),
        37 => {
            // Keep the upper face white and the tail clear of the numbered back.
            let a = if z < 0.30 { 0.04 } else { 0.5 - x * 0.89 };
            let b = if z > 0.96 { 0.0 } else { (1.24 - h) / 0.60 };
            (a, b)
        }
        38 if h > 0.6 => (wrap((u - 1.57).abs()), (1.67 - h) / 0.98),
        39 => (wrap(u), (1.24 - h) / 0.37),
        _ => return None,
    };
    let (cols, rows) = match source {
        15 | 29 => (16., 10.),
        39 => (12., 7.),
        37 => (32., 20.),
        _ => (48., 32.),
    };
    let a = (a.clamp(0., 1.) * cols).round() / cols;
    let b = (b.clamp(0., 1.) * rows).round() / rows;
    let (a, b) = (0.025 + 0.95 * a, 0.025 + 0.95 * b);
    let uv = match source {
        1 => [a * 0.5, b * 0.25],
        5 => [a * 0.5, b * 0.5],
        29 if far => [0.5 + a * 0.5, b * 0.5],
        38 => [a, 0.5 + b * 0.5],
        _ => [a, b],
    };
    Some(uv.map(|f| (f * scale).round() as i16))
}
