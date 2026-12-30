//! What surrounds every page: the artwork behind it, the bar on top with the window's own
//! buttons, the notifications, and the edges that resize the window
use iced::gradient::Linear;
use iced::widget::{
    button, center, column, container, image, mouse_area, opaque, row, space, stack,
};
use iced::window::Direction;
use iced::{
    Border, Center, Color, ContentFit, Degrees, Element, Fill, Padding, Right, Top, mouse,
};

use crate::ui::{text, Colors, Icon, Kind, medium, regular, semibold, action, border, button_style, fade, icon};
use crate::{App, Message, News, Page, Scene, Tab, WindowAction, art, motion};

/// The space beside the page's content
pub const SIDE: f32 = 40.0;

const TABS: [(&str, Page); 4] = [
    ("Home", Page::Home),
    ("Versions", Page::Versions),
    ("Worlds", Page::Worlds),
    ("Screenshots", Page::Screenshots),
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
        let dark = |alpha| fade(Color::BLACK, alpha * seen);
        return stack![
            picture,
            shade(90.0, &[(0.0, dark(0.6)), (0.55, dark(0.0))]),
            shade(
                180.0,
                &[(0.0, dark(0.55)), (0.22, dark(0.05)), (0.6, dark(0.1)), (1.0, dark(0.65))]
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

fn face(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    let skin = app.active_account().and_then(|account| app.skins.get(&account.id));
    let face: Element<'_, Message> = match skin {
        Some(skin) => image(skin.face.clone())
            .width(26)
            .height(26)
            .border_radius(c.corner(5.0))
            .into(),
        None => container(icon(c, Icon::Users, 15.0, c.muted))
            .center(26)
            .style(move |_| container::Style {
                background: Some(c.component.into()),
                border: border(c.border, c.corner(5.0)),
                ..container::Style::default()
            })
            .into(),
    };
    let gear = container(
        container(icon(c, Icon::Settings, 11.0, c.muted))
            .padding(2)
            .style(move |_| container::Style {
                background: Some(c.page.into()),
                border: Border::default().rounded(c.corner(8.0)),
                ..container::Style::default()
            }),
    )
    .align_right(Fill)
    .align_bottom(Fill);
    button(stack![container(face).padding(2), gear].width(32).height(32))
        .padding(3)
        .on_press(Message::Open(Page::Settings(Tab::Launcher)))
        .style(|_, _| button::Style::default())
        .into()
}

fn bar(app: &App) -> Element<'_, Message> {
    let c = app.colors();
    // Home's picture is dark in both themes
    let ink = if app.page == Page::Home { Color::WHITE } else { c.text };
    let logo = row![
        icon(c, Icon::Vision, 34.0, ink),
        text("VISION").size(31).font(crate::ui::LOGO).color(ink),
    ]
    .spacing(18)
    .align_y(Center);

    // Home's letters are white in every theme
    let chip = if app.page == Page::Home && c.light { fade(Color::WHITE, 0.25) } else { fade(c.component, 0.85) };
    let mut tabs = row![].spacing(4);
    for (label, page) in TABS {
        let on = app.page == page;
        tabs = tabs.push(
            button(
                text(label)
                    .size(16)
                    .font(if on { medium() } else { regular() })
                    .color(fade(ink, if on { 1.0 } else { 0.62 })),
            )
            .padding([7, 18])
            .on_press(Message::Open(page))
            .style(move |_, status| {
                let lit = status == button::Status::Hovered;
                button::Style {
                    background: (lit && !on).then(|| fade(c.component, 0.4).into()),
                    border: Border::default().rounded(c.corner(10.0)),
                    ..button::Style::default()
                }
            }),
        );
    }

    let at = TABS.iter().position(|(_, page)| app.page == *page);
    let tabs = motion::mark(c, at, chip, border(c.border, c.corner(10.0)), tabs);

    let bell = window_button(c, Icon::Bell, ink, Message::ToggleBell);
    let dot = container(space().width(7).height(7)).style(move |_| container::Style {
        background: (app.unread).then(|| c.accent.into()),
        border: Border::default().rounded(c.corner(4.0)),
        ..container::Style::default()
    });
    let bell = stack![bell, container(dot).padding(6).align_right(Fill)];
    let fresh = matches!(app.news, News::Restart(_)).then(|| {
        action(c, "Update", Kind::Primary, app.stage.is_none().then_some(Message::Restart))
    });
    let people = window_button(c, Icon::Users, ink, Message::Open(Page::Settings(Tab::Accounts)));
    let act = |action| Message::Window(action);
    let end = row![
        // The accounts are also one press away in the settings, and the bar has no room for both
        fresh.unwrap_or(people.into()),
        bell,
        face(app),
        window_button(c, Icon::Minimize, ink, act(WindowAction::Minimize)),
        window_button(c, Icon::Expand, ink, act(WindowAction::Maximize)),
        window_button(c, Icon::WindowClose, ink, act(WindowAction::Close)),
    ]
    .spacing(5)
    .align_y(Center);

    mouse_area(
        row![
            container(logo).width(Fill),
            tabs,
            container(end).width(Fill).align_x(Right),
        ]
        .align_y(Center)
        .height(80)
        .padding(Padding::ZERO.left(SIDE).right(SIDE - 8.0)),
    )
    .on_press(act(WindowAction::Drag))
    .on_double_click(act(WindowAction::Maximize))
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
            .padding(Padding::ZERO.top(72).right(SIDE + 60.0))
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
    let mut layers = stack![backdrop(app), column![bar(app), page]].width(Fill).height(Fill);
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
