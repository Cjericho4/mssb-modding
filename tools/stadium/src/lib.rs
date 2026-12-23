//! Offline editor for the pictures in every park.
//! It reads the user's own disc and writes only new texture-pack folders.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod catalog;
pub mod copy;
pub mod design;
pub mod export;
pub mod game;
#[cfg(feature = "editor")]
pub mod live;
#[cfg(test)]
mod made_up;
pub mod parkfile;
pub mod paths;
pub mod preflight;
pub mod release;
pub mod scene;
#[cfg(feature = "editor")]
pub mod server;
pub mod strict;
pub mod wallcheck;
pub mod walls;
