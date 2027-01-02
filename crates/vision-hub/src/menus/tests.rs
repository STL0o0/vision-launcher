//! The lobby and the pause screen used as a player uses them.
use super::*;
use crate::{prefs::Source, tests::Desk};

fn spot(id: &str, state: State) -> Spot {
    Spot {
        id: id.into(),
        name: id.to_uppercase(),
        detail: String::new(),
        picture: None,
        state,
    }
}

struct Room {
    desk: Desk,
    menus: Menus,
    worlds: Vec<Spot>,
    servers: Vec<Spot>,
    rows: Vec<Row>,
    /// What the player is in, as in `Where::kind`.
    kind: &'static str,
    switching: Switching,
}

impl Room {
    fn new(which: Which) -> Self {
        let desk = Desk::new();
        let mut menus = Menus::default();
        menus.show(Some(which));
        let row = |id, kind| Row {
            id,
            label: format!("Row {id}"),
            icon: "cog",
            on: id != 9,
            tip: String::new(),
            kind,
            at: None,
        };
        let mut room = Self {
            kind: if which == Which::Lobby { "" } else { "Singleplayer" },
            switching: Switching::No,
            desk,
            menus,
            worlds: vec![spot("one", State::Ready), spot("two", State::Ready)],
            servers: vec![spot("a.example", State::Asking)],
            rows: vec![
                row(0, Kind::Resume),
                row(1, Kind::Plain),
                row(9, Kind::Plain),
                row(2, Kind::Quit),
            ],
        };
        room.frame(Vec::new());
        room
    }

    fn frame(&mut self, events: Vec<Event>) -> Vec<Request> {
        // On a server, leaving would ask first.
        let place = Where { kind: self.kind.into(), ..Where::default() };
        let account = |name: &str, here| Account { id: name.to_lowercase(), name: name.into(), here, signed_out: false };
        let accounts = [account("Ann", true), account("Bea", false)];
        let facts = Facts {
            worlds: &self.worlds,
            servers: &self.servers,
            rows: &self.rows,
            place: &place,
            song: None,
            scenes: &[],
            scene: None,
            scene_state: scenes::Making::Ready,
            stand: Stand::default(),
            opened: 1.0,
            online: true,
            friends: true,
            replays: true,
            invite: Some("brave-fox.e4mc.link"),
            accounts: &accounts,
            switching: &self.switching,
        };
        let menus = &mut self.menus;
        self.desk
            .with_frame(events, |frame| menus.draw(frame, &facts, &[]));
        self.menus.take_requests()
    }

    /// Clicks the middle of what a tour calls `mark`.
    fn click(&mut self, mark: &str) -> Vec<Request> {
        let [x, y, w, h] = self.menus.mem.marks[mark];
        self.click_at((x + w / 2.0, y + h / 2.0))
    }

    fn click_at(&mut self, at: (f32, f32)) -> Vec<Request> {
        let (place, _) = whole(self.desk.screen(), self.desk.gui(), 1.0);
        self.desk.pointer = place.to_gui(at);
        let mut out = self.frame(vec![Event::Press(Mouse::Left)]);
        out.extend(self.frame(vec![Event::Release(Mouse::Left)]));
        out.retain(|r| !matches!(r, Request::Sound(_)));
        out
    }

    fn key(&mut self, name: &str) -> Vec<Request> {
        let mut out = self.frame(vec![Event::Key {
            name: format!("key.keyboard.{name}"),
            modifiers: 0,
        }]);
        out.retain(|r| !matches!(r, Request::Sound(_)));
        out
    }
}

#[test]
fn the_crash_screen_brings_the_player_back() {
    use vision_mods::crash::{self, Kind, Place, Tab, Trouble};
    let trouble = || {
        crash::show(Trouble {
            kind: Kind::Crash,
            cause: "Something".into(),
            tabs: vec![Tab {
                name: "Crash report",
                text: "boom\n".repeat(500),
            }],
            file: None,
            place: Some(Place::World("two".into())),
        });
    };
    trouble();
    let mut room = Room::new(Which::Crash);
    assert!(room.menus.takes_all());
    let two = Request::Menu(Ask::World("two".into()));
    assert_eq!(room.click("back"), [two]);
    assert_eq!(crash::trouble(), None);
    trouble();
    assert_eq!(room.click("close"), []);
    assert_eq!(crash::trouble(), None);
    trouble();
    room.key("escape");
    assert_eq!(crash::trouble(), None);
    // Nothing to show is nothing to press.
    assert_eq!(room.frame(Vec::new()), []);
}

#[test]
fn play_starts_the_last_world() {
    let mut room = Room::new(Which::Lobby);
    let one = Request::Menu(Ask::World("one".into()));
    assert_eq!(room.click("play button"), [one]);
    PREFS.change(|p| p.last_world = "two".into());
    let two = Request::Menu(Ask::World("two".into()));
    assert_eq!(room.click("play button"), [two]);
}

#[test]
fn a_world_that_can_not_be_played_is_not() {
    let mut room = Room::new(Which::Lobby);
    room.worlds = vec![spot("old", State::Blocked("Too new".into()))];
    PREFS.change(|p| p.planets = false);
    let list = Request::Menu(Ask::Open(Open::Worlds));
    assert_eq!(room.click("play button"), [list]);
}

#[test]
fn the_planets_play_and_lead_back() {
    let mut room = Room::new(Which::Lobby);
    room.worlds = vec![spot("old", State::Blocked("Too new".into()))];
    assert_eq!(room.click("play button"), []);
    assert!(room.menus.wants_all());
    room.frame(Vec::new());
    // One that can't be played stays where it is.
    assert_eq!(room.click("planet"), []);
    room.worlds = vec![spot("one", State::Ready)];
    room.frame(Vec::new());
    let list = Request::Menu(Ask::Open(Open::Worlds));
    assert_eq!(room.click("space list"), [list]);
    room.key("escape");
    assert!(!room.menus.wants_all());

    room.menus.show_planets(0.0);
    room.frame(Vec::new());
    let mut asked = room.click("planet");
    asked.extend(room.frame(Vec::new()));
    asked.retain(|r| !matches!(r, Request::Sound(_)));
    assert_eq!(asked, [Request::Menu(Ask::World("one".into()))]);
    // Back from the world it is the lobby again.
    room.menus.show(None);
    room.menus.show(Some(Which::Lobby));
    assert!(!room.menus.wants_all());
    room.menus.show_planets(0.0);
    room.frame(Vec::new());
    room.click("space back");
    assert!(!room.menus.wants_all());
}

#[test]
fn another_account_is_a_press_away_and_a_world_is_not_left_unasked() {
    let bea = Request::Menu(Ask::Account("bea".into()));
    let mut room = Room::new(Which::Lobby);
    assert_eq!(room.click("account"), [Request::Menu(Ask::Accounts)]);
    // The one who plays is no choice.
    assert_eq!(room.click("this account"), []);
    assert_eq!(room.click("other account"), [bea.clone()]);
    room.switching = Switching::Failed("No answer.".into());
    room.frame(Vec::new());
    assert_eq!(room.key("escape"), [Request::Menu(Ask::NoAccount)]);
    // One at a time: a room keeps the settings to itself.
    drop(room);

    let mut room = Room::new(Which::Pause);
    room.click("account");
    assert_eq!(room.click("other account"), [], "it asks first");
    room.frame(Vec::new());
    // Escape closes the question, not the menu.
    assert_eq!(room.key("escape"), []);
    assert_eq!(room.key("escape"), [Request::Menu(Ask::Row(0))]);
    room.click("account");
    room.click("other account");
    room.frame(Vec::new());
    assert_eq!(room.click("stay as"), []);
    room.frame(Vec::new());
    room.click("other account");
    room.frame(Vec::new());
    assert_eq!(room.click("play as"), [bea]);
    // While it is signed in there is only the way back.
    room.switching = Switching::Busy("Bea".into());
    room.frame(Vec::new());
    assert_eq!(room.key("escape"), [Request::Menu(Ask::NoAccount)]);
    // What went wrong is said until it was seen.
    room.switching = Switching::Failed("No answer.".into());
    room.frame(Vec::new());
    assert!(room.menus.accounts.is_open());
    assert_eq!(room.key("escape"), [Request::Menu(Ask::NoAccount)]);
}

#[test]
fn play_joins_a_server() {
    let mut room = Room::new(Which::Lobby);
    PREFS.change(|p| p.play_from = Source::Servers);
    let join = Request::Menu(Ask::Server("a.example".into()));
    assert_eq!(room.click("play button"), [join]);
}

#[test]
fn escape_goes_back_to_the_game() {
    use PauseStyle::{Classic, Compact, Full, Spotlight};
    for style in [Full, Spotlight, Compact, Classic] {
        let mut room = Room::new(Which::Pause);
        PREFS.change(|p| p.pause_style = style);
        assert_eq!(
            room.key("escape"),
            [Request::Menu(Ask::Row(0))],
            "{style:?}"
        );
    }
}

#[test]
fn the_pause_menu_works_with_the_keys_alone() {
    let mut room = Room::new(Which::Pause);
    let mut found = Vec::new();
    for i in 0..8 {
        room.key("tab");
        // Past the top bar, whose buttons lead elsewhere.
        if i < 5 {
            continue;
        }
        for request in room.key("enter") {
            if let Request::Menu(Ask::Row(id)) = request {
                found.push(id);
            }
        }
    }
    // Every button that is on can be got to, and the one that is off can't.
    for id in [0, 1, 2] {
        assert!(found.contains(&id), "{id} in {found:?}");
    }
    assert!(!found.contains(&9));
}

#[test]
fn the_first_time_has_a_tour_and_the_second_has_none() {
    let mut room = Room::new(Which::Lobby);
    PREFS.change(|p| p.first_tours = true);
    room.menus.show(None);
    room.menus.show(Some(Which::Lobby));
    room.frame(Vec::new());
    assert!(room.menus.is_touring());
    // What the tour covers can't be pressed.
    assert_eq!(room.click("play button"), []);
    for _ in 0..8 {
        room.key("enter");
    }
    assert!(!room.menus.is_touring());
    room.menus.show(None);
    room.menus.show(Some(Which::Lobby));
    assert!(!room.menus.is_touring());
}

#[test]
fn the_arrows_go_to_the_nearest() {
    let stops = [
        [0.0, 0.0, 10.0, 10.0],
        [100.0, 0.0, 10.0, 10.0],
        [0.0, 50.0, 10.0, 10.0],
    ];
    let from = Some(stops[0]);
    assert_eq!(next(&stops, from, Way::Towards(1.0, 0.0)), Some(stops[1]));
    assert_eq!(next(&stops, from, Way::Towards(0.0, 1.0)), Some(stops[2]));
    assert_eq!(next(&stops, from, Way::Towards(0.0, -1.0)), from);
    assert_eq!(next(&stops, from, Way::Back), Some(stops[2]));
    assert_eq!(next(&stops, None, Way::On), Some(stops[0]));
}

#[test]
fn scenes_are_kept_renamed_and_cleared_out() {
    let folder = tempfile::tempdir().expect("a folder");
    let root = folder.path().join("scenes");
    let scene = |i: u64, by_hand| Scene {
        id: format!("s{i}"),
        name: format!("Scene {i}"),
        world: "World".into(),
        detail: "Overworld".into(),
        made: i,
        favourite: false,
        by_hand,
        yaw: 45.0,
        away: 3.4,
        height: 1.62,
        bytes: 0,
        small: None,
        view: scenes::View::default(),
    };
    let sides = vec![vec![1u8, 2, 3]; 6];
    for i in 0..6 {
        scenes::Scenes::write(&root, &scene(i, i == 0), &sides, &[1]).expect("written");
    }
    let mut all = scenes::Scenes::open(root.clone(), 0);
    assert_eq!(all.list.len(), 6);
    assert_eq!(all.chosen("newest").map(|s| s.id.as_str()), Some("s5"));
    assert_eq!(all.chosen("s2").map(|s| s.id.as_str()), Some("s2"));
    assert!(all.chosen("game").is_none());
    // The camp is the one there always is.
    for camp in ["", "gone"] {
        assert_eq!(all.chosen(camp).map(|s| s.id.as_str()), Some(scenes::CAMP));
    }
    all.rename("s2", "  Home  ");
    all.like("s1");
    all.prune(2, "s2");
    let mut left: Vec<&str> = all.list.iter().map(|s| s.id.as_str()).collect();
    left.sort_unstable();
    // Asked for, a favourite, in use, and the two newest.
    assert_eq!(left, ["s0", "s1", "s2", "s4", "s5"]);
    all.reload();
    let home = all.list.iter().find(|s| s.id == "s2").expect("kept");
    assert_eq!((home.name.as_str(), home.yaw), ("Home", 45.0));
    // Nothing but a scene is ever deleted.
    all.delete("..");
    assert!(root.exists());
}

#[test]
fn the_feet_are_on_the_ground_of_the_scene() {
    let scene = Scene {
        id: String::new(),
        name: String::new(),
        world: String::new(),
        detail: String::new(),
        made: 0,
        favourite: false,
        by_hand: true,
        yaw: 0.0,
        away: 3.4,
        height: 1.62,
        bytes: 0,
        small: None,
        view: scenes::View::default(),
    };
    let stand = scene.stand();
    // All of a player of 1.8 blocks is on the screen, and in its lower part.
    assert!((0.7..1.0).contains(&stand.down), "{stand:?}");
    assert!(stand.down - 1.8 * stand.block > 0.05, "{stand:?}");
}

#[test]
fn a_copied_invite_is_joined_or_turned_down() {
    let mut room = Room::new(Which::Lobby);
    for _ in 0..40 {
        room.frame(Vec::new());
    }
    assert_eq!(room.click("invite join"), [Request::Menu(Ask::Invite(true))]);
}

#[test]
fn the_menu_lists_worlds_and_servers() {
    let mut room = Room::new(Which::Lobby);
    PREFS.change(|p| p.planets = false);
    let settle = |room: &mut Room| (0..40).for_each(|_| drop(room.frame(Vec::new())));
    assert_eq!(room.click("Singleplayer"), []);
    settle(&mut room);
    assert_eq!(room.click("New world"), [Request::Menu(Ask::Open(Open::NewWorld))]);
    room.click("Singleplayer");
    settle(&mut room);
    assert_eq!(room.click("All worlds"), [Request::Menu(Ask::Open(Open::Worlds))]);
    // The first of the list plays.
    room.click("Multiplayer");
    settle(&mut room);
    let [x, y, ..] = room.menus.mem.marks["list"];
    let join = Request::Menu(Ask::Server("a.example".into()));
    assert_eq!(room.click_at((x + 60.0, y + 40.0)), [join]);
    assert_eq!(room.click("Mods"), [Request::OpenMenu]);
}
