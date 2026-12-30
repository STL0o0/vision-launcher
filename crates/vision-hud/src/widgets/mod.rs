//! The widgets, after EvergreenHUD's (Polyfrost, GPL-3.0).
mod battery;
mod clock;
mod combat;
mod compass;
mod effects;
mod info;
mod items;
mod lyrics;
mod media;
pub mod minimap;
mod online;
mod picture;
mod position;
mod shape;
mod strokes;

use crate::Kind;

/// Every widget there is, in the order the list shows them.
pub static ALL: &[&Kind] = &[
    &info::FPS,
    &media::MEDIA,
    &lyrics::LYRICS,
    &combat::CPS,
    &strokes::KEYS,
    &strokes::MOUSE,
    &info::PING,
    &position::POSITION,
    &minimap::MINIMAP,
    &compass::COMPASS,
    &compass::FACING,
    &info::BIOME,
    &info::SPEED,
    &info::DAY,
    &clock::GAME_TIME,
    &clock::DIGITAL,
    &clock::ANALOGUE,
    &clock::PLAY_TIME,
    &info::SERVER,
    &info::TPS,
    &info::MEMORY,
    &battery::BATTERY,
    &info::ENTITIES,
    &info::SECTIONS,
    &info::SHADERS,
    &info::SATURATION,
    &info::ABOVE,
    &info::TEXT,
    &info::LORE,
    &shape::SHAPE,
    &shape::HEAD,
    &combat::COMBO,
    &combat::REACH,
    &combat::PLACED,
    &combat::POPS,
    &effects::EFFECTS,
    &items::ARMOUR,
    &items::COUNTER,
    &items::INVENTORY,
    &items::TRACKER,
    &picture::PREVIEW,
    &picture::IMAGE,
    &picture::PACK,
    &online::WEATHER,
    &online::SOCIAL,
];

/// The widgets that come with mods.
static MORE: std::sync::OnceLock<Vec<&'static Kind>> = std::sync::OnceLock::new();

/// Adds the widgets of the mods; once, before any is looked for.
pub fn add(more: Vec<&'static Kind>) {
    if MORE.set(more).is_err() {
        log::debug!("Vision: the HUDs of the mods are known already");
    }
}

/// Every widget there is, those of the mods last.
pub fn every() -> impl Iterator<Item = &'static Kind> {
    let more = MORE.get().map_or(&[][..], Vec::as_slice);
    ALL.iter().chain(more).copied()
}

pub fn find(id: &str) -> Option<&'static Kind> {
    every().find(|kind| kind.id == id)
}

/// Says when it is time again.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Every(Option<f64>);

impl Every {
    /// Whether `seconds` have passed since it last was.
    pub fn due(&mut self, now: f64, seconds: f64) -> bool {
        let due = self
            .0
            .is_none_or(|last| now - last >= seconds || now < last);
        if due {
            self.0 = Some(now);
        }
        due
    }
}
