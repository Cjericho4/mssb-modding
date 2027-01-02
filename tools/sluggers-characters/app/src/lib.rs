//! Exports characters of Mario Super Sluggers and builds the mod for Mario Superstar Baseball. Everything taken from a game is read from
//! the player's own discs while the program runs.
// only dialog.rs has some, for the window of Windows
#![deny(unsafe_code)]
#![allow(clippy::type_complexity, clippy::needless_range_loop)]
pub mod adpcm;
pub mod baseball;
pub mod body;
pub mod bytes;
// only for Mac and Linux: on Windows the browser gets another version, see update.rs
#[cfg(unix)]
pub mod change;
pub mod clips;
pub mod codes;
pub mod container;
pub mod convert;
pub mod dialog;
pub mod dolphin;
pub mod edited;
pub mod export;
pub mod faces;
pub mod fail;
pub mod font;
pub mod gpc;
pub mod ground;
pub mod hands;
pub mod hazards;
pub mod image;
pub mod job;
pub mod lists;
pub mod lzss;
pub mod make;
pub mod mii;
pub mod music;
pub mod names;
pub mod num;
pub mod pack;
pub mod pages;
pub mod park;
pub mod picks;
pub mod pictures;
pub mod rig;
pub mod server;
pub mod sight;
pub mod skeleton;
pub mod sluggers;
pub mod sounds;
pub mod squeeze;
pub mod stadium;
pub mod strips;
pub mod table;
pub mod thin;
pub mod update;
pub mod view;
pub mod workers;
