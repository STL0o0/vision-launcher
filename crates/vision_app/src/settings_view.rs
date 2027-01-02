//! Settings: tabs along the top, and for each part a word about it on the left with one sheet of
//! its settings on the right. Rows are plain data, so the search goes through every tab.
use iced::widget::{button, column, container, image, mouse_area, row, scrollable, space};
use iced::{Border, Center, Element, Fill, Padding};
use vision_engine::look::PALETTES;
use vision_engine::settings::{Settings, StartPage, WhilePlaying};
use vision_engine::storage::format_bytes;
use vision_engine::tweaks::{MINECRAFT, Tweaks};

use crate::chrome::back;
use crate::ui::{
    text, Colors, Icon, Kind, medium, semibold, grand, action, border, button_style, card, dropdown,
    icon, fade, icon_button, input, notice, parse_hex, search_input, segments, slide, toggle,
};
use crate::{App, Folder, Message, News, Page, Tab, home, motion};

const ACCENTS: [&str; 6] = ["#405DFF", "#8B5CF6", "#EC4899", "#F97316", "#10B981", "#06B6D4"];

const SCALES: [Percent; 5] = [Percent(80), Percent(90), Percent(100), Percent(110), Percent(125)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Percent(u32);

impl std::fmt::Display for Percent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}%", self.0)
    }
}

/// What a setting changes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Of {
    Launcher,
    /// The game that is chosen, from its next start on
    Profile,
    /// The launcher and the running game
    Both,
}

impl Of {
    fn label(self, app: &App) -> String {
        match self {
            Self::Launcher => "Launcher".to_owned(),
            Self::Profile => format!("Game: {}", home::version_title(app)),
            Self::Both => "Launcher and game".to_owned(),
        }
    }
}

struct Part {
    tab: Tab,
    name: &'static str,
    about: &'static str,
    of: Of,
}

struct Row<'a> {
    title: String,
    description: String,
    /// What else it is found by
    words: &'static str,
    control: Element<'a, Message>,
    /// Back to how it was at first, when it isn't
    reset: Option<Message>,
}

type Parts<'a> = Vec<(Part, Vec<Row<'a>>)>;

fn row_of<'a>(
    title: impl Into<String>,
    description: impl Into<String>,
    words: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Row<'a> {
    Row {
        title: title.into(),
        description: description.into(),
        words,
        control: control.into(),
        reset: None,
    }
}

impl Row<'_> {
    fn found(&self, part: &Part, query: &str) -> bool {
        let all = format!("{} {} {} {} {}", self.title, self.description, self.words, part.name, part.tab.label());
        let all = all.to_lowercase();
        query.split_whitespace().all(|word| all.contains(word))
    }
}

pub fn view(app: &App, tab: Tab) -> Element<'_, Message> {
    let c = app.part();
    let (head, seen) = app.coming(app.coming.page, 0);
    let query = app.search.trim().to_lowercase();
    let searching = !query.is_empty();

    let title = row![
        column![
            back(head, format!("Back to {}", app.before.label()), app.before),
            text("Settings").size(40).font(grand()).color(head.text),
        ]
        .spacing(4)
        .width(Fill),
        search_input(head, "Search settings", &app.search, 280),
    ]
    .align_y(iced::Bottom);
    let mut top = column![title, tabs(app, (!searching).then_some(tab))].spacing(18);
    if let Some(error) = &app.error {
        top = top.push(notice(c, error, c.danger));
    }

    let mut list = column![].spacing(34).width(Fill);
    if tab == Tab::Accounts && !searching {
        let (_, seen) = app.coming(app.coming.part, 0);
        list = list.push(motion::rise(c, seen, accounts_page(app)));
    } else {
        let mut shown = 0;
        for (part, rows) in parts(app) {
            let rows: Vec<Row<'_>> = if searching {
                rows.into_iter().filter(|row| row.found(&part, &query)).collect()
            } else if part.tab == tab {
                rows
            } else {
                Vec::new()
            };
            if rows.is_empty() {
                continue;
            }
            // One after another; the colors come in together
            let (_, seen) = app.coming(app.coming.part, shown);
            shown += 1;
            list = list.push(motion::rise(c, seen, sheet(app, &part, rows, searching)));
        }
        if shown == 0 {
            list = list.push(text("No setting matches your search.").size(14).color(c.muted));
        }
    }
    let list = scrollable(container(list).padding(Padding::ZERO.right(16).bottom(40)))
        .height(Fill)
        .width(Fill);
    let page = container(column![motion::rise(head, seen, top), list].spacing(28)).max_width(1180);
    container(page)
        .center_x(Fill)
        .padding(Padding::from([10, 48]))
        .into()
}

fn tabs(app: &App, active: Option<Tab>) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let mut links = row![].spacing(6);
    for tab in Tab::ALL {
        let on = active == Some(tab);
        links = links.push(
            button(text(tab.label()).size(15).font(medium()).color(if on { c.text } else { c.muted }))
                .padding([10, 12])
                .on_press(Message::Open(Page::Settings(tab)))
                .style(move |_, status| button::Style {
                    background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                        .then(|| fade(c.component, 0.6).into()),
                    border: Border::default().rounded(c.corner(8.0)),
                    ..button::Style::default()
                }),
        );
    }
    let at = active.and_then(|tab| Tab::ALL.iter().position(|other| *other == tab));
    let line = container(space()).width(Fill).height(1).style(move |_| container::Style {
        background: Some(c.border.into()),
        ..container::Style::default()
    });
    column![motion::underline(c, at, links), line].into()
}

/// A part's name and what it is about, with its settings on one sheet beside it
fn sheet<'a>(app: &App, part: &Part, rows: Vec<Row<'a>>, searching: bool) -> Element<'a, Message> {
    let c = app.part();
    let name = if searching { format!("{}: {}", part.tab.label(), part.name) } else { part.name.to_owned() };
    let of = container(text(part.of.label(app)).size(11).font(medium()).color(c.accent))
        .padding([3, 9])
        .style(move |_| container::Style {
            background: Some(fade(c.accent, 0.13).into()),
            border: Border::default().rounded(c.corner(10.0)),
            ..container::Style::default()
        });
    let side = column![
        text(name).size(18).font(semibold()).color(c.text),
        text(part.about).size(13).color(c.muted),
        container(of).padding(Padding::ZERO.top(6)),
    ]
    .spacing(6)
    .width(250);
    let mut lines = column![];
    for (at, item) in rows.into_iter().enumerate() {
        if at > 0 {
            lines = lines.push(container(space()).width(Fill).height(1).style(move |_| container::Style {
                background: Some(fade(c.border, 0.7).into()),
                ..container::Style::default()
            }));
        }
        lines = lines.push(line(c, item));
    }
    let sheet = container(lines).padding([4, 0]).width(Fill).style(card(c));
    row![container(side).padding(Padding::ZERO.top(14)), sheet].spacing(40).into()
}

fn line(c: Colors, item: Row<'_>) -> Element<'_, Message> {
    let mut words = column![text(item.title).size(15).font(medium()).color(c.text)].spacing(3).width(Fill);
    if !item.description.is_empty() {
        words = words.push(text(item.description).size(12.5).color(c.muted));
    }
    let mut end = row![].spacing(10).align_y(Center);
    if let Some(message) = item.reset {
        end = end.push(icon_button(c, Icon::Reset, Some(message)));
    }
    container(row![words, end.push(item.control)].spacing(24).align_y(Center))
        .padding([13, 20])
        .width(Fill)
        .into()
}

/// The message that puts settings back to how they were at first, if they are not
fn back_to(app: &App, reset: impl Fn(&mut Settings, Settings)) -> Option<Message> {
    let mut back = app.settings.clone();
    reset(&mut back, Settings::default());
    (back != app.settings).then(|| Message::Change(Box::new(back)))
}

fn tweak_back(app: &App, reset: impl Fn(&mut Tweaks, Tweaks)) -> Option<Message> {
    let mut back = app.tweaks.clone();
    reset(&mut back, Tweaks::default());
    (back != app.tweaks).then(|| Message::Tweak(Box::new(back)))
}

/// Builds the message for one changed field
fn change<T, F: Fn(&mut Settings, T)>(settings: &Settings, set: F) -> impl Fn(T) -> Message + use<T, F> {
    let settings = settings.clone();
    move |value| {
        let mut next = settings.clone();
        set(&mut next, value);
        Message::Change(Box::new(next))
    }
}

pub fn tweak<T, F: Fn(&mut Tweaks, T)>(tweaks: &Tweaks, set: F) -> impl Fn(T) -> Message + use<T, F> {
    let tweaks = tweaks.clone();
    move |value| {
        let mut next = tweaks.clone();
        set(&mut next, value);
        Message::Tweak(Box::new(next))
    }
}

fn parts(app: &App) -> Parts<'_> {
    let mut all = launcher(app);
    all.extend(appearance(app));
    all.extend(gameplay(app));
    all.extend(minecraft(app));
    all.extend(files(app));
    all.extend(accounts(app));
    all.extend(privacy(app));
    all.extend(help(app));
    all
}

/// The last line of a part: everything above it back to how it was at first
fn defaults<'a>(app: &App, what: &str, message: Option<Message>) -> Row<'a> {
    row_of(
        "Restore defaults",
        format!("Resets {what}."),
        "reset",
        action(app.part(), "Restore", Kind::Secondary, message),
    )
}

fn launcher(app: &App) -> Parts<'_> {
    let (c, s) = (app.part(), &app.settings);
    let build = vision_engine::horizon::installed_build();
    let plays = vision_engine::horizon::minecraft_version().unwrap_or_default();
    let engine = match build.as_deref() {
        None => "Installed the first time you press Play.".to_owned(),
        Some(vision_engine::horizon::VISION_BUILD) => format!("Plays Minecraft {plays} with Vision's own menus."),
        Some(build) => format!("Plays Minecraft {plays} with the game's own menus. Build {build}."),
    };
    let busy = app.playing() || app.updating;
    let own = vision_engine::update::VERSION;
    let (version, label, message) = match &app.news {
        _ if app.updating => (format!("Version {own}."), "Updating…", None),
        News::Checking => (format!("Version {own}."), "Checking…", None),
        News::Restart(new) => (
            format!("Version {new} is ready."),
            "Restart",
            (!busy).then_some(Message::Restart),
        ),
        news => (
            match news {
                News::Newest => format!("Version {own}, the newest one."),
                _ => format!("Version {own}."),
            },
            "Check now",
            (!busy).then_some(Message::CheckUpdate(true)),
        ),
    };
    let kind = if label == "Restart" { Kind::Primary } else { Kind::Secondary };
    let part = |name, about| Part { tab: Tab::Launcher, name, about, of: Of::Launcher };
    let window = |s: &mut Settings, d: Settings| {
        s.start_page = d.start_page;
        s.start_maximized = d.start_maximized;
        s.remember_window = d.remember_window;
        s.many_games = d.many_games;
        s.while_playing = d.while_playing;
    };
    let many = if s.many_games {
        "Play stays ready while you play. Each game has a window of its own."
    } else if app.games.len() > 1 {
        "The games that are open stay. No new one starts until all of them are closed."
    } else {
        "Play starts one game, and shows it when it is already open."
    };
    vec![
        (
            part("Updates", "Vision looks for new versions on GitHub."),
            vec![
                row_of("Vision", version, "update version", action(c, label, kind, message)),
                row_of("Game engine", engine, "horizon version", space()),
                Row {
                    reset: back_to(app, |s, d| s.auto_update = d.auto_update),
                    ..row_of(
                        "Update by itself",
                        "Looks for a newer Vision when the Launcher opens, and installs it.",
                        "",
                        toggle(c, s.auto_update, change(s, |s, on| s.auto_update = on)),
                    )
                },
            ],
        ),
        (
            part("Startup and window", "How the Launcher opens, and what it does when you play."),
            vec![
                Row {
                    reset: back_to(app, |s, d| s.start_page = d.start_page),
                    ..row_of(
                        "Starting page",
                        "What you see first.",
                        "home",
                        dropdown(c, &StartPage::ALL, s.start_page, change(s, |s, page| s.start_page = page)),
                    )
                },
                Row {
                    reset: back_to(app, |s, d| s.remember_window = d.remember_window),
                    ..row_of(
                        "Remember the window",
                        "Opens where you left it, and as big.",
                        "size position",
                        toggle(c, s.remember_window, change(s, |s, on| s.remember_window = on)),
                    )
                },
                Row {
                    reset: back_to(app, |s, d| s.start_maximized = d.start_maximized),
                    ..row_of(
                        "Start maximized",
                        "From the next start on.",
                        "window",
                        toggle(c, s.start_maximized, change(s, |s, on| s.start_maximized = on)),
                    )
                },
                Row {
                    reset: back_to(app, |s, d| s.many_games = d.many_games),
                    ..row_of(
                        "Allow multiple Minecraft clients",
                        many,
                        "several games windows second account",
                        toggle(c, s.many_games, change(s, |s, on| s.many_games = on)),
                    )
                },
                Row {
                    reset: back_to(app, |s, d| s.while_playing = d.while_playing),
                    ..row_of(
                        "After Minecraft starts",
                        "Waits until the game's window is open. If the game doesn't start, the Launcher stays.",
                        "close after launch minimize automatic",
                        dropdown(c, &WhilePlaying::ALL, s.while_playing, change(s, |s, what| s.while_playing = what)),
                    )
                },
                defaults(app, "everything under Startup and window", back_to(app, window)),
            ],
        ),
    ]
}

/// The colors to pick from, and a field for any other
pub fn accents(app: &App, c: Colors) -> Element<'_, Message> {
    let own = app.look.accent;
    let mut swatches = row![].spacing(6).align_y(Center);
    for hex in ACCENTS {
        let color = parse_hex(hex).unwrap_or(c.accent);
        let on = own.is_some() && app.accent.eq_ignore_ascii_case(hex);
        swatches = swatches.push(
            button(space().width(12).height(12))
                .padding(6)
                .on_press(Message::Accent(hex.to_owned()))
                .style(move |_, _| button::Style {
                    background: Some(fade(color, c.alpha).into()),
                    border: Border {
                        width: if on { 2.0 } else { 0.0 },
                        ..border(c.text, c.dot(12.0))
                    },
                    ..button::Style::default()
                }),
        );
    }
    row![swatches, input(c, "#405DFF", &app.accent, 96, Message::Accent)].spacing(12).align_y(Center).into()
}

fn appearance(app: &App) -> Parts<'_> {
    let (c, s) = (app.part(), &app.settings);
    let first = PALETTES[0].id;
    let about = if app.accent.is_empty() || parse_hex(&app.accent).is_some() {
        "Each theme has its own until you pick one."
    } else {
        "Type a color as #RRGGBB."
    };
    let scale = Percent(s.scale);
    vec![
        (
            Part { tab: Tab::Appearance, name: "Theme", about: "Everything in Vision wears it, also in the game.", of: Of::Both },
            vec![
                Row {
                    reset: (app.look.palette.id != first).then_some(Message::Theme(first)),
                    ..row_of(
                        "Theme",
                        "",
                        "dark light colors minecraft",
                        dropdown(c, &PALETTES, app.look.palette, |palette| Message::Theme(palette.id)),
                    )
                },
                Row {
                    reset: app.look.accent.map(|_| Message::Accent(String::new())),
                    ..row_of("Accent color", about, "hex", accents(app, c))
                },
                row_of("Font", "Every font of the game and your own are in the game under Right Shift, Fonts.", "letters", fonts(app, c)),
            ],
        ),
        (
            Part { tab: Tab::Appearance, name: "Size and motion", about: "How big things are, and whether they move.", of: Of::Launcher },
            vec![
                Row {
                    reset: back_to(app, |s, d| s.scale = d.scale),
                    ..row_of(
                        "Interface scale",
                        "",
                        "size zoom bigger smaller",
                        dropdown(c, &SCALES, scale, change(s, |s, scale: Percent| s.scale = scale.0)),
                    )
                },
                Row {
                    reset: back_to(app, |s, d| s.animations = d.animations),
                    ..row_of(
                        "Reduced motion",
                        "Pages and buttons no longer glide, and no petals fall.",
                        "animations",
                        toggle(c, !s.animations, change(s, |s, on: bool| s.animations = !on)),
                    )
                },
            ],
        ),
    ]
}

pub fn fonts(app: &App, c: Colors) -> Element<'_, Message> {
    let now = app.look.font_id();
    segments(
        c,
        vision_engine::look::FONTS.iter().map(|(id, label)| (*label, now == *id, Message::Font(id))),
    )
}

pub fn lowered(value: f32) -> String {
    if value <= 0.0 { "As in Minecraft".to_owned() } else { format!("{:.0}% lower", value * 100.0) }
}

/// Minecraft's menu or Vision's
pub fn whose(c: Colors, vision: bool, pick: impl Fn(bool) -> Message) -> Element<'static, Message> {
    segments(c, [("Minecraft", !vision, pick(false)), ("Vision", vision, pick(true))].into_iter())
}

fn gameplay(app: &App) -> Parts<'_> {
    let (c, t) = (app.part(), &app.tweaks);
    let height = |value: f32, set: fn(&mut Tweaks, f32)| {
        row![
            text(lowered(value)).size(12).color(c.muted),
            slide(c, 0.0..=0.5, value, 0.01, 180, tweak(t, set)),
        ]
        .spacing(12)
        .align_y(Center)
    };
    let switch = |title: &str, about: &str, words, on: bool, set: fn(&mut Tweaks, bool), get: fn(&Tweaks) -> bool| Row {
        reset: (on != get(&Tweaks::default())).then(|| tweak(t, set)(get(&Tweaks::default()))),
        ..row_of(title, about, words, toggle(c, on, tweak(t, set)))
    };
    let menus = |tweaks: &mut Tweaks, fresh: Tweaks| {
        tweaks.main_menu = fresh.main_menu;
        tweaks.pause_menu = fresh.pause_menu;
        tweaks.planets = fresh.planets;
    };
    let looks = move |tweaks: &mut Tweaks, mut fresh: Tweaks| {
        fresh.main_menu = tweaks.main_menu.clone();
        fresh.pause_menu = tweaks.pause_menu.clone();
        fresh.planets = tweaks.planets;
        *tweaks = fresh;
    };
    let all = row![
        action(c, "All Minecraft", Kind::Secondary, Some(tweak(t, |t: &mut Tweaks, ()| t.all_menus(false))(()))),
        action(c, "All Vision", Kind::Secondary, Some(tweak(t, |t: &mut Tweaks, ()| t.all_menus(true))(()))),
    ]
    .spacing(8);
    vec![
        (
            Part {
                tab: Tab::Gameplay,
                name: "Visuals",
                about: "From the next start of the Vision version on. While you play, they are under Right Shift.",
                of: Of::Profile,
            },
            vec![
                Row {
                    reset: tweak_back(app, |t, d| t.shield = d.shield),
                    ..row_of("Shield height", "So that a raised shield covers less.", "pvp low", height(t.shield, |t, v| t.shield = v))
                },
                Row {
                    reset: tweak_back(app, |t, d| t.fire = d.fire),
                    ..row_of("Fire overlay height", "The flames when you burn.", "low fire pvp", height(t.fire, |t, v| t.fire = v))
                },
                switch("Fullbright", "Caves and nights are lit without a torch.", "gamma dark", t.full_bright, |t, on| t.full_bright = on, |t| t.full_bright),
                switch("Wavy capes", "Capes bend as you move.", "cloak", t.wavy_capes, |t, on| t.wavy_capes = on, |t| t.wavy_capes),
                switch("3D skin layers", "Hats and jackets stand off the body.", "skins", t.skin_layers, |t, on| t.skin_layers = on, |t| t.skin_layers),
                switch("Ambient lighting", "Soft shadows where blocks meet.", "smooth light", t.ambient, |t, on| t.ambient = on, |t| t.ambient),
                switch("Motion blur", "Smooths fast turns.", "", t.motion_blur, |t, on| t.motion_blur = on, |t| t.motion_blur),
                switch("Block borders", "A clear outline on the block you aim at.", "overlay outline", t.block_borders, |t, on| t.block_borders = on, |t| t.block_borders),
                defaults(app, "the visuals above", tweak_back(app, looks)),
            ],
        ),
        (
            Part { tab: Tab::Gameplay, name: "Menus", about: "Each can be Minecraft's own or Vision's.", of: Of::Profile },
            vec![
                row_of("All menus", "Then change single ones below.", "style", all),
                row_of("Main menu", "", "title lobby", whose(c, t.main_menu != MINECRAFT, tweak(t, |t: &mut Tweaks, on| t.set_main(on)))),
                row_of("Pause menu", "", "escape", whose(c, t.pause_menu != MINECRAFT, tweak(t, |t: &mut Tweaks, on| t.set_pause(on)))),
                row_of("World and server lists", "", "planets singleplayer multiplayer", whose(c, t.planets, tweak(t, |t: &mut Tweaks, on| t.planets = on))),
                defaults(app, "which menus are whose", tweak_back(app, menus)),
            ],
        ),
    ]
}

fn minecraft(app: &App) -> Parts<'_> {
    let (c, s) = (app.part(), &app.settings);
    let pixels = |value: u32, set: fn(&mut Settings, u32)| {
        let shown = if value == 0 { String::new() } else { value.to_string() };
        let change = change(s, set);
        input(c, "0", &shown, 72, move |typed| {
            let digits: String = typed.chars().filter(char::is_ascii_digit).take(5).collect();
            change(digits.parse().unwrap_or(0))
        })
    };
    let command = |value: &str, hint: &str, set: fn(&mut Settings, String)| input(c, hint, value, 260, change(s, set));
    let size = row![
        pixels(s.width, |s, width| s.width = width),
        text("×").color(c.muted),
        pixels(s.height, |s, height| s.height = height),
    ]
    .spacing(8)
    .align_y(Center);
    vec![
        (
            Part { tab: Tab::Minecraft, name: "Game profile", about: "What Play starts, and the window it opens.", of: Of::Profile },
            vec![
                row_of(
                    home::version_title(app),
                    "The profile that Play starts. Every version keeps its own worlds and settings.",
                    "default profile version",
                    action(c, "Change", Kind::Secondary, Some(Message::Open(Page::Versions))),
                ),
                Row {
                    reset: back_to(app, |s, d| s.fullscreen = d.fullscreen),
                    ..row_of("Fullscreen", "Starts Minecraft in fullscreen.", "", toggle(c, s.fullscreen, change(s, |s, on| s.fullscreen = on)))
                },
                Row {
                    reset: back_to(app, |s, d| (s.width, s.height) = (d.width, d.height)),
                    ..row_of("Window size", "In pixels.", "resolution", size)
                },
            ],
        ),
        (
            Part { tab: Tab::Minecraft, name: "Advanced", about: "For those who know why they need it. Used from the next start on.", of: Of::Profile },
            vec![
                Row {
                    reset: back_to(app, |s, d| s.environment = d.environment),
                    ..row_of("Environment variables", "KEY=value pairs with spaces between them.", "", command(&s.environment, "KEY=value", |s, value| s.environment = value))
                },
                Row {
                    reset: back_to(app, |s, d| s.pre_launch = d.pre_launch),
                    ..row_of("Before the game", "A command. If it fails, the game doesn't start.", "pre-launch", command(&s.pre_launch, "None", |s, value| s.pre_launch = value))
                },
                Row {
                    reset: back_to(app, |s, d| s.wrapper = d.wrapper),
                    ..row_of("Wrapper command", "A program that starts the game for you.", "gamescope", command(&s.wrapper, "None", |s, value| s.wrapper = value))
                },
                Row {
                    reset: back_to(app, |s, d| s.post_exit = d.post_exit),
                    ..row_of("After the game", "A command, while the Launcher is still open.", "post-exit", command(&s.post_exit, "None", |s, value| s.post_exit = value))
                },
            ],
        ),
    ]
}

fn files(app: &App) -> Parts<'_> {
    let c = app.part();
    let open = |folder| action(c, "Open", Kind::Secondary, Some(Message::OpenFolder(folder)));
    let folders = vec![
        row_of("Game folder", "Worlds, options and everything else of the profile.", "directory", open(Folder::Game)),
        row_of("Resource packs", "", "texture packs", open(Folder::Packs)),
        row_of("Screenshots", "", "pictures", open(Folder::Screenshots)),
        row_of("Launcher folder", app.data_dir.clone(), "data", open(Folder::Data)),
    ];

    let mut storage = Vec::new();
    if let Some(usage) = &app.usage {
        let free = usage.reclaimable > 0 && !app.playing() && !app.updating;
        let about = if usage.reclaimable > 0 {
            format!("{} in builds Vision no longer uses.", format_bytes(usage.reclaimable))
        } else {
            "Nothing to free up.".to_owned()
        };
        storage.push(row_of("Old engine builds", about, "clean space", action(c, "Clean up", Kind::Danger, free.then_some(Message::CleanUp))));
        storage.extend(usage.parts.iter().map(|(label, bytes)| {
            row_of(*label, "", "space disk", text(format_bytes(*bytes)).size(14).font(medium()).color(c.text))
        }));
        if usage.parts.is_empty() {
            storage.push(row_of("Nothing stored yet", "Minecraft is downloaded the first time you press Play.", "", space()));
        }
    } else {
        storage.push(row_of("Measuring…", "", "space disk", space()));
    }

    let find = row![
        action(c, "Add from folder", Kind::Secondary, Some(Message::PickJava)),
        action(
            c,
            if app.scanning { "Scanning…" } else { "Scan" },
            Kind::Secondary,
            (!app.scanning).then_some(Message::ScanJava)
        ),
    ]
    .spacing(8);
    let mut java = vec![row_of("Find Java", "Vision downloads the right one when it needs it.", "", find)];
    java.extend(app.runtimes.iter().map(|runtime| {
        // Removing one that Vision installed deletes its files, so the button says so
        let managed = vision_java::is_launcher_managed(std::path::Path::new(&runtime.absolute_path));
        let (label, kind) = if managed { ("Delete files", Kind::Danger) } else { ("Remove from list", Kind::Secondary) };
        row_of(
            format!("Java {} ({})", runtime.major, runtime.version),
            runtime.absolute_path.clone(),
            "runtime",
            action(c, label, kind, (!app.playing()).then(|| Message::RemoveJava(runtime.absolute_path.clone()))),
        )
    }));
    let part = |name, about, of| Part { tab: Tab::Files, name, about, of };
    vec![
        (part("Folders", "Where the chosen profile keeps its things.", Of::Profile), folders),
        (
            part("Another launcher", "What you have there can come along.", Of::Profile),
            vec![row_of(
                "Packs and settings",
                "From the Minecraft Launcher, Prism, CurseForge, Modrinth and others, or any instance folder.",
                "import move migrate prism curseforge modrinth multimc resource shader keybinds controls",
                action(c, "Import", Kind::Secondary, Some(Message::Bring(crate::bring::Ask::Open))),
            )],
        ),
        (part("Space", "What Vision uses on this computer.", Of::Launcher), storage),
        (part("Java", "The game runs without it. It is only used once per update, to prepare its files.", Of::Launcher), java),
    ]
}

/// The accounts as the search finds them
fn accounts(app: &App) -> Parts<'_> {
    let open = Some(Message::Open(Page::Settings(Tab::Accounts)));
    vec![(
        Part { tab: Tab::Accounts, name: "Accounts", about: "Who plays.", of: Of::Launcher },
        vec![row_of(
            "Accounts",
            "Add a Microsoft account, or choose which one plays.",
            "sign in skin switch",
            action(app.part(), "Open", Kind::Secondary, open),
        )],
    )]
}

fn privacy(app: &App) -> Parts<'_> {
    let (c, s) = (app.part(), &app.settings);
    let part = |name, about| Part { tab: Tab::Privacy, name, about, of: Of::Launcher };
    vec![
        (
            part("Open Launchers", "How many people have Vision open right now."),
            vec![
                row_of(
                    "Show the number",
                    "At the top of the Launcher. It is asked of Vision's server every few minutes.",
                    "count active users online players",
                    toggle(c, s.show_count, change(s, |s, on| s.show_count = on)),
                ),
                row_of(
                    "Count me too",
                    "Keeps one connection to Vision's server open while the Launcher is. Your name, your account and your computer are not in it, and nothing is written down.",
                    "count active share anonymous activity online",
                    toggle(c, s.be_counted, change(s, |s, on| s.be_counted = on)),
                ),
            ],
        ),
        (
            part("Crash reports", "They tell Vision's developers what went wrong."),
            vec![
                row_of(
                    "Send crash reports",
                    "When the game or the Launcher crashes, the errors at the end of its log are sent, with your Vision version and your system. Names, addresses and tokens are taken out. Off: nothing is sent by itself.",
                    "diagnostics errors telemetry",
                    toggle(c, s.crash_reports, change(s, |s, on| s.crash_reports = on)),
                ),
                row_of(
                    "See a report",
                    "The last crash, word for word as it would be sent.",
                    "diagnostics errors preview",
                    action(c, "Open report", Kind::Secondary, Some(Message::Report(None))),
                ),
            ],
        ),
    ]
}

fn help(app: &App) -> Parts<'_> {
    let c = app.part();
    let part = |name, about| Part { tab: Tab::Help, name, about, of: Of::Launcher };
    vec![
        (
            part("Support", "Somebody there has had your problem before."),
            vec![
                row_of(
                    "Vision Discord",
                    "Ask for help, or tell us what is missing. Nothing is sent with it.",
                    "support community chat",
                    action(c, "Ask for help on Discord", Kind::Primary, Some(Message::Discord)),
                ),
                row_of(
                    "Console",
                    "What the Launcher and your games say, without your tokens. It stays on this computer.",
                    "log output errors diagnostics",
                    action(c, "Open Console", Kind::Secondary, Some(Message::Console(None))),
                ),
                row_of(
                    "Quick Setup",
                    "The three screens of the first start, with what you have now.",
                    "tour wizard onboarding",
                    action(c, "Open again", Kind::Secondary, Some(Message::Setup(Some(0)))),
                ),
            ],
        ),
        (part("This computer", "Say this when you ask for help."), vec![row_of("Vision", about_computer(), "version system memory", space())]),
    ]
}

/// The system a crash report names
pub fn system() -> String {
    sysinfo::System::long_os_version().unwrap_or_else(|| std::env::consts::OS.to_owned())
}

/// This launcher and this computer
fn about_computer() -> &'static str {
    static ABOUT: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
        let system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        let release = if cfg!(debug_assertions) { "dev" } else { "release" };
        let processor = system.cpus().first().map_or("", |cpu| cpu.brand());
        // Without its clock, which is in the name of Intel's
        let processor = processor.split(" CPU @").next().unwrap_or_default().trim();
        format!(
            "Vision {} ({release})\n{}\n{processor}\n{} MB of memory",
            env!("CARGO_PKG_VERSION"),
            System::long_os_version().unwrap_or_default(),
            system.total_memory() / (1 << 20),
        )
    });
    &ABOUT
}

/// The active account with its skin, and the list of all of them
fn accounts_page(app: &App) -> Element<'_, Message> {
    let c = app.part();
    let active = app.active_account();
    let body: Element<'_, Message> = match &app.body {
        Some(body) => mouse_area(image(body.clone()).opacity(c.alpha).width(160).height(260))
            .on_press(Message::SkinGrabbed)
            .on_move(Message::SkinMoved)
            .on_release(Message::SkinDropped)
            .on_exit(Message::SkinDropped)
            .interaction(iced::mouse::Interaction::Grab)
            .into(),
        None => container(icon(c, Icon::Users, 48.0, fade(c.muted, 0.6)))
            .center_x(160)
            .center_y(260)
            .into(),
    };
    let body = container(body).style(move |_| container::Style {
        background: Some(c.component.scale_alpha(0.45).into()),
        border: border(c.border, c.corner(12.0)),
        ..container::Style::default()
    });
    let hint = if app.body.is_some() { "Drag to rotate" } else { " " };
    let body = column![body, text(hint).size(11).color(c.muted)]
        .spacing(8)
        .align_x(Center);

    let kind = match active {
        Some(account) if account.needs_sign_in() => "Signed out. Sign in again to play.",
        Some(_) => "Microsoft",
        None => "Add the Microsoft account that owns Minecraft.",
    };
    let mut words = column![
        text("ACTIVE ACCOUNT").size(11).color(c.muted),
        text(active.map_or("Not signed in", |account| account.username.as_str()))
            .size(26)
            .font(semibold())
            .color(c.text),
        text(kind).size(13).color(c.muted),
        space().height(8),
    ]
    .spacing(5);
    words = match &app.sign_in {
        crate::SignIn::Idle => words
            .push(
                button(
                    row![
                        icon(c, Icon::Globe, 16.0, c.on_accent),
                        text("Add Microsoft").size(15).font(medium())
                    ]
                    .spacing(7)
                    .align_y(Center),
                )
                .padding([7, 13])
                .on_press(Message::SignIn)
                .style(move |_, status| button_style(c, Kind::Primary, status)),
            )
            .push(
                text("Opens Microsoft's page in your browser. Vision never sees your password.")
                    .size(12)
                    .color(c.muted),
            ),
        crate::SignIn::Starting => {
            words.push(text("Opening your browser…").size(14).color(c.text))
        }
        crate::SignIn::Waiting(session) => words
            .push(text("Finish in your browser").size(14).font(medium()).color(c.text))
            .push(
                text(format!(
                    "Or open {} on any device and enter {}.",
                    session.verification_uri(),
                    session.user_code()
                ))
                .size(12)
                .color(c.muted),
            )
            .push(
                row![
                    action(c, "Open again", Kind::Secondary, Some(Message::OpenSignInPage)),
                    action(c, "Cancel", Kind::Secondary, Some(Message::CancelSignIn)),
                ]
                .spacing(8),
            ),
    };
    let top = container(row![body, words].spacing(16).align_y(Center))
        .padding(16)
        .width(Fill)
        .style(card(c));

    let mut list = column![
        top,
        container(text("YOUR ACCOUNTS").size(12).font(medium()).color(c.muted))
            .padding(iced::Padding::ZERO.top(14).bottom(2)),
    ]
    .spacing(8);
    if app.accounts.is_empty() {
        list = list.push(text("No accounts yet.").size(13).color(c.muted));
    }
    for account in &app.accounts {
        list = list.push(account_row(app, account, active.map(|a| a.id) == Some(account.id)));
    }
    list.into()
}

fn account_row<'a>(
    app: &'a App,
    account: &'a vision_auth::MinecraftAccount,
    active: bool,
) -> Element<'a, Message> {
    let c = app.part();
    let face: Element<'_, Message> = match app.skins.get(&account.id) {
        Some(skin) => image(skin.face.clone()).opacity(c.alpha).width(32).height(32).border_radius(c.corner(6.0)).into(),
        None => container(icon(c, Icon::Users, 18.0, c.muted)).center(32).into(),
    };
    let mut name = row![text(&account.username).size(15).font(medium()).color(c.text)]
        .spacing(8)
        .align_y(Center);
    if active {
        let badge = row![
            icon(c, Icon::Check, 11.0, c.accent),
            text("Default").size(10).color(c.accent)
        ];
        name = name.push(
            container(badge.spacing(4).align_y(Center))
                .padding([2, 8])
                .style(move |_| container::Style {
                    background: Some(fade(c.accent, 0.12).into()),
                    border: border(c.accent, c.corner(10.0)),
                    ..container::Style::default()
                }),
        );
    }
    let about = if account.needs_sign_in() {
        "Signed out. Sign in again to play.".to_owned()
    } else {
        format!("Microsoft · {}", account.id)
    };
    let mut controls = row![].spacing(8).align_y(Center);
    if !active {
        controls = controls.push(action(
            c,
            "Use",
            Kind::Secondary,
            Some(Message::UseAccount(account.id)),
        ));
    }
    controls = controls.push(icon_button(
        c,
        Icon::Trash,
        (!app.playing()).then_some(Message::RemoveAccount(account.id)),
    ));
    container(
        row![
            face,
            column![name, text(about).size(11).color(c.muted)].spacing(4).width(Fill),
            controls,
        ]
        .spacing(12)
        .align_y(Center),
    )
    .padding([13, 12])
    .width(Fill)
    .style(move |_| container::Style {
        background: Some(c.elevated.into()),
        border: border(if active { c.accent } else { c.border }, c.corner(12.0)),
        ..container::Style::default()
    })
    .into()
}
