//! The engine: reads the user's own game, paints a design on all 54 characters and writes texture packs.
//! Nothing from the game is stored in this repository or in a saved design.
mod design;
mod game;

pub use design::{
    Art, Chosen, Design, ImageUse, Own, Starter, TouchUp, flat, starters, template,
};
pub use game::{CharacterInfo, Game, LookChoice, Mesh, Painted, Part, Picture, Report};
pub use mssb_clone_core::{Error, Result};

pub(crate) fn bad(message: impl Into<String>) -> Error {
    Error::new(message.into())
}
