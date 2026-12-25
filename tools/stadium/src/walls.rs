//! What is known about each park's outfield wall, what a user may ask for, and how the wall moves.
//!
//! A wall is a row of points. Each point has a height and a distance, and the wall is straight between points. The
//! measurements are in `geometry/parks.json`. This follows `geometry/walls.py`, which stays the reference.
use crate::{
    parkfile::{
        ParkFile, Triangle, Vertex, dot, f32_of, flat_distance, hypot, kind, normal, refuse, round3,
    },
    strict::{self, Json, round2, short},
};
use mssb_clone_core::{Error, Result};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    f64::consts::PI,
    sync::LazyLock,
};

const DATA: &str = include_str!("../geometry/parks.json");
/// Name of the design format.
pub const FORMAT: &str = "mssb-park-walls";
/// Largest design file.
pub const MAX_BYTES: usize = 1 << 20;
/// The largest stock stadium, unpacked. The game has room for at least this much.
pub const MAX_STADIUM: usize = 1_491_256;
pub(crate) const GROUND: [u16; 4] = [kind::GRASS, kind::DIRT, 9, 10];
pub(crate) const HARD: [u16; 2] = [kind::WALL, kind::UNCLIMBABLE];
pub(crate) const BEHIND: [u16; 2] = [kind::STRUCTURE, kind::FOUL_LINE];
/// Where the outfielders wait.
const STARTS: [[f64; 2]; 3] = [[-34.0, 60.0], [0.0, 76.0], [34.0, 60.0]];
/// Units to leave between a waiting outfielder and the wall.
const ROOM: f64 = 6.0;
/// The least squarely a stretch of wall may face home, about 25 degrees.
const STEEP: f64 = 0.42;
/// Anything this low counts as ground.
const FLAT: f64 = 0.15;
/// One unit is one metre: second base is 38.79 units from home, which is 127 ft 3 in.
pub const FEET: f64 = 3.28084;

// ---- What is known about each park ---------------------------------------------------------------------------
#[derive(Clone, Debug, Deserialize)]
struct PointData {
    label: String,
    at: (usize, f64),
    top: [f64; 2],
    #[serde(rename = "in")]
    inward: [f64; 2],
    why: Why,
    pair: Option<usize>,
}

/// Why a point has its limits.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Why {
    /// Reason for the lowest and highest top.
    pub top: String,
    /// Reason for the distance it may move.
    #[serde(rename = "in")]
    pub inward: String,
    /// Reason it cannot move away from home, when it differs from the park's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<String>,
}

/// A point of a saved wall.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Row {
    /// Number of the point.
    pub point: usize,
    /// Height of the top.
    pub top: f64,
    /// Units moved toward home.
    #[serde(rename = "in")]
    pub inward: f64,
}

/// A finished wall to start from.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Example {
    /// What it is like to play.
    pub about: String,
    /// Changed points.
    pub points: Vec<Row>,
}

#[derive(Clone, Debug, Deserialize)]
struct Away {
    name: String,
    x: f64,
    z: f64,
    reach: f64,
}

#[derive(Clone, Debug, Deserialize)]
struct Over {
    name: String,
    #[serde(rename = "where")]
    place: String,
    section: usize,
    from: f64,
    to: f64,
    #[serde(rename = "in")]
    inward: f64,
}

fn in_order<'de, D: Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<(String, Example)>, D::Error> {
    struct Order;
    impl<'de> Visitor<'de> for Order {
        type Value = Vec<(String, Example)>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("named walls")
        }
        fn visit_map<A: MapAccess<'de>>(
            self,
            mut map: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut out = Vec::new();
            while let Some(entry) = map.next_entry()? {
                out.push(entry);
            }
            Ok(out)
        }
    }
    d.deserialize_map(Order)
}

fn front() -> f64 {
    0.7
}
fn strip() -> f64 {
    12.0
}
fn above() -> f64 {
    0.3
}
fn dip() -> f64 {
    0.2
}
fn close() -> f64 {
    0.12
}
fn floor() -> f64 {
    -0.06
}

/// Rio's night option loads another file with the same wall. Only its place, contents and picture numbers differ.
#[derive(Clone, Debug, Deserialize)]
struct NightData {
    slot: usize,
    sha256: String,
    face: Vec<(usize, usize)>,
    keep: Vec<(usize, Option<usize>)>,
}

#[derive(Clone, Debug, Deserialize)]
struct ParkData {
    #[serde(default)]
    night: Option<NightData>,
    slug: String,
    name: String,
    stadium: usize,
    slot: usize,
    sha256: String,
    editable: bool,
    why: String,
    #[serde(default)]
    outward: String,
    #[serde(default)]
    notes: Vec<String>,
    #[serde(default, deserialize_with = "in_order")]
    examples: Vec<(String, Example)>,
    #[serde(default)]
    line: Vec<[f64; 2]>,
    #[serde(default)]
    tops: Vec<[f64; 2]>,
    #[serde(default)]
    caps: Vec<f64>,
    #[serde(default, rename = "fixedSections")]
    fixed: BTreeSet<usize>,
    #[serde(default)]
    crest: Vec<(f64, f64, usize)>,
    #[serde(default)]
    straight: Vec<usize>,
    #[serde(default)]
    hidden: Vec<(f64, f64, usize, f64)>,
    #[serde(default = "above")]
    above: f64,
    #[serde(default = "dip")]
    dip: f64,
    #[serde(default = "front")]
    front: f64,
    #[serde(default = "strip")]
    strip: f64,
    #[serde(default)]
    lid: f64,
    #[serde(default = "close")]
    sunk: f64,
    #[serde(default = "floor")]
    floor: f64,
    #[serde(default = "close")]
    gap: f64,
    #[serde(default)]
    face: Vec<(usize, usize)>,
    #[serde(default)]
    keep: Vec<(usize, Option<usize>)>,
    #[serde(default)]
    away: Vec<Away>,
    #[serde(default)]
    over: Vec<Over>,
    #[serde(default)]
    points: Vec<PointData>,
}

/// A place where the wall can bend: a corner, or a spot where the drawn wall already has one.
#[derive(Clone, Debug, Serialize)]
pub struct Point {
    /// Position in the park's list.
    pub number: usize,
    /// Name for the user.
    pub label: String,
    /// Section of the wall, and the place along it from 0 to 1.
    pub at: (usize, f64),
    /// Place seen from above.
    pub x: f64,
    /// Place seen from above, toward center field.
    pub z: f64,
    /// Distance from home.
    pub away: f64,
    /// Degrees from center field. Left is negative.
    pub angle: f64,
    /// Original height of the top.
    pub top: f64,
    /// Lowest allowed top.
    pub low: f64,
    /// Highest allowed top.
    pub high: f64,
    /// Farthest move toward home, as a negative number for a move away from home.
    pub out: f64,
    /// Farthest move toward home.
    pub near: f64,
    /// Reasons for these limits.
    pub why: Why,
    #[serde(skip)]
    pair: Option<usize>,
}

/// A park's wall and everything that limits it.
#[derive(Clone, Debug)]
pub struct Wall {
    /// The same wall in the file that night games load.
    pub night: Option<Box<Wall>>,
    /// Short name.
    pub slug: String,
    /// Name for the user.
    pub name: String,
    /// The game's stadium number.
    pub stadium: usize,
    /// Number of the stadium file in the game's table.
    pub slot: usize,
    /// SHA-256 of the original stadium file.
    pub sha256: String,
    /// Whether the wall can change at all.
    pub editable: bool,
    /// What can change, or why nothing can.
    pub why: String,
    /// Why the wall cannot move away from home.
    outward: String,
    /// Things worth knowing before playing.
    pub notes: Vec<String>,
    /// Walls to start from.
    pub examples: Vec<(String, Example)>,
    /// Corners of the wall's face from above, left to right.
    pub line: Vec<[f64; 2]>,
    /// Original height at both ends of each section.
    pub tops: Vec<[f64; 2]>,
    /// Depth of the flat top of each section.
    pub(crate) caps: Vec<f64>,
    /// Sections that are buildings and never move.
    pub fixed: BTreeSet<usize>,
    crest: Vec<(f64, f64, usize)>,
    straight: Vec<usize>,
    hidden: Vec<(f64, f64, usize, f64)>,
    pub(crate) above: f64,
    pub(crate) dip: f64,
    front: f64,
    strip: f64,
    pub(crate) lid: f64,
    sunk: f64,
    floor: f64,
    pub(crate) gap: f64,
    pub(crate) face: HashSet<(usize, usize)>,
    keep: HashSet<(usize, Option<usize>)>,
    near_to: Vec<Away>,
    over: Vec<Over>,
    /// Where the wall can bend.
    pub points: Vec<Point>,
}

/// Where a place lies along the wall.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Along {
    pub run: usize,
    /// 0 at the left end of the section, 1 at the right end.
    pub t: f64,
    /// Units behind the face.
    pub back: f64,
    /// Units past the end of the section.
    pub past: f64,
}

fn mix(a: f64, b: f64, u: f64) -> f64 {
    a + (b - a) * u
}

impl Wall {
    #[cfg(test)]
    pub(crate) fn from_json(data: serde_json::Value) -> Self {
        Self::new(serde_json::from_value(data).unwrap())
    }

    /// Every file of the park that holds this wall, the usual one first.
    pub fn files(&self) -> impl Iterator<Item = &Wall> {
        std::iter::once(self).chain(self.night.as_deref())
    }

    fn new(mut d: ParkData) -> Self {
        let night = d.night.take().map(|n| {
            Box::new(Self::new(ParkData {
                name: format!("{} at night", d.name),
                slot: n.slot,
                sha256: n.sha256,
                face: n.face,
                keep: n.keep,
                ..d.clone()
            }))
        });
        let top = |(run, t): (usize, f64)| mix(d.tops[run][0], d.tops[run][1], t);
        let points = d
            .points
            .iter()
            .enumerate()
            .map(|(number, p)| {
                let (a, b) = (d.line[p.at.0], d.line[p.at.0 + 1]);
                let (x, z) = (mix(a[0], b[0], p.at.1), mix(a[1], b[1], p.at.1));
                Point {
                    number,
                    label: p.label.clone(),
                    at: p.at,
                    x,
                    z,
                    away: hypot(x, z),
                    angle: x.atan2(z) * (180.0 / PI),
                    top: top(p.at),
                    low: p.top[0],
                    high: p.top[1],
                    out: p.inward[0],
                    near: p.inward[1],
                    why: p.why.clone(),
                    pair: p.pair,
                }
            })
            .collect();
        Self {
            night,
            points,
            slug: d.slug,
            name: d.name,
            stadium: d.stadium,
            slot: d.slot,
            sha256: d.sha256,
            editable: d.editable,
            why: d.why,
            outward: d.outward,
            notes: d.notes,
            examples: d.examples,
            line: d.line,
            tops: d.tops,
            caps: d.caps,
            fixed: d.fixed,
            crest: d.crest,
            straight: d.straight,
            hidden: d.hidden,
            above: d.above,
            dip: d.dip,
            front: d.front,
            strip: d.strip,
            lid: d.lid,
            sunk: d.sunk,
            floor: d.floor,
            gap: d.gap,
            face: d.face.into_iter().collect(),
            keep: d.keep.into_iter().collect(),
            near_to: d.away,
            over: d.over,
        }
    }

    pub(crate) fn along(&self, x: f64, z: f64) -> Along {
        for &(px, pz, corner) in &self.crest {
            // A leaning wall's top corner lies behind its foot. It must follow that corner exactly.
            if hypot(x - px, z - pz) < 0.75 {
                let (run, t) = if corner < self.line.len() - 1 && !self.fixed.contains(&corner) {
                    (corner, 0.0)
                } else {
                    (corner - 1, 1.0)
                };
                let (a, b) = (self.line[run], self.line[run + 1]);
                let back =
                    ((z - a[1]) * (b[0] - a[0]) - (x - a[0]) * (b[1] - a[1])) / flat_distance(a, b);
                return Along {
                    run,
                    t,
                    back,
                    past: 0.0,
                };
            }
        }
        let mut best: Option<(f64, Along)> = None;
        for (run, ends) in self.line.windows(2).enumerate() {
            let (a, b) = (ends[0], ends[1]);
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let size = hypot(dx, dz);
            let t = ((x - a[0]) * dx + (z - a[1]) * dz) / (size * size);
            let held = t.clamp(0.0, 1.0);
            let far = hypot(x - a[0] - dx * held, z - a[1] - dz * held);
            // A corner shared with a building belongs to the wall, because the wall is what moves.
            let fixed = self.fixed.contains(&run);
            let closer = best.is_none_or(|(least, at)| {
                far < least - if fixed { 0.02 } else { 1e-9 }
                    || self.fixed.contains(&at.run) && !fixed && far < least + 0.02
            });
            if closer {
                let back = ((z - a[1]) * dx - (x - a[0]) * dz) / size;
                best = Some((
                    far,
                    Along {
                        run,
                        t: held,
                        back,
                        past: (t - held).abs() * size,
                    },
                ));
            }
        }
        best.map_or(
            Along {
                run: 0,
                t: 0.0,
                back: f64::INFINITY,
                past: f64::INFINITY,
            },
            |b| b.1,
        )
    }

    pub(crate) fn top(&self, run: usize, t: f64) -> f64 {
        mix(self.tops[run][0], self.tops[run][1], t)
    }

    /// The changes of a named example wall.
    pub fn example(&self, name: &str) -> Result<Changes> {
        match self.examples.iter().find(|(n, _)| n == name) {
            Some((_, e)) => Ok(e
                .points
                .iter()
                .map(|r| (r.point, (r.top, r.inward)))
                .collect()),
            None => refuse(format!("{} has no example called {name}.", self.name)),
        }
    }
}

static WALLS: LazyLock<Vec<Wall>> = LazyLock::new(|| {
    #[derive(Deserialize)]
    struct All {
        parks: Vec<ParkData>,
    }
    let all: All = serde_json::from_str(DATA).expect("parks.json is checked by the tests");
    all.parks.into_iter().map(Wall::new).collect()
});

/// Every park, in the order of the park list.
pub fn walls() -> &'static [Wall] {
    &WALLS
}

/// Find a park by its short name.
pub fn wall(slug: &str) -> Option<&'static Wall> {
    WALLS.iter().find(|w| w.slug == slug)
}

// ---- The design file ----------------------------------------------------------------------------------------------
/// New height and move toward home, by point number.
pub type Changes = BTreeMap<usize, (f64, f64)>;

/// Python's idea of white space, for names that were saved by the reference.
fn blank(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// Read a design file: the park, the design's name and its changes.
pub fn parse(raw: &[u8]) -> Result<(&'static Wall, String, Changes)> {
    if raw.len() > MAX_BYTES {
        return refuse("The design is over 1 MB.");
    }
    let data = std::str::from_utf8(raw)
        .map_err(|_| strict::Fault::Damaged)
        .and_then(strict::read);
    let data = match data {
        Ok(v) => v,
        Err(strict::Fault::Repeated) => return refuse("The design has a repeated field."),
        Err(strict::Fault::Damaged) => return refuse("The design is not valid UTF-8 JSON."),
    };
    let Some([format, version, game, park, name, points]) =
        data.exactly(["format", "version", "game", "park", "name", "points"])
    else {
        return refuse(
            "The design must have exactly these fields: format, version, game, park, name, points.",
        );
    };
    if format.text() != Some(FORMAT) || *version != Json::Int("1".into()) {
        return refuse("This is not a version 1 wall design.");
    }
    if game.text() != Some("GYQE01-r0") {
        return refuse("The design is for a different game.");
    }
    let Some(park) = park.text().and_then(wall) else {
        return refuse("The design names a park this tool does not know.");
    };
    let name = name.text().unwrap_or_default().trim_matches(blank);
    if name.is_empty() || name.chars().count() > 60 || name.chars().any(|c| c.is_ascii_control()) {
        return refuse("The design needs a name of up to 60 characters.");
    }
    let Json::List(rows) = points else {
        return refuse("The design's points must be a list.");
    };
    let mut changes = Changes::new();
    for row in rows {
        let Some([Json::Int(point), top, inward]) = row.exactly(["point", "top", "in"]) else {
            return refuse("Each point needs exactly these fields: point, top, in.");
        };
        let number = point
            .parse()
            .ok()
            .filter(|n| *n < park.points.len() && !changes.contains_key(n));
        let Some(number) = number else {
            return refuse(format!(
                "{} has no point {point}, or it is listed twice.",
                park.name
            ));
        };
        let value = |v: &Json, what: &str| match v.number() {
            Some(v) => Ok(round2(v)),
            None => refuse(format!("{what} must be a number.")),
        };
        changes.insert(
            number,
            (value(top, "A height")?, value(inward, "A distance")?),
        );
    }
    Ok((park, name.to_owned(), changes))
}

/// The text of a design file. Points left at their original place are not written.
pub fn design(park: &Wall, name: &str, changes: &Changes) -> String {
    let rows: Vec<String> = changes
        .iter()
        .filter(|(i, v)| changed(&park.points[**i], **v))
        .map(|(i, (top, inward))| {
            let [top, inward] = [top, inward].map(|v| strict::decimal(round2(*v)));
            format!("  {{\n   \"point\": {i},\n   \"top\": {top},\n   \"in\": {inward}\n  }}")
        })
        .collect();
    let rows = if rows.is_empty() {
        "[]".into()
    } else {
        format!("[\n{}\n ]", rows.join(",\n"))
    };
    format!(
        "{{\n \"format\": \"{FORMAT}\",\n \"version\": 1,\n \"game\": \"GYQE01-r0\",\n \"park\": \"{}\",\n \"name\": {},\n \"points\": {rows}\n}}\n",
        park.slug,
        strict::quoted(name)
    )
}

/// Whether a point's values differ from the original.
pub fn changed(p: &Point, (top, inward): (f64, f64)) -> bool {
    (top - p.top).abs() > 0.004 || inward.abs() > 0.004
}

/// Only the points that really change.
pub fn real(park: &Wall, changes: &Changes) -> Changes {
    changes
        .iter()
        .filter(|(i, v)| changed(&park.points[**i], **v))
        .map(|(i, v)| (*i, *v))
        .collect()
}

// ---- What the user may ask for ---------------------------------------------------------------------------------------
/// Every reason to refuse these changes, in words for the user. An empty list means they may be built.
pub fn problems(park: &Wall, changes: &Changes) -> Vec<String> {
    if !park.editable {
        return vec![format!("{} cannot be edited. {}", park.name, park.why)];
    }
    let mut out = Vec::new();
    for (i, &(top, inward)) in changes {
        let p = &park.points[*i];
        if !changed(p, (top, inward)) {
            continue;
        }
        let who = format!("Point {i} ({})", p.label);
        if top < p.low - 1e-6 || top > p.high + 1e-6 {
            out.push(format!(
                "{who}: its height must stay {}. {}",
                spread(p.low, p.high),
                p.why.top
            ));
        }
        if inward > p.near + 1e-6 || inward < p.out - 1e-6 {
            out.push(if inward < 0.0 && p.out == 0.0 {
                let why = p.why.out.as_ref().unwrap_or(&park.outward);
                format!("{who} cannot move away from home. {why}")
            } else {
                format!("{who}: {} {}", sideways(p), p.why.inward)
            });
        }
    }
    if !out.is_empty() {
        return out;
    }
    let shape = Shape::new(park, changes);
    for o in &park.over {
        for i in 0..21 {
            let [rise, dx, dz] = shape.at(o.section, o.from + (o.to - o.from) * i as f64 / 20.0);
            if rise > 0.05 && hypot(dx, dz) < o.inward - 0.01 {
                out.push(format!(
                    "{} comes down on top of the wall here and would be stuck in a taller one. Raise this part only if it also moves at least {:.1} toward home, together with the points on both sides. ({})",
                    o.name, o.inward, o.place
                ));
                break;
            }
        }
    }
    let (rows, stock) = (shape.corners(), Shape::new(park, &Changes::new()).corners());
    let before = slopes(&stock);
    for (i, slope) in slopes(&rows).into_iter().enumerate() {
        if slope < STEEP.min(before[i]) - 0.01 {
            let [a, b] = [i, i + 1].map(|k| label(park, &rows[k]).unwrap_or("the next corner"));
            out.push(format!(
                "Between {a} and {b} the wall would run almost straight away from home plate. Make those two distances more alike."
            ));
        }
    }
    let waiting = STARTS
        .iter()
        .map(|[x, z]| (*x, *z, ROOM, "a waiting outfielder"));
    for (x, z, reach, what) in waiting.chain(
        park.near_to
            .iter()
            .map(|k| (k.x, k.z, k.reach, k.name.as_str())),
    ) {
        let [before, after] = [&stock, &rows].map(|r| to_line(x, z, r));
        if after < before.min(reach) - 1e-6 {
            out.push(format!(
                "The wall would come within {after:.1} units of {what} at ({x:.0}, {z:.0}). Leave at least {:.1}.",
                before.min(reach)
            ));
        }
    }
    out
}

/// For each stretch of wall, how squarely it faces home: 1 is square on, 0 is straight away.
fn slopes(rows: &[Corner]) -> Vec<f64> {
    rows.windows(2)
        .map(|w| {
            let (a, b) = (&w[0], &w[1]);
            let size = hypot(b.x - a.x, b.z - a.z);
            let (x, z) = ((a.x + b.x) / 2.0, (a.z + b.z) / 2.0);
            if size > 0.05 {
                ((b.x - a.x) * z - (b.z - a.z) * x).abs() / size / hypot(x, z)
            } else {
                1.0
            }
        })
        .collect()
}

fn label<'a>(park: &'a Wall, row: &Corner) -> Option<&'a str> {
    let end = |t: f64| t == 0.0 || t == 1.0;
    park.points
        .iter()
        .find(|p| {
            p.at == (row.run, row.t)
                || end(p.at.1) && end(row.t) && p.at.0 as f64 + p.at.1 == row.run as f64 + row.t
        })
        .map(|p| p.label.as_str())
}

/// A range in words.
pub fn spread(low: f64, high: f64) -> String {
    if high - low < 1e-6 {
        format!("at {}", short(low))
    } else {
        format!("between {} and {}", short(low), short(high))
    }
}

/// How far a point may move, in words.
pub fn sideways(p: &Point) -> String {
    if p.near == 0.0 && p.out == 0.0 {
        return "It cannot move toward home or away from it.".into();
    }
    let words = format!("Up to {} toward home", short(p.near));
    if p.out == 0.0 {
        words + "."
    } else {
        format!(
            "{words}, or up to {} away from it (type a negative number).",
            short(-p.out)
        )
    }
}

fn to_line(x: f64, z: f64, rows: &[Corner]) -> f64 {
    let mut best = f64::INFINITY;
    for w in rows.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let (dx, dz) = (b.x - a.x, b.z - a.z);
        if dx == 0.0 && dz == 0.0 {
            continue;
        }
        let t = (((x - a.x) * dx + (z - a.z) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
        best = best.min(hypot(x - a.x - dx * t, z - a.z - dz * t));
    }
    best
}

// ---- Moving the wall ------------------------------------------------------------------------------------------------------
/// Units a place rises and moves: up, x and z.
type Shift = [f64; 3];

/// A corner of the changed face.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Corner {
    /// Place from above.
    pub x: f64,
    /// Place from above, toward center field.
    pub z: f64,
    /// Height of the top.
    pub top: f64,
    /// Section it belongs to.
    pub run: usize,
    /// Place along the section.
    pub t: f64,
}

/// How far each place along the wall rises and moves. One rule serves the drawing and the solid park, so corners that
/// touched before an edit still touch after it.
pub struct Shape<'a> {
    pub(crate) park: &'a Wall,
    pub(crate) runs: Vec<Vec<(f64, Shift)>>,
    pub(crate) still: Vec<bool>,
}

fn add(a: Shift, b: Shift, u: f64) -> Shift {
    [0, 1, 2].map(|k| mix(a[k], b[k], u))
}

impl<'a> Shape<'a> {
    /// The shape these changes ask for.
    pub fn new(park: &'a Wall, changes: &Changes) -> Self {
        let sections = park.line.len().saturating_sub(1);
        let mut ends = BTreeMap::<usize, Shift>::new();
        let mut marks = vec![Vec::new(); sections];
        for p in &park.points {
            let &(top, inward) = changes.get(&p.number).unwrap_or(&(p.top, 0.0));
            let shift =
                |x: f64, z: f64, away: f64| [top - p.top, -x / away * inward, -z / away * inward];
            let value = shift(p.x, p.z, p.away);
            if p.at.1 == 0.0 || p.at.1 == 1.0 {
                ends.insert(p.at.0 + p.at.1 as usize, value);
                if let Some(pair) = p.pair {
                    let [x, z] = park.line[pair];
                    ends.insert(pair, shift(x, z, hypot(x, z)));
                }
            } else {
                marks[p.at.0].push((p.at.1, value));
            }
        }
        let zero = [0.0; 3];
        // Corners that only follow, because the drawn wall has none there.
        for &corner in &park.straight {
            let (mut left, mut right) = (corner, corner);
            while park.straight.contains(&left) {
                left -= 1;
            }
            while park.straight.contains(&right) {
                right += 1;
            }
            let length = |i: usize, j: usize| -> f64 {
                (i..j)
                    .map(|k| flat_distance(park.line[k], park.line[k + 1]))
                    .sum()
            };
            let u = length(left, corner) / length(left, right);
            let [a, b] = [left, right].map(|k| *ends.get(&k).unwrap_or(&zero));
            ends.insert(corner, add(a, b, u));
        }
        let runs: Vec<_> = marks
            .into_iter()
            .enumerate()
            .map(|(run, mut middle)| {
                if park.fixed.contains(&run) {
                    return vec![(0.0, zero), (1.0, zero)];
                }
                middle.sort_by(|a, b| a.0.total_cmp(&b.0));
                let end = |k: usize| *ends.get(&k).unwrap_or(&zero);
                middle.insert(0, (0.0, end(run)));
                middle.push((1.0, end(run + 1)));
                middle
            })
            .collect();
        let still = runs
            .iter()
            .map(|r| r.iter().all(|(_, v)| *v == zero))
            .collect();
        Self { park, runs, still }
    }

    pub(crate) fn at(&self, run: usize, t: f64) -> Shift {
        let points = &self.runs[run];
        for w in points.windows(2) {
            let ((t0, a), (t1, b)) = (w[0], w[1]);
            if t <= t1 {
                return add(a, b, (t - t0) / (t1 - t0));
            }
        }
        points[points.len() - 1].1
    }

    /// Every corner of the face after the change, left to right.
    pub fn corners(&self) -> Vec<Corner> {
        let mut out = Vec::new();
        for (run, points) in self.runs.iter().enumerate() {
            let (a, b) = (self.park.line[run], self.park.line[run + 1]);
            for &(t, [rise, dx, dz]) in points {
                out.push(Corner {
                    x: mix(a[0], b[0], t) + dx,
                    z: mix(a[1], b[1], t) + dz,
                    top: self.park.top(run, t) + rise,
                    run,
                    t,
                });
            }
        }
        out
    }

    /// Places inside a section where the change is not straight.
    fn bends(&self) -> Vec<(usize, f64)> {
        let mut out = Vec::new();
        for (run, points) in self.runs.iter().enumerate() {
            for w in points.windows(3) {
                let ((t0, a), (t, m), (t1, b)) = (w[0], w[1], w[2]);
                let even = add(a, b, (t - t0) / (t1 - t0));
                if (0..3).any(|k| (even[k] - m[k]).abs() > 1e-6) {
                    out.push((run, t));
                }
            }
        }
        out
    }

    /// The same for a corner of the drawing. Some drawn walls run on into a building, and that hidden end must swing with the
    /// wall, or the visible part would leave the solid wall.
    fn drawn(&self, p: [f64; 3], ground: bool) -> Option<[f64; 3]> {
        for &(x, z, run, t) in &self.park.hidden {
            if hypot(p[0] - x, p[2] - z) < 0.05 && !self.still[run] {
                let points = &self.runs[run];
                let (a, b) = (points[0].1, points[points.len() - 1].1);
                return Some([
                    p[0] + a[1] + (b[1] - a[1]) * t,
                    p[1],
                    p[2] + a[2] + (b[2] - a[2]) * t,
                ]);
            }
        }
        self.moved(p, ground)
    }

    /// New place of a point, or nothing if it stays. `ground` also squeezes the ground in front evenly, so the wall never
    /// passes over it.
    fn moved(&self, p: [f64; 3], ground: bool) -> Option<[f64; 3]> {
        let (x, h, z) = (p[0], -p[1], p[2]);
        let Along { run, t, back, past } = self.park.along(x, z);
        if self.still[run] || past > self.park.front {
            return None;
        }
        let [mut rise, dx, dz] = self.at(run, t);
        let (top, cap, front, strip) = (
            self.park.top(run, t),
            self.park.caps[run],
            self.park.front,
            self.park.strip,
        );
        let part;
        if ground && -strip < back && back <= 0.02 && h < FLAT {
            rise = 0.0;
            part = ((back + strip) / strip).min(1.0);
        } else if -front <= back && back <= cap.max(self.park.lid) + 0.12 && h > self.park.floor {
            part = if back <= cap + 0.12 { 1.0 } else { 0.0 };
            if h > top + self.park.above {
                rise = 0.0; // a taller neighbour that shares this corner
            } else if h < top - self.park.dip {
                // The face stretches. Whatever lies behind and below the top stays at its height.
                rise = if back < self.park.sunk && h > FLAT {
                    rise * h / top
                } else {
                    0.0
                };
            }
        } else {
            return None;
        }
        if rise.abs() + dx.abs() + dz.abs() < 1e-9 {
            return None;
        }
        Some([x + dx * part, p[1] - rise, z + dz * part])
    }

    /// Whether an edge that ends here may lie along this section and bend with it.
    fn follows(&self, v: &Vertex, run: usize) -> bool {
        let (a, b) = (self.park.line[run], self.park.line[run + 1]);
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let size = hypot(dx, dz);
        let along = ((v.at[0] - a[0]) * dx + (v.at[2] - a[1]) * dz) / size;
        let back = ((v.at[2] - a[1]) * dx - (v.at[0] - a[0]) * dz) / size;
        let edge = self.park.front;
        if v.kind & 0x7f == kind::FOUL_LINE || !(-edge < along && along < size + edge) {
            return false;
        }
        if -edge <= back && back <= self.park.caps[run].max(self.park.lid) + 0.12 {
            return true;
        }
        -self.park.strip <= back && back <= 0.02 && -v.at[1] < FLAT
    }

    /// Whether the edit may touch this place, seen from above.
    pub(crate) fn reach(&self, x: f64, z: f64) -> bool {
        let Along {
            run, back, past, ..
        } = self.park.along(x, z);
        !self.still[run]
            && -self.park.strip - 0.5 < back
            && back < self.park.caps[run] + 9.0
            && past < 9.0
    }
}

/// A corner of the solid park on its way to a new place.
#[derive(Clone, Copy)]
struct Moving {
    v: Vertex,
    to: [f64; 3],
}

/// Split one triangle where it crosses a bend. Order is kept.
fn cut(shape: &Shape, corners: [Moving; 3], run: usize, t: f64, out: &mut Vec<[Moving; 3]>) {
    let (a, b) = (shape.park.line[run], shape.park.line[run + 1]);
    let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
    let size = hypot(dx, dz);
    let side =
        corners.map(|c| ((c.v.at[0] - a[0]) * dx + (c.v.at[2] - a[1]) * dz) / size - t * size);
    let crosses = |i: usize, j: usize| side[i].min(side[j]) < -0.01 && side[i].max(side[j]) > 0.01;
    let follow = if (0..3).any(|i| crosses(i, (i + 1) % 3)) {
        corners.map(|c| shape.follows(&c.v, run))
    } else {
        [false; 3]
    };
    if !(0..3).any(|i| follow[i] && follow[(i + 1) % 3] && crosses(i, (i + 1) % 3)) {
        out.push(corners); // no edge lies along the wall here, so the whole triangle simply stretches
        return;
    }
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let key = |c: &Moving| c.v.at.map(round3);
    for i in 0..3 {
        let j = (i + 1) % 3;
        let (mut p, mut q, mut dp, mut dq) = (corners[i], corners[j], side[i], side[j]);
        if dp <= 0.01 {
            before.push(p);
        }
        if dp >= -0.01 {
            after.push(p);
        }
        if crosses(i, j) {
            if key(&q) < key(&p) {
                // Always from the same end, so neighbours get the identical point.
                (p, q, dp, dq) = (q, p, dq, dp);
            }
            let u = dp / (dp - dq);
            let mut v = corners[2].v;
            v.at = [0, 1, 2].map(|k| f32_of(mix(p.v.at[k], q.v.at[k], u)));
            // An edge along the wall bends with it. Any other edge must stay straight, or its neighbour would leave a hole.
            let to = if follow[i] && follow[j] {
                shape.moved(v.at, true).unwrap_or(v.at)
            } else {
                [0, 1, 2].map(|k| mix(p.to[k], q.to[k], u))
            };
            let middle = Moving { v, to };
            before.push(middle);
            after.push(middle);
        }
    }
    for p in [before, after] {
        for i in 1..p.len().saturating_sub(1) {
            out.push([p[0], p[i], p[i + 1]]);
        }
    }
}

fn is_flat(corners: [[f64; 3]; 3]) -> bool {
    let n = normal(corners);
    n[1].abs() > 0.98 * dot(n, n).sqrt()
}

/// Drawn corners that never move: those of the pieces to keep, unless the wall's own face stands on them.
pub(crate) fn kept(model: &crate::parkfile::Model, number: usize, park: &Wall) -> HashSet<usize> {
    if park.keep.contains(&(number, None)) {
        return (0..model.raw.len()).collect();
    }
    let of = |wanted: &dyn Fn(usize) -> bool| -> HashSet<usize> {
        model
            .triangles
            .iter()
            .filter(|(t, _)| wanted(*t))
            .flat_map(|(_, f)| *f)
            .collect()
    };
    let face = of(&|t| park.face.contains(&(number, t)));
    let mut stay = of(&|t| park.keep.contains(&(number, Some(t))));
    stay.retain(|i| !face.contains(i));
    stay
}

/// What an edit changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Counts {
    /// Groups of solid triangles.
    pub groups: usize,
    /// Solid triangles added where the wall bends.
    pub splits: usize,
    /// Drawn corners moved.
    pub drawn: usize,
}

/// Apply a wall to the drawing, the solid park and its boxes.
pub fn edit(stadium: &mut ParkFile, park: &Wall, changes: &Changes) -> Result<Counts> {
    let shape = Shape::new(park, changes);
    let standing: BTreeSet<[i64; 2]> = stadium
        .collision
        .triangles()
        .filter(|t| HARD.contains(&(t[2].kind & 0x7f)) || BEHIND.contains(&(t[2].kind & 0x7f)))
        .flatten()
        .map(|v| [v.at[0], v.at[2]].map(|c| (round3(c) * 1000.0).round() as i64))
        .collect();
    for [x, z] in &park.line {
        let near = |[a, b]: &[i64; 2]| hypot(x - *a as f64 / 1000.0, z - *b as f64 / 1000.0) < 0.05;
        if !standing.iter().any(near) {
            return refuse(format!(
                "This file does not have {}'s outfield wall.",
                park.name
            ));
        }
    }

    let (mut touched, mut splits, bends) = (BTreeSet::new(), 0, shape.bends());
    let solid = &mut stadium.collision;
    for (number, group) in solid.groups.iter_mut().enumerate() {
        for p in group {
            let mut moving = Vec::with_capacity(p.vertices.len());
            for v in &p.vertices {
                let to = if v.kind & 0x7f == kind::FOUL_LINE {
                    None
                } else {
                    shape.moved(v.at, true)
                };
                if to.is_some() {
                    touched.insert(number);
                }
                moving.push(Moving {
                    v: *v,
                    to: to.unwrap_or(v.at),
                });
            }
            let mut pieces: Vec<[Moving; 3]> = p.corners().map(|c| c.map(|i| moving[i])).collect();
            let whole = pieces.len();
            for (run, t) in &bends {
                let mut result = Vec::with_capacity(pieces.len());
                for corners in pieces {
                    cut(&shape, corners, *run, *t, &mut result);
                }
                pieces = result;
            }
            if pieces.len() > whole {
                splits += pieces.len() - whole;
                p.strip = 0;
                moving = pieces.into_iter().flatten().collect();
                touched.insert(number);
            }
            p.vertices = moving
                .into_iter()
                .map(|m| Vertex {
                    at: m.to.map(f32_of),
                    ..m.v
                })
                .collect();
        }
    }
    for i in 0..solid.refs.len() {
        if touched.contains(&solid.refs[i]) {
            solid.boxes[i] = solid.fit(solid.refs[i]);
        }
    }

    let mut drawn = 0;
    for (number, m) in stadium.models.iter_mut().enumerate() {
        let stay = kept(m, number, park);
        let uneven: HashSet<[i64; 3]> = m
            .triangles
            .iter()
            .filter(|(_, f)| !is_flat(m.face(*f)))
            .flat_map(|(_, f)| f.map(|i| m.raw[i]))
            .collect();
        for i in 0..m.raw.len() {
            if stay.contains(&i) {
                continue;
            }
            if let Some(to) = shape.drawn(m.point(i), !uneven.contains(&m.raw[i])) {
                m.place(i, to);
                drawn += 1;
            }
        }
    }
    Ok(Counts {
        groups: touched.len(),
        splits,
        drawn,
    })
}

// ---- Command line -------------------------------------------------------------------------------------------------------------
/// Changes from words like `3:top=7.5` or `4:in=2`, or the name of an example.
pub fn asked(park: &Wall, words: &[&str]) -> Result<Changes> {
    let split = |w: &str| -> Option<(String, String)> {
        let (point, rest) = w.split_once(':')?;
        (!point.is_empty() && point.bytes().all(|b| b.is_ascii_digit()))
            .then(|| (point.to_owned(), rest.to_owned()))
    };
    if words.first().is_some_and(|w| split(w).is_none()) {
        return park.example(&words.join(" "));
    }
    let mut changes = Changes::new();
    for word in words {
        let found = split(word).and_then(|(point, rest)| {
            let point = point
                .parse::<usize>()
                .ok()
                .filter(|i| *i < park.points.len())?;
            let (what, value) = rest.split_once('=')?;
            let digits = value.strip_prefix('-').unwrap_or(value);
            let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
            let plain = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
            (["top", "in"].contains(&what) && plain(whole) && plain(part))
                .then(|| Some((point, what == "top", value.parse::<f64>().ok()?)))?
        });
        let Some((i, height, value)) = found else {
            return refuse(format!(
                "Write changes as POINT:top=HEIGHT or POINT:in=UNITS. {} has points 0 to {}.",
                park.name,
                park.points.len() as i64 - 1
            ));
        };
        let entry = changes.entry(i).or_insert((park.points[i].top, 0.0));
        if height {
            entry.0 = value;
        } else {
            entry.1 = value;
        }
    }
    Ok(changes)
}

/// Everything about one park's wall, for the command line.
pub fn describe(park: &Wall) -> String {
    let mut lines = vec![format!("{}: {}", park.name, park.why)];
    for p in &park.points {
        lines.push(format!(
            "  {:2}  {:<26} {:6.1} units ({:3.0} ft) from home at {:+5.1} degrees, top {:4.1}",
            p.number,
            p.label,
            p.away,
            p.away * FEET,
            p.angle,
            p.top
        ));
        lines.push(format!(
            "      height {}. {}",
            spread(p.low, p.high),
            p.why.top
        ));
        lines.push(format!("      {} {}", sideways(p), p.why.inward));
    }
    lines.extend(park.notes.iter().map(|n| format!("  Note: {n}")));
    lines.extend(park.examples.iter().map(|(n, _)| format!("  Example: {n}")));
    lines.join("\n")
}

/// One line per park, for the command line.
pub fn overview() -> String {
    let row = |p: &Wall| {
        format!(
            "{:<15} {:<14} {}",
            p.slug,
            if p.editable {
                "can be edited"
            } else {
                "cannot"
            },
            p.why
        )
    };
    walls().iter().map(row).collect::<Vec<_>>().join("\n")
}

pub(crate) fn damaged(e: Error) -> Error {
    Error::new(format!(
        "This wall cannot be built: {}.",
        e.message.trim_end_matches('.')
    ))
}

/// Used by the checks to walk over a solid triangle's corners.
pub(crate) fn places(t: &Triangle) -> [[f64; 3]; 3] {
    [t[0].at, t[1].at, t[2].at]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn park(slug: &str) -> &'static Wall {
        wall(slug).unwrap()
    }

    #[test]
    fn the_park_list_is_sound() {
        assert_eq!(
            walls()
                .iter()
                .map(|w| (w.stadium, w.slot))
                .collect::<BTreeSet<_>>(),
            (0..7).map(|i| (i, 3 * i)).collect()
        );
        for w in walls() {
            assert!(w.sha256.len() == 64 && !w.why.is_empty());
            assert_eq!(
                (w.tops.len(), w.caps.len()),
                (w.line.len() - 1, w.line.len() - 1)
            );
            assert_eq!(w.editable, w.slug != "toy-field");
            assert!(
                w.points.windows(2).all(|p| p[0].angle < p[1].angle),
                "{}",
                w.slug
            );
            for p in &w.points {
                assert!(
                    p.low <= p.top + 1e-6
                        && p.top <= p.high + 1e-6
                        && p.out <= 0.0
                        && p.near >= 0.0,
                    "{}",
                    p.label
                );
                assert!(
                    !p.why.top.is_empty() && !p.why.inward.is_empty() && !w.fixed.contains(&p.at.0)
                );
            }
            for (name, _) in &w.examples {
                let changes = w.example(name).unwrap();
                assert_eq!(problems(w, &changes), [""; 0], "{name}");
                assert!(!real(w, &changes).is_empty());
                // Saving and opening gives the same wall.
                let (again, title, same) = parse(design(w, name, &changes).as_bytes()).unwrap();
                assert_eq!(
                    (&again.slug, &title, same),
                    (&w.slug, name, real(w, &changes))
                );
            }
        }
        assert!(park("yoshi-park").example("Moon wall").is_err());
    }

    #[test]
    fn every_limit_names_the_place_and_the_reason() {
        for w in walls().iter().filter(|w| w.editable) {
            for p in &w.points {
                for v in [
                    (p.high + 1.0, 0.0),
                    (p.low - 1.0, 0.0),
                    (p.top, p.near + 1.0),
                    (p.top, p.out - 1.0),
                ] {
                    let found = problems(w, &[(p.number, v)].into());
                    assert!(
                        found.first().is_some_and(|f| f.contains(&p.label)),
                        "{} {} {v:?}",
                        w.slug,
                        p.label
                    );
                }
            }
        }
        let refused = |slug: &str, rows: &[(usize, f64, f64)], why: &str| {
            let found = problems(
                park(slug),
                &rows.iter().map(|(i, t, n)| (*i, (*t, *n))).collect(),
            )
            .join(" ");
            assert!(found.contains(why), "{slug}: {found}");
        };
        refused("mario-stadium", &[(1, 4.0, 1.0)], "foul pole");
        refused(
            "yoshi-park",
            &[(2, 3.2, 4.0), (3, 3.2, 4.0)],
            "Piranha Plant",
        );
        refused("bowser-castle", &[(1, 9.0, 0.0), (2, 9.0, 0.0)], "Thwomp");
        refused("peach-garden", &[(1, 7.0, 4.5)], "note block");
        refused("dk-jungle", &[(1, 8.0, 0.0)], "log dam");
        refused("wario-palace", &[(4, 5.0, -1.0)], "cannot move away");
        refused("toy-field", &[], "scoring pads");
    }

    #[test]
    fn the_wall_is_straight_between_points() {
        let w = park("mario-stadium");
        let shape = Shape::new(w, &[(8, (6.0, 4.0))].into());
        let (middle, side) = (shape.at(4, 0.5), shape.at(4, 0.25));
        assert!((middle[0] - 2.0).abs() < 1e-9 && (hypot(middle[1], middle[2]) - 4.0).abs() < 1e-9);
        assert!((0..3).all(|k| (side[k] - middle[k] / 2.0).abs() < 1e-9));
        assert_eq!(shape.bends(), [(4, 0.5)]);
        assert!(Shape::new(w, &Changes::new()).bends().is_empty());
        // Corners without a point of their own follow, and buildings stay.
        let dam = Shape::new(
            park("dk-jungle"),
            &[(1, (6.83, 2.0)), (2, (6.83, 2.0))].into(),
        );
        for corner in 4..7 {
            let [_, x, z] = dam.at(corner, 0.0);
            assert!((hypot(x, z) - 2.0).abs() < 0.05);
        }
        let castle = park("bowser-castle");
        let all = Shape::new(
            castle,
            &castle
                .points
                .iter()
                .map(|p| (p.number, (p.high, p.near)))
                .collect(),
        );
        assert!(castle.fixed.iter().all(|run| all.at(*run, 0.5) == [0.0; 3]));
    }

    #[test]
    fn damaged_design_files() {
        let good = design(park("yoshi-park"), "Hafen é", &[(4, (6.5, -2.0))].into());
        assert_eq!(parse(good.as_bytes()).unwrap().1, "Hafen é");
        for (from, to, why) in [
            ("mssb-park-walls", "mssb-park-design", "version 1"),
            ("\"version\": 1", "\"version\": 1.0", "version 1"),
            ("GYQE01-r0", "GYQP01", "different game"),
            ("yoshi-park", "moon", "does not know"),
            ("Hafen", "Ha\\nfen", "name"),
            ("\"point\": 4", "\"point\": 40", "no point 40"),
            ("6.5", "\"6.5\"", "must be a number"),
            ("-2.0", "1e999", "must be a number"),
            ("\"top\"", "\"point\": 4, \"top\"", "repeated"),
            ("}", "", "not valid"),
        ] {
            let text = good.replacen(from, to, 1);
            assert!(
                text != good && parse(text.as_bytes()).is_err_and(|e| e.message.contains(why)),
                "{why}"
            );
        }
        assert!(parse(&vec![b' '; MAX_BYTES + 1]).is_err_and(|e| e.message.contains("1 MB")));
    }
}
