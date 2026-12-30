//! What covers the screen while you burn or dive. A port of Easeify's overlay options (Polyfrost,
//! LGPL-3.0), and how see-through they are, from PolyPatcher's list of features.
use mod_api::{
    BlockScreenEffect, CameraOverlay, CameraOverlayPreEvent, ClientHost,
    ExtractBlockScreenEffectEvent, Flow, Hooks, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Overlays in OVERLAYS = ("vision_overlays", "Overlays", "", Category::Render) {
        fire: bool = false => Opt::switch("Fire").about("The flames on your screen while you burn."),
        water: bool = false => Opt::switch("Water").about("The water over your eyes."),
        block: bool = true => Opt::switch("Blocks").about("What you see with your head in a block."),
        pumpkin: f32 = 100.0 => Opt::slider("Pumpkin opacity", 0.0, 100.0).step(1.0)
            .about("The edges you see with a carved pumpkin on."),
        snow: f32 = 100.0 => Opt::slider("Powder snow opacity", 0.0, 100.0).step(1.0),
        portal: f32 = 100.0 => Opt::slider("Portal opacity", 0.0, 100.0).step(1.0),
        vignette: f32 = 100.0 => Opt::slider("Vignette opacity", 0.0, 100.0).step(1.0)
            .about("The darkening towards the edges of the screen."),
    }
}
static PAGE: Page = Page::new(&OVERLAYS);

fn kept(keep: bool) -> Flow {
    if keep { Flow::Continue } else { Flow::Cancel }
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

    fn extract_block_screen_effect(
        &self,
        _: &dyn ClientHost,
        event: &mut ExtractBlockScreenEffectEvent,
    ) -> Flow {
        let set = OVERLAYS.get();
        kept(match event.effect {
            BlockScreenEffect::Fire => set.fire,
            BlockScreenEffect::Water => set.water,
            BlockScreenEffect::Block => set.block,
        })
    }

    fn camera_overlay_pre(&self, _: &dyn ClientHost, event: &mut CameraOverlayPreEvent<'_>) -> Flow {
        let set = OVERLAYS.get();
        let seen = match event.overlay {
            CameraOverlay::Equipment => set.pumpkin,
            CameraOverlay::PowderSnow => set.snow,
            CameraOverlay::Portal => set.portal,
            CameraOverlay::Vignette => set.vignette,
            _ => return Flow::Continue,
        };
        event.alpha *= seen / 100.0;
        kept(seen > 0.0)
    }
}
