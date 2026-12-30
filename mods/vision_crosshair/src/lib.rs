//! Your own crosshair, and another colour for enemies and friends. A port of PolyCrosshair
//! (Polyfrost, GPL-3.0).
use mod_api::{
    CameraType, ClientHost, CrosshairTarget, DrawContext, Flow, GuiLayerPreEvent, Hooks, Registrar,
    RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Colour, Opt, Page, choice, clock, settings};

choice! {
    pub enum Shape {
        Cross "cross" "Cross",
        T "t" "T, without the top",
        X "x" "Diagonal cross",
        Dot "dot" "Only the dot",
        Circle "circle" "Circle",
        Square "square" "Square",
    }
}

settings! {
    pub struct Crosshair in CROSSHAIR = ("vision_crosshair", "Crosshair", "", Category::Combat) {
        shape: Shape = Shape::Cross => Opt::dropdown("Shape", Shape::CHOICES),
        length: f32 = 4.0 => Opt::slider("Length", 0.5, 20.0).step(0.5),
        width: f32 = 1.0 => Opt::slider("Width", 0.5, 6.0).step(0.5),
        gap: f32 = 1.5 => Opt::slider("Gap", 0.0, 12.0).step(0.5).about("How far the lines are from the middle."),
        dot: bool = false => Opt::switch("Dot in the middle"),
        dot_size: f32 = 1.0 => Opt::slider("Size of the dot", 0.5, 6.0).step(0.5),
        outline: bool = true => Opt::switch("Outline").at("General", "Colours"),
        outline_colour: Colour = Colour::new(0xB000_0000) => Opt::colour("Outline colour")
            .at("General", "Colours").only_with("outline"),
        colour: Colour = Colour::WHITE => Opt::colour("Colour").at("General", "Colours"),
        enemies: bool = true => Opt::switch("Another colour on mobs and players").at("General", "Colours"),
        enemy_colour: Colour = Colour::new(0xFFFF_5555) => Opt::colour("Colour on them")
            .at("General", "Colours").only_with("enemies"),
        third: bool = false => Opt::switch("In third person too").at("General", "Where"),
        attack: bool = true => Opt::switch("Attack indicator").about("A bar under it until your next hit is at its full strength.")
            .at("General", "Where"),
    }
}
static PAGE: Page = Page::new(&CROSSHAIR);

type Quad = [[f32; 2]; 4];

/// A line of a `width` from `from` to `to`, `more` wider and longer on every side.
fn line(from: [f32; 2], to: [f32; 2], width: f32, more: f32) -> Quad {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let long = dx.hypot(dy).max(1e-6);
    let (dx, dy) = (dx / long, dy / long);
    let half = width / 2.0 + more;
    let (sx, sy) = (-dy * half, dx * half);
    let (from, to) = (
        [from[0] - dx * more, from[1] - dy * more],
        [to[0] + dx * more, to[1] + dy * more],
    );
    [
        [from[0] + sx, from[1] + sy],
        [from[0] - sx, from[1] - sy],
        [to[0] - sx, to[1] - sy],
        [to[0] + sx, to[1] + sy],
    ]
}

impl Crosshair {
    /// What it is made of round `[0, 0]`, `more` bigger on every side for the outline.
    fn quads(&self, more: f32) -> Vec<Quad> {
        let ways: &[[f32; 2]] = match self.shape {
            Shape::Cross => &[[0.0, 1.0], [1.0, 0.0], [-1.0, 0.0], [0.0, -1.0]],
            Shape::T => &[[0.0, 1.0], [1.0, 0.0], [-1.0, 0.0]],
            Shape::X => &[[0.7071, 0.7071], [-0.7071, 0.7071], [0.7071, -0.7071], [-0.7071, -0.7071]],
            _ => &[],
        };
        let (near, far) = (self.gap, self.gap + self.length);
        let mut out: Vec<Quad> = ways
            .iter()
            .map(|way| line(way.map(|w| w * near), way.map(|w| w * far), self.width, more))
            .collect();
        let sides = match self.shape {
            Shape::Circle => 32,
            Shape::Square => 4,
            _ => 0,
        };
        let turn = std::f32::consts::TAU / sides.max(1) as f32;
        let radius = if sides == 4 { far * std::f32::consts::SQRT_2 } else { far };
        for n in 0..sides {
            let at = |n: i32| {
                let (sin, cos) = ((n as f32 + 0.5) * turn).sin_cos();
                [cos * radius, sin * radius]
            };
            out.push(line(at(n), at(n + 1), self.width, more));
        }
        if self.dot || self.shape == Shape::Dot {
            let half = self.dot_size / 2.0;
            out.push(line([-half, 0.0], [half, 0.0], self.dot_size, more));
        }
        out
    }
}

fn draw(set: &Crosshair, ink: u32, draw: &mut dyn DrawContext) {
    let [w, h] = draw.size();
    let mut put = |quads: Vec<Quad>, argb: u32| {
        for quad in quads {
            draw.quad(quad.map(|[x, y]| [w / 2.0 + x, h / 2.0 + y]), argb);
        }
    };
    if set.outline {
        put(set.quads(0.5), set.outline_colour.now());
    }
    put(set.quads(0.0), ink);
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

    fn gui_layer_pre(&self, host: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if event.layer != "minecraft:crosshair" || host.debug_overlay_visible() {
            return Flow::Continue;
        }
        let set = CROSSHAIR.get();
        if !set.third && host.camera_type() != CameraType::FirstPerson {
            return Flow::Cancel;
        }
        let aimed = match host.crosshair_target() {
            Some(CrosshairTarget::Entity { entity, .. }) => {
                host.client_living_snapshot(entity).is_some()
            }
            _ => false,
        };
        let ink = if set.enemies && aimed { set.enemy_colour } else { set.colour }.now();
        draw(&set, ink, event.draw);
        let ready = host.local_attack_strength_scale(0.0).unwrap_or(1.0);
        if set.attack && ready < 1.0 {
            let [w, h] = event.draw.size();
            let (x, y) = (w / 2.0 - 8.0, h / 2.0 + set.gap + set.length + 4.0);
            event.draw.fill([x, y, 16.0, 1.5], 0x8000_0000);
            event.draw.fill([x, y, 16.0 * ready, 1.5], ink);
        }
        Flow::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cross_has_four_lines_and_the_outline_is_bigger() {
        let set = Crosshair::default();
        assert_eq!(set.quads(0.0).len(), 4);
        let most = |more| set.quads(more).iter().flatten().flatten().fold(0.0f32, |a, b| a.max(*b));
        assert!(most(0.5) > most(0.0));
        let dot = Crosshair { shape: Shape::Dot, ..set };
        assert_eq!(dot.quads(0.0).len(), 1);
    }
}
