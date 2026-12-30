//! Entities that aren't drawn, or not from afar, for more frames. Written from the feature list in
//! PolyPatcher's README (Polyfrost); no code of it was read.
use mod_api::{
    ClientHost, Flow, Hooks, Registrar, RegistrationContext, RenderFramePreEvent,
    RenderLivingPreEvent, RenderNonLivingPreEvent, SettingChangedEvent,
};
use std::sync::Mutex;
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Limits in LIMITS = ("vision_entity_limits", "Entity Limits", "", Category::Performance) {
        stands: bool = false => Opt::switch("Hide armour stands").at("Hide", "Hide"),
        frames: bool = false => Opt::switch("Hide item frames").at("Hide", "Hide"),
        falling: bool = false => Opt::switch("Hide falling blocks").at("Hide", "Hide"),
        arrows: bool = false => Opt::switch("Hide arrows").at("Hide", "Hide"),
        orbs: bool = false => Opt::switch("Hide experience orbs").at("Hide", "Hide"),
        creatures: f32 = 0.0 => Opt::slider("Creatures up to", 0.0, 128.0).step(4.0)
            .about("In blocks. 0 leaves it to Minecraft.").at("Distances", "Distances"),
        players: f32 = 0.0 => Opt::slider("Players up to", 0.0, 128.0).step(4.0).at("Distances", "Distances"),
        things: f32 = 0.0 => Opt::slider("Items and other things up to", 0.0, 128.0).step(4.0)
            .at("Distances", "Distances"),
    }
}
static PAGE: Page = Page::new(&LIMITS);

/// Whether something `at` a place is too far from the `eye` for a limit of `most` blocks.
fn far(eye: Option<[f64; 3]>, at: Option<[f64; 3]>, most: f32) -> bool {
    let (Some(eye), Some(at)) = (eye, at) else {
        return false;
    };
    let squared: f64 = (0..3).map(|i| (eye[i] - at[i]).powi(2)).sum();
    most > 0.0 && squared > f64::from(most).powi(2)
}

#[derive(Default)]
pub struct Mod {
    eye: Mutex<Option<[f64; 3]>>,
}

impl Mod {
    fn eye(&self) -> Option<[f64; 3]> {
        *self.eye.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
        let eye = host.camera_entity().and_then(|me| me.position(host));
        *self.eye.lock().unwrap_or_else(|e| e.into_inner()) = eye;
    }

    fn render_living_pre(&self, _: &dyn ClientHost, event: &mut RenderLivingPreEvent<'_>) -> Flow {
        let set = LIMITS.get();
        let most = match event.entity.kind {
            "minecraft:armor_stand" if set.stands => return Flow::Cancel,
            "minecraft:player" => set.players,
            _ => set.creatures,
        };
        let at = event.draw.entity_transform().map(|t| t.position);
        if far(self.eye(), at, most) { Flow::Cancel } else { Flow::Continue }
    }

    fn render_non_living_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut RenderNonLivingPreEvent<'_>,
    ) -> Flow {
        let set = LIMITS.get();
        let hidden = match event.kind.strip_prefix("minecraft:").unwrap_or(event.kind) {
            "item_frame" | "glow_item_frame" => set.frames,
            "falling_block" => set.falling,
            "arrow" | "spectral_arrow" => set.arrows,
            "experience_orb" => set.orbs,
            _ => false,
        };
        let at = event.draw.entity_transform().map(|t| t.position);
        if hidden || far(self.eye(), at, set.things) { Flow::Cancel } else { Flow::Continue }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_limit_hides_nothing() {
        let (eye, at) = (Some([0.0; 3]), Some([30.0, 0.0, 0.0]));
        assert!(!far(eye, at, 0.0) && !far(eye, at, 32.0) && far(eye, at, 28.0));
        assert!(!far(None, at, 1.0));
    }
}
