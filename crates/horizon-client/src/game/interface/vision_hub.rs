//! Vision's own menu in the game (`crates/vision-hub`, `crates/vision-client`): a screen over a
//! world, a layer over the title and the start screen. It takes the window's keys and buttons
//! before the game does, is drawn after everything else and hands back what the game has to do.
use super::{Game, Screen, loading_screen::Loading, vision_menus::front};
use horizon_client::hud::HudBatch;
use vision_client::{Around, Asked, Request, Took, Vision, screens::Which};
use winit::event::WindowEvent;

/// Vision's folder is beside this player's `options.txt`.
pub(super) fn with<T>(what: impl FnOnce(&mut Vision) -> T) -> T {
    let folder = || {
        let options = Game::options_path();
        options.parent().map(Into::into).unwrap_or_default()
    };
    vision_client::with(folder, what)
}

pub(super) fn is_open() -> bool {
    with(|v| v.is_open())
}

/// Whether a menu of Vision's has the places the game's toasts would take.
pub(super) fn covers() -> bool {
    with(|v| v.is_open() || matches!(v.shows(), Some(Which::Pause | Which::Crash)))
}

/// Whether something of Vision's moves on the screen, so the HUD can't be held over.
pub(super) fn draws() -> bool {
    with(|v| v.draws()) || vision_client::vision_pov::draw::moves()
}

/// What the menu shows as the game's version.
pub(super) fn version() -> String {
    format!("Minecraft {}", horizon_core::VANILLA_VERSION)
}

pub(super) fn show_folder(path: &std::path::Path) {
    if let Err(error) =
        std::fs::create_dir_all(path).and_then(|()| horizon_client::desktop::open_path(path))
    {
        log::warn!("Vision: could not open {}: {error}", path.display());
    }
}

/// Shows a file or a page in the system's own program for it.
pub(super) fn show(request: &Request) {
    let shown = match request {
        Request::OpenFile(path) => horizon_client::desktop::open_path(path),
        Request::OpenLink(link) => horizon_client::desktop::open_uri(link),
        _ => Ok(()),
    };
    if let Err(error) = shown {
        log::warn!("Vision: could not open it: {error}");
    }
}

impl Game<'_> {
    /// Hears a window event before the game: true when Vision took it.
    pub(super) fn vision_event(&mut self, event: &WindowEvent) -> bool {
        if !self.options.is_client_start() || self.lan_acting.is_some() {
            return false;
        }
        if self.vision_pov_event(event) {
            return true;
        }
        let free = self.vision_free();
        let modifiers = self.modifiers;
        let letters = self.text_field_focused();
        let took = with(|v| {
            v.may_record = !letters;
            v.event(event, modifiers, free)
        });
        self.vision_input(event);
        match took {
            Took::No => return false,
            Took::Yes => {}
            Took::Open => self.open_vision(Vision::open),
            Took::EditHud => self.open_vision(Vision::edit),
        }
        self.last_input = std::time::Instant::now();
        true
    }

    /// Whether a key may open the menu: nothing else waits for one.
    pub(super) fn vision_free(&mut self) -> bool {
        matches!(self.screen, Screen::Playing | Screen::Paused)
            && self.vision_clear()
            && !self.remote_screen_up()
            && (self.title.is_some() || self.player.is_some())
            && !self.text_field_focused()
    }

    /// Opens the menu or its HUD editor (`what`): as the screen over a world, as a layer over
    /// the title.
    pub(super) fn open_vision(&mut self, what: impl FnOnce(&mut Vision)) {
        if self.title.is_none() {
            let paused = self.screen == Screen::Paused;
            front(|f| f.from_pause = paused);
            self.set_screen(Screen::Vision);
            if self.screen != Screen::Vision {
                // A mod's `screen_opening` answered.
                return;
            }
            self.native_input.mappings.release_all();
            self.keys.clear();
            self.pause_focus = None;
            self.capture(false);
        }
        with(what);
    }

    /// A `key` or `type` command of the control socket, when Vision is what hears the keys. Whether
    /// it was.
    pub(in crate::game) fn vision_command(
        &mut self,
        line: &str,
        words: &[&str],
    ) -> horizon_client::Result<bool> {
        if !self.options.is_client_start() {
            return Ok(false);
        }
        match *words {
            ["type", _, ..] => {
                let text = line.trim_start().strip_prefix("type ").unwrap_or_default();
                Ok(with(|v| v.type_text(text)))
            }
            ["key", key, action] => {
                let code = super::control::key_code(key);
                let Some(name) = code.and_then(horizon_client::keybinds::key_name) else {
                    return Ok(false);
                };
                if action != "up" && self.vision_pov_key(name) {
                    return Ok(true);
                }
                let free = self.vision_free();
                let letters = self.text_field_focused();
                with(|v| v.may_record = !letters);
                let took = with(|v| match action {
                    "up" => v.press(name, false, free),
                    "tap" => {
                        let took = v.press(name, true, free);
                        v.press(name, false, free);
                        took
                    }
                    _ => v.press(name, true, free),
                });
                match took {
                    Took::No => return Ok(false),
                    Took::Yes => {}
                    Took::Open => self.open_vision(Vision::open),
                    Took::EditHud => self.open_vision(Vision::edit),
                }
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    pub(super) fn close_vision(&mut self) {
        with(|v| {
            if v.is_open() {
                v.close();
            }
        });
        // Replay's editor is what was under it.
        if self.screen == Screen::Vision && !is_open() {
            if front(|f| std::mem::take(&mut f.from_pause)) {
                self.set_screen(Screen::Paused);
                return;
            }
            self.set_screen(Screen::Playing);
            if self.screen == Screen::Playing && self.title.is_none() {
                self.capture(true);
            }
        }
    }

    /// The menu over the finished frame, and what it asks for.
    pub(super) fn draw_vision(&mut self, batch: &mut HudBatch) {
        if !self.options.is_client_start() || self.vision_shot_drawn(batch) {
            return;
        }
        self.vision_added_frame();
        self.vision_wardrobe_frame();
        self.vision_packs_frame();
        // The lobby and the pause screen were drawn in the title's and the pause menu's place.
        if with(|v| matches!(v.shows(), Some(Which::Game(_) | Which::Crash))) {
            self.draw_vision_menus(batch);
        }
        // The game changed the screen on its own: a death, a kick, a world opened from a link.
        let editor = matches!(self.screen, Screen::Vision)
            || self.title.is_some() && self.screen == Screen::Playing;
        with(|v| v.aside = !editor);
        let open = is_open();
        if open && self.title.is_none() && self.screen != Screen::Vision {
            with(Vision::close);
        } else if self.screen == Screen::Vision && (!open || self.title.is_some()) {
            self.close_vision();
        }
        if with(|v| v.is_editing()) {
            if self.title.is_some() {
                vision_client::parts::begin_parts();
            }
            self.draw_part_examples(batch);
        }
        let skin = is_open().then(|| self.player_face_skin(self.own_uuid()));
        let (player, version, mouse) = (self.options.player_name(), version(), self.cursor.pixel());
        // The editor shows the game as it is, which holds the settings the menu may change.
        let (editing, mirror) = with(|v| (v.is_editing(), v.shows_player()));
        let mut own = (editing || mirror).then(|| self.settings.clone());
        let world = self.vision_world().map(str::to_owned);
        // The lobby's player stands in for the one of a world.
        let stand_in = (mirror && self.title.is_some())
            .then(|| self.vision_stand_in())
            .flatten();
        let own_model = stand_in.map(|model| self.player_model.replace(model));
        let game = &*self;
        let mut figure =
            |batch: &mut HudBatch, figure| game.draw_vision_figure(batch, figure, 1.0);
        let around = if let Some(settings) = &mut own {
            Around {
                batch,
                atlas: &game.gui.atlas,
                mouse,
                settings,
                player: &player,
                version: &version,
                skin: skin.as_deref(),
                world: world.as_deref(),
                scene: if editing { game.vision_scene() } else { None },
                figure: if mirror { Some(&mut figure) } else { None },
            }
        } else {
            Around {
                batch,
                atlas: &self.gui.atlas,
                mouse,
                settings: &mut self.settings,
                player: &player,
                version: &version,
                skin: skin.as_deref(),
                world: world.as_deref(),
                scene: None,
                figure: None,
            }
        };
        let Asked { requests, settings } = with(|v| v.draw(around));
        if let Some(own) = own_model {
            self.player_model = own;
        }
        if let Some(own) = own.filter(|_| settings) {
            self.settings = own;
        }
        if settings {
            self.settings.save(&Self::options_path());
            self.apply_ui_settings();
        }
        for request in requests {
            match request {
                Request::Close => self.close_vision(),
                // The menu became the editor.
                Request::EditHud => {}
                // The lobby's and the pause screen's (`vision_todo`).
                Request::OpenMenu | Request::Menu(_) | Request::Scene(_) => {}
                Request::OpenFolder(path) => show_folder(&path),
                Request::OpenFile(_) | Request::OpenLink(_) => show(&request),
                Request::OpenMod(id) => self.vision_open_mod(&id),
                Request::SwitchMod(id) => self.vision_switch_mod(&id),
                Request::Action {
                    module: "replay",
                    key: "editor",
                } => {
                    self.close_vision();
                    self.vision_open_editor();
                }
                Request::Action {
                    module: "voice_chat",
                    key: "open",
                } => self.vision_open_voice(true),
                Request::Action {
                    module: "vision",
                    key: "convert",
                } => self.vision_convert_sensitivity(),
                Request::Action { module, key } => {
                    log::warn!("Vision: nothing answers the button {module}.{key}");
                }
                Request::Sound(sound) => {
                    if let Some((event, pitch, volume)) = Vision::sound(sound) {
                        self.audio.play_ui(event, pitch, volume);
                    }
                }
            }
        }
    }

    /// Whether the HUD makes room for the menu.
    pub(super) fn vision_hides_hud(&self) -> bool {
        if let Some(hud) = super::vision_replay_export::shot_hud() {
            return !hud;
        }
        self.vision_spotlights()
            || vision_client::mods::zoom::hides_hud()
            || self.screen == Screen::Vision && vision_client::hides_hud()
    }
}

/// The same on the start screen, while the game itself still loads.
impl Loading {
    pub(super) fn vision_event(&mut self, event: &WindowEvent) -> bool {
        let front = self.gui.is_some() && self.menu.is_idle_title();
        let modifiers = self.menu.modifiers;
        match with(|v| v.event(event, modifiers, front)) {
            Took::No => false,
            Took::Yes => true,
            Took::Open => {
                with(Vision::open);
                true
            }
            Took::EditHud => {
                with(Vision::edit);
                true
            }
        }
    }

    pub(super) fn draw_vision(&mut self, batch: &mut HudBatch) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        if self.menu.pending.is_some() {
            return;
        }
        let player = self.options.as_ref().map(|o| o.player_name());
        let around = Around {
            batch,
            atlas: &gui.atlas,
            mouse: self.menu.cursor.pixel(),
            settings: &mut self.settings,
            player: player.as_deref().unwrap_or("Player"),
            version: &version(),
            skin: None,
            world: None,
            scene: None,
            figure: None,
        };
        let Asked { requests, settings } = with(|v| v.draw(around));
        if settings {
            self.settings.save(&Game::options_path());
            self.apply_menu_settings();
        }
        for request in requests {
            // No sound engine and no world here yet.
            if let Request::OpenFolder(path) = request {
                show_folder(&path);
            }
        }
    }
}
