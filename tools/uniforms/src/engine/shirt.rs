//! The normal uniform: the pattern on shirt, sleeves and legs, and team colors on cap, shoes and trim.
//! Hand-written colors in `spec.rs` say what is cloth; folds and shadows of the original picture stay.
use super::body::*;
use super::cover::{Cover, MOST};
use super::flat::{Ink, Plain};
use super::img::*;
use super::plan::{Layer, Sheet};
use super::read::{Model, Tex};
use super::spec::Row;

/// How much larger than the original a painted picture is.
pub fn enlarge(t: &Tex) -> usize {
    match t.w.max(t.h) {
        256.. => 4,
        64.. => 8,
        _ => 16,
    }
}
/// The original picture, enlarged. Transparency stays hard.
pub fn stock(t: &Tex, k: usize, soft: bool) -> Vec<u8> {
    let (w, h) = (t.w * k, t.h * k);
    let mut out = resize::<4>(&t.rgba, t.w, t.h, w, h, Filter::Bicubic);
    if t.rgba.iter().skip(3).step_by(4).all(|&a| a == 255) {
        return out;
    }
    let smooth = if soft {
        let a: Vec<u8> = t.rgba.iter().skip(3).step_by(4).copied().collect();
        resize::<1>(&a, t.w, t.h, w, h, Filter::Bilinear)
    } else {
        vec![]
    };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            out[i * 4 + 3] = if soft {
                if smooth[i] > 127 { 255 } else { 0 }
            } else {
                t.rgba[(y / k * t.w + x / k) * 4 + 3]
            };
        }
    }
    out
}

/// Near and far model of one character, measured once.
pub struct Actor {
    pub near: Model,
    pub far: Model,
    pub body: Body,
    pub height: f64,
}
impl Actor {
    pub fn model(&self, far: bool) -> &Model {
        if far { &self.far } else { &self.near }
    }
    /// The far model uses the very same picture for this one.
    pub fn shared(&self, i: usize) -> bool {
        match (self.near.pic(i), self.far.pic(i)) {
            (Some(a), Some(b)) => a.rgba == b.rgba && a.w == b.w,
            _ => false,
        }
    }
}

/// What a spot takes so far. Later paint replaces earlier paint where it is stronger.
#[derive(Clone, Copy)]
struct Coat {
    show: f32,
    ink: Ink,
    shade: f32,
    mark: Option<[u16; 2]>,
}

/// Every picture of the character that takes the uniform.
pub fn sheets(a: &Actor, row: &Row) -> Vec<Sheet> {
    let b = &a.body;
    let th = (b.neck - b.hip) as f32;
    let mut allow = [false; 10];
    let mut on = |yes: bool, parts: &[u8]| {
        if yes {
            parts.iter().for_each(|&p| allow[p as usize] = true);
        }
    };
    on(row.zone("torso"), &[TORSO]);
    on(row.zone("arm"), &[ARML, ARMR]);
    on(row.zone("leg"), &[LEGL, LEGR]);
    on(row.foot, &[FOOT]);
    on(row.zone("arm") && row.grade == "B", &[HANDL, HANDR]);
    on(row.robe, &[LEGL, LEGR, FOOT, TAIL]);
    on(row.flat, &[HEAD, TAIL, HANDL, HANDR]);
    let marked = row.carries && !row.nologo && row.front != "shared";
    let distant = row.distant();
    let mut cap_range: Option<(f64, f64, f64)> = None;
    let mut out = Vec::new();
    // in the order of the reference: picture number, near before far
    let mut keys: Vec<(usize, bool)> = a.near.pics.iter().map(|t| (t.index, false)).collect();
    keys.extend(
        a.far
            .pics
            .iter()
            .filter(|t| {
                !(a.shared(t.index) && a.near.pic(t.index).is_some_and(|n| n.wrap == t.wrap))
            })
            .map(|t| (t.index, true)),
    );
    keys.sort();
    for (i, far) in keys {
        let s = if far { &distant } else { row };
        let m = a.model(far);
        let Some(t) = m.pic(i) else { continue };
        let k = enlarge(t);
        let (w, h) = (t.w * k, t.h * k);
        let both = !far && a.shared(i) && a.far.pic(i).is_some_and(|f| f.wrap == t.wrap);
        let used = |m: &Model| m.tex.contains(&Some(i));
        if !(used(m) || both && used(&a.far)) {
            continue;
        }
        let cloth_here = s.cloth.as_ref().is_none_or(|c| !c.is_empty())
            && (s.torsotex.as_ref().is_none_or(|v| v.contains(&i)) || s.pants.contains(&i));
        let cap_here = !s.cap.is_empty() && s.captex.as_ref().is_none_or(|v| v.contains(&i));
        // skip pictures that cannot take anything, before the slow part
        let parts = |m: &Model| -> [bool; 10] {
            let r = regions(m);
            let mut p = [false; 10];
            m.tri
                .iter()
                .zip(&m.tex)
                .filter(|(_, t)| **t == Some(i))
                .for_each(|(t, _)| t.iter().for_each(|&v| p[r[v].0 as usize] = true));
            p
        };
        let mut has = parts(m);
        if both {
            has.iter_mut().zip(parts(&a.far)).for_each(|(a, b)| *a |= b);
        }
        let any = |ok: &dyn Fn(usize) -> bool| (0..10).any(|p| has[p] && ok(p));
        let work = cloth_here && any(&|p| allow[p])
            || cap_here && has[HEAD as usize]
            || !s.shoe.is_empty() && any(&|p| (LEGL as usize..=FOOT as usize).contains(&p))
            || s.trim.contains(&i)
            || s.capfill.contains(&i)
            || !s.tie.is_empty() && has[TORSO as usize];
        if !work {
            continue;
        }
        let mut c = Cover::new(w, h);
        c.add(m, t, a.height, if far { 0.5 } else { 1. }, |_| true);
        if both && let Some(t) = a.far.pic(i) {
            c.add(&a.far, t, a.height, 0.5, |_| true);
        }
        let rgb = stock(t, k, false);
        let px = |j: usize| -> Rgb {
            [
                rgb[j * 4] as f32,
                rgb[j * 4 + 1] as f32,
                rgb[j * 4 + 2] as f32,
            ]
        };
        let lum: Vec<f32> = (0..w * h).map(|j| luma(px(j))).collect();
        let total: Vec<f32> = c.a.iter().map(|a| a.iter().sum()).collect();
        let share = |j: usize, ok: &dyn Fn(u8) -> bool| -> f32 {
            (0..MOST)
                .filter(|&q| ok(c.r[j][q]))
                .map(|q| c.a[j][q])
                .sum::<f32>()
                / total[j].max(1e-12)
        };
        let taken = |j: usize| {
            let (x, y) = (j % w / k, j / w / k);
            s.leave
                .iter()
                .any(|b| b[0] == i && (b[1]..b[3]).contains(&x) && (b[2]..b[4]).contains(&y))
        };
        // spots that may take paint
        let open: Vec<bool> = (0..w * h).map(|j| total[j] > 0. && !taken(j)).collect();
        let mut coat: Vec<Option<Coat>> = vec![None; w * h];
        if cloth_here {
            let ok: Vec<bool> = (0..w * h)
                .map(|j| open[j] && share(j, &|r| allow[r as usize]) >= s.share.unwrap_or(0.6))
                .collect();
            if ok.contains(&true) {
                cloth(
                    b, s, i, &c, &rgb, &lum, &total, &ok, &allow, k, marked, th, &mut coat,
                );
            }
        }
        // later paint wins where it is stronger
        let add = |coat: &mut Vec<Option<Coat>>,
                   mask: &[f32],
                   ink: &dyn Fn(usize) -> Ink,
                   level: Option<f32>| {
            let strong: Vec<f64> = (0..w * h)
                .filter(|&j| mask[j] > 0.5)
                .map(|j| lum[j] as f64)
                .collect();
            let level = if strong.is_empty() {
                100.
            } else {
                level
                    .filter(|v| *v > 0.)
                    .unwrap_or_else(|| percentile(strong, 50.) as f32)
            };
            for j in 0..w * h {
                if mask[j] > coat[j].map_or(0., |c| c.show) {
                    coat[j] = Some(Coat {
                        show: mask[j],
                        ink: ink(j),
                        shade: (lum[j] / level.max(8.)).clamp(0.4, 1.2),
                        mark: None,
                    });
                }
            }
        };
        let between = |dk: f32, dc: f32| ease((dk - dc) / (dk + dc).max(1e-4) * 2.2 + 0.5);
        if s.trim.contains(&i) {
            // the whole picture, also where this character does not use it: another one may
            let mask: Vec<f32> = (0..w * h)
                .map(|j| (total[j] <= 0. || share(j, &|r| r != HEAD) > 0.5) as u8 as f32)
                .collect();
            let level = percentile(lum.iter().map(|v| *v as f64).collect(), 50.) as f32;
            add(&mut coat, &mask, &|_| Ink::plain(Plain::Trim), Some(level));
        }
        if !s.tie.is_empty() {
            let (tie, near) = (
                Known::new(&s.tie, 0.45),
                Known::new(s.cloth.as_deref().unwrap_or_default(), 0.45),
            );
            for j in 0..w * h {
                if !open[j] || share(j, &|r| r == TORSO) <= 0.6 {
                    continue;
                }
                let d = tie.nearest(px(j)).0;
                if s.tieclose && near.nearest(px(j)).0 < d {
                    continue;
                }
                let show = ease((0.22 - d) / 0.1);
                if show > 0.02 {
                    coat[j] = Some(Coat {
                        show,
                        ink: Ink::plain(Plain::Trim),
                        shade: (lum[j] / 75.).clamp(0.5, 1.2),
                        mark: None,
                    });
                }
            }
        }
        if !s.shoe.is_empty() {
            let other = [
                [232, 196, 0],
                [214, 207, 99],
                [230, 175, 125],
                [245, 245, 245],
            ];
            let (shoe, keep) = (
                Known::new(&s.shoe, 0.45),
                Known::new(
                    if s.shoekeep.is_empty() {
                        &other
                    } else {
                        &s.shoekeep
                    },
                    0.45,
                ),
            );
            let mask: Vec<f32> = (0..w * h)
                .map(|j| {
                    if open[j] && share(j, &|r| (LEGL..=FOOT).contains(&r)) > 0.6 {
                        between(keep.nearest(px(j)).0, shoe.nearest(px(j)).0)
                    } else {
                        0.
                    }
                })
                .collect();
            add(
                &mut coat,
                &mask,
                &|_| Ink::plain(Plain::Trim),
                Some(luma(s.shoe[0].map(f32::from))),
            );
        }
        if cap_here {
            let (cap, keep) = (Known::new(&s.cap, 0.45), Known::new(&s.capkeep, 0.45));
            let mask: Vec<f32> = (0..w * h)
                .map(|j| {
                    if open[j] && share(j, &|r| r == HEAD) > 0.6 {
                        between(keep.nearest(px(j)).0, cap.nearest(px(j)).0)
                    } else {
                        0.
                    }
                })
                .collect();
            let head = |j: usize| -> [f32; 3] {
                let v = |q: usize| if c.r[j][q] == HEAD { c.a[j][q] } else { 0. };
                c.p[j][(1..MOST).fold(0, |b, q| if v(q) > v(b) { q } else { b })]
            };
            let ys: Vec<f64> = (0..w * h)
                .filter(|&j| mask[j] > 0.5)
                .map(|j| head(j)[1] as f64)
                .collect();
            if !ys.is_empty() {
                let (lo, hi, mz) = *cap_range.get_or_insert_with(|| {
                    let r = regions(&a.near);
                    let z: Vec<f64> = (0..r.len())
                        .filter(|&v| r[v].0 == HEAD)
                        .map(|v| a.near.pos[v][2])
                        .collect();
                    (
                        percentile(ys.clone(), 3.),
                        percentile(ys, 99.),
                        z.iter().sum::<f64>() / z.len().max(1) as f64,
                    )
                });
                let ink = |j: usize| {
                    let p = head(j);
                    let apart: f32 = (0..MOST)
                        .filter(|&q| away(c.p[j][q], p, b.cx as f32) > 0.08 * b.height as f32)
                        .map(|q| c.a[j][q])
                        .sum();
                    if s.flatcap || apart / total[j].max(1e-12) > 0.3 {
                        return Ink::plain(Plain::Cap);
                    }
                    let turn = (p[0] - b.cx as f32).atan2(p[2] - mz as f32) / std::f32::consts::PI;
                    Ink::cap(
                        turn,
                        ((p[1] as f64 - lo) / (hi - lo).max(1e-3)).clamp(0., 1.) as f32,
                    )
                };
                add(
                    &mut coat,
                    &mask,
                    &ink,
                    Some(levels(&s.cap).into_iter().fold(0., f32::max)),
                );
            }
        }
        if s.capfill.contains(&i) {
            for (j, c) in coat.iter_mut().enumerate() {
                *c = Some(Coat {
                    show: (total[j] > 0.) as u8 as f32,
                    ink: Ink::plain(Plain::Cap),
                    shade: 1.,
                    mark: None,
                });
            }
        }
        let show = |j: usize| coat[j].map_or(0., |c| c.show);
        if !(0..w * h).any(|j| show(j) > 0.02) {
            continue;
        }
        let mut l = Layer::default();
        for (j, c) in coat.iter().enumerate() {
            if let Some(c) = c {
                l.push(j, c.ink, c.shade, c.show, c.mark);
            }
        }
        let mut bleed = Vec::new();
        if !s.trim.contains(&i) && total.iter().any(|v| *v <= 0.) {
            for (j, (d, from)) in nearest(|j| total[j] > 0., w, h).into_iter().enumerate() {
                if total[j] <= 0. && !taken(j) && d <= 2.5 * k as f32 && show(from as usize) > 0.02
                {
                    bleed.push([j as u32, from]);
                }
            }
        }
        out.push(Sheet {
            texture: i,
            far,
            w,
            h,
            layers: vec![l],
            bleed,
        });
    }
    out
}
/// Darker colors of the same hue are shadow: they share the level of the brightest one.
fn levels(cols: &[[u8; 3]]) -> Vec<f32> {
    let unit = |c: &[u8; 3]| {
        let v = c.map(f64::from);
        let l = v.iter().map(|x| x * x).sum::<f64>().sqrt().max(1.);
        v.map(|x| x / l)
    };
    cols.iter()
        .map(|a| {
            let u = unit(a);
            cols.iter()
                .filter(|b| unit(b).iter().zip(u).map(|(x, y)| x * y).sum::<f64>() > 0.965)
                .map(|b| luma(b.map(f32::from)))
                .fold(0., f32::max)
        })
        .collect()
}
/// How far apart two places are when left and right count as the same.
fn away(a: [f32; 3], b: [f32; 3], cx: f32) -> f32 {
    ((a[0] - cx).abs() - (b[0] - cx).abs())
        .abs()
        .max((a[1] - b[1]).abs())
        .max((a[2] - b[2]).abs())
}

#[allow(clippy::too_many_arguments)]
fn cloth(
    b: &Body,
    s: &Row,
    i: usize,
    c: &Cover,
    rgb: &[u8],
    lum: &[f32],
    total: &[f32],
    ok: &[bool],
    allow: &[bool; 10],
    k: usize,
    marked: bool,
    th: f32,
    coat: &mut [Option<Coat>],
) {
    let (w, h, n) = (c.w, c.h, c.w * c.h);
    let cx = b.cx as f32;
    let mz = b.mean_z() as f32;
    // one place for each spot: shirt before sleeves, front before back, the player's left before right
    let pick: Vec<u8> = (0..n)
        .map(|j| {
            let good = |q: usize| allow[c.r[j][q] as usize] && c.a[j][q] > 0.;
            let top = (0..MOST)
                .filter(|&q| good(q))
                .map(|q| c.a[j][q])
                .fold(0f32, f32::max);
            let score = |q: usize| {
                if !good(q) || c.a[j][q] <= 0.2 * top {
                    return 0.;
                }
                let p = c.p[j][q];
                1. + 8. * (c.r[j][q] == TORSO) as u8 as f32
                    + 3. * (p[2] >= mz) as u8 as f32
                    + 2. * (p[0] >= cx - 1e-4) as u8 as f32
                    + c.a[j][q] / top.max(1e-12)
            };
            (1..MOST)
                .fold((0, score(0)), |b, q| {
                    if score(q) > b.1 { (q, score(q)) } else { b }
                })
                .0 as u8
        })
        .collect();
    let place = |j: usize| (c.p[j][pick[j] as usize], c.r[j][pick[j] as usize]);
    // spots that are used again somewhere else take plain cloth
    let limit = s.rep.unwrap_or(0.3);
    let plain: Vec<bool> = if limit < 0. {
        vec![true; n]
    } else {
        let far: Vec<f32> = (0..n)
            .map(|j| {
                if total[j] <= 0. {
                    return 0.;
                }
                let p = place(j).0;
                (0..MOST)
                    .filter(|&q| away(c.p[j][q], p, cx) > 0.05 * b.height as f32)
                    .map(|q| c.a[j][q])
                    .sum::<f32>()
                    / total[j]
            })
            .collect();
        let cov: Vec<f32> = total.iter().map(|t| (*t > 0.) as u8 as f32).collect();
        let sigma = 1.5 * k as f32;
        let (x, y) = (blur(&far, w, h, sigma), blur(&cov, w, h, sigma));
        x.iter()
            .zip(&y)
            .map(|(x, y)| x / y.max(1e-3) > limit)
            .collect()
    };
    let around = s.cloth.is_none().then(|| {
        let on: Vec<f32> = ok.iter().map(|o| *o as u8 as f32).collect();
        let lit: Vec<f32> = (0..n).map(|j| if ok[j] { lum[j] } else { 0. }).collect();
        let sigma = 6. * k as f32;
        let (x, y) = (blur(&lit, w, h, sigma), blur(&on, w, h, sigma));
        x.iter()
            .zip(&y)
            .map(|(x, y)| x / y.max(1e-3))
            .collect::<Vec<f32>>()
    });
    let keep = Known::new(&s.keep, 0.45);
    let cols = s.cloth.clone().unwrap_or_default();
    let (known, level) = (Known::new(&cols, 0.45), levels(&cols));
    let pants = s.pants.contains(&i);
    let half = (0.56 * b.width as f32 / 2.).min(0.36 * th);
    for j in 0..n {
        if !ok[j] {
            continue;
        }
        let px = [
            rgb[j * 4] as f32,
            rgb[j * 4 + 1] as f32,
            rgb[j * 4 + 2] as f32,
        ];
        let (p, r) = place(j);
        let [height, turn, ..] = b.torso(p);
        let arm = matches!(r, ARML | ARMR | HANDL | HANDR);
        let shirt = if s.robe {
            !arm
        } else {
            matches!(r, TORSO | HEAD | TAIL)
        };
        let mut ink = if s.flat {
            Ink::plain(Plain::Tint)
        } else if pants {
            Ink::plain(Plain::Leg)
        } else if shirt {
            if plain[j] || s.robe && height < -0.15 {
                Ink::plain(Plain::Body)
            } else {
                Ink::torso(height, turn)
            }
        } else if arm {
            if plain[j] || s.flatarm {
                Ink::plain(Plain::Sleeve)
            } else {
                Ink::sleeve(b.arm(p))
            }
        } else if plain[j] || s.flatleg {
            Ink::plain(Plain::Leg)
        } else {
            Ink::leg(b.legs(p))
        };
        let mut mark = None;
        if marked && !pants {
            let (mut sum, mut best) = (0., (0f32, [0f32; 2]));
            for q in 0..MOST {
                if c.r[j][q] != TORSO || c.a[j][q] <= 0. {
                    continue;
                }
                let [hh, tt, x, z] = b.torso(c.p[j][q]);
                let y = (hh - 0.60) * th;
                if x.abs() < half && y.abs() < half && z > 0. && tt.abs() < 0.42 {
                    sum += c.a[j][q];
                    if c.a[j][q] > best.0 {
                        best = (c.a[j][q], [x, y]);
                    }
                }
            }
            if sum > 0.5 * total[j] {
                let at = |v: f32| ((v * 512. - 0.5).clamp(0., 510.999) * 64.) as u16;
                mark = Some([
                    at((best.1[0] / half + 1.) / 2.),
                    at((1. - best.1[1] / half) / 2.),
                ]);
            }
        }
        let (mut show, ratio) = if let Some(a) = &around {
            let show = if s.keep.is_empty() {
                1.
            } else {
                ease((keep.nearest(px).0 - 0.13) / 0.12)
            };
            (show, (lum[j] / a[j].max(8.)).clamp(0.6, 1.25))
        } else if s.pantsall && pants {
            (1., (lum[j] / 238.).clamp(0.35, 1.05))
        } else {
            let (dc, q) = known.nearest(px);
            let dk = if s.keep.is_empty() {
                9.
            } else {
                keep.nearest(px).0
            };
            (
                ease((dk - dc) / (dk + dc).max(1e-4) * 2.2 + 0.5),
                (lum[j] / level[q].max(8.)).clamp(0.35, 1.12),
            )
        };
        if let Some([lo, hi]) = s.vest
            && shirt
        {
            show *= ease((height - lo) / 0.02 + 0.5) * ease((hi - height) / 0.02 + 0.5);
            if height < lo + 0.05 || height > hi - 0.05 {
                (ink, mark) = (Ink::plain(Plain::Trim), None);
            }
        }
        coat[j] = Some(Coat {
            show,
            ink,
            // trousers are shared by all Toads, so they do not follow one Toad's own shade
            shade: if s.pantsall && pants {
                ratio
            } else {
                ratio.powf(s.shade.unwrap_or(1.))
            },
            mark,
        });
    }
}
