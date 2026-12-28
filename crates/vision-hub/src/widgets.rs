//! The controls, in the sizes and shapes of OneConfig's component kit.
use crate::{
    canvas::{Align, BODY, CAPTION, LABEL, Rect, SMALL, Type, blend, inset},
    edit::{Edit, Outcome},
    theme::{MD, SM, XS, fade},
    ui::{Id, Mouse, SLOW, Sound, Touch, Ui, id},
};
use vision_config::option::Range;

/// How high most controls are.
pub const SMALL_H: f32 = 32.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// On the accent.
    Primary,
    /// On the theme's control colour, with a border.
    Plain,
    /// Only a wash on hover.
    Ghost,
    Danger,
}

impl Ui<'_> {
    /// The face of a control: its colour, border and hover wash.
    pub fn face(&mut self, rect: Rect, radius: f32, fill: u32, hover: f32) {
        self.c.rect(rect, radius, fill);
        if hover > 0.0 {
            self.c.rect(rect, radius, fade(self.t.text, 0.08 * hover));
        }
        self.c.border(rect, radius, self.t.border);
    }

    pub fn button(
        &mut self,
        of: Id,
        rect: Rect,
        label: &str,
        icon: Option<&str>,
        look: Look,
        on: bool,
    ) -> bool {
        let touch = if on {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let lit = self.flag(id((of, "lit")), touch.over);
        let ink = match look {
            Look::Primary => {
                self.c.rect(rect, SM, self.t.accent);
                self.c.rect(rect, SM, fade(self.t.on_accent, 0.12 * lit));
                self.t.on_accent
            }
            Look::Danger => {
                self.c
                    .rect(rect, SM, fade(self.t.danger, 0.16 + 0.14 * lit));
                self.c.border(rect, SM, fade(self.t.danger, 0.5));
                self.t.danger
            }
            Look::Plain => {
                self.face(rect, SM, self.t.control, lit);
                self.t.text
            }
            Look::Ghost => {
                self.c.rect(rect, SM, fade(self.t.text, 0.1 * lit));
                blend(self.t.muted, self.t.text, lit)
            }
        };
        let ink = fade(ink, if on { 1.0 } else { 0.4 });
        let mid = rect[1] + rect[3] / 2.0;
        let gap = if icon.is_some() && !label.is_empty() {
            24.0
        } else {
            0.0
        };
        let text = self.c.width(label, LABEL);
        let left = rect[0] + (rect[2] - text - gap) / 2.0;
        if let Some(icon) = icon {
            let x = if label.is_empty() {
                rect[0] + rect[2] / 2.0
            } else {
                left + 8.0
            };
            self.c.icon(icon, (x, mid), 16.0, ink);
        }
        self.text(label, (left + gap, mid), LABEL, Align::Left, ink);
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    /// As wide as its words need.
    pub fn button_width(&self, label: &str, icon: bool) -> f32 {
        let gap = if icon { 24.0 } else { 0.0 };
        self.c.width(label, LABEL).ceil() + gap + 28.0
    }

    /// A square button with only an icon; `tip` says what it does.
    pub fn icon_button(
        &mut self,
        of: Id,
        rect: Rect,
        icon: &str,
        size: f32,
        tip: &str,
        on: bool,
    ) -> bool {
        let touch = if on {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let lit = self.flag(id((of, "lit")), touch.over);
        self.c.rect(rect, XS, fade(self.t.text, 0.1 * lit));
        let ink = fade(
            blend(self.t.muted, self.t.text, lit),
            if on { 1.0 } else { 0.35 },
        );
        self.c.icon(
            icon,
            (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0),
            size,
            ink,
        );
        if !tip.is_empty() {
            self.tip(rect, tip);
        }
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    /// 42 by 21 with its top left at `at`. The new state when it was pressed.
    pub fn switch(&mut self, of: Id, at: (f32, f32), on: bool, enabled: bool) -> Option<bool> {
        let rect = [at.0, at.1, 42.0, 21.0];
        let touch = if enabled {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let t = self.flag(of, on);
        let lit = self.flag(id((of, "lit")), touch.over);
        self.c
            .rect(rect, 10.5, blend(self.t.track, self.t.accent, t));
        self.c.rect(rect, 10.5, fade(self.t.on_accent, 0.08 * lit));
        let stretch = if touch.held { 2.0 } else { 0.0 };
        let thumb = [
            at.0 + 3.0 + (21.0 - stretch) * t,
            at.1 + 3.0,
            15.0 + stretch,
            15.0,
        ];
        self.c
            .rect(thumb, 7.5, blend(self.t.thumb, self.t.on_accent, t));
        if touch.clicked {
            self.mem.sound(if on { Sound::Off } else { Sound::On });
            return Some(!on);
        }
        None
    }

    pub fn checkbox(&mut self, of: Id, at: (f32, f32), on: bool, enabled: bool) -> Option<bool> {
        let rect = [at.0, at.1, 24.0, 24.0];
        let touch = if enabled {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let t = self.flag(of, on);
        let lit = self.flag(id((of, "lit")), touch.over);
        self.face(rect, XS, blend(self.t.control, self.t.accent, t), lit);
        self.c.icon(
            "tick",
            (at.0 + 12.0, at.1 + 12.0),
            14.0,
            fade(self.t.on_accent, t),
        );
        if touch.clicked {
            self.mem.sound(if on { Sound::Off } else { Sound::On });
            return Some(!on);
        }
        None
    }

    /// A rail with one thumb for each of `values`. The thumb moved and its new value.
    pub fn slider(
        &mut self,
        of: Id,
        rect: Rect,
        values: &[f64],
        range: &Range,
        enabled: bool,
    ) -> Option<(usize, f64)> {
        const THUMB: f32 = 19.0;
        let [x, y, w, h] = rect;
        let mid = y + h / 2.0;
        let (left, run) = (x + THUMB / 2.0, w - THUMB);
        let span = (range.max - range.min).max(f64::MIN_POSITIVE);
        let part = |v: f64| ((v - range.min) / span).clamp(0.0, 1.0) as f32;
        let mut moved = None;
        if enabled {
            // The nearest thumb takes the press and keeps it.
            let near = (0..values.len())
                .min_by(|a, b| {
                    let far = |i: usize| (left + part(values[i]) * run - self.mouse.0).abs();
                    far(*a).total_cmp(&far(*b))
                })
                .unwrap_or(0);
            if self.pressed(Mouse::Left) && self.over(rect) {
                self.mem.held = Some(id((of, near)));
            }
            for (i, old) in values.iter().enumerate() {
                if self.mem.held == Some(id((of, i))) {
                    let at = f64::from(((self.mouse.0 - left) / run).clamp(0.0, 1.0));
                    let new = range.snap(range.min + at * span);
                    if new != *old {
                        self.slide_sound();
                        moved = Some((i, new));
                    }
                }
            }
        }
        let holding = (0..values.len()).any(|i| self.mem.held == Some(id((of, i))));
        let hover = enabled && (self.over(rect) || holding);
        let lit = self.flag(id((of, "lit")), hover);
        self.c.rect([x, mid - 2.5, w, 5.0], 2.5, self.t.track);
        // Marks for a few steps, as many as can be told apart.
        let steps = if range.step > 0.0 {
            (span / range.step).round()
        } else {
            0.0
        };
        if (2.0..=12.0).contains(&steps) {
            for i in 0..=steps as u32 {
                let at = left + run * i as f32 / steps as f32;
                self.c
                    .rect([at - 1.0, mid - 6.0, 2.0, 12.0], 1.0, self.t.track);
            }
        }
        let mut at: Vec<f32> = Vec::with_capacity(values.len());
        for (i, v) in values.iter().enumerate() {
            let v = moved.filter(|m| m.0 == i).map_or(*v, |m| m.1);
            let to = part(v);
            at.push(
                left + run
                    * if holding {
                        to
                    } else {
                        self.ease(id((of, i, "at")), to, 0.1)
                    },
            );
        }
        let from = if at.len() > 1 { at[0] } else { x };
        if let Some(&to) = at.last() {
            self.c.rect(
                [from, mid - 2.5, (to - from).max(0.0), 5.0],
                2.5,
                self.t.accent,
            );
        }
        for &cx in &at {
            self.c.circle(
                (cx, mid),
                THUMB / 2.0 + 3.0 * lit,
                fade(self.t.accent, 0.25 * lit),
            );
            self.c.circle((cx, mid), THUMB / 2.0, self.t.thumb);
            self.c.circle((cx, mid), THUMB / 2.0 - 5.5, self.t.accent);
        }
        moved
    }

    /// A field to type in. `value` is what it shows while it isn't typed in.
    pub fn field(
        &mut self,
        of: Id,
        rect: Rect,
        value: &str,
        hint: &str,
        look: Field,
        enabled: bool,
    ) -> (Outcome, String) {
        let kind = BODY;
        let [x, y, w, h] = rect;
        let lead = if look.icon.is_some() { 34.0 } else { 12.0 };
        let inner = [x + lead, y, w - lead - 12.0, h];
        let touch = if enabled {
            self.touch(of, rect)
        } else {
            Touch::default()
        };
        let shown = |s: &str| {
            if look.secret {
                "•".repeat(s.chars().count())
            } else {
                s.to_owned()
            }
        };
        let focused = self.mem.edit.as_ref().is_some_and(|e| e.id == of);
        if touch.held && self.pressed(Mouse::Left) {
            if !focused {
                self.mem.edit = Some(Edit::new(of, value, self.now));
            }
            // Where in the text the mouse is.
            if let Some(mut edit) = self.mem.edit.take() {
                let to = self.place_at(&edit, inner, &shown, kind);
                edit.caret = to;
                edit.anchor = to;
                edit.touched = self.now;
                self.mem.edit = Some(edit);
            }
        } else if touch.held
            && focused
            && self.mouse != self.mem.held_at
            && let Some(mut edit) = self.mem.edit.take()
        {
            edit.caret = self.place_at(&edit, inner, &shown, kind);
            self.mem.edit = Some(edit);
        }
        let mut out = Outcome::default();
        let mut text = value.to_owned();
        let mut edit = self.mem.edit.take_if(|e| e.id == of);
        if let Some(edit) = &mut edit {
            // The value was changed elsewhere, or not taken as it was typed.
            if edit.text != value && !look.keeps {
                edit.text = value.into();
                edit.caret = edit.caret.min(value.len());
                while !value.is_char_boundary(edit.caret) {
                    edit.caret -= 1;
                }
                edit.anchor = edit.caret;
            }
            out = edit.answer(&mut self.events, self.host.clipboard(), self.now);
            text.clone_from(&edit.text);
        }
        let focus = self.flag(id((of, "focus")), edit.is_some());
        let lit = self.flag(id((of, "lit")), touch.over);
        self.c.rect(rect, SM, self.t.control);
        self.c.rect(rect, SM, fade(self.t.text, 0.05 * lit));
        let line = if look.bad {
            self.t.danger
        } else {
            self.t.accent
        };
        let line = blend(self.t.border, line, if look.bad { 1.0 } else { focus });
        self.c.border(rect, SM, line);
        let mid = y + h / 2.0;
        if let Some(icon) = look.icon {
            self.c.icon(icon, (x + 18.0, mid), 16.0, self.t.muted);
        }
        let see = shown(&text);
        self.clip(inner, |ui| {
            let Some(edit) = &mut edit else {
                let (words, ink) = if see.is_empty() {
                    (hint, ui.t.muted)
                } else {
                    (see.as_str(), ui.t.text)
                };
                let words = ui.c.fit(words, inner[2], kind);
                ui.text(&words, (inner[0], mid), kind, Align::Left, ink);
                return;
            };
            let place = |ui: &Ui, at: usize| ui.c.width(&shown(&edit.text[..at]), kind);
            let caret = place(ui, edit.caret);
            let full = ui.c.width(&see, kind);
            edit.shift = edit
                .shift
                .clamp((caret - inner[2] + 2.0).max(0.0), caret.max(0.0));
            edit.shift = edit.shift.min((full - inner[2] + 2.0).max(0.0));
            let left = inner[0] - edit.shift;
            let range = edit.selection();
            if !range.is_empty() {
                let (from, to) = (place(ui, range.start), place(ui, range.end));
                let mark = [left + from, mid - 9.0, to - from, 18.0];
                ui.c.rect(mark, 2.0, fade(ui.t.accent, 0.45));
            }
            if see.is_empty() {
                ui.text(hint, (left, mid), kind, Align::Left, fade(ui.t.muted, 0.7));
            }
            ui.text(&see, (left, mid), kind, Align::Left, ui.t.text);
            if (ui.now - edit.touched) % 1.06 < 0.53 {
                ui.c.rect([left + caret, mid - 9.0, 1.5, 18.0], 0.0, ui.t.text);
            }
        });
        if let Some(edit) = edit
            && !(out.left || out.entered && !look.stays)
        {
            self.mem.edit = Some(edit);
        }
        (out, text)
    }

    fn place_at(
        &self,
        edit: &Edit,
        inner: Rect,
        shown: &impl Fn(&str) -> String,
        kind: Type,
    ) -> usize {
        let x = self.mouse.0 - inner[0] + edit.shift;
        let mut best = (f32::MAX, 0);
        let ends = edit
            .text
            .char_indices()
            .map(|(i, _)| i)
            .chain([edit.text.len()]);
        for at in ends {
            let far = (self.c.width(&shown(&edit.text[..at]), kind) - x).abs();
            if far < best.0 {
                best = (far, at);
            }
        }
        best.1
    }

    /// Puts the caret in the field `of`.
    pub fn focus(&mut self, of: Id, value: &str) {
        let mut edit = Edit::new(of, value, self.now);
        edit.select_all();
        self.mem.edit = Some(edit);
    }

    /// Tabs with counts under the page's title. The one pressed.
    pub fn tabs<'t>(
        &mut self,
        of: Id,
        at: (f32, f32),
        tabs: impl IntoIterator<Item = (&'t str, Option<usize>)>,
        open: usize,
    ) -> Option<usize> {
        let (mut x, y) = at;
        let mut out = None;
        for (i, (label, count)) in tabs.into_iter().enumerate() {
            let text = self.c.width(label, LABEL);
            let count = count.map(|n| n.to_string());
            let extra = count.as_ref().map_or(0.0, |n| self.c.width(n, SMALL) + 8.0);
            let rect = [x, y, text + extra + 24.0, SMALL_H];
            let touch = self.touch(id((of, i)), rect);
            let on = self.flag(id((of, i, "on")), i == open);
            let lit = self.flag(id((of, i, "lit")), touch.over);
            self.c.rect(rect, SM, blend(self.t.chip, self.t.accent, on));
            self.c
                .rect(rect, SM, fade(self.t.text, 0.08 * lit * (1.0 - on)));
            let mid = y + SMALL_H / 2.0;
            let ink = blend(self.t.text, self.t.on_accent, on);
            self.text(label, (x + 12.0, mid), LABEL, Align::Left, ink);
            if let Some(n) = count {
                let ink = blend(self.t.muted, self.t.on_accent, on);
                self.text(
                    &n,
                    (x + 20.0 + text, mid),
                    SMALL,
                    Align::Left,
                    fade(ink, 0.8),
                );
            }
            if touch.clicked && i != open {
                self.mem.sound(Sound::Click);
                out = Some(i);
            }
            x += rect[2] + 8.0;
        }
        out
    }

    /// One of a few choices side by side, a pill moving to the one picked.
    pub fn segments(
        &mut self,
        of: Id,
        rect: Rect,
        labels: &[&str],
        picked: usize,
        enabled: bool,
    ) -> Option<usize> {
        let [x, y, w, h] = rect;
        let each = (w - 6.0) / labels.len().max(1) as f32;
        self.face(rect, SM, self.t.control, 0.0);
        let at = self.ease(id((of, "at")), picked as f32, SLOW);
        self.c.rect(
            [x + 3.0 + each * at, y + 3.0, each, h - 6.0],
            XS,
            self.t.accent,
        );
        let mut out = None;
        for (i, label) in labels.iter().enumerate() {
            let cell = [x + 3.0 + each * i as f32, y + 3.0, each, h - 6.0];
            let touch = if enabled {
                self.touch(id((of, i)), cell)
            } else {
                Touch::default()
            };
            let on = self.flag(id((of, i, "on")), i == picked);
            let lit = self.flag(id((of, i, "lit")), touch.over);
            let ink = blend(blend(self.t.muted, self.t.text, lit), self.t.on_accent, on);
            let words = self.c.fit(label, each - 6.0, SMALL);
            self.text(
                &words,
                (cell[0] + each / 2.0, y + h / 2.0),
                SMALL,
                Align::Centre,
                ink,
            );
            if touch.clicked && i != picked {
                self.mem.sound(Sound::Click);
                out = Some(i);
            }
        }
        out
    }

    /// A page with nothing on it.
    pub fn empty(&mut self, rect: Rect, icon: &str, text: &str) {
        let (x, y) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        self.c
            .icon(icon, (x, y - 22.0), 40.0, fade(self.t.muted, 0.7));
        self.text(text, (x, y + 18.0), BODY, Align::Centre, self.t.muted);
    }

    /// A key's name in a small box; its width. `at` is its left and middle.
    pub fn key_hint(&mut self, label: &str, at: (f32, f32), align: Align) -> f32 {
        let w = self.c.width(label, CAPTION) + 12.0;
        let x = if align == Align::Right {
            at.0 - w
        } else {
            at.0
        };
        let rect = [x, at.1 - 9.0, w, 18.0];
        self.c.rect(rect, 5.0, fade(self.t.text, 0.08));
        self.c.border(rect, 5.0, self.t.border);
        self.text(
            label,
            (x + w / 2.0, at.1),
            CAPTION,
            Align::Centre,
            self.t.muted,
        );
        w
    }

    /// The panel of a popup, risen over the page.
    pub fn sheet(&mut self, rect: Rect) {
        for i in 1..=6 {
            let by = i as f32 * 3.0;
            self.c.rect(
                inset([rect[0], rect[1] + 4.0, rect[2], rect[3]], -by),
                MD + by,
                0x0A00_0000,
            );
        }
        self.c.rect(rect, MD, self.t.popup);
        self.c.border(rect, MD, self.t.border);
    }
}

/// What sets one field apart from another.
#[derive(Clone, Copy, Debug, Default)]
pub struct Field {
    pub icon: Option<&'static str>,
    pub secret: bool,
    pub bad: bool,
    /// Its text is its own until it is entered: `value` doesn't follow what is typed.
    pub keeps: bool,
    /// Entering leaves it focused.
    pub stays: bool,
}
