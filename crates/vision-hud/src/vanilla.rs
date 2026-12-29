//! Minecraft's own HUD as pieces the player can move, turn, size and hide, after VanillaHUD
//! (Polyfrost, GPL-3.0). The game draws each part as it always did and asks here where it goes:
//! [`Parts::part`] before it draws, [`Parts::fix`] once it knows how big the part is.
use crate::{
    LAYER, Piece, Place, Set,
    canvas::Rect,
    kind::{Content, Group, Kind, Plain, Row},
    piece::State,
    rows,
    run::Shown,
};
use horizon_client_render::hud::HudBatch;
use std::{collections::HashMap, sync::Arc};
use vision_config::{Category, Opt, choice, settings};

/// The name this module is saved under.
pub const ID: &str = "vanilla_hud";

settings! {
    /// The switch for all of it.
    pub struct Minecraft in MINECRAFT = ("vanilla_hud", "Minecraft's HUD",
        "Move, turn, size and hide the hotbar, hearts, scoreboard, player list and the rest of the game's own HUD.",
        Category::Hud, "enabled", icon = "hud") {
        enabled: bool = true => Opt::switch("On").about("Off leaves everything as Minecraft has it."),
        edit: () = () => Opt::button("Where it is and how it looks", "Edit the HUD").about("Click a part of the game's HUD in the editor for its settings.").at("General", "Parts"),
    }
}

/// The parts of the game's HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    Hotbar,
    Bar,
    Level,
    Health,
    Armor,
    Hunger,
    Air,
    Message,
    Held,
    Title,
    Subtitle,
    Boss,
    Scoreboard,
    Players,
    Effects,
    Captions,
    Chat,
}

pub static ALL: [Kind; 17] = [
    Kind::new(
        ("game_hotbar", "Hotbar", Group::Player, "hud"),
        "The nine slots, the off hand and the attack bar next to them.",
        || {
            rows!["animation": Opt::switch("Slide between slots").about("The frame round the slot in your hand glides to the next one.").at("General", "Hotbar") => false]
        },
        blank,
    )
    .native(Native::new(|(w, h)| [w / 2.0 - 91.0, h - 22.0, 182.0, 22.0], (0.5, 1.0)).turns()),
    Kind::new(
        ("game_experience", "Experience Bar", Group::Player, "hud"),
        "The bar over the hotbar: experience, a mount's jump and the locator bar.",
        || {
            rows!["overlay": Opt::switch("Locator bar on top").about("The other players' dots are drawn over the experience or jump bar and don't take its place.").at("General", "Bar") => false]
        },
        blank,
    )
    .native(
        Native::new(|(w, h)| [w / 2.0 - 91.0, h - 29.0, 182.0, 5.0], (0.5, 1.0))
            .on(Which::Hotbar)
            .turns(),
    ),
    Kind::new(
        ("game_level", "Experience Level", Group::Player, "hud"),
        "The number over the experience bar.",
        || {
            rows![
                "colour": Opt::colour("Colour").at("General", "Number") => LEVEL,
                "shade": Opt::dropdown("Edge", Shade::CHOICES).at("General", "Number") => "outline",
                "shade_colour": Opt::colour("Edge colour").at("General", "Number").only_if("shade", &["outline", "shadow"]) => 0xFF00_0000u32,
            ]
        },
        blank,
    )
    .native(Native::new(|(w, h)| [w / 2.0 - 9.0, h - 35.0, 18.0, 9.0], (0.5, 1.0)).on(Which::Bar)),
    Kind::new(
        ("game_health", "Health", Group::Player, "heart"),
        "Your hearts.",
        || {
            let mut rows = rows![
                "animation": Opt::switch("Animation").about("The hearts flash when you are hurt or healed.").at("General", "Hearts") => true,
                "hearts": Opt::dropdown("Hardcore hearts", Hearts::CHOICES).at("General", "Hearts") => "game",
            ];
            rows.extend(fill("left"));
            rows
        },
        blank,
    )
    .native(
        Native::new(|(w, h)| [w / 2.0 - 91.0, h - 39.0, 81.0, 9.0], (0.0, 1.0))
            .on(Which::Bar)
            .turns(),
    ),
    Kind::new(
        ("game_armor", "Armour", Group::Player, "shield"),
        "The armour points over your hearts.",
        || fill("left"),
        blank,
    )
    .native(
        Native::new(|(w, h)| [w / 2.0 - 91.0, h - 49.0, 81.0, 9.0], (0.0, 1.0))
            .on(Which::Health)
            .turns(),
    ),
    Kind::new(
        ("game_hunger", "Hunger", Group::Player, "hud"),
        "Your food, or the hearts of what you ride.",
        || {
            let mut rows = rows!["animation": Opt::switch("Animation").about("The food shakes when you have no saturation left.").at("General", "Food") => true];
            rows.extend(fill("right"));
            rows
        },
        blank,
    )
    .native(
        Native::new(|(w, h)| [w / 2.0 + 10.0, h - 39.0, 81.0, 9.0], (1.0, 1.0))
            .on(Which::Bar)
            .turns(),
    ),
    Kind::new(
        ("game_air", "Air", Group::Player, "hud"),
        "The bubbles under water.",
        || fill("right"),
        blank,
    )
    .native(
        Native::new(|(w, h)| [w / 2.0 + 10.0, h - 49.0, 81.0, 9.0], (1.0, 1.0))
            .on(Which::Hunger)
            .turns(),
    ),
    Kind::new(
        ("game_message", "Action Bar", Group::Info, "hud"),
        "The line over the hotbar that servers and jukeboxes write in.",
        || {
            rows!["rainbow": Opt::switch("Jukebox rainbow").about("A song's name goes through every colour as it starts.").at("General", "Text") => true]
        },
        blank,
    )
    .native(Native::new(|(w, h)| [w / 2.0 - 30.0, h - 72.0, 60.0, 9.0], (0.5, 1.0))),
    Kind::new(
        ("game_held", "Held Item Name", Group::Info, "hud"),
        "The name of the item you have just taken in your hand.",
        || {
            rows![
                "fade": Opt::switch("Goes away").about("Off keeps the name there for as long as you hold the item.").at("General", "Text") => true,
                "instant": Opt::switch("Without fading").about("It is gone at once when its time is over.").at("General", "Text").needs("fade") => false,
            ]
        },
        blank,
    )
    .native(
        Native::new(|(w, h)| [w / 2.0 - 35.0, h - 59.0, 70.0, 9.0], (0.5, 1.0)).on(Which::Hotbar),
    ),
    Kind::new(
        ("game_title", "Title", Group::Info, "hud"),
        "The big words in the middle of the screen.",
        titles,
        blank,
    )
    .native(Native::new(|(w, h)| [w / 2.0 - 60.0, h / 2.0 - 40.0, 120.0, 36.0], (0.5, 0.5))),
    Kind::new(
        ("game_subtitle", "Subtitle", Group::Info, "hud"),
        "The line under the title.",
        titles,
        blank,
    )
    .native(Native::new(|(w, h)| [w / 2.0 - 60.0, h / 2.0 + 10.0, 120.0, 18.0], (0.5, 0.0))),
    Kind::new(
        ("game_boss", "Boss Bar", Group::Combat, "hud"),
        "The names and the health of bosses.",
        || {
            rows![
                "name": Opt::switch("Name").at("General", "Boss bar") => true,
                "bar": Opt::switch("Health bar").at("General", "Boss bar") => true,
                "smooth": Opt::switch("Smooth health").about("The bar slides to its new length.").at("General", "Boss bar").needs("bar") => true,
                "time": Opt::slider("Slide for", 1.0, 1000.0).step(1.0).unit(" ms").at("General", "Boss bar").needs("smooth") => 100.0f32,
                "position": Opt::slider("Bar under a longer name", 0.0, 100.0).step(1.0).unit(" %").about("0 is the left end of the name and 100 the right.").at("General", "Boss bar") => 50.0f32,
            ]
        },
        blank,
    )
    .native(Native::new(|(w, _)| [w / 2.0 - 91.0, 3.0, 182.0, 14.0], (0.5, 0.0))),
    Kind::new(
        ("game_scoreboard", "Scoreboard", Group::Info, "hud"),
        "The list at the side of the screen.",
        scoreboard,
        blank,
    )
    .native(Native::new(|(w, h)| [w - 91.0, h / 2.0 - 45.0, 90.0, 90.0], (1.0, 0.5)).own_back()),
    Kind::new(
        ("game_players", "Player List", Group::Info, "hud"),
        "Everyone on the server, while you hold its key.",
        players,
        blank,
    )
    .native(Native::new(|(w, _)| [w / 2.0 - 60.0, 9.0, 120.0, 60.0], (0.5, 0.0)).own_back()),
    Kind::new(
        ("game_effects", "Status Effects", Group::Player, "hud"),
        "The icons of the effects on you.",
        Vec::new,
        blank,
    )
    .native(Native::new(|(w, _)| [w - 50.0, 1.0, 49.0, 50.0], (1.0, 0.0))),
    Kind::new(
        ("game_captions", "Captions", Group::Info, "hud"),
        "What you hear, in words. The game's accessibility settings turn them on.",
        || {
            rows![
                "back_colour": Opt::colour("Background").at("Look", "Background") => 0xCC00_0000u32,
                "colour": Opt::colour("Text colour").at("Look", "Text") => 0xFFFF_FFFFu32,
                "shadow": Opt::switch("Text shadow").at("Look", "Text") => false,
            ]
        },
        blank,
    )
    .native(Native::new(|(w, h)| [w - 82.0, h - 40.0, 80.0, 10.0], (1.0, 1.0)).own_back()),
    Kind::new(
        ("game_chat", "Chat", Group::Info, "hud"),
        "What is said and what happens. The mod Better Chat has more for it.",
        Vec::new,
        blank,
    )
    .native(Native::new(|(_, h)| [0.0, h - 220.0, 332.0, 180.0], (0.0, 1.0)).own_back()),
];

/// The level's own green.
pub const LEVEL: u32 = 0xFF80_FF20;

choice! {
    /// What is round the level's number.
    pub enum Shade { Outline "outline" "Outline", Shadow "shadow" "Shadow", None "none" "Nothing" }
}
choice! {
    pub enum Hearts {
        Game "game" "As the world is",
        Always "always" "Always",
        Never "never" "Never",
    }
}
choice! {
    pub enum Fill { Left "left" "Left", Right "right" "Right" }
}
choice! {
    /// The edge of the screen a bar lies along.
    pub enum Edge { Bottom "bottom" "Bottom", Left "left" "Left", Top "top" "Top", Right "right" "Right" }
}
choice! {
    pub enum Points {
        Always "always" "Shown",
        Useful "useful" "Hidden when they only count the lines",
        Hide "hide" "Hidden",
    }
}
choice! {
    pub enum Fit {
        Stretch "stretch" "Stretched",
        Fill "fill" "Filling it, its edges cut",
        Inside "inside" "All of it inside",
        Own "own" "Its own size",
    }
}
choice! {
    pub enum Open { Held "held" "While held", Toggle "toggle" "On each press" }
}

fn blank() -> Box<dyn crate::Widget> {
    Box::new(Plain(|_, _| Content::Nothing))
}

fn fill(from: &'static str) -> Vec<Row> {
    rows!["fill": Opt::dropdown("Fills from the", Fill::CHOICES).at("General", "Direction") => from]
}

fn titles() -> Vec<Row> {
    rows![
        "instant": Opt::switch("Without fading").about("It is there and gone at once.").at("General", "Text") => false,
        "fit": Opt::switch("Fit the screen").about("Text wider than the screen gets smaller.").at("General", "Text") => false,
    ]
}

fn scoreboard() -> Vec<Row> {
    rows![
        "points": Opt::dropdown("Points", Points::CHOICES).at("General", "Points") => "always",
        "same": Opt::switch("Hide equal points").about("When every line has the same number.").at("General", "Points").only_if("points", &["useful"]) => true,
        "points_colour": Opt::colour("Points colour").at("General", "Points").only_if("points", &["useful", "always"]) => 0xFFFF_5555u32,
        "title": Opt::switch("Title").at("General", "Title") => true,
        "title_stays": Opt::switch("Title without lines").about("The title is there when the list is empty too.").at("General", "Title").needs("title") => false,
        "shadow": Opt::switch("Text shadow").at("Look", "Text") => false,
        "background": Opt::switch("Background").at("Look", "Background") => true,
        "title_back": Opt::colour("Title background").at("Look", "Background").needs("background") => 0x6600_0000u32,
        "back_colour": Opt::colour("Background colour").at("Look", "Background").needs("background") => 0x4C00_0000u32,
        "radius": Opt::slider("Corner radius", 0.0, 12.0).step(1.0).unit(" px").at("Look", "Background").needs("background") => 0.0f32,
        "image": Opt::new("Picture", vision_config::option::Kind::File { folder: false, types: &["png"] }).placeholder("None").at("Look", "Picture") => "",
        "image_fit": Opt::dropdown("The picture is", Fit::CHOICES).at("Look", "Picture") => "stretch",
        "image_under": Opt::switch("Keep the background colour").about("Over the picture.").at("Look", "Picture") => false,
    ]
}

/// How good a ping is, and its colour.
pub const PINGS: [(&str, &str, u32); 6] = [
    ("ping_1", "Up to 75 ms", 0xFF55_FF55),
    ("ping_2", "Up to 145 ms", 0xFF00_AA00),
    ("ping_3", "Up to 200 ms", 0xFFFF_FF55),
    ("ping_4", "Up to 300 ms", 0xFFFF_AA00),
    ("ping_5", "Up to 400 ms", 0xFFFF_5555),
    ("ping_6", "Over 400 ms", 0xFFAA_0000),
];

fn players() -> Vec<Row> {
    let mut rows = rows![
        "most": Opt::slider("Players at most", 10.0, 120.0).step(1.0).at("General", "List") => 80.0f32,
        "open": Opt::dropdown("Its key works", Open::CHOICES).at("General", "List") => "held",
        "self_first": Opt::switch("You at the top").at("General", "List") => false,
        "whole": Opt::switch("Never shorten names").about("Long names make the columns wider, also past the edge of the screen.").at("General", "List") => false,
        "animation": Opt::switch("Unfold").at("General", "Animation") => false,
        "time": Opt::slider("Unfold for", 50.0, 1000.0).step(10.0).unit(" ms").at("General", "Animation").needs("animation") => 400.0f32,
        "header": Opt::switch("Header").at("General", "Parts") => true,
        "footer": Opt::switch("Footer").at("General", "Parts") => true,
        "heads": Opt::switch("Heads").at("General", "Parts") => true,
        "deep": Opt::switch("3D heads").about("The hat stands out from the head.").at("General", "Parts").needs("heads") => false,
        "ping": Opt::switch("Ping").at("Ping", "Ping") => true,
        "number": Opt::switch("As a number").at("Ping", "Ping").needs("ping") => false,
        "small": Opt::switch("Small numbers").at("Ping", "Ping").needs("number") => false,
        "fake": Opt::switch("Hide made-up pings").about("1 ms and less, and 999 ms and more.").at("Ping", "Ping").needs("ping") => false,
    ];
    for (key, title, ink) in PINGS {
        let mut opt = Opt::colour(title).at("Ping", "Colours").needs("number");
        opt.key = key;
        rows.push(Row {
            opt,
            value: crate::kind::Start::start(ink),
        });
    }
    rows.extend(rows![
        "shadow": Opt::switch("Text shadow").at("Look", "Text") => true,
        "row": Opt::colour("Players").at("Look", "Background") => 0x20FF_FFFFu32,
        "head_back": Opt::colour("Header").at("Look", "Background") => 0x8000_0000u32,
        "back_colour": Opt::colour("List").at("Look", "Background") => 0x8000_0000u32,
        "foot_back": Opt::colour("Footer").at("Look", "Background") => 0x8000_0000u32,
    ]);
    rows
}

/// What the game knows about one of its parts.
#[derive(Clone, Copy)]
pub struct Native {
    /// Where the game has it on a screen this big, one row high.
    pub home: fn((f32, f32)) -> Rect,
    /// The point of it that stays put when it is made bigger where the game has it.
    pub pivot: (f32, f32),
    /// The part it stands on: while it is where the game has it, it moves along.
    on: Option<Which>,
    /// Can lie along any edge.
    turns: bool,
    /// Has backgrounds of its own.
    own_back: bool,
}

impl Native {
    const fn new(home: fn((f32, f32)) -> Rect, pivot: (f32, f32)) -> Self {
        Self {
            home,
            pivot,
            on: None,
            turns: false,
            own_back: false,
        }
    }
    const fn on(mut self, other: Which) -> Self {
        self.on = Some(other);
        self
    }
    const fn turns(mut self) -> Self {
        self.turns = true;
        self
    }
    const fn own_back(mut self) -> Self {
        self.own_back = true;
        self
    }

    /// The options every part has, after its own.
    pub(crate) fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        if self.turns {
            rows.extend(rows![
                "edge": Opt::dropdown("Lies along the", Edge::CHOICES).about("Left and right turn it upright. Its icons stay the right way up.").at("General", "Direction") => "bottom",
                "reverse": Opt::switch("Other way round").at("General", "Direction") => false,
            ]);
        }
        if !self.own_back {
            rows.extend(rows![
                "background": Opt::switch("Background").at("Look", "Background") => false,
                "back_colour": Opt::colour("Background colour").at("Look", "Background").needs("background") => 0x8000_0000u32,
                "radius": Opt::slider("Corner radius", 0.0, 20.0).step(1.0).unit(" px").at("Look", "Background").needs("background") => 2.0f32,
                "pad": Opt::slider("Padding", 0.0, 16.0).step(1.0).unit(" px").at("Look", "Background").needs("background") => 2.0f32,
            ]);
        }
        rows.extend(rows!["scale": Opt::slider("Size", 0.5, 4.0).step(0.05).unit("x").at("Look", "Size") => 1.0f32]);
        rows
    }
}

/// One part this frame: its options, and whether anything about it is not the game's.
#[derive(Clone)]
pub struct Part {
    pub which: Which,
    pub piece: &'static Piece,
    /// None while it is as the game has it.
    state: Option<Arc<State>>,
    /// Hidden, and only there for the editor.
    pub faint: bool,
}

impl Part {
    /// The part as the game has it.
    pub fn plain(which: Which) -> Self {
        Self {
            which,
            piece: LAYER.native(which),
            state: None,
            faint: false,
        }
    }
    pub fn set(&self) -> Set<'_> {
        Set(self
            .state
            .as_ref()
            .map_or(self.piece.kind.start(), |s| &s.values))
    }
    /// Whether the option `key` is as it started.
    pub fn same(&self, key: &str) -> bool {
        self.set().0.get(key) == self.piece.kind.start().get(key)
    }
    /// The point of itself it stays put by.
    pub fn pivot(&self) -> (f32, f32) {
        let native = self.piece.kind.native.as_ref();
        match &self.state {
            Some(state) if !state.place.home => state.place.pivot(),
            _ => native.map_or((0.0, 0.0), |n| n.pivot),
        }
    }
    /// Whether the player changed nothing.
    pub fn is_plain(&self) -> bool {
        self.state.is_none()
    }
}

/// Where a part goes: from its box in the game to the one the player gave it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fix {
    pub from: Rect,
    pub to: Rect,
    pub scale: f32,
    pub edge: Edge,
    /// Its length runs the other way.
    pub back: bool,
}

/// How a part's quads are turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Keep {
    /// With the bar.
    Turned,
    /// Each stays upright about its own middle, a mirror image when the bar runs the other way.
    Icons,
    /// All of them stay upright about this point.
    About((f32, f32)),
}

impl Fix {
    pub const fn none(own: Rect) -> Self {
        Self {
            from: own,
            to: own,
            scale: 1.0,
            edge: Edge::Bottom,
            back: false,
        }
    }
    pub fn is_still(&self) -> bool {
        self.from == self.to && self.edge == Edge::Bottom && !self.back
    }

    fn map(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let [fx, fy, w, h] = self.from;
        let along = if self.back { fx + w - x } else { x - fx };
        // How far it is from the edge the bar lies along.
        let up = fy + h - y;
        let (px, py) = match self.edge {
            Edge::Bottom => (along, h - up),
            Edge::Top => (along, up),
            Edge::Left => (up, along),
            Edge::Right => (h - up, along),
        };
        (self.to[0] + px * self.scale, self.to[1] + py * self.scale)
    }

    /// Where a place on the screen is in the game's, for a part that is not turned.
    pub fn back(&self, (x, y): (f32, f32)) -> (f32, f32) {
        let k = self.scale.max(0.01);
        let [fx, fy, ..] = self.from;
        (fx + (x - self.to[0]) / k, fy + (y - self.to[1]) / k)
    }

    /// The box `rect` of the game's screen becomes.
    pub fn rect(&self, [x, y, w, h]: Rect) -> Rect {
        let (a, b) = (self.map((x, y)), self.map((x + w, y + h)));
        [
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs(),
            (a.1 - b.1).abs(),
        ]
    }

    /// Moves what was drawn since `start`.
    pub fn apply(&self, batch: &mut HudBatch, start: usize, keep: Keep) {
        if self.is_still() {
            return;
        }
        let k = self.scale;
        if keep == Keep::Turned || self.edge == Edge::Bottom && !self.back {
            for v in &mut batch.vertices[start..] {
                let (x, y) = self.map((v.pos[0], v.pos[1]));
                v.pos = [x, y];
            }
            batch.move_clips_since(start, |r| self.rect(r));
            return;
        }
        for quad in batch.vertices[start..].chunks_mut(6) {
            let (mid, flip) = match keep {
                Keep::About(mid) => (mid, 1.0),
                _ => {
                    let ends = |axis: usize| {
                        let all = quad.iter().map(|v| v.pos[axis]);
                        all.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)))
                    };
                    let ((x0, x1), (y0, y1)) = (ends(0), ends(1));
                    let flip = if self.back { -1.0 } else { 1.0 };
                    (((x0 + x1) / 2.0, (y0 + y1) / 2.0), flip)
                }
            };
            let to = self.map(mid);
            for v in quad {
                v.pos = [
                    to.0 + (v.pos[0] - mid.0) * k * flip,
                    to.1 + (v.pos[1] - mid.1) * k,
                ];
            }
        }
        batch.move_clips_since(start, |[x, y, w, h]| {
            let mid = match keep {
                Keep::About(mid) => mid,
                _ => (x + w / 2.0, y + h / 2.0),
            };
            let to = self.map(mid);
            [to.0 + (x - mid.0) * k, to.1 + (y - mid.1) * k, w * k, h * k]
        });
    }
}

/// The parts as they were drawn, for the editor, for what hangs on them and for the next frame.
#[derive(Default)]
pub struct Parts {
    now: Vec<(Rect, Shown)>,
    last: HashMap<u32, (Rect, Rect)>,
    /// Whether any part is not as the game has it.
    changed: bool,
    /// The editor is open, so hidden parts are drawn too.
    pub editing: bool,
}

impl Parts {
    /// A new frame of the game's HUD.
    pub fn begin(&mut self, editing: bool) {
        self.editing = editing;
        self.changed = MINECRAFT.get().enabled && LAYER.natives().iter().any(|p| !p.is_plain());
        self.last.clear();
        let now = self.now.drain(..);
        self.last
            .extend(now.map(|(own, s)| (s.piece.id, (own, s.rect))));
    }

    /// The part `which`, or none when the player hid it.
    pub fn part(&self, which: Which) -> Option<Part> {
        let mut part = Part::plain(which);
        if self.changed && !part.piece.is_plain() {
            let state = part.piece.state();
            part.faint = state.hidden;
            if state.hidden && !self.editing {
                return None;
            }
            part.state = Some(state);
        }
        Some(part)
    }

    /// Whether every part is as the game has it and nobody edits them.
    pub fn plain(&self) -> bool {
        !self.changed && !self.editing
    }

    pub fn drew(&self, which: Which) -> bool {
        let id = LAYER.native(which).id;
        self.now.iter().any(|(_, s)| s.piece.id == id)
    }

    /// The parts drawn this frame.
    pub fn shown(&self) -> impl Iterator<Item = Shown> + '_ {
        self.now.iter().map(|(_, shown)| *shown)
    }

    /// Where `part` goes that the game has at `own`. `huds` are the widgets drawn last, for a part
    /// that is attached to one; `shrink` makes it smaller still; `example` says that it is made
    /// up for the editor.
    pub fn fix(
        &mut self,
        part: &Part,
        own: Rect,
        (screen, gui): ((f32, f32), f32),
        huds: &[Shown],
        (shrink, example): (f32, bool),
    ) -> Fix {
        let (scale, edge, back) = shape(part);
        let scale = scale * shrink;
        let to = if self.changed || self.editing || shrink != 1.0 {
            self.place(part, own, scale, screen, huds, 0)
        } else {
            own
        };
        let snap = |v: f32| (v * gui).round() / gui;
        let fix = Fix {
            from: own,
            to: if to == own {
                own
            } else {
                [snap(to[0]), snap(to[1]), to[2], to[3]]
            },
            scale,
            edge,
            back,
        };
        if self.changed || self.editing {
            self.now.retain(|(_, s)| s.piece.id != part.piece.id);
            self.now.push((
                own,
                Shown {
                    piece: part.piece,
                    rect: fix.to,
                    scale,
                    example,
                },
            ));
        }
        fix
    }

    fn place(
        &self,
        part: &Part,
        own: Rect,
        scale: f32,
        screen: (f32, f32),
        huds: &[Shown],
        depth: u8,
    ) -> Rect {
        let [x, y, w, h] = own;
        let (_, edge, _) = shape(part);
        let size = match edge {
            Edge::Left | Edge::Right => (h * scale, w * scale),
            Edge::Bottom | Edge::Top => (w * scale, h * scale),
        };
        let place = part.state.as_ref().map_or(Place::HOME, |s| s.place);
        if !place.home {
            let tied = place.tie.and_then(|tie| {
                let hud = huds.iter().find(|s| s.piece.id == tie.to).map(|s| s.rect);
                hud.or_else(|| self.last.get(&tie.to).map(|r| r.1))
            });
            let (x, y) = place.corner(size, screen, tied);
            return [x, y, size.0, size.1];
        }
        let Some(native) = &part.piece.kind.native else {
            return own;
        };
        let away = screen.1 - y - h;
        let along = screen.1 / 2.0 + x + w / 2.0 - screen.0 / 2.0 - size.1 / 2.0;
        let (px, py) = native.pivot;
        let (x, y) = match edge {
            Edge::Bottom => {
                let (dx, dy) = self.lift(native.on, px, screen, huds, depth);
                (x + (w - size.0) * px + dx, y + (h - size.1) * py + dy)
            }
            Edge::Top => (x + (w - size.0) * px, away),
            Edge::Left => (away, along),
            Edge::Right => (screen.0 - away - size.0, along),
        };
        [x, y, size.0, size.1]
    }

    /// How far the part under this one has taken it along, at `share` of its width.
    fn lift(
        &self,
        on: Option<Which>,
        share: f32,
        screen: (f32, f32),
        huds: &[Shown],
        depth: u8,
    ) -> (f32, f32) {
        let Some(below) = on.filter(|_| self.changed && depth < 8) else {
            return (0.0, 0.0);
        };
        let Some(part) = self.part(below) else {
            // One that is hidden holds nothing up, but what it stood on might.
            let native = LAYER.native(below).kind.native.as_ref();
            return self.lift(native.and_then(|n| n.on), share, screen, huds, depth + 1);
        };
        let (scale, edge, _) = shape(&part);
        if edge != Edge::Bottom {
            return (0.0, 0.0);
        }
        let Some(native) = &part.piece.kind.native else {
            return (0.0, 0.0);
        };
        let own = self
            .last
            .get(&part.piece.id)
            .map_or_else(|| (native.home)(screen), |r| r.0);
        let to = self.place(&part, own, scale, screen, huds, depth + 1);
        let point = |[x, y, w, _]: Rect| (x + w * share, y);
        let (from, to) = (point(own), point(to));
        (to.0 - from.0, to.1 - from.1)
    }
}

/// Its size, the edge it lies along and whether it runs the other way.
fn shape(part: &Part) -> (f32, Edge, bool) {
    let set = part.set();
    let scale = set.num("scale").max(0.1);
    let native = part.piece.kind.native.as_ref();
    if part.is_plain() || !native.is_some_and(|n| n.turns) {
        return (scale, Edge::Bottom, false);
    }
    let edge = Edge::ALL[set.pick("edge", Edge::CHOICES)];
    let mut back = set.on("reverse");
    let start = part.piece.kind.start();
    if start.contains_key("fill") && !set.is("fill", Set(start).text("fill")) {
        back = !back;
    }
    (scale, edge, back)
}

/// The part whose kind is named `id`.
pub fn find(id: &str) -> Option<Which> {
    let at = ALL.iter().position(|kind| kind.id == id)?;
    Which::ALL.get(at).copied()
}

impl Which {
    const ALL: [Which; 17] = [
        Which::Hotbar,
        Which::Bar,
        Which::Level,
        Which::Health,
        Which::Armor,
        Which::Hunger,
        Which::Air,
        Which::Message,
        Which::Held,
        Which::Title,
        Which::Subtitle,
        Which::Boss,
        Which::Scoreboard,
        Which::Players,
        Which::Effects,
        Which::Captions,
        Which::Chat,
    ];

    pub fn kind(self) -> &'static Kind {
        &ALL[self as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vision_config::Module;

    const SCREEN: (f32, f32) = (480.0, 270.0);

    /// Tests share the one layer.
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        let guard = crate::tests::alone();
        for piece in LAYER.natives() {
            piece.go_home();
        }
        guard
    }

    fn fix(parts: &mut Parts, which: Which) -> Fix {
        let part = parts.part(which).unwrap();
        let own = (which.kind().native.as_ref().unwrap().home)(SCREEN);
        parts.fix(&part, own, (SCREEN, 2.0), &[], (1.0, false))
    }

    #[test]
    fn every_part_is_where_the_game_has_it() {
        let _alone = alone();
        let mut parts = Parts::default();
        parts.begin(true);
        for (i, kind) in ALL.iter().enumerate() {
            let piece = LAYER.natives()[i];
            assert_eq!(piece.kind, kind);
            assert!(fix(&mut parts, piece.which().unwrap()).is_still());
        }
        assert_eq!(parts.shown().count(), 17);
    }

    #[test]
    fn what_stands_on_the_hotbar_goes_where_it_goes() {
        let _alone = alone();
        let hotbar = LAYER.native(Which::Hotbar);
        let own = (Which::Hotbar.kind().native.as_ref().unwrap().home)(SCREEN);
        hotbar.change(|s| {
            s.place
                .put((own[0] + 10.0, own[1] - 40.0), (own[2], own[3]), SCREEN)
        });
        let mut parts = Parts::default();
        parts.begin(false);
        for which in [
            Which::Bar,
            Which::Level,
            Which::Armor,
            Which::Air,
            Which::Held,
        ] {
            let fix = fix(&mut parts, which);
            let moved = (fix.to[0] - fix.from[0], fix.to[1] - fix.from[1]);
            assert_eq!(moved, (10.0, -40.0), "{which:?}");
        }
        assert!(fix(&mut parts, Which::Boss).is_still());
        // One put somewhere by hand stays there.
        LAYER.native(Which::Health).change(|s| {
            s.place.put((0.0, 0.0), (81.0, 9.0), SCREEN);
        });
        parts.begin(false);
        assert_eq!(fix(&mut parts, Which::Health).to, [0.0, 0.0, 81.0, 9.0]);
        for piece in LAYER.natives() {
            piece.go_home();
        }
    }

    #[test]
    fn a_bar_lies_along_each_edge() {
        let _alone = alone();
        let hotbar = LAYER.native(Which::Hotbar);
        let mut parts = Parts::default();
        for (edge, to, first) in [
            ("left", [0.0, 44.0, 22.0, 182.0], (0.0, 44.0)),
            ("top", [149.0, 0.0, 182.0, 22.0], (149.0, 0.0)),
            ("right", [458.0, 44.0, 22.0, 182.0], (480.0, 44.0)),
        ] {
            hotbar.set("edge", vision_config::Value::Text(edge.into()));
            parts.begin(false);
            let fix = fix(&mut parts, Which::Hotbar);
            assert_eq!(fix.to, to, "{edge}");
            // The first slot's outer corner.
            assert_eq!(fix.map((149.0, 270.0)), first, "{edge}");
        }
        hotbar.go_home();
    }

    #[test]
    fn a_hidden_part_is_only_there_in_the_editor() {
        let _alone = alone();
        let boss = LAYER.native(Which::Boss);
        boss.change(|s| s.hidden = true);
        let mut parts = Parts::default();
        parts.begin(false);
        assert!(parts.part(Which::Boss).is_none());
        parts.begin(true);
        assert!(parts.part(Which::Boss).unwrap().faint);
        boss.go_home();
    }

    #[test]
    fn the_layer_keeps_the_parts() {
        let _alone = alone();
        use vision_config::Document;
        let air = LAYER.native(Which::Air);
        air.set("reverse", vision_config::Value::Bool(true));
        let saved = LAYER.to_json();
        air.go_home();
        assert!(air.is_plain());
        LAYER.load(&saved);
        assert!(Set(&air.state().values).on("reverse"));
        assert!(air.state().place.home);
        LAYER.load(&serde_json::Map::new());
        assert!(air.is_plain());
    }
}
