//! How much what you do widens or narrows the view. A port of FOVTweaks (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, ComputeFovModifierEvent, Hooks, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, settings};

settings! {
    pub struct Fov in FOV = ("vision_fov_changer", "FOV Changer", "", Category::Utility) {
        sprinting: f32 = 1.0 => Opt::slider("Sprinting", -5.0, 5.0).step(0.1)
            .about("1 is Minecraft's own, 0 is no change and below 0 is the other way."),
        flying: f32 = 1.0 => Opt::slider("Flying", -5.0, 5.0).step(0.1),
        bow: f32 = 1.0 => Opt::slider("Drawing a bow", -5.0, 5.0).step(0.1),
        speed: f32 = 1.0 => Opt::slider("Speed", -5.0, 5.0).step(0.1),
        slowness: f32 = 1.0 => Opt::slider("Slowness", -5.0, 5.0).step(0.1),
    }
}
static PAGE: Page = Page::new(&FOV);

/// What the player is doing.
#[derive(Clone, Copy, Debug, Default)]
struct Doing {
    flying: bool,
    sprinting: bool,
    /// The levels of the effects, from 1; 0 without them.
    speed: i32,
    slowness: i32,
    /// How many ticks a bow has been drawn.
    bow: Option<i32>,
}

impl Fov {
    fn modifier(&self, doing: &Doing) -> f32 {
        let mut by = 1.0;
        if doing.flying {
            by += 0.1 * self.flying;
        }
        if doing.sprinting {
            by += 0.15 * self.sprinting;
        }
        by += 0.1 * doing.speed as f32 * self.speed;
        by -= 0.075 * doing.slowness as f32 * self.slowness;
        if !by.is_finite() {
            by = 1.0;
        }
        if let Some(ticks) = doing.bow {
            let drawn = (ticks as f32 / 20.0).min(1.0);
            by *= 1.0 - drawn * drawn * 0.15 * self.bow;
        }
        by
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

    fn compute_fov_modifier(&self, host: &dyn ClientHost, event: &mut ComputeFovModifierEvent<'_>) {
        let mut doing = Doing {
            flying: event.player.flying,
            ..Doing::default()
        };
        if let Some((item, ticks)) = event.player.using {
            // The API has no name for the type of `item`, only its own word for each.
            match format!("{item:?}").as_str() {
                "Bow" => doing.bow = Some(ticks),
                // Looking through a spyglass stays Minecraft's.
                "Spyglass" => return,
                _ => {}
            }
        }
        let Some(me) = host.camera_entity() else {
            return;
        };
        doing.sprinting = me.is_sprinting(host) == Some(true);
        let effects = host
            .client_living_snapshot(me)
            .and_then(|living| living.effects);
        for effect in effects.unwrap_or_default() {
            match effect.id.id(host).as_str() {
                "minecraft:speed" => doing.speed = effect.amplifier + 1,
                "minecraft:slowness" => doing.slowness = effect.amplifier + 1,
                _ => {}
            }
        }
        event.modifier = FOV.get().modifier(&doing).clamp(0.1, 1.9);
    }
}
