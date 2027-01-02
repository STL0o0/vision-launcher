//! Colors, type and the few widgets every screen shares
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError, RwLock};

use iced::border::Radius;
use iced::widget::{Text, button, container, image, pick_list, space, svg, text_input, toggler};
use iced::{Background, Border, Color, Element, Font, Length, Padding, Theme, font};
use vision_engine::look::{self, Look};

use crate::{Message, motion};

/// The letters of the logo, whichever font is chosen
pub const LOGO: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::with_name("Poppins")
};

/// The font of every text: the one picked on the game's Fonts page
struct Family {
    name: &'static str,
    /// Which weights it has, once the system knows it
    weights: Vec<u16>,
}

static FAMILY: RwLock<Family> = RwLock::new(Family { name: "Poppins", weights: Vec::new() });

pub fn write_in(font: &look::Font) {
    let name = match font {
        look::Font::Vision => "Poppins",
        look::Font::Minecraft => "Pixelify Sans",
        look::Font::Named(name) => name,
    };
    let mut now = FAMILY.write().unwrap_or_else(PoisonError::into_inner);
    if now.name != name {
        *now = Family { name: name.to_owned().leak(), weights: Vec::new() };
    }
}

/// The weights a font comes in
fn weights_of(name: &str) -> Vec<u16> {
    let system = iced::advanced::graphics::text::font_system();
    let mut system = system.write().unwrap_or_else(PoisonError::into_inner);
    let faces = system.raw().db().faces();
    faces
        .filter(|face| face.families.iter().any(|(family, _)| family == name))
        .map(|face| face.weight.0)
        .collect()
}

/// A weight the font doesn't have would be written in another font, so the nearest is taken
pub fn cut(weight: font::Weight) -> Font {
    use font::Weight::{Black, Bold, ExtraBold, ExtraLight, Light, Medium, Normal, Semibold, Thin};
    const ALL: [font::Weight; 9] =
        [Thin, ExtraLight, Light, Normal, Medium, Semibold, Bold, ExtraBold, Black];
    let known = |family: &Family| {
        let wanted = 100 * (1 + ALL.iter().position(|w| *w == weight).unwrap_or(3) as u16);
        let nearest = family.weights.iter().min_by_key(|has| has.abs_diff(wanted))?;
        let weight = ALL[usize::from(nearest / 100).clamp(1, 9) - 1];
        Some(Font { weight, ..Font::with_name(family.name) })
    };
    let family = FAMILY.read().unwrap_or_else(PoisonError::into_inner);
    if let Some(font) = known(&family) {
        return font;
    }
    let name = family.name;
    drop(family);
    let weights = weights_of(name);
    let mut family = FAMILY.write().unwrap_or_else(PoisonError::into_inner);
    if family.name == name {
        family.weights = weights;
    }
    known(&family).unwrap_or(Font { weight, ..Font::with_name(name) })
}

pub fn regular() -> Font {
    cut(font::Weight::Normal)
}

pub fn medium() -> Font {
    cut(font::Weight::Medium)
}

pub fn semibold() -> Font {
    cut(font::Weight::Semibold)
}

/// The font of the big words of the launcher's own pages: blocks, unless another one is chosen
pub fn grand() -> Font {
    let own = FAMILY.read().unwrap_or_else(PoisonError::into_inner).name == "Poppins";
    let weight = font::Weight::Semibold;
    if own { Font { weight, ..Font::with_name("Pixelify Sans") } } else { cut(weight) }
}

/// Every text, so that another font reaches all of them at once
pub fn text<'a>(words: impl iced::widget::text::IntoFragment<'a>) -> Text<'a> {
    iced::widget::text(words).font(regular())
}

#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub page: Color,
    pub elevated: Color,
    pub component: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub danger: Color,
    /// How much of a page that comes in is there, for its pictures. The colors have it already
    pub alpha: f32,
    pub motion: bool,
    pub light: bool,
    /// Icons of pixels
    pub pixel: bool,
    pub round: f32,
}

impl Colors {
    pub fn of(look: &Look, motion: bool) -> Self {
        let palette = look.palette;
        let accent = argb(look.accent.unwrap_or(palette.accent));
        let on_accent = if luminance(accent) > 0.4 {
            Color::from_rgb8(0x11, 0x17, 0x1C)
        } else {
            Color::WHITE
        };
        let danger = if palette.light { 0xFFC2_2F2F } else { 0xFFFF_6B6B };
        Self {
            page: argb(palette.page),
            elevated: argb(palette.elevated),
            component: argb(palette.component),
            border: argb(palette.border),
            text: argb(palette.text),
            muted: argb(palette.muted),
            accent,
            on_accent,
            danger: argb(danger),
            alpha: 1.0,
            motion,
            light: palette.light,
            pixel: palette.pixel,
            round: look.round,
        }
    }

    /// The colors of the launcher's own pages: a camp at sunset, until a theme is chosen
    pub fn camp(look: &Look, motion: bool) -> Self {
        let own = Self::of(look, motion);
        let first = Look::default();
        if look.palette.id != first.palette.id || look.accent.is_some() {
            return own;
        }
        Self {
            page: argb(0xFF14_1C22),
            elevated: argb(0xFF14_1C22),
            component: argb(0xFF29_363F),
            border: argb(0x1AFF_FFFF),
            text: argb(0xFFFF_FFFF),
            muted: argb(0xFFC4_CED6),
            accent: argb(0xFFF2_A7C8),
            on_accent: argb(0xFF3A_1428),
            ..own
        }
    }

    /// The radius of a corner, as round as the theme has them
    pub fn corner(self, radius: f32) -> f32 {
        radius * self.round
    }

    /// The radius of something that is round, like a switch. Only square themes change it
    pub fn dot(self, radius: f32) -> f32 {
        if self.round == 0.0 { 0.0 } else { radius }
    }

    /// The same colors for something that is only partly there
    pub fn seen(self, alpha: f32) -> Self {
        let dim = |color| fade(color, alpha);
        Self {
            page: dim(self.page),
            elevated: dim(self.elevated),
            component: dim(self.component),
            border: dim(self.border),
            text: dim(self.text),
            muted: dim(self.muted),
            accent: dim(self.accent),
            on_accent: dim(self.on_accent),
            danger: dim(self.danger),
            alpha: self.alpha * alpha,
            ..self
        }
    }

    pub fn theme(self) -> Theme {
        Theme::custom(
            "Vision",
            iced::theme::Palette {
                background: self.page,
                text: self.text,
                primary: self.accent,
                success: self.accent,
                warning: self.danger,
                danger: self.danger,
            },
        )
    }
}

fn argb(color: u32) -> Color {
    let [a, r, g, b] = color.to_be_bytes();
    Color::from_rgba8(r, g, b, f32::from(a) / 255.0)
}

/// `#RRGGBB`, with or without the `#`
pub fn parse_hex(value: &str) -> Option<Color> {
    let digits = value.trim().trim_start_matches('#');
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let packed = u32::from_str_radix(digits, 16).ok()?;
    Some(Color::from_rgb8(
        (packed >> 16) as u8,
        (packed >> 8) as u8,
        packed as u8,
    ))
}

fn luminance(color: Color) -> f32 {
    let [r, g, b, _] = color.into_linear();
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

pub fn fade(color: Color, alpha: f32) -> Color {
    Color {
        a: color.a * alpha,
        ..color
    }
}

/// From `a` to `b`
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let mid = |a: f32, b: f32| a + (b - a) * t;
    Color {
        r: mid(a.r, b.r),
        g: mid(a.g, b.g),
        b: mid(a.b, b.b),
        a: mid(a.a, b.a),
    }
}

pub fn border(color: Color, radius: impl Into<Radius>) -> Border {
    Border {
        color,
        width: 1.0,
        radius: radius.into(),
    }
}

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Icon { $($name),* }
        impl Icon {
            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Self::$name => include_bytes!(concat!("../assets/icons/", $file, ".svg"))),*
                }
            }
        }
    };
}

icons! {
    Vision = "icon-logo", Rocket = "rocket-02", Maximize = "maximize-01", Eye = "eye",
    Folder = "folder", Code = "code-snippet-02", Database = "database-01", Brush = "brush-01",
    Sliders = "sliders-04", Users = "users-01", Layout = "layout-top", FilePlus = "file-plus-02",
    Wrap = "paragraph-wrap", FileX = "file-x-02", Paint = "paint-pour", Moon = "moon-01",
    Trash = "trash-01", Reset = "refresh-ccw-02", Globe = "globe-01",
    Settings = "settings-01",
    Alert = "alert-triangle", Check = "check-circle", Close = "x",
    Cube = "cube-01",
    Minimize = "v-minimize", Expand = "v-expand", WindowClose = "v-close", Bell = "v-bell",
    Back = "v-back", Search = "v-search",
    Play = "v-play", PlayFull = "v-play-full", Versions = "v-versions", Camera = "v-camera", Up = "v-up",
}

pub fn icon<'a>(c: Colors, icon: Icon, size: f32, color: Color) -> Element<'a, Message> {
    // The logo keeps its curves
    if c.pixel && icon != Icon::Vision {
        return image(in_pixels(icon, size, color))
            .width(size)
            .height(size)
            .filter_method(image::FilterMethod::Nearest)
            .opacity(color.a)
            .into();
    }
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(size)
        .height(size)
        // The tint's own alpha is ignored
        .opacity(color.a)
        .style(move |_, _| svg::Style {
            color: Some(Color { a: 1.0, ..color }),
        })
        .into()
}

type Drawn = HashMap<(Icon, u32, [u8; 3]), image::Handle>;

/// The icon in squares as big as a pixel of the screen that isn't scaled, or two for a big one
fn in_pixels(icon: Icon, size: f32, color: Color) -> image::Handle {
    static DRAWN: Mutex<Option<Drawn>> = Mutex::new(None);
    /// Looked at this many times finer than the squares
    const FINE: u32 = 4;
    let side = if size > 24.0 { size / 2.0 } else { size }.round() as u32;
    let [r, g, b, _] = color.into_rgba8();
    let mut drawn = DRAWN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = drawn.get_or_insert_default().entry((icon, side, [r, g, b]));
    known
        .or_insert_with(|| {
            let wide = side * FINE;
            let picture = resvg::usvg::Tree::from_data(icon.bytes(), &Default::default())
                .ok()
                .zip(resvg::tiny_skia::Pixmap::new(wide, wide))
                .map(|(tree, mut picture)| {
                    let scale = wide as f32 / tree.size().width().max(tree.size().height());
                    let scale = resvg::tiny_skia::Transform::from_scale(scale, scale);
                    resvg::render(&tree, scale, &mut picture.as_mut());
                    picture
                });
            let covered = |x: u32, y: u32| {
                let Some(picture) = &picture else { return 0 };
                (0..FINE * FINE)
                    .filter_map(|at| picture.pixel(x * FINE + at % FINE, y * FINE + at / FINE))
                    .map(|pixel| u32::from(pixel.alpha()))
                    .sum::<u32>()
                    / (FINE * FINE)
            };
            let pixels: Vec<u8> = (0..side * side)
                .flat_map(|at| {
                    let on = covered(at % side, at / side) >= 102;
                    [r, g, b, if on { 255 } else { 0 }]
                })
                .collect();
            image::Handle::from_rgba(side, side, pixels)
        })
        .clone()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Danger,
    Ghost,
}

pub fn button_style(c: Colors, kind: Kind, status: button::Status) -> button::Style {
    let (fill, ink) = match kind {
        Kind::Primary => (c.accent, c.on_accent),
        Kind::Secondary => (c.component, c.text),
        Kind::Danger => (fade(c.danger, 0.16), c.danger),
        Kind::Ghost => (Color::TRANSPARENT, c.text),
    };
    let (fill, ink) = match status {
        button::Status::Active => (fill, ink),
        button::Status::Hovered if kind == Kind::Ghost => (c.component, ink),
        button::Status::Hovered => (fade(fill, 0.85), ink),
        button::Status::Pressed if kind == Kind::Ghost => (fade(c.component, 0.7), ink),
        button::Status::Pressed => (fade(fill, 0.7), ink),
        button::Status::Disabled => (fade(fill, 0.4), fade(ink, 0.5)),
    };
    button::Style {
        background: Some(Background::Color(fill)),
        text_color: ink,
        border: Border {
            radius: c.corner(8.0).into(),
            width: 1.0,
            color: if kind == Kind::Secondary { c.border } else { Color::TRANSPARENT },
        },
        ..button::Style::default()
    }
}

/// A small text button. `None` disables it
pub fn action<'a>(
    c: Colors,
    label: impl iced::widget::text::IntoFragment<'a>,
    kind: Kind,
    message: Option<Message>,
) -> Element<'a, Message> {
    button(text(label).size(13).font(medium()))
        .padding([8, 14])
        .on_press_maybe(message)
        .style(move |_, status| button_style(c, kind, status))
        .into()
}

pub fn icon_button<'a>(c: Colors, image: Icon, message: Option<Message>) -> Element<'a, Message> {
    let color = if message.is_some() {
        c.muted
    } else {
        fade(c.muted, 0.35)
    };
    button(icon(c, image, 15.0, color))
        .padding(8)
        .on_press_maybe(message)
        .style(move |_, status| button_style(c, Kind::Ghost, status))
        .into()
}

pub fn card(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.elevated.into()),
        border: Border {
            radius: c.corner(12.0).into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

pub fn notice<'a>(c: Colors, message: &'a str, color: Color) -> Element<'a, Message> {
    container(
        iced::widget::row![
            icon(c, Icon::Alert, 18.0, color),
            text(message).size(13).color(c.text).width(Length::Fill),
            icon_button(c, Icon::Close, Some(Message::DismissError)),
        ]
        .spacing(12)
        .align_y(iced::Center),
    )
    .padding(Padding::from([8, 14]))
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(fade(color, 0.12).into()),
        border: border(fade(color, 0.5), c.corner(12.0)),
        ..container::Style::default()
    })
    .into()
}

pub fn input<'a>(
    c: Colors,
    placeholder: &str,
    value: &str,
    width: impl Into<Length>,
    on_input: impl Fn(String) -> Message + 'a,
) -> text_input::TextInput<'a, Message> {
    text_input(placeholder, value)
        .on_input(on_input)
        .size(13)
        .font(regular())
        .padding([8, 12])
        .width(width)
        .style(move |_, status| text_input::Style {
            background: c.component.into(),
            border: border(
                match status {
                    text_input::Status::Focused { .. } => c.accent,
                    _ => c.border,
                },
                c.corner(8.0),
            ),
            icon: c.muted,
            placeholder: c.muted,
            value: c.text,
            selection: fade(c.accent, 0.4),
        })
}

/// A field with a magnifying glass that filters what the page lists
pub fn search_input<'a>(
    c: Colors,
    placeholder: &str,
    value: &str,
    width: impl Into<Length>,
) -> Element<'a, Message> {
    let field = input(c, placeholder, value, Length::Fill, Message::Search)
        .padding(Padding::from([8, 12]).left(34));
    let glass = container(icon(c, Icon::Search, 15.0, c.muted))
        .padding(Padding::ZERO.left(11))
        .center_y(Length::Fill);
    iced::widget::stack![field, glass].width(width).into()
}

pub fn toggle<'a>(
    c: Colors,
    on: bool,
    change: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    motion::switch(c, on, toggler(on).size(22).on_toggle(change))
}

pub fn dropdown<'a, T: ToString + PartialEq + Clone + 'a>(
    c: Colors,
    options: &'a [T],
    selected: T,
    change: impl Fn(T) -> Message + 'a,
) -> Element<'a, Message> {
    pick_list(options, Some(selected), change)
        .width(220)
        .padding([8, 12])
        .text_size(13)
        .font(regular())
        .style(move |_, status| pick_list::Style {
            text_color: c.text,
            placeholder_color: c.muted,
            handle_color: c.muted,
            background: c.component.into(),
            border: border(
                match status {
                    pick_list::Status::Opened { .. } => c.accent,
                    _ => c.border,
                },
                c.corner(8.0),
            ),
        })
        .menu_style(move |_| iced::overlay::menu::Style {
            background: c.component.into(),
            border: border(c.border, c.corner(8.0)),
            text_color: c.text,
            selected_text_color: c.on_accent,
            selected_background: c.accent.into(),
            shadow: iced::Shadow::default(),
        })
        .into()
}

/// A few choices side by side: what each says, whether it is the one, and what picks it
pub fn segments<'a>(
    c: Colors,
    choices: impl Iterator<Item = (&'a str, bool, Message)>,
) -> Element<'a, Message> {
    let mut all = iced::widget::row![].spacing(2);
    for (label, on, message) in choices {
        let ink = if on { c.on_accent } else { c.text };
        all = all.push(
            button(text(label).size(13).font(medium()).color(ink))
                .padding([7, 13])
                .on_press(message)
                .style(move |_, status| button::Style {
                    background: match status {
                        _ if on => Some(c.accent.into()),
                        button::Status::Hovered | button::Status::Pressed => Some(fade(c.text, 0.08).into()),
                        _ => None,
                    },
                    border: Border::default().rounded(c.corner(7.0)),
                    ..button::Style::default()
                }),
        );
    }
    container(all)
        .padding(3)
        .style(move |_| container::Style {
            background: Some(c.component.into()),
            border: border(c.border, c.corner(10.0)),
            ..container::Style::default()
        })
        .into()
}

pub fn slide<'a>(
    c: Colors,
    range: std::ops::RangeInclusive<f32>,
    value: f32,
    step: f32,
    width: impl Into<Length>,
    change: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    use iced::widget::slider;
    slider(range, value, change)
        .step(step)
        .width(width)
        .style(move |_, _| slider::Style {
            rail: slider::Rail {
                backgrounds: (c.accent.into(), c.component.into()),
                width: 5.0,
                border: Border::default().rounded(c.corner(3.0)),
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 8.0 },
                background: c.text.into(),
                border_width: 0.0,
                border_color: Color::TRANSPARENT,
            },
        })
        .into()
}

pub fn bar<'a>(c: Colors, track: Color, fraction: f32) -> Element<'a, Message> {
    motion::bar(c, fraction, track, c.accent, space().width(Length::Fill).height(6))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_six_digit_colors_parse() {
        assert_eq!(parse_hex("#2B4BFF"), Some(Color::from_rgb8(0x2B, 0x4B, 0xFF)));
        assert_eq!(parse_hex("2b4bff"), Some(Color::from_rgb8(0x2B, 0x4B, 0xFF)));
        for bad in ["", "#fff", "#GGGGGG", "+12345", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
