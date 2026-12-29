//! The editor on the screen: the library, the preview, the timeline and what is selected.
mod export;
mod inspector;
mod library;
mod preview;
mod progress;
mod sheets;
mod track;

pub use preview::draw_titles;
pub use progress::{Progress, status};
pub use sheets::Naming;

use crate::{
    desk::{Desk, Selected},
    layout::KeyRef,
    settings::REPLAY,
    timeline::{Project, TICKS_PER_SECOND, format_time, format_timecode},
};
use std::{collections::HashMap, path::PathBuf};
use vision_config::keybind::{ALT, CTRL, META, SHIFT};
use vision_hub::{
    Event, Frame, Mouse, PREFS, Request,
    canvas::{Align, CAPTION, Canvas, HEADING, LABEL, Rect, SMALL, Slant, blend},
    menus::whole,
    theme::{SM, fade},
    ui::{Id, Memory, SLOW, Sound, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use vision_hud::photo::Photo;

const BAR: f32 = 48.0;
const TIMELINE: f32 = 214.0;
const TRACK: f32 = 156.0;
const INSPECTOR: f32 = 268.0;
const LEAST_LIBRARY: f32 = 290.0;
const LEAST_EXPORT: f32 = 270.0;
const PAD: f32 = 12.0;
const GAP: f32 = 8.0;
const DOUBLE_CLICK: f64 = 0.35;
/// How far the mouse goes before a press is a drag.
const SLOP: f32 = 4.0;

/// What the game has to do for the editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Close,
    Export,
    /// Vision's menu, and the game's options.
    Mods,
    Options,
}

/// What a line of a menu or of a list does.
#[derive(Clone, Debug)]
enum Act {
    Split(i32),
    Duplicate(usize),
    Copy,
    Delete,
    Reveal(PathBuf),
    GoToKey(KeyRef),
    UseView(KeyRef),
    AddTitle(i32),
    AddKey,
    Paste,
    CutMenus,
    MarkIn(i32),
    MarkOut(i32),
    ClearRange,
    World(Option<String>),
    Project(String),
    Set(&'static str, &'static str),
}

struct Line {
    label: String,
    icon: Option<&'static str>,
    on: bool,
    ticked: bool,
    act: Act,
}

impl Line {
    fn new(label: impl Into<String>, icon: &'static str, act: Act) -> Self {
        Self {
            label: label.into(),
            icon: Some(icon),
            on: true,
            ticked: false,
            act,
        }
    }
    fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    fn choice(label: impl Into<String>, ticked: bool, act: Act) -> Self {
        Self {
            icon: None,
            ticked,
            ..Self::new(label, "", act)
        }
    }
}

/// A menu at the mouse, or the list of a select.
struct Popup {
    of: Id,
    anchor: Rect,
    lines: Vec<Line>,
    /// The press that opened it doesn't close it.
    fresh: bool,
}

#[derive(Clone, PartialEq)]
enum Renaming {
    Project,
    Recording(String),
}

pub struct Studio {
    pub desk: Desk,
    mem: Memory,
    exporting: bool,
    more: bool,
    blade: bool,
    guides: bool,
    path: bool,
    shortcuts: bool,
    popup: Option<Popup>,
    /// What the inspector is for: its fields are let go of with it.
    inspected: Selected,
    renaming: Option<Renaming>,
    drag: track::Drag,
    /// How far the timeline is scrolled, and what a zoom keeps in place: a tick and its x.
    scroll: f32,
    anchor: Option<(f32, f32)>,
    followed: i32,
    snapped: (Option<f32>, Option<f32>),
    photos: HashMap<(PathBuf, i32), Photo>,
    clicked: Option<(Id, f64)>,
    /// The project before a title was typed in or slid.
    before: Option<Project>,
    path_cache: preview::PathCache,
    /// Where in the window the picture is with nothing over it, as parts of its size.
    bare: Option<Rect>,
    /// A video is being made.
    making: Option<progress::Making>,
    asked: Vec<Ask>,
}

impl Studio {
    pub fn new(desk: Desk) -> Self {
        Self {
            desk,
            mem: Memory::default(),
            exporting: false,
            more: false,
            blade: false,
            guides: false,
            path: false,
            shortcuts: false,
            popup: None,
            inspected: Selected::Nothing,
            renaming: None,
            drag: track::Drag::None,
            scroll: 0.0,
            anchor: None,
            followed: -1,
            snapped: (None, None),
            photos: HashMap::new(),
            clicked: None,
            before: None,
            path_cache: preview::PathCache::default(),
            bare: None,
            making: None,
            asked: Vec::new(),
        }
    }

    pub fn take_asked(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asked)
    }
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.mem.requests)
    }
    /// Whether the window as it was drawn last has a picture the library would like.
    pub fn wants_picture(&mut self) -> bool {
        self.bare.is_some() && self.desk.wants_thumbnail()
    }
    /// That window, RGBA.
    pub fn add_picture(&mut self, [w, h]: [u32; 2], rgba: &[u8]) {
        let Some(at) = self.bare else { return };
        let part = |part: f32, of: u32| ((part * of as f32).round() as u32).min(of);
        let (x0, y0) = (part(at[0], w), part(at[1], h));
        let (x1, y1) = (part(at[0] + at[2], w), part(at[1] + at[3], h));
        let mut rgb = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 3) as usize);
        for y in y0..y1 {
            let row = (y * w + x0) as usize * 4..(y * w + x1) as usize * 4;
            let Some(row) = rgba.get(row) else { return };
            let pixels = row.as_chunks::<4>().0.iter();
            rgb.extend(pixels.flat_map(|p| [p[0], p[1], p[2]]));
        }
        self.desk.add_thumbnail([x1 - x0, y1 - y0], &rgb);
    }
    /// Every key is a letter now.
    pub fn is_typing(&self) -> bool {
        self.mem.edit.is_some()
    }
    /// What the export page has to say against the settings.
    fn problem() -> Option<String> {
        let r = REPLAY.get();
        let aims = r.size != crate::export::SizeTarget::Best;
        crate::ffmpeg::format_problem(r.encoder, r.container, r.color_format, aims)
    }

    /// Draws the editor over the game as it was drawn so far, which the preview shows.
    pub fn draw(&mut self, frame: Frame) {
        let prefs = PREFS.get();
        let (place, bounds) = whole(frame.screen, frame.gui, prefs.size);
        let aspect = frame.screen.0 / frame.screen.1.max(1.0);
        let theme = prefs.theme();
        let canvas = Canvas {
            batch: frame.batch,
            atlas: frame.atlas,
            place,
            alpha: 1.0,
            round: theme.round,
            slant: Slant::default(),
        };
        let mut mem = std::mem::take(&mut self.mem);
        let mut ui = Ui::new(
            canvas,
            frame.host,
            frame.store,
            frame.modules,
            theme,
            &mut mem,
            frame.events,
            place.to_design(frame.mouse),
            frame.now,
            prefs.motion,
        );
        let ui = &mut ui;
        ui.modifiers = frame.modifiers;
        ui.bounds = bounds;
        if self.desk.steering {
            // Nothing is pointed at while the mouse turns the camera.
            ui.mouse = (-1e4, -1e4);
        }
        if self.making.is_some() {
            self.bare = None;
            self.progress(ui);
            ui.finish();
            let asked = std::mem::replace(&mut self.mem, mem);
            self.mem.join(asked);
            return;
        }
        self.keys(ui);
        if self.inspected != self.desk.selected {
            self.inspected = self.desk.selected.clone();
            ui.mem.edit = None;
        }
        self.pages(ui, aspect);
        if self.popup.is_some() || self.shortcuts || self.desk.deleting.is_some() {
            self.bare = None;
        }
        self.menu(ui);
        self.delete_sheet(ui);
        self.shortcut_sheet(ui);
        ui.finish();
        let asked = std::mem::replace(&mut self.mem, mem);
        self.mem.join(asked);
        if self.before.is_some() && self.mem.edit.is_none() && self.mem.held.is_none() {
            self.finish_title();
        }
    }

    fn finish_title(&mut self) {
        if let Some(before) = self.before.take() {
            self.desk.finish_drag(before);
        }
    }
    /// The project now, kept until the change that goes on is over.
    fn begin_title(&mut self) {
        if self.before.is_none() {
            self.before = Some(self.desk.project.clone());
        }
    }

    fn pages(&mut self, ui: &mut Ui, aspect: f32) {
        let [_, _, w, h] = ui.bounds;
        let exporting = self.exporting && !self.desk.clips().is_empty();
        let pane = |bottom: f32, least: f32| {
            let stage = h - BAR - bottom - 2.0;
            (w - stage * 16.0 / 9.0 - 1.0).max(least)
        };
        let (library, video) = (pane(TIMELINE, LEAST_LIBRARY), pane(BAR, LEAST_EXPORT));
        let inspecting = self.inspecting();
        let slide = |ui: &mut Ui, name, on: bool, width: f32| {
            ui.ease(id(("pane", name)), if on { width } else { 0.0 }, SLOW)
        };
        let left = slide(ui, "library", !exporting, library);
        let inspector = slide(ui, "inspector", !exporting && inspecting, INSPECTOR);
        let export = slide(ui, "export", exporting, video);
        let bottom = ui.ease(id("track"), if exporting { BAR } else { TIMELINE }, SLOW);
        let (top, high) = (BAR + 1.0, h - BAR - bottom - 2.0);
        let right = inspector + export;
        let stage = [left, top, w - left - right, high];
        self.preview(ui, stage, aspect);

        let line = blend(ui.t.sidebar, ui.t.text, 0.1) | 0xFF00_0000;
        if left > 0.0 {
            let area = [left - library, top, library, high];
            ui.c.rect([0.0, top, left, high], 0.0, ui.t.sidebar);
            self.library(ui, vision_hub::canvas::inset(area, PAD));
            ui.c.rect([left - 1.0, top, 1.0, high], 0.0, line);
        }
        if right > 0.0 {
            let area = [w - right, top, right, high];
            ui.c.rect(area, 0.0, ui.t.sidebar);
            ui.clip(area, |ui| {
                if inspector > 0.0 {
                    let area = [area[0], top, INSPECTOR, high];
                    self.inspector(ui, vision_hub::canvas::inset(area, PAD));
                } else {
                    let area = [area[0], top, video, high];
                    self.video(ui, vision_hub::canvas::inset(area, PAD));
                }
            });
            ui.c.rect([area[0], top, 1.0, high], 0.0, line);
        }
        self.top_bar(ui, [0.0, 0.0, w, BAR], exporting);
        ui.c.rect([0.0, BAR, w, 1.0], 0.0, line);
        let pane = [0.0, h - bottom, w, bottom];
        ui.c.rect(pane, 0.0, ui.t.sidebar);
        ui.c.rect([0.0, h - bottom - 1.0, w, 1.0], 0.0, line);
        ui.clip(pane, |ui| {
            self.tools(ui, [PAD, pane[1], w - 2.0 * PAD, BAR], !exporting);
            if !exporting && !self.desk.clips().is_empty() {
                self.track(ui, [PAD, pane[1] + BAR, w - 2.0 * PAD, TRACK]);
            }
        });
    }

    fn icon(ui: &mut Ui, name: &str, at: (f32, f32), icon: &str, tip: &str, on: bool) -> bool {
        let rect = [at.0, at.1, 28.0, 28.0];
        ui.icon_button(id(("icon", name)), rect, icon, 16.0, tip, on)
    }

    fn top_bar(&mut self, ui: &mut Ui, bar: Rect, exporting: bool) {
        ui.c.rect(bar, 0.0, ui.t.sidebar);
        let y = (BAR - 28.0) / 2.0;
        if Self::icon(
            ui,
            "close",
            (PAD, y),
            "left-arrow",
            "Close the editor",
            true,
        ) {
            self.asked.push(Ask::Close);
        }
        let mut x = PAD + 36.0;
        let clips = !self.desk.clips().is_empty();
        for (page, title, on) in [(false, "Edit", true), (true, "Export", clips)] {
            let wide = ui.c.width(title, LABEL) + 28.0;
            let rect = [x, 0.0, wide, BAR];
            let picked = page == exporting;
            let touch = if on {
                ui.touch(id(("page", page)), rect)
            } else {
                Default::default()
            };
            let lit = ui.flag(id(("page lit", page)), touch.over || picked);
            let ink = fade(
                blend(ui.t.muted, ui.t.text, lit),
                if on { 1.0 } else { 0.4 },
            );
            ui.text(
                title,
                (x + wide / 2.0, BAR / 2.0),
                LABEL,
                Align::Centre,
                ink,
            );
            let under = ui.flag(id(("page line", page)), picked);
            ui.c.rect([x, BAR - 2.0, wide, 2.0], 0.0, fade(ui.t.accent, under));
            if touch.clicked && !picked {
                ui.mem.sound(Sound::Click);
                self.exporting = page;
            }
            x += wide;
        }
        self.project_picker(ui, x + 16.0);
        let mut x = bar[2] - PAD - 28.0;
        for (icon, tip) in [
            ("eye", "Options"),
            ("settings", "Mods"),
            ("keyboard", "Keyboard shortcuts (?)"),
            ("folder", "Open the replay folder"),
        ] {
            if Self::icon(ui, tip, (x, y), icon, tip, true) {
                match icon {
                    "eye" => self.asked.push(Ask::Options),
                    "settings" => self.asked.push(Ask::Mods),
                    "keyboard" => self.shortcuts = true,
                    _ => {
                        let folder = self.desk.folder().to_owned();
                        _ = std::fs::create_dir_all(&folder);
                        ui.mem.requests.push(Request::OpenFolder(folder));
                    }
                }
            }
            x -= 32.0;
        }
    }

    fn project_picker(&mut self, ui: &mut Ui, x: f32) {
        let y = (BAR - SMALL_H) / 2.0;
        let rect = [x, y, 200.0, SMALL_H];
        if self.renaming == Some(Renaming::Project) {
            let name = self.desk.name.clone();
            if let Some(name) = Self::name_field(ui, id("project name"), rect, &name) {
                self.desk.rename_project(&name);
                self.renaming = None;
            }
        } else {
            let of = id("project");
            let name = self.desk.name.clone();
            if self.select(ui, of, rect, &name) {
                let mut names = self.desk.projects.clone();
                if !names.contains(&name) {
                    names.push(name.clone());
                }
                let line = |n: String| Line::choice(n.clone(), n == name, Act::Project(n));
                self.open_popup(of, rect, names.into_iter().map(line).collect());
            }
        }
        let y = (BAR - 28.0) / 2.0;
        let tip = "Rename this project";
        if Self::icon(ui, tip, (x + 206.0, y), "text-input", tip, true) {
            self.renaming = Some(Renaming::Project);
            let name = self.desk.name.clone();
            ui.focus(id("project name"), &name);
        }
        let tip = "New project. Your current one stays saved";
        if Self::icon(ui, tip, (x + 236.0, y), "plus", tip, true) {
            self.desk.new_project();
        }
    }

    /// A name being typed. It once that is over: as typed, or as it was after Escape.
    fn name_field(ui: &mut Ui, of: Id, rect: Rect, name: &str) -> Option<String> {
        const MOST: usize = 64;
        let look = Field {
            keeps: true,
            ..Field::default()
        };
        let typed = ui.mem.edit.as_ref().filter(|e| e.id == of);
        let typed = typed.map(|e| e.text.clone());
        let away = ui.pressed(Mouse::Left) && !ui.over(rect);
        let (out, text) = ui.field(of, rect, name, "", look, true);
        let done = if out.left {
            Some(name.to_owned())
        } else if out.entered || away {
            Some(typed.filter(|_| away).unwrap_or(text))
        } else {
            None
        };
        if done.is_some() {
            ui.mem.edit = None;
        }
        done.map(|n| n.chars().take(MOST).collect())
    }

    /// A box that opens a list; whether it was pressed.
    fn select(&mut self, ui: &mut Ui, of: Id, rect: Rect, label: &str) -> bool {
        let open = self.popup.as_ref().is_some_and(|p| p.of == of);
        let touch = ui.touch(of, rect);
        let lit = ui.flag(id((of, "lit")), touch.over || open);
        ui.face(rect, SM, ui.t.control, lit);
        let mid = rect[1] + rect[3] / 2.0;
        let label = ui.c.fit(label, rect[2] - 40.0, LABEL);
        ui.text(&label, (rect[0] + 12.0, mid), LABEL, Align::Left, ui.t.text);
        let icon = if open { "up" } else { "down" };
        ui.c.icon(icon, (rect[0] + rect[2] - 18.0, mid), 14.0, ui.t.muted);
        if touch.clicked {
            ui.mem.sound(Sound::Click);
        }
        touch.clicked && !open
    }
    fn open_popup(&mut self, of: Id, anchor: Rect, lines: Vec<Line>) {
        self.popup = Some(Popup {
            of,
            anchor,
            lines,
            fresh: true,
        });
    }

    fn menu(&mut self, ui: &mut Ui) {
        const ROW: f32 = 32.0;
        let Some(mut popup) = self.popup.take() else {
            return;
        };
        let [_, _, bw, bh] = ui.bounds;
        let [ax, ay, aw, ah] = popup.anchor;
        let widest = popup.lines.iter().map(|l| ui.c.width(&l.label, LABEL));
        let w = (widest.fold(0.0, f32::max) + 76.0).max(aw).max(190.0);
        let full = popup.lines.len() as f32 * ROW;
        let h = (full + 8.0).min(bh * 0.6);
        let x = ax.min(bw - w - 8.0);
        let y = if ay + ah + 4.0 + h > bh - 8.0 {
            (ay - h - 4.0).max(8.0)
        } else {
            ay + ah + 4.0
        };
        let rect = [x, y, w, h];
        let mut picked = None;
        let bounds = ui.bounds;
        let away = ui.above(bounds, |ui| {
            ui.c.rect(rect, SM, ui.t.popup);
            ui.c.border(rect, SM, ui.t.border);
            let area = [x + 4.0, y + 4.0, w - 8.0, h - 8.0];
            ui.scroll(id(("popup", popup.of)), area, |ui, top| {
                for (i, line) in popup.lines.iter().enumerate() {
                    let row = [area[0], top + i as f32 * ROW, area[2], ROW];
                    let (label, icon) = (&line.label, line.icon.filter(|i| !i.is_empty()));
                    let pressed =
                        vision_hub::popups::entry(ui, row, i, icon, label, line.ticked, line.on);
                    if pressed {
                        ui.mem.sound(Sound::Click);
                        picked = Some(i);
                    }
                }
                top + full
            });
            (ui.pressed(Mouse::Left) || ui.pressed(Mouse::Right)) && !ui.over(rect)
        });
        match picked {
            Some(i) => {
                let act = popup.lines.into_iter().nth(i).map(|l| l.act);
                self.act(ui, act);
            }
            None if away && !popup.fresh || ui.take_key("key.keyboard.escape", 0) => {}
            None => {
                popup.fresh = false;
                self.popup = Some(popup);
            }
        }
    }

    fn act(&mut self, ui: &mut Ui, act: Option<Act>) {
        let desk = &mut self.desk;
        match act {
            None => {}
            Some(Act::Split(at)) => desk.cut_at(at),
            Some(Act::Duplicate(i)) => desk.duplicate(i),
            Some(Act::Copy) => desk.copy_selected(),
            Some(Act::Delete) => desk.delete_selected(),
            Some(Act::Reveal(file)) => Self::reveal(ui, file),
            Some(Act::GoToKey(key)) => desk.jump_to_key(key),
            Some(Act::UseView(key)) => desk.key_to_view(key),
            Some(Act::AddTitle(at)) => desk.add_title(at),
            Some(Act::AddKey) => desk.add_key(),
            Some(Act::Paste) => desk.paste(),
            Some(Act::CutMenus) => desk.remove_menus(),
            Some(Act::MarkIn(at)) => desk.mark_in(at),
            Some(Act::MarkOut(at)) => desk.mark_out(at),
            Some(Act::ClearRange) => desk.clear_range(),
            Some(Act::World(world)) => desk.world = world,
            Some(Act::Project(name)) => desk.open_project(&name),
            Some(Act::Set(key, value)) => {
                use vision_config::Module as _;
                REPLAY.set(key, vision_config::Value::Text(value.into()));
                crate::settings::settle(key);
            }
        }
    }
    fn reveal(ui: &mut Ui, file: PathBuf) {
        let folder = file.parent().map_or(file.clone(), Into::into);
        ui.mem.requests.push(Request::OpenFolder(folder));
    }

    fn export_now(&mut self) {
        if !self.desk.clips().is_empty() && Self::problem().is_none() {
            self.asked.push(Ask::Export);
        }
    }

    /// The row over the timeline.
    fn tools(&mut self, ui: &mut Ui, row: Rect, editing: bool) {
        let [left, top, w, h] = row;
        let y = top + (h - SMALL_H) / 2.0;
        let mid = top + h / 2.0;
        let clips = !self.desk.clips().is_empty();
        let playing = self.desk.playing;
        let mut x = left;
        let button = |ui: &mut Ui, x: &mut f32, name: &str, icon: Drawn, tip: &str, on, lit| {
            let wide = ui.c.width(name, LABEL) + 44.0;
            let rect = [*x, y, wide, SMALL_H];
            let look = if lit { Look::Primary } else { Look::Plain };
            let pressed = ui.button(id(("tool", tip)), rect, "", None, look, on);
            let ink = if lit { ui.t.on_accent } else { ui.t.text };
            let ink = fade(ink, if on { 1.0 } else { 0.4 });
            icon.draw(ui, (rect[0] + 18.0, mid), ink);
            ui.text(name, (rect[0] + 32.0, mid), LABEL, Align::Left, ink);
            ui.tip(rect, tip);
            *x += wide + 4.0;
            pressed
        };
        let (name, icon) = if playing {
            ("Pause", Drawn::Pause)
        } else {
            ("Play", Drawn::Icon("play"))
        };
        let tip = "Play or pause (Space or K). J and L shuttle. Comma and period step one tick";
        if button(ui, &mut x, name, icon, tip, clips, false) {
            self.desk.toggle_playing();
        }
        x = left + 96.0;
        let time = format!(
            "{} / {}",
            format_timecode(self.desk.playhead),
            format_time(self.desk.total())
        );
        ui.text(&time, (x, mid), LABEL, Align::Left, ui.t.text);
        x += 122.0;
        let (shuttle, back) = (self.desk.shuttle, self.desk.reversing);
        if back || playing && shuttle > 1 {
            let text = format!("{}{shuttle}×", if back { "-" } else { "" });
            ui.text(&text, (x - 10.0, mid), SMALL, Align::Left, ui.t.muted);
        }
        x += 22.0;
        if !editing {
            return;
        }
        let live = self.desk.live() || self.desk.fly.is_some();
        let inspecting = self.inspecting();
        for (name, icon, tip, on, lit) in [
            (
                "Split",
                Drawn::Icon("scissors"),
                "Split (S or Ctrl+K). C is the blade tool, V goes back",
                clips,
                self.blade,
            ),
            (
                "Delete",
                Drawn::Icon("trash"),
                "Delete (Del). Ctrl+Del removes every clip",
                inspecting,
                false,
            ),
            (
                "Title",
                Drawn::Icon("text"),
                "Add a title at the playhead (T)",
                clips,
                false,
            ),
            (
                "Free camera",
                Drawn::Icon("camera"),
                "Fly the camera around the replay (F)",
                live,
                self.desk.fly.is_some(),
            ),
            (
                "Keyframe",
                Drawn::Key,
                "Save the current view as a camera keyframe (I). [ and ] jump between keyframes",
                clips,
                false,
            ),
            (
                "Guides",
                Drawn::Icon("grid"),
                "Show rule-of-thirds and center guides. Never shown in exports",
                true,
                self.guides,
            ),
            (
                "Path",
                Drawn::Path,
                "Show the camera path, blue (slow) to red (fast). Never shown in exports",
                true,
                self.path,
            ),
        ] {
            if name == "Free camera" {
                x += 12.0;
            }
            if button(ui, &mut x, name, icon, tip, on, lit) {
                match name {
                    "Split" => self.desk.cut_at(self.desk.playhead),
                    "Delete" => self.desk.delete_selected(),
                    "Title" => self.desk.add_title(self.desk.playhead),
                    "Free camera" => self.desk.toggle_flying(),
                    "Keyframe" => self.desk.add_key(),
                    "Guides" => self.guides = !self.guides,
                    _ => self.path = !self.path,
                }
            }
        }
        let (undo, redo, zoom) = (self.desk.can_undo(), self.desk.can_redo(), self.desk.zoom);
        let mut x = left + w - 28.0;
        for (icon, tip, on) in [
            ("plus", "Zoom in (=)", zoom < crate::desk::MAX_ZOOM),
            ("minus", "Zoom out (-)", zoom > 1.0),
            ("redo", "Redo (Ctrl+Shift+Z)", redo),
            ("undo", "Undo (Ctrl+Z)", undo),
        ] {
            if Self::icon(ui, tip, (x, y + 2.0), icon, tip, on) {
                match icon {
                    "plus" => self.desk.zoom_by(2.0),
                    "minus" => self.desk.zoom_by(0.5),
                    "redo" => self.desk.redo(),
                    _ => self.desk.undo(),
                }
            }
            x -= if icon == "minus" { 42.0 } else { 30.0 };
        }
        if self.desk.has_menu_time() {
            let tip = "Remove every moment a menu was open (shown in blue)";
            let wide = ui.c.width("Cut out menus", LABEL) + 44.0;
            let mut x = x + 28.0 - 12.0 - wide;
            if button(
                ui,
                &mut x,
                "Cut out menus",
                Drawn::Icon("eye-off"),
                tip,
                true,
                false,
            ) {
                self.desk.remove_menus();
            }
        }
    }

    /// The keys that do something here.
    fn keys(&mut self, ui: &mut Ui) {
        if ui.mem.edit.is_some() {
            return;
        }
        for event in std::mem::take(&mut ui.events) {
            let taken = match &event {
                Event::Key { name, modifiers } => {
                    let name = name.trim_start_matches("key.keyboard.").to_owned();
                    self.key(&name, *modifiers)
                }
                Event::KeyUp(name) => {
                    self.steer(name.trim_start_matches("key.keyboard."), false);
                    true
                }
                Event::Text('?') if self.desk.deleting.is_none() => {
                    self.shortcuts = !self.shortcuts;
                    self.desk.release_mouse();
                    true
                }
                Event::Scroll(lines) if self.desk.steering => {
                    self.wheel(*lines, ui.modifiers);
                    true
                }
                _ => false,
            };
            if !taken {
                ui.events.push(event);
            }
        }
    }
    fn wheel(&mut self, lines: f32, modifiers: u8) {
        let Some(fly) = &mut self.desk.fly else {
            return;
        };
        if modifiers & CTRL != 0 {
            fly.zoom(-lines);
        } else if modifiers & ALT != 0 {
            fly.roll(-lines * 2.0);
        } else {
            self.desk.fly_speed.change(lines);
        }
    }
    /// A key of the free camera went down or up. Whether it is one.
    fn steer(&mut self, name: &str, down: bool) -> bool {
        let held = &mut self.desk.held;
        let key = match name {
            "w" => &mut held.forward,
            "s" => &mut held.back,
            "a" => &mut held.left,
            "d" => &mut held.right,
            "space" => &mut held.up,
            "left.shift" | "right.shift" => &mut held.down,
            "left.control" | "right.control" => &mut held.boost,
            "q" => &mut held.tilt_left,
            "e" => &mut held.tilt_right,
            "z" => &mut held.zoom_in,
            "x" => &mut held.zoom_out,
            _ => return false,
        };
        *key = down;
        true
    }

    fn key(&mut self, name: &str, modifiers: u8) -> bool {
        let escape = name == "escape";
        if self.desk.deleting.is_some() {
            if escape {
                self.desk.deleting = None;
            }
            return true;
        }
        if self.shortcuts {
            self.shortcuts &= !escape;
            return true;
        }
        if self.popup.is_some() {
            self.popup = None;
            if escape {
                return true;
            }
        }
        if escape && !self.desk.picked.is_empty() {
            self.desk.picked.clear();
            return true;
        }
        if self.desk.fly.is_some() {
            if self.desk.steering && self.steer(name, true) {
                return true;
            }
            match name {
                "escape" => {
                    if self.desk.steering {
                        self.desk.release_mouse();
                    } else {
                        self.desk.stop_flying();
                    }
                    return true;
                }
                "r" => {
                    if let Some(fly) = &mut self.desk.fly {
                        fly.reset_lens();
                    }
                    return true;
                }
                _ => {}
            }
        }
        let shift = modifiers & SHIFT != 0;
        let desk = &mut self.desk;
        let here = desk.playhead;
        if modifiers & (CTRL | META) != 0 {
            match name {
                "z" if shift => desk.redo(),
                "z" => desk.undo(),
                "y" => desk.redo(),
                "k" | "b" => desk.cut_at(here),
                "x" => desk.cut_selected(),
                "c" => desk.copy_selected(),
                "v" => desk.paste(),
                "a" => desk.select_all(),
                "delete" => desk.clear(),
                "m" | "e" => self.export_now(),
                "equal" => desk.zoom_by(2.0),
                "minus" => desk.zoom_by(0.5),
                _ => return false,
            }
            return true;
        }
        let second = if shift { TICKS_PER_SECOND } else { 1 };
        match name {
            "escape" => self.asked.push(Ask::Close),
            "space" | "k" => desk.toggle_playing(),
            "j" => desk.shuttle_back(),
            "l" => desk.shuttle_forward(),
            "s" => desk.cut_at(here),
            "t" => desk.add_title(here),
            "f" => desk.toggle_flying(),
            "i" if shift => desk.mark_in(here),
            "i" => desk.add_key(),
            "o" if shift => desk.mark_out(here),
            "x" if shift => desk.clear_range(),
            "left.bracket" => desk.previous_key(),
            "right.bracket" => desk.next_key(),
            "c" | "b" => self.blade = true,
            "v" | "a" => self.blade = false,
            "q" => desk.trim_to_playhead(false),
            "w" => desk.trim_to_playhead(true),
            "delete" | "backspace" => desk.delete_selected(),
            "left" => desk.step(-second),
            "right" => desk.step(second),
            "comma" => desk.step(-1),
            "period" => desk.step(1),
            "up" => desk.previous_edit(),
            "down" => desk.next_edit(),
            "home" => desk.seek_to(0),
            "end" => desk.seek_to(desk.total()),
            "equal" => desk.zoom_by(2.0),
            "minus" => desk.zoom_by(0.5),
            "backslash" => desk.zoom = 1.0,
            "z" if shift => desk.zoom = 1.0,
            _ => return false,
        }
        true
    }

    /// Whether `of` was clicked twice in a row.
    fn double(&mut self, of: Id, now: f64) -> bool {
        let twice = self
            .clicked
            .is_some_and(|(last, at)| last == of && now - at < DOUBLE_CLICK);
        self.clicked = (!twice).then_some((of, now));
        twice
    }
}

/// An icon of the set, or one the set doesn't have.
#[derive(Clone, Copy)]
enum Drawn {
    Icon(&'static str),
    Pause,
    Key,
    Path,
}

impl Drawn {
    fn draw(self, ui: &mut Ui, (x, y): (f32, f32), ink: u32) {
        match self {
            Self::Icon(name) => ui.c.icon(name, (x, y), 15.0, ink),
            Self::Pause => {
                for x in [x - 5.0, x + 1.5] {
                    ui.c.rect([x, y - 6.0, 3.5, 12.0], 1.0, ink);
                }
            }
            Self::Key => diamond(ui, (x, y), 6.0, Some(1.5), ink),
            Self::Path => {
                let curve: Vec<(f32, f32)> = (0..=12)
                    .map(|i| {
                        let t = i as f32 / 12.0;
                        (
                            x - 6.0 + 12.0 * t,
                            y - 4.5 * (t * std::f32::consts::TAU).sin(),
                        )
                    })
                    .collect();
                ui.c.path(&curve, false, 1.5, ink);
                ui.c.circle(curve[0], 2.5, ink);
                ui.c.circle(curve[12], 2.5, ink);
            }
        }
    }
}

/// The mark of a camera key, filled or as a `line`.
fn diamond(ui: &mut Ui, (x, y): (f32, f32), half: f32, line: Option<f32>, ink: u32) {
    let edge = [(x, y - half), (x + half, y), (x, y + half), (x - half, y)];
    match line {
        Some(width) => ui.c.path(&edge, true, width, ink),
        None => ui.c.shape((x, y), &edge, ink),
    }
}

/// A small heading in a panel; where what is under it begins.
fn heading(ui: &mut Ui, text: &str, (x, y): (f32, f32)) -> f32 {
    ui.text(text, (x, y + 18.0), SMALL, Align::Left, ui.t.muted);
    y + 32.0
}

/// Words that go on over several lines; where they end.
fn words(ui: &mut Ui, text: &str, (x, y): (f32, f32), w: f32, ink: u32) -> f32 {
    let lines = ui.c.wrap(text, w, SMALL);
    for (i, line) in lines.iter().enumerate() {
        let at = (x, y + 8.0 + i as f32 * 16.0);
        ui.text(line, at, SMALL, Align::Left, ink);
    }
    y + lines.len() as f32 * 16.0
}

/// Chips in as many rows as they need. The one pressed, and where they end.
fn chips(
    ui: &mut Ui,
    of: Id,
    (x, y): (f32, f32),
    w: f32,
    labels: &[&str],
    picked: Option<usize>,
) -> (Option<usize>, f32) {
    const H: f32 = 27.0;
    let (mut cx, mut cy, mut out) = (x, y, None);
    for (i, label) in labels.iter().enumerate() {
        let wide = ui.c.width(label, SMALL) + 20.0;
        if cx > x && cx + wide > x + w {
            (cx, cy) = (x, cy + H + 4.0);
        }
        let rect = [cx, cy, wide, H];
        let touch = ui.touch(id((of, i)), rect);
        let on = ui.flag(id((of, i, "on")), picked == Some(i));
        let lit = ui.flag(id((of, i, "lit")), touch.over);
        ui.c.rect(rect, SM, blend(ui.t.chip, ui.t.accent, on));
        ui.c.rect(rect, SM, fade(ui.t.text, 0.08 * lit));
        let ink = blend(ui.t.text, ui.t.on_accent, on);
        ui.text(
            label,
            (cx + wide / 2.0, cy + H / 2.0),
            SMALL,
            Align::Centre,
            ink,
        );
        if touch.clicked && picked != Some(i) {
            ui.mem.sound(Sound::Click);
            out = Some(i);
        }
        cx += wide + 4.0;
    }
    (out, cy + H)
}
