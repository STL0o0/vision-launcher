//! Things in the world and the text that can be left out. A port of RenderTweaks (LGPL-3.0),
//! LegacyTweaks' Clean Projectiles and Easeify's text shadow (Polyfrost).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct RenderTweaks in RENDER_TWEAKS = ("render_tweaks", "Render Tweaks",
        "Leaves out lightning bolts, the fishing line, projectiles in your face or the shadow under text.",
        Category::Render, "enabled", icon = "eye-off") {
        enabled: bool = false => Opt::switch("Enabled"),
        no_lightning: bool = false => Opt::switch("Hide lightning bolts")
            .about("The bolt itself. The flash and the thunder stay.").needs("enabled"),
        no_line: bool = false => Opt::switch("Hide the fishing line").needs("enabled"),
        clean: bool = false => Opt::switch("Clean projectiles")
            .about("Arrows, snowballs and what else is shot show 2 ticks later, so that they don't block your view.").needs("enabled"),
        no_shadow: bool = false => Opt::switch("No text shadow")
            .about("Leaves out the shadow under all of Minecraft's text.").needs("enabled"),
    }
}

pub fn lightning() -> bool {
    let set = RENDER_TWEAKS.get();
    !(set.enabled && set.no_lightning)
}

pub fn fishing_line() -> bool {
    let set = RENDER_TWEAKS.get();
    !(set.enabled && set.no_line)
}

/// The age in ticks from which a projectile is drawn.
pub fn projectiles_from() -> u32 {
    let set = RENDER_TWEAKS.get();
    if set.enabled && set.clean { 2 } else { 0 }
}

pub(crate) fn frame() {
    let set = RENDER_TWEAKS.get();
    horizon_client_render::vision::text_shadows(!(set.enabled && set.no_shadow));
}
