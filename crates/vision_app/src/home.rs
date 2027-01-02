use iced::font::Weight;
use iced::widget::text::{LineHeight, Wrapping};
use iced::widget::{
    button, column, container, opaque, responsive, row, scrollable, space, stack,
};
use iced::{Border, Bottom, Center, Color, Element, Fill, Padding};
use vision_engine::versions;
use vision_events::LaunchStage;

use crate::chrome::{FOOT, SIDE, panel_style};
use crate::ui::{
    text, Icon, Kind, medium, bar, border, button_style, fade, grand, icon, mix, notice, cut,
};
use crate::ui::Colors;
use crate::{App, Message, Page, Tab, motion, pages};

/// "Horizon, 30 December 2026"
fn horizon_title(tag: &str) -> String {
    format!("Horizon, {}", versions::date(tag).unwrap_or_else(|| tag.to_owned()))
}

/// The version that is chosen
pub fn version_title(app: &App) -> String {
    app.horizon().map_or_else(|| "Vision, newest".to_owned(), horizon_title)
}

/// The Minecraft version it plays, once that is known
pub fn minecraft(app: &App) -> Option<String> {
    let vision = || app.last_vision.clone();
    let horizon = |_| Some(app.settings.version_minecraft.clone()).filter(|v| !v.is_empty());
    app.horizon().map_or_else(vision, horizon)
}

fn minecraft_words(version: Option<&str>) -> String {
    version.map_or_else(|| "Not installed yet".to_owned(), |version| format!("Minecraft {version}"))
}

/// What Play does when no world is chosen
fn start_words(app: &App) -> (&'static str, &'static str) {
    if app.horizon().is_some() { ("Horizon", "Opens the main menu") } else { ("Vision", "Opens your lobby") }
}

/// What Play starts, and what it says while it can't
fn launch_state(app: &App) -> (&'static str, Option<Message>) {
    match (app.stage, app.active_account()) {
        (Some(_), _) => ("Starting…", None),
        (None, _) if app.updating => ("Updating…", None),
        (None, _) if !app.games.is_empty() && !app.settings.many_games => ("Show game", Some(Message::Play)),
        (None, Some(account)) if !account.needs_sign_in() => ("Play", Some(Message::Play)),
        (None, _) => (
            "Sign in to play",
            Some(Message::Open(Page::Settings(Tab::Accounts))),
        ),
    }
}

/// Starts what is chosen, or leads to signing in when nobody is
pub fn launch_button(app: &App, c: Colors, wide: bool) -> Element<'_, Message> {
    let (label, message) = launch_state(app);
    let ready = message.is_some();
    let label = text(label).size(16).font(medium());
    let button = button(if wide { label.width(Fill).align_x(Center) } else { label })
        .padding([9, 24])
        .on_press_maybe(message)
        .style(move |_, status| button_style(c, Kind::Primary, status));
    motion::grow(Colors { motion: c.motion && ready, ..c }, button)
}

/// How far a launch is, or `None` while there is nothing to say
pub fn progress(app: &App, c: Colors, ink: Color) -> Option<Element<'_, Message>> {
    let note = |words| Some(text(words).size(13).color(fade(ink, 0.75)).into());
    match (&app.step, app.stage) {
        (Some(step), Some(_)) => Some(
            column![
                row![
                    text(&step.label).size(13).font(medium()).color(ink).width(Fill),
                    text(format!("{:.0}%", step.fraction * 100.0))
                        .size(13)
                        .color(fade(ink, 0.75)),
                ],
                bar(c, fade(ink, 0.2), step.fraction),
            ]
            .spacing(8)
            .into(),
        ),
        (_, Some(LaunchStage::Launching)) => note("The game is opening…"),
        (_, Some(_)) => note("Checking your account and game files…"),
        (_, None) if app.games.len() == 1 => note("The game is open."),
        (_, None) if !app.games.is_empty() => {
            Some(text(format!("{} games are open.", app.games.len())).size(13).color(fade(ink, 0.75)).into())
        }
        (_, None) if vision_engine::horizon::installed_build().is_none() => {
            note("The first launch downloads Minecraft and the game engine.")
        }
        _ => None,
    }
}

/// The big button of the front page
fn play(app: &App, c: Colors) -> Element<'_, Message> {
    let (label, message) = launch_state(app);
    let ready = message.is_some();
    let ink = if ready { c.on_accent } else { fade(c.text, 0.6) };
    let mut words = row![].spacing(12).align_y(Center);
    if label == "Play" {
        words = words.push(icon(c, Icon::PlayFull, 22.0, ink));
    }
    let words = words.push(text(label).size(20).font(cut(Weight::Semibold)).color(ink));
    let button = button(container(words).center_y(Fill))
        .padding(Padding::from([0, 34]).right(if label == "Play" { 44.0 } else { 34.0 }))
        .height(62)
        .on_press_maybe(message)
        .style(move |_, status| button::Style {
            background: Some(
                match status {
                    _ if !ready => c.elevated,
                    button::Status::Hovered => mix(c.accent, Color { a: c.alpha, ..Color::WHITE }, 0.22),
                    button::Status::Pressed => mix(c.accent, c.page, 0.15),
                    _ => c.accent,
                }
                .into(),
            ),
            border: Border::default().rounded(c.corner(14.0)),
            ..button::Style::default()
        });
    motion::grow(Colors { motion: c.motion && ready, ..c }, button)
}

/// Stops a start that still gets its files, so that nobody is stuck with it
fn cancel(app: &App, c: Colors) -> Element<'_, Message> {
    if !matches!(app.stage, Some(LaunchStage::Checking | LaunchStage::Downloading)) {
        return space().into();
    }
    button(container(text("Cancel").size(15).font(cut(Weight::Medium)).color(c.text)).center_y(Fill))
        .padding([0, 20])
        .height(62)
        .on_press(Message::Cancel)
        .style(move |_, status| panel_style(c, 14.0, status))
        .into()
}

/// What to do about a game that did not start or crashed
fn after_failing<'a>(c: Colors, id: i64) -> Element<'a, Message> {
    use crate::ui::{Kind, action};
    let buttons = row![
        action(c, "Retry", Kind::Primary, Some(Message::Play)),
        action(c, "View in Console", Kind::Secondary, Some(Message::Console(Some(id)))),
        action(c, "Crash report", Kind::Secondary, Some(Message::Report(Some(id)))),
        action(c, "Get help on Discord", Kind::Secondary, Some(Message::Discord)),
    ]
    .spacing(8);
    container(buttons).padding(Padding::ZERO.left(4).bottom(2)).into()
}

/// The version beside Play, which opens the others
fn version_button(app: &App, c: Colors) -> Element<'_, Message> {
    let words = column![
        text(version_title(app)).size(16).font(cut(Weight::Semibold)).color(c.text),
        text(minecraft_words(minecraft(app).as_deref()))
            .size(13)
            .font(cut(Weight::Normal))
            .color(c.muted),
    ]
    .spacing(3);
    let content = row![words, icon(c, Icon::Up, 20.0, c.text)].spacing(18).align_y(Center);
    button(container(content).center_y(Fill))
        .padding([0, 20])
        .height(62)
        .on_press_maybe((!app.playing()).then_some(Message::ToggleVersions))
        .style(move |_, status| panel_style(c, 14.0, status))
        .into()
}

/// One of the versions there are: its tag, name, Minecraft version, and what is at its end
fn version_row<'a>(
    c: Colors,
    on: bool,
    title: String,
    about: String,
    (state, lit): (String, bool),
    message: Message,
) -> Element<'a, Message> {
    let mark = container(space().width(14).height(14)).style(move |_| container::Style {
        background: on.then(|| c.accent.into()),
        border: Border {
            color: if on { c.accent } else { fade(c.muted, 0.7) },
            width: 2.0,
            radius: c.corner(4.0).into(),
        },
        ..container::Style::default()
    });
    let words = column![
        text(title).size(16).font(cut(Weight::Semibold)).color(c.text),
        text(about).size(13).font(cut(Weight::Normal)).color(c.muted),
    ]
    .spacing(3)
    .width(Fill);
    let state = text(state)
        .size(13)
        .font(cut(Weight::Medium))
        .color(if lit { c.accent } else { c.muted });
    button(row![mark, words, state].spacing(20).align_y(Center))
        .padding([11, 14])
        .width(Fill)
        .on_press(message)
        .style(move |_, status| button::Style {
            background: match status {
                _ if on => Some(c.component.into()),
                button::Status::Hovered | button::Status::Pressed => {
                    Some(fade(c.component, 0.6).into())
                }
                _ => None,
            },
            border: Border::default().rounded(c.corner(12.0)),
            ..button::Style::default()
        })
        .into()
}

/// Vision and every build of Horizon
pub fn version_rows(app: &App, c: Colors) -> Element<'_, Message> {
    let installed = |there: bool, size: u64| {
        if there {
            ("Installed".to_owned(), false)
        } else if size == 0 {
            ("Download".to_owned(), true)
        } else {
            (format!("Download, {} MB", size.div_ceil(1_000_000)), true)
        }
    };
    let mut list = column![version_row(
        c,
        app.horizon().is_none(),
        "Vision, newest".to_owned(),
        minecraft_words(app.last_vision.as_deref()),
        installed(app.vision_there, 0),
        Message::UseVersion(None),
    )]
    .spacing(4);
    for version in &app.versions {
        let minecraft = Some(version.minecraft.as_str()).filter(|minecraft| !minecraft.is_empty());
        list = list.push(version_row(
            c,
            app.horizon() == Some(&version.tag),
            horizon_title(&version.tag),
            minecraft_words(minecraft),
            installed(version.installed, version.size),
            Message::UseVersion(Some(version.tag.clone())),
        ));
    }
    if app.versions.is_empty() {
        let words = "The versions of Horizon show up here once you are online.";
        list = list.push(
            container(text(words).size(13).font(cut(Weight::Normal)).color(c.muted)).padding(14),
        );
    }
    list.into()
}

pub const ABOUT_VERSIONS: &str = "Horizon versions open with Horizon's own menus and keep their own \
     worlds. The camp lobby and Vision's mods need the Vision version.";

/// The versions over the front page
fn picker(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    let panel = Color { a: 1.0, ..mix(c.elevated, c.component, 0.42) };
    responsive(move |size| {
        let close = button(icon(c, Icon::WindowClose, 20.0, c.text))
            .padding(12)
            .on_press(Message::ToggleVersions)
            .style(move |_, status| button_style(c, Kind::Ghost, status));
        let head = row![
            text("Pick a version").size(24).font(grand()).color(c.text).width(Fill),
            close,
        ]
        .align_y(Center);
        let most = (size.height - FOOT - 76.0 - 190.0).clamp(120.0, 330.0);
        let rows = container(version_rows(app, c)).padding(Padding::ZERO.right(10));
        let sheet = column![
            head,
            container(scrollable(rows)).max_height(most),
            text(ABOUT_VERSIONS)
                .size(13)
                .font(cut(Weight::Normal))
                .line_height(LineHeight::Relative(1.5))
                .color(c.muted),
        ]
        .spacing(12);
        let sheet = container(sheet).padding(20).width(560).style(move |_| container::Style {
            background: Some(panel.into()),
            border: border(c.border, c.corner(20.0)),
            shadow: iced::Shadow {
                color: fade(Color::BLACK, 0.5),
                offset: iced::Vector::new(0.0, 24.0),
                blur_radius: 60.0,
            },
            ..container::Style::default()
        });
        container(opaque(sheet))
            .align_y(Bottom)
            .padding(Padding::ZERO.left(SIDE).bottom(FOOT + 76.0))
            .width(Fill)
            .height(Fill)
            .into()
    })
    .into()
}

/// A world's name in blocks, with a hard shadow
fn title<'a>(name: String, size: f32, ink: Color, under: Color) -> Element<'a, Message> {
    let deep = (size / 15.0).round();
    let words = move |color| {
        text(name.clone())
            .size(size)
            .font(grand())
            .line_height(LineHeight::Relative(1.0))
            .wrapping(Wrapping::WordOrGlyph)
            .color(color)
    };
    stack![
        container(words(under)).padding(Padding::ZERO.top(deep).left(deep)),
        container(words(ink)).padding(Padding::ZERO.bottom(deep).right(deep)),
    ]
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    // The words change with the world, the rest only comes in with the page
    let words = if app.coming.page == motion::Cue::Rest { app.coming.scene } else { app.coming.page };
    let (c, seen) = app.coming(words, 0);
    let (page, _) = app.coming(app.coming.page, 1);
    // On the picture white is read in every theme
    let ink = if c.light { fade(Color::WHITE, seen) } else { c.text };
    let (start, opens) = start_words(app);
    let world = app.picked();
    let title = world.map_or_else(|| start.to_owned(), |world| world.name.clone());
    let about = world.map_or_else(
        || opens.to_owned(),
        |world| match pages::ago(world.last_played).as_str() {
            "Never" => world.mode.label().to_owned(),
            ago => format!("{}, last played {}", world.mode.label(), ago.to_lowercase()),
        },
    );
    // A long name still has room for all of it
    let size = match title.chars().count() {
        0..=14 => 74.0,
        15..=22 => 56.0,
        _ => 40.0,
    };
    let cream = fade(Color::from_rgb8(0xFF, 0xF3, 0xE2), seen);
    let shadow = Color { a: seen, ..mix(c.accent, Color::from_rgb8(0x12, 0x08, 0x10), 0.62) };
    let mut left = column![
        self::title(title, size, cream, shadow),
        text(about).size(16).font(cut(Weight::Normal)).color(ink),
    ]
    .spacing(10);
    if let Some(progress) = progress(app, page, if c.light { Color::WHITE } else { page.text }) {
        left = left.push(container(progress).width(480).padding(Padding::ZERO.top(4)));
    }
    let left = left
        .push(space().height(4))
        .push(row![play(app, page), version_button(app, page), cancel(app, page)].spacing(10));

    let mut front = column![];
    if let Some(error) = &app.error {
        // On a panel of its own: the picture behind it may be as bright as the words
        let c = app.colors();
        let mut said = column![notice(c, error, c.danger)].spacing(10);
        if let Some(id) = app.failed {
            said = said.push(after_failing(c, id));
        }
        front = front.push(container(said).padding(10).max_width(760).style(move |_| container::Style {
            background: Some(c.elevated.into()),
            border: border(c.border, c.corner(16.0)),
            ..container::Style::default()
        }));
    }
    let front = front
        .push(space::vertical())
        .push(motion::rise(c, seen, left))
        .padding(Padding::from([0.0, SIDE]).bottom(FOOT));
    if app.picking {
        return stack![front, picker(app)].into();
    }
    front.into()
}
