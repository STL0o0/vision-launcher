//! Settings, laid out like OneClient's: grouped tabs on the left, a search box, and one card
//! per setting with its own reset. Rows are plain data, so search covers every tab.
use iced::widget::{button, column, container, row, scrollable, space, text};
use iced::{Border, Center, Element, Fill, Shrink};
use vision_engine::settings::{Mode, Settings, WhilePlaying};
use vision_engine::storage::format_bytes;

use crate::ui::{
    Colors, Icon, Kind, MEDIUM, SEMIBOLD, action, border, button_style, card, dropdown, icon,
    icon_button, input, parse_hex, toggle,
};
use crate::{App, Folder, Message, Page, Tab};

const GROUPS: [(&str, &[Tab]); 2] = [
    (
        "Launcher",
        &[Tab::Launcher, Tab::Java, Tab::Storage, Tab::Appearance],
    ),
    ("Game", &[Tab::Minecraft, Tab::Accounts]),
];

const ACCENTS: [&str; 6] = [
    "#2B4BFF", "#8B5CF6", "#EC4899", "#F97316", "#10B981", "#06B6D4",
];

const WHILE_PLAYING: &[WhilePlaying] = &WhilePlaying::ALL;

impl Tab {
    fn icon(self) -> Icon {
        match self {
            Self::Launcher => Icon::Rocket,
            Self::Java => Icon::Code,
            Self::Storage => Icon::Database,
            Self::Appearance => Icon::Brush,
            Self::Minecraft => Icon::Sliders,
            Self::Accounts => Icon::Users,
        }
    }
}

struct Row<'a> {
    tab: Tab,
    section: &'static str,
    icon: Icon,
    title: String,
    description: String,
    control: Element<'a, Message>,
}

pub fn view(app: &App, tab: Tab) -> Element<'_, Message> {
    let c = app.colors();
    let query = app.search.trim().to_lowercase();
    let searching = !query.is_empty();

    let header = row![
        text(if searching { "Search" } else { tab.label() })
            .size(30)
            .font(SEMIBOLD)
            .width(Fill),
        input(c, "Search settings", &app.search, 256, Message::Search),
    ]
    .spacing(12)
    .align_y(Center);

    let mut list = column![].spacing(4).width(Fill);
    let mut section = None;
    let mut shown = 0;
    for row in rows(app) {
        let keep = if searching {
            row.title.to_lowercase().contains(&query)
                || row.description.to_lowercase().contains(&query)
        } else {
            row.tab == tab
        };
        if !keep {
            continue;
        }
        shown += 1;
        let heading = if searching {
            row.tab.label()
        } else {
            row.section
        };
        if section != Some(heading) {
            list = list.push(section_header(c, heading));
            section = Some(heading);
        }
        list = list.push(card_row(c, row));
    }
    if shown == 0 {
        list = list.push(text("No setting matches your search.").size(14).color(c.muted));
    }

    row![
        sidebar(c, tab),
        column![
            header,
            scrollable(container(list).padding(iced::Padding::ZERO.right(16)))
                .height(Fill)
                .width(Fill)
        ]
        .spacing(16)
        .width(Fill),
    ]
    .spacing(32)
    .into()
}

fn sidebar<'a>(c: Colors, active: Tab) -> Element<'a, Message> {
    let mut list = column![].spacing(2).width(210);
    for (label, tabs) in GROUPS {
        list = list.push(section_header(c, label));
        for &tab in tabs {
            let on = tab == active;
            let ink = if on { c.text } else { c.muted };
            list = list.push(
                button(
                    row![
                        icon(tab.icon(), 17.0, ink),
                        text(tab.label()).size(14).font(MEDIUM).color(ink)
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .width(Fill)
                .padding([7, 10])
                .on_press(Message::Open(Page::Settings(tab)))
                .style(move |_, status| {
                    let kind = if on { Kind::Secondary } else { Kind::Ghost };
                    button_style(c, kind, status)
                }),
            );
        }
    }
    list.into()
}

fn section_header<'a>(c: Colors, label: &'a str) -> Element<'a, Message> {
    container(text(label).size(13).font(MEDIUM).color(c.muted))
        .padding(iced::Padding::ZERO.top(12).bottom(6).left(2))
        .into()
}

fn card_row(c: Colors, item: Row<'_>) -> Element<'_, Message> {
    container(
        row![
            icon(item.icon, 20.0, c.text),
            column![
                text(item.title).size(15).font(MEDIUM),
                text(item.description).size(12).color(c.muted),
            ]
            .spacing(2)
            .width(Fill),
            item.control,
        ]
        .spacing(16)
        .align_y(Center),
    )
    .padding([12, 16])
    .width(Fill)
    .style(card(c))
    .into()
}

/// A control with a button that puts its setting back to the default
fn resettable<'a>(
    app: &App,
    control: Element<'a, Message>,
    reset: impl Fn(&mut Settings, Settings),
) -> Element<'a, Message> {
    let mut back = app.settings.clone();
    reset(&mut back, Settings::default());
    let message = (back != app.settings).then(|| Message::Change(Box::new(back)));
    row![control, icon_button(app.colors(), Icon::Reset, message)]
        .spacing(8)
        .align_y(Center)
        .into()
}

/// Builds the message for one changed field
fn change<T, F: Fn(&mut Settings, T)>(
    settings: &Settings,
    set: F,
) -> impl Fn(T) -> Message + use<T, F> {
    let settings = settings.clone();
    move |value| {
        let mut next = settings.clone();
        set(&mut next, value);
        Message::Change(Box::new(next))
    }
}

fn rows(app: &App) -> Vec<Row<'_>> {
    let mut rows = launcher(app);
    rows.extend(java(app));
    rows.extend(storage(app));
    rows.extend(appearance(app));
    rows.extend(minecraft(app));
    rows.extend(accounts(app));
    rows
}

fn launcher(app: &App) -> Vec<Row<'_>> {
    let (c, s) = (app.colors(), &app.settings);
    let row = |section, icon, title: &str, description: String, control| Row {
        tab: Tab::Launcher,
        section,
        icon,
        title: title.to_owned(),
        description,
        control,
    };
    let engine = vision_engine::horizon::installed_build().map_or_else(
        || "Installed the first time you press Play.".to_owned(),
        |build| {
            format!(
                "Plays Minecraft {}. Build {build}, checked for updates every 6 hours.",
                vision_engine::horizon::minecraft_version().unwrap_or_default()
            )
        },
    );
    let busy = app.stage.is_some() || app.updating;
    vec![
        row(
            "General",
            Icon::Rocket,
            "Horizon engine",
            engine,
            action(
                c,
                if app.updating { "Updating…" } else { "Update now" },
                Kind::Secondary,
                (!busy).then_some(Message::UpdateHorizon),
            ),
        ),
        row(
            "General",
            Icon::Maximize,
            "Start maximized",
            "Open the launcher window maximized. Applies on restart.".to_owned(),
            resettable(
                app,
                toggle(c, s.start_maximized, change(s, |s, on| s.start_maximized = on)),
                |s, d| s.start_maximized = d.start_maximized,
            ),
        ),
        row(
            "System",
            Icon::Eye,
            "While playing",
            "What the launcher window does once the game is running.".to_owned(),
            resettable(
                app,
                dropdown(
                    c,
                    WHILE_PLAYING,
                    s.while_playing,
                    change(s, |s, choice| s.while_playing = choice),
                ),
                |s, d| s.while_playing = d.while_playing,
            ),
        ),
        row(
            "Folders and files",
            Icon::Folder,
            "Launcher folder",
            app.data_dir.clone(),
            action(
                c,
                "Open",
                Kind::Secondary,
                Some(Message::OpenFolder(Folder::Data)),
            ),
        ),
    ]
}

fn java(app: &App) -> Vec<Row<'_>> {
    let c = app.colors();
    let mut rows = vec![Row {
        tab: Tab::Java,
        section: "Add runtime",
        icon: Icon::Code,
        title: "Find Java".to_owned(),
        description:
            "Horizon runs without Java. Java is only used once per update, to prepare its files."
                .to_owned(),
        control: row![
            action(c, "Add from folder", Kind::Secondary, Some(Message::PickJava)),
            action(
                c,
                if app.scanning { "Scanning…" } else { "Scan" },
                Kind::Secondary,
                (!app.scanning).then_some(Message::ScanJava)
            ),
        ]
        .spacing(8)
        .into(),
    }];
    if app.runtimes.is_empty() {
        rows.push(Row {
            tab: Tab::Java,
            section: "Installed runtimes",
            icon: Icon::Cube,
            title: "No Java runtimes yet".to_owned(),
            description: "Vision downloads the right one when it needs it.".to_owned(),
            control: space().into(),
        });
    }
    rows.extend(app.runtimes.iter().map(|runtime| {
        // Removing one that Vision installed deletes its files, so the button says so
        let managed = vision_java::is_launcher_managed(std::path::Path::new(&runtime.absolute_path));
        Row {
            tab: Tab::Java,
            section: "Installed runtimes",
            icon: Icon::Cube,
            title: format!("Java {} ({})", runtime.major, runtime.version),
            description: runtime.absolute_path.clone(),
            control: action(
                c,
                if managed {
                    "Delete files"
                } else {
                    "Remove from list"
                },
                if managed {
                    Kind::Danger
                } else {
                    Kind::Secondary
                },
                app.stage
                    .is_none()
                    .then(|| Message::RemoveJava(runtime.absolute_path.clone())),
            ),
        }
    }));
    rows
}

fn storage(app: &App) -> Vec<Row<'_>> {
    let c = app.colors();
    let row = |section, icon, title: &str, description: String, control| Row {
        tab: Tab::Storage,
        section,
        icon,
        title: title.to_owned(),
        description,
        control,
    };
    let Some(usage) = &app.usage else {
        return vec![row(
            "What's using space",
            Icon::Database,
            "Measuring disk usage…",
            String::new(),
            space().into(),
        )];
    };
    let free = usage.reclaimable > 0 && app.stage.is_none() && !app.updating;
    let mut rows = vec![row(
        "Free up space",
        Icon::Trash,
        "Old Horizon builds",
        if usage.reclaimable > 0 {
            format!(
                "{} in builds Vision no longer uses.",
                format_bytes(usage.reclaimable)
            )
        } else {
            "Nothing to free up.".to_owned()
        },
        action(c, "Clean up", Kind::Danger, free.then_some(Message::CleanUp)),
    )];
    if usage.parts.is_empty() {
        rows.push(row(
            "What's using space",
            Icon::Database,
            "Nothing stored yet",
            "Minecraft is downloaded the first time you press Play.".to_owned(),
            space().into(),
        ));
    }
    let total: u64 = usage.parts.iter().map(|(_, bytes)| bytes).sum();
    rows.extend(usage.parts.iter().map(|(label, bytes)| {
        row(
            "What's using space",
            Icon::Database,
            label,
            format!("{}% of the total", bytes * 100 / total.max(1)),
            text(format_bytes(*bytes)).size(14).font(MEDIUM).into(),
        )
    }));
    rows
}

fn appearance(app: &App) -> Vec<Row<'_>> {
    let (c, s) = (app.colors(), &app.settings);
    let mode = |label, mode| {
        let kind = if s.mode == mode {
            Kind::Primary
        } else {
            Kind::Secondary
        };
        action(c, label, kind, Some(change(s, |s, mode| s.mode = mode)(mode)))
    };
    let mut swatches = row![].spacing(6).align_y(Center);
    for hex in ACCENTS {
        let color = parse_hex(hex).unwrap_or(c.accent);
        let on = s.accent.eq_ignore_ascii_case(hex);
        swatches = swatches.push(
            button(space().width(12).height(12))
                .padding(6)
                .on_press(change(s, |s, hex: &str| s.accent = hex.to_owned())(hex))
                .style(move |_, _| button::Style {
                    background: Some(color.into()),
                    border: Border {
                        width: if on { 2.0 } else { 0.0 },
                        ..border(c.text, 12.0)
                    },
                    ..button::Style::default()
                }),
        );
    }
    let hex = input(
        c,
        "#2B4BFF",
        &s.accent,
        96,
        change(s, |s, hex| s.accent = hex),
    );
    vec![
        Row {
            tab: Tab::Appearance,
            section: "Theme",
            icon: Icon::Moon,
            title: "Theme".to_owned(),
            description: "Dark or light.".to_owned(),
            control: resettable(
                app,
                row![mode("Dark", Mode::Dark), mode("Light", Mode::Light)]
                    .spacing(6)
                    .into(),
                |s, d| s.mode = d.mode,
            ),
        },
        Row {
            tab: Tab::Appearance,
            section: "Theme",
            icon: Icon::Paint,
            title: "Accent color".to_owned(),
            description: if parse_hex(&s.accent).is_some() {
                "Used for buttons and switches.".to_owned()
            } else {
                "Type a color as #RRGGBB.".to_owned()
            },
            control: resettable(
                app,
                row![swatches, hex].spacing(12).align_y(Center).into(),
                |s, d| s.accent = d.accent,
            ),
        },
    ]
}

fn minecraft(app: &App) -> Vec<Row<'_>> {
    let (c, s) = (app.colors(), &app.settings);
    let row = |section, icon, title: &str, description: &str, control| Row {
        tab: Tab::Minecraft,
        section,
        icon,
        title: title.to_owned(),
        description: description.to_owned(),
        control,
    };
    let pixels = |value: u32, set: fn(&mut Settings, u32)| {
        let shown = if value == 0 {
            String::new()
        } else {
            value.to_string()
        };
        let change = change(s, set);
        input(c, "0", &shown, 72, move |typed| {
            let digits: String = typed.chars().filter(char::is_ascii_digit).take(5).collect();
            change(digits.parse().unwrap_or(0))
        })
    };
    let command = |value: &str, hint: &str, set: fn(&mut Settings, String)| {
        input(c, hint, value, 260, change(s, set)).into()
    };
    vec![
        row(
            "Game",
            Icon::Maximize,
            "Force fullscreen",
            "Start Minecraft in fullscreen.",
            resettable(
                app,
                toggle(c, s.fullscreen, change(s, |s, on| s.fullscreen = on)),
                |s, d| s.fullscreen = d.fullscreen,
            ),
        ),
        row(
            "Game",
            Icon::Layout,
            "Resolution",
            "The game window's size in pixels.",
            resettable(
                app,
                row![
                    pixels(s.width, |s, width| s.width = width),
                    text("×").color(c.muted),
                    pixels(s.height, |s, height| s.height = height),
                ]
                .spacing(8)
                .align_y(Center)
                .into(),
                |s, d| {
                    s.width = d.width;
                    s.height = d.height;
                },
            ),
        ),
        row(
            "Game",
            Icon::Cube,
            "Vision's mods",
            "Install Vision's title screen and sprint toggle. Turn each one on or off in the game, under Options > Mods.",
            resettable(
                app,
                toggle(c, s.vision_mods, change(s, |s, on| s.vision_mods = on)),
                |s, d| s.vision_mods = d.vision_mods,
            ),
        ),
        row(
            "Process",
            Icon::Code,
            "Environment variables",
            "Extra variables for the game, as KEY=value pairs separated by spaces.",
            resettable(
                app,
                command(&s.environment, "KEY=value", |s, value| s.environment = value),
                |s, d| s.environment = d.environment,
            ),
        ),
        row(
            "Process",
            Icon::FilePlus,
            "Pre-launch command",
            "Runs before the game. If it fails, the game doesn't start.",
            resettable(
                app,
                command(&s.pre_launch, "None", |s, value| s.pre_launch = value),
                |s, d| s.pre_launch = d.pre_launch,
            ),
        ),
        row(
            "Process",
            Icon::Wrap,
            "Wrapper command",
            "A program that starts the game for you.",
            resettable(
                app,
                command(&s.wrapper, "None", |s, value| s.wrapper = value),
                |s, d| s.wrapper = d.wrapper,
            ),
        ),
        row(
            "Process",
            Icon::FileX,
            "Post-exit command",
            "Runs after the game closes, while Vision is still open.",
            resettable(
                app,
                command(&s.post_exit, "None", |s, value| s.post_exit = value),
                |s, d| s.post_exit = d.post_exit,
            ),
        ),
    ]
}

fn accounts(app: &App) -> Vec<Row<'_>> {
    let c = app.colors();
    let row = |section, icon, title: String, description: String, control| Row {
        tab: Tab::Accounts,
        section,
        icon,
        title,
        description,
        control,
    };
    let mut rows = vec![match &app.sign_in {
        crate::SignIn::Idle => row(
            "Add account",
            Icon::Globe,
            "Microsoft account".to_owned(),
            "Opens Microsoft's sign-in page in your browser. Vision never sees your password."
                .to_owned(),
            action(c, "Sign in", Kind::Primary, Some(Message::SignIn)),
        ),
        crate::SignIn::Starting => row(
            "Add account",
            Icon::Globe,
            "Opening your browser…".to_owned(),
            String::new(),
            space().into(),
        ),
        crate::SignIn::Waiting(session) => row(
            "Add account",
            Icon::Globe,
            "Finish in your browser".to_owned(),
            format!(
                "Or open {} on any device and enter {}.",
                session.verification_uri(),
                session.user_code()
            ),
            row![
                action(c, "Open again", Kind::Secondary, Some(Message::OpenSignInPage)),
                action(c, "Cancel", Kind::Secondary, Some(Message::CancelSignIn)),
            ]
            .spacing(8)
            .width(Shrink)
            .into(),
        ),
    }];
    let active = app.active_account().map(|account| account.id);
    rows.extend(app.accounts.iter().map(|account| {
        let is_active = active == Some(account.id);
        let description = if account.needs_sign_in() {
            "Signed out. Sign in again to play."
        } else if is_active {
            "Active account"
        } else {
            "Microsoft"
        };
        let mut controls = row![].spacing(8).align_y(Center);
        if !is_active {
            controls = controls.push(action(
                c,
                "Use",
                Kind::Secondary,
                Some(Message::UseAccount(account.id)),
            ));
        }
        controls = controls.push(action(
            c,
            "Remove",
            Kind::Danger,
            app.stage
                .is_none()
                .then_some(Message::RemoveAccount(account.id)),
        ));
        row(
            "Your accounts",
            if is_active { Icon::Check } else { Icon::Users },
            account.username.clone(),
            description.to_owned(),
            controls.into(),
        )
    }));
    rows
}
