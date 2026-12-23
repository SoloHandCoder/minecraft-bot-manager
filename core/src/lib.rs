//! The bot engine: it knows nothing about the desktop window, so it can be
//! tested and reused on its own.

pub mod auth;
mod bot;
mod console;
mod manager;
mod script;
mod sign_in;
mod store;
mod surroundings;
mod trade;
mod translator;
mod types;

pub use manager::{Manager, QuickAction};
pub use script::check_syntax;
pub use store::Store;
pub use translator::{AUTOMATIC, VERSIONS};
pub use types::*;

/// The version Azalea speaks.
pub const MINECRAFT_VERSION: &str = "26.4.1";
