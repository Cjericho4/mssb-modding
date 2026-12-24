//! The family table: for each character, which of its colors are cloth and which must stay. Our own numbers, nothing from the game.
use serde::Deserialize;
use std::sync::LazyLock;

pub type Col = [u8; 3];
#[derive(Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Far {
    pub torsotex: Vec<usize>,
    pub captex: Vec<usize>,
    pub pants: Vec<usize>,
    pub trim: Vec<usize>,
    pub tie: Vec<Col>,
    pub tieclose: bool,
    pub leave: Vec<[usize; 5]>,
}
#[derive(Deserialize, Clone, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Row {
    pub id: usize,
    pub name: String,
    /// Body parts that take the pattern.
    pub zones: Vec<String>,
    /// Is the chest (and back) drawn once ("clean"), as mirrored halves ("mirror") or shared with other places ("shared")?
    pub front: String,
    pub back: String,
    pub carries: bool,
    /// Cloth colors. None: everything in the zone that is not in `keep`.
    pub cloth: Option<Vec<Col>>,
    pub keep: Vec<Col>,
    pub cap: Vec<Col>,
    pub capkeep: Vec<Col>,
    pub captex: Option<Vec<usize>>,
    pub capfill: Vec<usize>,
    pub flatcap: bool,
    pub shoe: Vec<Col>,
    pub shoekeep: Vec<Col>,
    /// Pictures that become plain trim, and pictures that belong to the legs.
    pub trim: Vec<usize>,
    pub pants: Vec<usize>,
    pub pantsall: bool,
    pub torsotex: Option<Vec<usize>>,
    /// How well the design fits: A best, E only a tint.
    pub grade: String,
    pub shade: Option<f32>,
    pub share: Option<f32>,
    pub rep: Option<f32>,
    pub vest: Option<[f32; 2]>,
    pub tie: Vec<Col>,
    pub tieclose: bool,
    pub robe: bool,
    pub flatarm: bool,
    pub flatleg: bool,
    pub flat: bool,
    pub foot: bool,
    pub nologo: bool,
    /// Areas that never take paint, such as a face beside the cap: picture, then left, top, right and bottom in original pixels.
    pub leave: Vec<[usize; 5]>,
    pub far: Option<Far>,
    /// Color variants: which paint job is left out, and the part in plain words.
    pub own: Option<[String; 2]>,
}
impl Row {
    pub fn zone(&self, z: &str) -> bool {
        self.zones.iter().any(|v| v == z)
    }
    /// The row without the paint job for the part that keeps its original color.
    pub fn keeping(&self) -> Self {
        let mut s = self.clone();
        match self.own.as_ref().map(|o| o[0].as_str()) {
            Some("cap") => s.cap.clear(),
            Some("shoe") => s.shoe.clear(),
            _ => {}
        }
        s
    }
    /// The row for the far model.
    pub fn distant(&self) -> Self {
        let mut s = self.clone();
        if let Some(f) = &self.far {
            s.torsotex = Some(f.torsotex.clone());
            s.captex = Some(f.captex.clone());
            s.pants = f.pants.clone();
            s.trim = f.trim.clone();
            s.tie = f.tie.clone();
            s.tieclose = f.tieclose;
            s.leave = f.leave.clone();
        }
        s
    }
}
pub static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("spec.json")).expect("spec.json is part of the program")
});
