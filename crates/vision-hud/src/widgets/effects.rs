//! The status effects on the player, after EvergreenHUD's Potion Effects: what each shows can be
//! changed for all of them, for a kind of them and for a single one.
use crate::{
    Facts, Paper,
    canvas::{Align, fade},
    facts::{Effect, Nature},
    kind::{Content, Group, Kind, Pen, Row, Set, Start, Widget},
    look::{Case, Heft, Look},
    rows,
    text::clock,
};
use std::sync::OnceLock;
use vision_config::{
    Opt,
    option::{self, Choices, Range},
};

pub static EFFECTS: Kind = Kind::new(
    ("effects", "Potion Effects", Group::Player, "filter"),
    "The effects on you, how strong they are and how long they stay.",
    options,
    || Box::new(Effects::default()),
)
.bare()
.tags(&["status effects", "potions", "buffs"]);

/// An icon's side.
const ICON: f32 = 18.0;

const KINDS: [(&str, &str); 4] = [
    ("beneficial", "Beneficial Effects"),
    ("neutral", "Neutral Effects"),
    ("harmful", "Harmful Effects"),
    ("ambient", "Ambient Effects"),
];

const SINGLE: [(&str, &str); 41] = [
    ("absorption", "Absorption"),
    ("bad_omen", "Bad Omen"),
    ("blindness", "Blindness"),
    ("breath_of_the_nautilus", "Breath of the Nautilus"),
    ("conduit_power", "Conduit Power"),
    ("darkness", "Darkness"),
    ("dolphins_grace", "Dolphin's Grace"),
    ("fire_resistance", "Fire Resistance"),
    ("freezing", "Freezing"),
    ("glowing", "Glowing"),
    ("haste", "Haste"),
    ("health_boost", "Health Boost"),
    ("hero_of_the_village", "Hero of the Village"),
    ("hunger", "Hunger"),
    ("infested", "Infested"),
    ("instant_damage", "Instant Damage"),
    ("instant_health", "Instant Health"),
    ("invisibility", "Invisibility"),
    ("jump_boost", "Jump Boost"),
    ("levitation", "Levitation"),
    ("luck", "Luck"),
    ("mining_fatigue", "Mining Fatigue"),
    ("nausea", "Nausea"),
    ("night_vision", "Night Vision"),
    ("oozing", "Oozing"),
    ("poison", "Poison"),
    ("raid_omen", "Raid Omen"),
    ("regeneration", "Regeneration"),
    ("resistance", "Resistance"),
    ("saturation", "Saturation"),
    ("slow_falling", "Slow Falling"),
    ("slowness", "Slowness"),
    ("speed", "Speed"),
    ("strength", "Strength"),
    ("trial_omen", "Trial Omen"),
    ("unluck", "Bad Luck"),
    ("water_breathing", "Water Breathing"),
    ("weakness", "Weakness"),
    ("weaving", "Weaving"),
    ("wind_charged", "Wind Charged"),
    ("wither", "Wither"),
];

/// What can be changed for some effects only, and what it is called.
const CHANGES: Choices = &[
    ("icon", "Icon"),
    ("icon_blink", "Icon blinks"),
    ("icon_gap", "Space after the icon"),
    ("name", "Name"),
    ("called", "What it is called"),
    ("name_blink", "Name blinks"),
    ("name_ink", "Name colour"),
    ("level", "Level"),
    ("roman", "Level is written"),
    ("case_own", "Case"),
    ("name_style", "Name style"),
    ("time", "Time left"),
    ("time_blink", "Time blinks"),
    ("time_ink", "Time colour"),
    ("time_style", "Time style"),
    ("seen", "Show at all"),
    ("ambient_too", "Ambient ones"),
    ("kinds", "Kinds"),
    ("endless", "Endless ones"),
    ("times", "Time ranges"),
    ("levels", "Level ranges"),
    ("blink_from", "Blinks from"),
];

const STYLES: Choices = &[
    ("bold", "Bold"),
    ("italic", "Italic"),
    ("underline", "Underline"),
];

fn leak(text: String) -> &'static str {
    // ponytail: the options are made once.
    Box::leak(text.into_boxed_str())
}

/// The settings an effect has, first for all of them.
fn settings() -> Vec<Row> {
    let ranges = |most: f64| option::Kind::NumberList(Range::new(0.0, most));
    rows![
        "icon": Opt::switch("Icon") => true,
        "icon_blink": Opt::switch("Icon blinks") => true,
        "icon_gap": Opt::slider("Space after the icon", 0.0, 10.0).step(1.0).unit(" px") => 3.0,
        "name": Opt::switch("Name") => true,
        "called": Opt::text("Called").about("#effect is the effect's own name.") => "#effect",
        "name_blink": Opt::switch("Name blinks") => true,
        "name_ink": Opt::colour("Name colour") => 0xFFFF_FFFF,
        "name_style": Opt::multi("Name style", STYLES) => &[][..],
        "level": Opt::switch("Level") => true,
        "roman": Opt::radio("Level is written", &[("roman", "II"), ("plain", "2")]) => "roman",
        "case_own": Opt::dropdown("Case", Case::CHOICES) => "normal",
        "time": Opt::switch("Time left") => true,
        "time_blink": Opt::switch("Time blinks") => true,
        "time_ink": Opt::colour("Time colour") => 0xFFFF_FFFF,
        "time_style": Opt::multi("Time style", STYLES) => &[][..],
        "blink_from": Opt::slider("Blinks from", 0.0, 60.0).step(1.0).unit(" s").about("With this much time left. 0 never blinks.") => 10.0,
        "seen": Opt::switch("Show at all") => true,
        "ambient_too": Opt::multi("Ambient ones", &[("ambient", "From a beacon"), ("other", "All others")]) => &["ambient", "other"][..],
        "kinds": Opt::multi("Kinds", &[("good", "Beneficial"), ("neutral", "Neutral"), ("bad", "Harmful")]) => &["good", "neutral", "bad"][..],
        "endless": Opt::multi("Endless ones", &[("endless", "Without an end"), ("ending", "With an end")]) => &["endless", "ending"][..],
        "times": Opt::new("Time ranges", ranges(16_777_216.0)).about("Pairs of seconds: from, to, from, to. Only effects with that much time left are shown. Empty shows all.") => &[][..],
        "levels": Opt::new("Level ranges", ranges(255.0)).about("Pairs of levels: from, to. 0 is level I. Empty shows all.") => &[][..],
    ]
}

fn scopes() -> impl Iterator<Item = (&'static str, &'static str)> {
    KINDS.into_iter().chain(SINGLE)
}

fn all_scopes() -> Choices {
    static ALL: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    ALL.get_or_init(|| scopes().collect())
}

/// The order rules apply in, the first one last.
fn rules() -> Choices {
    static ALL: OnceLock<Vec<(&str, &str)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let first = [("name", "Name"), ("time", "Time left"), ("level", "Level")];
        first.into_iter().chain(scopes()).collect()
    })
}

fn options() -> Vec<Row> {
    let order = |choices| option::Kind::Order {
        choices,
        checks: true,
    };
    let mut rows = rows![
        "mode": Opt::radio("Layout", &[("auto", "Auto"), ("full", "Full"), ("line", "One line"), ("stacked", "Stacked")]).about("Auto goes by where on the screen it is.") => "auto",
        "way": Opt::radio("Direction", &[("auto", "Auto"), ("down", "Vertical"), ("across", "Horizontal")]) => "auto",
        "align": Opt::radio("Keeps to the", &[("auto", "Auto"), ("left", "Left"), ("middle", "Middle"), ("right", "Right")]) => "auto",
        "gap": Opt::slider("Space between effects", 0.0, 10.0).step(1.0).unit(" px") => 2.0,
        "sort": Opt::new("Sorted by", order(rules())).about("The upper rule counts first.").at("General", "Order") => &[][..],
        "back": Opt::switch("The other way round").at("General", "Order") => false,
        "instead": Opt::switch("Hide the game's own icons").about("The ones in the top right of the screen.").at("General", "In the game") => false,
        "faint": Opt::switch("Hidden ones in the editor").about("Shows effects your filters hide, faintly, while you edit the HUD.").at("General", "In the game") => true,
    ];
    let place = |key: &str| match key {
        "icon" | "icon_blink" | "icon_gap" => "Icon",
        "time" | "time_blink" | "time_ink" | "time_style" | "blink_from" => "Time",
        "seen" | "ambient_too" | "kinds" | "endless" | "times" | "levels" => "Filter",
        _ => "Name",
    };
    rows.extend(rows![
        "apart": Opt::switch("Style name and time apart").about("Otherwise both have the HUD's own text style and colour.").at("Effects", "Text") => false,
    ]);
    for mut row in settings() {
        let key = row.opt.key;
        if key == "case_own" {
            continue;
        }
        row.opt = row.opt.at("Effects", place(key));
        if matches!(key, "name_ink" | "name_style" | "time_ink" | "time_style") {
            row.opt = row.opt.only_with("apart");
        }
        rows.push(row);
    }
    rows.push(Row {
        opt: {
            let mut opt = Opt::new("Different for", order(all_scopes()))
                .about("Pick the effects that should look different; each gets a list of its own below. The upper one counts first.")
                .at("Differences", "");
            opt.key = "differ";
            opt
        },
        value: (&[][..]).start(),
    });
    for (scope, title) in scopes() {
        let list = leak(format!("{scope}.changes"));
        let mut opt = Opt::multi("Changes", CHANGES)
            .about("What is different here. The rest stays as it is for all effects.")
            .at("Differences", "")
            .fold(title)
            .only_if("differ", &[scope]);
        opt.key = list;
        rows.push(Row {
            opt,
            value: (&[][..]).start(),
        });
        for mut row in settings() {
            let own = row.opt.key;
            row.opt = row
                .opt
                .at("Differences", "")
                .fold(title)
                .only_if("differ", &[scope])
                .only_if(list, &[own]);
            row.opt.key = leak(format!("{scope}.{own}"));
            rows.push(row);
        }
    }
    rows
}

/// The settings of one effect: those of the first scope that changes them, or everyone's.
struct Own<'a> {
    set: Set<'a>,
    /// The scopes it is in, and what each changes.
    layers: Vec<(&'a str, Vec<&'a str>)>,
}

impl<'a> Own<'a> {
    fn of(set: Set<'a>, effect: &Effect) -> Self {
        let path = effect
            .id
            .split_once(':')
            .map_or(&*effect.id, |(_, path)| path);
        let kind = match effect.nature {
            Nature::Good => "beneficial",
            Nature::Neutral => "neutral",
            Nature::Bad => "harmful",
        };
        let here = |scope: &&str| match *scope {
            "ambient" => effect.ambient,
            scope => scope == kind || scope == path,
        };
        let differ = set.list("differ").into_iter().filter(here);
        let layers = differ.map(|scope| (scope, set.list(&format!("{scope}.changes"))));
        Self {
            set,
            layers: layers.collect(),
        }
    }
    /// The option that says `key`, and whether it is a scope's own.
    fn key(&self, key: &str) -> (String, bool) {
        match self
            .layers
            .iter()
            .find(|(_, changes)| changes.contains(&key))
        {
            Some((scope, _)) => (format!("{scope}.{key}"), true),
            None => (key.to_owned(), false),
        }
    }
    fn on(&self, key: &str) -> bool {
        self.set.on(&self.key(key).0)
    }
    fn num(&self, key: &str) -> f32 {
        self.set.num(&self.key(key).0)
    }
    fn text(&self, key: &str) -> &'a str {
        self.set.text(&self.key(key).0)
    }
    fn has(&self, key: &str, id: &str) -> bool {
        self.set.has(&self.key(key).0, id)
    }
    /// Whether `value` is in one of the ranges, or there are none.
    fn within(&self, key: &str, value: f32) -> bool {
        let ends = self.set.numbers(&self.key(key).0);
        let (pairs, _) = ends.as_chunks::<2>();
        pairs.is_empty() || pairs.iter().any(|&[from, to]| value >= from && value <= to)
    }

    fn shows(&self, effect: &Effect) -> bool {
        let kind = match effect.nature {
            Nature::Good => "good",
            Nature::Neutral => "neutral",
            Nature::Bad => "bad",
        };
        self.on("seen")
            && self.has(
                "ambient_too",
                if effect.ambient { "ambient" } else { "other" },
            )
            && self.has("kinds", kind)
            && self.has(
                "endless",
                if effect.left.is_none() {
                    "endless"
                } else {
                    "ending"
                },
            )
            && effect
                .left
                .is_none_or(|left| self.within("times", left as f32 / 20.0))
            && self.within("levels", effect.level as f32)
    }

    fn name(&self, effect: &Effect) -> String {
        let called = self.text("called").trim();
        let called = if called.is_empty() { "#effect" } else { called };
        called.replace("#effect", &effect.name)
    }

    /// How the `name` or `time` is written.
    fn look(&self, look: &Look, part: &str) -> Look {
        let mut own = look.clone();
        let (style, scoped) = self.key(&format!("{part}_style"));
        if scoped || self.set.on("apart") {
            let has = |id: &str| self.set.has(&style, id);
            own.weight = if has("bold") { Heft::Bold } else { own.weight };
            own.italic = has("italic");
            own.underline = has("underline");
        }
        let (ink, scoped) = self.key(&format!("{part}_ink"));
        if scoped || self.set.on("apart") {
            own.ink = self.set.ink(&ink);
        }
        let (case, scoped) = self.key("case_own");
        if scoped && part == "name" {
            let id = self.set.text(&case);
            own.case = Case::ALL
                .iter()
                .copied()
                .find(|c| c.id() == id)
                .unwrap_or(own.case);
        }
        own
    }
}

/// 4 as IV.
fn roman(mut value: u32) -> String {
    const PARTS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (part, letters) in PARTS {
        while value >= part {
            out.push_str(letters);
            value -= part;
        }
    }
    out
}

/// One effect as it is drawn.
struct Entry {
    icon: Option<(String, u32)>,
    gap: f32,
    name: Option<(String, Look)>,
    time: Option<(String, Look)>,
    /// Whether the icon, the name and the time fade in and out.
    blinks: [bool; 3],
    faint: bool,
}

impl Entry {
    fn new(effect: &Effect, set: Set, look: &Look, faint: bool) -> Self {
        let own = Own::of(set, effect);
        let level = (own.on("level") && effect.level > 0).then(|| {
            let level = effect.level + 1;
            if own.text("roman") == "roman" {
                roman(level)
            } else {
                level.to_string()
            }
        });
        let name = match (own.on("name"), level) {
            (true, Some(level)) => Some(format!("{} {level}", own.name(effect))),
            (true, None) => Some(own.name(effect)),
            (false, level) => level,
        };
        let time = own.on("time").then(|| match effect.left {
            Some(left) => clock(u64::from(left / 20)),
            None => "**:**".into(),
        });
        let near = |left: u32| left as f32 <= own.num("blink_from") * 20.0;
        let ending = own.num("blink_from") > 0.0 && effect.left.is_some_and(near);
        let sprite = match effect.id.split_once(':') {
            Some((space, path)) if space != "minecraft" => {
                format!("{space}:gui/sprites/mob_effect/{path}")
            }
            Some((_, path)) => format!("gui/sprites/mob_effect/{path}"),
            None => format!("gui/sprites/mob_effect/{}", effect.id),
        };
        Self {
            icon: own.on("icon").then_some((sprite, effect.colour)),
            gap: own.num("icon_gap"),
            name: name.map(|name| (name, own.look(look, "name"))),
            time: time.map(|time| (time, own.look(look, "time"))),
            blinks: ["icon_blink", "name_blink", "time_blink"].map(|key| ending && own.on(key)),
            faint,
        }
    }
    fn empty(&self) -> bool {
        self.icon.is_none() && self.name.is_none() && self.time.is_none()
    }
    fn words(&self) -> impl Iterator<Item = &(String, Look)> {
        self.name.iter().chain(&self.time)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Full,
    Line,
    Stacked,
}

/// How the entries lie, from the options and where on the screen the widget is.
#[derive(Clone, Copy)]
struct Lay {
    mode: Mode,
    across: bool,
    /// 0 left, 0.5 middle, 1 right.
    side: f32,
    /// At the bottom of the screen the icons are under the text.
    bottom: bool,
}

impl Lay {
    fn of(set: Set, look: &Look) -> Self {
        let (x, y) = look.pivot;
        let middle = (0.25..=0.75).contains(&x);
        Self {
            mode: match set.text("mode") {
                "full" => Mode::Full,
                "line" => Mode::Line,
                "auto" if !middle => Mode::Full,
                _ => Mode::Stacked,
            },
            across: match set.text("way") {
                "auto" => middle,
                way => way == "across",
            },
            side: match set.text("align") {
                "left" => 0.0,
                "middle" => 0.5,
                "right" => 1.0,
                _ if middle => 0.5,
                _ => x.round(),
            },
            bottom: y > 0.75,
        }
    }
}

#[derive(Default)]
struct Effects {
    shown: Vec<Entry>,
    /// One entry's size.
    size: (f32, f32),
}

/// The space between a name and a time on one line, as a part of the text size.
const APART: f32 = 4.0;

impl Effects {
    fn entries(set: Set, facts: &Facts, look: &Look) -> Vec<Entry> {
        let mut list: Vec<&Effect> = facts.effects.iter().collect();
        for rule in set.list("sort").into_iter().rev() {
            sort(&mut list, rule, set);
        }
        if set.on("back") {
            list.reverse();
        }
        let faintly = facts.editing && set.on("faint");
        let one = |effect: &Effect| {
            let shows = Own::of(set, effect).shows(effect);
            (shows || faintly).then(|| Entry::new(effect, set, look, !shows))
        };
        let mut entries: Vec<Entry> = list.into_iter().filter_map(one).collect();
        entries.retain(|entry| !entry.empty());
        if entries.is_empty() && facts.example {
            // The options leave nothing, but it has to be somewhere in the editor.
            entries.push(Entry {
                icon: None,
                gap: 0.0,
                name: Some(("No applicable effects".into(), look.clone())),
                time: None,
                blinks: [false; 3],
                faint: true,
            });
        }
        entries
    }
}

fn sort(list: &mut [&Effect], rule: &str, set: Set) {
    let nature = |list: &mut [&Effect], first: Nature| list.sort_by_key(|e| e.nature != first);
    match rule {
        "name" => list.sort_by_cached_key(|e| Own::of(set, e).name(e).to_lowercase()),
        "time" => list.sort_by_key(|e| e.left.unwrap_or(u32::MAX)),
        "level" => list.sort_by_key(|e| std::cmp::Reverse(e.level)),
        // As EvergreenHUD does: those from a beacon come last.
        "ambient" => list.sort_by_key(|e| e.ambient),
        "beneficial" => nature(list, Nature::Good),
        "neutral" => nature(list, Nature::Neutral),
        "harmful" => nature(list, Nature::Bad),
        path => list.sort_by_key(|e| e.id.split_once(':').map_or(&*e.id, |i| i.1) != path),
    }
}

/// From 1 to a quarter and back each second.
fn blinking(now: f64) -> f32 {
    let turn = (now.fract() * std::f64::consts::TAU) as f32;
    0.25 + 0.75 * (turn.cos() + 1.0) / 2.0
}

impl Widget for Effects {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        self.shown = Self::entries(set, facts, pen.look);
        if self.shown.is_empty() {
            return Content::Nothing;
        }
        let lay = Lay::of(set, pen.look);
        let width = |(text, look): &(String, Look)| pen.dressed(look).width(text);
        let column = self.shown.iter().any(|e| e.icon.is_some());
        let size = |entry: &Entry| {
            let name = entry.name.as_ref().map_or(0.0, width);
            let time = entry.time.as_ref().map_or(0.0, width);
            let words = entry.words().count();
            let high = match words {
                0 => 0.0,
                _ if lay.mode == Mode::Line => pen.line(),
                n => pen.line() + pen.look.spacing() * (n - 1) as f32,
            };
            let gap = if entry.icon.is_some() && words > 0 {
                entry.gap
            } else {
                0.0
            };
            let icon = if entry.icon.is_some() { ICON } else { 0.0 };
            if lay.mode == Mode::Stacked {
                return (icon.max(name).max(time), icon + gap + high);
            }
            let text = if lay.mode == Mode::Line {
                let apart = if words == 2 {
                    APART * pen.look.text_scale
                } else {
                    0.0
                };
                name + apart + time
            } else {
                name.max(time)
            };
            (if column { ICON } else { 0.0 } + gap + text, icon.max(high))
        };
        self.size = self
            .shown
            .iter()
            .map(size)
            .fold((0.0, 0.0), |(w, h), (a, b)| (w.max(a), h.max(b)));
        let count = self.shown.len() as f32;
        let gaps = set.num("gap") * (count - 1.0);
        if lay.across {
            Content::Own(self.size.0 * count + gaps, self.size.1)
        } else {
            Content::Own(self.size.0, self.size.1 * count + gaps)
        }
    }

    fn draw(&mut self, set: Set, facts: &Facts, paper: &mut Paper, _: (f32, f32)) {
        let lay = Lay::of(set, paper.look);
        let (w, h) = self.size;
        let blink = blinking(facts.now);
        let (line, step) = (paper.look.line(), paper.look.spacing());
        let apart = APART * paper.look.text_scale;
        for (i, entry) in self.shown.iter().enumerate() {
            let along = i as f32 * (set.num("gap") + if lay.across { w } else { h });
            let (x, y) = if lay.across {
                (along, 0.0)
            } else {
                (0.0, along)
            };
            let alpha = |part: usize| {
                let faint = if entry.faint { 0.5 } else { 1.0 };
                faint * if entry.blinks[part] { blink } else { 1.0 }
            };
            let icon = |paper: &mut Paper, at: (f32, f32)| {
                if let Some((sprite, colour)) = &entry.icon {
                    let rect = [at.0, at.1, ICON, ICON];
                    let whole = [0.0, 0.0, 1.0, 1.0];
                    if !paper
                        .canvas
                        .picture(sprite, whole, rect, fade(!0, alpha(0)))
                    {
                        let middle = (at.0 + ICON / 2.0, at.1 + ICON / 2.0);
                        paper
                            .canvas
                            .circle(middle, 6.0, fade(0xFF00_0000 | colour, alpha(0)));
                    }
                }
            };
            // The words with their part of `blinks`, from top to bottom or left to right.
            let mut words = Vec::with_capacity(2);
            words.extend(entry.name.as_ref().map(|t| (t, 1)));
            words.extend(entry.time.as_ref().map(|t| (t, 2)));
            let turned = match lay.mode {
                Mode::Stacked => lay.bottom,
                Mode::Line => lay.side > 0.75,
                Mode::Full => false,
            };
            if turned {
                words.reverse();
            }
            let wide = |paper: &Paper, (text, look): &(String, Look)| {
                paper.canvas.width(&look.cased(text), look.cut())
            };
            let widths: Vec<f32> = words.iter().map(|(t, _)| wide(paper, t)).collect();
            let has_icon = entry.icon.is_some();
            let gap = if has_icon && !words.is_empty() {
                entry.gap
            } else {
                0.0
            };
            let say = |paper: &mut Paper, i: usize, at: (f32, f32)| {
                let ((text, look), part) = words[i];
                let ink = fade(look.ink, alpha(part));
                paper.dressed(look, |paper| paper.text(text, at, Align::Left, ink));
            };
            let lines = words.len();
            let high = if lines == 0 {
                0.0
            } else {
                line + step * (lines - 1) as f32
            };
            if lay.mode == Mode::Stacked {
                let whole = if has_icon { ICON } else { 0.0 } + gap + high;
                // Across the bottom of the screen they stand on one line.
                let top = if lay.across && lay.bottom {
                    y + h - whole
                } else {
                    y
                };
                let (icon_y, text_y) = if lay.bottom {
                    (top + high + gap, top)
                } else {
                    (top, top + whole - high)
                };
                icon(paper, (x + (w - ICON) / 2.0, icon_y));
                for i in 0..lines {
                    say(
                        paper,
                        i,
                        (x + (w - widths[i]) / 2.0, text_y + step * i as f32),
                    );
                }
                continue;
            }
            let text = if lay.mode == Mode::Line {
                widths.iter().sum::<f32>() + if lines == 2 { apart } else { 0.0 }
            } else {
                widths.iter().copied().fold(0.0, f32::max)
            };
            let whole = if has_icon { ICON } else { 0.0 } + gap + text;
            let left = x + (w - whole) * lay.side;
            let right = lay.side > 0.75;
            icon(
                paper,
                (
                    if right { left + text + gap } else { left },
                    y + (h - ICON) / 2.0,
                ),
            );
            let text_x = if right { left } else { left + whole - text };
            if lay.mode == Mode::Line {
                let mut at = text_x;
                for i in 0..lines {
                    say(paper, i, (at, y + (h - line) / 2.0));
                    at += widths[i] + apart;
                }
            } else {
                for i in 0..lines {
                    let at = text_x + (text - widths[i]) * lay.side;
                    say(paper, i, (at, y + (h - high) / 2.0 + step * i as f32));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vision_config::Value;

    fn list(ids: &[&str]) -> Value {
        ids.start()
    }

    #[test]
    fn a_difference_only_changes_what_it_lists() {
        let facts = Facts::default().example();
        let mut values = EFFECTS.start().clone();
        let poison = Effect {
            id: "minecraft:poison".into(),
            nature: Nature::Bad,
            name: "Poison".into(),
            ..Effect::default()
        };
        let speed = &facts.effects[0];
        values.insert("differ", list(&["poison", "harmful"]));
        values.insert("harmful.changes", list(&["name", "called"]));
        values.insert("harmful.name", Value::Bool(false));
        values.insert("harmful.called", Value::Text("Bad #effect".into()));
        values.insert("poison.changes", list(&["called"]));
        values.insert("poison.called", Value::Text("Ouch".into()));
        values.insert("poison.time", Value::Bool(false));
        let own = Own::of(Set(&values), &poison);
        assert_eq!(own.name(&poison), "Ouch");
        assert!(!own.on("name"));
        // It is switched off there, but not listed.
        assert!(own.on("time"));
        let own = Own::of(Set(&values), speed);
        assert_eq!((own.name(speed), own.on("name")), ("Speed".into(), true));
    }

    #[test]
    fn filters_and_order() {
        let facts = Facts::default().example();
        let mut values = EFFECTS.start().clone();
        let names = |values: &crate::kind::Values| -> Vec<String> {
            let look = Look::read(&EFFECTS, Set(values));
            let entries = Effects::entries(Set(values), &facts, &look);
            entries
                .into_iter()
                .filter_map(|e| Some(e.name?.0))
                .collect()
        };
        assert_eq!(
            names(&values),
            [
                "Speed II",
                "Strength",
                "Slowness",
                "Glowing",
                "Regeneration II"
            ]
        );
        values.insert("sort", list(&["harmful", "time"]));
        assert_eq!(
            names(&values),
            [
                "Slowness",
                "Regeneration II",
                "Strength",
                "Glowing",
                "Speed II"
            ]
        );
        values.insert(
            "times",
            Value::List(vec![Value::Number(5.0), Value::Number(30.0)]),
        );
        assert_eq!(names(&values), ["Strength", "Glowing"]);
        values.insert(
            "times",
            Value::List(vec![Value::Number(5000.0), Value::Number(5001.0)]),
        );
        assert_eq!(names(&values), ["No applicable effects"]);
        assert_eq!((roman(4), roman(1994)), ("IV".into(), "MCMXCIV".into()));
    }
}
