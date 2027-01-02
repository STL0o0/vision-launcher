//! The menus that take the whole screen in the running game: the lobby over the title, the pause
//! screen over a world, and tours over the game's own.
use crate::{Around, Asked, Vision, host};
use vision_hub::{
    Event, Frame, PREFS, Request,
    canvas::Rect,
    menus::{Account, Change, Facts, Row, Spot, Stand, Switching, Where, Which, scenes::Making},
    tour::Step,
};
use vision_media::Now;

/// What the game has to show in these menus.
pub struct Show<'a> {
    pub worlds: &'a [Spot],
    pub servers: &'a [Spot],
    pub rows: &'a [Row],
    pub place: &'a Where,
    pub song: Option<Now>,
    /// The scene whose pictures are behind the lobby.
    pub scene: Option<&'a str>,
    pub making: Making,
    pub opened: f32,
    pub online: bool,
    pub friends: bool,
    pub replays: bool,
    pub accounts: &'a [Account],
    pub switching: &'a Switching,
    /// The parts of the game's own menu that its tour points at, in GUI pixels.
    pub marks: &'a [(&'static str, Rect)],
}

/// A number that is another one at the next start.
pub(crate) fn dice() -> u64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(0, |d| d.as_nanos() as u64)
}

impl Vision {
    /// Whether the keys and the mouse belong to one of Vision's menus.
    pub(crate) fn listens(&self) -> bool {
        self.is_open() || self.menus.takes_all()
    }

    /// Where what the player does goes.
    pub(crate) fn heard(&mut self) -> &mut crate::heard::Heard {
        if self.is_open() {
            &mut self.events
        } else {
            &mut self.menu_events
        }
    }

    /// The menu that shows now. `steps` are of the tour that one of the game's own menus has the
    /// first time.
    pub fn show(&mut self, which: Option<Which>, steps: &[Step]) {
        if self.menus.shown() == which {
            return;
        }
        self.menu_events.clear();
        self.menus.show(which);
        self.invites.look = which == Some(Which::Lobby);
        if let Some(Which::Game(of)) = which {
            self.menus.first_tour(of, steps.to_vec());
        }
    }

    pub fn shows(&self) -> Option<Which> {
        self.menus.shown()
    }

    /// Whether the menu that shows has everything the mouse and the keys do.
    pub fn takes_all(&self) -> bool {
        self.menus.takes_all()
    }

    /// Whether the player types into a field of the menu that shows.
    pub fn types(&self) -> bool {
        self.menus.wants_keys()
    }

    /// What can be pressed on the menu that shows, in GUI pixels.
    pub fn stops(&self, screen: (f32, f32), gui: f32) -> Vec<Rect> {
        self.menus.stops(screen, gui)
    }

    pub fn draw_menus(&mut self, around: Around, show: Show) -> Asked {
        if self.invites.look {
            self.look_for_invite();
        }
        let now = self.now();
        let batch = around.batch;
        let (screen, gui) = ((batch.width, batch.height), batch.scale);
        let mut host = host::InGame {
            clipboard: &mut self.clipboard,
            settings: around.settings,
            atlas: around.atlas,
            player: around.player,
            version: around.version,
            skin: around.skin,
            exports: &self.exports,
            figure: around.figure.map(|draw| draw as host::Player),
            changed: false,
        };
        // Under the mod menu nothing moves with the mouse.
        let covered = self.mode != crate::Mode::Closed;
        let (events, at) = self.menu_events.frame(gui);
        let frame = Frame {
            batch,
            atlas: around.atlas,
            screen,
            gui,
            mouse: if covered {
                (-1e4, -1e4)
            } else {
                at.unwrap_or(around.mouse)
            },
            events,
            modifiers: self.modifiers,
            now,
            host: &mut host,
            store: &mut self.store,
            modules: &self.modules,
            open: true,
        };
        let scene = show
            .scene
            .and_then(|id| self.scenes.get(id));
        let facts = Facts {
            worlds: show.worlds,
            servers: show.servers,
            rows: show.rows,
            place: show.place,
            song: show.song,
            scenes: &self.scenes.list,
            scene: show.scene,
            scene_state: show.making,
            stand: scene.map_or_else(Stand::default, |s| s.stand()),
            opened: show.opened,
            online: show.online,
            friends: show.friends,
            replays: show.replays,
            invite: self.invites.open.as_deref().map(crate::invites::shown),
            accounts: show.accounts,
            switching: show.switching,
        };
        self.menus.draw(frame, &facts, show.marks);
        let mut requests = self.menus.take_requests();
        requests.retain(|request| {
            let Request::Scene(change) = request else {
                return true;
            };
            match change {
                Change::Like(id) => self.scenes.like(id),
                Change::Rename(id, name) => self.scenes.rename(id, name),
                Change::Delete(id) => self.scenes.delete(id),
            }
            false
        });
        Asked {
            requests,
            settings: host.changed,
        }
    }

    /// Takes in a scene that was written, and lets go of the oldest when there are too many.
    pub fn scene_made(&mut self) {
        self.scenes.reload();
        let prefs = PREFS.get();
        self.scenes.prune(prefs.scene_most as usize, &prefs.scene);
    }

    /// A key as whoever drives the game without a window presses it. Whether Vision took it.
    pub fn press(&mut self, name: &'static str, pressed: bool, free: bool) -> crate::Took {
        let modifiers = self.modifiers;
        self.key(Some(name), "", modifiers, (pressed, false), free)
    }

    /// Text as whoever drives the game without a window types it.
    pub fn type_text(&mut self, text: &str) -> bool {
        let listens = self.listens();
        if listens {
            self.heard().extend(text.chars().map(Event::Text));
        }
        listens
    }
}
