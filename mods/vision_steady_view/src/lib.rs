//! A calmer picture: how much the view tilts when you are hurt, rolls and shakes. Written for
//! Vision, after the options of ShakeTweaks (Polyfrost, GPL-3.0).
use mod_api::{
    CameraShakeEvent, ClientHost, Flow, Hooks, HurtCameraEvent, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Steady in STEADY = ("vision_steady_view", "Steady View", "", Category::Render) {
        hurt: f32 = 0.0 => Opt::slider("Tilt when hurt", 0.0, 100.0).step(5.0)
            .about("How much of Minecraft's tilt is left. 0 keeps the view level."),
        straight: bool = true => Opt::switch("Always the same way")
            .about("The tilt doesn't show where the hit came from."),
        shake: f32 = 0.0 => Opt::slider("Shakes of other mods", 0.0, 100.0).step(5.0),
    }
}
static PAGE: Page = Page::new(&STEADY);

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

    fn hurt_camera(&self, _: &dyn ClientHost, event: &mut HurtCameraEvent) -> Flow {
        let set = STEADY.get();
        if set.hurt <= 0.0 {
            return Flow::Cancel;
        }
        event.strength *= f64::from(set.hurt / 100.0);
        if set.straight {
            event.hurt_dir = 0.0;
        }
        Flow::Continue
    }

    #[listener(priority = -1000)]
    fn camera_shake(&self, _: &dyn ClientHost, event: &mut CameraShakeEvent<'_>) {
        let left = STEADY.get().shake / 100.0;
        let shake = &mut *event.shake;
        shake.pitch *= left;
        shake.yaw *= left;
        shake.roll *= left;
        shake.offset = shake.offset.map(|by| by * left);
    }
}
