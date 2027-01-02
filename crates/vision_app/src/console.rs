//! The console: what the launcher and each game say, as it happens. All of it stays on this
//! computer, and tokens are never shown.
use std::path::PathBuf;

use iced::widget::{column, container, pick_list, row, scrollable, space};
use iced::{Center, Element, Fill, Font, Padding, Task};
use vision_engine::console::{self, Level, Line};
use vision_engine::sessions::{self, Session};

use crate::chrome::{DOCK, back};
use crate::ui::{Colors, Kind, action, border, fade, grand, medium, regular, search_input, text, toggle};
use crate::{App, Message, Page, words};

/// Drawing more would make the page slow
const SHOWN: usize = 500;

#[derive(Default)]
pub struct Console {
    /// The game it shows; the launcher itself without one
    pub of: Option<i64>,
    pub errors_only: bool,
    lines: Vec<Line>,
    sessions: Vec<Session>,
    /// How long the log was and when it changed, so that nothing is read twice
    seen: Option<(PathBuf, u64, Option<std::time::SystemTime>)>,
    /// What the last press on a button did
    note: Option<String>,
}

/// What can be chosen: a game by its profile and when it started, so that two of one profile are
/// two
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    of: Option<i64>,
    label: String,
}

impl std::fmt::Display for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn source(session: &Session) -> Source {
    use chrono::{DateTime, Local, Utc};
    let at = DateTime::<Utc>::from_timestamp_millis(session.id).unwrap_or_default().with_timezone(&Local);
    let state = match (&session.error, session.ended) {
        (Some(_), _) => ", ended with an error",
        (None, true) => "",
        (None, false) => ", open",
    };
    Source { of: Some(session.id), label: format!("{}, {}{state}", session.profile, at.format("%d %b %H:%M:%S")) }
}

impl Console {
    /// Shows a game's log, or the launcher's
    pub fn open(&mut self, of: Option<i64>) {
        self.sessions = sessions::all();
        // A start that failed before there was a game is in the launcher's log
        self.of = of.filter(|id| self.sessions.iter().any(|session| session.id == *id));
        self.seen = None;
        self.note = None;
        self.look();
    }

    fn path(&self) -> Option<PathBuf> {
        match self.of {
            Some(id) => sessions::log_of(id).ok(),
            None => console::launcher_log().ok(),
        }
    }

    /// Reads the log again when there is more of it
    pub fn look(&mut self) {
        let Some(path) = self.path() else { return };
        let about = std::fs::metadata(&path).ok();
        let seen = (path, about.as_ref().map_or(0, std::fs::Metadata::len), about.and_then(|a| a.modified().ok()));
        if self.seen.as_ref() != Some(&seen) {
            self.lines = console::tail(&seen.0);
            self.seen = Some(seen);
            self.sessions = sessions::all();
        }
    }

    fn filtered(&self, search: &str) -> Vec<&Line> {
        let search = search.trim().to_lowercase();
        let keep = |line: &&Line| {
            (!self.errors_only || line.level == Level::Error)
                && (search.is_empty() || line.text.to_lowercase().contains(&search))
        };
        self.lines.iter().filter(keep).collect()
    }

    fn written(&self, search: &str) -> String {
        self.filtered(search).iter().map(|line| format!("{}\n", line.text)).collect()
    }

    pub fn copy(&mut self, search: &str) -> Task<Message> {
        self.note = Some("Copied.".to_owned());
        iced::clipboard::write(self.written(search))
    }

    pub fn save(&self, search: &str) -> Task<Message> {
        let log = self.written(search);
        let name = self.of.map_or_else(|| "vision-launcher.log".to_owned(), |id| format!("vision-game-{id}.log"));
        Task::perform(
            async move {
                let dialog = rfd::AsyncFileDialog::new().set_title("Save the log").set_file_name(name);
                let Some(file) = dialog.save_file().await else { return Ok(false) };
                file.write(log.as_bytes()).await.map(|()| true).map_err(words)
            },
            Message::LogSaved,
        )
    }

    pub fn saved(&mut self, saved: bool) {
        self.note = saved.then(|| "Saved.".to_owned());
    }
}

fn picker(c: Colors, console: &Console) -> Element<'_, Message> {
    let launcher = Source { of: None, label: "Launcher".to_owned() };
    let mut all = vec![launcher.clone()];
    all.extend(console.sessions.iter().map(source));
    let now = all.iter().find(|source| source.of == console.of).cloned().unwrap_or(launcher);
    pick_list(all, Some(now), |source| Message::ConsoleOf(source.of))
        .width(360)
        .padding([8, 12])
        .text_size(13)
        .font(regular())
        .style(move |_, _| pick_list::Style {
            text_color: c.text,
            placeholder_color: c.muted,
            handle_color: c.muted,
            background: c.component.into(),
            border: border(c.border, c.corner(8.0)),
        })
        .menu_style(move |_| iced::overlay::menu::Style {
            background: c.component.into(),
            border: border(c.border, c.corner(8.0)),
            text_color: c.text,
            selected_text_color: c.on_accent,
            selected_background: c.accent.into(),
            shadow: iced::Shadow::default(),
        })
        .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let console = &app.console;
    let lines = console.filtered(&app.search);
    let head = column![
        back(c, "Back to Home".to_owned(), Page::Home),
        row![
            text("Console").size(34).font(grand()).color(c.text).width(Fill),
            action(c, "Ask for help on Discord", Kind::Secondary, Some(Message::Discord)),
            action(c, "Copy", Kind::Secondary, (!lines.is_empty()).then_some(Message::CopyLog)),
            action(c, "Save log", Kind::Secondary, (!lines.is_empty()).then_some(Message::SaveLog)),
        ]
        .spacing(8)
        .align_y(Center),
    ]
    .spacing(4);
    let bar = row![
        picker(c, console),
        search_input(c, "Search the log", &app.search, 240),
        toggle(c, console.errors_only, Message::ErrorsOnly),
        text("Errors only").size(13).color(c.text),
        space().width(Fill),
        text(console.note.as_deref().unwrap_or(match lines.len() {
            0 => "Nothing here yet.",
            n if n > SHOWN => "The newest lines. Copy and Save take all of them.",
            _ => "",
        }))
        .size(12)
        .color(c.muted),
    ]
    .spacing(12)
    .align_y(Center);

    let mono = Font::MONOSPACE;
    let mut log = column![].spacing(2).width(Fill);
    for line in lines.iter().skip(lines.len().saturating_sub(SHOWN)) {
        let ink = match line.level {
            Level::Error => c.danger,
            Level::Warning => c.text,
            Level::Other => c.muted,
        };
        log = log.push(iced::widget::text(line.text.as_str()).size(12).font(mono).color(ink));
    }
    let log = scrollable(container(log).padding(16)).anchor_bottom().width(Fill).height(Fill);
    let log = container(log).width(Fill).height(Fill).style(move |_| container::Style {
        background: Some(fade(c.elevated, 1.0).into()),
        border: border(c.border, c.corner(12.0)),
        ..container::Style::default()
    });
    let foot = text("Tokens and your user name are hidden. Nothing leaves this computer.")
        .size(12)
        .font(medium())
        .color(c.muted);
    container(column![head, bar, log, foot].spacing(14))
        .padding(Padding::from([10.0, 48.0]).bottom(DOCK))
        .into()
}
