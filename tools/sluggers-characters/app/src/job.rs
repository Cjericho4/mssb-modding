//! One character being made: his recipe, both discs, and what was read so far.
use crate::baseball;
use crate::clips::{self, Clip, Game};
use crate::fail::*;
use crate::gpc;
use crate::mii;
use crate::num::*;
use crate::sluggers::{self, Model, Picture};
use serde_json::Value;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub const RECIPES: [(&str, &str); 29] = [
    ("funky", include_str!("../data/recipes/funky.json")),
    ("kritter", include_str!("../data/recipes/kritter.json")),
    ("blue_kritter", include_str!("../data/recipes/blue_kritter.json")),
    ("red_kritter", include_str!("../data/recipes/red_kritter.json")),
    ("brown_kritter", include_str!("../data/recipes/brown_kritter.json")),
    ("baby_dk", include_str!("../data/recipes/baby_dk.json")),
    ("baby_daisy", include_str!("../data/recipes/baby_daisy.json")),
    ("baby_peach", include_str!("../data/recipes/baby_peach.json")),
    ("tiny_kong", include_str!("../data/recipes/tiny_kong.json")),
    ("king_k_rool", include_str!("../data/recipes/king_k_rool.json")),
    ("blooper", include_str!("../data/recipes/blooper.json")),
    ("wiggler", include_str!("../data/recipes/wiggler.json")),
    ("red_mii", include_str!("../data/recipes/red_mii.json")),
    ("orange_mii", include_str!("../data/recipes/orange_mii.json")),
    ("yellow_mii", include_str!("../data/recipes/yellow_mii.json")),
    ("light_green_mii", include_str!("../data/recipes/light_green_mii.json")),
    ("green_mii", include_str!("../data/recipes/green_mii.json")),
    ("blue_mii", include_str!("../data/recipes/blue_mii.json")),
    ("light_blue_mii", include_str!("../data/recipes/light_blue_mii.json")),
    ("pink_mii", include_str!("../data/recipes/pink_mii.json")),
    ("purple_mii", include_str!("../data/recipes/purple_mii.json")),
    ("brown_mii", include_str!("../data/recipes/brown_mii.json")),
    ("white_mii", include_str!("../data/recipes/white_mii.json")),
    ("black_mii", include_str!("../data/recipes/black_mii.json")),
    ("red_yoshi", include_str!("../data/recipes/red_yoshi.json")),
    ("blue_yoshi", include_str!("../data/recipes/blue_yoshi.json")),
    ("yellow_yoshi", include_str!("../data/recipes/yellow_yoshi.json")),
    ("light_blue_yoshi", include_str!("../data/recipes/light_blue_yoshi.json")),
    ("pink_yoshi", include_str!("../data/recipes/pink_yoshi.json")),
];
pub fn recipe(key: &str) -> Value {
    let text = RECIPES.iter().find(|r| r.0 == key).expect("a known character").1;
    serde_json::from_str(text).expect("a recipe")
}

type Kept<K, T> = RefCell<HashMap<K, Rc<T>>>;
pub struct Job<'a> {
    pub c: Value,
    pub folder: usize,
    pub base: usize,
    /// The game applies the base character's size; this makes up the difference to his own.
    pub size: f64,
    /// Stock character whose hand files give the format and the ball.
    pub pattern: usize,
    pub baseball: &'a baseball::Disc,
    pub sluggers: &'a sluggers::Disc,
    models: Kept<(usize, usize), Model>,
    banks: Kept<(usize, usize), Vec<Clip>>,
    clips: Kept<usize, Vec<Clip>>,
    bodies: Kept<(usize, usize), Vec<u8>>,
    pub near: OnceCell<Vec<u8>>,
    head: OnceCell<Option<Rc<mii::Head>>>,
}
fn kept<K: std::hash::Hash + Eq + Copy, T>(m: &Kept<K, T>, k: K, make: impl FnOnce() -> Res<T>) -> Res<Rc<T>> {
    if let Some(v) = m.borrow().get(&k) {
        return Ok(v.clone());
    }
    let v = Rc::new(make()?);
    m.borrow_mut().insert(k, v.clone());
    Ok(v)
}

impl<'a> Job<'a> {
    pub fn new(key: &str, baseball: &'a baseball::Disc, sluggers: &'a sluggers::Disc) -> Job<'a> {
        let own = recipe(key);
        let mut c = own.clone();
        if let Some(like) = own["like"].as_str() {
            // a colour of another new character: his own pictures, everything else as that one
            c = recipe(like);
            c["name"] = own["name"].clone();
            c["route"] = own["route"].clone();
            c["mii"] = own["mii"].clone();
        }
        let num = |v: &Value| v.as_u64().unwrap() as usize;
        let base = num(&own["base"]);
        Job {
            folder: num(&own["sluggers_folder"]),
            base,
            size: c["model_scale"].as_f64().unwrap_or(1.0),
            pattern: c["hands"]["template"].as_u64().map_or(base, |t| t as usize),
            c,
            baseball,
            sluggers,
            models: Kept::default(),
            banks: Kept::default(),
            clips: Kept::default(),
            bodies: Kept::default(),
            near: OnceCell::new(),
            head: OnceCell::new(),
        }
    }
    /// A model of Super Sluggers.
    pub fn model(&self, folder: usize, file: usize) -> Res<Rc<Model>> {
        kept(&self.models, (folder, file), || self.sluggers.model(folder, file))
    }
    pub fn own(&self, file: usize) -> Res<Rc<Model>> {
        self.model(self.folder, file)
    }
    /// The character's own clips, files 6 to 14.
    pub fn clips(&self, file: usize) -> Res<Rc<Vec<Clip>>> {
        kept(&self.clips, file, || clips::read(&self.sluggers.file(self.folder, file)?, Game::Sluggers))
    }
    /// Animations of the base character.
    pub fn bank(&self, t: usize) -> Res<Rc<Vec<Clip>>> {
        kept(&self.banks, (self.base, t), || clips::read(&self.stock(self.base, t)?, Game::Baseball))
    }
    pub fn stock(&self, c: usize, t: usize) -> Res<Rc<Vec<u8>>> {
        kept(&self.bodies, (c, t), || self.baseball.file(self.baseball.entry(c, t)))
    }
    /// The head of a Mii: his recipe says which of the ready-made ones.
    pub fn mii(&self) -> Res<Option<Rc<mii::Head>>> {
        if self.head.get().is_none() {
            let made = match self.c["mii"].as_u64() {
                Some(n) => Some(Rc::new(mii::head(&mii::Mii::ready(self.sluggers, n as usize)?, self.sluggers)?)),
                None => None,
            };
            let _ = self.head.set(made);
        }
        Ok(self.head.get().cloned().flatten())
    }
    pub fn hand(&self, k: usize) -> Res<gpc::HandFile> {
        gpc::read_hand(&self.baseball.file(self.baseball.hand_entry(self.pattern, k))?)
    }
    /// Full-size picture of the near model, the bat or the glove.
    pub fn picture(&self, folder: usize, file: &str, i: usize) -> Res<Picture> {
        if file == "mii" {
            let head = self.mii()?.ok_or_else(|| Fail::Fault("a picture of a Mii, but no Mii".into()))?;
            return Ok(if i == 0 { head.picture.clone() } else { head.line.clone() });
        }
        let f = match file {
            "near" => 0,
            "bat" => 2,
            _ => 3,
        };
        self.model(folder, f)?.picture(i)
    }
}

// ---- reading recipes ----
pub fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("a number in a recipe, not {v}"))
}
pub fn u(v: &Value) -> usize {
    v.as_u64().unwrap_or_else(|| panic!("a whole number in a recipe, not {v}")) as usize
}
pub fn hex(v: &Value) -> u32 {
    u32::from_str_radix(v.as_str().unwrap_or("0").trim_start_matches("0x"), 16).expect("a hexadecimal number in a recipe")
}
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], |a| a)
}
pub fn ids(v: &Value) -> Vec<u16> {
    list(v).iter().map(|x| u(x) as u16).collect()
}
pub fn v3(v: &Value) -> V3 {
    [f(&v[0]), f(&v[1]), f(&v[2])]
}
