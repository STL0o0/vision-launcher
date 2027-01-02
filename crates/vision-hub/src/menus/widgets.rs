//! The small cards at the side of the lobby and the pause screen.
use super::{Ask, Facts, Menus, lasted, scenes::Making};
use crate::{
    canvas::{Align, CAPTION, LABEL, Rect, SMALL, Type, blend, inside},
    prefs::{PREFS, Prefs},
    theme::fade,
    ui::{Request, SLOW, Sound, Ui, id},
};
use horizon_client_render::vision::Weight;
use std::collections::VecDeque;
use vision_hud::{cover::fitted, photo::Photo};
use vision_media::Command;

/// Every card: its id, its name and its icon.
pub const CARDS: [(&str, &str, &str); 5] = [
    ("scene", "Save this place", "image"),
    ("clock", "Clock", "clock"),
    ("media", "Media player", "music"),
    ("time", "Playtime", "play"),
    ("speed", "Performance", "lightning-01"),
];
const APART: f32 = 8.0;
const RADIUS: f32 = 16.0;

const TIME: Type = Type {
    size: 30.0,
    weight: Weight::Medium,
};

/// How long the last frames took, for the performance card.
#[derive(Default)]
pub struct Frames {
    last: Option<f64>,
    times: VecDeque<f32>,
    /// The numbers shown, which would be a blur if they were of this frame.
    shown: (f64, f32, f32),
}

impl Frames {
    pub fn note(&mut self, now: f64) {
        if let Some(last) = self.last.replace(now) {
            let took = (now - last) as f32;
            if took > 0.0 && took < 1.0 {
                self.times.push_back(took);
            }
        }
        while self.times.len() > 720 {
            self.times.pop_front();
        }
        if now - self.shown.0 > 0.5 && self.times.len() > 20 {
            let mean = self.times.iter().sum::<f32>() / self.times.len() as f32;
            let mut sorted: Vec<f32> = self.times.iter().copied().collect();
            sorted.sort_by(f32::total_cmp);
            let slow = sorted[sorted.len() * 99 / 100];
            self.shown = (now, 1.0 / mean, 1.0 / slow);
        }
    }
}

/// The song's picture, whole and in the middle of `area`.
fn art_box(ui: &mut Ui, area: Rect, picture: Option<&Photo>) {
    let area = picture.map_or(area, |p| fitted((p.width, p.height), area));
    ui.icon_box(area, picture, "music");
}

/// A card's height; none when it has nothing to show.
fn high(card: &str, facts: &Facts, lobby: bool) -> Option<f32> {
    match card {
        "clock" => Some(76.0),
        "media" => facts.song.as_ref().map(|_| 96.0),
        "scene" if !lobby => Some(60.0),
        "time" if facts.place.since > 0 || !lobby => Some(52.0),
        "speed" if !lobby => Some(76.0),
        _ => None,
    }
}

impl Menus {
    /// The cards picked, up from the bottom of `room`; `down` puts them at its top.
    pub(super) fn draw_cards(
        &mut self,
        ui: &mut Ui,
        facts: &Facts,
        prefs: &Prefs,
        room: Rect,
        lobby: bool,
        down: bool,
    ) {
        let picked = if lobby {
            prefs.lobby_cards.clone()
        } else {
            prefs.pause_cards()
        };
        let mut fits: Vec<(&str, f32)> = Vec::new();
        let mut all = 0.0;
        for card in &picked {
            if let Some(h) = high(card, facts, lobby)
                && all + h <= room[3]
            {
                fits.push((card, h));
                all += h + APART;
            }
        }
        if fits.is_empty() {
            return;
        }
        let [x, top, w, h] = room;
        let mut y = if down { top } else { top + h - all + APART };
        ui.mark("cards", [x, y, w, all - APART]);
        for (card, h) in fits {
            // They make room for one that comes or goes.
            let at = ui.ease(id(("card", card, lobby)), y, SLOW);
            let rect = [x, at, w, h];
            ui.glass(rect, RADIUS);
            match card {
                "clock" => clock(ui, rect),
                "media" => self.media(ui, facts, rect),
                "scene" => scene(ui, facts, rect),
                "time" => playtime(ui, facts, rect),
                "speed" => self.speed(ui, rect),
                _ => {}
            }
            y += h + APART;
        }
    }

    fn media(&mut self, ui: &mut Ui, facts: &Facts, [x, y, w, h]: Rect) {
        let Some(now) = &facts.song else { return };
        let song = &now.playing;
        let cover = self.covers.get(song.art.as_ref(), 0.16);
        let side = h - 24.0;
        let art = [x + 12.0, y + 12.0, side, side];
        let soft = ui.motion && PREFS.get().song_turns;
        let now_cover = cover.as_ref().map(|c| c.photo.clone());
        let (old, come) = self.picture.look(&now_cover, ui.now, soft);
        if let Some(old) = old {
            ui.faded(1.0 - come, |ui| art_box(ui, art, old.as_ref()));
        }
        ui.faded(come, |ui| art_box(ui, art, now_cover.as_ref()));
        let accent = cover
            .as_ref()
            .map_or(ui.t.accent, |c| c.vivid | 0xFF00_0000);
        let left = art[0] + side + 14.0;
        let room = x + w - 14.0 - left;
        let names = (song.title.clone(), song.artist.clone());
        let (old, come) = self.names.look(&names, ui.now, soft);
        let write = |ui: &mut Ui, (title, artist): &(String, String), down: f32| {
            ui.text_in(title, (left, y + 21.0 + down), room, LABEL, ui.t.bright());
            ui.quiet(artist, (left, y + 40.0 + down), room);
        };
        if let Some(old) = old {
            ui.faded(1.0 - come, |ui| write(ui, old, -6.0 * come));
        }
        ui.faded(come, |ui| write(ui, &names, 6.0 * (1.0 - come)));
        // The buttons, and where it is.
        let mid = y + 63.0;
        let can = song.can;
        let sign = if song.playing { "pause" } else { "play" };
        let buttons = [
            ("previous", Command::Previous, can.previous),
            (sign, Command::Toggle, can.toggle),
            ("next", Command::Next, can.next),
        ];
        let mut bx = left - 6.0;
        for (name, command, on) in buttons {
            let rect = [bx, mid - 13.0, 26.0, 26.0];
            let touch = if on {
                ui.touch(id(("media", command_name(command))), rect)
            } else {
                Default::default()
            };
            let lit = ui.flag(id(("media lit", command_name(command))), touch.over);
            let ink = fade(
                blend(ui.t.soft(), ui.t.bright(), lit),
                if on { 1.0 } else { 0.35 },
            );
            ui.c.rect(rect, 8.0, fade(ui.t.bright(), 0.1 * lit));
            signs(ui, name, (bx + 13.0, mid), ink);
            if touch.clicked {
                ui.mem.sound(Sound::Click);
                vision_media::send(command);
            }
            bx += 30.0;
        }
        if song.length > 0.0 {
            let row = [left, y + h - 16.0, room, 3.0];
            let part = (now.position / song.length).clamp(0.0, 1.0) as f32;
            ui.c.rect(row, 1.5, fade(ui.t.bright(), 0.2));
            ui.c.rect([left, row[1], room * part, 3.0], 1.5, accent);
            let words = format!("{} / {}", minutes(now.position), minutes(song.length));
            ui.text(
                &words,
                (x + w - 14.0, mid),
                CAPTION,
                Align::Right,
                ui.t.muted,
            );
            let hit = [left, row[1] - 6.0, room, 15.0];
            if can.seek {
                if inside(hit, ui.mouse) {
                    ui.c.circle((left + room * part, row[1] + 1.5), 5.0, ui.t.bright());
                }
                if ui.touch(id("media seek"), hit).clicked {
                    let to = f64::from((ui.mouse.0 - left) / room).clamp(0.0, 1.0);
                    vision_media::send(Command::Seek(to * song.length));
                }
            }
        }
    }

    fn speed(&mut self, ui: &mut Ui, [x, y, w, h]: Rect) {
        let (_, fps, low) = self.frames.shown;
        ui.c.icon("lightning-01", (x + 24.0, y + 22.0), 18.0, ui.t.accent);
        ui.text(
            "Performance",
            (x + 42.0, y + 22.0),
            LABEL,
            Align::Left,
            ui.t.bright(),
        );
        let words = if fps > 0.0 {
            format!("{fps:.0} FPS  ·  1% low {low:.0}")
        } else {
            "Measuring…".into()
        };
        ui.text(
            &words,
            (x + w - 14.0, y + 22.0),
            SMALL,
            Align::Right,
            ui.t.muted,
        );
        // The last frames, the longest of them the full height.
        let (left, floor, wide, tall) = (x + 14.0, y + h - 12.0, w - 28.0, h - 50.0);
        let shown = 60usize;
        let step = wide / shown as f32;
        let each = (self.frames.times.len() / shown).max(1);
        let worst = self.frames.times.iter().copied().fold(0.004f32, f32::max);
        let tops: Vec<f32> = (0..shown)
            .filter_map(|i| {
                let part = self.frames.times.iter().skip(i * each).take(each);
                part.copied().reduce(f32::max)
            })
            .collect();
        for (i, took) in tops.iter().enumerate() {
            let up = (took / worst * tall).max(1.5);
            let bar = [
                left + i as f32 * step,
                floor - up,
                (step - 1.5).max(1.0),
                up,
            ];
            ui.c.rect(bar, 1.0, fade(ui.t.accent, 0.75));
        }
    }
}

fn command_name(command: Command) -> u8 {
    match command {
        Command::Previous => 0,
        Command::Toggle => 1,
        Command::Next => 2,
        Command::Seek(_) => 3,
    }
}

/// The signs of a player's buttons.
fn signs(ui: &mut Ui, name: &str, (x, y): (f32, f32), ink: u32) {
    let c = &mut ui.c;
    match name {
        "play" => c.triangle((x - 4.5, y - 6.5), (x - 4.5, y + 6.5), (x + 6.5, y), ink),
        "pause" => {
            c.rect([x - 5.5, y - 6.0, 4.0, 12.0], 1.0, ink);
            c.rect([x + 1.5, y - 6.0, 4.0, 12.0], 1.0, ink);
        }
        _ => {
            let way = if name == "next" { 1.0 } else { -1.0 };
            c.triangle(
                (x - 5.0 * way, y - 5.5),
                (x - 5.0 * way, y + 5.5),
                (x + 4.0 * way, y),
                ink,
            );
            c.rect([x + 5.0 * way - 1.0, y - 5.5, 2.0, 11.0], 1.0, ink);
        }
    }
}

fn minutes(ms: f64) -> String {
    let all = (ms.max(0.0) / 1000.0) as u64;
    format!("{}:{:02}", all / 60, all % 60)
}

fn playtime(ui: &mut Ui, facts: &Facts, [x, y, w, h]: Rect) {
    let mid = y + h / 2.0;
    ui.c.icon("play", (x + 24.0, mid), 18.0, ui.t.accent);
    ui.text(
        "Playing for",
        (x + 42.0, mid),
        LABEL,
        Align::Left,
        ui.t.bright(),
    );
    let time = lasted(facts.place.since);
    ui.text(&time, (x + w - 16.0, mid), LABEL, Align::Right, ui.t.muted);
}

fn scene(ui: &mut Ui, facts: &Facts, rect: Rect) {
    let [x, y, w, h] = rect;
    let (on, detail) = match &facts.scene_state {
        Making::Ready => (true, "Your lobby can show where you are now".to_owned()),
        Making::No(why) => (false, why.clone()),
        Making::Working => (false, "Taking the picture…".into()),
        Making::Done(name) => (true, format!("Saved as {name}")),
        Making::Failed(why) => (true, why.clone()),
    };
    let touch = if on {
        ui.touch(id("save scene"), rect)
    } else {
        Default::default()
    };
    ui.mark("save scene", rect);
    let lit = ui.flag(id("save scene lit"), touch.over);
    ui.c.rect(rect, RADIUS, fade(ui.t.bright(), 0.07 * lit));
    let icon = match facts.scene_state {
        Making::Done(_) => "check-circle",
        _ => "camera",
    };
    let ink = if on { ui.t.accent } else { ui.t.muted };
    ui.c.icon(icon, (x + 26.0, y + h / 2.0), 20.0, ink);
    let room = w - 64.0;
    ui.text(
        "Save this place for the lobby",
        (x + 50.0, y + 21.0),
        LABEL,
        Align::Left,
        ui.t.bright(),
    );
    let detail = ui.c.fit(&detail, room, SMALL);
    ui.text(
        &detail,
        (x + 50.0, y + 40.0),
        SMALL,
        Align::Left,
        ui.t.muted,
    );
    if touch.clicked {
        ui.mem.sound(Sound::On);
        ui.mem.requests.push(Request::Menu(Ask::SaveScene));
    }
}

/// The time over a small sky with the sun or the moon where they are.
fn clock(ui: &mut Ui, [x, y, w, h]: Rect) {
    let (hour, minute, words) = vision_hud::facts::wall_clock();
    let at = f32::from(hour) * 60.0 + f32::from(minute);
    let (head, _) = sky(at);
    let night = !(360.0..1080.0).contains(&at);
    ui.clip([x + 1.0, y + 1.0, w - 2.0, h - 2.0], |ui| {
        let strength = if night { 0.42 } else { 0.75 };
        let (from, to) = (x + w * 0.35, x + w - 1.0);
        let ink = |at: f32| fade(head, strength * (at - from) / (to - from));
        // The clip is square: a round end is made of columns that follow the card's corners.
        let radius = (RADIUS * ui.t.round - 1.0).max(0.0);
        let whole = to - radius;
        ui.c.sweep([from, y + 1.0, whole - from, h - 2.0], ink(from), ink(whole));
        let pixel = 1.0 / (ui.c.place.scale * ui.c.place.gui);
        let columns = (radius / pixel).ceil() as usize;
        for i in 0..columns {
            let at = whole + i as f32 * pixel;
            let wide = pixel.min(to - at);
            let out = at + wide / 2.0 - whole;
            let cut = radius - (radius * radius - out * out).max(0.0).sqrt();
            ui.c.sweep([at, y + 1.0 + cut, wide, h - 2.0 - 2.0 * cut], ink(at), ink(at + wide));
        }
        let (left, wide, ground) = (x + w - 134.0, 112.0, y + 62.0);
        if night {
            for (sx, sy, size) in [
                (0.12, 0.38, 0.8),
                (0.18, 0.12, 1.1),
                (0.34, 0.3, 0.7),
                (0.46, 0.04, 1.2),
                (0.62, 0.22, 0.8),
                (0.78, 0.06, 1.0),
                (0.9, 0.32, 0.9),
            ] {
                let spot = (left + wide * sx, y + 12.0 + 50.0 * sy);
                ui.c.circle(spot, size, fade(0xFFFF_FFFF, 0.7));
            }
        }
        ui.c.rect([left, ground, wide, 1.0], 0.0, fade(ui.t.bright(), 0.1));
        // Over the day from one end to the other, and again over the night.
        let along = if night {
            (at + 1440.0 - 1080.0) % 1440.0 / 720.0
        } else {
            (at - 360.0) / 720.0
        };
        let turn = along * std::f32::consts::PI;
        let spot = (
            left + wide / 2.0 - turn.cos() * wide * 0.42,
            ground - 6.0 - turn.sin() * 34.0,
        );
        let ink = if night {
            0xFFE7_EAF6
        } else {
            blend(0xFFFF_8C4A, 0xFFFF_C94D, turn.sin())
        };
        ui.c.glow(spot, 18.0, fade(ink, 0.38));
        ui.c.circle(spot, 5.5, ink);
        if night {
            ui.c.circle(
                (spot.0 + 2.6, spot.1 - 1.6),
                4.4,
                blend(0xFF10_1420, head, 0.35),
            );
        }
    });
    let (time, date) = words;
    ui.text(&time, (x + 16.0, y + 28.0), TIME, Align::Left, ui.t.bright());
    ui.text(&date, (x + 17.0, y + 56.0), SMALL, Align::Left, ui.t.soft());
}

/// The sky's two colours at a minute of the day.
fn sky(at: f32) -> (u32, u32) {
    const NIGHT: (u32, u32) = (0xFF34_408C, 0xFF1C_2150);
    const DAY: (u32, u32) = (0xFF68_B4F0, 0xFFA6_D6F2);
    const STOPS: [(f32, (u32, u32)); 8] = [
        (0.0, NIGHT),
        (270.0, NIGHT),
        (360.0, (0xFFF4_A27E, 0xFF9A_86C8)),
        (510.0, DAY),
        (960.0, DAY),
        (1080.0, (0xFFF0_804F, 0xFFB1_5E9C)),
        (1185.0, NIGHT),
        (1440.0, NIGHT),
    ];
    let after = STOPS
        .iter()
        .position(|s| s.0 > at)
        .unwrap_or(STOPS.len() - 1)
        .max(1);
    let (from, to) = (STOPS[after - 1], STOPS[after]);
    let t = (at - from.0) / (to.0 - from.0);
    (blend(from.1.0, to.1.0, t), blend(from.1.1, to.1.1, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_turns_with_the_day() {
        assert_eq!(sky(0.0).0, 0xFF34_408C);
        assert_eq!(sky(720.0).0, 0xFF68_B4F0);
        assert_ne!(sky(1080.0).0, sky(720.0).0);
        for at in 0..1440 {
            assert_eq!(sky(at as f32).0 >> 24, 0xFF, "{at}");
        }
    }

    #[test]
    fn the_slowest_frames_are_the_one_percent() {
        let mut frames = Frames::default();
        let mut now = 0.0;
        for i in 0..400 {
            now += if i % 50 == 0 { 0.020 } else { 0.002 };
            frames.note(now);
        }
        let (_, fps, low) = frames.shown;
        assert!((400.0..460.0).contains(&fps), "{fps}");
        assert!((low - 50.0).abs() < 1.0, "{low}");
    }
}
