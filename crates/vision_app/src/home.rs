use iced::gradient::Linear;
use iced::widget::{button, column, container, row, space, text};
use iced::{Border, Center, Color, Element, Fill, Radians};
use vision_events::LaunchStage;

use crate::ui::{Icon, Kind, MEDIUM, SEMIBOLD, action, bar, button_style, fade, icon};
use crate::{App, Folder, Message, Page, Tab};

const INK: Color = Color::WHITE;
const SOFT: Color = Color::from_rgba8(0xFF, 0xFF, 0xFF, 0.78);

pub fn view(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    let account = app.active_account();
    let title = vision_engine::horizon::minecraft_version()
        .map_or_else(|| "Minecraft".to_owned(), |version| format!("Minecraft {version}"));

    let (label, message) = match (app.stage, account) {
        (Some(LaunchStage::Running), _) => ("Playing", None),
        (Some(_), _) => ("Starting…", None),
        (None, Some(account)) if !account.needs_sign_in() => ("Play", Some(Message::Play)),
        (None, _) => (
            "Sign in to play",
            Some(Message::Open(Page::Settings(Tab::Accounts))),
        ),
    };
    let ink = fade(c.on_accent, if message.is_some() { 1.0 } else { 0.5 });
    let play = button(
        row![
            icon(Icon::Play, 18.0, ink),
            text(label).size(17).font(SEMIBOLD)
        ]
        .spacing(10)
        .align_y(Center),
    )
    .padding([14, 28])
    .on_press_maybe(message)
    .style(move |_, status| button_style(c, Kind::Primary, status));

    let status: Element<'_, Message> = match (&app.step, app.stage) {
        (Some(step), Some(_)) => column![
            row![
                text(&step.label).size(13).font(MEDIUM).color(INK),
                space::horizontal(),
                text(format!("{:.0}%", step.fraction * 100.0))
                    .size(13)
                    .color(SOFT),
            ],
            bar(Color::from_rgba8(255, 255, 255, 0.2), INK, step.fraction),
        ]
        .spacing(8)
        .width(360)
        .into(),
        (_, Some(LaunchStage::Running)) => note("The game is running."),
        (_, Some(_)) => note("Checking your account and game files…"),
        (_, None) if vision_engine::horizon::installed_build().is_none() => {
            note("The first launch downloads Minecraft and Horizon, then prepares them.")
        }
        (_, None) => note("Ready to play."),
    };

    let hero = container(column![
        icon(Icon::Vision, 56.0, INK),
        space::vertical(),
        text(title)
            .size(46)
            .font(SEMIBOLD)
            .color(INK),
        text("Running on Horizon, the Rust engine")
            .size(16)
            .color(SOFT),
        space().height(24),
        row![play, status].spacing(24).align_y(Center),
    ])
    .padding(40)
    .width(Fill)
    .height(Fill)
    .style(|_| container::Style {
        // Night to dawn, like Vision's title screen in the game
        background: Some(
            Linear::new(Radians(2.7))
                .add_stop(0.0, Color::from_rgb8(0x0B, 0x10, 0x2B))
                .add_stop(0.5, Color::from_rgb8(0x2A, 0x2B, 0x6B))
                .add_stop(0.82, Color::from_rgb8(0x8A, 0x45, 0x7C))
                .add_stop(1.0, Color::from_rgb8(0xC9, 0x6A, 0x5B))
                .into(),
        ),
        border: Border {
            radius: 16.0.into(),
            ..Border::default()
        },
        ..container::Style::default()
    });

    column![
        hero,
        row![
            action(
                c,
                "Open game folder",
                Kind::Secondary,
                Some(Message::OpenFolder(Folder::Game))
            ),
            action(
                c,
                "Open game log",
                Kind::Secondary,
                app.has_log.then_some(Message::OpenFolder(Folder::Log))
            ),
        ]
        .spacing(8),
    ]
    .spacing(16)
    .into()
}

fn note(message: &str) -> Element<'_, Message> {
    text(message).size(13).color(SOFT).into()
}
