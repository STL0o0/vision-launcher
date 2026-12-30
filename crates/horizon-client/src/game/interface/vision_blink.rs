//! The eye that closes while a world loads and opens on it (`horizon_client::vision::blink`).
//! Packs and shaders have their own overlay, which blinks the same way (`TransitionSpec::eye`).
use super::Game;
use horizon_client::{
    hud::{HudAtlas, HudBatch},
    vision::blink::{self, Blink, Lids},
};
use std::time::Instant;
use vision_client::PREFERENCES;

/// Whether the player wants loading to be a blink.
pub(super) fn on() -> bool {
    let set = PREFERENCES.get();
    set.blink && set.motion
}

/// The lids, and how far the loading behind them is.
#[derive(Default)]
pub(super) struct Eye {
    blink: Blink,
    pub(super) lids: Lids,
    progress: Option<f32>,
}

impl Eye {
    pub(super) fn draw(&self, batch: &mut HudBatch, atlas: &HudAtlas) {
        blink::draw(batch, atlas, self.lids, self.progress);
    }

    /// Whether the screen the player came from is still seen between the lids.
    pub(super) fn closing(&self) -> bool {
        on() && self.lids.closed < 1.0
    }

    /// Whether the lids are over the screen.
    pub(super) fn covers(&self) -> bool {
        self.lids.closed > 0.0
    }
}

impl Game<'_> {
    /// Whether a world is on its way and nothing of it can be seen yet.
    fn world_loads(&self) -> bool {
        if let Some(starting) = &self.integrated_starting {
            // An old world that is brought up to date has a screen with a button.
            return !starting.handle.upgrade().is_file_fixing();
        }
        if self.pending_entry.is_some() {
            return !self.graphics_api_shown();
        }
        let Some(remote) = &self.remote else {
            return false;
        };
        let comes = remote.level_load.is_active();
        self.remote_screen_up()
            && remote.reconfiguring.is_none()
            && (comes || remote.joined && self.player.is_none())
    }

    /// Moves the lids, once a frame.
    pub(super) fn vision_blink_frame(&mut self) {
        // Shaders that are still built when the world is there keep the eye closed.
        let more = self.vision_eye.covers()
            && (self.pack_reload.is_some() || self.shader_reload_overlay.is_some());
        let loading = on() && (self.world_loads() || more);
        self.vision_eye.lids = self.vision_eye.blink.frame(loading, Instant::now());
        if !loading {
            return;
        }
        let view = match &self.integrated_starting {
            Some(starting) => Some(starting.handle.load_view()),
            None => self.integrated.as_ref().map(|i| i.load_view()),
        };
        self.vision_eye.progress = match (&self.rest_loader, view) {
            (Some(loader), _) if self.pending_entry.is_some() => Some(loader.progress.fraction()),
            (_, Some(view)) if view.has_progress() => Some(self.loading_progress),
            _ => None,
        };
    }
}
