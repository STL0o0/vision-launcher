//! Crosshairs as codes: the mod's own, its older ones and Lunar's.
use super::{CROSSHAIR, Grid, Mix, Profile, Which, pixels::Pixels, shapes::Shapes};
use base64::{Engine, prelude::BASE64_STANDARD};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Map, Value as Json};
use std::io::{Read, Write};
use vision_config::{Colour, Kind, Settings, Value, option::Choices};

const CODE: &str = "PolyCrosshair2-";
const OLDER: &str = "PolyCrosshair-";
const LUNAR: &str = "LCCH-";
/// No code that says anything sensible unpacks to more.
const LARGEST: u64 = 4 << 20;

fn choices(kind: &Kind) -> Option<Choices> {
    match kind {
        Kind::Dropdown(c) | Kind::Radio(c) => Some(c),
        _ => None,
    }
}

/// The options a code has: all but whether it is on.
fn shared() -> impl Iterator<Item = &'static vision_config::Opt> {
    Profile::options().iter().filter(|o| o.key != "enabled")
}

pub fn export(profile: &Profile) -> String {
    let mut map = Map::new();
    for option in shared() {
        let Some(value) = profile.value(option.key) else {
            continue;
        };
        // The original keeps a choice by its place.
        let place = choices(&option.kind)
            .and_then(|all| all.iter().position(|c| Some(c.0) == value.as_text()));
        let json = match place {
            Some(at) => Some(at.into()),
            None => value.to_json(),
        };
        if let Some(json) = json {
            map.insert(option.key.into(), json);
        }
    }
    let mut packed = GzEncoder::new(Vec::new(), Compression::default());
    // Into memory: neither can fail.
    let _ = packed.write_all(Json::Object(map).to_string().as_bytes());
    CODE.to_owned() + &BASE64_STANDARD.encode(packed.finish().unwrap_or_default())
}

/// `profile` with what the code has, when it can be read.
pub fn read(code: &str, profile: &Profile) -> Option<Profile> {
    let code = code.trim();
    let mut out = profile.clone();
    if code.starts_with(LUNAR) {
        let drawn = Pixels::from_lunar(code)?;
        out.grid = Grid::fitting(drawn.size);
        let cells = out.grid.cells();
        out.write(&drawn.resized(cells, false), &Shapes::new(cells));
        return Some(out);
    }
    let packed = code
        .strip_prefix(CODE)
        .or_else(|| code.strip_prefix(OLDER))?;
    let packed: String = packed.split_whitespace().collect();
    let mut text = String::new();
    GzDecoder::new(&BASE64_STANDARD.decode(packed).ok()?[..])
        .take(LARGEST)
        .read_to_string(&mut text)
        .ok()?;
    let Json::Object(map) = serde_json::from_str(&text).ok()? else {
        return None;
    };
    Pixels::from_base64(map.get("image")?.as_str()?)?;
    // Codes from before there were blend modes mean this one.
    out.blend_mode = Mix::Invert;
    for option in shared() {
        let (Some(json), Some(now)) = (map.get(option.key), out.value(option.key)) else {
            continue;
        };
        let value = match (json, &now) {
            // Older codes: the colour, whether it is chroma, and how fast.
            (Json::Array(old), Value::Colour(_)) if old.len() == 3 => {
                old_colour(old).map(Value::Colour)
            }
            _ => Value::from_json(json, &now, &Value::None),
        };
        if let Some(value) = value.and_then(|v| option.accept(v)) {
            out.assign(option.key, &value);
        }
    }
    Some(out)
}

fn old_colour(parts: &[Json]) -> Option<Colour> {
    let colour = Colour::new(parts[0].as_i64()? as u32);
    Some(match parts[1].as_bool()? {
        true => colour.with_chroma(parts[2].as_f64()? as f32),
        false => colour,
    })
}

/// Puts the code's crosshair in `which`'s place. False when it is no code.
pub fn import(code: &str, which: Which) -> bool {
    let read = read(code, CROSSHAIR.get().profile(which));
    let known = read.is_some();
    if let Some(profile) = read {
        CROSSHAIR.change(|all| *all.profile_mut(which) = profile);
    }
    known
}
