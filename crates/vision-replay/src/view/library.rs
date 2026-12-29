//! The recordings and clips there are, on the left.
use super::*;
use crate::{
    desk::{ClipFilter, LibraryTab},
    library::{Info, Thumbnail, day_label},
};
use vision_hud::photo::Ready;

const ROW: f32 = 52.0;
const PICTURE: (f32, f32) = (68.0, 38.0);

fn detail(info: &Info) -> String {
    let ticks = match info.length() {
        0 => info.last - info.first,
        n => n,
    };
    let length = match info.clips.len() {
        0 | 1 => format_time(ticks),
        n => format!("{} in {n} clips", format_time(ticks)),
    };
    if info.world.is_empty() {
        length
    } else {
        format!("{length} · {}", info.world)
    }
}

impl Studio {
    /// `thumbnail` as something to draw. Few are made in one frame.
    pub(super) fn photo(&mut self, file: &std::path::Path, thumbnail: &Thumbnail) -> Option<Photo> {
        const MOST: usize = 512;
        let key = (file.to_owned(), thumbnail.tick);
        if let Some(photo) = self.photos.get(&key) {
            return Some(photo.clone());
        }
        if self.photos.len() >= MOST {
            self.photos.clear();
        }
        let rgba = thumbnail.rgb.as_chunks::<3>().0.iter();
        let rgba: Vec<u8> = rgba.flat_map(|p| [p[0], p[1], p[2], 255]).collect();
        let [w, h] = thumbnail.size;
        let photo = Photo::new(w, h, rgba, Ready::default())?;
        self.photos.insert(key, photo.clone());
        Some(photo)
    }

    /// The picture that stands for a recording: at its highlight, or in its middle.
    fn cover(&mut self, info: &Info) -> Option<Photo> {
        let (from, to) = (info.clip).map_or((info.first, info.last), |c| (c.start, c.end));
        let within = |t: i32| (from..=to).contains(&t);
        let highlight = info.highlights.iter().rev().find(|h| within(h.tick));
        let target = match (highlight, info.clip) {
            (Some(h), Some(_)) => h.tick,
            _ => i32::midpoint(from, to),
        };
        let all = self.desk.thumbnails(&info.path);
        let shown = all.iter().filter(|t| within(t.tick));
        let nearest = shown.min_by_key(|t| (t.tick - target).abs())?;
        self.photo(&info.path, nearest)
    }

    pub(super) fn library(&mut self, ui: &mut Ui, area: Rect) {
        let [x, mut y, w, h] = area;
        let bottom = y + h;
        ui.text("Library", (x, y + 10.0), HEADING, Align::Left, ui.t.text);
        y += 30.0;
        let labels = LibraryTab::ALL.map(LibraryTab::label);
        let tab = LibraryTab::ALL.iter().position(|t| *t == self.desk.tab);
        let rect = [x, y, w, SMALL_H];
        if let Some(i) = ui.segments(id("library tab"), rect, &labels, tab.unwrap_or(0), true) {
            self.desk.tab = LibraryTab::ALL[i];
        }
        y += SMALL_H + GAP;
        if self.desk.tab == LibraryTab::Clips {
            let labels = ClipFilter::ALL.map(ClipFilter::label);
            let picked = ClipFilter::ALL.iter().position(|f| *f == self.desk.filter);
            let (pressed, end) = chips(ui, id("clip filter"), (x, y), w, &labels, picked);
            if let Some(i) = pressed {
                self.desk.filter = ClipFilter::ALL[i];
            }
            y = end + GAP;
        }
        let worlds: Vec<String> = self.desk.worlds().into_iter().map(Into::into).collect();
        let world = self.desk.world.clone().filter(|w| worlds.contains(w));
        if worlds.len() > 1 {
            const ALL: &str = "All worlds and servers";
            let (of, rect) = (id("world filter"), [x, y, w, SMALL_H]);
            if self.select(ui, of, rect, world.as_deref().unwrap_or(ALL)) {
                let all = Line::choice(ALL, world.is_none(), Act::World(None));
                let one = |w: &String| {
                    let picked = world.as_ref() == Some(w);
                    Line::choice(w.clone(), picked, Act::World(Some(w.clone())))
                };
                let lines = std::iter::once(all).chain(worlds.iter().map(one));
                self.open_popup(of, rect, lines.collect());
            }
            y += SMALL_H + GAP;
        }
        let picked = self.desk.picked_infos();
        let foot = if picked.is_empty() { 0.0 } else { 76.0 };
        let list = [x, y, w, bottom - y - foot];
        let infos: Vec<Info> = self.desk.listed().into_iter().cloned().collect();
        if infos.is_empty() {
            let text = self.nothing(world.as_deref());
            words(ui, &text, (x, y), w, ui.t.muted);
        } else {
            self.rows(ui, list, &infos);
        }
        if foot > 0.0 {
            self.picked_bar(ui, [x, bottom - foot + GAP, w, foot - GAP], picked);
        }
    }

    fn nothing(&self, world: Option<&str>) -> String {
        if self.desk.scanning() {
            return "Reading your recordings".into();
        }
        if self.desk.library.is_empty() {
            let key = &REPLAY.get().record_key;
            let key = key.label(|k| k.rsplit('.').next().unwrap_or(k).to_uppercase());
            return format!(
                "No recordings yet. Join a world and press your Toggle recording key ({key}) to start one."
            );
        }
        if let Some(world) = world {
            return format!("Nothing here from {world}.");
        }
        match (self.desk.tab, self.desk.filter) {
            (LibraryTab::Starred, _) => {
                "No favorites yet. Favorite a recording or clip to keep it here.".into()
            }
            (LibraryTab::Clips, ClipFilter::All) => {
                "No clips yet. Save one with the Shadow Replay key.".into()
            }
            (LibraryTab::Clips, filter) => {
                format!("No {} clips yet.", filter.label().to_lowercase())
            }
            _ => "No recordings yet.".into(),
        }
    }

    fn rows(&mut self, ui: &mut Ui, list: Rect, infos: &[Info]) {
        let today = chrono::Local::now().date_naive();
        ui.scroll(id("recordings"), list, |ui, top| {
            let mut y = top;
            let mut day = None;
            for info in infos {
                let label = day_label(info.recorded_at().map(|t| t.date()), today);
                if day.as_ref() != Some(&label) {
                    ui.text(&label, (list[0], y + 14.0), SMALL, Align::Left, ui.t.muted);
                    y += 26.0;
                    day = Some(label);
                }
                let rect = [list[0], y, list[2] - 12.0, ROW];
                if ui.seen(rect) {
                    self.row(ui, rect, info);
                }
                y += ROW + 4.0;
            }
            y
        });
    }

    fn row(&mut self, ui: &mut Ui, rect: Rect, info: &Info) {
        let [x, y, w, h] = rect;
        let (key, mid) = (info.key(), y + h / 2.0);
        let of = id(("recording", &key));
        let renaming = self.renaming == Some(Renaming::Recording(key.clone()));
        let over = ui.over(rect);
        let picked = self.desk.picked.contains(&key);
        let on = ui.flag(id((of, "picked")), picked);
        let lit = ui.flag(id((of, "lit")), over);
        let wash = blend(fade(ui.t.text, 0.07 * lit), fade(ui.t.accent, 0.25), on);
        ui.c.rect(rect, SM, wash);
        let frame = [x + 7.0, mid - PICTURE.1 / 2.0, PICTURE.0, PICTURE.1];
        ui.c.rect(frame, 4.0, ui.t.chip);
        match self.cover(info) {
            Some(photo) => {
                // As much of it as fills the frame.
                let (pw, ph) = (photo.width as f32, photo.height as f32);
                let scale = (frame[2] / pw).max(frame[3] / ph);
                let (u, v) = (frame[2] / scale / pw, frame[3] / scale / ph);
                let part = [(1.0 - u) / 2.0, (1.0 - v) / 2.0, u, v];
                ui.c.photo(&photo, part, frame, 0xFFFF_FFFF);
            }
            None => {
                let at = (frame[0] + frame[2] / 2.0, mid);
                ui.c.icon("camera", at, 16.0, fade(ui.t.muted, 0.6));
            }
        }
        let left = x + PICTURE.0 + 17.0;
        if renaming {
            let name = self.desk.label(info);
            let rect = [left, mid - SMALL_H / 2.0, x + w - left - 7.0, SMALL_H];
            if let Some(name) = Self::name_field(ui, id("recording name"), rect, &name) {
                self.desk.rename(info, &name);
                self.renaming = None;
            }
            return;
        }
        let starred = self.desk.starred(info);
        let star = if starred { "star-filled" } else { "star" };
        let star_tip = if starred {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        let show = format!("Show {} in folder", info.file_name());
        let buttons = [
            (
                "plus",
                "Add to the timeline. Ctrl+click picks several",
                true,
            ),
            ("trash", "Delete (Shift to skip confirmation)", over),
            ("folder", show.as_str(), over),
            ("text-input", "Rename", over),
            (star, star_tip, over || starred),
        ];
        let mut right = x + w - 4.0;
        let mut on_button = false;
        let mut pressed = None;
        for (icon, tip, shown) in buttons {
            if !shown {
                continue;
            }
            right -= 25.0;
            let cell = [right, mid - 12.5, 25.0, 25.0];
            on_button |= ui.over(cell);
            if ui.icon_button(id((of, icon)), cell, icon, 14.0, tip, true) {
                pressed = Some(icon);
            }
        }
        let room = right - left - 6.0;
        let name = self.desk.label(info);
        let name = ui.c.fit(&name, room, LABEL);
        ui.text(&name, (left, mid - 9.0), LABEL, Align::Left, ui.t.text);
        let detail = ui.c.fit(&detail(info), room, CAPTION);
        ui.text(
            &detail,
            (left, mid + 10.0),
            CAPTION,
            Align::Left,
            ui.t.muted,
        );

        match pressed {
            Some("plus") => self.desk.add(std::slice::from_ref(info)),
            Some("trash") => {
                self.desk.deleting = Some(vec![info.clone()]);
                if ui.modifiers & SHIFT != 0 {
                    self.desk.confirm_delete();
                }
            }
            Some("folder") => Self::reveal(ui, info.path.clone()),
            Some("text-input") => {
                self.renaming = Some(Renaming::Recording(key));
                ui.focus(id("recording name"), &self.desk.label(info));
            }
            Some(_) => self.desk.toggle_star(info),
            None if !on_button && ui.touch(of, rect).clicked => {
                let picks = ui.modifiers & (CTRL | SHIFT) != 0;
                if picks || !self.desk.picked.is_empty() {
                    self.desk.toggle_pick(info);
                } else if self.double(of, ui.now) {
                    self.desk.add(std::slice::from_ref(info));
                }
            }
            None => {}
        }
    }

    fn picked_bar(&mut self, ui: &mut Ui, [x, y, w, _]: Rect, picked: Vec<Info>) {
        let text = format!("{} selected", picked.len());
        ui.text(&text, (x, y + 14.0), LABEL, Align::Left, ui.t.text);
        let tip = "Clear the selection (Esc)";
        if Self::icon(ui, tip, (x + w - 28.0, y), "close", tip, true) {
            self.desk.picked.clear();
        }
        let wide = (w - GAP) / 2.0;
        let rect = [x, y + 34.0, wide, SMALL_H];
        let (add, delete) = (id("add picked"), id("delete picked"));
        if ui.button(add, rect, "Add", Some("plus"), Look::Primary, true) {
            self.desk.add_picked();
        }
        let rect = [x + wide + GAP, y + 34.0, wide, SMALL_H];
        if ui.button(delete, rect, "Delete", Some("trash"), Look::Plain, true) {
            self.desk.deleting = Some(picked);
        }
    }
}
