//! The timeline: clips with their pictures, titles over them and the camera's keys between.
use super::*;
use crate::{
    camera::{CameraKey, with_key},
    desk::Selected,
    layout::{CAMERA_LANE, GRIP, Hit, Lanes, RULER, TITLE_LANE, TitleBox},
    library::{activity_peak, thumbnail_or_latest},
    timeline::{Clip, Title, export_range, format_speed, overlap, total, trim_end, trim_start},
};
use std::collections::BTreeSet;

const CLIP_GAP: f32 = 2.0;
const TITLE: u32 = 0xBF8E_6BD8;
const STEPS: [i32; 11] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600, 1800];

/// What the mouse is doing to the timeline, or to a title on the preview.
pub(super) enum Drag {
    None,
    Scrub,
    Pan(f32),
    Trim {
        index: usize,
        at_end: bool,
        x: f32,
        before: Project,
    },
    Title {
        index: usize,
        /// The edge; none moves all of it.
        edge: Option<bool>,
        start: (f32, f32),
        before: Project,
        moved: bool,
    },
    Key {
        at: KeyRef,
        start: (f32, f32),
        before: Project,
        moved: bool,
        placed: CameraKey,
    },
    Reorder {
        from: usize,
        start: (f32, f32),
        slot: Option<usize>,
    },
    Band {
        clip: Option<usize>,
        start: (f32, f32),
        moved: bool,
    },
    Handle {
        index: usize,
        start: (f32, f32),
        title: Title,
        box_: TitleBox,
        /// How far from the middle the corner was grabbed.
        reach: Option<f32>,
        targets: (Vec<f32>, Vec<f32>),
    },
}

fn far(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).hypot(a.1 - b.1) >= SLOP
}

impl Studio {
    pub(super) fn track(&mut self, ui: &mut Ui, area: Rect) {
        let [left, top, w, h] = area;
        let ticks = self.desk.total().max(1) as f32;
        let zoom = ui.ease(id("timeline zoom"), self.desk.zoom, SLOW);
        let per_tick = w / ticks * zoom;
        let most = (w * zoom - w).max(0.0);
        if let Some((tick, x)) = self.anchor {
            self.scroll = tick * per_tick - x;
            if zoom == self.desk.zoom {
                self.anchor = None;
            }
        } else if self.followed != self.desk.playhead {
            // The playhead stays in view.
            self.followed = self.desk.playhead;
            let x = self.desk.playhead as f32 * per_tick;
            if !(self.scroll..=self.scroll + w).contains(&x) {
                self.scroll = x - w / 2.0;
            }
        }
        if ui.over(area) {
            let turned = ui.events.iter().filter_map(|e| match e {
                Event::Scroll(lines) => Some(*lines),
                _ => None,
            });
            let lines: f32 = turned.sum();
            if lines != 0.0 && ui.modifiers & (CTRL | ALT) != 0 {
                let x = ui.mouse.0 - left;
                self.anchor = Some(((self.scroll + x) / per_tick, x));
                self.desk.zoom_by(1.25f32.powf(lines));
            } else {
                self.scroll -= lines * 48.0;
            }
        }
        self.scroll = self.scroll.clamp(0.0, most);
        let mouse = (ui.mouse.0 - left + self.scroll, ui.mouse.1 - top);
        self.gestures(ui, area, mouse, per_tick);

        let project = self.desk.project.clone();
        let lanes = Lanes::new(&project.clips, &project.titles, per_tick);
        let x0 = left - self.scroll;
        ui.clip(area, |ui| {
            ui.c.rect(area, SM, fade(ui.t.text, 0.03));
            ruler(ui, x0, area, per_tick);
            let picked = ui.t.accent;
            for (i, title) in project.titles.iter().enumerate() {
                let rect = [
                    x0 + title.start as f32 * per_tick,
                    top + RULER,
                    ((title.end - title.start) as f32 * per_tick - CLIP_GAP).max(1.0),
                    TITLE_LANE - CLIP_GAP,
                ];
                ui.c.rect(rect, 4.0, TITLE);
                if self.desk.title() == Some(i) {
                    ui.c.border(rect, 4.0, picked);
                }
                if rect[2] >= 24.0 {
                    let text = match title.text.trim() {
                        "" => "Title",
                        text => text,
                    };
                    let text = ui.c.fit(text, rect[2] - 12.0, CAPTION);
                    let at = (rect[0] + 6.0, rect[1] + rect[3] / 2.0);
                    ui.text(&text, at, CAPTION, Align::Left, 0xFFFF_FFFF);
                }
            }
            let carried = match self.drag {
                Drag::Reorder {
                    from,
                    slot: Some(slot),
                    ..
                } => Some((from, slot)),
                _ => None,
            };
            for i in 0..project.clips.len() {
                let rect = [
                    x0 + lanes.left(i),
                    top + Lanes::CLIP_TOP,
                    (lanes.right(i) - lanes.left(i) - CLIP_GAP).max(1.0),
                    h - Lanes::CLIP_TOP,
                ];
                if ui.seen(rect) {
                    let alpha = if carried.is_some_and(|c| c.0 == i) {
                        0.4
                    } else {
                        1.0
                    };
                    ui.faded(alpha, |ui| self.clip_block(ui, rect, i, per_tick));
                }
            }
            for i in 0..project.clips.len().saturating_sub(1) {
                let over = overlap(&project.clips, i);
                if over > 0 {
                    let (x, wide) = (x0 + lanes.left(i + 1), over as f32 * per_tick);
                    let y = top + Lanes::CLIP_TOP;
                    ui.c.rect([x, y, wide, GRIP], 0.0, fade(picked, 0.35));
                    ui.c.stroke((x, y + GRIP), (x + wide, y), 1.0, picked);
                    ui.c.stroke((x, y), (x + wide, y + GRIP), 1.0, picked);
                }
            }
            self.camera_lane(ui, &lanes, (x0, top), area);
            if project.range.is_some() {
                let range = export_range(&project);
                let (from, to) = (
                    x0 + range.start as f32 * per_tick,
                    x0 + range.end as f32 * per_tick,
                );
                let shade = 0x6600_0000;
                ui.c.rect([left, top, (from - left).max(0.0), h], 0.0, shade);
                ui.c.rect([to, top, (left + w - to).max(0.0), h], 0.0, shade);
                ui.c.rect([from, top, to - from, 3.0], 0.0, picked);
            }
            let y = top + Lanes::CLIP_TOP;
            let tall = h - Lanes::CLIP_TOP;
            if let Drag::Band {
                start, moved: true, ..
            } = self.drag
            {
                let (a, b) = (start.0.min(mouse.0), start.0.max(mouse.0));
                ui.c.rect([x0 + a, y, b - a, tall], 0.0, fade(picked, 0.2));
            }
            if let Some((_, slot)) = carried {
                let x = if slot < project.clips.len() {
                    lanes.left(slot)
                } else {
                    lanes.right(project.clips.len() - 1)
                };
                ui.c.rect([x0 + x - 1.0, y, 2.0, tall], 0.0, picked);
            }
            if self.blade
                && ui.over(area)
                && let Some(x) = lanes.cut_x(mouse)
            {
                ui.c.rect([x0 + x - 1.0, y, 2.0, tall], 0.0, ui.t.text);
            }
            let x = x0 + self.desk.playhead as f32 * per_tick;
            ui.c.rect([x - 1.0, top, 2.0, h], 0.0, picked);
        });
    }

    fn gestures(&mut self, ui: &mut Ui, area: Rect, mouse: (f32, f32), per_tick: f32) {
        let of = id("timeline");
        let clips = self.desk.clips().to_vec();
        let titles = self.desk.project.titles.clone();
        let lanes = Lanes::new(&clips, &titles, per_tick);
        let time = lanes.time_at(mouse.0.max(0.0));
        let shift = ui.modifiers & SHIFT != 0;
        if ui.over(area) {
            let hit = lanes.hit(mouse);
            if ui.pressed(Mouse::Middle) {
                ui.mem.held = Some(of);
                self.drag = Drag::Pan(ui.mouse.0);
            } else if ui.pressed(Mouse::Right) {
                self.context(ui, hit, time);
            } else if ui.pressed(Mouse::Left) {
                ui.mem.held = Some(of);
                self.press(hit, mouse, time, shift);
            }
        }
        let over = ui.mem.held != Some(of)
            || ui.released(Mouse::Left)
            || matches!(self.drag, Drag::Pan(_)) && ui.released(Mouse::Middle);
        self.pull(ui, mouse, &lanes);
        if over && !matches!(self.drag, Drag::Handle { .. }) {
            self.drop_drag(mouse, &lanes, shift);
        }
    }

    fn press(&mut self, hit: Hit, start: (f32, f32), time: i32, shift: bool) {
        let before = self.desk.project.clone();
        if self.blade && matches!(hit, Hit::Body(_)) {
            self.desk.cut_at(time);
            return;
        }
        let on_clips = start.1 >= Lanes::CLIP_TOP;
        if on_clips && (hit == Hit::Ruler || shift && matches!(hit, Hit::Body(_) | Hit::Grip(_))) {
            self.drag = Drag::Band {
                clip: hit.clip(),
                start,
                moved: false,
            };
            return;
        }
        self.drag = match hit {
            Hit::Ruler => {
                if start.1 >= Lanes::CAMERA_TOP {
                    self.desk.selected = Selected::Nothing;
                }
                Drag::Scrub
            }
            Hit::Body(index) => {
                self.desk.select_clip(index);
                Drag::Scrub
            }
            Hit::Edge(index, at_end) => {
                self.desk.select_clip(index);
                Drag::Trim {
                    index,
                    at_end,
                    x: start.0,
                    before,
                }
            }
            Hit::Grip(from) => Drag::Reorder {
                from,
                start,
                slot: None,
            },
            Hit::Title(index) | Hit::TitleEdge(index, _) => {
                self.desk.selected = Selected::Title(index);
                Drag::Title {
                    index,
                    edge: match hit {
                        Hit::TitleEdge(_, end) => Some(end),
                        _ => None,
                    },
                    start,
                    before,
                    moved: false,
                }
            }
            Hit::Key(at) => {
                self.desk.selected = Selected::Key(at);
                let Some(placed) = self.desk.key(at).copied() else {
                    return;
                };
                Drag::Key {
                    at,
                    start,
                    before,
                    moved: false,
                    placed,
                }
            }
        };
    }

    fn pull(&mut self, ui: &Ui, mouse: (f32, f32), lanes: &Lanes) {
        let desk = &mut self.desk;
        let ticks = |x: f32, speed: f32| ((mouse.0 - x) / lanes.per_tick * speed) as i32;
        match &mut self.drag {
            Drag::None | Drag::Handle { .. } => {}
            Drag::Scrub => {
                let time = lanes.time_at(mouse.0.max(0.0)).min(desk.total());
                if time != desk.playhead {
                    desk.scrub(time);
                }
            }
            Drag::Pan(last) => {
                self.scroll -= ui.mouse.0 - *last;
                *last = ui.mouse.0;
            }
            Drag::Trim {
                index,
                at_end,
                x,
                before,
            } => {
                let clip = &before.clips[*index];
                let (first, last) = desk.limits(*index);
                let by = ticks(*x, clip.speed);
                desk.project.clips = if *at_end {
                    trim_end(&before.clips, *index, clip.end + by, last.max(clip.end))
                } else {
                    let first = first.min(clip.start);
                    trim_start(&before.clips, *index, clip.start + by, first)
                };
            }
            Drag::Title {
                index,
                edge,
                start,
                before,
                moved,
            } => {
                *moved |= far(mouse, *start);
                if !*moved {
                    return;
                }
                let title = &before.titles[*index];
                let most = total(&before.clips).max(title.end);
                let by = ticks(start.0, 1.0);
                let mut next = title.clone();
                match edge {
                    None => {
                        let long = title.end - title.start;
                        next.start = (title.start + by).clamp(0, (most - long).max(0));
                        next.end = next.start + long;
                    }
                    Some(false) => next.start = (title.start + by).clamp(0, title.end - 1),
                    Some(true) => next.end = (title.end + by).clamp(title.start + 1, most),
                }
                desk.project.titles[*index] = next;
            }
            Drag::Key {
                at,
                start,
                before,
                moved,
                placed,
            } => {
                *moved |= far(mouse, *start);
                if !*moved {
                    return;
                }
                let clip = &before.clips[at.clip];
                let key = clip.camera[at.key];
                let by = ticks(start.0, clip.speed);
                let tick = (key.tick + by).clamp(clip.start, clip.last_playable());
                let mut others = clip.camera.clone();
                others.remove(at.key);
                if others.iter().any(|k| k.tick == tick) {
                    return;
                }
                *placed = CameraKey { tick, ..key };
                desk.project.clips[at.clip].camera = with_key(&others, *placed);
            }
            Drag::Reorder { start, slot, .. } => {
                if slot.is_some() || far(mouse, *start) {
                    *slot = Some(lanes.slot_at(mouse.0));
                }
            }
            Drag::Band { start, moved, .. } => *moved |= far(mouse, *start),
        }
    }

    fn drop_drag(&mut self, mouse: (f32, f32), lanes: &Lanes, shift: bool) {
        let desk = &mut self.desk;
        let time = |x: f32| lanes.time_at(x.max(0.0));
        match std::mem::replace(&mut self.drag, Drag::None) {
            Drag::None | Drag::Pan(_) | Drag::Handle { .. } => {}
            Drag::Scrub => desk.seek_to(time(mouse.0)),
            Drag::Trim {
                index,
                at_end,
                before,
                ..
            } => desk.finish_trim(before, index, at_end),
            Drag::Title {
                before,
                moved: true,
                ..
            } => desk.finish_drag(before),
            Drag::Title { start, .. } => desk.seek_to(time(start.0)),
            Drag::Key {
                at,
                before,
                moved,
                placed,
                ..
            } => {
                let mut at = at;
                if moved {
                    let camera = &desk.project.clips[at.clip].camera;
                    at.key = camera.iter().position(|k| *k == placed).unwrap_or(at.key);
                    desk.finish_drag(before);
                    desk.selected = Selected::Key(at);
                }
                desk.jump_to_key(at);
            }
            Drag::Reorder {
                from,
                slot: Some(slot),
                ..
            } => desk.move_clip(from, slot),
            Drag::Reorder { from, start, .. } => {
                desk.select_clip(from);
                desk.seek_to(time(start.0));
            }
            Drag::Band { clip, start, moved } => {
                let mut picked = match &desk.selected {
                    Selected::Clips(clips) if shift => clips.clone(),
                    _ => BTreeSet::new(),
                };
                if moved {
                    let (a, b) = (start.0.min(mouse.0), start.0.max(mouse.0));
                    let within = |i: &usize| lanes.right(*i) > a && lanes.left(*i) < b;
                    picked.extend((0..lanes.clips.len()).filter(within));
                } else if let Some(clip) = clip
                    && !picked.remove(&clip)
                {
                    picked.insert(clip);
                }
                desk.selected = if picked.is_empty() {
                    Selected::Nothing
                } else {
                    Selected::Clips(picked)
                };
            }
        }
    }

    fn context(&mut self, ui: &mut Ui, hit: Hit, time: i32) {
        let lines = if let Hit::Key(at) = hit {
            self.desk.selected = Selected::Key(at);
            vec![
                Line::new("Go to keyframe", "right-arrow", Act::GoToKey(at)),
                Line::new("Use the current view", "eye", Act::UseView(at)),
                Line::new("Delete keyframe", "trash", Act::Delete),
            ]
        } else if let Some(clip) = hit.clip() {
            if !self.desk.is_selected(clip) {
                self.desk.select_clip(clip);
            }
            let mut lines = vec![
                Line::new("Split here", "scissors", Act::Split(time)),
                Line::new("Duplicate", "copy-plus", Act::Duplicate(clip)),
                Line::new("Copy", "copy", Act::Copy),
                Line::new("Delete", "trash", Act::Delete),
            ];
            let info = self.desk.info(&self.desk.clips()[clip]);
            if let Some(info) = info {
                let act = Act::Reveal(info.path.clone());
                lines.push(Line::new("Show in folder", "folder", act));
            }
            lines
        } else if let Some(title) = hit.title() {
            self.desk.selected = Selected::Title(title);
            vec![Line::new("Delete title", "trash", Act::Delete)]
        } else {
            let clips = !self.desk.clips().is_empty();
            let key = "Add a camera keyframe at the playhead";
            let ranged = self.desk.project.range.is_some();
            vec![
                Line::new("Add a title here", "text", Act::AddTitle(time)),
                Line::new(key, "camera", Act::AddKey).on(clips),
                Line::new("Paste", "clipboard", Act::Paste).on(self.desk.can_paste()),
                Line::new("Cut out menus", "eye-off", Act::CutMenus).on(self.desk.has_menu_time()),
                Line::new("Set export start here", "", Act::MarkIn(time)).on(clips),
                Line::new("Set export end here", "", Act::MarkOut(time)).on(clips),
                Line::new("Clear export range", "", Act::ClearRange).on(ranged),
            ]
        };
        let at = [ui.mouse.0, ui.mouse.1, 0.0, 0.0];
        self.open_popup(id("context"), at, lines);
    }

    fn camera_lane(&self, ui: &mut Ui, lanes: &Lanes, (x0, top): (f32, f32), area: Rect) {
        let y = top + Lanes::CAMERA_TOP;
        let mid = y + CAMERA_LANE / 2.0;
        let lane = [area[0], y, area[2], CAMERA_LANE - CLIP_GAP];
        ui.c.rect(lane, 0.0, fade(ui.t.text, 0.05));
        let accent = ui.t.accent;
        for (i, clip) in lanes.clips.iter().enumerate() {
            let within = |k: &CameraKey| (clip.start..=clip.end).contains(&k.tick);
            let keys = clip.camera.iter().enumerate().filter(|(_, k)| within(k));
            let keys: Vec<(usize, &CameraKey)> = keys.collect();
            let Some((_, first)) = keys.first() else {
                continue;
            };
            let at = |k: &CameraKey| x0 + lanes.key_x(i, k.tick);
            let mut from = (x0 + lanes.left(i), first.player);
            let end = x0 + lanes.right(i) - CLIP_GAP;
            let stops = keys.iter().map(|(_, k)| (at(k), k.player));
            for (x, player) in stops.chain([(end, false)]) {
                if !from.1 {
                    let line = [from.0, mid - 1.0, (x - from.0).max(0.0), 2.0];
                    ui.c.rect(line, 0.0, fade(accent, 0.45));
                }
                from = (x, player);
            }
            for (n, key) in keys {
                let place = (at(key), mid);
                diamond(ui, place, 4.5, key.player.then_some(2.0), accent);
                if self.desk.selected == Selected::Key(KeyRef { clip: i, key: n }) {
                    diamond(ui, place, 5.0, Some(1.0), 0xFFFF_FFFF);
                }
            }
        }
    }

    fn clip_block(&mut self, ui: &mut Ui, rect: Rect, index: usize, per_tick: f32) {
        let [x, y, w, h] = rect;
        let clip = self.desk.clips()[index].clone();
        let on = ui.flag(id(("clip", index)), self.desk.is_selected(index));
        let accent = ui.t.accent;
        ui.c.rect(rect, 6.0, blend(ui.t.chip, fade(accent, 0.45), on));
        let info = self.desk.info(&clip).cloned();
        let view = [0.0, ui.bounds[2]];
        let (from, to) = ((view[0] - x).max(0.0), (view[1] - x).min(w));
        let mut pictures = false;
        if let Some(info) = &info {
            let all = self.desk.thumbnails(&info.path);
            if let Some(sample) = all.first() {
                pictures = true;
                let tall = h - GRIP;
                let wide = (tall * sample.size[0] as f32 / sample.size[1].max(1) as f32).max(8.0);
                let mut at = (from / wide).floor() * wide;
                while at < to {
                    let tick = clip.source_tick(((at + wide / 2.0) / per_tick) as i32);
                    let photo = thumbnail_or_latest(&all, tick);
                    if let Some(photo) = photo.and_then(|t| self.photo(&info.path, t)) {
                        let shown = wide.min(w - at);
                        let part = [0.0, 0.0, shown / wide, 1.0];
                        let cell = [x + at, y + GRIP, shown, tall];
                        ui.c.photo(&photo, part, cell, 0xE6FF_FFFF);
                    }
                    at += wide;
                }
            }
        }
        ui.c.rect([x, y, w, GRIP], 6.0, fade(ui.t.text, 0.08));
        if let Some(info) = &info {
            let peak = h * if pictures { 0.35 } else { 0.7 };
            let step = 3.0;
            let mut at = (from / step).floor() * step;
            let menu = |t: i32| info.screens.iter().any(|s| (s.start..s.end).contains(&t));
            while at < to {
                let a = clip.source_tick((at / per_tick) as i32);
                let b = clip.source_tick(((at + step) / per_tick) as i32);
                let tall = (peak * activity_peak(&info.activity, a, b)).max(2.0);
                let ink = if menu(a) {
                    accent
                } else {
                    fade(ui.t.muted, 0.55)
                };
                ui.c.rect([x + at, y + h - tall, step.min(w - at), tall], 0.0, ink);
                at += step;
            }
            for mark in &info.highlights {
                if (clip.start..clip.end).contains(&mark.tick) {
                    let at = clip.timeline_offset(mark.tick) as f32 * per_tick;
                    let ink = mark.colour | 0xFF00_0000;
                    ui.c.rect([x + at, y + h - 8.0, 2.0, 8.0], 0.0, ink);
                }
            }
        }
        fades(ui, rect, &clip, per_tick);
        if on > 0.0 {
            ui.c.border(rect, 6.0, fade(accent, on));
        }
        if w >= 64.0 {
            let speed = if clip.speed == 1.0 {
                String::new()
            } else {
                format!("  {}", format_speed(clip.speed))
            };
            let name = self.desk.clip_label(index);
            let text = format!("{name}  {}{speed}", format_time(clip.duration()));
            let text = ui.c.fit(&text, w - 16.0, CAPTION);
            let at = (x + 8.0, y + GRIP / 2.0);
            ui.text(&text, at, CAPTION, Align::Left, ui.t.text);
        }
    }
}

fn fades(ui: &mut Ui, [x, y, w, h]: Rect, clip: &Clip, per_tick: f32) {
    const SHADE: u32 = 0x5900_0000;
    let long = |ticks: i32| (ticks.min(clip.duration()) as f32 * per_tick).min(w);
    let (into, out) = (long(clip.fade_in), long(clip.fade_out));
    if into > 0.0 {
        ui.c.triangle((x, y), (x + into, y), (x, y + h), SHADE);
    }
    if out > 0.0 {
        let right = x + w;
        ui.c.triangle((right, y), (right, y + h), (right - out, y), SHADE);
    }
}

fn ruler(ui: &mut Ui, x0: f32, [left, top, w, _]: Rect, per_tick: f32) {
    let second = per_tick * TICKS_PER_SECOND as f32;
    let least = 64.0 / second;
    let step = STEPS.into_iter().find(|s| *s as f32 >= least);
    let step = step.unwrap_or(STEPS[STEPS.len() - 1]);
    let minor = (step / 5).max(1);
    let mut at = ((left - x0) / second) as i32 / minor * minor;
    while x0 + at as f32 * second < left + w {
        let x = x0 + at as f32 * second;
        let major = at % step == 0;
        let (tall, ink) = if major { (6.0, 0.6) } else { (3.0, 0.3) };
        let ink = fade(ui.t.muted, ink);
        ui.c.rect([x, top + RULER - tall, 1.0, tall], 0.0, ink);
        if major {
            let text = format_time(at * TICKS_PER_SECOND);
            let at = (x + 4.0, top + 7.0);
            ui.text(&text, at, CAPTION, Align::Left, ui.t.muted);
        }
        at += minor;
    }
    if per_tick < 4.0 {
        return;
    }
    let mut tick = ((left - x0) / per_tick) as i32;
    while x0 + tick as f32 * per_tick < left + w {
        if tick % TICKS_PER_SECOND != 0 {
            let x = x0 + tick as f32 * per_tick;
            let ink = fade(ui.t.muted, 0.2);
            ui.c.rect([x, top + RULER - 2.0, 1.0, 2.0], 0.0, ink);
        }
        tick += 1;
    }
}
