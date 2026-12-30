//! Third person while you hold a key, from as far away as you like, and no front view in the way.
//! A port of Behind You (isXander and Polyfrost, GPL-3.0).
use mod_api::{
    CameraDistanceEvent, CameraType, CameraTypeCycleEvent, ClientHost, Hooks, Registrar,
    RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
};
use std::sync::Mutex;
use vision_config::{Category, Keybind, Opt, Page, clock, settings};

const ID: &str = "vision_camera_views";

settings! {
    pub struct Views in VIEWS = ("vision_camera_views", "Camera Views", "", Category::Render) {
        back: Keybind = Keybind::none() => Opt::keys("View from behind"),
        front: Keybind = Keybind::none() => Opt::keys("View from the front"),
        hold: bool = true => Opt::switch("Only while held").about("Off, a press changes the view and the next one brings it back."),
        no_front: bool = false => Opt::switch("Minecraft's key skips the front"),
        far_back: f32 = 4.0 => Opt::slider("Distance from behind", 1.0, 16.0).step(0.5).about("In blocks. Minecraft's is 4."),
        far_front: f32 = 4.0 => Opt::slider("Distance from the front", 1.0, 16.0).step(0.5),
        glide: bool = true => Opt::switch("Glide out").about("The camera moves away from your head instead of jumping."),
    }
}
static PAGE: Page = Page::new(&VIEWS);

/// The seconds the camera takes to get there.
const GLIDE: f32 = 0.3;

#[derive(Default)]
struct State {
    held: [bool; 2],
    /// The view a key brought, and the one to go back to.
    from: Option<(CameraType, CameraType)>,
    shown: Option<CameraType>,
    out: f32,
}

impl State {
    /// Takes in the keys; the view to change to, if any.
    fn keys(&mut self, now: CameraType, held: [bool; 2], hold: bool) -> Option<CameraType> {
        let before = std::mem::replace(&mut self.held, held);
        // Something else changed the view in the meantime.
        if self.from.is_some_and(|(view, _)| view != now) {
            self.from = None;
        }
        for (n, view) in [CameraType::ThirdPersonBack, CameraType::ThirdPersonFront].into_iter().enumerate() {
            let ours = self.from.filter(|(brought, _)| *brought == view);
            if held[n] && !before[n] {
                if let Some((_, back)) = ours {
                    self.from = None;
                    return Some(back);
                }
                let back = self.from.map_or(now, |(_, back)| back);
                self.from = Some((view, back));
                return Some(view);
            }
            if hold && before[n] && !held[n] && let Some((_, back)) = ours {
                self.from = None;
                return Some(back);
            }
        }
        None
    }
}

#[derive(Default)]
pub struct Mod {
    state: Mutex<State>,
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
        let playing = host.playing() && host.current_screen().is_none();
        let held = ["back", "front"].map(|key| playing && host.is_down(ID, key));
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let now = host.camera_type();
        if let Some(view) = state.keys(now, held, VIEWS.get().hold) {
            host.set_camera_type(view);
        }
        let now = host.camera_type();
        if state.shown.replace(now) != Some(now) {
            state.out = 0.0;
        }
        state.out = (state.out + event.elapsed.as_secs_f32() / GLIDE).min(1.0);
    }

    fn camera_type_cycle(&self, _: &mut dyn ClientHost, event: &mut CameraTypeCycleEvent<'_>) {
        if VIEWS.get().no_front && *event.next == CameraType::ThirdPersonFront {
            *event.next = CameraType::FirstPerson;
        }
    }

    fn camera_distance(&self, _: &dyn ClientHost, event: &mut CameraDistanceEvent<'_>) {
        let set = VIEWS.get();
        let far = if event.mirrored { set.far_front } else { set.far_back };
        let out = self.state.lock().unwrap_or_else(|e| e.into_inner()).out;
        let eased = if set.glide { 1.0 - (1.0 - out).powi(3) } else { 1.0 };
        // What the player's size and mount add to Minecraft's four blocks stays.
        event.distance *= far / 4.0 * eased.max(0.05);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CameraType::{FirstPerson as First, ThirdPersonBack as Back, ThirdPersonFront as Front};

    #[test]
    fn a_held_key_shows_you_and_lets_go() {
        let mut s = State::default();
        assert_eq!(s.keys(First, [true, false], true), Some(Back));
        assert_eq!(s.keys(Back, [true, false], true), None);
        assert_eq!(s.keys(Back, [true, true], true), Some(Front));
        assert_eq!(s.keys(Front, [false, true], true), None);
        assert_eq!(s.keys(Front, [false, false], true), Some(First));
    }

    #[test]
    fn a_pressed_key_stays_until_the_next() {
        let mut s = State::default();
        assert_eq!(s.keys(First, [true, false], false), Some(Back));
        assert_eq!(s.keys(Back, [false, false], false), None);
        assert_eq!(s.keys(Back, [true, false], false), Some(First));
    }
}
