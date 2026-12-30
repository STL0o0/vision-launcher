//! How your hands and what they hold are seen: their field of view, size and place. A port of
//! REDACTION's hand options (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, ComputeHandFovEvent, Flow, Hand, Hooks, Registrar, RegistrationContext,
    RenderFramePreEvent, RenderHandEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct HandView in HAND_VIEW = ("vision_hand_view", "Hand View", "", Category::Render) {
        fov: f32 = 70.0 => Opt::slider("Hand FOV", 10.0, 170.0).step(1.0)
            .about("Minecraft's is 70. The more, the smaller your hands."),
        size: f32 = 100.0 => Opt::slider("Size", 25.0, 200.0).step(5.0),
        apart: f32 = 0.0 => Opt::slider("To the side", -0.5, 0.5).step(0.02).at("General", "Place")
            .about("Away from the middle, for both hands."),
        up: f32 = 0.0 => Opt::slider("Up", -0.5, 0.5).step(0.02).at("General", "Place"),
        near: f32 = 0.0 => Opt::slider("Nearer", -0.5, 0.5).step(0.02).at("General", "Place"),
        roll: f32 = 0.0 => Opt::slider("Turned", -45.0, 45.0).step(1.0).at("General", "Place"),
        off_hand: bool = true => Opt::switch("Show the off hand"),
    }
}
static PAGE: Page = Page::new(&HAND_VIEW);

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

    fn compute_hand_fov(&self, _: &dyn ClientHost, event: &mut ComputeHandFovEvent) {
        event.degrees = (event.degrees / 70.0 * HAND_VIEW.get().fov).clamp(1.0, 179.0);
    }

    fn render_hand(&self, _: &dyn ClientHost, event: &mut RenderHandEvent<'_, '_>) -> Flow {
        let set = HAND_VIEW.get();
        let off = event.render.hand == Hand::Off;
        if off && !set.off_hand {
            return Flow::Cancel;
        }
        let side = if off { -1.0 } else { 1.0 };
        let hand = &mut *event.render;
        for (at, by) in hand.translation.iter_mut().zip([side * set.apart, set.up, set.near]) {
            *at += by;
        }
        hand.rotation[2] -= side * set.roll;
        hand.scale *= set.size / 100.0;
        Flow::Continue
    }
}
