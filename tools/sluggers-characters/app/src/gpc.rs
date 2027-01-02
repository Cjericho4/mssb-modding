//! The model files of Mario Superstar Baseball: bodies and hand files. Reading takes what the converter needs as a pattern,
//! writing gives complete files in the layout of the originals.
use crate::bytes::*;
use crate::fail::*;

const ACTOR: usize = 0x007B7960;
const GEO: usize = 0x005BBC61;

/// Rows of whole numbers; `packed` = kind of number and bits after the point.
#[derive(Clone, Debug, Default)]
pub struct Array {
    pub packed: u8,
    pub width: usize,
    pub rows: Vec<Vec<i32>>,
}
impl Array {
    pub fn shift(&self) -> u32 {
        (self.packed & 15) as u32
    }
    /// Row `i` as fractions.
    pub fn row(&self, i: usize) -> Vec<f64> {
        self.rows[i].iter().map(|x| *x as f64 / (1u32 << self.shift()) as f64).collect()
    }
    fn size(packed: u8) -> usize {
        if packed >> 4 < 2 { 1 } else { 2 }
    }
    fn read(b: &[u8], o: usize, n: usize, width: usize, packed: u8) -> Res<Array> {
        if packed >> 4 > 3 {
            return fault(format!("number format {packed:02x} in a model"));
        }
        let z = Self::size(packed);
        let one = |p: usize| match packed >> 4 {
            0 => b[p] as i32,
            1 => b[p] as i8 as i32,
            2 => u16be(b, p) as i32,
            _ => i16be(b, p) as i32,
        };
        Ok(Array { packed, width, rows: (0..n).map(|i| (0..width).map(|j| one(o + (i * width + j) * z)).collect()).collect() })
    }
    fn bytes(&self) -> Vec<u8> {
        let mut o = Vec::new();
        for x in self.rows.iter().flatten() {
            if Self::size(self.packed) == 1 { o.push(*x as u8) } else { o.extend((*x as u16).to_be_bytes()) }
        }
        o
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Nothing(usize),
    Bp(u32),
    Cp(u8, u32),
    /// Primitive and its corners: one index per attribute in use.
    Draw(u8, Vec<Vec<u32>>),
}
#[derive(Clone, Debug)]
pub struct State {
    pub id: u8,
    pub pad8: u8,
    pub pad16: u16,
    pub setting: u32,
    pub commands: Option<Vec<Cmd>>,
}
impl State {
    pub fn new(id: u8, setting: u32) -> State {
        State { id, pad8: 0, pad16: 0, setting, commands: None }
    }
}
#[derive(Clone, Debug)]
pub struct Normals {
    pub ambient: u32,
    pub array: Array,
    /// Stored together with the points.
    pub joined: bool,
}
#[derive(Clone, Debug)]
pub struct Shape {
    pub name: String,
    pub pad8: u8,
    pub pad16: u16,
    pub bounds: [f64; 6],
    pub points: Array,
    pub colours: Option<(u8, u8, Vec<Vec<u8>>)>,
    pub uv: Vec<Array>,
    pub normals: Option<Normals>,
    pub states: Vec<State>,
    pub palette: Option<(String, bool)>,
}
#[derive(Clone, Debug)]
pub struct Bone {
    pub id: u16,
    pub parent: Option<usize>,
    pub previous: Option<usize>,
    pub next: Option<usize>,
    pub child: Option<usize>,
    pub mesh: u16,
    pub inherit: u8,
    pub priority: u8,
    /// Kind, then scale, turn and place.
    pub control: Option<(u8, [f64; 12])>,
}
#[derive(Clone, Debug)]
pub struct Layout {
    pub actor: u16,
    pub root: usize,
    pub skin: u16,
    pub pad: u16,
    pub name: String,
    pub bones: Vec<Bone>,
}
impl Layout {
    /// The order in which the game lists the bones: down the tree, then sideways.
    pub fn order(&self) -> Vec<usize> {
        let mut out = vec![];
        let mut stack = vec![self.root];
        while let Some(i) = stack.pop() {
            out.push(i);
            stack.extend(self.bones[i].next);
            stack.extend(self.bones[i].child);
        }
        out
    }
}
/// A picture in its packed form. All of ours are CMPR.
#[derive(Clone, Debug)]
pub struct Tex {
    pub w: usize,
    pub h: usize,
    /// The console's number for how the pixels are stored: 14 packed, 2 grey and how solid, four bits each.
    pub kind: usize,
    pub data: Vec<u8>,
}
#[derive(Clone, Debug, Default)]
pub struct Skin {
    pub shift: u8,
    pub pad8: u8,
    /// (bone, number of points, first point)
    pub one: Vec<(usize, usize, usize)>,
    /// (two bones, first point, weights)
    pub two: Vec<([usize; 2], usize, Vec<[u8; 2]>)>,
    /// (bone, points, weights)
    pub more: Vec<(usize, Vec<usize>, Vec<u8>)>,
}
/// One moving part of a hand file: which points, and where they are in every shape.
#[derive(Clone, Debug)]
pub struct Target {
    pub runs: Vec<(usize, usize)>,
    pub shapes: Vec<Vec<[i32; 3]>>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub length: usize,
    /// (time and flags, strength, shape)
    pub keys: Vec<(usize, u8, u8)>,
}
#[derive(Clone, Debug, Default)]
pub struct Script {
    pub entries: Vec<Entry>,
    pub rows: Vec<Vec<i8>>,
}

// ---- reading ----

pub fn read_layout(b: &[u8], base: usize) -> Res<Layout> {
    if at(b, base) != ACTOR {
        return fault("unknown skeleton version");
    }
    let n = u16be(b, base + 6) as usize;
    let link = |p: usize| (p != 0).then(|| (p - 0x20) / 0x1C);
    let mut end = 0x20 + 0x1C * n;
    let mut bones = vec![];
    for i in 0..n {
        let o = base + 0x20 + 0x1C * i;
        let c = at(b, o);
        let control = (c != 0).then(|| {
            end = end.max(c + 0x34);
            (b[base + c], std::array::from_fn(|k| f32be(b, base + c + 4 + 4 * k)))
        });
        bones.push(Bone {
            previous: link(at(b, o + 4)),
            next: link(at(b, o + 8)),
            parent: link(at(b, o + 12)),
            child: link(at(b, o + 16)),
            mesh: u16be(b, o + 20),
            id: u16be(b, o + 22),
            inherit: b[o + 24],
            priority: b[o + 25],
            control,
        });
    }
    Ok(Layout { actor: u16be(b, base + 4), root: link(at(b, base + 12)).unwrap_or(0), skin: u16be(b, base + 20), pad: u16be(b, base + 22), name: text(b, base + end), bones })
}
fn text(b: &[u8], o: usize) -> String {
    b[o..].iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
}
fn latin(s: &str) -> Vec<u8> {
    s.chars().map(|c| c as u8).chain([0]).collect()
}
/// Bytes per index of the 16 attributes in a corner (0 = not there).
fn widths(vcd: u32) -> [usize; 16] {
    std::array::from_fn(|k| [0, 0, 1, 2][(vcd >> (2 * k) & 3) as usize])
}

pub fn read_shapes(b: &[u8], base: usize) -> Res<Vec<Shape>> {
    if at(b, base) != GEO {
        return fault("unknown mesh version");
    }
    let (n, table) = (at(b, base + 12), at(b, base + 16));
    (0..n)
        .map(|i| {
            let mut s = read_shape(b, base + at(b, base + table + 8 * i))?;
            s.name = text(b, base + at(b, base + table + 8 * i + 4));
            Ok(s)
        })
        .collect()
}
fn read_shape(b: &[u8], l: usize) -> Res<Shape> {
    let [pos, colour, tex, light, draw] = [0, 4, 8, 12, 16].map(|k| at(b, l + k));
    let array = |h: usize, width: usize| Array::read(b, l + at(b, h), u16be(b, h + 4) as usize, width, b[h + 6]);
    let points = array(l + pos, b[l + pos + 7] as usize)?;
    let mut s = Shape {
        name: String::new(),
        pad8: b[l + 21],
        pad16: u16be(b, l + 22),
        bounds: std::array::from_fn(|k| f32be(b, l + 28 + 4 * k)),
        points,
        colours: None,
        uv: vec![],
        normals: None,
        states: vec![],
        palette: None,
    };
    if colour != 0 {
        let h = l + colour;
        let size = [2, 3, 4, 2, 3, 4][(b[h + 6] >> 4) as usize];
        let from = l + at(b, h);
        s.colours = Some((b[h + 6], b[h + 7], (0..u16be(b, h + 4) as usize).map(|i| b[from + size * i..from + size * (i + 1)].to_vec()).collect()));
    }
    let mut named = None;
    if tex != 0 {
        for j in 0..b[l + 20] as usize {
            let h = l + tex + 16 * j;
            s.uv.push(array(h, b[h + 7] as usize)?);
            named = Some(at(b, h + 8));
        }
    }
    if light != 0 {
        let h = l + light;
        let joined = b[h + 7] == 6;
        let array = if joined { Array { packed: b[h + 6], width: 6, rows: vec![] } } else { array(h, b[h + 7] as usize)? };
        s.normals = Some(Normals { ambient: u32be(b, h + 8), array, joined });
    }
    if draw != 0 {
        let h = l + draw;
        let (bank, states, n) = (at(b, h), at(b, h + 4), u16be(b, h + 8) as usize);
        let (mut vcd, mut end, mut second) = (0, bank, bank);
        for j in 0..n {
            let o = l + states + 16 * j;
            let (from, size) = (at(b, o + 8), at(b, o + 12));
            let mut st = State { id: b[o], pad8: b[o + 1], pad16: u16be(b, o + 2), setting: u32be(b, o + 4), commands: None };
            if st.id == 2 {
                vcd = st.setting;
            }
            if from != 0 {
                st.commands = Some(read_list(&b[l + from..l + from + size], &widths(vcd))?);
                end = end.max(from + size);
                if st.id == 2 {
                    second += size;
                }
            }
            s.states.push(st);
        }
        if let Some(p) = named {
            s.palette = Some((text(b, l + end), p != second));
        }
    }
    Ok(s)
}
fn read_list(d: &[u8], widths: &[usize; 16]) -> Res<Vec<Cmd>> {
    let (mut o, mut out) = (0, vec![]);
    while o < d.len() {
        match d[o] {
            0 => {
                let n = d[o..].iter().take_while(|x| **x == 0).count();
                out.push(Cmd::Nothing(n));
                o += n;
            }
            0x61 => {
                out.push(Cmd::Bp(u32be(d, o + 1)));
                o += 5;
            }
            0x08 => {
                out.push(Cmd::Cp(d[o + 1], u32be(d, o + 2)));
                o += 6;
            }
            op @ 0x80.. => {
                let n = u16be(d, o + 1) as usize;
                o += 3;
                let mut v = Vec::with_capacity(n);
                for _ in 0..n {
                    let mut c = vec![];
                    for w in widths.iter().filter(|w| **w > 0) {
                        c.push(if *w == 1 { d[o] as u32 } else { u16be(d, o) as u32 });
                        o += w;
                    }
                    v.push(c);
                }
                out.push(Cmd::Draw(op, v));
            }
            op => return fault(format!("draw command {op:02x}")),
        }
    }
    if let Some(Cmd::Nothing(n)) = out.last()
        && align(d.len() - n, 32) == d.len()
    {
        out.pop();
    }
    Ok(out)
}

/// The parts of a stock body that serve as a pattern: layout, meshes, and the skin's two format bytes.
pub struct Body {
    pub layout: Layout,
    pub shapes: Vec<Shape>,
    pub skin: Skin,
}
pub fn read_body(b: &[u8]) -> Res<Body> {
    let [_, layout, geo, skin] = [0, 4, 8, 12].map(|o| at(b, o));
    Ok(Body {
        layout: read_layout(b, layout)?,
        shapes: read_shapes(b, geo)?,
        skin: if skin == 0 { Skin::default() } else { Skin { shift: b[skin + 6], pad8: b[skin + 7], ..Default::default() } },
    })
}
/// (width, height, place of the data) of a body's pictures.
pub fn pictures(b: &[u8]) -> Vec<(usize, usize, usize)> {
    let t = at(b, 0);
    (0..u16be(b, t) as usize)
        .map(|i| {
            let o = t + 4 + 0x20 * i;
            (u16be(b, o + 10) as usize, u16be(b, o + 8) as usize, t + at(b, o))
        })
        .collect()
}
/// Weights of every point of a body's bending mesh: (place in the game's bone list, weight).
pub fn weights(b: &[u8], points: usize) -> Vec<Vec<(usize, f64)>> {
    let k = at(b, 12);
    let (one, two, more) = (u16be(b, k) as usize, u16be(b, k + 2) as usize, u16be(b, k + 4) as usize);
    let [p1, p2, p3] = [8, 12, 16].map(|o| k + at(b, k + o));
    let mut w = vec![vec![]; points];
    for i in 0..one {
        let o = p1 + 0x40 * i + 0x30;
        let first = (at(b, o + 4) + b[o + 12] as usize) / 12;
        (first..first + u16be(b, o + 10) as usize).for_each(|p| w[p].push((u16be(b, o + 8) as usize, 255.0)));
    }
    for i in 0..two {
        let o = p2 + 0x74 * i + 0x60;
        let (first, from) = ((at(b, o + 8) + b[o + 18] as usize) / 12, k + at(b, o + 4));
        for j in 0..u16be(b, o + 16) as usize {
            w[first + j].push((u16be(b, o + 12) as usize, b[from + 2 * j] as f64));
            w[first + j].push((u16be(b, o + 14) as usize, b[from + 2 * j + 1] as f64));
        }
    }
    for i in 0..more {
        let o = p3 + 0x44 * i + 0x30;
        for j in 0..u16be(b, o + 18) as usize {
            w[u16be(b, k + at(b, o + 4) + 2 * j) as usize].push((u16be(b, o + 16) as usize, b[k + at(b, o + 12) + j] as f64));
        }
    }
    for p in &mut w {
        let total: f64 = p.iter().map(|x| x.1).sum();
        p.iter_mut().for_each(|x| x.1 /= total);
    }
    w
}

/// A stock hand file: its one mesh, and the first moving part with its shapes.
pub struct HandFile {
    pub layout: Layout,
    pub shape: Shape,
    pub target: Target,
}
pub fn read_hand(b: &[u8]) -> Res<HandFile> {
    let [layout, geo, m] = [0, 4, 8].map(|o| at(b, o));
    let shape = read_shapes(b, geo)?.swap_remove(0);
    let g = m + at(b, m + 8);
    let (shapes, first) = (u16be(b, g) as usize, m + at(b, g + 8));
    let (width, size) = (b[first + 6] as usize, b[first + 7] as usize);
    if width != 3 || size != 2 {
        return fault("unknown form of a hand file");
    }
    let (mut runs, mut o) = (vec![], m + at(b, first + 8));
    while u16be(b, o + 2) != 0 {
        runs.push((u16be(b, o) as usize, u16be(b, o + 2) as usize));
        o += 4;
    }
    let n = at(b, first);
    let one = |s: usize| {
        let p = m + at(b, first + 12 + 4 * s);
        (0..n).map(|i| [0, 2, 4].map(|k| i16be(b, p + 6 * i + k) as i32)).collect()
    };
    Ok(HandFile { layout: read_layout(b, layout)?, shape, target: Target { runs, shapes: (0..shapes).map(one).collect() } })
}

// ---- writing ----

pub fn write_pictures(list: &[Tex]) -> Vec<u8> {
    let mut o = Out::default();
    o.h(list.len()).h(0);
    let table = o.zeros(0x20 * list.len());
    for (i, t) in list.iter().enumerate() {
        let from = o.align(32);
        o.bytes(&t.data);
        let mut h = Out::default();
        h.w(from).w(0).h(t.h).h(t.w).w(0x01010101).w(0).w(t.kind).zeros(8);
        o.put(table + 0x20 * i, &h.0);
    }
    o.0
}
fn write_layout(l: &Layout) -> Vec<u8> {
    let n = l.bones.len();
    let controls = l.bones.iter().filter(|b| b.control.is_some()).count();
    let mut o = Out::default();
    // the maker of the game's tools counted 0x44 bytes per control but wrote 0x34
    o.w(ACTOR).h(l.actor as usize).h(n).w(0xC).w(0x20 + 0x1C * l.root).w(0x20 + 0x1C * n + controls * 0x44).h(l.skin as usize).h(l.pad as usize).w(0).w(0);
    let link = |i: Option<usize>| i.map_or(0, |i| 0x20 + 0x1C * i);
    let mut at = 0x20 + 0x1C * n;
    for b in &l.bones {
        o.w(if b.control.is_some() { at } else { 0 }).w(link(b.previous)).w(link(b.next)).w(link(b.parent)).w(link(b.child));
        o.h(b.mesh as usize).h(b.id as usize).b(b.inherit as usize).b(b.priority as usize).h(0);
        at += if b.control.is_some() { 0x34 } else { 0 };
    }
    for (kind, v) in l.bones.iter().filter_map(|b| b.control) {
        o.b(kind as usize).b(0).h(0);
        v.iter().for_each(|x| {
            o.f(*x);
        });
    }
    o.bytes(&latin(&l.name));
    o.0
}
fn write_list(cmds: &[Cmd], w: &[usize; 16]) -> Res<Vec<u8>> {
    let mut o = Out::default();
    let used: Vec<usize> = w.iter().copied().filter(|w| *w > 0).collect();
    for c in cmds {
        match c {
            Cmd::Nothing(n) => {
                o.zeros(*n);
            }
            Cmd::Bp(v) => {
                o.b(0x61).w(*v as usize);
            }
            Cmd::Cp(r, v) => {
                o.b(8).b(*r as usize).w(*v as usize);
            }
            Cmd::Draw(op, corners) => {
                o.b(*op as usize).h(corners.len());
                for c in corners {
                    if c.len() != used.len() {
                        return fault("a corner does not fit its description");
                    }
                    for (x, w) in c.iter().zip(&used) {
                        if *x >= 1 << (8 * w) {
                            return fault("an index does not fit its description");
                        }
                        if *w == 1 {
                            o.b(*x as usize)
                        } else {
                            o.h(*x as usize)
                        };
                    }
                }
            }
        }
    }
    o.align(32);
    Ok(o.0)
}
fn write_shapes(shapes: &[Shape]) -> Res<Vec<u8>> {
    let mut o = Out::default();
    o.w(GEO).w(0).w(0).w(shapes.len()).w(0x14);
    let table = o.zeros(8 * shapes.len());
    for (i, s) in shapes.iter().enumerate() {
        let at = o.align(4);
        o.put32(table + 8 * i, at);
        write_shape(&mut o, s)?;
    }
    o.align(4);
    for (i, s) in shapes.iter().enumerate() {
        let at = o.bytes(&latin(&s.name));
        o.put32(table + 8 * i + 4, at);
    }
    Ok(o.0)
}
fn write_shape(o: &mut Out, s: &Shape) -> Res<()> {
    let l = o.len();
    o.w(0).w(0).w(0).w(0).w(0).b(s.uv.len()).b(s.pad8 as usize).h(s.pad16 as usize).w(0);
    s.bounds.iter().for_each(|x| {
        o.f(*x);
    });
    let header = |o: &mut Out, n: usize, packed: u8, width: usize| {
        let h = o.len();
        o.w(0).h(n).b(packed as usize).b(width);
        h
    };
    let h = header(o, s.points.rows.len(), s.points.packed, s.points.width);
    o.put32(l, h - l);
    let joined = s.points.width == 6;
    if joined {
        o.align(32);
    }
    let points = o.bytes(&s.points.bytes());
    if joined {
        o.align(32);
    }
    o.put32(h, points - l);
    o.align(4);
    if let Some((packed, width, rows)) = &s.colours {
        let h = header(o, rows.len(), *packed, *width as usize);
        o.put32(l + 4, h - l);
        let at = o.bytes(&rows.concat());
        o.put32(h, at - l);
        o.align(4);
    }
    let uv = o.len();
    if !s.uv.is_empty() {
        o.zeros(16 * s.uv.len());
        o.put32(l + 8, uv - l);
        for (j, a) in s.uv.iter().enumerate() {
            let at = o.bytes(&a.bytes());
            let mut h = Out::default();
            h.w(at - l).h(a.rows.len()).b(a.packed as usize).b(a.width);
            o.put(uv + 16 * j, &h.0);
            o.align(4);
        }
    }
    if let Some(n) = &s.normals {
        let count = if n.joined { s.points.rows.len() } else { n.array.rows.len() };
        let h = header(o, count, n.array.packed, n.array.width);
        o.w(n.ambient as usize);
        if n.joined {
            o.put32(h, points + 6 - l);
        } else {
            let at = o.bytes(&n.array.bytes());
            o.put32(h, at - l);
            o.align(4);
        }
        o.put32(l + 12, h - l);
    }
    let d = o.len();
    o.w(0).w(0).h(s.states.len()).h(0);
    o.put32(l + 16, d - l);
    let table = o.zeros(16 * s.states.len());
    o.put32(d + 4, table - l);
    let (mut vcd, mut bank, mut second) = (0, None, 0);
    for (j, st) in s.states.iter().enumerate() {
        if st.id == 2 {
            vcd = st.setting;
        }
        let (mut from, mut size) = (0, 0);
        if let Some(c) = &st.commands {
            let b = write_list(c, &widths(vcd))?;
            from = o.align(32) - l;
            size = b.len();
            o.bytes(&b);
            bank.get_or_insert(from);
            second += if st.id == 2 { size } else { 0 };
        }
        let mut h = Out::default();
        h.b(st.id as usize).b(st.pad8 as usize).h(st.pad16 as usize).w(st.setting as usize).w(from).w(size);
        o.put(table + 16 * j, &h.0);
    }
    let bank = bank.unwrap_or(o.len() - l);
    o.put32(d, bank);
    if let Some((name, at_end)) = &s.palette {
        let p = if *at_end { o.len() - l } else { bank + second };
        o.bytes(&latin(name));
        for j in 0..s.uv.len() {
            o.put32(uv + 16 * j + 8, p);
        }
    }
    Ok(())
}

/// The points that only the "more" lists write have to start from zero, and lines of memory written by two kinds of lists have to be
/// flushed. -> (first byte, size), points to flush
fn cache_ranges(s: &Skin, count: usize) -> Res<((usize, usize), Vec<usize>)> {
    let mut covered = vec![false; count];
    s.one.iter().for_each(|x| covered[x.2..x.2 + x.1].fill(true));
    s.two.iter().for_each(|x| covered[x.1..x.1 + x.2.len()].fill(true));
    let mut points: Vec<usize> = s.more.iter().flat_map(|m| m.1.iter().copied()).collect();
    points.sort_unstable();
    points.dedup();
    let lines = |v: usize| 12 * v / 32..=(12 * v + 11) / 32;
    let only: Vec<usize> = points.iter().copied().filter(|v| !covered[*v]).collect();
    let range = match (only.first(), only.last()) {
        (Some(a), Some(z)) => (12 * a, align(12 * (z + 1), 32) - 12 * a / 32 * 32),
        _ => (0, 0),
    };
    let cleared: Vec<usize> = (0..range.1.div_ceil(32)).map(|k| (range.0 + 32 * k) / 32).collect();
    if (0..count).any(|v| covered[v] && lines(v).any(|l| cleared.contains(&l))) {
        return fault("two kinds of weight lists share a line of memory");
    }
    let mut flush: Vec<usize> = points.iter().filter(|v| covered[**v]).flat_map(|v| lines(*v)).collect();
    flush.sort_unstable();
    flush.dedup();
    Ok((range, flush.into_iter().map(|l| (32 * l).div_ceil(12)).collect()))
}
fn write_skin(s: &Skin, target: &[u8]) -> Res<Vec<u8>> {
    let mut o = Out::default();
    let (zero, flush) = cache_ranges(s, target.len() / 12)?;
    o.h(s.one.len()).h(s.two.len()).h(s.more.len()).b(s.shift as usize).b(s.pad8 as usize).w(0).w(0).w(0).w(zero.0).w(zero.1).w(0).w(flush.len());
    let tables = [o.zeros(0x40 * s.one.len()), o.zeros(0x74 * s.two.len()), o.zeros(0x44 * s.more.len())];
    for (k, n) in [s.one.len(), s.two.len(), s.more.len()].into_iter().enumerate() {
        o.put32(8 + 4 * k, if n > 0 { tables[k] } else { 0 });
    }
    let copy = |o: &mut Out, first: usize, n: usize| {
        o.align(32);
        let (dst, skip) = (12 * first / 32 * 32, 12 * first % 32);
        let span = align(skip + 12 * n, 32);
        let mut b = target[dst..target.len().min(dst + span)].to_vec();
        b.resize(span, 0);
        (dst, skip, o.bytes(&b))
    };
    let one: Vec<_> = s.one.iter().map(|x| copy(&mut o, x.2, x.1)).collect();
    let two: Vec<_> = s.two.iter().map(|x| copy(&mut o, x.1, x.2.len())).collect();
    if !flush.is_empty() {
        let at = o.align(32);
        o.put32(0x1C, at);
        flush.iter().for_each(|v| {
            o.h(*v);
        });
    }
    for (i, (x, (dst, skip, from))) in s.one.iter().zip(one).enumerate() {
        let mut h = Out::default();
        h.w(from).w(dst).h(x.0).h(x.1).b(skip).b(0).h(0);
        o.put(tables[0] + 0x40 * i + 0x30, &h.0);
    }
    for (i, (x, (dst, skip, from))) in s.two.iter().zip(two).enumerate() {
        let w = o.align(32);
        o.bytes(&x.2.concat());
        let mut h = Out::default();
        h.w(from).w(w).w(dst).h(x.0[0]).h(x.0[1]).h(x.2.len()).b(skip).b(0);
        o.put(tables[1] + 0x74 * i + 0x60, &h.0);
    }
    for (i, (bone, points, weights)) in s.more.iter().enumerate() {
        let from = o.align(32);
        points.iter().for_each(|v| {
            o.bytes(&target[12 * v..12 * v + 12]);
        });
        let list = o.align(32);
        points.iter().for_each(|v| {
            o.h(*v);
        });
        let w = o.align(32);
        o.bytes(weights);
        let mut h = Out::default();
        h.w(from).w(list).w(0).w(w).h(*bone).h(points.len());
        o.put(tables[2] + 0x44 * i + 0x30, &h.0);
    }
    o.align(32);
    Ok(o.0)
}

/// Header words, then the sections, each from a fresh line.
fn join(sections: &[Vec<u8>]) -> Vec<u8> {
    let mut o = Out::default();
    o.zeros(0x20);
    for (i, s) in sections.iter().enumerate() {
        if !s.is_empty() {
            let at = o.align(32);
            o.put32(4 * i, at);
            o.bytes(s);
        }
    }
    o.align(4);
    o.0
}
pub fn write_body(pictures: &[u8], layout: &Layout, shapes: &[Shape], skin: &Skin) -> Res<Vec<u8>> {
    let target = shapes[layout.skin as usize].points.bytes();
    Ok(join(&[pictures.to_vec(), write_layout(layout), write_shapes(shapes)?, write_skin(skin, &target)?]))
}
/// A hand file: one mesh, its moving parts and its script. Equal shapes of a part are stored once.
pub fn write_hand(layout: &Layout, shape: &Shape, shapes: usize, targets: &[Target], script: &Script) -> Res<Vec<u8>> {
    let mut o = Out::default();
    o.h(4).h(1).h(1).h(0).w(0).w(0).w(0);
    let array = o.zeros(16);
    let group = o.zeros(12);
    o.put32(8, group);
    o.put32(12, array);
    let step = 12 + 4 * shapes;
    let first = o.zeros(step * targets.len());
    let mut h = Out::default();
    h.h(shapes).h(targets.len()).w(step).w(first);
    o.put(group, &h.0);
    let mut points = shape.points.clone();
    let mut runs = vec![];
    for t in targets {
        runs.push(o.len());
        for (a, n) in &t.runs {
            o.h(*a).h(*n);
        }
        o.w(0);
    }
    for (i, t) in targets.iter().enumerate() {
        let r = first + step * i;
        let mut h = Out::default();
        h.w(t.runs.iter().map(|r| r.1).sum()).b(0).b(1).b(3).b(2).w(runs[i]);
        o.put(r, &h.0);
        let mut seen: Vec<(Vec<u8>, usize)> = vec![];
        for (k, s) in t.shapes.iter().enumerate() {
            let d: Vec<u8> = s.iter().flatten().flat_map(|x| (*x as i16).to_be_bytes()).collect();
            let at = seen.iter().find(|x| x.0 == d).map(|x| x.1).unwrap_or_else(|| {
                let at = o.bytes(&d);
                seen.push((d, at));
                at
            });
            o.put32(r + 12 + 4 * k, at);
        }
        let mut n = 0;
        for (a, len) in &t.runs {
            for j in 0..*len {
                points.rows[a + j] = t.shapes[0][n].to_vec();
                n += 1;
            }
        }
    }
    let work = o.align(32);
    o.bytes(&points.bytes());
    let mut h = Out::default();
    h.h(0).b(1).b(0x32).w(0).w(0).w(work);
    o.put(array, &h.0);
    Ok(join(&[write_layout(layout), write_shapes(std::slice::from_ref(shape))?, o.0, write_script(script)]))
}
fn write_script(s: &Script) -> Vec<u8> {
    let mut o = Out::default();
    o.w(s.entries.len()).w(0).w(0).w(s.rows.len());
    s.rows.iter().for_each(|r| {
        o.w(r.len());
    });
    let entries = o.zeros(4 * s.entries.len());
    let rows = o.zeros(4 * s.rows.len());
    o.put32(4, entries);
    o.put32(8, rows);
    for (i, e) in s.entries.iter().enumerate() {
        let at = o.len();
        o.put32(entries + 4 * i, at);
        o.h(e.length).h(e.keys.len());
        for (t, w, k) in &e.keys {
            o.h(*t).b(*w as usize).b(*k as usize);
        }
    }
    for (i, r) in s.rows.iter().enumerate() {
        let at = o.bytes(&r.iter().map(|x| *x as u8).collect::<Vec<_>>());
        o.put32(rows + 4 * i, at);
    }
    o.align(4);
    o.0
}

/// How much memory the game takes for one player with this body.
pub fn workspace(l: &Layout, shapes: &[Shape]) -> usize {
    let a = |x: usize| align(x, 32);
    let n = l.bones.len();
    let one = |s: &Shape| {
        let parts = 1 + usize::from(s.colours.is_some()) + usize::from(s.normals.is_some()) + usize::from(!s.states.is_empty());
        0x80 + 0x20 * parts + a(0x10 * s.uv.len())
    };
    let lit = usize::from(shapes[l.skin as usize].normals.is_some());
    let drawn: usize = l.bones.iter().filter(|b| (b.mesh as usize) < shapes.len()).map(|b| one(&shapes[b.mesh as usize])).sum();
    0xA0 + a(4 * n) + (3 + lit) * a(0x30 * n) + 0x160 * n + one(&shapes[l.skin as usize]) + drawn
}
