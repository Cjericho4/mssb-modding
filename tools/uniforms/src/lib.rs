//! Shows one uniform on every character. It reads the user's own disc and writes only new folders and files.
#![forbid(unsafe_code)]

pub mod desk;
pub mod engine;
pub mod folders;
pub mod invented;
pub mod paths;
pub mod server;
pub mod source;

pub(crate) fn err(message: impl Into<String>) -> engine::Error {
    engine::Error::new(message.into())
}
