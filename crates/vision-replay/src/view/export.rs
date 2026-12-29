//! The export page's settings.
use super::*;
use crate::{
    settings::{EXPORT_OPTIONS, MORE_OPTIONS, settle, supported},
    timeline::{
        MAX_FRAME_RATE, MIN_FRAME_RATE, SMOOTH_FRAME_RATE, clamp_frame_rate, export_range,
        frame_size,
    },
};
use vision_config::{Kind, Module as _, Value, option::Range};

const SHAPES: [(&str, i32, i32); 4] = [
    ("Wide", 16, 9),
    ("Vertical", 9, 16),
    ("Square", 1, 1),
    ("Classic", 4, 3),
];
const SIZES: [(i32, &str); 3] = [(1080, "1080p"), (1440, "1440p"), (2160, "4K")];

impl Studio {
    pub(super) fn video(&mut self, ui: &mut Ui, [x, y, w, h]: Rect) {
        let problem = Self::problem();
        self.more |= problem.is_some();
        let r = REPLAY.get();
        let text = problem.clone().unwrap_or_else(|| {
            let range = export_range(&self.desk.project);
            format!(
                "{} × {}, {} long",
                r.width,
                r.height,
                format_time(range.end - range.start)
            )
        });
        let lines = ui.c.wrap(&text, w, SMALL).len() as f32;
        let foot = 16.0 + lines * 16.0 + SMALL_H + 4.0;
        let page = [x, y, w + 8.0, h - foot];
        ui.scroll(id("video"), page, |ui, top| self.settings(ui, (x, top), w));
        let ink = if problem.is_some() {
            ui.t.danger
        } else {
            ui.t.muted
        };
        words(ui, &text, (x, y + h - foot + 8.0), w, ink);
        let rect = [x, y + h - SMALL_H - 4.0, w, SMALL_H + 4.0];
        let on = problem.is_none() && !self.desk.clips().is_empty();
        if ui.button(
            id("export video"),
            rect,
            "Export video",
            None,
            Look::Primary,
            on,
        ) {
            self.export_now();
        }
    }

    fn settings(&mut self, ui: &mut Ui, (x, top): (f32, f32), w: f32) -> f32 {
        let r = REPLAY.get();
        let (width, height) = (r.width as i32, r.height as i32);
        let short = width.min(height).max(2);
        let set = |(w, h): (i32, i32)| {
            REPLAY.change(|r| (r.width, r.height) = (w as f32, h as f32));
        };
        let mut shapes: Vec<(String, (i32, i32))> = SHAPES
            .iter()
            .map(|(_, w, h)| (format!("{w}:{h}"), frame_size(*w, *h, short)))
            .collect();
        let recorded = self.desk.clips().iter().find_map(|c| {
            let [w, h] = self.desk.info(c)?.window?;
            (w > 0 && h > 0).then_some((w as i32, h as i32))
        });
        if let Some((w, h)) = recorded {
            shapes.push(("Original".into(), frame_size(w, h, short)));
        }
        let mut y = heading(ui, "Aspect ratio", (x, top - 8.0));
        let labels: Vec<&str> = shapes.iter().map(|s| s.0.as_str()).collect();
        let picked = shapes.iter().position(|s| s.1 == (width, height));
        let (pressed, end) = chips(ui, id("shape"), (x, y), w, &labels, picked);
        if let Some(i) = pressed {
            set(shapes[i].1);
        }
        y = heading(ui, "Size", (x, end));
        let labels = SIZES.map(|s| s.1);
        let picked = SIZES.iter().position(|s| s.0 == short);
        let (pressed, end) = chips(ui, id("size"), (x, y), w, &labels, picked);
        if let Some(i) = pressed {
            set(frame_size(width, height, SIZES[i].0));
        }
        y = heading(ui, "Frame rate", (x, end));
        let range = Range {
            step: 1.0,
            unit: " fps",
            ..Range::new(f64::from(MIN_FRAME_RATE), f64::from(MAX_FRAME_RATE))
        };
        let cell = [x, y, 120.0, SMALL_H];
        let fps = r.frame_rate() as i32;
        if let Some(new) = inspector::number(ui, id("fps"), cell, &range, f64::from(fps)) {
            REPLAY.change(|r| r.fps = clamp_frame_rate(new.round() as i32) as f32);
        }
        if fps <= SMOOTH_FRAME_RATE {
            let text = format!("At least {MIN_FRAME_RATE}");
            let at = (x + 130.0, y + SMALL_H / 2.0);
            ui.text(&text, at, CAPTION, Align::Left, ui.t.muted);
        }
        y += SMALL_H + 6.0;
        if fps > SMOOTH_FRAME_RATE {
            let text = format!(
                "Above {SMOOTH_FRAME_RATE} fps exports slowly and most players drop the extra frames"
            );
            y = words(ui, &text, (x, y), w, ui.t.danger) + 6.0;
        }
        for key in EXPORT_OPTIONS {
            y = self.setting(ui, (x, y), w, key);
        }
        let rect = [x, y + 4.0, w, SMALL_H];
        let icon = if self.more { "up" } else { "down" };
        let of = id("more settings");
        if ui.button(of, rect, "More settings", Some(icon), Look::Ghost, true) {
            self.more = !self.more;
        }
        y += SMALL_H + 10.0;
        if self.more {
            for key in MORE_OPTIONS {
                y = self.setting(ui, (x, y), w, key);
            }
        }
        y
    }

    /// One of Replay's own options; where it ends.
    fn setting(&mut self, ui: &mut Ui, (x, y): (f32, f32), w: f32, key: &str) -> f32 {
        let (Some(option), Some(value)) = (REPLAY.option(key), REPLAY.value(key)) else {
            return y;
        };
        let of = id(("setting", key));
        let title = |ui: &mut Ui, y: f32, w: f32| {
            ui.text_in(option.title, (x, y), w, LABEL, ui.t.text);
        };
        let about = |ui: &mut Ui, y: f32| {
            if option.about.is_empty() {
                y
            } else {
                words(ui, option.about, (x, y), w, ui.t.muted)
            }
        };
        let write = |value: Value| {
            REPLAY.set(option.key, value);
            settle(option.key);
        };
        if let Kind::Switch = option.kind {
            title(ui, y + 14.0, w - 52.0);
            let on = value.as_bool() == Some(true);
            if let Some(on) = ui.switch(of, (x + w - 42.0, y + 3.5), on, true) {
                write(Value::Bool(on));
            }
            return about(ui, y + 28.0) + 10.0;
        }
        title(ui, y + 10.0, w);
        let rect = [x, y + 24.0, w, SMALL_H];
        match &option.kind {
            Kind::Dropdown(choices) => {
                let now = vision_hub::options::place_of(choices, &value);
                let label = now.map_or("", |i| choices[i].1);
                if self.select(ui, of, rect, label) {
                    let works = supported();
                    let there = |name: &str| {
                        option.key != "encoder"
                            || works.is_empty()
                            || works.iter().any(|e| e.id() == name)
                    };
                    let all = choices.iter().enumerate().filter(|(_, c)| there(c.0));
                    let line = |(i, c): (usize, &(&'static str, &'static str))| {
                        Line::choice(c.1, now == Some(i), Act::Set(option.key, c.0))
                    };
                    self.open_popup(of, rect, all.map(line).collect());
                }
            }
            Kind::Number(range) => {
                let value = value.as_number().unwrap_or_default();
                if let Some(new) = inspector::number(ui, of, rect, range, value) {
                    write(Value::Number(range.snap(new)));
                }
            }
            Kind::Text { .. } => {
                let text = value.as_text().unwrap_or_default().to_owned();
                let (out, text) = ui.field(of, rect, &text, "", Field::default(), true);
                if out.changed {
                    write(Value::Text(text));
                }
            }
            _ => {}
        }
        about(ui, y + 24.0 + SMALL_H + 6.0) + 12.0
    }
}
