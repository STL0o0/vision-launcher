//! The lobby: the main menu with the player in a scene, what to play, and the way to everything.
use super::{
    Ask, Facts, Menus, Open, Spot, State,
    kit::{GAP, LOGO, MARGIN, NAV, PANEL, Turn},
    scenes,
};
use crate::{
    PREFS,
    canvas::{Align, LABEL, Rect, SMALL},
    prefs::{Prefs, Reveal, Source},
    theme::fade,
    ui::{Mouse, Request, SLOW, Sound, Ui, id},
    widgets::Look,
};

const UNIT: (f32, f32) = (350.0, 340.0);
const BAR: f32 = 52.0;
const MENU_W: f32 = 230.0;
const TILE: f32 = 36.0;
/// How long a scene takes to come in, in seconds.
const REVEAL: f64 = 1.1;

#[derive(Default)]
pub(crate) struct Lobby {
    pub turn: Turn,
    /// The panel at the side with everything about the lobby is open.
    pub customize: bool,
    pub renaming: Option<String>,
    pub deleting: Option<String>,
    /// Everything but the scene is hidden.
    hidden: bool,
    /// The question whether to quit shows.
    quitting: bool,
    more: bool,
    /// When this scene came, and which it was.
    since: Option<f64>,
    scene: Option<String>,
    /// The worlds and servers as planets.
    pub space: super::space::Space,
}

impl Lobby {
    pub fn arrive(&mut self) {
        (self.since, self.hidden, self.quitting, self.more) = (None, false, false, false);
        self.space.arrive();
    }
}

impl Menus {
    pub(super) fn draw_lobby(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) {
        if self.lobby.blinking(ui.now, ui.motion) {
            super::space::swallow(ui);
        }
        if !self.draw_space(ui, facts, prefs) {
            self.draw_room(ui, facts, prefs);
        }
        self.draw_lids(ui);
    }

    /// The lobby itself, with the player in their scene.
    fn draw_room(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) {
        let [_, _, w, h] = ui.bounds;
        self.reveal(ui, facts, prefs);
        self.lobby_keys(ui);

        // The player first: everything else may lie over them.
        let stand = facts.stand;
        let block = stand.block * h;
        let feet = (w * stand.across, h * stand.down);
        let body = [
            feet.0 - block * 0.45,
            feet.1 - block * 1.9,
            block * 0.9,
            block * 1.95,
        ];
        let lift = self.lobby.turn.drag(ui, body);
        ui.faded(facts.opened, |ui| {
            ui.player(feet, block, &self.lobby.turn, lift)
        });

        let shown = ui.ease(id("lobby chrome"), f32::from(!self.lobby.hidden), SLOW) * facts.opened;
        if self.lobby.hidden && (ui.pressed(Mouse::Left) || ui.pressed(Mouse::Right)) {
            self.lobby.hidden = false;
        }
        if shown <= 0.0 {
            return;
        }
        ui.faded(shown, |ui| {
            if prefs.lobby_vignette {
                ui.shades(1.0);
            }
            self.tag(ui, feet, block);
            self.lobby_nav(ui, facts, prefs);
            self.notice(ui);
            let away = ui.ease(id("play away"), f32::from(self.lobby.customize), SLOW);
            if away < 1.0 {
                ui.faded(1.0 - away, |ui| self.unit(ui, facts, prefs, away));
            }
            self.corner(ui, facts, prefs);
            self.invite(ui, facts);
            self.customize(ui, facts, prefs);
        });
    }

    /// The scene comes in the way the player likes it.
    fn reveal(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) {
        let scene = facts.scene.map(str::to_owned);
        if self.lobby.scene != scene {
            (self.lobby.scene, self.lobby.since) = (scene, None);
        }
        let now = ui.now;
        let since = *self.lobby.since.get_or_insert(now);
        let t = if ui.motion {
            ((now - since) / REVEAL).min(1.0) as f32
        } else {
            1.0
        };
        if t >= 1.0 {
            return;
        }
        let left = (1.0 - t).powi(2);
        let all = ui.bounds;
        // Which one a random reveal is, stays the same while it goes on.
        let kind = match prefs.reveal {
            Reveal::Random if since.to_bits().is_multiple_of(2) => Reveal::Focus,
            Reveal::Random => Reveal::Light,
            kind => kind,
        };
        match kind {
            Reveal::Focus => ui.c.blur(all, 0.0, 20.0 * left),
            Reveal::Light => ui.c.rect(all, 0.0, fade(0xFF05_080B, left)),
            _ => {}
        }
    }

    fn lobby_keys(&mut self, ui: &mut Ui) {
        if ui.take_key("key.keyboard.f1", 0) {
            self.lobby.hidden = !self.lobby.hidden;
        }
        if ui.take_key("key.keyboard.escape", 0) {
            let l = &mut self.lobby;
            if l.deleting.take().is_some() || l.renaming.take().is_some() {
                return;
            }
            (l.quitting, l.more, l.customize, l.hidden) = (false, false, false, false);
        }
    }

    /// The player's name over their head.
    fn tag(&mut self, ui: &mut Ui, feet: (f32, f32), block: f32) {
        let name = ui.host.player();
        let w = ui.c.width(&name, LABEL) + 24.0;
        let rect = [feet.0 - w / 2.0, feet.1 - block * 2.0 - 34.0, w, 28.0];
        if rect[1] < NAV {
            return;
        }
        ui.glass(rect, 8.0);
        let mid = (feet.0, rect[1] + 14.0);
        ui.text(&name, mid, LABEL, Align::Centre, ui.t.bright());
    }

    pub(super) fn ask(ui: &mut Ui, open: Open) {
        ui.mem.requests.push(Request::Menu(Ask::Open(open)));
    }

    fn lobby_nav(&mut self, ui: &mut Ui, facts: &Facts, _prefs: &Prefs) {
        let w = ui.bounds[2];
        if facts.opened >= 1.0 {
            ui.c.logo((MARGIN, NAV / 2.0), LOGO, ui.t.bright());
        }
        let tabs = [
            ("Play", ""),
            ("Singleplayer", ""),
            ("Multiplayer", ""),
            ("Realms", ""),
            ("Mods", ""),
            ("Edit HUD", ""),
            ("Replays", ""),
        ];
        let tabs = &tabs[..tabs.len() - usize::from(!facts.replays)];
        match ui.nav(tabs, 0) {
            Some(1) => self.browse(ui, Source::Worlds),
            Some(2) => self.browse(ui, Source::Servers),
            Some(3) => Self::ask(ui, Open::Realms),
            Some(4) => ui.mem.requests.push(Request::OpenMenu),
            Some(5) => ui.mem.requests.push(Request::EditHud),
            Some(6) => Self::ask(ui, Open::Replays),
            _ => {}
        }
        let mut right = w - MARGIN + 6.0;
        let end = right;
        if ui.nav_icon(&mut right, "close", "Quit the game") {
            if PREFS.get().quit_asks {
                self.lobby.quitting = !self.lobby.quitting;
            } else {
                Self::ask(ui, Open::Quit);
            }
        }
        ui.who(&mut right, 150.0);
        if ui.nav_icon(&mut right, "dots-vertical", "More") {
            self.lobby.more = !self.lobby.more;
        }
        let more = right;
        if ui.nav_icon(&mut right, "cog", "Minecraft settings") {
            Self::ask(ui, Open::Options);
        }
        ui.mark("tools", [right, 12.0, end - right, NAV - 22.0]);
        if self.lobby.quitting {
            self.quit_card(ui, end);
        }
        if self.lobby.more {
            self.more_card(ui, facts, more);
        }
    }

    /// The friend's world whose address the player copied.
    fn invite(&mut self, ui: &mut Ui, facts: &Facts) {
        let come = ui.ease(id("invite"), f32::from(facts.invite.is_some()), SLOW);
        let Some(address) = facts.invite.filter(|_| facts.online) else {
            return;
        };
        let (wide, high) = (440.0, 64.0);
        let [_, _, w, _] = ui.bounds;
        let card = [(w - wide) / 2.0, NAV + 14.0 - 12.0 * (1.0 - come), wide, high];
        ui.faded(come, |ui| {
            ui.glass(card, PANEL);
            ui.mark("invite", card);
            let [x, y, _, _] = card;
            ui.c.icon("person", (x + 30.0, y + high / 2.0), 20.0, ui.t.accent);
            let (left, room) = (x + 56.0, wide - 56.0 - 150.0);
            let ink = ui.t.text;
            ui.text("Join a friend's world?", (left, y + 23.0), LABEL, Align::Left, ink);
            let shown = ui.c.fit(address, room, SMALL);
            ui.text(&shown, (left, y + 43.0), SMALL, Align::Left, fade(ink, 0.7));
            let no = [x + wide - 48.0, y + 16.0, 32.0, 32.0];
            if ui.icon_button(id("invite no"), no, "close", 17.0, "Not now", true) {
                ui.mem.requests.push(Request::Menu(Ask::Invite(false)));
            }
            let join = [x + wide - 138.0, y + 16.0, 82.0, 32.0];
            ui.mark("invite join", join);
            if ui.button(id("invite join"), join, "Join", None, Look::Primary, true) {
                ui.mem.requests.push(Request::Menu(Ask::Invite(true)));
            }
        });
    }

    /// What Mojang asks everyone who shows their game to say. It leads to the credits.
    fn notice(&mut self, ui: &mut Ui) {
        let [_, _, w, h] = ui.bounds;
        let text = "Not affiliated with Mojang or Microsoft";
        let half = ui.c.width(text, SMALL) / 2.0;
        let rect = [w / 2.0 - half - 8.0, h - 26.0, 2.0 * half + 16.0, 22.0];
        let touch = ui.touch(id("notice"), rect);
        let lit = ui.flag(id("notice lit"), touch.over);
        let ink = fade(ui.t.bright(), 0.55 + 0.45 * lit);
        ui.text(text, (w / 2.0, h - 15.0), SMALL, Align::Centre, ink);
        if touch.clicked {
            Self::ask(ui, Open::Credits);
        }
    }

    fn quit_card(&mut self, ui: &mut Ui, right: f32) {
        let card = [right - 252.0, NAV - 4.0, 252.0, 104.0];
        let mut open = true;
        ui.above(card, |ui| {
            ui.sheet(card);
            let [x, y, w, _] = card;
            ui.text(
                "Quit the game?",
                (x + 18.0, y + 26.0),
                LABEL,
                Align::Left,
                ui.t.text,
            );
            let half = (w - 44.0) / 2.0;
            let button = [x + 18.0, y + 54.0, half, 32.0];
            if ui.button(id("stay"), button, "Stay", None, Look::Plain, true) {
                open = false;
            }
            let button = [x + 26.0 + half, y + 54.0, half, 32.0];
            if ui.button(id("quit"), button, "Quit", None, Look::Danger, true) {
                Self::ask(ui, Open::Quit);
            }
            open &= !elsewhere(ui, card);
        });
        self.lobby.quitting = open;
    }

    fn more_card(&mut self, ui: &mut Ui, facts: &Facts, right: f32) {
        let items = [
            ("globe", "Language", Some(Open::Language)),
            ("eye", "Accessibility", Some(Open::Accessibility)),
            ("person", "Friends", Some(Open::Friends)),
            ("info", "Credits", Some(Open::Credits)),
            ("refresh", "Take the tour", None),
            ("eye-off", "Hide everything (F1)", None),
        ];
        let high = items.len() as f32 * 36.0 + 12.0;
        let card = [right + 34.0 - MENU_W, NAV - 4.0, MENU_W, high];
        let mut open = true;
        ui.above(card, |ui| {
            ui.sheet(card);
            for (i, (icon, label, what)) in items.into_iter().enumerate() {
                let on = what != Some(Open::Friends) || facts.friends;
                let row = [
                    card[0] + 6.0,
                    card[1] + 6.0 + i as f32 * 36.0,
                    card[2] - 12.0,
                    36.0,
                ];
                if ui.row(id(("lobby more", i)), row, icon, label, false, on) {
                    open = false;
                    match what {
                        Some(what) => Self::ask(ui, what),
                        None if icon == "refresh" => self.guide.start("lobby"),
                        None => self.lobby.hidden = true,
                    }
                }
            }
            open &= !elsewhere(ui, card);
        });
        self.lobby.more = open;
    }

    /// What to play, and the button that does.
    fn unit(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs, away: f32) {
        let [_, _, w, h] = ui.bounds;
        let (uw, uh) = UNIT;
        let slide = away * (uw + MARGIN);
        let unit = [w - MARGIN - uw + slide, h - MARGIN - uh, uw, uh];
        ui.glass(unit, PANEL);
        ui.mark("play", unit);
        let [x, y, _, _] = unit;
        let (left, room) = (x + 14.0, uw - 28.0);
        let single = prefs.play_from == Source::Worlds;
        let switch = [left, y + 14.0, room, 34.0];
        let labels = ["Singleplayer", "Multiplayer"];
        if let Some(to) = ui.segments(id("play from"), switch, &labels, usize::from(!single), true)
        {
            PREFS.change(|p| {
                p.play_from = if to == 0 {
                    Source::Worlds
                } else {
                    Source::Servers
                }
            });
        }
        let spots = if single { facts.worlds } else { facts.servers };
        let last = if single {
            &prefs.last_world
        } else {
            &prefs.last_server
        };
        let playable = |s: &&Spot| !matches!(s.state, State::Blocked(_));
        let picked = spots
            .iter()
            .find(|s| s.id == *last)
            .or_else(|| spots.iter().find(playable))
            .or_else(|| spots.first());

        let hero = [left, y + 64.0, 96.0, 96.0];
        let icon = if single { "cube" } else { "globe" };
        let (tx, troom) = (left + 112.0, room - 112.0);
        ui.icon_box(hero, picked.and_then(|s| s.picture.as_ref()), icon);
        if let Some(spot) = picked {
            ui.hero_name(&spot.name, (tx, y + 92.0), troom);
            ui.state(spot, (tx, y + 116.0), troom);
        } else {
            let (title, text, button, open) = if single {
                (
                    "No worlds yet",
                    "Make one to start playing",
                    "New world",
                    Open::NewWorld,
                )
            } else {
                (
                    "No servers yet",
                    "Add one to start playing",
                    "Add a server",
                    Open::AddServer,
                )
            };
            ui.hero_name(title, (tx, y + 82.0), troom);
            ui.quiet(text, (tx, y + 106.0), troom);
            let rect = [tx, y + 124.0, troom.min(140.0), 32.0];
            if ui.button(
                id("make one"),
                rect,
                button,
                Some("plus"),
                Look::Plain,
                true,
            ) {
                Self::ask(ui, open);
            }
        }

        let can = picked.is_some_and(|s| playable(&s));
        let (label, sign) = match (can, single) {
            (true, _) => ("Play", Some("play")),
            (false, true) => ("Choose a world", None),
            (false, false) => ("Choose a server", None),
        };
        let button = [left, y + 180.0, room, 60.0];
        ui.mark("play button", button);
        if ui.play(id("play"), button, label, sign) {
            match picked.filter(|s| playable(s)) {
                Some(spot) => Self::go(ui, spot, single),
                None => self.browse(ui, prefs.play_from),
            }
        }

        // The others, a click away, and the way to all of them.
        let row = y + uh - 66.0;
        ui.c.rect([x + 1.0, row - 12.0, uw - 2.0, 1.0], 0.0, fade(ui.t.bright(), 0.08));
        if !spots.is_empty() {
            ui.eyebrow("Recent", (left, row));
        }
        let mut tx = left;
        for (i, spot) in spots.iter().take(6).enumerate() {
            let tile = [tx, row + 14.0, TILE, TILE];
            let touch = ui.touch(id(("quick", i)), tile);
            let on = picked.is_some_and(|p| p.id == spot.id);
            let lit = ui.flag(id(("quick lit", i)), touch.over || on);
            ui.icon_box(tile, spot.picture.as_ref(), icon);
            let ring = crate::canvas::inset(tile, -2.0);
            let ink = if on { ui.t.accent } else { ui.t.bright() };
            ui.c.outline(ring, 7.0, 1.5, fade(ink, lit));
            ui.tip(tile, &spot.name);
            if touch.clicked {
                ui.mem.sound(Sound::Click);
                if on && can {
                    Self::go(ui, spot, single);
                } else {
                    let id = spot.id.clone();
                    PREFS.change(|p| {
                        *(if single {
                            &mut p.last_world
                        } else {
                            &mut p.last_server
                        }) = id;
                    });
                }
            }
            tx += TILE + 8.0;
        }
        let all = [x + uw - 14.0 - 48.0, row + 16.0, 48.0, 32.0];
        if ui.button(id("all"), all, "All", None, Look::Ghost, true) {
            self.browse(ui, prefs.play_from);
        }
    }

    fn go(ui: &mut Ui, spot: &Spot, single: bool) {
        let ask = Self::remember(spot, single);
        ui.mem.requests.push(Request::Menu(ask));
    }

    /// What plays `spot`, which is the last one played from now on.
    pub(super) fn remember(spot: &Spot, single: bool) -> Ask {
        let id = spot.id.clone();
        PREFS.change(|p| {
            *(if single {
                &mut p.last_world
            } else {
                &mut p.last_server
            }) = id.clone();
        });
        if single {
            Ask::World(id)
        } else {
            Ask::Server(id)
        }
    }

    /// The cards, the player's bar and the lobby's own buttons in the lower left.
    fn corner(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) {
        let [_, _, w, h] = ui.bounds;
        let wide = 340.0f32.min((w - 2.0 * MARGIN - UNIT.0 - GAP).max(240.0));
        let bar = [
            MARGIN,
            h - MARGIN - BAR,
            wide - 2.0 * TILE - 20.0 - 10.0,
            BAR,
        ];
        let room = [MARGIN, NAV + GAP, wide, bar[1] - NAV - GAP - 10.0];
        self.draw_cards(ui, facts, prefs, room, true, false);
        ui.glass(bar, PANEL);
        let mid = bar[1] + BAR / 2.0;
        ui.face_at([bar[0] + 11.0, mid - 15.0, 30.0, 30.0]);
        let name = ui.host.player();
        let room = bar[2] - 62.0;
        ui.text_in(&name, (bar[0] + 52.0, mid - 8.0), room, LABEL, ui.t.bright());
        let version = ui.host.version();
        ui.text_in(
            &version,
            (bar[0] + 52.0, mid + 9.0),
            room,
            SMALL,
            ui.t.muted,
        );

        let dock = [bar[0] + bar[2] + 10.0, bar[1], 2.0 * TILE + 20.0, BAR];
        ui.glass(dock, PANEL);
        ui.mark("dock", dock);
        let tile = |i: f32| {
            [
                dock[0] + 7.0 + i * (TILE + 5.0),
                mid - TILE / 2.0,
                TILE,
                TILE,
            ]
        };
        let tip = "Change the lobby";
        if ui.icon_button(id("customize"), tile(0.0), "image", 19.0, tip, true) {
            self.lobby.customize = !self.lobby.customize;
        }
        let (icon, tip) = if prefs.lobby_music {
            ("volume", "Turn the music off")
        } else {
            ("music", "Turn the music on")
        };
        if ui.icon_button(id("lobby music"), tile(1.0), icon, 19.0, tip, true) {
            PREFS.change(|p| p.lobby_music = !p.lobby_music);
        }
        if !prefs.lobby_music {
            let [x, y, w, h] = tile(1.0);
            ui.c.stroke(
                (x + 9.0, y + 9.0),
                (x + w - 9.0, y + h - 9.0),
                2.0,
                ui.t.danger,
            );
        }
        if facts.scenes.is_empty()
            && prefs.first_tours
            && !self.lobby.customize
            && self.mem_hint(ui)
        {
            let text = "Save a place from the pause menu and it shows here.";
            ui.note(text, (dock[0] + dock[2] + GAP, mid), 220.0);
        }
    }

    /// Whether there is room for the hint about scenes between the corner and the play panel.
    fn mem_hint(&self, ui: &Ui) -> bool {
        ui.bounds[2] > 1300.0
    }
}

impl Ui<'_> {
    /// How a world or a server is, in up to three lines.
    pub(super) fn state(&mut self, spot: &Spot, at: (f32, f32), room: f32) {
        let detail = |ui: &mut Self, y: f32| {
            for (i, line) in
                ui.c.wrap(&spot.detail, room, SMALL)
                    .iter()
                    .take(2)
                    .enumerate()
            {
                let at = (at.0, y + i as f32 * 17.0);
                ui.text(line, at, SMALL, Align::Left, ui.t.soft());
            }
        };
        match &spot.state {
            State::Ready => detail(self, at.1),
            State::Asking => self.status(at, room, self.t.muted, "Asking the server…", ""),
            State::Online { players, ms } => {
                let words = players.map_or("Online".into(), |n| format!("{} online", grouped(n)));
                self.status(at, room, self.t.success, &words, &format!("{ms} ms"));
                detail(self, at.1 + 18.0);
            }
            State::Offline => self.status(at, room, self.t.danger, "Offline", ""),
            State::Blocked(why) => self.status(at, room, self.t.warning, why, ""),
        }
    }
}

/// Whether the mouse went down outside of `card`.
pub(super) fn elsewhere(ui: &Ui, card: Rect) -> bool {
    (ui.pressed(Mouse::Left) || ui.pressed(Mouse::Right)) && !crate::canvas::inside(card, ui.mouse)
}

/// `12345` as "12,345".
fn grouped(n: i64) -> String {
    let digits = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// What a scene is, in a line.
pub(super) fn scene_words(scene: &scenes::Scene) -> String {
    let parts = [scene.world.as_str(), scene.detail.as_str()];
    let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    parts.join("  ·  ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn many_players_are_easy_to_read() {
        assert_eq!(super::grouped(7), "7");
        assert_eq!(super::grouped(12345), "12,345");
        assert_eq!(super::grouped(1_234_567), "1,234,567");
        assert_eq!(super::grouped(-1200), "-1,200");
    }
}
