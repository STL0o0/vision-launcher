//! The model at work on a thread of its own: it learns what everything means once, keeps that in
//! a file, and answers what a query is like.
use crate::{Doc, model::Model, model::WIDE};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// Who is asked for the model.
pub const MODEL_SITE: &str = "huggingface.co";
/// The very files SmartSearch comes with, by their SHA-256.
const FILES: [(&str, &str, &str); 2] = [
    (
        "model.onnx",
        "https://huggingface.co/Snowflake/snowflake-arctic-embed-xs/resolve/main/onnx/model_int8.onnx",
        "e6aa5e656466a73d7c3111e9a3378bd13e5b93af30eaac2b3f13fd56692589a1",
    ),
    (
        "tokenizer.json",
        "https://huggingface.co/Snowflake/snowflake-arctic-embed-xs/resolve/main/tokenizer.json",
        "91f1def9b9391fdabe028cd3f3fcc4efd34e5d1f08c3bf2de513ebb5911a1854",
    ),
];
const MOST: u64 = 64 << 20;
const LEARNED: &str = "learned.bin";
const MAGIC: &[u8; 8] = b"VISMEAN1";
/// The model is let go when nothing was asked for so long.
const IDLE: Duration = Duration::from_secs(120);
/// How often what was learned is written while there is more.
const WRITE_EVERY: usize = 250;
/// The answers kept, for going back and forth in a query.
const ANSWERS: usize = 32;

/// What the model is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    /// Its file is on its way.
    Fetching,
    Learning,
    Ready,
    /// The file didn't come, or is broken.
    Failed,
}

/// Numbers as bytes: each text's sum up to one, so none is above it.
type Meant = Box<[i8]>;

#[derive(Default)]
struct Shared {
    on: bool,
    running: bool,
    state: State,
    folder: PathBuf,
    learned: HashMap<u64, Meant>,
    read: bool,
    to_learn: VecDeque<(u64, String)>,
    /// How many there were to learn.
    all: usize,
    asked: Option<String>,
    answers: VecDeque<(String, Vec<f32>)>,
    /// Goes up with every answer and everything learned.
    version: u64,
}

/// What the menu asks what things mean.
#[derive(Clone, Default)]
pub struct Meaning {
    shared: Arc<(Mutex<Shared>, Condvar)>,
}

fn hash(text: &str) -> u64 {
    let digest = Sha256::digest(text.as_bytes());
    u64::from_le_bytes(std::array::from_fn(|i| digest[i]))
}

fn lock(shared: &(Mutex<Shared>, Condvar)) -> MutexGuard<'_, Shared> {
    shared.0.lock().unwrap_or_else(|e| e.into_inner())
}

impl Meaning {
    /// Turns it on, with its files in `folder`, or off.
    pub fn set(&self, on: bool, folder: impl FnOnce() -> PathBuf) {
        let mut shared = lock(&self.shared);
        if shared.on == on {
            return;
        }
        shared.on = on;
        if on {
            shared.folder = folder();
            self.start(shared);
        } else {
            *shared = Shared {
                running: shared.running,
                version: shared.version + 1,
                ..Shared::default()
            };
            self.shared.1.notify_all();
        }
    }

    pub fn state(&self) -> State {
        lock(&self.shared).state
    }

    /// How much is learned, from 0 to 1.
    pub fn done(&self) -> f32 {
        let shared = lock(&self.shared);
        1.0 - shared.to_learn.len() as f32 / shared.all.max(1) as f32
    }

    /// Goes up when [`Self::like`] may answer something else.
    pub fn version(&self) -> u64 {
        lock(&self.shared).version
    }

    /// Learns what it does not know yet of `docs`, and forgets what is no longer there.
    pub fn learn(&self, docs: &[Doc]) {
        let mut shared = lock(&self.shared);
        if !shared.on {
            return;
        }
        shared.load();
        let told: Vec<(u64, String)> = docs
            .iter()
            .filter(|d| !d.last)
            .map(|d| d.told())
            .map(|text| (hash(&text), text))
            .collect();
        let mut seen: HashSet<u64> = told.iter().map(|t| t.0).collect();
        shared.learned.retain(|of, _| seen.contains(of));
        seen.retain(|of| !shared.learned.contains_key(of));
        shared.to_learn = told.into_iter().filter(|(of, _)| seen.remove(of)).collect();
        shared.all = shared.to_learn.len();
        shared.version += 1;
        if shared.all > 0 {
            self.start(shared);
        }
    }

    /// How alike each of `docs` is to `query`, from 0 to 1. `None` until that is worked out.
    pub fn like(&self, docs: &[Doc], query: &str) -> Option<Vec<f32>> {
        let mut shared = lock(&self.shared);
        if !shared.on || query.trim().is_empty() {
            return None;
        }
        let Some((_, asked)) = shared.answers.iter().find(|(of, _)| of == query) else {
            if shared.asked.as_deref() != Some(query) {
                shared.asked = Some(query.into());
                self.start(shared);
            }
            return None;
        };
        let score = |doc: &Doc| {
            if doc.last {
                return 0.0;
            }
            let Some(meant) = shared.learned.get(&hash(&doc.told())) else {
                return 0.0;
            };
            let long = meant.iter().map(|v| f32::from(*v).powi(2)).sum::<f32>();
            let sum: f32 = meant
                .iter()
                .zip(asked)
                .map(|(a, b)| f32::from(*a) * b)
                .sum();
            (1.0 + sum / long.sqrt().max(1.0)) / 2.0
        };
        Some(docs.iter().map(score).collect())
    }

    /// Whether it is on and was told nothing.
    pub fn is_blank(&self) -> bool {
        let shared = lock(&self.shared);
        shared.on && shared.learned.is_empty() && shared.to_learn.is_empty()
    }

    /// Forgets everything learned, for it to be told anew.
    pub fn forget(&self) {
        let mut shared = lock(&self.shared);
        shared.learned.clear();
        shared.to_learn.clear();
        shared.version += 1;
        let file = shared.folder.join(LEARNED);
        if shared.on && file.is_file() {
            let _ = std::fs::remove_file(file);
        }
    }

    /// Gets the thread going, or wakes it up.
    fn start(&self, mut shared: MutexGuard<'_, Shared>) {
        if shared.state == State::Failed {
            return;
        }
        if shared.running {
            self.shared.1.notify_all();
            return;
        }
        let with = self.shared.clone();
        let run = move || work(&with);
        let started = std::thread::Builder::new().name("vision-search".into());
        shared.running = started.spawn(run).is_ok();
    }
}

impl Shared {
    /// Reads what was learned before.
    fn load(&mut self) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        let bytes = std::fs::read(self.folder.join(LEARNED)).unwrap_or_default();
        let Some(bytes) = bytes.strip_prefix(MAGIC) else {
            return;
        };
        for one in bytes.as_chunks::<{ 8 + WIDE }>().0 {
            let (of, meant) = one.split_at(8);
            let of = u64::from_le_bytes(std::array::from_fn(|i| of[i]));
            self.learned
                .insert(of, meant.iter().map(|b| *b as i8).collect());
        }
    }

    fn written(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        for (of, meant) in &self.learned {
            out.extend(of.to_le_bytes());
            out.extend(meant.iter().map(|v| *v as u8));
        }
        out
    }
}

/// Writes the whole file or none of it.
fn write(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let new = folder.join(format!("{name}.new"));
    std::fs::write(&new, bytes)?;
    std::fs::rename(new, folder.join(name))
}

/// One of the model's files, from the folder or else from the internet.
fn file(folder: &Path, (name, url, sum): (&str, &str, &str)) -> Option<Vec<u8>> {
    let right = |bytes: &Vec<u8>| {
        let digest = Sha256::digest(bytes);
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
            == sum
    };
    if let Some(bytes) = std::fs::read(folder.join(name)).ok().filter(right) {
        return Some(bytes);
    }
    let bytes = vision_net::download(url, MOST)?;
    if !right(&bytes) {
        log::warn!("the search model's {name} is not the one expected");
        return None;
    }
    if let Err(e) = write(folder, name, &bytes) {
        log::warn!("the search model's {name} can't be kept: {e}");
    }
    Some(bytes)
}

fn work(with: &(Mutex<Shared>, Condvar)) {
    let folder = {
        let mut shared = lock(with);
        shared.state = State::Fetching;
        shared.folder.clone()
    };
    let model = file(&folder, FILES[0])
        .zip(file(&folder, FILES[1]))
        .and_then(|(model, tokens)| Model::new(&model, &tokens));
    let mut shared = lock(with);
    let Some(model) = model else {
        if shared.on {
            shared.state = State::Failed;
        }
        shared.running = false;
        return;
    };
    let mut new = 0;
    let mut used = Instant::now();
    loop {
        if !shared.on {
            shared.running = false;
            return;
        }
        if let Some(query) = shared.asked.clone() {
            drop(shared);
            let meant = model.query(&query);
            shared = lock(with);
            if shared.asked.as_ref() == Some(&query) {
                shared.asked = None;
            }
            shared.answers.push_back((query, meant));
            if shared.answers.len() > ANSWERS {
                shared.answers.pop_front();
            }
            shared.version += 1;
            used = Instant::now();
        } else if let Some((of, text)) = shared.to_learn.pop_front() {
            shared.state = State::Learning;
            drop(shared);
            let began = Instant::now();
            let meant = model.text(&text);
            let meant = meant.iter().map(|v| (v * 127.0).round() as i8).collect();
            let took = began.elapsed();
            shared = lock(with);
            if !shared.on {
                continue;
            }
            shared.learned.insert(of, meant);
            shared.version += 1;
            new += 1;
            if new >= WRITE_EVERY || shared.to_learn.is_empty() {
                new = 0;
                let bytes = shared.written();
                drop(shared);
                if let Err(e) = write(&folder, LEARNED, &bytes) {
                    log::warn!("what the search learned can't be kept: {e}");
                }
                shared = lock(with);
            }
            // Half of the time belongs to the game; a query does not wait for it.
            if shared.asked.is_none() && shared.on {
                shared = with
                    .1
                    .wait_timeout(shared, took)
                    .unwrap_or_else(|e| e.into_inner())
                    .0;
            }
            used = Instant::now();
        } else {
            shared.state = State::Ready;
            let left = IDLE.saturating_sub(used.elapsed());
            if left.is_zero() {
                shared.running = false;
                return;
            }
            shared = with
                .1
                .wait_timeout(shared, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

#[cfg(test)]
pub(crate) fn tests_round(folder: &Path) -> Vec<u8> {
    let mut shared = Shared {
        folder: folder.into(),
        ..Shared::default()
    };
    shared.load();
    shared.written()
}
