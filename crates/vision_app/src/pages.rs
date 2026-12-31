//! Versions, Worlds and Screenshots: a grid of cards, and what is chosen beside it
use std::time::{SystemTime, UNIX_EPOCH};

use iced::widget::{button, column, container, grid, image, row, scrollable, space, stack};
use iced::{Border, Center, Color, ContentFit, Element, Fill, Padding};
use vision_engine::worlds::{GameMode, World};

use crate::chrome::{DOCK, empty, picture_card};
use crate::ui::{
    text, Colors, Icon, Kind, medium, regular, semibold, border, button_style, fade, grand, icon, notice, search_input,
};
use crate::{App, Folder, Message, Page, Tab, WorldFilter, art, home, motion};

const INK: Color = Color::WHITE;

/// "3 days ago", from milliseconds since 1970
pub fn ago(then: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |now| i64::try_from(now.as_millis()).unwrap_or(i64::MAX));
    if then <= 0 {
        return "Never".to_owned();
    }
    let minutes = now.saturating_sub(then) / 60_000;
    let words = |count: i64, unit: &str| {
        format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" })
    };
    match minutes {
        ..1 => "Just now".to_owned(),
        1..60 => words(minutes, "minute"),
        60..1440 => words(minutes / 60, "hour"),
        1440..43_200 => words(minutes / 1440, "day"),
        43_200..525_600 => words(minutes / 43_200, "month"),
        _ => words(minutes / 525_600, "year"),
    }
}

/// Everything under the bar, with an error over it if there is one
fn page<'a>(app: &'a App, content: Element<'a, Message>) -> Element<'a, Message> {
    let (c, seen) = app.coming(app.coming.page, 0);
    let mut page = column![].spacing(12);
    if let Some(error) = &app.error {
        page = page.push(notice(c, error, c.danger));
    }
    let page = page.push(content).padding(Padding::from([0, 28]).bottom(DOCK - 10.0)).height(Fill);
    motion::rise(c, seen, page)
}

fn heading<'a>(c: Colors, title: &'a str, about: &'a str) -> Element<'a, Message> {
    column![
        text(title).size(32).font(grand()).color(c.text),
        text(about).size(13).color(c.muted),
    ]
    .spacing(6)
    .padding(Padding::ZERO.top(12))
    .into()
}

fn line<'a>(color: Color) -> Element<'a, Message> {
    container(space().height(1))
        .width(Fill)
        .style(move |_| container::Style::default().background(color))
        .into()
}

fn filters(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let mut tabs = row![].spacing(10);
    for filter in WorldFilter::ALL {
        let on = app.filter == filter;
        let ink = if on { c.text } else { c.muted };
        let label = column![
            text(filter.label())
                .size(14)
                .font(if on { medium() } else { regular() })
                .color(ink),
            // Where the line under the chosen one goes
            space().width(14).height(2),
        ]
        .spacing(5)
        .align_x(Center);
        tabs = tabs.push(
            button(label)
                .padding(Padding::from([4, 8]).bottom(6))
                .on_press(Message::Filter(filter))
                .style(|_, _| button::Style::default()),
        );
    }
    let at = WorldFilter::ALL.iter().position(|filter| *filter == app.filter);
    column![
        row![
            container(motion::underline(c, at, tabs)).width(Fill),
            search_input(c, "Search worlds", &app.search, 220),
        ]
        .align_y(Center),
        line(c.border),
    ]
    .spacing(6)
    .into()
}

fn card<'a>(
    c: Colors,
    picture: image::Handle,
    title: &str,
    about: String,
    chosen: bool,
    pick: Option<String>,
) -> Element<'a, Message> {
    let words = column![
        text(title.to_owned())
            .size(20)
            .font(semibold())
            .color(fade(INK, c.alpha))
            .wrapping(iced::widget::text::Wrapping::None),
        text(about).size(11).color(fade(INK, 0.75 * c.alpha)),
    ]
    .spacing(6);
    picture_card(c, picture, words.into(), 150.0, chosen, Message::Pick(pick))
}

/// The chosen version or world, with its Launch button
fn details<'a>(
    app: &'a App,
    picture: image::Handle,
    badge: &'a str,
    title: String,
    about: String,
    facts: Vec<(&'a str, String)>,
    words: &'a str,
    folder: Folder,
) -> Element<'a, Message> {
    // Comes in with the page, and again for another world
    let cue = if app.coming.page == motion::Cue::Rest { app.coming.scene } else { app.coming.page };
    let (c, seen) = app.coming(cue, 0);
    let badge = container(text(badge).size(11).font(medium()).color(fade(INK, seen)))
        .padding([4, 10])
        .style(move |_| container::Style {
            background: Some(fade(Color::BLACK, 0.55 * seen).into()),
            border: Border::default().rounded(c.corner(7.0)),
            ..container::Style::default()
        });
    let picture = stack![
        image(picture)
            .opacity(seen)
            .content_fit(ContentFit::Cover)
            .width(Fill)
            .height(200)
            .border_radius(iced::border::top(c.corner(15.0))),
        container(space()).width(Fill).height(200).style(move |_| {
            container::Style::default().background(
                iced::gradient::Linear::new(iced::Degrees(180.0))
                    .add_stop(0.5, Color { a: 0.0, ..c.elevated })
                    .add_stop(1.0, c.elevated),
            )
        }),
        container(badge).padding(14),
    ];
    let mut list = column![
        text(title).size(24).font(semibold()).color(c.text),
        text(about).size(13).color(c.muted),
        space().height(8),
    ]
    .spacing(6);
    for (name, value) in facts {
        list = list
            .push(
                row![
                    text(name).size(13).color(c.muted).width(Fill),
                    text(value).size(13).font(medium()).color(c.text),
                ]
                .padding([5, 0]),
            )
            .push(line(c.border));
    }
    list = list
        .push(space().height(4))
        .push(text(words).size(13).color(c.muted));
    let side = |image, message| {
        button(icon(c, image, 16.0, c.text))
            .padding(9)
            .on_press(message)
            .style(move |_, status| button_style(c, Kind::Secondary, status))
    };
    let mut foot = column![].spacing(12);
    if let Some(progress) = home::progress(app, c, c.text) {
        foot = foot.push(progress);
    }
    let foot = foot.push(
        row![
            home::launch_button(app, c, true),
            side(Icon::Settings, Message::Open(Page::Settings(Tab::Minecraft))),
            side(Icon::Folder, Message::OpenFolder(folder)),
        ]
        .spacing(8)
        .align_y(Center),
    );
    let panel = container(column![
        picture,
        container(scrollable(list).spacing(12).height(Fill)).padding([8, 21]).height(Fill),
        container(foot).padding(Padding::from([14, 21]).bottom(21)),
    ])
    .width(360)
    .height(Fill)
    .padding(1)
    .style(move |_| container::Style {
        background: Some(c.elevated.into()),
        border: border(c.border, c.corner(16.0)),
        ..container::Style::default()
    });
    motion::rise(c, seen, panel)
}

fn cards<'a>(cards: Vec<Element<'a, Message>>, height: iced::Length) -> Element<'a, Message> {
    scrollable(
        container(
            grid(cards)
                .fluid(300)
                .spacing(10)
                .height(grid::Sizing::EvenlyDistribute(iced::Shrink)),
        )
        .padding(Padding::ZERO.right(4).top(5)),
    )
    .height(height)
    .into()
}

pub fn versions(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let version = home::minecraft(app).unwrap_or_else(|| "Newest".to_owned());
    let left = column![
        heading(c, "Versions", home::ABOUT_VERSIONS),
        line(c.border),
        scrollable(container(home::version_rows(app, c)).padding(Padding::ZERO.right(12)))
            .height(Fill),
    ]
    .spacing(14)
    .width(Fill);
    let ours = app.horizon().is_none();
    let right = details(
        app,
        art::game(),
        if ours { "Vision" } else { "Horizon" },
        home::version_title(app),
        app.picked().map_or_else(
            || "Starts at the main menu".to_owned(),
            |world| format!("Starts in {}", world.name),
        ),
        vec![
            ("Minecraft", version),
            ("Worlds", app.worlds.len().to_string()),
            ("Last played", app.worlds.first().map_or_else(|| ago(0), |world| ago(world.last_played))),
        ],
        if ours {
            "Minecraft on Vision's own engine, written in Rust, with the camp lobby and every mod \
             of Vision."
        } else {
            "Horizon as its makers built it that day, checked against their signature. The first \
             start downloads it and gets its files ready."
        },
        Folder::Game,
    );
    page(app, row![left, right].spacing(24).into())
}

pub fn worlds(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let coming = |order| app.coming(app.coming.page, order + 1);
    let query = app.search.trim().to_lowercase();
    let shown: Vec<&World> = app
        .worlds
        .iter()
        .filter(|world| app.filter.keeps(world.mode))
        .filter(|world| world.name.to_lowercase().contains(&query))
        .collect();
    let list = if app.worlds.is_empty() {
        empty(c, Icon::Globe, "No worlds yet", "Play and create one. It shows up here.")
    } else if shown.is_empty() {
        empty(c, Icon::Search, "No matches", "No world matches your search.")
    } else {
        cards(
            shown
                .iter()
                .enumerate()
                .map(|(order, world)| {
                    let (c, seen) = coming(order);
                    motion::rise(c, seen, card(
                        c,
                        art::world(&world.folder),
                        &world.name,
                        format!("{} · {}", world.version, world.mode.label()),
                        app.pick.as_ref() == Some(&world.folder),
                        Some(world.folder.clone()),
                    ))
                })
                .collect(),
            Fill,
        )
    };
    let left = column![
        heading(c, "Worlds", "Pick a world to start the game right inside it."),
        filters(app),
        list,
    ]
    .spacing(14)
    .width(Fill);
    let mut both = row![left].spacing(24);
    if let Some(world) = app.picked() {
        both = both.push(details(
            app,
            art::world(&world.folder),
            "World",
            world.name.clone(),
            format!("{} · {}", world.version, world.mode.label()),
            vec![
                ("Mode", world.mode.label().to_owned()),
                ("Minecraft", world.version.clone()),
                ("Last played", ago(world.last_played)),
                ("Folder", world.folder.clone()),
            ],
            "Play starts the game right inside this world. To begin in the lobby instead, pick it \
             on the front page.",
            Folder::World,
        ));
    }
    page(app, both.into())
}

pub fn screenshots(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let list = if app.shots.is_empty() {
        empty(c, Icon::Eye, "No pictures yet", "Press F2 in the game to take one.")
    } else {
        cards(
            app.shots
                .iter()
                .enumerate()
                .map(|(order, (path, picture))| {
                    let (c, seen) = app.coming(app.coming.page, order + 1);
                    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                    motion::rise(c, seen, picture_card(
                        c,
                        picture.clone(),
                        text(name).size(12).color(fade(INK, seen)).into(),
                        190.0,
                        false,
                        Message::OpenShot(path.clone()),
                    ))
                })
                .collect(),
            Fill,
        )
    };
    let folder = button(
        row![icon(c, Icon::Folder, 15.0, c.text), text("Open folder").size(14).font(medium())]
            .spacing(8)
            .align_y(Center),
    )
    .padding([7, 14])
    .on_press(Message::OpenFolder(Folder::Screenshots))
    .style(move |_, status| button_style(c, Kind::Secondary, status));
    page(
        app,
        column![
            row![
                container(heading(c, "Pictures", "The newest pictures you took in the game."))
                    .width(Fill),
                folder,
            ]
            .align_y(iced::Bottom),
            line(c.border),
            list,
        ]
        .spacing(14)
        .into(),
    )
}

impl WorldFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Survival, Self::Creative, Self::Hardcore];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Survival => "Survival",
            Self::Creative => "Creative",
            Self::Hardcore => "Hardcore",
        }
    }

    fn keeps(self, mode: GameMode) -> bool {
        match self {
            Self::All => true,
            Self::Survival => matches!(mode, GameMode::Survival | GameMode::Adventure),
            Self::Creative => matches!(mode, GameMode::Creative | GameMode::Spectator),
            Self::Hardcore => mode == GameMode::Hardcore,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_words() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
        let minute = 60_000;
        assert_eq!(ago(0), "Never");
        assert_eq!(ago(now), "Just now");
        assert_eq!(ago(now + 5 * minute), "Just now");
        assert_eq!(ago(now - minute), "1 minute ago");
        assert_eq!(ago(now - 26 * 60 * minute), "1 day ago");
        assert_eq!(ago(now - 800 * 1440 * minute), "2 years ago");
    }
}
