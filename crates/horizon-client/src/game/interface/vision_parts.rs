//! Minecraft's own HUD where the player wants it (`vision_hud::vanilla`): the game lays each part
//! out as it always did, and this moves, turns and styles what it laid out.
use super::Game;
use horizon_client::{
    boss_overlay,
    font::Font,
    hud::{HudAtlas, HudBatch, HudGlyphScratch},
    hud_layout::{self, GuiDraw, HealthHud, HealthInputs, HotbarInputs, IDENTITY, pose_apply},
    hud_overlays::{self, BossBar, EffectIcon, HeldName, SidebarLine, Titles, ToolHighlight},
    tab_list::{TabInputs, TabList, TabPing, TabPlayer, TabStyle},
    text::Text,
};
use std::{cell::RefCell, sync::atomic::Ordering, time::Instant};
use vision_client::{
    parts,
    vision_hud::{
        Set,
        canvas::{Canvas, Place, Rect, Slant},
        photo::{Photo, Ready},
        vanilla::{Fix, Keep, LEVEL, PINGS, Part, Which},
    },
};

/// A part while it is drawn: what is drawn in the game's place moves to the player's.
struct Own {
    fix: Fix,
    /// Where what has not moved yet starts.
    start: usize,
    first: usize,
    faint: bool,
}

fn canvas<'a>(batch: &'a mut HudBatch, atlas: &'a HudAtlas) -> Canvas<'a> {
    let gui = batch.scale;
    Canvas {
        batch,
        atlas,
        place: Place {
            origin: (0.0, 0.0),
            scale: 1.0,
            gui,
        },
        alpha: 1.0,
        round: 1.0,
        slant: Slant::default(),
    }
}

impl Own {
    /// Starts on `part`, which the game has at `own`, with its background.
    fn open(part: &Part, batch: &mut HudBatch, atlas: &HudAtlas, own: Rect, example: bool) -> Self {
        Self::shrunk(part, batch, atlas, own, (1.0, example))
    }

    fn shrunk(
        part: &Part,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        own: Rect,
        how: (f32, bool),
    ) -> Self {
        let screen = ((batch.width, batch.height), batch.scale);
        let fix = parts::fix(part, own, screen, how);
        let first = batch.vertices.len();
        let set = part.set();
        if !part.is_plain() && part.piece.kind.start().contains_key("pad") && set.on("background") {
            let [x, y, w, h] = fix.to;
            let pad = set.num("pad") * fix.scale;
            let rect = [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad];
            let radii = [set.num("radius"); 4];
            canvas(batch, atlas).corners(rect, radii, None, set.ink("back_colour"));
        }
        Self {
            fix,
            start: batch.vertices.len(),
            first,
            faint: part.faint,
        }
    }

    /// Moves what was drawn since the last time.
    fn turn(&mut self, batch: &mut HudBatch, keep: Keep) {
        self.fix.apply(batch, self.start, keep);
        self.start = batch.vertices.len();
    }

    /// Done: a hidden part is faint in the editor.
    fn close(mut self, batch: &mut HudBatch) {
        self.turn(batch, Keep::Turned);
        if self.faint {
            for v in &mut batch.vertices[self.first..] {
                let alpha = (v.color >> 24) * 35 / 100;
                v.color = v.color & 0x00FF_FFFF | alpha << 24;
            }
        }
    }
}

/// Where the game has `which` when it is one row high.
fn home(which: Which, batch: &HudBatch) -> Rect {
    let native = which.kind().native.as_ref();
    let home = native.map_or([0.0; 4], |n| (n.home)((batch.width, batch.height)));
    home.map(f32::floor)
}

/// The box round `draws`.
fn bounds(draws: &[GuiDraw], font: &Font) -> Option<Rect> {
    let mut poses = vec![IDENTITY];
    let mut all: Option<[f32; 4]> = None;
    for draw in draws {
        let rect = match draw {
            GuiDraw::Push(ops) => {
                let mut pose = poses.last().copied().unwrap_or(IDENTITY);
                ops.iter().for_each(|op| pose_apply(&mut pose, *op));
                poses.push(pose);
                continue;
            }
            GuiDraw::Pop => {
                if poses.len() > 1 {
                    poses.pop();
                }
                continue;
            }
            GuiDraw::Sprite { x, y, w, h, .. } | GuiDraw::Blit { x, y, w, h, .. } => {
                [*x, *y, x + w, y + h]
            }
            GuiDraw::Fill { x0, y0, x1, y1, .. } => [*x0, *y0, *x1, *y1],
            GuiDraw::Text { text, x, y, .. } => {
                // The last letter's gap is not part of it.
                [
                    *x,
                    *y,
                    x + (hud_layout::width(font, text) - 1).max(0),
                    y + 9,
                ]
            }
            _ => continue,
        };
        let pose = poses.last().copied().unwrap_or(IDENTITY);
        let at = |x: i32, y: i32| {
            let (x, y) = (x as f32, y as f32);
            (
                pose[0] * x + pose[2] * y + pose[4],
                pose[1] * x + pose[3] * y + pose[5],
            )
        };
        let (a, b) = (at(rect[0], rect[1]), at(rect[2], rect[3]));
        let own = all.unwrap_or([f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
        all = Some([
            own[0].min(a.0),
            own[1].min(a.1),
            own[2].max(b.0),
            own[3].max(b.1),
        ]);
    }
    all.map(|[x0, y0, x1, y1]| [x0, y0, x1 - x0, y1 - y0])
}

/// Draws a part that is one list of draws and stays upright.
fn put(part: &Part, batch: &mut HudBatch, atlas: &HudAtlas, draws: &[GuiDraw], example: bool) {
    let Some(rect) = bounds(draws, &atlas.font) else {
        return;
    };
    let own = Own::open(part, batch, atlas, rect, example);
    hud_layout::paint(batch, atlas, draws);
    own.close(batch);
}

/// What moves on its own between two frames.
#[derive(Default)]
struct Moves {
    /// The slot the hotbar's frame is at, and when.
    slot: Option<(f32, Instant)>,
    /// The player list: whether its key is down, whether it is open, and how far.
    key: bool,
    open: bool,
    unfolded: f32,
    at: Option<Instant>,
    /// The scoreboard's picture and its file.
    picture: Option<(String, Option<Photo>)>,
}

thread_local!(static MOVES: RefCell<Moves> = RefCell::default());

/// The hotbar, up to its items.
pub(super) struct Hotbar(Own);

impl Hotbar {
    /// Whether the player has it somewhere else.
    pub(super) fn moved(batch: &HudBatch) -> bool {
        let own = home(Which::Hotbar, batch);
        let screen = ((batch.width, batch.height), batch.scale);
        parts::part(Which::Hotbar)
            .is_some_and(|p| parts::fix(&p, own, screen, (1.0, false)) != Fix::none(own))
    }
    /// None when the player hid it. `draws` are the hotbar's own.
    pub(super) fn open(
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        draws: &mut Vec<GuiDraw>,
        selected: i32,
    ) -> Option<Self> {
        let part = parts::part(Which::Hotbar)?;
        if !part.is_plain() && part.set().on("animation") {
            let now = Instant::now();
            let to = selected as f32;
            let at = MOVES.with_borrow_mut(|m| {
                let at = match m.slot {
                    Some((at, since)) => {
                        let passed = now.duration_since(since).as_secs_f32();
                        to + (at - to) * (-passed * 22.0).exp()
                    }
                    None => to,
                };
                let at = if (at - to).abs() < 0.01 { to } else { at };
                m.slot = Some((at, now));
                at
            });
            if at != to
                && let Some(frame @ GuiDraw::Sprite { .. }) = draws.get(1).cloned()
            {
                let by = hud_layout::PoseOp::Translate((at - to) * 20.0, 0.0);
                draws.splice(1..2, [GuiDraw::Push(vec![by]), frame, GuiDraw::Pop]);
            }
        }
        let rect = home(Which::Hotbar, batch);
        Some(Self(Own::open(&part, batch, atlas, rect, false)))
    }
    pub(super) fn slots(&mut self, batch: &mut HudBatch) {
        self.0.turn(batch, Keep::Turned);
    }
    /// An item was drawn at `(x, y)`.
    pub(super) fn item(&mut self, batch: &mut HudBatch, x: f32, y: f32) {
        let mid = (x + 8.0, y + 8.0);
        self.0.turn(batch, Keep::About(mid));
    }
    pub(super) fn close(self, batch: &mut HudBatch) {
        self.0.close(batch);
    }
}

/// Changes what the hearts and the food are drawn from as the player wants them.
pub(super) fn status(inputs: &mut HealthInputs, blink: &mut bool) {
    if parts::parts_plain() {
        return;
    }
    if let Some(part) = parts::part(Which::Health).filter(|p| !p.is_plain()) {
        let set = part.set();
        match set.text("hearts") {
            "always" => inputs.hardcore = true,
            "never" => inputs.hardcore = false,
            _ => {}
        }
        *blink &= set.on("animation");
    }
    if let Some(part) = parts::part(Which::Hunger).filter(|p| !p.is_plain())
        && !part.set().on("animation")
    {
        // The food only shakes without saturation.
        inputs.saturation = inputs.saturation.max(1.0);
    }
}

/// The hearts, armour, food and bubbles in `draws`, each where it goes.
pub(super) fn rows(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    draws: &[GuiDraw],
    scratch: &mut HudGlyphScratch,
    example: bool,
) {
    if parts::parts_plain() {
        hud_layout::paint_with_scratch(batch, atlas, draws, scratch);
        return;
    }
    const ROWS: [(Which, &str); 4] = [
        (Which::Armor, "hud/armor"),
        (Which::Health, "hud/heart/"),
        (Which::Hunger, "hud/food"),
        (Which::Air, "hud/air"),
    ];
    let which = |draw: &GuiDraw| match draw {
        GuiDraw::Sprite { sprite, .. } => {
            let name = sprite.strip_prefix("minecraft:").unwrap_or(sprite);
            ROWS.into_iter()
                .find_map(|(which, start)| name.starts_with(start).then_some(which))
        }
        GuiDraw::Fill { color, .. } if color & 0xFF_FFFF == vision_client::mods::apple_skin::GOLD => {
            Some(Which::Hunger)
        }
        _ => None,
    };
    // Whatever a mod added stays where it put it.
    let other: Vec<GuiDraw> = draws
        .iter()
        .filter(|d| which(d).is_none())
        .cloned()
        .collect();
    hud_layout::paint_with_scratch(batch, atlas, &other, scratch);
    for (row, _) in ROWS {
        let own: Vec<GuiDraw> = draws
            .iter()
            .filter(|d| which(d) == Some(row))
            .cloned()
            .collect();
        if own.is_empty() || example && parts::drew(row) {
            continue;
        }
        icons(row, batch, atlas, &own, scratch, example);
    }
}

/// One row of icons, or the mount's hearts in the food's place.
pub(super) fn icons(
    which: Which,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    draws: &[GuiDraw],
    scratch: &mut HudGlyphScratch,
    example: bool,
) {
    let Some(part) = parts::part(which) else {
        return;
    };
    let [x, mut y, w, mut h] = home(which, batch);
    let top = hud_layout::draws_top(draws).map_or(y, |top| top as f32);
    let boxes = draws.iter().filter(|d| {
        matches!(d, GuiDraw::Sprite { sprite, .. } if sprite.starts_with("hud/heart/container")
            || sprite.starts_with("hud/heart/vehicle_container"))
    });
    match (which, boxes.count() as i32) {
        (Which::Health, hearts) => {
            // As `Hud.extractPlayerHealth` stacks them, whatever shakes just now.
            let rows = (hearts + 9) / 10;
            let rise = (rows - 1).max(0) * (10 - (rows - 2)).max(3);
            (y, h) = (y - rise as f32, h + rise as f32);
        }
        (Which::Hunger, hearts) if hearts > 0 => {
            let rise = ((hearts - 1) / 10 * 10) as f32;
            (y, h) = (top, h + rise);
        }
        // Shaking food is no lower for it.
        _ if (top - y).abs() > 2.0 => y = top,
        _ => {}
    }
    let mut own = Own::open(&part, batch, atlas, [x, y, w, h], example);
    hud_layout::paint_with_scratch(batch, atlas, draws, scratch);
    own.turn(batch, Keep::Icons);
    own.close(batch);
}

/// The bar over the hotbar and the level over that.
pub(super) struct Bar(Option<Own>);

/// Whether the locator bar is drawn over the bar it would take the place of.
pub(super) fn locator_on_top() -> bool {
    !parts::parts_plain()
        && parts::part(Which::Bar).is_some_and(|p| !p.is_plain() && p.set().on("overlay"))
}

impl Bar {
    pub(super) fn open(batch: &mut HudBatch, atlas: &HudAtlas, example: bool) -> Self {
        let rect = home(Which::Bar, batch);
        Self(parts::part(Which::Bar).map(|part| Own::open(&part, batch, atlas, rect, example)))
    }
    /// What was drawn since [`Bar::open`] is the bar's.
    pub(super) fn close(self, batch: &mut HudBatch, start: usize) {
        match self.0 {
            Some(own) => own.close(batch),
            None => {
                let end = batch.vertices.len();
                batch.remove(start..end);
            }
        }
    }
}

/// The level's number, which are the texts in `draws`: its edge and then itself.
pub(super) fn level(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    mut draws: Vec<GuiDraw>,
    scratch: &mut HudGlyphScratch,
    example: bool,
) {
    let Some(part) = parts::part(Which::Level).filter(|_| !draws.is_empty()) else {
        return;
    };
    let rect = draws
        .last()
        .and_then(|number| bounds(std::slice::from_ref(number), &atlas.font));
    if !part.is_plain()
        && let Some(GuiDraw::Text {
            color, x, y, text, ..
        }) = draws.last_mut()
    {
        let set = part.set();
        // A resource pack's own colour stays until the player picks one.
        if set.ink("colour") != LEVEL {
            *color = set.ink("colour");
        }
        let edge = set.ink("shade_colour");
        let shadow = GuiDraw::Text {
            text: text.clone(),
            x: *x + 1,
            y: *y + 1,
            color: edge,
            shadow: false,
        };
        let last = draws.len() - 1;
        match set.text("shade") {
            "none" => drop(draws.drain(..last)),
            "shadow" => drop(draws.splice(..last, [shadow])),
            _ => {
                for draw in &mut draws[..last] {
                    if let GuiDraw::Text { color, .. } = draw
                        && edge != 0xFF00_0000
                    {
                        *color = edge;
                    }
                }
            }
        }
    }
    let own = Own::open(&part, batch, atlas, rect.unwrap_or_default(), example);
    hud_layout::paint_with_scratch(batch, atlas, &draws, scratch);
    own.close(batch);
}

/// The action bar, the title and the subtitle.
fn message(
    titles: &Titles,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    (partial, back, example): (f32, u32, bool),
) {
    let Some(part) = parts::part(Which::Message) else {
        return;
    };
    let mut own = None;
    if titles.overlay_animated && !part.set().on("rainbow") {
        own = Some(Titles {
            overlay_animated: false,
            ..titles.clone()
        });
    }
    let titles = own.as_ref().unwrap_or(titles);
    let (w, h) = (batch.width as i32, batch.height as i32);
    let draws = titles.overlay_message(w, h, partial, &atlas.font, back);
    put(&part, batch, atlas, &draws, example);
}

fn title(
    which: Which,
    titles: &Titles,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    (partial, back, example): (f32, u32, bool),
) {
    let Some(part) = parts::part(which) else {
        return;
    };
    let mut own = None;
    if part.set().on("instant") {
        let all = titles.fade_in.saturating_add(titles.stay);
        own = Some(Titles {
            fade_in: 0,
            stay: all.saturating_add(titles.fade_out),
            fade_out: 0,
            ..titles.clone()
        });
    }
    let titles = own.as_ref().unwrap_or(titles);
    let (w, h) = (batch.width as i32, batch.height as i32);
    let mut draws = titles.title(w, h, partial, &atlas.font, back);
    // The two lines are one after the other inside the push to the middle of the screen.
    let Some(end) = draws.iter().position(|d| *d == GuiDraw::Pop) else {
        return;
    };
    if which == Which::Title {
        draws.truncate(end + 1);
        draws.push(GuiDraw::Pop);
    } else {
        draws.drain(1..=end);
    }
    let Some(rect) = bounds(&draws, &atlas.font) else {
        return;
    };
    let wide = rect[2] * part.set().num("scale");
    let shrink = if part.set().on("fit") && wide > batch.width {
        batch.width / wide
    } else {
        1.0
    };
    let own = Own::shrunk(&part, batch, atlas, rect, (shrink, example));
    hud_layout::paint(batch, atlas, &draws);
    own.close(batch);
}

fn held(
    name: &ToolHighlight,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    (survives, back, example): (bool, u32, bool),
) {
    let Some(part) = parts::part(Which::Held) else {
        return;
    };
    let (set, mut own) = (part.set(), None);
    if !set.on("fade") || set.on("instant") && name.timer > 0 {
        own = Some(ToolHighlight {
            timer: name.timer.max(10),
            ..name.clone()
        });
    }
    let name = own.as_ref().unwrap_or(name);
    let (w, h) = (batch.width as i32, batch.height as i32);
    let draws = name.draw(w, h, survives, &atlas.font, back);
    put(&part, batch, atlas, &draws, example);
}

/// The boss bars, laid out by `lay` (`hud_overlays::boss_overlay`).
fn boss(
    part: &Part,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    mut draws: Vec<GuiDraw>,
    example: bool,
) {
    let set = part.set();
    let named = set.on("name");
    if !part.is_plain() {
        let share = set.num("position") / 100.0 - 0.5;
        let mut first = 0;
        for i in 0..draws.len() {
            let GuiDraw::Text { text, .. } = &draws[i] else {
                continue;
            };
            let over = hud_layout::width(&atlas.font, text) - hud_overlays::BOSS_BAR_WIDTH;
            if named && over > 0 {
                let by = (over as f32 * share) as i32;
                for draw in &mut draws[first..i] {
                    if let GuiDraw::Sprite { x, .. } = draw {
                        *x += by;
                    }
                }
            }
            first = i + 1;
        }
        let bar = set.on("bar");
        draws.retain(|d| match d {
            GuiDraw::Text { .. } => named,
            _ => bar,
        });
    }
    put(part, batch, atlas, &draws, example);
}

/// The effects' icons, each row at the side of the screen the player has them on.
fn effects(
    part: &Part,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    mut draws: Vec<GuiDraw>,
    example: bool,
) {
    let share = part.pivot().0;
    if share < 1.0
        && let Some([left, ..]) = bounds(&draws, &atlas.font)
    {
        for good in [true, false] {
            let row = |d: &GuiDraw| matches!(d, GuiDraw::Sprite { y, .. } if (*y < 26) == good);
            let start = draws.iter().filter(|d| row(d)).filter_map(|d| match d {
                GuiDraw::Sprite { x, .. } => Some(*x),
                _ => None,
            });
            let gap = start.min().map_or(0.0, |x| x as f32 - left);
            for draw in &mut draws {
                if row(draw)
                    && let GuiDraw::Sprite { x, .. } = draw
                {
                    *x -= (gap * (1.0 - share)) as i32;
                }
            }
        }
    }
    put(part, batch, atlas, &draws, example);
}

/// The captions in the player's colours.
fn captions(
    part: &Part,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    mut draws: Vec<GuiDraw>,
    example: bool,
) {
    if !part.is_plain() {
        let set = part.set();
        let (ink, shade) = (set.ink("colour"), set.on("shadow"));
        let back = (!part.same("back_colour")).then(|| set.ink("back_colour"));
        // The game darkens older ones.
        let dim = |ink: u32, by: u32| {
            let of = |shift: u32| ((ink >> shift & 0xFF) * (by >> shift & 0xFF) / 255) << shift;
            of(24) | of(16) | of(8) | of(0)
        };
        for draw in &mut draws {
            match draw {
                GuiDraw::Text { color, shadow, .. } => {
                    (*color, *shadow) = (dim(ink, *color), shade)
                }
                GuiDraw::Fill { color, .. } => *color = back.unwrap_or(*color),
                _ => {}
            }
        }
    }
    put(part, batch, atlas, &draws, example);
}

/// The scoreboard as the player has it.
fn sidebar(
    part: &Part,
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    (title, lines): (Text, Vec<SidebarLine>),
    example: bool,
) {
    let (set, font) = (part.set(), &atlas.font);
    let titled = set.on("title");
    if lines.is_empty() && !(titled && set.on("title_stays")) {
        return;
    }
    let mut numbers: Vec<i32> = lines.iter().map(|l| l.value).collect();
    numbers.sort_unstable();
    let same = numbers.len() > 1 && numbers.first() == numbers.last();
    let counts = numbers.windows(2).all(|w| w[0].wrapping_add(1) == w[1]);
    let points = match set.text("points") {
        "always" => true,
        "useful" => !counts && !(same && set.on("same")),
        _ => false,
    };
    let width = |text: &Text| hud_layout::width(font, text);
    let spacer = font.width(": ") as i32;
    let mut wide = if titled { width(&title) } else { 0 };
    for line in &lines {
        let score = if points { width(&line.score) } else { 0 };
        let extra = if score > 0 { spacer + score } else { 0 };
        wide = wide.max(width(&line.name) + extra);
    }
    let count = lines.len() as i32;
    let bottom = batch.height as i32 / 2 + count * 9 / 3;
    let left = batch.width as i32 - wide - 3;
    let right = batch.width as i32 - 1;
    let top = bottom - count * 9;
    let over = if titled { top - 10 } else { top - 1 };
    let rect = [left - 2, over, right - left + 2, bottom - over].map(|v| v as f32);
    let own = Own::open(part, batch, atlas, rect, example);

    let photo = picture(set.text("image"));
    let ink = |key: &str| set.ink(key);
    if let Some(photo) = &photo {
        image(batch, atlas, photo, rect, set.text("image_fit"));
    }
    if set.on("background") && (photo.is_none() || set.on("image_under")) {
        let r = set.num("radius");
        let mut canvas = canvas(batch, atlas);
        let body = (top - 1) as f32;
        let [x, y, w, h] = rect;
        let round = if titled { 0.0 } else { r };
        if titled {
            let radii = if count > 0 { [r, r, 0.0, 0.0] } else { [r; 4] };
            canvas.corners([x, y, w, body - y], radii, None, ink("title_back"));
        }
        if count > 0 || !titled {
            canvas.corners(
                [x, body, w, y + h - body],
                [round, round, r, r],
                None,
                ink("back_colour"),
            );
        }
    }
    let shadow = set.on("shadow");
    let mut draws = Vec::new();
    let mut text = |text: Text, x: i32, y: i32| {
        draws.push(GuiDraw::Text {
            text,
            x,
            y,
            color: hud_layout::WHITE,
            shadow,
        });
    };
    if titled {
        let middle = left + wide / 2 - width(&title) / 2;
        text(title, middle, top - 9);
    }
    let coloured = !part.same("points_colour");
    for (i, line) in lines.into_iter().enumerate() {
        let y = top + i as i32 * 9;
        text(line.name, left, y);
        if points {
            let x = right - width(&line.score);
            let score = if coloured {
                Text::literal(line.score.plain()).with_color(ink("points_colour") & 0x00FF_FFFF)
            } else {
                line.score
            };
            text(score, x, y);
        }
    }
    hud_layout::paint(batch, atlas, &draws);
    own.close(batch);
}

/// The scoreboard's picture, read once.
fn picture(path: &str) -> Option<Photo> {
    if path.trim().is_empty() {
        return None;
    }
    MOVES.with_borrow_mut(|m| {
        if m.picture.as_ref().is_none_or(|(had, _)| had != path) {
            let bytes = std::fs::read(path).ok();
            let photo = bytes.and_then(|bytes| Photo::load(&bytes, Ready::default()));
            if photo.is_none() {
                log::warn!("Vision: the scoreboard's picture can't be read");
            }
            m.picture = Some((path.to_owned(), photo));
        }
        m.picture.as_ref().and_then(|(_, photo)| photo.clone())
    })
}

fn image(batch: &mut HudBatch, atlas: &HudAtlas, photo: &Photo, rect: Rect, fit: &str) {
    const WHOLE: Rect = [0.0, 0.0, 1.0, 1.0];
    let [x, y, w, h] = rect;
    let (pw, ph) = (photo.width as f32, photo.height as f32);
    let (wide, high) = (w / pw, h / ph);
    let (uv, to) = match fit {
        "fill" => {
            let by = wide.max(high);
            let (u, v) = (w / (pw * by), h / (ph * by));
            ([(1.0 - u) / 2.0, (1.0 - v) / 2.0, u, v], rect)
        }
        "inside" | "own" => {
            let by = if fit == "own" {
                (1.0 / batch.scale).min(wide).min(high)
            } else {
                wide.min(high)
            };
            let (w1, h1) = (pw * by, ph * by);
            (WHOLE, [x + (w - w1) / 2.0, y + (h - h1) / 2.0, w1, h1])
        }
        _ => (WHOLE, rect),
    };
    canvas(batch, atlas).photo(photo, uv, to, !0);
}

/// The player list's settings, for its layout.
fn tab_style(set: Set, own: Option<u128>) -> TabStyle {
    TabStyle {
        most: set.count("most"),
        first: own.filter(|_| set.on("self_first")),
        whole: set.on("whole"),
        header: set.on("header"),
        footer: set.on("footer"),
        heads: set.on("heads"),
        deep: set.on("deep"),
        ping: match (set.on("ping"), set.on("number")) {
            (false, _) => TabPing::None,
            (_, false) => TabPing::Icon,
            _ => TabPing::Number {
                small: set.on("small"),
                inks: PINGS.map(|(key, ..)| set.ink(key)),
            },
        },
        hide_fake: set.on("fake"),
        shadow: set.on("shadow"),
        bands: ["head_back", "back_colour", "foot_back"].map(|key| set.ink(key)),
    }
}

/// The player list this frame: whether it shows, how the player has it and how far it is open.
pub(super) struct List {
    part: Part,
    pub(super) shown: bool,
    pub(super) style: Option<TabStyle>,
    unfolded: f32,
}

impl List {
    /// `key`: whether its key is held. None when the player hid the list.
    pub(super) fn open(key: bool, playing: bool, own: Option<u128>) -> Option<Self> {
        let part = parts::part(Which::Players)?;
        if part.is_plain() {
            return Some(Self {
                part,
                shown: key,
                style: None,
                unfolded: 1.0,
            });
        }
        let set = part.set();
        let (toggles, time) = (
            set.is("open", "toggle"),
            if set.on("animation") {
                set.num("time") / 1000.0
            } else {
                0.0
            },
        );
        let (shown, unfolded) = MOVES.with_borrow_mut(|m| {
            let now = Instant::now();
            let passed = m.at.replace(now).map_or(0.0, |at| (now - at).as_secs_f32());
            if toggles {
                m.open ^= key && !m.key;
            } else {
                m.open = key;
            }
            m.key = key;
            let open = m.open && playing;
            let by = if time > 0.0 { passed / time } else { 1.0 };
            m.unfolded = (m.unfolded + if open { by } else { -by }).clamp(0.0, 1.0);
            // The first frame of it shows already.
            (open || m.unfolded > 0.0, m.unfolded)
        });
        let style = Some(tab_style(set, own));
        Some(Self {
            part,
            shown,
            style,
            unfolded,
        })
    }

    /// The colour behind each player, when it isn't the game's.
    pub(super) fn row(&self) -> Option<u32> {
        let own = !self.part.is_plain() && !self.part.same("row");
        own.then(|| self.part.set().ink("row"))
    }

    /// Draws the list `draws` with `paint`.
    pub(super) fn draw(
        &self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        draws: &[GuiDraw],
        example: bool,
        paint: impl FnOnce(&mut HudBatch),
    ) {
        let Some(rect) = bounds(draws, &atlas.font) else {
            return;
        };
        let own = Own::open(&self.part, batch, atlas, rect, example);
        let (first, [x, y, w, h]) = (own.first, own.fix.to);
        paint(batch);
        own.close(batch);
        if self.unfolded < 1.0 {
            // Fast at first and then slower and slower.
            let t = 1.0 - (1.0 - self.unfolded).powi(4);
            batch.clip_since(first, x - 1.0, y, x + w + 1.0, y + h * t);
        }
    }
}

impl Game<'_> {
    fn text_back(&self) -> u32 {
        self.settings.text_background(0.0)
    }

    pub(super) fn draw_message_part(&self, batch: &mut HudBatch) {
        if self.hypixel.hides_action_bar() {
            return;
        }
        let partial = self.clock.fraction() as f32;
        message(
            &self.titles,
            batch,
            &self.gui.atlas,
            (partial, self.text_back(), false),
        );
    }

    pub(super) fn draw_title_parts(&self, batch: &mut HudBatch) {
        let how = (self.clock.fraction() as f32, self.text_back(), false);
        for which in [Which::Title, Which::Subtitle] {
            title(which, &self.titles, batch, &self.gui.atlas, how);
        }
    }

    pub(super) fn draw_held_part(&self, batch: &mut HudBatch, survives: bool) {
        let how = (survives, self.text_back(), false);
        held(&self.tool_highlight, batch, &self.gui.atlas, how);
    }

    /// The boss bars, which are laid out by the game.
    pub(super) fn draw_boss_part(&self, batch: &mut HudBatch) {
        let Some(part) = parts::part(Which::Boss) else {
            return;
        };
        let slide = match part.set().on("smooth") {
            true => part.set().num("time") as u32,
            false => 0,
        };
        boss_overlay::LERP_MS.store(slide, Ordering::Relaxed);
        let draws = self.boss_bar_draws(batch.width as i32, batch.height as i32);
        boss(&part, batch, &self.gui.atlas, draws, false);
    }

    pub(super) fn draw_effects_part(&self, batch: &mut HudBatch, icons: &[EffectIcon]) {
        if let Some(part) = parts::part(Which::Effects) {
            let draws = hud_overlays::effects(batch.width as i32, false, icons);
            effects(&part, batch, &self.gui.atlas, draws, false);
        }
    }

    pub(super) fn draw_captions_part(&self, batch: &mut HudBatch, draws: Vec<GuiDraw>) {
        if let Some(part) = parts::part(Which::Captions) {
            captions(&part, batch, &self.gui.atlas, draws, false);
        }
    }

    /// The chat as `draw` draws it, `open` or not at the tick `now`. Where the player has it,
    /// when that is not where the game does. A hidden one still shows while the player `types`.
    pub(super) fn draw_chat_part(
        &self,
        batch: &mut HudBatch,
        (now, open, types): (f32, bool, bool),
        draw: impl Fn(&mut HudBatch),
    ) -> Option<Fix> {
        let Some(part) = parts::part(Which::Chat) else {
            if types {
                draw(batch);
            }
            return None;
        };
        if !self.ui.chat.is_there(now, open) {
            return None;
        }
        let rect = self.ui.chat.rect(batch.height as i32);
        let own = Own::open(&part, batch, &self.gui.atlas, rect, false);
        let fix = own.fix;
        draw(batch);
        own.close(batch);
        (!fix.is_still()).then_some(fix)
    }

    fn draw_chat_example(&self, batch: &mut HudBatch) {
        let Some(part) = parts::part(Which::Chat) else {
            return;
        };
        let atlas = &self.gui.atlas;
        let chat = self.ui.chat.example(atlas);
        let rect = chat.rect(batch.height as i32);
        let own = Own::open(&part, batch, atlas, rect, true);
        chat.draw(batch, atlas, 0.0, true);
        own.close(batch);
    }

    pub(super) fn draw_sidebar_part(
        &self,
        batch: &mut HudBatch,
        contents: (Text, Vec<SidebarLine>),
    ) {
        let Some(part) = parts::part(Which::Scoreboard) else {
            return;
        };
        if part.is_plain() {
            let draws = hud_overlays::sidebar_draws(
                batch.width as i32,
                batch.height as i32,
                contents,
                &self.gui.atlas.font,
                self.settings.text_background(0.3),
                self.settings.text_background(0.4),
            );
            put(&part, batch, &self.gui.atlas, &draws, false);
        } else {
            sidebar(&part, batch, &self.gui.atlas, contents, false);
        }
    }

    /// Whatever the HUD has none of now, made up for the editor.
    pub(super) fn draw_part_examples(&self, batch: &mut HudBatch) {
        if !parts::editing() {
            return;
        }
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width as i32, batch.height as i32);
        let mut scratch = HudGlyphScratch::new();
        let missing = |which: Which| !parts::drew(which);

        if missing(Which::Hotbar) {
            let inputs = HotbarInputs {
                selected: 0,
                right_handed: true,
                offhand: false,
                slots: [None; 9],
                offhand_pop: 0.0,
                attack: None,
            };
            let mut draws = Vec::new();
            hud_layout::hotbar_into(w, h, &inputs, &mut draws);
            if let Some(hotbar) = Hotbar::open(batch, atlas, &mut draws, 0) {
                hud_layout::paint(batch, atlas, &draws);
                hotbar.close(batch);
            }
        }
        let width = |s: &str| HudBatch::text_width(atlas, s) as i32;
        let mut draws = Vec::new();
        hud_layout::experience_colored_into_with_level(
            self.pack.polytone_colors.xp_bar,
            w,
            h,
            0.6,
            30,
            true,
            true,
            &width,
            &mut draws,
        );
        let texts = draws
            .iter()
            .position(|d| matches!(d, GuiDraw::Text { .. }))
            .unwrap_or(draws.len());
        let number = draws.split_off(texts);
        if missing(Which::Bar) {
            let start = batch.vertices.len();
            let bar = Bar::open(batch, atlas, true);
            hud_layout::paint(batch, atlas, &draws);
            bar.close(batch, start);
        }
        if missing(Which::Level) {
            level(batch, atlas, number, &mut scratch, true);
        }
        let mut inputs = HealthInputs {
            tick: 0,
            millis: 0,
            health: 15.0,
            max_health: 20.0,
            absorption: 0.0,
            armor: 13,
            food: 15,
            saturation: 5.0,
            kind: hud_layout::HeartKind::Normal,
            regeneration: false,
            hunger: false,
            hardcore: false,
            damage_cooldown: false,
            air: 200,
            max_air: 300,
            under_water: true,
            vehicle_hearts: 0,
        };
        status(&mut inputs, &mut false);
        let draws = HealthHud::default().layout(&inputs, w, h);
        rows(batch, atlas, &draws, &mut scratch, true);

        let titles = Titles {
            title: Some(Text::literal("Title")),
            subtitle: Some(Text::literal("Subtitle")),
            time: 60,
            overlay: Some(Text::literal("Action bar")),
            overlay_time: 60,
            ..Titles::default()
        };
        let back = self.text_back();
        for which in [Which::Title, Which::Subtitle] {
            if missing(which) {
                title(which, &titles, batch, atlas, (0.0, back, true));
            }
        }
        if missing(Which::Message) {
            message(&titles, batch, atlas, (0.0, back, true));
        }
        if missing(Which::Held) {
            let name = ToolHighlight {
                timer: 40,
                last: Some(HeldName {
                    item: "minecraft:diamond_sword".into(),
                    hover_name: Text::literal("Diamond Sword"),
                    rarity_color: 0xFF_FFFF,
                    custom_name: false,
                }),
                tip: None,
            };
            held(&name, batch, atlas, (true, back, true));
        }
        if missing(Which::Boss)
            && let Some(part) = parts::part(Which::Boss)
        {
            let bars = [BossBar {
                name: Text::literal("Ender Dragon"),
                progress: 0.7,
                color: 0,
                overlay: 0,
            }];
            let draws = hud_overlays::boss_overlay(w, h, &bars, &atlas.font, |_, _| true);
            boss(&part, batch, atlas, draws, true);
        }
        if missing(Which::Scoreboard)
            && let Some(part) = parts::part(Which::Scoreboard)
        {
            let line = |(name, value): (&str, i32)| SidebarLine {
                name: Text::literal(name),
                score: Text::literal(value.to_string()).with_color(0xFF_5555),
                value,
            };
            let lines = [("Kills", 12), ("Deaths", 4), ("Wins", 3), ("Coins", 250)];
            let contents = (Text::literal("Scoreboard"), lines.map(line).to_vec());
            sidebar(&part, batch, atlas, contents, true);
        }
        if missing(Which::Effects)
            && let Some(part) = parts::part(Which::Effects)
        {
            let icon = |(id, good): (&str, bool)| EffectIcon {
                id: id.into(),
                beneficial: good,
                sort_order: 0,
                ambient: false,
                duration: 1200,
                show_icon: true,
            };
            let all = [("speed", true), ("strength", true), ("poison", false)].map(icon);
            let draws = hud_overlays::effects(w, false, &all);
            effects(&part, batch, atlas, draws, true);
        }
        if missing(Which::Captions)
            && let Some(part) = parts::part(Which::Captions)
        {
            let mut draws = Vec::new();
            let back = self.settings.text_background(0.8);
            for (i, (text, color)) in [("Footsteps", 0xFFFF_FFFF), ("Cow moos", 0xFFBB_BBBB)]
                .into_iter()
                .enumerate()
            {
                let y = h - 40 - i as i32 * 10;
                let wide = width(text);
                draws.push(GuiDraw::Fill {
                    x0: w - 82,
                    y0: y,
                    x1: w - 1,
                    y1: y + 10,
                    color: back,
                });
                draws.push(GuiDraw::Text {
                    text: Text::literal(text),
                    x: w - 41 - wide / 2,
                    y: y + 1,
                    color,
                    shadow: false,
                });
            }
            captions(&part, batch, atlas, draws, true);
        }
        if missing(Which::Chat) {
            self.draw_chat_example(batch);
        }
        if missing(Which::Players) {
            self.draw_list_example(batch);
        }
    }

    fn draw_list_example(&self, batch: &mut HudBatch) {
        let Some(part) = parts::part(Which::Players) else {
            return;
        };
        let list = List {
            style: (!part.is_plain()).then(|| tab_style(part.set(), Some(3))),
            part,
            shown: true,
            unfolded: 1.0,
        };
        let names = [("Alex", 24), ("Efe", 98), ("Steve", 160), ("Zuri", 420)];
        let players: Vec<TabPlayer> = names
            .iter()
            .enumerate()
            .map(|(i, (name, latency))| {
                let mut player = TabPlayer::new(i as u128 + 1, *name);
                player.latency = *latency;
                player.skin = format!("entity/player/wide/{}", name.to_lowercase());
                player
            })
            .collect();
        let mut tab = TabList::default();
        tab.header = Some(Text::literal("Player list"));
        tab.footer = Some(Text::literal("4 players online"));
        tab.set_style(list.style.as_ref());
        let board = horizon_client::scoreboard::Scoreboard::default();
        let inputs = TabInputs {
            players: &players,
            board: &board,
            objective: None,
            screen_width: batch.width as i32,
            online_mode: true,
            gui_ticks: 0,
            background: list.row().unwrap_or(0x20FF_FFFF),
            upside_down: &|_| false,
            mark: &|_| None,
            replaced: None,
            style: list.style.as_ref(),
        };
        let atlas = &self.gui.atlas;
        let draws = tab.layout(&inputs, &atlas.font);
        list.draw(batch, atlas, &draws, true, |batch| {
            hud_layout::paint(batch, atlas, &draws);
        });
    }
}
