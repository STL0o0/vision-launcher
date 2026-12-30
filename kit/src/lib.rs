//! What Vision's separate mods share. A mod describes its settings once with [`settings!`];
//! [`Page`] shows them in Horizon's own mod settings and keeps the mod's copy up to date.
//!
//! The settings model follows OneConfig's (Copyright (C) 2021-2026 Polyfrost Inc. and
//! contributors, LGPL-3.0 with additional terms), rewritten in Rust.
#![forbid(unsafe_code)]

pub mod clock;
pub mod colour;
pub mod keybind;
pub mod module;
pub mod option;
pub mod page;
pub mod value;

pub use colour::Colour;
pub use keybind::Keybind;
pub use module::{About, Category, Document, Live, Module, Settings};
pub use option::{Kind, Opt};
pub use page::Page;
pub use value::{Field, Value};
