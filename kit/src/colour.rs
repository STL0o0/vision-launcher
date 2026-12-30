//! A colour option: a fixed colour, one that runs through the hues ("chroma"), or a gradient.
use serde_json::{Map, Value as Json, json};
use crate::clock::Instant;
use std::sync::OnceLock;

/// Seconds a chroma colour at speed 1 takes round the colour wheel.
pub const CHROMA_CYCLE: f64 = 10.0;

#[derive(Clone, Copy, Debug)]
pub struct Colour {
    /// The picked colour, before chroma.
    pub argb: u32,
    pub chroma: bool,
    pub speed: f32,
    pub gradient: bool,
    /// The colour a gradient ends in.
    pub end: u32,
}

impl PartialEq for Colour {
    fn eq(&self, o: &Self) -> bool {
        self.argb == o.argb
            && self.chroma == o.chroma
            && self.speed == o.speed
            && self.gradient == o.gradient
            && (!self.gradient || self.end == o.end)
    }
}

impl Default for Colour {
    fn default() -> Self {
        Self::new(0xFFFF_FFFF)
    }
}

impl Colour {
    pub const WHITE: Colour = Colour::new(0xFFFF_FFFF);
    pub const BLACK: Colour = Colour::new(0xFF00_0000);

    pub const fn new(argb: u32) -> Self {
        Self {
            argb,
            chroma: false,
            speed: 1.0,
            gradient: false,
            end: argb,
        }
    }

    pub const fn with_gradient(mut self, end: u32) -> Self {
        self.gradient = true;
        self.end = end;
        self
    }

    pub const fn with_chroma(mut self, speed: f32) -> Self {
        self.chroma = true;
        self.speed = speed;
        self
    }

    /// The colour to draw now.
    pub fn now(&self) -> u32 {
        self.at(seconds())
    }

    /// The colour `seconds` into the session.
    pub fn at(&self, seconds: f64) -> u32 {
        if self.chroma {
            turn_hue(self.argb, turn(self.speed, seconds))
        } else {
            self.argb
        }
    }

    /// The colour `t` (0 to 1) along the gradient, or the colour itself without one.
    pub fn along(&self, t: f32) -> u32 {
        let from = self.now();
        if self.gradient {
            mix(from, self.end, t)
        } else {
            from
        }
    }

    pub fn alpha(&self) -> u8 {
        (self.argb >> 24) as u8
    }

    pub fn to_json(self) -> Json {
        // Chroma may be off, but the player gets their speed back when they turn it on again.
        let keeps_speed = self.chroma || self.speed != 1.0;
        if !keeps_speed && !self.gradient {
            return rgba(self.argb);
        }
        let mut out = Map::new();
        out.insert("rgba".into(), rgba(self.argb));
        if self.chroma {
            out.insert("chroma".into(), true.into());
        }
        if keeps_speed {
            out.insert("chromaSpeed".into(), json!(self.speed));
        }
        if self.gradient {
            out.insert("gradient".into(), rgba(self.end));
        }
        Json::Object(out)
    }

    pub fn from_json(v: &Json) -> Option<Self> {
        match v {
            Json::Object(map) => {
                let mut out = Self::from_json(map.get("rgba")?)?;
                out.chroma = map.get("chroma").and_then(Json::as_bool) == Some(true);
                if let Some(speed) = map.get("chromaSpeed").and_then(Json::as_f64) {
                    out.speed = speed as f32;
                }
                if let Some(end) = map.get("gradient") {
                    out.gradient = true;
                    out.end = Self::from_json(end)?.argb;
                }
                Some(out)
            }
            Json::Array(parts) if parts.len() == 4 => {
                let mut c = [0u32; 4];
                for (slot, part) in c.iter_mut().zip(parts) {
                    *slot = part.as_f64()?.clamp(0.0, 255.0) as u32;
                }
                Some(Self::new(c[3] << 24 | c[0] << 16 | c[1] << 8 | c[2]))
            }
            Json::Number(n) => Some(Self::new(n.as_i64()? as u32)),
            Json::String(s) => parse_hex(s).map(Self::new),
            _ => None,
        }
    }
}

/// `#RGB`, `#RRGGBB` or `#AARRGGBB`, with or without the `#`.
pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    match s.len() {
        3 => {
            let (r, g, b) = (v >> 8 & 0xF, v >> 4 & 0xF, v & 0xF);
            Some(0xFF00_0000 | ((r << 16 | g << 8 | b) * 0x11))
        }
        6 => Some(0xFF00_0000 | v),
        8 => Some(v),
        _ => None,
    }
}

fn rgba(argb: u32) -> Json {
    json!([argb >> 16 & 255, argb >> 8 & 255, argb & 255, argb >> 24])
}

/// Seconds since the first colour was asked for.
fn seconds() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// How far chroma at `speed` has turned every hue, 0 to 1 of the colour wheel.
pub fn turn(speed: f32, seconds: f64) -> f32 {
    (seconds * f64::from(speed.max(0.0)) / CHROMA_CYCLE % 1.0) as f32
}

/// `from` to `to`, each channel on its own.
pub fn mix(from: u32, to: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    [24, 16, 8, 0].into_iter().fold(0, |out, shift| {
        let (a, b) = ((from >> shift & 255) as f32, (to >> shift & 255) as f32);
        out | ((a + (b - a) * t).round() as u32) << shift
    })
}

/// Hue (0 to 1), saturation, value and alpha.
pub fn to_hsva(argb: u32) -> [f32; 4] {
    let [r, g, b] = [16, 8, 0].map(|s| (argb >> s & 255) as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let delta = max - min;
    let hue = if delta == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / delta).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / delta + 2.0) / 6.0
    } else {
        ((r - g) / delta + 4.0) / 6.0
    };
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    [hue, saturation, max, (argb >> 24) as f32 / 255.0]
}

pub fn from_hsva([h, s, v, a]: [f32; 4]) -> u32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let byte = |n: f32| (n.clamp(0.0, 1.0) * 255.0).round() as u32;
    let m = v - c;
    byte(a) << 24 | byte(r + m) << 16 | byte(g + m) << 8 | byte(b + m)
}

fn turn_hue(argb: u32, turn: f32) -> u32 {
    let [h, s, v, _] = to_hsva(argb);
    from_hsva([h + turn, s, v, 0.0]) | argb & 0xFF00_0000
}
