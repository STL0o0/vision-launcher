//! Colors, type and the few widgets every screen shares
use iced::border::Radius;
use iced::widget::{button, container, pick_list, space, svg, text, text_input, toggler};
use iced::{Background, Border, Color, Element, Font, Length, Padding, Theme, font};
use vision_engine::settings::{Mode, Settings};

use crate::{Message, motion};

pub const REGULAR: Font = Font::with_name("Poppins");
pub const MEDIUM: Font = Font {
    weight: font::Weight::Medium,
    ..REGULAR
};
pub const SEMIBOLD: Font = Font {
    weight: font::Weight::Semibold,
    ..REGULAR
};

pub const DEFAULT_ACCENT: Color = Color::from_rgb8(0x2B, 0x4B, 0xFF);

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
}

impl Colors {
    pub fn of(settings: &Settings) -> Self {
        let accent = parse_hex(&settings.accent).unwrap_or(DEFAULT_ACCENT);
        let on_accent = if luminance(accent) > 0.4 {
            Color::from_rgb8(0x11, 0x17, 0x1C)
        } else {
            Color::WHITE
        };
        let motion = settings.animations;
        match settings.mode {
            Mode::Dark => Self {
                page: Color::from_rgb8(0x11, 0x17, 0x1C),
                elevated: Color::from_rgb8(0x17, 0x1F, 0x26),
                component: Color::from_rgb8(0x20, 0x2A, 0x33),
                border: Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.10),
                text: Color::from_rgb8(0xE3, 0xE7, 0xFF),
                muted: Color::from_rgb8(0x93, 0x98, 0xA8),
                accent,
                on_accent,
                danger: Color::from_rgb8(0xFF, 0x6B, 0x6B),
                alpha: 1.0,
                motion,
            },
            Mode::Light => Self {
                page: Color::from_rgb8(0xF3, 0xF5, 0xF9),
                elevated: Color::WHITE,
                component: Color::from_rgb8(0xE6, 0xEA, 0xF1),
                border: Color::from_rgba8(0x11, 0x17, 0x1C, 0.14),
                text: Color::from_rgb8(0x17, 0x1C, 0x2B),
                muted: Color::from_rgb8(0x59, 0x60, 0x70),
                accent,
                on_accent,
                danger: Color::from_rgb8(0xC2, 0x2F, 0x2F),
                alpha: 1.0,
                motion,
            },
        }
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
            motion: self.motion,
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
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    Back = "v-back", Search = "v-search", Tune = "v-tune", Grid = "v-grid",
}

pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> svg::Svg<'a> {
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(size)
        .height(size)
        // The tint's own alpha is ignored
        .opacity(color.a)
        .style(move |_, _| svg::Style {
            color: Some(Color { a: 1.0, ..color }),
        })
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
            radius: 8.0.into(),
            width: 1.0,
            color: if kind == Kind::Secondary { c.border } else { Color::TRANSPARENT },
        },
        ..button::Style::default()
    }
}

/// A small text button. `None` disables it
pub fn action<'a>(
    c: Colors,
    label: impl text::IntoFragment<'a>,
    kind: Kind,
    message: Option<Message>,
) -> Element<'a, Message> {
    button(text(label).size(13).font(MEDIUM))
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
    button(icon(image, 15.0, color))
        .padding(8)
        .on_press_maybe(message)
        .style(move |_, status| button_style(c, Kind::Ghost, status))
        .into()
}

pub fn card(c: Colors) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(c.elevated.into()),
        border: Border {
            radius: 12.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

pub fn notice<'a>(c: Colors, message: &'a str, color: Color) -> Element<'a, Message> {
    container(
        iced::widget::row![
            icon(Icon::Alert, 18.0, color),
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
        border: border(fade(color, 0.5), 12.0),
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
        .padding([8, 12])
        .width(width)
        .style(move |_, status| text_input::Style {
            background: c.component.into(),
            border: border(
                match status {
                    text_input::Status::Focused { .. } => c.accent,
                    _ => c.border,
                },
                8.0,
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
    let glass = container(icon(Icon::Search, 15.0, c.muted))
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
                8.0,
            ),
        })
        .menu_style(move |_| iced::overlay::menu::Style {
            background: c.component.into(),
            border: border(c.border, 8.0),
            text_color: c.text,
            selected_text_color: c.on_accent,
            selected_background: c.accent.into(),
            shadow: iced::Shadow::default(),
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
        assert_eq!(parse_hex("#2B4BFF"), Some(DEFAULT_ACCENT));
        assert_eq!(parse_hex("2b4bff"), Some(DEFAULT_ACCENT));
        for bad in ["", "#fff", "#GGGGGG", "+12345", "ééé"] {
            assert_eq!(parse_hex(bad), None, "{bad}");
        }
    }
}
