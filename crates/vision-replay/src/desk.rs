//! The editor's state: the project and its edits, the library, what is selected, where the
//! playhead is and what the preview has to show. Nothing here draws.
use crate::{
    camera::{CameraKey, Pose, pose_at, with_key},
    ffmpeg,
    file::{Clip as Span, Marker, Reader, copy, kind},
    fly::{Fly, Held, Speed},
    highlights::Kind,
    layout::KeyRef,
    library::{self, Info, Thumbnail},
    record::Folders,
    settings::{REPLAY, limit_encoders},
    timeline::*,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::SystemTime,
};

const MAX_SHUTTLE: i32 = 8;
const REVERSE_STEP: i32 = TICKS_PER_SECOND / 2;
pub const MAX_ZOOM: f32 = 64.0;
const TITLE_TICKS: i32 = 3 * TICKS_PER_SECOND;
/// The click that opens and closes a menu goes with it.
const MENU_SOUND_TICKS: i32 = 3;
const DEFAULT_PROJECT: &str = "Untitled";
/// What a file's name may not have.
pub const NAME_UNSAFE: &str = "<>:\"/\\|?*";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LibraryTab {
    #[default]
    All,
    Recordings,
    Clips,
    Starred,
}

impl LibraryTab {
    pub const ALL: [Self; 4] = [Self::All, Self::Recordings, Self::Clips, Self::Starred];
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Recordings => "Recordings",
            Self::Clips => "Clips",
            Self::Starred => "Favorites",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipFilter {
    #[default]
    All,
    Manual,
    Auto,
    Combo,
    Kill,
    Bed,
}

impl ClipFilter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Manual,
        Self::Auto,
        Self::Combo,
        Self::Kill,
        Self::Bed,
    ];
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Manual => "Manual",
            Self::Auto => "Auto",
            Self::Combo => "Combos",
            Self::Kill => "Kills",
            Self::Bed => "Beds",
        }
    }
    pub fn takes(self, kind: Option<Kind>) -> bool {
        match self {
            Self::All => true,
            Self::Manual => kind.is_none(),
            Self::Auto => kind.is_some(),
            Self::Combo => kind == Some(Kind::Combo),
            Self::Kill => matches!(kind, Some(Kind::Kill | Kind::FinalKill)),
            Self::Bed => kind == Some(Kind::Bed),
        }
    }
}

/// What on the timeline the next action is about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selected {
    #[default]
    Nothing,
    Clips(BTreeSet<usize>),
    Title(usize),
    Key(KeyRef),
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    names: BTreeMap<String, String>,
    starred: BTreeSet<String>,
    project: Option<String>,
}

/// Something to tell the player.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub bad: bool,
}

/// What the preview shows right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub file: PathBuf,
    pub tick: i32,
    /// It is where it was last sent, with the world there drawn.
    pub settled: bool,
    /// Where the picture is seen from.
    pub view: Option<Pose>,
}

/// What the preview should show.
#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    pub file: PathBuf,
    /// Go here first.
    pub seek: Option<i32>,
    pub playing: bool,
    /// Of the recording's time.
    pub speed: f64,
}

type Stamp = [Option<(SystemTime, u64)>; 2];
type Scan = (PathBuf, Stamp, Info);

pub struct Desk {
    root: PathBuf,
    folders: Folders,
    protocol: i32,
    pub project: Project,
    pub name: String,
    pub projects: Vec<String>,
    history: History,
    prefs: Prefs,
    pub library: Vec<Info>,
    scans: HashMap<PathBuf, (Stamp, Info)>,
    thumbnails: HashMap<PathBuf, Arc<Vec<Thumbnail>>>,
    scanner: Option<mpsc::Receiver<Scan>>,
    pub selected: Selected,
    /// The title that was just added, whose text is typed next.
    pub fresh_title: bool,
    pub playhead: i32,
    pub playing: bool,
    pub reversing: bool,
    pub shuttle: i32,
    scrubbing: bool,
    /// The clip the playhead is in.
    playing_clip: usize,
    seek: Option<i32>,
    shown: Option<Shown>,
    pub zoom: f32,
    pub tab: LibraryTab,
    pub filter: ClipFilter,
    pub world: Option<String>,
    pub picked: BTreeSet<String>,
    pub deleting: Option<Vec<Info>>,
    clipboard: Option<Clip>,
    pub fly: Option<Fly>,
    /// The mouse turns the free camera.
    pub steering: bool,
    pub held: Held,
    pub fly_speed: Speed,
    notices: Vec<Notice>,
}

impl Desk {
    /// `root` is Vision's folder.
    pub fn open(root: &Path, protocol: i32) -> Self {
        let mut desk = Self {
            root: root.join("replay"),
            folders: REPLAY.get().folders(root),
            protocol,
            project: Project::default(),
            name: DEFAULT_PROJECT.into(),
            projects: Vec::new(),
            history: History::default(),
            prefs: Prefs::default(),
            library: Vec::new(),
            scans: HashMap::new(),
            thumbnails: HashMap::new(),
            scanner: None,
            selected: Selected::Nothing,
            fresh_title: false,
            playhead: 0,
            playing: false,
            reversing: false,
            shuttle: 1,
            scrubbing: false,
            playing_clip: 0,
            seek: None,
            shown: None,
            zoom: 1.0,
            tab: LibraryTab::All,
            filter: ClipFilter::All,
            world: None,
            picked: BTreeSet::new(),
            deleting: None,
            clipboard: None,
            fly: None,
            steering: false,
            held: Held::default(),
            fly_speed: Speed::default(),
            notices: Vec::new(),
        };
        desk.prefs = read_prefs(&desk.root);
        desk.projects = desk.list_projects();
        let last = desk.prefs.project.clone();
        let last = last.filter(|l| desk.projects.contains(l));
        if let Some(name) = last.or_else(|| desk.projects.first().cloned()) {
            desk.name = name;
        }
        desk.project = desk.read_project(&desk.name.clone());
        desk.rescan();
        desk.seek_to(0);
        desk
    }

    /// The editor is shown again: the library may have grown.
    pub fn rescan(&mut self) {
        let (send, receive) = mpsc::channel();
        let (folders, protocol) = (self.folders.clone(), self.protocol);
        let known: HashMap<PathBuf, Stamp> =
            self.scans.iter().map(|(p, s)| (p.clone(), s.0)).collect();
        let started = thread::Builder::new()
            .name("vision-replay-library".into())
            .spawn(move || {
                for path in library::list(&folders) {
                    let stamp = stamp(&path);
                    if known.get(&path) == Some(&stamp) {
                        continue;
                    }
                    let info = library::scan(&path, protocol);
                    if send.send((path, stamp, info)).is_err() {
                        return;
                    }
                }
            });
        self.scanner = started.ok().map(|_| receive);
        let gone = |p: &PathBuf| !p.exists();
        self.scans.retain(|p, _| !gone(p));
        self.list_library();
    }
    pub fn scanning(&self) -> bool {
        self.scanner.is_some()
    }
    fn take_scans(&mut self) {
        let Some(scanner) = &self.scanner else {
            return;
        };
        let mut found = Vec::new();
        let done = loop {
            match scanner.try_recv() {
                Ok(scan) => found.push(scan),
                Err(e) => break e == mpsc::TryRecvError::Disconnected,
            }
        };
        if done {
            self.scanner = None;
        }
        if !found.is_empty() {
            for (path, stamp, info) in found {
                self.thumbnails.remove(&path);
                self.scans.insert(path, (stamp, info));
            }
            self.list_library();
        }
    }
    fn list_library(&mut self) {
        let infos = self.scans.values().map(|s| &s.1).filter(|i| i.playable);
        let mut list: Vec<Info> = infos.cloned().flat_map(Info::split).collect();
        list.sort_by_cached_key(|i| std::cmp::Reverse((i.recorded_at(), i.key())));
        self.library = list;
    }

    pub fn tell(&mut self, text: impl Into<String>, bad: bool) {
        let text = crate::export::hide_home(&text.into());
        self.notices.push(Notice { text, bad });
    }
    pub fn notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }
    /// Where the recording a clip is of lies.
    pub fn file(&self, name: &str) -> PathBuf {
        self.folders.file(name)
    }
    pub fn folder(&self) -> &Path {
        &self.root
    }

    // Playback.

    pub fn clips(&self) -> &[Clip] {
        &self.project.clips
    }
    pub fn total(&self) -> i32 {
        total(self.clips())
    }
    fn target(&self) -> Option<(usize, PathBuf, i32)> {
        let at = locate(self.clips(), self.playhead)?;
        let clip = &self.clips()[at.index];
        let tick = clip.source_tick(at.offset).min(clip.last_playable());
        Some((at.index, self.folders.file(&clip.file), tick))
    }
    /// Takes in what the preview shows and answers what it should; nothing without clips.
    pub fn advance(&mut self, shown: Option<Shown>) -> Option<Goal> {
        self.take_scans();
        self.shown = shown;
        if self.seek.is_none() && !self.waiting() {
            if self.scrubbing {
                self.scrubbed();
            } else if self.reversing {
                self.step_back();
            } else if self.playing {
                self.follow();
            }
        }
        let clip = self.clips().get(self.playing_clip)?;
        let speed = f64::from(self.shuttle) * f64::from(clip.speed);
        Some(Goal {
            file: self.folders.file(&clip.file),
            seek: self.seek.take(),
            playing: self.playing && !self.scrubbing,
            speed,
        })
    }
    /// The preview isn't yet where the playhead is.
    pub fn waiting(&self) -> bool {
        let Some(clip) = self.clips().get(self.playing_clip) else {
            return false;
        };
        let file = self.folders.file(&clip.file);
        let there = |s: &Shown| s.settled && s.file == file;
        self.seek.is_some() || !self.shown.as_ref().is_some_and(there)
    }
    pub fn live(&self) -> bool {
        self.shown.is_some()
    }
    fn scrubbed(&mut self) {
        let Some((index, _, tick)) = self.target() else {
            return;
        };
        self.playing_clip = index;
        if self.shown.as_ref().is_some_and(|s| s.tick != tick) {
            self.seek = Some(tick);
        }
    }
    fn follow(&mut self) {
        let Some(tick) = self.shown.as_ref().map(|s| s.tick) else {
            return;
        };
        let starts = starts(self.clips());
        let Some(clip) = self.clips().get(self.playing_clip) else {
            self.playing = false;
            return;
        };
        let time = starts[self.playing_clip] + clip.timeline_offset(tick);
        let next = starts.get(self.playing_clip + 1).copied();
        if tick < clip.end && next.is_none_or(|n| time < n) {
            self.playhead = time;
        } else if let Some(next) = next {
            self.seek_to(next);
        } else {
            self.playhead = self.total();
            self.playing = false;
        }
    }
    fn step_back(&mut self) {
        if self.playhead <= 0 {
            self.stop();
        } else {
            self.seek_to(self.playhead - self.shuttle * REVERSE_STEP);
        }
    }
    pub fn seek_to(&mut self, time: i32) {
        self.scrubbing = false;
        self.playhead = time.clamp(0, self.total());
        match self.target() {
            Some((index, _, tick)) => {
                self.playing_clip = index;
                self.seek = Some(tick);
            }
            None => {
                self.stop_flying();
                self.playing_clip = 0;
                self.seek = None;
                self.playing = false;
            }
        }
    }
    /// The playhead is being dragged.
    pub fn scrub(&mut self, time: i32) {
        self.scrubbing = true;
        self.playhead = time.clamp(0, self.total());
    }
    pub fn toggle_playing(&mut self) {
        if self.clips().is_empty() {
            return;
        }
        if self.reversing {
            return self.stop();
        }
        self.shuttle = 1;
        if !self.playing && self.playhead >= self.total() {
            self.seek_to(0);
        }
        self.playing = !self.playing;
    }
    pub fn stop(&mut self) {
        self.reversing = false;
        self.shuttle = 1;
        self.playing = false;
    }
    pub fn shuttle_forward(&mut self) {
        if self.clips().is_empty() {
            return;
        }
        if self.reversing && self.shuttle > 1 {
            self.shuttle /= 2;
            return;
        }
        self.shuttle = if self.playing {
            (self.shuttle * 2).min(MAX_SHUTTLE)
        } else {
            1
        };
        self.reversing = false;
        if !self.playing && self.playhead >= self.total() {
            self.seek_to(0);
        }
        self.playing = true;
    }
    pub fn shuttle_back(&mut self) {
        if self.clips().is_empty() {
            return;
        }
        if self.playing && self.shuttle > 1 {
            self.shuttle /= 2;
            return;
        }
        self.shuttle = if self.reversing {
            (self.shuttle * 2).min(MAX_SHUTTLE)
        } else {
            1
        };
        self.playing = false;
        self.reversing = true;
    }
    pub fn step(&mut self, ticks: i32) {
        self.stop();
        self.seek_to(self.playhead + ticks);
    }
    pub fn previous_edit(&mut self) {
        self.seek_to(edit_before(self.clips(), self.playhead));
    }
    pub fn next_edit(&mut self) {
        self.seek_to(edit_after(self.clips(), self.playhead));
    }
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(1.0, MAX_ZOOM);
    }

    // The camera.

    /// Where the picture at `tick` of the recording is seen from, when not by the player.
    pub fn camera(&self, tick: f64, player: Option<Pose>) -> Option<Pose> {
        if let Some(fly) = &self.fly {
            return Some(fly.pose);
        }
        let clip = self.clips().get(self.playing_clip)?;
        let keys = linked(self.clips(), self.playing_clip);
        pose_at(&keys, clip.camera_ease, tick, player)
    }
    pub fn can_fly(&self) -> bool {
        self.live() && !self.waiting()
    }
    pub fn toggle_flying(&mut self) {
        if self.fly.is_some() {
            self.stop_flying();
        } else if let Some(pose) = self.view().filter(|_| self.can_fly()) {
            self.fly = Some(Fly::from(pose));
            self.steering = true;
        }
    }
    pub fn stop_flying(&mut self) {
        self.release_mouse();
        self.fly = None;
    }
    pub fn grab_mouse(&mut self) {
        self.steering = self.fly.is_some() && self.can_fly();
    }
    pub fn release_mouse(&mut self) {
        self.steering = false;
        self.held = Held::default();
    }
    pub fn view(&self) -> Option<Pose> {
        self.shown.as_ref().and_then(|s| s.view)
    }
    pub fn add_key(&mut self) {
        let Some((index, _, tick)) = self.target() else {
            return;
        };
        let Some(pose) = self.view().filter(|_| self.can_fly()) else {
            return self.tell(
                "Wait for the preview to catch up, then add the keyframe",
                false,
            );
        };
        let camera = &self.clips()[index].camera;
        let after_flight = camera.iter().any(|k| !k.player && k.tick < tick);
        let key = CameraKey {
            player: self.fly.is_none() && after_flight,
            ..CameraKey::new(tick, pose)
        };
        let keys = with_key(camera, key);
        let key = keys.iter().position(|k| k.tick == tick);
        self.change_clip(index, |c| c.camera = keys);
        if let Some(key) = key {
            self.selected = Selected::Key(KeyRef { clip: index, key });
        }
    }
    pub fn key(&self, at: KeyRef) -> Option<&CameraKey> {
        self.clips().get(at.clip)?.camera.get(at.key)
    }
    pub fn change_key(&mut self, at: KeyRef, change: impl FnOnce(&mut CameraKey)) {
        let Some(mut next) = self.key(at).copied() else {
            return;
        };
        change(&mut next);
        let mut others = self.clips()[at.clip].camera.clone();
        others.remove(at.key);
        let keys = with_key(&others, next);
        let key = keys.iter().position(|k| k.tick == next.tick);
        self.change_clip(at.clip, |c| c.camera = keys);
        self.selected = key.map_or(Selected::Nothing, |key| {
            Selected::Key(KeyRef { clip: at.clip, key })
        });
    }
    pub fn key_to_view(&mut self, at: KeyRef) {
        if let Some(pose) = self.view() {
            self.change_key(at, |k| (k.pose, k.player) = (pose, false));
        }
    }
    pub fn key_time(&self, at: KeyRef) -> Option<i32> {
        let tick = self.key(at)?.tick;
        let offset = self.clips()[at.clip].timeline_offset(tick);
        Some(start_time(self.clips(), at.clip) + offset)
    }
    pub fn jump_to_key(&mut self, at: KeyRef) {
        if let Some(time) = self.key_time(at) {
            self.seek_to(time);
        }
    }
    fn key_times(&self) -> impl Iterator<Item = i32> {
        let clips = self.clips().iter().zip(starts(self.clips()));
        clips.flat_map(|(c, start)| {
            c.shown_camera()
                .map(move |k| start + c.timeline_offset(k.tick))
        })
    }
    pub fn previous_key(&mut self) {
        let before = self.key_times().filter(|t| *t < self.playhead).max();
        if let Some(time) = before {
            self.seek_to(time);
        }
    }
    pub fn next_key(&mut self) {
        let after = self.key_times().filter(|t| *t > self.playhead).min();
        if let Some(time) = after {
            self.seek_to(time);
        }
    }
    pub fn clear_camera(&mut self, index: usize) {
        if matches!(self.selected, Selected::Key(k) if k.clip == index) {
            self.selected = Selected::Nothing;
        }
        self.change_clip(index, |c| c.camera.clear());
    }

    // The selection.

    pub fn clip(&self) -> Option<usize> {
        match &self.selected {
            Selected::Clips(clips) => clips.first().copied(),
            _ => None,
        }
    }
    pub fn title(&self) -> Option<usize> {
        match self.selected {
            Selected::Title(i) => Some(i),
            _ => None,
        }
    }
    pub fn is_selected(&self, clip: usize) -> bool {
        matches!(&self.selected, Selected::Clips(c) if c.contains(&clip))
    }
    pub fn select_clip(&mut self, clip: usize) {
        self.selected = Selected::Clips(BTreeSet::from([clip]));
    }
    pub fn select_all(&mut self) {
        if !self.clips().is_empty() {
            self.selected = Selected::Clips((0..self.clips().len()).collect());
        }
    }

    // Edits.

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }
    fn commit(&mut self, next: Project) {
        if next == self.project {
            return;
        }
        let before = std::mem::replace(&mut self.project, next);
        self.history.push(before);
        if let Selected::Clips(clips) = &mut self.selected {
            let first = clips.first().copied();
            *clips = first.into_iter().collect();
        }
        self.save_project();
        self.seek_to(self.playhead);
    }
    fn commit_clips(&mut self, clips: Vec<Clip>) {
        self.commit(Project {
            clips,
            ..self.project.clone()
        });
    }
    /// A drag that changed the project as it went is over.
    fn commit_drag(&mut self, before: Project) -> bool {
        if before == self.project {
            return false;
        }
        self.history.push(before);
        self.save_project();
        true
    }
    pub fn undo(&mut self) {
        if let Some(project) = self.history.undo(self.project.clone()) {
            self.restore(project);
        }
    }
    pub fn redo(&mut self) {
        if let Some(project) = self.history.redo(self.project.clone()) {
            self.restore(project);
        }
    }
    fn restore(&mut self, project: Project) {
        self.project = project;
        self.selected = Selected::Nothing;
        self.save_project();
        self.seek_to(self.playhead);
    }

    pub fn add(&mut self, infos: &[Info]) {
        let mut clips = self.clips().to_vec();
        for info in infos {
            let name = info.file_name();
            let one = |c: &Span| Clip::new(name.clone(), c.start, c.end);
            if info.clips.is_empty() {
                clips.push(one(&Span::new(info.first, info.last)));
            } else {
                clips.extend(info.clips.iter().map(one));
            }
        }
        if clips.is_empty() {
            return;
        }
        let last = clips.len() - 1;
        self.commit_clips(clips);
        self.select_clip(last);
    }
    /// Shows a recording: its clip on the timeline, which it gets when it has none.
    pub fn show(&mut self, recording: &Path) {
        let name = recording.file_name().unwrap_or_default().to_string_lossy();
        let mut index = self.clips().iter().position(|c| c.file == name);
        if index.is_none() {
            let info = library::scan(recording, self.protocol);
            if !info.playable {
                return;
            }
            let at = (stamp(recording), info.clone());
            self.scans.insert(recording.into(), at);
            self.list_library();
            index = Some(self.clips().len());
            self.add(&[info]);
        }
        if let Some(index) = index {
            self.select_clip(index);
            self.seek_to(start_time(self.clips(), index));
        }
    }
    pub fn cut_at(&mut self, time: i32) {
        self.commit_clips(split(self.clips(), time));
    }
    fn screens(&self, clip: &Clip) -> Vec<Span> {
        self.info(clip).map_or(Vec::new(), |i| i.screens.clone())
    }
    pub fn has_menu_time(&self) -> bool {
        self.clips().iter().any(|c| {
            let within = |s: &Span| s.start < c.end && s.end > c.start;
            self.info(c).is_some_and(|i| i.screens.iter().any(within))
        })
    }
    pub fn remove_menus(&mut self) {
        let before = self.total();
        self.selected = Selected::Nothing;
        let wider = |s: Span| Span::new(s.start - MENU_SOUND_TICKS, s.end + MENU_SOUND_TICKS);
        let cut = |c: &Clip| {
            let spans: Vec<Span> = self.screens(c).into_iter().map(wider).collect();
            without(c, &spans)
        };
        self.commit_clips(self.clips().iter().flat_map(cut).collect());
        let removed = before - self.total();
        if removed > 0 {
            let removed = format_timecode(removed);
            self.tell(format!("Removed {removed} where a menu was open"), false);
        }
    }
    pub fn change_clip(&mut self, index: usize, change: impl FnOnce(&mut Clip)) {
        let mut clips = self.clips().to_vec();
        if let Some(clip) = clips.get_mut(index) {
            change(clip);
            self.commit_clips(clips);
        }
    }
    pub fn duplicate(&mut self, index: usize) {
        let mut clips = self.clips().to_vec();
        let Some(clip) = clips.get(index).cloned() else {
            return;
        };
        clips.insert(index + 1, Clip { fade_in: 0, ..clip });
        self.commit_clips(clips);
        self.select_clip(index + 1);
    }
    pub fn add_title(&mut self, at: i32) {
        let total = self.total();
        let start = at.min((total - 1).max(0));
        let end = (start + TITLE_TICKS).min(total).max(start + 1);
        let mut next = self.project.clone();
        next.titles.push(Title::new("Title", start, end));
        self.commit(next);
        self.selected = Selected::Title(self.project.titles.len() - 1);
        self.fresh_title = true;
    }
    pub fn change_title(&mut self, index: usize, change: impl FnOnce(&mut Title)) {
        let mut next = self.project.clone();
        if let Some(title) = next.titles.get_mut(index) {
            change(title);
            self.commit(next);
        }
    }
    /// Titles or camera keys were dragged; `before` is the project as it was.
    pub fn finish_drag(&mut self, before: Project) {
        self.commit_drag(before);
    }
    pub fn finish_trim(&mut self, before: Project, index: usize, at_end: bool) {
        if self.commit_drag(before) {
            let end = if at_end {
                self.clips()[index].duration() - 1
            } else {
                0
            };
            self.seek_to(start_time(self.clips(), index) + end);
        }
    }
    pub fn mark_in(&mut self, at: i32) {
        let end = export_range(&self.project).end;
        let end = if end > at { end } else { self.total() };
        self.set_range(at, end);
    }
    pub fn mark_out(&mut self, at: i32) {
        let start = export_range(&self.project).start;
        self.set_range(if start < at { start } else { 0 }, at);
    }
    pub fn clear_range(&mut self) {
        self.commit(Project {
            range: None,
            ..self.project.clone()
        });
    }
    fn set_range(&mut self, start: i32, end: i32) {
        let total = self.total();
        let range = Span::new(start, end.min(total));
        if range.start < range.end {
            self.commit(Project {
                range: Some(range).filter(|r| *r != Span::new(0, total)),
                ..self.project.clone()
            });
        }
    }
    /// What clip `index` can be stretched to.
    pub fn limits(&self, index: usize) -> (i32, i32) {
        let clip = &self.clips()[index];
        self.info(clip)
            .map_or((clip.start, clip.end), |i| (i.first, i.last))
    }
    pub fn trim_to_playhead(&mut self, at_end: bool) {
        let Some(at) = locate(self.clips(), self.playhead) else {
            return;
        };
        let cut = self.clips()[at.index].source_tick(at.offset);
        let (first, last) = self.limits(at.index);
        let next = if at_end {
            trim_end(self.clips(), at.index, cut, last)
        } else {
            self.playhead = start_time(self.clips(), at.index);
            trim_start(self.clips(), at.index, cut, first)
        };
        self.commit_clips(next);
    }
    pub fn can_paste(&self) -> bool {
        self.clipboard.is_some()
    }
    pub fn copy_selected(&mut self) {
        self.clipboard = self.clip().and_then(|i| self.clips().get(i).cloned());
    }
    pub fn cut_selected(&mut self) {
        self.copy_selected();
        self.delete_selected();
    }
    pub fn paste(&mut self) {
        let Some(clip) = self.clipboard.clone() else {
            return;
        };
        let index = locate(self.clips(), self.playhead).map_or(0, |at| at.index + 1);
        let mut clips = self.clips().to_vec();
        clips.insert(index, clip);
        self.commit_clips(clips);
        self.select_clip(index);
    }
    pub fn delete_selected(&mut self) {
        match std::mem::take(&mut self.selected) {
            Selected::Nothing => {}
            Selected::Key(at) => self.change_clip(at.clip, |c| {
                if at.key < c.camera.len() {
                    c.camera.remove(at.key);
                }
            }),
            Selected::Title(index) => {
                let mut next = self.project.clone();
                if index < next.titles.len() {
                    next.titles.remove(index);
                    self.commit(next);
                }
            }
            Selected::Clips(doomed) => {
                let kept = self.clips().iter().enumerate();
                let kept = kept.filter(|(i, _)| !doomed.contains(i));
                self.commit_clips(kept.map(|(_, c)| c.clone()).collect());
            }
        }
    }
    pub fn clear(&mut self) {
        self.selected = Selected::Nothing;
        self.commit(Project::default());
    }
    pub fn move_clip(&mut self, from: usize, slot: usize) {
        let to = if slot > from { slot - 1 } else { slot };
        self.commit_clips(moved(self.clips(), from, slot));
        self.select_clip(to.min(self.clips().len() - 1));
    }

    // The library.

    pub fn info(&self, clip: &Clip) -> Option<&Info> {
        self.scans.get(&self.folders.file(&clip.file)).map(|s| &s.1)
    }
    pub fn thumbnails(&mut self, path: &Path) -> Arc<Vec<Thumbnail>> {
        if let Some(known) = self.thumbnails.get(path) {
            return known.clone();
        }
        let read = Arc::new(library::read_thumbnails(path));
        self.thumbnails.insert(path.into(), read.clone());
        read
    }
    /// Whether a picture of what the preview shows would fill a gap.
    pub fn wants_thumbnail(&mut self) -> bool {
        let Some(shown) = self.shown.clone().filter(|s| s.settled) else {
            return false;
        };
        self.fly.is_none()
            && library::thumbnail_at(&self.thumbnails(&shown.file), shown.tick).is_none()
    }
    /// That picture.
    pub fn add_thumbnail(&mut self, size: [u32; 2], rgb: &[u8]) {
        let Some(shown) = self.shown.clone() else {
            return;
        };
        let Some(thumbnail) = library::thumbnail(shown.tick, size, rgb) else {
            return;
        };
        if let Err(e) = library::append_thumbnail(&shown.file, &thumbnail) {
            log::warn!("Vision: a preview picture couldn't be saved: {e}");
        }
        let known = self.thumbnails(&shown.file);
        let mut all = known.as_ref().clone();
        all.push(thumbnail);
        all.sort_by_key(|t| t.tick);
        self.thumbnails.insert(shown.file.clone(), Arc::new(all));
        if let Some(scan) = self.scans.get_mut(&shown.file) {
            scan.0 = stamp(&shown.file);
        }
    }
    pub fn worlds(&self) -> BTreeSet<&str> {
        let names = self.library.iter().map(|i| i.world.as_str());
        names.filter(|n| !n.is_empty()).collect()
    }
    pub fn listed(&self) -> Vec<&Info> {
        let worlds = self.worlds();
        let world = self.world.as_deref().filter(|w| worlds.contains(w));
        let fits = |i: &&Info| match self.tab {
            LibraryTab::All => true,
            LibraryTab::Recordings => !i.is_clip_file(),
            LibraryTab::Clips => i.is_clip_file() && self.filter.takes(i.highlight_kind()),
            LibraryTab::Starred => self.starred(i),
        };
        let here = |i: &&Info| world.is_none_or(|w| i.world == w);
        self.library.iter().filter(here).filter(fits).collect()
    }
    pub fn starred(&self, info: &Info) -> bool {
        self.prefs.starred.contains(&info.key())
    }
    pub fn toggle_star(&mut self, info: &Info) {
        let key = info.key();
        if !self.prefs.starred.remove(&key) {
            self.prefs.starred.insert(key);
        }
        self.save_prefs();
    }
    pub fn toggle_pick(&mut self, info: &Info) {
        let key = info.key();
        if !self.picked.remove(&key) {
            self.picked.insert(key);
        }
    }
    pub fn picked_infos(&self) -> Vec<Info> {
        let picked = |i: &&Info| self.picked.contains(&i.key());
        self.library.iter().filter(picked).cloned().collect()
    }
    pub fn add_picked(&mut self) {
        let infos = self.picked_infos();
        self.add(&infos);
        self.picked.clear();
    }

    pub fn label(&self, info: &Info) -> String {
        let names = &self.prefs.names;
        let own = names
            .get(&info.key())
            .or_else(|| names.get(&take_key(info)));
        own.cloned().unwrap_or_else(|| info.label())
    }
    pub fn clip_label(&self, index: usize) -> String {
        let clip = &self.clips()[index];
        let Some(info) = self.info(clip) else {
            return format!("Clip {}", index + 1);
        };
        let holds = |i: &Info| {
            i.clip
                .is_some_and(|c| (c.start..=c.end).contains(&clip.start))
        };
        let part = info.clone().split().into_iter().find(holds);
        self.label(part.as_ref().unwrap_or(info))
    }
    pub fn rename(&mut self, info: &Info, name: &str) {
        let name = name.trim();
        self.prefs.names.remove(&take_key(info));
        if name.is_empty() || name == info.label() {
            self.prefs.names.remove(&info.key());
        } else {
            self.prefs.names.insert(info.key(), name.into());
        }
        self.save_prefs();
    }
    /// Other clips of the file stay when this one is deleted.
    fn keeps_file(&self, info: &Info) -> bool {
        let (Some(clip), Some(file)) = (info.clip, self.scans.get(&info.path)) else {
            return false;
        };
        let outside = |c: &Span| !(clip.start..=clip.end).contains(&c.start);
        file.1.clips.iter().any(outside)
    }
    /// How many clips on the timeline go when these are deleted.
    pub fn clips_using(&self, infos: &[Info]) -> usize {
        let gone = infos.iter().filter(|i| !self.keeps_file(i));
        let files: HashSet<String> = gone.map(Info::file_name).collect();
        let used = self.clips().iter();
        used.filter(|c| files.contains(&c.file)).count()
    }
    pub fn confirm_delete(&mut self) {
        self.picked.clear();
        for info in self.deleting.take().unwrap_or_default() {
            if let Err(e) = self.delete(&info) {
                log::warn!("Vision: {} couldn't be deleted: {e}", info.file_name());
                let label = self.label(&info);
                self.tell(format!("Could not delete {label}: {e}"), true);
            }
        }
        self.save_prefs();
        self.seek_to(self.playhead);
    }
    fn delete(&mut self, info: &Info) -> io::Result<()> {
        let keep = self.keeps_file(info);
        match info.clip.filter(|_| keep) {
            Some(clip) => self.remove_clip(&info.path, clip)?,
            None => {
                fs::remove_file(&info.path)?;
                let _ = fs::remove_file(library::thumbnail_file(&info.path));
            }
        }
        let key = info.key();
        self.library.retain(|i| i.key() != key);
        self.prefs.names.remove(&key);
        self.prefs.names.remove(&take_key(info));
        self.prefs.starred.remove(&key);
        if keep {
            return Ok(());
        }
        let name = info.file_name();
        self.scans.remove(&info.path);
        self.thumbnails.remove(&info.path);
        self.history.forget(&name);
        self.clipboard.take_if(|c| c.file == name);
        self.selected = Selected::Nothing;
        self.project.clips.retain(|c| c.file != name);
        self.save_project();
        Ok(())
    }
    /// Takes one clip's mark out of a file of several; what was recorded stays.
    fn remove_clip(&mut self, path: &Path, clip: Span) -> io::Result<()> {
        let Some((stamp_of, info)) = self.scans.get_mut(path) else {
            return Ok(());
        };
        let first = info.first;
        let span = clip.start..=clip.end;
        copy(path, path, self.protocol, |r| match r.kind {
            kind::CLIP => Span::decode(&r.payload)
                .is_none_or(|c| c.start.max(first) < clip.start || c.end > clip.end),
            kind::MARKER => Marker::of(&r.payload).is_none() || !span.contains(&r.tick.max(first)),
            _ => true,
        })?;
        info.clips.retain(|c| !span.contains(&c.start));
        *stamp_of = stamp(path);
        Ok(())
    }

    // Projects.

    fn project_file(&self, name: &str) -> PathBuf {
        self.root.join("projects").join(format!("{name}.json"))
    }
    fn list_projects(&self) -> Vec<String> {
        let files = fs::read_dir(self.root.join("projects")).into_iter();
        let paths = files.flatten().flatten().map(|f| f.path());
        let mut names: Vec<String> = paths
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| Some(p.file_stem()?.to_string_lossy().into_owned()))
            .collect();
        names.sort_by_cached_key(|n| n.to_lowercase());
        names
    }
    fn read_project(&mut self, name: &str) -> Project {
        let Ok(text) = fs::read(self.project_file(name)) else {
            return Project::default();
        };
        let mut project = match serde_json::from_slice::<Project>(&text) {
            Ok(project) => project.sane(),
            Err(e) => {
                log::warn!("Vision: the project {name} can't be read: {e}");
                return Project::default();
            }
        };
        let before = project.clips.len();
        let readable = |f: &str| Reader::open(&self.folders.file(f), self.protocol).is_ok();
        project.clips.retain(|c| readable(&c.file));
        if project.clips.len() < before {
            self.tell(
                "Some clips were removed because their recordings are gone or from another version",
                false,
            );
        }
        project
    }
    fn save_project(&mut self) {
        let file = self.project_file(&self.name);
        save(&file, &self.project);
    }
    fn save_prefs(&mut self) {
        self.prefs.project = Some(self.name.clone());
        save(&self.root.join("editor.json"), &self.prefs);
    }
    fn taken(&self, name: &str) -> bool {
        let same = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        self.projects.iter().any(|p| same(p, name)) && !same(name, &self.name)
    }
    pub fn open_project(&mut self, name: &str) {
        if name != self.name {
            let project = self.read_project(name);
            self.switch(name.into(), project);
        }
    }
    pub fn new_project(&mut self) {
        let numbered = |n: u32| match n {
            1 => DEFAULT_PROJECT.to_owned(),
            n => format!("{DEFAULT_PROJECT} {n}"),
        };
        let free = |n: &String| {
            !self
                .projects
                .iter()
                .any(|p| p.to_lowercase() == n.to_lowercase())
        };
        let name = (1..).map(numbered).find(free).unwrap_or_default();
        self.switch(name, Project::default());
    }
    fn switch(&mut self, name: String, project: Project) {
        self.stop();
        self.selected = Selected::Nothing;
        self.history.clear();
        self.name = name;
        self.project = project;
        self.save_project();
        self.projects = self.list_projects();
        self.save_prefs();
        self.seek_to(0);
    }
    pub fn rename_project(&mut self, name: &str) {
        let bad = |c: char| NAME_UNSAFE.contains(c) || c.is_control();
        let clean: String = name.chars().filter(|c| !bad(*c)).collect();
        let clean = clean.trim().trim_end_matches('.').to_owned();
        if clean.is_empty() || clean == self.name {
            return;
        }
        if self.taken(&clean) {
            return self.tell(format!("There's already a project called {clean}"), false);
        }
        let old = self.project_file(&self.name);
        if old.exists()
            && let Err(e) = fs::rename(&old, self.project_file(&clean))
        {
            log::warn!("Vision: {} can't be renamed: {e}", old.display());
            return self.tell(format!("Could not rename the project: {e}"), true);
        }
        self.name = clean;
        self.save_project();
        self.projects = self.list_projects();
        self.save_prefs();
    }
}

/// Names a take right after it was recorded; `root` is Vision's folder.
pub fn name_take(root: &Path, file: &str, start: i32, name: &str) {
    let name = name.trim();
    if !name.is_empty() {
        let root = root.join("replay");
        let mut prefs = read_prefs(&root);
        prefs.names.insert(format!("{file}@{start}"), name.into());
        save(&root.join("editor.json"), &prefs);
    }
}

/// Finds out in the background which encoders work here, once for each ffmpeg.
pub fn probe_encoders(root: &Path) {
    let own = REPLAY.get().ffmpeg.clone();
    let folder = root.join("replay").join("ffmpeg");
    let probe = move || {
        // Not worth a download before a video is made.
        if let Some(found) = ffmpeg::installed(&own, &folder) {
            limit_encoders(ffmpeg::supported_encoders(&found));
        }
    };
    let started = thread::Builder::new()
        .name("vision-replay-encoders".into())
        .spawn(probe);
    if let Err(e) = started {
        log::warn!("Vision: couldn't check which encoders work: {e}");
    }
}

fn read_prefs(root: &Path) -> Prefs {
    let Ok(text) = fs::read(root.join("editor.json")) else {
        return Prefs::default();
    };
    serde_json::from_slice(&text).unwrap_or_else(|e| {
        log::warn!("Vision: the replay editor's settings can't be read: {e}");
        Prefs::default()
    })
}

fn save(file: &Path, value: &impl Serialize) {
    let write = || -> io::Result<()> {
        fs::create_dir_all(file.parent().unwrap_or(file))?;
        let part = file.with_extension("json.part");
        fs::write(&part, serde_json::to_vec_pretty(value)?)?;
        fs::rename(&part, file)
    };
    if let Err(e) = write() {
        log::warn!("Vision: {} can't be saved: {e}", file.display());
    }
}

fn take_key(info: &Info) -> String {
    let start = info.clip.or_else(|| info.clips.first().copied());
    let start = start.map_or(info.first, |c| c.start);
    format!("{}@{start}", info.file_name())
}

fn stamp(path: &Path) -> Stamp {
    [path.to_owned(), library::thumbnail_file(path)].map(|p| {
        let meta = fs::metadata(p).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn desk() -> (TempDir, Desk) {
        let root = TempDir::new().unwrap();
        let mut desk = Desk::open(root.path(), 775);
        desk.commit_clips(vec![Clip::new("a", 0, 100), Clip::new("b", 50, 150)]);
        (root, desk)
    }
    fn shown(desk: &Desk, file: &str, tick: i32) -> Option<Shown> {
        Some(Shown {
            file: desk.folders.file(file),
            tick,
            settled: true,
            view: Some(Pose::new([1.0, 2.0, 3.0], 4.0, 5.0)),
        })
    }

    #[test]
    fn playing_goes_on_with_the_next_clip_and_stops_at_the_end() {
        let (_root, mut desk) = desk();
        desk.toggle_playing();
        let goal = desk.advance(None).unwrap();
        assert_eq!((goal.seek, goal.playing), (Some(0), true));
        assert!(desk.waiting());
        let at = shown(&desk, "a", 40);
        assert_eq!(desk.advance(at).unwrap().seek, None);
        assert_eq!(desk.playhead, 40);
        let at = shown(&desk, "a", 100);
        let goal = desk.advance(at).unwrap();
        assert_eq!(goal.seek, Some(50));
        assert_eq!(goal.file, desk.folders.file("b"));
        // The old file is still up: nothing moves.
        let at = shown(&desk, "a", 101);
        desk.advance(at);
        assert_eq!(desk.playhead, 100);
        let at = shown(&desk, "b", 150);
        desk.advance(at);
        assert_eq!((desk.playhead, desk.playing), (200, false));
    }

    #[test]
    fn the_shuttle_doubles_and_turns_round() {
        let (_root, mut desk) = desk();
        desk.shuttle_forward();
        desk.shuttle_forward();
        desk.shuttle_forward();
        assert_eq!((desk.playing, desk.shuttle), (true, 4));
        desk.shuttle_back();
        assert_eq!((desk.playing, desk.shuttle), (true, 2));
        desk.shuttle_back();
        desk.shuttle_back();
        assert_eq!((desk.reversing, desk.shuttle), (true, 1));
        desk.stop();
        assert!(!desk.playing && !desk.reversing);
    }

    #[test]
    fn edits_can_be_undone() {
        let (_root, mut desk) = desk();
        desk.cut_at(30);
        assert_eq!(desk.clips().len(), 3);
        desk.select_clip(0);
        desk.delete_selected();
        assert_eq!(desk.clips()[0].start, 30);
        desk.undo();
        desk.undo();
        assert_eq!(desk.clips().len(), 2);
        desk.redo();
        assert_eq!(desk.clips().len(), 3);
        desk.move_clip(0, 3);
        assert_eq!((desk.clip(), desk.clips()[2].start), (Some(2), 0));
        desk.copy_selected();
        desk.playhead = 0;
        desk.paste();
        assert_eq!((desk.clip(), desk.clips().len()), (Some(1), 4));
    }

    #[test]
    fn a_range_is_dropped_when_it_is_everything() {
        let (_root, mut desk) = desk();
        desk.mark_in(20);
        desk.mark_out(80);
        assert_eq!(desk.project.range, Some(Span::new(20, 80)));
        desk.mark_in(0);
        desk.mark_out(200);
        assert_eq!(desk.project.range, None);
    }

    #[test]
    fn camera_keys_are_put_where_the_preview_is() {
        let (_root, mut desk) = desk();
        desk.add_key();
        assert_eq!(desk.notices().len(), 1);
        desk.advance(None);
        let at = shown(&desk, "a", 0);
        desk.advance(at);
        desk.add_key();
        let key = KeyRef { clip: 0, key: 0 };
        assert_eq!(desk.selected, Selected::Key(key));
        desk.advance(None);
        let at = shown(&desk, "a", 0);
        desk.advance(at.clone());
        desk.toggle_flying();
        assert!(desk.steering);
        let pose = desk.view().unwrap();
        assert_eq!(desk.camera(0.0, None), Some(pose));
        desk.change_key(key, |k| k.tick = 60);
        assert_eq!(desk.key_time(key), Some(60));
        desk.next_key();
        assert_eq!(desk.playhead, 60);
    }

    #[test]
    fn projects_are_kept_by_name() {
        let (root, mut desk) = desk();
        // Clips whose recordings are gone don't come back.
        desk.clear();
        desk.add_title(0);
        desk.rename_project(" My: video. ");
        assert_eq!(desk.name, "My video");
        desk.new_project();
        assert_eq!((desk.name.as_str(), desk.projects.len()), ("Untitled", 2));
        desk.rename_project("my VIDEO");
        assert_eq!(desk.name, "Untitled");
        desk.open_project("My video");
        assert_eq!(desk.project.titles.len(), 1);
        let again = Desk::open(root.path(), 775);
        assert_eq!((again.name, again.project), (desk.name, desk.project));
    }

    #[test]
    fn a_take_is_named_before_the_editor_is_open() {
        let root = TempDir::new().unwrap();
        name_take(root.path(), "x.vreplay", 4, " Final ");
        let desk = Desk::open(root.path(), 775);
        assert_eq!(desk.prefs.names["x.vreplay@4"], "Final");
    }
}
