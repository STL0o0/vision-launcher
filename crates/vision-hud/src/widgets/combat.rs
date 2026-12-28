//! Widgets about fighting: clicks, reach, combos, totems and blocks placed.
use super::info::{digits, with, written};
use crate::{
    Facts, Happened,
    kind::{Content, Group, Kind, Pen, Set, Widget},
    rows,
};
use std::collections::VecDeque;
use vision_config::Opt;

/// Drops what is older than `seconds`.
fn recent(times: &mut VecDeque<f64>, now: f64, seconds: f64) -> usize {
    while times.front().is_some_and(|at| now - at > seconds) {
        times.pop_front();
    }
    times.len()
}

pub static CPS: Kind = Kind::new(
    ("cps", "CPS", Group::Combat, "combat"),
    "How often you click each second.",
    || rows![
        "button": Opt::radio("Button", &[("left", "Left"), ("right", "Right"), ("both", "Both")]) => "both",
        "between": Opt::text("Text between the two").only_if("button", &["both"]) => " | ",
        "hide": Opt::slider("Hide after", 0.0, 30.0).step(1.0).unit(" s").about("Without a click for this long. 0 always shows it.").at("General", "Shown") => 0.0,
    ],
    || Box::new(Cps::default()),
)
.affix("CPS: ", "")
.tags(&["clicks", "clicks per second", "click counter"]);

#[derive(Default)]
struct Cps {
    left: VecDeque<f64>,
    right: VecDeque<f64>,
    last: Option<f64>,
}

impl Widget for Cps {
    fn hear(&mut self, set: Set, facts: &Facts) {
        for (at, what) in &facts.happened {
            let Happened::Click(right) = what else {
                continue;
            };
            let counts = set.is("button", "both") || set.is("button", "right") == *right;
            if counts {
                if *right {
                    self.right.push_back(*at);
                } else {
                    self.left.push_back(*at);
                }
                self.last = Some(*at);
            }
        }
    }
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let hide = f64::from(set.num("hide"));
        // Counted from when the widget was first there.
        let last = *self.last.get_or_insert(facts.now);
        if hide > 0.0 && facts.now - last > hide {
            return Content::Nothing;
        }
        let (left, right) = if facts.example {
            (9, 4)
        } else {
            (
                recent(&mut self.left, facts.now, 1.0),
                recent(&mut self.right, facts.now, 1.0),
            )
        };
        Content::value(match set.text("button") {
            "left" => left.to_string(),
            "right" => right.to_string(),
            _ => format!("{left}{}{right}", set.text("between")),
        })
    }
}

pub static REACH: Kind = Kind::new(
    ("reach", "Reach", Group::Combat, "maximise"),
    "How far away your last hit was.",
    || {
        with(
            rows![
                "none": Opt::text("Text without a hit") => "0",
                "keep": Opt::slider("Keep for", 1.0, 10.0).step(0.5).unit(" s") => 3.0,
                "hide": Opt::slider("Hide after", 0.0, 30.0).step(1.0).unit(" s").about("Without a hit for this long. 0 always shows it.").at("General", "Shown") => 0.0,
            ],
            digits(2.0),
        )
    },
    || Box::new(Reach::default()),
)
.affix("Reach: ", " blocks")
.tags(&["distance", "pvp"]);

#[derive(Default)]
struct Reach {
    last: Option<(f64, f32)>,
}

impl Widget for Reach {
    fn hear(&mut self, _: Set, facts: &Facts) {
        for (at, what) in &facts.happened {
            if let Happened::Swung { reach, .. } = what
                && *reach > 0.0
            {
                self.last = Some((*at, *reach));
            }
        }
    }
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let last = if facts.example {
            Some((facts.now, 2.87))
        } else {
            self.last
        };
        let ago = last.map(|(at, _)| facts.now - at);
        let hide = f64::from(set.num("hide"));
        if hide > 0.0 && ago.is_none_or(|ago| ago > hide) {
            return Content::Nothing;
        }
        Content::value(match last {
            Some((_, reach)) if ago <= Some(set.num("keep").into()) => written(set, reach.into()),
            _ => set.text("none").to_owned(),
        })
    }
}

pub static COMBO: Kind = Kind::new(
    ("combo", "Combo", Group::Combat, "combat"),
    "How many hits in a row you landed.",
    || rows![
        "keep": Opt::slider("Forget after", 1.0, 10.0).step(1.0).unit(" s") => 2.0,
        "none": Opt::text("Text without a combo") => "0",
        "least": Opt::number("Show from", 0.0, 100.0).step(1.0).unit(" hits").about("0 always shows it.").at("General", "Shown") => 0.0,
    ],
    || Box::new(Streak { pops: false, ..Streak::default() }),
)
.affix("Combo: ", " hits")
.tags(&["pvp", "hits"]);

pub static POPS: Kind = Kind::new(
    ("pop_combo", "Pop Combo", Group::Combat, "star"),
    "How many totems you made your target use.",
    || rows![
        "keep": Opt::slider("Forget after", 1.0, 30.0).step(1.0).unit(" s").about("Without hitting or popping your target.") => 10.0,
        "none": Opt::text("Text without a pop") => "0",
        "least": Opt::number("Show from", 0.0, 100.0).step(1.0).unit(" pops").about("0 always shows it.").at("General", "Shown") => 0.0,
    ],
    || Box::new(Streak { pops: true, ..Streak::default() }),
)
.affix("Pop Combo: ", " pops")
.tags(&["totem", "crystal"]);

/// Hits on one target without being hit, or the totems it used.
#[derive(Default)]
struct Streak {
    pops: bool,
    target: Option<i64>,
    count: u32,
    last: f64,
}

impl Streak {
    fn forget(&mut self) {
        (self.target, self.count) = (None, 0);
    }
}

impl Widget for Streak {
    fn hear(&mut self, _: Set, facts: &Facts) {
        for (at, what) in &facts.happened {
            match what {
                Happened::Hit { target, player } if !self.pops || *player => {
                    if self.target != Some(*target) {
                        (self.target, self.count) = (Some(*target), 0);
                    }
                    self.count += u32::from(!self.pops);
                    self.last = *at;
                }
                Happened::Popped { who, me: false } if self.pops && self.target == Some(*who) => {
                    self.count += 1;
                    self.last = *at;
                }
                Happened::Hurt if !self.pops => self.forget(),
                Happened::Popped { me: true, .. } if self.pops => self.forget(),
                Happened::Left | Happened::Joined => self.forget(),
                _ => {}
            }
        }
    }
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        if facts.now - self.last >= f64::from(set.num("keep")) {
            self.forget();
        }
        let count = match self.pops {
            _ if !facts.example => self.count,
            true => 3,
            false => 4,
        };
        if count < set.count("least") as u32 {
            return Content::Nothing;
        }
        Content::value(if count == 0 {
            set.text("none").to_owned()
        } else {
            count.to_string()
        })
    }
}

pub static PLACED: Kind = Kind::new(
    ("placed", "Block Place Count", Group::Combat, "layers"),
    "How many blocks you put down in the last second.",
    || {
        rows![
            "span": Opt::slider("Count the last", 500.0, 3000.0).step(100.0).unit(" ms") => 1000.0,
        ]
    },
    || Box::new(Placed::default()),
)
.affix("Blocks: ", "/s")
.tags(&["bridging", "building"]);

#[derive(Default)]
struct Placed(VecDeque<f64>);

impl Widget for Placed {
    fn hear(&mut self, _: Set, facts: &Facts) {
        let placed = facts.happened.iter().filter(|h| h.1 == Happened::Placed);
        self.0.extend(placed.map(|h| h.0));
    }
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let count = recent(&mut self.0, facts.now, f64::from(set.num("span")) / 1000.0);
        Content::value(if facts.example { 7 } else { count }.to_string())
    }
}
