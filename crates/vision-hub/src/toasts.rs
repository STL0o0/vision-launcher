//! Notifications: they come in at the corner, and stay in a list behind the bell.
use crate::{
    canvas::{Align, HEADING, LABEL, Place, Rect, SMALL},
    theme::{MD, SM, fade},
    ui::{Ui, id},
    widgets::Look,
};
use std::collections::VecDeque;

const STAYS: f64 = 5.0;
const KEPT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Info,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub title: String,
    pub text: String,
    pub tone: Tone,
    n: u64,
    /// When it was first drawn.
    since: Option<f64>,
    seen: bool,
}

#[derive(Default)]
pub struct Toasts {
    all: VecDeque<Toast>,
    next: u64,
}

impl Toasts {
    pub fn say(&mut self, title: &str, text: &str) {
        self.push(title, text, Tone::Info);
    }
    pub fn warn(&mut self, title: &str, text: &str) {
        self.push(title, text, Tone::Warning);
    }
    fn push(&mut self, title: &str, text: &str, tone: Tone) {
        self.next += 1;
        self.all.push_front(Toast {
            title: title.into(),
            text: text.into(),
            tone,
            n: self.next,
            since: None,
            seen: false,
        });
        self.all.truncate(KEPT);
    }
    pub(crate) fn unread(&self) -> bool {
        self.all.iter().any(|t| !t.seen)
    }
    /// Whether any is on the screen.
    pub fn showing(&self, now: f64) -> bool {
        self.all
            .iter()
            .any(|t| t.since.is_none_or(|s| now - s < STAYS))
    }

    /// The ones that came in lately, up from the screen's lower right corner. `quiet` leaves them
    /// waiting.
    pub(crate) fn draw(&mut self, ui: &mut Ui, quiet: bool) {
        if quiet {
            return;
        }
        let now = ui.now;
        let screen = (ui.c.batch.width, ui.c.batch.height);
        let (right, mut bottom) = Place::to_design(&ui.c.place, screen);
        bottom -= 20.0;
        for toast in &mut self.all {
            let since = *toast.since.get_or_insert(now);
            let age = now - since;
            if age >= STAYS {
                continue;
            }
            let (w, room) = (320.0, 262.0);
            let lines = ui.c.wrap(&toast.text, room, SMALL);
            let h =
                40.0 + lines.len() as f32 * 16.0 + if toast.text.is_empty() { 0.0 } else { 6.0 };
            let come = ui.ease_from(id(("toast", toast.n)), 0.0, 1.0, 0.25);
            let go = ((STAYS - age) / 0.25).clamp(0.0, 1.0) as f32;
            let t = come.min(go);
            let rect = [right - 20.0 - w * t - 20.0 * (t - 1.0), bottom - h, w, h];
            ui.above(rect, |ui| {
                ui.faded(t, |ui| {
                    ui.sheet(rect);
                    let part = (1.0 - age / STAYS) as f32;
                    let line = [rect[0] + MD, rect[1] + h - 3.0, (w - 2.0 * MD) * part, 2.0];
                    ui.c.rect(line, 1.0, ink(ui, toast.tone));
                    say(ui, toast, &lines, rect);
                });
            });
            bottom -= (h + 10.0) * t;
        }
    }

    /// Every one kept, for the bell.
    pub(crate) fn list(&mut self, ui: &mut Ui, rect: Rect) {
        let [x, y, w, h] = rect;
        ui.text(
            "Notifications",
            (x + 16.0, y + 25.0),
            HEADING,
            Align::Left,
            ui.t.text,
        );
        let clear = [x + w - 82.0, y + 11.0, 70.0, 28.0];
        let some = !self.all.is_empty();
        if ui.button(id("clear toasts"), clear, "Clear", None, Look::Ghost, some) {
            self.all.clear();
        }
        let area = [x + 8.0, y + 48.0, w - 16.0, h - 56.0];
        if self.all.is_empty() {
            ui.empty(area, "bell", "Nothing new.");
            return;
        }
        ui.scroll(id("toast list"), area, |ui, top| {
            let mut at = top;
            for toast in &mut self.all {
                toast.seen = true;
                let lines = ui.c.wrap(&toast.text, w - 80.0, SMALL);
                let h = 40.0 + lines.len() as f32 * 16.0;
                let rect = [area[0], at, area[2], h];
                ui.c.rect(rect, SM, fade(ui.t.text, 0.04));
                say(ui, toast, &lines, rect);
                at += h + 6.0;
            }
            at
        });
    }
}

fn ink(ui: &Ui, tone: Tone) -> u32 {
    match tone {
        Tone::Info => ui.t.accent,
        Tone::Warning => ui.t.warning,
    }
}

fn say(ui: &mut Ui, toast: &Toast, lines: &[String], [x, y, w, _]: Rect) {
    let icon = if toast.tone == Tone::Info {
        "info"
    } else {
        "warning"
    };
    let ink = ink(ui, toast.tone);
    ui.c.icon(icon, (x + 24.0, y + 20.0), 18.0, ink);
    let title = ui.c.fit(&toast.title, w - 58.0, LABEL);
    ui.text(&title, (x + 42.0, y + 20.0), LABEL, Align::Left, ui.t.text);
    for (i, line) in lines.iter().enumerate() {
        let at = (x + 42.0, y + 40.0 + i as f32 * 16.0);
        ui.text(line, at, SMALL, Align::Left, ui.t.muted);
    }
}
