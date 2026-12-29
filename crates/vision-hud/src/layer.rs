//! Every widget on the screen, kept in one file of the profile.
use crate::{Kind, Piece, look::STYLE, vanilla, widgets};
use serde_json::{Map, Value as Json, json};
use std::sync::{
    Arc, OnceLock, RwLock,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};
use vision_config::{Document, Module};

pub static LAYER: Layer = Layer::new();

type Pieces = Arc<Vec<&'static Piece>>;

/// The ids of the game's own parts start here; the player's widgets never get this far.
const NATIVE: u32 = u32::MAX / 2;

pub struct Layer {
    /// The parts of the game's HUD, which are always there.
    natives: OnceLock<Vec<&'static Piece>>,
    pieces: RwLock<Option<Pieces>>,
    /// Entries for widgets this version doesn't have, written back as they were.
    unknown: RwLock<Vec<Json>>,
    next: AtomicU32,
    version: AtomicU64,
    unsaved: AtomicBool,
}

impl Layer {
    const fn new() -> Self {
        Self {
            natives: OnceLock::new(),
            pieces: RwLock::new(None),
            unknown: RwLock::new(Vec::new()),
            next: AtomicU32::new(1),
            version: AtomicU64::new(0),
            unsaved: AtomicBool::new(false),
        }
    }

    /// In the order they were added.
    pub fn pieces(&self) -> Pieces {
        let pieces = self.pieces.read().unwrap_or_else(|e| e.into_inner());
        pieces.clone().unwrap_or_default()
    }

    /// The parts of the game's HUD, in the order of [`vanilla::Which`].
    pub fn natives(&self) -> &[&'static Piece] {
        self.natives.get_or_init(|| {
            let ids = NATIVE..;
            let all = ids.zip(&vanilla::ALL);
            all.map(|(id, kind)| Piece::new(id, kind)).collect()
        })
    }
    pub fn native(&self, which: vanilla::Which) -> &'static Piece {
        self.natives()[which as usize]
    }

    /// The parts of the game's HUD and then the player's widgets.
    pub fn everything(&self) -> Vec<&'static Piece> {
        let mut all = self.natives().to_vec();
        all.extend(self.pieces().iter());
        all
    }

    pub fn find(&self, id: u32) -> Option<&'static Piece> {
        if let Some(at) = id.checked_sub(NATIVE) {
            return self.natives().get(at as usize).copied();
        }
        self.pieces().iter().find(|p| p.id == id).copied()
    }

    /// Goes up when a widget is added or removed.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    fn put(&self, pieces: Vec<&'static Piece>) {
        *self.pieces.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(pieces));
        self.version.fetch_add(1, Ordering::Release);
        self.mark_unsaved();
    }

    pub fn add(&self, kind: &'static Kind) -> &'static Piece {
        let piece = Piece::new(self.next.fetch_add(1, Ordering::Relaxed), kind);
        let mut pieces = self.pieces().to_vec();
        let order = pieces
            .iter()
            .map(|p| p.state().order)
            .max()
            .map_or(0, |o| o + 1);
        piece.change(|state| state.order = order);
        pieces.push(piece);
        self.put(pieces);
        piece
    }

    pub fn remove(&self, id: u32) {
        let mut pieces = self.pieces().to_vec();
        pieces.retain(|p| p.id != id);
        self.put(pieces);
    }

    /// The whole layer, for the editor's undo and its clipboard.
    pub fn snapshot(&self) -> Json {
        Json::Object(self.to_json())
    }

    pub fn restore(&self, snapshot: &Json) {
        if let Some(map) = snapshot.as_object() {
            self.load(map);
            self.mark_unsaved();
        }
    }

    /// Adds a copy of what [`Piece`] wrote; `None` for a widget this version doesn't have.
    pub fn paste(&self, json: &Json) -> Option<&'static Piece> {
        let piece = self.add(widgets::find(json.get("kind")?.as_str()?)?);
        let order = piece.state().order;
        piece.read(json);
        piece.change(|state| (state.order, state.group) = (order, None));
        Some(piece)
    }

    /// Gives what changed in the style to the widgets that had it as it was.
    pub fn restyle(&self, before: &crate::look::Style) {
        use vision_config::Settings;
        let after = STYLE.get();
        for opt in crate::look::Style::options() {
            let (was, is) = (before.value(opt.key), after.value(opt.key));
            let Some(is) = is.filter(|is| was.as_ref() != Some(is)) else {
                continue;
            };
            for piece in self.pieces().iter() {
                if piece.value(opt.key) == was {
                    piece.set(opt.key, is.clone());
                }
            }
        }
    }
}

impl Document for Layer {
    fn id(&self) -> &'static str {
        "huds"
    }

    fn to_json(&self) -> Map<String, Json> {
        let mut all: Vec<Json> = self.pieces().iter().map(|p| p.save()).collect();
        all.extend(
            self.unknown
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .cloned(),
        );
        let mut out = Map::new();
        out.insert("huds".into(), json!(all));
        let natives = self
            .natives()
            .iter()
            .filter(|p| !p.is_plain() || p.state().locked);
        let natives: Vec<Json> = natives.map(|p| p.save()).collect();
        if !natives.is_empty() {
            out.insert("game".into(), json!(natives));
        }
        out
    }

    fn load(&self, file: &Map<String, Json>) -> Vec<&'static str> {
        let had = self.pieces();
        let (mut pieces, mut unknown, mut bad): (Vec<&Piece>, _, _) =
            (Vec::new(), Vec::new(), Vec::new());
        let entries = match file.get("huds") {
            None => &Vec::new(),
            Some(Json::Array(entries)) => entries,
            Some(_) => {
                bad.push("HUDs");
                &Vec::new()
            }
        };
        for json in entries {
            let kind = json.get("kind").and_then(Json::as_str);
            let Some(kind) = kind.and_then(widgets::find) else {
                unknown.push(json.clone());
                continue;
            };
            let id = json.get("id").and_then(Json::as_u64);
            let id = id
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| *id < NATIVE && !pieces.iter().any(|p| p.id == *id))
                .unwrap_or_else(|| self.next.fetch_add(1, Ordering::Relaxed));
            self.next.fetch_max(id + 1, Ordering::Relaxed);
            // The same widget keeps what it remembers and the settings page it is open on.
            let old = had.iter().find(|p| p.id == id && p.kind == kind).copied();
            let piece = old.unwrap_or_else(|| Piece::new(id, kind));
            if !piece.read(json) {
                bad.push(kind.name);
            }
            pieces.push(piece);
        }
        let saved = file.get("game").and_then(Json::as_array);
        for piece in self.natives() {
            let is = |json: &&Json| json.get("kind").and_then(Json::as_str) == Some(piece.kind.id);
            match saved.and_then(|all| all.iter().find(is)) {
                Some(json) if !piece.read(json) => bad.push(piece.kind.name),
                Some(_) => {}
                None => piece.go_home(),
            }
        }
        *self.unknown.write().unwrap_or_else(|e| e.into_inner()) = unknown;
        self.put(pieces);
        bad
    }

    fn take_unsaved(&self) -> bool {
        self.unsaved.swap(false, Ordering::AcqRel)
    }

    fn mark_unsaved(&self) {
        self.unsaved.store(true, Ordering::Release);
    }
}
