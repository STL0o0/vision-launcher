//! The colours of the world: saturation, contrast, brightness and hue. A port of ColorSaturation
//! (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Hooks, Identifier, ModPostEffect, ModPostEffectsEvent, Registrar,
    RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, settings};

settings! {
    pub struct Colours in COLOURS = ("vision_color_saturation", "Color Saturation", "", Category::Render) {
        saturation: f32 = 1.5 => Opt::slider("Saturation", -1.0, 5.0).step(0.05)
            .about("1 is as it was and 0 is black and white. Below 0 the colours turn into their opposites."),
        contrast: f32 = 1.0 => Opt::slider("Contrast", 0.0, 2.0).step(0.05),
        brightness: f32 = 1.0 => Opt::slider("Brightness", 0.0, 2.0).step(0.05),
        hue: f32 = 0.0 => Opt::slider("Hue shift", -180.0, 180.0).step(1.0),
    }
}
static PAGE: Page = Page::new(&COLOURS);

impl Colours {
    /// What the shader takes; `None` when it would change nothing.
    fn grade(&self) -> Option<[f32; 4]> {
        let grade = [self.saturation, self.contrast, self.brightness, self.hue.to_radians()];
        let plain = [1.0, 1.0, 1.0, 0.0];
        let same = grade.iter().zip(plain).all(|(a, b)| (a - b).abs() < 1e-4);
        (!same).then_some(grade)
    }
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

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        PAGE.sync(host);
    }

    fn mod_post_effects(&self, _: &dyn ClientHost, event: &mut ModPostEffectsEvent<'_>) {
        if let Some(params) = COLOURS.get().grade()
            && let Ok(id) = Identifier::parse("vision_color_saturation:grade")
        {
            event.effects.push(ModPostEffect::new(id, params));
        }
    }
}
