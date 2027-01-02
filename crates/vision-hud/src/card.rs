//! The media card: a cover, the song, its buttons and where it is. The HUD's media player and
//! the pause menu's are this one. Its measures follow EvergreenHUD's (Polyfrost, GPL-3.0).
use crate::{
    Paper,
    canvas::{Align, Canvas, Rect, Ruler, blend, fade, inside},
    look::Look,
    cover::fitted,
    photo::Photo,
};
use std::f32::consts::{PI, TAU};
use vision_config::choice;
use vision_media::{Can, Command};

choice! {
    /// Where the seek bar is.
    pub enum Seek { Below "below" "Below", Above "above" "Above", Hidden "hidden" "Hidden" }
}
choice! {
    pub enum Bar { Rounded "rounded" "Rounded", Square "square" "Square", Wave "wave" "Wave" }
}

/// What it shows. Times are in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub position: f64,
    /// 0 when nobody knows.
    pub length: f64,
    pub can: Can,
    pub cover: Option<Photo>,
}

/// What was there before the song, and how far that one has come in, 0 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    /// The title and the singer.
    pub words: Option<(String, String)>,
    pub words_in: f32,
    pub cover: Option<Option<Photo>>,
    pub cover_in: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub title: u32,
    pub artist: u32,
    pub time: u32,
    /// The buttons either side, and the sign on the middle one.
    pub controls: u32,
    pub sign: u32,
    /// The middle button and the seek bar.
    pub accent: u32,
}

/// The sign on the middle button.
pub const SIGN: u32 = 0xFF10_1014;
/// The accent without a cover to take one from.
pub const ACCENT: u32 = 0xFF7C_E0A8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub cover: bool,
    /// The cover's corners, for when there is none to draw.
    pub round: f32,
    pub times: bool,
    pub seek: Seek,
    /// The bar's part of the card's width.
    pub reach: f32,
    pub style: Bar,
    /// Circles behind the buttons at the sides, and a square one in the middle while it plays.
    pub material: bool,
    /// The sign is a hole in the button.
    pub cutout: bool,
    pub inks: Inks,
}

/// The cover's side.
pub const COVER: f32 = 38.0;
/// How wide the text can be.
pub const LEAST: f32 = 72.0;
pub const MOST: f32 = 160.0;
const COVER_GAP: f32 = 8.0;
const BAR_ROW: f32 = 6.0;
const BAR_GAP: f32 = 7.0;
const BAR_HIGH: f32 = 2.5;
const KNOB: f32 = 2.2;
const BUTTON: f32 = 9.0;
const SIDE_BUTTON: f32 = 7.5;
const APART: f32 = 24.0;
/// A button is hit this far from its middle.
const HIT: f32 = 11.5;
const TITLE: f32 = 8.0;
const ARTIST: f32 = 7.0;
const TIME: f32 = 6.0;
const TIME_GAP: f32 = 4.0;
/// A long title waits, then slides.
const WAIT: f64 = 2.0;
const SPEED: f32 = 20.0;
const LAP: f32 = 24.0;

/// Which of the buttons, from the left.
const BUTTONS: [Command; 3] = [Command::Previous, Command::Toggle, Command::Next];

fn able(can: Can, command: Command) -> bool {
    match command {
        Command::Previous => can.previous,
        Command::Toggle => can.toggle,
        Command::Next => can.next,
        Command::Seek(_) => can.seek,
    }
}

/// `m:ss`, or `h:mm:ss`.
fn time(ms: f64) -> String {
    let all = (ms.max(0.0) / 1000.0) as u64;
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn long(ms: f64) -> String {
    if ms > 0.0 { time(ms) } else { "--:--".into() }
}

/// How far a title `wide` has slid out of `room` after `seconds`.
pub fn slid(wide: f32, room: f32, seconds: f64, back: bool) -> f32 {
    if wide <= room {
        return 0.0;
    }
    let far = if back { wide - room } else { wide + LAP };
    let leg = WAIT + f64::from(far / SPEED);
    let turn = seconds.max(0.0) % if back { 2.0 * leg } else { leg };
    let went = (((turn % leg - WAIT).max(0.0)) as f32 * SPEED).min(far);
    if back && turn >= leg {
        far - went
    } else {
        went
    }
}

impl Card {
    fn text_at(&self) -> f32 {
        if self.cover { COVER + COVER_GAP } else { 0.0 }
    }
    fn top(&self) -> f32 {
        if self.seek == Seek::Above {
            BAR_ROW + BAR_GAP
        } else {
            0.0
        }
    }
    pub fn high(&self) -> f32 {
        COVER
            + if self.seek == Seek::Hidden {
                0.0
            } else {
                BAR_GAP + BAR_ROW
            }
    }
    /// How wide it is with this much text.
    pub fn wide(&self, text: f32) -> f32 {
        self.text_at() + text
    }
    /// How wide the text of a card `wide` can be.
    pub fn text_in(&self, wide: f32) -> f32 {
        (wide - self.text_at()).max(LEAST)
    }
    /// How wide the text wants to be. `ruler` measures at the card's size.
    pub fn wants(&self, ruler: &Ruler, look: &Look, song: &Song) -> f32 {
        let title = ruler.width(&look.cased(&song.title), cut(look, TITLE));
        let artist = ruler.width(&look.cased(&song.artist), cut(look, ARTIST));
        title.max(artist).clamp(LEAST, MOST)
    }

    fn button(&self, which: usize, text: f32) -> (f32, f32) {
        let x = self.text_at() + text / 2.0 + (which as f32 - 1.0) * APART;
        (x, self.top() + COVER - BUTTON)
    }

    fn bar_row(&self) -> f32 {
        if self.seek == Seek::Above {
            0.0
        } else {
            COVER + BAR_GAP
        }
    }

    /// Where the seek bar starts and how long it is.
    pub fn bar(&self, ruler: &Ruler, look: &Look, song: &Song, text: f32) -> (f32, f32) {
        let whole = self.wide(text);
        let span = whole * self.reach.clamp(0.1, 1.0);
        let slot = if self.times {
            slot(ruler, look, song) + TIME_GAP
        } else {
            0.0
        };
        ((whole - span) / 2.0 + slot, (span - 2.0 * slot).max(0.0))
    }

    /// What a press at `at` does. `(left, span)` is what [`Card::bar`] said.
    pub fn press(
        &self,
        song: &Song,
        text: f32,
        (left, span): (f32, f32),
        at: (f32, f32),
    ) -> Option<Command> {
        for (i, command) in BUTTONS.into_iter().enumerate() {
            if self.is_on(i, text, at) {
                return able(song.can, command).then_some(command);
            }
        }
        let row = [0.0, self.bar_row() - 3.0, self.wide(text), BAR_ROW + 6.0];
        if self.seek == Seek::Hidden || !song.can.seek || song.length <= 0.0 || !inside(row, at) {
            return None;
        }
        let near = at.0 >= left - KNOB && at.0 <= left + span + KNOB;
        let part = f64::from(((at.0 - left) / span.max(1.0)).clamp(0.0, 1.0));
        near.then_some(Command::Seek(part * song.length))
    }

    fn is_on(&self, button: usize, text: f32, at: (f32, f32)) -> bool {
        let (x, y) = self.button(button, text);
        inside([x - HIT, y - HIT, 2.0 * HIT, 2.0 * HIT], at)
    }

    /// Draws it with its top left at the paper's, `text` being how wide its text is and `slid`
    /// how far the title has slid. `back` says that it slides to its end and back.
    pub fn draw(
        &self,
        paper: &mut Paper,
        song: &Song,
        text: f32,
        (slid, back): (f32, bool),
        mouse: Option<(f32, f32)>,
        change: &Change,
    ) {
        let (left, top) = (self.text_at(), self.top());
        if self.cover {
            if let Some(before) = &change.cover {
                self.draw_cover(paper, before.as_ref(), top, 1.0 - change.cover_in);
                self.draw_cover(paper, song.cover.as_ref(), top, change.cover_in);
            } else {
                self.draw_cover(paper, song.cover.as_ref(), top, 1.0);
            }
        }
        // The names of the song before leave upwards, and these follow them.
        let arrived = match &change.words {
            Some((title, artist)) => {
                let (room, gone, up) = (text, 1.0 - change.words_in, -4.0 * change.words_in);
                for (words, y, size, ink) in [
                    (title, 4.2, TITLE, self.inks.title),
                    (artist, 13.6, ARTIST, self.inks.artist),
                ] {
                    let words = paper.canvas.fit(&paper.look.cased(words), room, cut(paper.look, size));
                    write(paper, &words, (left, top + y + up), size, fade(ink, gone));
                }
                change.words_in
            }
            None => 1.0,
        };
        let down = 4.0 * (1.0 - arrived);
        let look = paper.look;
        let title = look.cased(&song.title).into_owned();
        let wide = paper.canvas.width(&title, cut(look, TITLE));
        let line = |paper: &mut Paper, x: f32| {
            write(paper, &title, (x, top + 4.2 + down), TITLE, fade(self.inks.title, arrived))
        };
        if wide <= text {
            line(paper, left);
        } else {
            paper.clip([left, top - 6.0, text, 16.0], |paper| {
                line(paper, left - slid);
                if !back {
                    line(paper, left - slid + wide + LAP);
                }
            });
        }
        if !song.artist.is_empty() {
            let artist = paper
                .canvas
                .fit(&look.cased(&song.artist), text, cut(look, ARTIST));
            write(paper, &artist, (left, top + 13.6 + down), ARTIST, fade(self.inks.artist, arrived));
        }
        for (i, command) in BUTTONS.into_iter().enumerate() {
            let on = able(song.can, command);
            let hovered = on && mouse.is_some_and(|at| self.is_on(i, text, at));
            let at = self.button(i, text);
            let alpha = if on { 1.0 } else { 0.3 };
            if i == 1 {
                self.middle(&mut paper.canvas, at, song.playing, hovered, alpha);
            } else {
                self.side(&mut paper.canvas, at, i as f32 - 1.0, hovered, alpha);
            }
        }
        if self.seek != Seek::Hidden {
            self.draw_bar(paper, song, text);
        }
    }

    fn draw_cover(&self, paper: &mut Paper, cover: Option<&Photo>, top: f32, alpha: f32) {
        let (rect, ink) = ([0.0, top, COVER, COVER], fade(self.inks.title, alpha));
        if let Some(cover) = cover {
            // A video's picture is wide: all of it shows, as big as there is room.
            let rect = fitted((cover.width, cover.height), rect);
            return paper.canvas.photo(cover, [0.0, 0.0, 1.0, 1.0], rect, fade(!0, alpha));
        }
        paper.canvas.rect(rect, self.round, fade(ink, 0.12));
        // A note.
        let (x, y, ink) = (COVER / 2.0, top + COVER / 2.0, fade(ink, 0.5));
        paper.canvas.rect([x - 6.0, y + 3.0, 6.0, 4.6], 2.3, ink);
        paper.canvas.rect([x - 1.4, y - 8.0, 1.6, 12.4], 0.8, ink);
        let flag = [
            (x, y - 8.0),
            (x + 6.0, y - 5.5),
            (x + 5.4, y - 1.6),
            (x + 0.2, y - 3.6),
        ];
        paper.canvas.shape((x + 2.9, y - 4.7), &flag, ink);
    }

    fn middle(
        &self,
        canvas: &mut Canvas,
        (x, y): (f32, f32),
        playing: bool,
        hovered: bool,
        alpha: f32,
    ) {
        let accent = self.inks.accent;
        let accent = if hovered {
            blend(accent, accent | 0x00FF_FFFF, 0.18)
        } else {
            accent
        };
        let fill = fade(accent, alpha);
        let corner = if self.material && playing {
            5.0
        } else {
            BUTTON
        };
        // Two bars, or a triangle.
        let u = 14.0 / 24.0;
        let (bars, tip) = if self.material {
            let bar = |x0: f32| [x + x0 * u, y - 7.0 * u, 4.0 * u, 14.0 * u];
            let tip = [(-4.0 * u, -7.0 * u), (-4.0 * u, 7.0 * u), (7.0 * u, 0.0)];
            ([bar(-6.0), bar(2.0)], tip)
        } else {
            let bar = |x0: f32| [x + x0, y - 4.0, 2.6, 8.0];
            (
                [bar(-3.4), bar(0.8)],
                [(-3.2, -4.2), (-3.2, 4.2), (4.4, 0.0)],
            )
        };
        let tip = tip.map(|(dx, dy)| (x + dx, y + dy));
        let whole = [x - BUTTON, y - BUTTON, 2.0 * BUTTON, 2.0 * BUTTON];
        if !self.cutout {
            canvas.rect(whole, corner, fill);
            let sign = fade(self.inks.sign, alpha);
            if playing {
                for bar in bars {
                    canvas.rect(bar, if self.material { u } else { 1.0 }, sign);
                }
            } else {
                canvas.shape((x - 0.6, y), &tip, sign);
            }
        } else if playing {
            // All of it but the bars.
            let [[ax, top, w, h], [bx, ..]] = bars;
            let (l, r) = (x - BUTTON - 1.0, x + BUTTON + 1.0);
            let (t, b) = (y - BUTTON - 1.0, y + BUTTON + 1.0);
            let parts = [
                [l, t, r - l, top - t],
                [l, top + h, r - l, b - top - h],
                [l, top, ax - l, h],
                [ax + w, top, bx - ax - w, h],
                [bx + w, top, r - bx - w, h],
            ];
            for part in parts {
                canvas.clip(part, |canvas| canvas.rect(whole, corner, fill));
            }
        } else {
            let centre = (x - 0.6, y);
            let (outer, inner) = (rounded_edge(whole, corner, centre), tip);
            canvas.between(centre, &outer, &inner, fill);
        }
    }

    /// A button at the side; `way` is -1 for the one that goes back.
    fn side(&self, canvas: &mut Canvas, (x, y): (f32, f32), way: f32, hovered: bool, alpha: f32) {
        let ink = fade(self.inks.controls, alpha);
        let (bar, tip) = if self.material {
            let tone = if hovered { 0.34 } else { 0.22 };
            canvas.circle((x, y), SIDE_BUTTON, fade(self.inks.accent, tone * alpha));
            let u = 0.5;
            ([5.0 * u, 2.0 * u, 12.0 * u], [6.0 * u, 6.0 * u, 2.5 * u])
        } else {
            if hovered {
                canvas.circle((x, y), BUTTON, fade(self.inks.controls, 0.16));
            }
            ([4.6, 1.6, 7.6], [4.6, 4.1, 3.2])
        };
        let [at, wide, high] = bar;
        canvas.rect(
            [x + way * at - wide / 2.0, y - high / 2.0, wide, high],
            wide / 2.0,
            ink,
        );
        let [back, half, front] = tip;
        let edge = [
            (x - way * back, y - half),
            (x - way * back, y + half),
            (x + way * front, y),
        ];
        canvas.shape((x - way * back / 3.0, y), &edge, ink);
    }

    fn draw_bar(&self, paper: &mut Paper, song: &Song, text: f32) {
        let look = paper.look;
        let mid = self.bar_row() + BAR_ROW / 2.0;
        let (left, span) = self.bar(&paper.canvas.ruler(), look, song, text);
        if self.times {
            let whole = self.wide(text);
            let margin = whole * (1.0 - self.reach.clamp(0.1, 1.0)) / 2.0;
            write(
                paper,
                &time(song.position),
                (margin, mid),
                TIME,
                self.inks.time,
            );
            let end = long(song.length);
            let wide = paper.canvas.width(&end, cut(look, TIME));
            write(
                paper,
                &end,
                (whole - margin - wide, mid),
                TIME,
                self.inks.time,
            );
        }
        let known = song.length > 0.0;
        let part = if known {
            (song.position / song.length).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let (track, done, accent) = (fade(self.inks.title, 0.2), span * part, self.inks.accent);
        let canvas = &mut paper.canvas;
        if self.style == Bar::Wave {
            if done < span {
                canvas.stroke((left + done, mid), (left + span, mid), 1.6, track);
            }
            if known && done > 0.0 {
                let high = if song.playing { 1.3 } else { 0.0 };
                let phase = (song.position / 1600.0 % 1.0) as f32 * TAU;
                let count = (done / 0.7).ceil() as usize + 1;
                let points = (0..count).map(|i| {
                    let dx = (i as f32 * 0.7).min(done);
                    (left + dx, mid + high * (dx / 8.0 * TAU - phase).sin())
                });
                canvas.path(&points.collect::<Vec<_>>(), false, 1.6, accent);
            }
            if known {
                canvas.rect(
                    [left + done - 0.8, mid - BAR_ROW / 2.0, 1.6, BAR_ROW],
                    0.8,
                    accent,
                );
            }
            return;
        }
        let round = if self.style == Bar::Square {
            0.0
        } else {
            BAR_HIGH / 2.0
        };
        let top = mid - BAR_HIGH / 2.0;
        canvas.rect([left, top, span, BAR_HIGH], round, track);
        if known {
            canvas.rect([left, top, done, BAR_HIGH], round.min(done / 2.0), accent);
            let knob = [left + done - KNOB, mid - KNOB, 2.0 * KNOB, 2.0 * KNOB];
            canvas.rect(
                knob,
                if self.style == Bar::Square { 0.0 } else { KNOB },
                accent,
            );
        }
    }
}

/// The widget's font at a size of the card's own, whatever the widget's text size.
fn cut(look: &Look, size: f32) -> crate::canvas::Type {
    look.cut_by(size / 8.0 / look.text_scale)
}

/// Text with the middle of its capitals at `y`.
fn write(paper: &mut Paper, text: &str, (x, y): (f32, f32), size: f32, ink: u32) {
    let by = size / 8.0 / paper.look.text_scale;
    let top = y - paper.look.middle() * by;
    paper.text_by(text, (x, top), Align::Left, by, ink);
}

/// How wide the times either side of the bar are, whatever digits they have.
fn slot(ruler: &Ruler, look: &Look, song: &Song) -> f32 {
    let widest = time(song.position.max(song.length));
    let digits = widest
        .chars()
        .map(|c| if c.is_ascii_digit() { '0' } else { c });
    let kind = cut(look, TIME);
    ruler
        .width(&digits.collect::<String>(), kind)
        .max(ruler.width(&long(song.length), kind))
}

/// The edge of a box with round corners as seen from `centre`, a point every few degrees.
fn rounded_edge([x, y, w, h]: Rect, radius: f32, centre: (f32, f32)) -> Vec<(f32, f32)> {
    let middle = (x + w / 2.0, y + h / 2.0);
    let (hw, hh) = (w / 2.0 - radius, h / 2.0 - radius);
    let points = (0..72).map(|i| {
        let (sin, cos) = (i as f32 / 72.0 * TAU).sin_cos();
        // The corner's circle, moved out to its corner.
        let sign = |v: f32| if v.abs() < 1e-4 { 0.0 } else { v.signum() };
        (
            middle.0 + sign(cos) * hw + cos * radius,
            middle.1 + sign(sin) * hh + sin * radius,
        )
    });
    let mut points: Vec<_> = points.collect();
    let turn = |p: &(f32, f32)| (p.1 - centre.1).atan2(p.0 - centre.0);
    points.sort_by(|a, b| turn(a).total_cmp(&turn(b)));
    points
}

/// Where the ray from `from` towards `turn` (radians) leaves the shape `edge` goes round.
pub(crate) fn leaves(from: (f32, f32), turn: f32, edge: &[(f32, f32)]) -> (f32, f32) {
    let (sin, cos) = turn.sin_cos();
    let mut far = 0.0f32;
    for (i, a) in edge.iter().enumerate() {
        let b = edge[(i + 1) % edge.len()];
        let (ax, ay) = (a.0 - from.0, a.1 - from.1);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let cross = cos * dy - sin * dx;
        if cross.abs() < 1e-6 {
            continue;
        }
        let (along, t) = ((ax * dy - ay * dx) / cross, (ax * sin - ay * cos) / cross);
        if along > 0.0 && (-1e-4..=1.0001).contains(&t) {
            far = far.max(along);
        }
    }
    (from.0 + cos * far, from.1 + sin * far)
}

/// The directions of the points of `edge`, and of enough others for a smooth ring.
pub(crate) fn turns(from: (f32, f32), edge: &[(f32, f32)]) -> Vec<f32> {
    let mut all: Vec<f32> = (0..72).map(|i| i as f32 / 72.0 * TAU - PI).collect();
    all.extend(edge.iter().map(|p| (p.1 - from.1).atan2(p.0 - from.0)));
    all.sort_by(f32::total_cmp);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_title_slides_and_starts_over() {
        assert_eq!(slid(50.0, 60.0, 9.0, false), 0.0);
        assert_eq!(slid(100.0, 60.0, 1.9, false), 0.0);
        assert_eq!(slid(100.0, 60.0, 3.0, false), 20.0);
        // 124 pixels at 20 a second, after two seconds.
        assert_eq!(slid(100.0, 60.0, 8.3, false), 0.0);
        assert_eq!(slid(100.0, 60.0, 3.9, true), 38.0);
        assert_eq!(slid(100.0, 60.0, 5.0, true), 40.0);
        assert_eq!(slid(100.0, 60.0, 7.0, true), 20.0);
    }

    #[test]
    fn a_press_finds_its_button() {
        let song = Song {
            title: "A".into(),
            artist: "B".into(),
            playing: true,
            position: 0.0,
            length: 200_000.0,
            can: Can {
                previous: false,
                next: true,
                toggle: true,
                seek: true,
            },
            cover: None,
        };
        let inks = Inks {
            title: 0,
            artist: 0,
            time: 0,
            controls: 0,
            sign: 0,
            accent: 0,
        };
        let mut card = Card {
            cover: true,
            round: 0.0,
            times: true,
            seek: Seek::Below,
            reach: 1.0,
            style: Bar::Rounded,
            material: false,
            cutout: false,
            inks,
        };
        let press = |card: &Card, at| card.press(&song, 100.0, (30.0, 80.0), at);
        // The middle of the text, as low as the cover goes.
        assert_eq!(press(&card, (96.0, 29.0)), Some(Command::Toggle));
        assert_eq!(press(&card, (120.0, 29.0)), Some(Command::Next));
        assert_eq!(press(&card, (72.0, 29.0)), None, "it can't go back");
        assert_eq!(press(&card, (70.0, 48.0)), Some(Command::Seek(100_000.0)));
        assert_eq!(press(&card, (10.0, 48.0)), None, "that is the time");
        card.seek = Seek::Above;
        assert_eq!(press(&card, (70.0, 3.0)), Some(Command::Seek(100_000.0)));
        assert_eq!(press(&card, (96.0, 42.0)), Some(Command::Toggle));
    }

    #[test]
    fn times_are_short() {
        assert_eq!(time(83_999.0), "1:23");
        assert_eq!(time(3_723_000.0), "1:02:03");
        assert_eq!(long(0.0), "--:--");
    }

    #[test]
    fn a_ray_leaves_a_shape_at_its_edge() {
        let square = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let (x, y) = leaves((0.0, 0.0), 0.0, &square);
        assert!((x - 1.0).abs() < 1e-4 && y.abs() < 1e-4);
        let (x, y) = leaves((0.0, 0.0), PI / 4.0, &square);
        assert!((x - 1.0).abs() < 1e-3 && (y - 1.0).abs() < 1e-3);
    }
}
