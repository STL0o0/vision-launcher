//! What Vision's Nick Hider (`vision_mods::nick_hider`) needs of the connection: who is there,
//! the open book, and messages that wait for the name of whom they are about.
use super::super::books::BookScreen;
use super::*;
use horizon_client::text::{ClickEvent, Text};
use std::sync::mpsc::{Receiver, TryRecvError};
use vision_client::mods::nick_hider::{self, Listed};

#[derive(Default)]
pub(in crate::game) struct VisionNames {
    /// The tick the players were last looked at.
    seen: Option<u64>,
    held: Vec<Held>,
    /// The accounts whose names were asked for.
    asked: std::collections::HashSet<u128>,
}

struct Held {
    text: Text,
    name: Receiver<Option<String>>,
}

impl Game<'_> {
    pub(in crate::game) fn vision_names_frame(&mut self) {
        if self.vision_names.seen.replace(self.ticks) == Some(self.ticks) {
            return;
        }
        self.release_held_chat();
        let book = match &self.book {
            Some(BookScreen::View { pages, page, .. }) => pages.get(*page).map(Text::plain),
            _ => None,
        };
        let auth = self.auth();
        let account = auth.as_ref().map_or("", |a| a.name.as_str());
        let hypixel = self.vision_hypixel() && !account.is_empty();
        let players = self.remote.iter().flat_map(|r| {
            r.players.iter().map(|(id, name)| Listed {
                name,
                own: *id == r.profile,
            })
        });
        nick_hider::look(hypixel, account, players, book.as_deref());
    }

    /// Whether a message waits, to be shown once the name of the player it is about is known.
    pub(super) fn vision_holds_chat(&mut self, text: &Text) -> bool {
        if !nick_hider::reads_messages(self.vision_hypixel()) {
            return false;
        }
        let about = text.spans.iter().find_map(|span| match &span.style.click {
            Some(ClickEvent::RunCommand(run)) if span.style.hover.is_some() => {
                nick_hider::message_player(run)
            }
            _ => None,
        });
        let Some(id) = about.filter(|id| self.vision_names.asked.insert(*id)) else {
            return false;
        };
        let (send, name) = std::sync::mpsc::channel();
        let ask = std::thread::Builder::new().name("Player name".into());
        let asking = ask.spawn(move || send.send(nick_hider::account_name(id)));
        if asking.is_err() {
            return false;
        }
        self.vision_names.held.push(Held {
            text: text.clone(),
            name,
        });
        true
    }

    fn release_held_chat(&mut self) {
        let held = std::mem::take(&mut self.vision_names.held);
        for waits in held {
            match waits.name.try_recv() {
                Err(TryRecvError::Empty) => {
                    self.vision_names.held.push(waits);
                    continue;
                }
                Ok(Some(name)) => nick_hider::found(&name),
                Ok(None) | Err(TryRecvError::Disconnected) => {}
            }
            let said = waits.text.clone();
            if self.add_chat_line(waits.text, horizon_client::chat::ChatSource::Server) {
                self.say_system_chat_queued(&said);
            }
        }
    }
}
