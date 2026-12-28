//! Pictures: one of the player's own, the player, and the resource pack.
use crate::{
    Facts, Paper,
    canvas::{Align, Rect, fade},
    kind::{Content, Group, Kind, Pen, Set, Widget},
    paper::Turn,
    photo::{Photo, Ready},
    rows,
    widgets::Every,
};
use std::time::SystemTime;
use vision_config::{Opt, option};

const WHOLE: Rect = [0.0, 0.0, 1.0, 1.0];

pub static IMAGE: Kind = Kind::new(
    ("image", "Custom Image", Group::Info, "eye"),
    "A picture from your computer.",
    || {
        let file = option::Kind::File {
            folder: false,
            types: &["png", "jpg", "jpeg", "webp"],
        };
        rows![
            "file": Opt::new("Image", file).about("A PNG, JPEG or WebP file.") => "",
            "aspect": Opt::switch("Keep its shape").about("Fits the picture in without stretching it.") => true,
            "smooth": Opt::switch("Smooth").about("Off keeps the pixels of pixel art sharp.") => true,
            "opacity": Opt::slider("Opacity", 0.0, 100.0).step(1.0).unit("%") => 100.0,
            "corner": Opt::slider("Corner radius", 0.0, 50.0).step(1.0).unit("%") => 0.0,
        ]
    },
    || Box::new(Image::default()),
)
.sized((64.0, 64.0), (2.0, 2.0))
.bare()
.tags(&["picture", "photo", "logo"]);

#[derive(Default)]
struct Image {
    photo: Option<Photo>,
    /// What it was loaded from: the file, when it was written, and how.
    from: Option<(String, Option<SystemTime>, Ready)>,
    look: Every,
}

/// Bigger files are left alone.
const BIGGEST: u64 = 16 << 20;

impl Image {
    fn load(&mut self, set: Set, now: f64) {
        let path = set.text("file").trim();
        let ready = Ready {
            most: 1024,
            round: set.num("corner") / 100.0,
            smooth: set.on("smooth"),
        };
        let same = |from: &(String, Option<SystemTime>, Ready)| from.0 == path && from.2 == ready;
        if self.from.as_ref().is_some_and(same) && !self.look.due(now, 1.0) {
            return;
        }
        // The file is looked at once a second: it may be changed while the game runs.
        let about = std::fs::metadata(path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= BIGGEST);
        let from = (
            path.to_owned(),
            about.and_then(|m| m.modified().ok()),
            ready,
        );
        if self.from.as_ref() == Some(&from) {
            return;
        }
        let bytes = from.1.and_then(|_| std::fs::read(path).ok());
        self.photo = bytes.and_then(|bytes| Photo::load(&bytes, ready));
        self.from = Some(from);
    }
}

impl Widget for Image {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        self.load(set, facts.now);
        if self.photo.is_none() && !facts.example {
            return Content::Nothing;
        }
        let (w, h) = pen.look.fixed.unwrap_or((64.0, 64.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let Some(photo) = &self.photo else {
            let radius = set.num("corner") / 100.0 * w.min(h);
            paper.canvas.rect([0.0, 0.0, w, h], radius, 0x40FF_FFFF);
            paper
                .canvas
                .outline([0.0, 0.0, w, h], radius, 1.0, 0x80FF_FFFF);
            let icon = (w.min(h) * 0.4).min(24.0);
            return paper
                .canvas
                .icon("eye", (w / 2.0, h / 2.0), icon, 0xC0FF_FFFF);
        };
        let mut rect = [0.0, 0.0, w, h];
        if set.on("aspect") {
            let (pw, ph) = (photo.width as f32, photo.height as f32);
            let by = (w / pw).min(h / ph);
            let (pw, ph) = (pw * by, ph * by);
            rect = [(w - pw) / 2.0, (h - ph) / 2.0, pw, ph];
        }
        let ink = fade(!0, set.num("opacity") / 100.0);
        paper.canvas.photo(photo, WHOLE, rect, ink);
    }
}

pub static PREVIEW: Kind = Kind::new(
    ("player_preview", "Player Preview", Group::Player, "group"),
    "Yourself, with what you wear and hold.",
    || rows![
        "doll": Opt::switch("Paper doll").about("Turns the head and body as you do.") => false,
        "name": Opt::switch("Name").about("Your name over your head.") => false,
        "turn": Opt::slider("Turned", 0.0, 360.0).step(1.0).unit("°").only_without("doll") => 180.0,
        "tilt": Opt::slider("Tilted", -90.0, 90.0).step(1.0).unit("°").only_without("doll") => 0.0,
        "zoom": Opt::slider("Player size", 10.0, 80.0).step(1.0).unit(" px") => 40.0,
        "stand": Opt::slider("Stands at", 0.0, 1.0).step(0.05).about("0 is the top of the box and 1 its bottom.") => 0.5,
    ],
    || Box::new(Preview),
)
.sized((80.0, 120.0), (24.0, 36.0))
.tags(&["doll", "skin", "character"]);

struct Preview;

impl Widget for Preview {
    fn content(&mut self, _: Set, facts: &Facts, pen: &Pen) -> Content {
        if !facts.in_world {
            return Content::Nothing;
        }
        let (w, h) = pen.look.fixed.unwrap_or((80.0, 120.0));
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let size = set.num("zoom") * h / 120.0;
        let stand = set.num("stand");
        // How much of the box is not player, in blocks.
        let free = (h / size - 1.8).max(0.0);
        let turn = if set.on("doll") {
            Turn {
                body: 180.0 + facts.body_lag,
                head: 180.0,
                pitch: facts.pitch,
                tilt: 0.0,
                size,
                down: free * (stand - 0.5),
            }
        } else {
            let (body, tilt) = (set.num("turn"), set.num("tilt"));
            Turn {
                body,
                head: body,
                pitch: -tilt,
                tilt,
                size,
                down: free * (stand - 0.5),
            }
        };
        let rect = [0.0, 0.0, w, h];
        if !paper.player(rect, turn) {
            let high = (h * 0.6).min(w);
            paper.canvas.icon(
                "group",
                (w / 2.0, h / 2.0),
                high * 0.5,
                fade(paper.look.ink, 0.5),
            );
        }
        if set.on("name") {
            let head = h / 2.0 + turn.down * size - 0.9 * size;
            let y = (head - paper.look.line() - 2.0).max(1.0);
            paper.text(&facts.player, (w / 2.0, y), Align::Centre, paper.look.ink);
        }
    }
}

pub static PACK: Kind = Kind::new(
    ("resource_pack", "Resource Pack", Group::Info, "folder"),
    "The resource pack you play with.",
    || rows![
        "under": Opt::switch("Skip overlays").about("Shows the lowest pack instead of the one laid over the others.") => true,
        "icon": Opt::switch("Icon") => true,
        "about": Opt::switch("Description") => true,
    ],
    || Box::new(PackCard),
)
.tags(&["texture pack"]);

struct PackCard;

/// The pack's picture, the space after it and how wide its description gets.
const PICTURE: f32 = 32.0;
const APART: f32 = 4.0;
const ABOUT: f32 = 140.0;

impl PackCard {
    fn pack<'a>(set: Set, facts: &'a Facts) -> Option<&'a crate::facts::Pack> {
        if set.on("under") {
            facts.packs.first()
        } else {
            facts.packs.last()
        }
    }
    fn words(set: Set, facts: &Facts, wrap: impl Fn(&str) -> Vec<String>) -> (String, Vec<String>) {
        let Some(pack) = Self::pack(set, facts) else {
            let about = "The game as it looks by itself.";
            return (
                "Default".into(),
                if set.on("about") {
                    wrap(about)
                } else {
                    Vec::new()
                },
            );
        };
        let mut lines = Vec::new();
        for line in pack.about.plain().split('\n').filter(|_| set.on("about")) {
            lines.extend(wrap(line));
        }
        lines.retain(|line| !line.trim().is_empty());
        lines.truncate(4);
        (pack.name.clone(), lines)
    }
}

impl Widget for PackCard {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let cut = pen.look.cut();
        let (name, lines) = Self::words(set, facts, |t| {
            pen.ruler.wrap(t, ABOUT * pen.look.text_scale, cut)
        });
        let wide = lines
            .iter()
            .map(|l| pen.width(l))
            .fold(pen.width(&name), f32::max);
        let high = pen.line() + pen.look.spacing() * lines.len() as f32;
        if set.on("icon") {
            Content::Own(PICTURE + APART + wide, high.max(PICTURE))
        } else {
            Content::Own(wide, high)
        }
    }
    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, (_, h): (f32, f32)) {
        let (look, cut) = (paper.look, paper.look.cut());
        let wrap = |t: &str| paper.canvas.wrap(t, ABOUT * look.text_scale, cut);
        let (name, lines) = Self::words(set, facts, wrap);
        let mut x = 0.0;
        if set.on("icon") {
            let rect = [0.0, (h - PICTURE) / 2.0, PICTURE, PICTURE];
            let own = Self::pack(set, facts).and_then(|p| p.icon.as_ref());
            if let Some(photo) = own {
                paper.canvas.photo(photo, WHOLE, rect, !0);
            } else {
                paper.canvas.rect(rect, 4.0, fade(look.ink, 0.12));
                paper
                    .canvas
                    .icon("folder", (PICTURE / 2.0, h / 2.0), 16.0, look.ink);
            }
            x = PICTURE + APART;
        }
        let high = look.line() + look.spacing() * lines.len() as f32;
        let mut y = (h - high) / 2.0;
        paper.text(&name, (x, y), Align::Left, look.ink);
        for line in &lines {
            y += look.spacing();
            paper.text(line, (x, y), Align::Left, fade(look.ink, 0.7));
        }
    }
}
