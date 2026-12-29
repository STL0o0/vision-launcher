//! What lies over the editor: the shortcuts, the question before deleting, and a recording's name.
use super::*;
use vision_hub::canvas::TITLE_SMALL;

const DIALOG: f32 = 380.0;

const SHORTCUTS: [(&str, &[(&str, &[&str])]); 4] = [
    (
        "Playback",
        &[
            ("Play or pause", &["Space"]),
            ("Play backward or forward, again to speed up", &["J", "L"]),
            ("Step one tick", &["Left", "Right"]),
            ("Step one second", &["Shift", "Left", "Right"]),
            ("Jump to the previous or next edit", &["Up", "Down"]),
        ],
    ),
    (
        "Timeline",
        &[
            ("Split at the playhead", &["S"]),
            ("Blade tool", &["B"]),
            ("Select tool", &["A"]),
            ("Trim the start or end to the playhead", &["Q", "W"]),
            ("Set the export in or out point", &["Shift", "I", "O"]),
            ("Clear the export in and out points", &["Shift", "X"]),
            ("Delete the selection", &["Delete"]),
            ("Zoom in or out", &["=", "-"]),
            ("Reset the zoom", &["\\"]),
        ],
    ),
    (
        "Editing",
        &[
            ("Undo", &["Ctrl", "Z"]),
            ("Redo", &["Ctrl", "Shift", "Z"]),
            ("Cut, copy or paste", &["Ctrl", "X", "C", "V"]),
            ("Add a title at the playhead", &["T"]),
            ("Export", &["Ctrl", "E"]),
            ("Show these shortcuts", &["?"]),
        ],
    ),
    (
        "Camera",
        &[
            ("Start or stop the free camera", &["F"]),
            ("Add a camera keyframe", &["I"]),
            ("Jump to the previous or next keyframe", &["[", "]"]),
            ("Fly", &["W", "A", "S", "D"]),
            ("Rise or sink", &["Space", "Shift"]),
            ("Fly faster", &["Ctrl"]),
            ("Change fly speed", &["Scroll"]),
            ("Tilt", &["Q", "E"]),
            ("Zoom", &["Z", "X"]),
            ("Level the view", &["R"]),
            ("Free the mouse", &["Esc"]),
        ],
    ),
];

impl Studio {
    /// Darkens the editor and draws a sheet in the middle; whether it was clicked away.
    fn dialog(ui: &mut Ui, (w, h): (f32, f32), what: impl FnOnce(&mut Ui, Rect)) -> bool {
        let bounds = ui.bounds;
        let rect = [(bounds[2] - w) / 2.0, (bounds[3] - h) / 2.0, w, h];
        ui.above(bounds, |ui| {
            ui.c.rect(bounds, 0.0, 0x8000_0000);
            ui.sheet(rect);
            what(ui, rect);
            ui.pressed(Mouse::Left) && !ui.over(rect)
        })
    }

    pub(super) fn shortcut_sheet(&mut self, ui: &mut Ui) {
        if !self.shortcuts {
            return;
        }
        const ROW: f32 = 28.0;
        let size = (980.0f32.min(ui.bounds[2] - 40.0), 660.0);
        let away = Self::dialog(ui, size, |ui, [x, y, w, _]| {
            ui.text(
                "Keyboard shortcuts",
                (x + 24.0, y + 32.0),
                TITLE_SMALL,
                Align::Left,
                ui.t.text,
            );
            let wide = (w - 72.0) / 2.0;
            for (column, groups) in SHORTCUTS.chunks(2).enumerate() {
                let x = x + 24.0 + column as f32 * (wide + 24.0);
                let mut y = y + 64.0;
                for (title, rows) in groups {
                    ui.text(title, (x, y + 8.0), LABEL, Align::Left, ui.t.muted);
                    y += 26.0;
                    for (what, keys) in *rows {
                        let mid = y + ROW / 2.0;
                        let mut right = x + wide;
                        for key in keys.iter().rev() {
                            right -= ui.key_hint(key, (right, mid), Align::Right) + 4.0;
                        }
                        ui.text_in(what, (x, mid), right - x - 8.0, SMALL, ui.t.text);
                        y += ROW;
                    }
                    y += 14.0;
                }
            }
        });
        self.shortcuts &= !away;
    }

    pub(super) fn delete_sheet(&mut self, ui: &mut Ui) {
        let Some(infos) = self.desk.deleting.clone() else {
            return;
        };
        let (title, text) = match infos.as_slice() {
            [one] => (
                format!("Delete \"{}\"?", self.desk.label(one)),
                if one.clip.is_none() {
                    "This removes the recording from your computer. It can't be undone."
                } else {
                    "This removes the clip from your computer. It can't be undone."
                },
            ),
            all => (
                format!("Delete {} items?", all.len()),
                "This removes them from your computer. It can't be undone.",
            ),
        };
        let used = match self.desk.clips_using(&infos) {
            0 => String::new(),
            1 => " 1 clip on your timeline uses it and will be removed.".into(),
            n => format!(" {n} clips on your timeline use it and will be removed."),
        };
        let text = format!("{text}{used}");
        let lines = ui.c.wrap(&text, DIALOG - 48.0, SMALL).len() as f32;
        let mut answer = None;
        let away = Self::dialog(ui, (DIALOG, 122.0 + lines * 16.0), |ui, [x, y, w, h]| {
            let at = (x + 24.0, y + 30.0);
            ui.text_in(&title, at, w - 48.0, HEADING, ui.t.text);
            words(ui, &text, (x + 24.0, y + 50.0), w - 48.0, ui.t.muted);
            let y = y + h - 24.0 - SMALL_H;
            let rect = [x + w - 24.0 - 100.0, y, 100.0, SMALL_H];
            let of = id("delete it");
            if ui.button(of, rect, "Delete", Some("trash"), Look::Danger, true) {
                answer = Some(true);
            }
            let rect = [rect[0] - 88.0, y, 80.0, SMALL_H];
            if ui.button(id("keep it"), rect, "Cancel", None, Look::Plain, true) {
                answer = Some(false);
            }
        });
        match answer {
            Some(true) => self.desk.confirm_delete(),
            None if !away => {}
            _ => self.desk.deleting = None,
        }
    }
}

/// Asks for the name of a recording that just ended.
pub struct Naming {
    pub file: String,
    pub start: i32,
    text: String,
    mem: Memory,
    fresh: bool,
}

impl Naming {
    pub fn new(file: String, start: i32) -> Self {
        Self {
            file,
            start,
            text: String::new(),
            mem: Memory::default(),
            fresh: true,
        }
    }
    /// The name once it is given; empty when it was skipped.
    pub fn draw(&mut self, frame: Frame) -> Option<String> {
        let prefs = PREFS.get();
        let (place, bounds) = whole(frame.screen, frame.gui, prefs.size);
        let theme = prefs.theme();
        let canvas = Canvas {
            batch: frame.batch,
            atlas: frame.atlas,
            place,
            alpha: 1.0,
            round: theme.round,
            slant: Slant::default(),
        };
        let mouse = place.to_design(frame.mouse);
        let mut ui = Ui::new(
            canvas,
            frame.host,
            frame.store,
            frame.modules,
            theme,
            &mut self.mem,
            frame.events,
            mouse,
            frame.now,
            prefs.motion,
        );
        ui.bounds = bounds;
        ui.modifiers = frame.modifiers;
        let of = id("take name");
        if std::mem::take(&mut self.fresh) || ui.mem.edit.is_none() {
            ui.focus(of, &self.text);
        }
        let mut done = None;
        Studio::dialog(&mut ui, (DIALOG, 190.0), |ui, [x, y, w, h]| {
            let title = "Name this recording";
            ui.text(title, (x + 24.0, y + 30.0), HEADING, Align::Left, ui.t.text);
            let skip = "Press Esc to skip.";
            ui.text(skip, (x + 24.0, y + 54.0), SMALL, Align::Left, ui.t.muted);
            let rect = [x + 24.0, y + 76.0, w - 48.0, 38.0];
            let (out, text) = ui.field(of, rect, &self.text, "", Field::default(), true);
            self.text = text.chars().take(64).collect();
            let save = [x + w - 24.0 - 88.0, y + h - 24.0 - SMALL_H, 88.0, SMALL_H];
            if ui.button(id("save name"), save, "Save", None, Look::Primary, true) || out.entered {
                done = Some(self.text.clone());
            } else if out.left {
                done = Some(String::new());
            }
        });
        ui.finish();
        done
    }
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.mem.requests)
    }
}
