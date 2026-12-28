//! A mod's settings as one line of text to send to a friend: a prefix, then the settings as
//! gzipped JSON in base64.
use crate::{Module, Value};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use serde_json::{Map, Value as Json, json};
use std::io::{Read, Write};

const PREFIX: &str = "VISION1:";
const MAX_CODE: usize = 8 << 20;
const MAX_UNPACKED: u64 = 4 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not a Vision code at all.
    NotACode,
    /// A code that was cut short or changed.
    Damaged,
    /// A code for another mod, by its id.
    OtherMod,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refused::NotACode => "The clipboard doesn't hold a Vision code.",
            Refused::Damaged => "The code is damaged: part of it is missing.",
            Refused::OtherMod => "The code is for another mod.",
        })
    }
}

/// What a code changed, by option.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub applied: Vec<String>,
    pub skipped: Vec<String>,
}

fn encode(json: &Json) -> String {
    let mut gz = GzEncoder::new(Vec::new(), Compression::best());
    let packed = gz
        .write_all(json.to_string().as_bytes())
        .and_then(|()| gz.finish());
    PREFIX.to_owned() + &STANDARD.encode(packed.expect("writing to memory can't fail"))
}

fn decode(code: &str) -> Result<Json, Refused> {
    let body = code.trim().strip_prefix(PREFIX).ok_or(Refused::NotACode)?;
    if body.len() > MAX_CODE {
        return Err(Refused::Damaged);
    }
    // A chat app may have broken the line.
    let body: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let packed = STANDARD.decode(body).map_err(|_| Refused::Damaged)?;
    let mut text = Vec::new();
    GzDecoder::new(&packed[..])
        .take(MAX_UNPACKED + 1)
        .read_to_end(&mut text)
        .map_err(|_| Refused::Damaged)?;
    if text.len() as u64 > MAX_UNPACKED {
        return Err(Refused::Damaged);
    }
    serde_json::from_slice(&text).map_err(|_| Refused::Damaged)
}

/// A code with every setting of `module` but the secret ones.
pub fn code(module: &dyn Module) -> String {
    let mut settings = module.to_json();
    settings.retain(|key, _| module.option(key).is_some_and(|o| !o.is_secret()));
    encode(&json!({ "mod": module.id(), "settings": settings }))
}

/// The id of the mod a code is for.
pub fn code_mod(code: &str) -> Result<String, Refused> {
    let json = decode(code)?;
    Ok(json["mod"].as_str().ok_or(Refused::Damaged)?.into())
}

/// Sets what the code holds; options it doesn't name stay as they are.
pub fn apply(module: &dyn Module, code: &str) -> Result<Applied, Refused> {
    let json = decode(code)?;
    if json["mod"].as_str().ok_or(Refused::Damaged)? != module.id() {
        return Err(Refused::OtherMod);
    }
    let none = Map::new();
    let mut out = Applied::default();
    for (key, json) in json["settings"].as_object().unwrap_or(&none) {
        let set = module
            .option(key)
            .filter(|o| !o.is_secret())
            .and_then(|_| module.default_value(key))
            .filter(|like| *like != Value::None)
            .and_then(|like| Value::from_json(json, &like, &module.element(key)))
            .is_some_and(|v| module.set(key, v));
        let list = if set {
            &mut out.applied
        } else {
            &mut out.skipped
        };
        list.push(key.clone());
    }
    Ok(out)
}
