//! Vision's built-in mods: each a module with its settings (`settings!`) and what it works out from
//! them. They are ports of Polyfrost's client mods (`docs/vision-ports.md`); the game asks them at
//! the places the originals mixed into, and none of them reaches into the game.
#![forbid(unsafe_code)]

pub mod apple_skin;
pub mod black_bar;
pub mod block_overlay;
pub mod capes;
pub mod chat;
pub mod chat_tweaks;
pub mod color_saturation;
pub mod confirm_disconnect;
pub mod crash;
pub mod crosshair;
pub mod crystal_optimizer;
pub mod damage_tint;
pub mod emoji;
pub mod exploit_preventer;
pub mod fov;
pub mod fullbright;
pub mod glint;
pub mod hand;
pub mod hitboxes;
pub mod horse_info;
pub mod inventory_move;
pub mod looking;
pub mod tnt_counter;
pub mod hypixel;
pub mod keys;
mod mix;
pub mod motion_blur;
pub mod nametags;
pub mod nick_hider;
pub mod old;
pub mod particles;
pub mod sensitivity;
pub mod shield_fixes;
pub mod skin_layers;
pub mod slow;
pub mod smart_search;
pub mod snow;
pub mod sounds;
pub mod team_colors;
pub mod time_changer;
pub mod schematics;
pub mod trails;
pub mod tweaks;
pub mod views;
pub mod voice_chat;
pub mod watermark;
pub mod waypoints;
pub mod weather_changer;
pub mod zoom;

pub use mix::Mix;

use tweaks::{
    dropped_items::DROPPED_ITEMS, fps_limiter::FPS_LIMITER, mount_opacity::MOUNT_OPACITY,
    numerals::NUMERALS, overlays::OVERLAYS, render_tweaks::RENDER_TWEAKS, screens::BETTER_SCREENS,
    scrolling::HOTBAR_SCROLLING, steady_view::STEADY_VIEW,
};
use vision_config::Module;

/// What Hypixel doesn't allow, or may not: whatever shows or does more than Minecraft itself. None of
/// these can be on there. `minimap` is a widget of the HUD.
pub const NOT_ON_HYPIXEL: &[&str] = &[
    "freelook",
    "freecam",
    "inventory_move",
    "crystal_optimizer",
    "horse_info",
    "schematics",
    "minimap",
];

/// What may not be allowed on Hypixel either: the player decides, and is told.
pub const UNSURE_ON_HYPIXEL: &[&str] = &["tnt_counter"];

pub const WARNING: &str = "Hypixel may not allow this. Use it there at your own risk.";

/// Every mod with settings here, in the order the list has them.
pub fn modules() -> Vec<&'static dyn Module> {
    vec![
        &crosshair::CROSSHAIR,
        &hitboxes::HITBOXES,
        &block_overlay::BLOCK_OVERLAY,
        &nametags::NAMETAGS,
        &team_colors::TEAM_COLORS,
        &skin_layers::SKIN_LAYERS,
        &capes::CAPES,
        &damage_tint::DAMAGE_TINT,
        &glint::GLINT,
        &particles::PARTICLES,
        &trails::TRAILS,
        &schematics::SCHEMATICS,
        &color_saturation::COLOR_SATURATION,
        &motion_blur::MOTION_BLUR,
        &time_changer::TIME_CHANGER,
        &weather_changer::WEATHER_CHANGER,
        &fullbright::FULL_BRIGHT,
        &zoom::ZOOM,
        &views::VIEWS,
        &old::OLD_ANIMATIONS,
        &fov::FOV_CHANGER,
        &hand::HAND_VIEW,
        &black_bar::BLACK_BAR,
        &snow::SNOW,
        &sounds::SOUNDS,
        &chat::BETTER_CHAT,
        &chat_tweaks::CHAT_TWEAKS,
        &voice_chat::VOICE_CHAT,
        &emoji::CHAT_EMOJI,
        &nick_hider::NICK_HIDER,
        &hypixel::HYPIXEL,
        &BETTER_SCREENS,
        &HOTBAR_SCROLLING,
        &NUMERALS,
        &STEADY_VIEW,
        &DROPPED_ITEMS,
        &MOUNT_OPACITY,
        &OVERLAYS,
        &watermark::WATERMARK,
        &RENDER_TWEAKS,
        &FPS_LIMITER,
        &tweaks::low_latency::LOW_LATENCY,
        &slow::SLOW_MODS,
        &smart_search::SMART_SEARCH,
        &tweaks::entity_limits::ENTITY_LIMITS,
        &crash::CRASH_SCREEN,
        &apple_skin::APPLE_SKIN,
        &horse_info::HORSE_INFO,
        &tnt_counter::TNT_COUNTER,
        &waypoints::WAYPOINTS,
        &looking::FREELOOK,
        &looking::FREECAM,
        &inventory_move::INVENTORY_MOVE,
        &shield_fixes::SHIELD_FIXES,
        &crystal_optimizer::CRYSTAL_OPTIMIZER,
        &exploit_preventer::EXPLOIT_PREVENTER,
        &confirm_disconnect::CONFIRM_DISCONNECT,
    ]
}

/// A frame begins: what the mods change of how the game draws, for the engine to read.
pub fn frame() {
    keys::seen();
    tweaks::render_tweaks::frame();
    tweaks::overlays::frame();
    tweaks::entity_limits::frame();
    chat_tweaks::frame();
    emoji::frame();
    old::frame();
    horizon_hooks::look::update(|look| {
        damage_tint::dress(look);
        glint::dress(look);
        color_saturation::dress(look);
        motion_blur::dress(look);
        time_changer::dress(look);
        weather_changer::dress(look);
        fullbright::dress(look);
    });
}

/// A key went down in the game: whether a mod took it for its own.
pub fn pressed(press: &vision_config::keybind::Press<'_>) -> bool {
    zoom::pressed(press);
    chat::pressed(press);
    hitboxes::pressed(press)
}

/// What the button `key` of the mod `module` does. Whether it is one of these mods'.
pub fn press(module: &str, key: &str) -> bool {
    use crosshair::{CROSSHAIR, Which};
    match (module, Which::of(key)) {
        ("glint", _) => glint::press(key),
        ("time_changer", _) => time_changer::press(key),
        ("particles", _) => particles::press(key),
        ("schematics", _) => schematics::press(key),
        ("zoom", _) => zoom::press(key),
        ("nick_hider", _) => nick_hider::press(key),
        ("old_animations", _) => old::press(key),
        ("better_chat", _) => chat::press(key),
        ("smart_search", _) => smart_search::press(key),
        ("chat_tweaks", _) => chat_tweaks::press(key),
        ("crosshair", Some(which)) if key.ends_with("_copy") => {
            CROSSHAIR.change(|c| c.copy_normal(which));
            true
        }
        _ => false,
    }
}
