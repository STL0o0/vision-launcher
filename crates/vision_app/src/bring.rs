//! Packs and settings from another launcher: where from, what there is, and what is here already.
use std::collections::HashSet;

use iced::widget::{checkbox, column, container, pick_list, row, scrollable, space};
use iced::{Center, Element, Fill, Padding, Task};
use vision_engine::bring::{self, Conflict, Done, Item, Kind as What, Source};
use vision_engine::storage::format_bytes;

use crate::chrome::{DOCK, back};
use crate::ui::{Colors, Kind, action, border, fade, grand, medium, notice, regular, segments, semibold, text};
use crate::{App, Message, Page, words};

#[derive(Default)]
pub struct Bring {
    sources: Option<Vec<Source>>,
    source: Option<Source>,
    items: Vec<Item>,
    /// Places in `items` that are left out
    out: HashSet<usize>,
    conflict: Conflict,
    works: bool,
    done: Option<Result<Done, String>>,
}

#[derive(Debug, Clone)]
pub enum Ask {
    Open,
    Found(Vec<Source>),
    From(Source),
    /// A folder by hand
    Choose,
    Chosen(Result<Option<Source>, String>),
    Looked(Source, Vec<Item>),
    Take(usize, bool),
    Conflict(Conflict),
    Go,
    Done(Result<Done, String>),
    Backup,
}

/// Looks at files away from the window's thread
fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, then: impl Fn(T) -> Ask + Send + 'static) -> Task<Message> {
    Task::perform(async move { tokio::task::spawn_blocking(work).await.ok() }, move |made| {
        made.map_or(Message::Nothing, |made| Message::Bring(then(made)))
    })
}

fn look(source: Source) -> Task<Message> {
    aside(
        move || {
            let here = vision_engine::instance_dir().unwrap_or_default();
            let items = bring::look(&source.folder, &here);
            (source, items)
        },
        |(source, items)| Ask::Looked(source, items),
    )
}

impl App {
    pub fn bring(&mut self, ask: Ask) -> Task<Message> {
        let state = &mut self.bring;
        match ask {
            Ask::Open => {
                *state = Bring { conflict: state.conflict, ..Bring::default() };
                let find = aside(bring::sources, Ask::Found);
                return Task::batch([Task::done(Message::Open(Page::Bring)), find]);
            }
            Ask::Found(sources) => {
                let first = sources.first().cloned();
                state.sources = Some(sources);
                if let Some(first) = first.filter(|_| state.source.is_none()) {
                    return look(first);
                }
            }
            Ask::From(source) => return look(source),
            Ask::Choose => {
                return Task::perform(
                    async {
                        let dialog = rfd::AsyncFileDialog::new().set_title("Choose instance folder");
                        let Some(folder) = dialog.pick_folder().await else { return Ok(None) };
                        bring::chosen(folder.path()).map(Some).map_err(words)
                    },
                    |chosen| Message::Bring(Ask::Chosen(chosen)),
                );
            }
            Ask::Chosen(Ok(None)) => {}
            Ask::Chosen(Ok(Some(source))) => {
                state.sources.get_or_insert_default().push(source.clone());
                return look(source);
            }
            Ask::Chosen(Err(error)) => self.fail(error),
            Ask::Looked(source, items) => {
                (state.source, state.items, state.done) = (Some(source), items, None);
                state.out.clear();
                self.error = None;
            }
            Ask::Take(at, on) => {
                if on { state.out.remove(&at) } else { state.out.insert(at) };
            }
            Ask::Conflict(conflict) => state.conflict = conflict,
            Ask::Go => {
                if self.playing() {
                    self.fail("Close Minecraft first: it would write its own settings over these.".to_owned());
                    return Task::none();
                }
                let state = &mut self.bring;
                state.works = true;
                let items: Vec<Item> = state.taken().cloned().collect();
                let conflict = state.conflict;
                let now = chrono::Local::now().format("%Y-%m-%d %H.%M.%S").to_string();
                return aside(
                    move || bring::bring(&items, &vision_engine::instance_dir()?, conflict, &now),
                    |done| Ask::Done(done.map_err(words)),
                );
            }
            Ask::Done(done) => (state.works, state.done) = (false, Some(done)),
            Ask::Backup => {
                if let Some(Ok(Done { backup: Some(backup), .. })) = &state.done
                    && let Err(error) = open::that_detached(backup)
                {
                    self.fail(words(error));
                }
            }
        }
        Task::none()
    }
}

impl Bring {
    fn taken(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().enumerate().filter(|(at, _)| !self.out.contains(at)).map(|(_, item)| item)
    }
}

fn from<'a>(c: Colors, state: &'a Bring) -> Element<'a, Message> {
    let sources = state.sources.as_deref().unwrap_or_default();
    pick_list(sources, state.source.clone(), |source| Message::Bring(Ask::From(source)))
        .placeholder(if state.sources.is_none() { "Looking..." } else { "No other launcher found" })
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
    let state = &app.bring;
    let ask = |ask| Some(Message::Bring(ask));
    let taken = state.taken().count();
    let label = match (state.works, taken) {
        (true, _) => "Bringing over...".to_owned(),
        (_, 0) => "Nothing chosen".to_owned(),
        (_, 1) => "Bring over 1 thing".to_owned(),
        (_, many) => format!("Bring over {many} things"),
    };
    let head = column![
        back(c, format!("Back to {}", app.before.label()), app.before),
        row![
            text("From another launcher").size(34).font(grand()).color(c.text).width(Fill),
            action(c, label, Kind::Primary, (taken > 0 && !state.works).then_some(Message::Bring(Ask::Go))),
        ]
        .align_y(Center),
        text("The other launcher keeps everything: files are copied, and nothing there is changed.").size(13).color(c.muted),
    ]
    .spacing(6);
    let bar = row![from(c, state), action(c, "Choose instance folder", Kind::Secondary, ask(Ask::Choose))].spacing(8);
    let mut page = column![head, bar].spacing(16);
    if let Some(error) = &app.error {
        page = page.push(notice(c, error, c.danger));
    }
    if let Some(done) = &state.done {
        page = page.push(result(c, done));
    }

    let mut list = column![].spacing(6).width(Fill);
    for kind in What::ALL {
        let of: Vec<(usize, &Item)> = state.items.iter().enumerate().filter(|(_, item)| item.kind == kind).collect();
        if of.is_empty() {
            continue;
        }
        let servers = state.items.iter().any(|item| item.kind == What::Servers);
        let title = match kind {
            What::Packs | What::Shaders => Some(kind.label()),
            What::Servers => Some("Settings"),
            What::Settings => (!servers).then_some("Settings"),
        };
        if let Some(title) = title {
            list = list.push(container(text(title).size(14).font(semibold()).color(c.text)).padding(Padding::ZERO.top(10)));
        }
        for (at, item) in of {
            let about = match (kind, item.here) {
                (What::Settings, true) => "Yours are kept in a backup",
                (What::Servers, true) => "You have a list already",
                (_, true) => "You have one of this name",
                _ => "",
            };
            let line = row![
                checkbox(!state.out.contains(&at))
                    .label(item.name.as_str())
                    .on_toggle_maybe((!state.works).then_some(move |on| Message::Bring(Ask::Take(at, on))))
                    .size(18)
                    .text_size(14)
                    .font(regular())
                    .style(move |_, status| {
                        let on = matches!(status, checkbox::Status::Active { is_checked: true } | checkbox::Status::Hovered { is_checked: true });
                        checkbox::Style {
                            background: if on { c.accent } else { c.component }.into(),
                            icon_color: c.on_accent,
                            border: border(c.border, c.corner(5.0)),
                            text_color: Some(c.text),
                        }
                    })
                    .width(Fill),
                text(about).size(12).color(c.muted),
                container(text(format_bytes(item.bytes)).size(12).color(c.muted)).width(80).align_right(80),
            ]
            .spacing(16)
            .align_y(Center);
            list = list.push(container(line).padding([10, 16]).width(Fill).style(move |_| container::Style {
                background: Some(fade(c.elevated, 1.0).into()),
                border: border(c.border, c.corner(10.0)),
                ..container::Style::default()
            }));
        }
    }
    if state.items.is_empty() && state.sources.is_some() {
        let why = "Nothing was found by itself. Choose the folder of an instance: the one with \"options.txt\" in it.";
        list = list.push(text(why).size(14).color(c.muted));
    }
    // Settings and the server list have their own way
    if state.items.iter().any(|item| item.here && item.kind != What::Settings) {
        let choices = [("Keep mine", Conflict::KeepMine), ("Keep both", Conflict::KeepBoth), ("Replace mine", Conflict::Replace)];
        let choices = choices.into_iter().map(|(label, which)| (label, state.conflict == which, Message::Bring(Ask::Conflict(which))));
        let about = match state.conflict {
            Conflict::KeepMine => "What you have stays, and the other one is left out.",
            Conflict::KeepBoth => "The other one gets a \"(2)\" in its name. Your server list stays.",
            Conflict::Replace => "Yours go into a backup folder first.",
        };
        page = page.push(
            row![
                text("When you have one already").size(13).font(medium()).color(c.text),
                segments(c, choices),
                text(about).size(12).color(c.muted),
            ]
            .spacing(14)
            .align_y(Center),
        );
    }
    let list = scrollable(container(list).padding(Padding::ZERO.right(14).bottom(20))).width(Fill).height(Fill);
    container(page.push(list)).padding(Padding::from([10.0, 48.0]).bottom(DOCK)).into()
}

fn result<'a>(c: Colors, done: &'a Result<Done, String>) -> Element<'a, Message> {
    let (said, backup) = match done {
        Ok(done) => {
            let left = if done.left_out > 0 { format!(" {} left out, because you have them.", done.left_out) } else { String::new() };
            (format!("Done. {} brought over.{left}", done.brought), done.backup.is_some())
        }
        Err(error) => (format!("It stopped: {error}. What was copied before that is here."), false),
    };
    let button: Element<'_, Message> = if backup {
        action(c, "Open backup", Kind::Secondary, Some(Message::Bring(Ask::Backup)))
    } else {
        space().into()
    };
    container(row![text(said).size(14).color(c.text).width(Fill), button].align_y(Center))
        .padding([10, 16])
        .style(move |_| container::Style {
            background: Some(fade(c.accent, 0.14).into()),
            border: border(fade(c.accent, 0.5), c.corner(10.0)),
            ..container::Style::default()
        })
        .into()
}
