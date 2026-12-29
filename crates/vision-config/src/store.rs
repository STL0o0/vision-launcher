//! Where the settings are kept: `vision/config/<mod>.json` in the game folder for the default
//! profile and `vision/profiles/<name>/<mod>.json` for the others.
use crate::Document;
use serde_json::{Map, Value as Json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime},
};

/// How long a change waits for the next one before it is written.
const SETTLE: Duration = Duration::from_millis(500);
/// How often one file is looked at for a change from outside the game.
const LOOK: Duration = Duration::from_millis(100);

/// Something the player should be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// Options that could not be read went back to their defaults; the old file was kept.
    Reset {
        id: &'static str,
        options: Vec<&'static str>,
    },
    /// The file could not be written, with the system's reason.
    NotSaved { id: &'static str, why: String },
}

/// The settings files of one game folder.
pub struct Store {
    pub(crate) root: PathBuf,
    pub(crate) documents: Vec<&'static dyn Document>,
    pub(crate) profiles: crate::profiles::List,
    /// The time of each document's file when it was last read or written.
    seen: Vec<Option<SystemTime>>,
    changed: Option<Instant>,
    looked: Instant,
    next_look: usize,
    notices: Vec<Notice>,
    write_failed: bool,
    /// The settings are being tried out: nothing is written or read meanwhile.
    held: bool,
}

impl Store {
    /// Opens the settings under `root` and loads every document from the active profile.
    pub fn open(root: PathBuf, documents: Vec<&'static dyn Document>) -> Self {
        let profiles = crate::profiles::List::read(&root);
        let mut store = Self {
            root,
            seen: vec![None; documents.len()],
            documents,
            profiles,
            changed: None,
            looked: Instant::now(),
            next_look: 0,
            notices: Vec::new(),
            write_failed: false,
            held: false,
        };
        store.load_all();
        store
    }

    /// The folder of the active profile.
    pub fn folder(&self) -> PathBuf {
        self.profile_folder(self.profiles.active())
    }

    pub(crate) fn profile_folder(&self, profile: &str) -> PathBuf {
        if profile.is_empty() {
            self.root.join("config")
        } else {
            self.root.join("profiles").join(profile)
        }
    }

    fn file(&self, i: usize) -> PathBuf {
        self.folder()
            .join(format!("{}.json", self.documents[i].id()))
    }

    pub(crate) fn load_all(&mut self) {
        for i in 0..self.documents.len() {
            self.load(i);
        }
    }

    fn load(&mut self, i: usize) {
        let path = self.file(i);
        let document = self.documents[i];
        self.seen[i] = modified(&path);
        let map = match fs::read(&path) {
            Ok(bytes) => match serde_json::from_slice::<Map<String, Json>>(&bytes) {
                Ok(map) => map,
                Err(e) => {
                    log::warn!("Vision: {} could not be read: {e}", path.display());
                    keep_aside(&path);
                    document.load(&Map::new());
                    self.notices.push(Notice::Reset {
                        id: document.id(),
                        options: Vec::new(),
                    });
                    return;
                }
            },
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    log::warn!("Vision: {} could not be opened: {e}", path.display());
                }
                Map::new()
            }
        };
        let bad = document.load(&map);
        document.take_unsaved();
        if !bad.is_empty() {
            keep_aside(&path);
            document.mark_unsaved();
            self.notices.push(Notice::Reset {
                id: document.id(),
                options: bad,
            });
        }
    }

    /// Call every tick: writes what changed once it has settled, and reads a file that was
    /// changed outside the game.
    pub fn tick(&mut self, now: Instant) {
        if self.held {
            return;
        }
        for i in 0..self.documents.len() {
            if self.documents[i].take_unsaved() {
                self.documents[i].mark_unsaved();
                self.changed.get_or_insert(now);
            }
        }
        if self
            .changed
            .is_some_and(|at| now.duration_since(at) >= SETTLE)
        {
            self.save();
        }
        if self.changed.is_none()
            && !self.documents.is_empty()
            && now.saturating_duration_since(self.looked) >= LOOK
        {
            self.looked = now;
            self.next_look = (self.next_look + 1) % self.documents.len();
            let i = self.next_look;
            let on_disk = modified(&self.file(i));
            if on_disk.is_some() && on_disk != self.seen[i] {
                self.load(i);
            }
        }
    }

    /// Leaves the files alone while settings change only to be put back.
    pub fn hold(&mut self, held: bool) {
        self.held = held;
    }

    /// Writes every document that changed.
    pub fn save(&mut self) {
        if self.held {
            return;
        }
        self.changed = None;
        for i in 0..self.documents.len() {
            let document = self.documents[i];
            if !document.take_unsaved() {
                continue;
            }
            let path = self.file(i);
            match write_json(&path, &document.to_json()) {
                Ok(()) => {
                    self.seen[i] = modified(&path);
                    self.write_failed = false;
                }
                Err(e) => {
                    log::warn!("Vision: {} could not be saved: {e}", path.display());
                    // Said once, not on every change of a slider on a full disk.
                    if !self.write_failed {
                        self.write_failed = true;
                        self.notices.push(Notice::NotSaved {
                            id: document.id(),
                            why: e.to_string(),
                        });
                    }
                }
            }
        }
    }

    /// What has gone wrong since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Keeps a file that could not be read, unless one was kept already.
fn keep_aside(path: &Path) {
    let aside = path.with_extension("json.corrupted");
    if !aside.exists()
        && let Err(e) = fs::copy(path, &aside)
    {
        log::warn!("Vision: {} could not be kept: {e}", path.display());
    }
}

/// Writes beside the file and moves it over, so a crash never leaves half of one.
pub(crate) fn write_json(path: &Path, map: &Map<String, Json>) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let part = path.with_extension("json.part");
    fs::write(&part, serde_json::to_vec_pretty(map)?)?;
    fs::rename(&part, path)
}
