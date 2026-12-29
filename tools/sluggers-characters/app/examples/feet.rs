//! For tests: where the feet are in the pitching clips, for the new characters and the ones they are based on. feet KEYS ISO FOLDER [CLIPS]
use sluggers::clips::{self, Game};
use sluggers::rig::{Rig, poses};
use sluggers::{baseball, gpc, make, sluggers as wii};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (b, s) = (baseball::Disc::open(a[2].as_ref()).unwrap(), wii::Disc::open(a[3].as_ref()).unwrap());
    let want: Vec<usize> = a.get(4).map_or(vec![0, 1, 2, 3, 4], |c| c.split(',').map(|x| x.parse().unwrap()).collect());
    let file: usize = a.get(5).map_or(5, |x| x.parse().unwrap());
    let step: f64 = a.get(6).map_or(4.0, |x| x.parse().unwrap());
    for key in make::pick(&a[1]).unwrap() {
        if a.get(7).is_some_and(|x| x == "own") {
            // his own clips in Super Sluggers
            let job = sluggers::job::Job::new(key, &b, &s);
            let rig = Rig::sluggers(&job.own(0).unwrap());
            let rest = |j: u16| rig.rest[rig.ix(j)].t[1];
            let clips = job.clips(file).unwrap();
            for i in &want {
                println!("## {key} OWN scale {:.2} file {file} clip {i} length {}", job.size, clips[*i].length());
                let mut d = 0.0;
                while d <= clips[*i].length() + 0.01 {
                    let w = rig.pose(&clips[*i].at(d).into_iter().map(|(k, v)| (k, sluggers::clips::Pose { scale: None, ..v })).collect());
                    let j = |j: u16| w[rig.ix(j)].t.map(|x| x * job.size);
                    let one = |f: u16| {
                        let (x, y) = (j(f), j(f + 1));
                        format!("[{:6.2} {:5.2} {:6.2} |{:5.2}]", x[0], x[1] - rest(f) * job.size, x[2], y[1] - rest(f + 1) * job.size)
                    };
                    let h = j(4);
                    println!("{d:5.1} hip [{:6.2} {:5.2} {:6.2}] L{} R{}", h[0], h[1], h[2], one(30), one(34));
                    d += step;
                }
            }
            continue;
        }
        let p = make::character(key, &b, &s).unwrap();
        let get = |n: &str| p.iter().find(|x| x.0 == n).map(|x| x.1.clone());
        let base = sluggers::job::recipe(key)["base"].as_u64().unwrap() as usize;
        let size = f32::from_be_bytes(b.dol[b.place(0x800E8300 + 8 * base as u32)..][..4].try_into().unwrap());
        for (who, near, anm) in [
            ("base", Some(b.file(b.entry(base, 0)).unwrap()), Some(b.file(b.entry(base, file)).unwrap())),
            (key, get("near.gpc").or(Some(b.file(b.entry(base, 0)).unwrap())), get(&format!("t{file:02}.anm"))),
        ] {
            let (Some(near), Some(anm)) = (near, anm) else { continue };
            let rig = Rig::stock(&gpc::read_body(&near).unwrap().layout);
            let rest = |j: u16| rig.rest[rig.ix(j)].t[1];
            for (i, c) in clips::read(&anm, Game::Baseball).unwrap().iter().enumerate().filter(|x| want.contains(&x.0)) {
                println!("## {key} {who} size {size:.2} file {file} clip {i} length {}", c.length());
                let mut d = 0.0;
                while d <= c.length() + 0.01 {
                    let w = rig.pose(&poses(c.at(d)));
                    let j = |j: u16| w[rig.ix(j)].t;
                    let one = |f: u16| {
                        let (x, y) = (j(f), j(f + 1));
                        format!("[{:6.2} {:5.2} {:6.2} |{:5.2}]", x[0], x[1] - rest(f), x[2], y[1] - rest(f + 1))
                    };
                    let h = j(4);
                    println!("{d:5.1} hip [{:6.2} {:5.2} {:6.2}] L{} R{}", h[0], h[1], h[2], one(30), one(34));
                    d += step;
                }
            }
        }
    }
}
