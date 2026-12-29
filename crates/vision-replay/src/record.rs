//! Keeps a recording of the running game: takes the player starts and stops, and the clips cut
//! out of the last minutes. Everything is one file while a world is open; when it closes, that is
//! sorted into a recording, a file of clips, or nothing.
use crate::{
    export::MAX_PRE_ROLL_TICKS,
    file::{
        self, Clip, EXTENSION, Entries, Header, Highlight, Marker, Reader, Record, Reserved,
        Writer, kind,
    },
    library::{FILE_STAMP, thumbnail_file},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{self, Sender},
    },
};

/// Between two snapshots of the world. A clip carries what came since the one before it.
const WORLD_TICKS: i32 = 6000;
const CLIP_TAIL_TICKS: i32 = 20;
pub const DOUBLE_TAP_TICKS: i32 = 8;
const MARKER_COLOUR: u32 = 0xFF_FFFF;

/// `clip` joins those it touches.
pub fn merge_clip(pending: &[Clip], clip: Clip) -> Vec<Clip> {
    let touches = |o: &&Clip| o.start <= clip.end && clip.start <= o.end;
    let (near, mut rest): (Vec<&Clip>, Vec<&Clip>) = pending.iter().partition(touches);
    let merged = near.iter().fold(clip, |m, o| {
        Clip::new(m.start.min(o.start), m.end.max(o.end))
    });
    rest.push(&merged);
    rest.into_iter().copied().collect()
}

/// What is left of clips that wait for their end when the world closes at `tick`.
pub fn clips_at_close(pending: &[Clip], tick: i32) -> Vec<Clip> {
    let cut = pending.iter().map(|c| Clip::new(c.start, c.end.min(tick)));
    cut.filter(|c| c.end > c.start).collect()
}

/// Where a file of clips begins and ends copying. `from` is the ordinal of a record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Window {
    from: usize,
    from_tick: i32,
    to: i32,
    /// It begins at a snapshot of the world, not where the world was entered.
    world: bool,
}

fn clip_windows(from: &Path, protocol: i32, clips: &[Clip]) -> io::Result<Vec<Window>> {
    let reach = |c: &Clip| {
        (
            (c.start - MAX_PRE_ROLL_TICKS).max(0),
            c.end + CLIP_TAIL_TICKS,
        )
    };
    let mut targets: Vec<(i32, i32)> = clips.iter().map(reach).collect();
    targets.sort_by_key(|t| t.0);
    let mut windows: Vec<Window> = Vec::new();
    let mut entries = Entries::default();
    let mut start = Window {
        from: 0,
        from_tick: 0,
        to: 0,
        world: false,
    };
    let mut targets = targets.into_iter().peekable();
    let mut add = |start: Window, to: i32| match windows.last_mut() {
        Some(last) if start.from_tick <= last.to => last.to = last.to.max(to),
        _ => windows.push(Window { to, ..start }),
    };
    let mut reader = Reader::open(from, protocol)?;
    let mut ordinal = 0;
    while targets.peek().is_some() {
        let Some(record) = reader.next_if(|_, _| false) else {
            break;
        };
        while let Some((_, to)) = targets.next_if(|t| record.tick > t.0) {
            add(start, to);
        }
        let at = |world| Window {
            from: ordinal,
            from_tick: record.tick,
            to: 0,
            world,
        };
        if entries.enters(record.kind) {
            start = at(false);
        } else if record.kind == kind::WORLD {
            start = at(true);
        } else if record.kind == kind::BREAK {
            start = Window {
                from: ordinal,
                ..at(false)
            };
        }
        ordinal += 1;
    }
    for (_, to) in targets {
        add(start, to);
    }
    Ok(windows)
}

/// Copies `clips` of a recording, with what a replay needs to get to each of them.
pub fn trim_clips(
    from: &Path,
    to: &Path,
    protocol: i32,
    clips: &[Clip],
    last_tick: i32,
) -> io::Result<()> {
    let windows = clip_windows(from, protocol, clips)?;
    let temporary = file::temporary(to);
    let _ = fs::remove_file(&temporary);
    let reader = Reader::open(from, protocol)?;
    let writer = Writer::create(&temporary, &reader.header)?;
    let mut entries = Entries::default();
    let mut config: Vec<Record> = Vec::new();
    // The newest of what holds until it changes, in the order it came.
    let mut latest: Vec<Record> = Vec::new();
    let mut index = 0;
    let mut opened = false;
    for (ordinal, record) in reader.enumerate() {
        if record.tick > last_tick {
            break;
        }
        while windows.get(index).is_some_and(|w| record.tick > w.to) {
            index += 1;
        }
        let window = windows.get(index).filter(|w| ordinal >= w.from);
        if let Some(window) = window.filter(|w| ordinal == w.from) {
            if opened {
                writer.write(Record::new(kind::BREAK, record.tick, []));
            }
            opened = true;
            let before = if window.world { &config[..] } else { &[] };
            for held in before.iter().chain(&latest) {
                writer.write(Record::new(held.kind, record.tick, held.payload.clone()));
            }
        }
        if entries.enters(record.kind) || record.kind == kind::BREAK {
            config.clear();
        }
        match record.kind {
            kind::CONFIG => config.push(record.clone()),
            kind::SPAWN | kind::SCREEN | kind::WINDOW => {
                latest.retain(|r| r.kind != record.kind);
                latest.push(record.clone());
            }
            // The takes of a session are not its clips.
            kind::MARKER => continue,
            _ => {}
        }
        if window.is_some() || record.kind == kind::CLIP {
            writer.write(record);
        }
    }
    writer.close()?;
    fs::rename(&temporary, to)
}

const CLIP_SUFFIX: &str = ".clip.vreplay";

/// Where recordings are, and the files of clips.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folders {
    pub recordings: PathBuf,
    pub clips: PathBuf,
}

impl Folders {
    pub fn is_clip(name: &str) -> bool {
        name.ends_with(CLIP_SUFFIX)
    }
    /// The file a project calls `name`.
    pub fn file(&self, name: &str) -> PathBuf {
        let folder = if Self::is_clip(name) {
            &self.clips
        } else {
            &self.recordings
        };
        // Only what is in the folder: a project may come from someone else.
        folder.join(Path::new(name).file_name().unwrap_or_default())
    }
    fn clip_file(&self, recording: &Path) -> PathBuf {
        let name = recording.file_name().unwrap_or_default().to_string_lossy();
        let stem = name.strip_suffix(&format!(".{EXTENSION}")).unwrap_or(&name);
        self.clips.join(format!("{stem}{CLIP_SUFFIX}"))
    }
}

type Job = Box<dyn FnOnce() + Send>;

/// One after the other, on a thread of its own.
#[derive(Clone)]
struct Saver(Option<Sender<Job>>);

impl Saver {
    fn new() -> Self {
        let (jobs, queue) = mpsc::channel::<Job>();
        let run = move || queue.into_iter().for_each(|job| job());
        let thread = std::thread::Builder::new()
            .name("Replay saver".into())
            .spawn(run);
        Self(thread.is_ok().then_some(jobs))
    }
    fn run(&self, job: impl FnOnce() + Send + 'static) {
        if let Some(jobs) = &self.0 {
            let _ = jobs.send(Box::new(job));
        }
    }
}

struct Session {
    writer: Writer,
    path: PathBuf,
    folders: Folders,
    protocol: i32,
    /// In a world. It goes on without one from server to server.
    attached: bool,
    has_recording: bool,
    last_clip: Option<i32>,
    saved: Vec<Clip>,
    pending: Vec<Clip>,
    last_world: i32,
    window: Option<[u32; 2]>,
    screen: Option<String>,
    spawned: bool,
}

/// What the player sees of the recording.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The last minutes are kept, or a take runs.
    pub writing: bool,
    pub recording: bool,
    pub paused: bool,
    /// Of the running take.
    pub ticks: i32,
}

pub struct Recorder {
    session: Option<Session>,
    saver: Saver,
    /// Files of clips that were saved, for the game to tell of.
    clips_saved: Arc<AtomicU32>,
    clips_told: u32,
    tick: i32,
    recording: bool,
    paused: bool,
    recorded: i32,
    last_save: Option<i32>,
    shadow_paused: bool,
    resumed_at: i32,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            session: None,
            saver: Saver::new(),
            clips_saved: Arc::default(),
            clips_told: 0,
            tick: 0,
            recording: false,
            paused: false,
            recorded: 0,
            last_save: None,
            shadow_paused: false,
            resumed_at: 0,
        }
    }
}

impl Recorder {
    pub fn status(&self) -> Status {
        Status {
            writing: self.session.is_some(),
            recording: self.recording,
            paused: self.paused,
            ticks: self.recorded,
        }
    }
    pub fn tick_now(&self) -> i32 {
        self.tick
    }
    /// The file that is written, to be read when it's done.
    pub fn file(&self) -> Option<&Path> {
        self.session.as_ref().map(|s| s.path.as_path())
    }
    /// In a world, and what happens in it is kept.
    pub fn attached(&self) -> bool {
        self.session.as_ref().is_some_and(|s| s.attached)
    }

    /// A world opens. A recording that waited in the menu goes on.
    pub fn open(&mut self, folders: Folders, header: &Header) -> io::Result<()> {
        if self.attached() {
            self.close(true);
        }
        if let Some(session) = &mut self.session {
            session.attached = true;
            return Ok(());
        }
        fs::create_dir_all(&folders.recordings)?;
        let stamp = chrono::Local::now().format(FILE_STAMP);
        let path = folders.recordings.join(format!("{stamp}.{EXTENSION}"));
        let writer = Writer::create(&path, header)?;
        self.tick = 0;
        self.resumed_at = 0;
        self.last_save = None;
        self.session = Some(Session {
            writer,
            path,
            folders,
            protocol: header.protocol,
            attached: true,
            has_recording: false,
            last_clip: None,
            saved: Vec::new(),
            pending: Vec::new(),
            last_world: 0,
            window: None,
            screen: None,
            spawned: false,
        });
        Ok(())
    }

    /// The world closes. A running take waits for the next one when `keep`.
    pub fn close(&mut self, keep: bool) {
        if !self.attached() {
            return;
        }
        if !(self.recording && keep) {
            self.finish(false);
            return;
        }
        self.write_held_clips();
        let tick = self.tick;
        if let Some(session) = &mut self.session {
            session.attached = false;
            session.spawned = false;
            session.last_world = tick;
            session.writer.write(Record::new(kind::BREAK, tick, []));
        }
    }

    pub fn write(&self, kind: u8, payload: impl Into<Vec<u8>>) {
        if let Some(session) = &self.session {
            let record = Record::new(kind, self.tick, payload);
            session.writer.write(record);
        }
    }

    /// The player is there from now on.
    pub fn spawned(&mut self) {
        if let Some(session) = &mut self.session
            && session.attached
            && !session.spawned
        {
            session.spawned = true;
            let record = Record::new(kind::SPAWN, self.tick, []);
            session.writer.write(record);
        }
    }

    /// Another screen, by its name, or none.
    pub fn screen(&mut self, name: Option<&str>) {
        if let Some(session) = &mut self.session
            && session.screen.as_deref() != name
        {
            session.screen = name.map(str::to_owned);
            let record = Record::new(kind::SCREEN, self.tick, name.unwrap_or_default());
            session.writer.write(record);
        }
    }

    pub fn window(&mut self, size: [u32; 2]) {
        if let Some(session) = &mut self.session
            && session.window != Some(size)
            && !size.contains(&0)
        {
            session.window = Some(size);
            let payload = size.map(u32::to_be_bytes).concat();
            let record = Record::new(kind::WINDOW, self.tick, payload);
            session.writer.write(record);
        }
    }

    /// A tick of the game passed.
    pub fn tick(&mut self) {
        if self.session.is_none() {
            return;
        }
        self.tick += 1;
        if self.recording && !self.paused {
            self.recorded += 1;
        }
        self.write_due_clips();
    }

    /// Whether it's time for another snapshot of the world.
    pub fn world_due(&self) -> bool {
        let due = |s: &Session| s.attached && self.tick - s.last_world >= WORLD_TICKS;
        self.session.as_ref().is_some_and(due)
    }
    /// The place of a snapshot taken now, with the tick it has.
    pub fn reserve_world(&mut self) -> Option<(Reserved, i32)> {
        let session = self.session.as_mut()?;
        session.last_world = self.tick;
        Some((session.writer.reserve(), self.tick))
    }

    fn mark(&self, marker: Marker) {
        self.write(kind::MARKER, [marker as u8]);
    }

    /// Starts or stops a take.
    pub fn toggle(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let attached = session.attached;
        session.has_recording |= self.recording;
        self.recording = !self.recording;
        self.paused = false;
        if self.recording {
            self.recorded = 0;
            self.mark(Marker::Start);
        } else {
            self.mark(Marker::Stop);
            if !attached {
                self.finish(false);
            }
        }
    }
    pub fn toggle_pause(&mut self) {
        if self.session.is_none() || !self.recording {
            return;
        }
        self.paused = !self.paused;
        self.mark(if self.paused {
            Marker::Pause
        } else {
            Marker::Resume
        });
    }
    /// Throws the running take away.
    pub fn cancel(&mut self) {
        if self.session.is_none() || !self.recording {
            return;
        }
        (self.recording, self.paused) = (false, false);
        self.mark(Marker::Cancel);
        if !self.attached() {
            self.finish(false);
        }
    }

    pub fn request_clip(&mut self, clip: Clip) -> bool {
        let Some(session) = self.session.as_mut().filter(|_| clip.end > clip.start) else {
            return false;
        };
        session.pending = merge_clip(&session.pending, clip);
        self.write_due_clips();
        true
    }

    /// Keeps the last `seconds`; a second press right after keeps twice as much. What to tell the
    /// player.
    pub fn save_last(&mut self, seconds: i32) -> Option<String> {
        if self.shadow_paused {
            return Some("Shadow Replay is paused".into());
        }
        let now = self.tick;
        let doubled = (self.last_save.take()).is_some_and(|last| now - last <= DOUBLE_TAP_TICKS);
        if !doubled {
            self.last_save = Some(now);
        }
        // The first press waits a moment, so that a second one makes one clip of both.
        let (length, end) = if doubled {
            (seconds * 2, now)
        } else {
            (seconds, now + DOUBLE_TAP_TICKS)
        };
        let start = (now - length * crate::timeline::TICKS_PER_SECOND).max(self.resumed_at);
        self.request_clip(Clip::new(start, end))
            .then(|| format!("Saving the last {length} seconds"))
    }

    pub fn highlight(&self, colour: u32, text: &str) -> bool {
        self.write(kind::HIGHLIGHT, Highlight::encode(colour, text));
        self.session.is_some()
    }
    pub fn add_marker(&self) -> bool {
        self.highlight(MARKER_COLOUR, "Marker")
    }

    /// Whether the last minutes are kept from being clipped.
    pub fn shadow_paused(&self) -> bool {
        self.shadow_paused
    }
    pub fn toggle_shadow(&mut self) -> &'static str {
        self.shadow_paused = !self.shadow_paused;
        if self.shadow_paused {
            return "Shadow Replay paused";
        }
        self.resumed_at = self.tick;
        "Shadow Replay resumed"
    }
    pub fn resumed_at(&self) -> i32 {
        self.resumed_at
    }

    fn write_due_clips(&mut self) {
        let tick = self.tick;
        let Some(session) = &mut self.session else {
            return;
        };
        let pending = std::mem::take(&mut session.pending);
        let (due, held): (Vec<_>, Vec<_>) = pending.into_iter().partition(|c| c.end <= tick);
        session.pending = held;
        for clip in due {
            self.write_clip(clip);
        }
    }

    fn write_held_clips(&mut self) {
        let tick = self.tick;
        if let Some(session) = &mut self.session {
            let pending = std::mem::take(&mut session.pending);
            for clip in clips_at_close(&pending, tick) {
                self.write_clip(clip);
            }
        }
    }

    fn write_clip(&mut self, clip: Clip) {
        let tick = self.tick;
        let Some(session) = &mut self.session else {
            return;
        };
        session.last_clip = Some(tick);
        session.saved.push(clip);
        let record = Record::new(kind::CLIP, tick, clip.encode());
        session.writer.write(record);
        let (from, to) = (
            session.path.clone(),
            session.folders.clip_file(&session.path),
        );
        let (clips, protocol) = (session.saved.clone(), session.protocol);
        let (saver, saved) = (self.saver.clone(), self.clips_saved.clone());
        session.writer.flushed(move || {
            saver.run(
                move || match save_clips(&from, &to, protocol, &clips, tick) {
                    Ok(()) => {
                        saved.fetch_add(1, Ordering::Release);
                    }
                    Err(e) => log::warn!("Could not save a clip: {e}"),
                },
            );
        });
    }

    /// Whether a clip was saved since this was asked last.
    pub fn take_saved(&mut self) -> bool {
        let saved = self.clips_saved.load(Ordering::Acquire);
        std::mem::replace(&mut self.clips_told, saved) != saved
    }

    /// Ends the recording and sorts it away. `wait` for it when the game closes.
    pub fn finish(&mut self, wait: bool) {
        self.end();
        if wait {
            // What is on its way queues one more job when it runs, so this goes around twice.
            let (done, finished) = mpsc::channel();
            let saver = self.saver.clone();
            self.saver.run(move || {
                saver.run(move || {
                    let _ = done.send(());
                });
            });
            let _ = finished.recv();
        }
    }

    fn end(&mut self) {
        if self.session.is_none() {
            return;
        }
        if self.recording {
            self.mark(Marker::Stop);
        }
        self.write_held_clips();
        let recording = std::mem::take(&mut self.recording);
        self.paused = false;
        let Some(session) = self.session.take() else {
            return;
        };
        let has_recording = session.has_recording || recording;
        let saver = self.saver.clone();
        self.saver.run(move || {
            // Clips still in the queue are saved first: closing is what sends them there.
            if let Err(e) = session.writer.close() {
                log::error!("The recording stopped early: {e}");
            }
            saver.run(move || {
                let sorted = sort_away(
                    &session.path,
                    &session.folders.clip_file(&session.path),
                    session.protocol,
                    &session.saved,
                    session.last_clip,
                    has_recording,
                );
                if let Err(e) = sorted {
                    log::warn!("Could not sort a recording into clips and takes: {e}");
                }
            });
        });
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // Doesn't wait: at the end of the process its threads are gone already.
        self.end();
    }
}

fn copy_thumbnails(from: &Path, to: &Path) -> io::Result<()> {
    let from = thumbnail_file(from);
    if from.exists() {
        fs::copy(from, thumbnail_file(to))?;
    }
    Ok(())
}

fn save_clips(from: &Path, to: &Path, protocol: i32, clips: &[Clip], tick: i32) -> io::Result<()> {
    fs::create_dir_all(to.parent().unwrap_or(Path::new("")))?;
    copy_thumbnails(from, to)?;
    trim_clips(from, to, protocol, clips, tick)
}

fn sort_away(
    path: &Path,
    clip_file: &Path,
    protocol: i32,
    saved: &[Clip],
    last_clip: Option<i32>,
    has_recording: bool,
) -> io::Result<()> {
    if let Some(tick) = last_clip {
        save_clips(path, clip_file, protocol, saved, tick)?;
    }
    if !has_recording {
        // Nothing the player asked for is in it but the clips, which are saved by now.
        fs::remove_file(path)?;
        let _ = fs::remove_file(thumbnail_file(path));
    } else if last_clip.is_some() {
        file::copy(path, path, protocol, |r| r.kind != kind::CLIP)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::tests::{dir, header, read, write};

    fn c(start: i32, end: i32) -> Clip {
        Clip::new(start, end)
    }

    #[test]
    fn clips_keep_only_the_world_before_them() {
        let dir = dir();
        let clip = c(1250, 1270).encode();
        let source = write(
            &dir,
            "session.vreplay",
            &[
                (kind::CONFIG, 0, &[40]),
                (kind::PLAY, 0, &[1]),
                (kind::PLAY, 1, &[2]),
                (kind::SCREEN, 50, b"a"),
                (kind::MARKER, 60, &[1]),
                (kind::PLAY, 500, &[7]),
                (kind::SCREEN, 900, b"b"),
                (kind::WORLD, 1000, &[99]),
                (kind::PLAY, 1100, &[8]),
                (kind::PLAY, 1280, &[9]),
                (kind::PLAY, 1300, &[4]),
                (kind::CLIP, 1400, &clip),
                (kind::PLAY, 1500, &[4]),
            ],
        );
        let to = dir.path().join("session.clip.vreplay");
        trim_clips(
            &source,
            &to,
            header().protocol,
            &[c(10, 30), c(1250, 1270)],
            1400,
        )
        .unwrap();
        let got: Vec<_> = read(&to).map(|r| (r.kind, r.tick, r.payload)).collect();
        let expected: Vec<(u8, i32, Vec<u8>)> = vec![
            (kind::CONFIG, 0, vec![40]),
            (kind::PLAY, 0, vec![1]),
            (kind::PLAY, 1, vec![2]),
            (kind::SCREEN, 50, b"a".to_vec()),
            (kind::BREAK, 1000, vec![]),
            (kind::CONFIG, 1000, vec![40]),
            (kind::SCREEN, 1000, b"b".to_vec()),
            (kind::WORLD, 1000, vec![99]),
            (kind::PLAY, 1100, vec![8]),
            (kind::PLAY, 1280, vec![9]),
            (kind::CLIP, 1400, clip),
        ];
        assert_eq!(got, expected);
    }

    #[test]
    fn a_clip_after_another_server_begins_there() {
        let dir = dir();
        let source = write(
            &dir,
            "session.vreplay",
            &[
                (kind::CONFIG, 0, &[1]),
                (kind::PLAY, 0, &[1]),
                (kind::BREAK, 300, &[]),
                (kind::CONFIG, 400, &[2]),
                (kind::PLAY, 400, &[2]),
                (kind::PLAY, 700, &[3]),
            ],
        );
        let to = dir.path().join("session.clip.vreplay");
        trim_clips(&source, &to, header().protocol, &[c(600, 700)], 700).unwrap();
        let got: Vec<_> = read(&to).map(|r| (r.kind, r.tick)).collect();
        let play = |tick| (kind::PLAY, tick);
        assert_eq!(got, [(kind::CONFIG, 400), play(400), play(700)]);
    }

    #[test]
    fn requests_that_touch_become_one() {
        assert_eq!(merge_clip(&[c(0, 10)], c(20, 30)), [c(0, 10), c(20, 30)]);
        assert_eq!(merge_clip(&[c(0, 15)], c(10, 25)), [c(0, 25)]);
        assert_eq!(merge_clip(&[c(5, 20)], c(10, 15)), [c(5, 20)]);
        assert_eq!(merge_clip(&[c(0, 10)], c(10, 20)), [c(0, 20)]);
        let three = [c(0, 10), c(40, 50), c(100, 110)];
        assert_eq!(merge_clip(&three, c(5, 45)), [c(100, 110), c(0, 50)]);
    }

    #[test]
    fn closing_cuts_what_waits() {
        assert_eq!(
            clips_at_close(&[c(0, 10), c(20, 90)], 30),
            [c(0, 10), c(20, 30)]
        );
        assert_eq!(clips_at_close(&[c(30, 90), c(40, 90)], 30), []);
    }

    struct Kept {
        folders: Folders,
        _dir: tempfile::TempDir,
    }
    fn started() -> (Recorder, Kept) {
        let dir = dir();
        let folders = Folders {
            recordings: dir.path().join("recordings"),
            clips: dir.path().join("clips"),
        };
        let mut recorder = Recorder::default();
        recorder.open(folders.clone(), &header()).unwrap();
        recorder.write(kind::CONFIG, [1]);
        recorder.write(kind::PLAY, [2]);
        recorder.spawned();
        (recorder, Kept { folders, _dir: dir })
    }
    fn files(folder: &Path) -> Vec<PathBuf> {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|e| e.path()).collect()
    }
    fn pass(recorder: &mut Recorder, ticks: i32) {
        for _ in 0..ticks {
            recorder.tick();
            recorder.write(kind::PLAY, [3]);
        }
    }

    #[test]
    fn a_session_nobody_kept_leaves_nothing() {
        let (mut recorder, kept) = started();
        pass(&mut recorder, 50);
        recorder.close(true);
        recorder.finish(true);
        drop(recorder);
        assert!(files(&kept.folders.recordings).is_empty());
        assert!(files(&kept.folders.clips).is_empty());
    }

    #[test]
    fn a_saved_clip_is_kept_alone() {
        let (mut recorder, kept) = started();
        pass(&mut recorder, 400);
        let told = recorder.save_last(5);
        assert_eq!(told.as_deref(), Some("Saving the last 5 seconds"));
        pass(&mut recorder, 4);
        let told = recorder.save_last(5);
        assert_eq!(told.as_deref(), Some("Saving the last 10 seconds"));
        pass(&mut recorder, 20);
        recorder.finish(true);
        assert!(recorder.take_saved() && !recorder.take_saved());
        assert!(files(&kept.folders.recordings).is_empty());
        let clips = files(&kept.folders.clips);
        assert_eq!(clips.len(), 1);
        assert_eq!(read(&clips[0]).last_clip(), Some(c(204, 408)));
    }

    #[test]
    fn a_take_and_a_clip_are_two_files() {
        let (mut recorder, kept) = started();
        recorder.toggle();
        pass(&mut recorder, 100);
        assert_eq!(recorder.status().ticks, 100);
        recorder.request_clip(c(20, 60));
        recorder.toggle();
        recorder.finish(true);
        let recordings = files(&kept.folders.recordings);
        assert_eq!((recordings.len(), files(&kept.folders.clips).len()), (1, 1));
        assert!(read(&recordings[0]).all(|r| r.kind != kind::CLIP));
        assert_eq!(read(&recordings[0]).last_clip(), Some(c(0, 100)));
    }

    #[test]
    fn a_take_goes_on_through_the_menu() {
        let (mut recorder, kept) = started();
        recorder.toggle();
        pass(&mut recorder, 10);
        recorder.close(true);
        assert!(recorder.status().recording && !recorder.attached());
        pass(&mut recorder, 10);
        recorder.open(kept.folders.clone(), &header()).unwrap();
        assert!(recorder.attached());
        pass(&mut recorder, 10);
        recorder.close(false);
        recorder.finish(true);
        drop(recorder);
        let recordings = files(&kept.folders.recordings);
        assert_eq!(recordings.len(), 1);
        assert_eq!(
            read(&recordings[0])
                .filter(|r| r.kind == kind::BREAK)
                .count(),
            1
        );
        assert_eq!(read(&recordings[0]).last_clip(), Some(c(0, 30)));
    }

    #[test]
    fn a_cancelled_take_is_gone() {
        let (mut recorder, kept) = started();
        recorder.toggle();
        pass(&mut recorder, 10);
        recorder.cancel();
        recorder.finish(true);
        assert!(files(&kept.folders.recordings).is_empty());
    }

    #[test]
    fn worlds_are_due_now_and_then() {
        let (mut recorder, _kept) = started();
        for _ in 0..WORLD_TICKS - 1 {
            recorder.tick();
        }
        assert!(!recorder.world_due());
        recorder.tick();
        assert!(recorder.world_due());
        let (reserved, tick) = recorder.reserve_world().unwrap();
        assert_eq!(tick, WORLD_TICKS);
        reserved.fill(Record::new(kind::WORLD, tick, [1]));
        assert!(!recorder.world_due());
    }

    #[test]
    fn names_stay_in_their_folder() {
        let folders = Folders {
            recordings: "r".into(),
            clips: "c".into(),
        };
        assert_eq!(folders.file("a.vreplay"), Path::new("r").join("a.vreplay"));
        let clip = folders.file("../../a.clip.vreplay");
        assert_eq!(clip, Path::new("c").join("a.clip.vreplay"));
    }
}
