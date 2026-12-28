//! What the player wears, holds and carries.
use crate::{
    Facts, Paper, Stack,
    canvas::Align,
    kind::{Content, Group, Kind, Pen, Set, Widget},
    look::Look,
    rows,
    text::{Run, inked, run},
};
use horizon_client_render::text::Text;
use std::collections::BTreeMap;
use vision_config::{Keybind, Opt, choice, colour::mix, option};

/// An item's side, and the space between it and its text.
const ITEM: f32 = 16.0;
const GAP: f32 = 2.0;

choice! {
    /// Where the text is from its item.
    enum Beside { Left "left" "Left", Right "right" "Right", Above "above" "Above", Below "below" "Below" }
}
impl Beside {
    fn of(set: Set) -> Self {
        let id = set.text("beside");
        Self::ALL
            .iter()
            .copied()
            .find(|b| b.id() == id)
            .unwrap_or(Self::Right)
    }
    fn level(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

/// An item, if it is shown, and what is written beside it.
struct Cell {
    stack: Option<Stack>,
    text: Vec<Run>,
}

impl Cell {
    fn width(&self, pen: &Pen) -> f32 {
        self.text.iter().map(|run| pen.width(&run.text)).sum()
    }
    fn size(&self, beside: Beside, pen: &Pen) -> (f32, f32) {
        let item = if self.stack.is_some() { ITEM } else { 0.0 };
        let wide = self.width(pen);
        if wide <= 0.0 {
            return (item, item);
        }
        let gap = if item > 0.0 { GAP } else { 0.0 };
        if beside.level() {
            (item + gap + wide, item.max(pen.line()))
        } else {
            (item.max(wide), item + gap + pen.line())
        }
    }

    /// Draws it in `[x, y, w, h]`, to the `side` (0 to 1) of it.
    fn draw(
        &self,
        paper: &mut Paper,
        beside: Beside,
        [x, y, w, h]: [f32; 4],
        side: f32,
        marks: bool,
    ) {
        let look = paper.look;
        let wide: f32 = self
            .text
            .iter()
            .map(|run| paper.canvas.width(&look.cased(&run.text), look.cut()))
            .sum();
        let item = if self.stack.is_some() { ITEM } else { 0.0 };
        let gap = if item > 0.0 && wide > 0.0 { GAP } else { 0.0 };
        let (at, words) = if beside.level() {
            let x = x + (w - item - gap - wide) * side;
            let (item_x, text_x) = match beside {
                Beside::Left => (x + wide + gap, x),
                _ => (x, x + item + gap),
            };
            // The middle of the capitals on the middle of the item.
            let text_y = y + h / 2.0 - look.middle();
            ((item_x, y + (h - item) / 2.0), (text_x, text_y))
        } else {
            let (item_x, text_x) = (x + (w - item) / 2.0, x + (w - wide) / 2.0);
            match beside {
                Beside::Above => ((item_x, y + look.line() + gap), (text_x, y)),
                _ => ((item_x, y), (text_x, y + item + gap)),
            }
        };
        if let Some(stack) = &self.stack {
            paper.item(stack, at, ITEM, marks);
        }
        paper.runs(&self.text, words);
    }
}

/// Which side the cells keep to when they are not all as wide: the item's.
fn keeps(beside: Beside, look: &Look) -> f32 {
    match beside {
        Beside::Left => 1.0,
        Beside::Right => 0.0,
        _ => look.side,
    }
}

/// Cells in a line or a column with `gap` between them, each as wide and as high as it has to be.
fn spread(cells: &[Cell], beside: Beside, across: bool, gap: f32, pen: &Pen) -> (f32, f32) {
    let sizes = cells.iter().map(|cell| cell.size(beside, pen));
    let gaps = gap * cells.len().saturating_sub(1) as f32;
    let (w, h) = sizes.fold((0.0f32, 0.0f32), |(w, h), (cw, ch)| {
        if across {
            (w + cw, h.max(ch))
        } else {
            (w.max(cw), h + ch)
        }
    });
    if across { (w + gaps, h) } else { (w, h + gaps) }
}

fn lay_out(
    cells: &[Cell],
    beside: Beside,
    across: bool,
    gap: f32,
    marks: bool,
    paper: &mut Paper,
    size: (f32, f32),
) {
    let side = keeps(beside, paper.look);
    let look = paper.look;
    let (mut x, mut y) = (0.0, 0.0);
    for cell in cells {
        let (w, h) = {
            let pen = Pen {
                ruler: paper.canvas.ruler(),
                look,
            };
            cell.size(beside, &pen)
        };
        if across {
            // Items keep to one line whether or not each has text.
            cell.draw(paper, beside, [x, y, w, size.1], side, marks);
            x += w + gap;
        } else {
            cell.draw(paper, beside, [x, y, size.0, h], side, marks);
            y += h + gap;
        }
    }
}

/// `at` most of `durability` left, as the player reads it.
fn percent(stack: &Stack) -> u32 {
    let left = stack.durability.saturating_sub(stack.damage);
    (left as f32 * 100.0 / stack.durability.max(1) as f32).ceil() as u32
}

/// How many of `like` the player carries: every hand, slot and armour.
fn carried(facts: &Facts) -> impl Iterator<Item = &Stack> {
    let own = facts.inventory.iter().chain(&facts.armour);
    own.chain([&facts.offhand]).flatten()
}

fn total(facts: &Facts, id: &str) -> u32 {
    let same = carried(facts).filter(|s| s.id == id);
    same.map(|s| s.count).sum()
}

fn arrows(facts: &Facts) -> u32 {
    let ids = [
        "minecraft:arrow",
        "minecraft:spectral_arrow",
        "minecraft:tipped_arrow",
    ];
    let all = carried(facts).filter(|s| ids.contains(&s.id.as_str()));
    all.map(|s| s.count).sum()
}

pub static ARMOUR: Kind = Kind::new(
    ("armour", "Armour", Group::Items, "combat"),
    "What you wear and hold, and how worn it is.",
    || {
        let parts = option::Kind::Order {
            choices: &[
                ("helmet", "Helmet"),
                ("chestplate", "Chestplate"),
                ("leggings", "Leggings"),
                ("boots", "Boots"),
                ("main", "Main hand"),
                ("off", "Off hand"),
            ],
            checks: true,
        };
        rows![
            "style": Opt::radio("Style", &[("own", "Custom"), ("hotbar", "Hotbar")]).about("Hotbar puts the items in slots like the game's.") => "own",
            "parts": Opt::new("Shown", parts).about("Which to show, in what order.") => &["helmet", "chestplate", "leggings", "boots", "main"][..],
            "way": Opt::radio("Direction", &[("down", "Vertical"), ("across", "Horizontal")]) => "down",
            "gap": Opt::slider("Space between items", 0.0, 20.0).step(1.0).unit(" px").only_if("style", &["own"]) => 5.0,
            "marks": Opt::switch("Wear and count on the item").about("The bar and the number the game draws on an item.") => true,
            "info": Opt::dropdown("Text", &[("none", "None"), ("durability", "Uses left"), ("percent", "Uses left in percent"), ("name", "Name"), ("count", "Count")]).only_if("style", &["own"]) => "none",
            "beside": Opt::dropdown("Text is on the", Beside::CHOICES).only_if("style", &["own"]) => "right",
            "total": Opt::switch("Count all you carry").about("The held item's count is of every stack you have.") => false,
            "arrows": Opt::switch("Arrows for bows").about("A bow or crossbow shows how many arrows you have.") => false,
            "worn": Opt::switch("Colour by wear").about("The text goes from its own colour to the one below.").at("General", "Colours") => true,
            "broken": Opt::colour("Almost broken").at("General", "Colours").needs("worn") => 0xFFFF_5555,
        ]
    },
    || Box::new(Armour::default()),
)
.tags(&["armor", "durability", "hand", "equipment"]);

#[derive(Default)]
struct Armour {
    cells: Vec<Cell>,
}

impl Armour {
    fn cells(set: Set, facts: &Facts, look: &Look) -> Vec<Cell> {
        let one = |part: &str| {
            let own = match part {
                "boots" => &facts.armour[0],
                "leggings" => &facts.armour[1],
                "chestplate" => &facts.armour[2],
                "helmet" => &facts.armour[3],
                "main" => &facts.held,
                _ => &facts.offhand,
            };
            let mut stack = own.clone()?;
            let hand = matches!(part, "main" | "off");
            let bow = matches!(stack.id.as_str(), "minecraft:bow" | "minecraft:crossbow");
            let count = if hand && bow && set.on("arrows") {
                Some(arrows(facts))
            } else {
                (hand && set.on("total")).then(|| total(facts, &stack.id).max(stack.count))
            };
            let wears = stack.durability > 0;
            let mut ink = look.ink;
            if wears && set.on("worn") {
                ink = mix(set.ink("broken"), ink, percent(&stack) as f32 / 100.0);
            }
            let left = stack.durability.saturating_sub(stack.damage);
            let text = match (set.text("info"), count) {
                ("name", _) => crate::text::from_game(&stack.name)
                    .into_iter()
                    .map(|run| Run {
                        colour: run.colour.or(Some(ink)),
                        ..run
                    })
                    .collect(),
                ("durability", _) if wears && count.is_none() => vec![inked(left.to_string(), ink)],
                ("percent", _) if wears && count.is_none() => {
                    vec![inked(format!("{}%", percent(&stack)), ink)]
                }
                ("none", _) => Vec::new(),
                (_, Some(count)) => vec![run(count.to_string())],
                ("count", None) => vec![run(stack.count.to_string())],
                _ => Vec::new(),
            };
            // On the item itself, when nothing is written beside it.
            if let Some(count) = count.filter(|_| text.is_empty()) {
                stack.shown = Some(count);
            }
            Some(Cell {
                stack: Some(stack),
                text,
            })
        };
        set.list("parts").into_iter().filter_map(one).collect()
    }
}

/// The game's hotbar slots: this wide with their borders, and the item this far in.
const SLOT: f32 = 20.0;
const INTO: f32 = 3.0;

impl Widget for Armour {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        self.cells = Self::cells(set, facts, pen.look);
        if self.cells.is_empty() {
            return Content::Nothing;
        }
        let across = set.is("way", "across");
        if set.is("style", "hotbar") {
            for cell in &mut self.cells {
                cell.text.clear();
            }
            let long = self.cells.len() as f32 * SLOT + 2.0;
            let (w, h) = if across {
                (long, SLOT + 2.0)
            } else {
                (SLOT + 2.0, long)
            };
            return Content::Own(w, h);
        }
        let (w, h) = spread(&self.cells, Beside::of(set), across, set.num("gap"), pen);
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, size: (f32, f32)) {
        let (across, marks) = (set.is("way", "across"), set.on("marks"));
        if set.is("style", "hotbar") {
            let long = self.cells.len() as f32 * SLOT + 2.0;
            let (w, h) = if across {
                (long, SLOT + 2.0)
            } else {
                (SLOT + 2.0, long)
            };
            paper.canvas.strip([0.0, 0.0, w, h]);
            for (i, cell) in self.cells.iter().enumerate() {
                let along = i as f32 * SLOT + INTO;
                let at = if across { (along, INTO) } else { (INTO, along) };
                if let Some(stack) = &cell.stack {
                    paper.item(stack, at, ITEM, marks);
                }
            }
            return;
        }
        lay_out(
            &self.cells,
            Beside::of(set),
            across,
            set.num("gap"),
            marks,
            paper,
            size,
        );
    }
}

pub static COUNTER: Kind = Kind::new(
    ("item_counter", "Item Counter", Group::Items, "layers"),
    "How many of an item you carry.",
    || rows![
        "held": Opt::switch("Count the held item").about("Instead of the ones below.") => false,
        "items": Opt::new("Items", option::Kind::ItemList).about("Counted together; the first one is the picture.").only_without("held") => &["minecraft:diamond"][..],
        "potion": Opt::text("Only this potion").about("For potions and tipped arrows: strong_healing, say. Empty counts them all.").placeholder("strong_healing").only_without("held") => "",
        "icon": Opt::switch("Icon") => true,
        "name": Opt::switch("Name") => false,
        "beside": Opt::dropdown("Text is on the", Beside::CHOICES) => "right",
        "stacks": Opt::dropdown("Count as", &[("total", "A number"), ("stacks", "Stacks and the rest")]) => "total",
        "wear": Opt::dropdown("For what wears out", &[("off", "The count"), ("number", "Uses left"), ("percent", "Uses left in percent")]) => "off",
        "inside": Opt::switch("Look into shulker boxes").about("And bundles.").at("General", "Where") => false,
        "ender": Opt::switch("Count the ender chest").about("As it was when you last opened it.").at("General", "Where") => false,
        "hide": Opt::switch("Hide when there are none").at("General", "Where") => false,
    ],
    || Box::new(Counter::default()),
)
.tags(&["amount", "stack", "diamond"]);

#[derive(Default)]
struct Counter {
    cell: Option<Cell>,
}

/// 137 as `2x64 + 9`.
fn in_stacks(count: u32, most: u32) -> String {
    let (stacks, rest) = (count / most.max(1), count % most.max(1));
    match (stacks, rest) {
        (0, _) => count.to_string(),
        (_, 0) => format!("{stacks}x{most}"),
        _ => format!("{stacks}x{most} + {rest}"),
    }
}

fn whole_id(id: &str) -> String {
    let id = id.trim().to_ascii_lowercase();
    if id.contains(':') {
        id
    } else {
        format!("minecraft:{id}")
    }
}

/// `minecraft:golden_apple` as `Golden Apple`, for what the player doesn't have.
fn spoken(id: &str) -> String {
    let path = id.split_once(':').map_or(id, |(_, path)| path);
    let word = |word: &str| {
        let mut letters = word.chars();
        let first = letters.next().map(|c| c.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    };
    path.split('_').map(word).collect::<Vec<_>>().join(" ")
}

impl Counter {
    fn cell(set: Set, facts: &Facts) -> Option<Cell> {
        let held = facts.held.as_ref().filter(|_| set.on("held"));
        let ids: Vec<String> = match held {
            Some(held) => vec![held.id.clone()],
            None if set.on("held") => return None,
            None => set.list("items").into_iter().map(whole_id).collect(),
        };
        let first = ids.first()?.clone();
        let potion = match held {
            Some(held) => held.potion.clone(),
            None => Some(set.text("potion"))
                .filter(|p| !p.trim().is_empty())
                .map(whole_id),
        };
        let mut found: Vec<&Stack> = Vec::new();
        let ender = facts
            .ender_chest
            .iter()
            .flatten()
            .filter(|_| set.on("ender"));
        for stack in carried(facts).chain(ender) {
            found.push(stack);
            if set.on("inside") {
                found.extend(&stack.inside);
            }
        }
        found.retain(|s| ids.contains(&s.id) && (potion.is_none() || s.potion == potion));
        let count = if facts.example {
            137
        } else {
            found.iter().map(|s| s.count).sum()
        };
        if count == 0 && set.on("hide") {
            return None;
        }
        let shown = held.or(found.iter().find(|s| s.id == first).copied());
        let stack = shown.cloned().unwrap_or_else(|| Stack {
            key: usize::MAX,
            name: Text::literal(spoken(&first)),
            count: 1,
            most: 64,
            potion: potion.clone(),
            id: first,
            ..Stack::default()
        });
        let mut text = Vec::new();
        if set.on("name") {
            text.push(run(stack.name.plain() + " "));
        }
        let wears = !facts.example && stack.durability > 0 && !set.is("wear", "off");
        text.push(run(if wears {
            let whole: u32 = found.iter().map(|s| s.durability).sum();
            let left: u32 = found
                .iter()
                .map(|s| s.durability.saturating_sub(s.damage))
                .sum();
            if set.is("wear", "percent") {
                format!("{}%", (left as f32 * 100.0 / whole.max(1) as f32).ceil())
            } else {
                left.to_string()
            }
        } else if set.is("stacks", "stacks") {
            in_stacks(count, stack.most)
        } else {
            count.to_string()
        }));
        Some(Cell {
            stack: set.on("icon").then_some(stack),
            text,
        })
    }
}

impl Widget for Counter {
    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        self.cell = Self::cell(set, facts);
        let Some(cell) = &self.cell else {
            return Content::Nothing;
        };
        let (w, h) = cell.size(Beside::of(set), pen);
        Content::Own(w, h)
    }
    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        if let Some(cell) = &self.cell {
            let side = paper.look.side;
            cell.draw(paper, Beside::of(set), [0.0, 0.0, w, h], side, false);
        }
    }
}

pub static INVENTORY: Kind = Kind::new(
    ("inventory", "Inventory", Group::Items, "grid"),
    "What you carry, or what is in your ender chest or the shulker box you hold.",
    || rows![
        "show": Opt::dropdown("Shows", &[("own", "Inventory"), ("ender", "Ender chest"), ("shulker", "Held shulker box")]) => "own",
        "style": Opt::radio("Style", &[("own", "Custom"), ("game", "Container")]).about("Container has the game's own panel.") => "own",
        "title": Opt::switch("Title") => false,
        "slots": Opt::switch("Slots").only_if("style", &["own"]) => true,
        "slot": Opt::colour("Slot colour").only_if("style", &["own"]).needs("slots") => 0x6000_0000,
        "slot_radius": Opt::slider("Slot radius", 0.0, 8.0).step(1.0).unit(" px").only_if("style", &["own"]).needs("slots") => 2.0,
        "pin": Opt::keys("Keep this box").about("Goes on showing the shulker box you hold until you press it again.").only_if("show", &["shulker"]) => Keybind::key("key.keyboard.v"),
    ],
    || Box::new(Inventory::default()),
)
.tags(&["ender chest", "shulker", "chest"]);

#[derive(Default)]
struct Inventory {
    pinned: Option<Stack>,
    pressed: bool,
    slots: Vec<Option<Stack>>,
    title: String,
}

/// The game's containers: a slot and the edge round them.
const CELL: f32 = 18.0;
const EDGE: f32 = 8.0;
const PANEL: f32 = 176.0;

fn is_box(stack: &Stack) -> bool {
    stack.id.ends_with("shulker_box")
}

fn inside(stack: &Stack) -> Vec<Option<Stack>> {
    stack
        .inside
        .iter()
        .map(|s| (s.count > 0).then(|| s.clone()))
        .collect()
}

impl Widget for Inventory {
    fn hear(&mut self, set: Set, facts: &Facts) {
        let down = |key: &str| facts.down.iter().any(|k| k == key);
        let pressed = !facts.screen && set.keys("pin").is_down(facts.modifiers, down);
        if pressed && !self.pressed && set.is("show", "shulker") {
            let held = facts.held.as_ref().filter(|s| is_box(s));
            self.pinned = match self.pinned.take() {
                Some(_) => None,
                // Its things are drawn by their ids: their places change with every frame.
                None => held.cloned().map(|mut own| {
                    own.inside.iter_mut().for_each(|s| s.key = usize::MAX);
                    own
                }),
            };
        }
        self.pressed = pressed;
        if !facts.in_world {
            self.pinned = None;
        }
    }

    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let (slots, title) = match set.text("show") {
            "ender" if !facts.ender_chest.is_empty() => {
                (facts.ender_chest.clone(), "Ender Chest".to_owned())
            }
            "ender" if facts.example => (facts.inventory[9..].to_vec(), "Ender Chest".to_owned()),
            "ender" => return Content::Nothing,
            "shulker" => {
                let held = [&facts.held, &facts.offhand];
                let held = held.into_iter().flatten().find(|s| is_box(s));
                match self.pinned.as_ref().or(held) {
                    Some(own) => (inside(own), own.name.plain()),
                    None if facts.example => {
                        (facts.inventory[9..].to_vec(), "Shulker Box".to_owned())
                    }
                    None => return Content::Nothing,
                }
            }
            _ => {
                let own = facts.inventory.get(9..).unwrap_or_default();
                (own.to_vec(), "Inventory".to_owned())
            }
        };
        (self.slots, self.title) = (slots, title);
        self.slots.resize(27, None);
        let titled = set.on("title");
        if set.is("style", "game") {
            return Content::Own(PANEL, if titled { 17.0 } else { 7.0 } + CELL * 3.0 + 7.0);
        }
        let top = if titled { pen.line() + GAP } else { 0.0 };
        Content::Own(CELL * 9.0, top + CELL * 3.0)
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, (w, h): (f32, f32)) {
        let (game, titled) = (set.is("style", "game"), set.on("title"));
        let line = paper.look.line();
        let ink = paper.look.ink;
        let (x0, y0) = if game {
            let top = if titled { 17.0 } else { 7.0 };
            // Of the game's double chest: its top, its first three rows and its bottom.
            let panel = "gui/container/generic_54";
            let part = |v: f32, high: f32| [0.0, v / 256.0, PANEL / 256.0, high / 256.0];
            let high = CELL * 3.0;
            let canvas = &mut paper.canvas;
            let pieces = [(0.0, top), (17.0, high), (215.0, 7.0)];
            let mut y = 0.0;
            for (from, tall) in pieces {
                canvas.picture(panel, part(from, tall), [0.0, y, PANEL, tall], !0);
                y += tall;
            }
            (EDGE, top + 1.0)
        } else {
            // In a box of another size the slots are in its middle.
            let own = CELL * 3.0 + if titled { line + GAP } else { 0.0 };
            let (x, y) = (
                ((w - CELL * 9.0) / 2.0).max(0.0),
                ((h - own) / 2.0).max(0.0),
            );
            (x + 1.0, y + own - CELL * 3.0 + 1.0)
        };
        if titled {
            let at = if game {
                (EDGE, 6.0)
            } else {
                (x0, y0 - 1.0 - GAP - line)
            };
            paper.text(&self.title, at, Align::Left, ink);
        }
        for (i, stack) in self.slots.iter().enumerate() {
            let x = x0 + (i % 9) as f32 * CELL;
            let y = y0 + (i / 9) as f32 * CELL;
            if !game && set.on("slots") {
                let rect = [x - 0.5, y - 0.5, 17.0, 17.0];
                paper
                    .canvas
                    .rect(rect, set.num("slot_radius"), set.ink("slot"));
            }
            if let Some(stack) = stack {
                paper.item(stack, (x, y), ITEM, true);
            }
        }
    }
}

pub static TRACKER: Kind = Kind::new(
    ("item_tracker", "Item Tracker", Group::Items, "sort"),
    "The items you just picked up, used or dropped.",
    || rows![
        "stay": Opt::slider("Stays for", 1.0, 30.0).step(1.0).unit(" s") => 5.0,
        "most": Opt::slider("At most", 1.0, 10.0).step(1.0).unit(" lines") => 5.0,
        "icon": Opt::switch("Icon") => true,
        "name": Opt::switch("Name") => true,
        "newest": Opt::switch("Newest on top") => true,
        "combine": Opt::switch("One line for each item").about("Adds up what comes and goes of the same item.") => true,
        "boxes": Opt::switch("Also in chests").about("Counts what you move into and out of chests and the like.") => false,
        "gap": Opt::slider("Space between lines", 0.0, 10.0).step(1.0).unit(" px") => 1.0,
        "beside": Opt::dropdown("Text is on the", &[("left", "Left"), ("right", "Right")]) => "right",
        "gained": Opt::colour("Gained").at("General", "Colours") => 0xFF55_FF55,
        "lost": Opt::colour("Lost").at("General", "Colours") => 0xFFFF_5555,
    ],
    || Box::new(Tracker::default()),
)
.tags(&["pickup", "loot", "drops"]);

#[derive(Clone)]
struct Change {
    stack: Stack,
    by: i64,
    at: f64,
}

#[derive(Default)]
struct Tracker {
    /// How many of each item there were, with a stack to draw it by.
    had: Option<BTreeMap<String, (i64, Stack)>>,
    changes: Vec<Change>,
    cells: Vec<Cell>,
}

impl Widget for Tracker {
    fn hear(&mut self, set: Set, facts: &Facts) {
        use crate::Happened::{Joined, Left};
        if facts
            .happened
            .iter()
            .any(|(_, what)| matches!(what, Joined | Left))
            || !facts.in_world
        {
            self.had = None;
            self.changes.clear();
            return;
        }
        let mut have: BTreeMap<String, (i64, Stack)> = BTreeMap::new();
        for stack in carried(facts) {
            let slot = have.entry(stack.id.clone()).or_insert_with(|| {
                // Its place in the game's list is only this frame's.
                (
                    0,
                    Stack {
                        key: usize::MAX,
                        inside: Vec::new(),
                        ..stack.clone()
                    },
                )
            });
            slot.0 += i64::from(stack.count);
        }
        let before = self.had.replace(have);
        let (Some(before), Some(now)) = (before, &self.had) else {
            return;
        };
        if facts.container && !set.on("boxes") {
            return;
        }
        let mut changed = Vec::new();
        for (id, (count, stack)) in now {
            changed.push((count - before.get(id).map_or(0, |b| b.0), stack));
        }
        for (id, (count, stack)) in &before {
            if !now.contains_key(id) {
                changed.push((-count, stack));
            }
        }
        changed.retain(|(by, _)| *by != 0);
        for (by, stack) in changed {
            let same = self.changes.iter().rposition(|c| c.stack.id == stack.id);
            match same.filter(|_| set.on("combine")) {
                Some(i) => {
                    self.changes[i].by += by;
                    self.changes[i].at = facts.now;
                    if self.changes[i].by == 0 {
                        self.changes.remove(i);
                    }
                }
                None => self.changes.push(Change {
                    stack: stack.clone(),
                    by,
                    at: facts.now,
                }),
            }
        }
        let extra = self.changes.len().saturating_sub(set.count("most").max(1));
        self.changes.drain(..extra);
    }

    fn content(&mut self, set: Set, facts: &Facts, pen: &Pen) -> Content {
        let stay = f64::from(set.num("stay"));
        self.changes.retain(|c| facts.now - c.at <= stay);
        let mut shown = self.changes.clone();
        if facts.example {
            let of = |slot: usize, by| Change {
                stack: facts.inventory[slot].clone().unwrap_or_default(),
                by,
                at: facts.now,
            };
            shown = vec![of(9, -1), of(20, 64), of(2, 3)];
            shown.truncate(set.count("most").max(1));
        }
        if set.on("newest") {
            shown.reverse();
        }
        if shown.is_empty() {
            return Content::Nothing;
        }
        let one = |change: Change| {
            let ink = set.ink(if change.by > 0 { "gained" } else { "lost" });
            let mut text = vec![inked(format!("{:+}", change.by), ink)];
            if set.on("name") {
                text.push(run(format!(" {}", change.stack.name.plain())));
            }
            Cell {
                stack: set.on("icon").then_some(change.stack),
                text,
            }
        };
        self.cells = shown.into_iter().map(one).collect();
        let (w, h) = spread(&self.cells, Beside::of(set), false, set.num("gap"), pen);
        Content::Own(w, h)
    }

    fn draw(&mut self, set: Set, _: &Facts, paper: &mut Paper, size: (f32, f32)) {
        lay_out(
            &self.cells,
            Beside::of(set),
            false,
            set.num("gap"),
            false,
            paper,
            size,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stacks_and_the_rest() {
        assert_eq!(in_stacks(137, 64), "2x64 + 9");
        assert_eq!(in_stacks(128, 64), "2x64");
        assert_eq!(in_stacks(9, 64), "9");
        assert_eq!(in_stacks(3, 1), "3x1");
        assert_eq!(spoken("minecraft:golden_apple"), "Golden Apple");
        assert_eq!(whole_id(" Bow "), "minecraft:bow");
        let worn = Stack {
            durability: 100,
            damage: 99,
            ..Stack::default()
        };
        assert_eq!(percent(&worn), 1);
    }
}
