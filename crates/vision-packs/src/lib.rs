//! Texture packs and shader packs without a browser: Modrinth's texture packs, and the shader
//! packs of Horizon's own registry (docs/modding/src/reference/registry-index.md). Nothing is
//! asked before the page is open, and a file is checked before it reaches the player's folder.
#![forbid(unsafe_code)]
use horizon_addresses::{MODRINTH_API, MODRINTH_SITE};
use horizon_client_render::pack_browser::{MAX_PACK_BYTES, free_path, safe_file_name};
use horizon_core::version::VERSION_ID;
use horizon_mod_package::index::{self, Index};
use horizon_modrinth as modrinth;
use sha1::{Digest, Sha1};
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::{Duration, Instant},
};
use vision_hud::photo::{Photo, Ready};
use vision_net::shelf::Shelf;

/// Everything Horizon's registry lists, as its website and other tools read it.
const REGISTRY: &str = "https://horizon-rust.github.io/horizon-mods/index.json";
/// A project's page, before its id.
const REGISTRY_PAGE: &str = "https://playhorizon.dev/mods/";
/// The only place Modrinth's files are served from.
const MODRINTH_FILES: &str = "https://cdn.modrinth.com/";
/// The most the registry's list may grow to.
const MAX_REGISTRY: u64 = 16 << 20;
/// How long that list is good for.
const FRESH: Duration = Duration::from_secs(1800);
/// How many texture packs are asked for at a time.
const PAGE: usize = 24;
/// Typing settles for this long before it is searched for.
const SETTLE: Duration = Duration::from_millis(400);
/// The versions whose texture packs fit this one: older ones miss pictures or show wrong ones.
const VERSIONS: [&str; 2] = [VERSION_ID, "26.4"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Textures,
    Shaders,
}

impl Kind {
    fn folder(self) -> &'static str {
        match self {
            Kind::Textures => "resourcepacks",
            Kind::Shaders => horizon_client_render::shader_pack_list::DIR,
        }
    }

    /// The looks to pick from: what the page says and what the site calls it. The first is any.
    pub fn styles(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Kind::Textures => &[
                ("All", ""),
                ("Vanilla", "vanilla-like"),
                ("Realistic", "realistic"),
                ("Simple", "simplistic"),
                ("Themed", "themed"),
                ("PvP", "combat"),
            ],
            Kind::Shaders => &[
                ("All", ""),
                ("Vanilla", "vanilla-like"),
                ("Realistic", "realistic"),
                ("Fantasy", "fantasy"),
                ("Atmosphere", "atmosphere"),
                ("Light", "low"),
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Popular,
    Newest,
}

/// What is looked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Wish {
    pub kind: Kind,
    pub order: Order,
    /// One of [`Kind::styles`].
    pub style: usize,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    pub downloads: u64,
    icon: Option<String>,
    pub page: String,
}

/// Where a pack stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Away,
    /// On its way, from 0 to 1.
    Coming(f32),
    Here,
    /// The game shows it.
    Used,
}

/// What the page tells the player.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub good: bool,
    pub title: String,
    pub text: String,
}

/// What the game is asked to do: to show the pack with this key, or to stop.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub kind: Kind,
    pub key: String,
    pub on: bool,
}

struct Coming {
    kind: Kind,
    id: String,
    name: String,
    /// In thousandths.
    progress: Arc<AtomicU32>,
    /// The file's name once it is there.
    take: Receiver<Result<String, String>>,
}

type Answer = Option<Vec<Found>>;

pub struct Packs {
    game: PathBuf,
    root: PathBuf,
    asked: Option<Wish>,
    since: Option<Instant>,
    answer: Option<Receiver<Answer>>,
    pub found: Vec<Found>,
    pub more: bool,
    pub failed: bool,
    registry: Option<(Arc<Index>, Instant)>,
    reading: Option<Receiver<Option<Index>>>,
    looks: Shelf<Photo>,
    /// The file of each pack got from here, by kind and id.
    got: HashMap<String, String>,
    /// Whether those files are still there, seen now and then.
    here: HashMap<String, bool>,
    seen: Option<Instant>,
    /// The keys of the packs the game shows: it says them.
    pub used: Vec<String>,
    coming: Vec<Coming>,
    asks: Vec<Ask>,
    notes: Vec<Note>,
}

thread_local! {
    static HERE: RefCell<Option<Packs>> = const { RefCell::new(None) };
}

/// `game` holds `resourcepacks` and `shaderpacks`; `root` is Vision's own folder in it.
pub fn start(game: &Path, root: &Path) {
    HERE.set(Some(Packs::open(game, root)));
}

pub fn with<T>(what: impl FnOnce(&mut Packs) -> T) -> Option<T> {
    HERE.with_borrow_mut(|p| p.as_mut().map(what))
}

fn name_of(kind: Kind, id: &str) -> String {
    format!("{}/{id}", kind.folder())
}

/// What the game calls a pack file, as its options keep it.
fn key(kind: Kind, id: &str, file: &str) -> String {
    match kind {
        Kind::Textures => format!("file/{file}"),
        Kind::Shaders if file.to_ascii_lowercase().ends_with(".zip") => file.into(),
        Kind::Shaders => format!("horizon:{id}"),
    }
}

/// Asks Modrinth for what `wish` wants, after the first `from`.
fn search_modrinth(wish: &Wish, from: usize) -> Answer {
    let mut facets: Vec<(&str, &str)> = VERSIONS.map(|v| ("versions", v)).to_vec();
    let style = wish.kind.styles().get(wish.style).map_or("", |s| s.1);
    if !style.is_empty() {
        facets.push(("categories", style));
    }
    let order = match (wish.order, wish.words.is_empty()) {
        (Order::Newest, _) => "newest",
        (_, true) => "downloads",
        // The best match first when something is searched for.
        (_, false) => "relevance",
    };
    let facets = modrinth::resourcepack_facets(&facets);
    let url = modrinth::search_url(MODRINTH_API, &facets, order, from, PAGE, &wish.words);
    read_modrinth(&vision_net::json(&url)?)
}

fn read_modrinth(answer: &serde_json::Value) -> Answer {
    let (hits, _) = modrinth::parse_search_hits(answer).ok()?;
    let found = hits
        .iter()
        .filter_map(modrinth::parse_search_hit)
        .filter_map(|hit| {
            Some(Found {
                kind: Kind::Textures,
                page: format!("{MODRINTH_SITE}/resourcepack/{}", modrinth::encode(&hit.id)),
                name: hit.title?,
                author: hit.author,
                about: hit.description,
                downloads: hit.downloads,
                icon: hit.icon_url,
                id: hit.id,
            })
        });
    Some(found.collect())
}

/// The registry's shader packs this game can show.
fn search_registry(index: &Index, wish: &Wish) -> Vec<Found> {
    let style = wish.kind.styles().get(wish.style).map_or("", |s| s.1);
    let words = wish.words.to_lowercase();
    let mut found: Vec<_> = (index.projects.iter())
        .filter(|p| matches!(p.kind, index::Kind::Shader | index::Kind::ShaderPack))
        .filter(|p| match style {
            "" => true,
            // Both are easy on the computer.
            "low" => p.categories.iter().any(|c| c == "low" || c == "potato"),
            // The registry knows half-realistic ones too.
            "realistic" => p.categories.iter().any(|c| c.ends_with(style)),
            _ => p.categories.iter().any(|c| c == style),
        })
        .filter(|p| {
            let all = format!("{} {} {}", p.name, p.summary, p.authors.join(" ")).to_lowercase();
            words.split_whitespace().all(|word| all.contains(word))
        })
        .filter_map(|p| Some((p, index.installable(p, VERSION_ID)?)))
        .collect();
    match wish.order {
        Order::Popular => found.sort_by(|a, b| b.0.downloads.cmp(&a.0.downloads)),
        Order::Newest => found.sort_by(|a, b| b.1.published.cmp(&a.1.published)),
    }
    let found = found.into_iter().map(|(p, _)| Found {
        kind: Kind::Shaders,
        id: p.id.clone(),
        name: p.name.clone(),
        author: p.authors.join(", "),
        about: p.summary.clone(),
        downloads: p.downloads,
        icon: p.icon.clone(),
        page: format!("{REGISTRY_PAGE}{}", p.id),
    });
    found.collect()
}

/// Gets a pack into `dir`; the name of its file.
fn get(
    dir: &Path,
    work: &Path,
    id: &str,
    kind: Kind,
    index: Option<&Index>,
    progress: &AtomicU32,
) -> Result<String, String> {
    let mut told = |part: f32| progress.store((part * 1000.0) as u32, Ordering::Relaxed);
    fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let (name, coming) = match kind {
        Kind::Textures => {
            let file =
                modrinth::resolve_version_file(MODRINTH_API, id, VERSION_ID, &VERSIONS, |url| {
                    vision_net::text(url).ok_or_else(|| "Modrinth did not answer.".into())
                })?;
            if !file.url.starts_with(MODRINTH_FILES) {
                return Err("Its file is not on Modrinth.".into());
            }
            let name = safe_file_name(&file.filename);
            let coming = work.join(&name);
            vision_net::download_to(&file.url, &coming, MAX_PACK_BYTES as u64, &mut told)
                .map_err(|e| e.to_string())?;
            let sum = file.sha1.ok_or("Modrinth gives no checksum for it.")?;
            let is = sha1_of(&coming).map_err(|e| e.to_string())?;
            if !is.eq_ignore_ascii_case(&sum) {
                _ = fs::remove_file(&coming);
                return Err("The file arrived broken. Try again.".into());
            }
            (name, coming)
        }
        Kind::Shaders => {
            let index = index.ok_or("The list of shaders is not here yet.")?;
            let project = index.project(id).ok_or("It is not in the list any more.")?;
            let version = index
                .installable(project, VERSION_ID)
                .ok_or("It does not work with this version.")?;
            let name = version.file.name.clone();
            let coming = work.join(&name);
            vision_net::download_to(&version.file.url, &coming, index::MAX_FILE, &mut told)
                .map_err(|e| e.to_string())?;
            // Its size, checksum, signature and what it says about itself.
            if let Err(e) = index::check_file(index, project, version, &coming) {
                _ = fs::remove_file(&coming);
                return Err(e);
            }
            (name, coming)
        }
    };
    put(dir, &name, &coming)
}

/// Moves the finished file into the packs' folder, never over one that is there.
fn put(dir: &Path, name: &str, coming: &Path) -> Result<String, String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let to = free_path(dir, name).ok_or("There are too many files of that name.")?;
    fs::rename(coming, &to).map_err(|e| e.to_string())?;
    let name = to.file_name().map(|n| n.to_string_lossy().into_owned());
    name.ok_or_else(|| "It has no name.".into())
}

fn sha1_of(file: &Path) -> std::io::Result<String> {
    let mut sum = Sha1::new();
    std::io::copy(&mut fs::File::open(file)?, &mut sum)?;
    Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Runs `what` on a thread of its own.
fn away<T: Send + 'static>(what: impl FnOnce() -> T + Send + 'static) -> Option<Receiver<T>> {
    let (give, take) = channel();
    std::thread::Builder::new()
        .name("vision-packs".into())
        .spawn(move || _ = give.send(what()))
        .ok()
        .map(|_| take)
}

impl Packs {
    fn open(game: &Path, root: &Path) -> Self {
        let root = root.join("packs");
        let got = fs::read(root.join("got.json"))
            .ok()
            .and_then(|text| serde_json::from_slice::<HashMap<String, String>>(&text).ok());
        Self {
            game: game.into(),
            root,
            asked: None,
            since: None,
            answer: None,
            found: Vec::new(),
            more: false,
            failed: false,
            registry: None,
            reading: None,
            looks: Shelf::new(300),
            got: got.unwrap_or_default(),
            here: HashMap::new(),
            seen: None,
            used: Vec::new(),
            coming: Vec::new(),
            asks: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub fn folder(&self, kind: Kind) -> PathBuf {
        self.game.join(kind.folder())
    }

    fn keep(&self) {
        let text = serde_json::to_vec_pretty(&self.got).unwrap_or_default();
        let written = fs::create_dir_all(&self.root)
            .and_then(|()| fs::write(self.root.join("got.json"), text));
        if let Err(e) = written {
            log::warn!("which packs are here could not be saved: {e}");
        }
    }

    /// Looks for `wish`, once it stands still. True when what was found is of another one.
    pub fn look(&mut self, wish: &Wish) -> bool {
        let wish = Wish {
            words: wish.words.trim().into(),
            ..wish.clone()
        };
        let new = self.asked.as_ref() != Some(&wish);
        if new {
            let typed = self.asked.as_ref().is_some_and(|a| {
                a.words != wish.words && a.kind == wish.kind && wish.kind == Kind::Textures
            });
            self.found.clear();
            (self.more, self.failed, self.answer) = (false, false, None);
            self.asked = Some(wish);
            let wait = if typed { SETTLE } else { Duration::ZERO };
            self.since = Some(Instant::now() + wait);
        }
        if self.since.is_some_and(|at| Instant::now() >= at) {
            self.since = None;
            self.next();
        }
        self.hear();
        new
    }

    /// Asks for more of the same, or again.
    pub fn next(&mut self) {
        let Some(wish) = self.asked.clone().filter(|_| self.answer.is_none()) else {
            return;
        };
        self.failed = false;
        match wish.kind {
            Kind::Textures => {
                let from = self.found.len();
                self.answer = away(move || search_modrinth(&wish, from));
                self.failed = self.answer.is_none();
            }
            Kind::Shaders => match &self.registry {
                Some((index, at)) if at.elapsed() < FRESH => {
                    self.found = search_registry(index, &wish);
                }
                _ => self.read_registry(),
            },
        }
    }

    fn read_registry(&mut self) {
        if self.reading.is_none() {
            self.reading = away(|| {
                let text = vision_net::download(REGISTRY, MAX_REGISTRY)?;
                Index::parse(std::str::from_utf8(&text).ok()?)
                    .inspect_err(|e| log::warn!("Horizon's list can't be read: {e}"))
                    .ok()
            });
            self.failed = self.reading.is_none();
        }
    }

    fn hear(&mut self) {
        let shaders = self.asked.as_ref().filter(|a| a.kind == Kind::Shaders);
        if let Some(reading) = &self.reading {
            match reading.try_recv() {
                Ok(Some(index)) => {
                    if let Some(wish) = shaders {
                        self.found = search_registry(&index, wish);
                    }
                    self.registry = Some((Arc::new(index), Instant::now()));
                    self.reading = None;
                }
                Err(TryRecvError::Empty) => {}
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    self.failed |= shaders.is_some();
                    self.reading = None;
                }
            }
        }
        let Some(answer) = &self.answer else { return };
        match answer.try_recv() {
            Ok(Some(found)) => {
                self.more = found.len() >= PAGE;
                for one in found {
                    if self.found.iter().all(|f| f.id != one.id) {
                        self.found.push(one);
                    }
                }
            }
            Err(TryRecvError::Empty) => return,
            Ok(None) | Err(TryRecvError::Disconnected) => {
                (self.failed, self.more) = (true, false);
            }
        }
        self.answer = None;
    }

    pub fn is_busy(&self) -> bool {
        let shaders = (self.asked.as_ref()).is_some_and(|a| a.kind == Kind::Shaders);
        self.answer.is_some() || self.since.is_some() || shaders && self.reading.is_some()
    }

    /// The picture on a card: none while it comes, `Some(None)` when there is none.
    pub fn picture(&mut self, found: &Found) -> Option<&Option<Photo>> {
        let Some(icon) = found.icon.clone() else {
            return Some(&None);
        };
        self.looks.get(&icon.clone(), || {
            Box::new(move || {
                let ready = Ready {
                    most: 128,
                    round: 0.12,
                    smooth: true,
                };
                Photo::load(&vision_net::public(&icon)?, ready)
            })
        })
    }

    /// Other cards are shown: pictures still to come aren't needed, and a missing one may be.
    pub fn turned(&mut self) {
        self.looks.drop_waiting();
        self.looks.retry();
    }

    /// The file of `found` in its folder, if it is there.
    fn file(&self, found: &Found) -> Option<String> {
        let name = name_of(found.kind, &found.id);
        if let Some(file) = self.got.get(&name)
            && self.here.get(&name) == Some(&true)
        {
            return Some(file.clone());
        }
        // One the player put there before, under the name the registry gives it.
        let (index, _) = self.registry.as_ref().filter(|_| found.kind == Kind::Shaders)?;
        let version = index.installable(index.project(&found.id)?, VERSION_ID)?;
        (self.here.get(&version.file.name) == Some(&true)).then(|| version.file.name.clone())
    }

    pub fn state(&self, found: &Found) -> State {
        let coming = |c: &&Coming| c.kind == found.kind && c.id == found.id;
        if let Some(coming) = self.coming.iter().find(coming) {
            return State::Coming(coming.progress.load(Ordering::Relaxed) as f32 / 1000.0);
        }
        match self.file(found) {
            None => State::Away,
            Some(file) if self.used.contains(&key(found.kind, &found.id, &file)) => State::Used,
            Some(_) => State::Here,
        }
    }

    /// What a press on `found` does: gets it, shows it or stops showing it.
    pub fn press(&mut self, found: &Found) {
        match (self.state(found), self.file(found)) {
            (State::Away, _) => self.fetch(found),
            (state @ (State::Here | State::Used), Some(file)) => self.asks.push(Ask {
                kind: found.kind,
                key: key(found.kind, &found.id, &file),
                on: state == State::Here,
            }),
            _ => {}
        }
    }

    fn fetch(&mut self, found: &Found) {
        let progress = Arc::new(AtomicU32::new(0));
        let (dir, id, kind, told) = (
            self.folder(found.kind),
            found.id.clone(),
            found.kind,
            progress.clone(),
        );
        let index = self.registry.as_ref().map(|(index, _)| index.clone());
        // A folder of its own, so that two of the same name don't meet.
        let work = self.root.join("coming").join(&found.id);
        let take = away(move || {
            let done = get(&dir, &work, &id, kind, index.as_deref(), &told);
            _ = fs::remove_dir_all(&work);
            done
        });
        match take {
            Some(take) => self.coming.push(Coming {
                kind: found.kind,
                id: found.id.clone(),
                name: found.name.clone(),
                progress,
                take,
            }),
            None => self.warn(&found.name, "It could not be started."),
        }
    }

    /// What goes on while the page is open.
    pub fn tick(&mut self) {
        let mut coming = std::mem::take(&mut self.coming);
        coming.retain(|c| {
            let done = match c.take.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Ok(done) => done,
                Err(TryRecvError::Disconnected) => Err("It stopped.".into()),
            };
            match done {
                Ok(file) => {
                    self.got.insert(name_of(c.kind, &c.id), file);
                    self.keep();
                    self.seen = None;
                    self.notes.push(Note {
                        good: true,
                        title: format!("{} is here", c.name),
                        text: "Press Use to turn it on.".into(),
                    });
                }
                Err(why) => {
                    log::warn!("the pack {} could not be got: {why}", c.id);
                    self.warn(&format!("Could not get {}", c.name), &why);
                }
            }
            false
        });
        self.coming.append(&mut coming);
        if (self.seen).is_none_or(|at| at.elapsed() > Duration::from_secs(2)) {
            self.seen = Some(Instant::now());
            self.here = (self.got.iter())
                .map(|(name, file)| {
                    let folder = name.split('/').next().unwrap_or_default();
                    (name.clone(), self.game.join(folder).join(file).exists())
                })
                .collect();
            for file in fs::read_dir(self.folder(Kind::Shaders)).into_iter().flatten() {
                if let Some(name) = file.ok().and_then(|f| f.file_name().into_string().ok()) {
                    self.here.insert(name, true);
                }
            }
        }
    }

    fn warn(&mut self, title: &str, text: &str) {
        self.notes.push(Note {
            good: false,
            title: title.into(),
            text: text.into(),
        });
    }

    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(kind: Kind, words: &str) -> Wish {
        Wish {
            kind,
            order: Order::Popular,
            style: 0,
            words: words.into(),
        }
    }

    fn found(kind: Kind, id: &str) -> Found {
        Found {
            kind,
            id: id.into(),
            name: id.into(),
            author: String::new(),
            about: String::new(),
            downloads: 0,
            icon: None,
            page: String::new(),
        }
    }

    #[test]
    fn modrinths_answer_is_read() {
        let answer = serde_json::json!({ "hits": [
            { "project_id": "aa", "title": "Blue", "author": "someone", "description": "d", "downloads": 12 },
            { "title": "no id" },
        ], "total_hits": 2 });
        let all = read_modrinth(&answer).unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].page, "https://modrinth.com/resourcepack/aa");
        assert!(read_modrinth(&serde_json::json!({ "error": "no" })).is_none());
    }

    #[test]
    fn the_registry_shows_shaders_only() {
        let project = |id: &str, kind: &str, file: &str, api: &str, downloads: u32| {
            serde_json::json!({
                "id": id, "kind": kind, "name": id, "summary": "Soft light.", "authors": ["A"],
                "description": "A long enough description of what this pack does to the light of the game.",
                "owners": ["a"], "license": "MIT", "source": "https://github.com/a/b",
                "icon": "https://example.com/i.png", "categories": ["vanilla-like"],
                "downloads": downloads,
                "versions": [{ "version": "1.0.0", "published": "2026-12-01", "api": api, "game": VERSION_ID,
                    "file": { "name": file, "size": 1, "sha256": "a".repeat(64), "url":
                        format!("https://github.com/horizon-rust/horizon-mods/releases/download/{id}-1.0.0/{file}") } }]
            })
        };
        let text = serde_json::json!({ "schema": 1, "revoked": [], "projects": [
            project("soft", "shader", "soft-1.0.0.hshader", horizon_shader_line(), 5),
            project("glow", "shaderpack", "glow-1.0.0.zip", "", 9),
            project("pack", "resourcepack", "pack-1.0.0.zip", "", 99),
        ]});
        let index = Index::parse(&text.to_string()).unwrap();
        let ids = |wish: &Wish| -> Vec<String> {
            search_registry(&index, wish).into_iter().map(|f| f.id).collect()
        };
        assert_eq!(ids(&wish(Kind::Shaders, "")), ["glow", "soft"]);
        assert_eq!(ids(&wish(Kind::Shaders, "SOFT light")), ["glow", "soft"]);
        assert_eq!(ids(&wish(Kind::Shaders, "glow")), ["glow"]);
        let realistic = Wish {
            style: 2,
            ..wish(Kind::Shaders, "")
        };
        assert!(ids(&realistic).is_empty());
    }

    fn horizon_shader_line() -> &'static str {
        horizon_mod_package::index::SHADER_API
    }

    #[test]
    fn a_pack_that_is_here_is_used_and_put_away() {
        let game = tempfile::tempdir().unwrap();
        let mut packs = Packs::open(game.path(), &game.path().join("vision"));
        let (one, soft) = (found(Kind::Textures, "aa"), found(Kind::Shaders, "soft"));
        packs.tick();
        assert_eq!(packs.state(&one), State::Away);
        for (kind, id, file) in [
            (Kind::Textures, "aa", "Blue.zip"),
            (Kind::Shaders, "soft", "soft-1.hshader"),
        ] {
            let coming = game.path().join("coming");
            fs::write(&coming, b"pack").unwrap();
            assert_eq!(put(&packs.folder(kind), file, &coming).unwrap(), file);
            packs.got.insert(name_of(kind, id), file.into());
        }
        packs.keep();
        packs.seen = None;
        packs.tick();
        assert_eq!(packs.state(&one), State::Here);
        packs.press(&one);
        packs.press(&soft);
        let asks = packs.take_asks();
        assert_eq!((asks[0].key.as_str(), asks[0].on), ("file/Blue.zip", true));
        assert_eq!((asks[1].key.as_str(), asks[1].on), ("horizon:soft", true));
        packs.used = vec!["file/Blue.zip".into()];
        packs.press(&one);
        assert!(!packs.take_asks()[0].on);
        // Known the next time too, until the file is gone.
        let mut again = Packs::open(game.path(), &game.path().join("vision"));
        again.tick();
        assert_eq!(again.state(&one), State::Here);
        fs::remove_file(game.path().join("resourcepacks/Blue.zip")).unwrap();
        again.seen = None;
        again.tick();
        assert_eq!(again.state(&one), State::Away);
    }

    #[test]
    fn a_file_never_lands_on_another() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("p.zip"), b"mine").unwrap();
        let coming = dir.path().join("coming");
        fs::write(&coming, b"new").unwrap();
        assert_eq!(put(dir.path(), "p.zip", &coming).unwrap(), "p (2).zip");
        assert_eq!(fs::read(dir.path().join("p.zip")).unwrap(), b"mine");
    }

    /// Asks the real sites and gets one of each: `cargo test -p vision-packs -- --ignored`.
    #[test]
    #[ignore = "asks the internet"]
    fn the_real_sites_answer() {
        let game = tempfile::tempdir().unwrap();
        let mut packs = Packs::open(game.path(), &game.path().join("vision"));
        for kind in [Kind::Textures, Kind::Shaders] {
            let end = Instant::now() + Duration::from_secs(60);
            let wait = |packs: &mut Packs, until: &dyn Fn(&Packs) -> bool| {
                while !until(packs) {
                    assert!(Instant::now() < end && !packs.failed, "{:?}", packs.notes);
                    packs.look(&wish(kind, ""));
                    packs.tick();
                    std::thread::sleep(Duration::from_millis(50));
                }
            };
            packs.look(&wish(kind, ""));
            wait(&mut packs, &|p| !p.found.is_empty());
            assert!(packs.found.iter().all(|f| f.kind == kind));
            let smallest = packs.found.last().unwrap().clone();
            println!("{kind:?}: {} found, getting {}", packs.found.len(), smallest.name);
            packs.press(&smallest);
            wait(&mut packs, &|p| p.state(&smallest) == State::Here);
            println!("{:?}", packs.take_notes());
        }
    }
}
