//! Your own crosshair, another for friends and enemies, and the attack indicator and debug
//! crosshair with it. A port of PolyCrosshair (Polyfrost, GPL-3.0).
mod axes;
mod draw;
mod indicator;
pub mod paint;
pub mod pixels;
pub mod presets;
pub mod shapes;
mod share;
#[cfg(test)]
mod tests;

pub use axes::Axes;
pub use draw::{Bounds, Drawn, Frame, Quad, Sprite, View, draw, preview, preview_vanilla};
pub use indicator::{Bar, Held, Indicator, IndicatorNow, Piece, Using, below};
pub use share::{export, import};

use pixels::Pixels;
use shapes::Shapes;
use vision_config::{Category, Colour, Opt, choice, joined, settings};

choice! {
    /// The cells of the canvas.
    pub enum Grid {
        Half "half" "0.5x",
        One "one" "1x",
        Two "two" "2x",
        Three "three" "3x",
    }
}

impl Grid {
    pub fn cells(self) -> usize {
        [7, 15, 31, pixels::MOST][self as usize]
    }
    /// The smallest one `cells` fit on.
    pub fn fitting(cells: usize) -> Self {
        let fits = |g: &Grid| g.cells() >= cells;
        Self::ALL.iter().copied().find(fits).unwrap_or(Grid::Three)
    }
}

choice! {
    /// How a drawing mixes with what is behind it.
    pub enum Mix {
        Invert "invert" "Invert",
        Additive "additive" "Additive",
        Multiply "multiply" "Multiply",
        Screen "screen" "Screen",
        Subtract "subtract" "Subtract",
        Darken "darken" "Darken",
        Lighten "lighten" "Lighten",
    }
}

const BLENDING: &str = "Blends it with what's behind instead of drawing over it. Invert is what Minecraft does, and shows on any background.";
const MIXES: &str = "Invert flips the colours behind it, Additive brightens them, Multiply darkens them, Screen lightens them softly, Subtract takes its colour away from them, and Darken and Lighten keep the darker or lighter of the two.";
const SCALE: &str = "Draws it at the scale you pick here, whatever the game's GUI scale is.";

fn cells(v: f64) -> String {
    format!("{v:.0} px")
}

settings! {
    pub struct General {
        enabled: bool = false =>
            Opt::switch("Enabled").about("Replaces Minecraft's crosshair with your own."),
        pen: Colour = Colour::WHITE => Opt::colour("Pen colour").internal(),
        saved: Vec<String> = Vec::new() => Opt::texts("Saved crosshairs").internal(),
    }
}

settings! {
    /// One crosshair. The names are those of the codes it is shared as.
    pub struct Profile {
        enabled: bool = false => Opt::switch("Use this crosshair"),
        copy: () = () =>
            Opt::button("Copy the Normal crosshair", "Copy & paste")
                .about("Puts every setting of the Normal crosshair here, over what this one has."),
        image: String = pixels::PLUS.into() => Opt::drawing("Crosshair editor", "crosshair"),
        circles: String = String::new() => Opt::text("Shapes").internal(),
        rotation: f32 = 0.0 =>
            Opt::slider("Rotation", 0.0, 360.0).step(1.0).unit("°").about("Clockwise, round its middle."),
        offset_x: f32 = 0.0 =>
            Opt::slider("Offset X", -32.0, 32.0).step(1.0).about("How far right of the crosshair it is.").only_without("orbit"),
        offset_y: f32 = 11.0 =>
            Opt::slider("Offset Y", -32.0, 32.0).step(1.0).about("How far below the crosshair it is.").only_without("orbit"),
        grid: Grid = Grid::One =>
            Opt::radio("Grid size", Grid::CHOICES).about("The size of the canvas, and of the crosshair on the screen."),
        stretch: bool = true =>
            Opt::switch("Stretch with the grid")
                .about("A new grid size stretches the crosshair over the canvas. Off, it keeps its size and is centred."),
        orbit: bool = true =>
            Opt::switch("Move with the camera").about("Moves round the crosshair as you look up and down.").at("", "Movement"),
        orbit_radius: f32 = 11.0 =>
            Opt::slider("Radius", 0.0, 32.0).step(1.0).format(cells).about("How far from the crosshair.").at("", "Movement").needs("orbit"),
        attack_indicator_gap: f32 = -2.0 =>
            Opt::slider("Attack indicator gap", -16.0, 16.0).step(1.0).format(cells)
                .about("Where the two would overlap, the attack indicator moves this far below it.").at("", "Movement"),
        outline: bool = false => Opt::switch("Outline").about("Draws a border round it.").at("", "Outline"),
        outline_thickness: f32 = 0.5 =>
            Opt::slider("Thickness", 0.0, 1.0).step(0.01).about("In cells of the canvas.").at("", "Outline").needs("outline"),
        outline_color: Colour = Colour::BLACK => Opt::colour("Outline colour").at("", "Outline").needs("outline"),
        blending: bool = true => Opt::switch("Blending").about(BLENDING).at("", "Blending"),
        blend_mode: Mix = Mix::Invert =>
            Opt::dropdown("Blend mode", Mix::CHOICES).about(MIXES).at("", "Blending").needs("blending"),
        blending_color: Colour = Colour::WHITE => Opt::colour("Blending colour").at("", "Blending").needs("blending"),
        health: bool = false =>
            Opt::switch("Health colour").about("Another colour while your health is low.").at("", "Health"),
        health_threshold: f32 = 6.0 =>
            Opt::slider("Health", 1.0, 20.0).step(1.0).about("From this health down. 20 is full.").at("", "Health").needs("health"),
        health_color: Colour = Colour::new(0xFFFF_3C3C) => Opt::colour("Low health colour").at("", "Health").needs("health"),
        bow: bool = false =>
            Opt::switch("Spread with the bow").about("Comes apart as you start to draw a bow and closes as it charges.").at("", "Dynamic"),
        bow_scale: f32 = 3.0 =>
            Opt::slider("How far with the bow", 1.0, 10.0).step(0.01).at("", "Dynamic").needs("bow"),
        attack: bool = false =>
            Opt::switch("Spread with attacks").about("Comes apart when you attack and closes as the cooldown recovers.").at("", "Dynamic"),
        attack_scale: f32 = 3.0 =>
            Opt::slider("How far with attacks", 1.0, 10.0).step(0.01).at("", "Dynamic").needs("attack"),
        scale: bool = false => Opt::switch("Its own scale").about(SCALE).at("", "Scale"),
        scale_value: f32 = 2.0 =>
            Opt::slider("Scale", 0.5, 6.0).step(0.5).about("The GUI scale it is drawn at.").at("", "Scale").needs("scale"),
        scale_smooth: bool = false =>
            Opt::switch("Exact scale").about("Exactly the scale you pick. Off, its size is rounded to whole GUI pixels.").at("", "Scale").needs("scale"),
        third_person: bool = false => Opt::switch("In third person").about("Shows it in third person too.").at("", "Shown"),
        spectator: bool = false =>
            Opt::switch("Always while spectating")
                .about("Minecraft only shows it on what you can interact with.").at("", "Shown"),
    }
}

impl Profile {
    fn first() -> Self {
        Self {
            enabled: true,
            ..Self::default()
        }
    }
    fn wings() -> Self {
        Self {
            enabled: true,
            image: pixels::WINGS.into(),
            ..Self::default()
        }
    }
    pub fn pixels(&self) -> Pixels {
        Pixels::load(&self.image, self.grid.cells(), self.stretch)
    }
    pub fn shapes(&self) -> Shapes {
        Shapes::load(&self.circles, self.grid.cells(), self.stretch)
    }
    pub fn write(&mut self, pixels: &Pixels, shapes: &Shapes) {
        self.image = pixels.to_base64();
        self.circles = shapes.encode();
    }
    fn mix(&self) -> Option<Mix> {
        self.blending.then_some(self.blend_mode)
    }
}

settings! {
    /// Minecraft's crosshair, a little different.
    pub struct Vanilla {
        enabled: bool = false =>
            Opt::switch("Change Minecraft's crosshair").about("Used while this mod or its Normal crosshair is off."),
        preview: () = () => Opt::drawing("Preview", "vanilla"),
        centered: bool = true =>
            Opt::switch("Exact middle").about("On the exact middle pixel. Minecraft can be half a pixel off.").needs("enabled"),
        blending: bool = true => Opt::switch("Blending").about(BLENDING).needs("enabled"),
        blend_mode: Mix = Mix::Invert =>
            Opt::dropdown("Blend mode", Mix::CHOICES).about(MIXES).needs("enabled").needs("blending"),
        blending_color: Colour = Colour::WHITE => Opt::colour("Blending colour").needs("enabled").needs("blending"),
        color: Colour = Colour::WHITE => Opt::colour("Colour").needs("enabled").only_without("blending"),
        scale: bool = false => Opt::switch("Its own scale").about(SCALE).needs("enabled"),
        scale_value: f32 = 2.0 =>
            Opt::slider("Scale", 0.5, 6.0).step(0.5).about("The GUI scale it is drawn at.").needs("enabled").needs("scale"),
        third_person: bool = false => Opt::switch("In third person").about("Shows it in third person too.").needs("enabled"),
        spectator: bool = false =>
            Opt::switch("Always while spectating").about("Minecraft only shows it on what you can interact with.").needs("enabled"),
    }
}

impl Vanilla {
    fn mix(&self) -> Option<Mix> {
        match self.enabled {
            true => self.blending.then_some(self.blend_mode),
            false => Some(Mix::Invert),
        }
    }
}

/// An option of a profile, on the tab `tab` under the mod's switch.
fn on_tab(mut opt: Opt, tab: &'static str, about: &'static str, own: &'static str) -> Opt {
    opt.category = tab;
    if opt.key == own {
        opt.about = about;
    } else {
        opt = opt.needs(own);
    }
    opt.needs("enabled")
}

fn normal(o: Opt) -> Option<Opt> {
    let only_wings = [
        "normal_copy",
        "normal_offset_x",
        "normal_offset_y",
        "normal_orbit",
        "normal_orbit_radius",
        "normal_attack_indicator_gap",
    ];
    let about = "Shown when you look at no friend or enemy. Off, you have Minecraft's crosshair.";
    (!only_wings.contains(&o.key)).then(|| on_tab(o, "Normal", about, "normal_enabled"))
}
fn of_target(o: Opt, tab: &'static str, about: &'static str, own: &'static str) -> Option<Opt> {
    let wings =
        o.key.ends_with("_offset_x") || o.key.ends_with("_offset_y") || o.group == "Movement";
    (!wings).then(|| on_tab(o, tab, about, own))
}
fn friendly(o: Opt) -> Option<Opt> {
    let about =
        "Shown when you look at a teammate or a peaceful mob. Off, you have the Normal one.";
    of_target(o, "Friendly", about, "friendly_enabled")
}
fn enemy(o: Opt) -> Option<Opt> {
    let about = "Shown when you look at another player, another team or a monster. Off, you have the Normal one.";
    of_target(o, "Enemy", about, "enemy_enabled")
}
fn elytra(o: Opt) -> Option<Opt> {
    let about = "Shown with your crosshair while you wear an elytra.";
    (o.group != "Dynamic").then(|| on_tab(o, "Elytra", about, "elytra_enabled"))
}
fn vanilla(o: Opt) -> Option<Opt> {
    Some(
        o.at("General", "Minecraft's crosshair")
            .taken_by(&["enabled", "normal_enabled"]),
    )
}

joined! {
    pub struct Crosshair in CROSSHAIR = (
        "crosshair", "Crosshair", "Draw your own crosshair, with others for friends and enemies.",
        Category::Hud, "enabled", icon = "crosshair"
    ) {
        general: General = General::default() => "", Some;
        normal: Profile = Profile::first() => "normal_", normal;
        friendly: Profile = Profile::default() => "friendly_", friendly;
        enemy: Profile = Profile::default() => "enemy_", enemy;
        elytra: Profile = Profile::wings() => "elytra_", elytra;
        vanilla: Vanilla = Vanilla::default() => "vanilla_", vanilla;
        indicator: Indicator = Indicator::default() => "indicator_", Some;
        axes: Axes = Axes::default() => "axes_", Some;
    }
}

/// The crosshairs one can draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    Normal,
    Friendly,
    Enemy,
    Elytra,
}

impl Which {
    pub const ALL: [Which; 4] = [Which::Normal, Which::Friendly, Which::Enemy, Which::Elytra];

    /// Of the option `key`.
    pub fn of(key: &str) -> Option<Self> {
        let named =
            |w: &Which| key.starts_with(["normal_", "friendly_", "enemy_", "elytra_"][*w as usize]);
        Self::ALL.into_iter().find(named)
    }
    /// The drawing Reset goes back to.
    pub fn first(self) -> &'static str {
        if self == Which::Elytra {
            pixels::WINGS
        } else {
            pixels::PLUS
        }
    }
}

impl Crosshair {
    /// Whether anything changes at the middle of the screen, the attack indicator apart.
    pub fn is_on(&self) -> bool {
        self.general.enabled || self.vanilla.enabled || self.axes.enabled
    }
    pub fn profile(&self, which: Which) -> &Profile {
        [&self.normal, &self.friendly, &self.enemy, &self.elytra][which as usize]
    }
    pub fn profile_mut(&mut self, which: Which) -> &mut Profile {
        match which {
            Which::Normal => &mut self.normal,
            Which::Friendly => &mut self.friendly,
            Which::Enemy => &mut self.enemy,
            Which::Elytra => &mut self.elytra,
        }
    }
    /// Puts the Normal crosshair over `to`, which stays on or off and where it is.
    pub fn copy_normal(&mut self, to: Which) {
        let from = self.normal.clone();
        let into = self.profile_mut(to);
        *into = Profile {
            enabled: into.enabled,
            offset_x: into.offset_x,
            offset_y: into.offset_y,
            orbit: into.orbit,
            orbit_radius: into.orbit_radius,
            attack_indicator_gap: into.attack_indicator_gap,
            ..from
        };
    }
    /// The one shown while looking at `target`, when it is on.
    fn chosen(&self, target: Target) -> Option<Which> {
        let own = match target {
            Target::Other => Which::Normal,
            Target::Friend => Which::Friendly,
            Target::Enemy => Which::Enemy,
        };
        [own, Which::Normal]
            .into_iter()
            .find(|w| self.profile(*w).enabled)
    }
}

/// What the player looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Target {
    #[default]
    Other,
    Friend,
    Enemy,
}

/// The kind of an entity, as the game sorts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Creature {
    Player,
    Monster,
    /// Peaceful, in the water and flying about.
    Animal,
    /// A villager, a golem.
    OtherMob,
    /// No mob at all.
    Thing,
}

impl Target {
    /// `teams` has the player's and theirs, when both are in one.
    pub fn of(creature: Creature, teams: Option<(&str, &str)>, server: Option<&str>) -> Self {
        match teams {
            Some((mine, theirs)) if mine != theirs => return Target::Enemy,
            Some(_) if !server.is_some_and(teams_are_ranks) => return Target::Friend,
            _ => {}
        }
        match creature {
            Creature::Player | Creature::Monster => Target::Enemy,
            Creature::Animal | Creature::OtherMob => Target::Friend,
            Creature::Thing => Target::Other,
        }
    }
}

/// Minemen puts everyone, opponents too, on teams of their rank to sort the player list: being on
/// the same one says nothing there.
fn teams_are_ranks(address: &str) -> bool {
    let host = address.split(':').next().unwrap_or_default();
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    [
        "minemen.club",
        "mineman.club",
        "minemenclub.com",
        "icantjoinlmfao.club",
    ]
    .iter()
    .any(|d| {
        host.strip_suffix(d)
            .is_some_and(|sub| sub.is_empty() || sub.ends_with('.'))
    })
}
