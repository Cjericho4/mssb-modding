//! Shows one uniform on every character. It reads the user's own disc and writes only new folders and files.
#![forbid(unsafe_code)]

pub mod desk;
pub mod engine;
pub mod folders;
pub mod invented;
pub mod paths;
pub mod server;
pub mod source;

/// What people see and tell us when they need help. The number is in Cargo.toml; Start here.txt starts with the same words.
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (test 3)");

pub(crate) fn err(message: impl Into<String>) -> engine::Error {
    engine::Error::new(message.into())
}
