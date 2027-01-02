//! Vision's HUD: every widget the player can put on the screen, how it looks and where it sits.
//!
//! The model (sections, growth, styles, snapping) follows OneConfig and the widgets follow
//! EvergreenHUD, both by Polyfrost (`THIRD_PARTY_NOTICES.md`). The game fills in a
//! [`Facts`] each time the HUD is drawn and says what happened through [`Happened`]; it never
//! needs to know which widgets there are.
#![forbid(unsafe_code)]
pub mod canvas;
pub mod card;
pub mod cover;
pub mod facts;
pub mod frames;
pub mod kind;
pub mod layer;
pub mod look;
pub mod lyrics;
pub mod paper;
pub mod photo;
pub mod piece;
pub mod place;
pub mod run;
#[cfg(test)]
mod tests;
pub mod text;
pub mod turn;
pub mod vanilla;
pub mod widgets;

pub use facts::{Facts, Happened, Stack};
pub use kind::{Content, Kind, Pen, Set, Widget};
pub use layer::{LAYER, Layer};
pub use paper::{Host, Paper};
pub use piece::{Piece, State};
pub use place::Place;
pub use run::{Shown, Stage, When, natural};
pub use vision_media as media;
