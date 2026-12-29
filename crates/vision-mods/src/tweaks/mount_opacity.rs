//! See through what you ride. A port of MountOpacity (Polyfrost, LGPL-3.0), which has horses and
//! pigs; the mounts Minecraft got since share one more setting.
use vision_config::{Category, Opt, settings};

settings! {
    pub struct MountOpacity in MOUNT_OPACITY = ("mount_opacity", "Mount Opacity",
        "Makes the animal you ride see-through, so that you see what is before you.",
        Category::Render, "enabled", icon = "droplet") {
        enabled: bool = false => Opt::switch("Enabled"),
        horse: f32 = 50.0 => Opt::slider("Horse", 0.0, 100.0).step(1.0).unit("%").about("Donkeys and mules too.").needs("enabled"),
        pig: f32 = 50.0 => Opt::slider("Pig", 0.0, 100.0).step(1.0).unit("%").needs("enabled"),
        other: f32 = 100.0 => Opt::slider("Everything else", 0.0, 100.0).step(1.0).unit("%")
            .about("Camels, striders, llamas and so on.").needs("enabled"),
    }
}

pub fn active() -> bool {
    MOUNT_OPACITY.get().enabled
}

/// How much of the ridden `kind` (`minecraft:horse`) is seen, 0 to 1.
pub fn opacity(kind: &str) -> f32 {
    let set = MOUNT_OPACITY.get();
    let percent = match kind.strip_prefix("minecraft:").unwrap_or(kind) {
        _ if !set.enabled => 100.0,
        "horse" | "donkey" | "mule" | "skeleton_horse" | "zombie_horse" => set.horse,
        "pig" => set.pig,
        _ => set.other,
    };
    (percent / 100.0).clamp(0.0, 1.0)
}
