//! The bot engine: it knows nothing about the desktop window, so it can be
//! tested and reused on its own.

pub mod auth;
mod bot;
mod manager;
mod script;
mod store;
mod surroundings;
mod trade;
mod types;

pub use manager::{Manager, QuickAction};
pub use script::check_syntax;
pub use store::Store;
pub use types::*;
