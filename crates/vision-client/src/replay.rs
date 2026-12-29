//! Replay's editor, the name asked for a take, and Replay's keys while the player plays.
use crate::{Around, Mode, Vision, host};
use std::path::Path;
use vision_config::keybind::Press;
use vision_hub::{Frame, Request};
use vision_replay::{
    desk::{self, Desk},
    settings::REPLAY,
    view::{Ask, Naming, Studio},
};

/// What a key of Replay's asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayKey {
    Record,
    /// Keep this many seconds.
    Save(i32),
    PauseShadow,
    Marker,
    Accept,
    Decline,
}

/// What the player typed to end in the editor or in the name of a take.
#[derive(Default)]
pub(crate) struct Replay {
    pub studio: Option<Box<Studio>>,
    pub naming: Option<Naming>,
    keys: Vec<ReplayKey>,
    asks: Vec<Ask>,
}

impl Replay {
    /// Notes the key when it is one of Replay's. `free`: the player plays; without it only the
    /// keys that work over every menu count.
    pub fn pressed(&mut self, press: &Press, free: bool) {
        let r = REPLAY.get();
        if !r.on {
            return;
        }
        let everywhere = [
            (&r.record_key, ReplayKey::Record),
            (&r.save_key, ReplayKey::Save(r.clip_seconds())),
            (&r.save_15_key, ReplayKey::Save(15)),
            (&r.save_30_key, ReplayKey::Save(30)),
            (&r.pause_key, ReplayKey::PauseShadow),
        ];
        let playing = [
            (&r.marker_key, ReplayKey::Marker),
            (&r.accept_key, ReplayKey::Accept),
            (&r.decline_key, ReplayKey::Decline),
        ];
        let heard = everywhere
            .iter()
            .chain(playing.iter().filter(|_| free))
            .filter(|(bind, _)| press.completes(bind));
        self.keys.extend(heard.map(|(_, key)| *key));
    }
}

impl Vision {
    /// Opens the editor over the title. `protocol` is the one recordings are read with.
    pub fn open_studio(&mut self, protocol: i32) {
        if self.replay.studio.is_none() {
            desk::probe_encoders(&self.root);
            let desk = Desk::open(&self.root, protocol);
            self.replay.studio = Some(Box::new(Studio::new(desk)));
        }
        self.enter(Mode::Studio);
    }
    /// The editor, also while the mod menu is over it.
    pub fn studio(&mut self) -> Option<&mut Studio> {
        self.replay.studio.as_deref_mut()
    }
    pub fn has_studio(&self) -> bool {
        self.replay.studio.is_some()
    }
    /// The editor is what is on the screen.
    pub fn in_studio(&self) -> bool {
        self.mode == Mode::Studio
    }
    /// Closes the editor and all that is over it.
    pub fn close_studio(&mut self) {
        self.replay.studio = None;
        self.close();
    }
    pub fn take_studio_asks(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.replay.asks)
    }

    /// Asks for the name of the take that begins at `start` in `file`.
    pub fn name_take(&mut self, file: String, start: i32) {
        self.replay.naming = Some(Naming::new(file, start));
        self.enter(Mode::Naming);
    }

    /// The keys pressed since this was asked last.
    pub fn take_replay_keys(&mut self) -> Vec<ReplayKey> {
        std::mem::take(&mut self.replay.keys)
    }

    /// Vision's own folder, whichever profile is active.
    pub fn root(&self) -> &Path {
        &self.root
    }

    fn enter(&mut self, mode: Mode) {
        self.mode = mode;
        self.since = self.now();
        self.events.clear();
    }

    /// Whether a letter pressed now is typed into a field of Vision's.
    pub(crate) fn typing(&self) -> bool {
        self.hub.wants_keys()
            || self.menus.wants_keys()
            || self.mode == Mode::Naming
            || self.in_studio() && self.replay.studio.as_ref().is_some_and(|s| s.is_typing())
    }

    /// Draws the editor or the name's dialog, whichever is open, and what there is to tell.
    pub(crate) fn draw_replay(&mut self, around: Around) -> Vec<Request> {
        let (screen, gui) = (
            (around.batch.width, around.batch.height),
            around.batch.scale,
        );
        let now = self.now();
        let (events, at) = self.events.frame(gui);
        let mut host = host::InGame {
            clipboard: &mut self.clipboard,
            settings: around.settings,
            atlas: around.atlas,
            player: around.player,
            version: around.version,
            skin: around.skin,
            exports: &self.exports,
            figure: None,
            changed: false,
        };
        let mut frame = Frame {
            batch: around.batch,
            atlas: around.atlas,
            screen,
            gui,
            mouse: at.unwrap_or(around.mouse),
            events,
            modifiers: self.modifiers,
            now,
            host: &mut host,
            store: &mut self.store,
            modules: &self.modules,
            open: true,
        };
        let mut requests;
        if self.mode == Mode::Naming {
            let Some(naming) = &mut self.replay.naming else {
                return vec![Request::Close];
            };
            let name = naming.draw(frame.first());
            requests = naming.take_requests();
            if let Some(name) = name {
                desk::name_take(&self.root, &naming.file, naming.start, &name);
                self.replay.naming = None;
                requests.push(Request::Close);
            }
        } else {
            let Some(studio) = &mut self.replay.studio else {
                return vec![Request::Close];
            };
            studio.draw(frame.first());
            self.replay.asks.extend(studio.take_asked());
            requests = studio.take_requests();
            for notice in studio.desk.notices() {
                if notice.bad {
                    self.hub.toasts.warn("Replay", &notice.text);
                } else {
                    self.hub.toasts.say("Replay", &notice.text);
                }
            }
        }
        // The hub has nothing open here but what it has to say.
        frame.open = false;
        self.hub.draw(frame);
        requests.extend(self.hub.take_requests());
        requests
    }
}
