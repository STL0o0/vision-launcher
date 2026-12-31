//! The wardrobe: the capes and skins the player has as files, what laby.net has, the skin editor
//! and what is worn. What is worn here is seen in this game; the skin and cape of the Minecraft
//! account, which everybody sees, are changed by the game when it is asked to ([`Ask`]).
#![forbid(unsafe_code)]
pub mod cape;
pub mod laby;
pub mod skin;

use cape::Cape;
use laby::{Found, Search};
use serde_json::{Value, json};
use skin::Drawing;
use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    time::{Duration, Instant, SystemTime},
};
use vision_config::{Category, Opt, settings};
use vision_hud::photo::{Photo, Ready};
use vision_net::shelf::Shelf;

settings! {
    pub struct Settings in WARDROBE = ("wardrobe", "Wardrobe",
        "Your own capes, moving ones too, and skins. Open its page in the menu's side bar.",
        Category::Render, "enabled", icon = "paintbrush") {
        enabled: bool = true => Opt::switch("Wear what I picked").at("General", "Wardrobe")
            .about("Off, everything looks as your Minecraft account has it."),
        elytra: bool = true => Opt::switch("Cape on the elytra").at("General", "Capes").needs("enabled")
            .about("When the cape's picture has wings too."),
        speed: f32 = 1.0 => Opt::slider("Speed of moving capes", 0.1, 4.0).step(0.1).unit("x").at("General", "Capes").needs("enabled"),
        still: bool = false => Opt::switch("Hold moving capes still").at("General", "Capes").needs("enabled"),
        laby: bool = false => Opt::switch("Search laby.net").at("General", "Internet")
            .about("Lets the wardrobe ask laby.net for capes and skins while its page is open."),
        hidden: Vec<String> = vec![] => Opt::texts("Hidden capes and skins").at("General", "Internet").needs("laby")
            .about("The ones you hid with a right click. Remove one to see it again."),
    }
}

/// RGBA pixels as a PNG file.
pub fn png_of(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut to| to.write_image_data(rgba))
        .expect("the pixels fit the size, and memory can be written to");
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum What {
    Cape,
    Skin,
}

impl What {
    fn folder(self) -> &'static str {
        match self {
            What::Cape => "capes",
            What::Skin => "skins",
        }
    }
    fn takes(self, file: &Path) -> bool {
        let kind = file.extension().and_then(|e| e.to_str());
        let kind = kind.unwrap_or_default().to_ascii_lowercase();
        match self {
            What::Cape => ["png", "gif", "jpg", "jpeg", "webp"].contains(&kind.as_str()),
            What::Skin => kind == "png",
        }
    }
}

/// A file of the player's.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub file: String,
    pub name: String,
    changed: Option<SystemTime>,
}

/// A piece as a card shows it: the pictures in turn, each for so many milliseconds.
#[derive(Clone, Debug)]
pub struct Look {
    pub photos: Vec<(Photo, u32)>,
}

impl Look {
    pub fn at(&self, seconds: f64) -> &Photo {
        let all: u64 = self.photos.iter().map(|p| u64::from(p.1)).sum();
        let mut left = (seconds.max(0.0) * 1000.0) as u64 % all.max(1);
        for (photo, ms) in &self.photos {
            match left.checked_sub(u64::from(*ms)) {
                Some(rest) => left = rest,
                None => return photo,
            }
        }
        &self.photos[0].0
    }

    fn of_cape(cape: &Cape) -> Option<Self> {
        // A card needs few of a long one's.
        let every = cape.frames.len().div_ceil(48);
        let mut photos = Vec::new();
        for i in (0..cape.frames.len()).step_by(every.max(1)) {
            let (w, h, rgba) = cape.back(i);
            let ms = cape.frames[i..].iter().take(every).map(|f| f.ms).sum();
            photos.push((Photo::new(w, h, rgba, crisp(160))?, ms));
        }
        (!photos.is_empty()).then_some(Self { photos })
    }

    fn of_skin(px: &[u8], slim: bool) -> Option<Self> {
        let (w, h, rgba) = front(px, slim);
        let photo = Photo::new(w, h, rgba, crisp(64))?;
        Some(Self {
            photos: vec![(photo, 1000)],
        })
    }
}

fn crisp(most: u32) -> Ready {
    Ready {
        most,
        round: 0.0,
        smooth: false,
    }
}

/// A skin's wearer from the front, 16 by 32 pixels, both layers.
pub fn front(px: &[u8], slim: bool) -> (u32, u32, Vec<u8>) {
    use skin::{LIMBS, Limb, Side};
    let arm = if slim { 3 } else { 4 };
    let mut out = vec![0u8; 16 * 32 * 4];
    for outer in [false, true] {
        for limb in LIMBS {
            let (left, top) = match limb {
                Limb::Head => (4, 0),
                Limb::Body => (4, 8),
                Limb::RightArm => (4 - arm, 8),
                Limb::LeftArm => (12, 8),
                Limb::RightLeg => (4, 20),
                Limb::LeftLeg => (8, 20),
            };
            let faces = limb.faces(outer, slim);
            let Some(f) = faces.iter().find(|f| f.side == Side::Front) else {
                continue;
            };
            for (x, y) in (0..f.h).flat_map(|y| (0..f.w).map(move |x| (x, y))) {
                let from = (((f.y + y) * skin::SIDE + f.x + x) * 4) as usize;
                let to = (((top + y) * 16 + left + x) * 4) as usize;
                if px[from + 3] > 0 {
                    out[to..to + 4].copy_from_slice(&px[from..from + 4]);
                    out[to + 3] = 255;
                }
            }
        }
    }
    (16, 32, out)
}

/// What the game is asked to do with the Minecraft account.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// Which capes it has.
    Capes,
    /// Gives it a skin, for everybody to see.
    Skin { png: Vec<u8>, slim: bool },
    /// Shows one of its capes, or none.
    Cape(Option<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccountCape {
    pub id: String,
    pub name: String,
    pub url: String,
    pub active: bool,
}

/// What is known of the Minecraft account.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Account {
    /// Whether anybody is signed in.
    pub there: bool,
    pub busy: bool,
    /// None before it was asked.
    pub capes: Option<Vec<AccountCape>>,
}

/// What the page tells the player.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub good: bool,
    pub title: String,
    pub text: String,
}

/// A skin the game draws the player in, and its name, another one for other pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct WornSkin {
    pub name: String,
    pub px: Arc<Vec<u8>>,
    pub slim: bool,
}

/// What a file at another place or an address turned out to be.
struct Coming {
    what: What,
    name: String,
    wear: bool,
    slim: Option<bool>,
    take: Receiver<Result<Vec<u8>, String>>,
}

pub struct Wardrobe {
    root: PathBuf,
    pub capes: Vec<Piece>,
    pub skins: Vec<Piece>,
    /// The files worn, by name.
    cape: Option<String>,
    skin: Option<String>,
    slim: HashMap<String, bool>,
    looked: Option<Instant>,
    worn_cape: Option<(String, Arc<Cape>, Instant)>,
    worn_skin: Option<WornSkin>,
    loading: Option<(String, Receiver<Option<Cape>>)>,
    looks: Shelf<Look>,
    pub search: Search,
    /// The skin on the drawing board, and whether the player wears it to see it.
    pub drawing: Option<Drawing>,
    pub trying: bool,
    tried: u64,
    /// The skin of the account, to start from: the game says it.
    pub own: Option<(Arc<Vec<u8>>, bool)>,
    pub account: Account,
    asks: Vec<Ask>,
    coming: Vec<Coming>,
    notes: Vec<Note>,
}

thread_local! {
    static WARDROBE_HERE: RefCell<Option<Wardrobe>> = const { RefCell::new(None) };
}

/// Opens the wardrobe in Vision's folder.
pub fn start(root: &Path) {
    WARDROBE_HERE.with_borrow_mut(|w| *w = Some(Wardrobe::open(root.join("wardrobe"))));
}

pub fn with<T>(what: impl FnOnce(&mut Wardrobe) -> T) -> Option<T> {
    WARDROBE_HERE.with_borrow_mut(|w| w.as_mut().map(what))
}

/// A file's name without anything that has a meaning in one.
fn file_name(name: &str) -> String {
    let plain: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    let words: Vec<&str> = plain.split_whitespace().collect();
    let name: String = words.join(" ").chars().take(48).collect();
    let name = name.trim().to_owned();
    if name.is_empty() {
        "Unnamed".into()
    } else {
        name
    }
}

fn kind_of(bytes: &[u8]) -> &'static str {
    match bytes {
        [b'G', b'I', b'F', ..] => "gif",
        [0xFF, 0xD8, ..] => "jpg",
        [b'R', b'I', b'F', b'F', ..] => "webp",
        _ => "png",
    }
}

/// The largest file that is read.
const MOST: u64 = 64 << 20;

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MOST {
        return Err("It is larger than 64 MB.".into());
    }
    fs::read(path).map_err(|e| e.to_string())
}

impl Wardrobe {
    fn open(root: PathBuf) -> Self {
        let kept: Value = fs::read(root.join("worn.json"))
            .ok()
            .and_then(|text| serde_json::from_slice(&text).ok())
            .unwrap_or_default();
        let text = |key: &str| kept[key].as_str().map(str::to_owned);
        let slim = kept["slim"].as_object().map(|all| {
            let of = |(file, slim): (&String, &Value)| Some((file.clone(), slim.as_bool()?));
            all.iter().filter_map(of).collect()
        });
        let mut it = Self {
            root,
            capes: Vec::new(),
            skins: Vec::new(),
            cape: text("cape"),
            skin: text("skin"),
            slim: slim.unwrap_or_default(),
            looked: None,
            worn_cape: None,
            worn_skin: None,
            loading: None,
            looks: Shelf::new(400),
            search: Search::default(),
            drawing: None,
            trying: true,
            tried: 0,
            own: None,
            account: Account::default(),
            asks: Vec::new(),
            coming: Vec::new(),
            notes: Vec::new(),
        };
        if it.cape.is_some() || it.skin.is_some() {
            it.look_in();
        }
        it
    }

    fn keep(&self) {
        let kept = json!({ "cape": self.cape, "skin": self.skin, "slim": self.slim });
        let written = fs::create_dir_all(&self.root).and_then(|()| {
            let (new, file) = (self.root.join("worn.json.new"), self.root.join("worn.json"));
            fs::write(&new, format!("{kept:#}"))?;
            fs::rename(new, file)
        });
        if let Err(e) = written {
            log::warn!("the wardrobe could not be saved: {e}");
        }
    }

    pub fn folder(&self, what: What) -> PathBuf {
        self.root.join(what.folder())
    }

    pub fn pieces(&self, what: What) -> &[Piece] {
        match what {
            What::Cape => &self.capes,
            What::Skin => &self.skins,
        }
    }

    /// Sees what is in the folders now.
    fn look_in(&mut self) {
        self.looked = Some(Instant::now());
        for what in [What::Cape, What::Skin] {
            let mut all: Vec<Piece> = fs::read_dir(self.folder(what))
                .into_iter()
                .flatten()
                .flatten()
                .filter(|f| what.takes(&f.path()))
                .filter_map(|f| {
                    let path = f.path();
                    Some(Piece {
                        file: f.file_name().into_string().ok()?,
                        name: path.file_stem()?.to_str()?.to_owned(),
                        changed: f.metadata().ok()?.modified().ok(),
                    })
                })
                .collect();
            // The newest first.
            all.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.name.cmp(&b.name)));
            for piece in &all {
                let old = self.pieces(what).iter().find(|p| p.file == piece.file);
                if old.is_some_and(|old| old.changed != piece.changed) {
                    self.looks.forget(&key(what, &piece.file));
                    if self.worn(what) == Some(&piece.file) {
                        self.unload(what);
                    }
                }
            }
            match what {
                What::Cape => self.capes = all,
                What::Skin => self.skins = all,
            }
        }
    }

    /// What goes on while the page is open: files put into the folders and what was asked for.
    pub fn tick(&mut self) {
        if self
            .looked
            .is_none_or(|at| at.elapsed() > Duration::from_secs(2))
        {
            self.look_in();
        }
        let mut coming = std::mem::take(&mut self.coming);
        coming.retain(|c| match c.take.try_recv() {
            Ok(Ok(bytes)) => {
                self.arrived(c, &bytes);
                false
            }
            Ok(Err(why)) => {
                self.warn("Could not get it", &why);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        self.coming.append(&mut coming);
    }

    pub fn is_getting(&self) -> bool {
        !self.coming.is_empty()
    }

    fn arrived(&mut self, c: &Coming, bytes: &[u8]) {
        match self.add(c.what, &c.name, bytes, c.slim) {
            Ok(file) => {
                if c.wear {
                    self.wear(c.what, Some(&file));
                }
            }
            Err(why) => self.warn("That did not work", &why),
        }
    }

    fn say(&mut self, title: &str, text: &str) {
        self.notes.push(Note {
            good: true,
            title: title.into(),
            text: text.into(),
        });
    }
    fn warn(&mut self, title: &str, text: &str) {
        self.notes.push(Note {
            good: false,
            title: title.into(),
            text: text.into(),
        });
    }
    /// What the player has to hear.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    /// Keeps a picture as a file of the wardrobe's; the file's name.
    pub fn add(
        &mut self,
        what: What,
        name: &str,
        bytes: &[u8],
        slim: Option<bool>,
    ) -> Result<String, String> {
        let bytes = match what {
            What::Cape => {
                Cape::read(bytes)?;
                bytes.to_vec()
            }
            What::Skin => png_of(skin::SIDE, skin::SIDE, &skin::read(bytes)?),
        };
        let folder = self.folder(what);
        let (name, kind) = (file_name(name), kind_of(&bytes));
        let mut file = format!("{name}.{kind}");
        let mut n = 2;
        while let Ok(old) = fs::read(folder.join(&file)) {
            if old == bytes {
                break;
            }
            file = format!("{name} {n}.{kind}");
            n += 1;
        }
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(&file), &bytes))
            .map_err(|e| e.to_string())?;
        if let Some(slim) = slim {
            self.slim.insert(file.clone(), slim);
            self.keep();
        }
        self.looks.forget(&key(what, &file));
        self.look_in();
        Ok(file)
    }

    /// Takes over a file from anywhere on the computer.
    pub fn import(&mut self, what: What, path: &Path) {
        let name = path.file_stem().and_then(|n| n.to_str());
        let name = name.unwrap_or("Unnamed").to_owned();
        let path = path.to_owned();
        self.get(what, name, true, None, move || {
            read_file(&path).map_err(|why| format!("The file could not be read: {why}"))
        });
    }

    /// A path or a picture's address the player copied.
    pub fn paste(&mut self, what: What, text: &str) {
        let text = text.trim().trim_matches('"').to_owned();
        if text.starts_with("https://") || text.starts_with("http://") {
            let end = text.split(['?', '#']).next().unwrap_or_default();
            let last = end.rsplit('/').next().unwrap_or_default();
            let name = last.split('.').next().unwrap_or_default().to_owned();
            self.get(what, name, true, None, move || {
                vision_net::public(&text)
                    .ok_or_else(|| "There is no picture at that address.".to_owned())
            });
        } else if !text.is_empty() && Path::new(&text).is_file() {
            self.import(what, Path::new(&text));
        } else {
            self.warn(
                "Nothing to paste",
                "Copy a picture's address or the path of a file first.",
            );
        }
    }

    fn get(
        &mut self,
        what: What,
        name: String,
        wear: bool,
        slim: Option<bool>,
        how: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
    ) {
        let (give, take) = channel();
        let started = std::thread::Builder::new()
            .name("vision-wardrobe".into())
            .spawn(move || _ = give.send(how()));
        if started.is_ok() {
            self.coming.push(Coming {
                what,
                name,
                wear,
                slim,
                take,
            });
        }
    }

    /// Gets one from laby.net and wears it.
    pub fn take(&mut self, found: &Found) {
        let (address, what, slim) = match found.kind {
            laby::Kind::Skin => (found.file(), What::Skin, Some(found.slim)),
            _ => (found.file(), What::Cape, None),
        };
        // The start of its number, so that two of a name are two.
        let name = format!("{} {}", found.name, &found.hash[..6]);
        self.get(what, name, true, slim, move || {
            vision_net::get(&address)
                .ok_or_else(|| "laby.net did not answer. Try again in a moment.".to_owned())
        });
    }

    /// Whether a piece found was taken before.
    pub fn has(&self, found: &Found) -> bool {
        let what = match found.kind {
            laby::Kind::Skin => What::Skin,
            _ => What::Cape,
        };
        self.pieces(what)
            .iter()
            .any(|p| p.name.ends_with(&found.hash[..6]))
    }

    pub fn worn(&self, what: What) -> Option<&String> {
        match what {
            What::Cape => self.cape.as_ref(),
            What::Skin => self.skin.as_ref(),
        }
    }

    pub fn wear(&mut self, what: What, file: Option<&str>) {
        let to = match what {
            What::Cape => &mut self.cape,
            What::Skin => &mut self.skin,
        };
        *to = file.map(str::to_owned);
        // A drawing stays on its board, but what was picked is what is worn.
        self.trying &= what != What::Skin;
        self.unload(what);
        self.keep();
    }

    fn unload(&mut self, what: What) {
        match what {
            What::Cape => (self.worn_cape, self.loading) = (None, None),
            What::Skin => self.worn_skin = None,
        }
    }

    pub fn delete(&mut self, what: What, file: &str) {
        if self.worn(what).is_some_and(|worn| worn == file) {
            self.wear(what, None);
        }
        if let Err(e) = fs::remove_file(self.folder(what).join(file)) {
            self.warn("Could not delete it", &e.to_string());
        }
        self.slim.remove(file);
        self.keep();
        self.look_in();
    }

    pub fn rename(&mut self, what: What, file: &str, name: &str) -> Result<(), String> {
        let kind = Path::new(file).extension().and_then(|e| e.to_str());
        let new = format!("{}.{}", file_name(name), kind.unwrap_or("png"));
        if new == file {
            return Ok(());
        }
        let folder = self.folder(what);
        if folder.join(&new).exists() && new.to_lowercase() != file.to_lowercase() {
            return Err("Something else has that name.".into());
        }
        fs::rename(folder.join(file), folder.join(&new)).map_err(|e| e.to_string())?;
        if let Some(slim) = self.slim.remove(file) {
            self.slim.insert(new.clone(), slim);
        }
        if self.worn(what).is_some_and(|worn| worn == file) {
            self.wear(what, Some(&new));
        }
        self.keep();
        self.look_in();
        Ok(())
    }

    /// A piece on its card; `Some(None)` when its file is broken.
    pub fn look(&mut self, what: What, file: &str) -> Option<&Option<Look>> {
        let path = self.folder(what).join(file);
        let slim = self.slim.get(file).copied();
        self.looks.get(&key(what, file), || {
            Box::new(move || {
                let bytes = read_file(&path).ok()?;
                match what {
                    What::Cape => Look::of_cape(&Cape::read(&bytes).ok()?),
                    What::Skin => {
                        let px = skin::read(&bytes).ok()?;
                        let slim = slim.unwrap_or_else(|| skin::is_slim(&px));
                        Look::of_skin(&px, slim)
                    }
                }
            })
        })
    }

    /// The same for one of laby.net's.
    pub fn look_at(&mut self, found: &Found) -> Option<&Option<Look>> {
        let (address, kind, slim) = (found.preview(), found.kind, found.slim);
        self.looks.get(&address.clone(), || {
            Box::new(move || {
                let bytes = vision_net::get(&address)?;
                match kind {
                    laby::Kind::Cape => Look::of_cape(&Cape::read(&bytes).ok()?),
                    laby::Kind::Skin => Look::of_skin(&skin::read(&bytes).ok()?, slim),
                    laby::Kind::Cloak => {
                        let photo = Photo::load(&bytes, crisp(256))?;
                        Some(Look {
                            photos: vec![(photo, 1000)],
                        })
                    }
                }
            })
        })
    }

    /// The same for one of the account's.
    pub fn look_at_own(&mut self, cape: &AccountCape) -> Option<&Option<Look>> {
        // Mojang writes them without the s.
        let address = cape.url.replacen("http://", "https://", 1);
        self.looks.get(&address.clone(), || {
            Box::new(move || Look::of_cape(&Cape::read(&vision_net::get(&address)?).ok()?))
        })
    }

    /// The search shows other things: what was still to come for it isn't needed.
    pub fn turned(&mut self) {
        self.looks.drop_waiting();
        self.looks.retry();
    }

    /// The cape the player wears now and which of its frames, for the game to draw.
    pub fn cape_now(&mut self) -> Option<(Arc<Cape>, usize)> {
        let set = WARDROBE.get();
        let file = self.cape.clone().filter(|_| set.enabled)?;
        if self.worn_cape.as_ref().is_none_or(|(of, ..)| *of != file) {
            if self.loading.as_ref().is_none_or(|(of, _)| *of != file) {
                let (path, (give, take)) = (self.folder(What::Cape).join(&file), channel());
                std::thread::Builder::new()
                    .name("vision-wardrobe".into())
                    .spawn(move || {
                        let read = read_file(&path).ok();
                        _ = give.send(read.and_then(|bytes| Cape::read(&bytes).ok()));
                    })
                    .ok()?;
                self.loading = Some((file.clone(), take));
            }
            let (_, take) = self.loading.as_ref()?;
            match take.try_recv() {
                Ok(Some(cape)) => {
                    self.worn_cape = Some((file, Arc::new(cape), Instant::now()));
                    self.loading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                // Its file is gone or broken.
                Ok(None) | Err(_) => {
                    self.loading = None;
                    self.cape = None;
                    self.warn("Your cape is gone", "Its file can't be read any more.");
                    return None;
                }
            }
        }
        let (_, cape, since) = self.worn_cape.as_ref()?;
        let frame = if set.still || !cape.moves() {
            0
        } else {
            cape.at((since.elapsed().as_secs_f64() * 1000.0 * f64::from(set.speed)) as u64)
        };
        Some((cape.clone(), frame))
    }

    /// The skin the player is drawn in: the one on the drawing board while it is tried on, else
    /// the one worn.
    pub fn skin_now(&mut self) -> Option<WornSkin> {
        if let Some(drawing) = self.drawing.as_ref().filter(|_| self.trying) {
            if self.tried != drawing.version || self.worn_skin.is_none() {
                self.tried = drawing.version;
                let px = clothed(drawing.pixels());
                self.worn_skin = Some(WornSkin {
                    name: name_of(&px, drawing.slim()),
                    px: Arc::new(px),
                    slim: drawing.slim(),
                });
            }
            return self.worn_skin.clone();
        }
        if self.tried != 0 {
            (self.tried, self.worn_skin) = (0, None);
        }
        let file = self.skin.clone().filter(|_| WARDROBE.get().enabled)?;
        if self.worn_skin.is_none() {
            let read = read_file(&self.folder(What::Skin).join(&file)).ok();
            let Some(px) = read.and_then(|bytes| skin::read(&bytes).ok()) else {
                self.skin = None;
                self.warn("Your skin is gone", "Its file can't be read any more.");
                return None;
            };
            let slim = self.is_slim(&file, &px);
            self.worn_skin = Some(WornSkin {
                name: name_of(&px, slim),
                px: Arc::new(px),
                slim,
            });
        }
        self.worn_skin.clone()
    }

    fn is_slim(&self, file: &str, px: &[u8]) -> bool {
        let known = self.slim.get(file).copied();
        known.unwrap_or_else(|| skin::is_slim(px))
    }

    /// A skin's pixels and whether it is slim.
    pub fn open_skin(&self, file: &str) -> Option<(Vec<u8>, bool)> {
        let bytes = read_file(&self.folder(What::Skin).join(file)).ok()?;
        let px = skin::read(&bytes).ok()?;
        let slim = self.is_slim(file, &px);
        Some((px, slim))
    }

    /// Puts a skin on the drawing board.
    pub fn draw(&mut self, name: &str, px: Vec<u8>, slim: bool) {
        self.drawing = Drawing::new(name, px, slim);
        (self.trying, self.tried, self.worn_skin) = (true, 0, None);
    }

    /// Keeps what was drawn and wears it.
    pub fn save_drawing(&mut self) -> bool {
        let Some(drawing) = &self.drawing else {
            return false;
        };
        let (name, png, slim) = (drawing.name.clone(), drawing.png(), drawing.slim());
        // The same drawing saved again takes the place of the old one.
        let file = format!("{}.png", file_name(&name));
        let saved = if self.skin.as_ref() == Some(&file) {
            fs::write(self.folder(What::Skin).join(&file), &png)
                .map(|()| file.clone())
                .map_err(|e| e.to_string())
        } else {
            self.add(What::Skin, &name, &png, None)
        };
        match saved {
            Ok(file) => {
                self.slim.insert(file.clone(), slim);
                self.looks.forget(&key(What::Skin, &file));
                self.wear(What::Skin, Some(&file));
                self.trying = true;
                self.look_in();
                if let Some(drawing) = &mut self.drawing {
                    drawing.saved = true;
                    // As its file is called, so that it is saved there again.
                    drawing.name = file.trim_end_matches(".png").into();
                }
                self.tried = 0;
                self.say(
                    "Skin saved",
                    "You wear it now. Others see it once you upload it.",
                );
                true
            }
            Err(why) => {
                self.warn("Could not save it", &why);
                false
            }
        }
    }

    pub fn ask(&mut self, ask: Ask) {
        if !self.account.busy {
            self.account.busy = true;
            self.asks.push(ask);
        }
    }

    /// Asks which capes the account has, once.
    pub fn ask_capes(&mut self) {
        if self.account.there && self.account.capes.is_none() {
            self.ask(Ask::Capes);
        }
    }

    pub fn take_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.asks)
    }

    /// The account's answer to `ask`: the capes it has now, or why it did not work.
    pub fn answered(&mut self, ask: &Ask, answer: Result<Vec<AccountCape>, String>) {
        self.account.busy = false;
        match (answer, ask) {
            (Ok(capes), _) => {
                self.account.capes = Some(capes);
                match ask {
                    Ask::Capes => {}
                    Ask::Skin { .. } => self.say(
                        "Skin uploaded",
                        "Players on a server see it once you join again.",
                    ),
                    Ask::Cape(_) => self.say(
                        "Cape changed",
                        "Players on a server see it once you join again.",
                    ),
                }
            }
            (Err(why), Ask::Capes) => {
                log::warn!("the account's capes: {why}");
                self.account.capes = Some(Vec::new());
            }
            (Err(why), _) => self.warn("Minecraft did not take it", &why),
        }
    }
}

fn key(what: What, file: &str) -> String {
    format!("{}/{file}", what.folder())
}

/// Minecraft has no holes in the body: they are drawn black there, and white is what an eraser
/// leaves. The rest of the skin's half-clear pixels are the outer layer's.
fn clothed(px: &[u8]) -> Vec<u8> {
    horizon_client_render::skins::process_legacy_skin(skin::SIDE, skin::SIDE, px)
        .unwrap_or_else(|| px.to_vec())
}

/// The name of these pixels in the game.
fn name_of(px: &[u8], slim: bool) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    (px, slim).hash(&mut hasher);
    format!("vision/skin/{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The settings are one for all tests.
    static TURN: Mutex<()> = Mutex::new(());

    fn wait<T>(mut what: impl FnMut() -> Option<T>) -> T {
        for _ in 0..1000 {
            if let Some(it) = what() {
                return it;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("it never came");
    }

    #[test]
    fn a_cape_is_taken_over_worn_and_kept() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let folder = tempfile::tempdir().unwrap();
        let red = [200, 0, 0, 255].repeat(22 * 34);
        let outside = folder.path().join("My: cape.png");
        let outside = if cfg!(windows) {
            folder.path().join("My  cape.png")
        } else {
            outside
        };
        fs::write(&outside, png_of(22, 34, &red)).unwrap();
        let mut w = Wardrobe::open(folder.path().join("wardrobe"));
        assert_eq!(w.cape_now(), None);
        w.import(What::Cape, &outside);
        wait(|| {
            w.tick();
            w.worn(What::Cape).cloned()
        });
        assert_eq!(w.worn(What::Cape).unwrap(), "My cape.png");
        let (cape, _) = wait(|| w.cape_now());
        assert_eq!(cape.frames.len(), 2);
        let look = wait(|| w.look(What::Cape, "My cape.png").cloned()).unwrap();
        assert_eq!(look.photos.len(), 2);
        // The next game wears it too.
        let mut again = Wardrobe::open(folder.path().join("wardrobe"));
        wait(|| again.cape_now());
        again
            .rename(What::Cape, "My cape.png", "Red/../one")
            .unwrap();
        assert_eq!(again.capes[0].name, "Red one");
        wait(|| again.cape_now());
        again.delete(What::Cape, "Red one.png");
        assert!(again.cape_now().is_none() && again.capes.is_empty());
        assert!(outside.exists());
    }

    #[test]
    fn a_broken_file_says_so() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let folder = tempfile::tempdir().unwrap();
        let mut w = Wardrobe::open(folder.path().to_owned());
        assert!(w.add(What::Cape, "a", b"nonsense", None).is_err());
        assert!(
            w.add(What::Skin, "a", &png_of(10, 10, &[0; 400]), None)
                .is_err()
        );
        w.paste(What::Cape, "  ");
        assert!(!w.take_notes()[0].good);
        assert!(w.capes.is_empty() && w.skins.is_empty());
    }

    #[test]
    fn a_drawing_is_tried_on_and_saved_in_its_place() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let folder = tempfile::tempdir().unwrap();
        let mut w = Wardrobe::open(folder.path().to_owned());
        assert_eq!(w.skin_now(), None);
        let plain = Drawing::plain(true);
        w.draw("Me", plain.pixels().to_vec(), true);
        let first = w.skin_now().unwrap();
        assert!(first.slim);
        w.drawing.as_mut().unwrap().work(9, 9, [1, 2, 3, 255], true);
        let second = w.skin_now().unwrap();
        assert_ne!(first.name, second.name);
        w.trying = false;
        assert_eq!(w.skin_now(), None);
        assert!(w.save_drawing());
        assert_eq!(w.skin_now().unwrap().name, second.name);
        w.drawing
            .as_mut()
            .unwrap()
            .work(9, 10, [1, 2, 3, 255], true);
        assert!(w.save_drawing());
        assert_eq!(w.skins.len(), 1);
        w.wear(What::Skin, None);
        assert_eq!(w.skin_now(), None, "another choice puts the drawing aside");
        w.wear(What::Skin, Some("Me.png"));
        w.drawing = None;
        assert_ne!(w.skin_now().unwrap().name, second.name);
        let (px, slim) = w.open_skin("Me.png").unwrap();
        assert!(slim && px[(9 * 64 + 9) * 4] == 1);
    }

    #[test]
    fn the_account_is_asked_one_thing_at_a_time() {
        let folder = tempfile::tempdir().unwrap();
        let mut w = Wardrobe::open(folder.path().to_owned());
        w.ask_capes();
        assert!(w.take_asks().is_empty());
        w.account.there = true;
        w.ask_capes();
        w.ask(Ask::Cape(None));
        assert_eq!(w.take_asks(), [Ask::Capes]);
        w.answered(&Ask::Capes, Ok(Vec::new()));
        w.ask(Ask::Cape(None));
        w.answered(&Ask::Cape(None), Err("no".into()));
        assert!(!w.take_notes()[0].good && !w.account.busy);
    }

    #[test]
    fn a_skin_is_seen_from_the_front() {
        let skin = Drawing::plain(true);
        let (w, h, px) = front(skin.pixels(), true);
        let clear = |x: u32, y: u32| px[((y * w + x) * 4 + 3) as usize] == 0;
        assert_eq!((w, h), (16, 32));
        assert!(clear(0, 0) && clear(0, 10) && !clear(1, 10) && !clear(14, 10) && clear(15, 10));
    }
}
