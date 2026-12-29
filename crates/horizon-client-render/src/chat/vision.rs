//! What Vision's Better Chat (`vision_mods::chat`) changes about the lines: how they look, the
//! heads next to them, the one under the mouse with its buttons, and how they move. Without it
//! ([`Chat::vision`] is none) the chat is Minecraft's. After Chatting (Polyfrost, GPL-3.0).
use super::*;
use crate::{hud_layout::GuiVertex, text::InlineObject};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::Instant,
};

#[cfg(test)]
#[path = "vision_tests.rs"]
mod tests;

/// The width and height of a button on a line, and the room between two.
pub const BUTTON: i32 = 9;
const BUTTON_GAP: i32 = 1;
/// How far a line's text starts after its head.
const HEAD_ROOM: i32 = 10;
/// How far the background reaches past the text's width: the margin on the left, and what
/// `ChatComponent` adds.
const PAST: i32 = 8;

/// The shadow of a head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Off,
    /// A dark copy of it.
    Detailed,
    /// One colour.
    Simple,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heads {
    /// The hat stands out.
    pub deep: bool,
    pub shade: Shade,
    pub centre: bool,
    /// Every line leaves room for one.
    pub line_up: bool,
    /// Only on the first of several messages of one player.
    pub once: bool,
}

/// How the player's own messages look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mine {
    pub back: Option<u32>,
    pub ink: Option<u32>,
    pub bold: bool,
}

/// How the chat looks. Colours are ARGB; pairs are for the open and the closed chat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub width: Option<i32>,
    pub height: Option<[i32; 2]>,
    pub shadow: bool,
    pub links: bool,
    pub back: [u32; 2],
    /// Behind the message under the mouse.
    pub hover: Option<u32>,
    pub corners: f32,
    /// Seconds a message shows for; none for ever.
    pub stays: Option<f32>,
    pub mine: Option<Mine>,
    /// Seconds a new message takes to come in, and the lines take to scroll.
    pub intro: f32,
    pub glide: f32,
    pub bar: bool,
    pub heads: Option<Heads>,
    pub copy: bool,
    pub delete: bool,
    /// The background reaches under the buttons.
    pub extend: bool,
}

impl Default for Look {
    /// As Minecraft has it.
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            shadow: true,
            links: false,
            back: [0xFF00_0000; 2],
            hover: None,
            corners: 0.0,
            stays: Some(10.0),
            mine: None,
            intro: 0.0,
            glide: 0.0,
            bar: true,
            heads: None,
            copy: false,
            delete: false,
            extend: false,
        }
    }
}

impl Look {
    /// What the lines are broken by.
    fn wraps(&self) -> (Option<i32>, Option<bool>, bool) {
        let heads = self.heads.map(|h| h.line_up);
        (self.width, heads, self.mine.is_some_and(|m| m.bold))
    }
    fn buttons(&self) -> i32 {
        if self.hover.is_none() {
            return 0;
        }
        i32::from(self.copy) + i32::from(self.delete)
    }
    fn buttons_width(&self) -> i32 {
        let n = self.buttons();
        (n * BUTTON + (n - 1) * BUTTON_GAP).max(0)
    }
}

/// Who is on the server, to tell whose a message is.
#[derive(Clone, Debug, Default)]
pub struct People {
    pub names: HashMap<String, u128>,
    /// By the names the player list shows.
    pub shown: Vec<(String, u128)>,
    /// The player's own name.
    pub me: String,
    /// Whether a message is of the player with a name.
    pub is_own: Option<fn(&str, &str) -> bool>,
}

impl People {
    /// The player a message is of: the first one named before its colon.
    fn head(&self, message: &Text, plain: &str) -> Option<u128> {
        // The server put a head in it already.
        let has_one =
            |s: &text::Span| matches!(s.style.inline_object, Some(InlineObject::Player { .. }));
        if message.spans.iter().any(has_one) {
            return None;
        }
        let before = plain.split(':').next()?;
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let words = || before.split(|c| !word(c)).filter(|w| !w.is_empty());
        let named = words().find_map(|w| self.names.get(w));
        let shown = || self.shown.iter().find(|(n, _)| words().any(|w| w == n));
        named.or_else(|| shown().map(|(_, id)| id)).copied()
    }
}

/// What is known of a message.
#[derive(Clone, Debug, Default)]
pub(super) struct Mark {
    /// Which message it is, from 1.
    pub id: u64,
    known: bool,
    own: bool,
    owner: Option<u128>,
    /// A line: the first of its message, which has the head.
    first: bool,
}

impl Mark {
    pub fn next() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self {
            id: LAST.fetch_add(1, Relaxed) + 1,
            ..Self::default()
        }
    }
    fn head(&self) -> Option<u128> {
        self.owner.filter(|_| self.first)
    }
}

/// The skin of a head and its average colour.
#[derive(Clone, Debug)]
pub struct Face {
    pub skin: String,
    pub average: u32,
}

/// Shows only some messages. The number says which rules they are.
pub type Tabs = Option<(u64, fn(&Text) -> bool)>;

#[derive(Default)]
pub struct State {
    look: Look,
    tabs: Tabs,
    people: Arc<People>,
    /// The mouse over the open chat, in GUI pixels.
    pub mouse: Option<(f64, f64)>,
    /// Ctrl is held: the copy button takes one line.
    pub ctrl: bool,
    pub faces: HashMap<u128, Face>,
    /// The message that comes in, and since when.
    intro: Option<(u64, Instant)>,
    /// How far from their place the lines were when they began to scroll there.
    glide: Option<(i32, Instant)>,
}

impl State {
    /// The lines are where they belong at once.
    pub(super) fn stop(&mut self) {
        self.glide = None;
        self.mouse = None;
    }
}

/// A button on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Copy,
    Delete,
}

/// What is under the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pointed {
    /// The line, counted from the newest.
    pub line: usize,
    pub button: Option<Press>,
}

/// `argb` with its alpha taken `alpha` (0 to 1) times.
fn faded(argb: u32, alpha: f32) -> u32 {
    let a = (argb >> 24) * hud_layout::as8(alpha) / 255;
    argb & 0xFF_FFFF | a << 24
}

/// The shadow's colour of `argb`.
fn darkened(argb: u32) -> u32 {
    argb & 0xFF00_0000 | (argb & 0xFC_FCFC) >> 2
}

/// A box with round corners of its own radius: left and right at the top, then at the bottom.
pub fn rounded([x0, y0, x1, y1]: [f32; 4], [top, bottom]: [f32; 2], argb: u32) -> GuiDraw {
    let (w, h) = (x1 - x0, y1 - y0);
    let most = if top > 0.0 && bottom > 0.0 {
        h / 2.0
    } else {
        h
    };
    let [top, bottom] = [top, bottom].map(|r| r.min(w / 2.0).min(most).max(0.0));
    let mut edge: Vec<[f32; 2]> = Vec::new();
    let corners = [
        ([x0 + top, y0 + top], top, 2.0),
        ([x1 - top, y0 + top], top, 3.0),
        ([x1 - bottom, y1 - bottom], bottom, 0.0),
        ([x0 + bottom, y1 - bottom], bottom, 1.0),
    ];
    for (mid, r, quarter) in corners {
        let steps = if r > 0.0 {
            (r * 2.0).ceil() as i32 + 2
        } else {
            0
        };
        for i in 0..=steps {
            let part = if steps == 0 {
                0.0
            } else {
                i as f32 / steps as f32
            };
            let (sin, cos) = ((quarter + part) * std::f32::consts::FRAC_PI_2).sin_cos();
            edge.push([mid[0] + cos * r, mid[1] + sin * r]);
        }
    }
    let at = |i: usize| GuiVertex { pos: edge[i], argb };
    let fan = (1..edge.len() - 1).map(|i| [at(0), at(i), at(i + 1)]);
    GuiDraw::Triangles(fan.collect())
}

/// Pixels of a 9 by 9 picture as fills, `#` for one that is there.
pub fn icon(out: &mut Vec<GuiDraw>, rows: [&str; 9], (x, y): (i32, i32), argb: u32) {
    for (row, line) in (y..).zip(rows) {
        let line = line.as_bytes();
        let mut i = 0;
        while i < line.len() {
            let from = i;
            while i < line.len() && line[i] == b'#' {
                i += 1;
            }
            if i > from {
                let (x0, x1) = (x + from as i32, x + i as i32);
                out.push(hud_layout::fill(x0, row, x1, row + 1, argb));
            }
            i += 1;
        }
    }
}

/// `text` with the codes Minecraft wrote its styles with before.
pub fn coded(text: &Text) -> String {
    const COLOURS: [u32; 16] = [
        0, 0xAA, 0xAA00, 0xAAAA, 0xAA_0000, 0xAA_00AA, 0xFF_AA00, 0xAA_AAAA, 0x55_5555, 0x55_55FF,
        0x55_FF55, 0x55_FFFF, 0xFF_5555, 0xFF_55FF, 0xFF_FF55, 0xFF_FFFF,
    ];
    let mut out = String::new();
    for span in &text.resolve_legacy().spans {
        let style = &span.style;
        if let Some(i) = style
            .color
            .and_then(|c| COLOURS.iter().position(|k| *k == c))
        {
            out.extend(['§', char::from(b"0123456789abcdef"[i])]);
        }
        let marks = [
            (style.bold, 'l'),
            (style.strikethrough, 'm'),
            (style.underlined, 'n'),
            (style.italic, 'o'),
            (style.obfuscated, 'k'),
        ];
        for (_, code) in marks.iter().filter(|(on, _)| *on == Some(true)) {
            out.extend(['§', *code]);
        }
        out.push_str(&span.text);
        out.push_str("§r");
    }
    out
}

impl Chat {
    /// Puts the player's look on, or takes it off with none. Lines are broken again when that
    /// changes them.
    pub fn set_vision(&mut self, atlas: &HudAtlas, look: Option<Look>, tabs: Tabs) {
        self.set_vision_with(&atlas.font, look, tabs);
    }
    pub(super) fn set_vision_with(
        &mut self,
        font: &crate::font::Font,
        look: Option<Look>,
        tabs: Tabs,
    ) {
        let Some(look) = look else {
            if self.vision.take().is_some() {
                self.scroll = 0;
                self.rewrap(font);
            }
            return;
        };
        let new = self.vision.is_none();
        let state = self.vision.get_or_insert_default();
        let number = |tabs: &Tabs| tabs.map(|(n, _)| n);
        let again =
            new || state.look.wraps() != look.wraps() || number(&state.tabs) != number(&tabs);
        state.look = look;
        state.tabs = tabs;
        if again {
            self.scroll = 0;
            self.new_since_scroll = false;
            self.rewrap(font);
        }
    }
    /// Tells who is there, for the messages to come.
    pub fn set_people(&mut self, people: Arc<People>) {
        if let Some(state) = &mut self.vision {
            state.people = people;
        }
    }

    pub(super) fn wide(&self) -> i32 {
        let own = self.vision.as_ref().and_then(|v| v.look.width);
        own.unwrap_or_else(|| self.options.width_px())
    }
    pub(super) fn high(&self, focused: bool) -> i32 {
        let own = self.vision.as_ref().and_then(|v| v.look.height);
        own.map_or_else(
            || self.options.height_px(focused),
            |[open, closed]| if focused { open } else { closed },
        )
    }

    /// The room the open chat takes on a screen `height` GUI pixels high.
    pub fn rect(&self, height: i32) -> [f32; 4] {
        let scale = self.options.scale as f32;
        let bottom = self.row_top(height, 0).0 + self.options.line_height();
        let high = self.lines_per_page(true) as i32 * self.options.line_height();
        let wide = (self.strip() + 4) as f32 * scale;
        [
            0.0,
            (bottom - high) as f32 * scale,
            wide,
            high as f32 * scale,
        ]
    }
    /// Whether any of it shows.
    pub fn is_there(&self, ticks: f32, focused: bool) -> bool {
        let Some(newest) = self.lines.front() else {
            return self.queue > 0;
        };
        focused || self.alpha(newest, ticks) > 1.0e-5
    }
    /// How strong a line of the closed chat still is.
    fn alpha(&self, line: &Line, ticks: f32) -> f32 {
        match self.vision.as_ref().map(|v| v.look.stays) {
            Some(None) => 1.0,
            Some(Some(stays)) => time_alpha(ticks.floor() + 200.0 - stays * 20.0, line.added),
            None => time_alpha(ticks.floor(), line.added),
        }
    }
    /// A chat like this one with something in it, to see it by.
    pub fn example(&self, atlas: &HudAtlas) -> Self {
        let mut chat = Self {
            options: self.options,
            ..Self::default()
        };
        if let Some(state) = &self.vision {
            let still = Look {
                intro: 0.0,
                hover: None,
                ..state.look
            };
            chat.set_vision(atlas, Some(still), None);
            let names = [("Steve".to_owned(), 6), ("Alex".to_owned(), 0)];
            chat.set_people(Arc::new(People {
                names: names.into(),
                me: "Steve".into(),
                is_own: state.people.is_own,
                ..People::default()
            }));
        }
        for said in [
            "§e§lVision",
            "§7This is where your chat is and how it looks.",
            "§b<Steve>§r Hello!",
            "§b<Alex>§r Hi! Ready?",
            "§b<Steve>§r Yeah, let's go!",
        ] {
            let said = Text::legacy(said);
            chat.add_message(&atlas.font, said, None, ChatSource::Client, 0, false);
        }
        chat
    }

    /// Finds out whose `message` is, when nobody did yet.
    pub(super) fn mark(&self, message: &mut Message) {
        let Some(state) = &self.vision else { return };
        let mark = &mut message.mark;
        if mark.known && mark.owner.is_some() || state.people.me.is_empty() {
            return;
        }
        let plain = message.content.strip_legacy().plain();
        if !mark.known {
            let is_own = state.people.is_own;
            mark.own = is_own.is_some_and(|own| own(&plain, &state.people.me));
        }
        mark.owner = state.people.head(&message.content, &plain);
        mark.known = true;
    }
    /// Whether the chosen tabs show `message`.
    pub(super) fn tab_shows(&self, message: &Message) -> bool {
        let tabs = self.vision.as_ref().and_then(|v| v.tabs);
        tabs.is_none_or(|(_, shows)| shows(&message.content))
    }
    /// How much narrower the lines of `mark` are.
    pub(super) fn head_room(&self, mark: &Mark) -> i32 {
        let heads = self.vision.as_ref().and_then(|v| v.look.heads);
        let has = heads.is_some_and(|h| h.line_up || mark.owner.is_some());
        if has { HEAD_ROOM } else { 0 }
    }
    /// Its text in the player's own way, before it is broken into lines.
    pub(super) fn dressed(&self, mark: &Mark, content: Text) -> Text {
        let mine = self.vision.as_ref().and_then(|v| v.look.mine);
        if mark.own && mine.is_some_and(|m| m.bold) {
            content.map_styles(|s| s.bold = Some(true))
        } else {
            content
        }
    }
    /// The mark of the line `count` of a message, counted from its first.
    pub(super) fn line_mark(mark: &Mark, count: usize) -> Mark {
        Mark {
            first: count == 0,
            ..mark.clone()
        }
    }
    /// A message came in.
    pub(super) fn arrived(&mut self, id: u64) {
        if let Some(state) = &mut self.vision {
            state.intro = (state.look.intro > 0.0).then(|| (id, Instant::now()));
        }
    }

    /// Scrolls by `dir` lines as the player asks to: they glide there.
    pub fn glide_by(&mut self, dir: i32, focused: bool) {
        let before = self.shown_scroll() as i32;
        self.scroll_by(dir, focused);
        let after = self.scroll as i32;
        if let Some(state) = &mut self.vision {
            let far = (before - after).abs() > 1 && state.look.glide > 0.0;
            state.glide = far.then(|| (before - after, Instant::now()));
        }
    }
    /// The first line in view as it is drawn, which follows the real one while the lines glide.
    pub(super) fn shown_scroll(&self) -> usize {
        let Some(state) = &self.vision else {
            return self.scroll;
        };
        let Some((far, since)) = state.glide else {
            return self.scroll;
        };
        let p = (since.elapsed().as_secs_f32() / state.look.glide.max(0.001)).min(1.0);
        let left = far as f32 * (1.0 - p) * (1.0 - p);
        let last = self.lines.len().saturating_sub(1);
        (self.scroll as i32 + left.round() as i32).clamp(0, last as i32) as usize
    }
    /// How far the newest message has come in, 1 when it is there.
    fn come_in(&self) -> f32 {
        let Some((state, (_, since))) = self.vision.as_ref().and_then(|v| Some((v, v.intro?)))
        else {
            return 1.0;
        };
        let x = (since.elapsed().as_secs_f32() / state.look.intro.max(0.001)).min(1.0);
        1.0 - (x - 1.0).powi(4)
    }
    /// How much lower than their place the lines are while one comes in, before the chat's scale.
    pub(super) fn slide(&self) -> f32 {
        if self.scroll > 0 || self.vision.is_none() {
            return 0.0;
        }
        9.0 * (1.0 - self.come_in())
    }

    /// How far right of its place a line's text starts.
    pub(super) fn text_shift(&self, line: &Line) -> i32 {
        let heads = self.vision.as_ref().and_then(|v| v.look.heads);
        let has = heads.is_some_and(|h| h.line_up || line.mark.head().is_some());
        if has { HEAD_ROOM } else { 0 }
    }

    /// The lines of the message `line` is of, newest first.
    fn message_lines(&self, line: usize) -> std::ops::Range<usize> {
        let Some(id) = self.lines.get(line).map(|l| l.mark.id) else {
            return 0..0;
        };
        let same = |l: &&Line| l.mark.id == id;
        let newer = self.lines.iter().take(line).rev().take_while(same).count();
        let older = self.lines.iter().skip(line).take_while(same).count();
        line - newer..line + older
    }

    /// The left end of the buttons, in the chat's own pixels right of its margin.
    fn strip(&self) -> i32 {
        hud_layout::ceil(self.wide() as f32 / self.options.scale as f32) + PAST
    }

    /// The top of the row `row` counted from the bottom, and of a button on it.
    fn row_top(&self, height: i32, row: usize) -> (i32, i32) {
        let bottom = hud_layout::floor((height - 40) as f32 / self.options.scale as f32);
        let high = self.options.line_height();
        let top = bottom - (row as i32 + 1) * high;
        (top, top + hud_layout::ceil((high - 9) as f32 / 2.0))
    }

    /// What the mouse is over, in a chat `height` GUI pixels above the screen's bottom.
    pub fn pointed(&self, height: i32) -> Option<Pointed> {
        let state = self.vision.as_ref()?;
        let (x, y) = state.mouse?;
        let scale = self.options.scale;
        let (x, y) = (x / scale, y / scale - f64::from(self.slide()));
        let strip = self.strip() + 4;
        if x < 0.0 || x >= f64::from(strip + state.look.buttons_width()) {
            return None;
        }
        let bottom = hud_layout::floor((height - 40) as f32 / scale as f32);
        let up = f64::from(bottom) - y;
        let row = (up / f64::from(self.options.line_height())).ceil() as i64 - 1;
        let row = usize::try_from(row).ok()?;
        let line = row + self.shown_scroll();
        if row >= self.lines_per_page(true) || line >= self.lines.len() {
            return None;
        }
        let top = f64::from(self.row_top(height, row).1);
        let buttons = [
            (state.look.copy, Press::Copy),
            (state.look.delete, Press::Delete),
        ];
        let shown = buttons
            .iter()
            .filter(|(on, _)| *on && state.look.hover.is_some());
        let button = shown.enumerate().find_map(|(i, (_, press))| {
            let left = f64::from(strip + i as i32 * (BUTTON + BUTTON_GAP));
            let size = f64::from(BUTTON);
            let inside = x >= left && x < left + size && y >= top && y < top + size;
            inside.then_some(*press)
        });
        Some(Pointed { line, button })
    }

    /// Where the buttons of the message under the mouse are, in GUI pixels: each with what it
    /// does and its left and top. Their size is [`BUTTON`] times the scale.
    pub fn line_buttons(&self, height: i32) -> Vec<(Press, [f32; 2])> {
        let (Some(state), Some(at)) = (&self.vision, self.pointed(height)) else {
            return Vec::new();
        };
        if state.look.hover.is_none() {
            return Vec::new();
        }
        let scale = self.options.scale as f32;
        let top = self.row_top(height, at.line - self.shown_scroll()).1 as f32 + self.slide();
        let on = [
            (state.look.copy, Press::Copy),
            (state.look.delete, Press::Delete),
        ];
        let on = on.into_iter().filter(|(on, _)| *on);
        let place = |(i, (_, press)): (usize, (bool, Press))| {
            let left = self.strip() + 4 + i as i32 * (BUTTON + BUTTON_GAP);
            (press, [left as f32 * scale, top * scale])
        };
        on.enumerate().map(place).collect()
    }

    /// The message `line` is of, or that line alone; `codes` keeps its styles as codes.
    pub fn copied(&self, line: usize, alone: bool, codes: bool) -> Option<String> {
        let of = self.lines.get(line)?;
        let message = self.messages.iter().find(|m| m.mark.id == of.mark.id);
        let text = match message.filter(|_| !alone) {
            Some(message) => &message.content,
            None => &crate::vision::emoji::undress(&of.content),
        };
        Some(if codes {
            coded(text)
        } else {
            text.strip_legacy().plain()
        })
    }

    /// Takes the message `line` is of out of the chat.
    pub fn delete_at(&mut self, atlas: &HudAtlas, line: usize) {
        self.delete_at_with(&atlas.font, line);
    }
    pub(super) fn delete_at_with(&mut self, font: &crate::font::Font, line: usize) {
        let Some(id) = self.lines.get(line).map(|l| l.mark.id) else {
            return;
        };
        let gone = self.message_lines(line);
        let below = self.scroll.min(gone.end).saturating_sub(gone.start);
        self.messages.retain(|m| m.mark.id != id);
        self.rewrap(font);
        self.scroll_by(-(below as i32), true);
    }

    /// The heads of the messages in view.
    pub fn heads_in_view(&self, focused: bool) -> Vec<u128> {
        let in_view = self.lines.iter().skip(self.shown_scroll());
        let in_view = in_view.take(self.lines_per_page(focused));
        let mut heads: Vec<u128> = in_view.filter_map(|l| l.mark.head()).collect();
        heads.sort_unstable();
        heads.dedup();
        heads
    }

    /// Whether the head of the message that begins at `line` is left out: the message before it
    /// has the same one.
    fn repeated(&self, line: usize) -> bool {
        let heads = self.vision.as_ref().and_then(|v| v.look.heads);
        let owner = |i: usize| self.lines.get(i).and_then(|l| l.mark.owner);
        heads.is_some_and(|h| h.once) && owner(line).is_some() && owner(line) == owner(line + 1)
    }

    fn draw_head(&self, out: &mut Vec<GuiDraw>, line: usize, text_top: i32, opacity: f32) {
        let Some(state) = &self.vision else { return };
        let Some(heads) = state.look.heads else {
            return;
        };
        let Some(owner) = self.lines[line]
            .mark
            .head()
            .filter(|_| !self.repeated(line))
        else {
            return;
        };
        let face = state.faces.get(&owner);
        let skin = face.map_or_else(|| crate::tab_list::default_skin(owner), |f| &f.skin);
        let y = text_top - 1;
        let ink = hud_layout::white(opacity);
        if heads.centre {
            out.push(GuiDraw::Push(vec![PoseOp::Translate(0.0, 0.5)]));
        }
        let put = |out: &mut Vec<GuiDraw>, (x, y): (i32, i32), ink: u32| {
            crate::tab_list::face(out, skin, x, y, 8, true, false, ink);
            if heads.deep
                && let Some(hat) = out.pop()
            {
                let mid = ((x + 4) as f32, (y + 4) as f32);
                out.push(GuiDraw::Push(vec![
                    PoseOp::Translate(mid.0, mid.1),
                    PoseOp::Scale(1.125, 1.125),
                    PoseOp::Translate(-mid.0, -mid.1),
                ]));
                out.extend([hat, GuiDraw::Pop]);
            }
        };
        match heads.shade {
            Shade::Off => {}
            Shade::Detailed => put(out, (1, y + 1), darkened(ink)),
            Shade::Simple => {
                let average = face.map_or(0x7F_7F7F, |f| f.average) & 0xFF_FFFF;
                let ink = darkened(ink & 0xFF00_0000 | average);
                out.push(hud_layout::fill(1, y + 1, 9, y + 9, ink));
            }
        }
        put(out, (0, y), ink);
        if heads.centre {
            out.push(GuiDraw::Pop);
        }
    }

    /// A line's text as it is drawn, and its colour.
    fn worded(&self, line: &Line, opacity: f32) -> (Text, u32) {
        let look = self.vision.as_ref().map_or_else(Look::default, |v| v.look);
        let ink = look.mine.and_then(|m| m.ink).filter(|_| line.mark.own);
        let mut content = line.content.clone();
        if ink.is_some() {
            content = content.map_styles(|s| s.color = None);
        }
        let link = |s: &Style| matches!(s.click, Some(ClickEvent::OpenUrl(_)));
        if look.links && content.spans.iter().any(|s| link(&s.style)) {
            content = content.map_styles(|s| {
                if link(s) {
                    s.color = Some(0x55_55FF);
                    s.underlined = Some(true);
                }
            });
        }
        let ink = ink.unwrap_or(0xFF_FFFF) | 0xFF00_0000;
        (content, faded(ink, opacity))
    }

    /// [`Chat::layout`] in the player's look.
    pub(super) fn vision_layout(&self, height: i32, ticks: f32, focused: bool) -> Vec<GuiDraw> {
        let Some(state) = &self.vision else {
            return self.layout(height, ticks, focused);
        };
        let total = self.lines.len();
        if total == 0 {
            return Vec::new();
        }
        let (look, o) = (&state.look, &self.options);
        let scale = o.scale as f32;
        let max_width = self.strip() - PAST;
        let high = o.line_height();
        let bottom_to_text =
            (8.0 * (o.line_spacing + 1.0) - 4.0 * o.line_spacing + 0.5).floor() as i32;
        let text_opacity = o.opacity as f32 * 0.9 + 0.1;
        let scroll = self.shown_scroll();
        let visible = (total - scroll).min(self.lines_per_page(focused));
        let come_in = self.come_in();
        let newest = state.intro.map(|(id, _)| id).filter(|_| come_in < 1.0);
        let alpha_of = |line: &Line| {
            if focused {
                1.0
            } else {
                self.alpha(line, ticks)
            }
        };
        let over = self.pointed(height).filter(|_| focused);
        let lit = match (over, look.hover) {
            (Some(at), Some(_)) if at.button == Some(Press::Copy) && state.ctrl => {
                at.line..at.line + 1
            }
            (Some(at), Some(_)) => self.message_lines(at.line),
            _ => 0..0,
        };
        let mut out = vec![GuiDraw::Push(vec![
            PoseOp::Scale(scale, scale),
            PoseOp::Translate(4.0, self.slide()),
        ])];
        // From the top one down.
        let rows: Vec<_> = (0..visible)
            .rev()
            .map(|row| (row, row + scroll, &self.lines[row + scroll]))
            .map(|(row, i, line)| (row, i, line, alpha_of(line)))
            .filter(|(.., alpha)| *alpha > 1.0e-5)
            .collect();
        for (n, &(row, i, line, alpha)) in rows.iter().enumerate() {
            let top = self.row_top(height, row).0;
            let lit = lit.contains(&i);
            let own = look.mine.and_then(|m| m.back).filter(|_| line.mark.own);
            let back = own.unwrap_or(look.back[usize::from(!focused)]);
            let ink = match look.hover.filter(|_| lit) {
                Some(hover) => hover,
                None => faded(back, alpha * o.background_opacity as f32),
            };
            let past = if lit && look.extend {
                look.buttons_width()
            } else {
                0
            };
            let (x0, x1) = (-4, max_width + PAST + past);
            let round = |at_end: bool| if at_end { look.corners } else { 0.0 };
            let corners = [round(n == 0), round(row == 0)];
            out.push(if corners == [0.0; 2] {
                hud_layout::fill(x0, top, x1, top + high, ink)
            } else {
                let rect = [x0, top, x1, top + high].map(|v| v as f32);
                rounded(rect, corners, ink)
            });
        }
        for &(row, i, line, alpha) in &rows {
            let bottom = self.row_top(height, row).0 + high;
            let mut opacity = alpha * text_opacity;
            if newest == Some(line.mark.id) {
                opacity *= come_in;
            }
            let text_top = bottom - bottom_to_text;
            let (text, color) = self.worded(line, opacity);
            if color >> 24 != 0 {
                self.draw_head(&mut out, i, text_top, opacity);
                out.push(GuiDraw::Text {
                    text,
                    x: self.text_shift(line),
                    y: text_top,
                    color,
                    shadow: look.shadow,
                });
            }
            if let Some(tag) = line.tag.as_ref().filter(|_| !self.hide_indicator) {
                let color = hud_layout::as8(opacity) << 24 | tag.color & 0xFF_FFFF;
                out.push(hud_layout::fill(-4, bottom - high, -2, bottom, color));
            }
        }
        let chat_bottom = self.row_top(height, 0).0 + high;
        if focused && look.bar {
            self.scroll_bar(&mut out, (chat_bottom, max_width), rows.len());
        }
        if self.queue > 0 {
            out.push(hud_layout::fill(
                -2,
                chat_bottom,
                max_width + 4,
                chat_bottom + 9,
                hud_layout::as8(o.background_opacity as f32) << 24,
            ));
            out.push(GuiDraw::Text {
                text: queue_line(self.queue),
                x: 0,
                y: chat_bottom + 1,
                color: hud_layout::white(0.5 * text_opacity),
                shadow: look.shadow,
            });
        }
        out.push(GuiDraw::Pop);
        out
    }

    /// The lines of a picture: of the whole view, or of the message `line` is of. Oldest first.
    pub fn pictured(&self, line: Option<usize>) -> Vec<usize> {
        let view = self.scroll..(self.scroll + self.lines_per_page(true)).min(self.lines.len());
        line.map_or(view, |line| self.message_lines(line))
            .rev()
            .collect()
    }

    /// Draws `lines` one under the other from the top left: how, and how big that is. None when
    /// there is nothing on them.
    pub fn picture(
        &self,
        font: &crate::font::Font,
        lines: &[usize],
        how: Plate,
    ) -> Option<(Vec<GuiDraw>, [i32; 2])> {
        let lines: Vec<_> = lines
            .iter()
            .filter_map(|i| Some((*i, self.lines.get(*i)?)))
            .collect();
        let wide = lines
            .iter()
            .map(|(_, l)| self.text_shift(l) + hud_layout::width(font, &l.content));
        let wide = wide.max().filter(|w| *w > 0)?;
        let edge = i32::from(how.edge);
        let room = edge * 2 + i32::from(how.shadow);
        let size = [wide + room, lines.len() as i32 * 9 + room];
        let mut out = Vec::new();
        if let Some(back) = how.back {
            out.push(hud_layout::fill(0, 0, size[0], size[1], back));
        }
        out.push(GuiDraw::Push(vec![PoseOp::Translate(
            edge as f32,
            edge as f32,
        )]));
        for (row, (i, line)) in lines.into_iter().enumerate() {
            let y = row as i32 * 9 + 1;
            let x = self.text_shift(line);
            let (text, color) = self.worded(line, 1.0);
            let mut put = |text: Text, (x, y): (i32, i32), color: u32| {
                out.push(GuiDraw::Text {
                    text,
                    x,
                    y,
                    color,
                    shadow: how.shadow,
                });
            };
            if how.edge {
                let black = text.map_styles(|s| s.color = Some(0));
                for (dx, dy) in [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ] {
                    put(black.clone(), (x + dx, y + dy), 0xFF00_0000);
                }
            }
            put(text, (x, y), color);
            self.draw_head(&mut out, i, y, 1.0);
        }
        out.push(GuiDraw::Pop);
        Some((out, size))
    }
}

/// How a picture of the chat looks.
#[derive(Clone, Copy, Debug)]
pub struct Plate {
    pub shadow: bool,
    /// A black edge round the letters.
    pub edge: bool,
    pub back: Option<u32>,
}
