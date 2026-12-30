//! What the mouse wheel does to the hotbar. A port of ScrollTweaks (Polyfrost, LGPL-3.0).
use mod_api::{
    ClientHost, Flow, Hooks, MouseScrollingEvent, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, settings};

settings! {
    pub struct Scrolling in SCROLLING = ("vision_hotbar_scrolling", "Hotbar Scrolling", "", Category::Utility) {
        off: bool = false => Opt::switch("Don't scroll").about("The wheel doesn't change your slot."),
        invert: bool = false => Opt::switch("The other way round").only_without("off"),
        stop: bool = false => Opt::switch("Stop at the ends")
            .about("Doesn't go from the last slot to the first or back.").only_without("off"),
    }
}
static PAGE: Page = Page::new(&SCROLLING);

/// The slot (0 to 8) a turn of the wheel by `steps` goes to from `slot`: up the wheel is down
/// the slots, one at a time.
fn go(set: &Scrolling, slot: u8, steps: i32) -> u8 {
    if set.off {
        return slot;
    }
    let way = if set.invert { -steps } else { steps }.signum();
    let to = i32::from(slot) - way;
    if set.stop && !(0..9).contains(&to) {
        slot
    } else {
        to.rem_euclid(9) as u8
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

    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        let [across, up] = event.accumulated;
        let steps = if up == 0 { -across } else { up };
        // A spectator's wheel is the speed they fly at.
        let (Some(slot), false) = (host.local_selected_slot(), steps == 0) else {
            return Flow::Continue;
        };
        let to = go(&SCROLLING.get(), slot, steps);
        if to != slot && host.select_hotbar_slot(to).is_err() {
            return Flow::Continue;
        }
        Flow::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_hold_and_the_way_turns() {
        let mut set = Scrolling { stop: true, ..Scrolling::default() };
        assert_eq!((go(&set, 0, 1), go(&set, 8, -1), go(&set, 4, 1)), (0, 8, 3));
        set.stop = false;
        assert_eq!((go(&set, 0, 1), go(&set, 8, -1)), (8, 0));
        set.invert = true;
        assert_eq!(go(&set, 4, 1), 5);
        set.off = true;
        assert_eq!(go(&set, 4, 1), 4);
    }
}
