//! Where Vision's Zoom (`vision_mods::zoom`) reaches the camera.
use super::Game;
use vision_client::mods::zoom;

impl Game<'_> {
    /// A frame begins `partial` into the tick: how close the view is.
    pub(in crate::game) fn vision_zoom_frame(&self, partial: f32) {
        zoom::frame(partial);
    }

    /// The wheel turned by `steps`. Whether the zoom took it.
    pub(in crate::game) fn vision_zoom_scrolls(&self, steps: [i32; 2]) -> bool {
        let up = if steps[1] == 0 { -steps[0] } else { steps[1] };
        up != 0 && zoom::scrolled(up > 0)
    }
}
