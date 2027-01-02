//! Vision's mod menu: mod cards, their settings, keybinds, profiles, themes and search.
//!
//! The layout and the behaviour follow OneConfig (Polyfrost, LGPL-3.0 with additional terms;
//! `THIRD_PARTY_NOTICES.md`); the drawing is the game's own HUD batch. The game gives
//! [`Hub::draw`] what the player did since the last frame and carries out what is in
//! [`Hub::take_requests`].
mod about;
mod drawing;
pub mod edit;
mod editor;
mod keybinds;
pub mod menus;
mod mods;
pub use mods::others as other_mods;
pub mod options;
mod pick;
pub mod popups;
pub mod prefs;
mod profiles;
mod search;
mod shell;
mod sounds;
#[cfg(test)]
mod tests;
pub mod theme;
mod themes;
pub mod toasts;
pub mod tour;
pub mod ui;
mod wardrobe;
mod packs;
mod fonts;
mod live_pov;
mod waypoints;
pub mod widgets;

pub use editor::Bench;
pub use menus::Menus;
pub use prefs::{PREFS, Prefs};
pub use shell::{Frame, Hub, Page};
pub use ui::{Event, GameKey, Host, Mouse, Request, Sound};
pub use vision_hud::canvas;

/// The window's size in design pixels.
pub const WIDTH: f32 = 1391.0;
pub const HEIGHT: f32 = 700.0;
