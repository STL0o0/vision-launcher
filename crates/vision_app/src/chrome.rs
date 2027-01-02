//! What surrounds every page: the artwork behind it, the bar on top with the window's own
//! buttons, the notifications, and the edges that resize the window
use iced::gradient::Linear;
use iced::widget::{
    button, center, column, container, image, mouse_area, opaque, responsive, row, space, stack,
};
use iced::window::Direction;
use iced::alignment::Horizontal;
use iced::font::Weight;
use iced::{
    Border, Bottom, Center, Color, ContentFit, Degrees, Element, Fill, Padding, Right, Top, mouse,
};

use crate::ui::{text, Colors, Icon, Kind, medium, semibold, action, border, button_style, fade, LOGO, icon, cut};
use crate::{App, Message, News, Page, Scene, Tab, WindowAction, art, motion, rope};

/// The space beside the page's content
pub const SIDE: f32 = 48.0;

/// Under Play and the way to the pages
pub const FOOT: f32 = 44.0;

/// The room that the way to the pages takes from a page
pub const DOCK: f32 = 132.0;

const LINKS: [(&str, Icon, Page); 5] = [
    ("Home", Icon::Play, Page::Home),
    ("All worlds", Icon::Globe, Page::Worlds),
    ("Pictures", Icon::Camera, Page::Screenshots),
    ("Versions", Icon::Versions, Page::Versions),
    ("Settings", Icon::Sliders, Page::Settings(Tab::Launcher)),
];

fn shade<'a>(degrees: f32, stops: &[(f32, Color)]) -> Element<'a, Message> {
    let shade = stops
        .iter()
        .fold(Linear::new(Degrees(degrees)), |shade, &(at, color)| shade.add_stop(at, color));
    container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_| container::Style::default().background(shade))
        .into()
}

/// The chosen world's picture: the whole window on Home, only behind the bar on other pages
fn backdrop(app: &App) -> Element<'_, Message> {
    let seen = app.coming.scene.seen(app.now, 0);
    let now = scene(app, &app.scene(), seen);
    if seen < 1.0 { stack![scene(app, &app.coming.old, 1.0), now].into() } else { now }
}

fn scene<'a>(app: &App, (home, world): &Scene, seen: f32) -> Element<'a, Message> {
    let c = app.colors().seen(seen);
    let picture = image(world.as_deref().map_or_else(art::game, art::world))
        .opacity(seen)
        // Settles as it comes in
        .scale(1.0 + (1.0 - seen) * 0.05)
        .content_fit(ContentFit::Cover)
        .width(Fill)
        .height(Fill);
    if *home {
        // White is read on it in every theme
        let ink = if c.light { Color::BLACK } else { Color { a: 1.0, ..c.page } };
        let dark = |alpha| fade(ink, alpha * seen);
        return stack![
            picture,
            shade(
                180.0,
                &[
                    (0.0, dark(0.6)),
                    (0.2, dark(0.0)),
                    (0.5, dark(0.0)),
                    (1.0, dark(0.9)),
                ]
            ),
        ]
        .into();
    }
    let top = if c.light { 0.72 } else { 0.66 };
    stack![
        picture,
        shade(180.0, &[(0.0, fade(c.page, top)), (0.23, c.page), (1.0, c.page)]),
    ]
    .into()
}

fn window_button<'a>(c: Colors, image: Icon, ink: Color, message: Message) -> button::Button<'a, Message> {
    button(icon(c, image, 19.0, ink))
        .padding(8)
        .on_press(message)
        .style(move |_, status| button::Style {
            background: match status {
                button::Status::Hovered => Some(fade(ink, 0.12).into()),
                button::Status::Pressed => Some(fade(ink, 0.2).into()),
                _ => None,
            },
            border: Border::default().rounded(c.corner(8.0)),
            ..button::Style::default()
        })
}

/// Who plays, and the way to the accounts
fn who(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    let account = app.active_account();
    let skin = account.and_then(|account| app.skins.get(&account.id));
    let face: Element<'_, Message> = match skin {
        Some(skin) => image(skin.face.clone())
            .width(32)
            .height(32)
            .border_radius(c.corner(7.0))
            .into(),
        None => container(icon(c, Icon::Users, 17.0, c.muted))
            .center(32)
            .style(move |_| container::Style {
                background: Some(c.component.into()),
                border: Border::default().rounded(c.corner(7.0)),
                ..container::Style::default()
            })
            .into(),
    };
    let name = account.map_or("Sign in", |account| account.username.as_str());
    let name = text(name).size(15).font(cut(Weight::Medium)).color(c.text);
    button(row![face, name].spacing(10).align_y(Center))
        .padding(Padding::from([6, 6]).right(14))
        .on_press(Message::Open(Page::Settings(Tab::Accounts)))
        .style(move |_, status| panel_style(c, 12.0, status))
        .into()
}

/// A dark panel on the picture that can be pressed
pub fn panel_style(c: Colors, radius: f32, status: button::Status) -> button::Style {
    let fill = if matches!(status, button::Status::Hovered | button::Status::Pressed) {
        c.component
    } else {
        fade(c.elevated, 0.84)
    };
    button::Style {
        background: Some(fill.into()),
        text_color: c.text,
        border: border(c.border, c.corner(radius)),
        ..button::Style::default()
    }
}

/// How many launchers are open, and who is counted
fn open_launchers(app: &App, ink: Color) -> Element<'_, Message> {
    let c = app.colors();
    let words = match app.count.flatten() {
        Some(1) => "1 Launcher open".to_owned(),
        Some(many) => format!("{many} Launchers open"),
        None => "Launcher count unavailable".to_owned(),
    };
    let about = match (app.count.flatten(), app.settings.be_counted) {
        (None, _) => "Vision's server can't be reached right now.",
        (_, true) => "Vision Launchers open in the last 5 minutes. Only those who chose to be counted are in it, like you.",
        (_, false) => "Vision Launchers open in the last 5 minutes. Only those who chose to be counted are in it. Yours is not: Settings, Privacy.",
    };
    let about = container(text(about).size(12).color(c.text)).padding([8, 12]).max_width(280).style(move |_| container::Style {
        background: Some(c.component.into()),
        border: border(c.border, c.corner(8.0)),
        ..container::Style::default()
    });
    let words = container(text(words).size(13).font(cut(Weight::Normal)).color(fade(ink, 0.75))).padding([8, 10]);
    iced::widget::tooltip(words, about, iced::widget::tooltip::Position::Bottom).into()
}

fn bar(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    // The front page's picture is dark in every theme
    let ink = if app.page == Page::Home && c.light { Color::WHITE } else { c.text };
    let logo = row![
        icon(c, Icon::Vision, 38.0, ink),
        text("VISION").size(23).font(LOGO).color(ink),
    ]
    .spacing(12)
    .align_y(Center);

    let mut end = row![].spacing(4).align_y(Center);
    if matches!(app.news, News::Restart(_)) {
        let ready = (!app.playing()).then_some(Message::Restart);
        end = end.push(action(c, "Update", Kind::Primary, ready)).push(space().width(6));
    }
    if app.page != Page::Console && app.setup.is_none() {
        let way = |label, message| {
            button(text(label).size(13).font(cut(Weight::Medium)).color(ink))
                .padding([8, 12])
                .on_press(message)
                .style(move |_, status| button::Style {
                    background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                        .then(|| fade(ink, 0.12).into()),
                    border: Border::default().rounded(c.corner(8.0)),
                    ..button::Style::default()
                })
        };
        if app.settings.show_count && app.count.is_some() {
            end = end.push(open_launchers(app, ink));
        }
        end = end
            .push(way("Console", Message::Console(None)))
            .push(way("Join Discord", Message::Discord))
            .push(space().width(6));
    }
    // Only there when something was said
    if !app.notes.is_empty() {
        let bell = window_button(c, Icon::Bell, ink, Message::ToggleBell);
        let dot = container(space().width(7).height(7)).style(move |_| container::Style {
            background: app.unread.then(|| c.accent.into()),
            border: Border::default().rounded(c.corner(4.0)),
            ..container::Style::default()
        });
        end = end
            .push(stack![bell, container(dot).padding(6).align_right(Fill)])
            .push(space().width(4));
    }
    let act = |action| Message::Window(action);
    let end = end
        .push(who(app))
        .push(space().width(6))
        .push(window_button(c, Icon::Minimize, ink, act(WindowAction::Minimize)))
        .push(window_button(c, Icon::Expand, ink, act(WindowAction::Maximize)))
        .push(window_button(c, Icon::WindowClose, ink, act(WindowAction::Close)));

    mouse_area(
        row![container(logo).width(Fill), end]
            .align_y(Center)
            .height(72)
            .padding(Padding::ZERO.left(32).right(20)),
    )
    .on_press(act(WindowAction::Drag))
    .on_double_click(act(WindowAction::Maximize))
    .into()
}

/// The way to every page, in the corner of each
fn nav(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    let home = app.page == Page::Home;
    responsive(move |size| {
        // A narrow window has room for the pictures only, beside Play
        let words = !home || size.width >= 1160.0;
        let mut links = row![].spacing(6);
        for (label, image, page) in LINKS {
            // The front page has no use for a way to itself
            if home && page == Page::Home {
                continue;
            }
            let on = app.page == page;
            let ink = if on { c.on_accent } else { c.text };
            let mut face = row![icon(c, image, 19.0, ink)].spacing(10).align_y(Center);
            if words {
                face = face.push(text(label).size(14).font(cut(Weight::Medium)).color(ink));
            }
            links = links.push(
                button(container(face).center_y(Fill))
                    .padding([0, 16])
                    .height(50)
                    .on_press(Message::Open(page))
                    .style(move |_, status| button::Style {
                        background: match status {
                            _ if on => Some(c.accent.into()),
                            button::Status::Hovered | button::Status::Pressed => Some(c.component.into()),
                            _ => None,
                        },
                        border: Border::default().rounded(c.corner(10.0)),
                        ..button::Style::default()
                    }),
            );
        }
        let panel = container(links).padding(6).style(move |_| container::Style {
            background: Some(fade(c.elevated, if home { 0.84 } else { 1.0 }).into()),
            border: border(c.border, c.corner(14.0)),
            ..container::Style::default()
        });
        container(opaque(panel))
            .align_x(if home { Horizontal::Right } else { Horizontal::Center })
            .align_y(Bottom)
            .padding(Padding::from([0.0, SIDE]).bottom(FOOT))
            .width(Fill)
            .height(Fill)
            .into()
    })
    .into()
}

/// The last things that went wrong, under the bell
fn notifications(app: &App) -> Element<'_, Message> {
    let (c, seen) = app.coming(app.coming.bell, 0);
    let mut list = column![text("Notifications").size(16).font(semibold()).color(c.text)].spacing(10);
    if app.notes.is_empty() {
        list = list.push(text("Nothing new.").size(13).color(c.muted));
    }
    for note in app.notes.iter().rev() {
        list = list.push(
            row![
                icon(c, Icon::Alert, 16.0, c.danger),
                text(note).size(13).color(c.text).width(Fill)
            ]
            .spacing(10),
        );
    }
    let panel = container(list)
        .padding(16)
        .width(320)
        .style(move |_| container::Style {
            background: Some(c.elevated.into()),
            border: border(c.border, c.corner(12.0)),
            ..container::Style::default()
        });
    mouse_area(
        container(motion::fall(c, seen, opaque(panel)))
            .align_x(Right)
            .align_y(Top)
            .padding(Padding::ZERO.top(68).right(SIDE + 120.0))
            .width(Fill)
            .height(Fill),
    )
    .on_press(Message::ToggleBell)
    .into()
}

/// Thin strips along the window's edges that resize it, as a window without a frame has none
fn edges<'a>() -> Element<'a, Message> {
    const THIN: f32 = 5.0;
    let strip = |width: iced::Length, height: iced::Length, direction, cursor| {
        mouse_area(space().width(width).height(height))
            .on_press(Message::Window(WindowAction::Resize(direction)))
            .interaction(cursor)
    };
    use Direction as D;
    use mouse::Interaction as I;
    let thin = iced::Length::Fixed(THIN);
    column![
        row![
            strip(thin, thin, D::NorthWest, I::ResizingDiagonallyDown),
            strip(Fill, thin, D::North, I::ResizingVertically),
            strip(thin, thin, D::NorthEast, I::ResizingDiagonallyUp),
        ],
        row![
            strip(thin, Fill, D::West, I::ResizingHorizontally),
            space().width(Fill).height(Fill),
            strip(thin, Fill, D::East, I::ResizingHorizontally),
        ],
        row![
            strip(thin, thin, D::SouthWest, I::ResizingDiagonallyUp),
            strip(Fill, thin, D::South, I::ResizingVertically),
            strip(thin, thin, D::SouthEast, I::ResizingDiagonallyDown),
        ],
    ]
    .into()
}

pub fn frame<'a>(app: &'a App, page: Element<'a, Message>) -> Element<'a, Message> {
    let mut layers = stack![backdrop(app)].width(Fill).height(Fill);
    if app.page == Page::Home && app.setup.is_none() {
        layers = layers.push(rope::petals(app)).push(rope::view(app));
    }
    // The settings have their own way round and need the room
    if !matches!(app.page, Page::Settings(_)) && app.setup.is_none() {
        layers = layers.push(nav(app));
    }
    // Over the others, for the versions that open there
    layers = layers.push(column![bar(app), page]);
    if app.bell_open {
        layers = layers.push(notifications(app));
    }
    if !app.maximized {
        layers = layers.push(edges());
    }
    layers.into()
}

/// The small line that leads back, over a page's title
pub fn back<'a>(c: Colors, label: String, page: Page) -> Element<'a, Message> {
    button(
        row![icon(c, Icon::Back, 13.0, c.text), text(label).size(13).color(c.text)]
            .spacing(6)
            .align_y(Center),
    )
    .padding([3, 4])
    .on_press(Message::Open(page))
    .style(move |_, status| button_style(c, Kind::Ghost, status))
    .into()
}

/// A picture with rounded corners and a dark foot, for a card's words
pub fn picture_card<'a>(
    c: Colors,
    picture: image::Handle,
    words: Element<'a, Message>,
    height: f32,
    chosen: bool,
    message: Message,
) -> Element<'a, Message> {
    let radius = 14.0;
    let foot = Linear::new(Degrees(180.0))
        .add_stop(0.0, fade(Color::BLACK, 0.12 * c.alpha))
        .add_stop(0.45, fade(Color::BLACK, 0.25 * c.alpha))
        .add_stop(1.0, fade(Color::BLACK, 0.8 * c.alpha));
    let card = button(
        stack![
            image(picture)
                .opacity(c.alpha)
                .content_fit(ContentFit::Cover)
                .width(Fill)
                .height(Fill)
                .border_radius(c.corner(radius)),
            container(space())
                .width(Fill)
                .height(Fill)
                .style(move |_| container::Style {
                    background: Some(foot.into()),
                    border: Border::default().rounded(c.corner(radius)),
                    ..container::Style::default()
                }),
            container(words).padding(18).width(Fill).align_bottom(Fill),
        ]
        .width(Fill)
        .height(Fill),
    )
    .padding(if chosen { 2 } else { 1 })
    .width(Fill)
    .height(height)
    .on_press(message)
    .style(move |_, status| button::Style {
        background: Some(
            match status {
                _ if chosen => c.accent,
                button::Status::Hovered => fade(Color::WHITE, 0.45 * c.alpha),
                _ => fade(Color::WHITE, 0.14 * c.alpha),
            }
            .into(),
        ),
        border: Border::default().rounded(c.corner(radius + 1.0)),
        ..button::Style::default()
    });
    motion::lift(c, card)
}

pub fn empty<'a>(c: Colors, image: Icon, title: &'a str, words: &'a str) -> Element<'a, Message> {
    center(
        column![
            icon(c, image, 40.0, c.muted),
            text(title).size(18).font(medium()).color(c.text),
            text(words).size(13).color(c.muted),
        ]
        .spacing(10)
        .align_x(Center),
    )
    .into()
}
