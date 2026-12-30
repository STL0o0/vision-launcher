//! Zoom on a key, scrolled closer, with a second slow one. A port of PolyZoom (Polyfrost,
//! GPL-3.0), whose settings and easing are Zoomify's (isXander).
mod zoom;

use mod_api::{
    CalculatePlayerTurnEvent, ClientHost, ClientTickPostEvent, ComputeFovEvent,
    ComputeHandFovEvent, Flow, Hooks,
    MouseScrollingEvent, Registrar, RegistrationContext, RenderFramePreEvent, RenderGuiPreEvent,
    SettingChangedEvent,
};
use vision_config::Page;

const ID: &str = "vision_zoom";
static PAGE: Page = Page::new(&zoom::ZOOM);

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

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let playing = host.playing();
        let held = ["key", "second_key"].map(|key| playing && host.is_down(ID, key));
        zoom::pressed(
            ["key", "second_key", "in_key", "out_key"].map(|key| host.consume_click(ID, key)),
        );
        zoom::tick(held);
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        PAGE.sync(host);
        zoom::frame(event.partial_tick);
    }

    fn mouse_scrolling(&self, _: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        let [across, up] = event.accumulated;
        let steps = if up == 0 { -across } else { up };
        if steps != 0 && zoom::scrolled(steps > 0) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn compute_fov(&self, _: &dyn ClientHost, event: &mut ComputeFovEvent) {
        event.degrees = (event.degrees / zoom::divisor()).max(1.0);
    }

    fn compute_hand_fov(&self, _: &dyn ClientHost, event: &mut ComputeHandFovEvent) {
        if zoom::ZOOM.get().hand {
            event.degrees = (event.degrees / zoom::divisor()).max(1.0);
        }
    }

    fn calculate_player_turn(&self, _: &dyn ClientHost, event: &mut CalculatePlayerTurnEvent) {
        // Minecraft's turn goes by the cube of the sensitivity (`d * 0.6 + 0.2`).
        let slower = zoom::turn_scale();
        if slower < 1.0 {
            let base = (event.mouse_sensitivity * 0.6 + 0.2) * slower.cbrt();
            event.mouse_sensitivity = (base - 0.2) / 0.6;
        }
        event.cinematic_camera_enabled |= zoom::cinematic();
    }

    fn render_gui_pre(&self, _: &dyn ClientHost, _: &mut RenderGuiPreEvent) -> Flow {
        if zoom::hides_hud() {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}
