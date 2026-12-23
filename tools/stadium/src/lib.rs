//! Offline editor for the pictures in every park.
//! It reads the user's own disc and writes only new texture-pack folders.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

#[cfg(feature = "editor")]
pub mod agent;
pub mod catalog;
pub mod copy;
pub mod design;
#[cfg(feature = "editor")]
pub mod draw;
pub mod export;
pub mod game;
#[cfg(feature = "editor")]
pub mod jpeg;
#[cfg(feature = "editor")]
pub mod live;
#[cfg(test)]
mod made_up;
#[cfg(feature = "editor")]
pub mod mcp;
pub mod parkfile;
pub mod paths;
pub mod preflight;
pub mod release;
pub mod scene;
#[cfg(feature = "editor")]
pub mod server;
pub mod strict;
#[cfg(feature = "editor")]
mod tools;
pub mod wallcheck;
pub mod walls;
