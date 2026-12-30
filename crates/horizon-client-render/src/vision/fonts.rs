//! The font the player picked for every text: Vision's, Minecraft's, one shipped with the game,
//! one of the folder `vision/fonts` or one the computer has. Those of the computer are read
//! where they are and never shipped.
use ab_glyph::{FontArc, FontVec, VariableFont as _};
use horizon_theme::fonts as shipped;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{
        Arc, LazyLock, Mutex, MutexGuard, RwLock,
        atomic::{AtomicU32, Ordering},
    },
};
use ttf_parser::{PlatformId, cmap, name, name_id, os2};

pub const VISION: &str = "vision";
pub const MINECRAFT: &str = "minecraft";

/// The weights of a regular, a medium and a semibold cut.
const CUTS: [u16; 3] = [400, 500, 600];
/// Larger files (some of the Chinese and Japanese ones) are not worth their memory.
const LARGEST: u64 = 40 << 20;

/// Where a family comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// The player's folder.
    Folder,
    Shipped,
    Computer,
}

#[derive(Clone, Debug, PartialEq)]
enum Data {
    Shipped(&'static [u8]),
    File(PathBuf, u32),
}

#[derive(Clone, Debug, PartialEq)]
struct Cut {
    data: Data,
    weight: u16,
    /// How many steps narrower or wider than normal.
    odd: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Family {
    pub name: String,
    pub source: Source,
    cuts: Vec<Cut>,
}

/// One cut ready to be drawn, and what its size is multiplied by so that its capitals are as
/// high as Poppins' and its lines not longer: the menus are laid out for that one.
#[derive(Clone)]
pub(crate) struct Face {
    pub font: FontArc,
    pub fit: f32,
}

#[derive(Default)]
struct State {
    chosen: String,
    faces: Option<[Face; 3]>,
    folder: Option<PathBuf>,
    families: Arc<[Family]>,
    /// The computer's fonts were looked for.
    looked: bool,
}

static STATE: LazyLock<RwLock<State>> = LazyLock::new(RwLock::default);
/// Goes up when texts have to be drawn anew.
static SERIAL: AtomicU32 = AtomicU32::new(0);
/// One reading of the disk at a time.
static READING: Mutex<()> = Mutex::new(());

fn state<T>(with: impl FnOnce(&State) -> T) -> T {
    with(&STATE.read().unwrap_or_else(|e| e.into_inner()))
}

fn change<T>(with: impl FnOnce(&mut State) -> T) -> T {
    with(&mut STATE.write().unwrap_or_else(|e| e.into_inner()))
}

fn reading() -> MutexGuard<'static, ()> {
    READING.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn serial() -> u32 {
    SERIAL.load(Ordering::Relaxed)
}

/// The player's own font files are in `folder`.
pub fn look_in(folder: &Path) {
    change(|s| s.folder = Some(folder.to_owned()));
}

pub fn folder() -> Option<PathBuf> {
    state(|s| s.folder.clone())
}

/// Every family there is, by name; those that take reading come a moment later.
pub fn families() -> Arc<[Family]> {
    state(|s| s.families.clone())
}

/// Whether the computer's fonts were read already.
pub fn is_ready() -> bool {
    state(|s| s.looked)
}

/// Reads the folders again, beside the game.
pub fn refresh() {
    _ = std::thread::Builder::new()
        .name("vision-fonts".into())
        .spawn(|| {
            let _alone = reading();
            read_all();
        });
}

/// The font of every text from now on, [`VISION`], [`MINECRAFT`] or a family's name. Another
/// than the first two is read beside the game and shows up when it is there.
pub fn choose(name: &str) {
    let same = change(|s| {
        let same = s.chosen == name;
        name.clone_into(&mut s.chosen);
        same
    });
    if same {
        return;
    }
    if matches!(name, VISION | MINECRAFT) {
        if change(|s| s.faces.take()).is_some() {
            SERIAL.fetch_add(1, Ordering::Relaxed);
        }
        return;
    }
    let name = name.to_owned();
    _ = std::thread::Builder::new()
        .name("vision-font".into())
        .spawn(move || {
            let _alone = reading();
            if !is_ready() {
                read_all();
            }
            let faces = families()
                .iter()
                .find(|f| f.name == name)
                .and_then(|f| Some([f.face(0)?, f.face(1)?, f.face(2)?]));
            if faces.is_none() {
                log::warn!("Vision: the font {name} can't be read");
            }
            let changed = change(|s| {
                let still = s.chosen == name && (faces.is_some() || s.faces.is_some());
                if still {
                    s.faces = faces;
                }
                still
            });
            if changed {
                SERIAL.fetch_add(1, Ordering::Relaxed);
            }
        });
}

/// The chosen family's regular (0), medium or semibold cut, when it isn't Vision's own.
pub(crate) fn chosen(cut: usize) -> Option<Face> {
    state(|s| s.faces.as_ref()?.get(cut).cloned())
}

/// The family `index` of [`families`] in its regular cut, for the list of them.
pub(crate) fn nth(index: usize) -> Option<Face> {
    let families = families();
    families.get(index)?.face(0)
}

fn read_all() {
    let folder = folder();
    let mut found = Vec::new();
    if let Some(folder) = &folder {
        found.push((Source::Folder, folder.clone()));
    }
    let under = |root: &str, path: &str| Some(PathBuf::from(std::env::var_os(root)?).join(path));
    let places = if cfg!(windows) {
        vec![
            under("SystemRoot", "Fonts"),
            under("LOCALAPPDATA", "Microsoft/Windows/Fonts"),
        ]
    } else {
        vec![
            Some("/usr/share/fonts".into()),
            Some("/usr/local/share/fonts".into()),
            under("HOME", ".local/share/fonts"),
            under("HOME", ".fonts"),
        ]
    };
    found.extend(
        places
            .into_iter()
            .flatten()
            .map(|p| (Source::Computer, p)),
    );
    let mut all = shipped_families();
    for (source, place) in found {
        let mut files = Vec::new();
        list(&place, 4, &mut files);
        files.sort();
        let mut here: BTreeMap<String, Vec<Cut>> = BTreeMap::new();
        for file in files {
            for (name, cut) in read_names(&file) {
                here.entry(name).or_default().push(cut);
            }
        }
        all.extend(here.into_iter().map(|(name, cuts)| Family { name, source, cuts }));
    }
    all.sort_by_key(|f| (f.name.to_lowercase(), f.source));
    // The player's own come before the shipped ones, and those before the computer's.
    all.dedup_by(|later, first| later.name == first.name);
    all.retain(|f| !f.name.eq_ignore_ascii_case(MINECRAFT) && !f.name.eq_ignore_ascii_case(VISION));
    let changed = change(|s| {
        s.looked = true;
        let changed = *s.families != *all;
        if changed {
            s.families = all.into();
        }
        changed
    });
    if changed {
        SERIAL.fetch_add(1, Ordering::Relaxed);
    }
}

fn shipped_families() -> Vec<Family> {
    let family = |name: &str, cuts: &[(u16, &'static [u8])]| Family {
        name: name.into(),
        source: Source::Shipped,
        cuts: cuts
            .iter()
            .map(|&(weight, data)| Cut {
                data: Data::Shipped(data),
                weight,
                odd: 0,
            })
            .collect(),
    };
    vec![
        family(
            "Geist",
            &[
                (400, shipped::GEIST_REGULAR),
                (500, shipped::GEIST_MEDIUM),
                (600, shipped::GEIST_SEMIBOLD),
            ],
        ),
        family("Geist Mono", &[(400, shipped::GEIST_MONO)]),
        family(
            "Pixelify Sans",
            &[
                (500, shipped::PIXEL_MEDIUM),
                (600, shipped::PIXEL_SEMIBOLD),
            ],
        ),
        family(
            "Bricolage Grotesque",
            &[
                (400, shipped::BRICOLAGE_REGULAR),
                (500, shipped::BRICOLAGE_MEDIUM),
                (600, shipped::BRICOLAGE_SEMIBOLD),
            ],
        ),
    ]
}

fn list(place: &Path, deep: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(place) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if deep > 0 {
                list(&path, deep - 1, out);
            }
            continue;
        }
        let kind = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        let known = ["ttf", "otf", "ttc"].iter().any(|k| kind.eq_ignore_ascii_case(k));
        if known && entry.metadata().is_ok_and(|m| m.len() <= LARGEST) {
            out.push(path);
        }
    }
}

/// The families in a file, from the few tables that tell: upright cuts that have the
/// Latin letters.
fn read_names(path: &Path) -> Vec<(String, Cut)> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let starts = collection(&mut file).unwrap_or_else(|| vec![0]);
    (0..)
        .zip(starts)
        .filter_map(|(index, start)| {
            let (name, weight, odd) = read_one(&mut file, start)?;
            let data = Data::File(path.to_owned(), index);
            Some((name, Cut { data, weight, odd }))
        })
        .collect()
}

fn bytes(file: &mut File, at: u32, len: usize) -> Option<Vec<u8>> {
    let mut out = vec![0; len];
    file.seek(SeekFrom::Start(at.into())).ok()?;
    file.read_exact(&mut out).ok()?;
    Some(out)
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// Where each font of a collection starts.
fn collection(file: &mut File) -> Option<Vec<u32>> {
    let head = bytes(file, 0, 12)?;
    if !head.starts_with(b"ttcf") {
        return None;
    }
    let count = u32_at(&head, 8)?.min(64) as usize;
    let starts = bytes(file, 12, count * 4)?;
    (0..count).map(|i| u32_at(&starts, i * 4)).collect()
}

fn read_one(file: &mut File, start: u32) -> Option<(String, u16, u16)> {
    let head = bytes(file, start, 12)?;
    let count = usize::from(u16::from_be_bytes([head[4], head[5]]));
    let tables = bytes(file, start.checked_add(12)?, count * 16)?;
    let mut table = |tag: &[u8; 4]| {
        let row = tables.chunks_exact(16).find(|row| row.starts_with(tag))?;
        let len = u32_at(row, 12)? as usize;
        (len < 8 << 20).then(|| bytes(file, u32_at(row, 8)?, len))?
    };
    let os2 = table(b"OS/2")?;
    let os2 = os2::Table::parse(&os2)?;
    if os2.style() != os2::Style::Normal {
        return None;
    }
    let letters = table(b"cmap")?;
    let letters = cmap::Table::parse(&letters)?;
    let has = |c: char| {
        let mut unicode = letters.subtables.into_iter().filter(|s| s.is_unicode());
        unicode.any(|s| s.glyph_index(c.into()).is_some_and(|id| id.0 != 0))
    };
    if !"AHaz09".chars().all(has) {
        return None;
    }
    let names = table(b"name")?;
    let names = name::Table::parse(&names)?.names;
    let read = |id: u16| {
        let all = names.into_iter().filter(|n| n.name_id == id && n.is_unicode());
        let english = |n: &name::Name| n.platform_id == PlatformId::Windows && n.language_id == 0x409;
        let best = all.clone().find(english).or_else(|| all.clone().next())?;
        best.to_string().filter(|n| !n.trim().is_empty())
    };
    let name = read(name_id::TYPOGRAPHIC_FAMILY).or_else(|| read(name_id::FAMILY))?;
    let odd = os2.width().to_number().abs_diff(ttf_parser::Width::Normal.to_number());
    Some((name.trim().to_owned(), os2.weight().to_number(), odd))
}

impl Family {
    /// The regular (0), medium or semibold cut, or what comes nearest.
    fn face(&self, cut: usize) -> Option<Face> {
        let want = CUTS[cut];
        let near = |c: &&Cut| (c.odd, c.weight.abs_diff(want));
        let best = self.cuts.iter().min_by_key(near)?;
        let mut font = match &best.data {
            Data::Shipped(data) => FontVec::try_from_vec(data.to_vec()),
            Data::File(path, index) => {
                let data = std::fs::read(path).ok()?;
                FontVec::try_from_vec_and_index(data, *index)
            }
        }
        .ok()?;
        // Of a font with every weight in one file.
        font.set_variation(b"wght", want.into());
        let fit = fit(&font);
        Some(Face {
            font: font.into(),
            fit,
        })
    }
}

/// How high capitals are and how wide letters are on average, in ems.
fn measure(font: &impl ab_glyph::Font) -> Option<(f32, f32)> {
    let em = font.units_per_em()?;
    let capital = font.outline(font.glyph_id('H'))?.bounds;
    let letters = "the quick brown fox jumps over a lazy dog";
    let wide = |c: char| {
        let small = font.glyph_id(c);
        let capital = font.glyph_id(c.to_ascii_uppercase());
        font.h_advance_unscaled(if small.0 == 0 { capital } else { small })
    };
    let wide: f32 = letters.chars().map(wide).sum();
    Some((
        (capital.max.y - capital.min.y).abs() / em,
        wide / letters.len() as f32 / em,
    ))
}

fn fit(font: &impl ab_glyph::Font) -> f32 {
    static OWN: LazyLock<Option<(f32, f32)>> =
        LazyLock::new(|| measure(&ab_glyph::FontRef::try_from_slice(super::FONT).ok()?));
    let (Some((own_high, own_wide)), Some((high, wide))) = (*OWN, measure(font)) else {
        return 1.0;
    };
    if high <= 0.0 || wide <= 0.0 {
        return 1.0;
    }
    (own_high / high).min(own_wide / wide).clamp(0.6, 1.6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_family_is_found_read_and_made_to_fit() {
        let place = std::env::temp_dir().join(format!("vision-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&place).unwrap();
        std::fs::write(place.join("a.ttf"), shipped::PIXEL_MEDIUM).unwrap();
        std::fs::write(place.join("b.TTF"), shipped::PIXEL_BOLD).unwrap();
        std::fs::write(place.join("c.ttf"), b"not a font at all").unwrap();
        std::fs::write(place.join("icons.ttf"), super::super::ICON_FONT).unwrap();
        let mut files = Vec::new();
        list(&place, 1, &mut files);
        files.sort();
        let names: Vec<_> = files.iter().flat_map(|f| read_names(f)).collect();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().all(|(name, _)| name == "Pixelify Sans"));
        let family = Family {
            name: names[0].0.clone(),
            source: Source::Folder,
            cuts: names.into_iter().map(|n| n.1).collect(),
        };
        let face = family.face(2).unwrap();
        assert!((0.6..=1.6).contains(&face.fit), "{}", face.fit);
        std::fs::remove_dir_all(&place).unwrap();
        assert!((fit(&ab_glyph::FontRef::try_from_slice(super::super::FONT).unwrap()) - 1.0).abs() < 0.001);
    }

    #[test]
    fn every_shipped_family_has_its_three_cuts() {
        for family in shipped_families() {
            for cut in 0..3 {
                assert!(family.face(cut).is_some(), "{}", family.name);
            }
        }
    }
}
