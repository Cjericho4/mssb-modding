use super::{Reader, geometry_descriptors};
use crate::{Error, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
struct Vertex {
    at: usize,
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

pub(crate) fn fit_dk(data: &mut [u8]) -> Result<bool> {
    // The two GYQE01 body layouts use 14 fractional bits and 16-bit TEX0 indices.
    let far = match format!("{:x}", md5::compute(&*data)).as_str() {
        "f40ef0523a79c79f8acb60cf6913d72e" => false,
        "8ff8420f23f3bdc7fbec0b0ae512d58c" => true,
        _ => {
            return Err(Error::new(
                "DK jerseys require the original USA DK model.".into(),
            ));
        }
    };
    let r = Reader(data);
    let geo = r.us(8)?;
    let layout = geo + r.us(geo + r.us(geo + 16)? + 8)?;
    let tex = layout + r.us(layout + 8)?;
    let array = layout + r.us(tex)?;
    let count = r.u16(tex + 4)? as usize;
    r.check(array, count * 4)?;
    let groups = geometry_descriptors(data, None)?
        .into_iter()
        .find(|d| d.0 == 1)
        .ok_or_else(|| Error::new("Missing DK torso.".into()))?
        .1;
    let mut vertices = Vec::new();
    for group in groups {
        for ((index, at), (position, uv)) in group
            .uv_refs
            .into_iter()
            .zip(group.positions.into_iter().zip(group.uvs))
        {
            if r.u16(at)? as usize != index {
                return Err(Error::new("Unexpected DK texture coordinate index.".into()));
            }
            vertices.push((
                index,
                Vertex {
                    at,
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
        if let Some(coord) = coordinate(vertex, &points, far) {
            changes.insert(vertex.at, coord);
        } else {
            keep.insert(index);
        }
    }
    let coords: BTreeSet<_> = changes.values().copied().collect();
    if coords.len() + keep.len() > count {
        return Err(Error::new(
            "DK jersey exceeds the texture coordinate table.".into(),
        ));
    }
    let remap: BTreeMap<_, _> = coords
        .into_iter()
        .zip((0..count).filter(|i| !keep.contains(i)))
        .collect();
    for (&[u, v], &index) in &remap {
        let offset = array + index * 4;
        data[offset..offset + 2].copy_from_slice(&u.to_be_bytes());
        data[offset + 2..offset + 4].copy_from_slice(&v.to_be_bytes());
    }
    for (at, coord) in changes {
        data[at..at + 2].copy_from_slice(&(remap[&coord] as u16).to_be_bytes());
    }
    Ok(far)
}
