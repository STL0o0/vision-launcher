//! Where Vision's built-in mods (`crates/vision-mods`, `crates/vision-mods-agpl`) reach the game:
//! what they are told of it, and what the game takes from them. The mods themselves work nothing
//! out here.
use super::{Game, Screen, vision_hub::with};
use std::cell::Cell;
use vision_client::{sprint, vision_hud::facts::Moves};
use winit::{event::WindowEvent, keyboard::KeyCode};

thread_local! {
    /// The mod made the player fly faster, and has to end it.
    static BOOSTED: Cell<bool> = const { Cell::new(false) };
}

/// The game's names for the controls `sprint` toggles, in its order.
const TOGGLED: [(&str, KeyCode); 2] = [
    ("key.sneak", KeyCode::ShiftLeft),
    ("key.sprint", KeyCode::ControlLeft),
];

impl Game<'_> {
    /// Whether the key a control is bound to is down, whatever is open and whatever the game
    /// makes of it.
    pub(super) fn vision_key_down(&self, control: &str) -> bool {
        with(|v| v.holds(self.settings.keys.get(control)))
    }

    /// The server is one of Hypixel's.
    pub(in crate::game) fn vision_hypixel(&self) -> bool {
        let address = self.last_server.address().unwrap_or_default();
        let host = address
            .split(':')
            .next()
            .unwrap_or_default()
            .trim_end_matches('.');
        let host = host.to_ascii_lowercase();
        self.server_joined().is_some() && (host == "hypixel.net" || host.ends_with(".hypixel.net"))
    }

    /// A window event was heard: the mods that go by keys look at them.
    pub(super) fn vision_input(&mut self, event: &WindowEvent) {
        if matches!(
            event,
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. }
        ) {
            self.vision_toggles();
            use winit::event::ElementState::Pressed;
            let pressed = match event {
                WindowEvent::KeyboardInput { event, .. } => event.state == Pressed && !event.repeat,
                WindowEvent::MouseInput { state, .. } => *state == Pressed,
                _ => false,
            };
            self.vision_hypixel_input(pressed);
        }
    }

    /// A key of the automation socket, which sends no window event.
    pub(in crate::game) fn vision_agent_key(&mut self, key: KeyCode, down: bool) {
        if let Some(name) = horizon_client::keybinds::key_name(key) {
            with(|v| v.hold(name, down));
            self.vision_toggles();
        }
    }

    fn vision_moment(&self) -> sprint::Moment {
        sprint::Moment {
            down: TOGGLED.map(|(control, _)| self.vision_key_down(control)),
            playing: self.screen == Screen::Playing
                && self.player.is_some()
                && !self.dialog_open()
                && !self.replay.playing(),
            flying: self.player.as_ref().is_some_and(|p| p.flying),
            creative: self.instabuild(),
            no_boost: self.vision_hypixel(),
        }
    }

    /// Sneak and sprint as Toggle Sprint has them.
    fn vision_toggles(&mut self) {
        if self.options.split_guest || self.options.benchmark.is_some() {
            return;
        }
        let game = [self.settings.toggle_crouch, self.settings.toggle_sprint];
        if let Some(own) = sprint::options(game) {
            [self.settings.toggle_crouch, self.settings.toggle_sprint] = own;
            self.settings.save(&Self::options_path());
        }
        let moment = self.vision_moment();
        let wants = sprint::update(moment);
        if !moment.playing {
            // The game lets go of its toggles behind a menu itself.
            return;
        }
        for (slot, wanted) in wants.into_iter().enumerate() {
            let Some(wanted) = wanted else { continue };
            // A controller or a mod may hold the control too.
            let wanted = wanted || self.vision_held_elsewhere(slot, TOGGLED[slot].0);
            self.toggles.0[slot].is_down = wanted;
            self.sync_toggle(slot);
        }
    }

    /// Before the player's tick reads the controls.
    pub(in crate::game) fn vision_before_player(&mut self) {
        self.vision_toggles();
        let boost = sprint::boost();
        let climbs = |g: &Self, control| f64::from(u8::from(g.vision_key_down(control)));
        let up = climbs(self, "key.jump") - f64::from(u8::from(self.toggles.is_down(0)));
        let Some(player) = &mut self.player else {
            return;
        };
        if sprint::no_double_tap() {
            player.sprint_input.trigger_time = 0;
        }
        /// The speed creative players fly at.
        const FLYING: f32 = 0.05;
        match boost {
            Some(by) => {
                player.flying_speed = FLYING * by;
                player.velocity.y += up * 0.15 * f64::from(by);
                BOOSTED.set(true);
            }
            None if BOOSTED.take() => player.flying_speed = FLYING,
            None => {}
        }
    }

    pub(super) fn vision_moves(&self) -> Moves {
        let Some(player) = &self.player else {
            return Moves::default();
        };
        Moves {
            sneaking: player.shift_key_down,
            sprinting: player.sprinting,
            flying: player.flying,
            riding: self.riding.is_some(),
            jump: self.vision_key_down("key.jump"),
        }
    }
}
