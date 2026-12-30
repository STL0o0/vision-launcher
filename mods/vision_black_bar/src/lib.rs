//! A flat bar with a selection that slides, in place of the hotbar's picture. A port of REDACTION's
//! Black Bar (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, EquipmentSlot, Flow, GuiLayerPreEvent, Hooks, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use std::sync::Mutex;
use vision_config::{Category, Colour, Opt, Page, clock, settings};

settings! {
    pub struct Bar in BAR = ("vision_black_bar", "Black Bar", "", Category::Render) {
        colour: Colour = Colour::new(0x8000_0000) => Opt::colour("Bar colour"),
        wide: bool = true => Opt::switch("Across the screen").about("Off, the bar is as wide as the hotbar."),
        chosen: Colour = Colour::new(0x60FF_FFFF) => Opt::colour("Selection colour"),
        smooth: bool = true => Opt::switch("Smooth selection").about("The selection slides from slot to slot."),
        speed: f32 = 20.0 => Opt::slider("Sliding speed", 5.0, 60.0).step(1.0).only_with("smooth"),
        numbers: bool = false => Opt::switch("Slot numbers"),
        ink: Colour = Colour::new(0xB0FF_FFFF) => Opt::colour("Colour of numbers").only_with("numbers"),
    }
}
static PAGE: Page = Page::new(&BAR);

#[derive(Default)]
pub struct Mod {
    /// Where the selection is, in slots.
    at: Mutex<f32>,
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
        let set = BAR.get();
        let to = f32::from(host.local_selected_slot().unwrap_or(0));
        let mut at = self.at.lock().unwrap_or_else(|e| e.into_inner());
        let by = 1.0 - (-event.elapsed.as_secs_f32() * set.speed).exp();
        *at = if set.smooth && (to - *at).abs() > 0.005 { *at + (to - *at) * by } else { to };
    }

    fn gui_layer_pre(&self, host: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        // A spectator has another bar.
        let (true, Some(items)) = (event.layer == "minecraft:hotbar", host.local_inventory()) else {
            return Flow::Continue;
        };
        if host.local_player().is_some_and(|me| me.is_spectator(host) == Some(true)) {
            return Flow::Continue;
        }
        let set = BAR.get();
        let draw = &mut *event.draw;
        let [width, height] = draw.size();
        let left = (width / 2.0).floor() - 91.0;
        let top = height - 22.0;
        let bar = if set.wide { [0.0, top, width, 22.0] } else { [left, top, 182.0, 22.0] };
        draw.fill(bar, set.colour.now());
        let at = *self.at.lock().unwrap_or_else(|e| e.into_inner());
        draw.fill([left + 1.0 + at * 20.0, top, 20.0, 22.0], set.chosen.now());
        for (n, stack) in items.iter().take(9).enumerate() {
            let x = left + 3.0 + n as f32 * 20.0;
            if let Some(stack) = stack {
                draw.item_stack(stack, [x, top + 3.0], 16.0);
                draw.gui_draw_item_decorations_with(stack, [x, top + 3.0], None);
            }
            if set.numbers {
                draw.text_scaled(&(n + 1).to_string(), [x - 1.0, top + 1.0], set.ink.now(), true, 0.6);
            }
        }
        if let Some(stack) = host.local_equipment(EquipmentSlot::OffHand) {
            let x = left - 26.0;
            if !set.wide {
                draw.fill([x - 3.0, top, 22.0, 22.0], set.colour.now());
            }
            draw.item_stack(&stack, [x, top + 3.0], 16.0);
            draw.gui_draw_item_decorations_with(&stack, [x, top + 3.0], None);
        }
        Flow::Cancel
    }
}
