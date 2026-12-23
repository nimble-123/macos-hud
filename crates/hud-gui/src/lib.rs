//! Window UI of hud for macOS (ADR 0012).
//!
//! Knows the use cases only through commands and events; the binary connects
//! both through [`Host`].

mod app;
mod assets;
mod bulk;
mod calendar;
mod format;
mod i18n;
mod keys;
mod log;
mod menu;
mod model;
mod overview;
mod repos;
mod settings_rows;
mod setup;
mod status;
#[cfg(test)]
mod tests;
mod theme;
mod update;
mod view;

pub use app::{Connection, Host, Launch, Start, open};
pub use assets::Assets;
pub use i18n::Language;
