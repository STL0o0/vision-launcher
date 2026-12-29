//! What Vision's small mods (`vision_mods::tweaks`) need of the game once a frame, and the
//! questions they answer with what the game knows.
use super::{Game, Screen};
use vision_client::mods::tweaks::{fps_limiter, mount_opacity, numerals, overlays, screens};

/// The levels' texts, as an entry of the language's own.
const NUMERALS: &str = "vision_numerals";

impl Game<'_> {
    pub(in crate::game) fn vision_tweaks_frame(&mut self) {
        let version = numerals::NUMERALS.version();
        if self.numerals_seen != Some(version) {
            self.numerals_seen = Some(version);
            let texts = numerals::texts();
            horizon_client::lang::set_mod_entries(NUMERALS, "en_us", &texts);
        }
        // The window's sound follows whether it has the keyboard.
        self.audio.master = self.settings.master_volume * fps_limiter::volume(self.focused);
        let inventory = matches!(self.screen, Screen::Inventory | Screen::Creative);
        self.settings.menu_scale = if inventory { screens::scale() } else { None };
        horizon_client::vision::panels(screens::opacity());
    }

    /// The frame rate Vision has for now in place of the options'.
    pub(super) fn vision_limit(&self) -> Option<i32> {
        fps_limiter::limit(self.title.is_none(), self.focused)
    }

    /// The ridden animal, when it is drawn another way than as it is: its id and how much of it
    /// is seen.
    pub(in crate::game) fn faded_mount(&self) -> Option<(u32, f32)> {
        if !mount_opacity::active() {
            return None;
        }
        let id = self.riding?;
        let mob = &self.mobs[self.mount_mob_index(id)?];
        let seen = mount_opacity::opacity(&mob.kind.id);
        (seen < 1.0).then_some((id, seen))
    }

    /// Whether a server's wish to close the screen is left alone.
    pub(in crate::game) fn vision_keeps_open(&self) -> bool {
        let mine = matches!(
            self.screen,
            Screen::Options | Screen::Paused | Screen::Vision
        );
        screens::keeps_open() && (mine || self.ui.chat_screen.is_some())
    }

    /// How far down the flames on the screen are, or None when they are left out.
    pub(super) fn vision_fire(&self) -> Option<f32> {
        let harmless = self.instabuild() || self.potions.effects.get("fire_resistance").is_some();
        let (lower, shown) = overlays::fire(harmless);
        shown.then_some(lower)
    }
}
