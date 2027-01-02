//! Vision's lobby over the title, its pause screen over a world and the first tour of the game's
//! own menus: what they are told of the game, and what the game does for them. How they look is
//! `crates/vision-hub`'s (`menus`).
use super::{Game, Screen, loading_screen::Loading, perspective::PreviewPose, vision_hub::with};
use horizon_client::{
    camera::CameraType,
    gfx::{Renderer, panorama},
    hud::HudBatch,
    lang,
    mobs::Mob,
    multiplayer::{self, Ping, Saved},
    options_ui::Page,
    text::Text,
    title::{self, Action, Mode, Title, WorldEntry, lobby as main},
    widgets,
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant, SystemTime},
};
use vision_client::{
    Around, Asked, PREFERENCES, Request, Show, Step, Vision,
    mods::crash,
    prefs::{Main, PauseStyle, Prefs, Source},
    screens::{
        Ask, Figure, Kind, Open, Row, Spot, State, Where, Which, logo_place,
        scenes::{self, Making},
    },
    vision_hud::photo::{Photo, Ready},
    vision_replay::settings::REPLAY,
};

/// How many worlds and servers the lobby has at hand.
const SPOTS: usize = 6;
/// And how many when all of them show as planets. A server is asked how it is, a world is not.
const EVERY_WORLD: usize = 400;
const EVERY_SERVER: usize = 42;
/// Between two looks at the saves, and at the servers.
const WORLDS_AGAIN: Duration = Duration::from_secs(20);
const SERVERS_AGAIN: Duration = Duration::from_secs(60);

/// What these menus keep. It outlives the loading screen, whose title becomes the game's.
#[derive(Default)]
pub(super) struct Front {
    /// Every world and server is listed, for the planets.
    every: bool,
    worlds: Vec<Spot>,
    worlds_come: Option<Receiver<Vec<Spot>>>,
    worlds_at: Option<Instant>,
    saved: Option<(Instant, Saved)>,
    servers: Vec<Spot>,
    /// A server's icon, and the pixels it was made of.
    icons: HashMap<String, (Arc<Vec<u8>>, Option<Photo>)>,
    faces: Option<(String, Arc<panorama::Faces>)>,
    faces_come: Option<(String, Receiver<Option<panorama::Faces>>)>,
    /// Scenes whose files can't be read.
    bad: HashSet<String>,
    /// Where the camera looks in the scene that shows.
    view: Option<(f32, f32)>,
    /// What the player asked for while a frame was drawn, for between two frames.
    todo: Vec<Request>,
    model: Option<Mob>,
    model_since: Option<Instant>,
    /// The world or server the player is in, and since when.
    place: Option<(String, Instant)>,
    pub making: Making,
    /// The camera before the pause screen turned it to the player.
    camera: Option<CameraType>,
    /// The main menu shows and the crash screen knows it.
    in_menu: bool,
    /// The Mods page knows the installed mods, and the page of one of them is open.
    pub added_known: bool,
    pub in_mod: bool,
    /// The voice chat's menu was opened from here, and how far that is.
    pub voice: Option<super::vision_added::Voice>,
    /// The mod menu was opened from the pause screen, which it goes back to.
    pub from_pause: bool,
}

thread_local! {
    static FRONT: RefCell<Front> = RefCell::default();
}

pub(super) fn front<T>(what: impl FnOnce(&mut Front) -> T) -> T {
    FRONT.with_borrow_mut(what)
}

/// Where the title's camera looks when a scene is behind it, as yaw and pitch.
pub(in crate::game) fn view() -> Option<(f32, f32)> {
    front(|f| f.view)
}

/// Whether Vision's pause screen stands in for the game's.
pub(super) fn pauses() -> bool {
    PREFERENCES.get().pause_style != PauseStyle::Minecraft
}

/// Whether the pause screen is Minecraft's own, down to its buttons.
pub(super) fn plain_pause() -> bool {
    !pauses()
}

/// Whether the title's own music may play.
pub(super) fn title_music() -> bool {
    let prefs = PREFERENCES.get();
    prefs.main != Main::Lobby || prefs.lobby_music
}

/// Does `what` away from the frame and hands over what comes of it.
fn away<T: Send + 'static>(
    name: &str,
    what: impl FnOnce() -> T + Send + 'static,
) -> Option<Receiver<T>> {
    let (send, come) = std::sync::mpsc::channel();
    let started = std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = send.send(what());
        });
    match started {
        Ok(_) => Some(come),
        Err(error) => {
            log::warn!("Vision: no thread for {name}: {error}");
            None
        }
    }
}

/// "3 days ago".
fn ago(then: SystemTime) -> String {
    let minutes = then.elapsed().map_or(0, |d| d.as_secs() / 60);
    let words = |n: u64, one: &str| format!("{n} {one}{} ago", if n == 1 { "" } else { "s" });
    match minutes {
        0..2 => "Just now".into(),
        2..60 => words(minutes, "minute"),
        60..1440 => words(minutes / 60, "hour"),
        1440..43200 => words(minutes / 1440, "day"),
        43200..525_600 => words(minutes / 43200, "month"),
        _ => words(minutes / 525_600, "year"),
    }
}

fn world_spot(saves: &Path, world: &WorldEntry) -> Spot {
    let mode = match world.game_mode {
        _ if world.hardcore => "Hardcore",
        1 => "Creative",
        2 => "Adventure",
        3 => "Spectator",
        _ => "Survival",
    };
    let state = if world.locked {
        State::Blocked("Already open".into())
    } else if world.corrupted {
        State::Blocked("Can't be read".into())
    } else if world.manual_conversion {
        State::Blocked("From a very old version".into())
    } else if let Some(version) = &world.incompatible {
        State::Blocked(format!("Made for {version}"))
    } else {
        State::Ready
    };
    let icon = std::fs::read(saves.join(&world.folder).join("icon.png")).ok();
    let ready = Ready {
        most: 128,
        ..Ready::default()
    };
    Spot {
        id: world.folder.clone(),
        name: world.name.clone(),
        detail: format!("{mode}  ·  {}", ago(world.modified)),
        picture: icon.and_then(|png| Photo::load(&png, ready)),
        state,
    }
}

fn server_state(ping: Ping) -> (State, String) {
    let first = |motd: Text| {
        motd.plain()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    match ping {
        Ping::Pinging => (State::Asking, String::new()),
        Ping::Ok {
            motd, players, ms, ..
        } => {
            let players = players.map(|p| p.0);
            let ms = u64::try_from(ms).unwrap_or(u64::MAX);
            (State::Online { players, ms }, first(motd))
        }
        Ping::Incompatible { version, .. } => (
            State::Blocked(format!("Runs {}", version.plain())),
            String::new(),
        ),
        Ping::Failed(_) | Ping::Unresolved => (State::Offline, String::new()),
    }
}

impl Front {
    /// Keeps what the lobby lists up to date.
    fn list(&mut self, saves: &Path, prefs: &Prefs) {
        let all = with(|v| v.wants_all());
        if all && !std::mem::replace(&mut self.every, all) {
            (self.worlds_at, self.saved) = (None, None);
        }
        self.every = all;
        let (most_worlds, most_servers) = if all {
            (EVERY_WORLD, EVERY_SERVER)
        } else {
            (SPOTS, SPOTS)
        };
        if let Some(come) = &self.worlds_come {
            match come.try_recv() {
                Ok(worlds) => (self.worlds, self.worlds_come) = (worlds, None),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.worlds_come = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        } else if self.worlds_at.is_none_or(|at| at.elapsed() > WORLDS_AGAIN) {
            self.worlds_at = Some(Instant::now());
            let (saves, last) = (saves.to_owned(), prefs.last_world.clone());
            self.worlds_come = away("Vision worlds", move || {
                let worlds = title::list_worlds(&saves);
                let near = |(i, w): &(usize, &WorldEntry)| *i < most_worlds || w.folder == last;
                let shown = worlds.iter().enumerate().filter(near);
                shown.map(|(_, w)| world_spot(&saves, w)).collect()
            });
        }
        if prefs.play_from != Source::Servers {
            return;
        }
        if self
            .saved
            .as_ref()
            .is_none_or(|(at, _)| at.elapsed() > SERVERS_AGAIN)
        {
            self.saved = Some((Instant::now(), Saved::ask(saves, most_servers)));
        }
        let Some((_, saved)) = &self.saved else {
            return;
        };
        let old = std::mem::take(&mut self.servers);
        for server in &saved.servers {
            let (ping, icon) = saved.about(&server.ip);
            let (mut state, mut detail) = server_state(ping);
            // While it is asked again, what it said last stays.
            if state == State::Asking
                && let Some(before) = old.iter().find(|s| s.id == server.ip)
            {
                (state, detail) = (before.state.clone(), before.detail.clone());
            }
            if let Some(icon) = icon
                && self
                    .icons
                    .get(&server.ip)
                    .is_none_or(|(of, _)| !Arc::ptr_eq(of, &icon))
            {
                let photo = Photo::new(64, 64, icon.to_vec(), Ready::default());
                self.icons.insert(server.ip.clone(), (icon, photo));
            }
            self.servers.push(Spot {
                id: server.ip.clone(),
                name: server.name.clone(),
                detail,
                picture: self
                    .icons
                    .get(&server.ip)
                    .and_then(|(_, photo)| photo.clone()),
                state,
            });
        }
    }

    /// Puts the scene the player chose behind the title, or `own`, the game's panorama.
    fn scene(
        &mut self,
        renderer: Option<&mut Renderer>,
        own: &Arc<panorama::Faces>,
        prefs: &Prefs,
    ) {
        let lobby = prefs.main == Main::Lobby;
        let wanted = with(|v| {
            let scene = v.scenes.chosen(&prefs.scene).filter(|_| lobby)?;
            let look = (scene.yaw, scene.view);
            Some((scene.id.clone(), look, v.scenes.folder(&scene.id)))
        });
        if let Some((id, come)) = &self.faces_come
            && let Ok(faces) = come.try_recv()
        {
            match faces {
                Some(faces) => self.faces = Some((id.clone(), Arc::new(faces))),
                None => drop(self.bad.insert(id.clone())),
            }
            self.faces_come = None;
        }
        let wanted = wanted.filter(|(id, ..)| !self.bad.contains(id));
        if let Some((id, _, folder)) = &wanted
            && self.faces.as_ref().is_none_or(|(of, _)| of != id)
            && self.faces_come.is_none()
        {
            let (folder, of) = (folder.clone(), id.clone());
            let come = away("Vision scene", move || {
                let faces = scenes::sides(&folder, &of).map_err(Into::into).and_then(panorama::Faces::own);
                faces
                    .map_err(|error| log::warn!("Vision: scene {}: {error}", folder.display()))
                    .ok()
            });
            self.faces_come = come.map(|come| (id.clone(), come));
        }
        let shown = wanted.and_then(|(id, look, _)| {
            let (_, faces) = self.faces.as_ref().filter(|(of, _)| *of == id)?;
            Some((faces, look))
        });
        let Some(renderer) = renderer else { return };
        match shown {
            Some((faces, (yaw, view))) => {
                renderer.show_panorama(faces, view.fov);
                // The panorama turns the other way round.
                self.view = Some((-yaw, view.pitch));
            }
            None => {
                renderer.show_panorama(own, panorama::FOV);
                self.view = None;
                if !lobby {
                    self.faces = None;
                }
            }
        }
    }

    fn shown_scene(&self) -> Option<String> {
        self.view.and(self.faces.as_ref()).map(|(id, _)| id.clone())
    }

    /// Where the player is, and since when.
    fn at(&mut self, key: &str) -> u64 {
        if self.place.as_ref().is_none_or(|(of, _)| of != key) {
            self.place = Some((key.to_owned(), Instant::now()));
        }
        self.place
            .as_ref()
            .map_or(0, |(_, since)| since.elapsed().as_secs())
    }
}

/// Tells the crash screen where the player is and whether the connection was lost.
fn note_trouble(title: &Title) {
    static ARRIVED: std::sync::Once = std::sync::Once::new();
    ARRIVED.call_once(|| {
        // The settings are read when Vision is first asked for.
        with(|_| ());
        crash::arrive(&horizon_client::logging::game_home());
    });
    match &title.mode {
        // Back from wherever they were. The next world is noted while this menu still shows.
        Mode::Main if !front(|f| std::mem::replace(&mut f.in_menu, true)) => crash::now_at(None),
        Mode::Multiplayer(multiplayer::Screen::Disconnected { reason, .. }) => {
            front(|f| f.in_menu = false);
            let mut keys = Vec::new();
            translations(reason, &mut keys);
            crash::lost(Some((&reason.plain(), &keys)), crash::here);
            return;
        }
        _ => {}
    }
    crash::lost(None, || None);
}

/// Minecraft's names of the texts in `text`.
fn translations(text: &Text, into: &mut Vec<String>) {
    fn look(value: &serde_json::Value, into: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                into.extend(
                    map.get("translate")
                        .and_then(|t| t.as_str())
                        .map(Into::into),
                );
                map.values().for_each(|v| look(v, into));
            }
            serde_json::Value::Array(list) => list.iter().for_each(|v| look(v, into)),
            _ => {}
        }
    }
    if let Some(component) = text.source_component() {
        look(component, into);
    }
}

/// The menu the title is, once it is all there.
fn title_shows(title: &mut Title, prefs: &Prefs, screen: (f32, f32), gui: f32) -> Option<Which> {
    note_trouble(title);
    let lobby = prefs.main == Main::Lobby;
    title.lobby = lobby.then(|| logo_place(screen, gui));
    title.plain = prefs.main == Main::Minecraft;
    title.rejoin = (prefs.rejoin && !title.plain)
        .then(|| prefs.last_server.clone())
        .filter(|s| !s.is_empty());
    if title.preparing() {
        return None;
    }
    let ready = match &title.mode {
        Mode::Main if lobby => title.lobby_opens().1,
        Mode::Main => title.settled(),
        Mode::Multiplayer(multiplayer::Screen::Disconnected { .. }) => true,
        _ => false,
    };
    if ready && crash::trouble().is_some() {
        return Some(Which::Crash);
    }
    match &title.mode {
        Mode::Main if lobby => title.lobby_opens().1.then_some(Which::Lobby),
        Mode::Main => title.settled().then_some(Which::Game("title")),
        Mode::Select { .. } => Some(Which::Game("worlds")),
        Mode::Multiplayer(multiplayer::Screen::List { .. }) => Some(Which::Game("servers")),
        _ => None,
    }
}

/// The tour of one of the game's own menus.
fn tour(of: Which) -> &'static [Step] {
    const fn step(at: &'static str, title: &'static str, text: &'static str) -> Step {
        Step { at, title, text }
    }
    match of {
        Which::Game("title") => {
            const {
                &[
                    step(
                        "",
                        "Welcome to Vision",
                        "This is the classic main menu. This tour shows you round in a minute, and you can skip it.",
                    ),
                    step(
                        "play",
                        "Play",
                        "Your own worlds, servers to play on with others, and Minecraft Realms.",
                    ),
                    step(
                        "options",
                        "Minecraft's settings",
                        "Video, sounds, controls, language and everything else the game itself can change.",
                    ),
                    step(
                        "",
                        "Vision's own menu",
                        "Press Right Shift anywhere to open it: every mod, the HUD editor and your profiles. The lobby, another main menu with you in it, is in its preferences.",
                    ),
                ]
            }
        }
        Which::Game("worlds") => {
            const {
                &[
                    step(
                        "list",
                        "Your worlds",
                        "Every world on this computer, the last one you played on top. Double click one to play it.",
                    ),
                    step(
                        "new",
                        "A new world",
                        "Choose its name, game mode, difficulty and seed, then start.",
                    ),
                    step(
                        "edit",
                        "Look after them",
                        "Rename the picked world, make a backup, delete it or make a new one just like it.",
                    ),
                ]
            }
        }
        Which::Game("servers") => {
            const {
                &[
                    step(
                        "list",
                        "Your servers",
                        "Each one shows how many are playing and how quick it answers. Double click one to join.",
                    ),
                    step(
                        "add",
                        "Add a server",
                        "Give it a name and an address and it stays in this list.",
                    ),
                    step(
                        "direct",
                        "Just once",
                        "Joins an address without keeping it.",
                    ),
                ]
            }
        }
        Which::Game("settings") => {
            const {
                &[
                    step(
                        "pages",
                        "Minecraft's settings",
                        "Pick a page here. Vision's own mods have their settings in Vision's menu, on Right Shift.",
                    ),
                    step(
                        "list",
                        "Every setting",
                        "Point at one and the strip below says what it does. Changes work at once.",
                    ),
                ]
            }
        }
        Which::Game("pause") => {
            const {
                &[step(
                    "",
                    "The pause menu",
                    "Escape brings you back to the game. Vision's own pause screen, with your music and your cards, is in its preferences, on Right Shift.",
                )]
            }
        }
        _ => &[],
    }
}

/// The parts of the game's own menu that its tour points at, as it was last drawn.
fn marks(of: Which, (w, h): (f32, f32)) -> Vec<(&'static str, [f32; 4])> {
    let Which::Game(of) = of else {
        return Vec::new();
    };
    let drawn = widgets::last_labelled();
    let round = |is: &dyn Fn(&widgets::Widget) -> bool| {
        let boxes = drawn
            .iter()
            .filter(|w| is(w))
            .map(|w| [w.x, w.y, w.x + w.w, w.y + w.h]);
        let all = boxes.reduce(|a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })?;
        Some([all[0], all[1], all[2] - all[0], all[3] - all[1]])
    };
    let ids = |ids: &[&str]| round(&|w: &widgets::Widget| w.id.is_some_and(|id| ids.contains(&id)));
    let label = |key: &str, plain: &str| {
        let text = lang::get_or(key, plain);
        round(&move |w: &widgets::Widget| w.label == text)
    };
    let list = Some([w / 2.0 - 160.0, 40.0, 320.0, h - 112.0]);
    let marks = match of {
        "title" => vec![
            (
                "play",
                ids(&["singleplayer", "multiplayer", "minecraft-realms"]),
            ),
            ("options", ids(&["options"])),
        ],
        "worlds" => vec![
            ("list", list),
            ("new", ids(&["create-new-world"])),
            ("edit", ids(&["edit", "delete", "re-create"])),
        ],
        "servers" => vec![
            ("list", list),
            ("add", label("selectServer.add", "Add Server")),
            ("direct", label("selectServer.direct", "Direct Connection")),
        ],
        "settings" => {
            let [pages, list] = horizon_client::settings_shell::tour_marks(w, h);
            vec![("pages", Some(pages)), ("list", Some(list))]
        }
        _ => Vec::new(),
    };
    marks
        .into_iter()
        .filter_map(|(name, rect)| Some((name, rect?)))
        .collect()
}

/// Whether this is the whole code of a friend's world.
fn is_code(code: &str) -> bool {
    horizon_client::net::is_invite(code, true)
}

/// What the lobby asks of the title it stands in for.
fn ask_title(title: &mut Title, ask: &Ask) -> Action {
    let button = |title: &mut Title, id| title.press_main(id);
    match ask {
        Ask::World(folder) => title.play_folder(folder),
        Ask::Server(address) => {
            let name = front(|f| {
                f.servers
                    .iter()
                    .find(|s| s.id == *address)
                    .map(|s| s.name.clone())
            });
            title.join_saved(address, name.as_deref().unwrap_or(address))
        }
        Ask::Invite(false) => {
            with(Vision::invite_done);
            Action::None
        }
        Ask::Invite(true) => {
            let Some((address, name)) = with(|v| v.invite()) else {
                return Action::None;
            };
            let action = title.join_saved(&address, name);
            // Else the player is asked about playing online first.
            if matches!(action, Action::Connect { .. }) {
                with(Vision::invite_done);
            }
            action
        }
        Ask::Open(open) => match open {
            Open::Worlds => button(title, main::WORLDS),
            Open::Servers => button(title, main::SERVERS),
            Open::Realms => button(title, main::REALMS),
            Open::Friends => button(title, main::FRIENDS),
            Open::Options => button(title, main::OPTIONS),
            Open::Language => button(title, main::LANGUAGE),
            Open::Accessibility => button(title, main::ACCESSIBILITY),
            Open::Quit => button(title, main::QUIT),
            Open::Credits => Action::Credits,
            Open::Replays => Action::None,
            Open::NewWorld => {
                title.open_new_world();
                Action::None
            }
            Open::AddServer | Open::DirectConnect if !title.allows_multiplayer => Action::None,
            Open::AddServer => {
                title.open_by_id("add_server");
                Action::None
            }
            Open::DirectConnect => {
                title.open_by_id("direct_connect");
                Action::None
            }
        },
        Ask::Row(_)
        | Ask::SaveScene
        | Ask::Accounts
        | Ask::Account(_)
        | Ask::NoAccount => Action::None,
    }
}

/// Remembers what the player went to, for the lobby to offer it first.
pub(in crate::game) fn went_to_world(folder: &str) {
    crash::now_at(Some(crash::Place::World(folder.to_owned())));
    if PREFERENCES.get().last_world != folder {
        PREFERENCES.change(|p| p.last_world = folder.to_owned());
    }
    front(|f| f.worlds_at = None);
}

pub(in crate::game) fn went_to_server(address: &str) {
    crash::now_at(Some(crash::Place::Server(address.to_owned())));
    if PREFERENCES.get().last_server != address {
        PREFERENCES.change(|p| p.last_server = address.to_owned());
    }
}

/// Lets a controller go to what can be pressed.
fn target_stops(batch: &HudBatch) {
    let stops = with(|v| v.stops((batch.width, batch.height), batch.scale));
    for rect in stops {
        widgets::target_as(rect, widgets::Kind::Button);
    }
}

/// The game's icon for a row of the pause menu.
fn row_icon(id: u8) -> &'static str {
    match id {
        0 => "play",
        1 => "cog",
        2 => "close",
        3 => "list",
        4 => "star",
        9 => "cube",
        10 => "person",
        11 => "external-link",
        12 => "alert-circle",
        13 | 14 => "chat",
        15 => "profiles",
        30 => "grid",
        _ => "settings",
    }
}

fn dimension_name(id: &str) -> String {
    match id.strip_prefix("minecraft:").unwrap_or(id) {
        "overworld" => "Overworld".into(),
        "the_nether" => "The Nether".into(),
        "the_end" => "The End".into(),
        other => {
            let name = other
                .rsplit([':', '/'])
                .next()
                .unwrap_or(other)
                .replace('_', " ");
            let mut letters = name.chars();
            letters
                .next()
                .map_or_else(String::new, |c| c.to_uppercase().chain(letters).collect())
        }
    }
}

impl Game<'_> {
    /// Whether nothing the game has to ask stands over its menus.
    pub(super) fn vision_clear(&self) -> bool {
        self.options.is_client_start()
            && self.lan_acting.is_none()
            && !self.dialog_open()
            && !self.reload_overlay_shown()
            && self.active_editor_overlay().is_none()
            && self.server_packs.prompt.is_none()
            && self.code_of_conduct.is_none()
            && self.command_prompt.is_none()
            && self.link_prompt.is_none()
    }

    fn vision_shows(&mut self, screen: (f32, f32), gui: f32) -> Option<Which> {
        let prefs = PREFERENCES.get();
        let clear = self.vision_clear();
        if let Some(title) = &mut self.title {
            let which = title_shows(title, &prefs, screen, gui);
            return match self.screen {
                _ if !clear => None,
                Screen::Playing | Screen::Paused => which,
                Screen::Options if self.ui.options.page() == Page::Main => {
                    Some(Which::Game("settings"))
                }
                _ => None,
            };
        }
        if !clear || self.player.is_none() || self.remote_screen_up() {
            return None;
        }
        match self.screen {
            Screen::Paused if self.pause_menu && pauses() => Some(Which::Pause),
            Screen::Paused if self.pause_menu => Some(Which::Game("pause")),
            Screen::Options if self.ui.options.page() == Page::Main => {
                Some(Which::Game("settings"))
            }
            _ => None,
        }
    }

    /// Before a frame's interface is drawn: which of Vision's menus shows, and what is behind it.
    pub(super) fn vision_front(&mut self, batch: &HudBatch) {
        if !self.options.is_client_start() {
            return;
        }
        let which = self.vision_shows((batch.width, batch.height), batch.scale);
        let before = with(|v| v.shows());
        with(|v| v.show(which, which.map_or(&[], tour)));
        if before != which {
            super::vision_accounts::another_menu();
        }
        if which == Some(Which::Pause) && before != which {
            self.vision_scene_by_itself();
        }
        self.vision_spotlight(which);
        if let Some(title) = &self.title {
            let prefs = PREFERENCES.get();
            let saves = title.saves.clone();
            front(|f| {
                f.place = None;
                f.making = Making::Ready;
                if prefs.main == Main::Lobby && matches!(title.mode, Mode::Main) {
                    f.list(&saves, &prefs);
                } else {
                    // Another look at them on the way back.
                    f.worlds_at = None;
                }
                f.scene(self.renderer.as_mut(), &self.gui.panorama, &prefs);
            });
        } else {
            front(|f| (f.model, f.model_since, f.in_menu) = (None, None, false));
        }
    }

    /// The camera turns to the player while that pause screen shows, and back after it.
    fn vision_spotlight(&mut self, which: Option<Which>) {
        let spotlight =
            which == Some(Which::Pause) && PREFERENCES.get().pause_style == PauseStyle::Spotlight;
        // The pictures of a scene are taken without the player in them.
        let wanted = if self.vision_capturing() {
            Some(CameraType::FirstPerson)
        } else {
            spotlight.then_some(CameraType::ThirdPersonFront)
        };
        let kept = front(|f| f.camera);
        match (wanted, kept) {
            (Some(wanted), _) => {
                if kept.is_none() {
                    front(|f| f.camera = Some(self.camera_type));
                }
                if self.camera_type != wanted {
                    self.apply_camera_type(wanted);
                }
            }
            // The options and the like open from it: it is still paused.
            (None, Some(before))
                if self.title.is_some() || self.screen == Screen::Playing || which.is_some() =>
            {
                front(|f| f.camera = None);
                self.apply_camera_type(before);
            }
            _ => {}
        }
    }

    /// Whether the pause screen that shows the player leaves the HUD out.
    pub(super) fn vision_spotlights(&self) -> bool {
        front(|f| f.camera.is_some()) && self.camera_type == CameraType::ThirdPersonFront
    }

    fn vision_rows(&self, w: f32, h: f32) -> Vec<Row> {
        let places = self.pause_places(w, h);
        let mut rows: Vec<Row> = self
            .pause_controls(w, h)
            .into_iter()
            .map(|(id, label, on, tip)| Row {
                icon: row_icon(id),
                kind: match id {
                    0 => Kind::Resume,
                    2 => Kind::Quit,
                    12 | 13 | 15 => Kind::More,
                    _ => Kind::Plain,
                },
                id,
                label,
                on,
                tip,
                at: places.iter().find(|(of, _)| *of == id).map(|(_, at)| *at),
            })
            .collect();
        rows.extend(self.vision_recording_rows());
        rows.extend(super::vision_added::voice_row());
        let order = |row: &Row| match row.id {
            0 => 0,
            1 => 1,
            4 => 2,
            3 => 3,
            9 => 4,
            10 => 6,
            12 | 13 | 15 => 7,
            2 => 8,
            _ => 5,
        };
        rows.sort_by_key(order);
        rows
    }

    pub(super) fn vision_place(&self) -> Where {
        let own = self
            .integrated
            .as_ref()
            .map(|server| server.world_name.clone());
        let single = own.is_some();
        let name = own.unwrap_or_else(|| {
            let address = self.last_server.address().unwrap_or_default();
            let saved = front(|f| {
                f.servers
                    .iter()
                    .find(|s| s.id == address)
                    .map(|s| s.name.clone())
            });
            saved.unwrap_or_else(|| horizon_client::net::shown_address(address))
        });
        let mut detail = dimension_name(self.dim.id());
        if let Some(eye) = self.eye_position() {
            let biome = self.biome_at(eye).replace(':', ".");
            let key = format!("biome.{biome}");
            let named = lang::get(&key);
            if named != key {
                detail = format!("{detail}  ·  {named}");
            }
        }
        let since = front(|f| f.at(&name));
        Where {
            kind: if single {
                "Singleplayer"
            } else {
                "Multiplayer"
            }
            .into(),
            name,
            detail,
            since,
        }
    }

    /// The player as they look on the title, where there is no world for them to be in.
    fn vision_title_model(&mut self) {
        let (skin, slim, cape) = self.title_player_look();
        let shown = self.gui.atlas.sprites.contains_key(&skin);
        let Some(kind) = self.res.player_type().clone() else {
            return;
        };
        let (left, parts) = (
            self.settings.main_hand_left,
            !self.settings.file.model_customisation() & 0x7F,
        );
        let skin_3d = self.title_skin_layers(&kind, &skin, slim);
        front(|f| {
            let model = f
                .model
                .get_or_insert_with(|| Mob::new(0, kind, Default::default(), 0.0));
            (model.skin, model.slim, model.cape) = (Some(skin), slim, cape);
            model.skin_3d = skin_3d;
            model.extra.main_hand_left = left;
            model.extra.hidden_model_parts = parts;
            if shown {
                f.model_since.get_or_insert_with(Instant::now);
            }
        });
    }

    /// The player as the lobby shows them.
    pub(super) fn vision_stand_in(&mut self) -> Option<Mob> {
        self.vision_title_model();
        front(|f| f.model.clone())
    }

    /// Draws the menu that shows, all but what the mod menu has over it.
    pub(super) fn draw_vision_menus(&mut self, batch: &mut HudBatch) {
        let Some(which) = with(|v| v.shows()) else {
            return;
        };
        let on_title = self.title.is_some();
        let mut title_model = None;
        if which == Which::Lobby {
            self.vision_title_model();
            title_model = front(|f| f.model.clone());
        }
        let (w, h) = (batch.width, batch.height);
        let (rows, place) = if which == Which::Pause {
            (self.vision_rows(w, h), self.vision_place())
        } else {
            (Vec::new(), Where::default())
        };
        let (accounts, switching) = super::vision_accounts::shown();
        let opened = self.title.as_ref().map_or(1.0, |t| t.lobby_opens().0);
        let online = self.title.as_ref().is_none_or(|t| t.allows_multiplayer);
        let friends = !on_title || multiplayer::has_title_entry();
        let marks = marks(which, (w, h));
        let (worlds, servers, making) =
            front(|f| (f.worlds.clone(), f.servers.clone(), f.making.clone()));
        let scene = front(|f| f.shown_scene());
        let shown = front(|f| {
            let since = f.model_since.map_or(0.0, |at| at.elapsed().as_secs_f32());
            (since / 0.35).min(1.0)
        });
        let making = if on_title {
            Making::default()
        } else {
            self.vision_making(making)
        };
        let skin = title_model
            .as_ref()
            .and_then(|model| model.skin.clone())
            .unwrap_or_else(|| self.player_face_skin(self.own_uuid()));
        let (player, version) = (self.options.player_name(), super::vision_hub::version());
        let mouse = self.cursor.pixel();
        // Drawing the player reads the settings the menu may change.
        let mut settings = self.settings.clone();
        let own_model = title_model.map(|model| self.player_model.replace(model));
        let game = &*self;
        let mut figure = |batch: &mut HudBatch, figure: Figure| {
            game.draw_vision_figure(batch, figure, if on_title { shown } else { 1.0 })
        };
        let around = Around {
            batch,
            atlas: &game.gui.atlas,
            mouse,
            settings: &mut settings,
            player: &player,
            version: &version,
            skin: Some(&skin),
            world: None,
            scene: None,
            figure: Some(&mut figure),
        };
        let show = Show {
            worlds: &worlds,
            servers: &servers,
            rows: &rows,
            place: &place,
            song: vision_client::song(),
            scene: scene.as_deref(),
            making,
            opened,
            online,
            friends,
            replays: REPLAY.get().on,
            accounts: &accounts,
            switching: &switching,
            marks: &marks,
        };
        let Asked {
            requests,
            settings: changed,
        } = with(|v| {
            v.is_code = is_code;
            v.draw_menus(around, show)
        });
        if let Some(own) = own_model {
            self.player_model = own;
        }
        if changed {
            self.settings = settings;
            self.settings.save(&Self::options_path());
            self.apply_ui_settings();
        }
        if with(|v| v.takes_all()) && !super::vision_hub::is_open() {
            target_stops(batch);
        }
        for request in requests {
            match request {
                Request::Sound(sound) => {
                    if let Some((event, pitch, volume)) = Vision::sound(sound) {
                        self.audio.play_ui(event, pitch, volume);
                    }
                }
                request => front(|f| f.todo.push(request)),
            }
        }
    }

    pub(super) fn draw_vision_figure(&self, batch: &mut HudBatch, figure: Figure, shown: f32) -> bool {
        if self.player_model.is_none() {
            return false;
        }
        let Figure {
            feet,
            block,
            turn,
            look,
            tilt,
            alpha,
        } = figure;
        let rect = [
            feet.0 - 2.0 * block,
            feet.1 - 2.8 * block,
            feet.0 + 2.0 * block,
            feet.1 + 0.6 * block,
        ];
        let body = 180.0 + turn;
        let pose = PreviewPose {
            body,
            head: body + look.0,
            pitch: look.1,
            tilt,
        };
        // Their feet are 0.9 blocks under the middle of the box, moved down by this.
        let down = (feet.1 - (rect[1] + rect[3]) / 2.0) / block - 0.9;
        let from = batch.vertices.len();
        self.draw_posed_player(batch, rect, pose, block, down);
        let alpha = alpha * shown;
        if alpha < 1.0 {
            title::fade_vertices_since(batch, from, alpha);
        }
        true
    }

    /// Does what the player asked for in these menus, between two frames.
    pub(super) fn vision_todo(
        &mut self,
        event_loop: &dyn super::EventLoopCtl,
    ) -> horizon_client::Result<()> {
        self.vision_accounts_frame()?;
        for request in front(|f| std::mem::take(&mut f.todo)) {
            match request {
                Request::Menu(ask) if super::vision_accounts::asked(&ask) => {}
                Request::OpenMenu => self.open_vision(Vision::open),
                Request::EditHud => self.open_vision(Vision::edit),
                Request::OpenFolder(path) => super::vision_hub::show_folder(&path),
                Request::OpenFile(_) | Request::OpenLink(_) => super::vision_hub::show(&request),
                Request::Menu(Ask::Row(id)) => {
                    if id == super::vision_added::VOICE_ROW {
                        self.vision_open_voice(false);
                    } else if self.screen == Screen::Paused && !self.vision_recording_row(id) {
                        self.execute_pause_action(id)?;
                    }
                }
                Request::Menu(Ask::SaveScene) => self.vision_scene_by_hand(),
                Request::Menu(Ask::Open(Open::Replays)) => self.vision_open_editor(),
                Request::Menu(ask) => {
                    if let Some(title) = &mut self.title {
                        let action = ask_title(title, &ask);
                        self.title_action(event_loop, action)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The same on the start screen, while the game itself still loads.
impl Front {
    /// Someone else plays: how they look is found out again.
    pub(super) fn forget_player(&mut self) {
        (self.model, self.model_since) = (None, None);
    }
}

impl Loading {
    pub(super) fn vision_front(&mut self, batch: &HudBatch) {
        let Some(gui) = self.gui.as_ref() else {
            return;
        };
        let prefs = PREFERENCES.get();
        let menu = &mut self.menu;
        let mut which = None;
        if let Some(title) = &mut menu.title {
            which = title_shows(title, &prefs, (batch.width, batch.height), batch.scale);
            if menu.pending.is_some() || menu.win.is_some() {
                which = None;
            } else if menu.options_open {
                let first = menu.options.page() == Page::Main;
                which = first.then_some(Which::Game("settings"));
            }
            let saves = title.saves.clone();
            front(|f| {
                if prefs.main == Main::Lobby {
                    f.list(&saves, &prefs);
                }
                f.scene(self.renderer.as_mut(), &gui.panorama, &prefs);
            });
        }
        with(|v| v.show(which, which.map_or(&[], tour)));
    }

    pub(super) fn draw_vision_menus(&mut self, batch: &mut HudBatch) {
        let (Some(gui), Some(which)) = (self.gui.as_ref(), with(|v| v.shows())) else {
            return;
        };
        let Some(title) = &self.menu.title else {
            return;
        };
        let marks = marks(which, (batch.width, batch.height));
        let (worlds, servers) = front(|f| (f.worlds.clone(), f.servers.clone()));
        let scene = front(|f| f.shown_scene());
        let player = self.options.as_ref().map(|o| o.player_name());
        let place = Where::default();
        let around = Around {
            batch,
            atlas: &gui.atlas,
            mouse: self.menu.cursor.pixel(),
            settings: &mut self.settings,
            player: player.as_deref().unwrap_or("Player"),
            version: &super::vision_hub::version(),
            skin: None,
            world: None,
            scene: None,
            figure: None,
        };
        let show = Show {
            worlds: &worlds,
            servers: &servers,
            rows: &[],
            place: &place,
            song: vision_client::song(),
            scene: scene.as_deref(),
            making: Making::default(),
            opened: title.lobby_opens().0,
            online: title.allows_multiplayer,
            friends: multiplayer::has_title_entry(),
            replays: false,
            accounts: &[],
            switching: &Default::default(),
            marks: &marks,
        };
        let Asked { requests, settings } = with(|v| {
            v.is_code = is_code;
            v.draw_menus(around, show)
        });
        if settings {
            self.settings.save(&Game::options_path());
            self.apply_menu_settings();
        }
        // No sound engine here yet.
        let asked = requests
            .into_iter()
            .filter(|r| !matches!(r, Request::Sound(_)));
        front(|f| f.todo.extend(asked));
    }

    pub(super) fn vision_todo(&mut self, event_loop: &dyn super::EventLoopCtl) {
        for request in front(|f| std::mem::take(&mut f.todo)) {
            match request {
                Request::OpenMenu => with(Vision::open),
                Request::EditHud => with(Vision::edit),
                Request::OpenFolder(path) => super::vision_hub::show_folder(&path),
                Request::OpenFile(_) | Request::OpenLink(_) => super::vision_hub::show(&request),
                Request::Menu(ask) => {
                    if let Some(title) = &mut self.menu.title {
                        let action = ask_title(title, &ask);
                        self.menu_action(event_loop, action);
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_since_reads_as_people_say_it() {
        let before = |secs| SystemTime::now() - Duration::from_secs(secs);
        assert_eq!(ago(before(5)), "Just now");
        assert_eq!(ago(before(60 * 5)), "5 minutes ago");
        assert_eq!(ago(before(3600)), "1 hour ago");
        assert_eq!(ago(before(86_400 * 3)), "3 days ago");
        assert_eq!(ago(before(86_400 * 800)), "2 years ago");
        // A clock that was set back.
        assert_eq!(ago(SystemTime::now() + Duration::from_secs(99)), "Just now");
    }

    #[test]
    fn dimensions_have_names() {
        assert_eq!(dimension_name("minecraft:the_nether"), "The Nether");
        assert_eq!(dimension_name("some_mod:deep_dark"), "Deep dark");
    }

    #[test]
    fn a_server_says_how_it_is() {
        assert_eq!(server_state(Ping::Pinging).0, State::Asking);
        assert_eq!(server_state(Ping::Failed("no".into())).0, State::Offline);
        let up = Ping::Ok {
            motd: Text::literal("  A\n   server "),
            players: Some((12, 100)),
            player_list: Vec::new(),
            ms: 31,
            version: "x".into(),
        };
        let state = State::Online {
            players: Some(12),
            ms: 31,
        };
        assert_eq!(server_state(up), (state, "A server".to_owned()));
    }
}
