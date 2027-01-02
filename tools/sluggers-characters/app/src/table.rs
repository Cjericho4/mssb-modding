//! Which Super Sluggers clip fills each animation of Superstar Baseball, for every character. Made by hand, by looking at the clips.
//! Times are units of 1/30 second; the game shows two pictures per unit.
use crate::clips::Clip;
use crate::fail::*;
use crate::gpc;
use crate::job::Job;
use crate::num::*;
use crate::rig::{Rig, poses};
use crate::sluggers::Model;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// File and clip of Super Sluggers.
    Own(usize, usize),
    /// File and clip of the base character.
    Base(usize, usize),
    /// Between two own clips: share of the second at the start and at the end.
    Mix((usize, usize), (usize, usize), f64, f64),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Rise {
    Full,
    /// Every jump only this high.
    Part(f64),
    /// (time, share): only jumps after the first time are lowered.
    From(Vec<(f64, f64)>),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub src: Source,
    /// (new time, time in the source). Empty: as it is.
    pub map: Vec<(f64, f64)>,
    /// Length of the cross-fade from the part before.
    pub fade: f64,
    /// Chest and head turned by these angles.
    pub yaw: Option<(f64, f64)>,
    pub rise: Rise,
    /// (file, clip, from, to, share): between these times the hips rise as far as the base character's, because the camera follows his jump.
    pub air: Option<(usize, usize, f64, f64, f64)>,
    /// Arms lifted until the glove is where the base character has it in this clip.
    pub reach: Option<usize>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    /// None: as long as the source.
    pub length: Option<f64>,
    pub looped: bool,
    pub parts: Vec<Part>,
    pub note: String,
}
/// None = he stands still.
pub type Entry = Option<Fill>;
pub type Bank = BTreeMap<usize, Entry>;
type M<'a> = &'a [(f64, f64)];

fn part(src: Source, map: M) -> Part {
    Part { src, map: map.to_vec(), fade: 2.0, yaw: None, rise: Rise::Full, air: None, reach: None }
}
fn own(f: usize, c: usize, map: M) -> Part {
    part(Source::Own(f, c), map)
}
fn faded(f: usize, c: usize, fade: f64, map: M) -> Part {
    Part { fade, ..own(f, c, map) }
}
fn fill(length: impl Into<Option<f64>>, looped: bool, parts: Vec<Part>, note: &str) -> Entry {
    Some(Fill { length: length.into(), looped, parts, note: note.into() })
}
/// One clip, stretched to a length.
fn one(f: usize, c: usize, length: f64) -> Entry {
    fill(length, false, vec![own(f, c, &[])], "")
}
/// One clip that repeats.
fn round_(f: usize, c: usize) -> Entry {
    fill(None, true, vec![own(f, c, &[])], "")
}
fn timed(f: usize, c: usize, length: f64, note: &str, map: M) -> Entry {
    fill(length, false, vec![own(f, c, map)], note)
}
/// The base character's own movement on this body.
fn base(f: usize, c: usize, length: impl Into<Option<f64>>, looped: bool, note: &str) -> Entry {
    fill(length, looped, vec![part(Source::Base(f, c), &[])], note)
}

#[derive(Clone)]
struct Table {
    bat: Bank,
    run: Bank,
    field: Bank,
    pitch: Bank,
    catch: Bank,
    show: Bank,
}

/// The first character. All others start from this table.
fn funky() -> Table {
    let mix = |length: f64, looped, a, b, note: &str| fill(length, looped, vec![part(Source::Mix((7, 0), (7, 5), a, b), &[])], note);
    let bat = BTreeMap::from([
        (0, round_(7, 0)),
        (1, one(7, 4, 30.0)),
        (2, timed(7, 1, 6.0, "surfboard level and across the plate at 3.0, like every stock bat", &[(0.0, 0.0), (3.0, 2.9), (6.0, 5.0)])),
        (3, one(7, 3, 26.0)),
        (4, one(7, 9, 34.0)),
        (5, one(7, 2, 12.0)),
        (6, one(7, 10, 40.0)),
        (7, round_(7, 11)),
        (8, timed(7, 7, 6.0, "as the normal swing", &[(0.0, 0.0), (3.0, 2.9), (6.0, 5.0)])),
        (9, one(7, 8, 17.0)),
        (10, round_(7, 5)),
        (11, mix(30.0, true, 0.35, 0.35, "no Sluggers clip; stance leaned 35% toward his charge pose")),
        (12, mix(15.0, false, 0.0, 0.35, "as 11, moving into it")),
        (13, one(7, 6, 20.0)),
        (14, one(7, 12, 5.0)),
        (15, round_(7, 13)),
        (16, one(7, 14, 13.0)),
        (17, fill(35.0, false, vec![own(7, 13, &[(0.0, 0.0), (12.0, 12.0)]), own(7, 14, &[(10.0, 0.0), (35.0, 15.0)])], "bunt missed: hold, then reset")),
        (18, one(7, 15, 70.0)),
        (19, one(7, 16, 65.0)),
        (20, one(7, 17, 60.0)),
        (21, one(7, 18, 70.0)),
        (22, one(7, 19, 70.0)),
        (23, one(7, 20, 65.0)),
        (24, one(7, 21, 35.0)),
        (25, one(7, 22, 25.0)),
        (26, round_(7, 23)),
        (27, one(7, 24, 60.0)),
        (28, one(7, 26, 70.0)),
        (29, mix(20.0, false, 0.35, 0.0, "back out of 11")),
    ]);
    // the base is reached at 25.5; the earlier part never shows, because play starts 8 to 11 units before the base
    let slide = |end: usize, note: &str| fill(39.0, false, vec![own(8, 4, &[(0.0, 0.0), (14.0, 0.0), (25.5, 12.0)]), own(8, end, &[(25.5, 0.0), (39.0, 15.0)])], note);
    let run = BTreeMap::from([
        (0, round_(8, 0)),
        (1, None),
        (2, round_(8, 1)),
        (3, one(8, 2, 20.0)),
        (4, one(8, 3, 21.0)),
        (5, slide(5, "slide")),
        (6, slide(5, "body check slide; the normal slide")),
        (7, slide(6, "slide")),
        (8, base(3, 8, 38.0, false, "GAP: Sluggers has no lead-off walk. Base motion on his body")),
        (9, None),
        (10, None),
        (11, round_(8, 9)),
        (12, fill(None, true, vec![own(8, 9, &[])], "same waiting clip as 11")),
        (13, one(8, 10, 60.0)),
        (14, round_(8, 11)),
        (15, one(8, 12, 90.0)),
    ]);
    let turned = |a: f64, b: f64, note: &str| fill(None, true, vec![Part { yaw: Some((a, b)), ..own(6, 13, &[]) }], note);
    let lifted = |c: usize, like: usize, note: &str| fill(14.0, false, vec![Part { reach: Some(like), ..own(6, c, &[]) }], note);
    let field = BTreeMap::from([
        (0, round_(6, 0)),
        (1, round_(6, 1)),
        (2, round_(6, 2)),
        (3, round_(6, 3)),
        (4, round_(6, 4)),
        (5, round_(6, 6)),
        (6, round_(6, 7)),
        (7, round_(6, 8)),
        (8, round_(6, 9)),
        (9, round_(6, 10)),
        (10, round_(6, 11)),
        (11, round_(6, 12)),
        (12, round_(6, 13)),
        (13, turned(-30.0, -50.0, "his low run, turned to reach right; Sluggers has one low run only")),
        (14, turned(25.0, 45.0, "his low run, turned to reach left")),
        (15, None),
        (16, round_(6, 30)),
        (17, lifted(15, 17, "Sluggers has one front catch; arms lifted to the base's catch height")),
        (18, one(6, 15, 14.0)),
        (19, one(6, 16, 14.0)),
        (20, lifted(17, 20, "arms lifted")),
        (21, one(6, 17, 14.0)),
        (22, lifted(17, 22, "arms lowered")),
        (23, lifted(18, 23, "arms lifted")),
        (24, one(6, 18, 14.0)),
        (25, lifted(18, 25, "arms lowered")),
        (26, one(6, 20, 15.0)),
        (
            27,
            fill(
                45.0,
                false,
                vec![own(6, 19, &[(0.0, 0.0), (10.0, 12.0), (22.0, 15.0)]), own(6, 20, &[(22.0, 0.0), (37.0, 15.0)]), faded(6, 2, 6.0, &[(36.0, 0.0), (45.0, 9.0)])],
                "dive, then his get-up; caught ball at 10",
            ),
        ),
        (28, one(6, 33, 45.0)),
        (29, timed(6, 21, 25.0, "hand speed peaks at 4.5 as the base's; ball leaves at 3", &[(0.0, 0.0), (4.5, 5.0), (25.0, 25.0)])),
        (30, timed(6, 22, 40.0, "peak at 15; ball leaves at 16.5", &[(0.0, 0.0), (15.0, 10.0), (40.0, 37.0)])),
        (31, timed(6, 23, 21.0, "", &[(0.0, 0.0), (2.0, 2.5), (21.0, 23.0)])),
        (32, None),
        (33, timed(6, 27, 15.0, "low swipe; purpose inferred from the pose", &[])),
        (34, fill(None, true, vec![own(12, 1, &[])], "run with the arms out in front")),
        (35, fill(None, true, vec![own(6, 31, &[])], "dizzy loop, hands on head")),
        (36, timed(6, 37, 60.0, "knocked over, then lies still", &[(0.0, 0.0), (36.0, 30.0), (60.0, 30.0)])),
        (37, one(6, 38, 45.0)),
        (38, fill(45.0, false, vec![own(6, 24, &[(0.0, 0.0), (30.0, 30.0)]), faded(6, 25, 1.0, &[(30.0, 0.0), (45.0, 15.0)])], "rise, then hang")),
        (39, one(6, 26, 19.0)),
        (40, round_(6, 39)),
        (41, one(6, 40, 20.0)),
        (42, round_(6, 41)),
        (43, round_(6, 42)),
        (44, round_(6, 43)),
    ]);
    let pitch = BTreeMap::from([
        (0, round_(9, 0)),
        (
            1,
            fill(
                80.0,
                false,
                vec![own(9, 1, &[(0.0, 0.0), (30.0, 30.0)]), faded(9, 2, 1.0, &[(30.0, 0.0), (37.5, 7.5)]), faded(9, 3, 1.0, &[(37.5, 0.0), (50.0, 12.5), (80.0, 44.0)])],
                "ball leaves at 50 for every character; his arm peaks there",
            ),
        ),
        (2, one(9, 5, 39.0)),
        (
            3,
            fill(
                60.0,
                false,
                vec![own(9, 1, &[(0.0, 0.0), (25.25, 30.0)]), faded(9, 6, 1.0, &[(25.25, 0.0), (30.0, 4.75), (60.0, 36.0)])],
                "ball leaves at 30 for every character",
            ),
        ),
        (4, one(9, 5, 43.0)),
        (5, one(9, 7, 60.0)),
        (6, one(9, 8, 60.0)),
        (
            7,
            fill(
                70.0,
                false,
                vec![
                    own(9, 0, &[(0.0, 0.0), (8.0, 8.0)]),
                    faded(6, 4, 6.0, &[(4.0, 0.0), (34.0, 30.0)]),
                    faded(6, 4, 1.0, &[(34.0, 0.0), (64.0, 30.0)]),
                    faded(9, 0, 8.0, &[(60.0, 0.0), (70.0, 10.0)]),
                ],
                "GAP: no tired clip; his slumped pose, twice",
            ),
        ),
        (8, fill(70.0, false, vec![own(12, 4, &[])], "his stretch from the waiting clips")),
        (9, one(9, 9, 70.0)),
        (10, round_(9, 4)),
        (11, fill(None, true, vec![own(9, 4, &[])], "same waiting clip as 10")),
    ]);
    let catch = BTreeMap::from([(0, round_(10, 0)), (1, timed(6, 2, 30.0, "pitcher settles into fielding stance", &[]))]);
    let low = |f: usize, c: usize, note: &str| fill(60.0, false, vec![Part { rise: Rise::Part(0.4), ..own(f, c, &[]) }], note);
    let show = BTreeMap::from([
        (0, round_(12, 0)),
        (1, low(12, 22, "jump lowered so he stays in the picture")),
        (2, round_(12, 23)),
        (3, round_(8, 8)),
        (4, low(11, 0, "MVP entrance; jump lowered so he stays in the picture")),
        (5, base(17, 5, 180.0, false, "GAP: long trophy pose; base motion on his body, prop track copied")),
        (6, round_(12, 0)),
        (7, one(11, 4, 60.0)),
        (8, round_(11, 5)),
        (9, round_(12, 0)),
        (10, one(11, 6, 60.0)),
        (11, round_(11, 7)),
    ]);
    Table { bat, run, field, pitch, catch, show }
}

// ---- measured on the player's discs ----

/// Time at which this joint moves fastest.
fn peak(rig: &Rig, joint: usize, c: &Clip) -> f64 {
    let n = ((c.length() + 0.01) / 0.25).ceil() as usize;
    let p: Vec<V3> = (0..n).map(|k| rig.pose(&poses(c.at(k as f64 * 0.25)))[joint].t).collect();
    let mut best = (0, 0.0);
    for k in 0..n - 1 {
        let v = if (k as f64 * 0.25) < 1.0 { 0.0 } else { snap(norm(sub(p[k + 1], p[k])) * 4.0) };
        if v > best.1 {
            best = (k, v);
        }
    }
    decimals(best.0 as f64 * 0.25 + 0.125, 2)
}
const TIMING: usize = 0x17A364; // in the program of the match: when the ball leaves the hand, 5 bytes per character
const SLIDES: usize = 0x179DA0;

/// Times at which the ball leaves the hand in the three kinds of throw.
pub fn releases(job: &Job) -> [f64; 3] {
    [0, 1, 2].map(|k| job.baseball.rel[TIMING + 5 * job.base + k] as f64 / 2.0)
}
/// Clip lengths of the base character.
fn length(job: &Job, t: usize, s: usize) -> Res<f64> {
    Ok(decimals(job.bank(t)?[s].length(), 2))
}
/// How far the wind-up goes before a quick pitch: where its pose is closest to the first pose of that pitch.
fn windup(job: &Job, m: &Model) -> Res<f64> {
    let rig = Rig::sluggers(m);
    let q = job.clips(9)?;
    let joints: Vec<usize> = (0..rig.joints.len()).filter(|i| rig.joints[*i].id < 0x100).collect();
    let turns = |c: usize, t: f64| {
        let w = rig.pose(&poses(q[c].at(t)));
        joints.iter().map(|i| w[*i].rot()).collect::<Vec<M3>>()
    };
    let want = turns(6, 0.0);
    let mut best = (f64::MAX, 0.0);
    for k in (0..=q[1].length() as usize).step_by(2) {
        let have = turns(1, k as f64);
        let angle: f64 = want.iter().zip(&have).map(|(x, y)| degrees(acos((trace(&mm(x, &t(y))) - 1.0) / 2.0))).sum();
        let angle = decimals(snap(angle / joints.len() as f64), 1);
        if angle < best.0 {
            best = (angle, k as f64);
        }
    }
    Ok(best.1.max(2.0))
}

/// The wind-up of a quick pitch: from `from` to `to`, where it stands at `up` of its clip. If there is time before it, he goes on waiting as
/// he did, and glides into it. Wiggler's clip jumps in its first moment, which Super Sluggers hides by mixing it with the one before.
fn wind(from: f64, to: f64, up: f64) -> Vec<Part> {
    if from < 3.0 {
        return vec![own(9, 1, &[(0.0, 0.0), (from, 0.0), (to, up)])];
    }
    let from = from.min(to - 12.0);
    let fade = 9.0;
    vec![own(9, 0, &[(0.0, 0.0), (from + fade, from + fade)]), faded(9, 1, fade, &[(from, 0.0), (to, up)])]
}
/// A pitch that is over before the base character's goes on with the waiting clip that the game plays after it (10 and 11), so that he does not
/// stand frozen. It is timed backwards from the end, because that clip starts from its beginning then.
fn afterwards(job: &Job, e: &Entry) -> Res<Entry> {
    let Some(mut e) = e.clone() else { return Ok(None) };
    let (Some(l), Some(last)) = (e.length, e.parts.last_mut()) else { return Ok(Some(e)) };
    let Some(over) = last.map.iter().position(|m| Some(m.1) == last.map.last().map(|z| z.1)) else { return Ok(Some(e)) };
    let from = last.map[over].0;
    if l - from < 3.0 {
        return Ok(Some(e));
    }
    last.map.truncate(over + 1);
    let n = job.clips(9)?[4].length();
    let mut at = l - n * ((l - from) / n).ceil();
    while at < l - 1e-9 {
        // the first one starts in the middle of the clip
        let start = at.max(from);
        e.parts.push(faded(9, 4, if at <= from { (l - from).min(8.0) } else { 0.5 }, &[(start, start - at), (at + n, n)]));
        at += n;
    }
    Ok(Some(e))
}
/// The stretch between two pitches comes out of the way he waits and goes back into it, because the game mixes the two for a moment only.
fn stretch(job: &Job, e: &Entry) -> Res<Entry> {
    let Some(e) = e else { return Ok(None) };
    let l = e.length.filter(|l| *l != 0.0).ok_or(Fail::Fault("the stretch needs a length".into()))?;
    let n = |f: usize, c: usize| -> Res<f64> { Ok(job.clips(f)?[c].length()) };
    let (rest, a, z) = (n(9, 0)?, 2.0, l - 8.0);
    let mut parts = vec![own(9, 0, &[(0.0, 0.0), (10.0, 10.0)])];
    for (i, p) in e.parts.iter().enumerate() {
        let map = match p.src {
            Source::Own(f, c) if p.map.is_empty() => vec![(0.0, 0.0), (l, n(f, c)?)],
            _ => p.map.clone(),
        };
        let map = map.iter().map(|(x, y)| (a + x * (l - 2.0 - a) / l, *y)).collect();
        parts.push(Part { fade: if i == 0 { 8.0 } else { p.fade }, map, ..p.clone() });
    }
    parts.push(faded(9, 0, 8.0, &[(z, rest - 8.0), (l, rest)]));
    Ok(fill(l, false, parts, &e.note))
}
/// Times in the character's own clips: the bat crosses the plate, the throwing hand and the pitching hand are fastest, the body is down.
struct Own {
    swing: f64,
    swipe: f64,
    throw: f64,
    long: f64,
    lob: f64,
    charge: f64,
    quick: f64,
    down: f64,
    walls: bool,
}
/// The first table, timed to another base character.
fn retimed(job: &Job, p: Own) -> Res<Table> {
    let mut t = funky();
    let bl = |f: usize, c: usize| length(job, f, c);
    let n = |f: usize, c: usize| -> Res<f64> { Ok(decimals(job.clips(f)?[c].length(), 2)) };
    let rig = Rig::stock(&gpc::read_body(&job.stock(job.base, 0)?)?.layout);
    for (s, c, x) in [(2, 1, p.swing), (8, 7, p.swipe)] {
        let l = bl(2, s)?;
        t.bat.insert(s, timed(7, c, l, "bat crosses the plate at 3.0", &[(0.0, 0.0), (3.0, x), (l, (x + l - 3.0).min(5.0))]));
    }
    for (s, c) in [(4, 9), (9, 8), (14, 12), (24, 21), (25, 22)] {
        t.bat.insert(s, one(7, c, bl(2, s)?));
    }
    let l = bl(2, 5)?;
    t.bat.insert(5, timed(7, 2, l, "follow-through", &[(0.0, 0.0), (l, n(7, 2)?.min(l + 2.0))]));
    let l = bl(2, 17)?;
    t.bat.insert(17, fill(l, false, vec![own(7, 13, &[(0.0, 0.0), (12.0, 12.0)]), own(7, 14, &[(10.0, 0.0), (l, n(7, 14)?)])], "bunt missed: hold, then reset"));
    let slide = job.baseball.rel[SLIDES + 5 * job.base + 2] as f64 / 2.0;
    let e = slide + 16.0;
    let slides = |c: usize, note: &str| -> Res<Entry> {
        let parts = vec![own(8, 4, &[(0.0, 0.0), (slide - 11.5, 0.0), (slide, p.down)]), faded(8, c, 3.0, &[(slide, 0.0), (e, n(8, c)?.min(16.0))])];
        Ok(fill(e, false, parts, note))
    };
    t.run.insert(3, one(8, 2, bl(3, 3)?));
    t.run.insert(4, one(8, 3, bl(3, 4)?));
    t.run.insert(5, slides(5, "slide")?);
    t.run.insert(6, slides(5, "body check slide")?);
    t.run.insert(7, slides(6, "slide")?);
    t.run.insert(8, base(3, 8, bl(3, 8)?, false, "GAP: no lead-off walk in Sluggers; base motion on this body"));
    t.run.insert(15, one(8, 12, bl(3, 15)?));
    for s in 17..26 {
        t.field.get_mut(&s).unwrap().as_mut().unwrap().length = Some(bl(4, s)?);
    }
    for (k, (s, c, x)) in [(29, 21, p.throw), (30, 22, p.long), (31, 23, p.lob)].into_iter().enumerate() {
        let (l, a) = (bl(4, s)?, peak(&rig, rig.ix(25), &job.bank(4)?[s]));
        let note = format!("hand fastest at {a} as the base; ball leaves at {}", releases(job)[k]);
        t.field.insert(s, timed(6, c, l, &note, &[(0.0, 0.0), (a, x), (l, n(6, c)?)]));
    }
    for s in [26, 28, 33, 37, 39] {
        let f = t.field.get_mut(&s).unwrap().as_mut().unwrap();
        f.length = Some(bl(4, s)?);
        f.looped = false;
        f.parts[0].map.clear();
    }
    let l = bl(4, 38)?;
    let q = n(6, 24)?.min(l * 0.66);
    t.field.insert(38, fill(l, false, vec![own(6, 24, &[(0.0, 0.0), (q, q)]), faded(6, 25, 1.0, &[(q, 0.0), (l, n(6, 25)?.min(l - q))])], "rise, then hang"));
    if p.walls {
        t.field.insert(41, one(6, 40, bl(4, 41)?));
    } else {
        for s in 40..45 {
            t.field.insert(s, base(4, s, bl(4, s)?, s != 41, "GAP: no wall clips and no wall ability; base motion on this body"));
        }
    }
    let (l, a) = (bl(5, 1)?, p.charge);
    let h = 50.0 - 30.0 - a;
    let last = n(9, 3)?;
    let parts = vec![
        own(9, 1, &[(0.0, 0.0), (30.0, n(9, 1)?)]),
        faded(9, 2, 1.0, &[(30.0, 0.0), (30.0 + h, h)]),
        faded(9, 3, 1.0, &[(30.0 + h, 0.0), (50.0, a), (l.min(50.0 + last - a), last), (l + 0.01, last)]),
    ];
    t.pitch.insert(1, fill(l, false, parts, "ball leaves at 50 for every character; the arm is fastest there"));
    let (l, a) = (bl(5, 3)?, p.quick);
    let w = 30.0 - a;
    let up = windup(job, &*job.own(0)?)?;
    let last = n(9, 6)?;
    let mut parts = wind((w - up * 1.6).max(0.0), w, up);
    parts.push(faded(9, 6, 1.0, &[(w, 0.0), (30.0, a), (l.min(30.0 + last - a), last), (l + 0.01, last)]));
    t.pitch.insert(3, fill(l, false, parts, "ball leaves at 30 for every character"));
    for (s, c) in [(2, 5), (4, 5), (5, 7), (6, 8), (9, 9)] {
        t.pitch.insert(s, one(9, c, bl(5, s)?));
    }
    let l = bl(5, 7)?;
    let m = (l - 8.0) / 2.0 + 4.0;
    let parts = vec![
        own(9, 0, &[(0.0, 0.0), (8.0, 8.0)]),
        faded(6, 4, 6.0, &[(4.0, 0.0), (m, m - 4.0)]),
        faded(6, 4, 1.0, &[(m, 0.0), (l - 6.0, l - 6.0 - m)]),
        faded(9, 0, 8.0, &[(l - 10.0, n(9, 0)? - 10.0), (l, n(9, 0)?)]),
    ];
    t.pitch.insert(7, fill(l, false, parts, "GAP: no tired clip; the slumped pose, twice"));
    t.pitch.get_mut(&8).unwrap().as_mut().unwrap().length = Some(bl(5, 8)?);
    t.catch.insert(1, timed(6, 2, bl(6, 1)?, "pitcher settles into fielding stance", &[]));
    t.show.get_mut(&4).unwrap().as_mut().unwrap().length = Some(bl(16, 4)?);
    t.show.insert(5, base(17, 5, bl(17, 5)?, false, "GAP: long trophy pose; base motion on this body, prop track copied"));
    t.show.insert(7, one(11, 4, bl(16, 7)?));
    t.show.insert(10, one(11, 6, bl(16, 10)?));
    Ok(t)
}

// ---- the characters. The home-run camera follows a script made for each base character's jump, so the celebration gets his timing ----

fn air(length: f64, map: &[(f64, f64)], air: (usize, usize, f64, f64, f64)) -> Entry {
    fill(length, false, vec![Part { air: Some(air), ..own(8, 12, map) }], "jump at the base character's time and height, because the home-run camera follows him")
}
/// Times in percent of the clip, as they were looked up in the pictures.
fn percent(of: f64, map: &[(f64, f64)]) -> Vec<(f64, f64)> {
    map.iter().map(|(a, b)| (*a, decimals(b * of / 100.0, 2))).collect()
}

fn funky_kong() -> Table {
    let mut t = funky();
    let rise = Rise::From(vec![(21.0, 0.36), (36.0, 0.36), (44.0, 0.475), (52.0, 0.49)]);
    t.bat.insert(28, fill(70.0, false, vec![Part { rise, ..own(7, 26, &[]) }], "back flip after the ride lowered so he stays in the batting picture"));
    t.run.insert(13, fill(60.0, false, vec![Part { rise: Rise::Part(0.3), ..own(8, 10, &[]) }], "jump lowered: the camera after a replay is set for one who stays on the ground"));
    t.run.insert(15, timed(8, 12, 90.0, "jump retimed, because the home-run camera follows a fixed script", &[(0.0, 0.0), (21.0, 12.0), (39.0, 21.5), (53.0, 33.0), (90.0, 70.0)]));
    t
}
fn kritter() -> Table {
    let mut t = funky();
    t.bat.insert(2, timed(7, 1, 6.0, "mace crosses the plate at 3.0 (his at 2.5)", &[(0.0, 0.0), (3.0, 2.5), (6.0, 5.0)]));
    t.bat.insert(8, timed(7, 7, 6.0, "as the normal swing (his at 2.9)", &[(0.0, 0.0), (3.0, 2.9), (6.0, 5.0)]));
    t.bat.insert(17, fill(35.0, false, vec![own(7, 13, &[(0.0, 0.0), (12.0, 12.0)]), own(7, 14, &[(10.0, 0.0), (35.0, 17.0)])], "bunt missed: hold, then reset"));
    let slide = |c: usize, to: f64, note: &str| fill(39.0, false, vec![own(8, 4, &[(0.0, 0.0), (14.0, 0.0), (25.5, 10.0)]), own(8, c, &[(25.5, 0.0), (39.0, to)])], note);
    t.run.insert(5, slide(5, 17.0, "slide"));
    t.run.insert(6, slide(5, 17.0, "body check slide"));
    t.run.insert(7, slide(6, 13.0, "slide"));
    t.field.insert(29, timed(6, 21, 25.0, "hand speed peaks at 4.5 as the base; ball leaves at 3", &[(0.0, 0.0), (4.5, 4.4), (25.0, 25.0)]));
    t.field.insert(30, timed(6, 22, 40.0, "peak at 15; ball leaves at 16.5", &[(0.0, 0.0), (15.0, 7.4), (40.0, 44.0)]));
    t.field.insert(31, timed(6, 23, 21.0, "his lob starts at once; eased in", &[(0.0, 0.0), (2.0, 1.0), (21.0, 20.0)]));
    t.field.insert(38, fill(45.0, false, vec![own(6, 24, &[(0.0, 0.0), (30.0, 30.0)]), faded(6, 25, 1.0, &[(30.0, 0.0), (45.0, 14.0)])], "rise, then hang"));
    let gap = "GAP: no wall clips and no wall ability; base motion on his body";
    for k in 40..45 {
        t.field.insert(
            k,
            base(
                4,
                k,
                match k {
                    40 => Some(30.0),
                    41 => Some(20.0),
                    _ => None,
                },
                k != 41,
                gap,
            ),
        );
    }
    let parts = vec![own(9, 1, &[(0.0, 0.0), (30.0, 30.0)]), faded(9, 2, 1.0, &[(30.0, 0.0), (40.5, 10.5)]), faded(9, 3, 1.0, &[(40.5, 0.0), (50.0, 9.5), (80.0, 47.0)])];
    t.pitch.insert(1, fill(80.0, false, parts, "ball leaves at 50 for every character; his arm peaks there"));
    let parts = vec![own(9, 1, &[(0.0, 0.0), (25.5, 17.0)]), faded(9, 6, 1.5, &[(25.5, 0.0), (30.0, 4.5), (60.0, 42.0)])];
    t.pitch.insert(3, fill(60.0, false, parts, "ball leaves at 30 for every character; wind-up stops at 17, where it fits his quick throw best"));
    // in the air from 21 to 53, 7 units up
    let map: Vec<(f64, f64)> =
        [(0.0, 0.0), (10.0, 9.5), (20.0, 10.6), (37.0, 16.0), (53.0, 21.3), (70.0, 47.0), (90.0, 67.0)].iter().map(|(a, b)| (*a, decimals(b * 100.0 / 90.0, 2))).collect();
    t.run.insert(15, air(90.0, &map, (3, 15, 18.0, 56.0, 1.0)));
    t
}
fn baby_dk() -> Table {
    // on Baby Mario's times: the ball leaves the hand at 3.5 / 16 / 5.5, a slide reaches the base at 20
    let mut t = funky();
    t.bat.insert(2, timed(7, 1, 5.0, "banana crosses the plate at 3.0", &[]));
    t.bat.insert(8, timed(7, 7, 5.0, "as the normal swing", &[]));
    t.bat.insert(4, one(7, 9, 26.0));
    t.bat.insert(5, timed(7, 2, 13.0, "follow-through", &[(0.0, 0.0), (13.0, 15.0)]));
    t.bat.insert(9, one(7, 8, 25.0));
    t.bat.insert(14, one(7, 12, 15.0));
    t.bat.insert(17, fill(28.0, false, vec![own(7, 13, &[(0.0, 0.0), (12.0, 12.0)]), own(7, 14, &[(10.0, 0.0), (28.0, 15.0)])], "bunt missed: hold, then reset"));
    let slide = |c: usize, note: &str| fill(36.0, false, vec![own(8, 4, &[(0.0, 0.0), (8.5, 0.0), (20.0, 14.0)]), faded(8, c, 3.0, &[(20.0, 0.0), (36.0, 15.0)])], note);
    t.run.insert(3, one(8, 2, 15.0));
    t.run.insert(4, one(8, 3, 11.0));
    t.run.insert(5, slide(5, "slide"));
    t.run.insert(6, slide(5, "body check slide"));
    t.run.insert(7, slide(6, "slide"));
    t.run.insert(8, base(3, 8, 40.0, false, "GAP: no lead-off walk in Sluggers; base motion on his body"));
    for (k, n) in [(17, 15.0), (18, 15.0), (19, 17.0), (20, 15.0), (21, 15.0), (22, 16.0), (23, 16.0), (24, 16.0), (25, 16.0)] {
        t.field.get_mut(&k).unwrap().as_mut().unwrap().length = Some(n);
    }
    t.field.insert(29, timed(6, 21, 26.0, "hand speed peaks at 5 as the base; ball leaves at 3.5", &[(0.0, 0.0), (5.0, 3.6), (26.0, 25.0)]));
    t.field.insert(30, timed(6, 22, 45.0, "peak at 14; ball leaves at 16", &[(0.0, 0.0), (14.0, 6.6), (45.0, 45.0)]));
    t.field.insert(31, timed(6, 23, 26.0, "peak at 5; ball leaves at 5.5", &[(0.0, 0.0), (5.0, 1.7), (26.0, 21.0)]));
    t.field.insert(33, timed(6, 27, 20.0, "low swipe; purpose inferred from the pose", &[]));
    t.field.insert(38, fill(38.0, false, vec![own(6, 24, &[(0.0, 0.0), (25.0, 25.0)]), faded(6, 25, 1.0, &[(25.0, 0.0), (38.0, 13.0)])], "rise, then hang"));
    t.field.insert(39, one(6, 26, 21.0));
    t.field.insert(41, one(6, 40, 7.0));
    let parts =
        vec![own(9, 1, &[(0.0, 0.0), (30.0, 30.0)]), faded(9, 2, 1.0, &[(30.0, 0.0), (44.2, 14.2)]), faded(9, 3, 1.0, &[(44.2, 0.0), (50.0, 5.8), (71.0, 25.0), (76.0, 25.0)])];
    t.pitch.insert(1, fill(76.0, false, parts, "ball leaves at 50 for every character; his arm peaks there"));
    t.pitch.insert(2, one(9, 5, 43.0));
    let mut parts = wind(14.0, 27.5, 8.0);
    parts.push(faded(9, 6, 1.0, &[(27.5, 0.0), (30.0, 2.5), (52.0, 20.0), (64.0, 20.0)]));
    t.pitch.insert(3, fill(64.0, false, parts, "ball leaves at 30 for every character"));
    t.pitch.insert(4, one(9, 5, 44.0));
    t.pitch.insert(5, one(9, 7, 58.0));
    t.pitch.insert(6, one(9, 8, 61.0));
    let parts = vec![
        own(9, 0, &[(0.0, 0.0), (8.0, 8.0)]),
        faded(6, 4, 6.0, &[(4.0, 0.0), (30.0, 26.0)]),
        faded(6, 4, 1.0, &[(30.0, 0.0), (56.0, 26.0)]),
        faded(9, 0, 8.0, &[(52.0, 30.0), (62.0, 40.0)]),
    ];
    t.pitch.insert(7, fill(62.0, false, parts, "GAP: no tired clip; his slumped pose, twice"));
    t.pitch.get_mut(&8).unwrap().as_mut().unwrap().length = Some(88.0);
    t.pitch.insert(9, one(9, 9, 82.0));
    t.catch.insert(1, timed(6, 2, 24.0, "pitcher settles into fielding stance", &[]));
    t.show.get_mut(&4).unwrap().as_mut().unwrap().length = Some(67.0);
    t.show.insert(5, base(17, 5, 57.0, false, "GAP: long trophy pose; base motion on his body, prop track copied"));
    t.show.insert(7, one(11, 4, 57.0));
    t.show.insert(10, one(11, 6, 55.0));
    // in the air from 19 to 37.5, then a close view from above
    let map = percent(105.0, &[(0.0, 0.0), (5.0, 4.5), (15.0, 8.5), (19.0, 11.0), (38.0, 29.5), (100.0, 91.5)]);
    t.run.insert(15, air(100.0, &map, (3, 15, 18.5, 38.0, 1.0)));
    t
}
fn baby_daisy(job: &Job) -> Res<Table> {
    let mut t = retimed(job, Own { swing: 3.0, swipe: 3.0, throw: 3.6, long: 8.6, lob: 3.6, charge: 1.4, quick: 4.1, down: 24.0, walls: false })?;
    // half the height: with her crown she is taller and left the picture at full height
    let map = percent(80.0, &[(0.0, 13.0), (19.0, 34.0), (30.5, 42.5), (38.0, 51.5), (100.0, 100.0)]);
    t.run.insert(15, air(100.0, &map, (3, 15, 18.5, 38.0, 0.5)));
    Ok(t)
}
fn baby_peach(job: &Job) -> Res<Table> {
    let mut t = retimed(job, Own { swing: 3.0, swipe: 3.0, throw: 4.6, long: 8.4, lob: 1.9, charge: 4.4, quick: 5.9, down: 15.0, walls: false })?;
    let l = t.run[&15].as_ref().unwrap().length.unwrap();
    t.run.insert(15, air(l, &[], (3, 15, 48.0, 68.0, 1.0)));
    Ok(t)
}
fn blooper(job: &Job) -> Res<Table> {
    let mut t = retimed(job, Own { swing: 3.1, swipe: 3.0, throw: 3.6, long: 6.6, lob: 1.6, charge: 7.6, quick: 4.6, down: 9.0, walls: false })?;
    // Boo sinks at 6, stays low to 33, rises to 48 and drifts. His own clip opens with a high double jump; that part is left out
    let parts = vec![own(8, 12, &[(0.0, 0.0), (7.0, 10.0)]), faded(8, 12, 4.0, &[(4.0, 35.0), (8.0, 37.0), (33.0, 50.0), (46.0, 56.0), (60.0, 72.0)])];
    t.run.insert(15, fill(60.0, false, parts, "own celebration without its high jump"));
    t.run.insert(13, fill(60.0, false, vec![Part { rise: Rise::Part(0.45), ..own(8, 10, &[]) }], "hops lowered: he left the top of the picture after a replay"));
    Ok(t)
}
fn wiggler(job: &Job) -> Res<Table> {
    let mut t = retimed(job, Own { swing: 3.1, swipe: 3.2, throw: 3.6, long: 7.9, lob: 5.4, charge: 7.4, quick: 2.6, down: 14.0, walls: false })?;
    // 0.8 of the height, because his body reaches 3 units above his hips and the base's only 1.3
    t.run.insert(15, air(90.0, &[(0.0, 14.0), (20.0, 35.0), (37.0, 50.0), (53.0, 65.0), (90.0, 102.0)], (3, 15, 18.0, 56.0, 0.8)));
    t.run.insert(13, fill(60.0, false, vec![Part { rise: Rise::Part(0.3), ..own(8, 10, &[]) }], "jump lowered: the camera after a replay is set for one who stays on the ground"));
    t.bat.get_mut(&6).unwrap().as_mut().unwrap().parts[0].rise = Rise::Part(0.35);
    t.show.get_mut(&4).unwrap().as_mut().unwrap().parts[0].rise = Rise::Part(0.35);
    Ok(t)
}
fn king_k_rool(job: &Job) -> Res<Table> {
    let mut t = retimed(job, Own { swing: 2.9, swipe: 3.1, throw: 4.9, long: 8.6, lob: 1.9, charge: 12.4, quick: 3.6, down: 11.0, walls: false })?;
    // Bowser comes in, stamps, jumps at 57 to 69, then stands. So he walks in with his own walk, then plays his clip
    let last = Part { air: Some((3, 15, 57.0, 70.0, 0.7)), ..faded(8, 12, 5.0, &[(46.0, 3.0), (57.0, 11.0), (69.0, 21.0), (161.0, 84.0)]) };
    let parts = vec![own(8, 1, &[(0.0, 0.0), (28.0, 28.0)]), faded(8, 1, 0.5, &[(28.0, 0.0), (50.0, 22.0)]), last];
    t.run.insert(15, fill(161.0, false, parts, "own walk, then his celebration"));
    Ok(t)
}
fn tiny_kong(job: &Job) -> Res<Table> {
    let mut t = retimed(job, Own { swing: 3.25, swipe: 3.1, throw: 4.6, long: 10.4, lob: 1.6, charge: 13.6, quick: 4.6, down: 10.0, walls: true })?;
    t.field.insert(41, one(6, 40, 20.0)); // the base cannot climb and has only a still pose here
    Ok(t)
}
/// Both bodies of the Miis have clips of their own for batting and throwing, so the moments are measured.
fn mii(job: &Job) -> Res<Table> {
    let rig = Rig::sluggers(&*job.own(0)?);
    let hand = rig.ix(25);
    let clips = [(6, 21), (6, 22), (6, 23), (9, 3), (9, 6)].map(|(f, c)| job.clips(f).map(|l| peak(&rig, hand, &l[c])));
    let [throw, long, lob, charge, quick] = clips;
    let mut t = retimed(job, Own { swing: 3.0, swipe: 3.0, throw: throw?, long: long?, lob: lob?, charge: charge?, quick: quick?, down: 12.0, walls: false })?;
    // every other character has two clips more here: a jump for the captain, and standing after it. These are what he does after a good play
    t.show.insert(1, one(8, 10, 60.0));
    t.show.insert(2, round_(8, 11));
    // file 12 is another one here, too: 22 clips, half of them lying, made for other places than the menus
    let (f, c) = idle(job);
    for k in [0, 6, 9] {
        t.show.insert(k, round_(f, c));
    }
    t.field.insert(34, fill(None, true, vec![own(6, 6, &[])], "no run with the arms out in front; the normal run"));
    let wait = vec![own(9, 4, &[(0.0, 0.0), (35.0, 35.0)]), faded(9, 4, 1.0, &[(35.0, 0.0), (70.0, 35.0)])];
    t.pitch.insert(8, fill(70.0, false, wait, "no stretch; his waiting clip, twice"));
    Ok(t)
}

/// The clip in which he just stands.
pub fn idle(job: &Job) -> (usize, usize) {
    if job.c["clips"]["table"] == "mii" { (8, 9) } else { (12, 0) }
}

/// The finished table of a character: per animation file, what fills each clip.
pub fn table(job: &Job) -> Res<BTreeMap<usize, Bank>> {
    let mut t = match job.c["clips"]["table"].as_str().unwrap() {
        "funky" => funky_kong(),
        "kritter" => kritter(),
        "baby_dk" => baby_dk(),
        "baby_daisy" => baby_daisy(job)?,
        "baby_peach" => baby_peach(job)?,
        "blooper" => blooper(job)?,
        "wiggler" => wiggler(job)?,
        "king_k_rool" => king_k_rool(job)?,
        "tiny_kong" => tiny_kong(job)?,
        "mii" => mii(job)?,
        n => return fault(format!("no table {n}")),
    };
    let e = stretch(job, &t.pitch[&8])?;
    t.pitch.insert(8, e);
    for k in [1, 3] {
        let e = afterwards(job, &t.pitch[&k])?;
        t.pitch.insert(k, e);
    }
    Ok(BTreeMap::from([(2, t.bat), (3, t.run), (4, t.field), (5, t.pitch), (6, t.catch), (16, t.show.clone()), (17, t.show)]))
}
