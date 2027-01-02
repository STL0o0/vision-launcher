//! The player's name in the lobby and the pause screen: a press shows who else is signed in to the
//! Launcher, to go on as one of them without starting the game again.
use super::{Ask, Facts, Menus, kit::NAV, lobby::elsewhere};
use crate::{
    canvas::{LABEL, SMALL},
    ui::{Request, Ui, id},
    widgets::Look,
};

const WIDE: f32 = 290.0;
const ROW: f32 = 38.0;
/// No more than this many: the others are in the Launcher.
const MOST: usize = 8;

/// Someone who is signed in to the Launcher.
#[derive(Clone, Debug, PartialEq)]
pub struct Account {
    pub id: String,
    pub name: String,
    /// The one who plays now.
    pub here: bool,
    /// Has to sign in again before they can play.
    pub signed_out: bool,
}

/// How far taking another account is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Switching {
    #[default]
    No,
    /// This one is being signed in.
    Busy(String),
    /// It did not work, and why.
    Failed(String),
}

/// What the card under the name shows.
#[derive(Default)]
pub(crate) struct Accounts {
    open: bool,
    /// The account to go on as, until leaving the world is confirmed.
    asks: Option<String>,
    /// Where the name ends.
    right: f32,
}

impl Accounts {
    pub fn is_open(&self) -> bool {
        self.open
    }
}

impl Menus {
    /// The player's name at the top. [`Menus::account_card`] goes under it, over everything else.
    pub(super) fn name_at(&mut self, ui: &mut Ui, facts: &Facts, right: &mut f32, room: f32) {
        let end = *right;
        let can = !facts.accounts.is_empty();
        let pressed = ui.who(right, room, can);
        let at = [*right, 12.0, end - *right, NAV - 22.0];
        ui.mark("account", at);
        if can && !self.accounts.open {
            ui.tip(at, "Play as someone else");
        }
        if pressed {
            self.accounts = Accounts { open: !self.accounts.open, ..Accounts::default() };
            if self.accounts.open {
                ui.mem.requests.push(Request::Menu(Ask::Accounts));
            }
        }
        self.accounts.right = end;
    }

    /// Who else can play, or how far it is with one of them.
    pub(super) fn account_card(&mut self, ui: &mut Ui, facts: &Facts) {
        self.accounts.open |= *facts.switching != Switching::No;
        if !self.accounts.open || facts.accounts.is_empty() {
            return;
        }
        let right = self.accounts.right;
        let text_wide = WIDE - 36.0;
        let busy = matches!(facts.switching, Switching::Busy(_));
        let named = |id: &str| facts.accounts.iter().find(|a| a.id == id).map_or("them", |a| &a.name);
        // What it says, and under that either buttons or the accounts.
        let (title, text) = match (facts.switching, &self.accounts.asks) {
            (Switching::Busy(name), _) => (format!("Signing in as {name}"), "You go on as you are until that worked.".to_owned()),
            (_, Some(to)) => {
                let leave = if facts.place.kind == "Singleplayer" { "Your world is saved and closed first." } else { "You leave the server first." };
                (format!("Play as {}?", named(to)), leave.to_owned())
            }
            (Switching::Failed(why), None) => ("That did not work".to_owned(), format!("{why} You still play as before. Choose them again to retry.")),
            (Switching::No, None) if facts.accounts.len() < 2 => {
                ("Play as".to_owned(), "Sign in to another account in the Launcher to change to it here.".to_owned())
            }
            (Switching::No, None) => ("Play as".to_owned(), String::new()),
        };
        let lines = if text.is_empty() { 0 } else { ui.c.wrap(&text, text_wide, SMALL).len() };
        let head = 44.0 + lines as f32 * 17.0 + if lines > 0 { 6.0 } else { 0.0 };
        let asks = self.accounts.asks.is_some();
        let shown = facts.accounts.len().min(MOST);
        let foot = if busy || asks { 32.0 + 18.0 } else { shown as f32 * ROW + 10.0 };
        let high = (head + foot).min(ui.bounds[3] - NAV - 8.0);
        let card = [right - WIDE, NAV - 4.0, WIDE, high];
        let escaped = ui.take_key("key.keyboard.escape", 0);
        let mut open = true;
        ui.above(if busy { ui.bounds } else { card }, |ui| {
            ui.sheet(card);
            let [x, y, w, _] = card;
            ui.text_in(&title, (x + 18.0, y + 25.0), text_wide, LABEL, ui.t.text);
            if !text.is_empty() {
                ui.note(&text, (x + 18.0, y + 49.0), text_wide);
            }
            let at = y + head;
            let half = (w - 44.0) / 2.0;
            if busy {
                let button = [x + 18.0, at, w - 36.0, 32.0];
                if ui.button(id("no account"), button, "Cancel", None, Look::Plain, true) || escaped {
                    ui.mem.requests.push(Request::Menu(Ask::NoAccount));
                    open = false;
                }
                return;
            }
            if let Some(to) = self.accounts.asks.clone() {
                let button = [x + 18.0, at, half, 32.0];
                ui.mark("stay as", button);
                if ui.button(id("stay as"), button, "Stay", None, Look::Plain, true) {
                    self.accounts.asks = None;
                }
                let button = [x + 26.0 + half, at, half, 32.0];
                ui.mark("play as", button);
                if ui.button(id("play as"), button, "Switch", None, Look::Primary, true) {
                    self.accounts.asks = None;
                    ui.mem.requests.push(Request::Menu(Ask::Account(to)));
                }
            } else {
                for (i, account) in facts.accounts.iter().take(MOST).enumerate() {
                    let row = [x + 6.0, at + i as f32 * ROW, w - 12.0, ROW - 2.0];
                    let icon = if account.here { "check-circle" } else { "person" };
                    let on = !account.here && !account.signed_out;
                    if ui.row(id(("account", i)), row, icon, &account.name, false, on) {
                        if facts.place.kind.is_empty() {
                            ui.mem.requests.push(Request::Menu(Ask::Account(account.id.clone())));
                        } else {
                            self.accounts.asks = Some(account.id.clone());
                        }
                    }
                    if account.signed_out {
                        ui.tip(row, "Sign in again in the Launcher first");
                    }
                    ui.mark(if on { "other account" } else { "this account" }, row);
                }
            }
            if escaped || elsewhere(ui, card) {
                open = false;
            }
        });
        if !open {
            if matches!(facts.switching, Switching::Failed(_)) {
                ui.mem.requests.push(Request::Menu(Ask::NoAccount));
            }
            self.accounts = Accounts::default();
        }
    }
}
