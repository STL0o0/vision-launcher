//! The views from behind and in front: keys of their own, a glide between them, and how far and
//! how wide they are. A port of BehindYouV3 (Polyfrost, GPL-3.0).
use crate::keys;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use vision_config::{Category, Opt, choice, keybind::Keybind, settings};

choice! {
    pub enum Mode {
        Hold "hold" "Hold",
        Toggle "toggle" "Toggle",
    }
}
choice! {
    pub enum When {
        Never "never" "Never",
        Entering "entering" "When entering it",
        Returning "returning" "When returning to first person",
        Always "always" "Always",
    }
}

settings! {
    pub struct Views in VIEWS = ("views", "Camera Views",
        "Look behind you or at your face with a key of its own, gliding there.",
        Category::Utility, "enabled", icon = "camera") {
        enabled: bool = false => Opt::switch("Enabled"),
        back_key: Keybind = Keybind::none() => Opt::keys("View from behind").at("General", "Keys").needs("enabled"),
        back_mode: Mode = Mode::Hold => Opt::radio("What it does", Mode::CHOICES).at("General", "Keys").needs("enabled"),
        front_key: Keybind = Keybind::none() => Opt::keys("View from the front").at("General", "Keys").needs("enabled"),
        front_mode: Mode = Mode::Hold => Opt::radio("What it does", Mode::CHOICES).at("General", "Keys").needs("enabled"),
        f5: bool = false => Opt::switch("Minecraft's key too")
            .about("F5 glides as well, with the distances and views below.").at("General", "Keys").needs("enabled"),

        glide: bool = true => Opt::switch("Glide").at("General", "Gliding").needs("enabled"),
        glide_time: f32 = 0.4 => Opt::slider("Glide for", 0.1, 2.0).step(0.1).unit("s").at("General", "Gliding").needs("enabled").only_with("glide"),
        glide_back: When = When::Always => Opt::dropdown("From behind", When::CHOICES).at("General", "Gliding").needs("enabled").only_with("glide"),
        glide_front: When = When::Always => Opt::dropdown("From the front", When::CHOICES).at("General", "Gliding").needs("enabled").only_with("glide"),

        fov: bool = true => Opt::switch("Fields of view of their own").at("General", "Field of view").needs("enabled"),
        fov_back: f32 = 90.0 => Opt::slider("From behind", 30.0, 110.0).step(1.0).unit("°").at("General", "Field of view").needs("enabled").only_with("fov"),
        fov_front: f32 = 90.0 => Opt::slider("From the front", 30.0, 110.0).step(1.0).unit("°").at("General", "Field of view").needs("enabled").only_with("fov"),

        far_back: f32 = 4.0 => Opt::slider("From behind", 1.0, 4.0).step(0.1).unit(" blocks").at("General", "Distance").needs("enabled"),
        far_front: f32 = 4.0 => Opt::slider("From the front", 1.0, 4.0).step(0.1).unit(" blocks").at("General", "Distance").needs("enabled"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    First,
    Back,
    Front,
}

/// A value on its way: fast at first, and as fast as it was when it turns round.
#[derive(Clone, Copy)]
struct Glide {
    from: f32,
    to: f32,
    time: f32,
    /// How far along it is, 1 once it is there.
    t: f32,
    extra: f32,
}

impl Glide {
    /// How steep the curve starts.
    const START: f32 = 4.0;
    const fn still(at: f32) -> Self {
        Self {
            from: at,
            to: at,
            time: 0.4,
            t: 1.0,
            extra: 0.0,
        }
    }
    fn done(&self) -> bool {
        self.t >= 1.0
    }
    fn value(&self) -> f32 {
        if self.done() {
            return self.to;
        }
        let left = 1.0 - self.t;
        self.from
            + (self.to - self.from) * (1.0 - left.powi(4))
            + self.extra * self.t * left.powi(3)
    }
    fn pass(&mut self, dt: f32) {
        self.t = (self.t + dt / self.time.max(0.001)).min(1.0);
    }
    fn set(&mut self, to: f32) {
        *self = Self {
            time: self.time,
            ..Self::still(to)
        };
    }
    fn turn(&mut self, to: f32) {
        let left = 1.0 - self.t;
        let speed = (self.to - self.from) * Self::START * left.powi(3)
            + self.extra * left * left * (1.0 - 4.0 * self.t);
        let from = self.value();
        *self = Self {
            from,
            to,
            time: self.time,
            t: 0.0,
            extra: if speed == 0.0 {
                0.0
            } else {
                speed - (to - from) * Self::START
            },
        };
    }
}

/// How near the end of its way back the camera goes into the head.
const ARRIVED: f32 = 0.8;
const VANILLA_FAR: f32 = 4.0;

#[derive(Clone, Copy)]
struct State {
    far: Glide,
    fov: Glide,
    managed: Option<View>,
    /// Gliding back into the first person, and still outside.
    returning: bool,
    before: View,
    shown: f32,
    held: [bool; 2],
    last: Option<Instant>,
}
static STATE: Mutex<State> = Mutex::new(State::NEW);

/// The game's view and field of view now.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub view: View,
    pub fov: f32,
}

impl State {
    const NEW: Self = Self {
        far: Glide::still(0.0),
        fov: Glide::still(70.0),
        managed: None,
        returning: false,
        before: View::First,
        shown: 0.0,
        held: [false; 2],
        last: None,
    };

    /// The view as the player means it: the first person while the camera is on its way back.
    fn active(&self, now: Now) -> View {
        if self.returning {
            View::First
        } else {
            now.view
        }
    }
    fn arrived(&self) -> bool {
        self.far.done() || (self.far.value() - self.far.to).abs() <= ARRIVED
    }

    /// Goes to `view`; the view the game has to have for it, if that changes.
    fn go(&mut self, s: &Views, now: Now, view: View) -> Option<View> {
        let from = self.active(now);
        if from == view {
            return None;
        }
        if self.managed.is_none() {
            self.far.set(if from == View::First {
                0.0
            } else {
                VANILLA_FAR
            });
            self.fov.set(now.fov);
        }
        self.far.time = s.glide_time;
        self.fov.time = s.glide_time;
        let (far, fov) = match view {
            View::First => (0.0, now.fov),
            View::Back => (s.far_back, s.fov_back),
            View::Front => (s.far_front, s.fov_front),
        };
        let returns = view == View::First;
        let when = match if returns { from } else { view } {
            View::Front => s.glide_front,
            _ => s.glide_back,
        };
        let glides = s.glide
            && match when {
                When::Never => false,
                When::Entering => !returns,
                When::Returning => returns,
                When::Always => true,
            };
        if glides && from != View::First && !returns {
            // Round to the other side.
            self.far.set(0.3);
        }
        if glides {
            self.far.turn(far);
        } else {
            self.far.set(far);
        }
        match (s.fov, glides) {
            (true, true) => self.fov.turn(fov),
            (true, false) => self.fov.set(fov),
            (false, _) => self.fov.set(now.fov),
        }
        self.before = now.view;
        self.managed = Some(view);
        self.returning = glides && returns;
        (!self.returning).then_some(view)
    }

    /// The camera's settings changed while it is out there.
    fn follow(&mut self, s: &Views, now: Now) {
        let (far, fov) = match self.managed {
            Some(View::Back) => (s.far_back, s.fov_back),
            Some(View::Front) => (s.far_front, s.fov_front),
            _ => return,
        };
        if self.far.to != far {
            self.far.set(far);
        }
        let fov = if s.fov { fov } else { now.fov };
        if self.fov.to != fov {
            self.fov.set(fov);
        }
    }

    fn frame(&mut self, s: &Views, now: Now, keys: [bool; 2], dt: f32) -> Option<View> {
        self.far.pass(dt);
        self.fov.pass(dt);
        if self.returning && now.view != self.before {
            self.returning = false;
        }
        if self.managed.is_some_and(|m| m != self.active(now)) {
            self.managed = None;
        }
        let held = std::mem::replace(&mut self.held, keys);
        if !s.enabled {
            self.managed = None;
            return std::mem::take(&mut self.returning).then_some(View::First);
        }
        self.follow(s, now);
        let mut set = None;
        for (n, (view, mode)) in [(View::Back, s.back_mode), (View::Front, s.front_mode)]
            .into_iter()
            .enumerate()
        {
            if keys[n] == held[n] || (mode == Mode::Toggle && !keys[n]) {
                continue;
            }
            let leaves = !keys[n] || self.active(now) == view;
            set = self
                .go(s, now, if leaves { View::First } else { view })
                .or(set);
        }
        if self.returning && self.arrived() {
            self.returning = false;
            set = Some(View::First);
        }
        let home = self.managed == Some(View::First) && !self.returning && set.is_none();
        if home && self.far.done() && self.fov.done() {
            self.managed = None;
        }
        set
    }
}

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A frame begins; the view the game has to change to, if any.
pub fn frame(now: Now) -> Option<View> {
    let s = VIEWS.get();
    let mut state = state();
    if !s.enabled && state.managed.is_none() && !state.returning {
        return None;
    }
    let at = Instant::now();
    let last = state.last.replace(at).unwrap_or(at);
    let dt = at.duration_since(last).min(Duration::from_millis(100));
    let held = [keys::down(&s.back_key), keys::down(&s.front_key)];
    state.frame(&s, now, held, dt.as_secs_f32())
}

/// Minecraft's own key asks for `next`. `None` when the game does as always, else what it has to
/// change to, if anything.
pub fn cycled(now: Now, next: View) -> Option<Option<View>> {
    let s = VIEWS.get();
    let mut state = state();
    if s.enabled && s.f5 {
        let next = if state.returning { View::Back } else { next };
        return Some(state.go(&s, now, next));
    }
    state.managed = None;
    std::mem::take(&mut state.returning).then_some(Some(View::Back))
}

/// How far from the head the camera goes where there is room; `None` for the game's own.
pub fn far() -> Option<f32> {
    let state = state();
    state.managed.map(|_| state.far.value())
}

/// The camera found room `far` from the head.
pub fn stands(far: f32) {
    state().shown = far;
}

/// How far behind the head the camera still is once the game is back in the first person.
pub fn far_in_first() -> f32 {
    let state = state();
    let gliding = state.managed == Some(View::First) && !state.returning;
    if gliding && state.before == View::Back {
        state.far.value().min(state.shown).max(0.0)
    } else {
        0.0
    }
}

/// What the field of view `fov` is multiplied by.
pub fn fov_scale(fov: f32) -> f32 {
    let state = state();
    if state.managed.is_none() || fov <= 0.0 {
        1.0
    } else {
        state.fov.value() / fov
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Now = Now {
        view: View::First,
        fov: 70.0,
    };
    fn on() -> Views {
        Views {
            enabled: true,
            ..Default::default()
        }
    }

    #[test]
    fn a_held_key_glides_out_and_back() {
        let (s, mut c) = (on(), State::NEW);
        assert_eq!(c.frame(&s, FIRST, [true, false], 0.01), Some(View::Back));
        let back = Now {
            view: View::Back,
            ..FIRST
        };
        assert_eq!(c.frame(&s, back, [true, false], 0.1), None);
        assert!(c.far.value() > 1.0 && c.far.value() < 4.0);
        c.frame(&s, back, [true, false], 1.0);
        assert_eq!((c.far.value(), c.fov.value()), (4.0, 90.0));
        // Let go: it stays outside until it is nearly there.
        assert_eq!(c.frame(&s, back, [false; 2], 0.01), None);
        assert!(c.returning);
        let mut frames = 0;
        while c.frame(&s, back, [false; 2], 0.01).is_none() {
            frames += 1;
            assert!(frames < 40);
        }
        assert!(c.far.value() <= ARRIVED && c.far.value() > 0.0);
        for _ in 0..40 {
            assert_eq!(c.frame(&s, FIRST, [false; 2], 0.01), None);
        }
        assert_eq!(c.managed, None);
    }

    #[test]
    fn a_turn_halfway_keeps_its_speed() {
        let mut g = Glide::still(0.0);
        g.turn(4.0);
        g.pass(0.1);
        let (at, step) = (g.value(), 1e-3);
        let mut ahead = g;
        ahead.pass(step);
        let speed = ahead.value() - at;
        g.turn(0.0);
        assert!((g.value() - at).abs() < 1e-5);
        g.pass(step);
        assert!((g.value() - at - speed).abs() < 2e-3);
        g.pass(1.0);
        assert_eq!(g.value(), 0.0);
    }

    #[test]
    fn without_gliding_it_is_there_at_once_and_goes_when_turned_off() {
        let (mut s, mut c) = (on(), State::NEW);
        s.glide = false;
        s.far_front = 2.0;
        assert_eq!(c.frame(&s, FIRST, [false, true], 0.01), Some(View::Front));
        assert_eq!(c.far.value(), 2.0);
        let front = Now {
            view: View::Front,
            ..FIRST
        };
        assert_eq!(c.frame(&s, front, [false; 2], 0.01), Some(View::First));
        s.glide = true;
        c.frame(&s, FIRST, [true, false], 0.01);
        c.frame(
            &s,
            Now {
                view: View::Back,
                ..FIRST
            },
            [true, false],
            1.0,
        );
        c.frame(
            &s,
            Now {
                view: View::Back,
                ..FIRST
            },
            [false; 2],
            0.01,
        );
        s.enabled = false;
        assert_eq!(
            c.frame(
                &s,
                Now {
                    view: View::Back,
                    ..FIRST
                },
                [false; 2],
                0.01
            ),
            Some(View::First)
        );
    }
}
