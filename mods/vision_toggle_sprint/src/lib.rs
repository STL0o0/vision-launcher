//! Sprint and sneak with a single press, and a line that says which is on.
//!
//! PolySprint - Toggle sprint and sneak with a keybind. Copyright (C) 2023 Polyfrost,
//! AGPL-3.0-or-later; ported to Rust for Vision.
use mod_api::{
    ClientHost, GuiRenderPostEvent, Hooks, MovementInputEvent, Registrar, RegistrationContext,
    RenderFramePreEvent, SettingChangedEvent,
};
use std::sync::Mutex;
use vision_config::{Category, Colour, Opt, Page, choice, clock, settings};

choice! {
    pub enum Corner {
        BottomLeft "bottom_left" "Bottom left",
        BottomRight "bottom_right" "Bottom right",
        TopLeft "top_left" "Top left",
        TopRight "top_right" "Top right",
    }
}

settings! {
    pub struct Sprint in SPRINT = ("vision_toggle_sprint", "Toggle Sprint", "", Category::Combat) {
        sprint: bool = false => Opt::switch("Toggle Sprint").about("Press sprint once to keep sprinting. Some servers don't allow it."),
        always: bool = false => Opt::switch("Always Sprint").only_with("sprint"),
        sneak: bool = false => Opt::switch("Toggle Sneak").about("Press sneak once to keep sneaking."),
        fly_unsneaks: bool = true => Opt::switch("Unsneak on Flight Start").only_with("sneak"),
        show: bool = true => Opt::switch("Say which is on").at("General", "Text"),
        corner: Corner = Corner::BottomLeft => Opt::dropdown("Where", Corner::CHOICES)
            .at("General", "Text").only_with("show"),
        colour: Colour = Colour::WHITE => Opt::solid("Colour").at("General", "Text").only_with("show"),
    }
}
static PAGE: Page = Page::new(&SPRINT);

/// Which is on, and what was held when it was last looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Toggled {
    sprint: bool,
    sneak: bool,
    held: [bool; 2],
    flew: bool,
}

impl Toggled {
    /// Takes in the sprint and the sneak key as they are held now, and flips what was pressed.
    fn look(&mut self, set: &Sprint, held: [bool; 2], flying: bool) {
        let pressed = [held[0] && !self.held[0], held[1] && !self.held[1]];
        self.held = held;
        self.sprint = set.sprint && (set.always || self.sprint ^ pressed[0]);
        // In flight, sneaking is how the player comes down: held, as ever.
        self.sneak = set.sneak && (self.sneak ^ (pressed[1] && !flying));
        if flying && !self.flew && set.fly_unsneaks {
            self.sneak = false;
        }
        self.flew = flying;
    }

    fn text(&self, flying: bool) -> Option<&'static str> {
        match (self.sneak && !flying, self.sprint) {
            (true, _) => Some("[Sneaking (toggled)]"),
            (_, true) => Some("[Sprinting (toggled)]"),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct Mod {
    toggled: Mutex<Toggled>,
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
    }

    fn movement_input(&self, host: &dyn ClientHost, event: &mut MovementInputEvent) {
        let set = SPRINT.get();
        let flying = host.local_is_flying();
        let mut toggled = self.toggled.lock().unwrap_or_else(|e| e.into_inner());
        if host.playing() {
            toggled.look(&set, [event.sprint, event.sneak], flying);
        }
        event.sprint |= toggled.sprint;
        event.sneak |= toggled.sneak && !flying;
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        let set = SPRINT.get();
        if !set.show || event.gui_hidden || !host.playing() {
            return;
        }
        let toggled = *self.toggled.lock().unwrap_or_else(|e| e.into_inner());
        let Some(text) = toggled.text(host.local_is_flying()) else {
            return;
        };
        let [width, height] = event.batch.size();
        let right = width - event.batch.text_width(text) - 4.0;
        let at = match set.corner {
            Corner::BottomLeft => [4.0, height - 12.0],
            Corner::BottomRight => [right, height - 12.0],
            Corner::TopLeft => [4.0, 4.0],
            Corner::TopRight => [right, 4.0],
        };
        event.batch.text(text, at, set.colour.now(), true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_press_sprints_until_the_next() {
        let set = Sprint { sprint: true, sneak: true, ..Sprint::default() };
        let mut t = Toggled::default();
        t.look(&set, [true, false], false);
        t.look(&set, [false, false], false);
        assert!(t.sprint);
        t.look(&set, [true, true], false);
        assert!(!t.sprint && t.sneak);
        t.look(&set, [false, false], true);
        assert!(!t.sneak, "it ends in flight");
    }
}
