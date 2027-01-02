//! The game's theme and font, which the launcher wears too. Both are kept in the game's own
//! settings file, so what is picked in one is picked in the other
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::{java_store::write_json, launch::vision_dir};

/// The launcher's version of one of the game's themes. Colours are `0xAARRGGBB`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Its name in the game's settings file
    pub id: &'static str,
    pub label: &'static str,
    pub light: bool,
    /// Like Minecraft: square corners, and letters and icons of pixels
    pub pixel: bool,
    pub page: u32,
    pub elevated: u32,
    pub component: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub accent: u32,
}

impl std::fmt::Display for Palette {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}

const fn palette(id: &'static str, label: &'static str, light: bool, colors: [u32; 7]) -> Palette {
    let [page, elevated, component, border, text, muted, accent] = colors;
    Palette { id, label, light, pixel: false, page, elevated, component, border, text, muted, accent }
}

const fn pixels(palette: Palette) -> Palette {
    Palette { pixel: true, ..palette }
}

const DARK: [u32; 7] =
    [0xFF11_171C, 0xFF17_1F26, 0xFF20_2A33, 0x1AFF_FFFF, 0xFFE3_E7FF, 0xFF93_98A8, 0xFF40_5DFF];
const LIGHT: [u32; 7] =
    [0xFFF3_F5F9, 0xFFFF_FFFF, 0xFFE6_EAF1, 0x2411_171C, 0xFF17_1C2B, 0xFF59_6070, 0xFF40_5DFF];

const CUSTOM: &str = "custom";

/// The game's themes in its order
#[rustfmt::skip]
pub const PALETTES: [Palette; 13] = [
    palette("dark", "Vision Dark", false, DARK),
    palette("light", "Vision Light", true, LIGHT),
    pixels(palette("minecraft_dark", "Minecraft Dark", false, DARK)),
    pixels(palette("minecraft_light", "Minecraft Light", true, LIGHT)),
    palette("glass_dark", "Glass Dark", false,
        [0xFF13_151A, 0xFF1B_1E25, 0xFF27_2B34, 0x24FF_FFFF, 0xFFFF_FFFF, 0xB3FF_FFFF, 0xFF0A_84FF]),
    palette("glass_light", "Glass Light", true,
        [0xFFF2_F4F9, 0xFFFF_FFFF, 0xFFE4_E8F0, 0x1F0E_1118, 0xFF0E_1118, 0xA60E_1118, 0xFF00_7AFF]),
    palette("latte", "Catppuccin Latte", true,
        [0xFFEF_F1F5, 0xFFFB_FCFE, 0xFFDC_E0E8, 0x99BC_C0CC, 0xFF4C_4F69, 0xFF6C_6F85, 0xFF88_39EF]),
    palette("frappe", "Catppuccin Frappé", false,
        [0xFF23_2634, 0xFF30_3446, 0xFF41_4559, 0x8051_576D, 0xFFC6_D0F5, 0xFFA5_ADCE, 0xFFCA_9EE6]),
    palette("macchiato", "Catppuccin Macchiato", false,
        [0xFF18_1926, 0xFF24_273A, 0xFF36_3A4F, 0x8049_4D64, 0xFFCA_D3F5, 0xFFA5_ADCB, 0xFFC6_A0F6]),
    palette("mocha", "Catppuccin Mocha", false,
        [0xFF11_111B, 0xFF1E_1E2E, 0xFF31_3244, 0x8045_475A, 0xFFCD_D6F4, 0xFFA6_ADC8, 0xFFCB_A6F7]),
    palette("nord", "Nord", false,
        [0xFF2E_3440, 0xFF3B_4252, 0xFF43_4C5E, 0x804C_566A, 0xFFEC_EFF4, 0xB3D8_DEE9, 0xFF88_C0D0]),
    palette("nord_light", "Nord Light", true,
        [0xFFEC_EFF4, 0xFFFA_FBFC, 0xFFD8_DEE9, 0x334C_566A, 0xFF2E_3440, 0xFF4C_566A, 0xFF5E_81AC]),
    palette(CUSTOM, "My theme", false, DARK),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub palette: Palette,
    /// The player's own accent, when they want one in every theme
    pub accent: Option<u32>,
    /// What every corner's radius is multiplied by
    pub round: f32,
    pub font: Font,
}

/// The fonts to pick from in the launcher, by the name the game saves. It has more
pub const FONTS: [(&str, &str); 4] = [
    ("vision", "Vision"),
    ("minecraft", "Minecraft"),
    ("Geist", "Geist"),
    ("Bricolage Grotesque", "Bricolage"),
];

/// What the launcher is written in
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Font {
    Vision,
    /// Minecraft's own font is the game's alone. The launcher takes one like it
    Minecraft,
    Named(String),
}

impl Default for Look {
    fn default() -> Self {
        Self::of(&Map::new())
    }
}

impl Look {
    /// What the game last saved. Vision's own look when it never ran
    #[must_use]
    pub fn load() -> Self {
        folder().map_or_else(|_| Self::default(), |vision| Self::of(&read(&file(&vision))))
    }

    fn of(saved: &Map<String, Value>) -> Self {
        let id = saved.get("palette").and_then(Value::as_str).unwrap_or_default();
        let mut palette =
            PALETTES.into_iter().find(|palette| palette.id == id).unwrap_or(PALETTES[0]);
        if palette.id == CUSTOM {
            palette = custom(palette, saved);
        }
        let own = saved.get("own_accent").and_then(Value::as_bool).unwrap_or(false);
        let round = saved.get("round").and_then(Value::as_f64).unwrap_or(1.0);
        Self {
            accent: own.then(|| color(saved, "accent")).flatten().map(|c| c | 0xFF00_0000),
            round: if palette.pixel { 0.0 } else { round.clamp(0.0, 1.0) as f32 },
            font: match saved.get("font").and_then(Value::as_str) {
                None | Some("" | "vision") => Font::Vision,
                Some("minecraft") => Font::Minecraft,
                Some(name) => Font::Named(name.to_owned()),
            },
            palette,
        }
    }

    /// Picks a theme for the launcher and the game
    pub fn pick(id: &str) -> std::io::Result<Self> {
        change(|saved| pick_in(saved, id))
    }

    #[must_use]
    pub fn font_id(&self) -> &str {
        match &self.font {
            Font::Vision => "vision",
            Font::Minecraft => "minecraft",
            Font::Named(name) => name,
        }
    }

    /// Picks a font for the launcher and the game
    pub fn write_in(font: &str) -> std::io::Result<Self> {
        change(|saved| _ = saved.insert("font".to_owned(), font.into()))
    }

    /// An accent for every theme, or back to the one each has
    pub fn paint(accent: Option<u32>) -> std::io::Result<Self> {
        change(|saved| {
            saved.insert("own_accent".to_owned(), accent.is_some().into());
            if let Some(c) = accent {
                saved.insert("accent".to_owned(), json!([c >> 16 & 255, c >> 8 & 255, c & 255, 255]));
            }
        })
    }
}

/// A Minecraft theme comes with the game's font. The one before comes back with the others
fn pick_in(saved: &mut Map<String, Value>, id: &str) {
    let Some(palette) = PALETTES.iter().find(|palette| palette.id == id) else {
        return;
    };
    saved.insert("palette".to_owned(), id.into());
    let name = |key: &str, saved: &Map<String, Value>| {
        saved.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
    };
    let (font, before) = (name("font", saved), name("font_before", saved));
    let game = font == "minecraft";
    if palette.pixel && !game {
        let font = if font.is_empty() { "vision".to_owned() } else { font };
        saved.insert("font_before".to_owned(), font.into());
        saved.insert("font".to_owned(), "minecraft".into());
    } else if !palette.pixel && !before.is_empty() {
        saved.insert("font_before".to_owned(), "".into());
        if game {
            saved.insert("font".to_owned(), before.into());
        }
    }
}

/// The font files the player gave the game, which the system doesn't know
#[must_use]
pub fn font_files() -> Vec<Vec<u8>> {
    folder().map(|vision| fonts_in(&vision.join("fonts"))).unwrap_or_default()
}

fn fonts_in(folder: &Path) -> Vec<Vec<u8>> {
    let is_font = |path: &Path| {
        let kind = path.extension().and_then(|kind| kind.to_str()).unwrap_or("");
        ["ttf", "otf", "ttc"].iter().any(|known| kind.eq_ignore_ascii_case(known))
    };
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| is_font(path))
        .filter_map(|path| std::fs::read(path).ok())
        .collect()
}

fn folder() -> std::io::Result<PathBuf> {
    Ok(vision_dir().map_err(std::io::Error::other)?.join("vision"))
}

fn file(vision: &Path) -> PathBuf {
    vision.join("config").join("vision.json")
}

fn read(path: &Path) -> Map<String, Value> {
    std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

/// Everything else in the file stays as the game left it
fn change(edit: impl FnOnce(&mut Map<String, Value>)) -> std::io::Result<Look> {
    let path = file(&folder()?);
    let mut saved = match std::fs::read(&path) {
        // A file that can't be read is not one to write over
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Map::new(),
        Err(err) => return Err(err),
    };
    edit(&mut saved);
    write_json(&path, &saved)?;
    Ok(Look::of(&saved))
}

/// `[r, g, b, a]`, which has more around it when the colour moves
fn color(saved: &Map<String, Value>, key: &str) -> Option<u32> {
    let value = saved.get(key)?;
    let [r, g, b, a] = value.get("rgba").unwrap_or(value).as_array()?.as_slice() else {
        return None;
    };
    let part = |value: &Value| Some(value.as_f64()?.clamp(0.0, 255.0) as u32);
    Some(part(a)? << 24 | part(r)? << 16 | part(g)? << 8 | part(b)?)
}

/// The player's own theme. The launcher has nothing behind its page, so that one is solid
fn custom(base: Palette, saved: &Map<String, Value>) -> Palette {
    let light = saved.get("own_light").and_then(Value::as_bool).unwrap_or(false);
    let base = if light { Palette { light, ..palette(base.id, base.label, light, LIGHT) } } else { base };
    let page = color(saved, "own_page").map_or(base.page, |c| c | 0xFF00_0000);
    let component = color(saved, "own_control").map_or(base.component, |c| over(page, c, 1.0));
    Palette {
        page,
        component,
        elevated: over(page, component, 0.45),
        border: color(saved, "own_border").unwrap_or(base.border),
        text: color(saved, "own_text").unwrap_or(base.text),
        muted: color(saved, "own_muted").unwrap_or(base.muted),
        ..base
    }
}

/// `top` on a solid `under`
fn over(under: u32, top: u32, strength: f32) -> u32 {
    let alpha = (top >> 24) as f32 / 255.0 * strength;
    [16, 8, 0].into_iter().fold(0xFF00_0000, |out, shift| {
        let part = |c: u32| (c >> shift & 255) as f32;
        out | ((part(under) + (part(top) - part(under)) * alpha).round() as u32) << shift
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    #[test]
    fn the_games_look_is_the_launchers() {
        assert_eq!(Look::default().palette.id, "dark");
        let look = Look::of(&saved(json!({
            "palette": "glass_dark", "own_accent": true, "accent": [34, 197, 94, 255],
            "round": 0.5, "font": "Geist",
        })));
        assert_eq!((look.palette.id, look.accent, look.round), ("glass_dark", Some(0xFF22_C55E), 0.5));
        assert_eq!(look.font, Font::Named("Geist".to_owned()));
        // A colour that moves, and one that isn't wanted
        let moving = json!({"own_accent": true, "accent": {"rgba": [1, 2, 3, 255], "chroma": true}});
        assert_eq!(Look::of(&saved(moving)).accent, Some(0xFF01_0203));
        assert_eq!(Look::of(&saved(json!({"accent": [1, 2, 3, 255]}))).accent, None);
        assert_eq!(Look::of(&saved(json!({"palette": "minecraft_dark"}))).round, 0.0);
        let own = json!({"palette": "custom", "own_page": [255, 0, 0, 100], "own_light": true});
        let own = Look::of(&saved(own)).palette;
        assert_eq!((own.page, own.light, own.text), (0xFFFF_0000, true, LIGHT[4]));
    }

    #[test]
    fn a_minecraft_theme_brings_its_font_and_gives_the_old_one_back() {
        let mut game = saved(json!({"font": "Geist", "volume": 0.5}));
        pick_in(&mut game, "minecraft_light");
        assert_eq!(Look::of(&game).font, Font::Minecraft);
        pick_in(&mut game, "minecraft_dark");
        pick_in(&mut game, "nord");
        assert_eq!(Look::of(&game).font, Font::Named("Geist".to_owned()));
        assert_eq!(game["volume"], 0.5);
        let mut new = Map::new();
        pick_in(&mut new, "minecraft_dark");
        pick_in(&mut new, "dark");
        assert_eq!(Look::of(&new), Look::default());
    }

    #[test]
    fn only_font_files_are_taken_for_fonts() {
        let dir = std::env::temp_dir().join(format!("vision-font-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("mine.TTF"), b"a font").unwrap();
        std::fs::write(dir.join("notes.txt"), b"no font").unwrap();
        assert_eq!(fonts_in(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
