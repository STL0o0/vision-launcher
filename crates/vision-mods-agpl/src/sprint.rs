//! Toggle sprint and toggle sneak, a boost for flying, and a HUD that says which is on.
//!
//! PolySprint - Toggle sprint and sneak with a keybind. Copyright (C) 2023 Polyfrost,
//! AGPL-3.0-or-later; ported to Rust for Vision.
use std::sync::Mutex;
use vision_config::{Category, Keybind, Opt, keybind::Press, option::Choices, settings};
use vision_hud::{
    Content, Facts, Kind, Paper, Pen, Set, Widget, canvas::fade, facts::Moves, kind::Group, rows,
};

settings! {
    /// What the player wants of toggled sprinting and sneaking.
    pub struct Sprint in SPRINT = ("toggle_sprint", "Toggle Sprint",
        "Sprint and sneak with a single press, faster creative flight, and a HUD that says what is on.",
        Category::Combat, "on", icon = "lightning-01") {
        on: bool = false => Opt::switch("Enabled"),
        no_double_tap: bool = false => Opt::switch("Disable W-Tap Sprint")
            .about("Pressing forward twice doesn't start a sprint."),
        sprint: bool = false => Opt::switch("Toggle Sprint")
            .about("Press sprint once to keep sprinting. The same as Minecraft's own Sprint option in its controls.")
            .at("General", "Toggle Sprint"),
        always: bool = false => Opt::switch("Always Sprint")
            .at("General", "Toggle Sprint").needs("sprint"),
        sprint_key: bool = false => Opt::switch("Separate Keybind for Toggle Sprint")
            .about("The sprint key is then held as usual, and another one toggles.")
            .at("General", "Toggle Sprint").needs("sprint").only_without("always"),
        sprint_bind: Keybind = Keybind::none() => Opt::keys("Toggle Sprint Keybind")
            .at("General", "Toggle Sprint").needs("sprint").needs("sprint_key").only_without("always"),
        sprint_cancels: bool = false => Opt::switch("Sprint Key Cancels Toggle")
            .about("Your normal sprint key also untoggles sprinting.")
            .at("General", "Toggle Sprint").needs("sprint").needs("sprint_key").only_without("always"),
        sneak: bool = false => Opt::switch("Enable Toggle Sneak")
            .about("The same as Minecraft's own Sneak option in its controls.")
            .at("General", "Toggle Sneak"),
        sneak_key: bool = false => Opt::switch("Separate Keybind for Toggle Sneak")
            .about("The sneak key is then held as usual, and another one toggles.")
            .at("General", "Toggle Sneak").needs("sneak"),
        sneak_bind: Keybind = Keybind::none() => Opt::keys("Toggle Sneak Keybind")
            .at("General", "Toggle Sneak").needs("sneak").needs("sneak_key"),
        sneak_cancels: bool = false => Opt::switch("Sneak Key Cancels Toggle")
            .about("Your normal sneak key also untoggles sneaking.")
            .at("General", "Toggle Sneak").needs("sneak").needs("sneak_key"),
        flying_text: bool = true => Opt::switch("Show Sprint Text while Flying")
            .at("General", "Flying"),
        fly_unsneaks: bool = true => Opt::switch("Unsneak on Flight Start")
            .at("General", "Flying"),
        fly_boost: bool = false => Opt::switch("Fly Boost")
            .about("Holding sprint while you fly in creative mode makes you faster. Off on Hypixel, whose anticheat minds it, but in Housing.")
            .at("General", "Flying"),
        fly_amount: f32 = 4.0 => Opt::slider("Fly Boost Amount", 1.0, 10.0).step(1.0).unit("x")
            .at("General", "Flying").needs("fly_boost"),
        /// Which is on now; it stays over a restart.
        sprint_on: bool = false => Opt::switch("Sprinting").internal(),
        sneak_on: bool = false => Opt::switch("Sneaking").internal(),
    }
}

/// The two controls that can be toggled, in the order the game keeps them.
pub const SNEAK: usize = 0;
pub const SPRINT_KEY: usize = 1;

impl Sprint {
    /// Whether the control is toggled rather than held.
    fn toggles(&self, which: usize) -> bool {
        self.on && [self.sneak, self.sprint][which]
    }
    fn state(&self, which: usize) -> bool {
        [self.sneak_on, self.sprint_on || self.always][which]
    }
    /// Whether another key than the control's own toggles it.
    fn separate(&self, which: usize) -> bool {
        [self.sneak_key, self.sprint_key][which]
    }
    fn cancels(&self, which: usize) -> bool {
        [self.sneak_cancels, self.sprint_cancels][which]
    }
    fn flip(&mut self, which: usize) {
        match which {
            SNEAK => self.sneak_on = !self.sneak_on,
            _ if self.always => {}
            _ => self.sprint_on = !self.sprint_on,
        }
    }
}

/// The player as the toggles see them.
#[derive(Clone, Copy, Debug, Default)]
pub struct Moment {
    /// The sneak and the sprint key are down, whatever the game makes of it.
    pub down: [bool; 2],
    /// No menu is open.
    pub playing: bool,
    pub flying: bool,
    pub creative: bool,
    /// The server allows no boost.
    pub no_boost: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Toggler {
    last: [bool; 2],
    flew: bool,
    held: [bool; 2],
    now: Moment,
    /// The options of the game as they were last seen; none while the mod is off.
    options: Option<[bool; 2]>,
    /// Whether the mod was on when it was last looked at.
    was_on: Option<bool>,
}

static TOGGLER: Mutex<Toggler> = Mutex::new(Toggler {
    last: [false; 2],
    flew: false,
    held: [false; 2],
    now: Moment {
        down: [false; 2],
        playing: false,
        flying: false,
        creative: false,
        no_boost: false,
    },
    options: None,
    was_on: None,
});

impl Toggler {
    /// Holding sprint makes the flying player faster instead of toggling anything.
    fn boost_ready(&self, s: &Sprint) -> bool {
        s.on && s.fly_boost && !self.now.no_boost && self.now.flying && self.now.creative
    }
    fn boosts(&self, s: &Sprint) -> bool {
        self.boost_ready(s) && self.now.down[SPRINT_KEY]
    }

    /// Takes in what the keys are now, and flips what was pressed.
    fn input(&mut self, s: &mut Sprint, now: Moment) {
        self.now = now;
        if !s.on || !now.playing {
            (self.last, self.held) = (now.down, [false; 2]);
            return;
        }
        if now.flying != self.flew {
            self.flew = now.flying;
            if now.flying && s.sneak_on && s.fly_unsneaks {
                s.sneak_on = false;
            }
        }
        for which in [SPRINT_KEY, SNEAK] {
            let pressed = now.down[which] && !self.last[which];
            let own = !s.separate(which) || s.cancels(which) && s.state(which);
            let boosting = which == SPRINT_KEY && self.boost_ready(s);
            if pressed && s.toggles(which) && own && !boosting {
                s.flip(which);
            }
            let holds = !s.toggles(which) || s.separate(which);
            self.held[which] = holds && now.down[which];
        }
        self.last = now.down;
    }

    /// Whether the control counts as held; none when it is the game's to say.
    fn wants(&self, s: &Sprint, which: usize) -> Option<bool> {
        s.toggles(which).then(|| {
            self.now.playing && (s.state(which) || s.separate(which) && self.now.down[which])
        })
    }
}

fn toggler<T>(what: impl FnOnce(&mut Toggler) -> T) -> T {
    what(&mut TOGGLER.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Keeps Minecraft's own toggle options (sneak, sprint) and the mod's the same while it is on:
/// whichever changed last counts. Returns what the game's options have to be, when they are not.
///
/// Turning the mod on is enough to toggle sprint: it needs no second switch. Turning it off takes
/// the game's options back too, or the keys would go on toggling.
pub fn options(game: [bool; 2]) -> Option<[bool; 2]> {
    let s = SPRINT.get();
    toggler(|t| {
        let was_on = t.was_on.replace(s.on);
        if !s.on {
            t.options = None;
            return (was_on == Some(true) && game != [false; 2]).then_some([false; 2]);
        }
        let mut own = [s.sneak, s.sprint];
        if was_on == Some(false) {
            own = [own[0] || game[0], own[1] || game[1]];
            if own == [false; 2] {
                own[SPRINT_KEY] = true;
            }
        } else if t.options.is_none_or(|last| last != game) {
            // At the start the game's options count: other launchers and mods know those.
            own = game;
        }
        // Left on from another day with nothing to do, it is there to toggle sprint.
        if was_on.is_none() && own == [false; 2] && !s.fly_boost && !s.no_double_tap {
            own[SPRINT_KEY] = true;
        }
        if own != [s.sneak, s.sprint] {
            SPRINT.change(|s| [s.sneak, s.sprint] = own);
        }
        t.options = Some(own);
        (own != game).then_some(own)
    })
}

/// Tells the toggles how the keys and the player are: at each key and each tick. What comes back
/// for sneaking and sprinting is what the control has to be held as, if the mod has a say in it.
pub fn update(now: Moment) -> [Option<bool>; 2] {
    let before = SPRINT.get();
    let mut s = Sprint::clone(&before);
    let wants = toggler(|t| {
        t.input(&mut s, now);
        [t.wants(&s, SNEAK), t.wants(&s, SPRINT_KEY)]
    });
    if s != *before {
        SPRINT.change(|now| (now.sneak_on, now.sprint_on) = (s.sneak_on, s.sprint_on));
    }
    wants
}

pub(crate) fn pressed(press: &Press) {
    if !toggler(|t| t.now.playing) {
        return;
    }
    let s = SPRINT.get();
    for (which, bind) in [(SNEAK, &s.sneak_bind), (SPRINT_KEY, &s.sprint_bind)] {
        if s.toggles(which) && s.separate(which) && press.completes(bind) {
            SPRINT.change(|s| s.flip(which));
        }
    }
}

/// How much faster the player flies now; none when they fly as ever.
pub fn boost() -> Option<f32> {
    let s = SPRINT.get();
    toggler(|t| t.boosts(&s)).then_some(s.fly_amount)
}

/// Whether pressing forward twice must not start a sprint.
pub fn no_double_tap() -> bool {
    let s = SPRINT.get();
    s.on && s.no_double_tap
}

const MODES: Choices = &[("text", "Text"), ("icons", "Icons")];

/// The HUD line "[Sprinting (toggled)]".
pub static STATE: Kind = Kind::new(
    (
        "sprint_state",
        "Sprint State",
        Group::Player,
        "lightning-01",
    ),
    "Whether you sprint, sneak, fly or ride, and whether you hold the key or toggled it.",
    || {
        let text = |title| {
            Opt::text(title)
                .at("General", "Texts")
                .only_if("mode", &["text"])
        };
        rows![
            "mode": Opt::dropdown("Display Mode", MODES) => "text",
            "descend_held": text("Descending Held Text") => "Descending (key held)",
            "descend_on": text("Descending Toggled Text") => "Descending (toggled)",
            "descend": text("Descending Text") => "Descending (vanilla)",
            "fly": text("Flying Text") => "Flying",
            "boost": text("Fly Boost Text") => "x boost",
            "ride": text("Riding Text") => "Riding",
            "sneak_held": text("Sneak Held Text") => "Sneaking (key held)",
            "sneak_on": text("Sneak Toggle Text") => "Sneaking (toggled)",
            "sneak": text("Sneaking Text") => "Sneaking (vanilla)",
            "sprint_held": text("Sprint Held Text") => "Sprinting (key held)",
            "sprint_on": text("Sprint Toggle Text") => "Sprinting (toggled)",
            "sprint": text("Sprinting Text") => "Sprinting (vanilla)",
        ]
    },
    || Box::new(StateHud::default()),
)
.affix("", "")
.bracketed()
.tags(&["toggle", "sneak", "fly", "crouch"]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Icon {
    Sprint,
    Sneak,
    Fly,
}

const SNEAK_ICON: [u8; 8] = [0x00, 0x18, 0x18, 0x7E, 0x18, 0x3C, 0x42, 0x66];
const FLY_ICON: [u8; 8] = [0x18, 0x3C, 0x7E, 0xDB, 0x18, 0x18, 0x18, 0x18];

#[derive(Default)]
struct StateHud {
    icons: Vec<Icon>,
}

/// What the HUD goes by.
struct Look<'a> {
    s: &'a Sprint,
    t: Toggler,
    moves: Moves,
}

impl Look<'_> {
    /// The toggle is on and the player plays.
    fn on(&self, which: usize) -> bool {
        self.t.now.playing && self.s.toggles(which) && self.s.state(which)
    }
    fn descends(&self) -> bool {
        self.moves.sneaking && !self.moves.jump
    }
    fn sprints_in_flight(&self) -> bool {
        self.moves.sprinting && self.s.flying_text
    }

    /// `held`, `toggled` or the game's own doing.
    fn how<'k>(&self, which: usize, [held, on, vanilla]: [&'k str; 3]) -> &'k str {
        if self.t.held[which] {
            held
        } else if self.s.toggles(which) && self.s.state(which) {
            on
        } else {
            vanilla
        }
    }

    fn text(&self, set: Set) -> String {
        let sprint = || set.text(self.how(SPRINT_KEY, ["sprint_held", "sprint_on", "sprint"]));
        if self.moves.flying {
            if self.descends() {
                let how = self.how(SNEAK, ["descend_held", "descend_on", "descend"]);
                return set.text(how).into();
            }
            let mut text = set.text("fly").to_owned();
            if self.sprints_in_flight() {
                let sprint = sprint();
                if !text.is_empty() && !sprint.is_empty() {
                    text.push_str(" + ");
                }
                text.push_str(sprint);
            }
            if self.t.boosts(self.s) {
                let much = (self.s.fly_amount * 100.0).round() / 100.0;
                let gap = if text.is_empty() { "" } else { " " };
                text = format!("{text}{gap}{much}{}", set.text("boost"));
            }
            text
        } else if self.moves.riding {
            set.text("ride").into()
        } else if self.moves.sneaking || self.on(SNEAK) {
            set.text(self.how(SNEAK, ["sneak_held", "sneak_on", "sneak"]))
                .into()
        } else if self.moves.sprinting || self.on(SPRINT_KEY) {
            sprint().into()
        } else {
            String::new()
        }
    }

    fn icons(&self) -> Vec<Icon> {
        let some = |of: &[(bool, Icon)]| of.iter().filter(|i| i.0).map(|i| i.1).collect();
        if self.moves.flying {
            if self.descends() {
                vec![Icon::Fly, Icon::Sneak]
            } else {
                some(&[(true, Icon::Fly), (self.sprints_in_flight(), Icon::Sprint)])
            }
        } else if self.moves.riding {
            Vec::new()
        } else {
            some(&[
                (self.moves.sprinting || self.on(SPRINT_KEY), Icon::Sprint),
                (self.moves.sneaking || self.on(SNEAK), Icon::Sneak),
            ])
        }
    }
}

/// An icon's side and what is between two of them, in GUI pixels at the usual text size.
const ICON: f32 = 18.0;
const GAP: f32 = 2.0;

impl Widget for StateHud {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let s = SPRINT.get();
        let look = Look {
            s: &s,
            t: toggler(|t| *t),
            moves: facts.moves,
        };
        // A boost has no icon: then the text says it.
        let icons = set.is("mode", "icons")
            && !(facts.moves.flying && look.t.boosts(&s) && !look.descends());
        if icons {
            self.icons = if facts.example {
                vec![Icon::Sprint]
            } else {
                look.icons()
            };
            if !self.icons.is_empty() {
                let (n, by) = (self.icons.len() as f32, pen.look.text_scale);
                return Content::Own((n * ICON + (n - 1.0) * GAP) * by, ICON * by);
            }
        }
        let text = if facts.example {
            set.text("sprint_on").into()
        } else {
            look.text(set)
        };
        if text.is_empty() {
            Content::Nothing
        } else {
            Content::value(text)
        }
    }

    fn draw(&mut self, _: Set, _: &Facts, paper: &mut Paper, _: (f32, f32)) {
        let (by, ink) = (paper.look.text_scale, paper.look.ink);
        for (i, icon) in self.icons.iter().enumerate() {
            let x = i as f32 * (ICON + GAP) * by;
            let dots = match icon {
                Icon::Sprint => {
                    let white = fade(0xFFFF_FFFF, (ink >> 24) as f32 / 255.0);
                    let whole = [0.0, 0.0, 1.0, 1.0];
                    let side = ICON * by;
                    paper.canvas.picture(
                        "gui/sprites/mob_effect/speed",
                        whole,
                        [x, 0.0, side, side],
                        white,
                    );
                    continue;
                }
                Icon::Sneak => SNEAK_ICON,
                Icon::Fly => FLY_ICON,
            };
            let mut dotted = |by_x: f32, ink: u32| {
                for (row, bits) in dots.iter().enumerate() {
                    for column in (0..8).filter(|c| bits >> (7 - c) & 1 == 1) {
                        let left = x + (by_x + column as f32 * 2.0) * by;
                        let top = (by_x + row as f32 * 2.0) * by;
                        paper.canvas.rect([left, top, 2.0 * by, 2.0 * by], 0.0, ink);
                    }
                }
            };
            if paper.look.shadow.is_some() {
                dotted(2.0, (ink & 0xFC_FCFC) >> 2 | ink & 0xFF00_0000);
            }
            dotted(1.0, ink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(down: [bool; 2]) -> Moment {
        Moment {
            down,
            playing: true,
            ..Moment::default()
        }
    }
    fn on() -> Sprint {
        Sprint {
            on: true,
            ..Sprint::default()
        }
    }
    const NONE: [bool; 2] = [false; 2];
    const CTRL: [bool; 2] = [false, true];
    const SHIFT: [bool; 2] = [true, false];

    #[test]
    fn a_press_toggles_and_a_menu_pauses_it() {
        let (mut t, mut s) = (
            Toggler::default(),
            Sprint {
                sprint: true,
                ..on()
            },
        );
        assert_eq!(t.wants(&Sprint::default(), SPRINT_KEY), None);
        for (now, on) in [
            (NONE, false),
            (CTRL, true),
            (CTRL, true),
            (NONE, true),
            (CTRL, false),
            (NONE, false),
            (CTRL, true),
        ] {
            t.input(&mut s, playing(now));
            assert_eq!(t.wants(&s, SPRINT_KEY), Some(on));
        }
        // Behind a menu nothing is held, and a key let go there counts as nothing.
        t.input(
            &mut s,
            Moment {
                down: CTRL,
                ..Moment::default()
            },
        );
        assert_eq!(t.wants(&s, SPRINT_KEY), Some(false));
        t.input(&mut s, playing(CTRL));
        assert_eq!(t.wants(&s, SPRINT_KEY), Some(true));
        assert!(s.sprint_on);
    }

    #[test]
    fn with_a_key_of_its_own_the_control_is_held_as_ever() {
        let (mut t, mut s) = (
            Toggler::default(),
            Sprint {
                sneak: true,
                sneak_key: true,
                ..on()
            },
        );
        t.input(&mut s, playing(SHIFT));
        assert!(!s.sneak_on && t.held[SNEAK]);
        assert_eq!(t.wants(&s, SNEAK), Some(true));
        t.input(&mut s, playing(NONE));
        assert_eq!(t.wants(&s, SNEAK), Some(false));
        // And may end what the other key began.
        (s.sneak_on, s.sneak_cancels) = (true, true);
        t.input(&mut s, playing(SHIFT));
        assert!(!s.sneak_on);
        t.input(&mut s, playing(NONE));
        t.input(&mut s, playing(SHIFT));
        assert!(!s.sneak_on);
    }

    #[test]
    fn always_sprinting_is_not_toggled_off() {
        let (mut t, mut s) = (
            Toggler::default(),
            Sprint {
                sprint: true,
                always: true,
                ..on()
            },
        );
        t.input(&mut s, playing(CTRL));
        assert_eq!(t.wants(&s, SPRINT_KEY), Some(true));
        assert!(!s.sprint_on);
    }

    #[test]
    fn flying_ends_a_toggled_sneak_and_boosts_with_sprint() {
        let (mut t, mut s) = (
            Toggler::default(),
            Sprint {
                sneak: true,
                sneak_on: true,
                sprint: true,
                fly_boost: true,
                ..on()
            },
        );
        let fly = |down| Moment {
            flying: true,
            creative: true,
            ..playing(down)
        };
        t.input(&mut s, fly(NONE));
        assert!(!s.sneak_on && !t.boosts(&s));
        t.input(&mut s, fly(CTRL));
        // The key boosts, so it toggles nothing.
        assert!(t.boosts(&s) && !s.sprint_on);
        t.input(
            &mut s,
            Moment {
                no_boost: true,
                ..fly(CTRL)
            },
        );
        assert!(!t.boosts(&s));
    }

    fn says(s: &Sprint, t: Toggler, moves: Moves) -> (String, Vec<Icon>) {
        let look = Look { s, t, moves };
        (look.text(Set(STATE.start())), look.icons())
    }

    #[test]
    fn the_hud_says_how() {
        let mut s = Sprint {
            sprint: true,
            ..on()
        };
        let mut t = Toggler {
            now: playing(NONE),
            ..Toggler::default()
        };
        assert_eq!(says(&s, t, Moves::default()), (String::new(), vec![]));
        let sprinting = Moves {
            sprinting: true,
            ..Moves::default()
        };
        assert_eq!(says(&s, t, sprinting).0, "Sprinting (vanilla)");
        s.sprint_on = true;
        // Said before the player moves, too.
        assert_eq!(
            says(&s, t, Moves::default()),
            ("Sprinting (toggled)".into(), vec![Icon::Sprint])
        );
        t.held = CTRL;
        assert_eq!(says(&s, t, sprinting).0, "Sprinting (key held)");
        t.held = NONE;
        let flying = Moves {
            flying: true,
            ..sprinting
        };
        assert_eq!(says(&s, t, flying).0, "Flying + Sprinting (toggled)");
        s.fly_boost = true;
        t.now = Moment {
            flying: true,
            creative: true,
            ..playing(CTRL)
        };
        assert_eq!(
            says(&s, t, flying).0,
            "Flying + Sprinting (toggled) 4x boost"
        );
        let down = Moves {
            sneaking: true,
            ..flying
        };
        assert_eq!(
            says(&s, t, down),
            ("Descending (vanilla)".into(), vec![Icon::Fly, Icon::Sneak])
        );
        let riding = Moves {
            riding: true,
            ..sprinting
        };
        assert_eq!(says(&s, t, riding), ("Riding".into(), vec![]));
    }

    #[test]
    fn the_games_options_and_the_mods_are_one() {
        // Off: the game's options are the game's.
        assert_eq!(options([false, true]), None);
        assert!(!SPRINT.get().sprint);
        assert_eq!(options([false, false]), None);
        // The mod's own switch is all it takes.
        SPRINT.change(|s| s.on = true);
        assert_eq!(options([false, false]), Some([false, true]));
        assert!(SPRINT.get().sprint);
        assert_eq!(options([false, true]), None);
        SPRINT.change(|s| s.sneak = true);
        assert_eq!(options([false, true]), Some([true, true]));
        assert_eq!(options([true, true]), None);
        // Changed among the game's controls.
        assert_eq!(options([true, false]), None);
        assert!(SPRINT.get().sneak && !SPRINT.get().sprint);
        // Off again gives the keys back, and on again brings back what was chosen.
        SPRINT.change(|s| s.on = false);
        assert_eq!(options([true, false]), Some([false, false]));
        assert_eq!(options([false, false]), None);
        SPRINT.change(|s| s.on = true);
        assert_eq!(options([false, false]), Some([true, false]));
        // Left on from another day with nothing to do, it toggles sprint, until that is taken off.
        SPRINT.change(|s| *s = on());
        toggler(|t| *t = Toggler::default());
        assert_eq!(options([false, false]), Some([false, true]));
        assert_eq!(options([false, true]), None);
        SPRINT.change(|s| s.sprint = false);
        assert_eq!(options([false, true]), Some([false, false]));
        assert_eq!(options([false, false]), None);
        SPRINT.change(|s| *s = Sprint::default());
    }
}
