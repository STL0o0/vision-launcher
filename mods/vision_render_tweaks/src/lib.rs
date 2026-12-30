//! Things in the world that can be left out. A port of RenderTweaks (LGPL-3.0) and LegacyTweaks'
//! Clean Projectiles (Polyfrost). The steady night vision is from PolyPatcher's list of features.
use mod_api::{
    ClientHost, Flow, Hooks, HurtCameraEvent, NightVisionScaleEvent, Registrar,
    RegistrationContext, RenderFramePreEvent, RenderNonLivingPreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Tweaks in TWEAKS = ("vision_render_tweaks", "Render Tweaks", "", Category::Render) {
        lightning: bool = true => Opt::switch("Hide lightning bolts")
            .about("The bolt itself. The flash and the thunder stay."),
        clean: bool = true => Opt::switch("Clean projectiles")
            .about("Arrows, snowballs and what else is shot show 2 ticks later, so that they don't block your view."),
        shake: f32 = 100.0 => Opt::slider("Shaking when hurt", 0.0, 100.0).step(1.0)
            .about("How much the view tilts when something hurts you."),
        night: bool = true => Opt::switch("Steady night vision").about("It doesn't flash before its end."),
    }
}
static PAGE: Page = Page::new(&TWEAKS);

/// Whether an entity is something shot or thrown.
fn shot(kind: &str) -> bool {
    const KINDS: [&str; 12] = [
        "arrow", "spectral_arrow", "trident", "snowball", "egg", "ender_pearl", "potion",
        "splash_potion", "lingering_potion", "experience_bottle", "fireball", "small_fireball",
    ];
    KINDS.contains(&kind.strip_prefix("minecraft:").unwrap_or(kind))
}

#[derive(Default)]
pub struct Mod;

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
    }

    fn render_non_living_pre(
        &self,
        _: &dyn ClientHost,
        event: &mut RenderNonLivingPreEvent<'_>,
    ) -> Flow {
        let set = TWEAKS.get();
        let bolt = set.lightning && event.kind == "minecraft:lightning_bolt";
        if bolt || set.clean && event.entity.age < 2.0 && shot(event.kind) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn hurt_camera(&self, _: &dyn ClientHost, event: &mut HurtCameraEvent) -> Flow {
        event.strength *= f64::from(TWEAKS.get().shake) / 100.0;
        Flow::Continue
    }

    fn night_vision_scale(&self, _: &dyn ClientHost, event: &mut NightVisionScaleEvent) {
        if TWEAKS.get().night {
            event.scale = 1.0;
        }
    }
}
