//! What the artist made. A saved design is this struct as JSON; it never holds anything from the game.
use super::art::Image;
use super::flat::SIZE;
use super::{Result, bad};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

/// How an uploaded picture is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageUse {
    /// Our flat template, as `template` writes it, or its bare 2048 x 2048 form.
    Template,
    /// Cloth all over: repeated around the shirt, sleeves, legs and cap.
    Fabric,
    /// The whole picture on the front of the shirt.
    Front,
    /// A mark on the chest.
    Logo,
}

/// The artist's own file, kept exactly as it came: PNG, JPEG, WebP, PSD, KRA or ORA.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Art {
    /// File name, for people only.
    #[serde(default)]
    pub name: String,
    /// The file. Base64 text in JSON.
    #[serde(with = "b64")]
    pub bytes: Arc<Vec<u8>>,
    pub r#use: ImageUse,
}
impl Art {
    /// Check an uploaded file and guess its use. An error is a plain sentence for the artist.
    pub fn read(name: &str, bytes: Vec<u8>) -> Result<Self> {
        let usage = Image::read(&bytes)?.guess();
        Ok(Self {
            name: name.into(),
            bytes: Arc::new(bytes),
            r#use: usage,
        })
    }
    /// Width, height and RGBA. For a file with layers: the finished picture in it.
    pub fn picture(&self) -> Result<(u32, u32, Vec<u8>)> {
        let i = Image::read(&self.bytes)?;
        Ok((i.w as u32, i.h as u32, i.px))
    }
}

/// A ready design that needs no drawing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Starter {
    pub id: &'static str,
    pub name: &'static str,
    /// What each color is for, in plain words, and a good first value. 3 or 4.
    pub colors: Vec<(&'static str, [u8; 3])>,
}
/// Every ready design, in the order to show them.
pub fn starters() -> Vec<Starter> {
    super::starters::all()
}
/// A starter with the artist's colors, in the order of `Starter::colors`. Missing colors take the first values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chosen {
    pub id: String,
    #[serde(default)]
    pub colors: Vec<[u8; 3]>,
}

/// How a finished picture was enlarged from the game's own one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Enlarge {
    Blocks,
    Smooth,
    Sharp,
    Sharper,
}
/// Paint for one picture of one character: only the artist's own marks, transparent elsewhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TouchUp {
    pub texture: usize,
    #[serde(default)]
    pub far: bool,
    /// Some: from a finished picture (`Game::read_named`). It goes on the original picture, enlarged like this, and not on the uniform.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_original: Option<Enlarge>,
    /// The original could not be told apart from the paint, so parts of the game's picture may be in here: a finished picture enlarged in an
    /// unknown way, or a touch-up made with filters, masks, blend modes or see-through paint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsure: bool,
    /// PNG with transparency. Base64 text in JSON.
    #[serde(with = "b64")]
    pub png: Arc<Vec<u8>>,
}

/// What differs from the automatic result for one character.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Own {
    /// `LookChoice::id`, such as "mild" or "bold". None: the default look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub touch_ups: Vec<TouchUp>,
}

/// Art or a starter makes the uniform. Art as Fabric, Front or Logo lies on the starter, or on `cloth` without one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Design {
    pub version: u32,
    pub name: String,
    pub art: Option<Art>,
    /// A separate mark for the chest. Its `use` is not looked at. Wins over the template's own logo square.
    pub logo: Option<Art>,
    pub starter: Option<Chosen>,
    /// Plain color under everything. None: taken from the art.
    pub cloth: Option<[u8; 3]>,
    /// Color variants keep one part in its original color.
    pub keep_one_part: bool,
    /// Show a one-sided logo also where the game mirrors the chest: one half, and its mirror image beside it. A mark that reads the same
    /// mirrored is always shown.
    pub mirrored_logo: bool,
    /// Keyed by character ID, 0 to 53.
    pub own: BTreeMap<usize, Own>,
}
impl Default for Design {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            name: String::new(),
            art: None,
            logo: None,
            starter: None,
            cloth: None,
            keep_one_part: true,
            mirrored_logo: true,
            own: BTreeMap::new(),
        }
    }
}
impl Design {
    pub const VERSION: u32 = 1;
    /// Open a saved design. Refuses files that are not a design or come from another version.
    pub fn from_json(text: &str) -> Result<Self> {
        let v: serde_json::Value = serde_json::from_str(text)
            .map_err(|_| bad("This file is not a Uniform Maker design."))?;
        match v.get("version").and_then(|v| v.as_u64()) {
            Some(n) if n == Self::VERSION as u64 => {}
            Some(n) if n > Self::VERSION as u64 => {
                return Err(bad(
                    "This design was saved by a newer Uniform Maker. Please update the app.",
                ));
            }
            _ => return Err(bad("This file is not a Uniform Maker design.")),
        }
        let d: Self = serde_json::from_value(v)
            .map_err(|e| bad(format!("This design is damaged and cannot be opened: {e}")))?;
        if d.own.keys().any(|&c| c > 53) {
            return Err(bad("This design names a character that does not exist."));
        }
        Ok(d)
    }
    /// Some finished picture or touch-up could not be separated from the game's own one. Say so before the design is saved or passed on.
    pub fn may_hold_game_art(&self) -> bool {
        self.own
            .values()
            .any(|o| o.touch_ups.iter().any(|t| t.unsure))
    }
    /// Nobody gets a uniform: only touch-ups count.
    pub fn no_uniform(&self) -> bool {
        self.art.is_none() && self.logo.is_none() && self.starter.is_none() && self.cloth.is_none()
    }
    pub fn to_json(&self) -> Result<String> {
        let mut v = serde_json::to_value(self).map_err(|e| bad(e.to_string()))?;
        v["savedWith"] = crate::VERSION.into(); // only for people who help; not read again
        Ok(v.to_string())
    }
}

/// What the artist should know about this design as a whole, in plain words. Usually empty.
pub fn advice(d: &Design) -> Result<Vec<String>> {
    let f = super::flat::Flat::new(super::compose::flat(d)?);
    let mut out = vec![];
    if f.has_logo && !f.even_logo {
        out.push(if d.mirrored_logo {
            "This logo is one-sided. Most characters mirror the chest, so there it shows one half and its mirror image: letters cannot be read. You can leave it off on those characters."
        } else {
            "This logo is one-sided, so it is left off on the characters that mirror the chest."
        }.to_string());
    }
    Ok(out)
}

/// The whole design as a bare flat template, 2048 x 2048 RGBA: for gallery pictures.
pub fn flat(d: &Design) -> Result<(u32, u32, Vec<u8>)> {
    Ok((SIZE as u32, SIZE as u32, super::compose::flat(d)?))
}

/// A labeled template file, PSD or PNG. None: empty. With a design: that design, to go on painting.
/// Labels lie between the areas, never on them, so nothing has to be hidden before saving.
pub fn template(d: Option<&Design>, psd: bool) -> Result<Vec<u8>> {
    let art = d.map(super::compose::flat).transpose()?;
    super::template::labeled(art.as_deref(), psd)
}

/// Changes whenever the flat template of a design changes.
pub(super) fn fingerprint(d: &Design) -> u64 {
    use xxhash_rust::xxh64::xxh64;
    let art = |a: &Option<Art>| {
        a.as_ref()
            .map_or(0, |a| xxh64(&a.bytes, a.r#use as u64 + 1))
    };
    let text = format!(
        "{:?}{:?}{}{}",
        d.starter,
        d.cloth,
        art(&d.art),
        art(&d.logo)
    );
    xxh64(text.as_bytes(), 0)
}

mod b64 {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use std::sync::Arc;
    pub fn serialize<S: Serializer>(v: &Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64_STANDARD.encode(v.as_slice()))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Arc<Vec<u8>>, D::Error> {
        let s = String::deserialize(d)?;
        BASE64_STANDARD
            .decode(s)
            .map(Arc::new)
            .map_err(D::Error::custom)
    }
}
