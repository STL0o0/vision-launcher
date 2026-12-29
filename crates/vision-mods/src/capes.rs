//! Capes that wave: a rope of 16 pieces swung by how the player moves, and the mesh it makes. A
//! port of LegacyWaveyCapes (Polyfrost, GPL-3.0), based on tr7zw's Wavey Capes.
use std::{sync::LazyLock, time::Instant};
use vision_config::{Category, Opt, choice, settings};

choice! {
    pub enum Style {
        Smooth "smooth" "Smooth",
        Blocky "blocky" "Blocky",
    }
}

choice! {
    pub enum Movement {
        Classic "classic" "Classic",
        Simulation "simulation" "Simulation",
        Simulation3d "simulation3d" "Simulation V2",
        Dungeons "dungeons" "Dungeons",
    }
}

settings! {
    pub struct Capes in CAPES = ("capes", "Wavy Capes",
        "Capes swing and bend with how a player moves, instead of being a stiff board.",
        Category::Render, "enabled", icon = "layers") {
        enabled: bool = false => Opt::switch("Enabled").at("General", "Look"),
        style: Style = Style::Smooth => Opt::radio("Cape style", Style::CHOICES)
            .about("Whether the cape bends as one surface or in steps.").at("General", "Look").needs("enabled"),
        wind: bool = false => Opt::switch("Wind").about("A wave that travels down the cape.").at("General", "Look").needs("enabled"),
        movement: Movement = Movement::Simulation3d => Opt::dropdown("Cape movement", Movement::CHOICES)
            .about("What swings the cape. Classic is Minecraft's own swing, bent.").at("General", "Movement").needs("enabled"),
        gravity: f32 = 25.0 => Opt::slider("Gravity", 5.0, 32.0).step(1.0)
            .about("How strongly the cape is pulled down.").at("General", "Movement").needs("enabled").only_if("movement", MOVED),
        height: f32 = 6.0 => Opt::slider("Up and down", 4.0, 16.0).step(1.0)
            .about("How much jumping and falling lift the cape.").at("General", "Movement").needs("enabled").only_if("movement", MOVED),
        strafe: f32 = 2.0 => Opt::slider("Sideways", 1.0, 10.0).step(1.0)
            .about("How much moving sideways swings the cape.").at("General", "Movement").needs("enabled").only_if("movement", SIDEWAYS),
    }
}

const MOVED: &[&str] = &["simulation", "simulation3d", "dungeons"];
const SIDEWAYS: &[&str] = &["simulation3d", "dungeons"];

/// The pieces a cape is made of, one for each row of its texture's pixels.
pub const PARTS: usize = 16;
const N: usize = PARTS;

pub fn active() -> bool {
    CAPES.get().enabled
}

/// A player in one tick, or between two for drawing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wearer {
    /// The point that trails the player, from where the player is.
    pub drift: [f64; 3],
    /// How far the player went since the last tick.
    pub moved: [f64; 3],
    /// The body's and the player's own turn, in degrees.
    pub body_yaw: f32,
    pub yaw: f32,
    pub sneaking: bool,
    pub underwater: bool,
}

/// One player's cape.
#[derive(Clone, Debug)]
pub struct Cape {
    movement: Movement,
    now: [[f32; 3]; N],
    before: [[f32; 3]; N],
    gravity: f32,
    sneaking: bool,
}

impl Cape {
    /// Moves the cape of a player on by a tick, making it first when there is none.
    pub fn tick(cape: &mut Option<Box<Self>>, wearer: &Wearer) {
        let set = CAPES.get();
        if !set.enabled || set.movement == Movement::Classic {
            *cape = None;
            return;
        }
        if cape.as_ref().is_none_or(|c| c.movement != set.movement) {
            const SETTLES: usize = 5;
            let mut new = Self::new(set.movement);
            new.push([1.0, 1.0, 0.0]);
            for _ in 0..SETTLES {
                new.step(&set, wearer);
            }
            *cape = Some(Box::new(new));
        }
        if let Some(cape) = cape {
            cape.step(&set, wearer);
        }
    }

    fn new(movement: Movement) -> Self {
        let now = std::array::from_fn(|i| {
            let i = i as f32;
            let slanted = movement == Movement::Simulation3d;
            [if slanted { -i } else { 0.0 }, -i, 0.0]
        });
        Self {
            movement,
            now,
            before: [[0.0; 3]; N],
            gravity: 0.0,
            sneaking: false,
        }
    }

    fn step(&mut self, set: &Capes, w: &Wearer) {
        let body = w.body_yaw.to_radians();
        let (forward, sideways) = (f64::from(body.sin()), f64::from(-body.cos()));
        let height = f64::from(set.height) * if w.underwater { 2.0 } else { 1.0 };
        self.gravity = set.gravity / if w.underwater { 10.0 } else { 1.0 };
        let fall = (-w.moved[1] * 10.0).clamp(0.0, 1.0);
        let crouched = w.sneaking && !self.sneaking;
        self.sneaking = w.sneaking;
        let yaw = w.yaw.to_radians();
        let strafe = yaw.cos() * w.moved[0] as f32 + yaw.sin() * w.moved[2] as f32;
        let bump = |by: f64| if crouched { by } else { 0.0 };
        self.push([
            (w.drift[0] * forward + w.drift[2] * sideways + fall + bump(3.0)) as f32,
            (w.moved[1] * height + bump(1.0)) as f32,
            -strafe * set.strafe,
        ]);
        self.simulate();
    }

    fn push(&mut self, [x, y, z]: [f32; 3]) {
        self.before[0] = self.now[0];
        self.now[0][0] += x;
        self.now[0][1] += y;
        if self.movement != Movement::Simulation {
            self.now[0][2] += z;
        }
    }

    fn simulate(&mut self) {
        self.fall();
        self.stay_behind();
        match self.movement {
            Movement::Classic => {}
            Movement::Simulation => {
                self.stiffen();
                self.pull(3);
            }
            Movement::Simulation3d => {
                self.part(32);
                self.pull(3);
                self.part(32);
                for i in 1..N - 2 {
                    self.unbend(i, 20.0);
                }
            }
            Movement::Dungeons => {
                self.pull(30);
                for i in 1..N - 1 {
                    self.unbend(i, if i == N / 2 { 20.0 } else { 0.0 });
                }
                self.part(10);
            }
        }
        // Each piece hangs one length from the one before it.
        for i in 0..N - 1 {
            let way = unit(sub(self.now[i], self.now[i + 1]));
            self.now[i + 1] = sub(self.now[i], way);
        }
    }

    fn fall(&mut self) {
        /// A tick, in seconds.
        const TICK: f32 = 0.05;
        for i in 1..N {
            self.before[i] = self.now[i];
            self.now[i][1] -= self.gravity * TICK;
        }
    }

    /// Keeps the cape out of its wearer's back and not too far to the sides.
    fn stay_behind(&mut self) {
        let first = self.now[0];
        for (i, at) in self.now.iter_mut().enumerate().skip(1) {
            at[0] = at[0].min(first[0]);
            let reach = i as f32 / N as f32;
            let most = reach * reach * 5.0;
            at[2] = at[2].clamp(first[2] - most, first[2] + most);
        }
    }

    fn pull(&mut self, times: usize) {
        for _ in 0..times {
            for i in (0..N - 1).rev() {
                self.separate(i, i + 1);
            }
        }
    }

    /// Puts two pieces one length apart, the first of all staying where it is.
    fn separate(&mut self, a: usize, b: usize) {
        let (from, to) = (self.now[a], self.now[b]);
        let half = unit(sub(from, to)).map(|v| v / 2.0);
        let middle: [f32; 3] = std::array::from_fn(|k| (from[k] + to[k]) / 2.0);
        if a != 0 {
            self.now[a] = std::array::from_fn(|k| middle[k] + half[k]);
        }
        self.now[b] = sub(middle, half);
    }

    /// Takes the cape apart where it runs through itself.
    fn part(&mut self, most: usize) {
        let mut fixes = 0;
        loop {
            let mut clipped = false;
            for a in 0..N {
                for b in a + 1..N {
                    let d = sub(self.now[a], self.now[b]);
                    if d.iter().map(|v| v * v).sum::<f32>() < 0.99 {
                        clipped = true;
                        fixes += 1;
                        self.separate(a, b);
                    }
                }
            }
            if !clipped || fixes >= most {
                return;
            }
        }
    }

    fn unbend(&mut self, i: usize, most: f64) {
        let [before, here, next] = [self.now[i - 1], self.now[i], self.now[i + 1]];
        let to = |at: [f32; 3]| [0, 1].map(|k| f64::from(before[k] - at[k]));
        let ([ax, ay], [bx, by]) = (to(here), to(next));
        let bend = (ax * by - ay * bx).atan2(ax * bx + ay * by).to_degrees();
        for (over, turn) in [(bend < -most, -most * 2.0), (bend > most, most * 2.0)] {
            if over {
                let [dx, dy] = [0, 1].map(|k| f64::from(here[k] - before[k]));
                let (sin, cos) = turn.to_radians().sin_cos();
                self.now[i + 1] = [
                    (dx * cos - dy * sin) as f32 + here[0],
                    (dx * sin + dy * cos) as f32 + here[1],
                    here[2] * 2.0 - before[2],
                ];
            }
        }
    }

    /// Keeps each joint within 5 degrees of straight.
    fn stiffen(&mut self) {
        for i in (1..N - 1).rev() {
            let [before, here, next] = [self.now[i - 1], self.now[i], self.now[i + 1]];
            let way = |at: [f32; 3]| f64::from(at[1] - here[1]).atan2(f64::from(at[0] - here[0]));
            let mut angle = (way(next) - way(before)).to_degrees();
            if angle > 360.0 {
                angle -= 360.0;
            }
            if angle < -360.0 {
                angle += 360.0;
            }
            let target = match angle.abs() {
                a if a < 175.0 => 176.0,
                a if a > 185.0 => 184.0,
                _ => continue,
            };
            let (sin, cos) = f64::to_radians(if angle < 0.0 { -target } else { target }).sin_cos();
            let [dx, dy] = [0, 1].map(|k| f64::from(before[k] - here[k]));
            self.now[i + 1][0] = (dx * cos - dy * sin) as f32 + here[0];
            self.now[i + 1][1] = (dx * sin + dy * cos) as f32 + here[1];
        }
    }

    fn between(&self, partial: f32) -> [[f32; 3]; N] {
        std::array::from_fn(|i| {
            let (a, b) = (self.before[i], self.now[i]);
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * partial)
        })
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|k| a[k] - b[k])
}

fn unit(v: [f32; 3]) -> [f32; 3] {
    let length = v.iter().map(|v| v * v).sum::<f32>().sqrt();
    if length < 1e-4 {
        [0.0; 3]
    } else {
        v.map(|v| v / length)
    }
}

/// How Minecraft would swing a cape.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hang {
    /// `capeFlap`, `capeLean` and `capeLean2`, in degrees.
    pub swing: [f32; 3],
    pub underwater: bool,
}

/// A flat piece of the cape: its corners in pixels from the top of the wearer's body, with their place in the
/// texture (0 to 1), and which way it faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [[f32; 5]; 4],
    pub normal: [f32; 3],
}

/// How far a cape stands off when it hangs still.
const REST: f32 = 6.0;

/// The cape as it is at `partial` between two ticks.
pub fn shape(cape: Option<&Cape>, partial: f32, hang: &Hang) -> Vec<Quad> {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    let set = CAPES.get();
    let wind = |part: usize| {
        if !set.wind {
            return 0.0;
        }
        let ms = START.elapsed().as_millis();
        let phase = (ms / if hang.underwater { 9 } else { 3 } % 360) as f64;
        let reach = (part + 1) as f64 / N as f64;
        ((reach * 360.0 - phase).to_radians().sin() * 3.0) as f32
    };
    let poses = match cape {
        Some(cape) => swung(&cape.between(partial), wind),
        None => classic(hang, wind),
    };
    mesh(&poses, set.style == Style::Smooth)
}

/// Where a cape is tied: at the back of the body.
fn anchor() -> Pose {
    let mut pose = Pose::default();
    pose.shift([0.0, 0.0, 0.125]);
    pose
}

fn classic(hang: &Hang, wind: impl Fn(usize) -> f32) -> [Pose; N] {
    let [flap, swing, lean] = hang.swing;
    std::array::from_fn(|part| {
        let ease = (part as f32 / N as f32 * std::f32::consts::FRAC_PI_2).sin();
        let mut pose = anchor();
        let swing = (swing * ease).clamp(0.0, 150.0 * ease) / 2.0;
        pose.turn(0, REST + swing + flap + wind(part));
        pose.turn(2, lean / 2.0);
        pose.turn(1, 180.0 - lean / 2.0);
        pose
    })
}

fn swung(at: &[[f32; 3]; N], wind: impl Fn(usize) -> f32) -> [Pose; N] {
    /// Where a piece bends, in pixels from its edge.
    const INSET: f32 = 0.48;
    let base = at[0];
    std::array::from_fn(|part| {
        let [x, y, z] = at[part];
        let [x, y, z] = [
            (x - base[0]).min(0.0),
            base[1] - part as f32 - y,
            base[2] - z,
        ];
        let from = part.min(N - 2);
        let bend = sub(at[from + 1], at[from]);
        let bend = bend[0].atan2(bend[1]).to_degrees() + 180.0;
        let pivot = [0.0, (part as f32 + INSET) / 16.0, -INSET / 16.0];
        let mut pose = anchor();
        pose.turn(0, REST + wind(part));
        pose.turn(1, 180.0);
        pose.shift([-z, y, x].map(|v| v / N as f32));
        pose.shift(pivot);
        pose.turn(0, -bend);
        pose.shift(pivot.map(|v| -v));
        pose
    })
}

/// Rows of a matrix that turns and moves points.
#[derive(Clone, Copy, Debug)]
struct Pose([[f32; 4]; 3]);

impl Default for Pose {
    fn default() -> Self {
        Self([
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ])
    }
}

impl Pose {
    fn shift(&mut self, by: [f32; 3]) {
        for row in &mut self.0 {
            row[3] += row[0] * by[0] + row[1] * by[1] + row[2] * by[2];
        }
    }

    /// Turns around x, y or z.
    fn turn(&mut self, axis: usize, degrees: f32) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (i, j) = ((axis + 1) % 3, (axis + 2) % 3);
        for row in &mut self.0 {
            let (a, b) = (row[i], row[j]);
            (row[i], row[j]) = (a * cos + b * sin, b * cos - a * sin);
        }
    }

    fn at(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        self.0.map(|r| r[0] * x + r[1] * y + r[2] * z + r[3])
    }
}

const LEFT_FRONT: usize = 0;
const RIGHT_FRONT: usize = 1;
const LEFT_BACK: usize = 2;
const RIGHT_BACK: usize = 3;

fn mesh(poses: &[Pose; N], smooth: bool) -> Vec<Quad> {
    /// Half the cape's width, how thick it is and how high a piece is, in blocks.
    const HALF: f32 = 5.0 / 16.0;
    const DEPTH: f32 = 1.0 / 16.0;
    let ring = |pose: &Pose, level: usize| {
        let y = level as f32 / N as f32;
        [(-HALF, 0.0), (HALF, 0.0), (-HALF, -DEPTH), (HALF, -DEPTH)]
            .map(|(x, z)| pose.at([x, y, z]))
    };
    let mut out = Vec::with_capacity(N * 6);
    let mut top = ring(&poses[0], 0);
    for (part, pose) in poses.iter().enumerate() {
        if !smooth {
            top = ring(pose, part);
        }
        let bottom = ring(pose, part + 1);
        let v = (part + 1) as f32;
        let mut side = |a: usize, b: usize, ua: f32, ub: f32| {
            out.push(quad([
                (top[a], ua, v),
                (top[b], ub, v),
                (bottom[b], ub, v + 1.0),
                (bottom[a], ua, v + 1.0),
            ]));
        };
        side(LEFT_BACK, LEFT_FRONT, 1.0, 0.0);
        side(RIGHT_FRONT, RIGHT_BACK, 12.0, 11.0);
        side(RIGHT_BACK, LEFT_BACK, 11.0, 1.0);
        side(LEFT_FRONT, RIGHT_FRONT, 22.0, 12.0);
        // A smooth cape is closed only where it begins and ends.
        if !smooth || part == 0 {
            let v = part as f32;
            out.push(quad([
                (top[RIGHT_FRONT], 11.0, v),
                (top[LEFT_FRONT], 1.0, v),
                (top[LEFT_BACK], 1.0, v + 1.0),
                (top[RIGHT_BACK], 11.0, v + 1.0),
            ]));
        }
        if !smooth || part == N - 1 {
            let v = if smooth { 0.0 } else { part as f32 };
            out.push(quad([
                (bottom[RIGHT_BACK], 21.0, v),
                (bottom[LEFT_BACK], 11.0, v),
                (bottom[LEFT_FRONT], 11.0, v + 1.0),
                (bottom[RIGHT_FRONT], 21.0, v + 1.0),
            ]));
        }
        // The next piece of a smooth cape starts where this one ends.
        top = bottom;
    }
    out
}

fn quad(corners: [([f32; 3], f32, f32); 4]) -> Quad {
    let a = sub(corners[0].0, corners[1].0);
    let b = sub(corners[2].0, corners[1].0);
    let normal = [
        b[1] * a[2] - b[2] * a[1],
        b[2] * a[0] - b[0] * a[2],
        b[0] * a[1] - b[1] * a[0],
    ];
    Quad {
        corners: corners.map(|(at, u, v)| {
            let [x, y, z] = at.map(|v| v * 16.0);
            [x, y, z, u / 64.0, v / 32.0]
        }),
        normal: unit(normal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settled(movement: Movement, wearer: &Wearer, ticks: usize) -> Cape {
        let set = Capes {
            movement,
            ..Default::default()
        };
        let mut cape = Cape::new(movement);
        for _ in 0..ticks {
            cape.step(&set, wearer);
        }
        cape
    }

    #[test]
    fn a_cape_hangs_down_and_keeps_its_length() {
        for movement in [
            Movement::Simulation,
            Movement::Simulation3d,
            Movement::Dungeons,
        ] {
            let cape = settled(movement, &Wearer::default(), 200);
            for pair in cape.now.windows(2) {
                let d = sub(pair[0], pair[1]);
                let length = d.iter().map(|v| v * v).sum::<f32>().sqrt();
                assert!((length - 1.0).abs() < 1e-3, "{movement:?}: {length}");
            }
            let [x, y, _] = sub(cape.now[N - 1], cape.now[0]);
            assert!(y < -13.0 && x.abs() < 6.0, "{movement:?}: {x} {y}");
        }
    }

    #[test]
    fn walking_lifts_the_cape() {
        // Facing south, the point that trails is to the north.
        let walking = Wearer {
            drift: [0.0, 0.0, -0.8],
            moved: [0.0, 0.0, 0.2],
            ..Default::default()
        };
        let still = settled(Movement::Simulation3d, &Wearer::default(), 100);
        let cape = settled(Movement::Simulation3d, &walking, 100);
        let out = |c: &Cape| c.now[0][0] - c.now[N - 1][0];
        assert!(
            out(&cape) > out(&still) + 1.0,
            "{} {}",
            out(&cape),
            out(&still)
        );
    }

    #[test]
    fn a_still_cape_is_where_minecraft_has_it() {
        let quads = mesh(&classic(&Hang::default(), |_| 0.0), true);
        assert_eq!(quads.len(), N * 4 + 2);
        let mut low = f32::MIN;
        for [x, y, z, u, v] in quads.iter().flat_map(|q| q.corners) {
            assert!(x.abs() <= 5.001, "{x}");
            // Behind the back, which is at 2.
            assert!(z > 1.8 && z < 6.0, "{z}");
            assert!((0.0..=22.0 / 64.0).contains(&u) && (0.0..=17.0 / 32.0).contains(&v));
            low = low.max(y);
        }
        assert!((15.5..=16.1).contains(&low), "{low}");
        let blocky = mesh(&classic(&Hang::default(), |_| 0.0), false);
        assert_eq!(blocky.len(), N * 6);
    }
}
