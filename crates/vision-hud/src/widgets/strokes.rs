//! What the player presses and how they move the mouse.
use crate::{
    Facts, Happened, Paper,
    canvas::{Align, blend, fade},
    facts::Pressed,
    kind::{Content, Group, Kind, Pen, Set, Widget},
    look::Look,
    rows,
};
use std::collections::VecDeque;
use vision_config::{Keybind, Opt, option};

pub static KEYS: Kind = Kind::new(
    ("keystrokes", "Keystrokes", Group::Player, "keyboard"),
    "The keys you walk, jump and click with, lit while you press them.",
    || {
        let rows = option::Kind::Order {
            choices: &[
                ("movement", "Movement"),
                ("space", "Spacebar"),
                ("mouse", "Mouse"),
                ("sprint", "Sprint"),
                ("sneak", "Sneak"),
            ],
            checks: true,
        };
        let one = |opt: Opt| opt.only_if("mode", &["one"]);
        let all = |opt: Opt| opt.only_if("mode", &["all"]);
        rows![
            "mode": Opt::radio("Show", &[("all", "The usual keys"), ("one", "One key")]) => "all",
            "rows": all(Opt::new("Rows", rows).about("Which to show, from top to bottom.")) => &["movement", "space", "mouse"][..],
            "bind": one(Opt::keys("The key").about("It lights up while you hold this.")) => Keybind::key("key.keyboard.g"),
            "label": one(Opt::text("Written on it").about("Left empty, it says the key's name.")) => "",
            "wide": one(Opt::slider("Key width", 8.0, 96.0).step(1.0).unit(" px")) => 16.0,
            "high": one(Opt::slider("Key height", 8.0, 96.0).step(1.0).unit(" px")) => 16.0,
            "arrows": all(Opt::switch("Arrows").about("Instead of the keys' names.")) => false,
            "cps": all(Opt::radio("Clicks per second", &[("none", "Off"), ("small", "Small"), ("large", "Large"), ("only", "Only")]).about("On the mouse buttons.")) => "none",
            "gap": all(Opt::slider("Space between keys", 0.0, 10.0).step(0.5).unit(" px")) => 2.0,
            "space_high": all(Opt::slider("Spacebar height", 4.0, 24.0).step(0.5).unit(" px")).at("General", "Spacebar") => 11.0,
            "line_wide": all(Opt::slider("Line width", 1.0, 48.0).step(0.5).unit(" px")).at("General", "Spacebar") => 11.0,
            "line_thick": all(Opt::slider("Line thickness", 0.5, 6.0).step(0.5).unit(" px")).at("General", "Spacebar") => 1.0,
            "each_jump": all(Opt::switch("Flash with each jump").about("While you hold the spacebar, instead of staying lit.")).at("General", "Spacebar") => false,
            "ticks": Opt::switch("Update once a tick").about("Twenty times a second, as the game itself sees your keys.").at("General", "Behaviour") => false,
            "menus": Opt::switch("Also in menus").about("Lights up what you press while a menu or the chat is open.").at("General", "Behaviour") => false,
            "back_in": Opt::slider("Background fades in", 0.0, 250.0).step(5.0).unit(" ms").at("General", "Behaviour") => 75.0,
            "back_out": Opt::slider("Background fades out", 0.0, 250.0).step(5.0).unit(" ms").at("General", "Behaviour") => 75.0,
            "text_in": Opt::slider("Text fades in", 0.0, 250.0).step(5.0).unit(" ms").at("General", "Behaviour") => 0.0,
            "text_out": Opt::slider("Text fades out", 0.0, 250.0).step(5.0).unit(" ms").at("General", "Behaviour") => 0.0,
            "lit": Opt::colour("Pressed key").at("General", "Colours") => 0xFFFF_FFFF,
            "lit_text": Opt::colour("Pressed key's text").at("General", "Colours") => 0xFF00_0000,
        ]
    },
    || Box::new(Strokes::default()),
)
.tiled()
.tags(&["wasd", "keys", "inputs", "space"]);

/// How far a key's background and text have gone to their pressed colours.
#[derive(Clone, Copy, Default)]
struct Lit {
    back: f32,
    text: f32,
}

/// The keys in the order of [`Pressed::all`], then the player's own one.
const COUNT: usize = 10;
const FORWARD: usize = 0;
const LEFT: usize = 1;
const BACK: usize = 2;
const RIGHT: usize = 3;
const JUMP: usize = 4;
const SNEAK: usize = 5;
const SPRINT: usize = 6;
const ATTACK: usize = 7;
const USE: usize = 8;
const OWN: usize = 9;

#[derive(Default)]
struct Strokes {
    lit: [Lit; COUNT],
    down: [bool; COUNT],
    clicks: [VecDeque<f64>; 2],
    last: Option<f64>,
    tick: i64,
    /// When the jump key went down, and the last jump.
    jump_held: Option<f64>,
    jumped: f64,
}

/// A held jump key shows as many flashes as there are jumps: this long each.
const FLASH: f64 = 0.075;
/// Without a jump for this long, in water or flying, it just stays lit.
const IDLE: f64 = 1.0;

impl Strokes {
    fn read(&self, set: Set, facts: &Facts) -> [bool; COUNT] {
        let seen = if set.on("menus") {
            facts.keys.any(facts.keys_down)
        } else {
            facts.keys
        };
        let mut now = [false; COUNT];
        now[..9].copy_from_slice(&seen.all());
        let bind = set.keys("bind");
        let down = |key: &str| facts.down.iter().any(|k| k == key);
        now[OWN] = (set.on("menus") || !facts.screen) && bind.is_down(facts.modifiers, down);
        now
    }

    /// Whether the jump key is lit when it flashes with each jump.
    fn flashes(&mut self, held: bool, now: f64) -> bool {
        if !held {
            self.jump_held = None;
            return false;
        }
        // The jump of the press itself may come a moment before the key is seen.
        let since = *self.jump_held.get_or_insert(now - 0.1);
        self.jumped < since || now - self.jumped < FLASH || now - self.jumped > IDLE
    }
}

fn toward(from: f32, to: f32, passed: f32, (up, down): (f32, f32)) -> f32 {
    let step = |time: f32| if time <= 0.0 { 1.0 } else { passed / time };
    if from < to {
        (from + step(up)).min(to)
    } else {
        (from - step(down)).max(to)
    }
}

/// The size of a key, of the whole, and the space between keys.
struct Sizes {
    key: (f32, f32),
    gap: f32,
    row: f32,
    space: f32,
}

impl Sizes {
    fn of(set: Set, look: &Look) -> Self {
        let [left, top, right, bottom] = look.pad;
        let (gap, wide) = (set.num("gap"), 16.0 + left + right);
        Self {
            key: (wide, 16.0 + top + bottom),
            gap,
            row: wide * 3.0 + gap * 2.0,
            space: set.num("space_high") + top + bottom,
        }
    }
    fn high(&self, row: &str) -> f32 {
        match row {
            "movement" => self.key.1 * 2.0 + self.gap,
            "space" => self.space,
            _ => self.key.1,
        }
    }
}

impl Widget for Strokes {
    fn hear(&mut self, _: Set, facts: &Facts) {
        for (at, what) in &facts.happened {
            match what {
                Happened::Click(right) => self.clicks[usize::from(*right)].push_back(*at),
                Happened::Jumped => self.jumped = *at,
                _ => {}
            }
        }
    }

    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let passed = self.last.map_or(0.0, |last| facts.now - last).max(0.0) as f32 * 1000.0;
        self.last = Some(facts.now);
        let tick = (facts.now * 20.0) as i64;
        if !set.on("ticks") || self.tick != tick {
            self.tick = tick;
            self.down = self.read(set, facts);
        }
        let mut down = self.down;
        if set.on("each_jump") {
            down[JUMP] = self.flashes(down[JUMP], facts.now);
        }
        let back = (set.num("back_in"), set.num("back_out"));
        let text = (set.num("text_in"), set.num("text_out"));
        for (lit, down) in self.lit.iter_mut().zip(down) {
            let to = f32::from(u8::from(down));
            lit.back = toward(lit.back, to, passed, back);
            lit.text = toward(lit.text, to, passed, text);
        }
        for clicks in &mut self.clicks {
            while clicks.front().is_some_and(|at| facts.now - at > 1.0) {
                clicks.pop_front();
            }
        }
        let sizes = Sizes::of(set, pen.look);
        if set.is("mode", "one") {
            let [left, top, right, bottom] = pen.look.pad;
            return Content::Own(
                set.num("wide") + left + right,
                set.num("high") + top + bottom,
            );
        }
        let rows = set.list("rows");
        if rows.is_empty() {
            return Content::Nothing;
        }
        let high: f32 = rows.iter().map(|row| sizes.high(row)).sum();
        Content::Own(sizes.row, high + sizes.gap * (rows.len() - 1) as f32)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let names = &facts.key_names;
        if set.is("mode", "one") {
            let own = set.text("label");
            let label = if own.is_empty() {
                facts.own_key(&set.keys("bind"))
            } else {
                own.into()
            };
            return self.key(set, paper, [0.0, 0.0, w, h], OWN, (&label, None));
        }
        let Sizes {
            key: (kw, kh),
            gap,
            row,
            ..
        } = Sizes::of(set, paper.look);
        let arrows = set.on("arrows");
        let mut y = 0.0;
        for name in set.list("rows") {
            let high = Sizes::of(set, paper.look).high(name);
            match name {
                "movement" => {
                    let way = |arrow: &'static str, name: &'_ str| -> String {
                        if arrows { arrow.into() } else { name.into() }
                    };
                    let low = y + kh + gap;
                    for (i, (x, y), label) in [
                        (FORWARD, (kw + gap, y), way(UP, &names.forward)),
                        (LEFT, (0.0, low), way(TO_LEFT, &names.left)),
                        (BACK, (kw + gap, low), way(DOWN, &names.back)),
                        (RIGHT, ((kw + gap) * 2.0, low), way(TO_RIGHT, &names.right)),
                    ] {
                        self.key(set, paper, [x, y, kw, kh], i, (&label, None));
                    }
                }
                "space" => {
                    let rect = [0.0, y, row, high];
                    let ink = self.back(set, paper, rect, JUMP);
                    let (wide, thick) = (set.num("line_wide"), set.num("line_thick"));
                    let (x, y) = ((row - wide) / 2.0, y + (high - thick) / 2.0);
                    if let Some((shade, (dx, dy), _)) = paper.look.shadow {
                        let rect = [x + dx / 2.0, y + dy / 2.0, wide, thick];
                        paper.canvas.rect(rect, 0.0, shade);
                    }
                    paper.canvas.rect([x, y, wide, thick], 0.0, ink);
                }
                "mouse" => {
                    let half = (row - gap) / 2.0;
                    let sides = [
                        (ATTACK, 0.0, &names.attack),
                        (USE, half + gap, &names.use_item),
                    ];
                    for (side, (i, x, name)) in sides.into_iter().enumerate() {
                        let count = if facts.example {
                            7
                        } else {
                            self.clicks[side].len()
                        };
                        let small = format!("{count} CPS");
                        let large = count.to_string();
                        let says = match set.text("cps") {
                            "small" => (name.as_str(), Some(small.as_str())),
                            "large" if count > 0 => (large.as_str(), None),
                            "only" => (large.as_str(), None),
                            _ => (name.as_str(), None),
                        };
                        self.key(set, paper, [x, y, half, kh], i, says);
                    }
                }
                "sprint" => self.key(set, paper, [0.0, y, row, kh], SPRINT, (&names.sprint, None)),
                _ => self.key(set, paper, [0.0, y, row, kh], SNEAK, (&names.sneak, None)),
            }
            y += high + gap;
        }
    }
}

const UP: &str = "▲";
const DOWN: &str = "▼";
const TO_LEFT: &str = "◀";
const TO_RIGHT: &str = "▶";

impl Strokes {
    /// A key's background. The colour of what is on it.
    fn back(&self, set: Set, paper: &mut Paper, rect: [f32; 4], key: usize) -> u32 {
        let (lit, look) = (self.lit[key], paper.look);
        let pressed = set.ink("lit");
        let back = blend(look.back.unwrap_or(fade(pressed, 0.0)), pressed, lit.back);
        paper.canvas.rect(rect, look.radius, back);
        if let Some((ink, width)) = look.border {
            paper.canvas.outline(rect, look.radius, width, ink);
        }
        blend(look.ink, set.ink("lit_text"), lit.text)
    }

    fn key(
        &self,
        set: Set,
        paper: &mut Paper,
        rect: [f32; 4],
        key: usize,
        (label, under): (&str, Option<&str>),
    ) {
        let ink = self.back(set, paper, rect, key);
        let [x, y, w, h] = rect;
        let (cx, mut cy) = (x + w / 2.0, y + h / 2.0);
        let scale = paper.look.text_scale;
        let mut write = |text: &str, cy: f32, by: f32| {
            let top = cy - paper.look.middle() * by;
            // A long name gets as small as it has to.
            let wide = paper
                .canvas
                .width(&paper.look.cased(text), paper.look.cut_by(by));
            let fits = ((w - 2.0) / wide.max(0.1)).min(1.0);
            let top = top + paper.look.middle() * by * (1.0 - fits);
            paper.text_by(text, (cx, top), Align::Centre, by * fits, ink);
        };
        if let Some(under) = under {
            write(under, cy + 4.5 * scale, 0.5);
            cy -= 2.0 * scale;
        }
        let r = 2.8 * scale;
        let corners = match label {
            UP => [(-r, r * 0.6), (0.0, -r * 0.8), (r, r * 0.6)],
            DOWN => [(-r, -r * 0.6), (r, -r * 0.6), (0.0, r * 0.8)],
            TO_LEFT => [(r * 0.6, -r), (r * 0.6, r), (-r * 0.8, 0.0)],
            TO_RIGHT => [(-r * 0.6, -r), (r * 0.8, 0.0), (-r * 0.6, r)],
            _ => return write(label, cy, 1.0),
        };
        let [a, b, c] = corners.map(|(x, y)| (cx + x, cy + y));
        paper.canvas.triangle(a, b, c, ink);
    }
}

pub static MOUSE: Kind = Kind::new(
    ("mouse", "Mouse Strokes", Group::Player, "move"),
    "A dot, or a snake, that follows how you move the mouse.",
    || rows![
        "style": Opt::dropdown("Style", &[("dot", "Dot"), ("snake", "Snake")]).about("The snake draws the way the mouse went.") => "dot",
        "raw": Opt::switch("Follow the mouse itself").about("Instead of where you look, so it also moves when your view can't.") => false,
        "speed": Opt::slider("Sensitivity", 0.1, 5.0).step(0.1).unit("x") => 1.0,
        "room": Opt::slider("Room to move", 10.0, 200.0).step(5.0).about("Higher, and it takes a bigger flick to reach the edge.") => 60.0,
        "dot": Opt::slider("Dot size", 1.0, 30.0).step(0.5).unit("%").only_if("style", &["dot"]) => 9.0,
        "length": Opt::slider("Snake length", 100.0, 3000.0).step(50.0).unit(" ms").only_if("style", &["snake"]) => 750.0,
        "thick": Opt::slider("Snake thickness", 1.0, 30.0).step(0.5).unit("%").only_if("style", &["snake"]) => 5.0,
        "head": Opt::switch("Snake's head").about("A dot where the mouse is now.").only_if("style", &["snake"]) => true,
        "head_size": Opt::slider("Head size", 1.0, 30.0).step(0.5).unit("%").only_if("style", &["snake"]).only_with("head") => 4.5,
        "middle": Opt::switch("Dot in the middle") => true,
        "middle_size": Opt::slider("Middle dot size", 1.0, 30.0).step(0.5).unit("%").only_with("middle") => 5.0,
        "middle_colour": Opt::colour("Middle dot").at("General", "Colours").only_with("middle") => 0xFFFF_5555,
        "head_colour": Opt::colour("Snake's head").at("General", "Colours").only_if("style", &["snake"]).only_with("head") => 0xFF55_FFFF,
    ],
    || Box::new(Snake::default()),
)
.sized((48.0, 48.0), (16.0, 16.0))
.tags(&["aim", "mousestrokes", "flick"]);

/// How fast the dot goes back to the middle.
const DECAY: f32 = 6.0;
/// It is moved sixty times a second, however often the HUD is drawn.
const STEP: f64 = 1.0 / 60.0;
const POINTS: usize = 512;
/// The tail fades in this many steps, each one line.
const FADES: usize = 16;

#[derive(Default)]
struct Snake {
    /// From -1 to 1 each way, and when.
    trail: VecDeque<(f32, f32, f64)>,
    look: Option<(f32, f32)>,
    turned: (f32, f32),
    last: Option<f64>,
}

impl Snake {
    fn step(&mut self, set: Set, now: f64) {
        let passed = self.last.map_or(0.0, |last| now - last);
        if passed < 0.0 {
            self.trail.clear();
        } else if self.last.is_some() && passed < STEP * 0.9 {
            return;
        }
        self.last = Some(now);
        let decay = (-DECAY * passed.clamp(0.0, 0.1) as f32).exp();
        let (room, speed) = (set.num("room"), set.num("speed"));
        let (x, y) = self.trail.back().map_or((0.0, 0.0), |p| (p.0, p.1));
        let (dx, dy) = std::mem::take(&mut self.turned);
        let go = |at: f32, by: f32| {
            let to = ((at * room * decay + by * speed) / room).clamp(-1.0, 1.0);
            if to.abs() < 0.001 { 0.0 } else { to }
        };
        self.trail.push_back((go(x, dx), go(y, dy), now));
        let oldest = now - f64::from(set.num("length")) / 1000.0;
        while self.trail.len() > 1 && (self.trail[0].2 < oldest || self.trail.len() > POINTS) {
            self.trail.pop_front();
        }
    }
}

impl Widget for Snake {
    fn hear(&mut self, set: Set, facts: &Facts) {
        let raw = set.on("raw");
        if raw {
            for (_, what) in &facts.happened {
                if let Happened::Moved(x, y) = what {
                    self.turned.0 += x;
                    self.turned.1 += y;
                }
            }
        }
        let new = (facts.yaw, facts.pitch);
        if let Some((yaw, pitch)) = self.look.replace(new).filter(|_| !raw && facts.in_world) {
            self.turned.0 += (new.0 - yaw + 180.0).rem_euclid(360.0) - 180.0;
            self.turned.1 += new.1 - pitch;
        }
        if !facts.in_world {
            self.look = None;
        }
        self.step(set, facts.now);
    }

    fn content(&mut self, _: Set, _: &Facts, pen: &Pen) -> Content {
        let (w, h) = pen.look.fixed.unwrap_or((48.0, 48.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let side = w.min(h);
        let share = |key: &str| side * set.num(key) / 100.0;
        let snake = set.is("style", "snake");
        let radius = if snake {
            share("thick") / 2.0
        } else {
            share("dot")
        };
        let middle = (w / 2.0, h / 2.0);
        let reach = ((middle.0 - radius).max(0.0), (middle.1 - radius).max(0.0));
        let at = |x: f32, y: f32| (middle.0 + x * reach.0, middle.1 + y * reach.1);
        let ink = paper.look.ink;
        let example = [
            (-0.6, 0.35, 0.0),
            (-0.3, -0.35, 0.3),
            (0.1, 0.1, 0.6),
            (0.45, -0.3, 1.0),
        ];
        let trail: Vec<_> = if facts.example {
            example.to_vec()
        } else {
            self.trail.iter().copied().collect()
        };
        let head = trail.last().map_or(middle, |p| at(p.0, p.1));
        if snake {
            tail(paper, &trail, at, radius * 2.0, ink);
            if set.on("head") {
                paper
                    .canvas
                    .circle(head, share("head_size"), set.ink("head_colour"));
            }
        } else {
            paper.canvas.circle(head, radius, ink);
        }
        if set.on("middle") {
            let ink = set.ink("middle_colour");
            paper.canvas.circle(middle, share("middle_size"), ink);
        }
    }
}

/// The way the mouse went as one smooth line, its end the faintest.
fn tail(
    paper: &mut Paper,
    trail: &[(f32, f32, f64)],
    at: impl Fn(f32, f32) -> (f32, f32),
    width: f32,
    ink: u32,
) {
    let (Some(first), Some(last)) = (trail.first(), trail.last()) else {
        return;
    };
    let span = last.2 - first.2;
    let mut points: Vec<((f32, f32), f64)> = Vec::with_capacity(trail.len());
    for &(x, y, time) in trail {
        let (point, age) = (
            at(x, y),
            if span > 0.0 {
                (time - first.2) / span
            } else {
                1.0
            },
        );
        match points.last_mut() {
            // Hardly moved: only newer.
            Some((p, seen)) if (p.0 - point.0).abs() < 0.35 && (p.1 - point.1).abs() < 0.35 => {
                *seen = age;
            }
            _ => points.push((point, age)),
        }
    }
    let step = |age: f64| ((age * FADES as f64) as usize).min(FADES - 1);
    let mut from = 0;
    while from + 1 < points.len() {
        let shade = step(points[from + 1].1);
        let mut to = from + 1;
        while to + 1 < points.len() && step(points[to + 1].1) == shade {
            to += 1;
        }
        let mut line = vec![points[from].0];
        for i in from..to {
            curve(&mut line, &points, i);
        }
        let ink = fade(ink, (shade + 1) as f32 / FADES as f32);
        paper.canvas.path(&line, false, width, ink);
        from = to;
    }
}

/// The bend from point `i` to the next one, through both as their neighbours have it.
fn curve(line: &mut Vec<(f32, f32)>, points: &[((f32, f32), f64)], i: usize) {
    let point = |i: usize| points[i.min(points.len() - 1)].0;
    let (before, a, d, after) = (
        point(i.saturating_sub(1)),
        point(i),
        point(i + 1),
        point(i + 2),
    );
    let b = (a.0 + (d.0 - before.0) / 6.0, a.1 + (d.1 - before.1) / 6.0);
    let c = (d.0 - (after.0 - a.0) / 6.0, d.1 - (after.1 - a.1) / 6.0);
    let parts = ((d.0 - a.0).hypot(d.1 - a.1) / 1.5).ceil().clamp(1.0, 8.0) as usize;
    for part in 1..=parts {
        let t = part as f32 / parts as f32;
        let u = 1.0 - t;
        let mix = |a: f32, b: f32, c: f32, d: f32| {
            u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
        };
        line.push((mix(a.0, b.0, c.0, d.0), mix(a.1, b.1, c.1, d.1)));
    }
}

impl Pressed {
    /// Forward, left, back, right, jump, sneak, sprint, attack and use.
    fn all(self) -> [bool; 9] {
        [
            self.forward,
            self.left,
            self.back,
            self.right,
            self.jump,
            self.sneak,
            self.sprint,
            self.attack,
            self.use_item,
        ]
    }
}
