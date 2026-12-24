//! A prepared character: for every spot of every painted picture, which ink it takes, how dark the fold is and how much shows.
//! Making a plan is slow and needs the game; using one is a single pass.
use super::flat::{Flat, Ink};

/// One spot of one layer.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub ink: Ink,
    /// Light and shadow: 1 is `SHADE`.
    pub shade: u16,
    pub show: u8,
    /// The chest mark goes over this spot: position in `Layer::marks`.
    pub marked: bool,
}
pub const SHADE: f32 = 16384.;
#[derive(Clone, Default)]
pub struct Layer {
    /// Start and length of each unbroken run of spots.
    pub runs: Vec<[u32; 2]>,
    pub spots: Vec<Spot>,
    /// Points on the mark, 1/64 pixels, for the marked spots in order.
    pub marks: Vec<[u16; 2]>,
}
impl Layer {
    pub fn push(&mut self, at: usize, ink: Ink, shade: f32, show: f32, mark: Option<[u16; 2]>) {
        let show = (show.clamp(0., 1.) * 255. + 0.5) as u8;
        if show == 0 {
            return;
        }
        match self.runs.last_mut() {
            Some([s, n]) if (*s + *n) as usize == at => *n += 1,
            _ => self.runs.push([at as u32, 1]),
        }
        self.spots.push(Spot {
            ink,
            shade: (shade.clamp(0., 3.9) * SHADE + 0.5) as u16,
            show,
            marked: mark.is_some(),
        });
        self.marks.extend(mark);
    }
}
/// One picture.
#[derive(Clone, Default)]
pub struct Sheet {
    pub texture: usize,
    pub far: bool,
    pub w: usize,
    pub h: usize,
    pub layers: Vec<Layer>,
    /// (spot, neighbor): edges outside the used area repeat the nearest used color, so that filtering shows no seam.
    pub bleed: Vec<[u32; 2]>,
}
impl Sheet {
    /// Paint on top of the stock picture, already enlarged to this size.
    pub fn paint(&self, stock: &mut [u8], f: &Flat, logo: bool) {
        for l in &self.layers {
            let mut spots = l.spots.iter();
            let mut marks = l.marks.iter();
            for [start, n] in &l.runs {
                let row = &mut stock[*start as usize * 4..][..*n as usize * 4];
                for (px, s) in row.as_chunks_mut::<4>().0.iter_mut().zip(&mut spots) {
                    let mark = if s.marked { marks.next() } else { None };
                    let mut c = f.color(s.ink);
                    if logo && let Some([x, y]) = mark {
                        let (m, a) = f.mark(*x, *y);
                        c = std::array::from_fn(|i| c[i] * (1. - a) + m[i]);
                    }
                    let (k, a) = (s.shade as f32 / SHADE, s.show as f32 / 255.);
                    for i in 0..3 {
                        px[i] = (px[i] as f32 * (1. - a) + (c[i] * k).min(255.) * a + 0.5) as u8;
                    }
                }
            }
        }
        for [to, from] in &self.bleed {
            let (t, f) = (*to as usize * 4, *from as usize * 4);
            for i in 0..3 {
                stock[t + i] = stock[f + i];
            }
        }
    }
}
