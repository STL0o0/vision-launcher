//! What the editor shows while a video is made.
use super::*;
use crate::reel::Small;
use vision_hud::photo::Ready;

/// How far the video is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Progress {
    /// Which part, what happens now, how much is left.
    pub lines: Vec<String>,
    /// Of the whole video, 0 to 1.
    pub done: f32,
}

#[derive(Default)]
pub(super) struct Making {
    now: Progress,
    picture: Option<Photo>,
    cancelled: bool,
}

/// `Preparing`, `n fps`, how many frames are done and how long the rest takes.
pub fn status(frame: u32, total: u32, fps: f64, seconds_a_frame: f64) -> Vec<String> {
    let percent = u64::from(frame) * 100 / u64::from(total.max(1));
    let mut lines = vec![
        format!("{fps:.1} fps"),
        format!("{percent}% done ({frame}/{total} frames)"),
    ];
    if seconds_a_frame > 0.0 {
        let left = (f64::from(total.saturating_sub(frame)) * seconds_a_frame).round() as u64;
        lines.push(format!("{}:{:02} left", left / 60, left % 60));
    }
    lines
}

impl Studio {
    /// Shows how far the video is over everything else, or the editor again.
    pub fn set_progress(&mut self, now: Option<Progress>) {
        let Some(now) = now else {
            self.making = None;
            return;
        };
        self.making.get_or_insert_default().now = now;
    }
    pub fn set_progress_picture(&mut self, small: Small) {
        if let Some(making) = &mut self.making {
            let [w, h] = small.size;
            making.picture = Photo::new(w, h, small.rgba, Ready::default());
        }
    }
    /// Whether the player gave the video up.
    pub fn export_cancelled(&self) -> bool {
        self.making.as_ref().is_some_and(|m| m.cancelled)
    }

    pub(super) fn progress(&mut self, ui: &mut Ui) {
        let Some(making) = &mut self.making else {
            return;
        };
        let bounds = ui.bounds;
        let [_, _, w, h] = bounds;
        ui.c.rect(bounds, 0.0, ui.t.page | 0xFF00_0000);
        let lines = &making.now.lines;
        let foot = 40.0 + lines.len() as f32 * 20.0 + SMALL_H + 40.0;
        let wide = (w - 80.0).clamp(1.0, 960.0);
        let mut y = (h - foot) / 2.0;
        if let Some(picture) = &making.picture {
            let (room_w, room_h) = (w - 80.0, (h - foot - 40.0).max(1.0));
            let aspect = picture.width as f32 / picture.height.max(1) as f32;
            let pw = room_w.min(room_h * aspect);
            let ph = pw / aspect;
            y = (h - foot - ph) / 2.0;
            let rect = ui.c.at([(w - pw) / 2.0, y, pw, ph]);
            picture.draw(ui.c.batch, rect, 0xFFFF_FFFF);
            y += ph;
        }
        let x = (w - wide) / 2.0;
        y += 20.0;
        ui.c.rect([x, y, wide, 6.0], 3.0, ui.t.control);
        let done = making.now.done.clamp(0.0, 1.0);
        if done > 0.0 {
            ui.c.rect([x, y, (wide * done).max(6.0), 6.0], 3.0, ui.t.accent);
        }
        y += 26.0;
        for (i, line) in lines.iter().enumerate() {
            let (kind, ink) = if i == 0 {
                (HEADING, ui.t.text)
            } else {
                (LABEL, ui.t.muted)
            };
            let line = ui.c.fit(line, wide, kind);
            ui.text(&line, (w / 2.0, y), kind, Align::Centre, ink);
            y += 20.0;
        }
        let rect = [(w - 120.0) / 2.0, y + 4.0, 120.0, SMALL_H];
        let escaped = ui.take_key("key.keyboard.escape", 0);
        let label = if making.cancelled {
            "Stopping"
        } else {
            "Cancel"
        };
        let on = !making.cancelled;
        making.cancelled |=
            ui.button(id("cancel export"), rect, label, None, Look::Plain, on) || escaped;
    }
}

#[cfg(test)]
mod tests {
    use super::status;

    #[test]
    fn the_status_says_how_much_is_left() {
        let lines = status(50, 200, 40.0, 0.5);
        assert_eq!(lines, ["40.0 fps", "25% done (50/200 frames)", "1:15 left"]);
        assert_eq!(status(0, 0, 0.0, 0.0).len(), 2);
    }
}
