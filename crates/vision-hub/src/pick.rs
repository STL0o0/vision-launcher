//! The colour picker.
use crate::{
    canvas::{Align, Rect, SMALL},
    theme::{XS, fade},
    ui::{Ui, id},
    widgets::Field,
};
use std::sync::atomic::{AtomicU64, Ordering};
use vision_config::{
    Colour,
    colour::{from_hsva, parse_hex, to_hsva},
    option::Range,
};

pub const WIDTH: f32 = 292.0;

/// What the picker keeps while it is open: a grey has no hue of its own, so the hue and the
/// saturation are remembered here.
#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    /// Its hex field is this one's alone, so that what was typed for a colour never shows for another.
    of: u64,
    hsva: [f32; 4],
    /// Which end of a gradient is being picked.
    end: bool,
    last: u32,
}

impl Picker {
    pub fn new(colour: Colour) -> Self {
        Self {
            of: fresh(),
            hsva: to_hsva(colour.argb),
            end: false,
            last: colour.argb,
        }
    }
}

fn fresh() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// The colour that was typed. Without an opacity of its own it keeps that of `now`.
fn typed(text: &str, now: u32, alpha: bool) -> Option<u32> {
    let colour = parse_hex(text)?;
    let whole = text.trim().trim_start_matches('#').len() == 8;
    Some(match (alpha, whole) {
        (true, true) => colour,
        (true, false) => colour & 0x00FF_FFFF | now & 0xFF00_0000,
        (false, _) => colour | 0xFF00_0000,
    })
}

/// Shows `colour` over a chequerboard where it is see-through.
pub fn swatch(ui: &mut Ui, rect: Rect, colour: Colour) {
    if colour.alpha() < 255 {
        ui.c.rect(rect, XS, 0xFFB8_BCC8);
        let cell = rect[3] / 4.0;
        ui.clip(rect, |ui| {
            for i in 0..(rect[2] / cell).ceil() as u32 {
                for j in 0..4u32 {
                    if (i + j).is_multiple_of(2) {
                        let at = [
                            rect[0] + i as f32 * cell,
                            rect[1] + j as f32 * cell,
                            cell,
                            cell,
                        ];
                        ui.c.rect(at, 0.0, 0xFF80_8594);
                    }
                }
            }
        });
    }
    if colour.gradient && !colour.chroma {
        ui.c.sweep(rect, colour.along(0.0), colour.along(1.0));
    } else {
        ui.c.rect(rect, XS, colour.now());
    }
    ui.c.border(rect, XS, ui.t.border);
}

/// How high the picker is for a colour with or without an opacity.
pub fn height(alpha: bool, colour: Colour) -> f32 {
    let extra = if colour.chroma || colour.gradient {
        40.0
    } else {
        0.0
    };
    312.0 + extra + if alpha { 26.0 } else { 0.0 }
}

/// How high [`plain`] is.
pub fn plain_height() -> f32 {
    height(false, Colour::new(0)) - 44.0
}

/// The picker for one colour, without a gradient or a rainbow.
pub fn plain(ui: &mut Ui, picker: &mut Picker, at: (f32, f32), colour: Colour) -> Option<Colour> {
    parts(ui, picker, at, colour, false, false)
}

/// Draws the picker with its top left at `(x, y)`; the colour when it changed.
pub fn draw(
    ui: &mut Ui,
    picker: &mut Picker,
    at: (f32, f32),
    colour: Colour,
    alpha: bool,
) -> Option<Colour> {
    parts(ui, picker, at, colour, alpha, true)
}

fn parts(
    ui: &mut Ui,
    picker: &mut Picker,
    (x, y): (f32, f32),
    colour: Colour,
    alpha: bool,
    kinds: bool,
) -> Option<Colour> {
    let mut new = colour;
    let of = id("picker");
    let (left, w) = (x + 16.0, WIDTH - 32.0);
    let mode = if colour.chroma {
        2
    } else {
        usize::from(colour.gradient)
    };
    let modes = [left, y + 14.0, w, 32.0];
    if kinds
        && let Some(mode) = ui.segments(
            id((of, "mode")),
            modes,
            &["Solid", "Gradient", "Chroma"],
            mode,
            true,
        )
    {
        (new.gradient, new.chroma) = (mode == 1, mode == 2);
        if mode != 1 {
            picker.end = false;
        }
    }
    let mut at = y + if kinds { 58.0 } else { 14.0 };
    if colour.gradient && !colour.chroma {
        let picked = usize::from(picker.end);
        if let Some(i) = ui.segments(
            id((of, "end")),
            [left, at, w, 28.0],
            &["Start", "End"],
            picked,
            true,
        ) {
            picker.end = i == 1;
        }
        at += 40.0;
    }
    if colour.chroma {
        ui.text("Speed", (left, at + 13.0), SMALL, Align::Left, ui.t.muted);
        let range = Range {
            step: 0.1,
            ..Range::new(0.1, 5.0)
        };
        let rail = [left + 54.0, at + 2.0, w - 100.0, 24.0];
        if let Some((_, v)) = ui.slider(
            id((of, "speed")),
            rail,
            &[f64::from(colour.speed)],
            &range,
            true,
        ) {
            new.speed = v as f32;
        }
        let label = format!("{:.1}×", new.speed);
        ui.text(
            &label,
            (left + w, at + 13.0),
            SMALL,
            Align::Right,
            ui.t.text,
        );
        at += 40.0;
    }
    let now = if picker.end { colour.end } else { colour.argb };
    if now != picker.last {
        // Changed from elsewhere, or the other end was picked.
        let [h, s, v, a] = to_hsva(now);
        let grey = s == 0.0 || v == 0.0;
        picker.hsva = [if grey { picker.hsva[0] } else { h }, s, v, a];
        picker.last = now;
        picker.of = fresh();
    }
    let [mut h, mut s, mut v, mut a] = picker.hsva;

    // Saturation across, value down.
    let field = [left, at, w, 140.0];
    let pure = from_hsva([h, 1.0, 1.0, 1.0]);
    ui.c.rect(field, 0.0, pure);
    ui.c.sweep(field, 0xFFFF_FFFF, 0x00FF_FFFF);
    ui.c.fall(field, 0x0000_0000, 0xFF00_0000);
    if let Some((mx, my)) = ui.drag(id((of, "field")), field) {
        s = ((mx - left) / w).clamp(0.0, 1.0);
        v = 1.0 - ((my - at) / 140.0).clamp(0.0, 1.0);
    }
    let mark = (left + s * w, at + (1.0 - v) * 140.0);
    ui.c.circle(mark, 7.5, 0xFFFF_FFFF);
    ui.c.circle(mark, 5.5, from_hsva([h, s, v, 1.0]));
    at += 152.0;

    let bar = [left, at, w, 12.0];
    for i in 0..6 {
        let hue = |i: i32| from_hsva([i as f32 / 6.0, 1.0, 1.0, 1.0]);
        let cell = [left + w / 6.0 * i as f32, at, w / 6.0, 12.0];
        ui.c.sweep(cell, hue(i), hue((i + 1) % 6));
    }
    if let Some((mx, _)) = ui.drag(id((of, "hue")), bar) {
        h = ((mx - left) / w).clamp(0.0, 0.9999);
    }
    ui.c.circle((left + h * w, at + 6.0), 8.0, 0xFFFF_FFFF);
    ui.c.circle((left + h * w, at + 6.0), 6.0, pure);
    at += 26.0;
    if alpha {
        let bar = [left, at, w, 12.0];
        let solid = from_hsva([h, s, v, 1.0]);
        ui.c.rect(bar, 0.0, 0xFF80_8594);
        ui.c.sweep(bar, fade(solid, 0.0), solid);
        if let Some((mx, _)) = ui.drag(id((of, "alpha")), bar) {
            a = ((mx - left) / w).clamp(0.0, 1.0);
        }
        ui.c.circle((left + a * w, at + 6.0), 8.0, 0xFFFF_FFFF);
        ui.c.circle((left + a * w, at + 6.0), 6.0, fade(solid, a.max(0.25)));
        at += 26.0;
    }

    at += 4.0;
    let mut argb = from_hsva([h, s, v, a]);
    if [h, s, v, a] == picker.hsva {
        argb = now;
    }
    let shown = if alpha && argb >> 24 != 255 {
        format!("#{argb:08X}")
    } else {
        format!("#{:06X}", argb & 0xFF_FFFF)
    };
    swatch(ui, [left, at + 3.0, 32.0, 32.0], Colour::new(argb));
    let look = Field {
        keeps: true,
        ..Field::default()
    };
    let hex = [left + 42.0, at, w - 42.0, 38.0];
    let (out, text) = ui.field(id((of, "hex", picker.of)), hex, &shown, "", look, true);
    if out.changed
        && let Some(new) = typed(&text, now, alpha)
    {
        argb = new;
        let [hue, s, v, a] = to_hsva(argb);
        picker.hsva = [if s == 0.0 || v == 0.0 { h } else { hue }, s, v, a];
        picker.last = argb;
    } else {
        picker.hsva = [h, s, v, a];
        picker.last = argb;
    }
    if picker.end {
        new.end = argb;
    } else {
        new.argb = argb;
    }
    (new != colour).then_some(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_colour_keeps_its_opacity() {
        let half = 0x8012_A4D7;
        assert_eq!(typed("#FF0000", half, true), Some(0x80FF_0000));
        assert_eq!(typed("#8012A4D7", 0xFF00_0000, true), Some(half));
        assert_eq!(typed("00F", half, true), Some(0x8000_00FF));
        assert_eq!(typed("#0000FF", half, false), Some(0xFF00_00FF));
        assert_eq!(typed("#12A4D", half, true), None);
    }

    #[test]
    fn two_colours_never_share_what_was_typed() {
        let colour = Colour::new(0xFFFF_0000);
        assert_ne!(Picker::new(colour).of, Picker::new(colour).of);
    }

    #[test]
    fn every_channel_survives_the_picker() {
        for argb in [0xFFFF_0000, 0xFF00_00FF, 0x8012_A4D7] {
            assert_eq!(from_hsva(to_hsva(argb)), argb, "{argb:08X}");
        }
    }
}
