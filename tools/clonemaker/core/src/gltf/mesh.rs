//! glTF mesh input for the model importer; uses the exporter's skeleton and matrix routines.
use super::*;
use std::collections::BTreeMap;

/// Row-major affine matrix, using column vectors.
pub type Matrix = [[f64; 4]; 4];
/// One mesh corner at the bind pose, with weights expressed by game bone ID.
#[derive(Clone, Debug, PartialEq)]
pub struct Corner {
    /// Position in the mesh or routed coordinate space.
    pub pos: [f64; 3],
    /// Unit normal, or absent when the input supplies none.
    pub nrm: Option<[f64; 3]>,
    /// First texture coordinate, defaulting to zero.
    pub uv: [f64; 2],
    /// Normalized weights sorted by game bone ID.
    pub influences: Vec<(usize, f64)>,
}
/// A triangle primitive with one optional retail texture binding.
#[derive(Clone, Debug)]
pub struct Primitive {
    /// Texture archive index, or the template default.
    pub texture: Option<usize>,
    /// Corners of the primitive or triangle.
    pub corners: Vec<Corner>,
    /// Counter-clockwise glTF triangle indices into corners.
    pub triangles: Vec<[usize; 3]>,
}
/// A skinned glTF mesh node after bind-pose evaluation.
#[derive(Clone, Debug)]
pub struct Mesh {
    /// Mesh node name used for geo_N routing.
    pub name: String,
    /// Draw primitives in glTF order.
    pub primitives: Vec<Primitive>,
}
fn number(v: &Value) -> Result<usize> {
    v.as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| bad("invalid glTF integer"))
}
fn index(v: &Value, k: &str) -> Result<usize> {
    number(&v[k])
}
fn optional(v: &Value, k: &str, default: usize) -> Result<usize> {
    v.get(k).map(number).unwrap_or(Ok(default))
}
fn list(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or_else(|| bad("expected glTF array"))
}
fn at(v: &Value, i: usize) -> Result<&Value> {
    list(v)?
        .get(i)
        .ok_or_else(|| bad("glTF index outside array"))
}
fn vector(v: Option<&Value>, default: &[f64]) -> Result<Vec<f64>> {
    if let Some(v) = v {
        let out = list(v)?
            .iter()
            .map(|v| {
                v.as_f64()
                    .filter(|x| x.is_finite())
                    .ok_or_else(|| bad("invalid glTF number"))
            })
            .collect::<Result<Vec<_>>>()?;
        if out.len() != default.len() {
            return Err(bad("incorrect glTF vector width"));
        }
        Ok(out)
    } else {
        Ok(default.to_vec())
    }
}
fn uri_path(uri: &str) -> Result<String> {
    let mut bytes = Vec::new();
    let mut it = uri.bytes();
    while let Some(c) = it.next() {
        if c == b'%' {
            let h = it
                .next()
                .and_then(|x| (x as char).to_digit(16))
                .ok_or_else(|| bad("invalid buffer URI"))?;
            let l = it
                .next()
                .and_then(|x| (x as char).to_digit(16))
                .ok_or_else(|| bad("invalid buffer URI"))?;
            bytes.push((h * 16 + l) as u8);
        } else {
            bytes.push(c);
        }
    }
    String::from_utf8(bytes).map_err(|_| bad("invalid buffer URI"))
}
/// Read an embedded or separate-buffer .gltf; GLB input is refused.
pub fn load(path: &Path) -> Result<(Value, Vec<u8>)> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("glb"))
    {
        return Err(bad(format!(
            "{} is a .glb: export from Blender as glTF Separate (.gltf + .bin) or glTF Embedded (.gltf)",
            path.file_name().unwrap_or_default().to_string_lossy()
        )));
    }
    let doc: Value = serde_json::from_slice(&std::fs::read(path)?)
        .map_err(|e| bad(format!("cannot read {} as a .gltf: {e}", path.display())))?;
    let buffers = list(&doc["buffers"])?;
    if buffers.len() != 1 {
        return Err(bad(format!(
            "the glTF must have exactly one buffer (it has {})",
            buffers.len()
        )));
    }
    let uri = buffers[0]["uri"].as_str().ok_or_else(|| {
        bad("the glTF buffer has no uri (a .glb chunk?): export as glTF Separate")
    })?;
    let blob = if uri.starts_with("data:") {
        base64::engine::general_purpose::STANDARD
            .decode(
                uri.split_once(',')
                    .ok_or_else(|| bad("invalid embedded buffer"))?
                    .1,
            )
            .map_err(|e| bad(e.to_string()))?
    } else {
        let p = path.parent().unwrap_or(Path::new(".")).join(uri_path(uri)?);
        if !p.exists() {
            return Err(bad(format!(
                "the glTF's buffer {} is not next to it (glTF Separate writes a .bin beside the .gltf: keep them together)",
                p.file_name().unwrap_or_default().to_string_lossy()
            )));
        }
        std::fs::read(p)?
    };
    Ok((doc, blob))
}
/// Decode strided accessors, including normalized integers and column-major MAT4.
pub fn accessor(doc: &Value, blob: &[u8], i: usize) -> Result<Vec<Vec<f64>>> {
    let a = at(&doc["accessors"], i)?;
    if a.get("sparse").is_some() {
        return Err(bad("sparse glTF accessors are unsupported"));
    }
    let comps = match a["type"].as_str() {
        Some("SCALAR") => 1,
        Some("VEC2") => 2,
        Some("VEC3") => 3,
        Some("VEC4") => 4,
        Some("MAT4") => 16,
        _ => return Err(bad("unsupported glTF accessor type")),
    };
    let kind = index(a, "componentType")?;
    if comps == 16 && kind != 5126 {
        return Err(bad("inverse bind matrices must be floats"));
    }
    let (size, scale) = match kind {
        5120 => (1, Some(127.0)),
        5121 => (1, Some(255.0)),
        5122 => (2, Some(32767.0)),
        5123 => (2, Some(65535.0)),
        5125 | 5126 => (4, None),
        _ => return Err(bad("unsupported glTF component type")),
    };
    let view = at(&doc["bufferViews"], index(a, "bufferView")?)?;
    if optional(view, "buffer", 0)? != 0 {
        return Err(bad("glTF must use buffer 0"));
    }
    let view_start = optional(view, "byteOffset", 0)?;
    let start = view_start + optional(a, "byteOffset", 0)?;
    let stride = optional(view, "byteStride", size * comps)?;
    let stride = if stride == 0 { size * comps } else { stride };
    if stride < size * comps {
        return Err(bad("glTF accessor stride is too small"));
    }
    let n = index(a, "count")?;
    let end = if n == 0 {
        start
    } else {
        start
            .checked_add(
                (n - 1)
                    .checked_mul(stride)
                    .ok_or_else(|| bad("accessor overflow"))?,
            )
            .and_then(|v| v.checked_add(size * comps))
            .ok_or_else(|| bad("accessor overflow"))?
    };
    let view_end = view_start + index(view, "byteLength")?;
    if end > blob.len() || end > view_end {
        return Err(bad("glTF accessor exceeds its buffer view"));
    }
    let mut out = Vec::new();
    for i in 0..n {
        let mut row = Vec::new();
        for c in 0..comps {
            let p = start + i * stride + c * size;
            let mut x = match kind {
                5120 => blob[p] as i8 as f64,
                5121 => blob[p] as f64,
                5122 => i16::from_le_bytes(blob[p..p + 2].try_into().unwrap()) as f64,
                5123 => u16::from_le_bytes(blob[p..p + 2].try_into().unwrap()) as f64,
                5125 => u32::from_le_bytes(blob[p..p + 4].try_into().unwrap()) as f64,
                _ => f32::from_le_bytes(blob[p..p + 4].try_into().unwrap()) as f64,
            };
            if !x.is_finite() {
                return Err(bad("non-finite glTF accessor"));
            }
            if a["normalized"] == true
                && let Some(scale) = scale
            {
                x = (x / scale).max(-1.0);
            }
            row.push(x);
        }
        out.push(row);
    }
    Ok(out)
}
fn column_major(v: &[f64]) -> Matrix {
    std::array::from_fn(|r| std::array::from_fn(|c| v[c * 4 + r]))
}
fn node_local(n: &Value) -> Result<Matrix> {
    if n.get("matrix").is_some() {
        return Ok(column_major(&vector(n.get("matrix"), &[0.0; 16])?));
    }
    let t = vector(n.get("translation"), &[0.0; 3])?;
    let q = vector(n.get("rotation"), &[0.0, 0.0, 0.0, 1.0])?;
    let s = vector(n.get("scale"), &[1.0; 3])?;
    Ok(matmul(
        &matmul(&translation_matrix(&t), &rotation_matrix(&q)),
        &scale_matrix(&s),
    ))
}
fn worlds(doc: &Value) -> Result<Vec<Matrix>> {
    let nodes = list(&doc["nodes"])?;
    let mut parents = vec![None; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if let Some(cs) = n.get("children") {
            for c in list(cs)? {
                let c = number(c)?;
                let p = parents
                    .get_mut(c)
                    .ok_or_else(|| bad("node child outside nodes"))?;
                *p = Some(i);
            }
        }
    }
    fn visit(
        i: usize,
        nodes: &[Value],
        parents: &[Option<usize>],
        state: &mut [u8],
        out: &mut [Matrix],
    ) -> Result<Matrix> {
        if state[i] == 2 {
            return Ok(out[i]);
        }
        if state[i] == 1 {
            return Err(bad("cycle in glTF nodes"));
        }
        state[i] = 1;
        let local = node_local(&nodes[i])?;
        let world = if let Some(p) = parents[i] {
            matmul(&visit(p, nodes, parents, state, out)?, &local)
        } else {
            local
        };
        state[i] = 2;
        out[i] = world;
        Ok(world)
    }
    let mut out = vec![[[0.0; 4]; 4]; nodes.len()];
    let mut state = vec![0; nodes.len()];
    for i in 0..nodes.len() {
        visit(i, nodes, &parents, &mut state, &mut out)?;
    }
    Ok(out)
}
/// Parse an exported bone name, including chained scale leaves and Blender suffixes.
pub fn joint_bone_id(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("bone_")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let tail = rest[digits..]
        .strip_prefix("_scale_axis_inverse")
        .unwrap_or(&rest[digits..]);
    if !tail.is_empty() {
        let suffix = tail.strip_prefix('.')?;
        if suffix.is_empty() || !suffix.bytes().all(|x| x.is_ascii_digit()) {
            return None;
        }
    }
    rest[..digits].parse().ok()
}
/// Parse geo_N with an optional Blender numeric suffix.
pub fn geo_id(name: &str) -> Option<usize> {
    let rest = name.strip_prefix("geo_")?;
    let (n, suffix) = rest
        .split_once('.')
        .map_or((rest, None), |(a, b)| (a, Some(b)));
    if suffix.is_some_and(|s| s.is_empty() || !s.bytes().all(|x| x.is_ascii_digit())) {
        return None;
    }
    if n.is_empty() || !n.bytes().all(|x| x.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}
/// Evaluate skinned mesh corners at the bind pose, ignoring attachment and marker meshes.
pub fn read_meshes(doc: &Value, blob: &[u8], texture_count: usize) -> Result<Vec<Mesh>> {
    let worlds = worlds(doc)?;
    let nodes = list(&doc["nodes"])?;
    let mut meshes = Vec::new();
    for node in nodes {
        let Some(mi) = node.get("mesh") else { continue };
        let name = node["name"].as_str().unwrap_or("");
        let mesh = at(&doc["meshes"], number(mi)?)?;
        if name.starts_with("subitem_")
            || name.starts_with("bone_")
            || mesh["name"] == "bone markers"
        {
            continue;
        }
        let Some(si) = node.get("skin") else {
            return Err(bad(format!(
                "mesh {name} is not bound to the armature (parent it with Armature Deform and weight every vertex)"
            )));
        };
        let skin = at(&doc["skins"], number(si)?)?;
        let joints = list(&skin["joints"])?;
        let ibms = if let Some(i) = skin.get("inverseBindMatrices") {
            accessor(doc, blob, number(i)?)?
                .iter()
                .map(|v| column_major(v))
                .collect::<Vec<_>>()
        } else {
            vec![translation_matrix(&[0.0; 3]); joints.len()]
        };
        if ibms.len() != joints.len() {
            return Err(bad("inverse bind matrix count differs from joint count"));
        }
        let mut ids = Vec::new();
        let mut mats = Vec::new();
        for (j, ibm) in joints.iter().zip(ibms) {
            let j = number(j)?;
            let n = nodes.get(j).ok_or_else(|| bad("joint outside nodes"))?;
            ids.push(
                joint_bone_id(n["name"].as_str().unwrap_or("")).ok_or_else(|| {
                    bad(format!(
                        "mesh {name} is bound to joint {}, which is not a game bone",
                        n["name"]
                    ))
                })?,
            );
            mats.push(matmul(&worlds[j], &ibm));
        }
        let mut primitives = Vec::new();
        for prim in list(&mesh["primitives"])? {
            let mode = optional(prim, "mode", 4)?;
            if mode != 4 {
                return Err(bad(format!(
                    "mesh {name} has a non-triangle primitive (mode {mode})"
                )));
            }
            let attrs = &prim["attributes"];
            let positions = accessor(doc, blob, index(attrs, "POSITION")?)?;
            let read = |k: &str| {
                attrs
                    .get(k)
                    .map(|i| accessor(doc, blob, number(i)?))
                    .transpose()
            };
            let normals = read("NORMAL")?;
            let uvs = read("TEXCOORD_0")?;
            let mut sets = Vec::new();
            let mut k = 0;
            while attrs.get(format!("JOINTS_{k}")).is_some() {
                sets.push((
                    accessor(doc, blob, index(attrs, &format!("JOINTS_{k}"))?)?,
                    accessor(doc, blob, index(attrs, &format!("WEIGHTS_{k}"))?)?,
                ));
                k += 1;
            }
            if sets.is_empty() {
                return Err(bad(format!("mesh {name} has no skin weights")));
            }
            let mut corners = Vec::new();
            for (v, p) in positions.iter().enumerate() {
                if p.len() != 3 {
                    return Err(bad("POSITION must be VEC3"));
                }
                let mut infl: Vec<(usize, f64)> = Vec::new();
                for (js, ws) in &sets {
                    let j = js
                        .get(v)
                        .ok_or_else(|| bad("JOINTS count differs from POSITION"))?;
                    let w = ws
                        .get(v)
                        .ok_or_else(|| bad("WEIGHTS count differs from POSITION"))?;
                    if j.len() != w.len() {
                        return Err(bad("JOINTS/WEIGHTS width differs"));
                    }
                    for (&j, &w) in j.iter().zip(w) {
                        if w > 0.0 {
                            if j < 0.0 || j.fract() != 0.0 || j as usize >= mats.len() {
                                return Err(bad("joint index outside skin"));
                            }
                            let j = j as usize;
                            if let Some((_, weight)) = infl.iter_mut().find(|(i, _)| *i == j) {
                                *weight += w;
                            } else {
                                infl.push((j, w));
                            }
                        }
                    }
                }
                let total = infl.iter().map(|(_, w)| w).sum::<f64>();
                if total <= 0.0 {
                    return Err(bad(format!("mesh {name}: vertex {v} has no weight")));
                }
                let mut mat = [[0.0; 4]; 4];
                for &(j, w) in &infl {
                    for r in 0..4 {
                        for c in 0..4 {
                            mat[r][c] += mats[j][r][c] * w / total;
                        }
                    }
                }
                let pos = transform_point(&mat, &[p[0], p[1], p[2]]);
                let nrm = if let Some(ns) = &normals {
                    let n = ns
                        .get(v)
                        .filter(|n| n.len() == 3)
                        .ok_or_else(|| bad("NORMAL must match POSITION"))?;
                    let n: [f64; 3] =
                        std::array::from_fn(|r| (0..3).map(|c| mat[r][c] * n[c]).sum());
                    let length = n.iter().map(|x| x * x).sum::<f64>().sqrt();
                    Some(if length > 0.0 {
                        n.map(|x| x / length)
                    } else {
                        [0.0, 0.0, 1.0]
                    })
                } else {
                    None
                };
                let mut by_bone = BTreeMap::new();
                for (j, w) in infl {
                    *by_bone.entry(ids[j]).or_insert(0.0) += w / total;
                }
                let uv = if let Some(us) = &uvs {
                    let u = us
                        .get(v)
                        .filter(|u| u.len() == 2)
                        .ok_or_else(|| bad("TEXCOORD_0 must match POSITION"))?;
                    [u[0], u[1]]
                } else {
                    [0.0; 2]
                };
                corners.push(Corner {
                    pos,
                    nrm,
                    uv,
                    influences: by_bone.into_iter().collect(),
                });
            }
            let flat = if let Some(i) = prim.get("indices") {
                accessor(doc, blob, number(i)?)?
                    .iter()
                    .map(|r| {
                        let x = r[0];
                        if r.len() != 1 || x < 0.0 || x.fract() != 0.0 {
                            return Err(bad("invalid triangle index"));
                        }
                        Ok(x as usize)
                    })
                    .collect::<Result<Vec<_>>>()?
            } else {
                (0..positions.len()).collect()
            };
            if !flat.len().is_multiple_of(3) {
                return Err(bad(format!(
                    "mesh {name}: index count is not a multiple of 3"
                )));
            }
            if flat.iter().any(|i| *i >= corners.len()) {
                return Err(bad("triangle index outside POSITION"));
            }
            let texture = if let Some(i) = prim.get("material") {
                let material = at(&doc["materials"], number(i)?)?;
                let name = material["name"].as_str().unwrap_or("");
                let digits = name
                    .strip_prefix("texture_")
                    .unwrap_or("")
                    .bytes()
                    .take_while(u8::is_ascii_digit)
                    .count();
                if digits == 0 {
                    None
                } else {
                    let t = name[8..8 + digits]
                        .parse::<usize>()
                        .map_err(|_| bad("invalid texture number"))?;
                    if t >= texture_count {
                        return Err(bad(format!(
                            "material {name} names texture {t}; the body has {texture_count}"
                        )));
                    }
                    Some(t)
                }
            } else {
                None
            };
            primitives.push(Primitive {
                texture,
                corners,
                triangles: flat.as_chunks::<3>().0.to_vec(),
            });
        }
        meshes.push(Mesh {
            name: name.to_owned(),
            primitives,
        });
    }
    if meshes.is_empty() {
        return Err(bad("the glTF has no mesh bound to the armature"));
    }
    Ok(meshes)
}

pub(crate) fn runtime_rank(body: &[u8]) -> Result<BTreeMap<usize, usize>> {
    let layout = parse_layout(body)?;
    Ok(runtime_bone_order(&layout)?
        .iter()
        .enumerate()
        .map(|(rank, &i)| (layout.bones[i].bone_id as usize, rank))
        .collect())
}
pub(crate) fn rigid_places(body: &[u8]) -> Result<BTreeMap<usize, (Matrix, bool)>> {
    let layout = parse_layout(body)?;
    let (_, _, poses) = skeleton(body, &layout, &HashSet::new())?;
    let worlds = rest_worlds(&layout, &poses)?;
    let mut places = BTreeMap::new();
    for (i, bone) in layout.bones.iter().enumerate() {
        let place = matmul(
            &worlds[&i],
            &scale_matrix(poses[i].fold.as_deref().unwrap_or(&[1.0; 3])),
        );
        let [a, b, c, _] = place[0];
        let [d, e, f, _] = place[1];
        let [g, h, j, _] = place[2];
        let det = a * (e * j - f * h) - b * (d * j - f * g) + c * (d * h - e * g);
        places.insert(bone.bone_id as usize, (inverse_affine(&place)?, det < 0.0));
    }
    Ok(places)
}
pub(crate) fn point(m: &Matrix, p: &[f64; 3]) -> [f64; 3] {
    transform_point(m, p)
}
pub(crate) fn normal(m: &Matrix, n: &[f64; 3]) -> Result<[f64; 3]> {
    transform_normal(m, n)
}
pub(crate) fn triangles(op: u8, indices: &[usize]) -> Result<Vec<[usize; 3]>> {
    gx_triangles(op, indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weighted_bind_pose_and_multiple_weight_sets() {
        let mut blob = Vec::new();
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut add = |bytes: Vec<u8>, shape: &str, kind: u32, count: usize, normalized: bool| {
            let i = accessors.len();
            views.push(json!({"buffer":0,"byteOffset":blob.len(),"byteLength":bytes.len()}));
            blob.extend(bytes);
            accessors.push(json!({"bufferView":i,"componentType":kind,"type":shape,"count":count,"normalized":normalized}));
            i
        };
        let floats = |values: &[f32]| {
            values
                .iter()
                .flat_map(|x| x.to_le_bytes())
                .collect::<Vec<_>>()
        };
        let p = add(floats(&[1.0, 2.0, 3.0]), "VEC3", 5126, 1, false);
        let n = add(floats(&[0.0, 0.0, 2.0]), "VEC3", 5126, 1, false);
        let uv = add(floats(&[0.25, 0.75]), "VEC2", 5126, 1, false);
        let j0 = add(vec![0, 1, 0, 0], "VEC4", 5121, 1, false);
        let w0 = add(vec![64, 64, 0, 0], "VEC4", 5121, 1, true);
        let j1 = add(vec![0, 0, 0, 0], "VEC4", 5121, 1, false);
        let w1 = add(vec![128, 0, 0, 0], "VEC4", 5121, 1, true);
        let mut matrices = vec![
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -8.0, 0.0, 0.0, 1.0,
        ];
        matrices.extend([
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ]);
        let ibm = add(floats(&matrices), "MAT4", 5126, 2, false);
        let indices = add(vec![0; 6], "SCALAR", 5123, 3, false);
        let doc = json!({"nodes":[{"name":"bone_10","translation":[10,0,0]},{"name":"bone_11","translation":[0,20,0]},{"name":"geo_0","mesh":0,"skin":0}],"skins":[{"joints":[0,1],"inverseBindMatrices":ibm}],"meshes":[{"primitives":[{"attributes":{"POSITION":p,"NORMAL":n,"TEXCOORD_0":uv,"JOINTS_0":j0,"WEIGHTS_0":w0,"JOINTS_1":j1,"WEIGHTS_1":w1},"indices":indices,"material":0}]}],"materials":[{"name":"texture_01"}],"accessors":accessors,"bufferViews":views});
        let meshes = read_meshes(&doc, &blob, 2).unwrap();
        let prim = &meshes[0].primitives[0];
        let c = &prim.corners[0];
        for (got, want) in c.pos.iter().zip([2.5, 7.0, 3.0]) {
            assert!((got - want).abs() < 1e-12);
        }
        assert_eq!(c.influences, vec![(10, 0.75), (11, 0.25)]);
        assert_eq!(c.nrm, Some([0.0, 0.0, 1.0]));
        assert_eq!(c.uv, [0.25, 0.75]);
        assert_eq!(prim.texture, Some(1));
        assert_eq!(prim.triangles, vec![[0, 0, 0]]);
        let mut invalid = doc;
        invalid["meshes"][0]["primitives"][0]["mode"] = json!(5);
        assert!(
            read_meshes(&invalid, &blob, 2)
                .unwrap_err()
                .message
                .contains("non-triangle")
        );
    }
    #[test]
    fn names() {
        assert_eq!(joint_bone_id("bone_70_scale_axis_inverse.001"), Some(70));
        assert_eq!(joint_bone_id("bone_70_scale"), None);
        assert_eq!(geo_id("geo_1.002"), Some(1));
        assert_eq!(geo_id("geo_1junk"), None);
    }
    #[test]
    fn normalized_stride() {
        let doc = json!({"accessors":[{"type":"VEC2","componentType":5120,"normalized":true,"bufferView":0,"count":2}],"bufferViews":[{"byteLength":6,"byteStride":4}]});
        assert_eq!(
            accessor(&doc, &[128, 127, 0, 0, 64, 0], 0).unwrap(),
            vec![vec![-1.0, 1.0], vec![64.0 / 127.0, 0.0]]
        );
        assert!(accessor(&doc, &[0; 5], 0).is_err());
    }
    #[test]
    fn node_cycle() {
        assert!(worlds(&json!({"nodes":[{"children":[1]},{"children":[0]}]})).is_err());
    }
}
