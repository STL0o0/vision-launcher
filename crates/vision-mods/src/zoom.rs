//! Zoom on a key, scrolled closer, with a second slow one. A port of PolyZoom (Polyfrost,
//! GPL-3.0), whose settings and easing are Zoomify's.
use crate::keys;
use std::{f64::consts::PI, sync::Mutex};
use vision_config::{
    Category, Opt, choice,
    keybind::{Keybind, Press},
    settings,
};

choice! {
    pub enum Mode {
        Hold "hold" "Hold",
        Toggle "toggle" "Toggle",
    }
}
choice! {
    pub enum Ease {
        Instant "instant" "Instant",
        Linear "linear" "Linear",
        InSine "ease_in_sine" "Ease In Sine",
        OutSine "ease_out_sine" "Ease Out Sine",
        InOutSine "ease_in_out_sine" "Ease In Out Sine",
        InQuad "ease_in_quad" "Ease In Quad",
        OutQuad "ease_out_quad" "Ease Out Quad",
        InOutQuad "ease_in_out_quad" "Ease In Out Quad",
        InCubic "ease_in_cubic" "Ease In Cubic",
        OutCubic "ease_out_cubic" "Ease Out Cubic",
        InOutCubic "ease_in_out_cubic" "Ease In Out Cubic",
        InExp "ease_in_exp" "Ease In Exponential",
        OutExp "ease_out_exp" "Ease Out Exponential",
        InOutExp "ease_in_out_exp" "Ease In Out Exponential",
    }
}

fn times(value: f64) -> String {
    let value = (value * 100.0).round() / 100.0;
    format!("{value}x")
}
fn hundredths(value: f64) -> String {
    times(value / 100.0)
}

settings! {
    pub struct Zoom in ZOOM = ("zoom", "Zoom",
        "Look closer at something far away, with your scroll wheel for how close.",
        Category::Utility, "enabled", icon = "zoom") {
        enabled: bool = false => Opt::switch("Enabled"),
        key: Keybind = Keybind::key("key.keyboard.c") => Opt::keys("Zoom").at("General", "Keys").needs("enabled"),
        second_key: Keybind = Keybind::key("key.keyboard.f6") => Opt::keys("Second zoom")
            .about("A slow one of its own, for a cinematic look.").at("General", "Keys").needs("enabled"),
        mode: Mode = Mode::Hold => Opt::radio("What the keys do", Mode::CHOICES).at("General", "Keys").needs("enabled"),
        in_key: Keybind = Keybind::none() => Opt::keys("Zoom in").at("General", "Keys").needs("enabled"),
        out_key: Keybind = Keybind::none() => Opt::keys("Zoom out").at("General", "Keys").needs("enabled"),

        initial: f32 = 4.0 => Opt::slider("First zoom", 1.0, 50.0).step(1.0).format(times)
            .about("How many times closer it starts.").at("General", "Zoom").needs("enabled"),
        in_time: f32 = 1.0 => Opt::slider("Zoom in for", 0.0, 5.0).step(0.05).unit("s").at("General", "Zoom").needs("enabled"),
        out_time: f32 = 0.5 => Opt::slider("Zoom out for", 0.0, 5.0).step(0.05).unit("s").at("General", "Zoom").needs("enabled"),
        ease_in: Ease = Ease::OutExp => Opt::dropdown("How it zooms in", Ease::CHOICES)
            .about("How it speeds up and slows down. Ease Out starts fast and ends slow.")
            .at("General", "Zoom").needs("enabled"),
        ease_out: Ease = Ease::OutExp => Opt::dropdown("How it zooms out", Ease::CHOICES)
            .at("General", "Zoom").needs("enabled"),
        hand: bool = true => Opt::switch("Zoom the hand too").at("General", "Zoom").needs("enabled"),

        scroll: bool = true => Opt::switch("Scroll to zoom")
            .about("Scroll while you zoom to go closer.").at("General", "Scrolling").needs("enabled"),
        scroll_keys: bool = false => Opt::switch("Keys instead of the wheel")
            .about("The Zoom in and Zoom out keys do it, and the wheel stays the hotbar's.")
            .at("General", "Scrolling").needs("enabled"),
        steps: f32 = 10.0 => Opt::slider("Steps", 0.0, 50.0).step(1.0)
            .about("How many you can scroll in or out.").at("General", "Scrolling").needs("enabled"),
        per_step: f32 = 150.0 => Opt::slider("Zoom per step", 100.0, 500.0).step(5.0).format(hundredths)
            .about("1.5x is half as close again with each step.").at("General", "Scrolling").needs("enabled"),
        smooth: f32 = 70.0 => Opt::slider("Smoothness", 0.0, 100.0).step(1.0).unit("%")
            .about("More is smoother but slower. 0% is instant.").at("General", "Scrolling").needs("enabled"),
        keep_steps: bool = false => Opt::switch("Keep the steps")
            .about("The next zoom starts where you scrolled to.").at("General", "Scrolling").needs("enabled"),

        sensitivity: f32 = 100.0 => Opt::slider("Slower mouse", 0.0, 100.0).step(1.0).unit("%")
            .about("How much slower the mouse turns the closer you are.").at("General", "Camera").needs("enabled"),
        bobbing: bool = true => Opt::switch("Less view bobbing")
            .about("Bobs less the closer you are.").at("General", "Camera").needs("enabled"),
        cinematic: f32 = 0.0 => Opt::slider("Cinematic camera", 0.0, 100.0).step(1.0).unit("%")
            .about("Smooths the camera's turns while you zoom.").at("General", "Camera").needs("enabled"),

        second: f32 = 4.0 => Opt::slider("How close", 1.0, 50.0).step(1.0).format(times).at("General", "Second zoom").needs("enabled"),
        second_in: f32 = 10.0 => Opt::slider("Zoom in for", 0.0, 30.0).step(0.5).unit("s").at("General", "Second zoom").needs("enabled"),
        second_out: f32 = 1.0 => Opt::slider("Zoom out for", 0.0, 30.0).step(0.5).unit("s").at("General", "Second zoom").needs("enabled"),
        second_hides: bool = true => Opt::switch("Hide the HUD").at("General", "Second zoom").needs("enabled"),

        zoom_default: () = () => Opt::button("Default", "Apply")
            .about("These buttons change every setting but the keys.").at("General", "Presets").needs("enabled"),
        zoom_optifine: () = () => Opt::button("Like OptiFine", "Apply").at("General", "Presets").needs("enabled"),
        zoom_ok_zoomer: () = () => Opt::button("Like OK Zoomer", "Apply").at("General", "Presets").needs("enabled"),
    }
}

/// What the page's button `key` does.
pub(crate) fn press(key: &str) -> bool {
    let preset = match key {
        "zoom_default" => Zoom::default(),
        "zoom_optifine" => Zoom {
            ease_in: Ease::Instant,
            ease_out: Ease::Instant,
            scroll: false,
            sensitivity: 0.0,
            bobbing: false,
            cinematic: 100.0,
            ..Zoom::default()
        },
        "zoom_ok_zoomer" => Zoom {
            in_time: 0.25,
            out_time: 0.25,
            sensitivity: 50.0,
            bobbing: false,
            smooth: 25.0,
            ..Zoom::default()
        },
        _ => return false,
    };
    ZOOM.change(|z| {
        let old = std::mem::replace(z, preset);
        z.enabled = old.enabled;
        z.key = old.key;
        z.second_key = old.second_key;
        z.in_key = old.in_key;
        z.out_key = old.out_key;
    });
    true
}

fn exp(e: f64) -> f64 {
    (e.exp2() - 1.0) / 1023.0
}
fn log(v: f64) -> f64 {
    v.log2() / 10.0
}

impl Ease {
    fn apply(self, t: f64) -> f64 {
        match self {
            Self::Instant | Self::Linear => t,
            Self::InSine => 1.0 - (t * PI / 2.0).cos(),
            Self::OutSine => (t * PI / 2.0).sin(),
            Self::InOutSine => -((PI * t).cos() - 1.0) / 2.0,
            Self::InQuad => t * t,
            Self::OutQuad => 1.0 - (1.0 - t) * (1.0 - t),
            Self::InOutQuad if t < 0.5 => 2.0 * t * t,
            Self::InOutQuad => 1.0 - (2.0 - 2.0 * t).powi(2) / 2.0,
            Self::InCubic => t.powi(3),
            Self::OutCubic => 1.0 - (1.0 - t).powi(3),
            Self::InOutCubic if t < 0.5 => 4.0 * t.powi(3),
            Self::InOutCubic => 1.0 - (2.0 - 2.0 * t).powi(3) / 2.0,
            Self::InExp => exp(10.0 * t),
            Self::OutExp => 1.0 - exp(10.0 - 10.0 * t),
            Self::InOutExp if t < 0.5 => exp(20.0 * t) / 2.0,
            Self::InOutExp => 1.0 - exp(20.0 - 20.0 * t) / 2.0,
        }
    }
    /// Where the curve is at `x`, for those that say.
    fn inverse(self, x: f64) -> Option<f64> {
        Some(match self {
            Self::InSine => (1.0 - x).acos() * 2.0 / PI,
            Self::OutSine => x.asin() * 2.0 / PI,
            Self::InQuad => x.sqrt(),
            Self::OutQuad => 1.0 - (1.0 - x).sqrt(),
            Self::InCubic => x.cbrt(),
            Self::OutCubic => 1.0 - (1.0 - x).cbrt(),
            Self::InExp => log(1023.0 * x + 1.0),
            Self::OutExp => 1.0 - log(1023.0 * (1.0 - x) + 1.0),
            _ => return None,
        })
    }
    /// The same curve run backwards.
    fn opposite(self) -> Self {
        match self {
            Self::InSine => Self::OutSine,
            Self::OutSine => Self::InSine,
            Self::InQuad => Self::OutQuad,
            Self::OutQuad => Self::InQuad,
            Self::InCubic => Self::OutCubic,
            Self::OutCubic => Self::InCubic,
            Self::InExp => Self::OutExp,
            Self::OutExp => Self::InExp,
            same => same,
        }
    }
}

fn lerp(t: f64, from: f64, to: f64) -> f64 {
    from + t * (to - from)
}

/// The settings one of the two zooms goes by.
struct Way {
    ease: [Ease; 2],
    time: [f64; 2],
    amount: f64,
    steps: i32,
    per_step: f64,
    smooth: f64,
}

impl Zoom {
    fn way(&self, second: bool) -> Way {
        if second {
            return Way {
                ease: [Ease::Linear; 2],
                time: [self.second_in, self.second_out].map(f64::from),
                amount: f64::from(self.second),
                steps: 0,
                per_step: 1.0,
                smooth: 1.0,
            };
        }
        Way {
            ease: [self.ease_in, self.ease_out],
            time: [self.in_time, self.out_time].map(f64::from),
            amount: f64::from(self.initial),
            steps: self.steps as i32,
            per_step: f64::from(self.per_step) / 100.0,
            smooth: lerp(f64::from(self.smooth) / 100.0, 1.0, 0.1),
        }
    }
}

impl Way {
    /// Scrolling out stops at the normal view.
    fn least_steps(&self) -> i32 {
        if self.per_step <= 1.0 {
            return 0;
        }
        let to_normal = (self.amount.ln() / self.per_step.ln()).ceil() as i32;
        -to_normal.clamp(0, self.steps)
    }
}

/// How far one of the two zooms is.
#[derive(Clone, Copy)]
struct Eased {
    before: f64,
    now: f64,
    target: f64,
    going_in: bool,
    swapped: bool,
    zooming: bool,
    active: Ease,
    other: Ease,
    scroll_before: f64,
    scroll: f64,
    steps: i32,
    resetting: bool,
    reset_from: f64,
}

impl Eased {
    const NEW: Self = Self {
        before: 0.0,
        now: 0.0,
        target: 0.0,
        going_in: true,
        swapped: false,
        zooming: false,
        active: Ease::Linear,
        other: Ease::Linear,
        scroll_before: 0.0,
        scroll: 0.0,
        steps: 0,
        resetting: false,
        reset_from: 0.0,
    };

    fn tick(&mut self, way: &Way, zooming: bool, steps: i32, dt: f64) {
        if zooming && !self.zooming {
            self.resetting = false;
        }
        self.before = self.now;
        self.now = self.ease(way, f64::from(u8::from(zooming)), self.now, dt);
        if std::mem::take(&mut self.swapped)
            && let Some(before) = self.active.inverse(self.other.apply(self.before))
        {
            self.before = before;
        }
        if !self.smooth(way) {
            self.before = self.now;
        }
        self.zooming = zooming;
        if steps.abs() > self.steps.abs() {
            self.resetting = false;
        }
        self.scroll_before = self.scroll;
        let target = if way.steps > 0 {
            f64::from(steps) / f64::from(way.steps)
        } else {
            0.0
        };
        self.scroll = if way.smooth >= 1.0 {
            target
        } else {
            let step = (target - self.scroll).abs() * way.smooth / 0.05 * dt;
            if target > self.scroll {
                (self.scroll + step).min(target)
            } else {
                (self.scroll - step).max(target)
            }
        };
        self.steps = steps;
    }

    fn ease(&mut self, way: &Way, target: f64, from: f64, dt: f64) -> f64 {
        let mut current = from;
        if target != current {
            let up = target > current;
            let [ease_in, ease_out] = [way.ease[0], way.ease[1].opposite()];
            (self.active, self.other) = if up {
                (ease_in, ease_out)
            } else {
                (ease_out, ease_in)
            };
            let turned = if up {
                self.target < target
            } else {
                self.target > target
            };
            if turned && let Some(at) = self.active.inverse(self.other.apply(current)) {
                self.swapped = true;
                current = at;
            }
        }
        self.target = target;
        if self.active == Ease::Instant {
            return target;
        }
        self.going_in = target >= current;
        if target > current {
            (current + dt / way.time[0]).min(target)
        } else if target < current {
            (current - dt / way.time[1]).max(target)
        } else {
            target
        }
    }

    fn smooth(&self, way: &Way) -> bool {
        self.active != Ease::Instant && way.time[usize::from(!self.going_in)] > 0.0
    }

    /// How many times closer the view is `partial` into the tick.
    fn divisor(&mut self, way: &Way, partial: f64) -> f64 {
        let t = if self.smooth(way) {
            self.active.apply(lerp(partial, self.before, self.now))
        } else {
            self.now
        };
        let to = if self.resetting {
            self.reset_from
        } else {
            1.0 / way.amount
        };
        let base = 1.0 / lerp(t, 1.0, to);
        let scrolled = if self.resetting {
            0.0
        } else if way.smooth >= 1.0 {
            self.scroll
        } else {
            lerp(partial, self.scroll_before, self.scroll)
        };
        let closer = base * way.per_step.powf(scrolled * f64::from(way.steps));
        let divisor = closer.clamp(1.0, 500.0);
        if self.now == 0.0 && self.scroll == 0.0 {
            self.resetting = false;
        }
        if !self.resetting {
            self.reset_from = 1.0 / divisor;
        }
        divisor
    }

    /// The steps go at once, and the way out starts from where they were.
    fn reset(&mut self) {
        if !self.resetting && self.scroll != 0.0 {
            self.resetting = true;
            self.scroll_before = 0.0;
            self.scroll = 0.0;
        }
    }
}

struct State {
    main: Eased,
    second: Eased,
    zooming: [bool; 2],
    steps: i32,
    divisor: f64,
}
static STATE: Mutex<State> = Mutex::new(State {
    main: Eased::NEW,
    second: Eased::NEW,
    zooming: [false; 2],
    steps: 0,
    divisor: 1.0,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

impl State {
    fn step(&mut self, z: &Zoom, by: i32) {
        let way = z.way(false);
        self.steps = (self.steps + by).clamp(way.least_steps(), way.steps.max(0));
    }
    fn tick(&mut self, z: &Zoom, dt: f64) {
        if !z.enabled {
            self.zooming = [false; 2];
            self.steps = 0;
        } else if z.mode == Mode::Hold {
            self.zooming = [keys::down(&z.key), keys::down(&z.second_key)];
        }
        self.step(z, 0);
        self.main
            .tick(&z.way(false), self.zooming[0], self.steps, dt);
        self.second
            .tick(&z.way(true), self.zooming[1], self.steps, dt);
    }
    fn frame(&mut self, z: &Zoom, partial: f64) -> f64 {
        if !self.zooming[0] {
            if !z.keep_steps {
                self.steps = 0;
            }
            self.main.reset();
        }
        self.divisor =
            self.main.divisor(&z.way(false), partial) * self.second.divisor(&z.way(true), partial);
        self.divisor
    }
}

/// A key went down in the game.
pub(crate) fn pressed(press: &Press<'_>) {
    let z = ZOOM.get();
    if !z.enabled {
        return;
    }
    let mut state = state();
    if z.mode == Mode::Toggle {
        for (n, key) in [&z.key, &z.second_key].into_iter().enumerate() {
            if press.completes(key) {
                state.zooming[n] = !state.zooming[n];
            }
        }
    }
    for (key, by) in [(&z.in_key, 1), (&z.out_key, -1)] {
        if press.completes(key) {
            state.step(&z, by);
        }
    }
}

/// The wheel turned `up` or down. Whether the zoom took it.
pub fn scrolled(up: bool) -> bool {
    let z = ZOOM.get();
    let mut state = state();
    if !z.enabled || !state.zooming[0] || !z.scroll || z.scroll_keys {
        return false;
    }
    state.step(&z, if up { 1 } else { -1 });
    true
}

/// A game tick, a twentieth of a second.
pub fn tick() {
    let z = ZOOM.get();
    state().tick(&z, 0.05);
}

/// A frame begins `partial` into the tick.
pub fn frame(partial: f32) {
    let z = ZOOM.get();
    state().frame(&z, f64::from(partial));
}

/// How many times closer the view is.
pub fn divisor() -> f32 {
    state().divisor as f32
}

/// How many times closer the hand is.
pub fn hand_divisor() -> f32 {
    if ZOOM.get().hand {
        state().divisor as f32
    } else {
        1.0
    }
}

/// What the mouse's turns are multiplied by.
pub fn turn_scale() -> f64 {
    let slower = f64::from(ZOOM.get().sensitivity) / 100.0;
    1.0 / lerp(slower, 1.0, state().divisor)
}

/// What the view bobbing is multiplied by.
pub fn bob_scale() -> f32 {
    if ZOOM.get().bobbing {
        (1.0 / lerp(0.2, 1.0, state().divisor)) as f32
    } else {
        1.0
    }
}

/// How smooth the cinematic camera is while the zoom has it on: 1 is Minecraft's own.
pub fn cinematic() -> Option<f64> {
    let z = ZOOM.get();
    let [first, second] = state().zooming;
    let own = first && z.cinematic > 0.0;
    (own || second).then(|| {
        if own {
            f64::from(z.cinematic) / 100.0
        } else {
            1.0
        }
    })
}

/// The second zoom hides the HUD.
pub fn hides_hud() -> bool {
    state().zooming[1] && ZOOM.get().second_hides
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(state: &mut State, z: &Zoom, zooming: bool, ticks: u32) -> f64 {
        let way = z.way(false);
        for _ in 0..ticks {
            let steps = state.steps;
            state.zooming[0] = zooming;
            state.main.tick(&way, zooming, steps, 0.05);
            state.frame(z, 1.0);
        }
        state.frame(z, 1.0)
    }
    fn fresh() -> State {
        State {
            main: Eased::NEW,
            second: Eased::NEW,
            zooming: [false; 2],
            steps: 0,
            divisor: 1.0,
        }
    }

    #[test]
    fn it_reaches_its_zoom_and_comes_back() {
        let z = Zoom {
            enabled: true,
            ..Default::default()
        };
        let mut s = fresh();
        assert_eq!(s.frame(&z, 0.5), 1.0);
        let half = run(&mut s, &z, true, 3);
        assert!(half > 1.5 && half < 4.0, "{half}");
        assert!((run(&mut s, &z, true, 30) - 4.0).abs() < 1e-6);
        assert!((run(&mut s, &z, false, 11) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn turning_round_halfway_does_not_jump() {
        let z = Zoom {
            enabled: true,
            ..Default::default()
        };
        let mut s = fresh();
        let before = run(&mut s, &z, true, 4);
        s.zooming[0] = false;
        s.main.tick(&z.way(false), false, 0, 0.05);
        let now = s.frame(&z, 0.0);
        assert!((now - before).abs() < 1e-6, "{before} then {now}");
    }

    #[test]
    fn steps_go_closer_and_never_past_the_normal_view() {
        let z = Zoom {
            enabled: true,
            smooth: 0.0,
            ..Default::default()
        };
        let mut s = fresh();
        run(&mut s, &z, true, 30);
        s.step(&z, 2);
        assert!((run(&mut s, &z, true, 2) - 9.0).abs() < 1e-6);
        s.step(&z, -50);
        assert_eq!(s.steps, -4);
        assert_eq!(run(&mut s, &z, true, 2), 1.0);
        // Let go, the steps are gone and the view goes back from where it was.
        s.step(&z, 6);
        let close = run(&mut s, &z, true, 2);
        s.zooming[0] = false;
        assert!((s.frame(&z, 1.0) - close).abs() < 1e-6);
        assert_eq!(s.steps, 0);
        assert!((run(&mut s, &z, false, 12) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_curves_run_from_0_to_1_and_back() {
        for (id, _) in Ease::CHOICES {
            let ease = Ease::ALL.iter().copied().find(|e| e.id() == *id).unwrap();
            assert!(
                ease.apply(0.0).abs() < 1e-9 && (ease.apply(1.0) - 1.0).abs() < 1e-9,
                "{id}"
            );
            if let Some(t) = ease.inverse(ease.apply(0.3)) {
                assert!((t - 0.3).abs() < 1e-9, "{id}: {t}");
                assert_eq!(ease.opposite().opposite(), ease);
            }
        }
    }
}
