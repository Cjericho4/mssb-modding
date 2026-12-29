//! For tests: every clip of the new characters beside its original in Super Sluggers: how far the feet slide while they are on the ground,
//! how far the hips are off, how much faster or slower it plays, and what is borrowed. review KEYS ISO FOLDER
use sluggers::clips::{self, Game, Pose};
use sluggers::num::*;
use sluggers::rig::{Rig, poses};
use sluggers::table::{Source, table};
use sluggers::{baseball, gpc, job::Job, make, sluggers as wii};
fn interp_(d: f64, m: &[(f64, f64)]) -> f64 {
    if d <= m[0].0 {
        return m[0].1;
    }
    for w in m.windows(2) {
        if d <= w[1].0 {
            let s = w[1].0 - w[0].0;
            return if s > 0.0 { w[0].1 + (w[1].1 - w[0].1) * (d - w[0].0) / s } else { w[1].1 };
        }
    }
    m[m.len() - 1].1
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (b, s) = (baseball::Disc::open(a[2].as_ref()).unwrap(), wii::Disc::open(a[3].as_ref()).unwrap());
    println!("key;file;clip;length;kind;slip;slip_original;hip_off;speed_min;speed_max;note");
    for key in make::pick(&a[1]).unwrap() {
        let job = Job::new(key, &b, &s);
        if job.c["route"] != "full" {
            continue;
        }
        let p = make::character(key, &b, &s).unwrap();
        let near = gpc::read_body(&p["near.gpc"]).unwrap();
        let (new, old) = (Rig::stock(&near.layout), Rig::sluggers(&job.own(0).unwrap()));
        let leg = new.rest[new.ix(4)].t[1];
        type Step = (V3, [V3; 2]);
        let feet = |r: &Rig, w: &[Place], k: f64| -> Step {
            let f = [30u16, 34].map(|j| {
                let (f, t) = (r.ix(j), r.ix(j + 1));
                let y = ((w[f].t[1] - r.rest[f].t[1]).min(w[t].t[1] - r.rest[t].t[1])) * k;
                [w[f].t[0] * k, y, w[f].t[2] * k]
            });
            (w[r.ix(4)].t.map(|x| x * k), f)
        };
        let slip = |v: &[Step]| -> f64 {
            v.windows(2)
                .map(|w| {
                    (0..2)
                        .map(|k| {
                            let (p, q) = (w[0].1[k], w[1].1[k]);
                            if p[1] < 0.05 * leg && q[1] < 0.05 * leg { (p[0] - q[0]).hypot(p[2] - q[2]) } else { 0.0 }
                        })
                        .fold(9e9, f64::min)
                })
                .sum()
        };
        for (file, bank) in table(&job).unwrap() {
            if file == 16 {
                continue;
            }
            let done = clips::read(&p[&format!("t{file:02}.anm")], Game::Baseball).unwrap();
            for (i, e) in &bank {
                let Some(e) = e else {
                    println!("{key};{file};{i};;still;;;;;;");
                    continue;
                };
                let l = done[*i].length();
                let times: Vec<f64> = (0..=(l * 2.0) as usize).map(|k| k as f64 / 2.0).collect();
                let now: Vec<Step> = times.iter().map(|t| feet(&new, &new.pose(&poses(done[*i].at(*t))), 1.0)).collect();
                let mut kind = "own";
                let (mut was, mut lo, mut hi): (Vec<Step>, f64, f64) = (vec![], 9e9, 0.0);
                let len = |s: &Source| match s {
                    Source::Own(f, c) => job.clips(*f).unwrap()[*c].length(),
                    _ => l,
                };
                let maps: Vec<Vec<(f64, f64)>> = e
                    .parts
                    .iter()
                    .map(|p| if p.map.is_empty() { vec![(0.0, 0.0), (e.length.filter(|l| *l != 0.0).unwrap_or(len(&p.src)), len(&p.src))] } else { p.map.clone() })
                    .collect();
                for (p, m) in e.parts.iter().zip(&maps) {
                    match p.src {
                        Source::Base(..) => kind = "BORROWED",
                        Source::Mix(..) => kind = "mixture",
                        _ => {}
                    }
                    for w in m.windows(2) {
                        let (d, s) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
                        if d > 1.5 && s > 0.0 {
                            lo = lo.min(s / d);
                            hi = hi.max(s / d);
                        }
                    }
                }
                if kind == "own" {
                    let mut shift = [0.0; 3];
                    let mut last = 0;
                    for t in &times {
                        let k = (0..maps.len()).rev().find(|k| *k == 0 || maps[*k][0].0 <= *t).unwrap();
                        let Source::Own(f, c) = e.parts[k].src else { unreachable!() };
                        let at = |k: usize, t: f64, f: usize, c: usize| {
                            feet(&old, &old.pose(&job.clips(f).unwrap()[c].at(interp_(t, &maps[k])).into_iter().map(|(j, v)| (j, Pose { scale: None, ..v })).collect()), job.size)
                        };
                        let mut x = at(k, *t, f, c);
                        if k != last {
                            let y: Step = *was.last().unwrap();
                            shift = sub(y.0, x.0);
                            shift[1] = 0.0;
                            last = k;
                        }
                        x.0 = add(x.0, shift);
                        x.1 = x.1.map(|v| add(v, shift));
                        was.push(x);
                    }
                }
                let off = if was.is_empty() {
                    0.0
                } else {
                    now.iter()
                        .zip(&was)
                        .map(|(n, w)| {
                            let d = sub(sub(n.0, w.0), sub(now[0].0, was[0].0));
                            d[0].hypot(d[2])
                        })
                        .fold(0.0, f64::max)
                };
                let note: String = e.note.chars().take(70).collect();
                println!("{key};{file};{i};{l:.0};{kind};{:.2};{:.2};{off:.2};{:.2};{hi:.2};{note}", slip(&now), slip(&was), if lo > 1e9 - 1.0 { 0.0 } else { lo });
            }
        }
    }
}
