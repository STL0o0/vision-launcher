//! Coloured text and how numbers are written.
use horizon_client_render::text::Text;
use vision_config::colour::mix;

/// Text in one colour; the widget's own when none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub colour: Option<u32>,
}

pub type Line = Vec<Run>;

pub fn run(text: impl Into<String>) -> Run {
    Run {
        text: text.into(),
        colour: None,
    }
}

pub fn inked(text: impl Into<String>, colour: u32) -> Run {
    Run {
        text: text.into(),
        colour: Some(colour),
    }
}

/// One of the game's texts with the colours it has.
pub fn from_game(text: &Text) -> Line {
    let mut line: Line = Vec::new();
    for (c, style) in text.chars() {
        let colour = style.color.map(|rgb| 0xFF00_0000 | rgb);
        match line.last_mut() {
            Some(run) if run.colour == colour => run.text.push(c),
            _ => line.push(Run {
                text: c.into(),
                colour,
            }),
        }
    }
    line
}

pub fn plain(line: &Line) -> String {
    line.iter().map(|run| run.text.as_str()).collect()
}

/// `value` with `places` decimals, their trailing zeros left out unless `zeros`.
pub fn number(value: f64, places: usize, zeros: bool) -> String {
    let mut text = format!("{value:.places$}");
    if !zeros && text.contains('.') {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    if text
        .trim_start_matches('-')
        .chars()
        .all(|c| "0.".contains(c))
    {
        text = text.trim_start_matches('-').into();
    }
    text
}

/// 1,234,567.
pub fn thousands(value: i64) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::from(if value < 0 { "-" } else { "" });
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `3:07` or `1:02:03`.
pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// 0 to 1 for how good `value` is between `worst` and `best`.
pub fn quality(value: f32, worst: f32, best: f32) -> f32 {
    ((value - worst) / (best - worst)).clamp(0.0, 1.0)
}

/// Red at 0 over yellow to dark green at 1.
pub fn quality_colour(quality: f32) -> u32 {
    const STOPS: [u32; 4] = [0xFFFF_5555, 0xFFFF_D24A, 0xFF55_DD55, 0xFF1B_7F3B];
    let at = quality.clamp(0.0, 1.0) * 3.0;
    let i = (at as usize).min(2);
    mix(STOPS[i], STOPS[i + 1], at - i as f32)
}
