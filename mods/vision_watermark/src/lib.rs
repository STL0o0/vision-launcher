//! Your name, or any words, in a corner of the screen: for videos and screenshots. After
//! PolyPlus's watermark (Polyfrost, GPL-3.0).
use mod_api::{ClientHost, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent};
use vision_config::{Category, Colour, Opt, Page, choice, clock, settings};

choice! {
    pub enum Spot {
        TopLeft "top_left" "Top left",
        TopRight "top_right" "Top right",
        BottomLeft "bottom_left" "Bottom left",
        BottomRight "bottom_right" "Bottom right",
        Middle "middle" "Middle",
    }
}

settings! {
    pub struct Watermark in WATERMARK = ("vision_watermark", "Watermark", "", Category::Render) {
        words: String = "VISION".into() => Opt::text("Words"),
        spot: Spot = Spot::BottomRight => Opt::dropdown("Position", Spot::CHOICES),
        size: f32 = 100.0 => Opt::slider("Size", 50.0, 400.0).step(10.0),
        x: f32 = 6.0 => Opt::slider("From the side", 0.0, 200.0).step(1.0),
        y: f32 = 6.0 => Opt::slider("From the top or bottom", 0.0, 200.0).step(1.0),
        colour: Colour = Colour::new(0x80FF_FFFF) => Opt::colour("Colour"),
        shadow: bool = true => Opt::switch("Shadow"),
        menus: bool = true => Opt::switch("In menus too"),
    }
}
static PAGE: Page = Page::new(&WATERMARK);

/// Where words of `size` go in `room`.
fn place(spot: Spot, room: [f32; 2], size: [f32; 2], off: [f32; 2]) -> [f32; 2] {
    let end = [room[0] - size[0] - off[0], room[1] - size[1] - off[1]];
    match spot {
        Spot::TopLeft => off,
        Spot::TopRight => [end[0], off[1]],
        Spot::BottomLeft => [off[0], end[1]],
        Spot::BottomRight => end,
        Spot::Middle => [(room[0] - size[0]) / 2.0, (room[1] - size[1]) / 2.0],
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

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        let set = WATERMARK.get();
        if !set.menus && host.current_screen().is_some() {
            return;
        }
        let scale = set.size / 100.0;
        let size = [event.batch.text_width(&set.words) * scale, 8.0 * scale];
        let at = place(set.spot, event.batch.size(), size, [set.x, set.y]);
        event.batch.text_scaled(&set.words, at, set.colour.now(), set.shadow, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_keeps_to_its_corner() {
        let at = |spot| place(spot, [200.0, 100.0], [40.0, 10.0], [6.0, 4.0]);
        assert_eq!(at(Spot::TopLeft), [6.0, 4.0]);
        assert_eq!(at(Spot::BottomRight), [154.0, 86.0]);
        assert_eq!(at(Spot::Middle), [80.0, 45.0]);
    }
}
