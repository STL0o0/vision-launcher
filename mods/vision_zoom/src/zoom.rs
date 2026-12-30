//! Zoom on a key, scrolled closer, with a second slow one. A port of PolyZoom (Polyfrost,
//! GPL-3.0), whose settings and easing are Zoomify's.
use std::{f64::consts::PI, sync::Mutex};
use vision_config::{
    Category, Opt, choice,
    keybind::Keybind,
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
    pub struct Zoom in ZOOM = ("vision_zoom", "Zoom",
        "Look closer at something far away, with your scroll wheel for how close.",
        Category::Utility) {
        key: Keybind = Keybind::key("key.keyboard.c") => Opt::keys("Zoom").at("General", "Keys"),
        second_key: Keybind = Keybind::key("key.keyboard.f6") => Opt::keys("Second zoom")
            .about("A slow one of its own, for a cinematic look.").at("General", "Keys"),
        mode: Mode = Mode::Hold => Opt::radio("What the keys do", Mode::CHOICES).at("General", "Keys"),
        in_key: Keybind = Keybind::none() => Opt::keys("Zoom in").at("General", "Keys"),
        out_key: Keybind = Keybind::none() => Opt::keys("Zoom out").at("General", "Keys"),

        initial: f32 = 4.0 => Opt::slider("First zoom", 1.0, 50.0).step(1.0).format(times)
            .about("How many times closer it starts.").at("General", "Zoom"),
        in_time: f32 = 1.0 => Opt::slider("Zoom in for", 0.0, 5.0).step(0.05).unit("s").at("General", "Zoom"),
        out_time: f32 = 0.5 => Opt::slider("Zoom out for", 0.0, 5.0).step(0.05).unit("s").at("General", "Zoom"),
        ease_in: Ease = Ease::OutExp => Opt::dropdown("How it zooms in", Ease::CHOICES)
            .about("How it speeds up and slows down. Ease Out starts fast and ends slow.")
            .at("General", "Zoom"),
        ease_out: Ease = Ease::OutExp => Opt::dropdown("How it zooms out", Ease::CHOICES)
            .at("General", "Zoom"),

        hand: bool = true => Opt::switch("Zoom the hand too").at("General", "Zoom"),

        scroll: bool = true => Opt::switch("Scroll to zoom")
            .about("Scroll while you zoom to go closer.").at("General", "Scrolling"),
        scroll_keys: bool = false => Opt::switch("Keys instead of the wheel")
            .about("The Zoom in and Zoom out keys do it, and the wheel stays the hotbar's.")
            .at("General", "Scrolling"),
        steps: f32 = 10.0 => Opt::slider("Steps", 0.0, 50.0).step(1.0)
            .about("How many you can scroll in or out.").at("General", "Scrolling"),
        per_step: f32 = 150.0 => Opt::slider("Zoom per step", 100.0, 500.0).step(5.0).format(hundredths)
            .about("1.5x is half as close again with each step.").at("General", "Scrolling"),
        smooth: f32 = 70.0 => Opt::slider("Smoothness", 0.0, 100.0).step(1.0).unit("%")
            .about("More is smoother but slower. 0% is instant.").at("General", "Scrolling"),
        keep_steps: bool = false => Opt::switch("Keep the steps")
            .about("The next zoom starts where you scrolled to.").at("General", "Scrolling"),

        sensitivity: f32 = 100.0 => Opt::slider("Slower mouse", 0.0, 100.0).step(1.0).unit("%")
            .about("How much slower the mouse turns the closer you are.").at("General", "Camera"),

        cinematic: bool = false => Opt::switch("Cinematic camera")
            .about("Smooths the camera's turns while you zoom.").at("General", "Camera"),

        second: f32 = 4.0 => Opt::slider("How close", 1.0, 50.0).step(1.0).format(times).at("General", "Second zoom"),
        second_in: f32 = 10.0 => Opt::slider("Zoom in for", 0.0, 30.0).step(0.5).unit("s").at("General", "Second zoom"),
        second_out: f32 = 1.0 => Opt::slider("Zoom out for", 0.0, 30.0).step(0.5).unit("s").at("General", "Second zoom"),
        second_hides: bool = true => Opt::switch("Hide the HUD").at("General", "Second zoom"),
    }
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
    fn tick(&mut self, z: &Zoom, held: [bool; 2], dt: f64) {
        if z.mode == Mode::Hold {
            self.zooming = held;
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

/// The keys were pressed: the zoom's, the second zoom's, and those that go closer and back out.
pub fn pressed([zoom, second, closer, out]: [bool; 4]) {
    let z = ZOOM.get();
    let mut state = state();
    if z.mode == Mode::Toggle {
        for (n, pressed) in [zoom, second].into_iter().enumerate() {
            state.zooming[n] ^= pressed;
        }
    }
    for (pressed, by) in [(closer, 1), (out, -1)] {
        if pressed {
            state.step(&z, by);
        }
    }
}

/// The wheel turned `up` or down. Whether the zoom took it.
pub fn scrolled(up: bool) -> bool {
    let z = ZOOM.get();
    let mut state = state();
    if !state.zooming[0] || !z.scroll || z.scroll_keys {
        return false;
    }
    state.step(&z, if up { 1 } else { -1 });
    true
}

/// A game tick, a twentieth of a second; which of the two zooms' keys are held.
pub fn tick(held: [bool; 2]) {
    let z = ZOOM.get();
    state().tick(&z, held, 0.05);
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

/// What the mouse's turns are multiplied by.
pub fn turn_scale() -> f64 {
    let slower = f64::from(ZOOM.get().sensitivity) / 100.0;
    1.0 / lerp(slower, 1.0, state().divisor)
}

/// Whether the mouse turns the view smoothly.
pub fn cinematic() -> bool {
    let z = ZOOM.get();
    let [first, second] = state().zooming;
    second || first && z.cinematic
}

/// The second zoom hides the HUD.
pub fn hides_hud() -> bool {
    state().zooming[1] && ZOOM.get().second_hides
}

