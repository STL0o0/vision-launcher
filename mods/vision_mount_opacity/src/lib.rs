//! See through what you ride. A port of MountOpacity (Polyfrost, LGPL-3.0), which has horses and
//! pigs; the mounts Minecraft got since share one more setting.
use mod_api::{
    CameraType, ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent,
    RenderLivingTintEvent, SettingChangedEvent,
};
use std::sync::atomic::{AtomicU32, Ordering};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Opacity in OPACITY = ("vision_mount_opacity", "Mount Opacity", "", Category::Render) {
        horse: f32 = 50.0 => Opt::slider("Horse", 0.0, 100.0).step(1.0).about("Donkeys and mules too."),
        pig: f32 = 50.0 => Opt::slider("Pig", 0.0, 100.0).step(1.0),
        other: f32 = 100.0 => Opt::slider("Everything else", 0.0, 100.0).step(1.0)
            .about("Camels, striders, llamas and so on."),
    }
}
static PAGE: Page = Page::new(&OPACITY);
const NONE: u32 = u32::MAX;

/// How much of the ridden `kind` (`minecraft:horse`) is seen, in percent.
fn percent(set: &Opacity, kind: &str) -> f32 {
    match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        "horse" | "donkey" | "mule" | "skeleton_horse" | "zombie_horse" => set.horse,
        "pig" => set.pig,
        _ => set.other,
    }
}

pub struct Mod {
    /// The network id of what the player rides, in first person.
    ridden: AtomicU32,
}

impl Default for Mod {
    fn default() -> Self {
        Self { ridden: AtomicU32::new(NONE) }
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
        let ridden = host
            .camera_entity()
            .filter(|_| host.camera_type() == CameraType::FirstPerson)
            .and_then(|me| me.vehicle(host))
            .map(|mount| mount.id());
        self.ridden.store(ridden.unwrap_or(NONE), Ordering::Relaxed);
    }

    fn render_living_tint(&self, _: &dyn ClientHost, event: &mut RenderLivingTintEvent<'_>) {
        if event.entity.id == self.ridden.load(Ordering::Relaxed) {
            let seen = percent(&OPACITY.get(), event.entity.kind) / 100.0;
            let alpha = ((event.tint >> 24) as f32 * seen).round() as u32;
            event.tint = event.tint & 0xFF_FFFF | alpha << 24;
        }
    }
}
