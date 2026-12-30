//! Hitboxes in your own colours, for each kind of entity. A port of PolyHitbox (Polyfrost,
//! GPL-3.0).
use mod_api::{
    ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
    SubmitCustomGeometryEvent, WorldDepth, WorldLine,
};
use std::sync::atomic::{AtomicBool, Ordering};
use vision_config::{Category, Colour, Keybind, Opt, Page, clock, settings};

settings! {
    pub struct Hitboxes in HITBOXES = ("vision_hitboxes", "Hitboxes", "", Category::Combat) {
        toggle: Keybind = Keybind::none() => Opt::keys("Show or hide hitboxes"),
        width: f32 = 2.0 => Opt::slider("Line width", 0.5, 10.0).step(0.5),
        far: f32 = 48.0 => Opt::slider("Shown up to", 4.0, 128.0).step(4.0).about("In blocks."),
        eyes: bool = false => Opt::switch("Eye line").about("A line round the box where its eyes are."),
        players: bool = true => Opt::switch("Players").at("Kinds", "Players"),
        player_colour: Colour = Colour::new(0xFF40_5DFF) => Opt::colour("Colour of players")
            .at("Kinds", "Players").only_with("players"),
        mobs: bool = true => Opt::switch("Mobs and animals").at("Kinds", "Mobs"),
        mob_colour: Colour = Colour::WHITE => Opt::colour("Colour of mobs")
            .at("Kinds", "Mobs").only_with("mobs"),
        things: bool = false => Opt::switch("Items, arrows and the rest").at("Kinds", "Other things"),
        thing_colour: Colour = Colour::new(0xFFB0_BACC) => Opt::colour("Colour of the rest")
            .at("Kinds", "Other things").only_with("things"),
        target: Colour = Colour::new(0xFFFF_5555) => Opt::colour("Colour of what you aim at").at("Kinds", "Target"),
    }
}
static PAGE: Page = Page::new(&HITBOXES);

type V = [f64; 3];

/// The twelve edges of a box, by which end of each axis they go from and to.
fn edges([min, max]: [V; 2]) -> impl Iterator<Item = (V, V)> {
    let corner = move |n: usize| -> V {
        std::array::from_fn(|i| if n >> i & 1 == 0 { min[i] } else { max[i] })
    };
    (0..8).flat_map(move |from| {
        (0..3)
            .filter(move |axis| from >> axis & 1 == 0)
            .map(move |axis| (corner(from), corner(from | 1 << axis)))
    })
}

#[derive(Default)]
pub struct Mod {
    hidden: AtomicBool,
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
        if host.consume_click("vision_hitboxes", "toggle") {
            self.hidden.fetch_xor(true, Ordering::Relaxed);
        }
    }

    fn submit_custom_geometry(
        &self,
        host: &dyn ClientHost,
        event: &mut SubmitCustomGeometryEvent<'_>,
    ) {
        if self.hidden.load(Ordering::Relaxed) {
            return;
        }
        let set = HITBOXES.get();
        let me = host.camera_entity();
        let Some(level) = me.and_then(|me| me.level(host)) else {
            return;
        };
        let aimed = match host.crosshair_target() {
            Some(mod_api::CrosshairTarget::Entity { entity, .. }) => Some(entity),
            _ => None,
        };
        let eye = event.view.camera;
        let far = f64::from(set.far);
        let area = [eye.map(|c| c - far), eye.map(|c| c + far)];
        let mut lines = Vec::new();
        for entity in level.entities_in(host, area[0], area[1]).unwrap_or_default() {
            if Some(entity) == me {
                continue;
            }
            let kind = entity.kind(host).map(|k| k.id(host).to_string());
            let colour = if kind.as_deref() == Some("minecraft:player") {
                set.players.then_some(set.player_colour)
            } else if host.client_living_snapshot(entity).is_some() {
                set.mobs.then_some(set.mob_colour)
            } else {
                set.things.then_some(set.thing_colour)
            };
            let (Some(colour), Some(bounds)) = (colour, entity.bounding_box(host)) else {
                continue;
            };
            let ink = if Some(entity) == aimed { set.target } else { colour }.now();
            // The box moves with the ticks, what is drawn with the frames.
            let behind = 1.0 - f64::from(event.view.partial_tick);
            let moved = entity.velocity(host).unwrap_or_default();
            let off: V = std::array::from_fn(|i| -moved[i] * behind);
            let bounds = bounds.map(|p| std::array::from_fn(|i| p[i] + off[i]));
            let line = |(from, to)| WorldLine::new(from, to, ink, set.width, WorldDepth::Tested);
            lines.extend(edges(bounds).map(line));
            if set.eyes && let Some(height) = entity.eye_height(host) {
                let y = bounds[0][1] + height;
                let ring = [[bounds[0][0], y, bounds[0][2]], [bounds[1][0], y, bounds[1][2]]];
                lines.extend(edges(ring).filter(|(a, b)| a != b).map(line));
            }
        }
        let _ = event.draw.lines(&lines);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_twelve_edges() {
        let all: Vec<_> = edges([[0.0; 3], [1.0; 3]]).collect();
        assert_eq!(all.len(), 12);
        assert!(all.iter().all(|(a, b)| (0..3).filter(|i| a[*i] != b[*i]).count() == 1));
    }
}
