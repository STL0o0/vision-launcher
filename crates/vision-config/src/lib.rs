//! The settings of Vision's built-in mods: what each option is, where it is kept, the
//! profiles a player switches between and the codes they share.
//!
//! A mod describes its settings once with [`settings!`]; the settings screen, search, the
//! files, profiles and share codes all work from that description, and the game reads a
//! plain struct through [`Live::get`].
//!
//! The model follows OneConfig's (Copyright (C) 2021-2026 Polyfrost Inc. and contributors,
//! LGPL-3.0 with additional terms), rewritten in Rust; see `THIRD_PARTY_NOTICES.md`.
#![forbid(unsafe_code)]

pub mod colour;
pub mod keybind;
pub mod module;
pub mod option;
pub mod profiles;
mod refused;
pub mod share;
pub mod store;
pub mod value;

pub use colour::Colour;

/// Where players help each other. Every button in the game that says so leads here.
pub const DISCORD: &str = "https://discord.gg/EZ3xMxs5aM";
pub use keybind::Keybind;
pub use module::{About, Category, Document, Live, Module, Settings};
pub use option::{Kind, Opt};
pub use refused::{refuse, refused, risky, warn};
pub use store::Store;
pub use value::{Field, Value};

#[cfg(test)]
mod tests;
