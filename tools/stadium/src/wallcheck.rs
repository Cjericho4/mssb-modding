//! Builds a changed park in memory and proves it from the finished bytes. It never saves a park or changes a disc.
use crate::{
    parkfile::{
        Collision, Model, ParkFile, Solid, distance, dot, hit, hypot, kind, normal, refuse,
    },
    strict::round2,
    walls::{
        BEHIND, Changes, Corner, GROUND, HARD, MAX_STADIUM, Shape, Wall, changed, damaged, edit,
        kept, places, problems, real,
    },
};
use mssb_clone_core::Result;
use serde::Serialize;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    f64::consts::PI,
};

/// One check of the finished file.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Check {
    /// What was checked.
    pub title: String,
    /// Whether it holds.
    pub passed: bool,
    /// Numbers behind the answer.
    pub detail: String,
}

/// The wall at one angle from home.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// Degrees from center field.
    pub angle: f64,
    /// Original distance from home.
    pub before: f64,
    /// New distance from home.
    pub after: f64,
    /// New height of the top.
    pub top: f64,
}

/// Lower-case hexadecimal SHA-256.
pub fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Counts by name, in the order the names first came up.
#[derive(Default)]
struct Tally(Vec<(String, usize)>);

impl Tally {
    fn add(&mut self, name: &str, n: usize) {
        match self.0.iter_mut().find(|(k, _)| k == name) {
            Some((_, v)) => *v += n,
            None => self.0.push((name.into(), n)),
        }
    }
    fn words(&self) -> String {
        let found: Vec<_> = self
            .0
            .iter()
            .filter(|(_, n)| *n > 0)
            .map(|(k, n)| format!("'{k}': {n}"))
            .collect();
        if found.is_empty() {
            String::new()
        } else {
            format!("{{{}}}", found.join(", "))
        }
    }
    fn is_empty(&self) -> bool {
        self.0.iter().all(|(_, n)| *n == 0)
    }
}

/// Every triangle of a park, cut down to the few that cross a vertical plane through home. The game's own ray test then runs
/// on those, which gives the same answers much faster.
struct Slices(Vec<Solid>);

impl Slices {
    fn solid(c: &Collision) -> Self {
        Self(c.triangles().map(|t| (places(&t), t[2].kind)).collect())
    }
    fn both(faces: impl Iterator<Item = [[f64; 3]; 3]>) -> Self {
        Self(
            faces
                .flat_map(|[a, b, c]| [([a, b, c], 1), ([c, b, a], 1)])
                .collect(),
        )
    }
    /// The drawn face of the wall, solid from both sides.
    fn face(park: &ParkFile, wall: &Wall) -> Self {
        let of = |(n, m): (usize, &Model)| -> Vec<_> {
            let wanted = m
                .triangles
                .iter()
                .filter(move |(t, _)| wall.face.contains(&(n, *t)));
            wanted.map(|(_, f)| m.face(*f)).collect()
        };
        Self::both(park.models.iter().enumerate().flat_map(of))
    }
    /// Everything drawn, visible from both sides.
    fn drawn(park: &ParkFile) -> Self {
        Self::both(
            park.models
                .iter()
                .flat_map(|m| m.triangles.iter().map(|(_, f)| m.face(*f))),
        )
    }
    fn plane(&self, sin: f64, cos: f64) -> Vec<Solid> {
        let crosses = |(c, _): &&Solid| {
            let side = c.map(|v| v[0] * cos - v[2] * sin);
            side[0].min(side[1]).min(side[2]) <= 1e-5
                && side[0].max(side[1]).max(side[2]) >= -1e-5
                && c.iter().any(|v| v[0] * sin + v[2] * cos > -1.0)
        };
        self.0.iter().filter(crosses).copied().collect()
    }
    fn spot(&self, x: f64, z: f64) -> impl Iterator<Item = &Solid> {
        let covers = move |c: &[[f64; 3]; 3], k: usize, at: f64| {
            c[0][k].min(c[1][k]).min(c[2][k]) <= at + 1e-5
                && c[0][k].max(c[1][k]).max(c[2][k]) >= at - 1e-5
        };
        self.0
            .iter()
            .filter(move |(c, _)| covers(c, 0, x) && covers(c, 2, z))
    }
}

/// Distance and top of the asked-for wall at an angle from home, with its section and the place along it.
fn expected(rows: &[Corner], angle: f64) -> Option<(f64, f64, usize, f64)> {
    let (sin, cos) = angle.sin_cos();
    let mut best: Option<(f64, f64, usize, f64)> = None;
    for w in rows.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let (sa, sb) = (a.x * cos - a.z * sin, b.x * cos - b.z * sin);
        if sa == sb || sa * sb > 0.0 {
            continue;
        }
        let u = sa / (sa - sb);
        let r = (a.x + (b.x - a.x) * u) * sin + (a.z + (b.z - a.z) * u) * cos;
        let end = if b.run != a.run { 1.0 } else { b.t };
        if r > 0.0 && best.is_none_or(|b| r < b.0) {
            best = Some((r, a.top + (b.top - a.top) * u, a.run, a.t + (end - a.t) * u));
        }
    }
    best
}

fn same_group(a: &Collision, b: &Collision, r: usize) -> bool {
    a.groups.get(r) == b.groups.get(r)
}

/// Read the new file again and test it. Gives every check, and the wall at each angle that was looked at.
pub fn verify(
    before: &[u8],
    after: &[u8],
    park: &Wall,
    changes: &Changes,
    step: f64,
) -> Result<(Vec<Check>, Vec<Row>)> {
    let (old, new) = (ParkFile::read(before)?, ParkFile::read(after)?);
    let shape = Shape::new(park, changes);
    let mut out = Vec::new();
    let mut note = |title: &str, passed: bool, detail: String| {
        out.push(Check {
            title: title.into(),
            passed,
            detail,
        });
    };
    note(
        "writes back to the same bytes",
        new.bytes()? == after,
        String::new(),
    );
    let grow = after.len() as i64 - before.len() as i64;
    let sections = new.header[3] as i64 - old.header[3] as i64;
    note(
        "only the solid park changes size",
        grow == sections && grow % 32 == 0,
        format!("{grow:+} bytes"),
    );
    note(
        "the file fits the game's memory",
        after.len() <= MAX_STADIUM.max(before.len()),
        format!("{} bytes", after.len()),
    );
    let moved = |o: usize| {
        if o > old.header[2] {
            o as i64 + grow
        } else {
            o as i64
        }
    };
    let aligned = old
        .header
        .iter()
        .zip(&new.header)
        .all(|(o, n)| moved(*o) == *n as i64);
    note(
        "root offsets stay aligned and in order",
        aligned,
        String::new(),
    );
    note(
        "pictures, colours, lists and layout are identical",
        old.rest() == new.rest(),
        String::new(),
    );

    // Boxes: a changed group's box fits exactly, every other box is untouched.
    let (was, now) = (&old.collision, &new.collision);
    let right = now.refs == was.refs
        && now.refs.iter().enumerate().all(|(i, r)| {
            now.boxes[i]
                == if same_group(was, now, *r) {
                    was.boxes[i]
                } else {
                    now.fit(*r)
                }
        });
    note(
        "every box fits its triangles",
        right,
        format!("{} boxes", now.boxes.len()),
    );
    let inside = new.models.iter().all(|m| {
        m.raw.iter().all(|v| {
            (0..3).all(|k| {
                let c = v[k] as f64 / m.unit;
                m.bounds[2 * k] - 0.02 <= c && c <= m.bounds[2 * k + 1] + 0.02
            })
        })
    });
    note(
        "drawn corners stay inside the drawing bounds",
        inside,
        String::new(),
    );

    // Nothing folds over, and pieces that touched still touch.
    let (mut flipped, mut torn) = (Tally::default(), Tally::default());
    for (number, (a, b)) in old.models.iter().zip(&new.models).enumerate() {
        for (texture, f) in &a.triangles {
            let (n0, n1) = (normal(a.face(*f)), normal(b.face(*f)));
            if n0 != n1 && dot(n0, n0) > 1e-7 && dot(n0, n1) <= 0.0 {
                flipped.add(&format!("drawn texture {texture}"), 1);
            }
        }
        let stay = kept(a, number, park);
        let mut spots = HashMap::<[i64; 3], HashSet<[i64; 3]>>::new();
        for i in (0..a.raw.len()).filter(|i| !stay.contains(i)) {
            spots.entry(a.raw[i]).or_default().insert(b.raw[i]);
        }
        torn.add(
            &format!("drawn group {number}"),
            spots.values().filter(|v| v.len() > 1).count(),
        );
    }
    let count = |c: &Collision| {
        let (mut down, mut thin) = (0, 0);
        for t in c.triangles() {
            let n = normal(places(&t));
            down += (GROUND.contains(&(t[2].kind & 0x7f)) && n[1] > 1e-5) as usize;
            thin += (dot(n, n) < 1e-10) as usize;
        }
        (down, thin)
    };
    let ((down0, thin0), (down1, thin1)) = (count(was), count(now));
    if down1 > down0 {
        flipped.add("ground", down1 - down0);
    }
    note(
        "no surface is turned inside out",
        flipped.is_empty(),
        flipped.words(),
    );
    note(
        "no new empty triangles",
        thin1 <= thin0,
        format!("{thin1}, stock {thin0}"),
    );
    note("the drawing has no new gaps", torn.is_empty(), torn.words());
    let kinds = |c: &Collision| c.triangles().map(|t| t[2].kind).collect::<BTreeSet<_>>();
    note(
        "no surface type is added or lost",
        kinds(was) == kinds(now),
        String::new(),
    );

    let mut rows = Vec::new();
    let (met, detail) = walk(&old, &new, park, &shape, step, &mut rows);
    note(
        "fielders and balls meet the drawn wall at every angle",
        met,
        detail,
    );
    let range = |f: fn(&Row) -> f64| {
        let v = rows.iter().map(f);
        (
            v.clone().fold(f64::INFINITY, f64::min),
            v.fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let ((low, high), (near, far)) = (range(|r| r.top), range(|r| r.after));
    note(
        "the wall stands where the design asks",
        !rows.is_empty(),
        if rows.is_empty() {
            "[]".into()
        } else {
            format!(
                "{} angles, tops {low:.1} to {high:.1}, distance {near:.1} to {far:.1}",
                rows.len()
            )
        },
    );
    let (kept, detail) = field(&old, &new, park, &shape);
    note(
        "ground and surface types away from the wall are unchanged",
        kept,
        detail,
    );
    Ok((out, rows))
}

/// What a fielder, a ball and the eye meet at one angle.
struct Look<'a> {
    hard: Vec<Solid>,
    slices: &'a Slices,
    sin: f64,
    cos: f64,
    probe: (u16, f64),
    stops: bool,
    gap: [Option<f64>; 3],
    over: bool,
    tall: bool,
}

impl<'a> Look<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        slices: &'a Slices,
        faces: &Slices,
        park: &Wall,
        angle: f64,
        wall: f64,
        top: f64,
        lean: f64,
    ) -> Self {
        let (sin, cos) = angle.sin_cos();
        let (hard, face) = (slices.plane(sin, cos), faces.plane(sin, cos));
        let point = |r: f64, h: f64| [sin * r, -h, cos * r];
        let over = park.above + 0.1 + lean;
        let (found, at) = hit(&hard, point(20.0, 0.5), point(200.0, 0.5));
        let probe = (
            found,
            at.map_or(f64::INFINITY, |at| hypot(at[0], at[2]) - wall),
        );
        let (mut stops, mut gap) = (true, [None; 3]);
        for (i, h) in [0.5, top * 0.5, top - park.dip].into_iter().enumerate() {
            let (kind, solid) = hit(&hard, point(wall - 3.0, h), point(wall + 3.0, h));
            let (_, drawn) = hit(&face, point(wall - 3.0, h), point(wall + 3.0, h));
            stops &= HARD.contains(&(kind & 0x7f));
            gap[i] = solid.zip(drawn).map(|(a, b)| distance(a, b));
        }
        let (a, b) = (point(wall - 3.0, top + over), point(wall + 0.5, top + over));
        let (over, tall) = (hit(&hard, a, b).0 != 0, hit(&face, a, b).1.is_some());
        Self {
            hard,
            slices,
            sin,
            cos,
            probe,
            stops,
            gap,
            over,
            tall,
        }
    }

    /// Surface type under a ball at this distance from home.
    fn under(&self, r: f64) -> u16 {
        let (x, z) = (self.sin * r, self.cos * r);
        let (mut kind, _) = hit(&self.hard, [x, -40.0, z], [x, 15.0, z]);
        if kind == 0 {
            // The ray ran exactly along an edge: look a hair beside it.
            let (x, z) = (x + 0.013, z + 0.017);
            kind = hit(self.slices.spot(x, z), [x, -40.0, z], [x, 15.0, z]).0;
        }
        kind & 0x7f
    }
}

/// Look at the wall from home at many angles, the way fielders and balls meet it. Where the original wall is uneven or has a
/// post, the new wall must match the same spot of the original.
fn walk(
    old: &ParkFile,
    new: &ParkFile,
    park: &Wall,
    shape: &Shape,
    step: f64,
    rows: &mut Vec<Row>,
) -> (bool, String) {
    let (mut wrong, mut worst) = (Tally::default(), 0.0f64);
    let solids = [Slices::solid(&old.collision), Slices::solid(&new.collision)];
    let faces = [Slices::face(old, park), Slices::face(new, park)];
    // A wall that moves away from home uncovers new field. Something flat must be drawn there, and nothing may stand on it.
    let outward = shape
        .runs
        .iter()
        .zip(&park.line)
        .any(|(r, p)| r.iter().any(|(_, m)| m[1] * p[0] + m[2] * p[1] > 1e-6));
    let scene = outward.then(|| Slices::drawn(new));
    let corners = shape.corners();
    let degrees = |c: &Corner| c.x.atan2(c.z) * (180.0 / PI);
    let Some((first, last)) = corners
        .first()
        .zip(corners.last())
        .map(|(a, b)| (degrees(a), degrees(b)))
    else {
        return (false, String::new());
    };
    for i in 0..((last - first - 0.8) / step) as i64 + 1 {
        let look = first + 0.4 + step * i as f64;
        let angle = look * (PI / 180.0);
        let Some((wall, top, run, t)) = expected(&corners, angle) else {
            continue;
        };
        if shape.still[run] {
            continue;
        }
        let (a, b) = (park.line[run], park.line[run + 1]);
        let (x, z) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        let (was, was_top) = (hypot(x, z), park.top(run, t));
        // A ray from home crosses a slanted wall at an angle, so a sloping top needs a little more room.
        let lean = [-0.004, 0.004]
            .iter()
            .filter_map(|d| expected(&corners, angle + d))
            .filter(|n| n.2 == run)
            .fold(0.0, |most: f64, n| most.max((n.1 - top).abs()))
            / 0.004
            / wall
            * 1.5;
        let one = Look::new(&solids[0], &faces[0], park, x.atan2(z), was, was_top, lean);
        let two = Look::new(&solids[1], &faces[1], park, angle, wall, top, lean);
        rows.push(Row {
            angle: look,
            before: was,
            after: wall,
            top,
        });
        let same = two.probe.0 == one.probe.0 && (two.probe.1 - one.probe.1).abs() <= 0.12;
        if !same {
            wrong.add("a fielder does not find the wall where it should be", 1);
        }
        wrong.add(
            "a ball passes through the wall",
            (!two.stops && one.stops) as usize,
        );
        for (g0, g1) in one.gap.iter().zip(two.gap) {
            match (g0, g1) {
                (_, None) => wrong.add("the drawn wall is missing", g0.is_some() as usize),
                (Some(g0), Some(g1)) => worst = worst.max(g1 - g0),
                _ => {}
            }
        }
        wrong.add(
            "a ball just over the top is stopped",
            (two.over && !one.over) as usize,
        );
        wrong.add(
            "the drawn wall is taller than the solid one",
            (two.tall && !one.tall) as usize,
        );
        if let Some(scene) = scene.as_ref().filter(|_| wall > was + 0.05) {
            let (sin, cos) = angle.sin_cos();
            let scene = scene.plane(sin, cos);
            for back in [0.3, 0.8, 1.6, 2.4] {
                let (x, z) = (sin * (wall - back), cos * (wall - back));
                let floor = hit(&scene, [x, -6.0, z], [x, 1.0, z]).1.map(|at| -at[1]);
                wrong.add(
                    "no drawn field in front of the wall",
                    floor.is_none_or(|h| h < -0.3) as usize,
                );
                wrong.add(
                    "something drawn stands in front of the wall",
                    floor.is_some_and(|h| h > 0.5) as usize,
                );
            }
        }
        // Behind the wall a fair ball must meet structure at once, or a home run would stay in play.
        let end = (was - wall).max(0.0) + park.caps[run].max(park.lid) + 1.0;
        let mut r = 0.1;
        while r < end {
            let under = two.under(wall + r);
            if !BEHIND.contains(&under)
                && !HARD.contains(&under)
                && BEHIND.contains(&one.under(was + r.min(park.caps[run])))
            {
                wrong.add(&format!("surface type {under} behind the wall"), 1);
            }
            r += 0.4;
        }
        for back in [0.3, 1.0, 2.0] {
            let under = two.under(wall - back);
            if !GROUND.contains(&under) && GROUND.contains(&one.under(was - back)) {
                wrong.add(&format!("surface type {under} in front of the wall"), 1);
            }
        }
    }
    if worst > park.gap {
        wrong.add(
            &format!("the drawn and solid wall come apart by {worst:.2} units"),
            1,
        );
    }
    let words = wrong.words();
    if words.is_empty() {
        let words = format!(
            "{} angles, drawn and solid at most {worst:.3} units further apart than in the original",
            rows.len()
        );
        (!rows.is_empty(), words)
    } else {
        (false, words)
    }
}

/// Ground, heights and surface types away from the wall must be exactly as they were.
fn field(old: &ParkFile, new: &ParkFile, park: &Wall, shape: &Shape) -> (bool, String) {
    let (a, b) = (Slices::solid(&old.collision), Slices::solid(&new.collision));
    let (mut moved, mut same, mut shifted) = (Vec::new(), 0, 0.0f64);
    let most =
        |f: fn(&[f64; 2]) -> f64| park.line.iter().map(f).fold(f64::NEG_INFINITY, f64::max) + 12.0;
    let edge = (most(|p| p[0].abs()), most(|p| p[1]));
    let mut x = -edge.0;
    while x < edge.0 {
        let mut z = -45.0;
        while z < edge.1 {
            let (px, pz) = (x + 0.37, z + 0.29);
            if !shape.reach(px, pz) {
                let look = |s: &Slices| hit(s.spot(px, pz), [px, -60.0, pz], [px, 25.0, pz]);
                let ((k0, p0), (k1, p1)) = (look(&a), look(&b));
                let mut shift = p0.zip(p1).map_or(0.0, |(a, b)| distance(a, b));
                if k0 == k1 && k0 & 0x7f == kind::STRUCTURE {
                    // Behind the fence, a slope may share an edge with the wall.
                    (shifted, shift) = (shifted.max(shift), 0.0);
                }
                if k0 != k1 || shift > 1e-3 {
                    moved.push(format!("({px:.1}, {pz:.1}) type {k0} to {k1}"));
                } else {
                    same += 1;
                }
            }
            z += 5.0;
        }
        x += 5.0;
    }
    if moved.is_empty() {
        (
            true,
            format!(
                "{same} places, structure behind the wall shifts by up to {shifted:.2} in height"
            ),
        )
    } else {
        moved.truncate(4);
        (false, moved.join(", "))
    }
}

// ---- Building -------------------------------------------------------------------------------------------------------------
/// A finished park that passed every check.
pub struct Built {
    /// The unpacked stadium file.
    pub bytes: Vec<u8>,
    /// Settings, checks, sizes and hashes. No game data.
    pub report: Value,
}

/// The angles between two looks at the wall, in degrees, for the check before building.
pub const STEP: f64 = 0.75;

/// The parked file with these changes, without any check. Only for looking at.
pub fn shaped(stock: &[u8], park: &Wall, changes: &Changes) -> Result<Vec<u8>> {
    let mut file = ParkFile::read(stock)?;
    edit(&mut file, park, changes)
        .and_then(|_| file.bytes())
        .map_err(damaged)
}

/// Build the park and prove it. The error says why it is refused.
pub fn build(stock: &[u8], park: &Wall, changes: &Changes) -> Result<Built> {
    if sha256(stock) != park.sha256 {
        return refuse(format!(
            "This disc does not have the stock {} (USA revision 0).",
            park.name
        ));
    }
    let found = problems(park, changes);
    if !found.is_empty() {
        return refuse(found.join("\n"));
    }
    let changes = real(park, changes);
    if changes.is_empty() {
        return refuse("The wall is stock, so there is nothing to build.");
    }
    let mut file = ParkFile::read(stock)?;
    if file.bytes()? != stock {
        return refuse(format!("{} does not survive a plain rewrite.", park.name));
    }
    let (counts, bytes) = edit(&mut file, park, &changes)
        .and_then(|counts| Ok((counts, file.bytes()?)))
        .map_err(damaged)?;
    let (checks, rows) = verify(stock, &bytes, park, &changes, STEP)?;
    let failed: Vec<_> = checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| {
            if c.detail.is_empty() {
                c.title.clone()
            } else {
                format!("{} ({})", c.title, c.detail)
            }
        })
        .collect();
    if !failed.is_empty() {
        return refuse(format!(
            "The change is too sharp for this part of the wall. Make it smaller, or give the points beside it a similar height and distance. Failed: {}.",
            failed.join("; ")
        ));
    }
    debug_assert!(changes.iter().all(|(i, v)| changed(&park.points[*i], *v)));
    let report = json!({
        "park": park.slug, "use": "offline-private-experiment-only",
        "points": changes.iter().map(|(i, (top, inward))| json!({
            "point": i, "label": park.points[*i].label, "top": top, "in": inward,
        })).collect::<Vec<_>>(),
        "validation": {"passed": true, "checks": checks.iter().map(|c| &c.title).collect::<Vec<_>>()},
        "stockSha256": park.sha256, "stadiumSha256": sha256(&bytes),
        "counts": {
            "stadiumBytes": bytes.len(), "bytesAdded": bytes.len() as i64 - stock.len() as i64,
            "collisionGroupsChanged": counts.groups, "collisionTrianglesAdded": counts.splits,
            "drawnCornersMoved": counts.drawn,
        },
        "wall": rows.iter().step_by(8).map(|r| json!({
            "angle": round2(r.angle), "distanceBefore": round2(r.before), "distance": round2(r.after), "top": round2(r.top),
        })).collect::<Vec<_>>(),
    });
    Ok(Built { bytes, report })
}

/// The finished files of a park, in the order of `Wall::files`, and one report about all of them.
pub struct BuiltFiles {
    /// Unpacked stadium files.
    pub files: Vec<Vec<u8>>,
    /// As in `Built`, with a part about the night file if there is one.
    pub report: Value,
}

/// Build the wall in every file of the park. `read` gives an original file by its slot. One failure refuses them all, so day and
/// night never differ.
pub fn build_files<B: AsRef<[u8]>>(
    read: impl Fn(usize) -> Result<B>,
    park: &Wall,
    changes: &Changes,
) -> Result<BuiltFiles> {
    let day = build(read(park.slot)?.as_ref(), park, changes)?;
    let (mut files, mut report) = (vec![day.bytes], day.report);
    if let Some(night) = &park.night {
        let mut built = match build(read(night.slot)?.as_ref(), night, changes) {
            Ok(built) => built,
            Err(e) => return refuse(format!("At night: {}", e.message)),
        };
        let part = [
            "validation",
            "stockSha256",
            "stadiumSha256",
            "counts",
            "wall",
        ];
        report["night"] = part
            .into_iter()
            .map(|k| (k.to_owned(), built.report[k].take()))
            .collect::<Map<_, _>>()
            .into();
        files.push(built.bytes);
    }
    Ok(BuiltFiles { files, report })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{made_up, parkfile::Vertex, walls};

    /// Titles of the checks that fail.
    fn failed(stock: &[u8], bytes: &[u8], park: &Wall, changes: &Changes) -> Vec<String> {
        let (checks, _) = verify(stock, bytes, park, changes, STEP).unwrap();
        checks
            .into_iter()
            .filter(|c| !c.passed)
            .map(|c| c.title)
            .collect()
    }

    #[test]
    fn an_invented_park_passes_and_every_break_is_caught() {
        let (stock, park) = (made_up::stadium(), made_up::wall());
        assert!(
            ParkFile::read(&stock).unwrap().bytes().unwrap() == stock,
            "a plain rewrite"
        );
        let changes = park.example("Tall and close").unwrap();
        let built = build(&stock, &park, &changes).unwrap();
        let counts = &built.report["counts"];
        assert!(
            counts["collisionTrianglesAdded"].as_u64().unwrap() > 0,
            "the solid wall is split where it bends"
        );
        assert!(
            counts["bytesAdded"].as_u64().unwrap() > 0
                && counts["drawnCornersMoved"].as_u64().unwrap() > 8
        );
        assert!(
            built.bytes == build(&stock, &park, &changes).unwrap().bytes,
            "the same wall gives the same bytes"
        );

        let good = || ParkFile::read(&built.bytes).unwrap();
        let caught = |file: &ParkFile, title: &str| {
            let found = failed(&stock, &file.bytes().unwrap(), &park, &changes);
            assert!(found.iter().any(|t| t == title), "{title}: {found:?}");
        };
        let (meets, ground) = (
            "fielders and balls meet the drawn wall at every angle",
            "ground and surface types away from the wall are unchanged",
        );
        assert!(failed(&stock, &built.bytes, &park, &changes).is_empty());

        let swap = |file: &mut ParkFile, from: &ParkFile| {
            for (a, b) in file.models.iter_mut().zip(&from.models) {
                a.raw.clone_from(&b.raw);
            }
        };
        // Only the solid wall moved, and only the drawing moved.
        let original = ParkFile::read(&stock).unwrap();
        let mut file = good();
        swap(&mut file, &original);
        caught(&file, meets);
        let mut file = original.clone();
        swap(&mut file, &good());
        caught(&file, meets);
        // A box that does not fit.
        let mut file = good();
        file.collision.boxes[0][4] += 1.0;
        caught(&file, "every box fits its triangles");
        // Ground where a home run should land on structure, and a changed infield.
        let paint = |file: &mut ParkFile, wanted: &dyn Fn(&Vertex) -> bool, to: u16| {
            let all = file
                .collision
                .groups
                .iter_mut()
                .flatten()
                .flat_map(|p| &mut p.vertices);
            all.filter(|v| wanted(v)).for_each(|v| v.kind = to);
        };
        let mut file = good();
        paint(&mut file, &|v| v.kind == kind::STRUCTURE, kind::GRASS);
        caught(&file, meets);
        let mut file = good();
        paint(
            &mut file,
            &|v| v.kind & 0x7f == kind::GRASS && v.at[0].abs() < 40.0,
            kind::DIRT,
        );
        caught(&file, ground);
        // One corner of the drawing in the wrong place.
        let mut file = good();
        let top = (0..file.models[1].raw.len())
            .min_by_key(|i| file.models[1].raw[*i][1] + file.models[1].raw[*i][0].abs())
            .unwrap();
        file.models[1].raw[top][1] += 200;
        caught(&file, meets);
        // One changed picture byte.
        let mut bytes = built.bytes.clone();
        let at = bytes.len() - 100;
        bytes[at] ^= 1;
        assert_eq!(
            failed(&stock, &bytes, &park, &changes),
            ["pictures, colours, lists and layout are identical"]
        );
        // The wall stands somewhere else than the design says.
        let mut other = changes.clone();
        other.insert(1, (7.5, 3.0));
        assert!(
            failed(&stock, &built.bytes, &park, &other)
                .iter()
                .any(|t| t == meets)
        );
        // Bytes that are cut short or are no park at all.
        for bytes in [
            &built.bytes[..built.bytes.len() / 2],
            &[0; 64][..],
            b"",
            &[0xff; 4096][..],
        ] {
            assert!(ParkFile::read(bytes).is_err());
        }
    }

    #[test]
    fn day_and_night_get_the_same_wall_or_none() {
        let park = made_up::wall();
        let changes = park.example("Tall and close").unwrap();
        let read = |slot: usize| {
            Ok(if slot == 0 {
                made_up::stadium()
            } else {
                made_up::night()
            })
        };
        let built = build_files(read, &park, &changes).unwrap();
        assert_eq!(built.files.len(), 2);
        assert_ne!(built.files[0], built.files[1]);
        assert_eq!(built.report["wall"], built.report["night"]["wall"]);
        assert_eq!(
            built.report["night"]["stadiumSha256"],
            sha256(&built.files[1])
        );
        // The same bytes as each file on its own, and one that fails at night refuses both.
        assert!(built.files[0] == build(&made_up::stadium(), &park, &changes).unwrap().bytes);
        let day_only = |_| Ok(made_up::stadium());
        assert!(build_files(day_only, &park, &changes).is_err_and(|e| {
            e.message
                .starts_with("At night: This disc does not have the stock Made-up Park at night")
        }));
        let mut simple = made_up::wall();
        simple.night = None;
        let built = build_files(day_only, &simple, &changes).unwrap();
        assert!(built.files.len() == 1 && built.report.get("night").is_none());
    }

    #[test]
    fn refusals_on_an_invented_park() {
        let (stock, park) = (made_up::stadium(), made_up::wall());
        let refused = |rows: &[(usize, f64, f64)]| {
            let changes = rows
                .iter()
                .map(|(i, top, inward)| (*i, (*top, *inward)))
                .collect();
            build(&stock, &park, &changes)
                .map(|_| ())
                .unwrap_err()
                .message
        };
        assert!(refused(&[(2, 4.0, 0.0)]).contains("nothing to build"));
        assert!(
            refused(&[(2, 9.1, 0.0)])
                .contains("its height must stay between 4 and 9. A made-up limit.")
        );
        assert!(refused(&[(2, 4.0, 6.1)]).contains("Up to 6 toward home. A made-up reason."));
        assert!(refused(&[(0, 4.0, 1.0)]).contains("cannot move toward home"));
        assert!(
            refused(&[(1, 4.0, -1.0)])
                .contains("cannot move away from home. Nothing is behind it.")
        );
        let mut other = stock.clone();
        other[0x700] ^= 1;
        let changes = park.example("Tall and close").unwrap();
        assert!(
            build(&other, &park, &changes)
                .is_err_and(|e| e.message.contains("does not have the stock"))
        );
        let real = walls::wall("yoshi-park").unwrap();
        let mut file = ParkFile::read(&stock).unwrap();
        assert!(
            edit(&mut file, real, &real.example("Taller fence").unwrap())
                .is_err_and(|e| e.message.contains("does not have Yoshi"))
        );
        // Here the field stretches cleanly, so the same wall may also move away from home once its point allows it.
        let mut wider = made_up::wall();
        for p in &mut wider.points[1..4] {
            p.out = -4.0;
        }
        let changes = [(1, (4.0, -3.0)), (2, (4.0, -3.0)), (3, (4.0, -3.0))].into();
        build(&stock, &wider, &changes).unwrap();
    }
}
