//! See in the dark: Horizon's own full light, with a switch and a key. It starts off, since some
//! servers don't allow it. A port of PolyFullBright (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, ClientStoppingEvent, ClientTickPostEvent, Hooks, Registrar, RegistrationContext,
    SettingChangedEvent,
};
use std::sync::atomic::{AtomicBool, Ordering};
use vision_config::{Category, Keybind, Opt, Page, settings};

settings! {
    pub struct FullBright in FULL_BRIGHT = ("vision_full_bright", "Full Bright", "", Category::Render) {
        on: bool = false => Opt::switch("Full Bright")
            .about("Some servers don't allow it. Look at their rules first."),
        toggle: Keybind = Keybind::none() => Opt::keys("Light on or off"),
    }
}
static PAGE: Page = Page::new(&FULL_BRIGHT);

#[derive(Default)]
pub struct Mod {
    /// The key was pressed: the other way round than the switch says.
    flipped: AtomicBool,
    /// The light is this mod's doing, to be put back when it ends.
    lit: AtomicBool,
}

/// Whether to turn the light on or off, if anything is to be done.
fn change(wanted: bool, ours: bool, bright: bool) -> Option<bool> {
    match (wanted, ours) {
        (true, false) if !bright => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        self.flipped.store(false, Ordering::Relaxed);
        PAGE.changed();
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        PAGE.sync(host);
        if host.consume_click("vision_full_bright", "toggle") {
            self.flipped.fetch_xor(true, Ordering::Relaxed);
        }
        let wanted = FULL_BRIGHT.get().on ^ self.flipped.load(Ordering::Relaxed);
        let change = change(wanted, self.lit.load(Ordering::Relaxed), host.fullbright());
        // Refused where the server doesn't want it: asked again on the next tick.
        if let Some(on) = change && host.set_fullbright(on) {
            self.lit.store(on, Ordering::Relaxed);
        }
    }

    fn client_stopping(&self, host: &mut dyn ClientHost, _: &mut ClientStoppingEvent) {
        if self.lit.swap(false, Ordering::Relaxed) {
            host.set_fullbright(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_off_and_only_puts_back_its_own_light() {
        assert!(!FullBright::default().on);
        assert_eq!(change(true, false, false), Some(true));
        assert_eq!(change(true, false, true), None, "another mod's light");
        assert_eq!(change(false, false, true), None, "another mod's light");
        assert_eq!(change(false, true, true), Some(false));
        assert_eq!(change(true, true, true), None);
    }
}
