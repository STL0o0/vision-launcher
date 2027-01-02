//! What went wrong and what helps, after a crash or a lost connection: CrashPatch's screen
//! (Polyfrost, GPL-3.0). What it says is worked out in `vision_mods::crash`.
use super::{Ask, Facts, Menus, kit::MARGIN};
use crate::{
    canvas::{Align, BODY, LABEL, Rect, SMALL, TITLE},
    theme::{MD, fade},
    ui::{Request, Ui, id},
    widgets::Look,
};
use std::sync::{
    Arc,
    mpsc::{Receiver, TryRecvError},
};
use vision_mods::crash::{self, Kind, Place, Trouble};

const WIDE: f32 = 650.0;
const HIGH: f32 = 580.0;
const LINE: f32 = 18.0;
const BUTTON: f32 = 38.0;

#[derive(Default)]
pub(crate) struct Crash {
    tab: usize,
    /// The open tab's text as lines this wide: a report has hundreds.
    lines: Option<(usize, u32, Vec<String>)>,
    /// A report on its way to the site.
    sent: Option<Receiver<Option<String>>>,
    said: Option<(&'static str, Tone)>,
}

#[derive(Clone, Copy)]
enum Tone {
    Plain,
    Good,
    Bad,
}

/// What the button that brings the player back says.
fn back(trouble: &Trouble, facts: &Facts) -> Option<(String, Ask)> {
    let named = |list: &[super::Spot], id: &str| {
        let spot = list.iter().find(|s| s.id == id);
        spot.map_or_else(|| id.to_owned(), |s| s.name.clone())
    };
    Some(match trouble.place.as_ref()? {
        Place::World(folder) => (
            format!("Back to {}", named(facts.worlds, folder)),
            Ask::World(folder.clone()),
        ),
        Place::Server(address) => (
            // What it is called is on the button when there is room.
            match named(facts.servers, address) {
                name if name.chars().count() <= 14 => format!("Join {name} again"),
                _ => "Join again".to_owned(),
            },
            Ask::Server(address.clone()),
        ),
    })
}

impl Menus {
    pub(super) fn draw_crash(&mut self, ui: &mut Ui, facts: &Facts, shown: f32) {
        let Some(trouble) = crash::trouble() else {
            return;
        };
        let mut open = !ui.take_key("key.keyboard.escape", 0);
        let all @ [_, _, w, h] = ui.bounds;
        ui.c.blur(all, 0.0, 14.0 * shown);
        ui.c.rect(all, 0.0, fade(ui.t.night(), 0.55 * shown));
        let wide = WIDE.min(w - 2.0 * MARGIN);
        let high = HIGH.min(h - 2.0 * MARGIN);
        let card = [
            (w - wide) / 2.0,
            (h - high) / 2.0 + (1.0 - shown) * 16.0,
            wide,
            high,
        ];
        self.crash.hear(ui);
        ui.faded(shown, |ui| {
            ui.sheet(card);
            open &= self.crash.card(ui, facts, &trouble, card);
        });
        if !open {
            crash::dismiss();
        }
    }
}

impl Crash {
    /// Whether the site has the report by now.
    fn hear(&mut self, ui: &mut Ui) {
        let Some(sent) = &self.sent else { return };
        let link = match sent.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(link) => link,
            Err(TryRecvError::Disconnected) => None,
        };
        self.sent = None;
        self.said = Some(match link {
            Some(link) => {
                ui.host.clipboard().set(&link);
                ui.mem.requests.push(Request::OpenLink(link));
                ("Uploaded. The link is copied.", Tone::Good)
            }
            None => ("It could not be uploaded. Try again later.", Tone::Bad),
        });
    }

    /// Whether the screen stays open.
    fn card(&mut self, ui: &mut Ui, facts: &Facts, trouble: &Arc<Trouble>, card: Rect) -> bool {
        let [x, y, w, h] = card;
        let mid = x + w / 2.0;
        let (title, words) = match trouble.kind {
            Kind::Crash => (
                "Minecraft crashed",
                "It is running again. This is what most likely went wrong:",
            ),
            Kind::Lost => (
                "The connection was lost",
                "This is what most likely went wrong:",
            ),
        };
        ui.c.icon("warning", (mid, y + 38.0), 30.0, ui.t.warning);
        ui.text(title, (mid, y + 76.0), TITLE, Align::Centre, ui.t.text);
        ui.text(words, (mid, y + 104.0), BODY, Align::Centre, ui.t.muted);
        let cause = ui.c.fit(&trouble.cause, w - 48.0, TITLE);
        ui.text(&cause, (mid, y + 142.0), TITLE, Align::Centre, ui.t.accent);

        let foot = y + h - 24.0 - BUTTON;
        let text = [x + 24.0, y + 172.0, w - 48.0, foot - 40.0 - (y + 172.0)];
        self.text(ui, trouble, text);
        if let Some((said, tone)) = self.said {
            let ink = match tone {
                Tone::Plain => ui.t.muted,
                Tone::Good => ui.t.success,
                Tone::Bad => ui.t.danger,
            };
            ui.text(said, (mid, foot - 19.0), SMALL, Align::Centre, ink);
        }

        let back = back(trouble, facts);
        let close = match trouble.kind {
            Kind::Crash => "Main menu",
            Kind::Lost => "Continue",
        };
        let report = trouble.file.as_ref();
        let count = 2 + usize::from(back.is_some()) + usize::from(report.is_some());
        let each = ((w - 48.0 - 10.0 * (count - 1) as f32) / count as f32).min(240.0);
        let mut left = mid - (each * count as f32 + 10.0 * (count - 1) as f32) / 2.0;
        let mut next = || {
            let rect = [left, foot, each, BUTTON];
            left += each + 10.0;
            rect
        };
        let mut open = true;
        let mut look = Look::Primary;
        if let Some((label, ask)) = back {
            let rect = next();
            ui.mark("back", rect);
            let label = ui.c.fit(&label, each - 20.0, LABEL);
            if ui.button(id("crash back"), rect, &label, None, look, true) {
                ui.mem.requests.push(Request::Menu(ask));
                open = false;
            }
            look = Look::Plain;
        }
        let rect = next();
        ui.mark("close", rect);
        open &= !ui.button(id("crash close"), rect, close, None, look, true);
        if let Some(file) = report {
            let icon = Some("external-link");
            let label = "Open the report";
            if ui.button(id("crash file"), next(), label, icon, Look::Plain, true) {
                ui.mem.requests.push(Request::OpenFile(file.clone()));
            }
        }
        // It only opens the page: nothing of the crash goes with it.
        if ui.button(id("crash discord"), next(), "Get help on Discord", None, Look::Plain, true) {
            ui.mem.requests.push(Request::OpenLink(vision_config::DISCORD.into()));
        }
        open
    }

    fn text(&mut self, ui: &mut Ui, trouble: &Arc<Trouble>, rect: Rect) {
        let [x, y, w, h] = rect;
        ui.c.rect(rect, MD, ui.t.control);
        ui.c.border(rect, MD, ui.t.border);
        let names = trouble.tabs.iter().map(|tab| (tab.name, None));
        let at = (x + 10.0, y + 10.0);
        if let Some(tab) = ui.tabs(id("crash tabs"), at, names, self.tab) {
            self.tab = tab;
        }
        let Some(tab) = trouble.tabs.get(self.tab) else {
            return;
        };
        let site = crash::CRASH_SCREEN.get().site;
        let icon = |i: f32| [x + w - 10.0 - 32.0 * (i + 1.0), y + 10.0, 32.0, 32.0];
        let tip = format!("Upload to {} and copy the link", site.label());
        let free = self.sent.is_none();
        ui.mark("upload", icon(0.0));
        if ui.icon_button(id("crash upload"), icon(0.0), "upload", 17.0, &tip, free) {
            let texts: Vec<&str> = trouble.tabs.iter().map(|tab| tab.text.as_str()).collect();
            self.send(texts.join("\n\n"));
        }
        if ui.icon_button(id("crash copy"), icon(1.0), "copy", 17.0, "Copy", true) {
            ui.host.clipboard().set(&tab.text);
            self.said = Some(("Copied.", Tone::Good));
        }
        ui.c.rect([x, y + 52.0, w, 1.0], 0.0, ui.t.border);

        let inner = [x + 16.0, y + 53.0, w - 22.0, h - 54.0];
        let room = w - 40.0;
        let (open, key) = (self.tab, room.to_bits());
        if !matches!(self.lines, Some((of, wide, _)) if (of, wide) == (open, key)) {
            self.lines = Some((open, key, ui.c.wrap(&tab.text, room, BODY)));
        }
        let lines = self.lines.as_ref().map_or(&[][..], |(.., lines)| lines);
        ui.scroll(id(("crash text", open)), inner, |ui, top| {
            for (i, line) in lines.iter().enumerate() {
                let mid = top + 20.0 + i as f32 * LINE;
                if ui.seen([x, mid - LINE, w, 2.0 * LINE]) {
                    ui.text(line, (x + 16.0, mid), BODY, Align::Left, ui.t.text);
                }
            }
            top + 30.0 + lines.len() as f32 * LINE
        });
    }

    fn send(&mut self, text: String) {
        let (send, sent) = std::sync::mpsc::channel();
        let run = move || drop(send.send(crash::upload(&text)));
        let started = std::thread::Builder::new()
            .name("vision-upload".into())
            .spawn(run);
        self.said = Some(match started {
            Ok(_) => {
                self.sent = Some(sent);
                ("Uploading…", Tone::Plain)
            }
            Err(_) => ("It could not be uploaded. Try again later.", Tone::Bad),
        });
    }
}
