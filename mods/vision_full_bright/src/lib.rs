//! See in the dark: Horizon's own full light, on while this mod is.
use mod_api::{ClientHost, ClientStoppingEvent, ClientTickPostEvent, Hooks};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct Mod {
    /// The light is this mod's doing, to be put back when the game closes.
    lit: AtomicBool,
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !self.lit.load(Ordering::Relaxed) && !host.fullbright() && host.set_fullbright(true) {
            self.lit.store(true, Ordering::Relaxed);
        }
    }

    fn client_stopping(&self, host: &mut dyn ClientHost, _: &mut ClientStoppingEvent) {
        if self.lit.swap(false, Ordering::Relaxed) {
            host.set_fullbright(false);
        }
    }
}
