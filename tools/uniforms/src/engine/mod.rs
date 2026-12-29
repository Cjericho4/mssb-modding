//! The engine: reads the user's own game, paints a design on all 54 characters and writes texture packs.
//! Nothing from the game is stored in this repository or in a saved design.
mod apart;
mod archive;
mod art;
mod body;
mod compose;
mod cover;
mod design;
mod export;
mod flat;
mod game;
mod img;
mod layers;
mod look;
#[cfg(test)]
mod parity;
mod people;
mod plan;
mod psd;
mod read;
mod shirt;
mod shot;
mod spec;
mod starters;
mod template;
mod touch;

pub use apart::CODE as CHARACTER_CODE;
pub use design::{
    Art, Chosen, Design, Enlarge, ImageUse, Own, Starter, TouchUp, advice, flat, starters, template,
};
pub use game::{CharacterInfo, Game, LookChoice, Mesh, Painted, Part, Picture, Report, Shared};
pub use mssb_clone_core::{Error, Result};

pub(crate) fn bad(message: impl Into<String>) -> Error {
    Error::new(message.into())
}
#[cfg(test)]
mod gallery;
