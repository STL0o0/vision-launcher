//! What is selected, on the right.
use super::*;
use crate::{
    camera::{CameraEase, KeyEase, MAX_FOV, MIN_FOV, Pose},
    desk::Selected,
    timeline::{DEFAULT_TITLE_HEIGHT, SPEEDS, TITLE_HEIGHTS, Title, TitleBackground, format_speed},
};
use vision_config::option::Range;

const FADES: [(i32, &str); 4] = [(0, "Off"), (10, "0.5s"), (20, "1s"), (40, "2s")];
const MOST_LETTERS: usize = 80;
const FAR: f64 = 30_000_000.0;
const COLOURS: [(u32, &str); 9] = [
    (0xFFFF_FFFF, "White"),
    (0xFFFF_FF55, "Yellow"),
    (0xFFFF_AA00, "Gold"),
    (0xFFFF_5555, "Red"),
    (0xFF55_FF55, "Green"),
    (0xFF55_FFFF, "Aqua"),
    (0xFF55_55FF, "Blue"),
    (0xFFFF_55FF, "Pink"),
    (0xFF00_0000, "Black"),
];

/// Chips under a heading. The one pressed, and where they end.
fn choices(
    ui: &mut Ui,
    title: &str,
    at: (f32, f32),
    w: f32,
    labels: &[&str],
    picked: Option<usize>,
) -> (Option<usize>, f32) {
    let y = heading(ui, title, at);
    chips(ui, id(("inspect", title)), (at.0, y), w, labels, picked)
}

impl Studio {
    pub(super) fn inspecting(&self) -> bool {
        match &self.desk.selected {
            Selected::Nothing => false,
            Selected::Clips(_) => self.desk.clip().is_some(),
            Selected::Title(i) => *i < self.desk.project.titles.len(),
            Selected::Key(at) => self.desk.key(*at).is_some(),
        }
    }

    pub(super) fn inspector(&mut self, ui: &mut Ui, area: Rect) {
        let [x, y, w, h] = area;
        let selected = self.desk.selected.clone();
        let title = match &selected {
            Selected::Clips(_) => match self.desk.clip() {
                Some(i) if i < self.desk.clips().len() => self.desk.clip_label(i),
                _ => return,
            },
            Selected::Title(_) => "Title".into(),
            Selected::Key(_) => "Camera keyframe".into(),
            Selected::Nothing => return,
        };
        ui.text_in(&title, (x, y + 12.0), w - 36.0, HEADING, ui.t.text);
        if Self::icon(
            ui,
            "inspector",
            (x + w - 26.0, y - 2.0),
            "close",
            "Close",
            true,
        ) {
            self.desk.selected = Selected::Nothing;
            return;
        }
        let page = [x, y + 34.0, w + 8.0, h - 34.0];
        ui.scroll(id("inspector"), page, |ui, top| {
            let end = match selected {
                Selected::Clips(_) => self.clip_page(ui, (x, top), w),
                Selected::Title(i) => self.title_page(ui, (x, top), w, i),
                Selected::Key(at) => self.key_page(ui, (x, top), w, at),
                Selected::Nothing => top,
            };
            end + 12.0
        });
    }

    fn clip_page(&mut self, ui: &mut Ui, (x, top): (f32, f32), w: f32) -> f32 {
        let Some(index) = self.desk.clip() else {
            return top;
        };
        let Some(clip) = self.desk.clips().get(index).cloned() else {
            return top;
        };
        let long = format!("{} long", format_timecode(clip.duration()));
        ui.text(&long, (x, top + 8.0), SMALL, Align::Left, ui.t.muted);
        let mut y = top + 14.0;
        let speeds = SPEEDS.map(format_speed);
        let labels = speeds.each_ref().map(String::as_str);
        let at = SPEEDS.iter().position(|s| *s == clip.speed);
        let (pressed, end) = choices(ui, "Speed", (x, y), w, &labels, at);
        if let Some(i) = pressed {
            self.desk.change_clip(index, |c| c.speed = SPEEDS[i]);
        }
        y = end;
        let labels = FADES.map(|f| f.1);
        let place = |ticks: i32| FADES.iter().position(|f| f.0 == ticks);
        let (pressed, end) = choices(ui, "Fade in", (x, y), w, &labels, place(clip.fade_in));
        if let Some(i) = pressed {
            self.desk.change_clip(index, |c| c.fade_in = FADES[i].0);
        }
        y = end;
        let (pressed, end) = choices(ui, "Fade out", (x, y), w, &labels, place(clip.fade_out));
        if let Some(i) = pressed {
            self.desk.change_clip(index, |c| c.fade_out = FADES[i].0);
        }
        y = end;
        if index + 1 < self.desk.clips().len() {
            let title = "Blend into the next clip";
            let (pressed, end) = choices(ui, title, (x, y), w, &labels, place(clip.crossfade));
            if let Some(i) = pressed {
                self.desk.change_clip(index, |c| c.crossfade = FADES[i].0);
            }
            y = end;
        }
        y = heading(ui, "Camera", (x, y));
        let text = match clip.shown_camera().count() {
            0 => {
                "Shows what the player saw. Press F to fly the camera and I to save a keyframe. Press I without flying to switch back to the player's view.".to_owned()
            }
            1 => {
                "Holds 1 keyframe for the whole clip. Add another to move the camera.".to_owned()
            }
            n => format!("Follows a path through {n} keyframes."),
        };
        y = words(ui, &text, (x, y), w, ui.t.muted) + 6.0;
        if !clip.camera.is_empty() {
            let labels = CameraEase::ALL.map(CameraEase::label);
            let picked = CameraEase::ALL.iter().position(|e| *e == clip.camera_ease);
            let of = id("camera ease");
            let (pressed, end) = chips(ui, of, (x, y), w, &labels, picked);
            if let Some(i) = pressed {
                let ease = CameraEase::ALL[i];
                self.desk.change_clip(index, |c| c.camera_ease = ease);
            }
            let rect = [x, end + 6.0, w, SMALL_H];
            let label = "Use the player's view";
            if ui.button(id(label), rect, label, Some("eye"), Look::Plain, true) {
                self.desk.clear_camera(index);
            }
            y = end + 6.0 + SMALL_H;
        }
        if REPLAY.get().blur {
            let picked = Some(usize::from(clip.skip_blur));
            let (pressed, end) = choices(ui, "Motion blur", (x, y), w, &["On", "Off"], picked);
            if let Some(i) = pressed {
                self.desk.change_clip(index, |c| c.skip_blur = i == 1);
            }
            y = end;
        }
        y += 16.0;
        let wide = (w - GAP) / 2.0;
        let rect = [x, y, wide, SMALL_H];
        let icon = Some("copy-plus");
        if ui.button(id("duplicate"), rect, "Duplicate", icon, Look::Plain, true) {
            self.desk.duplicate(index);
        }
        self.delete_button(ui, [x + wide + GAP, y, wide, SMALL_H]);
        y + SMALL_H
    }

    fn delete_button(&mut self, ui: &mut Ui, rect: Rect) {
        let icon = Some("trash");
        if ui.button(id("delete it"), rect, "Delete", icon, Look::Plain, true) {
            self.desk.delete_selected();
        }
    }

    fn title_page(&mut self, ui: &mut Ui, (x, top): (f32, f32), w: f32, index: usize) -> f32 {
        let Some(title) = self.desk.project.titles.get(index).cloned() else {
            return top;
        };
        let mut y = heading(ui, "Text", (x, top - 8.0));
        let of = id(("title text", index));
        if std::mem::take(&mut self.desk.fresh_title) {
            ui.focus(of, &title.text);
        }
        let rect = [x, y, w, 36.0];
        let (out, text) = ui.field(of, rect, &title.text, "Title", Field::default(), true);
        if out.changed {
            self.begin_title();
            self.desk.project.titles[index].text = text.chars().take(MOST_LETTERS).collect();
        }
        if out.entered || out.left {
            self.finish_title();
        }
        y = heading(ui, "Position", (x, y + 36.0));
        let whole = |v: f64| format!("{:.0}%", v * 100.0);
        let sized = |v: f64| format!("{:.0}%", v / f64::from(DEFAULT_TITLE_HEIGHT) * 100.0);
        type Part = fn(&mut Title) -> &mut f32;
        let parts: [(&str, Part, (f32, f32), f64, fn(f64) -> String); 3] = [
            ("X", |t| &mut t.x, (0.0, 1.0), 0.0, whole),
            ("Y", |t| &mut t.y, (0.0, 1.0), 0.0, whole),
            ("Size", |t| &mut t.height, TITLE_HEIGHTS, 0.005, sized),
        ];
        for (label, part, (least, most), step, show) in parts {
            let value = f64::from(*part(&mut title.clone()));
            ui.text(label, (x, y + 12.0), SMALL, Align::Left, ui.t.muted);
            let right = (x + w, y + 12.0);
            ui.text(&show(value), right, SMALL, Align::Right, ui.t.muted);
            let range = Range {
                step,
                ..Range::new(f64::from(least), f64::from(most))
            };
            let rail = [x + 34.0, y, w - 80.0, 24.0];
            let moved = ui.slider(id(("title", label)), rail, &[value], &range, true);
            if let Some((_, value)) = moved {
                self.begin_title();
                *part(&mut self.desk.project.titles[index]) = value as f32;
            }
            y += 30.0;
        }
        let labels = TitleBackground::ALL.map(TitleBackground::label);
        let picked = TitleBackground::ALL
            .iter()
            .position(|b| *b == title.background);
        let (pressed, end) = choices(ui, "Background", (x, y), w, &labels, picked);
        if let Some(i) = pressed {
            let background = TitleBackground::ALL[i];
            self.desk.change_title(index, |t| t.background = background);
        }
        let labels = COLOURS.map(|c| c.1);
        let picked = COLOURS.iter().position(|c| c.0 == title.color);
        let (pressed, end) = choices(ui, "Color", (x, end), w, &labels, picked);
        if let Some(i) = pressed {
            self.desk.change_title(index, |t| t.color = COLOURS[i].0);
        }
        let text = format!(
            "Shows from {} for {}. Drag it on the timeline to move it.",
            format_timecode(title.start),
            format_timecode(title.end - title.start)
        );
        y = words(ui, &text, (x, end + 12.0), w, ui.t.muted) + 16.0;
        self.delete_button(ui, [x, y, (w - GAP) / 2.0, SMALL_H]);
        y + SMALL_H
    }

    fn key_page(&mut self, ui: &mut Ui, (x, top): (f32, f32), w: f32, at: KeyRef) -> f32 {
        let Some(key) = self.desk.key(at).copied() else {
            return top;
        };
        let time = self.desk.key_time(at).map_or("?".into(), format_timecode);
        let text = format!("At {time}");
        ui.text(&text, (x, top + 8.0), SMALL, Align::Left, ui.t.muted);
        let mut y = top + 18.0;
        if key.player {
            let text = "Switches to the player's view here. The next keyframe switches the free camera back on.";
            y = words(ui, text, (x, y + 4.0), w, ui.t.muted);
        } else {
            type Part = (&'static str, fn(&Pose) -> f64, fn(&mut Pose, f64));
            let wide = Range::new(-FAR, FAR);
            let turn = Range::new(-1e6, 1e6);
            let fov = Range::new(f64::from(MIN_FOV), f64::from(MAX_FOV));
            let rows: [(&str, Range, &[Part]); 3] = [
                (
                    "Position",
                    wide,
                    &[
                        ("X", |p| p.x, |p, v| p.x = v),
                        ("Y", |p| p.y, |p, v| p.y = v),
                        ("Z", |p| p.z, |p, v| p.z = v),
                    ],
                ),
                (
                    "Rotation",
                    turn,
                    &[
                        ("Yaw", |p| p.yaw.into(), |p, v| p.yaw = v as f32),
                        ("Pitch", |p| p.pitch.into(), |p, v| p.pitch = v as f32),
                        ("Tilt", |p| p.roll.into(), |p, v| p.roll = v as f32),
                    ],
                ),
                (
                    "Field of view",
                    fov,
                    &[("FOV", |p| p.fov.into(), |p, v| p.fov = v as f32)],
                ),
            ];
            for (title, range, parts) in rows {
                y = heading(ui, title, (x, y));
                let wide = (w - 4.0 * (parts.len() as f32 - 1.0)) / parts.len() as f32;
                for (i, (label, get, set)) in parts.iter().enumerate() {
                    let cell = [x + i as f32 * (wide + 4.0), y + 16.0, wide, SMALL_H];
                    ui.text(label, (cell[0], y + 6.0), CAPTION, Align::Left, ui.t.muted);
                    let of = id(("pose", at, *label));
                    if let Some(v) = number(ui, of, cell, &range, get(&key.pose)) {
                        self.desk.change_key(at, |k| set(&mut k.pose, v));
                    }
                }
                y += 16.0 + SMALL_H;
            }
        }
        let labels = KeyEase::ALL.map(KeyEase::label);
        let picked = KeyEase::ALL.iter().position(|e| *e == key.ease);
        let title = "Easing to the next keyframe";
        let (pressed, end) = choices(ui, title, (x, y), w, &labels, picked);
        if let Some(i) = pressed {
            self.desk.change_key(at, |k| k.ease = KeyEase::ALL[i]);
        }
        y = end + 16.0;
        let label = "Use this view";
        let wide = ui.button_width(label, true);
        let rect = [x, y, wide, SMALL_H];
        if ui.button(id(label), rect, label, Some("eye"), Look::Plain, true) {
            self.desk.key_to_view(at);
        }
        self.delete_button(ui, [x + wide + GAP, y, w - wide - GAP, SMALL_H]);
        y += SMALL_H;
        if key.player {
            return y;
        }
        let text = "Use this view copies what the preview shows right now, so fly there first.";
        words(ui, text, (x, y + 8.0), w, ui.t.muted)
    }
}

/// A number typed in: the new one once it's entered or clicked away from.
pub(super) fn number(ui: &mut Ui, of: Id, rect: Rect, range: &Range, value: f64) -> Option<f64> {
    let typed = ui.mem.edit.as_ref().filter(|e| e.id == of);
    let typed = typed.map(|e| e.text.clone());
    let read = |t: &str| vision_hub::options::read_number(t, range);
    let look = Field {
        keeps: true,
        bad: typed.as_ref().is_some_and(|t| read(t).is_none()),
        ..Field::default()
    };
    let away = ui.pressed(Mouse::Left) && !ui.over(rect);
    let (out, text) = ui.field(of, rect, &range.label(value), "", look, true);
    let done = if out.entered {
        Some(text)
    } else {
        typed.filter(|_| away)
    };
    let new = range.clamp(read(&done?)?);
    (range.label(new) != range.label(value)).then_some(new)
}
