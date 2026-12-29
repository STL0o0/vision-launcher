//! Settings, laid out like OneClient's: grouped tabs on the left, a search box, and one card
//! per setting with its own reset. Rows are plain data, so search covers every tab.
use iced::widget::{
    button, column, container, image, mouse_area, row, scrollable, space, text,
};
use iced::{Border, Center, Element, Fill};
use vision_engine::settings::{Mode, Settings, WhilePlaying};
use vision_engine::storage::format_bytes;

use crate::chrome::back;
use crate::ui::{
    Colors, Icon, Kind, MEDIUM, SEMIBOLD, action, border, button_style, card, dropdown, icon,
    fade, icon_button, input, notice, parse_hex, search_input, toggle,
};
use crate::{App, Folder, Message, News, Page, Tab, motion};

const GROUPS: [(&str, &[Tab]); 2] = [
    (
        "Launcher settings",
        &[Tab::Launcher, Tab::Java, Tab::Storage, Tab::Appearance],
    ),
    ("Game settings", &[Tab::Minecraft, Tab::Accounts]),
];

const ACCENTS: [&str; 6] = [
    "#2B4BFF", "#8B5CF6", "#EC4899", "#F97316", "#10B981", "#06B6D4",
];

const WHILE_PLAYING: &[WhilePlaying] = &WhilePlaying::ALL;

impl Tab {
    /// Its name in the sidebar and over its page
    pub fn title(self) -> &'static str {
        match self {
            Self::Launcher => "Launcher settings",
            Self::Minecraft => "Minecraft settings",
            _ => self.label(),
        }
    }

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
    let c = app.part();
    let query = app.search.trim().to_lowercase();
    let searching = !query.is_empty();

    let header = row![
        text(if searching { "Search" } else { tab.title() })
            .size(30)
            .font(SEMIBOLD)
            .color(c.text)
            .width(Fill),
        search_input(c, "Search settings...", &app.search, 256),
    ]
    .spacing(12)
    .align_y(Center);

    let mut list = column![].spacing(6).width(Fill);
    if tab == Tab::Accounts && !searching {
        let (_, seen) = app.coming(app.coming.part, 0);
        list = list.push(motion::rise(c, seen, accounts_page(app)));
    } else {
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
            // One after another; the colors come in together
            let (_, seen) = app.coming(app.coming.part, shown);
            shown += 1;
            let heading = if searching { row.tab.title() } else { row.section };
            if section != Some(heading) {
                list = list.push(motion::rise(c, seen, section_header(c, heading)));
                section = Some(heading);
            }
            list = list.push(motion::rise(c, seen, card_row(c, row)));
        }
        if shown == 0 {
            list = list.push(text("No setting matches your search.").size(14).color(c.muted));
        }
    }

    let mut page = column![header].spacing(16).width(Fill);
    if let Some(error) = &app.error {
        page = page.push(notice(c, error, c.danger));
    }
    page = page.push(
        scrollable(container(list).padding(iced::Padding::ZERO.right(14)))
            .height(Fill)
            .width(Fill),
    );
    row![sidebar(app, tab), container(page).padding([22, 0])]
        .spacing(40)
        .padding(iced::Padding::ZERO.left(32).right(26))
        .into()
}

fn sidebar(app: &App, active: Tab) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let label = format!("Back to {}", app.before.label());
    let mut list = column![back(c, label, app.before)].spacing(3).width(225).height(Fill);
    // The child of the column that is the chosen tab: the way back is the first
    let (mut at, mut count) = (None, 1);
    for (label, tabs) in GROUPS {
        list = list.push(section_header(c, label));
        count += 1;
        for &tab in tabs {
            let on = tab == active;
            if on {
                at = Some(count);
            }
            count += 1;
            list = list.push(
                button(
                    row![
                        icon(tab.icon(), 18.0, c.text),
                        text(tab.title()).size(15).color(c.text)
                    ]
                    .spacing(10)
                    .align_y(Center),
                )
                .width(Fill)
                .padding([7, 12])
                .on_press(Message::Open(Page::Settings(tab)))
                .style(move |_, status| {
                    let mut style = button_style(c, Kind::Ghost, status);
                    if on {
                        style.background = None;
                    }
                    style
                }),
            );
        }
    }
    let list = list
        .push(space::vertical())
        .push(text(about_computer()).size(12).color(c.muted).line_height(1.75))
        .push(space().height(24));
    motion::mark(c, at, c.elevated, Border::default().rounded(8), list)
}

/// The lines at the sidebar's foot: this launcher and this computer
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
            "Vision v{} ({release})\n{}\n{processor}\nRAM Total of {} MB",
            env!("CARGO_PKG_VERSION"),
            System::long_os_version().unwrap_or_default(),
            system.total_memory() / (1 << 20),
        )
    });
    &ABOUT
}

fn section_header<'a>(c: Colors, label: &'a str) -> Element<'a, Message> {
    container(text(label.to_uppercase()).size(11).font(MEDIUM).color(c.muted))
        .padding(iced::Padding::ZERO.top(12).bottom(4).left(6))
        .into()
}

fn card_row(c: Colors, item: Row<'_>) -> Element<'_, Message> {
    container(
        row![
            icon(item.icon, 20.0, c.text),
            column![
                text(item.title).size(15).font(MEDIUM).color(c.text),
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
    row![control, icon_button(app.part(), Icon::Reset, message)]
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
    let (c, s) = (app.part(), &app.settings);
    let row = |section, icon, title: &str, description: String, control| Row {
        tab: Tab::Launcher,
        section,
        icon,
        title: title.to_owned(),
        description,
        control,
    };
    let build = vision_engine::horizon::installed_build();
    let ours = build.as_deref() == Some(vision_engine::horizon::VISION_BUILD);
    let engine = build.map_or_else(
        || "Installed the first time you press Launch.".to_owned(),
        |build| {
            if ours {
                return format!(
                    "Plays Minecraft {} with Vision's own menus.",
                    vision_engine::horizon::minecraft_version().unwrap_or_default()
                );
            }
            format!(
                "Plays Minecraft {} with the game's own menus. Build {build}.",
                vision_engine::horizon::minecraft_version().unwrap_or_default()
            )
        },
    );
    let busy = app.stage.is_some() || app.updating;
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
    let check = action(c, label, kind, message);
    vec![
        row(
            "General",
            Icon::Rocket,
            "Vision engine",
            engine,
            space().into(),
        ),
        row("General", Icon::Rocket, "Vision", version, check),
        row(
            "General",
            Icon::Rocket,
            "Update by itself",
            "Looks for a newer Vision on GitHub when the launcher opens, and installs it."
                .to_owned(),
            resettable(
                app,
                toggle(c, s.auto_update, change(s, |s, on| s.auto_update = on)),
                |s, d| s.auto_update = d.auto_update,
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
    let c = app.part();
    let mut rows = vec![Row {
        tab: Tab::Java,
        section: "Add runtime",
        icon: Icon::Code,
        title: "Find Java".to_owned(),
        description:
            "Vision runs without Java. Java is only used once per update, to prepare its files."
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
    let c = app.part();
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
        "Old engine builds",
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
            "Minecraft is downloaded the first time you press Launch.".to_owned(),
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
    let (c, s) = (app.part(), &app.settings);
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
                    background: Some(fade(color, c.alpha).into()),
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
        Row {
            tab: Tab::Appearance,
            section: "Theme",
            icon: Icon::Layout,
            title: "Animations".to_owned(),
            description: "Pages glide in, and buttons and switches move.".to_owned(),
            control: resettable(
                app,
                toggle(c, s.animations, change(s, |s, on| s.animations = on)),
                |s, d| s.animations = d.animations,
            ),
        },
    ]
}

fn minecraft(app: &App) -> Vec<Row<'_>> {
    let (c, s) = (app.part(), &app.settings);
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
            "Install Vision's sprint toggle. Turn it on or off in the game, under Options > Mods.",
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

/// The accounts as the search finds them
fn accounts(app: &App) -> Vec<Row<'_>> {
    vec![Row {
        tab: Tab::Accounts,
        section: "Accounts",
        icon: Icon::Users,
        title: "Accounts".to_owned(),
        description: "Add a Microsoft account, or choose which one plays.".to_owned(),
        control: action(
            app.part(),
            "Open",
            Kind::Secondary,
            Some(Message::Open(Page::Settings(Tab::Accounts))),
        ),
    }]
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
        None => container(icon(Icon::Users, 48.0, fade(c.muted, 0.6)))
            .center_x(160)
            .center_y(260)
            .into(),
    };
    let body = container(body).style(move |_| container::Style {
        background: Some(c.component.scale_alpha(0.45).into()),
        border: border(c.border, 12.0),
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
            .font(SEMIBOLD)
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
                        icon(Icon::Globe, 16.0, c.on_accent),
                        text("Add Microsoft").size(15).font(MEDIUM)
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
            .push(text("Finish in your browser").size(14).font(MEDIUM).color(c.text))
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
        container(text("YOUR ACCOUNTS").size(12).font(MEDIUM).color(c.muted))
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
        Some(skin) => image(skin.face.clone()).opacity(c.alpha).width(32).height(32).border_radius(6).into(),
        None => container(icon(Icon::Users, 18.0, c.muted)).center(32).into(),
    };
    let mut name = row![text(&account.username).size(15).font(MEDIUM).color(c.text)]
        .spacing(8)
        .align_y(Center);
    if active {
        let badge = row![
            icon(Icon::Check, 11.0, c.accent),
            text("Default").size(10).color(c.accent)
        ];
        name = name.push(
            container(badge.spacing(4).align_y(Center))
                .padding([2, 8])
                .style(move |_| container::Style {
                    background: Some(fade(c.accent, 0.12).into()),
                    border: border(c.accent, 10.0),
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
        app.stage
            .is_none()
            .then_some(Message::RemoveAccount(account.id)),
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
        border: border(if active { c.accent } else { c.border }, 12.0),
        ..container::Style::default()
    })
    .into()
}
