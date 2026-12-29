//! Snow that drifts behind the inventory, joined by lines, and moves with the cursor. A port of
//! REDACTION's Inventory Snow (Polyfrost, GPL-3.0).
use horizon_client_render::{
    hud::{HudAtlas, HudBatch},
    vision,
};
use std::{
    cell::RefCell,
    hash::{BuildHasher, Hasher, RandomState},
    time::Instant,
};
use vision_config::{Category, Colour, Opt, choice, settings};

choice! {
    pub enum Lines {
        All "all" "All flakes",
        Around "around_cursor" "Around the cursor",
        Cursor "to_cursor" "To the cursor",
    }
}

choice! {
    pub enum Range {
        Circle "circle" "Circle",
        Square "square" "Square",
    }
}

const NEAR: &[&str] = &["all", "around_cursor"];
const CURSOR: &[&str] = &["around_cursor", "to_cursor"];

settings! {
    pub struct Snow in SNOW = ("inventory_snow", "Inventory Snow",
        "Snow that drifts behind your inventory and chests, and moves with your cursor.",
        Category::Render, "enabled", icon = "sparkles") {
        enabled: bool = false => Opt::switch("Enabled").at("Snow", "Snow"),
        preview: () = () => Opt::drawing("Preview", "snow").at("Snow", "Snow"),
        amount: f32 = 100.0 => Opt::slider("Snow amount", 50.0, 1000.0).step(1.0).about("How many flakes are on the screen.").at("Snow", "Snow").needs("enabled"),
        colour: Colour = Colour::WHITE => Opt::colour("Snow colour").about("With a gradient, each flake has a colour of it.").at("Snow", "Snow").needs("enabled"),
        variation: f32 = 0.8 => Opt::slider("Size variation", 0.0, 1.0).step(0.05).at("Snow", "Snow").needs("enabled"),
        drift: f32 = 1.0 => Opt::slider("Drift speed", 0.0, 5.0).step(0.05).about("How quickly the snow moves around.").at("Snow", "Snow").needs("enabled"),
        gravity: f32 = 0.0 => Opt::slider("Gravity", -2.0, 2.0).step(0.05).at("Snow", "Snow").needs("enabled"),
        above: bool = true => Opt::switch("Above the dimming").about("Draws the snow over the darkening behind the menu, not under it.").at("Snow", "Snow").needs("enabled"),
        glow: bool = false => Opt::switch("Snow glow").about("A soft glow round each flake.").at("Snow", "Snow").needs("enabled"),

        lines: bool = true => Opt::switch("Draw lines").about("Joins flakes with lines.").at("Snow", "Lines").needs("enabled"),
        mode: Lines = Lines::All => Opt::dropdown("What they join", Lines::CHOICES).at("Snow", "Lines").needs("enabled").needs("lines"),
        distance: f32 = 50.0 => Opt::slider("Line distance", 10.0, 150.0).step(1.0).about("How near two flakes must be to be joined.").at("Snow", "Lines").needs("enabled").needs("lines").only_if("mode", NEAR),
        range: f32 = 70.0 => Opt::slider("Cursor range", 10.0, 300.0).step(1.0).about("How near the cursor a flake must be for its lines.").at("Snow", "Lines").needs("enabled").needs("lines").only_if("mode", CURSOR),
        shape: Range = Range::Circle => Opt::radio("Range shape", Range::CHOICES).about("Whether both distances are of a circle or a square.").at("Snow", "Lines").needs("enabled").needs("lines"),
        line_colour: Colour = Colour::WHITE => Opt::colour("Line colour").at("Snow", "Lines").needs("enabled").needs("lines"),
        flake_colours: bool = false => Opt::switch("Use flake colours").about("Each line has the colours of the flakes it joins.").at("Snow", "Lines").needs("enabled").needs("lines"),
        width: f32 = 1.0 => Opt::slider("Line width", 0.1, 5.0).step(0.1).at("Snow", "Lines").needs("enabled").needs("lines"),
        thin: bool = true => Opt::switch("Thin with distance").about("Lines get thinner as they start to go out of range.").at("Snow", "Lines").needs("enabled").needs("lines"),
        fade: bool = true => Opt::switch("Fade with distance").about("Lines get fainter as they start to go out of range.").at("Snow", "Lines").needs("enabled").needs("lines"),
        line_glow: bool = false => Opt::switch("Line glow").about("A soft glow round the lines.").at("Snow", "Lines").needs("enabled").needs("lines"),

        parallax: bool = true => Opt::switch("Parallax").about("The flakes shift as the cursor moves.").at("Cursor", "Parallax").needs("enabled"),
        strength: f32 = 25.0 => Opt::slider("Parallax strength", 1.0, 50.0).step(1.0).about("How far they shift.").at("Cursor", "Parallax").needs("enabled").needs("parallax"),
        smoothing: f32 = 25.0 => Opt::slider("Parallax speed", 1.0, 50.0).step(1.0).about("How fast they follow the cursor.").at("Cursor", "Parallax").needs("enabled").needs("parallax"),
        falloff: bool = true => Opt::switch("Stronger near the cursor").about("Flakes near the cursor shift more, rather than all alike.").at("Cursor", "Parallax").needs("enabled").needs("parallax"),
        radius: f32 = 250.0 => Opt::slider("Parallax radius", 20.0, 400.0).step(1.0).at("Cursor", "Parallax").needs("enabled").needs("parallax").needs("falloff"),
        repel: bool = true => Opt::switch("Cursor pushes").about("Pushes the flakes round. Hold the right mouse button to pull them in.").at("Cursor", "Pushing").needs("enabled"),
        on_click: bool = true => Opt::switch("Only while clicking").about("Pushes only while the left mouse button is held. The right one still pulls.").at("Cursor", "Pushing").needs("enabled").needs("repel"),
        push_radius: f32 = 60.0 => Opt::slider("Push radius", 10.0, 200.0).step(1.0).at("Cursor", "Pushing").needs("enabled").needs("repel"),
        push: f32 = 0.6 => Opt::slider("Push strength", 0.1, 3.0).step(0.05).at("Cursor", "Pushing").needs("enabled").needs("repel"),
        fade_in: bool = true => Opt::switch("Fade in").about("Fades everything in when a menu opens.").at("Snow", "Opening").needs("enabled"),
        grow_in: bool = false => Opt::switch("Grow in").about("Everything grows when a menu opens.").at("Snow", "Opening").needs("enabled"),
        opening: f32 = 8.0 => Opt::slider("Opening speed", 1.0, 30.0).step(1.0).at("Snow", "Opening").needs("enabled"),
    }
}

/// `argb` with `alpha` (0 to 1) of its own.
pub(crate) fn faded(argb: u32, alpha: f32) -> u32 {
    let own = (argb >> 24) as f32 * alpha.clamp(0.0, 1.0);
    argb & 0x00FF_FFFF | (own as u32) << 24
}

/// The cursor, in GUI pixels, and its buttons.
#[derive(Clone, Copy, Default)]
pub struct Cursor {
    pub at: [f32; 2],
    pub left: bool,
    pub right: bool,
}

/// The radius of the biggest flakes.
const BIGGEST: f32 = 1.6;
const MOST_LINES: usize = 20_000;

struct Flake {
    /// Where it would be without the cursor.
    base: [f32; 2],
    at: [f32; 2],
    speed: [f32; 2],
    push: [f32; 2],
    /// What it drew of the sizes and of the gradient, 0 to 1.
    roll: f32,
    shade: f32,
    colour: u32,
}

impl Flake {
    fn size(&self, set: &Snow) -> f32 {
        BIGGEST * (1.0 - set.variation * self.roll)
    }

    fn step(&mut self, set: &Snow, frames: f32, margin: f32, size: [f32; 2]) {
        const DRAG: f32 = 0.92;
        let drag = DRAG.powf(frames);
        for (i, gravity) in [0.0, set.gravity].into_iter().enumerate() {
            let base = &mut self.base[i];
            *base += (self.speed[i] * set.drift + gravity + self.push[i]) * frames;
            self.push[i] *= drag;
            // Out on one side, in on the other.
            let span = size[i] + 2.0 * margin;
            if *base > size[i] + margin {
                *base -= span;
            } else if *base < -margin {
                *base += span;
            }
        }
    }

    fn off(&self, [w, h]: [f32; 2], by: f32) -> bool {
        let [x, y] = self.at;
        x < -by || y < -by || x > w + by || y > h + by
    }
}

struct Line {
    corners: [[f32; 2]; 4],
    ends: [u32; 2],
}

/// The snow of one place it falls in.
pub struct Fall {
    flakes: Vec<Flake>,
    lines: Vec<Line>,
    size: [f32; 2],
    cursor: Option<[f32; 2]>,
    parallax: f32,
    open: f32,
    last: Instant,
    screen: String,
    /// How it came up when it was last shown: it does again when that changes.
    opening: Option<(bool, bool, f32)>,
    seed: u64,
}

impl Default for Fall {
    fn default() -> Self {
        Self {
            flakes: Vec::new(),
            lines: Vec::new(),
            size: [0.0; 2],
            cursor: None,
            parallax: 0.0,
            open: 0.0,
            last: Instant::now(),
            screen: String::new(),
            opening: None,
            seed: RandomState::new().build_hasher().finish() | 1,
        }
    }
}

fn range(set: &Snow, [dx, dy]: [f32; 2]) -> f32 {
    match set.shape {
        Range::Square => dx.abs().max(dy.abs()),
        Range::Circle => dx.hypot(dy),
    }
}

fn between(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [b[0] - a[0], b[1] - a[1]]
}

/// How far outside the screen flakes still are, for whatever reaches in from them.
fn margin(set: &Snow) -> f32 {
    let lines = match set.mode {
        _ if !set.lines => 0.0,
        Lines::Cursor => set.range,
        _ => set.distance,
    };
    8.0 + lines + if set.parallax { set.strength } else { 0.0 }
}

impl Fall {
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }

    fn fill(&mut self, count: usize, margin: f32, size: [f32; 2]) {
        self.size = size;
        self.flakes = (0..count)
            .map(|_| {
                let base = size.map(|s| self.random() * (s + 2.0 * margin) - margin);
                Flake {
                    base,
                    at: base,
                    speed: [self.random() * 0.5, self.random() * 0.5],
                    push: [0.0; 2],
                    roll: self.random(),
                    shade: self.random(),
                    colour: 0,
                }
            })
            .collect();
    }

    /// Moves the snow on to now. `opened` when what it is behind has just come up.
    pub fn step(&mut self, set: &Snow, size: [f32; 2], cursor: Cursor, opened: bool) {
        let seconds = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.go(set, size, cursor, (seconds, opened));
    }

    fn go(&mut self, set: &Snow, size: [f32; 2], cursor: Cursor, (seconds, opened): (f32, bool)) {
        let margin = margin(set);
        let area = |by: f32| (size[0] + by) * (size[1] + by);
        let count = (set.amount * area(2.0 * margin) / area(0.0).max(1.0)).round() as usize;
        if self.flakes.len() != count || self.size != size {
            self.fill(count, margin, size);
        }
        let ease = |speed: f32| 1.0 - (-seconds * speed).exp();
        match opened {
            true => self.open = 0.0,
            false => self.open += (1.0 - self.open) * ease(set.opening),
        }
        // The speeds are of a game at 60 frames a second.
        let frames = (seconds * 60.0).min(5.0);

        let follow = ease(set.smoothing);
        let smooth = self.cursor.get_or_insert(cursor.at);
        for (s, to) in smooth.iter_mut().zip(cursor.at) {
            *s += (to - *s) * follow;
        }
        let smooth = *smooth;
        let wanted = if set.parallax { 1.0 } else { 0.0 };
        self.parallax += (wanted - self.parallax) * follow;
        let shift = [0, 1].map(|i| {
            let half = size[i] / 2.0;
            (half - smooth[i]) / half.max(1.0) * set.strength * self.parallax
        });

        let pushes = match () {
            _ if !set.repel => 0.0,
            _ if cursor.right => -1.0,
            _ if !set.on_click || cursor.left => 1.0,
            _ => 0.0,
        };
        for flake in &mut self.flakes {
            let away = between(cursor.at, flake.at);
            let far = away[0].hypot(away[1]);
            if pushes != 0.0 && far > 0.0 && far < set.push_radius {
                let force = pushes * set.push * (1.0 - far / set.push_radius) * frames / far;
                flake.push[0] += away[0] * force;
                flake.push[1] += away[1] * force;
            }
            flake.step(set, frames, margin, size);
            // The bigger, the nearer, and the more it shifts.
            let mut weight = flake.size(set) / BIGGEST;
            if set.falloff {
                let far = range(set, between(smooth, flake.base));
                weight *= (1.0 - far / set.radius).max(0.0);
            }
            flake.at = [0, 1].map(|i| flake.base[i] + shift[i] * weight);
            flake.colour = set.colour.along(flake.shade);
        }
        self.lines.clear();
        if set.lines {
            self.join(set, cursor.at, margin);
        }
    }

    fn join(&mut self, set: &Snow, cursor: [f32; 2], margin: f32) {
        let ink = set.line_colour.now();
        let colour = |flake: &Flake| if set.flake_colours { flake.colour } else { ink };
        let near = |flake: &Flake| range(set, between(cursor, flake.at)) < set.range;
        let look = Look {
            set,
            grown: if set.grow_in { self.open } else { 1.0 },
            seen: if set.fade_in { self.open } else { 1.0 },
        };
        if set.mode == Lines::Cursor {
            let to = self.flakes.iter().filter(|f| near(f));
            let lines =
                to.filter_map(|f| look.line([f.at, cursor], [colour(f), ink], set.range, 1.0));
            self.lines = lines.take(MOST_LINES).collect();
            return;
        }
        let all = set.mode == Lines::All;
        let size = self.size;
        let pad = set.width / 2.0;
        // As strong as the end nearer the cursor, fading over the last third.
        let strength = |flake: &Flake| {
            let inside = 1.0 - range(set, between(cursor, flake.at)) / set.range;
            (inside * 3.0).clamp(0.0, 1.0)
        };
        let grid = Grid::new(&self.flakes, size, set.distance, margin);
        for (i, flake) in self.flakes.iter().enumerate() {
            if self.lines.len() >= MOST_LINES {
                break;
            }
            if match all {
                true => flake.off(size, set.distance + pad),
                false => !near(flake),
            } {
                continue;
            }
            for j in grid.near(flake.at) {
                let other = &self.flakes[j];
                // Every pair once, by whichever of the two gets this far.
                if j == i || j < i && (all || near(other)) {
                    continue;
                }
                if range(set, between(flake.at, other.at)) >= set.distance {
                    continue;
                }
                let passes = (0..2).all(|axis| {
                    let (a, b) = (flake.at[axis], other.at[axis]);
                    a.max(b) >= -pad && a.min(b) <= size[axis] + pad
                });
                if all && !passes {
                    continue;
                }
                let strong = if all {
                    1.0
                } else {
                    strength(flake).max(strength(other))
                };
                let ends = [colour(flake), colour(other)];
                let line = look.line([flake.at, other.at], ends, set.distance, strong);
                self.lines.extend(line);
            }
        }
    }

    /// Moves it on and draws it where the settings show it, with the screen's corner at `from`.
    pub fn preview(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        from: [f32; 2],
        cursor: Cursor,
    ) {
        /// Longer than a slow frame, which is no opening.
        const AWAY: f32 = 1.0;
        let set = SNOW.get();
        let opening = (set.fade_in, set.grow_in, set.opening);
        let opened = self.opening.replace(opening) != Some(opening);
        let opened = opened || self.last.elapsed().as_secs_f32() > AWAY;
        self.step(&set, [batch.width, batch.height], cursor, opened);
        self.draw(&set, batch, atlas, from);
    }

    /// Draws it with the screen's corner at `from`.
    pub fn draw(&self, set: &Snow, batch: &mut HudBatch, atlas: &HudAtlas, from: [f32; 2]) {
        let place = |[x, y]: [f32; 2]| [x + from[0], y + from[1]];
        for line in &self.lines {
            let [a, b] = line.ends;
            let corners = line.corners.map(place);
            if set.line_glow {
                for (wide, alpha) in [(5.0, 0.10), (3.0, 0.18)] {
                    let round = widened(corners, wide);
                    let [a, b] = [a, b].map(|c| faded(c, alpha));
                    vision::shaded(batch, atlas, round, [a, b, b, a]);
                }
            }
            vision::shaded(batch, atlas, corners, [a, b, b, a]);
        }
        let grown = if set.grow_in { self.open } else { 1.0 };
        let seen = if set.fade_in { self.open } else { 1.0 };
        for flake in &self.flakes {
            let size = flake.size(set) * grown;
            if flake.off(self.size, size) {
                continue;
            }
            let (at, colour) = (place(flake.at), faded(flake.colour, seen));
            if set.glow {
                for (wide, alpha) in [(4.0, 0.08), (2.8, 0.12), (1.8, 0.22)] {
                    vision::dot(batch, at, size * wide, faded(colour, alpha));
                }
            }
            vision::dot(batch, at, size, colour);
        }
    }
}

/// A line's corners `by` times as wide.
fn widened(corners: [[f32; 2]; 4], by: f32) -> [[f32; 2]; 4] {
    let [a, b, c, d] = corners;
    let out = |from: [f32; 2], to: [f32; 2]| {
        [0, 1].map(|i| {
            let mid = (from[i] + to[i]) / 2.0;
            mid + (from[i] - mid) * by
        })
    };
    [out(a, d), out(b, c), out(c, b), out(d, a)]
}

struct Look<'a> {
    set: &'a Snow,
    grown: f32,
    seen: f32,
}

impl Look<'_> {
    /// A line that ends when it is as long as `limit`.
    fn line(
        &self,
        [a, b]: [[f32; 2]; 2],
        colours: [u32; 2],
        limit: f32,
        strength: f32,
    ) -> Option<Line> {
        let way = between(a, b);
        let long = way[0].hypot(way[1]);
        if long <= 0.0 {
            return None;
        }
        let reach = (range(self.set, way) / limit).clamp(0.0, 1.0);
        let thin = if self.set.thin {
            (1.0 - reach) * strength
        } else {
            1.0
        };
        let half = self.set.width / 2.0 * self.grown * thin;
        let side = [way[1] / long * half, -way[0] / long * half];
        let at = |p: [f32; 2], by: f32| [p[0] + side[0] * by, p[1] + side[1] * by];
        let left = if self.set.fade { 1.0 - reach } else { 1.0 };
        Some(Line {
            corners: [at(a, 1.0), at(b, 1.0), at(b, -1.0), at(a, -1.0)],
            ends: colours.map(|c| faded(c, left * strength * self.seen)),
        })
    }
}

/// The flakes by where they are, in cells as big as a line is long.
struct Grid {
    size: [usize; 2],
    cell: f32,
    margin: f32,
    starts: Vec<usize>,
    order: Vec<usize>,
}

impl Grid {
    fn new(flakes: &[Flake], size: [f32; 2], reach: f32, margin: f32) -> Self {
        let cell = reach.ceil().max(1.0);
        let margin = margin.ceil();
        let count = |s: f32| (((s + 2.0 * margin) / cell) as usize).max(1);
        let mut grid = Self {
            size: size.map(count),
            cell,
            margin,
            starts: Vec::new(),
            order: vec![0; flakes.len()],
        };
        let mut starts = vec![0; grid.size[0] * grid.size[1] + 1];
        for flake in flakes {
            starts[grid.index(flake.at) + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut next = starts.clone();
        for (i, flake) in flakes.iter().enumerate() {
            let at = &mut next[grid.index(flake.at)];
            grid.order[*at] = i;
            *at += 1;
        }
        grid.starts = starts;
        grid
    }

    fn cell(&self, at: [f32; 2]) -> [usize; 2] {
        [0, 1]
            .map(|i| (((at[i] + self.margin) / self.cell).max(0.0) as usize).min(self.size[i] - 1))
    }

    fn index(&self, at: [f32; 2]) -> usize {
        let [x, y] = self.cell(at);
        y * self.size[0] + x
    }

    /// Every flake in the cell of `at` and those round it.
    fn near(&self, at: [f32; 2]) -> impl Iterator<Item = usize> + '_ {
        let [x, y] = self.cell(at);
        let round = |v: usize, most: usize| v.saturating_sub(1)..=(v + 1).min(most - 1);
        round(y, self.size[1]).flat_map(move |row| {
            let across = round(x, self.size[0]);
            let row = row * self.size[0];
            let (from, to) = (row + across.start(), row + across.end());
            self.order[self.starts[from]..self.starts[to + 1]]
                .iter()
                .copied()
        })
    }
}

thread_local! {
    static BEHIND: RefCell<Fall> = RefCell::default();
}

/// Longer since the last frame than this, the menu was closed in between.
const CLOSED: f32 = 0.3;

/// Moves the snow behind the menu `screen` on. Whether it goes over the dimming; None without snow.
pub fn behind(screen: &str, size: [f32; 2], cursor: Cursor) -> Option<bool> {
    let set = SNOW.get();
    if !set.enabled {
        return None;
    }
    BEHIND.with_borrow_mut(|fall| {
        let opened = fall.screen != screen || fall.last.elapsed().as_secs_f32() > CLOSED;
        if opened {
            fall.screen = screen.to_owned();
            // Where the cursor went in between is no movement.
            fall.cursor = None;
        }
        fall.step(&set, size, cursor, opened);
    });
    Some(set.above)
}

/// Draws what [`behind`] moved.
pub fn draw(batch: &mut HudBatch, atlas: &HudAtlas) {
    let set = SNOW.get();
    BEHIND.with_borrow(|fall| fall.draw(&set, batch, atlas, [0.0; 2]));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [480.0, 270.0];

    fn fallen(set: &Snow, cursor: Cursor) -> Fall {
        let mut fall = Fall {
            seed: 7,
            ..Fall::default()
        };
        fall.go(set, SIZE, cursor, (0.016, true));
        fall
    }

    #[test]
    fn the_screen_has_as_many_flakes_as_are_asked_for() {
        let set = Snow::default();
        let mut on = 0;
        for seed in 1..20 {
            let mut fall = Fall {
                seed,
                ..Fall::default()
            };
            fall.go(&set, SIZE, Cursor::default(), (0.0, true));
            on += fall.flakes.iter().filter(|f| !f.off(SIZE, 0.0)).count();
        }
        let mean = on as f32 / 19.0;
        assert!((85.0..115.0).contains(&mean), "{mean}");
    }

    #[test]
    fn it_fades_in_and_stays_round_the_screen() {
        let set = Snow {
            drift: 5.0,
            gravity: -2.0,
            ..Default::default()
        };
        let mut fall = fallen(&set, Cursor::default());
        assert_eq!(fall.open, 0.0);
        for _ in 0..900 {
            fall.go(&set, SIZE, Cursor::default(), (0.05, false));
        }
        assert!(fall.open > 0.99);
        let by = margin(&set) + 1.0;
        assert!(fall.flakes.iter().all(|f| {
            let [x, y] = f.base;
            x >= -by && y >= -by && x <= SIZE[0] + by && y <= SIZE[1] + by
        }));
    }

    #[test]
    fn every_pair_in_reach_has_one_line() {
        let set = Snow {
            amount: 300.0,
            parallax: false,
            ..Default::default()
        };
        let mut fall = fallen(&set, Cursor::default());
        // Lines are drawn once the flakes are where they are.
        fall.go(&set, SIZE, Cursor::default(), (0.0, false));
        let mut pairs = 0;
        for (i, a) in fall.flakes.iter().enumerate() {
            for b in &fall.flakes[..i] {
                let near = range(&set, between(a.at, b.at)) < set.distance;
                let sees = |axis: usize| {
                    let (a, b) = (a.at[axis], b.at[axis]);
                    a.max(b) >= -0.5 && a.min(b) <= SIZE[axis] + 0.5
                };
                pairs += usize::from(near && sees(0) && sees(1));
            }
        }
        assert!(pairs > 100);
        assert_eq!(fall.lines.len(), pairs);
    }

    #[test]
    fn the_cursor_joins_pushes_and_pulls() {
        let set = Snow {
            mode: Lines::Cursor,
            amount: 1000.0,
            drift: 0.0,
            parallax: false,
            ..Default::default()
        };
        let still = Cursor {
            at: [240.0, 135.0],
            ..Default::default()
        };
        let far = |f: &Flake| range(&set, between(still.at, f.at));
        let fall = fallen(&set, still);
        let near = fall.flakes.iter().filter(|f| far(f) < set.range).count();
        assert!(near > 20 && fall.lines.len() == near);

        // How much further from the cursor those in reach of it are after a while of it.
        let moved = |cursor: Cursor| {
            let mut fall = fallen(&set, still);
            let all = 0..fall.flakes.len();
            let reached: Vec<usize> = all.filter(|i| far(&fall.flakes[*i]) < 50.0).collect();
            let sum = |fall: &Fall| reached.iter().map(|i| far(&fall.flakes[*i])).sum::<f32>();
            let before = sum(&fall);
            for _ in 0..8 {
                fall.go(&set, SIZE, cursor, (0.016, false));
            }
            sum(&fall) - before
        };
        let (left, right) = (true, true);
        assert_eq!(moved(still), 0.0);
        assert!(moved(Cursor { left, ..still }) > 100.0);
        assert!(moved(Cursor { right, ..still }) < -100.0);
    }
}
