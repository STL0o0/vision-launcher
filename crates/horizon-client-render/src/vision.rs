//! Vision's look for every menu: the palette, the shapes the widgets are drawn with, the launcher's
//! font and the recoloured inventory panels. `ui::nine_slice`, `ui::blit_sprite` and
//! `HudBatch::sprite_scaled` ask [`widget`] first, so whatever draws a button, slider, field, tab, scrollbar or tooltip by its
//! vanilla sprite name gets Vision's, drawn at the window's own pixels.
use crate::hud::{HudAtlas, HudBatch, rgba};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub mod blink;
pub mod emoji;
pub mod fonts;
pub mod heads;
pub mod icons;

/// A colour as the batch packs it.
const fn hex(rgb: u32, alpha: u32) -> u32 {
    (rgb >> 16 & 0xFF) | (rgb & 0xFF00) | (rgb & 0xFF) << 16 | alpha << 24
}
const fn argb(rgb: u32) -> [u8; 4] {
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]
}

pub const PAGE: u32 = 0x11171C;
pub const ELEVATED: u32 = 0x171F26;
pub const COMPONENT: u32 = 0x202A33;
pub const COMPONENT_HOVER: u32 = 0x2B3844;
pub const TEXT: u32 = 0xE3E7FF;
pub const MUTED: u32 = 0x9398A8;
pub const ACCENT: u32 = 0x2B4BFF;
pub const ACCENT_HOVER: u32 = 0x4A66FF;
/// The ice blue the opening animation glows in, and the main menu after it.
pub const GLOW: u32 = 0x5AB4FF;

/// The colours of the settings pages, as the mods menu has them: ARGB, from the theme the player
/// picked there ([`set_look`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub page: u32,
    pub sidebar: u32,
    pub card: u32,
    pub control: u32,
    pub popup: u32,
    pub border: u32,
    pub text: u32,
    pub muted: u32,
    pub on_accent: u32,
    pub accent: u32,
    pub thumb: u32,
    /// The rail of a switch or slider.
    pub track: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub light: bool,
    /// Soft lights in the accent behind the page.
    pub glows: bool,
    /// What corners are rounded by, times this.
    pub round: f32,
    /// A Minecraft theme: square corners everywhere and icons of pixels.
    pub pixel: bool,
}
const DARK: Look = Look {
    page: 0xC411_171C,
    sidebar: 0xB315_1C22,
    card: 0x5923_2D32,
    control: 0xFF1A_2229,
    popup: 0xFF1A_2229,
    border: 0x1AFF_FFFF,
    text: 0xFFD5_DBFF,
    muted: 0xFF8A_90A6,
    on_accent: 0xFFFF_FFFF,
    accent: 0xFF40_5DFF,
    thumb: 0xFFFF_FFFF,
    track: 0xFF4A_5264,
    success: 0xFF19_B66F,
    warning: 0xFFDC_9100,
    danger: 0xFFFB_7971,
    light: false,
    glows: true,
    round: 1.0,
    pixel: false,
};
static LOOK: std::sync::RwLock<Look> = std::sync::RwLock::new(DARK);
static TONES: std::sync::RwLock<Tones> = std::sync::RwLock::new(VISION);
/// [`Look::pixel`], which every icon asks for.
static PIXELS: AtomicBool = AtomicBool::new(false);

/// Gives the settings pages, and the accent of every other menu, the theme of the mods menu.
pub fn set_look(look: Look) {
    if self::look() != look {
        PIXELS.store(look.pixel, Ordering::Relaxed);
        *TONES.write().unwrap_or_else(|e| e.into_inner()) = Tones::of(&look);
        *LOOK.write().unwrap_or_else(|e| e.into_inner()) = look;
    }
}
pub fn look() -> Look {
    *LOOK.read().unwrap_or_else(|e| e.into_inner())
}
/// An ARGB colour as the batch packs it, `alpha` times as strong.
pub fn ink(argb: u32, alpha: f32) -> u32 {
    let strong = (argb >> 24) as f32 * alpha.clamp(0.0, 1.0);
    hex(argb & 0x00FF_FFFF, strong.round() as u32)
}
/// Text on the accent. White is one step off, for [`HudBatch::flat_text`] turns plain white
/// into the theme's text.
pub fn on_accent() -> u32 {
    match ink(look().on_accent, 1.0) {
        u32::MAX => hex(0xFFFFFE, 255),
        other => other,
    }
}
/// `[accent, accent under the pointer]` as `0xRRGGBB`.
fn accents() -> [u32; 2] {
    let accent = look().accent & 0x00FF_FFFF;
    let lighter = |shift: u32| {
        let part = accent >> shift & 0xFF;
        (part + (255 - part) / 7) << shift
    };
    [accent, lighter(0) | lighter(8) | lighter(16)]
}
fn round(radius: f32) -> f32 {
    radius * look().round
}

/// The theme's colours for the game's own menus, as `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tones {
    pub page: u32,
    pub elevated: u32,
    pub component: u32,
    pub hover: u32,
    pub text: u32,
    /// Between the text and the muted one.
    pub soft: u32,
    pub muted: u32,
    /// Labels on inventory panels.
    label: u32,
    /// What thin lines and washes are of, nearly see-through.
    line: u32,
    /// An inventory's slots, the edges of its panels and the outline round them.
    slot: u32,
    edge: u32,
    deep: u32,
    /// Rows pointed at, and ones that can't be used.
    row_lit: u32,
    row_dim: u32,
    ready: u32,
    ready_lit: u32,
    ready_dim: u32,
    pub accent: u32,
    pub light: bool,
}
/// Vision's own dark, which the player starts with.
const VISION: Tones = Tones {
    page: PAGE,
    elevated: ELEVATED,
    component: COMPONENT,
    hover: COMPONENT_HOVER,
    text: TEXT,
    soft: 0xC9D0F5,
    muted: MUTED,
    label: 0xB9C0D6,
    line: 0xFFFFFF,
    slot: 0x0E1317,
    edge: 0x2C3843,
    deep: 0x0A0E12,
    row_lit: 0x3A4957,
    row_dim: 0x131A20,
    ready: 0x2B44B8,
    ready_lit: ACCENT_HOVER,
    ready_dim: 0x1C2F80,
    accent: 0x405DFF,
    light: false,
};
/// From one `0xRRGGBB` to another.
fn between(from: u32, to: u32, t: f32) -> u32 {
    let part = |shift: u32| {
        let (a, b) = ((from >> shift & 0xFF) as f32, (to >> shift & 0xFF) as f32);
        ((a + (b - a) * t).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}
impl Tones {
    fn of(l: &Look) -> Self {
        let rgb = |argb: u32| argb & 0x00FF_FFFF;
        let accent = rgb(l.accent);
        let black = |c, t| between(c, 0, t);
        let base = [l.page, l.control, l.popup, l.text].map(rgb)
            == [DARK.page, DARK.control, DARK.popup, DARK.text].map(rgb);
        if base {
            if accent == VISION.accent {
                return VISION;
            }
            return Self {
                ready: black(accent, 0.3),
                ready_lit: accent,
                ready_dim: black(accent, 0.55),
                accent,
                ..VISION
            };
        }
        let (page, popup, control) = (rgb(l.page), rgb(l.popup), rgb(l.control));
        let (text, muted) = (rgb(l.text), rgb(l.muted));
        let pick = |light, dark| if l.light { light } else { dark };
        Self {
            page,
            elevated: popup,
            component: between(control, text, 0.04),
            hover: between(control, text, 0.12),
            text,
            soft: between(muted, text, 0.7),
            muted,
            label: between(muted, text, 0.6),
            line: pick(text, 0xFFFFFF),
            slot: pick(between(popup, text, 0.14), black(page, 0.25)),
            edge: between(control, text, pick(22, 10) as f32 / 100.0),
            deep: pick(between(popup, text, 0.45), black(page, 0.45)),
            row_lit: between(control, text, 0.24),
            row_dim: pick(between(popup, text, 0.07), black(page, 0.12)),
            ready: pick(between(accent, 0xFFFFFF, 0.35), black(accent, 0.3)),
            ready_lit: accent,
            ready_dim: pick(between(accent, 0xFFFFFF, 0.6), black(accent, 0.55)),
            accent,
            light: l.light,
        }
    }
}
pub fn tones() -> Tones {
    *TONES.read().unwrap_or_else(|e| e.into_inner())
}
/// Text the game writes in light colours, on a light theme's panels: greys between the theme's
/// two inks, and colours as dark as can be read there.
pub fn on_light(color: u32) -> u32 {
    let [r, g, b, a] = color.to_le_bytes();
    let [r, g, b] = [r, g, b].map(f32::from);
    let bright = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0;
    // One step off white is text on the accent.
    if bright < 0.42 || color & 0x00FF_FFFF == hex(0xFFFFFE, 0) {
        return color;
    }
    let tones = tones();
    if r.max(g).max(b) - r.min(g).min(b) < 40.0 {
        let ink = between(tones.muted, tones.text, ((bright - 0.6) / 0.4).clamp(0.0, 1.0));
        return hex(ink, u32::from(a));
    }
    let dim = |c: f32| (c * 0.36 / bright).round() as u8;
    rgba(dim(r), dim(g), dim(b), a)
}
/// A light theme's panel was drawn: text over it has to be dark.
pub fn over_panel(batch: &mut HudBatch, texture: &str) {
    batch.light |= tones().light && is_panel(texture);
}

/// Labels on inventory panels, which vanilla writes in dark grey on light grey.
pub fn panel_label() -> u32 {
    hex(tones().label, 255)
}

/// Corner radii in GUI pixels.
pub const RADIUS: f32 = 4.0;
pub const RADIUS_CARD: f32 = 7.0;
/// A corner of the game's own menus: square with a Minecraft theme.
pub fn corner(radius: f32) -> f32 {
    if PIXELS.load(Ordering::Relaxed) {
        0.0
    } else {
        radius
    }
}

/// `color` seen through `tint`: a caller's fade or grey still applies to a drawn widget.
fn tinted(color: u32, tint: u32) -> u32 {
    if tint == u32::MAX {
        return color;
    }
    let part = |shift: u32| (((color >> shift) & 0xFF) * ((tint >> shift) & 0xFF) / 255) << shift;
    part(0) | part(8) | part(16) | part(24)
}
fn clear(color: u32) -> u32 {
    color & 0x00FF_FFFF
}

/// The rectangle on whole window pixels, and its radius kept inside it.
fn fitted(batch: &HudBatch, [x, y, w, h]: [f32; 4], radius: f32) -> ([f32; 4], f32) {
    let s = batch.scale.max(1.0);
    let snap = |v: f32| (v * s).round() / s;
    let (x0, y0, x1, y1) = (snap(x), snap(y), snap(x + w), snap(y + h));
    let rect = [x0, y0, x1 - x0, y1 - y0];
    (rect, radius.min(rect[2] / 2.0).min(rect[3] / 2.0).max(0.0))
}

/// A filled rounded rectangle with smooth edges.
pub fn rounded(batch: &mut HudBatch, _: &HudAtlas, rect: [f32; 4], radius: f32, color: u32) {
    let (rect, radius) = fitted(batch, rect, radius);
    batch.rounded_shape(rect, radius, 0.0, color);
}

/// A rounded border inside `rect`, one window pixel wide up to GUI scale 3 and two above it.
pub fn border(batch: &mut HudBatch, _: &HudAtlas, rect: [f32; 4], radius: f32, color: u32) {
    let (rect, radius) = fitted(batch, rect, radius);
    let line = (batch.scale / 2.0).floor().max(1.0) / batch.scale.max(1.0);
    batch.rounded_shape(rect, radius, line, color);
}

/// A border `line` GUI pixels wide inside `rect`.
pub fn outline(batch: &mut HudBatch, rect: [f32; 4], radius: f32, line: f32, color: u32) {
    let (rect, radius) = fitted(batch, rect, radius);
    batch.rounded_shape(rect, radius, line, color);
}

/// A filled circle round `at`, wherever between the pixels that is.
pub fn dot(batch: &mut HudBatch, [x, y]: [f32; 2], radius: f32, color: u32) {
    let side = 2.0 * radius;
    batch.rounded_shape([x - radius, y - radius, side, side], radius, 0.0, color);
}

/// Four corners in order round a shape, each its own colour.
pub fn shaded(batch: &mut HudBatch, atlas: &HudAtlas, corners: [[f32; 2]; 4], colors: [u32; 4]) {
    batch.fill_quad_shaded(atlas, corners, colors);
}

/// A raised card: dialogs, tooltips, toasts and the panel behind a menu's buttons.
pub fn card(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], tint: u32) {
    batch.light |= tones().light;
    rounded(
        batch,
        atlas,
        rect,
        corner(RADIUS_CARD),
        tinted(hex(tones().elevated, 240), tint),
    );
    border(
        batch,
        atlas,
        rect,
        corner(RADIUS_CARD),
        tinted(hex(tones().line, 28), tint),
    );
}

/// The chosen row of a list.
pub fn selection(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], focused: bool) {
    rounded(batch, atlas, rect, corner(RADIUS), hex(tones().component, 235));
    let edge = if horizon_hooks::look::old::get().grey_choice {
        hex(0x808080, 255)
    } else if focused {
        hex(accents()[1], 255)
    } else {
        hex(tones().line, 60)
    };
    border(batch, atlas, rect, corner(RADIUS), edge);
}

/// The main action of a screen, drawn over its button: the accent colour.
pub fn primary(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], hover: bool) {
    let face = if hover { accents()[1] } else { accents()[0] };
    rounded(batch, atlas, rect, corner(RADIUS), hex(face, 255));
    border(batch, atlas, rect, corner(RADIUS), hex(0xFFFFFF, 40));
}

/// Light around `rect`, `strength` from 0 to 1.
pub fn halo(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], strength: f32) {
    for (grow, alpha) in [(4.0, 16.0), (2.5, 26.0), (1.0, 48.0)] {
        let around = [x - grow, y - grow, w + 2.0 * grow, h + 2.0 * grow];
        let alpha = (alpha * strength.clamp(0.0, 1.0)) as u32;
        rounded(batch, atlas, around, corner(RADIUS + grow), hex(GLOW, alpha));
    }
}

/// A button of the main menu: black glass with an edge of the opening's light, or for the
/// `main` one that light itself. The colour of its label.
pub fn menu_button(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: [f32; 4],
    main: bool,
    (lit, live): (bool, bool),
) -> u32 {
    let (fill, edge, label) = match (main, lit, live) {
        (_, _, false) => (hex(0x000000, 110), hex(0xFFFFFF, 18), hex(0x9BA1A6, 130)),
        (true, false, _) => (hex(GLOW, 255), hex(0xFFFFFF, 70), hex(0x03101C, 255)),
        (true, true, _) => (hex(0x9AD2FF, 255), hex(0xFFFFFF, 160), hex(0x03101C, 255)),
        (false, false, _) => (hex(0x000000, 150), hex(GLOW, 70), hex(0xE9F4FF, 255)),
        (false, true, _) => (hex(0x0B2A44, 235), hex(GLOW, 255), hex(0xFFFFFF, 255)),
    };
    rounded(batch, atlas, rect, corner(RADIUS), fill);
    border(batch, atlas, rect, corner(RADIUS), edge);
    label
}

/// The main menu's small pictures, by the sprite they stand for, with their middle at `(x, y)`:
/// one colour, as sharp as the window. False for any other sprite.
pub fn menu_icon(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    sprite: &str,
    (x, y): (f32, f32),
    c: u32,
) -> bool {
    match sprite {
        "icon/language" => {
            batch.rounded_shape([x - 5.5, y - 5.5, 11.0, 11.0], 5.5, 1.0, c);
            batch.rounded_shape([x - 2.5, y - 5.5, 5.0, 11.0], 2.5, 1.0, c);
            stroke(batch, atlas, [x - 5.0, y], [x + 5.0, y], 1.0, c);
        }
        "friends/friends" => {
            batch.rounded_shape([x - 4.4, y - 5.0, 4.8, 4.8], 2.4, 0.0, c);
            batch.rounded_shape([x - 6.0, y + 0.8, 8.0, 4.4], 2.2, 0.0, c);
            batch.rounded_shape([x + 1.8, y - 3.8, 3.6, 3.6], 1.8, 0.0, c);
            batch.rounded_shape([x + 3.0, y + 1.0, 3.4, 3.4], 1.7, 0.0, c);
        }
        "icon/accessibility" => {
            batch.rounded_shape([x - 1.4, y - 6.0, 2.8, 2.8], 1.4, 0.0, c);
            stroke(batch, atlas, [x - 4.6, y - 2.0], [x + 4.6, y - 2.0], 1.2, c);
            stroke(batch, atlas, [x, y - 2.0], [x, y + 1.6], 1.8, c);
            stroke(batch, atlas, [x - 0.3, y + 1.2], [x - 2.4, y + 5.6], 1.2, c);
            stroke(batch, atlas, [x + 0.3, y + 1.2], [x + 2.4, y + 5.6], 1.2, c);
        }
        _ => return false,
    }
    true
}

/// A slider's track left of its handle.
pub fn slider_fill(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], active: bool) {
    let alpha = if active { 64 } else { 24 };
    rounded(batch, atlas, [x, y, w, h], corner(RADIUS), hex(accents()[0], alpha));
}

/// Behind a whole menu: over the blurred world, or over the title's panorama.
pub fn page(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], in_world: bool) {
    if is_plain() {
        // About what Minecraft's own picture comes to.
        batch.fill(atlas, x, y, w, h, hex(0x10_1010, 128));
        return;
    }
    batch.light |= tones().light;
    batch.fill(
        atlas,
        x,
        y,
        w,
        h,
        match (tones().light, in_world) {
            (false, true) => hex(tones().page, 165),
            (false, false) => hex(tones().page, 215),
            (true, true) => hex(tones().page, 225),
            (true, false) => hex(tones().page, 238),
        },
    );
}

/// A one-pixel rule across the screen.
pub fn rule(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32, w: f32) {
    let px = 1.0 / batch.scale.max(1.0);
    batch.fill(atlas, x, y, w, px, hex(tones().line, 26));
}

pub fn list(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4]) {
    batch.fill(atlas, x, y, w, h, hex(0x000000, if tones().light { 16 } else { 60 }));
    if horizon_hooks::look::old::get().list_ends {
        let (black, none) = (hex(0x000000, 255), hex(0x000000, 0));
        batch.fill_gradient(atlas, (x, y, w, 4.0), black, none);
        batch.fill_gradient(atlas, (x, y + h - 4.0, w, 4.0), none, black);
    }
}

fn face(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], tint: u32, fill: u32, edge: u32) {
    rounded(batch, atlas, rect, corner(RADIUS), tinted(fill, tint));
    border(batch, atlas, rect, corner(RADIUS), tinted(edge, tint));
}

/// A line `width` GUI pixels thick.
fn stroke(batch: &mut HudBatch, atlas: &HudAtlas, a: [f32; 2], b: [f32; 2], width: f32, c: u32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(f32::EPSILON);
    let (nx, ny) = (-dy / len, dx / len);
    let half = 0.5 / batch.scale.max(1.0);
    let at = |p: [f32; 2], d: f32| [p[0] + nx * d, p[1] + ny * d];
    let (i, o) = (width / 2.0 - half, width / 2.0 + half);
    for (d0, c0, d1, c1) in [(-o, clear(c), -i, c), (-i, c, i, c), (i, c, o, clear(c))] {
        batch.fill_quad_shaded(
            atlas,
            [at(a, d0), at(b, d0), at(b, d1), at(a, d1)],
            [c0, c0, c1, c1],
        );
    }
}

/// A chevron 3 wide and 6 high with its middle at `(x, y)`, pointing left or right.
pub fn chevron(batch: &mut HudBatch, atlas: &HudAtlas, (x, y): (f32, f32), left: bool, c: u32) {
    let (back, tip) = if left {
        (x + 1.5, x - 1.5)
    } else {
        (x - 1.5, x + 1.5)
    };
    stroke(batch, atlas, [back, y - 3.0], [tip, y], 1.0, c);
    stroke(batch, atlas, [tip, y], [back, y + 3.0], 1.0, c);
}

/// A switch filling `rect`: a pill in the accent while on, its knob at the end it is at.
pub fn switch(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w, h]: [f32; 4],
    on: bool,
    (lit, live): (bool, bool),
) {
    let l = look();
    let seen = if live { 1.0 } else { 0.4 };
    let rail = if on { l.accent } else { l.track };
    rounded(batch, atlas, [x, y, w, h], corner(h / 2.0), ink(rail, seen));
    if lit && live {
        rounded(batch, atlas, [x, y, w, h], corner(h / 2.0), ink(l.on_accent, 0.1));
    }
    let knob = h - 3.0;
    let at = if on { x + w - knob - 1.5 } else { x + 1.5 };
    let color = ink(if on { l.on_accent } else { l.thumb }, seen);
    rounded(batch, atlas, [at, y + 1.5, knob, knob], corner(knob / 2.0), color);
}

/// A slider's line from `x` to `x + w` with its middle at `y`, and its knob at `at`.
pub fn track(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    [x, y, w]: [f32; 3],
    at: f32,
    knob: f32,
    (lit, live): (bool, bool),
) {
    let l = look();
    let seen = if live { 1.0 } else { 0.4 };
    rounded(batch, atlas, [x, y - 1.0, w, 2.0], 1.0, ink(l.track, 1.0));
    rounded(batch, atlas, [x, y - 1.0, at - x, 2.0], 1.0, ink(l.accent, seen));
    let mut circle = |r: f32, color| {
        rounded(batch, atlas, [at - r, y - r, r * 2.0, r * 2.0], corner(r), color);
    };
    if lit && live {
        circle(knob / 2.0 + 2.0, ink(l.accent, 0.25));
    }
    circle(knob / 2.0, ink(l.thumb, if live { 1.0 } else { 0.5 }));
    // A small knob has no room for its middle.
    if knob >= 8.0 {
        circle(knob / 2.0 - 2.5, ink(l.accent, seen));
    }
}

/// A setting's card, and one that is pointed at or focused.
pub fn setting(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], lit: bool) {
    let l = look();
    let radius = round(6.0);
    rounded(batch, atlas, rect, radius, ink(l.card, 1.0));
    if lit {
        rounded(batch, atlas, rect, radius, ink(l.text, 0.07));
    }
    border(batch, atlas, rect, radius, ink(l.border, 1.0));
}

/// The card that the rows of one group share, and the wash over the row that is pointed at.
pub fn group(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4]) {
    let l = look();
    rounded(batch, atlas, rect, round(8.0), ink(l.card, 1.0));
    border(batch, atlas, rect, round(8.0), ink(l.border, 1.0));
}
pub fn wash(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4]) {
    rounded(batch, atlas, rect, round(5.0), ink(look().text, 0.06));
}

/// A light with no edge round `(x, y)`.
fn glow(batch: &mut HudBatch, atlas: &HudAtlas, (x, y): (f32, f32), radius: f32, argb: u32) {
    // The strength along the radius, as the mods menu's lights fall.
    const FALL: [(f32, f32); 6] =
        [(0.0, 0.95), (0.2, 0.77), (0.4, 0.42), (0.6, 0.13), (0.8, 0.018), (1.0, 0.0)];
    const SIDES: usize = 32;
    let point = |r: f32, i: usize| {
        let (sin, cos) = (i as f32 / SIDES as f32 * std::f32::consts::TAU).sin_cos();
        [x + cos * r * radius, y + sin * r * radius]
    };
    for ring in FALL.windows(2) {
        let ((r0, a0), (r1, a1)) = (ring[0], ring[1]);
        let colors = [ink(argb, a0), ink(argb, a0), ink(argb, a1), ink(argb, a1)];
        for i in 0..SIDES {
            let corners = [point(r0, i), point(r0, i + 1), point(r1, i + 1), point(r1, i)];
            batch.fill_quad_shaded(atlas, corners, colors);
        }
    }
}

/// The settings' window: the page with its lights, the side with the list of pages `side` wide,
/// and from `foot` down the strip that describes what is pointed at (none where it is the
/// window's end).
pub fn window(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], side: f32, foot: f32) {
    let [x, y, w, h] = rect;
    let l = look();
    let radius = round(10.0);
    let px = 1.0 / batch.scale.max(1.0);
    rounded(batch, atlas, rect, radius, ink(l.page, 1.0));
    if l.glows {
        let accent = ink_of(l.accent, if l.light { 0.16 } else { 0.2 });
        let mut lights = |clip: [f32; 4]| {
            let start = batch.vertices.len();
            for (u, v) in [(0.106, -0.284), (0.642, 1.051), (0.956, 0.157)] {
                glow(batch, atlas, (x + u * w, y + v * h), 0.4 * w, accent);
            }
            batch.clip_since(start, clip[0], clip[1], clip[0] + clip[2], clip[1] + clip[3]);
        };
        // The window's corners are round: strip by strip there.
        lights([x, y + radius, w, h - 2.0 * radius]);
        for strip in 0..radius.ceil() as usize {
            let down = strip as f32;
            let high = (radius - down).min(1.0);
            let up = radius - down - 0.25;
            let inset = radius - (radius * radius - up * up).max(0.0).sqrt();
            for top in [y + down, y + h - down - high] {
                lights([x + inset, top, w - 2.0 * inset, high]);
            }
        }
    }
    if side > 0.0 {
        rounded(batch, atlas, [x, y, side, h], radius, ink(l.sidebar, 1.0));
        batch.fill(atlas, x + side, y + px, px, h - 2.0 * px, ink(l.border, 1.0));
    }
    if foot < y + h {
        batch.fill(atlas, x + side, foot, w - side, px, ink(l.border, 1.0));
    }
    border(batch, atlas, rect, radius, ink(l.border, 1.0));
}
/// `argb` at `alpha` times its strength, still as ARGB.
fn ink_of(argb: u32, alpha: f32) -> u32 {
    let strong = ((argb >> 24) as f32 * alpha.clamp(0.0, 1.0)).round() as u32;
    argb & 0x00FF_FFFF | strong << 24
}

/// The open page in the settings' list of pages.
pub fn open_page(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4]) {
    rounded(batch, atlas, rect, round(4.0), ink(look().accent, 1.0));
}

/// A page's name, its middle at `y`.
pub fn title(batch: &mut HudBatch, atlas: &HudAtlas, name: &str, (x, y): (f32, f32)) {
    let scale = batch.scale.max(1.0);
    let em = (11.0 * scale).round();
    let font = sized_font(Weight::Medium, em as u32);
    let text = crate::text::Text::literal(name.to_owned())
        .map_styles(|style| style.font = Some(font.as_str().into()));
    let baseline = ((y + 0.35 * em / scale) * scale).round() / scale;
    batch.text_styled(atlas, &text, x, baseline - 7.0, ink(look().text, 1.0), false);
}

/// An icon of [`icons`] with its middle at `(x, y)`, `size` GUI pixels high.
pub fn icon_at(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    name: &str,
    (x, y): (f32, f32),
    size: f32,
    color: u32,
) {
    let Some(glyph) = icon(name) else {
        return;
    };
    let scale = batch.scale.max(1.0);
    let px = (size * scale).round().max(4.0);
    let font = sized_font(Weight::Icons, px as u32);
    let text = crate::text::Text::literal(glyph.to_string())
        .map_styles(|style| style.font = Some(font.as_str().into()));
    let em = px / scale;
    let snap = |v: f32| (v * scale).round() / scale;
    let (x, y) = (snap(x - em / 2.0), snap(y + em / 2.0) - 7.0);
    batch.text_styled(atlas, &text, x, y, color, false);
}

/// Whether the player tells others that they play Vision ([`shares`]).
static SHARED: AtomicBool = AtomicBool::new(false);
/// The bit of the skin layers a player shows that Minecraft leaves free: servers pass it on to
/// everyone near, so it says who plays Vision without a server of ours.
pub const SHARED_BIT: u8 = 0x80;

pub fn share(on: bool) {
    SHARED.store(on, Ordering::Relaxed);
}
pub(crate) fn shares() -> u8 {
    if SHARED.load(Ordering::Relaxed) {
        SHARED_BIT
    } else {
        0
    }
}

/// `name` with Vision's logo before it, white and as high as the letters.
pub fn marked(name: crate::text::Text) -> crate::text::Text {
    let font = sized_font(Weight::Icons, (9.0 * font_scale()).round() as u32);
    let glyph = icon("logo-name").map(String::from).unwrap_or_default();
    let logo = crate::text::Text::colored(glyph, 0xFFFFFF)
        .map_styles(|style| style.font = Some(font.as_str().into()));
    logo.append(crate::text::Text::literal(" ")).append(name)
}

/// The tick of a checkbox filling `rect`.
pub fn tick(batch: &mut HudBatch, atlas: &HudAtlas, [x, y, w, h]: [f32; 4], color: u32) {
    let at = |u: f32, v: f32| [x + w * u, y + h * v];
    stroke(
        batch,
        atlas,
        at(0.26, 0.52),
        at(0.44, 0.69),
        w * 0.11,
        color,
    );
    stroke(
        batch,
        atlas,
        at(0.42, 0.69),
        at(0.75, 0.33),
        w * 0.11,
        color,
    );
}

/// The hotbar's plate, and the off hand's beside it.
fn plate(batch: &mut HudBatch, atlas: &HudAtlas, rect: [f32; 4], tint: u32) {
    rounded(batch, atlas, rect, corner(5.0), tinted(hex(tones().page, 175), tint));
    border(batch, atlas, rect, corner(5.0), tinted(hex(tones().line, 34), tint));
}

/// The widgets of the settings pages, in the player's theme.
fn themed(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    name: &str,
    rect: [f32; 4],
    tint: u32,
) -> bool {
    let l = look();
    let lit = name.ends_with("_highlighted");
    let (fill, seen) = match name {
        "widget/button" | "widget/button_highlighted" => (l.control, 1.0),
        "widget/button_disabled" => (l.control, 0.5),
        "widget/slider" | "widget/slider_highlighted" => (l.control, 1.0),
        "widget/text_field" | "widget/text_field_highlighted" => (l.control, 1.0),
        "widget/checkbox" | "widget/checkbox_highlighted" => (l.control, 1.0),
        _ => return false,
    };
    let radius = round(4.0);
    rounded(batch, atlas, rect, radius, tinted(ink(fill, seen), tint));
    let edge = if lit { l.accent } else { l.border };
    border(batch, atlas, rect, radius, tinted(ink(edge, 1.0), tint));
    true
}

thread_local! {
    static PLAIN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Draws with Minecraft's own buttons and letters, as the resource packs have them.
pub fn plainly<T>(what: impl FnOnce() -> T) -> T {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            PLAIN.set(self.0);
        }
    }
    let _back = Back(PLAIN.replace(true));
    what()
}

pub fn is_plain() -> bool {
    PLAIN.get()
}

/// `text` in Minecraft's own letters while [`plainly`] draws, for a window of `scale` pixels to
/// a GUI pixel.
pub fn lettered(text: crate::text::Text, scale: f32) -> crate::text::Text {
    if !is_plain() {
        return text;
    }
    text.with_style(&crate::text::Style {
        font: Some(sized_font(Weight::Pixel, (8.0 * scale).round() as u32)),
        ..Default::default()
    })
}

/// Draws `sprite`'s widget over `[x, y, w, h]` in Vision's look; false when it isn't a widget of
/// Vision's, and its texture should be drawn.
pub fn widget(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    sprite: &str,
    rect: [f32; 4],
    tint: u32,
) -> bool {
    if is_plain() {
        return false;
    }
    let [x, y, w, h] = rect;
    // The shapes a built-in mod's menu is drawn with.
    if let Some(shape) = sprite.strip_prefix("vision/") {
        let (kind, what) = shape.split_once('/').unwrap_or((shape, ""));
        let radius = || round(what.parse().unwrap_or(0.0));
        match kind {
            "window" => window(batch, atlas, rect, 0.0, y + h),
            "fill" => rounded(batch, atlas, rect, radius(), tint),
            "edge" => border(batch, atlas, rect, radius(), tint),
            "icon" => icon_at(batch, atlas, what, (x + w / 2.0, y + h / 2.0), h, tint),
            _ => return false,
        }
        return true;
    }
    let Some(name) = sprite.strip_prefix("gui/sprites/") else {
        return false;
    };
    if batch.flat_text && themed(batch, atlas, name, rect, tint) {
        return true;
    }
    let white = |alpha| hex(tones().line, alpha);
    match name {
        "widget/button" => face(batch, atlas, rect, tint, hex(tones().component, 240), white(26)),
        "widget/button_highlighted" => {
            face(
                batch,
                atlas,
                rect,
                tint,
                hex(tones().hover, 250),
                hex(accents()[1], 255),
            );
        }
        "widget/button_disabled" => face(batch, atlas, rect, tint, hex(tones().elevated, 150), white(13)),
        "widget/slider" => face(batch, atlas, rect, tint, hex(tones().component, 240), white(26)),
        "widget/slider_highlighted" => {
            face(
                batch,
                atlas,
                rect,
                tint,
                hex(tones().component, 240),
                hex(accents()[1], 255),
            );
        }
        "widget/slider_handle" | "widget/slider_handle_highlighted" => {
            let face = if name.ends_with("highlighted") {
                tones().text
            } else {
                tones().soft
            };
            let bar = [x + 2.0, y + 3.0, (w - 4.0).max(2.0), (h - 6.0).max(2.0)];
            rounded(batch, atlas, bar, corner(2.0), tinted(hex(face, 255), tint));
        }
        "widget/text_field" => face(batch, atlas, rect, tint, hex(tones().page, 235), white(38)),
        "widget/text_field_highlighted" => {
            face(
                batch,
                atlas,
                rect,
                tint,
                hex(tones().page, 245),
                hex(accents()[1], 255),
            );
        }
        "widget/checkbox" => face(batch, atlas, rect, tint, hex(tones().page, 235), white(50)),
        "widget/checkbox_highlighted" => {
            face(
                batch,
                atlas,
                rect,
                tint,
                hex(tones().component, 245),
                hex(accents()[1], 255),
            );
        }
        "widget/checkbox_selected" | "widget/checkbox_selected_highlighted" => {
            let hover = name.ends_with("highlighted");
            let fill = hex(if hover { accents()[1] } else { accents()[0] }, 255);
            face(
                batch,
                atlas,
                rect,
                tint,
                fill,
                white(if hover { 130 } else { 40 }),
            );
            tick(batch, atlas, rect, tinted(on_accent(), tint));
        }
        "widget/tab" | "widget/tab_highlighted" => {
            let alpha = if name.ends_with("highlighted") {
                28
            } else {
                12
            };
            let pill = [x + 1.0, y + 3.0, w - 2.0, h - 5.0];
            rounded(batch, atlas, pill, corner(RADIUS), tinted(white(alpha), tint));
        }
        "widget/tab_selected" | "widget/tab_selected_highlighted" => {
            let pill = [x + 1.0, y + 2.0, w - 2.0, h - 4.0];
            face(batch, atlas, pill, tint, hex(tones().component, 250), white(30));
            let mark = [x + w / 2.0 - 10.0, y + h - 4.0, 20.0, 1.5];
            rounded(
                batch,
                atlas,
                mark,
                1.0,
                tinted(hex(accents()[1], 255), tint),
            );
        }
        "widget/scroller_background" => {
            let bar = [x + 1.5, y, (w - 3.0).max(1.0), h];
            rounded(batch, atlas, bar, corner(2.0), tinted(white(16), tint));
        }
        "widget/scroller" => {
            let bar = [x + 1.5, y, (w - 3.0).max(1.0), h];
            rounded(batch, atlas, bar, corner(2.0), tinted(hex(tones().muted, 220), tint));
        }
        // The sprites reach 12 pixels past the contents, most of it empty.
        "tooltip/background" => {
            card(batch, atlas, [x + 7.0, y + 7.0, w - 14.0, h - 14.0], tint);
        }
        "tooltip/frame" => {}
        "popup/background" => card(batch, atlas, rect, tint),
        "toast/system" => {
            card(batch, atlas, [x + 2.0, y + 2.0, w - 4.0, h - 3.0], tint);
            let bar = [x + 9.0, y + 9.0, 2.0, h - 17.0];
            rounded(batch, atlas, bar, 1.0, tinted(hex(accents()[1], 255), tint));
        }
        "toast/recipe" | "toast/advancement" | "toast/tutorial" | "toast/now_playing" => {
            card(batch, atlas, [x + 2.0, y + 2.0, w - 4.0, h - 3.0], tint);
        }
        "hud/hotbar" => plate(batch, atlas, rect, tint),
        "hud/hotbar_selection" => {
            let slot = [x + 1.0, y + 1.0, 22.0, 22.0];
            rounded(batch, atlas, slot, corner(5.0), tinted(white(30), tint));
            border(
                batch,
                atlas,
                slot,
                corner(5.0),
                tinted(hex(accents()[1], 255), tint),
            );
        }
        // The slot is the outer 22 pixels of the 29.
        "hud/hotbar_offhand_left" => plate(batch, atlas, [x, y + 1.0, 22.0, 22.0], tint),
        "hud/hotbar_offhand_right" => plate(batch, atlas, [x + 7.0, y + 1.0, 22.0, 22.0], tint),
        _ => return false,
    }
    true
}

/// The launcher's font, and the id its provider is read under.
pub const FONT_FILE: &str = "vision:poppins";
pub const FONT: &[u8] = include_bytes!("vision/Poppins-Medium.ttf");
pub const REGULAR: &[u8] = include_bytes!("vision/Poppins-Regular.ttf");
pub const SEMIBOLD: &[u8] = include_bytes!("vision/Poppins-SemiBold.ttf");

pub const ICON_FONT: &[u8] = include_bytes!("vision/icons.ttf");

static INSTALLED: AtomicBool = AtomicBool::new(false);
/// Window pixels to a GUI pixel, which the font is rasterized for.
static FONT_SCALE: AtomicU32 = AtomicU32::new(2);
/// Whether Minecraft's text has a shadow.
static SHADOWS: AtomicBool = AtomicBool::new(true);
/// How much of the menus' own panels is seen, as the bits of a number from 0 to 1.
static PANELS: AtomicU32 = AtomicU32::new(1.0f32.to_bits());

/// Whether that shadow is under the text only, not to its right.
static DOWN: AtomicBool = AtomicBool::new(false);
/// How much of the flames on the screen is seen, as the bits of a number from 0 to 1.
static FIRE: AtomicU32 = AtomicU32::new(1.0f32.to_bits());
/// Whether placed heads and enchanting tables' books are left out.
static HEADS: AtomicBool = AtomicBool::new(false);
static BOOKS: AtomicBool = AtomicBool::new(false);
/// How far block entities are drawn, as the bits of a number of blocks; 0 for Minecraft's.
static BLOCK_ENTITIES: AtomicU32 = AtomicU32::new(0);

/// Blocks in another colour where nothing more can be built (`vision_mods::hypixel`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heights {
    pub high: i32,
    pub low: Option<i32>,
    /// By a block's state: what its picture is multiplied by.
    pub tints: std::collections::HashMap<u32, u32>,
}
static HEIGHTS: std::sync::RwLock<Option<Heights>> = std::sync::RwLock::new(None);
static HAS_HEIGHTS: AtomicBool = AtomicBool::new(false);

/// Sets them for the sections that are built from now on.
pub fn block_heights(heights: Option<Heights>) {
    HAS_HEIGHTS.store(heights.is_some(), Ordering::Relaxed);
    *HEIGHTS.write().unwrap_or_else(|e| e.into_inner()) = heights;
}

pub(crate) fn height_tint(y: i32, state: u32) -> Option<u32> {
    if !HAS_HEIGHTS.load(Ordering::Relaxed) {
        return None;
    }
    let heights = HEIGHTS.read().unwrap_or_else(|e| e.into_inner());
    let heights = heights.as_ref()?;
    (y == heights.high || Some(y) == heights.low)
        .then(|| heights.tints.get(&state).copied())
        .flatten()
}

pub fn shadows_down(on: bool) {
    DOWN.store(on, Ordering::Relaxed);
}

pub(crate) fn has_shadows_down() -> bool {
    DOWN.load(Ordering::Relaxed)
}

/// The flames on the screen are drawn at this part of their opacity, 0 to 1.
pub fn fire(seen: f32) {
    FIRE.store(seen.to_bits(), Ordering::Relaxed);
}

pub(crate) fn fire_seen() -> f32 {
    f32::from_bits(FIRE.load(Ordering::Relaxed))
}

/// Leaves out placed heads, enchanting tables' books, and every block entity further than `most`
/// blocks (0 for Minecraft's distances).
pub fn block_entities(no_heads: bool, no_books: bool, most: f32) {
    HEADS.store(no_heads, Ordering::Relaxed);
    BOOKS.store(no_books, Ordering::Relaxed);
    BLOCK_ENTITIES.store(most.to_bits(), Ordering::Relaxed);
}

/// What [`block_entities`] was last told: whether there are heads and books, and how far.
pub fn block_entity_limits() -> (bool, bool, Option<f32>) {
    let most = f32::from_bits(BLOCK_ENTITIES.load(Ordering::Relaxed));
    let on = |hidden: &AtomicBool| !hidden.load(Ordering::Relaxed);
    (on(&HEADS), on(&BOOKS), (most > 0.0).then_some(most))
}

pub fn text_shadows(on: bool) {
    SHADOWS.store(on, Ordering::Relaxed);
}

pub(crate) fn has_text_shadows() -> bool {
    SHADOWS.load(Ordering::Relaxed)
}

/// The panels of inventories and chests are drawn at this opacity, 0 to 1.
pub fn panels(opacity: f32) {
    PANELS.store(opacity.to_bits(), Ordering::Relaxed);
}

/// The opacity of the panel `texture`, when it isn't all there.
pub(crate) fn panel(texture: &str) -> Option<f32> {
    let opacity = f32::from_bits(PANELS.load(Ordering::Relaxed));
    (opacity < 1.0 && texture.starts_with("gui/container/")).then_some(opacity)
}
/// The oversampling the font is drawn at: glyphs land on window pixels one to one.
pub(crate) fn font_scale() -> f32 {
    FONT_SCALE.load(Ordering::Relaxed) as f32
}
/// The window's GUI scale; whether it changed the font's.
pub(crate) fn set_font_scale(scale: f32) -> bool {
    let scale = scale.clamp(1.0, 8.0) as u32;
    FONT_SCALE.swap(scale, Ordering::Relaxed) != scale
}
/// Puts Vision's font in front of the game's: once at startup, before the first atlas is built.
pub fn install_font() {
    INSTALLED.store(true, Ordering::Relaxed);
}
/// Fonts drawn at a size in window pixels whatever the GUI scale: `vision:px/<weight>/<size>`.
pub(crate) const SIZED: &str = "vision:px/";

/// A cut of the chosen font, or of Vision's own, or its icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
    /// The logo's letters, which stay as they are with the game's font chosen.
    Logo,
    Icons,
    /// The game's own font, whichever is chosen.
    Pixel,
    /// Vision's font, whichever is chosen: a regular, a medium and a semibold cut.
    Own(u8),
    /// One of [`fonts::families`], whichever is chosen.
    Face(u16),
}

/// What the names of [`Weight::Face`] begin with.
pub(crate) const FACE: &str = "face-";

/// The font id of `weight` at `px` window pixels to the em, for `Style::font`.
pub fn sized_font(weight: Weight, px: u32) -> String {
    let name = match weight {
        Weight::Regular => "regular",
        Weight::Medium => "medium",
        Weight::SemiBold => "semibold",
        Weight::Logo => "logo",
        Weight::Icons if PIXELS.load(Ordering::Relaxed) => "pixel-icons",
        Weight::Icons => "icons",
        Weight::Pixel => "pixel",
        Weight::Own(0) => "own-regular",
        Weight::Own(1) => "own-medium",
        Weight::Own(_) => "logo",
        Weight::Face(i) => return format!("{SIZED}{FACE}{i}/{px}"),
    };
    format!("{SIZED}{name}/{px}")
}

/// The em in window pixels of a sized font that is read from the game's own: every one that
/// follows the player's choice while that is `minecraft`, and the one that always is.
pub(crate) fn text_size(id: &str, minecraft: bool) -> Option<f32> {
    let (name, px) = id.strip_prefix(SIZED)?.split_once('/')?;
    let follows = matches!(name, "regular" | "medium" | "semibold");
    if name == "pixel" || (minecraft && follows) {
        let px = px.parse::<u16>().ok()?;
        return Some(f32::from(px.clamp(4, 512)));
    }
    None
}

/// The cut the font files of Vision's text and icons stand for: the one the player chose where
/// that isn't Vision's own.
pub(crate) fn letters(name: &str) -> Option<fonts::Face> {
    let cut = match name {
        "vision:regular" => 0,
        FONT_FILE | "vision:medium" => 1,
        "vision:semibold" => 2,
        _ => return own_face(name),
    };
    fonts::chosen(cut).or_else(|| own_face(name))
}

fn own_face(name: &str) -> Option<fonts::Face> {
    static POPPINS: std::sync::LazyLock<Vec<ab_glyph::FontArc>> = std::sync::LazyLock::new(|| {
        let read = |file| ab_glyph::FontArc::try_from_slice(file).expect("a font of ours");
        [REGULAR, FONT, SEMIBOLD, ICON_FONT].map(read).into()
    });
    let font = match name {
        "vision:regular" | "vision:own-regular" => POPPINS[0].clone(),
        FONT_FILE | "vision:medium" | "vision:own-medium" => POPPINS[1].clone(),
        "vision:semibold" | "vision:logo" => POPPINS[2].clone(),
        "vision:icons" | PIXEL_ICONS => POPPINS[3].clone(),
        SYSTEM_FILE => system_font()?,
        _ => {
            let index = name.strip_prefix("vision:")?.strip_prefix(FACE)?;
            return fonts::nth(index.parse().ok()?);
        }
    };
    Some(fonts::Face { font, fit: 1.0 })
}

/// The icons once more, drawn as pixels.
pub(crate) const PIXEL_ICONS: &str = "vision:pixel-icons";

/// Whether there is a font file of that name.
fn has_face(name: &str) -> bool {
    match name.strip_prefix("vision:") {
        Some(name) if name.starts_with(FACE) => true,
        Some(_) => own_face(name).is_some(),
        None => false,
    }
}

/// The file name the computer's own font goes by, and its sized font.
const SYSTEM_FILE: &str = "vision:system";
pub(crate) const SYSTEM: &str = "vision:px/system/";

/// Windows' own font, for the letters Poppins lacks. Read from the computer, never shipped.
fn system_font() -> Option<ab_glyph::FontArc> {
    static FILE: std::sync::OnceLock<Option<ab_glyph::FontArc>> = std::sync::OnceLock::new();
    let read = || {
        let root = std::env::var_os("SystemRoot")?;
        let file = std::fs::read(std::path::Path::new(&root).join("Fonts/segoeui.ttf")).ok()?;
        ab_glyph::FontArc::try_from_vec(file).ok()
    };
    FILE.get_or_init(read).clone()
}

/// Whether the provider of `file` may draw `c`: the computer's font only lends its letters, the
/// signs and pictures that servers use stay the game's.
pub(crate) fn may_draw(file: &str, c: char) -> bool {
    let scripts = matches!(u32::from(c),
        0x100..=0x24F | 0x370..=0x58F | 0x600..=0x6FF | 0x750..=0x77F | 0x8A0..=0x8FF | 0x1E00..=0x1FFF
        | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF);
    file != SYSTEM_FILE || scripts
}

/// Vision's providers for the default font. The game's own follow them, for what Poppins and
/// the computer's font lack.
pub(crate) fn font_providers(id: &str) -> Vec<serde_json::Value> {
    if let Some((name, px)) = id.strip_prefix(SIZED).and_then(|rest| rest.split_once('/')) {
        let file = format!("vision:{name}");
        let Some(px) = px
            .parse::<u16>()
            .ok()
            .filter(|_| has_face(&file))
        else {
            return Vec::new();
        };
        let (px, os) = (px.clamp(4, 512), font_scale());
        // What the player's font lacks is in Vision's own, at the same size.
        let own = match name {
            "regular" => fonts::chosen(0).map(|_| "vision:own-regular"),
            "medium" => fonts::chosen(1).map(|_| "vision:own-medium"),
            "semibold" => fonts::chosen(2).map(|_| "vision:logo"),
            _ => name.starts_with(FACE).then_some("vision:own-regular"),
        };
        let provider = |file: &str| {
            serde_json::json!({
                "type": "ttf", "file": file, "size": f32::from(px) / os,
                "oversample": os, "window_size": true
            })
        };
        return std::iter::once(file.as_str()).chain(own).map(provider).collect();
    }
    if id != crate::font::DEFAULT || !INSTALLED.load(Ordering::Relaxed) {
        return Vec::new();
    }
    let own = fonts::chosen(1).map(|_| "vision:own-medium");
    let files = [Some(FONT_FILE), own, system_font().map(|_| SYSTEM_FILE)];
    let provider = |file| {
        serde_json::json!({
            "type": "ttf", "file": file, "size": 9.0, "oversample": font_scale(),
            "filter": { "uniform": false, "vision": true }
        })
    };
    files.into_iter().flatten().map(provider).collect()
}

/// A picture at another size, each new pixel the average of the area it covers.
pub(crate) fn resized((sw, sh, rgba): &(u32, u32, Vec<u8>), (w, h): (u32, u32)) -> Vec<u8> {
    let cover = |i: u32, to: u32, from: u32| {
        let step = from as f32 / to as f32;
        let (a, b) = (i as f32 * step, (i + 1) as f32 * step);
        (a as u32..(b.ceil() as u32).min(from))
            .map(move |p| (p, b.min(p as f32 + 1.0) - a.max(p as f32)))
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut total) = ([0.0f32; 4], 0.0);
            for (py, wy) in cover(y, h, *sh) {
                for (px, wx) in cover(x, w, *sw) {
                    let at = ((py * sw + px) * 4) as usize;
                    let alpha = f32::from(rgba[at + 3]) * wx * wy;
                    for c in 0..3 {
                        sum[c] += f32::from(rgba[at + c]) * alpha;
                    }
                    sum[3] += alpha;
                    total += wx * wy;
                }
            }
            for c in 0..3 {
                out.push((sum[c] / sum[3].max(f32::EPSILON)).round() as u8);
            }
            out.push((sum[3] / total).round() as u8);
        }
    }
    out
}

/// The glyphs of the logo's mark and how strongly each shows: the eye with the sun over it, and
/// the sun's reflection.
pub const MARK: [(&str, f32); 2] = [("logo", 1.0), ("logo-low", 0.55)];
/// The mark's box to the em of the letters after it. Its picture leaves [`MARK_EDGE`] of that
/// box free on either side.
pub const MARK_EM: f32 = 1.35;
pub const MARK_EDGE: f32 = 0.05;
/// The room between the mark and the letters, in their em.
pub const MARK_GAP: f32 = 0.24;
/// The letters after the mark.
pub const NAME: &str = "VISION";

/// The character of an icon of [`icons`].
pub fn icon(name: &str) -> Option<char> {
    let i = icons::ICONS
        .binary_search_by_key(&name, |icon| icon.0)
        .ok()?;
    Some(icons::ICONS[i].1)
}

/// Vision's logo, the mark and the name in one colour: its left edge and the middle of its
/// capitals at `(x, y)`, its letters `size` GUI pixels to the em. Its width.
pub fn logo_at(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    (x, y): (f32, f32),
    size: f32,
    color: u32,
) -> f32 {
    let scale = batch.scale.max(1.0);
    let em = (size * scale).round().max(4.0);
    let mark = (em * MARK_EM).round();
    let snap = |v: f32| (v * scale).round() / scale;
    let mut line = |text: &str, weight, px: f32, x: f32, baseline: f32, color| {
        let font = sized_font(weight, px as u32);
        let text = crate::text::Text::literal(text)
            .map_styles(|style| style.font = Some(font.as_str().into()));
        // A line's baseline is seven pixels under its top.
        batch.text_styled(atlas, &text, snap(x), snap(baseline) - 7.0, color, false);
        text.chars()
            .map(|(c, style)| atlas.font.advance(c, style))
            .sum::<f32>()
    };
    let (em, mark) = (em / scale, mark / scale);
    for (name, shows) in MARK {
        let glyph = icon(name)
            .expect("the mark is one of the icons")
            .to_string();
        let ink = tinted(color, hex(0xFF_FFFF, (shows * 255.0) as u32));
        line(
            &glyph,
            Weight::Icons,
            mark * scale,
            x - MARK_EDGE * mark,
            y + mark / 2.0,
            ink,
        );
    }
    let name = (1.0 - 2.0 * MARK_EDGE) * mark + MARK_GAP * em;
    // Poppins' capitals are 0.7 em high.
    name + line(
        NAME,
        Weight::Logo,
        em * scale,
        x + name,
        y + 0.35 * em,
        color,
    )
}

/// How wide [`logo_at`] is at this `size`, in GUI pixels.
pub fn logo_width(batch: &HudBatch, atlas: &HudAtlas, size: f32) -> f32 {
    let scale = batch.scale.max(1.0);
    let em = (size * scale).round().max(4.0);
    let font = sized_font(Weight::Logo, em as u32);
    let text =
        crate::text::Text::literal(NAME).map_styles(|style| style.font = Some(font.as_str().into()));
    let letters: f32 = text
        .chars()
        .map(|(c, style)| atlas.font.advance(c, style))
        .sum();
    let mark = (em * MARK_EM).round() / scale;
    (1.0 - 2.0 * MARK_EDGE) * mark + MARK_GAP * em / scale + letters
}

/// Vision's logo over the settings' list of pages, with its top left at `x, y`.
pub fn logo(batch: &mut HudBatch, atlas: &HudAtlas, x: f32, y: f32) {
    let color = ink(look().text, 1.0);
    logo_at(batch, atlas, (x, y + 7.0), 12.0, color);
}

/// The buttons in the accent colour: the main action of the title and of the pause menu.
pub fn is_primary(id: Option<&str>) -> bool {
    !is_plain() && matches!(id, Some("singleplayer" | "back-to-game"))
}

/// Whether `name` is one of the light grey inventory panels, or a piece drawn on them.
fn is_panel(name: &str) -> bool {
    [
        "gui/container/",
        "gui/recipe_book",
        "gui/advancements/window",
        "gui/sprites/container/",
        "gui/sprites/recipe_book/",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
}
/// Whether [`restyle`] changes the picture `name`, so that it changes with the theme.
pub fn is_restyled(name: &str) -> bool {
    is_panel(name) || flat_background(name).is_some()
}
/// The colour of a menu background some screens draw by its texture.
fn flat_background(name: &str) -> Option<[u8; 4]> {
    let [r, g, b, _] = argb(tones().page);
    let [lr, lg, lb, _] = argb(tones().line);
    let more = if tones().light { 40 } else { 0 };
    Some(match name {
        "gui/menu_background" => [r, g, b, 215 + more / 2],
        "gui/inworld_menu_background" => [r, g, b, 165 + more],
        "gui/menu_list_background" | "gui/inworld_menu_list_background" => [0, 0, 0, 60],
        "gui/tab_header_background" => [0, 0, 0, 70],
        "gui/header_separator"
        | "gui/footer_separator"
        | "gui/inworld_header_separator"
        | "gui/inworld_footer_separator" => [lr, lg, lb, 26],
        _ => return None,
    })
}
/// Turns the game's light grey panels dark. Only the exact greys they are painted with change, so
/// icons and coloured parts stay.
pub fn restyle(name: &str, rgba: &mut [u8]) {
    let t = tones();
    if let Some(flat) = flat_background(name) {
        let rows = rgba.len() / 2;
        for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            // A separator is two pixels high: only the one against the list is drawn.
            let drawn = match name {
                n if n.ends_with("header_separator") => i * 4 >= rows,
                n if n.ends_with("footer_separator") => i * 4 < rows,
                _ => true,
            };
            *pixel = if drawn { flat } else { [0; 4] };
        }
        return;
    }
    if !is_panel(name) {
        return;
    }
    // Drawn once under the item and once over it.
    if name.contains("container/slot_highlight_") {
        for pixel in rgba.as_chunks_mut::<4>().0 {
            pixel[3] = pixel[3].min(30);
        }
        return;
    }
    let edge = argb(t.edge);
    for pixel in rgba.as_chunks_mut::<4>().0 {
        *pixel = match *pixel {
            [0xC6, 0xC6, 0xC6, 0xFF] => argb(tones().elevated),
            [0x8B, 0x8B, 0x8B, 0xFF] => argb(t.slot),
            [0xFF, 0xFF, 0xFF, 0xFF] | [0x55, 0x55, 0x55, 0xFF] | [0x37, 0x37, 0x37, 0xFF] => edge,
            [0xCC, 0xCC, 0xCC, 0xFF] => edge,
            [0x00, 0x00, 0x00, 0xFF] => argb(t.deep),
            // The tan rows of the anvil, enchanting table, loom and stonecutter: at rest,
            // chosen or disabled, and pointed at.
            [0xA0, 0x91, 0x72, 0xFF] => argb(tones().component),
            [0xE0, 0xCA, 0x9F, 0xFF] => argb(t.row_lit),
            [0x54, 0x4C, 0x3B, 0xFF] => argb(tones().page),
            [0x51, 0x49, 0x3A, 0xFF] | [0x4E, 0x47, 0x37, 0xFF] => argb(t.row_dim),
            [0x6D, 0x63, 0x4D, 0xFF] | [0x6B, 0x61, 0x4C, 0xFF] | [0x33, 0x2E, 0x24, 0xFF] => edge,
            [0x29, 0x25, 0x1C, 0xFF] | [0x21, 0x1D, 0x17, 0xFF] => argb(t.slot),
            [0xB6, 0x88, 0xAE, 0xFF] => argb(t.ready),
            [0xFA, 0xB9, 0xEF, 0xFF] => argb(t.ready_lit),
            [0x65, 0x4C, 0x61, 0xFF] => argb(t.ready_dim),
            other => other,
        };
    }
}

/// Black over the title's panorama, from 0 to 1 at the top, near the middle and at the bottom.
pub fn title_shade(batch: &mut HudBatch, atlas: &HudAtlas, [top, middle, bottom]: [f32; 3]) {
    let (w, h, mid) = (batch.width, batch.height, batch.height * 0.45);
    let black = |shade: f32| hex(0x000000, (shade.clamp(0.0, 1.0) * 255.0).round() as u32);
    for (y0, y1, a, b) in [(0.0, mid, top, middle), (mid, h, middle, bottom)] {
        let (a, b) = (black(a), black(b));
        batch.fill_quad_shaded(
            atlas,
            [[0.0, y0], [w, y0], [w, y1], [0.0, y1]],
            [a, a, b, b],
        );
    }
}

/// Text in the palette's muted colour.
pub fn muted() -> u32 {
    hex(tones().muted, 255)
}
/// Text in the palette's own white.
pub fn text() -> u32 {
    let [r, g, b, a] = argb(tones().text);
    rgba(r, g, b, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::test_atlas;

    #[test]
    fn a_shape_is_one_quad_that_a_clip_keeps_whole() {
        let atlas = test_atlas();
        let mut batch = HudBatch::scratch([854, 480]);
        rounded(&mut batch, &atlas, [10.0, 10.0, 40.0, 20.0], 6.0, u32::MAX);
        border(&mut batch, &atlas, [10.0, 10.0, 40.0, 20.0], 6.0, u32::MAX);
        assert_eq!(batch.vertices.len(), 12);
        assert!(
            batch
                .vertices
                .iter()
                .all(|v| v.cit_tint != u32::MAX && v.glint_uv == [20.0, 10.0])
        );
        // The cut edge keeps its distance from the centre, so the corners stay where they were.
        batch.clip_since(0, 20.0, 0.0, 400.0, 400.0);
        assert_eq!(batch.vertices.len(), 12);
        assert!(
            batch
                .vertices
                .iter()
                .all(|v| v.uv[0] == v.pos[0] - 30.0 && v.cit_tint != u32::MAX)
        );
    }

    #[test]
    fn nothing_is_drawn_without_area_or_colour() {
        let atlas = test_atlas();
        let mut batch = HudBatch::scratch([854, 480]);
        rounded(&mut batch, &atlas, [10.0, 10.0, 0.0, 20.0], 6.0, u32::MAX);
        rounded(
            &mut batch,
            &atlas,
            [10.0, 10.0, 9.0, 20.0],
            6.0,
            0x00FF_FFFF,
        );
        assert!(batch.vertices.is_empty());
    }

    #[test]
    fn only_widgets_of_visions_replace_their_sprite() {
        let atlas = test_atlas();
        let mut batch = HudBatch::scratch([854, 480]);
        let rect = [0.0, 0.0, 100.0, 20.0];
        for name in [
            "button",
            "slider_handle",
            "tab_selected",
            "checkbox_selected",
        ]
        .map(|name| format!("widget/{name}"))
        .into_iter()
        .chain(["toast/system", "hud/hotbar"].map(String::from))
        {
            let start = batch.vertices.len();
            let sprite = format!("gui/sprites/{name}");
            assert!(
                widget(&mut batch, &atlas, &sprite, rect, u32::MAX),
                "{name}"
            );
            assert!(batch.vertices.len() > start, "{name}");
        }
        assert!(!widget(
            &mut batch,
            &atlas,
            "gui/sprites/hud/crosshair",
            rect,
            u32::MAX
        ));
        assert!(!widget(
            &mut batch,
            &atlas,
            "example:gui/sprites/widget/button",
            rect,
            u32::MAX
        ));
    }

    #[test]
    fn a_tint_fades_what_a_widget_draws() {
        let atlas = test_atlas();
        let mut batch = HudBatch::scratch([854, 480]);
        let half = rgba(255, 255, 255, 128);
        widget(
            &mut batch,
            &atlas,
            "gui/sprites/popup/background",
            [0.0, 0.0, 50.0, 50.0],
            half,
        );
        assert!(batch.vertices.iter().all(|v| v.color >> 24 <= 128));
    }

    #[test]
    fn a_light_theme_has_dark_words_and_visions_own_stays_as_it_was() {
        assert_eq!(Tones::of(&DARK), VISION);
        let light = Look {
            page: 0xE0D0_D7F3,
            control: 0xFFE8_EBF9,
            popup: 0xFFEE_F0FB,
            text: 0xFF1B_2236,
            muted: 0xFF4E_5661,
            light: true,
            ..DARK
        };
        let tones = Tones::of(&light);
        let bright = |c: u32| (c >> 16 & 0xFF) + (c >> 8 & 0xFF) + (c & 0xFF);
        for ink in [tones.text, tones.soft, tones.muted, tones.label] {
            for under in [tones.page, tones.elevated, tones.component, tones.slot] {
                assert!(bright(under) > bright(ink) + 250, "{ink:06X} on {under:06X}");
            }
        }
        // Yellow, as rare items are named, stays yellow but can be read.
        let yellow = on_light(rgba(255, 255, 85, 255)).to_le_bytes();
        assert!(yellow[0] < 110 && yellow[0] > yellow[2] && yellow[3] == 255);
        assert_eq!(on_light(rgba(20, 20, 20, 9)), rgba(20, 20, 20, 9));
    }

    #[test]
    fn panels_turn_dark_and_other_pictures_stay() {
        let light = [0xC6, 0xC6, 0xC6, 0xFF, 0x1F, 0x82, 0xA7, 0xFF];
        let (mut panel, mut other) = (light, light);
        restyle("gui/container/inventory", &mut panel);
        restyle("block/stone", &mut other);
        assert_eq!(panel, [0x17, 0x1F, 0x26, 0xFF, 0x1F, 0x82, 0xA7, 0xFF]);
        assert_eq!(other, light);
    }
}
