//! A crash report, word for word as it is sent. Nobody has to send one.
use iced::widget::{column, container, row, scrollable, space};
use iced::{Center, Element, Fill, Font, Padding};
use vision_engine::online::{self, Report};
use vision_engine::sessions;

use crate::chrome::{DOCK, back};
use crate::ui::{Kind, action, border, fade, grand, text};
use crate::{App, Message, settings_view};

/// What became of it
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sent {
    Not,
    Sending,
    Yes,
    Failed(String),
}

impl App {
    fn names(&self) -> Vec<String> {
        self.accounts.iter().map(|account| account.username.clone()).collect()
    }

    /// The report of the game `id` that crashed. None when it never got to run
    pub fn report_of(&self, id: i64) -> Option<Report> {
        let session = sessions::all().into_iter().find(|session| session.id == id)?;
        let system = settings_view::system();
        Some(online::of_game(&session, env!("CARGO_PKG_VERSION"), &system, &self.names()))
    }

    /// The game that crashed last
    pub fn last_crash(&self) -> Option<i64> {
        sessions::all().into_iter().find(|session| session.error.is_some()).map(|session| session.id)
    }

    /// The report of the launcher itself, when it crashed the last time
    pub fn own_report(&self) -> Option<Report> {
        online::of_launcher(env!("CARGO_PKG_VERSION"), &settings_view::system(), &self.names())
    }
}

pub fn view(app: &App) -> Element<'_, Message> {
    let (c, _) = app.coming(app.coming.page, 0);
    let (words, state) = match &app.report {
        Some((report, sent)) => (report.words(), sent.clone()),
        None => ("Nothing has crashed yet.".to_owned(), Sent::Not),
    };
    let send = (app.report.is_some() && matches!(state, Sent::Not | Sent::Failed(_))).then_some(Message::SendReport);
    let label = match &state {
        Sent::Sending => "Sending...",
        Sent::Yes => "Sent",
        Sent::Not | Sent::Failed(_) => "Send this report",
    };
    let head = column![
        back(c, format!("Back to {}", app.before.label()), app.before),
        row![
            text("Crash report").size(34).font(grand()).color(c.text).width(Fill),
            action(c, "Get help on Discord", Kind::Secondary, Some(Message::Discord)),
            action(c, label, Kind::Primary, send),
        ]
        .spacing(8)
        .align_y(Center),
        text("This is everything that is sent, word for word. Names, addresses and tokens are taken out. It goes to Vision's developers and is deleted after 30 days.")
            .size(13)
            .color(c.muted),
    ]
    .spacing(6);
    let log = container(iced::widget::text(words).size(12).font(Font::MONOSPACE).color(c.text)).padding(16);
    let log = container(scrollable(log).width(Fill).height(Fill)).width(Fill).height(Fill).style(move |_| container::Style {
        background: Some(fade(c.elevated, 1.0).into()),
        border: border(c.border, c.corner(12.0)),
        ..container::Style::default()
    });
    let foot: Element<'_, Message> = match state {
        Sent::Failed(why) => text(why).size(13).color(c.danger).into(),
        Sent::Yes => text("Thank you. It helps to find out what went wrong.").size(13).color(c.text).into(),
        Sent::Not | Sent::Sending => space().into(),
    };
    container(column![head, log, foot].spacing(14)).padding(Padding::from([10.0, 48.0]).bottom(DOCK)).into()
}
