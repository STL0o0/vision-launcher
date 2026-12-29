//! What Vision's small mods (`vision_mods::tweaks`) need of the game once a frame, and the
//! questions they answer with what the game knows.
use super::{Game, Screen};
use horizon_client::{mesher::Vertex, mobs::Mob};
use vision_client::mods::tweaks::{
    entity_limits::{self, Kind},
    fps_limiter, low_latency, mount_opacity, numerals, overlays, screens,
};
use vision_client::{PREFERENCES, prefs::PauseStyle};

/// The levels' texts, as an entry of the language's own.
const NUMERALS: &str = "vision_numerals";

/// Lets this much of what is still opaque of a mob be seen: what it wears.
pub(in crate::game) fn fade(vertices: &mut [Vertex], seen: f32) {
    let alpha = (seen * 255.0).round() as u32;
    for quad in vertices.chunks_mut(4) {
        if quad.iter().all(|v| v.color >> 24 == 0xFF) {
            quad.iter_mut()
                .for_each(|v| v.color = v.color & 0x00FF_FFFF | alpha << 24);
            horizon_client::gfx::mark_oit(quad);
        }
    }
}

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
        let limits = horizon_client::vision::block_entity_limits();
        if std::mem::replace(&mut self.block_limits_seen, limits) != limits {
            self.res.block_entity_render().invalidate_static_geometry();
        }
    }

    /// Whether a mob this far from the camera (squared) is left out.
    pub(in crate::game) fn vision_hides(&self, mob: &Mob, distance_squared: f64) -> bool {
        let kind = match () {
            _ if &*mob.kind.id == "minecraft:player" => Kind::Player,
            _ if mob.hostile() => Kind::Hostile,
            _ => Kind::Passive,
        };
        entity_limits::limits().hides(kind, distance_squared) || self.vision_hypixel_hides(mob)
    }

    /// The frame rate Vision has for now in place of the options'.
    pub(super) fn vision_limit(&self) -> Option<i32> {
        let own = fps_limiter::limit(self.title.is_none(), self.focused);
        let resting = self.hypixel.frames();
        match (own, resting) {
            (Some(own), Some(resting)) if own > 0 => Some(own.min(resting)),
            _ => resting.or(own),
        }
    }

    /// The frame is over: holds the frame rate to `limit` and, with Low Latency, the next frame's
    /// start back, before the mouse is read for it.
    pub(in crate::game) fn vision_begin_late(&mut self, limit: i32) {
        let boost = low_latency::boost();
        let switched = self.low_latency_seen.replace(boost.is_some());
        let Some((renderer, boost)) = self.renderer.as_mut().zip(boost) else {
            if switched == Some(true)
                && let Some(renderer) = &mut self.renderer
            {
                renderer.no_low_latency();
            }
            return self.limit_frame(limit);
        };
        if switched != Some(true) {
            let name = renderer.low_latency_name();
            log::info!("Low Latency: {name}");
            if switched.is_some() {
                super::vision_hub::with(|v| v.tell("Low Latency", &format!("It uses {name}.")));
            }
        }
        // Minecraft's 260 is no limit; one of Vision's may be higher. The driver keeps to one
        // too, which has the mouse read later than a wait of the game's own would.
        let own = self.vision_limit().filter(|own| *own >= 260);
        let rate = match limit {
            30..260 => limit,
            260.. => own.unwrap_or(0),
            _ => 0,
        };
        let slow = limit < 30;
        if slow {
            self.limit_frame(limit);
        }
        let Some(renderer) = &mut self.renderer else {
            return;
        };
        if !renderer.driver_holds(boost, rate as u32) {
            if !slow {
                self.limit_frame(limit);
            }
            if let Some(renderer) = &mut self.renderer {
                renderer.hold_back();
            }
        }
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

    /// Whether a first press of the classic menu's button to leave only asks for a second.
    /// Vision's own pause menus ask by themselves.
    pub(super) fn vision_stays(&mut self) -> bool {
        const SOON: std::time::Duration = std::time::Duration::from_secs(5);
        let prefs = PREFERENCES.get();
        if !prefs.leave_asks || prefs.pause_style != PauseStyle::Classic {
            return false;
        }
        let now = std::time::Instant::now();
        let before = self.leave_pressed.replace(now);
        if before.is_some_and(|then| now.duration_since(then) < SOON) {
            self.leave_pressed = None;
            return false;
        }
        super::vision_hub::with(|v| v.tell("Leave?", "Press the button again to leave."));
        true
    }

    /// How far down the flames on the screen are, or None when they are left out.
    pub(super) fn vision_fire(&self) -> Option<f32> {
        let harmless = self.instabuild() || self.potions.effects.get("fire_resistance").is_some();
        let (lower, shown) = overlays::fire(harmless);
        shown.then_some(lower)
    }
}

/// `rows`, or none of them where they are left out.
pub(super) fn shown<T>(rows: &[T], yes: bool) -> &[T] {
    if yes { rows } else { &[] }
}
