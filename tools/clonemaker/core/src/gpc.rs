//! Lossless character body and sub-item codec, matching `tools/datamap/gpc.py`.
use crate::binary::{u16_at, u32_at};
use crate::{Error, Result, align};
use std::collections::{BTreeMap, BTreeSet};

fn bad(s: impl Into<String>) -> Error {
    Error::new(s.into())
}
struct R<'a>(&'a [u8]);
impl R<'_> {
    fn bytes(&self, p: usize, n: usize) -> Result<&[u8]> {
        self.0
            .get(p..p.checked_add(n).ok_or_else(|| bad("offset overflow"))?)
            .ok_or_else(|| bad("truncated model"))
    }
    fn b(&self, p: usize) -> Result<u8> {
        Ok(self.bytes(p, 1)?[0])
    }
    fn h(&self, p: usize) -> Result<usize> {
        Ok(u16_at(self.0, p)? as usize)
    }
    fn w(&self, p: usize) -> Result<usize> {
        Ok(u32_at(self.0, p)? as usize)
    }
    fn f(&self, p: usize) -> Result<f64> {
        let f = f32::from_bits(self.w(p)? as u32);
        if !f.is_finite() {
            return Err(bad("non-finite model value"));
        }
        Ok(f as f64)
    }
    fn name(&self, p: usize) -> Result<Vec<u8>> {
        let tail = self.bytes(
            p,
            self.0
                .len()
                .checked_sub(p)
                .ok_or_else(|| bad("invalid name offset"))?,
        )?;
        Ok(tail[..tail
            .iter()
            .position(|x| *x == 0)
            .ok_or_else(|| bad("unterminated name"))?]
            .to_vec())
    }
    fn values(&self, p: usize, n: usize, c: usize, q: u8) -> Result<Vec<Vec<f64>>> {
        let width = width(q)?;
        self.bytes(p, n * c * width)?;
        (0..n)
            .map(|i| {
                (0..c)
                    .map(|j| {
                        let o = p + (i * c + j) * width;
                        Ok(match q >> 4 {
                            0 => self.b(o)? as f64,
                            1 => self.b(o)? as i8 as f64,
                            2 => self.h(o)? as f64,
                            3 => self.h(o)? as i16 as f64,
                            _ => self.f(o)?,
                        })
                    })
                    .collect()
            })
            .collect()
    }
}
#[derive(Default)]
struct W(Vec<u8>);
impl W {
    fn pos(&self) -> usize {
        self.0.len()
    }
    fn zero(&mut self, n: usize) -> usize {
        let p = self.pos();
        self.0.resize(p + n, 0);
        p
    }
    fn bytes(&mut self, b: &[u8]) -> usize {
        let p = self.pos();
        self.0.extend(b);
        p
    }
    fn a(&mut self, n: usize) -> usize {
        self.zero(align(self.pos(), n) - self.pos());
        self.pos()
    }
    fn b(&mut self, v: usize) {
        self.0.push(v as u8);
    }
    fn h(&mut self, v: usize) {
        self.bytes(&(v as u16).to_be_bytes());
    }
    fn w(&mut self, v: usize) {
        self.bytes(&(v as u32).to_be_bytes());
    }
    fn f(&mut self, v: f64) {
        self.bytes(&(v as f32).to_be_bytes());
    }
    fn ph(&mut self, p: usize, v: usize) {
        self.0[p..p + 2].copy_from_slice(&(v as u16).to_be_bytes());
    }
    fn pw(&mut self, p: usize, v: usize) {
        self.0[p..p + 4].copy_from_slice(&(v as u32).to_be_bytes());
    }
    fn name(&mut self, b: &[u8]) -> usize {
        let p = self.bytes(b);
        self.b(0);
        p
    }
}
fn width(q: u8) -> Result<usize> {
    match q >> 4 {
        0 | 1 => Ok(1),
        2 | 3 => Ok(2),
        4 => Ok(4),
        _ => Err(bad("unsupported quantization")),
    }
}
/// Encode raw attribute rows in the selected big-endian GX component format.
pub fn pack_values(values: &[Vec<f64>], q: u8) -> Result<Vec<u8>> {
    width(q)?;
    let mut w = W::default();
    for row in values {
        for &v in row {
            if !v.is_finite() {
                return Err(bad("non-finite model value"));
            }
            let limits = match q >> 4 {
                0 => Some((0.0, 255.0)),
                1 => Some((-128.0, 127.0)),
                2 => Some((0.0, 65535.0)),
                3 => Some((-32768.0, 32767.0)),
                _ => None,
            };
            if let Some((lo, hi)) = limits {
                if v.fract() != 0.0 || v < lo || v > hi {
                    return Err(bad(
                        "raw attribute component does not fit its quantization format",
                    ));
                }
            } else if !(v as f32).is_finite() {
                return Err(bad("model value exceeds f32 range"));
            }
            match q >> 4 {
                0 | 1 => w.b(v as i64 as usize),
                2 | 3 => w.h(v as i64 as usize),
                _ => w.f(v),
            }
        }
    }
    Ok(w.0)
}

/// Decoded GX FIFO command; list alignment is regenerated on encode.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// An internal run of zero FIFO bytes.
    Nop(usize),
    /// A BP register write.
    Bp(u32),
    /// A CP register and value write.
    Cp(u8, u32),
    /// GX primitive with indices in the descriptor's present-attribute order.
    Primitive {
        /// FIFO primitive opcode, including its VAT selector.
        op: u8,
        /// One row of present attribute indices per corner.
        vertices: Vec<Vec<usize>>,
    },
}
/// Index byte widths of the 16 two-bit VCD fields; direct attributes are refused.
pub fn vertex_widths(vcd: u32) -> Result<Vec<usize>> {
    (0..16)
        .map(|i| match (vcd >> (2 * i)) & 3 {
            0 => Ok(0),
            2 => Ok(1),
            3 => Ok(2),
            _ => Err(bad(format!(
                "direct vertex attributes unsupported (descriptor 0x{vcd:X})"
            ))),
        })
        .collect()
}
/// Decode a bounded GX list, removing its trailing 32-byte alignment padding.
pub fn decode_display_list(
    data: &[u8],
    offset: usize,
    size: usize,
    widths: &[usize],
) -> Result<Vec<Command>> {
    let r = R(data);
    r.bytes(offset, size)?;
    let end = offset + size;
    let mut p = offset;
    let mut out = Vec::new();
    while p < end {
        let op = r.b(p)?;
        p += 1;
        out.push(match op {
            0 => {
                let start = p - 1;
                while p < end && data[p] == 0 {
                    p += 1;
                }
                Command::Nop(p - start)
            }
            0x61 => {
                let v = r.w(p)?;
                p += 4;
                Command::Bp(v as u32)
            }
            8 => {
                let reg = r.b(p)?;
                let v = r.w(p + 1)?;
                p += 5;
                Command::Cp(reg, v as u32)
            }
            _ if matches!(op & 0xf8, 0x80 | 0x90 | 0x98 | 0xa0 | 0xa8 | 0xb0 | 0xb8) => {
                let n = r.h(p)?;
                p += 2;
                if n * widths.iter().sum::<usize>() > end - p {
                    return Err(bad("GX primitive exceeds its display list"));
                }
                let mut vertices = Vec::new();
                for _ in 0..n {
                    let mut v = Vec::new();
                    for &width in widths {
                        if width > 0 {
                            v.push(if width == 1 {
                                r.b(p)? as usize
                            } else {
                                r.h(p)?
                            });
                            p += width;
                        }
                    }
                    vertices.push(v);
                }
                Command::Primitive { op, vertices }
            }
            _ => return Err(bad(format!("unsupported GX command 0x{op:02X}"))),
        });
        if p > end {
            return Err(bad("GX command exceeds its display list"));
        }
    }
    if let Some(Command::Nop(n)) = out.last()
        && align(size - n, 32) == size
    {
        out.pop();
    }
    Ok(out)
}
/// Encode GX commands and pad to 32 bytes, checking attribute index widths.
pub fn encode_display_list(commands: &[Command], widths: &[usize]) -> Result<Vec<u8>> {
    let mut w = W::default();
    let used: Vec<_> = widths.iter().copied().filter(|x| *x > 0).collect();
    for command in commands {
        match command {
            Command::Nop(n) => {
                w.zero(*n);
            }
            Command::Bp(v) => {
                w.b(0x61);
                w.w(*v as usize);
            }
            Command::Cp(r, v) => {
                w.b(8);
                w.b(*r as usize);
                w.w(*v as usize);
            }
            Command::Primitive { op, vertices } => {
                if vertices.len() > 65535 {
                    return Err(bad("too many primitive vertices"));
                }
                w.b(*op as usize);
                w.h(vertices.len());
                for v in vertices {
                    if v.len() != used.len() {
                        return Err(bad("vertex does not match descriptor"));
                    }
                    for (&index, &width) in v.iter().zip(&used) {
                        if index >= 1usize << (8 * width) {
                            return Err(bad(format!(
                                "vertex index {index} does not fit the descriptor's {width}-byte index (widen the vertex descriptor in state 2)"
                            )));
                        }
                        if width == 1 { w.b(index) } else { w.h(index) }
                    }
                }
            }
        }
    }
    w.a(32);
    Ok(w.0)
}

/// Stored texture header, pixel bytes and optional palette.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    /// The 24 texture header bytes following the two archive-relative pointers.
    pub header: Vec<u8>,
    /// Stored tiled pixel bytes, empty for shared data.
    pub data: Vec<u8>,
    /// Stored palette bytes; empty for textures without a TLUT.
    pub palette: Vec<u8>,
    /// Owner texture index when pixels share another texture block.
    pub data_shared_with: Option<usize>,
}
/// Texture archive with explicit converter block order and sharing.
#[derive(Clone, Debug, PartialEq)]
pub struct Textures {
    /// Stored padding field.
    pub pad: usize,
    /// Texture headers and their owned or shared blocks.
    pub textures: Vec<Texture>,
    /// Stored blocks in file order: (is_palette, texture_index).
    pub order: Vec<(bool, usize)>,
}
fn texture_size(h: &[u8]) -> Result<usize> {
    let (bits, x, y) = match h[15] {
        0 | 8 | 14 => (4, 8, 8),
        1 | 2 | 9 => (8, 8, 4),
        3 | 4 | 5 | 10 => (16, 4, 4),
        6 => (32, 4, 4),
        _ => return Err(bad("unsupported texture format")),
    };
    Ok(align(u16_at(h, 2)? as usize, x) * align(u16_at(h, 0)? as usize, y) * bits / 8)
}
/// Decode a texture archive at the given file offset, preserving block sharing.
pub fn decode_textures(data: &[u8], base: usize) -> Result<Textures> {
    let r = R(data);
    let n = r.h(base)?;
    let mut textures = Vec::new();
    let mut blocks: BTreeMap<usize, Vec<(usize, bool, usize)>> = BTreeMap::new();
    for i in 0..n {
        let p = base + 4 + 32 * i;
        let header = r.bytes(p + 8, 24)?.to_vec();
        let d = r.w(p)?;
        let pal = r.w(p + 4)?;
        if d == 0 {
            return Err(bad("texture has no data"));
        }
        blocks
            .entry(d)
            .or_default()
            .push((texture_size(&header)?, false, i));
        if pal > 0 {
            blocks
                .entry(pal)
                .or_default()
                .push((2 * u16_at(&header, 16)? as usize, true, i));
        }
        textures.push(Texture {
            header,
            data: Vec::new(),
            palette: Vec::new(),
            data_shared_with: None,
        });
    }
    let mut order = Vec::new();
    for (&off, items) in &blocks {
        let &(size, kind, owner) = items
            .iter()
            .max_by_key(|(s, _, i)| (*s, std::cmp::Reverse(*i)))
            .unwrap();
        if blocks
            .range(off + 1..)
            .next()
            .is_some_and(|(&end, _)| end - off < size)
        {
            return Err(bad("texture blocks overlap"));
        }
        let bytes = r.bytes(base + off, size)?.to_vec();
        if kind {
            textures[owner].palette = bytes
        } else {
            textures[owner].data = bytes
        }
        order.push((kind, owner));
        for &(_, other, i) in items {
            if i != owner || other != kind {
                if other || kind {
                    return Err(bad("shared texture palette"));
                }
                textures[i].data_shared_with = Some(owner);
            }
        }
    }
    Ok(Textures {
        pad: r.h(base + 2)?,
        textures,
        order,
    })
}
/// Regenerate a texture archive in converter block order.
pub fn encode_textures(t: &Textures) -> Result<Vec<u8>> {
    let mut w = W::default();
    w.h(t.textures.len());
    w.h(t.pad);
    let table = w.zero(t.textures.len() * 32);
    let mut offsets = BTreeMap::new();
    for &(pal, i) in &t.order {
        let tex = &t.textures[i];
        let p = w.a(32);
        offsets.insert((pal, i), p);
        w.bytes(if pal { &tex.palette } else { &tex.data });
    }
    for (i, t) in t.textures.iter().enumerate() {
        let owner = t.data_shared_with.unwrap_or(i);
        w.pw(
            table + 32 * i,
            *offsets
                .get(&(false, owner))
                .ok_or_else(|| bad("missing texture data"))?,
        );
        w.pw(table + 32 * i + 4, *offsets.get(&(true, i)).unwrap_or(&0));
        w.0[table + 32 * i + 8..table + 32 * i + 32].copy_from_slice(&t.header);
    }
    Ok(w.0)
}

/// Stored bone control; raw float slots retain unused values.
#[derive(Clone, Debug, PartialEq)]
pub struct Control {
    /// Stored type or array-kind flags.
    pub kind: u8,
    /// Raw component rows in file order.
    pub values: Vec<f64>,
}
/// Actor bone, with hierarchy links expressed as indices in the file bone table.
#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    /// Stored identifier.
    pub id: usize,
    /// Parent bone index, or no parent.
    pub parent: Option<usize>,
    /// Previous sibling bone index.
    pub previous: Option<usize>,
    /// Next sibling bone index.
    pub next: Option<usize>,
    /// First child bone index.
    pub child: Option<usize>,
    /// Rigid descriptor index, or 0xFFFF.
    pub geometry: usize,
    /// Stored inheritance flags.
    pub inheritance: u8,
    /// Stored draw priority.
    pub priority: u8,
    /// Stored rest control, absent when its pointer is zero.
    pub control: Option<Control>,
}
/// Actor skeleton and the descriptor selected for skinning.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Stored actor identifier.
    pub actor_id: usize,
    /// First root bone index.
    pub root: usize,
    /// Skinned descriptor index, or 0xFFFF for an unskinned layout.
    pub skin_file_id: usize,
    /// Stored padding field.
    pub pad: usize,
    /// Raw name bytes without the NUL terminator (retail names can be Shift-JIS).
    pub name: Vec<u8>,
    /// Bones in stored table order.
    pub bones: Vec<Bone>,
}
fn decode_layout(r: &R<'_>, base: usize) -> Result<Layout> {
    let n = r.h(base + 6)?;
    if r.w(base)? != 0x7b7960 || r.w(base + 8)? != 12 || r.w(base + 24)? != 0 {
        return Err(bad("unsupported actor layout"));
    }
    let link = |p: usize| -> Result<Option<usize>> {
        if p == 0 {
            Ok(None)
        } else if p >= 32 && (p - 32).is_multiple_of(28) && (p - 32) / 28 < n {
            Ok(Some((p - 32) / 28))
        } else {
            Err(bad("bone link does not name a bone"))
        }
    };
    let mut bones = Vec::new();
    let mut end = 32 + 28 * n;
    for i in 0..n {
        let p = base + 32 + 28 * i;
        let cp = r.w(p)?;
        let control = if cp == 0 {
            None
        } else {
            if r.b(base + cp)? & 16 != 0 || r.bytes(base + cp + 1, 3)? != [0; 3] {
                return Err(bad("unsupported bone control"));
            }
            end = end.max(cp + 52);
            Some(Control {
                kind: r.b(base + cp)?,
                values: (0..12)
                    .map(|j| r.f(base + cp + 4 + 4 * j))
                    .collect::<Result<_>>()?,
            })
        };
        if r.h(p + 26)? != 0 {
            return Err(bad("nonzero bone padding"));
        }
        bones.push(Bone {
            id: r.h(p + 22)?,
            geometry: r.h(p + 20)?,
            previous: link(r.w(p + 4)?)?,
            next: link(r.w(p + 8)?)?,
            parent: link(r.w(p + 12)?)?,
            child: link(r.w(p + 16)?)?,
            inheritance: r.b(p + 24)?,
            priority: r.b(p + 25)?,
            control,
        });
    }
    Ok(Layout {
        actor_id: r.h(base + 4)?,
        root: link(r.w(base + 12)?)?.ok_or_else(|| bad("missing root bone"))?,
        skin_file_id: r.h(base + 20)?,
        pad: r.h(base + 22)?,
        name: r.name(base + end)?,
        bones,
    })
}
fn encode_layout(l: &Layout) -> Vec<u8> {
    let mut w = W::default();
    let n = l.bones.len();
    let mut cursor = 32 + 28 * n;
    w.w(0x7b7960);
    w.h(l.actor_id);
    w.h(n);
    w.w(12);
    w.w(32 + 28 * l.root);
    w.w(cursor + 68 * l.bones.iter().filter(|b| b.control.is_some()).count());
    w.h(l.skin_file_id);
    w.h(l.pad);
    w.zero(8);
    let link = |i: Option<usize>| i.map_or(0, |i| 32 + 28 * i);
    for b in &l.bones {
        w.w(if b.control.is_some() { cursor } else { 0 });
        w.w(link(b.previous));
        w.w(link(b.next));
        w.w(link(b.parent));
        w.w(link(b.child));
        w.h(b.geometry);
        w.h(b.id);
        w.b(b.inheritance as usize);
        w.b(b.priority as usize);
        w.h(0);
        if b.control.is_some() {
            cursor += 52;
        }
    }
    for b in &l.bones {
        if let Some(c) = &b.control {
            w.b(c.kind as usize);
            w.zero(3);
            for &v in &c.values {
                w.f(v);
            }
        }
    }
    w.name(&l.name);
    w.0
}

/// Raw unscaled vertex attributes; integers are interpreted with the quantization shift.
#[derive(Clone, Debug, PartialEq)]
pub struct Array {
    /// GX component kind in the high nibble, scale shift in the low nibble.
    pub quant: u8,
    /// Components per element (six denotes interleaved position and normal).
    pub comps: usize,
    /// Raw component rows in file order.
    pub values: Vec<Vec<f64>>,
}
/// Packed GX colour elements retained without conversion.
#[derive(Clone, Debug, PartialEq)]
pub struct Colors {
    /// GX component kind in the high nibble, scale shift in the low nibble.
    pub quant: u8,
    /// Components per element (six denotes interleaved position and normal).
    pub comps: usize,
    /// Raw component rows in file order.
    pub values: Vec<Vec<u8>>,
}
/// Normal array and the stored ambient value.
#[derive(Clone, Debug, PartialEq)]
pub struct Normals {
    /// Normal array, with no values when interleaved with positions.
    pub array: Array,
    /// Stored ambient lighting value.
    pub ambient: f64,
}
/// One display-state record and its optional GX commands.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// GX state kind (state 2 sets the vertex descriptor).
    pub id: u8,
    /// Stored byte padding.
    pub pad8: u8,
    /// Stored halfword padding.
    pub pad16: usize,
    /// Stored display-state setting.
    pub setting: u32,
    /// GX commands, or no display-list pointer.
    pub commands: Option<Vec<Command>>,
}
/// Geometry arrays, draw states, bounding box and converter palette-name rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Descriptor {
    /// Raw name bytes without the NUL terminator (retail names can be Shift-JIS).
    pub name: Vec<u8>,
    /// Stored byte padding.
    pub pad8: u8,
    /// Stored halfword padding.
    pub pad16: usize,
    /// Stored min x, max x, min y, max y, min z, max z.
    pub bounds: Vec<f64>,
    /// Position or interleaved position/normal array.
    pub positions: Option<Array>,
    /// Optional packed colour array.
    pub colors: Option<Colors>,
    /// Texture-coordinate arrays in channel order.
    pub texcoords: Vec<Array>,
    /// Optional normal array binding.
    pub normals: Option<Normals>,
    /// Display states in draw order.
    pub states: Vec<State>,
    /// Stored channel count when no texture array header exists.
    pub channels_without_texcoords: usize,
    /// Raw palette name bytes, without the NUL terminator.
    pub palette_name: Option<Vec<u8>>,
    /// Whether the stale name pointer counts only state-2 display lists.
    pub palette_name_state2: bool,
}
fn array(r: &R<'_>, l: usize, h: usize) -> Result<Array> {
    let q = r.b(h + 6)?;
    let c = r.b(h + 7)? as usize;
    Ok(Array {
        quant: q,
        comps: c,
        values: r.values(l + r.w(h)?, r.h(h + 4)?, c, q)?,
    })
}
fn decode_descriptor(r: &R<'_>, l: usize) -> Result<Descriptor> {
    let mut d = Descriptor {
        name: Vec::new(),
        pad8: r.b(l + 21)?,
        pad16: r.h(l + 22)?,
        bounds: (0..6).map(|i| r.f(l + 28 + 4 * i)).collect::<Result<_>>()?,
        positions: None,
        colors: None,
        texcoords: Vec::new(),
        normals: None,
        states: Vec::new(),
        channels_without_texcoords: 0,
        palette_name: None,
        palette_name_state2: false,
    };
    if r.w(l + 24)? != 0 {
        return Err(bad("descriptor word 0x18 is set"));
    }
    let (p, c, t, n, s) = (
        r.w(l)?,
        r.w(l + 4)?,
        r.w(l + 8)?,
        r.w(l + 12)?,
        r.w(l + 16)?,
    );
    if p > 0 {
        d.positions = Some(array(r, l, l + p)?);
    }
    if c > 0 {
        let h = l + c;
        let q = r.b(h + 6)?;
        let size = *[2, 3, 4, 2, 3, 4]
            .get((q >> 4) as usize)
            .ok_or_else(|| bad("unknown colour format"))?;
        let start = l + r.w(h)?;
        d.colors = Some(Colors {
            quant: q,
            comps: r.b(h + 7)? as usize,
            values: (0..r.h(h + 4)?)
                .map(|i| Ok(r.bytes(start + size * i, size)?.to_vec()))
                .collect::<Result<_>>()?,
        });
    }
    let channels = r.b(l + 20)? as usize;
    let mut names = BTreeSet::new();
    if t > 0 {
        for i in 0..channels {
            let h = l + t + 16 * i;
            d.texcoords.push(array(r, l, h)?);
            names.insert(r.w(h + 8)?);
            if r.w(h + 12)? != 0 {
                return Err(bad("stored texture palette pointer"));
            }
        }
    } else {
        d.channels_without_texcoords = channels;
    }
    if n > 0 {
        let h = l + n;
        let comps = r.b(h + 7)? as usize;
        let a = if comps == 6 {
            let pos = d
                .positions
                .as_ref()
                .ok_or_else(|| bad("interleaved normals without positions"))?;
            if r.w(h)? != r.w(l + p)? + 6 || r.h(h + 4)? != pos.values.len() {
                return Err(bad("interleaved normals do not follow their positions"));
            }
            Array {
                quant: r.b(h + 6)?,
                comps,
                values: Vec::new(),
            }
        } else {
            array(r, l, h)?
        };
        d.normals = Some(Normals {
            array: a,
            ambient: r.f(h + 8)?,
        });
    }
    let mut palette = None;
    if s > 0 {
        let h = l + s;
        let bank = r.w(h)?;
        let table = l + r.w(h + 4)?;
        if r.h(h + 10)? != 0 {
            return Err(bad("display data padding is set"));
        }
        let mut vcd = None;
        let mut lists = Vec::new();
        for j in 0..r.h(h + 8)? {
            let p = table + 16 * j;
            let id = r.b(p)?;
            let setting = r.w(p + 4)? as u32;
            if id == 2 {
                vcd = Some(setting);
            }
            let primitive = r.w(p + 8)?;
            let size = r.w(p + 12)?;
            let commands = if primitive > 0 {
                lists.push((primitive, size, id));
                Some(decode_display_list(
                    r.0,
                    l + primitive,
                    size,
                    &vertex_widths(
                        vcd.ok_or_else(|| bad("display list before its vertex descriptor"))?,
                    )?,
                )?)
            } else {
                None
            };
            d.states.push(State {
                id,
                pad8: r.b(p + 1)?,
                pad16: r.h(p + 2)?,
                setting,
                commands,
            });
        }
        if lists.first().is_some_and(|x| x.0 != bank) {
            return Err(bad("primitive bank does not start at the first list"));
        }
        let end = lists.iter().map(|x| x.0 + x.1).max().unwrap_or(bank);
        let state2 = bank
            + lists
                .iter()
                .filter(|x| x.2 == 2)
                .map(|x| x.1)
                .sum::<usize>();
        palette = Some((end, state2));
    }
    if !names.is_empty() {
        if names.len() != 1 {
            return Err(bad("texture channels name different palettes"));
        }
        let name = *names.first().unwrap();
        let (end, state2) =
            palette.ok_or_else(|| bad("texture palette name without display data"))?;
        if name != end && name != state2 {
            return Err(bad("texture palette name offset fits no rule"));
        }
        d.palette_name_state2 = name == state2;
        d.palette_name = Some(r.name(l + end)?);
    }
    Ok(d)
}
fn encode_descriptor(w: &mut W, d: &Descriptor) -> Result<()> {
    let l = w.zero(28);
    w.0[l + 21] = d.pad8;
    w.ph(l + 22, d.pad16);
    for &v in &d.bounds {
        w.f(v);
    }
    let mut interleaved = 0;
    if let Some(p) = &d.positions {
        let h = w.pos();
        w.zero(4);
        w.h(p.values.len());
        w.b(p.quant as usize);
        w.b(p.comps);
        w.pw(l, h - l);
        if p.comps == 6 {
            w.a(32);
        }
        let a = w.bytes(&pack_values(&p.values, p.quant)?);
        if p.comps == 6 {
            w.a(32);
            interleaved = a;
        }
        w.pw(h, a - l);
        w.a(4);
    }
    if let Some(c) = &d.colors {
        let h = w.pos();
        w.w(h + 8 - l);
        w.h(c.values.len());
        w.b(c.quant as usize);
        w.b(c.comps);
        w.pw(l + 4, h - l);
        for v in &c.values {
            w.bytes(v);
        }
        w.a(4);
    }
    let channels = if d.texcoords.is_empty() {
        d.channels_without_texcoords
    } else {
        d.texcoords.len()
    };
    w.0[l + 20] = channels as u8;
    let headers = w.pos();
    if !d.texcoords.is_empty() {
        w.zero(16 * d.texcoords.len());
        w.pw(l + 8, headers - l);
        for (j, a) in d.texcoords.iter().enumerate() {
            let p = w.bytes(&pack_values(&a.values, a.quant)?);
            let h = headers + 16 * j;
            w.pw(h, p - l);
            w.ph(h + 4, a.values.len());
            w.0[h + 6] = a.quant;
            w.0[h + 7] = a.comps as u8;
            w.a(4);
        }
    }
    if let Some(n) = &d.normals {
        let h = w.pos();
        let a = &n.array;
        w.w(if a.comps == 6 { interleaved + 6 - l } else { 0 });
        w.h(if a.comps == 6 {
            d.positions.as_ref().unwrap().values.len()
        } else {
            a.values.len()
        });
        w.b(a.quant as usize);
        w.b(a.comps);
        w.f(n.ambient);
        if a.comps != 6 {
            let p = w.bytes(&pack_values(&a.values, a.quant)?);
            w.pw(h, p - l);
            w.a(4);
        }
        w.pw(l + 12, h - l);
    }
    if !d.states.is_empty() || d.palette_name.is_some() {
        let display = w.pos();
        w.zero(8);
        w.h(d.states.len());
        w.h(0);
        w.pw(l + 16, display - l);
        let table = w.zero(16 * d.states.len());
        w.pw(display + 4, table - l);
        let mut vcd = None;
        let mut bank = None;
        let mut state2 = 0;
        for (j, s) in d.states.iter().enumerate() {
            if s.id == 2 {
                vcd = Some(s.setting);
            }
            let (primitive, size) = if let Some(commands) = &s.commands {
                let payload = encode_display_list(
                    commands,
                    &vertex_widths(vcd.ok_or_else(|| bad("missing vertex descriptor"))?)?,
                )?;
                let p = w.a(32) - l;
                w.bytes(&payload);
                bank.get_or_insert(p);
                if s.id == 2 {
                    state2 += payload.len();
                }
                (p, payload.len())
            } else {
                (0, 0)
            };
            let p = table + 16 * j;
            w.0[p] = s.id;
            w.0[p + 1] = s.pad8;
            w.ph(p + 2, s.pad16);
            w.pw(p + 4, s.setting as usize);
            w.pw(p + 8, primitive);
            w.pw(p + 12, size);
        }
        let bank = bank.unwrap_or(w.pos() - l);
        w.pw(display, bank);
        if let Some(name) = &d.palette_name {
            let pointer = if d.palette_name_state2 {
                bank + state2
            } else {
                w.pos() - l
            };
            w.name(name);
            for j in 0..d.texcoords.len() {
                w.pw(headers + 16 * j + 8, pointer);
            }
        }
    }
    Ok(())
}
fn decode_geo(r: &R<'_>, base: usize) -> Result<Vec<Descriptor>> {
    if r.w(base)? != 0x5bbc61 || r.w(base + 4)? != 0 || r.w(base + 16)? != 20 {
        return Err(bad("unsupported geo palette"));
    }
    (0..r.w(base + 12)?)
        .map(|i| {
            let mut d = decode_descriptor(r, base + r.w(base + 20 + 8 * i)?)?;
            d.name = r.name(base + r.w(base + 24 + 8 * i)?)?;
            Ok(d)
        })
        .collect()
}
fn encode_geo(ds: &[Descriptor]) -> Result<Vec<u8>> {
    let mut w = W::default();
    w.w(0x5bbc61);
    w.zero(8);
    w.w(ds.len());
    w.w(20);
    let table = w.zero(8 * ds.len());
    for (i, d) in ds.iter().enumerate() {
        w.a(4);
        let p = w.pos();
        w.pw(table + 8 * i, p);
        encode_descriptor(&mut w, d)?;
    }
    w.a(4);
    for (i, d) in ds.iter().enumerate() {
        let p = w.name(&d.name);
        w.pw(table + 8 * i + 4, p);
    }
    Ok(w.0)
}

/// Contiguous one-bone list, addressed in runtime bone order.
#[derive(Clone, Debug, PartialEq)]
pub struct Sk1 {
    /// Bone index in the runtime depth-first bone array.
    pub bone: usize,
    /// First target vertex index.
    pub first: usize,
    /// Number of contiguous vertices.
    pub count: usize,
    /// Extra zero cache lines after the source copy.
    pub source_extra: usize,
}
/// Contiguous two-bone list, with byte weights out of 256.
#[derive(Clone, Debug, PartialEq)]
pub struct Sk2 {
    /// The two bone indices in runtime order.
    pub bones: [usize; 2],
    /// First target vertex index.
    pub first: usize,
    /// Byte weights out of 256, in vertex order.
    pub weights: Vec<[u8; 2]>,
    /// Extra zero cache lines after the source copy.
    pub source_extra: usize,
}
/// Accumulator contributions, including repeated vertices for a weight of 256.
#[derive(Clone, Debug, PartialEq)]
pub struct Acc {
    /// Bone index in the runtime depth-first bone array.
    pub bone: usize,
    /// Target vertex indices in contribution order.
    pub vertices: Vec<usize>,
    /// Byte weights out of 256, in vertex order.
    pub weights: Vec<u8>,
}
/// Retail SK1, SK2 and accumulator lists and cache maintenance records.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// Skin position quantization shift.
    pub pos_nrm_shift: u8,
    /// Stored byte padding.
    pub pad8: u8,
    /// Stored cache-zero base and byte size.
    pub bzero: [usize; 2],
    /// Vertex addresses used to flush cache lines, retaining converter order and repeats.
    pub flush: Vec<usize>,
    /// One-bone lists.
    pub sk1: Vec<Sk1>,
    /// Two-bone lists.
    pub sk2: Vec<Sk2>,
    /// Accumulator contribution lists.
    pub acc: Vec<Acc>,
}
fn decode_skin(r: &R<'_>, base: usize, target: &[u8]) -> Result<Skin> {
    let (n1, n2, na) = (r.h(base)?, r.h(base + 2)?, r.h(base + 4)?);
    let (p1, p2, pa) = (r.w(base + 8)?, r.w(base + 12)?, r.w(base + 16)?);
    let (flush, nf) = (r.w(base + 28)?, r.w(base + 32)?);
    if nf == 0 && flush != 0 {
        return Err(bad("flush list offset without entries"));
    }
    let mut starts = BTreeSet::new();
    if nf > 0 {
        starts.insert(flush);
    }
    for (n, p, stride, off, fields) in [
        (n1, p1, 64, 48, 1),
        (n2, p2, 116, 96, 2),
        (na, pa, 68, 48, 2),
    ] {
        for i in 0..n {
            for j in 0..fields {
                starts.insert(r.w(base + p + stride * i + off + 4 * j)?);
            }
        }
    }
    let first =
        |dst: usize, offset: usize, count: usize, source: usize| -> Result<(usize, usize)> {
            let start = dst + offset;
            if !dst.is_multiple_of(32) || offset >= 32 || !start.is_multiple_of(12) {
                return Err(bad("unexpected skin destination"));
            }
            let span = align(offset + 12 * count, 32);
            if r.bytes(base + source, span)?
                != target
                    .get(dst..dst + span)
                    .ok_or_else(|| bad("skin source outside target"))?
            {
                return Err(bad("skin source differs from the bind-pose array"));
            }
            let extra = if let Some(&end) = starts.range(source + 1..).next() {
                if end > source + span {
                    if r.bytes(base + source + span, end - source - span)?
                        .iter()
                        .any(|x| *x != 0)
                    {
                        return Err(bad("skin source block has extra data"));
                    }
                    (end - source - span) / 32
                } else {
                    0
                }
            } else {
                0
            };
            Ok((start / 12, extra))
        };
    let mut skin = Skin {
        pos_nrm_shift: r.b(base + 6)?,
        pad8: r.b(base + 7)?,
        bzero: [r.w(base + 20)?, r.w(base + 24)?],
        flush: (0..nf)
            .map(|i| r.h(base + flush + 2 * i))
            .collect::<Result<_>>()?,
        sk1: Vec::new(),
        sk2: Vec::new(),
        acc: Vec::new(),
    };
    for i in 0..n1 {
        let p = base + p1 + 64 * i;
        if r.bytes(p, 48)?.iter().any(|x| *x != 0) || r.b(p + 61)? != 0 || r.h(p + 62)? != 0 {
            return Err(bad("stored SK1 matrix or padding"));
        }
        let count = r.h(p + 58)?;
        let (first, source_extra) =
            first(r.w(p + 52)?, r.b(p + 60)? as usize, count, r.w(p + 48)?)?;
        skin.sk1.push(Sk1 {
            bone: r.h(p + 56)?,
            first,
            count,
            source_extra,
        });
    }
    for i in 0..n2 {
        let p = base + p2 + 116 * i;
        if r.bytes(p, 96)?.iter().any(|x| *x != 0) || r.b(p + 115)? != 0 {
            return Err(bad("stored SK2 matrix or padding"));
        }
        let count = r.h(p + 112)?;
        let (first, source_extra) =
            first(r.w(p + 104)?, r.b(p + 114)? as usize, count, r.w(p + 96)?)?;
        let weights = r
            .bytes(base + r.w(p + 100)?, 2 * count)?
            .as_chunks::<2>()
            .0
            .to_vec();
        skin.sk2.push(Sk2 {
            bones: [r.h(p + 108)?, r.h(p + 110)?],
            first,
            weights,
            source_extra,
        });
    }
    for i in 0..na {
        let p = base + pa + 68 * i;
        if r.bytes(p, 48)?.iter().any(|x| *x != 0) || r.w(p + 56)? != 0 {
            return Err(bad("stored accumulator matrix or destination"));
        }
        let count = r.h(p + 66)?;
        let indices = base + r.w(p + 52)?;
        let vertices = (0..count)
            .map(|j| r.h(indices + 2 * j))
            .collect::<Result<Vec<_>>>()?;
        let source = base + r.w(p + 48)?;
        for (j, &v) in vertices.iter().enumerate() {
            if r.bytes(source + 12 * j, 12)?
                != target
                    .get(12 * v..12 * v + 12)
                    .ok_or_else(|| bad("accumulator outside target"))?
            {
                return Err(bad("accumulator source differs from the bind-pose array"));
            }
        }
        skin.acc.push(Acc {
            bone: r.h(p + 64)?,
            vertices,
            weights: r.bytes(base + r.w(p + 60)?, count)?.to_vec(),
        });
    }
    Ok(skin)
}
/// Preserve or complete the cache-zero range and flush list, rejecting SK1/SK2 collisions.
pub fn skin_cache_ranges(s: &Skin, target: &[u8]) -> Result<([usize; 2], Vec<usize>)> {
    let count = target.len() / 12;
    let padded = align(12 * count, 32);
    let mut covered = BTreeSet::new();
    for i in &s.sk1 {
        covered.extend(i.first..i.first + i.count);
    }
    for i in &s.sk2 {
        covered.extend(i.first..i.first + i.weights.len());
    }
    let vertices: BTreeSet<_> = s
        .acc
        .iter()
        .flat_map(|i| i.vertices.iter().copied())
        .collect();
    if vertices.iter().any(|v| *v >= count) {
        return Err(bad(format!(
            "skin accumulator vertex outside the {count}-vertex array"
        )));
    }
    let only: Vec<_> = vertices.difference(&covered).copied().collect();
    let first = only.first().copied().unwrap_or(0) * 12;
    let span = only.last().map_or(0, |v| 12 * (v + 1) - first);
    let [mut base, mut size] = s.bzero;
    if !(base <= first && first + span <= base + size) {
        base = first;
        size = if only.is_empty() {
            0
        } else {
            align(first + span, 32) - first / 32 * 32
        };
    }
    let cleared: BTreeSet<_> = (0..align(size, 32) / 32)
        .map(|k| (base + 32 * k) / 32)
        .collect();
    let lines = |v: usize| 12 * v / 32..=(12 * v + 11) / 32;
    for &v in &covered {
        if lines(v).any(|l| cleared.contains(&l)) {
            return Err(bad(format!(
                "skin bzero range [0x{base:X}, +0x{size:X}) would clear SK1/SK2 output (vertex {v} shares a cache line with it); keep accumulator-only vertices apart from SK1/SK2 vertices"
            )));
        }
    }
    let mut flush = s.flush.clone();
    let have: BTreeSet<_> = flush.iter().map(|v| 12 * v / 32).collect();
    let needed: BTreeSet<_> = vertices
        .intersection(&covered)
        .flat_map(|v| lines(*v))
        .collect();
    flush.extend(needed.difference(&have).map(|l| (32 * l).div_ceil(12)));
    if flush.iter().any(|v| 12 * v >= padded) {
        return Err(bad(format!(
            "skin flush entry outside the {count}-vertex array"
        )));
    }
    Ok(([base, size], flush))
}
fn encode_skin(s: &Skin, target: &[u8]) -> Result<Vec<u8>> {
    let mut w = W::default();
    let (bzero, flush) = skin_cache_ranges(s, target)?;
    w.h(s.sk1.len());
    w.h(s.sk2.len());
    w.h(s.acc.len());
    w.b(s.pos_nrm_shift as usize);
    w.b(s.pad8 as usize);
    w.zero(12);
    w.w(bzero[0]);
    w.w(bzero[1]);
    w.w(0);
    w.w(flush.len());
    let tables = [
        w.zero(64 * s.sk1.len()),
        w.zero(116 * s.sk2.len()),
        w.zero(68 * s.acc.len()),
    ];
    for (j, n) in [s.sk1.len(), s.sk2.len(), s.acc.len()].iter().enumerate() {
        if *n > 0 {
            w.pw(8 + 4 * j, tables[j]);
        }
    }
    let mut sources = Vec::new();
    for (first, count, extra) in s
        .sk1
        .iter()
        .map(|x| (x.first, x.count, x.source_extra))
        .chain(
            s.sk2
                .iter()
                .map(|x| (x.first, x.weights.len(), x.source_extra)),
        )
    {
        w.a(32);
        let start = 12 * first;
        let dst = start - start % 32;
        let off = start % 32;
        let span = align(off + 12 * count, 32);
        let source = w.pos();
        let end = target.len().min(dst + span);
        if dst > target.len() {
            return Err(bad("skin destination outside target"));
        }
        w.bytes(&target[dst..end]);
        w.zero(span - (end - dst) + 32 * extra);
        sources.push((dst, off, source));
    }
    if !flush.is_empty() {
        let p = w.a(32);
        w.pw(28, p);
        for v in flush {
            w.h(v);
        }
    }
    for (i, s) in s.sk1.iter().enumerate() {
        let (dst, off, source) = sources[i];
        let p = tables[0] + 64 * i + 48;
        w.pw(p, source);
        w.pw(p + 4, dst);
        w.ph(p + 8, s.bone);
        w.ph(p + 10, s.count);
        w.0[p + 12] = off as u8;
    }
    for (i, s2) in s.sk2.iter().enumerate() {
        let (dst, off, source) = sources[s.sk1.len() + i];
        let weights = w.a(32);
        for pair in &s2.weights {
            w.bytes(pair);
        }
        let p = tables[1] + 116 * i + 96;
        w.pw(p, source);
        w.pw(p + 4, weights);
        w.pw(p + 8, dst);
        w.ph(p + 12, s2.bones[0]);
        w.ph(p + 14, s2.bones[1]);
        w.ph(p + 16, s2.weights.len());
        w.0[p + 18] = off as u8;
    }
    for (i, a) in s.acc.iter().enumerate() {
        let source = w.a(32);
        for &v in &a.vertices {
            w.bytes(
                target
                    .get(12 * v..12 * v + 12)
                    .ok_or_else(|| bad("accumulator outside target"))?,
            );
        }
        let indices = w.a(32);
        for &v in &a.vertices {
            w.h(v);
        }
        let weights = w.a(32);
        w.bytes(&a.weights);
        let p = tables[2] + 68 * i + 48;
        w.pw(p, source);
        w.pw(p + 4, indices);
        w.pw(p + 12, weights);
        w.ph(p + 16, a.bone);
        w.ph(p + 18, a.vertices.len());
    }
    w.a(32);
    Ok(w.0)
}

/// Replacement shape elements bound to runs of one geometry array.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphTarget {
    /// Bound descriptor (or accumulator-list index for kind zero).
    pub descriptor: usize,
    /// Stored type or array-kind flags.
    pub kind: u8,
    /// Components per element (six denotes interleaved position and normal).
    pub comps: usize,
    /// Bytes per component (one, two or four).
    pub size: usize,
    /// Runs of (first element, count), without the zero terminator.
    pub runs: Vec<[usize; 2]>,
    /// Replacement component rows, by shape.
    pub shapes: Vec<Vec<Vec<f64>>>,
}
/// Targets sharing the same number of shapes.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphGroup {
    /// Number of shapes shared by every target in this group.
    pub shapes: usize,
    /// Replacement targets in converter order.
    pub targets: Vec<MorphTarget>,
}
/// Morph binding and whether to regenerate its first-shape work buffer.
#[derive(Clone, Debug, PartialEq)]
pub struct MorphArray {
    /// Bound descriptor (or accumulator-list index for kind zero).
    pub descriptor: usize,
    /// Stored type or array-kind flags.
    pub kind: u8,
    /// Stored binding format.
    pub format: u8,
    /// Whether the array has an initial-shape work buffer.
    pub work: bool,
}
/// Face or hand morph data, including the retail empty-table form.
#[derive(Clone, Debug, PartialEq)]
pub struct Morph {
    /// Stored morph version.
    pub version: usize,
    /// Stored padding field.
    pub pad: usize,
    /// Stored morph slot word.
    pub slot: usize,
    /// Array bindings.
    pub arrays: Vec<MorphArray>,
    /// Morph groups, or absent tables in the retail empty-table form.
    pub groups: Option<Vec<MorphGroup>>,
    /// Stored group count, used only when group tables are absent.
    pub group_count: usize,
}
fn shape_quant(size: usize) -> Result<u8> {
    match size {
        1 => Ok(0x10),
        2 => Ok(0x30),
        4 => Ok(0x40),
        _ => Err(bad("unsupported morph element size")),
    }
}
fn morph_source(m: &Model, morph: &Morph, kind: u8, descriptor: usize) -> Result<Vec<u8>> {
    let mut data = match kind {
        0 => {
            let target = m.skin_target()?;
            let a = &m
                .skin
                .as_ref()
                .ok_or_else(|| bad("morph without skin"))?
                .acc[descriptor];
            let mut out = Vec::new();
            for &v in &a.vertices {
                out.extend(&target[12 * v..12 * v + 12]);
            }
            out
        }
        1 => {
            let a = m.geo[descriptor]
                .positions
                .as_ref()
                .ok_or_else(|| bad("morph without positions"))?;
            pack_values(&a.values, a.quant)?
        }
        4..=7 => {
            let a = &m.geo[descriptor].texcoords[(kind - 4) as usize];
            pack_values(&a.values, a.quant)?
        }
        _ => return Err(bad("unsupported morph array kind")),
    };
    for g in morph.groups.iter().flatten() {
        for t in &g.targets {
            if t.descriptor != descriptor || t.kind & 127 != kind {
                continue;
            }
            let element = t.comps * t.size;
            let shape = pack_values(&t.shapes[0], shape_quant(t.size)?)?;
            let mut done = 0;
            for &[start, len] in &t.runs {
                let dst = data
                    .get_mut(start * element..(start + len) * element)
                    .ok_or_else(|| bad("morph run outside target"))?;
                dst.copy_from_slice(&shape[done * element..(done + len) * element]);
                done += len;
            }
        }
    }
    Ok(data)
}
fn decode_morph(r: &R<'_>, base: usize, m: &Model) -> Result<Morph> {
    let ng = r.h(base + 2)?;
    let na = r.h(base + 4)?;
    let gt = r.w(base + 8)?;
    let at = r.w(base + 12)?;
    let mut morph = Morph {
        version: r.h(base)?,
        pad: r.h(base + 6)?,
        slot: r.w(base + 16)?,
        arrays: Vec::new(),
        groups: None,
        group_count: ng,
    };
    if gt == 0 {
        if na != 0 || at != 0 {
            return Err(bad("morph arrays without groups"));
        }
        return Ok(morph);
    }
    let mut groups = Vec::new();
    for g in 0..ng {
        let p = base + gt + 12 * g;
        let shapes = r.h(p)?;
        let targets = r.h(p + 2)?;
        let stride = r.w(p + 4)?;
        if stride != 12 + 4 * shapes {
            return Err(bad("unexpected morph target stride"));
        }
        let first = base + r.w(p + 8)?;
        let mut ts = Vec::new();
        for j in 0..targets {
            let p = first + stride * j;
            let count = r.w(p)?;
            let comps = r.b(p + 6)? as usize;
            let size = r.b(p + 7)? as usize;
            let mut cursor = base + r.w(p + 8)?;
            let mut runs = Vec::new();
            loop {
                let start = r.h(cursor)?;
                let len = r.h(cursor + 2)?;
                cursor += 4;
                if len == 0 {
                    if start != 0 {
                        return Err(bad("morph run terminator is not zero"));
                    }
                    break;
                }
                runs.push([start, len]);
            }
            if runs.iter().map(|r| r[1]).sum::<usize>() != count {
                return Err(bad("morph runs do not add up to the target's count"));
            }
            let shape_values = (0..shapes)
                .map(|s| {
                    r.values(
                        base + r.w(p + 12 + 4 * s)?,
                        count,
                        comps,
                        shape_quant(size)?,
                    )
                })
                .collect::<Result<_>>()?;
            ts.push(MorphTarget {
                descriptor: r.b(p + 4)? as usize,
                kind: r.b(p + 5)?,
                comps,
                size,
                runs,
                shapes: shape_values,
            });
        }
        groups.push(MorphGroup {
            shapes,
            targets: ts,
        });
    }
    morph.groups = Some(groups);
    for a in 0..na {
        let p = base + at + 16 * a;
        if r.w(p + 4)? != 0 || r.w(p + 8)? != 0 {
            return Err(bad("stored morph array pointers"));
        }
        let array = MorphArray {
            descriptor: r.h(p)?,
            kind: r.b(p + 2)?,
            format: r.b(p + 3)?,
            work: r.w(p + 12)? != 0,
        };
        if array.work {
            let source = morph_source(m, &morph, array.kind & 127, array.descriptor)?;
            if r.bytes(base + r.w(p + 12)?, source.len())? != source {
                return Err(bad(
                    "morph work buffer is not its array with the first shapes",
                ));
            }
        }
        morph.arrays.push(array);
    }
    Ok(morph)
}
fn encode_morph(morph: &Morph, m: &Model) -> Result<Vec<u8>> {
    let mut w = W::default();
    w.h(morph.version);
    w.h(morph.groups.as_ref().map_or(morph.group_count, Vec::len));
    w.h(morph.arrays.len());
    w.h(morph.pad);
    w.zero(8);
    w.w(morph.slot);
    let Some(groups) = &morph.groups else {
        return Ok(w.0);
    };
    let at = w.zero(16 * morph.arrays.len());
    let gt = w.zero(12 * groups.len());
    w.pw(8, gt);
    w.pw(12, at);
    for (g, group) in groups.iter().enumerate() {
        let stride = 12 + 4 * group.shapes;
        let first = w.zero(stride * group.targets.len());
        w.ph(gt + 12 * g, group.shapes);
        w.ph(gt + 12 * g + 2, group.targets.len());
        w.pw(gt + 12 * g + 4, stride);
        w.pw(gt + 12 * g + 8, first);
        let mut runs = Vec::new();
        for t in &group.targets {
            runs.push(w.pos());
            for &[start, len] in &t.runs {
                w.h(start);
                w.h(len);
            }
            w.zero(4);
        }
        for (j, t) in group.targets.iter().enumerate() {
            let p = first + stride * j;
            w.pw(p, t.runs.iter().map(|r| r[1]).sum());
            w.0[p + 4] = t.descriptor as u8;
            w.0[p + 5] = t.kind;
            w.0[p + 6] = t.comps as u8;
            w.0[p + 7] = t.size as u8;
            w.pw(p + 8, runs[j]);
            for s in 0..group.shapes {
                let off = w.bytes(&pack_values(&t.shapes[s], shape_quant(t.size)?)?);
                w.pw(p + 12 + 4 * s, off);
            }
        }
    }
    for (i, a) in morph.arrays.iter().enumerate() {
        let work = if a.work {
            let p = w.a(32);
            w.bytes(&morph_source(m, morph, a.kind & 127, a.descriptor)?);
            p
        } else {
            0
        };
        let p = at + 16 * i;
        w.ph(p, a.descriptor);
        w.0[p + 2] = a.kind;
        w.0[p + 3] = a.format;
        w.pw(p + 12, work);
    }
    Ok(w.0)
}
/// Duration and frame keys of a sub-item event entry.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptEntry {
    /// Stored entry duration.
    pub duration: usize,
    /// Keys as (frame, kind, value).
    pub keys: Vec<[usize; 3]>,
}
/// Sub-item event entries and signed-byte action rows, stored as raw bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// Event entries in table order.
    pub entries: Vec<ScriptEntry>,
    /// Action entry IDs as raw signed-byte representations.
    pub rows: Vec<Vec<u8>>,
}
/// Decode a sub-item script at the given file offset.
pub fn decode_script(data: &[u8], base: usize) -> Result<Script> {
    let r = R(data);
    let ne = r.w(base)?;
    let et = base + r.w(base + 4)?;
    let rt = base + r.w(base + 8)?;
    let nr = r.w(base + 12)?;
    let entries = (0..ne)
        .map(|i| {
            let p = base + r.w(et + 4 * i)?;
            Ok(ScriptEntry {
                duration: r.h(p)?,
                keys: (0..r.h(p + 2)?)
                    .map(|j| {
                        Ok([
                            r.h(p + 4 + 4 * j)?,
                            r.b(p + 6 + 4 * j)? as usize,
                            r.b(p + 7 + 4 * j)? as usize,
                        ])
                    })
                    .collect::<Result<_>>()?,
            })
        })
        .collect::<Result<_>>()?;
    let rows = (0..nr)
        .map(|i| {
            Ok(r.bytes(base + r.w(rt + 4 * i)?, r.w(base + 16 + 4 * i)?)?
                .to_vec())
        })
        .collect::<Result<_>>()?;
    Ok(Script { entries, rows })
}
/// Regenerate a sub-item script and its four-byte tail padding.
pub fn encode_script(s: &Script) -> Vec<u8> {
    let mut w = W::default();
    w.w(s.entries.len());
    w.zero(8);
    w.w(s.rows.len());
    for row in &s.rows {
        w.w(row.len());
    }
    let et = w.zero(4 * s.entries.len());
    let rt = w.zero(4 * s.rows.len());
    w.pw(4, et);
    w.pw(8, rt);
    for (i, e) in s.entries.iter().enumerate() {
        let p = w.pos();
        w.pw(et + 4 * i, p);
        w.h(e.duration);
        w.h(e.keys.len());
        for k in &e.keys {
            w.h(k[0]);
            w.b(k[1]);
            w.b(k[2]);
        }
    }
    for (i, row) in s.rows.iter().enumerate() {
        let p = w.bytes(row);
        w.pw(rt + 4 * i, p);
    }
    w.a(4);
    w.0
}
/// Plain decoded character body or sub-item; textures distinguish a body.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    /// Body texture archive; absent for a sub-item.
    pub textures: Option<Textures>,
    /// Actor skeleton.
    pub layout: Layout,
    /// Geometry descriptors in converter order.
    pub geo: Vec<Descriptor>,
    /// Skin lists, absent on unskinned files.
    pub skin: Option<Skin>,
    /// Optional morph block.
    pub morph: Option<Morph>,
    /// Optional sub-item event script.
    pub script: Option<Script>,
}
impl Model {
    /// Encode the skinned descriptor target array, or return an empty target.
    pub fn skin_target(&self) -> Result<Vec<u8>> {
        if let Some(Some(a)) = self
            .geo
            .get(self.layout.skin_file_id)
            .map(|d| d.positions.as_ref())
        {
            pack_values(&a.values, a.quant)
        } else {
            Ok(Vec::new())
        }
    }
}
/// Distinguish body and sub-item roots by the second section version.
pub fn is_body(data: &[u8]) -> Result<bool> {
    let r = R(data);
    Ok(r.w(0)? == 32 && r.w(r.w(4)?)? != 0x5bbc61)
}
/// Decode a body or sub-item into editable structs without retaining source offsets.
pub fn decode(data: &[u8]) -> Result<Model> {
    let r = R(data);
    let body = is_body(data)?;
    let (textures, layout, geo, skin, morph, script) = if body {
        if r.bytes(20, 12)? != [0; 12] || r.w(0)? != 32 {
            return Err(bad("unsupported body root"));
        }
        (r.w(0)?, r.w(4)?, r.w(8)?, r.w(12)?, r.w(16)?, 0)
    } else {
        if r.bytes(16, 16)? != [0; 16] || r.w(0)? != 32 {
            return Err(bad("unsupported sub-item root"));
        }
        (0, r.w(0)?, r.w(4)?, 0, r.w(8)?, r.w(12)?)
    };
    let mut m = Model {
        textures: if textures > 0 {
            Some(decode_textures(data, textures)?)
        } else {
            None
        },
        layout: decode_layout(&r, layout)?,
        geo: decode_geo(&r, geo)?,
        skin: None,
        morph: None,
        script: if script > 0 {
            Some(decode_script(data, script)?)
        } else {
            None
        },
    };
    if skin > 0 {
        let target = m.skin_target()?;
        let mut padded = target;
        padded.resize(align(padded.len(), 32), 0);
        m.skin = Some(decode_skin(&r, skin, &padded)?);
    }
    if morph > 0 {
        m.morph = Some(decode_morph(&r, morph, &m)?);
    }
    Ok(m)
}
/// Rebuild a decoded model, regenerating all offsets, copies and work buffers.
pub fn encode(m: &Model) -> Result<Vec<u8>> {
    let mut sections = Vec::new();
    if let Some(t) = &m.textures {
        sections.push(Some(encode_textures(t)?));
    }
    sections.push(Some(encode_layout(&m.layout)));
    sections.push(Some(encode_geo(&m.geo)?));
    if m.textures.is_some() {
        sections.push(
            m.skin
                .as_ref()
                .map(|s| encode_skin(s, &m.skin_target()?))
                .transpose()?,
        );
    }
    sections.push(m.morph.as_ref().map(|v| encode_morph(v, m)).transpose()?);
    if m.textures.is_none() {
        sections.push(m.script.as_ref().map(encode_script));
    }
    let mut w = W::default();
    w.zero(32);
    for (i, section) in sections.iter().enumerate() {
        if let Some(bytes) = section {
            let p = w.a(32);
            w.pw(4 * i, p);
            w.bytes(bytes);
        }
    }
    w.a(4);
    Ok(w.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_component_ranges() {
        assert_eq!(
            pack_values(&[vec![-32768.0, 32767.0]], 0x30).unwrap(),
            vec![0x80, 0, 0x7f, 0xff]
        );
        assert!(pack_values(&[vec![32768.0]], 0x30).is_err());
        assert!(pack_values(&[vec![-1.0]], 0).is_err());
        assert!(pack_values(&[vec![0.5]], 0x30).is_err());
        assert!(pack_values(&[vec![f64::NAN]], 0x40).is_err());
        assert!(pack_values(&[vec![f64::MAX]], 0x40).is_err());
    }
    #[test]
    fn fifo_roundtrip() {
        let commands = vec![
            Command::Bp(0x12345678),
            Command::Cp(3, 42),
            Command::Nop(2),
            Command::Primitive {
                op: 0x90,
                vertices: vec![vec![1, 256], vec![2, 257], vec![3, 258]],
            },
        ];
        let widths = vec![1, 2];
        let bytes = encode_display_list(&commands, &widths).unwrap();
        assert_eq!(
            decode_display_list(&bytes, 0, bytes.len(), &widths).unwrap(),
            commands
        );
        assert!(
            encode_display_list(
                &[Command::Primitive {
                    op: 0x90,
                    vertices: vec![vec![256, 0]]
                }],
                &widths
            )
            .is_err()
        );
    }
    #[test]
    fn cache_collision() {
        let s = Skin {
            pos_nrm_shift: 10,
            pad8: 0,
            bzero: [0, 32],
            flush: vec![],
            sk1: vec![Sk1 {
                bone: 0,
                first: 0,
                count: 3,
                source_extra: 0,
            }],
            sk2: vec![],
            acc: vec![],
        };
        assert!(skin_cache_ranges(&s, &[0; 96]).is_err());
    }
    #[test]
    fn event_script() {
        let s = Script {
            entries: vec![ScriptEntry {
                duration: 3,
                keys: vec![[2, 3, 255]],
            }],
            rows: vec![vec![0, 255], vec![1]],
        };
        let b = encode_script(&s);
        assert_eq!(decode_script(&b, 0).unwrap(), s);
    }
}
