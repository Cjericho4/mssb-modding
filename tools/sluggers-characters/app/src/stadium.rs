//! Turns a stadium of Mario Super Sluggers into the file of Mario Stadium in Mario Superstar Baseball.
use crate::baseball::Disc;
use crate::bytes::*;
use crate::fail::*;
use crate::make::Say;
use crate::num::V3;
use crate::pages::Face;
use crate::park::{self, Object, Part, Picture, Tri};
use crate::sight::{self, Place, Seen, Solid};
use crate::sluggers;
use crate::{ground, lzss, squeeze};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub struct Stadium {
    /// For the command line.
    pub id: &'static str,
    pub name: &'static str,
    /// The file with its music.
    pub music: &'static str,
    directory: usize,
    /// The file with the ground in the day.
    ground: usize,
    sun: bool,
    /// Grass as high as a player. It is drawn before the field behind it: its clear pixels must be left out, see `sight::skip_clear`. And it
    /// hides the drop spot, see `pack::marker`.
    pub tall_grass: bool,
    /// It has another model for the night. The ground and the music are the same.
    pub night: bool,
    /// What the menu shows on a page of its own.
    pub face: Face,
}
const fn stadium(id: &'static str, name: &'static str, music: &'static str, directory: usize, ground: usize, sun: bool) -> Stadium {
    // the pictures of the first nine follow each other, each in the day and at night
    let shot = if directory < 16 { Some(51 + 2 * (directory - 7)) } else { None };
    // Bowser Castle and Luigi's Mansion have the same model twice, the "night" of Bowser Jr. Playroom is a test, and Toy Field has none
    let night = matches!(directory, 7 | 9..=12 | 14);
    Stadium { id, name, music, directory, ground, sun, tall_grass: directory == 13, night, face: Face { shot, top: 0, night_top: 0, text: [""; 2] } }
}
impl Stadium {
    const fn shown(mut self, top: usize, text: [&'static str; 2]) -> Stadium {
        (self.face.top, self.face.night_top, self.face.text) = (top, top, text);
        self
    }
    const fn night_from(mut self, top: usize) -> Stadium {
        self.face.night_top = top;
        self
    }
    /// In Super Sluggers nobody can climb its fence, or parts of it: Wario City, Yoshi Park, Peach Ice Garden, Luigi's Mansion, Daisy Cruiser.
    pub fn smooth_fence(&self) -> bool {
        matches!(self.directory, 9..=11 | 13 | 14)
    }
    pub fn glowing_lines(&self) -> bool {
        self.directory == 13
    }
    /// How many of its objects, from the first, do not lean with the ship: the sky and the sea of Daisy Cruiser at night.
    fn level(&self, night: bool) -> usize {
        (night && self.directory == 14) as usize
    }
    /// Its model: the objects and their pictures.
    pub fn model(&self, disc: &sluggers::Disc, night: bool) -> Res<(Vec<Object>, Vec<u8>)> {
        let (objects, textures) = park::read(&disc.file(self.directory, night as usize)?, false)?;
        if !night || self.directory != 14 {
            return Ok((objects, textures));
        }
        // the night of Daisy Cruiser has its sky, the moon and the sea in a file of its own. They come first
        park::join(park::read(&disc.file(NIGHT_SKY.0, NIGHT_SKY.1)?, false)?, (objects, textures))
    }
}
const NIGHT_SKY: (usize, usize) = (137, 159);
/// The foul lines and batter's boxes of Luigi's Mansion are blue flames, a thing of their own. All other stadiums have them in their model.
const GLOWING_LINES: (usize, usize) = (137, 146);
/// One place in the menu of Super Sluggers: the first is there in the day, the second at night.
pub const PAIR: [&str; 2] = ["bowser-jr-playroom", "bowser-castle"];
pub const ALL: [Stadium; 10] = [
    stadium("mario-stadium", "Mario Stadium", "bgm_st_mario", 7, 3, true).shown(147, ["A big ball park by the harbor,", "with a lighthouse behind it."]),
    stadium("bowser-castle", "Bowser Castle", "bgm_st_koopa", 8, 3, false).shown(150, ["A fortress of stone", "between two volcanoes."]),
    stadium("wario-city", "Wario City", "bgm_st_wario_us", 9, 2, true).shown(53, ["Bright lights, a rainbow,", "and Wario on every wall."]),
    stadium("yoshi-park", "Yoshi Park", "bgm_st_yoshi", 10, 3, true).shown(27, ["An amusement park", "with a coaster overhead."]).night_from(195),
    stadium("peach-ice-garden", "Peach Ice Garden", "bgm_st_peach", 11, 3, false).shown(30, ["A royal ice rink", "in front of a stage."]),
    stadium("dk-jungle", "DK Jungle", "bgm_st_donkey", 12, 3, true).shown(100, ["A clearing", "deep in the jungle."]),
    stadium("luigis-mansion", "Luigi's Mansion", "bgm_st_luigi", 13, 2, false).shown(60, ["A haunted yard at full moon.", "Mind the tall grass."]),
    stadium("daisy-cruiser", "Daisy Cruiser", "bgm_st_daisy", 14, 3, true).shown(60, ["Play ball on deck,", "far out at sea."]),
    stadium("bowser-jr-playroom", "Bowser Jr. Playroom", "bgm_st_koopajr", 15, 3, false).shown(110, ["A room full of blocks", "and giant toys."]),
    stadium("toy-field", "Toy Field", "bgm_st_toy", 16, 2, false).shown(100, ["A field where everything", "is a toy."]),
];
/// Finds a stadium by its name. Only letters and digits count.
pub fn find(name: &str) -> Res<&'static Stadium> {
    let plain = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect::<String>();
    match ALL.iter().find(|s| plain(s.id) == plain(name)) {
        Some(s) => Ok(s),
        None => input(format!("There is no stadium {name:?} in Mario Super Sluggers. The stadiums are: {}.", ALL.map(|s| s.id).join(", "))),
    }
}

/// "all", "none", or names with commas. In the order of the list, each once.
pub fn pick(text: &str) -> Res<Vec<&'static Stadium>> {
    match text.trim().to_ascii_lowercase().as_str() {
        "all" => return Ok(ALL.iter().collect()),
        "none" => return Ok(vec![]),
        _ => {}
    }
    let chosen = text.split(',').filter(|t| !t.trim().is_empty()).map(find).collect::<Res<Vec<_>>>()?;
    if chosen.is_empty() {
        return input("Choose at least one stadium.");
    }
    Ok(ALL.iter().filter(|s| chosen.iter().any(|c| c.id == s.id)).collect())
}

/// The memory for a stadium's file, and for its packed form.
const MOST: usize = 2_500_000;
/// The hard limit is 971,840 bytes.
pub const MOST_PACKED: usize = 965_840;

/// A finished stadium.
pub struct Made {
    pub file: Vec<u8>,
    pub packed: Vec<u8>,
    /// Triangles of the park, and how many of them are left.
    pub triangles: (usize, usize),
    /// Quality of the worst picture in decibels. 99: nothing was changed.
    pub quality: f64,
    /// Pictures that lost half their size.
    pub halved: usize,
}

impl Made {
    /// Checksum over the file as it goes into the mod.
    pub fn digest(&self) -> String {
        sha(&self.packed)[..16].into()
    }
}

/// The stadium of Super Sluggers with everything that belongs to it.
fn laid_out(s: &Stadium, night: bool, new: &sluggers::Disc, as_before: bool) -> Res<(Vec<Object>, Vec<u8>)> {
    let (mut objects, mut textures) = s.model(new, night)?;
    if s.glowing_lines() && !as_before {
        // the last object: light on top of the finished field. `hazards::file` looks for it there
        (objects, textures) = park::join((objects, textures), park::read(&new.file(GLOWING_LINES.0, GLOWING_LINES.1)?, false)?)?;
    }
    park::raise_markings(&mut objects);
    if s.tall_grass {
        sight::skip_clear(&mut objects, &textures)?;
    }
    Ok((objects, textures))
}
/// The entry of a stadium for `data/seen.json`, see `sight::find`.
pub fn looked_at(s: &Stadium, night: bool, new: &sluggers::Disc, old: &Disc) -> Res<serde_json::Value> {
    let (objects, textures) = laid_out(s, night, new, false)?;
    let solids = sight::solids(&objects, &textures)?;
    Ok(sight::find(&objects, &solids, &sight::eyes(&old.cameras()?), true, &|_, _| true)?.1)
}
/// Makes the park, in the day or at night. `as_before`: with the ground as in version 2.2.0, see `ground::convert`. Toy Field differs, and
/// the stadiums with a `smooth_fence`.
pub fn make(s: &Stadium, night: bool, new: &sluggers::Disc, old: &Disc, as_before: bool, say: Say) -> Res<Made> {
    let tell = |m: &str| if say(0, 1, m) { Ok(()) } else { Err(Fail::Stopped) };
    tell("reading the stadium")?;
    let (objects, textures) = laid_out(s, night, new, as_before)?;
    let (ground, faces) = ground::convert(&new.file(s.directory, s.ground)?, as_before, s.smooth_fence() && !as_before)?;
    let solids = sight::solids(&objects, &textures)?;
    let eyes = sight::eyes(&old.cameras()?);
    let (mut seen, _) = sight::find(&objects, &solids, &eyes, false, &|i, n| say(1000 * i / n, 1000, "looking for what no camera sees"))?;
    // the ship leans, and then there is more to see of what stays level
    let level = s.level(night);
    seen.hidden.retain(|p| p.0 >= level);
    let bare = bare(&solids, &faces, &seen.hidden);
    if bare > 3 {
        return fault(format!("{bare} places of the field of {} would be black", s.name));
    }
    tell("writing the stadium")?;
    let shell = Shell::new(&objects, &seen, ground, &old.park()?, s.sun && !night, as_before, level)?;
    let mut made = fit(&shell, &textures, &seen, say)?;
    tell("checking the stadium")?;
    check(&objects, &seen.hidden, &made.file)?;
    made.triangles = (objects.iter().flat_map(|o| &o.parts).map(|p| p.tris.len()).sum(), shell.kept);
    Ok(made)
}

/// The file without its pictures.
struct Shell {
    sections: BTreeMap<usize, Vec<u8>>,
    used: BTreeSet<usize>,
    kept: usize,
}
impl Shell {
    fn new(objects: &[Object], seen: &Seen, ground: Vec<u8>, old: &[u8], sun: bool, as_before: bool, level: usize) -> Res<Shell> {
        // first the skies, then all else in the order of Super Sluggers
        let mut groups: Vec<((bool, usize, bool, bool), Vec<(&Part, Vec<Tri>)>)> = vec![];
        let (mut used, mut kept) = (BTreeSet::new(), 0);
        for sky in [true, false] {
            for (oi, o) in objects.iter().enumerate() {
                for (pi, p) in o.parts.iter().enumerate().filter(|p| o.sky(p.1) == sky) {
                    let tris: Vec<Tri> = p.tris.iter().enumerate().filter(|(ti, _)| !seen.hidden.contains(&(oi, pi, *ti))).map(|x| *x.1).collect();
                    if tris.is_empty() {
                        continue;
                    }
                    used.extend(p.pictures());
                    kept += tris.len();
                    let key = (sky, oi, o.far(p), o.coarse(p));
                    if groups.last().is_none_or(|g| g.0 != key) {
                        groups.push((key, vec![]));
                    }
                    groups.last_mut().unwrap().1.push((p, tris));
                }
            }
        }
        let Some(((_, oi, ..), parts)) = groups.first() else { return fault("a stadium without anything to draw") };
        // the game also wants a set of far objects. One triangle, which no bone shows, is enough
        let empty = park::convert(&objects[*oi], &[(parts[0].0, parts[0].1[..1].to_vec())], 200, as_before)?;
        let Some(empty) = empty.first() else { return fault("the first triangle of a stadium has no size") };
        let (mut names, mut made, mut flat) = (vec![], vec![], vec![]);
        for ((_, oi, ..), parts) in &groups {
            for m in park::convert(&objects[*oi], parts, 200, as_before)? {
                names.push(format!("o{oi}c{}", made.len()));
                flat.push(*oi < level);
                made.push(m);
            }
        }
        let bones: Vec<_> = made.iter().enumerate().map(|(i, m)| (i, m.shadow, m.place)).collect();
        let items: Vec<_> = names.into_iter().zip(&made).map(|(n, m)| (n, &m.data[..])).collect();
        let mut layout = park::actor(&bones, "stadium0.gpc");
        for (i, m) in made.iter().enumerate().filter(|(i, _)| flat[*i]) {
            // a mark for `lean` in loader/hazards, in the eight bytes at the end of the control that the game leaves alone: where it is,
            // first x, then 1000 more than y
            let end = 0x20 + 0x1C * made.len() + 0x34 * (i + 1);
            layout[end - 8..end - 4].copy_from_slice(&(m.place[0] as f32).to_be_bytes());
            layout[end - 4..end].copy_from_slice(&(m.place[1] as f32 + 1000.0).to_be_bytes());
        }
        let mut sections = BTreeMap::from([
            (0, layout),
            (1, park::actor(&[(0xFFFF, false, [0.0; 3])], "enkei.gpc")),
            (2, ground),
            (3, park::geometry(&items)),
            (4, park::geometry(&[("empty".into(), &empty.data)])),
        ]);
        // the rest comes from Mario Stadium. Not number 11, the boxes that hide the sun
        let starts: Vec<usize> = (0..16).map(|i| at(old, 4 * i)).collect();
        for i in (6..16).filter(|i| *i != 11 && starts[*i] != 0) {
            let end = starts.iter().copied().filter(|e| *e > starts[i]).min().unwrap_or(old.len());
            sections.insert(i, old[starts[i]..end].to_vec());
        }
        if !sun {
            let Some(s) = sections.get_mut(&10) else { return fault("Mario Stadium has no pictures of the sun") };
            for p in (0..Picture::count(s)).map(|i| Picture::read(s, i)).collect::<Vec<_>>() {
                if p.format != 14 {
                    return fault("the sun has other pictures than expected");
                }
                s[p.from..p.from + p.bytes()?].as_chunks_mut::<8>().0.fill([0, 0, 0, 0, 255, 255, 255, 255]);
            }
        }
        Ok(Shell { sections, used, kept })
    }
    fn finish(&self, textures: &[u8]) -> Res<Vec<u8>> {
        let mut o = Out::default();
        o.zeros(64);
        let pictures = park::textures(textures, &self.used)?;
        for (i, b) in self.sections.range(..5).chain([(&5, &pictures)]).chain(self.sections.range(6..)) {
            let from = o.bytes(b);
            o.put32(4 * i, from);
            o.align(32);
        }
        Ok(o.0)
    }
}

/// Changes the pictures only as much as the size limit needs.
fn fit(shell: &Shell, textures: &[u8], seen: &Seen, say: Say) -> Res<Made> {
    let attempt = |t: &[u8], quality: f64, halved: usize| -> Res<Made> {
        let file = shell.finish(t)?;
        if file.len() > MOST {
            return fault(format!("the stadium has {} bytes. The game has room for {MOST}", file.len()));
        }
        Ok(Made { packed: lzss::pack(&file), file, triangles: (0, 0), quality, halved })
    };
    let mut best = attempt(textures, 99.0, 0)?;
    if best.packed.len() <= MOST_PACKED {
        return Ok(best);
    }
    let (mut t, mut halved, mut found) = (textures.to_vec(), 0, false);
    // pictures that fill the screen lose less
    let weights = |t: &[u8]| -> BTreeMap<usize, f64> {
        let filled: BTreeMap<usize, f64> = shell
            .used
            .iter()
            .filter_map(|i| Some((*i, *seen.share.get(i).filter(|s| **s > 0)? as f64)))
            .map(|(i, s)| (i, s / (Picture::read(t, i).w * Picture::read(t, i).h) as f64))
            .collect();
        let mut sorted: Vec<f64> = filled.values().copied().collect();
        sorted.sort_by(f64::total_cmp);
        let mid = sorted.get(sorted.len() / 2).copied().unwrap_or(1.0);
        shell.used.iter().map(|i| (*i, filled.get(i).map_or(1.0, |v| libm::pow(mid / v, 0.35).clamp(0.55, 2.5)))).collect()
    };
    let mut weight = weights(&t);
    // the size falls about evenly with the logarithm of the strength
    let (mut s, mut over, mut under, mut last): (f64, Option<(f64, f64)>, Option<(f64, f64)>, Option<(f64, f64)>) = (40.0, None, None, None);
    let limit = MOST_PACKED as f64;
    for round in 1..=9 {
        let mut run = |t: &[u8], weight: &BTreeMap<usize, f64>, halved: usize| -> Res<f64> {
            let go_on = || say(round, 10, &format!("making the pictures fit, attempt {round}"));
            let strength = weight.iter().map(|(i, w)| (*i, (s * w * 10.0).round_ties_even() / 10.0)).collect();
            let r = squeeze::squeeze(t, &strength, &go_on)?;
            let m = attempt(&r.textures, r.worst, halved)?;
            let n = m.packed.len();
            if n <= MOST_PACKED && (!found || n > best.packed.len()) {
                (best, found) = (m, true);
            }
            Ok(n as f64)
        };
        let mut n = run(&t, &weight, halved)?;
        if last.is_none() && n > limit + 200_000.0 {
            let smaller = squeeze::choose(&t, &seen.share, &shell.used, n - limit - 130_000.0)?;
            (t, halved) = (squeeze::shrink(&t, &smaller)?, smaller.half.len());
            weight = weights(&t);
            n = run(&t, &weight, halved)?;
        }
        let now = (libm::log(s), n);
        if n > limit {
            over = Some(now);
        } else {
            under = Some(now);
        }
        // near the limit, or hardly any loss
        if n <= limit && (n >= limit - 5000.0 || s < 25.0) {
            break;
        }
        s = if let (Some(o), Some(u)) = (over, under) {
            if u.0 - o.0 < 0.02 {
                break;
            }
            let k: f64 = (o.1 - limit + 2000.0) / (o.1 - u.1);
            libm::exp(o.0 + (u.0 - o.0) * k.clamp(0.05, 0.95))
        } else {
            let fall = last.filter(|l| l.0 != now.0).map_or(150_000.0, |l| ((l.1 - n) / (now.0 - l.0)).max(60_000.0));
            libm::exp(now.0 + ((n - limit + 2000.0) / fall).clamp(-1.8, 1.8))
        };
        last = Some(now);
        if !(0.5..=4000.0).contains(&s) {
            break;
        }
    }
    if found { Ok(best) } else { fault("the stadium does not fit into the game's memory") }
}

/// Places on the field, every 2 m, where the drawn ground was left out: they would be black.
fn bare(solids: &[Solid], faces: &[ground::Face], hidden: &BTreeSet<Place>) -> usize {
    let grid = |q: &[V3; 3]| {
        let (a, mut out) = (ground::area(q[0], q[1], q[2]), vec![]);
        if a.abs() < 1e-6 {
            return out;
        }
        let from = |k: usize, least: f64| (q.iter().map(|v| v[k]).fold(f64::MAX, f64::min).max(least) / 2.0).ceil() as i32;
        let to = |k: usize, most: f64| (q.iter().map(|v| v[k]).fold(f64::MIN, f64::max).min(most) / 2.0).floor() as i32;
        for x in from(0, -90.0)..=to(0, 90.0) {
            for z in from(2, -20.0)..=to(2, 130.0) {
                let p = [2.0 * x as f64 + 0.013, 0.0, 2.0 * z as f64 + 0.017];
                let w = [ground::area(p, q[1], q[2]) / a, ground::area(q[0], p, q[2]) / a, ground::area(q[0], q[1], p) / a];
                if w.iter().all(|w| *w >= -1e-9) {
                    out.push(((x, z), (0..3).map(|k| w[k] * q[k][1]).sum::<f64>()));
                }
            }
        }
        out
    };
    let field: BTreeSet<(i32, i32)> = faces.iter().filter(|f| matches!(f.1 & 0x7F, 1 | 6 | 9 | 10 | 12)).flat_map(|f| grid(&f.0)).map(|x| x.0).collect();
    let mut top: BTreeMap<(i32, i32), (f64, bool)> = BTreeMap::new();
    for s in solids.iter().filter(|s| !s.clear) {
        for (k, y) in grid(&s.points.map(|p| p.map(|x| x as f64))) {
            // near the ground: not the sky or a roof
            if field.contains(&k) && y.abs() < 1.5 && top.get(&k).is_none_or(|t| y < t.0) {
                top.insert(k, (y, hidden.contains(&s.place)));
            }
        }
    }
    top.values().filter(|t| t.1).count()
}

/// Reads the finished file back and looks for every triangle of the park in it.
fn check(objects: &[Object], hidden: &BTreeSet<Place>, file: &[u8]) -> Res<()> {
    type Look<'a> = (V3, [u8; 2], Vec<&'a [f64; 2]>);
    fn corners<'a>(o: &'a Object, p: &Part, t: &Tri) -> [Look<'a>; 3] {
        t.map(|c| (o.points[c[0] as usize], o.colours[c[1] as usize], (0..p.ops.len()).map(|k| &o.coords[k][c[2 + k] as usize]).collect()))
    }
    let middle = |c: &[Look; 3]| [0, 1, 2].map(|k| c.iter().map(|x| x.0[k]).sum::<f64>() / 3.0 * 2.0);
    let (made, _) = park::read(file, true)?;
    let mut cells: HashMap<(Vec<usize>, bool, [i32; 3]), Vec<[Look; 3]>> = HashMap::new();
    for (o, p) in made.iter().flat_map(|o| o.parts.iter().map(move |p| (o, p))) {
        for c in p.tris.iter().map(|t| corners(o, p, t)) {
            cells.entry((p.pictures().collect(), p.shadow, middle(&c).map(|x| x.floor() as i32))).or_default().push(c);
        }
    }
    let (mut found, mut missing) = (0, 0);
    for (oi, pi, o, p) in objects.iter().enumerate().flat_map(|(oi, o)| o.parts.iter().enumerate().map(move |(pi, p)| (oi, pi, o, p))) {
        let pictures: Vec<usize> = p.pictures().map(park::moved).collect();
        for t in p.tris.iter().enumerate().filter(|(ti, _)| !hidden.contains(&(oi, pi, *ti))).map(|x| x.1) {
            let (c, near) = (corners(o, p, t), |a: f64, b: f64, by: f64| (a - b).abs() < by);
            let m = middle(&c);
            let around: BTreeSet<[i32; 3]> = (0..8).map(|n| [0, 1, 2].map(|k| (m[k] + if n >> k & 1 == 1 { 0.03 } else { -0.03 }).floor() as i32)).collect();
            let same = |r: &[Look; 3], turn: usize| {
                c.iter().enumerate().all(|(i, a)| {
                    let b = &r[(i + turn) % 3];
                    a.1 == b.1 && (0..3).all(|k| near(a.0[k], b.0[k], 0.05)) && a.2.iter().zip(&b.2).all(|(a, b)| near(a[0], b[0], 0.02) && near(a[1], b[1], 0.02))
                })
            };
            let there = around.into_iter().any(|cell| cells.get(&(pictures.clone(), p.shadow, cell)).is_some_and(|l| l.iter().any(|r| (0..3).any(|k| same(r, k)))));
            *if there { &mut found } else { &mut missing } += 1;
        }
    }
    if missing > found / 500 { fault(format!("{missing} of {} triangles are missing in the stadium", missing + found)) } else { Ok(()) }
}

/// Mario Stadium's sea, boat and palm trees, and the digits of its scoreboard, would stand in the middle of another park. They are made
/// invisible. The file keeps its size.
pub fn clear_props(old: &[u8]) -> Res<Vec<u8>> {
    let mut d = old.to_vec();
    for from in [0xDEA0, 0xF840, 0x11000] {
        let g = &old[from..];
        for l in (0..at(g, 12)).map(|i| at(g, at(g, 16) + 8 * i)) {
            let drawing = l + at(g, l + 16);
            for s in (0..u16be(g, drawing + 8) as usize).map(|i| l + at(g, drawing + 4) + 16 * i).filter(|s| at(g, s + 8) != 0) {
                let list = from + l + at(g, s + 8);
                d[list..list + at(g, s + 12)].fill(0);
            }
        }
    }
    let x = at(old, 0);
    let digits = Picture::read(&old[x..], 11);
    if (digits.format, digits.palette_kind, digits.colours) != (8, 2, 16) {
        return fault("the scoreboard of Mario Stadium has other digits than expected");
    }
    d[x + digits.palette..][..32].fill(0);
    Ok(d)
}
