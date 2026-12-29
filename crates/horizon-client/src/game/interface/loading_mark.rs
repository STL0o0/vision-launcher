// game-module-cfg: feature = "horizon-extras"
//! Vision's mark on the branded loading overlay, where vanilla draws Mojang's logo: the eye with
//! the sun over the line and its reflection under it, in white.

use horizon_client::level_loading::{LogoFill, logo_layout};
use mod_api::LoadingOverlayStyle;

/// The overlay's background: the opening animation's black.
const BACKGROUND: u32 = 0xFF00_0000;
/// The mark's drawing (`tools/vision-icons/icons/logo.svg`), from its middle: half the width and
/// height of the eye and of the hole in it, and the sun's radius.
const EYE: (f32, f32) = (36.0, 18.0);
const HOLE: (f32, f32) = (27.0, 12.25);
const SUN: f32 = 13.5;
/// The gap on the horizon, up and down from the middle.
const GAP: (f32, f32) = (1.4, 2.4);
/// How strongly the sun's reflection shows.
const REFLECTION: f32 = 0.55;

/// Half the width of a lens at `y` from its middle.
fn lens((w, h): (f32, f32), y: f32) -> f32 {
    w * (1.0 - y.abs() / h).max(0.0).sqrt()
}

/// Put black behind the overlay (the Monochrome Logo option changes nothing on it), and return
/// the mark for a GUI `w` x `h` at `scale` window pixels to a GUI pixel: a row of fills for each
/// window pixel, the ends of a row as strong as the part of a pixel they cover.
pub(in crate::game) fn brand(
    style: &mut LoadingOverlayStyle,
    _dark: bool,
    [w, h, scale]: [f32; 3],
) -> Vec<LogoFill> {
    let old = vision_client::mods::old::on().filter(|set| set.legacy_loading_screen);
    let mut mark = 0x00FF_FFFF;
    style.background = BACKGROUND;
    if let Some(old) = old {
        (style.background, mark) = (0xFFFF_FFFF, 0);
        let bar = if old.legacy_loading_screen_progress_bar {
            0xFF00_0000
        } else {
            0
        };
        (style.bar_background, style.bar_fill, style.bar_border) = (None, bar, bar);
    }
    let (_, _, _, logo_height) = logo_layout(w, h);
    // Window pixels to a unit of the drawing.
    let unit = (logo_height as f32 * scale / (2.0 * EYE.1)).max(0.25);
    let (cx, cy) = ((w * scale / 2.0).round(), (h * scale / 2.0).round());
    let rows = (EYE.1 * unit).ceil() as i32;
    let mut fills = Vec::new();
    let mut fill = |from: f32, to: f32, y: f32, shows: f32| {
        let (from, to) = (cx + from * unit, cx + to * unit);
        let mut piece = |x0: f32, x1: f32, shows: f32| {
            let color = ((shows * 255.0).round() as u32) << 24 | mark;
            if x1 > x0 && color >> 24 > 0 {
                fills.push(([x0 / scale, y / scale, (x1 - x0) / scale, 1.0 / scale], color));
            }
        };
        let (first, last) = (from.ceil(), to.floor());
        if first > last {
            piece(from.floor(), from.floor() + 1.0, shows * (to - from));
            return;
        }
        piece(first - 1.0, first, shows * (first - from));
        piece(first, last, shows);
        piece(last, last + 1.0, shows * (to - last));
    };
    for row in -rows..rows {
        let y = (row as f32 + 0.5) / unit;
        let at = cy + row as f32;
        let (eye, hole) = (lens(EYE, y), lens(HOLE, y));
        if eye <= 0.0 {
            continue;
        }
        if hole <= 0.0 {
            fill(-eye, eye, at, 1.0);
            continue;
        }
        fill(-eye, -hole, at, 1.0);
        fill(hole, eye, at, 1.0);
        let sun = (SUN * SUN - y * y).max(0.0).sqrt().min(hole);
        let shows = match y {
            y if y < -GAP.0 => 1.0,
            y if y > GAP.1 => REFLECTION,
            _ => continue,
        };
        fill(-sun, sun, at, shows);
    }
    fills
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_is_centred_plain_and_as_high_as_the_logo() {
        let mut style = horizon_client::level_loading::stock_style();
        let fills = brand(&mut style, false, [480.0, 270.0, 4.0]);
        let (_, _, _, height) = logo_layout(480.0, 270.0);
        let edge = |i: usize, start: f32, pick: fn(f32, f32) -> f32, far: f32| {
            fills
                .iter()
                .fold(start, |at, (r, _)| pick(at, r[i] + far * r[i + 2]))
        };
        let (left, right) = (edge(0, f32::MAX, f32::min, 0.0), edge(0, 0.0, f32::max, 1.0));
        let (top, bottom) = (edge(1, f32::MAX, f32::min, 0.0), edge(1, 0.0, f32::max, 1.0));
        assert!(((left + right) / 2.0 - 240.0).abs() < 0.5);
        assert!(((top + bottom) / 2.0 - 135.0).abs() < 0.5);
        assert!((bottom - top - height as f32).abs() < 1.0);
        assert!(fills.iter().all(|(_, color)| color & 0x00FF_FFFF == 0x00FF_FFFF));
    }
}
