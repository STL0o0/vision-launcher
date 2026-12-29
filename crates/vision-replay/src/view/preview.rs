//! The picture in the middle: the game as it is drawn, cut to the export's shape, with the
//! titles, the guides and the camera's path over it.
use super::*;
use crate::{
    camera::{CameraEase, CameraKey, pose_at},
    desk::Selected,
    layout::{PathPoint, PathView, TITLE_LINE, TITLE_PAD, TitleBox, path_runs, snap, speed_colour},
    timeline::{TITLE_HEIGHTS, Title, TitleBackground, fade_amount, linked, locate, preview_crop},
};
use horizon_client_render::{
    hud::{HudAtlas, HudBatch},
    text::Text,
};

const BACKDROP: u32 = 0x9900_0000;
const SNAP: f32 = 6.0;
const CORNER: f32 = 8.0;

/// The camera's path as last worked out, and what of.
#[derive(Default)]
pub(super) struct PathCache {
    keys: Vec<CameraKey>,
    ease: CameraEase,
    runs: Vec<Vec<PathPoint>>,
}

fn title_box(title: &Title, aspect: f32, atlas: &HudAtlas) -> TitleBox {
    let text = HudBatch::text_width(atlas, &title.text);
    TitleBox::new([title.x, title.y, title.height], aspect, text)
}

/// Draws titles over a picture at `rect`, in GUI pixels, as they are in an export.
pub fn draw_titles<'a>(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: Rect,
    titles: impl IntoIterator<Item = &'a Title>,
) {
    let titles = titles.into_iter().filter(|t| !t.text.trim().is_empty());
    for title in titles {
        let at = title_box(title, rect[2] / rect[3], atlas);
        let [x, y, w, h] = at.on(rect);
        let round = match title.background {
            TitleBackground::Rounded => Some(h / 4.0),
            TitleBackground::Box => Some(0.0),
            TitleBackground::None => None,
        };
        if let Some(radius) = round {
            horizon_client_render::vision::rounded(batch, atlas, [x, y, w, h], radius, BACKDROP);
        }
        let scale = at.scale * rect[3];
        batch.text_styled_scaled(
            atlas,
            &Text::literal(title.text.as_str()),
            x + TITLE_PAD * scale,
            y + (TITLE_PAD + 0.5) * scale,
            title.color,
            true,
            scale,
        );
    }
    const { assert!(TITLE_LINE == 9.0) };
}

impl Studio {
    pub(super) fn preview(&mut self, ui: &mut Ui, stage: Rect, window: f32) {
        let r = REPLAY.get();
        let crop = preview_crop(window, r.width / r.height.max(1.0));
        let w = stage[2].min(stage[3] * crop.aspect);
        let h = w / crop.aspect;
        let picture = [
            stage[0] + (stage[2] - w) / 2.0,
            stage[1] + (stage[3] - h) / 2.0,
            w,
            h,
        ];
        let bounds = ui.bounds;
        let live = self.desk.live();
        if live {
            ui.c.mirror(picture, crop.u0);
        }
        // The rest of the window hides the game.
        let [bx, by, bw, bh] = bounds;
        let page = ui.t.page | 0xFF00_0000;
        for rect in [
            [bx, by, bw, picture[1] - by],
            [bx, picture[1] + h, bw, bh - picture[1] - h],
            [bx, picture[1], picture[0] - bx, h],
            [picture[0] + w, picture[1], bw - picture[0] - w, h],
        ] {
            ui.c.rect(rect, 0.0, page);
        }
        let dark = if live {
            fade(
                0xFF00_0000,
                fade_amount(self.desk.clips(), self.desk.playhead),
            )
        } else {
            page
        };
        ui.c.rect(picture, 0.0, dark);
        let covered = self.guides || self.path || self.desk.fly.is_some();
        self.bare =
            (live && !covered && dark >> 24 == 0 && self.shown_titles().is_empty()).then(|| {
                let [x, y, w, h] = ui.c.at(picture);
                let (sw, sh) = (ui.c.batch.width, ui.c.batch.height);
                [x / sw, y / sh, w / sw, h / sh]
            });
        if live {
            ui.clip(picture, |ui| {
                self.titles(ui, picture);
                if self.guides {
                    guides(ui, picture);
                }
                if self.path {
                    self.path(ui, picture, crop.u0);
                }
                self.handles(ui, picture);
            });
        }
        let middle = (picture[0] + w / 2.0, picture[1] + h / 2.0);
        if self.desk.clips().is_empty() {
            message(ui, middle, &["Add a recording to start editing"]);
        } else if self.desk.waiting() {
            message(ui, middle, &["Finding this moment in the replay"]);
        }
        if self.desk.fly.is_none() {
            return;
        }
        if ui.over(picture) && ui.pressed(Mouse::Left) {
            self.desk.grab_mouse();
        }
        let speed = self.desk.fly_speed.blocks_per_second();
        let flying = format!("WASD to fly, mouse to look, scroll for speed ({speed:.1} blocks/s)");
        let lines: &[&str] = if self.desk.steering {
            &[
                &flying,
                "I adds a keyframe · ? shows all keys · Esc frees the mouse",
            ]
        } else {
            &["Click the preview to keep flying. F exits the free camera"]
        };
        let y = picture[1] + h - 12.0 - lines.len() as f32 * 9.0 - 8.0;
        message(ui, (middle.0, y), lines);
    }

    fn shown_titles(&self) -> Vec<usize> {
        let titles = self.desk.project.titles.iter().enumerate();
        let now = self.desk.playhead;
        titles
            .filter(|(_, t)| !t.text.trim().is_empty() && (t.start..t.end).contains(&now))
            .map(|(i, _)| i)
            .collect()
    }
    fn titles(&mut self, ui: &mut Ui, picture: Rect) {
        let (x, y) = ui.c.place.to_gui((picture[0], picture[1]));
        let scale = ui.c.place.scale;
        let rect = [x, y, picture[2] * scale, picture[3] * scale];
        let titles = &self.desk.project.titles;
        let shown = self.shown_titles();
        let shown = shown.iter().map(|i| &titles[*i]);
        draw_titles(ui.c.batch, ui.c.atlas, rect, shown);
    }

    /// Titles are moved and sized on the picture itself.
    fn handles(&mut self, ui: &mut Ui, picture: Rect) {
        if self.desk.fly.is_some() {
            return;
        }
        let [px, py, w, h] = picture;
        let aspect = w / h;
        let shown = self.shown_titles();
        let titles = self.desk.project.titles.clone();
        let at = ((ui.mouse.0 - px) / w, (ui.mouse.1 - py) / h);
        let atlas = ui.c.atlas;
        let of = |i: usize| title_box(&titles[i], aspect, atlas);
        let selected = self.desk.title().filter(|i| shown.contains(i));
        let near = |b: TitleBox| {
            let close = |(x, y): (f32, f32)| {
                (x - at.0).abs() * w <= CORNER && (y - at.1).abs() * h <= CORNER
            };
            b.corners().into_iter().any(close)
        };
        let corner = selected.filter(|i| near(of(*i)));
        let hovered = corner.or_else(|| shown.iter().rev().copied().find(|i| of(*i).holds(at)));
        let area = id("title handles");
        if let Some(index) = hovered.filter(|_| ui.over(picture) && ui.pressed(Mouse::Left)) {
            ui.mem.held = Some(area);
            self.desk.selected = Selected::Title(index);
            self.begin_title();
            let b = of(index);
            let mut targets = (vec![0.0, 0.5, 1.0], vec![0.0, 0.5, 1.0]);
            for other in shown.iter().filter(|i| **i != index) {
                let (xs, ys) = of(*other).lines();
                targets.0.extend(xs);
                targets.1.extend(ys);
            }
            let (cx, cy) = b.middle();
            self.drag = track::Drag::Handle {
                index,
                start: at,
                title: titles[index].clone(),
                box_: b,
                reach: corner.map(|_| ((at.0 - cx) * w).hypot((at.1 - cy) * h).max(1.0)),
                targets,
            };
        }
        self.snapped = (None, None);
        if let track::Drag::Handle {
            index,
            start,
            title,
            box_,
            reach,
            targets,
        } = &self.drag
        {
            let mut next = title.clone();
            let (cx, cy) = box_.middle();
            if let Some(reach) = reach {
                let now = ((at.0 - cx) * w).hypot((at.1 - cy) * h);
                let (least, most) = TITLE_HEIGHTS;
                next.height = (title.height * now / reach).clamp(least, most);
            } else {
                let free = ui.modifiers & SHIFT != 0;
                let reach = if free { 0.0 } else { SNAP };
                let half = (box_.width / 2.0, box_.height / 2.0);
                let (x, sx) = snap(cx + at.0 - start.0, half.0, &targets.0, reach / w);
                let (y, sy) = snap(cy + at.1 - start.1, half.1, &targets.1, reach / h);
                next.x = x.clamp(half.0, (1.0 - half.0).max(half.0));
                next.y = y.clamp(half.1, (1.0 - half.1).max(half.1));
                self.snapped = (sx.filter(|_| !free), sy.filter(|_| !free));
            }
            let index = *index;
            if let Some(slot) = self.desk.project.titles.get_mut(index) {
                *slot = next;
            }
            if ui.released(Mouse::Left) || ui.mem.held != Some(area) {
                self.drag = track::Drag::None;
                self.snapped = (None, None);
                self.finish_title();
            }
        }
        let accent = ui.t.accent;
        for index in shown {
            let picked = self.desk.title() == Some(index);
            if !picked && hovered != Some(index) {
                continue;
            }
            let Some(title) = self.desk.project.titles.get(index) else {
                continue;
            };
            let b = title_box(title, aspect, ui.c.atlas);
            let line = if picked { accent } else { fade(accent, 0.5) };
            ui.c.border(b.on(picture), 0.0, line);
            for (x, y) in b.corners().into_iter().filter(|_| picked) {
                let dot = [px + x * w - 2.5, py + y * h - 2.5, 5.0, 5.0];
                ui.c.rect(dot, 0.0, accent);
            }
        }
        if let Some(x) = self.snapped.0 {
            ui.c.rect([px + x * w - 0.5, py, 1.0, h], 0.0, accent);
        }
        if let Some(y) = self.snapped.1 {
            ui.c.rect([px, py + y * h - 0.5, w, 1.0], 0.0, accent);
        }
    }

    /// The way the camera takes, blue where it is slow and red where it is fast.
    fn path(&mut self, ui: &mut Ui, picture: Rect, margin: f32) {
        let clips = self.desk.clips();
        let Some(at) = locate(clips, self.desk.playhead) else {
            return;
        };
        let clip = &clips[at.index];
        let (keys, ease) = (linked(clips, at.index), clip.camera_ease);
        let now = f64::from(clip.source_tick(at.offset));
        let flying = self.desk.fly.is_some();
        // From on the path there is nothing of it to see.
        if !flying && pose_at(&keys, ease, now, None).is_some() {
            return;
        }
        let Some(eye) = self.desk.view() else {
            return;
        };
        if self.path_cache.keys != keys || self.path_cache.ease != ease {
            let runs = path_runs(&keys, ease);
            self.path_cache = PathCache { keys, ease, runs };
        }
        // The picture shows a part of the window's width.
        let whole = picture[2] / (1.0 - 2.0 * margin);
        let view = PathView::new(&eye, (whole, picture[3]));
        let left = picture[0] - margin * whole;
        let put = |(x, y): (f32, f32)| (left + x, picture[1] + y);
        let runs = &self.path_cache.runs;
        let pairs = || runs.iter().flat_map(|r| r.windows(2));
        let fastest = pairs().map(|p| p[0].speed_to(&p[1])).fold(0.0, f64::max);
        for pair in pairs() {
            if let Some([a, b]) = view.line(pair[0].at, pair[1].at) {
                let part = pair[0].speed_to(&pair[1]) / fastest.max(1e-9);
                ui.c.stroke(put(a), put(b), 2.0, speed_colour(part));
            }
        }
        for key in self.path_cache.keys.iter().filter(|k| !k.player) {
            let at = key.pose.at();
            let look = key.pose.listener();
            let ahead = [0, 1, 2].map(|i| at[i] + f64::from(look[i]));
            if let Some([a, b]) = view.line(at, ahead) {
                ui.c.stroke(put(a), put(b), 2.0, 0xFFFF_FFFF);
            }
            if let Some(at) = view.point(at) {
                diamond(ui, put(at), 5.0, None, 0xFFFF_FFFF);
                diamond(ui, put(at), 5.0, Some(1.0), 0xFF00_0000);
            }
        }
        let there = pose_at(&self.path_cache.keys, ease, now, None);
        if let Some(at) = there.and_then(|p| view.point(p.at())) {
            ui.c.circle(put(at), 5.0, 0xFF00_0000);
            ui.c.circle(put(at), 4.0, 0xFFFF_FFFF);
        }
    }
}

fn guides(ui: &mut Ui, [x, y, w, h]: Rect) {
    for at in [1.0 / 3.0, 2.0 / 3.0] {
        ui.c.rect([x + w * at, y, 1.0, h], 0.0, 0x66FF_FFFF);
        ui.c.rect([x, y + h * at, w, 1.0], 0.0, 0x66FF_FFFF);
    }
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    ui.c.rect([cx - 8.0, cy - 0.5, 16.0, 1.0], 0.0, 0xB3FF_FFFF);
    ui.c.rect([cx - 0.5, cy - 8.0, 1.0, 16.0], 0.0, 0xB3FF_FFFF);
}

fn message(ui: &mut Ui, (x, y): (f32, f32), lines: &[&str]) {
    let widest = lines.iter().map(|l| ui.c.width(l, SMALL));
    let w = widest.fold(0.0, f32::max) + 24.0;
    let h = lines.len() as f32 * 18.0 + 16.0;
    let rect = [x - w / 2.0, y - h / 2.0, w, h];
    ui.c.rect(rect, SM, ui.t.popup);
    ui.c.border(rect, SM, ui.t.border);
    for (i, line) in lines.iter().enumerate() {
        let at = (x, rect[1] + 17.0 + i as f32 * 18.0);
        ui.text(line, at, SMALL, Align::Centre, ui.t.text);
    }
}
