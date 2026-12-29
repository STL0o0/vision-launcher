use iced::widget::{button, column, container, row, space, text};
use iced::{Border, Center, Color, Element, Fill, Padding};
use vision_events::LaunchStage;

use crate::chrome::{SIDE, picture_card};
use crate::ui::{Icon, Kind, MEDIUM, SEMIBOLD, bar, button_style, fade, icon, notice};
use crate::{App, Message, Page, Tab, art};

const INK: Color = Color::from_rgb8(0xE3, 0xE7, 0xFF);
const SOFT: Color = Color::from_rgba8(0xE3, 0xE7, 0xFF, 0.72);

pub fn game_title() -> String {
    vision_engine::horizon::minecraft_version()
        .map_or_else(|| "Minecraft".to_owned(), |version| format!("{version} Vision"))
}

/// Starts what is chosen, or leads to signing in when nobody is
pub fn launch_button(app: &App, wide: bool) -> Element<'_, Message> {
    let c = app.colors();
    let (label, message) = match (app.stage, app.active_account()) {
        (Some(LaunchStage::Running), _) => ("Playing", None),
        (Some(_), _) => ("Starting…", None),
        (None, _) if app.updating => ("Updating…", None),
        (None, Some(account)) if !account.needs_sign_in() => ("Launch", Some(Message::Play)),
        (None, _) => (
            "Sign in to play",
            Some(Message::Open(Page::Settings(Tab::Accounts))),
        ),
    };
    let label = text(label).size(16).font(MEDIUM);
    button(if wide { label.width(Fill).align_x(Center) } else { label })
        .padding([9, 24])
        .on_press_maybe(message)
        .style(move |_, status| button_style(c, Kind::Primary, status))
        .into()
}

/// How far a launch is, or `None` while there is nothing to say
pub fn progress(app: &App, ink: Color) -> Option<Element<'_, Message>> {
    let note = |words| Some(text(words).size(13).color(fade(ink, 0.75)).into());
    match (&app.step, app.stage) {
        (Some(step), Some(_)) => Some(
            column![
                row![
                    text(&step.label).size(13).font(MEDIUM).color(ink).width(Fill),
                    text(format!("{:.0}%", step.fraction * 100.0))
                        .size(13)
                        .color(fade(ink, 0.75)),
                ],
                bar(fade(ink, 0.2), app.colors().accent, step.fraction),
            ]
            .spacing(8)
            .into(),
        ),
        (_, Some(LaunchStage::Running)) => note("The game is running."),
        (_, Some(_)) => note("Checking your account and game files…"),
        (_, None) if vision_engine::horizon::installed_build().is_none() => {
            note("The first launch downloads Minecraft and the game engine.")
        }
        _ => None,
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    let world = app.picked();
    let title = world.map_or_else(game_title, |world| world.name.clone());
    let about = world.map_or_else(
        || "Vision · Every world and server".to_owned(),
        |world| format!("{} · {}", world.mode.label(), world.version),
    );
    let tune = button(icon(Icon::Tune, 20.0, INK))
        .padding(10)
        .on_press(Message::Open(Page::Settings(Tab::Minecraft)))
        .style(move |_, status| button_style(c, Kind::Ghost, status));
    let mut play = row![launch_button(app, false), tune].spacing(10).align_y(Center);
    if let Some(progress) = progress(app, INK) {
        play = play.push(container(progress).width(340));
    }

    // Three cards share the whole width; fewer keep their shape instead of growing over it
    let width = if app.worlds.len() < 2 { 315.into() } else { Fill };
    let shaped = |card| container(card).width(width);
    let mut cards = row![shaped(picture_card(
        c,
        art::game(),
        text(game_title()).size(27).font(SEMIBOLD).color(INK).into(),
        210.0,
        world.is_none(),
        Message::Pick(None),
    ))]
    .spacing(22);
    for world in app.worlds.iter().take(2) {
        cards = cards.push(shaped(picture_card(
            c,
            art::world(&world.folder),
            text(&world.name)
                .size(27)
                .font(SEMIBOLD)
                .color(INK)
                .wrapping(text::Wrapping::None)
                .into(),
            210.0,
            app.pick.as_ref() == Some(&world.folder),
            Message::Pick(Some(world.folder.clone())),
        )));
    }
    cards = cards.push(
        button(container(icon(Icon::Grid, 44.0, INK)).center(Fill))
            .width(97)
            .height(210)
            .on_press(Message::Open(Page::Worlds))
            .style(|_, status| button::Style {
                background: Some(
                    fade(
                        Color::WHITE,
                        if status == button::Status::Hovered { 0.3 } else { 0.18 },
                    )
                    .into(),
                ),
                border: Border {
                    color: fade(Color::WHITE, 0.14),
                    width: 1.0,
                    radius: 14.0.into(),
                },
                ..button::Style::default()
            }),
    );

    let mut page = column![].spacing(0);
    if let Some(error) = &app.error {
        page = page.push(notice(c, error, c.danger));
    }
    page.push(space::vertical())
        .push(text(title).size(56).font(SEMIBOLD).color(INK))
        .push(text(about).size(15).font(SEMIBOLD).color(SOFT))
        .push(space().height(14))
        .push(play)
        .push(space::vertical())
        .push(cards)
        .padding(Padding::from([0.0, SIDE + 7.0]).bottom(47))
        .into()
}
