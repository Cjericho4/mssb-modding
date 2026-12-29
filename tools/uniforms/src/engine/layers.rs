//! The artist's own layers in a touch-up file, from any program: which ones they are, and put together on a transparent canvas.
use super::{archive, psd};

/// What a file says about one layer. In a list the lowest layer comes first.
#[derive(Debug, Default, Clone)]
pub struct About {
    pub name: String,
    pub show: bool,
    /// Nothing is on it.
    pub empty: bool,
    /// Only paint: no other blend mode, mask, effect, text or adjustment.
    pub plain: bool,
    /// 0 to 1.
    pub opacity: f32,
}
/// The pixels of one layer, RGBA, and where they lie on the canvas.
pub struct Sheet {
    pub x: i64,
    pub y: i64,
    pub w: usize,
    pub px: Vec<u8>,
}
/// Everything visible apart from the two named layers of ours, put together on a transparent canvas. None when that needs more than
/// plain layers, when ours are not there or when the canvas is not `w` x `h`. The caller then uses the finished picture.
pub fn own(bytes: &[u8], w: usize, h: usize, below: &str, above: &str) -> Option<Vec<u8>> {
    let read = if bytes.starts_with(b"8BPS") {
        psd::own_layers
    } else if archive::is(bytes) {
        archive::own_layers
    } else {
        return None;
    };
    read(bytes, w, h, below, above).ok().flatten()
}
/// More layers than this are not put together one by one.
const MOST: usize = 500;
/// Which layers the artist painted. Those above our frame count too: the frame has holes where the pictures are.
pub fn chosen(list: &[About], below: &str, above: &str) -> Option<Vec<usize>> {
    let from = list.iter().position(|l| l.name == below)?;
    let to = list.iter().position(|l| l.name == above)?;
    let seen = |i: &usize| {
        let l = &list[*i];
        *i != from && *i != to && l.show && !l.empty && l.opacity > 0.
    };
    let mine: Vec<usize> = (0..list.len()).filter(seen).collect();
    if mine.len() > MOST {
        return None;
    }
    // something below our design would show through it, and belongs to nobody
    (from < to && mine.iter().all(|&i| i > from && list[i].plain)).then_some(mine)
}

/// Lays sheets on each other, the lowest first.
pub struct Pile {
    w: usize,
    h: usize,
    px: Vec<f32>, // colors times transparency
}
impl Pile {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![0.; w * h * 4],
        }
    }
    pub fn add(&mut self, s: &Sheet, opacity: f32) {
        for (j, p) in s.px.as_chunks::<4>().0.iter().enumerate() {
            let (x, y) = (s.x + (j % s.w) as i64, s.y + (j / s.w) as i64);
            if p[3] == 0 || x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
                continue;
            }
            let a = p[3] as f32 / 255. * opacity;
            let o = &mut self.px[(y as usize * self.w + x as usize) * 4..][..4];
            (0..3).for_each(|c| o[c] = o[c] * (1. - a) + p[c] as f32 * a);
            o[3] = o[3] * (1. - a) + a;
        }
    }
    pub fn done(self) -> Vec<u8> {
        let all = self.px.as_chunks::<4>().0.iter();
        all.flat_map(|p| {
            [p[0], p[1], p[2]]
                .map(|v| (v / p[3].max(1e-3) + 0.5) as u8)
                .into_iter()
                .chain([(p[3] * 255. + 0.5) as u8])
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::art::Image;

    const BELOW: &str = "Team design (locked)";
    const ABOVE: &str = "Frame and maps (locked)";
    const W: usize = 160;
    const H: usize = 120;

    /// Files that were really painted and saved in GIMP 3.2.8 and Krita 5.3.5: a soft red stroke, and a half-transparent blue one below it.
    /// The .png is the same picture, written by the same program.
    const FILES: [(&str, &[&str]); 2] =
        [("gimp", &["psd", "ora"]), ("krita", &["psd", "ora", "kra"])];
    fn file(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/tests/editors/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }
    fn canvas(f: impl Fn(usize, usize) -> [u8; 4]) -> Vec<u8> {
        (0..W * H).flat_map(|i| f(i % W, i / W)).collect()
    }
    fn hole(x: usize, y: usize) -> Option<usize> {
        let at = [10..75, 85..150].iter().position(|r| r.contains(&x));
        at.filter(|_| (20..100).contains(&y))
    }
    /// An invented pattern in the left picture. The right one is empty.
    fn design() -> Vec<u8> {
        canvas(|x, y| match (hole(x, y), (x / 8 + y / 8) % 2) {
            (Some(0), 0) => [40, 150, 90, 255],
            (Some(0), _) => [240, 200, 60, 255],
            _ => [0; 4],
        })
    }
    /// The largest difference between two pictures. Colors count as much as they can be seen.
    fn differ(a: &[u8], b: &[u8]) -> u32 {
        assert_eq!(a.len(), b.len());
        let both = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        both.map(|(p, q)| {
            let c = (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap() as u32;
            (c * p[3].min(q[3]) as u32 / 255).max(p[3].abs_diff(q[3]) as u32)
        })
        .max()
        .unwrap()
    }

    /// `UNIFORM_OUT=folder cargo test write_the_start -- --ignored` writes the file that was opened and painted on in each program.
    #[test]
    #[ignore]
    fn write_the_start() {
        let out = std::path::PathBuf::from(std::env::var("UNIFORM_OUT").expect("set UNIFORM_OUT"));
        let frame = canvas(|x, y| hole(x, y).map_or([38, 43, 54, 255], |_| [0; 4]));
        let (design, empty) = (design(), vec![0; W * H * 4]);
        let layer = |name, rgba, locked| psd::Layer {
            name,
            rgba,
            multiply: false,
            locked,
            color: 7,
        };
        let layers = [
            layer(BELOW, &design, true),
            layer("PAINT HERE", &empty, false),
            layer(ABOVE, &frame, true),
        ];
        let guides = [(true, 60), (false, 40), (false, 120)];
        std::fs::write(out.join("start.psd"), psd::write(W, H, &layers, &guides)).unwrap();
    }
    /// GIMP paints only inside a layer, so an empty one must be as large as the picture, and it opens the file with that one selected.
    #[test]
    fn the_layer_to_paint_on_is_selected_and_has_room() {
        let empty = vec![0; W * H * 4];
        let layer = |locked| psd::Layer {
            name: "x",
            rgba: &empty,
            multiply: false,
            locked,
            color: 0,
        };
        let file = psd::write(W, H, &[layer(true), layer(false)], &[]);
        let find = |what: &[u8]| file.windows(what.len()).any(|w| w == what);
        assert!(find(b"8BIM\x04\0\0\0\0\0\0\x02\0\x01"));
        assert!(find(&[
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, H as u8, 0, 0, 0, W as u8, 0, 4
        ]));
    }
    #[test]
    fn files_of_gimp_and_krita_look_as_they_did_there() {
        for (program, kinds) in FILES {
            let want = Image::read(&file(&format!("{program}.png"))).unwrap();
            assert_eq!((want.w, want.h), (W, H));
            for kind in kinds {
                let i = Image::read(&file(&format!("{program}.{kind}"))).unwrap();
                assert_eq!((i.w, i.h), (W, H));
                assert!(differ(&i.px, &want.px) <= 1, "{program}.{kind}");
            }
        }
    }
    #[test]
    fn paint_from_gimp_and_krita_comes_without_our_picture() {
        for (program, kinds) in FILES {
            let seen = Image::read(&file(&format!("{program}.png"))).unwrap();
            let all: Vec<Vec<u8>> = kinds
                .iter()
                .map(|k| own(&file(&format!("{program}.{k}")), W, H, BELOW, ABOVE).expect(k))
                .collect();
            assert!(all.iter().all(|a| *a == all[0]), "{program}");
            let at =
                |x: usize, y: usize| <[u8; 4]>::try_from(&all[0][(y * W + x) * 4..][..4]).unwrap();
            assert_eq!(at(20, 60)[3], 0, "nobody painted here");
            let (red, blue) = (at(110, 43), at(110, 78));
            assert!(red[0] > red[1] + 100 && red[3] > 200, "{red:?}");
            assert!(
                blue[2] > blue[1] && (90..170).contains(&blue[3]),
                "{blue:?}"
            );
            assert!(
                all[0]
                    .iter()
                    .skip(3)
                    .step_by(4)
                    .any(|a| (1..60).contains(a))
            );
            // laid on our design again, it is what the artist saw
            let mut pile = Pile::new(W, H);
            for px in [design(), all[0].clone()] {
                pile.add(
                    &Sheet {
                        x: 0,
                        y: 0,
                        w: W,
                        px,
                    },
                    1.,
                );
            }
            let mut again = pile.done();
            for (i, p) in again.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                if hole(i % W, i / W).is_none() {
                    p.copy_from_slice(&seen.px[i * 4..][..4]);
                }
            }
            assert!(differ(&again, &seen.px) <= 2, "{program}");
            // another canvas is another file
            assert!(own(&file(&format!("{program}.psd")), H, W, BELOW, ABOVE).is_none());
        }
    }
    #[test]
    fn damaged_files_are_refused_and_nothing_else() {
        for name in [
            "gimp.psd",
            "gimp.ora",
            "krita.psd",
            "krita.ora",
            "krita.kra",
        ] {
            let good = file(name);
            for n in (0..good.len()).step_by(good.len() / 60) {
                let short = &good[..n];
                assert!(Image::read(short).is_err(), "{name} {n}");
                own(short, W, H, BELOW, ABOVE);
                let mut wrong = good.clone();
                wrong[n] ^= 0xFF;
                // some of these are still pictures
                let _ = Image::read(&wrong);
                own(&wrong, W, H, BELOW, ABOVE);
            }
        }
        let say = |name: &str| Image::read(&file(name)).err().unwrap().message;
        assert!(say("gimp.xcf").contains("Export As"));
    }
    #[test]
    fn only_plain_paint_between_our_layers_counts() {
        let layer = |name: &str| About {
            name: name.into(),
            show: true,
            plain: true,
            empty: false,
            opacity: 1.,
        };
        let ours = [
            layer(BELOW),
            layer("PAINT HERE"),
            layer(ABOVE),
            layer("Mine"),
        ];
        let pick = |change: &dyn Fn(&mut Vec<About>)| {
            let mut l = ours.to_vec();
            change(&mut l);
            chosen(&l, BELOW, ABOVE)
        };
        assert_eq!(pick(&|_| ()), Some(vec![1, 3]));
        assert_eq!(pick(&|l| l[1].show = false), Some(vec![3]));
        assert_eq!(pick(&|l| l[3].plain = false), None);
        assert_eq!(
            pick(&|l| (l[3].plain, l[3].empty) = (false, true)),
            Some(vec![1])
        );
        assert_eq!(pick(&|l| l.insert(0, layer("Below"))), None);
        assert_eq!(pick(&|l| l[0].name = "Renamed".into()), None);
    }
}
