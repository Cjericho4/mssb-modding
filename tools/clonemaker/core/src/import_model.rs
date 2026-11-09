//! Import edited glTF meshes on a retail character's own skeleton.
//! Runtime limits and converter ordering follow `tools/datamap/import_model.py`.
use crate::binary::{Descriptor as FileDesc, Dol};
use crate::binary::{patch_fst_size, rel_header, u32_at};
use crate::constants::{ADDR_MASTER, ADDR_SUBFILES};
use crate::disc::Disc;
use crate::gltf::mesh::{self, Corner, Primitive};
use crate::{Error, Result, align, gpc};
use gpc::{Acc, Array, Command, Descriptor, Model, Sk1, Sk2, Skin, State};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

/// Per-actor workspace allocated by fn_80023B04.
pub const ACTOR_MEM_BLOCK_SIZE: usize = 0x86a0;
/// Fixed fielder body buffer (fn_80018270 selector 2).
pub const LO_BODY_LIMIT: usize = 0x12c40;
/// Largest hi body that leaves a 512 KiB arena reserve in an exhibition match (measured).
pub const HI_BODY_HEAP_LIMIT: usize = 300_000;
// Worst-case first-vertex offset < 32; aligned 12-byte vertices must fit locked cache.
const SK1_MAX: usize = 680; // 0x2000 bytes
const SK2_MAX: usize = 338; // 0x1000 bytes
const ACC_MAX: usize = 341; // source <= 0x1000, indices <= 0x800 bytes
fn bad(s: impl Into<String>) -> Error {
    Error::new(s.into())
}
/// A routed triangle in GX winding and actor or rigid-bone space.
#[derive(Clone, Debug)]
pub struct Triangle {
    /// Texture archive index, or the template default.
    pub texture: Option<usize>,
    /// Corners of the primitive or triangle.
    pub corners: [Corner; 3],
    /// Source mesh and primitive, keeping retail display lists separate.
    pub draw: Option<(usize, usize)>,
}
/// Triangles routed against the hi layout, reusable with hi and lo templates.
#[derive(Clone, Debug, Default)]
pub struct Neutral {
    /// Skinned triangles in actor space.
    pub skin: Vec<Triangle>,
    /// Rigid triangles keyed by the game bone ID that draws them.
    pub rigid: BTreeMap<usize, Vec<Triangle>>,
    /// Original glTF primitives by hi descriptor, for preserving morph topology.
    pub exact: BTreeMap<usize, Vec<Primitive>>,
    /// Corresponding original corners transformed into rigid-bone space.
    pub exact_space: BTreeMap<usize, Vec<Vec<Corner>>>,
}
fn turn(c: &Corner) -> Corner {
    let mut c = c.clone();
    c.pos = [c.pos[0], -c.pos[1], -c.pos[2]];
    c.nrm = c.nrm.map(|n| [n[0], -n[1], -n[2]]);
    c
}
fn placed(c: &Corner, m: &mesh::Matrix) -> Result<Corner> {
    let mut c = c.clone();
    c.pos = mesh::point(m, &c.pos);
    c.nrm = c.nrm.map(|n| mesh::normal(m, &n)).transpose()?;
    Ok(c)
}
/// Read, check and route glTF triangles against a retail hi body.
pub fn neutral_mesh(doc: &Value, blob: &[u8], hi_bytes: &[u8]) -> Result<Neutral> {
    let hi = gpc::decode(hi_bytes)?;
    let meshes = mesh::read_meshes(
        doc,
        blob,
        hi.textures
            .as_ref()
            .ok_or_else(|| bad("not a body"))?
            .textures
            .len(),
    )?;
    let places = mesh::rigid_places(hi_bytes)?;
    let mut counts = BTreeMap::new();
    for b in &hi.layout.bones {
        *counts.entry(b.id).or_insert(0) += 1;
    }
    let mut owners = BTreeMap::new();
    for b in &hi.layout.bones {
        if b.geometry != 65535 {
            owners.entry(b.geometry).or_insert(b.id);
        }
    }
    let rigid_bones: BTreeSet<_> = owners.values().copied().collect();
    let mut out = Neutral::default();
    for (mesh_index, m) in meshes.into_iter().enumerate() {
        for p in &m.primitives {
            for c in &p.corners {
                for &(b, _) in &c.influences {
                    if counts.get(&b).is_some_and(|n| *n > 1) {
                        return Err(bad(format!(
                            "mesh {} is weighted to bone_{b}, an id several bones of this skeleton share: not supported yet",
                            m.name
                        )));
                    }
                }
            }
        }
        let target = mesh::geo_id(&m.name);
        if let Some(d) = target {
            if d != hi.layout.skin_file_id && !owners.contains_key(&d) {
                return Err(bad(format!(
                    "mesh {} names descriptor {d}, which the body does not draw",
                    m.name
                )));
            }
            if d != hi.layout.skin_file_id {
                out.exact.insert(d, m.primitives.clone());
            }
        }
        for (prim_index, p) in m.primitives.into_iter().enumerate() {
            for tri in p.triangles {
                let cs = tri.map(|i| p.corners[i].clone());
                let bone = if let Some(d) = target {
                    if d == hi.layout.skin_file_id {
                        None
                    } else {
                        Some(owners[&d])
                    }
                } else if cs.iter().all(|c| c.influences.len() == 1)
                    && cs
                        .iter()
                        .all(|c| c.influences[0].0 == cs[0].influences[0].0)
                    && rigid_bones.contains(&cs[0].influences[0].0)
                {
                    Some(cs[0].influences[0].0)
                } else {
                    None
                };
                let mut corners = if let Some(b) = bone {
                    let (inv, _) = &places[&b];
                    [
                        placed(&cs[0], inv)?,
                        placed(&cs[1], inv)?,
                        placed(&cs[2], inv)?,
                    ]
                } else {
                    cs.each_ref().map(turn)
                };
                if bone.is_none() || !places[&bone.unwrap()].1 {
                    corners.swap(1, 2);
                }
                let tri = Triangle {
                    texture: p.texture,
                    corners,
                    draw: Some((mesh_index, prim_index)),
                };
                if let Some(b) = bone {
                    out.rigid.entry(b).or_default().push(tri);
                } else {
                    out.skin.push(tri);
                }
            }
        }
    }
    for (&d, prims) in &out.exact {
        let inv = &places[&owners[&d]].0;
        let cs = prims
            .iter()
            .map(|p| p.corners.iter().map(|c| placed(c, inv)).collect())
            .collect::<Result<_>>()?;
        out.exact_space.insert(d, cs);
    }
    Ok(out)
}
// Python's %.4g in quantization refusal messages.
fn four_significant(x: f64) -> String {
    if !x.is_finite() {
        return x.to_string();
    }
    let scientific = format!("{x:.3e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    let strip = |s: String| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            s
        }
    };
    if !(-4..4).contains(&exponent) {
        format!("{}e{exponent:+03}", strip(mantissa.to_owned()))
    } else {
        strip(format!(
            "{x:.precision$}",
            precision = (3 - exponent).max(0) as usize
        ))
    }
}
fn quantize(values: &[f64], shift: u8, what: &str) -> Result<Vec<i32>> {
    values
        .iter()
        .map(|x| {
            let q = (x * (1u32 << shift) as f64).round_ties_even();
            if !q.is_finite() || !(-32768.0..=32767.0).contains(&q) {
                return Err(bad(format!(
                    "{what} value {} is out of the s16 range at 2^-{shift}",
                    four_significant(*x)
                )));
            }
            Ok(q as i32)
        })
        .collect()
}
type KnownNormals = BTreeMap<Vec<i32>, Vec<i32>>;
fn normal_key(unit: &[f64]) -> Vec<i32> {
    unit.iter()
        .map(|x| (x * 65536.0).round_ties_even() as i32)
        .collect()
}
fn known_normals<'a>(raws: impl Iterator<Item = &'a [f64]>) -> KnownNormals {
    let mut known = BTreeMap::new();
    for n in raws {
        let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
        if length != 0.0 {
            let unit: Vec<_> = n.iter().map(|x| x / length).collect();
            known
                .entry(normal_key(&unit))
                .or_insert_with(|| n.iter().map(|x| *x as i32).collect());
        }
    }
    known
}
fn quantize_normal(unit: &[f64], shift: u8, known: &KnownNormals) -> Result<Vec<i32>> {
    if let Some(raw) = known.get(&normal_key(unit)) {
        return Ok(raw.clone());
    }
    unit.iter()
        .map(|x| {
            let q = (x * (1u32 << shift) as f64 + 1e-3f64.copysign(*x)).trunc();
            if !(-32768.0..=32767.0).contains(&q) {
                return Err(bad(format!(
                    "normal {unit:?} is out of the s16 range at 2^-{shift}"
                )));
            }
            Ok(q as i32)
        })
        .collect()
}
fn fitting_shift<'a>(values: impl Iterator<Item = &'a [f64]>, preferred: u8) -> Result<u8> {
    let biggest = values.flatten().map(|x| x.abs()).fold(0.0, f64::max);
    for shift in (0..=preferred).rev() {
        if (biggest * (1u32 << shift) as f64).round_ties_even() <= 32767.0 {
            return Ok(shift);
        }
    }
    Err(bad(format!(
        "coordinate {} is too large for the s16 arrays",
        four_significant(biggest)
    )))
}
fn bounds(values: impl Iterator<Item = Vec<f64>>) -> Vec<f64> {
    let mut out = vec![
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    for v in values {
        for i in 0..3 {
            out[2 * i] = out[2 * i].min(v[i]);
            out[2 * i + 1] = out[2 * i + 1].max(v[i]);
        }
    }
    out
}
fn texture_state(s: &State) -> bool {
    s.id == 1 && s.setting >> 16 == 0x1511 && s.setting & 0xe000 == 0
}
fn first_texture(states: &[State]) -> Option<usize> {
    states
        .iter()
        .find(|s| texture_state(s))
        .map(|s| (s.setting & 0x1fff) as usize)
}
fn template_vcd(d: &Descriptor) -> Result<u32> {
    d.states
        .iter()
        .find(|s| s.id == 2)
        .map(|s| s.setting)
        .ok_or_else(|| bad("the template descriptor has no vertex descriptor state"))
}
fn widen(mut vcd: u32, field: usize, count: usize) -> Result<u32> {
    if count > 65536 {
        return Err(bad(format!(
            "an array has {count} entries; GX indices stop at 65536"
        )));
    }
    if count > 255 && (vcd >> (2 * field)) & 3 == 2 {
        vcd |= 3 << (2 * field);
    }
    Ok(vcd)
}
fn build_states(
    template: &[State],
    draws: Vec<(Option<usize>, Vec<Command>)>,
    vcd: u32,
) -> Result<Vec<State>> {
    let mut groups = Vec::new();
    let mut pending = Vec::new();
    for s in template {
        pending.push(s.clone());
        if s.commands.is_some() {
            groups.push(std::mem::take(&mut pending));
        }
    }
    if groups.is_empty() {
        return Err(bad("the template descriptor draws nothing"));
    }
    let first = &groups[0];
    let later = if groups.len() > 1 {
        groups[1].clone()
    } else {
        let mut pattern: Vec<_> = first.iter().filter(|s| s.id == 1).cloned().collect();
        pattern.push(State {
            id: 3,
            pad8: 0,
            pad16: 0,
            setting: 1,
            commands: None,
        });
        pattern
    };
    let mut preludes = BTreeMap::new();
    for group in &groups {
        preludes
            .entry(first_texture(group))
            .or_insert_with(|| list_prelude(group.last().unwrap()));
    }
    let mut states = Vec::new();
    for (i, (texture, commands)) in draws.into_iter().enumerate() {
        let pattern = if i == 0 { first } else { &later };
        for s in pattern {
            let mut s = s.clone();
            s.commands = None;
            if texture_state(&s)
                && let Some(t) = texture
            {
                s.setting = (s.setting & !0x1fff) | t as u32;
            }
            if s.id == 2 {
                s.setting = vcd;
            }
            states.push(s);
        }
        let texture = first_texture(&states[states.len() - pattern.len()..]);
        let mut combined = preludes
            .get(&texture)
            .cloned()
            .unwrap_or_else(|| list_prelude(pattern.last().unwrap()));
        combined.extend(commands);
        states.last_mut().unwrap().commands = Some(combined);
    }
    Ok(states)
}
fn list_prelude(state: &State) -> Vec<Command> {
    state
        .commands
        .iter()
        .flatten()
        .take_while(|c| !matches!(c, Command::Primitive { .. }))
        .filter(|c| !matches!(c, Command::Nop(_)))
        .cloned()
        .collect()
}
fn other_index(field: usize, t: &Descriptor) -> Result<usize> {
    if matches!(field, 3 | 4) {
        if t.colors.as_ref().is_none_or(|c| c.values.is_empty()) {
            return Err(bad("the template draws colours it has no array for"));
        }
    } else {
        let channel = field
            .checked_sub(5)
            .ok_or_else(|| bad("unsupported matrix index attribute"))?;
        if t.texcoords.get(channel).is_none_or(|c| c.values.is_empty()) {
            return Err(bad(format!(
                "the template draws TEX{channel} without an array"
            )));
        }
    }
    Ok(0)
}
type Indexed = [usize; 16];
type SourceDraw = Option<(usize, usize)>;
type IndexedTri = (Option<usize>, [Indexed; 3], SourceDraw);
#[path = "model_primitives.rs"]
mod primitives;
fn display_commands(tris: &[[Indexed; 3]], vcd: u32) -> Vec<Command> {
    let present: Vec<_> = (0..16).filter(|k| (vcd >> (2 * k)) & 3 != 0).collect();
    // Intern only the present fields: equal GX records must join even if unused fields differ.
    let mut ids = BTreeMap::new();
    let mut records = Vec::new();
    let tris: Vec<_> = tris
        .iter()
        .map(|t| {
            t.map(|c| {
                let record: Vec<_> = present.iter().map(|&k| c[k]).collect();
                *ids.entry(record.clone()).or_insert_with(|| {
                    let id = records.len();
                    records.push(record);
                    id
                })
            })
        })
        .collect();
    primitives::gx_primitives(&tris)
        .into_iter()
        .map(|(op, vertices)| Command::Primitive {
            op,
            vertices: vertices.into_iter().map(|i| records[i].clone()).collect(),
        })
        .collect()
}
fn draws(
    keyed: Vec<IndexedTri>,
    default: Option<usize>,
    vcd: u32,
) -> Vec<(Option<usize>, Vec<Command>)> {
    type Group = (Option<usize>, SourceDraw, Vec<[Indexed; 3]>);
    let mut groups: Vec<Group> = Vec::new();
    for (texture, cs, draw) in keyed {
        let texture = texture.or(default);
        if let Some((_, _, tris)) = groups
            .iter_mut()
            .find(|(t, d, _)| *t == texture && *d == draw)
        {
            tris.push(cs);
        } else {
            groups.push((texture, draw, vec![cs]));
        }
    }
    groups
        .into_iter()
        .map(|(t, _, cs)| (t, display_commands(&cs, vcd)))
        .collect()
}
#[derive(Default)]
struct Pool {
    map: BTreeMap<Vec<i32>, usize>,
    values: Vec<Vec<f64>>,
}
impl Pool {
    fn index(&mut self, key: Vec<i32>) -> usize {
        if let Some(&i) = self.map.get(&key) {
            i
        } else {
            let i = self.values.len();
            self.values.push(key.iter().map(|x| *x as f64).collect());
            self.map.insert(key, i);
            i
        }
    }
}
fn uv_shift(t: &Descriptor, tris: &[Triangle]) -> Result<u8> {
    let a = t
        .texcoords
        .first()
        .ok_or_else(|| bad("the template has no TEX0 array"))?;
    fitting_shift(
        tris.iter()
            .flat_map(|t| t.corners.iter().map(|c| c.uv.as_slice())),
        a.quant & 15,
    )
}
fn blank_indices(vcd: u32, t: &Descriptor, supplied: &[usize]) -> Result<Indexed> {
    let mut c = [0; 16];
    for (k, v) in c.iter_mut().enumerate() {
        if (vcd >> (2 * k)) & 3 != 0 && !supplied.contains(&k) {
            *v = other_index(k, t)?;
        }
    }
    Ok(c)
}
/// Build separately indexed rigid geometry in bone space using the template layout.
pub fn build_rigid(
    t: &Descriptor,
    tris: &[Triangle],
    default: Option<usize>,
) -> Result<Descriptor> {
    let mut d = t.clone();
    let p = t
        .positions
        .as_ref()
        .ok_or_else(|| bad("rigid descriptor without positions"))?;
    if p.comps != 3 {
        return Err(bad("rigid template descriptor has interleaved positions"));
    }
    let mut vcd = template_vcd(t)?;
    let has_nrm = (vcd >> 4) & 3 != 0;
    let has_uv = (vcd >> 10) & 3 != 0;
    let n = t.normals.as_ref();
    if has_nrm && n.is_none_or(|n| n.array.comps == 6) {
        return Err(bad("the template draws normals it has no array for"));
    }
    let pshift = fitting_shift(
        tris.iter()
            .flat_map(|t| t.corners.iter().map(|c| c.pos.as_slice())),
        p.quant & 15,
    )?;
    let ushift = if has_uv { uv_shift(t, tris)? } else { 0 };
    let nshift = n.map_or(0, |n| n.array.quant & 15);
    let known = known_normals(
        n.into_iter()
            .flat_map(|n| n.array.values.iter().map(Vec::as_slice)),
    );
    let (mut positions, mut normals, mut uvs) = (Pool::default(), Pool::default(), Pool::default());
    let base = blank_indices(vcd, t, &[1, 2, 5])?;
    let mut keyed = Vec::new();
    for tri in tris {
        let mut cs = [base; 3];
        for (i, c) in tri.corners.iter().enumerate() {
            cs[i][1] = positions.index(quantize(&c.pos, pshift, "position")?);
            if has_nrm {
                cs[i][2] = normals.index(quantize_normal(
                    &c.nrm.unwrap_or([0.0, 0.0, 1.0]),
                    nshift,
                    &known,
                )?);
            }
            if has_uv {
                cs[i][5] = uvs.index(quantize(&c.uv, ushift, "UV")?);
            }
        }
        keyed.push((tri.texture, cs, tri.draw));
    }
    vcd = widen(vcd, 1, positions.values.len())?;
    d.positions = Some(Array {
        quant: (p.quant & 0xf0) | pshift,
        comps: 3,
        values: positions.values,
    });
    if has_nrm {
        vcd = widen(vcd, 2, normals.values.len())?;
        d.normals.as_mut().unwrap().array.values = normals.values;
    }
    if has_uv {
        vcd = widen(vcd, 5, uvs.values.len())?;
        d.texcoords[0].values = uvs.values;
        d.texcoords[0].quant = (t.texcoords[0].quant & 0xf0) | ushift;
    }
    d.states = build_states(&t.states, draws(keyed, default, vcd), vcd)?;
    d.bounds = bounds(
        d.positions
            .as_ref()
            .unwrap()
            .values
            .iter()
            .map(|v| v.iter().map(|x| x / (1u32 << pshift) as f64).collect()),
    );
    Ok(d)
}
/// Keep exact retail byte weights (totals 256, 255 or 257), otherwise use largest remainder.
pub fn weight_bytes(influences: &[(usize, f64)]) -> Result<Vec<(usize, usize)>> {
    for total in [256, 255, 257] {
        let raw: Vec<_> = influences.iter().map(|(_, w)| w * total as f64).collect();
        if raw
            .iter()
            .all(|x| (x - x.round_ties_even()).abs() < 1e-3 && x.round_ties_even() >= 1.0)
            && raw
                .iter()
                .map(|x| x.round_ties_even() as usize)
                .sum::<usize>()
                == total
        {
            return Ok(influences
                .iter()
                .zip(raw)
                .map(|((b, _), x)| (*b, x.round_ties_even() as usize))
                .collect());
        }
    }
    let infl: Vec<_> = influences
        .iter()
        .filter(|(_, w)| w * 256.0 >= 0.5)
        .copied()
        .collect();
    let total = infl.iter().map(|(_, w)| w).sum::<f64>();
    if total <= 0.0 {
        return Err(bad("no weight remains after quantization"));
    }
    let raw: Vec<_> = infl.iter().map(|(_, w)| w / total * 256.0).collect();
    let mut out: Vec<_> = raw.iter().map(|w| w.floor() as usize).collect();
    let mut order: Vec<_> = (0..raw.len()).collect();
    order.sort_by(|&a, &b| (out[a] as f64 - raw[a]).total_cmp(&(out[b] as f64 - raw[b])));
    let remainder = 256 - out.iter().sum::<usize>();
    for &i in order.iter().take(remainder) {
        out[i] += 1;
    }
    Ok(infl
        .into_iter()
        .zip(out)
        .filter(|(_, w)| *w > 0)
        .map(|((b, _), w)| (b, w))
        .collect())
}
fn split_even<T>(items: &[T], cap: usize) -> Vec<&[T]> {
    if items.is_empty() {
        return Vec::new();
    }
    let chunks = items.len().div_ceil(cap);
    let size = items.len() / chunks;
    let extra = items.len() % chunks;
    let mut start = 0;
    (0..chunks)
        .map(|k| {
            let n = size + usize::from(k < extra);
            let out = &items[start..start + n];
            start += n;
            out
        })
        .collect()
}
#[derive(Clone, Debug)]
struct Vertex {
    raw: Vec<i32>,
    weights: Vec<(usize, usize)>,
}
type WeldKey = (Vec<i32>, Vec<(usize, usize)>);
/// Build interleaved skinned geometry and retail-class skin lists on separate cache lines.
pub fn build_skin(
    t: &Descriptor,
    st: &Skin,
    tris: &[Triangle],
    rank: &BTreeMap<usize, usize>,
    default: Option<usize>,
) -> Result<(Descriptor, Skin)> {
    let mut d = t.clone();
    let shift = st.pos_nrm_shift;
    let p = t
        .positions
        .as_ref()
        .ok_or_else(|| bad("missing skin positions"))?;
    if p.comps != 6 || p.quant & 15 != shift {
        return Err(bad("unexpected skin descriptor layout in the template"));
    }
    let nshift = t
        .normals
        .as_ref()
        .ok_or_else(|| bad("missing skin normals"))?
        .array
        .quant
        & 15;
    let mut vcd = template_vcd(t)?;
    let has_uv = (vcd >> 10) & 3 != 0;
    let ushift = if has_uv { uv_shift(t, tris)? } else { 0 };
    let known = known_normals(p.values.iter().map(|v| &v[3..]));
    let weld = (1u32 << nshift) as f64 / 64.0;
    let mut vertices: Vec<Vertex> = Vec::new();
    let mut welds: BTreeMap<WeldKey, Vec<usize>> = BTreeMap::new();
    let mut uvs = Pool::default();
    type SkinTri = (Option<usize>, [(usize, usize); 3], SourceDraw);
    let mut keyed: Vec<SkinTri> = Vec::new();
    for tri in tris {
        let mut out = [(0, 0); 3];
        for (i, c) in tri.corners.iter().enumerate() {
            for &(b, _) in &c.influences {
                if !rank.contains_key(&b) {
                    return Err(bad(format!(
                        "a vertex is weighted to bone {b}, which the body lacks"
                    )));
                }
            }
            let mut weights: Vec<_> = weight_bytes(&c.influences)?
                .iter()
                .map(|(b, w)| (rank[b], *w))
                .collect();
            weights.sort();
            let pos = quantize(&c.pos, shift, "skin position")?;
            let nrm = quantize_normal(&c.nrm.unwrap_or([0.0, 0.0, 1.0]), nshift, &known)?;
            // Exporters round per-corner normals differently; keep the first normal within 1/64.
            let candidates = welds.entry((pos.clone(), weights.clone())).or_default();
            let found = candidates
                .iter()
                .find(|&&v| {
                    vertices[v].raw[3..]
                        .iter()
                        .zip(&nrm)
                        .all(|(a, b)| (a - b).abs() as f64 <= weld)
                })
                .copied();
            let key = if let Some(v) = found {
                v
            } else {
                let v = vertices.len();
                let mut raw = pos;
                raw.extend(nrm);
                vertices.push(Vertex { raw, weights });
                candidates.push(v);
                v
            };
            let uv = uvs.index(if has_uv {
                quantize(&c.uv, ushift, "UV")?
            } else {
                Vec::new()
            });
            out[i] = (key, uv);
        }
        keyed.push((tri.texture, out, tri.draw));
    }
    // Classify in first-seen order; three or more weights use SK2's two largest plus accumulators.
    let mut one: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    let mut two: BTreeMap<[usize; 2], Vec<usize>> = BTreeMap::new();
    for (key, v) in vertices.iter().enumerate() {
        if v.weights.len() == 1 {
            one.entry(v.weights[0].0).or_default().push(key);
        } else {
            let pair = if v.weights.len() == 2 {
                [v.weights[0].0, v.weights[1].0]
            } else {
                let mut top = v.weights.clone();
                top.sort_by_key(|(b, w)| (std::cmp::Reverse(*w), *b));
                let mut pair = [top[0].0, top[1].0];
                pair.sort();
                pair
            };
            two.entry(pair).or_default().push(key);
        }
    }
    // Retail routes groups of one or two vertices to accumulators (SK kernels require >= 2).
    let mut acc_only: Vec<usize> = Vec::new();
    let mut lists1 = Vec::new();
    let mut lists2 = Vec::new();
    for (b, keys) in &one {
        if keys.len() < 3 {
            acc_only.extend(keys.iter().copied());
        } else {
            lists1.extend(
                split_even(keys, SK1_MAX)
                    .into_iter()
                    .map(|chunk| (*b, chunk)),
            );
        }
    }
    for (pair, keys) in &two {
        if keys.len() < 3 {
            acc_only.extend(keys.iter().copied());
        } else {
            lists2.extend(
                split_even(keys, SK2_MAX)
                    .into_iter()
                    .map(|chunk| (*pair, chunk)),
            );
        }
    }
    let mut skin = Skin {
        pos_nrm_shift: shift,
        pad8: st.pad8,
        bzero: [0, 0],
        flush: Vec::new(),
        sk1: Vec::new(),
        sk2: Vec::new(),
        acc: Vec::new(),
    };
    let mut slot = vec![0; vertices.len()];
    let mut cursor = 0;
    // DMA writes entire 32-byte lines. A new list's first vertex may be up to 8 bytes into its line.
    let next_line = |index| align(12 * index, 32).div_ceil(12);
    for &(b, chunk) in &lists1 {
        let first = cursor;
        for (i, &key) in chunk.iter().enumerate() {
            slot[key] = first + i;
        }
        skin.sk1.push(Sk1 {
            bone: b,
            first,
            count: chunk.len(),
            source_extra: 0,
        });
        cursor = next_line(first + chunk.len());
    }
    for &(pair, chunk) in &lists2 {
        let first = cursor;
        for (i, &key) in chunk.iter().enumerate() {
            slot[key] = first + i;
        }
        let weights = chunk
            .iter()
            .map(|&key| {
                let w = &vertices[key].weights;
                [
                    w.iter().find(|(b, _)| *b == pair[0]).unwrap().1 as u8,
                    w.iter().find(|(b, _)| *b == pair[1]).unwrap().1 as u8,
                ]
            })
            .collect();
        skin.sk2.push(Sk2 {
            bones: pair,
            first,
            weights,
            source_extra: 0,
        });
        cursor = next_line(first + chunk.len());
    }
    let mut acc: BTreeMap<usize, Vec<(usize, u8)>> = BTreeMap::new();
    for &(pair, chunk) in &lists2 {
        for &key in chunk {
            for &(b, w) in &vertices[key].weights {
                if !pair.contains(&b) {
                    acc.entry(b).or_default().push((slot[key], w as u8));
                }
            }
        }
    }
    for (i, &key) in acc_only.iter().enumerate() {
        slot[key] = cursor + i;
        for &(b, mut w) in &vertices[key].weights {
            // A whole influence is 256, represented by repeated 255 + 1 accumulator entries.
            while w > 0 {
                let byte = w.min(255);
                acc.entry(b).or_default().push((cursor + i, byte as u8));
                w -= byte;
            }
        }
    }
    let count = cursor + acc_only.len();
    if count > 65535 {
        return Err(bad(format!(
            "the skin has {count} vertices; arrays stop at 65535"
        )));
    }
    let mut acc: Vec<_> = acc.into_iter().collect();
    acc.sort_by_key(|(b, entries)| (entries.iter().map(|(v, _)| *v).min().unwrap(), *b));
    for (b, mut entries) in acc {
        entries.sort_by_key(|(v, _)| *v);
        for chunk in split_even(&entries, ACC_MAX) {
            skin.acc.push(Acc {
                bone: b,
                vertices: chunk.iter().map(|(v, _)| *v).collect(),
                weights: chunk.iter().map(|(_, w)| *w).collect(),
            });
        }
    }
    let mut values = vec![vec![0.0; 6]; count];
    for (key, &index) in slot.iter().enumerate() {
        values[index] = vertices[key].raw.iter().map(|x| *x as f64).collect();
    }
    d.positions.as_mut().unwrap().values = values;
    vcd = widen(widen(vcd, 1, count)?, 2, count)?;
    if has_uv {
        vcd = widen(vcd, 5, uvs.values.len())?;
        d.texcoords[0].values = uvs.values;
        d.texcoords[0].quant = (d.texcoords[0].quant & 0xf0) | ushift;
    }
    let base = blank_indices(vcd, t, &[1, 2, 5])?;
    let keyed = keyed
        .into_iter()
        .map(|(tex, cs, draw)| {
            let cs = cs.map(|(key, uv)| {
                let mut c = base;
                c[1] = slot[key];
                c[2] = slot[key];
                c[5] = uv;
                c
            });
            (tex, cs, draw)
        })
        .collect();
    d.states = build_states(&t.states, draws(keyed, default, vcd), vcd)?;
    let used: BTreeSet<_> = slot.into_iter().collect();
    d.bounds = bounds(used.iter().map(|&i| {
        d.positions.as_ref().unwrap().values[i][..3]
            .iter()
            .map(|x| x / (1u32 << shift) as f64)
            .collect()
    }));
    check_skin_lists(&skin, count)?;
    Ok((d, skin))
}
/// Check locked-cache sizes, kernel minimum counts, destination bounds and line isolation.
pub fn check_skin_lists(s: &Skin, count: usize) -> Result<()> {
    let mut lines = BTreeSet::new();
    for (kind, first, n, cap) in s
        .sk1
        .iter()
        .map(|s| ("SK1", s.first, s.count, 0x2000))
        .chain(
            s.sk2
                .iter()
                .map(|s| ("SK2", s.first, s.weights.len(), 0x1000)),
        )
    {
        let start = 12 * first;
        let offset = start % 32;
        if n < 2 || align(offset + 12 * n, 32) > cap {
            return Err(bad(format!(
                "{kind} list of {n} vertices breaks the runtime limits"
            )));
        }
        for line in start / 32..=(start + 12 * n - 1) / 32 {
            if !lines.insert(line) {
                return Err(bad(format!("two skin lists share cache line {line}")));
            }
        }
    }
    for item in &s.acc {
        if !(1..=ACC_MAX).contains(&item.vertices.len()) {
            return Err(bad(format!(
                "accumulator list of {} vertices",
                item.vertices.len()
            )));
        }
        if item.vertices.iter().any(|v| *v >= count) {
            return Err(bad("accumulator vertex outside the array"));
        }
    }
    Ok(())
}

type Mapped = [BTreeMap<usize, Vec<f64>>; 3];
fn exact_rigid(
    t: &Descriptor,
    prims: &[Primitive],
    space: &[Vec<Corner>],
) -> Result<Option<Mapped>> {
    let mut vcd = 0;
    let mut expected = Vec::new();
    for s in &t.states {
        if s.id == 2 {
            vcd = s.setting;
        }
        let Some(commands) = &s.commands else {
            continue;
        };
        let present: Vec<_> = (0..16).filter(|k| (vcd >> (2 * k)) & 3 != 0).collect();
        let mut records = Vec::new();
        let mut triangles = Vec::new();
        for cmd in commands {
            if let Command::Primitive { op, vertices } = cmd {
                let first = records.len();
                for v in vertices {
                    let rec: BTreeMap<_, _> =
                        present.iter().copied().zip(v.iter().copied()).collect();
                    records.push(rec);
                }
                triangles.extend(mesh::triangles(
                    *op,
                    &(first..records.len()).collect::<Vec<_>>(),
                )?);
            }
        }
        expected.push((records, triangles));
    }
    if prims.len() != expected.len() {
        return Ok(None);
    }
    let mut mapped: [BTreeMap<usize, Vec<Vec<f64>>>; 3] = std::array::from_fn(|_| BTreeMap::new());
    for ((prim, (records, tris)), space) in prims.iter().zip(expected).zip(space) {
        if prim.corners.len() != records.len() || prim.triangles != tris {
            return Ok(None);
        }
        for (rec, c) in records.iter().zip(space) {
            for (i, field, value) in [
                (0, 1, Some(c.pos.to_vec())),
                (1, 2, c.nrm.map(|n| n.to_vec())),
                (2, 5, Some(c.uv.to_vec())),
            ] {
                if let (Some(&index), Some(value)) = (rec.get(&field), value) {
                    mapped[i].entry(index).or_default().push(value);
                }
            }
        }
    }
    Ok(Some(mapped.map(|m| {
        m.into_iter()
            .map(|(i, vs)| {
                let value = (0..vs[0].len())
                    .map(|axis| vs.iter().map(|v| v[axis]).sum::<f64>() / vs.len() as f64)
                    .collect();
                (i, value)
            })
            .collect()
    })))
}
fn exact_descriptor(t: &Descriptor, m: &Mapped) -> Result<Descriptor> {
    let mut d = t.clone();
    let p = d
        .positions
        .as_mut()
        .ok_or_else(|| bad("missing rigid positions"))?;
    let pshift = p.quant & 15;
    for (&i, v) in &m[0] {
        p.values[i] = quantize(v, pshift, "position")?
            .into_iter()
            .map(|x| x as f64)
            .collect();
    }
    if let Some(n) = &mut d.normals
        && n.array.comps != 6
    {
        let shift = n.array.quant & 15;
        let known = known_normals(n.array.values.iter().map(Vec::as_slice));
        for (&i, nrm) in &m[1] {
            let length = nrm.iter().map(|x| x * x).sum::<f64>().sqrt();
            let length = if length == 0.0 { 1.0 } else { length };
            let nrm: Vec<_> = nrm.iter().map(|x| x / length).collect();
            n.array.values[i] = quantize_normal(&nrm, shift, &known)?
                .into_iter()
                .map(|x| x as f64)
                .collect();
        }
    }
    if let Some(a) = d.texcoords.first_mut() {
        let shift = a.quant & 15;
        for (&i, u) in &m[2] {
            a.values[i] = quantize(u, shift, "UV")?
                .into_iter()
                .map(|x| x as f64)
                .collect();
        }
    }
    if d.positions != t.positions {
        d.bounds = bounds(
            d.positions
                .as_ref()
                .unwrap()
                .values
                .iter()
                .map(|v| v.iter().map(|x| x / (1u32 << pshift) as f64).collect()),
        );
    }
    Ok(d)
}
fn shift_morph(
    m: &mut gpc::Morph,
    descriptor: usize,
    old: &Descriptor,
    new: &Descriptor,
) -> Result<()> {
    for group in m.groups.iter_mut().flatten() {
        for target in &mut group.targets {
            if target.descriptor != descriptor || !matches!(target.kind & 127, 1 | 4) {
                continue;
            }
            let (a, b) = if target.kind & 127 == 1 {
                (
                    &old.positions.as_ref().unwrap().values,
                    &new.positions.as_ref().unwrap().values,
                )
            } else {
                (&old.texcoords[0].values, &new.texcoords[0].values)
            };
            let indices: Vec<_> = target
                .runs
                .iter()
                .flat_map(|&[start, len]| start..start + len)
                .collect();
            for shape in &mut target.shapes {
                for (value, &i) in shape.iter_mut().zip(&indices) {
                    for (axis, v) in value.iter_mut().enumerate() {
                        let moved = *v + b[i][axis] - a[i][axis];
                        let limits = match target.size {
                            1 => Some((-128.0, 127.0)),
                            2 => Some((-32768.0, 32767.0)),
                            _ => None,
                        };
                        if limits.is_some_and(|(lo, hi)| moved < lo || moved > hi) {
                            return Err(bad("a morph shape moves out of range"));
                        }
                        *v = moved;
                    }
                }
            }
        }
    }
    Ok(())
}
/// Exact per-actor carve performed by f_InitActorWithLayout.
pub fn workspace_bytes(m: &Model) -> usize {
    let n = m.layout.bones.len();
    let skinned = m.layout.skin_file_id != 65535;
    let lit = skinned && m.geo[m.layout.skin_file_id].normals.is_some();
    fn display(d: &Descriptor) -> usize {
        let mut cost = 0x80
            + 0x20
                * [
                    d.positions.is_some(),
                    d.colors.is_some(),
                    d.normals.is_some(),
                    !d.states.is_empty(),
                ]
                .iter()
                .filter(|x| **x)
                .count();
        if !d.texcoords.is_empty() {
            cost += align(16 * d.texcoords.len(), 32);
        }
        cost
    }
    let mut total = 0xa0
        + align(4 * n, 32)
        + (1 + 2 * usize::from(skinned) + usize::from(skinned && lit)) * align(48 * n, 32)
        + 0x140 * n
        + 0x20 * n;
    if skinned {
        total += display(&m.geo[m.layout.skin_file_id]);
    }
    for b in &m.layout.bones {
        if b.geometry != 65535 && b.geometry < m.geo.len() {
            total += display(&m.geo[b.geometry]);
        }
    }
    total
}
/// One rebuilt body and the runtime validation results.
#[derive(Debug)]
pub struct BuiltBody {
    /// Encoded data bytes.
    pub data: Vec<u8>,
    /// Informational messages in reference order.
    pub notes: Vec<String>,
    /// Runtime workspace bytes consumed by this body.
    pub workspace: usize,
}
/// Rebuild one template body, preserve or drop morphs, and verify codec and runtime workspace.
pub fn build_body(
    template_bytes: &[u8],
    neutral: &Neutral,
    label: &str,
    exported: bool,
) -> Result<BuiltBody> {
    let mut m = gpc::decode(template_bytes)?;
    let rank = mesh::runtime_rank(template_bytes)?;
    let skin_id = m.layout.skin_file_id;
    if skin_id == 65535 || m.skin.is_none() {
        return Err(bad(format!("{label} has no skin: not supported")));
    }
    if neutral.skin.is_empty() {
        return Err(bad(
            "nothing is left for the skinned body: keep at least one triangle weighted to bones that draw no rigid piece",
        ));
    }
    let default = first_texture(&m.geo[skin_id].states);
    let (d, s) = build_skin(
        &m.geo[skin_id],
        m.skin.as_ref().unwrap(),
        &neutral.skin,
        &rank,
        default,
    )?;
    m.geo[skin_id] = d;
    m.skin = Some(s);
    let mut morph_targets = BTreeSet::new();
    if let Some(morph) = &m.morph
        && morph.groups.as_ref().is_some_and(|g| !g.is_empty())
    {
        for g in morph.groups.iter().flatten() {
            for t in &g.targets {
                morph_targets.insert(t.descriptor);
            }
        }
        for a in &morph.arrays {
            morph_targets.insert(a.descriptor);
        }
    }
    let mut keep_morph = m.morph.is_some() && !morph_targets.contains(&skin_id);
    let mut owners: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for b in &m.layout.bones {
        if b.geometry != 65535 {
            owners.entry(b.geometry).or_default().push(b.id);
        }
    }
    let mut followed = Vec::new();
    for (d, bones) in owners {
        let bone = bones[0];
        if m.layout.bones.iter().filter(|b| b.id == bone).count() > 1 {
            return Err(bad(format!(
                "{label}: descriptor {d} is drawn by bone id {bone}, which several bones of this skeleton share: not supported yet"
            )));
        }
        if bones.iter().any(|b| *b != bone) {
            return Err(bad(format!(
                "{label}: descriptor {d} is drawn by bones {bones:?}; not supported"
            )));
        }
        let tris=neutral.rigid.get(&bone).filter(|t|!t.is_empty()).ok_or_else(||bad(format!("{label}: bone {bone} draws a rigid piece but the glTF gives it no triangles (weight some faces 1.0 to bone_{bone})")))?;
        let template = &m.geo[d];
        if morph_targets.contains(&d) {
            let mapped = if exported {
                if let (Some(prims), Some(space)) =
                    (neutral.exact.get(&d), neutral.exact_space.get(&d))
                {
                    exact_rigid(template, prims, space)?
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(mapped) = mapped {
                let new = exact_descriptor(template, &mapped)?;
                shift_morph(m.morph.as_mut().unwrap(), d, template, &new)?;
                m.geo[d] = new;
                followed.push(format!("descriptor {d} (bone {bone}) keeps the export's vertex order: the morph shapes follow it"));
                continue;
            }
            keep_morph = false;
        }
        m.geo[d] = build_rigid(template, tris, default)?;
    }
    let mut notes = Vec::new();
    if m.morph.is_some() && !keep_morph {
        m.morph = None;
        let detail = if morph_targets.contains(&skin_id) {
            " of the skinned body, which the importer lays out itself"
        } else {
            ""
        };
        notes.push(format!(
            "morph block dropped (the face shapes need the export's vertex order{detail})"
        ));
    } else if m.morph.is_some() {
        notes.extend(followed);
    }
    let data = gpc::encode(&m)?;
    let check = gpc::decode(&data)?;
    if gpc::encode(&check)? != data {
        return Err(bad(format!(
            "internal error: {label} does not re-encode identically"
        )));
    }
    let workspace = workspace_bytes(&check);
    if workspace > ACTOR_MEM_BLOCK_SIZE {
        return Err(bad(format!(
            "{label} needs 0x{workspace:X} bytes of actor workspace; the game has 0x{ACTOR_MEM_BLOCK_SIZE:X}"
        )));
    }
    Ok(BuiltBody {
        data,
        notes,
        workspace,
    })
}

/// Policy for the fielder and runner body.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LoMode {
    #[default]
    /// Rebuild lo only when it fits and can use the new mesh.
    Auto,
    /// Retain the retail lo model.
    Keep,
    /// Require lo to use the same neutral mesh as hi.
    Same,
}
impl LoMode {
    /// Parse auto, keep or same (new aliases same).
    pub fn parse(s: &str) -> Result<Self> {
        match s {
            "auto" => Ok(Self::Auto),
            "keep" => Ok(Self::Keep),
            "same" | "new" => Ok(Self::Same),
            _ => Err(bad(
                "--lo must be auto, keep or same (new is an alias for same)",
            )),
        }
    }
}
/// Size and placement of one changed model file.
#[derive(Debug)]
pub struct FileReport {
    /// Logical subfile.N or master.N identifier.
    pub id: String,
    /// Expanded size of the original file.
    pub old_size: usize,
    /// Expanded byte size.
    pub size: usize,
    /// Placement message, present only after writing.
    pub placement: Option<String>,
}
/// Import results in the same order as the Python reference.
#[derive(Debug, Default)]
pub struct Report {
    /// Game charID (0 through 53).
    pub character: usize,
    /// Changed files in write and report order.
    pub files: Vec<FileReport>,
    /// Workspace bytes by hi/lo body, in report order.
    pub workspace: Vec<(String, usize)>,
    /// Informational messages in reference order.
    pub notes: Vec<String>,
    /// Reasons a retail low-detail body was retained.
    pub skipped: Vec<String>,
    /// Retail memory budget warnings.
    pub warnings: Vec<String>,
}
impl Report {
    /// Format the same size, workspace, note, fallback and warning lines as Python.
    pub fn summary(&self) -> String {
        let mut lines = Vec::new();
        for f in &self.files {
            lines.push(format!(
                "{}: {} -> {} bytes{}",
                f.id,
                f.old_size,
                f.size,
                f.placement
                    .as_ref()
                    .map_or(String::new(), |s| format!(", {s}"))
            ));
        }
        for (k, v) in &self.workspace {
            lines.push(format!(
                "{k} actor workspace: 0x{v:X} of 0x{ACTOR_MEM_BLOCK_SIZE:X} bytes"
            ));
        }
        lines.extend(self.notes.clone());
        lines.extend(self.skipped.clone());
        lines.extend(self.warnings.iter().map(|w| format!("warning: {w}")));
        lines.join("\n")
    }
}
/// New model bytes and their report, before any disc writes.
#[derive(Debug)]
pub struct Plan {
    /// Changed files in write and report order.
    pub files: Vec<(String, Vec<u8>)>,
    /// Report for this import plan.
    pub report: Report,
}
fn file_ref(dol: &Dol, id: &str) -> Result<(bool, FileDesc)> {
    let (table, idx) = id
        .split_once('.')
        .ok_or_else(|| bad("invalid model file id"))?;
    let idx = idx
        .parse::<usize>()
        .map_err(|_| bad("invalid model index"))?;
    let master = table == "master";
    if !master && table != "subfile" {
        return Err(bad("expected subfile or master"));
    }
    Ok((
        master,
        dol.desc(if master { ADDR_MASTER } else { ADDR_SUBFILES }, idx)?,
    ))
}
fn load_file(disc: &Disc, dol: &Dol, id: &str) -> Result<Vec<u8>> {
    let (master, desc) = file_ref(dol, id)?;
    disc.load(
        "ZZZZ.dat",
        desc,
        if master {
            dol.desc(ADDR_MASTER, 515)?.0[2]
        } else {
            0
        },
    )
}
/// Resolve hi, lo and ARAM body IDs and explain shared-body refusals.
pub fn body_entries(dol: &Dol, character: usize) -> Result<(String, String, String, Vec<String>)> {
    if character >= 54 {
        return Err(bad("character id out of range"));
    }
    let (body, overlay) = dol.pair(character)?;
    let hi = format!("subfile.{}", character * 19);
    let lo = format!("subfile.{}", character * 19 + 1);
    let master = format!("master.{body}");
    let mut problems = Vec::new();
    if overlay != -1 {
        problems.push(format!(
            "its ARAM body is master.{body} with texture overlay master.{overlay}"
        ));
    }
    let users = (0..54)
        .filter(|&c| c != character)
        .map(|c| Ok((c, dol.pair(c)?.0)))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .filter(|(_, b)| *b == body)
        .map(|(c, _)| c)
        .collect::<Vec<_>>();
    if !users.is_empty() {
        problems.push(format!(
            "master.{body} is also the body of characters {users:?}"
        ));
    }
    for id in [&hi, &lo] {
        let (_, d) = file_ref(dol, id)?;
        let mut others = Vec::new();
        for idx in 0..54 * 19 {
            if dol.desc(ADDR_SUBFILES, idx)?.0[2] == d.0[2] {
                let name = format!("subfile.{idx}");
                if &name != id {
                    others.push(name);
                }
            }
        }
        others.sort();
        if !others.is_empty() {
            problems.push(format!(
                "{id} is the same disc file as {}",
                others.join(", ")
            ));
        }
    }
    Ok((hi, lo, master, problems))
}
/// Build the hi and optional lo models and report without writing the disc.
pub fn plan_import(
    disc: &Disc,
    dol: &Dol,
    doc: &Value,
    blob: &[u8],
    character: usize,
    lo_mode: LoMode,
) -> Result<Plan> {
    let (hi_id, lo_id, master_id, problems) = body_entries(dol, character)?;
    if !problems.is_empty() {
        return Err(bad(format!(
            "character {character} shares its body with others ({}): importing into a colour variant needs the Clone Maker's slot takeover, not supported yet",
            problems.join("; ")
        )));
    }
    let hi = load_file(disc, dol, &hi_id)?;
    if load_file(disc, dol, &master_id)? != hi {
        return Err(bad(format!(
            "{master_id} differs from {hi_id} on the input disc: not supported"
        )));
    }
    let neutral = neutral_mesh(doc, blob, &hi)?;
    let mut report = Report {
        character,
        ..Report::default()
    };
    let built = build_body(&hi, &neutral, &hi_id, true)?;
    report
        .notes
        .extend(built.notes.into_iter().map(|s| format!("hi: {s}")));
    report.workspace.push(("hi".into(), built.workspace));
    let mut files = vec![(hi_id.clone(), built.data.clone()), (master_id, built.data)];
    if lo_mode == LoMode::Keep {
        report
            .skipped
            .push("--lo keep: the retail low-detail body was kept".into());
    } else {
        let lo = load_file(disc, dol, &lo_id)?;
        match build_body(&lo, &neutral, &lo_id, false) {
            Err(e) if lo_mode == LoMode::Auto => report
                .skipped
                .push(format!("the low-detail body was kept: {e}")),
            Err(e) => return Err(e),
            Ok(built) => {
                if built.data.len() > LO_BODY_LIMIT {
                    let message = format!(
                        "the low-detail body would be {} bytes; the fielder buffers hold {LO_BODY_LIMIT} (0x{LO_BODY_LIMIT:X})",
                        built.data.len()
                    );
                    if lo_mode == LoMode::Same {
                        return Err(bad(format!(
                            "{message} (simplify the mesh or use --lo keep)"
                        )));
                    }
                    report
                        .skipped
                        .push(format!("{message}: the retail low-detail body was kept"));
                } else {
                    files.push((lo_id.clone(), built.data));
                    report
                        .notes
                        .extend(built.notes.into_iter().map(|s| format!("lo: {s}")));
                    report.workspace.push(("lo".into(), built.workspace));
                }
            }
        }
    }
    for (id, data) in &files {
        report.files.push(FileReport {
            id: id.clone(),
            old_size: load_file(disc, dol, id)?.len(),
            size: data.len(),
            placement: None,
        });
    }
    for (track, id) in [(0, hi_id), (1, lo_id)] {
        if let Some((_, data)) = files.iter().find(|(f, _)| *f == id) {
            let biggest = (0..54)
                .map(|c| {
                    dol.desc(ADDR_SUBFILES, c * 19 + track)
                        .map(|d| (d.0[1] & 0x0fff_ffff) as usize)
                })
                .collect::<Result<Vec<_>>>()?
                .into_iter()
                .max()
                .unwrap();
            let (size, copies) = (data.len(), [5, 10][track]);
            if size > biggest {
                let advice = if track == 0 {
                    format!(
                        "keep it under {HI_BODY_HEAP_LIMIT} bytes (measured limit with a 512 KiB reserve){}",
                        if size > HI_BODY_HEAP_LIMIT {
                            ": over it, a match may run out of memory and crash"
                        } else {
                            ""
                        }
                    )
                } else {
                    "untested".to_string()
                };
                report.warnings.push(format!(
                    "{id} is {size} bytes, more than the largest retail track-{track} body ({biggest}): every exhibition match needs {} more bytes of memory ({copies} body buffers); {advice}",
                    copies * (size - biggest)
                ));
            }
        }
    }
    Ok(Plan { files, report })
}

/// Collect the body's neighboring archive entries from the retail DOL tables.
fn archive_descs(dol: &Dol, master: bool) -> Result<Vec<FileDesc>> {
    let tables: Vec<_> = if master {
        vec![(ADDR_MASTER, 515)]
    } else {
        vec![
            (0x800e8ad8, 3),
            (0x800e8b08, 62),
            (0x800eefd0, 62),
            (0x800ee910, 5),
            (0x800ef508, 48),
            (0x800efbe8, 21),
            (0x800f1d68, 1),
            (ADDR_SUBFILES, 54 * 19),
            (0x800f5d98, 54 * 6),
            (0x800f71d8, 30),
            (0x800fb5b0, 1),
            (0x80109044, 1),
            (0x801092c8, 3),
        ]
    };
    let mut ds = Vec::new();
    for (table, n) in tables {
        for i in 0..n {
            ds.push(dol.desc(table, i)?);
        }
    }
    Ok(ds)
}
fn packed(data: &[u8], desc: FileDesc) -> Result<(Vec<u8>, u32)> {
    if desc.0[1] & 0x40000000 != 0 {
        Ok((
            crate::clone::compress_checked(data, true, "")?,
            0x40000000 | data.len() as u32,
        ))
    } else {
        let mut bytes = data.to_vec();
        bytes.resize(align(bytes.len(), 4), 0);
        Ok((bytes, data.len() as u32))
    }
}
fn patch_dol_copies(dol: &mut Dol, old: FileDesc, new: FileDesc, master: bool) -> Result<()> {
    let lo = dol.off(ADDR_MASTER, 515 * 16)?;
    let hi = lo + 515 * 16;
    let pat = old.bytes();
    let replacement = new.bytes();
    // Python catalog.copies searches aligned tuples in initialized data sections only.
    for i in 7..18 {
        let start = u32_at(&dol.data, 4 * i)? as usize;
        let size = u32_at(&dol.data, 0x90 + 4 * i)? as usize;
        let end = start + size;
        for p in (align(start, 4)..end.saturating_sub(15)).step_by(4) {
            if (lo..hi).contains(&p) != master {
                continue;
            }
            if dol.data.get(p..p + 16) == Some(pat.as_slice()) {
                dol.data[p..p + 16].copy_from_slice(&replacement);
            }
        }
    }
    Ok(())
}
fn patch_rel_copies(rel: &mut [u8], old: FileDesc, new: FileDesc) -> Result<usize> {
    let header = rel_header(rel)?;
    let (pat, replacement) = (old.bytes(), new.bytes());
    let mut count = 0;
    for (off, size) in header.sections {
        if off == 0 || off & 1 != 0 {
            continue;
        }
        let start = off as usize;
        let end = start + size as usize;
        for p in (align(start, 4)..end.saturating_sub(15)).step_by(4) {
            if rel.get(p..p + 16) == Some(pat.as_slice()) {
                rel[p..p + 16].copy_from_slice(&replacement);
                count += 1;
            }
        }
    }
    Ok(count)
}
/// Copy and replace the planned bodies, verifying each expanded file after writing.
pub fn write_disc(
    input: &Path,
    files: &[(String, Vec<u8>)],
    out: &Path,
    log: &mut dyn FnMut(&str),
) -> Result<Vec<String>> {
    if out.exists() {
        return Err(bad(format!(
            "{} already exists: choose a new folder or ISO name",
            out.display()
        )));
    }
    let source = crate::clone::absolute_path(input)?;
    let destination = crate::clone::absolute_path(out)?;
    if destination == source
        || (source.is_dir()
            && (destination.starts_with(&source) || source.starts_with(&destination)))
    {
        return Err(bad("output must not overlap the original disc"));
    }
    let iso = out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("iso"));
    let temp = if iso {
        Some(
            tempfile::Builder::new()
                .prefix("mssb_model_")
                .tempdir_in(destination.parent().unwrap_or(Path::new(".")))?,
        )
    } else {
        None
    };
    let root = if let Some(t) = &temp {
        t.path().join("disc")
    } else {
        out.to_path_buf()
    };
    log(&format!("copying {} ...", input.display()));
    if input.is_file() {
        crate::disc::extract_iso(input, &root, &mut |_| {}, None)?;
    } else {
        crate::clone::copy_disc(input, &root)?;
    }
    let disc = Disc::folder(&root)?;
    let mut dol = Dol::new(disc.system("main.dol")?)?;
    let original_fst = disc.system("fst.bin")?;
    let start = disc.file_size("ZZZZ.dat")? as usize;
    let mut appendix = crate::clone::Appendix {
        start,
        cursor: start,
        chunks: Vec::new(),
    };
    let mut zz = OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.join("files/ZZZZ.dat"))?;
    let mut rels = (0..3)
        .map(|i| disc.load_rel(&dol, i))
        .collect::<Result<Vec<_>>>()?;
    let mut dirty = [false; 3];
    let mut placements = Vec::new();
    for (id, data) in files {
        let (master, old) = file_ref(&dol, id)?;
        let (payload, sizeword) = packed(data, old)?;
        let old_off = old.0[2] as usize;
        let descs = archive_descs(&dol, master)?;
        let extent = descs
            .iter()
            .filter(|d| d.0[2] == old.0[2])
            .map(|d| {
                (d.0[3] as usize).max(if d.0[1] & 0x40000000 == 0 {
                    (d.0[1] & 0x0fffffff) as usize
                } else {
                    0
                })
            })
            .max()
            .unwrap_or(old.0[3] as usize);
        let next = descs
            .iter()
            .map(|d| d.0[2] as usize)
            .filter(|&p| p > old_off)
            .min();
        let bdesc = dol.desc(ADDR_MASTER, 515)?;
        let end = if master {
            next.unwrap_or(bdesc.0[3] as usize).min(bdesc.0[3] as usize)
        } else {
            align(old_off + extent, 0x800).min(next.unwrap_or(usize::MAX))
        };
        let new_off;
        let placement;
        if old_off + payload.len() <= end {
            new_off = old_off;
            let absolute = if master {
                bdesc.0[2] as usize + old_off
            } else {
                old_off
            };
            zz.seek(SeekFrom::Start(absolute as u64))?;
            zz.write_all(&payload)?;
            let clear = if master {
                extent.min(end - old_off)
            } else {
                extent
            };
            if clear > payload.len() {
                zz.write_all(&vec![0; clear - payload.len()])?;
            }
            placement = if master {
                "in place (ARAM blob)"
            } else {
                "in place"
            }
            .to_owned();
        } else if master {
            zz.flush()?;
            let mut blob = disc.read("ZZZZ.dat", bdesc.0[2] as u64, bdesc.0[3] as usize)?;
            new_off = align(blob.len(), 32);
            blob.resize(new_off, 0);
            blob.extend(&payload);
            blob.resize(align(blob.len(), 32), 0);
            let size = blob.len();
            let boff = crate::clone::place_blob(&mut dol, &mut appendix, bdesc, blob)?;
            let bnew = dol.desc(ADDR_MASTER, 515)?;
            patch_dol_copies(&mut dol, bdesc, bnew, false)?;
            for (i, rel) in rels.iter_mut().enumerate() {
                if patch_rel_copies(rel, bdesc, bnew)? > 0 {
                    dirty[i] = true;
                }
            }
            if dol.blob_alloc_size()? < size as u32 {
                dol.set_blob_alloc_size(size as u32)?;
            }
            placement = format!("ARAM blob grown to 0x{size:X} and moved to ZZZZ.dat 0x{boff:X}");
            if size > 0x800000 {
                log(&format!(
                    "warning: the ARAM blob is now {:.1} MB; ARAM is 16 MB in total",
                    size as f64 / 1048576.0
                ));
            }
        } else {
            new_off = appendix.place(payload.clone(), 0x800);
            placement = "appended to ZZZZ.dat".into();
        }
        let new = FileDesc([old.0[0], sizeword, new_off as u32, payload.len() as u32]);
        patch_dol_copies(&mut dol, old, new, master)?;
        if !master {
            for (i, rel) in rels.iter_mut().enumerate() {
                if patch_rel_copies(rel, old, new)? > 0 {
                    dirty[i] = true;
                }
            }
        }
        placements.push(placement);
    }
    for (off, bytes) in &appendix.chunks {
        zz.seek(SeekFrom::Start(*off as u64))?;
        zz.write_all(bytes)?;
    }
    zz.flush()?;
    // Normally only main.dol references character bodies. Keep exact descriptor copies in RELs too.
    let mut aa = None;
    for (i, rel) in rels.iter().enumerate() {
        if !dirty[i] {
            continue;
        }
        let mut archive = if let Some(bytes) = aa.take() {
            bytes
        } else {
            disc.read("aaaa.dat", 0, disc.file_size("aaaa.dat")? as usize)?
        };
        let old = dol.desc(0x800e8aa8, i)?;
        let payload = crate::clone::compress_checked(rel, true, "")?;
        let next = (0..3)
            .map(|j| dol.desc(0x800e8aa8, j))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .map(|d| d.0[2] as usize)
            .filter(|&p| p > old.0[2] as usize)
            .min()
            .unwrap_or(archive.len());
        let off = if old.0[2] as usize + payload.len() <= next {
            old.0[2] as usize
        } else {
            align(archive.len(), 0x800)
        };
        archive.resize(archive.len().max(off + payload.len()), 0);
        archive[off..off + payload.len()].copy_from_slice(&payload);
        dol.set_desc(
            0x800e8aa8,
            i,
            FileDesc([old.0[0], old.0[1], off as u32, payload.len() as u32]),
        )?;
        let loose = root
            .join("files")
            .join(["menus.rel", "game.rel", "challenge.rel"][i]);
        if loose.exists() {
            fs::write(loose, rel)?;
        }
        aa = Some(archive);
    }
    let mut fst = patch_fst_size(&original_fst, "ZZZZ.dat", zz.metadata()?.len() as u32)?;
    if let Some(aa) = aa {
        fst = patch_fst_size(&fst, "aaaa.dat", aa.len() as u32)?;
        fs::write(root.join("files/aaaa.dat"), aa)?;
    }
    fs::write(root.join("sys/main.dol"), dol.data)?;
    fs::write(root.join("sys/fst.bin"), fst)?;
    drop(zz);
    if iso {
        log(&format!("writing {} ...", out.display()));
        crate::disc::write_replacement_iso(
            &disc,
            out,
            &original_fst,
            if input.is_file() { Some(input) } else { None },
            &mut |_| {},
        )?;
    }
    let check = if iso {
        Disc::iso(out)?
    } else {
        Disc::folder(out)?
    };
    let dol = Dol::new(check.system("main.dol")?)?;
    for (id, data) in files {
        if load_file(&check, &dol, id)? != *data {
            return Err(bad(format!(
                "internal error: {id} does not read back from {}",
                out.display()
            )));
        }
    }
    Ok(placements)
}
/// Plan an import, optionally write a new disc, and return Python-compatible report text.
pub fn import_model(
    disc: &Path,
    gltf: &Path,
    character: usize,
    out: Option<&Path>,
    lo_mode: LoMode,
    log: &mut dyn FnMut(&str),
) -> Result<Report> {
    let (doc, blob) = mesh::load(gltf)?;
    if out.is_some_and(Path::exists) {
        return Err(bad(format!(
            "{} already exists: choose a new folder or ISO name",
            out.unwrap().display()
        )));
    }
    let input = if disc.is_file() {
        Disc::iso(disc)?
    } else {
        Disc::folder(disc)?
    };
    let dol = Dol::new(input.system("main.dol")?)?;
    let mut plan = plan_import(&input, &dol, &doc, &blob, character, lo_mode)?;
    if let Some(out) = out {
        let placements = write_disc(disc, &plan.files, out, log)?;
        for (f, p) in plan.report.files.iter_mut().zip(placements) {
            f.placement = Some(p);
        }
    }
    Ok(plan.report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn template() -> Descriptor {
        Descriptor {
            name: b"synthetic".to_vec(),
            pad8: 0,
            pad16: 0,
            bounds: vec![0.0; 6],
            positions: Some(Array {
                quant: 0x3b,
                comps: 6,
                values: vec![],
            }),
            colors: None,
            texcoords: vec![Array {
                quant: 0x3e,
                comps: 2,
                values: vec![],
            }],
            normals: Some(gpc::Normals {
                array: Array {
                    quant: 0x3b,
                    comps: 6,
                    values: vec![],
                },
                ambient: 0.0,
            }),
            states: vec![
                State {
                    id: 1,
                    pad8: 0,
                    pad16: 0,
                    setting: 0x15110001,
                    commands: None,
                },
                State {
                    id: 2,
                    pad8: 0,
                    pad16: 0,
                    setting: 0xc3c,
                    commands: Some(vec![]),
                },
            ],
            channels_without_texcoords: 0,
            palette_name: None,
            palette_name_state2: false,
        }
    }
    fn skin() -> Skin {
        Skin {
            pos_nrm_shift: 11,
            pad8: 0,
            bzero: [0, 0],
            flush: vec![],
            sk1: vec![],
            sk2: vec![],
            acc: vec![],
        }
    }
    fn corner(x: usize, influences: Vec<(usize, f64)>) -> Corner {
        Corner {
            pos: [x as f64 / 64.0, 0.0, 0.0],
            nrm: Some([0.0, 1.0, 0.0]),
            uv: [0.0, 0.0],
            influences,
        }
    }
    #[test]
    fn weights_and_ties() {
        for infl in [
            vec![(1, 0.5), (2, 0.5)],
            vec![(1, 0.2), (2, 0.3), (3, 0.5)],
            vec![(1, 0.999), (2, 0.001)],
            vec![(4, 1.0)],
        ] {
            assert_eq!(
                weight_bytes(&infl)
                    .unwrap()
                    .iter()
                    .map(|(_, w)| w)
                    .sum::<usize>(),
                256
            );
        }
        assert_eq!(
            weight_bytes(&[(1, 0.999), (2, 0.001)]).unwrap(),
            vec![(1, 256)]
        );
        assert_eq!(
            weight_bytes(&[(1, 1.0 / 3.0), (2, 1.0 / 3.0), (3, 1.0 / 3.0)]).unwrap(),
            vec![(1, 85), (2, 85), (3, 85)]
        );
    }
    #[test]
    fn retail_weight_totals_survive() {
        assert_eq!(
            weight_bytes(&[(1, 128.0 / 257.0), (2, 129.0 / 257.0)]).unwrap(),
            vec![(1, 128), (2, 129)]
        );
        assert_eq!(
            weight_bytes(&[(1, 1.0 / 3.0), (2, 1.0 / 3.0), (3, 1.0 / 3.0)]).unwrap(),
            vec![(1, 85), (2, 85), (3, 85)]
        );
        assert_eq!(
            weight_bytes(&[(1, 0.3), (2, 0.7)]).unwrap(),
            vec![(1, 77), (2, 179)]
        );
    }
    #[test]
    fn template_normals_and_truncation() {
        let raws = [
            vec![300.0, -400.0, 0.0],
            vec![600.0, -800.0, 0.0],
            vec![0.0; 3],
        ];
        let known = known_normals(raws.iter().map(Vec::as_slice));
        assert_eq!(
            quantize_normal(&[0.6, -0.8, 0.0], 11, &known).unwrap(),
            vec![300, -400, 0]
        );
        assert_eq!(
            quantize_normal(&[0.6, -0.8, 0.0], 11, &KnownNormals::new()).unwrap(),
            vec![1228, -1638, 0]
        );
        assert_eq!(
            quantize_normal(&[0.5 - 1e-9, -0.5 + 1e-9, 0.0], 11, &known).unwrap(),
            vec![1024, -1024, 0]
        );
        assert!(quantize_normal(&[16.0, 0.0, 0.0], 11, &known).is_err());
        assert_eq!(
            normal_key(&[0.5 / 65536.0, 1.5 / 65536.0, -1.5 / 65536.0]),
            vec![0, 2, -2]
        );
    }
    #[test]
    fn source_draws_stay_separate() {
        let tri = [[0; 16]; 3];
        let keyed = vec![
            (None, tri, Some((0, 0))),
            (Some(2), tri, Some((0, 1))),
            (Some(2), tri, Some((0, 0))),
            (Some(3), tri, Some((0, 0))),
        ];
        let groups = draws(keyed, Some(2), 0xc3c);
        assert_eq!(groups.len(), 3);
        let Command::Primitive { vertices, .. } = &groups[0].1[0] else {
            panic!()
        };
        assert_eq!(vertices.len(), 6);
    }
    #[test]
    fn texture_preludes_survive_and_fall_back() {
        let mut t = template();
        t.states[1].commands = Some(vec![
            Command::Nop(1),
            Command::Bp(10),
            Command::Cp(3, 20),
            Command::Primitive {
                op: 0x90,
                vertices: vec![],
            },
            Command::Bp(999),
        ]);
        t.states.extend([
            State {
                setting: 0x15110002,
                ..t.states[0].clone()
            },
            State {
                id: 3,
                setting: 1,
                commands: Some(vec![Command::Bp(30)]),
                ..t.states[1].clone()
            },
        ]);
        let states = build_states(
            &t.states,
            vec![(Some(2), vec![]), (Some(1), vec![]), (Some(9), vec![])],
            0xc3c,
        )
        .unwrap();
        let commands: Vec<_> = states.iter().filter_map(|s| s.commands.clone()).collect();
        assert_eq!(
            commands,
            vec![
                vec![Command::Bp(30)],
                vec![Command::Bp(10), Command::Cp(3, 20)],
                vec![Command::Bp(30)]
            ]
        );
    }
    #[test]
    fn split_balances_tail() {
        let input: Vec<_> = (0..681).collect();
        assert_eq!(
            split_even(&input, 680)
                .iter()
                .map(|c| c.len())
                .collect::<Vec<_>>(),
            vec![341, 340]
        );
        assert!(split_even::<usize>(&[], 10).is_empty());
    }
    #[test]
    fn cache_layout_and_retail_classes() {
        let mut pool = Vec::new();
        for i in 0..5 {
            pool.push(corner(i, vec![(10, 1.0)]));
        }
        for i in 0..4 {
            pool.push(corner(10 + i, vec![(10, 0.5), (11, 0.5)]));
        }
        pool.push(corner(20, vec![(10, 0.4), (11, 0.4), (12, 0.2)]));
        for i in 0..2 {
            pool.push(corner(30 + i, vec![(12, 1.0)]));
        }
        let tris: Vec<_> = pool
            .windows(3)
            .map(|cs| Triangle {
                texture: None,
                draw: None,
                corners: cs.to_vec().try_into().unwrap(),
            })
            .collect();
        let rank = BTreeMap::from([(10, 0), (11, 1), (12, 2)]);
        let (d, s) = build_skin(&template(), &skin(), &tris, &rank, Some(1)).unwrap();
        assert_eq!(
            s.sk1,
            vec![Sk1 {
                bone: 0,
                count: 5,
                first: 0,
                source_extra: 0
            }]
        );
        assert_eq!(s.sk2.len(), 1);
        assert_eq!(s.sk2[0].bones, [0, 1]);
        assert_eq!(s.sk2[0].weights.len(), 5);
        assert!(12 * s.sk2[0].first >= align(12 * 5, 32));
        assert!(12 * s.sk2[0].first % 32 < 12);
        let lonely: Vec<_> = s
            .acc
            .iter()
            .filter(|a| a.bone == 2)
            .flat_map(|a| a.weights.clone())
            .collect();
        assert_eq!(lonely.iter().filter(|w| **w == 255).count(), 2);
        let target = gpc::pack_values(&d.positions.unwrap().values, 0x3b).unwrap();
        gpc::skin_cache_ranges(&s, &target).unwrap();
    }
    #[test]
    fn locked_cache_limits_and_collision() {
        let mut s = skin();
        s.sk1.push(Sk1 {
            bone: 0,
            first: 0,
            count: 1,
            source_extra: 0,
        });
        assert!(check_skin_lists(&s, 1000).is_err());
        s.sk1[0].count = 681;
        s.sk1[0].first = 2;
        assert!(check_skin_lists(&s, 1000).is_err());
        s.sk1[0].first = 0;
        s.sk1[0].count = 3;
        s.sk2.push(Sk2 {
            bones: [0, 1],
            first: 2,
            weights: vec![[128, 128]; 3],
            source_extra: 0,
        });
        assert!(
            check_skin_lists(&s, 1000)
                .unwrap_err()
                .message
                .contains("share cache line")
        );
        s.sk2.clear();
        s.acc.push(Acc {
            bone: 0,
            vertices: vec![1000],
            weights: vec![1],
        });
        assert!(check_skin_lists(&s, 1000).is_err());
    }
    #[test]
    fn long_groups_split_under_caps() {
        let pool: Vec<_> = (0..684).map(|i| corner(i, vec![(0, 1.0)])).collect();
        let tris: Vec<_> = pool
            .chunks(3)
            .map(|c| Triangle {
                texture: None,
                draw: None,
                corners: c.to_vec().try_into().unwrap(),
            })
            .collect();
        let (d, s) =
            build_skin(&template(), &skin(), &tris, &BTreeMap::from([(0, 0)]), None).unwrap();
        assert_eq!(
            s.sk1.iter().map(|s| s.count).collect::<Vec<_>>(),
            vec![342, 342]
        );
        check_skin_lists(&s, d.positions.unwrap().values.len()).unwrap();
    }
    #[test]
    fn quantization_fits_and_rounds_even() {
        assert_eq!(
            quantize(&[0.5, 1.5, 2.5, -0.5, -1.5], 0, "test").unwrap(),
            vec![0, 2, 2, 0, -2]
        );
        assert_eq!(fitting_shift([&[20.0][..]].into_iter(), 14).unwrap(), 10);
        assert!(quantize(&[32768.0], 0, "test").is_err());
        assert!(fitting_shift([&[32768.0][..]].into_iter(), 14).is_err());
    }
    #[test]
    fn normal_weld_and_missing_bone() {
        let mut cs = [
            corner(0, vec![(1, 1.0)]),
            corner(0, vec![(1, 1.0)]),
            corner(1, vec![(1, 1.0)]),
        ];
        cs[1].nrm = Some([0.001, 1.0, 0.0]);
        let tris = vec![Triangle {
            texture: None,
            draw: None,
            corners: cs,
        }];
        let (d, s) =
            build_skin(&template(), &skin(), &tris, &BTreeMap::from([(1, 0)]), None).unwrap();
        assert!(s.sk1.is_empty());
        assert_eq!(d.positions.unwrap().values.len(), 2);
        assert!(
            build_skin(&template(), &skin(), &tris, &BTreeMap::new(), None)
                .unwrap_err()
                .message
                .contains("body lacks")
        );
    }
    #[test]
    fn primitive_chunks_and_vcd_width() {
        let tri = [[0; 16]; 3];
        let commands = display_commands(&vec![tri; 21846], 0xc3c);
        assert_eq!(commands.len(), 2);
        if let Command::Primitive { op, vertices } = &commands[0] {
            assert_eq!(*op, 0x90);
            assert_eq!(vertices.len(), 65535);
        } else {
            panic!()
        };
        assert_eq!((widen(2 << 2, 1, 256).unwrap() >> 2) & 3, 3);
        assert!(widen(0, 1, 65537).is_err());
    }
    #[test]
    fn texture_groups_copy_patterns() {
        let t = template();
        let draws = vec![(Some(2), vec![]), (Some(4), vec![])];
        let states = build_states(&t.states, draws, 0xc3c).unwrap();
        assert_eq!(
            states
                .iter()
                .filter(|s| texture_state(s))
                .map(|s| s.setting & 0x1fff)
                .collect::<Vec<_>>(),
            vec![2, 4]
        );
        assert_eq!(states.last().unwrap().id, 3);
        assert!(states.last().unwrap().commands.is_some());
    }
    #[test]
    fn morph_shift_and_overflow() {
        let old = template();
        let mut old = old;
        old.positions.as_mut().unwrap().values = vec![vec![10.0, 20.0, 30.0]];
        let mut new = old.clone();
        new.positions.as_mut().unwrap().values = vec![vec![11.0, 18.0, 33.0]];
        let mut m = gpc::Morph {
            version: 1,
            pad: 0,
            slot: 0,
            arrays: vec![],
            groups: Some(vec![gpc::MorphGroup {
                shapes: 1,
                targets: vec![gpc::MorphTarget {
                    descriptor: 1,
                    kind: 1,
                    comps: 3,
                    size: 1,
                    runs: vec![[0, 1]],
                    shapes: vec![vec![vec![12.0, 22.0, 32.0]]],
                }],
            }]),
            group_count: 0,
        };
        shift_morph(&mut m, 1, &old, &new).unwrap();
        assert_eq!(
            m.groups.as_ref().unwrap()[0].targets[0].shapes[0][0],
            vec![13.0, 20.0, 35.0]
        );
        new.positions.as_mut().unwrap().values[0][0] = 1000.0;
        assert!(shift_morph(&mut m, 1, &old, &new).is_err());
    }
}
