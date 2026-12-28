//! Widgets that are one line about the game.
use super::Every;
use crate::{
    Facts, Happened,
    frames::fps,
    kind::{Content, Group, Kind, Pen, Plain, Row, Set, Widget},
    rows,
    text::{Line, from_game, inked, number, plain, quality, quality_colour},
};
use std::collections::VecDeque;
use vision_config::Opt;

/// How many decimals, for the widgets that show a number.
pub(super) fn digits(places: f32) -> Vec<Row> {
    rows![
        "places": Opt::slider("Decimals", 0.0, 8.0).step(1.0) => places,
        "zeros": Opt::switch("Trailing zeros").about("Writes 2.50 rather than 2.5.") => true,
    ]
}

pub(super) fn with(mut rows: Vec<Row>, more: Vec<Row>) -> Vec<Row> {
    rows.extend(more);
    rows
}

pub(super) fn written(set: Set, value: f64) -> String {
    number(value, set.count("places"), set.on("zeros"))
}

pub static FPS: Kind = Kind::new(
    ("fps", "FPS", Group::Info, "lightning-01"),
    "Frames a second, with averages and lows if you ask for them.",
    || {
        with(
            rows![
                "format": Opt::text("What it says").about("#fps now, #cur over the last 50 ms, #avg average, #med median, #p95 and #p99 the slower frames, #low1 and #low01 the 1% and 0.1% lows, #cst how steady it is.") => "#fps",
                "every": Opt::slider("Update every", 0.0, 5.0).step(0.05).unit(" s").about("0 updates as fast as it can.") => 1.0,
                "coloured": Opt::switch("Colour by value").about("Green at your usual FPS, red at half of it.").at("General", "Colours") => false,
                "range": Opt::range("Show between", 0.0, 100.0).step(1.0).unit("%").about("0% is half your usual FPS, 100% is all of it.").at("General", "Shown") => [0.0, 100.0],
                "above": Opt::number("Hide above this FPS", 0.0, 100_000.0).step(1.0).about("0 never hides it.").at("General", "Shown") => 0.0,
            ],
            digits(0.0),
        )
    },
    || Box::new(Fps::default()),
)
.affix("FPS: ", "")
.tags(&["frames", "performance", "lows"]);

#[derive(Default)]
struct Fps {
    next: Every,
    held: String,
    /// The options the text was made with, to show a change of them at once.
    made: Option<(String, usize, bool)>,
    quality: Option<f32>,
}

impl Widget for Fps {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let data = &facts.frames;
        let format = set.text("format");
        let made = (format.to_owned(), set.count("places"), set.on("zeros"));
        if self.next.due(facts.now, set.num("every").into()) || self.made.as_ref() != Some(&made) {
            self.made = Some(made);
            self.quality = (data.usual > 0.0).then(|| {
                let usual = data.usual as f32;
                quality(facts.fps as f32, usual * 0.5, usual)
            });
            let mut text = format.to_owned();
            // The longer names first: `#low1` is not the start of `#low01`, but `#p9` would be.
            for (name, value) in [
                ("#fps", f64::from(facts.fps)),
                ("#cur", data.recent),
                ("#avg", fps(data.mean)),
                ("#med", fps(data.median)),
                ("#p50", fps(data.median)),
                ("#low01", fps(data.low01)),
                ("#low1", fps(data.low1)),
                ("#p95", fps(data.p95)),
                ("#p99", fps(data.p99)),
                ("#cst", data.steady),
            ] {
                if text.contains(name) {
                    text = text.replace(name, &written(set, value));
                }
            }
            self.held = text;
        }
        let (from, to) = set.span("range");
        let above = set.num("above");
        let share = self.quality.map(|q| q * 100.0);
        if share.is_some_and(|q| q < from || q > to) || above > 0.0 && facts.fps as f32 > above {
            return Content::Nothing;
        }
        let colour = self.quality.filter(|_| set.on("coloured"));
        Content::Value(self.held.clone(), colour.map(quality_colour))
    }
}

pub static PING: Kind = Kind::new(
    ("ping", "Ping", Group::Info, "cloud"),
    "How long the server takes to answer.",
    || rows![
        "format": Opt::text("What it says").about("#ping now, #avg average, #high the highest since you joined.") => "#pingms",
        "every": Opt::slider("Update every", 0.25, 5.0).step(0.25).unit(" s") => 0.5,
        "alone": Opt::switch("Show in singleplayer") => true,
        "coloured": Opt::switch("Colour by value").about("Green at 30 ms or less, red at 200 ms and above.").at("General", "Colours") => false,
    ],
    || Box::new(Ping::default()),
)
.affix("Ping: ", "")
.tags(&["latency", "ms", "lag"]);

#[derive(Default)]
struct Ping {
    next: Every,
    count: u64,
    sum: f64,
    highest: i64,
    last: Option<i64>,
}

impl Widget for Ping {
    fn hear(&mut self, _: Set, facts: &Facts) {
        if facts.happened.iter().any(|h| h.1 == Happened::Joined) {
            *self = Self::default();
        }
    }
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        if facts.singleplayer && !set.on("alone") {
            return Content::Nothing;
        }
        if self.next.due(facts.now, set.num("every").into()) {
            self.last = facts.ping.or(facts.singleplayer.then_some(0));
            if let Some(ping) = self.last {
                self.count += 1;
                self.sum += ping as f64;
                self.highest = self.highest.max(ping);
            }
        }
        let (now, average, highest) = match self.last {
            _ if facts.example => (42, 48, 87),
            Some(ping) => (
                ping,
                (self.sum / self.count.max(1) as f64) as i64,
                self.highest,
            ),
            None => (-1, -1, -1),
        };
        let mut text = set.text("format").to_owned();
        for (name, value) in [("#ping", now), ("#avg", average), ("#high", highest)] {
            text = text.replace(name, &value.to_string());
        }
        let colour = (set.on("coloured") && now >= 0)
            .then(|| quality_colour(quality(now as f32, 200.0, 30.0)));
        Content::Value(text, colour)
    }
}

pub static TPS: Kind = Kind::new(
    ("tps", "TPS", Group::Info, "refresh"),
    "How many ticks a second the server manages.",
    || {
        with(
            rows![
                "format": Opt::text("What it says").about("#tps now, #avg average, #low the lowest since you joined.") => "#tps",
                "coloured": Opt::switch("Colour by value").about("Green at the server's own tick rate, red at three quarters of it.").at("General", "Colours") => false,
            ],
            digits(2.0),
        )
    },
    || Box::new(Tps::default()),
)
.affix("TPS: ", "")
.tags(&["server lag", "ticks"]);

#[derive(Default)]
struct Tps {
    /// When the server's clock was heard, and what it said.
    clock: VecDeque<(f64, i64)>,
    pings: VecDeque<f64>,
    recent: VecDeque<f32>,
    count: u64,
    sum: f64,
    lowest: f32,
    now: f32,
    paused: f64,
}

/// Hypixel hides its real clock but sends a ping every tick.
fn pings_every_tick(server: Option<&str>) -> bool {
    let host = server.and_then(|s| s.split(':').next()).unwrap_or_default();
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    host == "hypixel.net" || host.ends_with(".hypixel.net")
}

impl Tps {
    fn forget(&mut self) {
        (self.count, self.sum, self.lowest) = (0, 0.0, 0.0);
        self.recent.clear();
    }

    fn time(&mut self, at: f64, ticks: i64, facts: &Facts) {
        if facts.frozen {
            self.clock.clear();
            return;
        }
        if let Some((last, before)) = self.clock.back() {
            let went = ticks - before;
            let most = (facts.tick_rate * 5.0).max(100.0);
            if went < 0 || went as f64 > (at - last) * f64::from(most) + 100.0 {
                // The time was set, not reached.
                self.clock.clear();
                self.forget();
            } else if self.paused >= *last {
                self.clock.clear();
            }
        }
        self.clock.push_back((at, ticks));
        while self.clock.len() > 3 && at - self.clock[0].0 > 3.0 {
            self.clock.pop_front();
        }
        let (first, from) = self.clock[0];
        if at - first >= 0.9 {
            self.record(((ticks - from) as f64 / (at - first)) as f32, facts);
        }
    }

    fn ping(&mut self, at: f64, facts: &Facts) {
        self.pings.push_back(at);
        while self.pings.len() > 2 && at - self.pings[0] > 1.0 {
            self.pings.pop_front();
        }
        let span = at - self.pings[0];
        if self.pings.len() >= 2 && span > 0.0 {
            self.record(((self.pings.len() - 1) as f64 / span) as f32, facts);
        }
    }

    fn record(&mut self, measured: f32, facts: &Facts) {
        self.recent.push_back(measured);
        if self.recent.len() > 5 {
            self.recent.pop_front();
        }
        let mut sorted: Vec<f32> = self.recent.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted.len() / 2;
        let median = if sorted.len().is_multiple_of(2) {
            f32::midpoint(sorted[middle - 1], sorted[middle])
        } else {
            sorted[middle]
        };
        let tps = median.clamp(0.0, facts.tick_rate.max(1.0));
        self.lowest = if self.count == 0 {
            tps
        } else {
            self.lowest.min(tps)
        };
        self.count += 1;
        self.sum += f64::from(tps);
        self.now = tps;
    }
}

impl Widget for Tps {
    fn hear(&mut self, _: Set, facts: &Facts) {
        if facts.paused {
            self.paused = facts.now;
        }
        let by_ping = pings_every_tick(facts.server.as_deref());
        for (at, what) in &facts.happened {
            match what {
                Happened::Joined => *self = Self::default(),
                Happened::Time(ticks) if !by_ping => self.time(*at, *ticks, facts),
                Happened::TickPing if by_ping => self.ping(*at, facts),
                _ => {}
            }
        }
    }
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let (now, average, low) = match self.count {
            _ if facts.example => (19.97, 19.85, 18.4),
            0 => (self.now, self.now, self.now),
            count => (self.now, (self.sum / count as f64) as f32, self.lowest),
        };
        let mut text = set.text("format").to_owned();
        for (name, value) in [("#tps", now), ("#avg", average), ("#low", low)] {
            text = text.replace(name, &written(set, value.into()));
        }
        let known = facts.example || self.count > 0;
        let rate = facts.tick_rate;
        let colour =
            (set.on("coloured") && known).then(|| quality_colour(quality(now, rate * 0.75, rate)));
        Content::Value(text, colour)
    }
}

pub static SPEED: Kind = Kind::new(
    ("speed", "Speed", Group::Info, "lightning-01"),
    "How fast you move.",
    || {
        with(
            rows![
                "unit": Opt::dropdown("Unit", &[("tick", "Blocks per tick"), ("second", "Metres per second"), ("kph", "Kilometres per hour"), ("mph", "Miles per hour")]) => "second",
                "x": Opt::switch("Count X") => true,
                "y": Opt::switch("Count Y") => true,
                "z": Opt::switch("Count Z") => true,
                "smooth": Opt::switch("Smooth").about("Settles on the speed rather than jumping to it.") => true,
                "smoothing": Opt::slider("How quickly it settles", 0.01, 1.0).step(0.01).needs("smooth") => 0.2,
            ],
            digits(2.0),
        )
    },
    || Box::new(Speed::default()),
)
.affix("Speed: ", "")
.tags(&["velocity", "bps", "blocks per second"]);

#[derive(Default)]
struct Speed {
    next: Every,
    /// Blocks per tick.
    value: f32,
}

impl Widget for Speed {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        if self.next.due(facts.now, 0.05) || facts.example {
            let sum: f32 = ["x", "y", "z"]
                .iter()
                .zip(facts.step)
                .filter(|(key, _)| set.on(key))
                .map(|(_, step)| step * step)
                .sum();
            let raw = sum.sqrt();
            self.value = if set.on("smooth") && !facts.example {
                self.value + (raw - self.value) * set.num("smoothing")
            } else {
                raw
            };
        }
        let (by, unit) = match set.text("unit") {
            "tick" => (1.0, "b/t"),
            "kph" => (72.0, "km/h"),
            "mph" => (44.74, "mph"),
            _ => (20.0, "m/s"),
        };
        Content::value(format!(
            "{} {unit}",
            written(set, f64::from(self.value * by))
        ))
    }
}

pub static SATURATION: Kind = Kind::new(
    ("saturation", "Saturation", Group::Info, "qol"),
    "The hidden food that is used up before the hunger bar.",
    || {
        with(
            rows![
                "range": Opt::range("Show between", 0.0, 20.0).step(1.0).at("General", "Shown") => [0.0, 20.0],
            ],
            digits(2.0),
        )
    },
    || {
        Box::new(Plain(|set, facts| {
            let (from, to) = set.span("range");
            if facts.saturation < from || facts.saturation > to {
                return Content::Nothing;
            }
            Content::value(written(set, facts.saturation.into()))
        }))
    },
)
.affix("Saturation: ", "")
.tags(&["food", "hunger"]);

pub static DAY: Kind = Kind::new(
    ("day", "Day", Group::Info, "sun"),
    "The day this world is on.",
    Vec::new,
    || {
        Box::new(Plain(|_, facts| {
            Content::value((facts.clock / 24_000).to_string())
        }))
    },
)
.affix("Day: ", "");

pub static ENTITIES: Kind = Kind::new(
    ("entities", "Entity Counter", Group::Info, "group"),
    "How many entities are drawn, and how many there are.",
    || rows!["total": Opt::switch("Show the total") => true],
    || {
        Box::new(Plain(|set, facts| {
            Content::value(if set.on("total") {
                format!("{}/{}", facts.entities_drawn, facts.entities)
            } else {
                facts.entities_drawn.to_string()
            })
        }))
    },
)
.affix("Entities: ", "")
.tags(&["mobs", "e counter"]);

pub static SECTIONS: Kind = Kind::new(
    ("sections", "C Counter", Group::Info, "grid"),
    "How many chunk sections are drawn.",
    Vec::new,
    || Box::new(Plain(|_, facts| Content::value(facts.sections.to_string()))),
)
.affix("C: ", "")
.tags(&["chunks"]);

pub static MEMORY: Kind = Kind::new(
    ("memory", "Memory", Group::Info, "cog"),
    "How much of your memory the game is using.",
    || rows![
        "show": Opt::radio("Shown as", &[("absolute", "Gigabytes"), ("percent", "Percent")]) => "absolute",
        "zeros": Opt::switch("Trailing zeros") => false,
        "every": Opt::number("Update every", 0.5, 5.0).step(0.5).unit(" s") => 0.5,
    ],
    || Box::new(Memory::default()),
)
.affix("Memory: ", "")
.tags(&["ram"]);

#[derive(Default)]
struct Memory {
    next: Every,
    held: (u64, u64),
}

impl Widget for Memory {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        if self.next.due(facts.now, set.num("every").into()) {
            self.held = facts.memory;
        }
        let (used, most) = (self.held.0 as f64, self.held.1.max(1) as f64);
        Content::value(if set.is("show", "percent") {
            format!("{}%", number(used / most * 100.0, 1, set.on("zeros")))
        } else {
            let gigabytes = used / (1u64 << 30) as f64;
            format!("{} GB", number(gigabytes, 1, set.on("zeros")))
        })
    }
}

pub static SERVER: Kind = Kind::new(
    ("server", "Server Address", Group::Info, "cloud"),
    "The address of the server you are on.",
    || {
        rows![
            "alone": Opt::switch("Show in singleplayer") => true,
            "none": Opt::text("Text without a server") => "127.0.0.1",
        ]
    },
    || {
        Box::new(Plain(|set, facts| match &facts.server {
            Some(server) => Content::value(server),
            None if facts.singleplayer && !set.on("alone") => Content::Nothing,
            None => Content::value(set.text("none")),
        }))
    },
)
.affix("IP: ", "")
.tags(&["ip"]);

pub static SHADERS: Kind = Kind::new(
    ("shaders", "Shaders", Group::Info, "paintbrush"),
    "The shader pack in use.",
    || {
        rows![
            "none": Opt::text("Text without shaders") => "None",
            "hide": Opt::switch("Hide without shaders") => false,
            "short": Opt::switch("Hide the file ending").about("Leaves .zip off the name.") => true,
        ]
    },
    || {
        Box::new(Plain(|set, facts| match &facts.shaders {
            None if set.on("hide") => Content::Nothing,
            None => Content::value(set.text("none")),
            Some(pack) => {
                let zip = pack.len().saturating_sub(4);
                let zipped = pack
                    .get(zip..)
                    .is_some_and(|end| end.eq_ignore_ascii_case(".zip"));
                let short = set.on("short") && zipped;
                Content::value(if short { &pack[..zip] } else { pack })
            }
        }))
    },
)
.affix("Shaders: ", "");

pub static TEXT: Kind = Kind::new(
    ("text", "Custom Text", Group::Info, "text"),
    "Whatever you want it to say.",
    || rows!["text": Opt::text("Text").multiline() => "Custom Text"],
    || {
        Box::new(Plain(|set, _| {
            let text = set.text("text");
            Content::value(if text.is_empty() { "Custom Text" } else { text })
        }))
    },
)
.tags(&["note", "label"]);

pub static ABOVE: Kind = Kind::new(
    ("above", "Block Above", Group::Player, "up"),
    "How much room there is over your head.",
    || rows![
        "reach": Opt::slider("Look this far up", 1.0, 30.0).step(1.0).unit(" blocks") => 10.0,
        "sound": Opt::switch("Play a sound").about("When a block comes close.") => false,
        "near": Opt::slider("How close", 1.0, 10.0).step(1.0).unit(" blocks").needs("sound") => 3.0,
    ],
    || Box::new(Above::default()),
)
.affix("Block Above: ", " remaining")
.tags(&["ceiling"]);

#[derive(Default)]
struct Above {
    last: Option<u32>,
    ring: bool,
}

impl Widget for Above {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let above = facts.above.filter(|n| (*n as usize) < set.count("reach"));
        let near = above.is_some_and(|n| n as usize <= set.count("near"));
        let closer = above.unwrap_or(u32::MAX) < self.last.unwrap_or(u32::MAX);
        self.ring = set.on("sound") && near && closer && !facts.example;
        self.last = above;
        Content::value(above.unwrap_or(0).to_string())
    }
    fn after(&mut self, host: &mut dyn crate::Host) {
        if std::mem::take(&mut self.ring) {
            host.sound("minecraft:entity.experience_orb.pickup", 0.25, 1.0);
        }
    }
}

pub static LORE: Kind = Kind::new(
    ("lore", "Item Lore", Group::Items, "list"),
    "What the item in your hand has written on it.",
    || rows![
        "name": Opt::switch("Show the item's name").about("When it was given one.") => true,
        "trim": Opt::checkbox("Leave out empty lines") => true,
        "most": Opt::number("Most lines", 0.0, 50.0).step(1.0).about("0 shows them all.") => 0.0,
    ],
    || Box::new(Plain(lore)),
)
.tags(&["tooltip", "description"]);

fn lore(set: Set, facts: &Facts) -> Content {
    if facts.example {
        return Content::Lines(vec![
            vec![inked("Item Lore HUD", 0xFF55_FFFF)],
            vec![inked("Hold an item with lore", 0xFFAA_AAAA)],
        ]);
    }
    let Some(held) = &facts.held else {
        return Content::Nothing;
    };
    let mut lines: Vec<Line> = Vec::new();
    if set.on("name") && held.named {
        lines.push(from_game(&held.name));
    }
    let most = match set.count("most") {
        0 => usize::MAX,
        most => most,
    };
    let own = held.lore.iter().map(from_game);
    lines.extend(
        own.filter(|line| !set.on("trim") || !plain(line).trim().is_empty())
            .take(most),
    );
    if lines.is_empty() {
        Content::Nothing
    } else {
        Content::Lines(lines)
    }
}

pub static BIOME: Kind = Kind::new(
    ("biome", "Biome", Group::Info, "layers"),
    "The biome you are in.",
    || {
        rows![
            "coloured": Opt::switch("Colour by biome").at("General", "Colours") => false,
        ]
    },
    || {
        Box::new(Plain(|set, facts| match &facts.biome {
            None => Content::value("Unknown"),
            Some((id, name, grass)) => {
                let known = id.strip_prefix("minecraft:").and_then(biome_colour);
                let colour = 0xFF00_0000 | known.unwrap_or(*grass);
                Content::Value(name.clone(), set.on("coloured").then_some(colour))
            }
        }))
    },
)
.affix("Biome: ", "");

fn biome_colour(id: &str) -> Option<u32> {
    BIOMES.iter().find(|b| b.0 == id).map(|b| b.1)
}

const BIOMES: &[(&str, u32)] = &[
    ("plains", 0x8DC85A),
    ("sunflower_plains", 0xF2D04B),
    ("snowy_plains", 0xE4F1FA),
    ("ice_spikes", 0xA9DCF5),
    ("desert", 0xEDD98F),
    ("swamp", 0x8FA65A),
    ("mangrove_swamp", 0x7FA55C),
    ("forest", 0x5FBF4A),
    ("flower_forest", 0xE58FC9),
    ("birch_forest", 0xB8D98A),
    ("old_growth_birch_forest", 0xA6CF7A),
    ("dark_forest", 0x5E9E46),
    ("pale_garden", 0xC9CFC4),
    ("dappled_forest", 0x9CCB62),
    ("taiga", 0x6FA88A),
    ("snowy_taiga", 0xC8E4EC),
    ("old_growth_pine_taiga", 0x8FA368),
    ("old_growth_spruce_taiga", 0x7E9F6B),
    ("savanna", 0xC9C26A),
    ("savanna_plateau", 0xC2B66A),
    ("windswept_savanna", 0xD3B56E),
    ("windswept_hills", 0xA3B5A6),
    ("windswept_gravelly_hills", 0xB0AFA8),
    ("windswept_forest", 0x7FAE7B),
    ("jungle", 0x4FD14A),
    ("sparse_jungle", 0x7CCB5A),
    ("bamboo_jungle", 0x8EDB5C),
    ("badlands", 0xE07B39),
    ("eroded_badlands", 0xEC8A4B),
    ("wooded_badlands", 0xC98A52),
    ("meadow", 0xA8DB7E),
    ("cherry_grove", 0xF7A8C8),
    ("grove", 0xC4E2D8),
    ("snowy_slopes", 0xDDEBF5),
    ("frozen_peaks", 0xB5D9F0),
    ("jagged_peaks", 0xD4E4F2),
    ("stony_peaks", 0xB8B4AE),
    ("river", 0x5AA9E6),
    ("frozen_river", 0xA6D3F0),
    ("beach", 0xF0DFA0),
    ("snowy_beach", 0xE6EEF0),
    ("stony_shore", 0xA9A9A9),
    ("warm_ocean", 0x43D5EE),
    ("lukewarm_ocean", 0x45B4E8),
    ("deep_lukewarm_ocean", 0x3C9EDB),
    ("ocean", 0x3F8EE8),
    ("deep_ocean", 0x4A7BDB),
    ("cold_ocean", 0x5C8FD9),
    ("deep_cold_ocean", 0x5A7FCC),
    ("frozen_ocean", 0x9CC8EE),
    ("deep_frozen_ocean", 0x8BB5E3),
    ("mushroom_fields", 0xD368D6),
    ("dripstone_caves", 0xC09A78),
    ("lush_caves", 0x7FD66B),
    ("deep_dark", 0x4FB8C4),
    ("sulfur_caves", 0xE8E05A),
    ("nether_wastes", 0xE0574A),
    ("crimson_forest", 0xE04A5E),
    ("warped_forest", 0x3FCFB4),
    ("soul_sand_valley", 0x7FC9D6),
    ("basalt_deltas", 0x9A96A0),
    ("the_end", 0xC9A6F2),
    ("end_highlands", 0xD3B0F5),
    ("end_midlands", 0xBFA0EB),
    ("small_end_islands", 0xB596E6),
    ("end_barrens", 0xAD8FD9),
    ("the_void", 0x9E86C9),
];
