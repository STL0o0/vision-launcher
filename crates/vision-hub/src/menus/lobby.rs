//! The lobby: the main menu with the player in a scene, what to play, and the way to everything.
use super::{
    Ask, Facts, Menus, Open, Spot, State,
    kit::{GAP, LOGO, MARGIN, NAV, PANEL, Turn},
    scenes,
};
use crate::{
    PREFS,
    canvas::{Align, HEADING, LABEL, Rect, SMALL, blend},
    prefs::{Prefs, Reveal, Source},
    theme::fade,
    ui::{Id, Mouse, Request, SLOW, Sound, Ui, id},
    widgets::Look,
};

/// The way to everything, and what is last in the lower right.
const SIDE: f32 = 340.0;
const UNIT: (f32, f32) = (350.0, 174.0);
/// The worlds or servers beside the menu: how wide, how high each is and how many.
const LIST: f32 = 450.0;
const EACH: f32 = 80.0;
const LISTED: usize = 4;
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
    /// The worlds or the servers are listed beside the menu.
    list: Option<Source>,
    /// When this scene came, and which it was.
    since: Option<f64>,
    scene: Option<String>,
    /// The worlds and servers as planets.
    pub space: super::space::Space,
}

impl Lobby {
    pub fn arrive(&mut self) {
        (self.since, self.hidden, self.quitting, self.more) = (None, false, false, false);
        self.list = None;
        self.space.arrive();
    }
}

impl Lobby {
    /// Opens the list of `source`, or closes it.
    fn turn_list(&mut self, source: Source) {
        self.list = (self.list != Some(source)).then_some(source);
        if self.list.is_some() {
            // Servers are only asked how they are while they are wanted.
            PREFS.change(|p| p.play_from = source);
        }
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
                // And from the left, under the menu.
                let ink = ui.t.night();
                ui.c.sweep([0.0, 0.0, w * 0.42, h], fade(ink, 0.62), fade(ink, 0.0));
            }
            self.tag(ui, feet, block);
            self.lobby_nav(ui, facts);
            self.notice(ui);
            let below = self.side(ui, facts);
            let away = ui.ease(id("play away"), f32::from(self.lobby.customize), SLOW);
            if away < 1.0 {
                ui.faded(1.0 - away, |ui| self.unit(ui, facts, prefs, away));
            }
            self.corner(ui, facts, prefs, below);
            self.list(ui, facts);
            self.invite(ui, facts);
            self.customize(ui, facts, prefs);
        });
    }

    /// The scene comes in the way the player likes it.
    fn reveal(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs) {
        let scene = facts.scene.map(str::to_owned);
        if self.lobby.scene != scene {
            (self.lobby.scene, self.lobby.since) = (scene, None);
            self.lobby.turn.yaw = facts.stand.turn;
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
        // The card under the name closes first, by itself.
        if !self.accounts.is_open() && ui.take_key("key.keyboard.escape", 0) {
            let l = &mut self.lobby;
            if l.deleting.take().is_some() || l.renaming.take().is_some() {
                return;
            }
            (l.quitting, l.more, l.customize, l.hidden) = (false, false, false, false);
            l.list = None;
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

    /// The buttons down the left: the way to everything. Where they end.
    fn side(&mut self, ui: &mut Ui, facts: &Facts) -> f32 {
        let items = [
            ("person", "Singleplayer"),
            ("profiles", "Multiplayer"),
            ("globe", "Realms"),
            ("settings", "Mods"),
            ("hud", "Edit HUD"),
            ("play", "Replays"),
        ];
        let items = &items[..items.len() - usize::from(!facts.replays)];
        let n = items.len() as f32;
        // Lower ones on a low window, so that the cards keep their room.
        let top = NAV + 2.0 * GAP;
        let each = ((ui.bounds[3] - top - 300.0) / n).clamp(44.0, 60.0);
        let wide = Self::side_wide(ui);
        ui.mark("nav", [MARGIN, top, wide, n * each - 8.0]);
        for (i, (icon, label)) in items.iter().enumerate() {
            let rect = [MARGIN, top + i as f32 * each, wide, each - 8.0];
            let open = match i {
                0 => self.lobby.list == Some(Source::Worlds),
                1 => self.lobby.list == Some(Source::Servers),
                _ => false,
            };
            ui.mark(label, rect);
            if !ui.menu_button(id(("side", i)), rect, icon, label, open) {
                continue;
            }
            match i {
                0 => self.lobby.turn_list(Source::Worlds),
                1 => self.lobby.turn_list(Source::Servers),
                2 => Self::ask(ui, Open::Realms),
                3 => ui.mem.requests.push(Request::OpenMenu),
                4 => ui.mem.requests.push(Request::EditHud),
                _ => Self::ask(ui, Open::Replays),
            }
        }
        top + n * each - 8.0
    }

    /// The menu and the cards under it leave the other panels their room.
    fn side_wide(ui: &Ui) -> f32 {
        SIDE.min((ui.bounds[2] - 2.0 * MARGIN - UNIT.0 - GAP).max(240.0))
    }

    /// The last worlds or servers beside the menu, and the way to more.
    fn list(&mut self, ui: &mut Ui, facts: &Facts) {
        let come = ui.ease(id("list"), f32::from(self.lobby.list.is_some()), SLOW);
        let Some(source) = self.lobby.list else {
            return;
        };
        let single = source == Source::Worlds;
        let spots = if single { facts.worlds } else { facts.servers };
        let shown = spots.len().min(LISTED);
        let body = if shown == 0 { EACH } else { shown as f32 * EACH };
        let left = MARGIN + Self::side_wide(ui) + 28.0;
        let wide = LIST.min(ui.bounds[2] - left - MARGIN);
        let card = [left - 14.0 * (1.0 - come), NAV + 2.0 * GAP, wide, body + 82.0];
        ui.faded(come, |ui| {
            ui.above(card, |ui| {
                ui.glass(card, PANEL);
                ui.mark("list", card);
                let [x, y, w, h] = card;
                for (i, spot) in spots.iter().take(shown).enumerate() {
                    let row = [x + 8.0, y + 8.0 + i as f32 * EACH, w - 16.0, EACH - 4.0];
                    if ui.spot(id(("spot", i)), row, spot, if single { "cube" } else { "globe" }) {
                        self.lobby.list = None;
                        Self::go(ui, spot, single);
                    }
                }
                if shown == 0 {
                    let (title, text) = if single {
                        ("No worlds yet", "Make one to start playing")
                    } else {
                        ("No servers yet", "Add one to start playing")
                    };
                    ui.hero_name(title, (x + 22.0, y + 36.0), w - 44.0);
                    ui.quiet(text, (x + 22.0, y + 62.0), w - 44.0);
                }
                let worlds = [
                    ("New world", Open::NewWorld),
                    ("All worlds", Open::Worlds),
                    ("", Open::Friends),
                ];
                let servers = [
                    ("Add a server", Open::AddServer),
                    ("All servers", Open::Servers),
                    ("Friends", Open::Friends),
                ];
                let friends = !single && facts.friends;
                let buttons = &(if single { worlds } else { servers })[..2 + usize::from(friends)];
                let n = buttons.len() as f32;
                let each = (w - 28.0 - (n - 1.0) * 10.0) / n;
                for (i, (label, what)) in buttons.iter().enumerate() {
                    let rect = [x + 14.0 + i as f32 * (each + 10.0), y + h - 60.0, each, 46.0];
                    ui.mark(label, rect);
                    let look = if i == 0 { Look::Primary } else { Look::Plain };
                    if ui.button(id(("list button", i)), rect, label, None, look, true) {
                        self.lobby.list = None;
                        if matches!(what, Open::Worlds | Open::Servers) {
                            self.browse(ui, source);
                        } else {
                            Self::ask(ui, *what);
                        }
                    }
                }
            });
        });
        // A press on the menu itself is the menu's.
        let menu = [MARGIN, NAV, Self::side_wide(ui), ui.bounds[3]];
        if elsewhere(ui, card) && !crate::canvas::inside(menu, ui.mouse) {
            self.lobby.list = None;
        }
    }

    fn lobby_nav(&mut self, ui: &mut Ui, facts: &Facts) {
        let w = ui.bounds[2];
        if facts.opened >= 1.0 {
            ui.c.logo((MARGIN, NAV / 2.0), LOGO, ui.t.bright());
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
        self.name_at(ui, facts, &mut right, 150.0);
        self.account_card(ui, facts);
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

        let hero = [left, y + 14.0, 72.0, 72.0];
        let icon = if single { "cube" } else { "globe" };
        let (tx, troom) = (left + 86.0, room - 86.0);
        ui.icon_box(hero, picked.and_then(|s| s.picture.as_ref()), icon);
        if let Some(spot) = picked {
            ui.hero_name(&spot.name, (tx, y + 39.0), troom);
            ui.state(spot, (tx, y + 66.0), troom, 0);
        } else if single {
            ui.hero_name("No worlds yet", (tx, y + 39.0), troom);
            ui.quiet("Make one to start playing", (tx, y + 66.0), troom);
        } else {
            ui.hero_name("No servers yet", (tx, y + 39.0), troom);
            ui.quiet("Add one to start playing", (tx, y + 66.0), troom);
        }

        let can = picked.is_some_and(|s| playable(&s));
        let (label, sign) = match (can, single, picked.is_some()) {
            (true, ..) => ("Play", Some("play")),
            (_, true, true) => ("Choose a world", None),
            (_, false, true) => ("Choose a server", None),
            (_, true, false) => ("New world", None),
            (_, false, false) => ("Add a server", None),
        };
        let button = [left, y + 100.0, room, 60.0];
        ui.mark("play button", button);
        if ui.play(id("play"), button, label, sign) {
            match picked {
                Some(spot) if can => Self::go(ui, spot, single),
                Some(_) => self.browse(ui, prefs.play_from),
                None if single => Self::ask(ui, Open::NewWorld),
                None => Self::ask(ui, Open::AddServer),
            }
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
    /// `below` is where the menu over them ends.
    fn corner(&mut self, ui: &mut Ui, facts: &Facts, prefs: &Prefs, below: f32) {
        let h = ui.bounds[3];
        let wide = Self::side_wide(ui);
        let bar = [
            MARGIN,
            h - MARGIN - BAR,
            wide - 2.0 * TILE - 20.0 - 10.0,
            BAR,
        ];
        let top = below + GAP;
        let room = [MARGIN, top, wide, bar[1] - top - 10.0];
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
    }
}

impl Ui<'_> {
    /// A button of the lobby's menu: a card with an icon and where it leads.
    fn menu_button(&mut self, of: Id, rect: Rect, icon: &str, label: &str, open: bool) -> bool {
        let touch = self.touch(of, rect);
        let lit = self.flag(id((of, "lit")), touch.over);
        let on = self.flag(id((of, "on")), open);
        self.glass(rect, 12.0);
        self.c.rect(rect, 12.0, fade(self.t.bright(), 0.1 * lit));
        self.c.rect(rect, 12.0, fade(self.t.accent, on));
        let ink = blend(self.t.bright(), self.t.on_accent, on);
        let [x, y, w, h] = rect;
        let (x, mid) = (x + 3.0 * lit, y + h / 2.0);
        self.c.icon(icon, (x + 28.0, mid), 19.0, ink);
        self.text_in(label, (x + 52.0, mid), w - 70.0, HEADING, ink);
        if touch.clicked {
            self.mem.sound(Sound::Click);
        }
        touch.clicked
    }

    /// A world or a server in the list. Whether to play it.
    fn spot(&mut self, of: Id, rect: Rect, spot: &Spot, icon: &str) -> bool {
        let can = !matches!(spot.state, State::Blocked(_));
        let touch = self.touch(of, rect);
        let lit = self.flag(id((of, "lit")), touch.over && can);
        self.c.rect(rect, 12.0, fade(self.t.bright(), 0.09 * lit));
        let [x, y, w, h] = rect;
        let mid = y + h / 2.0;
        let thumb = [x + 10.0, mid - 30.0, 60.0, 60.0];
        self.icon_box(thumb, spot.picture.as_ref(), icon);
        let left = thumb[0] + thumb[2] + 16.0;
        let room = x + w - 52.0 - left;
        let ink = self.t.bright();
        self.text_in(&spot.name, (left, mid - 12.0), room, HEADING, ink);
        self.state(spot, (left, mid + 13.0), room, 0);
        if can {
            let ink = blend(self.t.soft(), self.t.accent, lit);
            self.c.icon("play", (x + w - 28.0, mid), 19.0, ink);
        }
        if touch.clicked && can {
            self.mem.sound(Sound::Click);
        }
        touch.clicked && can
    }

    /// How a world or a server is. What a server says of itself has up to `more` lines under it.
    pub(super) fn state(&mut self, spot: &Spot, at: (f32, f32), room: f32, more: usize) {
        let detail = |ui: &mut Self, y: f32, most: usize| {
            for (i, line) in
                ui.c.wrap(&spot.detail, room, SMALL)
                    .iter()
                    .take(most)
                    .enumerate()
            {
                let at = (at.0, y + i as f32 * 17.0);
                ui.text(line, at, SMALL, Align::Left, ui.t.soft());
            }
        };
        match &spot.state {
            State::Ready => detail(self, at.1, more.max(1)),
            State::Asking => self.status(at, room, self.t.muted, "Asking the server…", ""),
            State::Online { players, ms } => {
                let words = players.map_or("Online".into(), |n| format!("{} online", grouped(n)));
                self.status(at, room, self.t.success, &words, &format!("{ms} ms"));
                detail(self, at.1 + 18.0, more);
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
