//! The installer of aildb and of its desktop client
//! (`docs/install.md`): the executables of a payload put where the
//! system keeps the programs of a user, with the links, the shortcut
//! and the lines that make them found, and a manifest of all that was
//! written, by which it is taken away again. Nothing here prints or
//! ends the process: that is `main.rs`.

pub mod cache;
pub mod detect;
pub mod fetch;
pub mod install;
pub mod licences;
pub mod manifest;
pub mod mcp;
pub mod model;
pub mod payload;
pub mod system;
#[cfg(feature = "window")]
mod view;
#[cfg(feature = "window")]
pub mod wizard;

/// The version of the installer, which is the one of what it installs.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
