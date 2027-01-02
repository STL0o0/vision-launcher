//! Live POV: a player asks another for their picture, and sees it in a corner once they said yes.
//! Nothing is asked of Vision's server before the mod is on, and nothing of the game is copied
//! before the player accepts.
#![forbid(unsafe_code)]

pub mod draw;
pub mod link;
pub mod post;
pub mod stream;
pub mod video;

pub use post::Badge;

use horizon_client_render::gfx::{ShareOptions, SharedFrame};
use horizon_friends::crypto::Role;
use link::Plan;
use post::{Came, Post};
use serde_json::{Value as Json, json};
use std::{
    collections::HashMap,
    io,
    net::SocketAddr,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
        mpsc::{Receiver, Sender, SyncSender, channel, sync_channel},
    },
    time::{Duration, Instant},
};
use stream::{Live, Sending};
use vision_config::{Category, Opt, choice, keybind::Keybind, settings};
use vision_hud::photo::{Photo, Ready};

choice! {
    pub enum Lines { Small "480" "480p", Middle "720" "720p", Large "1080" "1080p" }
}
choice! {
    pub enum Speed { Slow "15" "15", Plain "30" "30", Quick "60" "60" }
}
choice! {
    pub enum Quality { Low "low" "Low", Medium "medium" "Medium", High "high" "High" }
}

settings! {
    pub struct LivePov in LIVE_POV = ("live_pov", "Live POV",
        "Watch a friend play in a small picture, once they said yes.",
        Category::Utility, "enabled", icon = "eye") {
        enabled: bool = false => Opt::switch("Enabled").about("While this is on, Vision's server knows your account is online, so that requests reach you. The first picture also gets ffmpeg, a video tool, if Replay didn't already."),
        incoming: bool = true => Opt::switch("Let players ask to watch me").about("Off: nobody's request reaches you.").needs("enabled"),
        hide: bool = false => Opt::switch("Hide my IP address").about("The picture then goes through Vision's server instead of straight to the other player. It is smaller, and ends after 10 minutes.").needs("enabled"),
        hud: bool = false => Opt::switch("Show my HUD and menus").about("Off: they only see the world, not your chat or your menus.").at("General", "My picture").needs("enabled"),
        lines: Lines = Lines::Middle => Opt::radio("Size", Lines::CHOICES).at("General", "My picture").needs("enabled"),
        speed: Speed = Speed::Plain => Opt::radio("Pictures a second", Speed::CHOICES).at("General", "My picture").needs("enabled"),
        quality: Quality = Quality::Medium => Opt::radio("Quality", Quality::CHOICES).about("Higher needs more upload speed: 720p at 30 takes about 2, 4 or 7 Mbit/s.").at("General", "My picture").needs("enabled"),
        yes: Keybind = Keybind::key("key.keyboard.y") => Opt::keys("Accept a request").at("General", "Keys").needs("enabled"),
        no: Keybind = Keybind::key("key.keyboard.n") => Opt::keys("Decline a request").about("Both only work while a request is on the screen.").at("General", "Keys").needs("enabled"),
        stop: Keybind = Keybind::key("key.keyboard.end") => Opt::keys("Stop Live POV").at("General", "Keys").needs("enabled"),
        x: f32 = 0.985 => Opt::slider("Across", 0.0, 1.0).internal(),
        y: f32 = 0.4 => Opt::slider("Down", 0.0, 1.0).internal(),
        wide: f32 = 0.27 => Opt::slider("Width", 0.1, 0.8).internal(),
    }
}

/// How long a question waits for its answer.
const PATIENCE: Duration = Duration::from_secs(40);
/// The same while the other side still gets its video tool.
const LONG: Duration = Duration::from_secs(600);
/// Who was declined can't ask again for this long.
const REST: Duration = Duration::from_secs(60);
/// What goes through Vision's server is at most this.
const SERVER: (u32, u32, u32) = (480, 24, 1_200_000);

/// Finds ffmpeg, or gets it. Told how much is here, from 0 to 1.
pub type Tool = Arc<dyn Fn(&mut dyn FnMut(f32)) -> io::Result<PathBuf> + Send + Sync>;

static TOOL: Mutex<Option<Tool>> = Mutex::new(None);

pub fn set_tool(tool: Tool) {
    *TOOL.lock().unwrap_or_else(|e| e.into_inner()) = Some(tool);
}

/// What the game knows each frame.
pub struct Now<'a> {
    /// The signed-in account, and what proves it.
    pub me: Option<(u128, Badge)>,
    pub window: [u32; 2],
    /// The player is in a world.
    pub playing: bool,
    /// Who else is on this server.
    pub players: &'a dyn Fn() -> Vec<(u128, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    /// Until the video tool is here.
    Tool,
    /// The question is on its way, or the answer, since and for so long.
    Waits(Instant, Duration),
    Connects,
    Live(bool),
}

/// The player watches somebody, or wants to.
struct Watch {
    id: String,
    who: u128,
    name: String,
    stage: Stage,
    got: Arc<AtomicU32>,
    path: Option<PathBuf>,
    live: Arc<Live>,
    theirs: Option<Sender<Vec<SocketAddr>>>,
    photo: Option<Photo>,
}

/// Somebody watches the player.
struct Share {
    id: String,
    who: u128,
    name: String,
    stage: Stage,
    got: Arc<AtomicU32>,
    live: Arc<Live>,
    direct: bool,
    theirs: Option<Sender<Vec<SocketAddr>>>,
    shots: SyncSender<SharedFrame>,
    from: Option<Receiver<SharedFrame>>,
}

struct Asking {
    id: String,
    who: u128,
    name: Option<String>,
    direct: bool,
    since: Instant,
}

/// What the threads tell.
enum Event {
    Tool(String, Result<PathBuf, String>),
    Linked(String, bool),
    Ended(String, Result<(), String>),
    Name(u128, Option<String>),
}

struct State {
    me: u128,
    post: Option<Post>,
    /// For the server, once it knows the player.
    token: Option<String>,
    down: Option<&'static str>,
    watch: Option<Watch>,
    share: Option<Share>,
    asking: Option<Asking>,
    names: HashMap<u128, String>,
    rest: Vec<(u128, Instant)>,
    tell: Sender<Event>,
    told: Receiver<Event>,
    /// For the player to read.
    says: Vec<String>,
    window: [u32; 2],
    players: Vec<(u128, String)>,
    looked: Option<Instant>,
    pub(crate) hand: draw::Hand,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

pub(crate) fn state<T>(what: impl FnOnce(&mut State) -> T) -> T {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    what(state.get_or_insert_with(|| {
        let (tell, told) = channel();
        State {
            me: 0,
            post: None,
            token: None,
            down: None,
            watch: None,
            share: None,
            asking: None,
            names: HashMap::new(),
            rest: Vec::new(),
            tell,
            told,
            says: Vec::new(),
            window: [1280, 720],
            players: Vec::new(),
            looked: None,
            hand: draw::Hand::default(),
        }
    }))
}

fn random(bytes: usize) -> Option<String> {
    let mut all = vec![0; bytes];
    getrandom::fill(&mut all).ok()?;
    Some(all.iter().map(|b| format!("{b:02x}")).collect())
}

/// The ids in messages are ours: short, and nothing but hex.
fn id(json: &Json) -> Option<String> {
    let id = json["id"].as_str()?;
    (id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_owned())
}

fn thread(name: &str, run: impl FnOnce() + Send + 'static) {
    if let Err(error) = std::thread::Builder::new().name(name.into()).spawn(run) {
        log::warn!("Live POV: no thread: {error}");
    }
}

/// The name Mojang knows a player by, for one who is not on this server.
fn named(who: u128) -> Option<String> {
    let json = vision_net::json(&format!("https://sessionserver.mojang.com/session/minecraft/profile/{who:032x}"))?;
    json["name"].as_str().map(str::to_owned)
}

/// Who `name` is.
fn known(name: &str) -> Option<(u128, String)> {
    let json = vision_net::json(&format!("https://api.mojang.com/users/profiles/minecraft/{name}"))?;
    let who = u128::from_str_radix(json["id"].as_str()?, 16).ok()?;
    Some((who, json["name"].as_str()?.to_owned()))
}

/// The size a picture of `window` is sent at: `lines` high at most, and even.
fn size([w, h]: [u32; 2], lines: u32) -> [u32; 2] {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let high = (lines as f32).min(h);
    let wide = (high * w / h).min(video::MOST[0] as f32);
    let even = |v: f32| ((v / 2.0).round() as u32 * 2).max(64);
    [even(wide), even(wide * h / w)]
}

impl State {
    fn say(&self, to: u128, say: Json) {
        if let Some(post) = &self.post {
            post.say(to, say);
        }
    }

    fn fetch(&self, id: &str, got: &Arc<AtomicU32>) {
        let Some(tool) = TOOL.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return };
        let (tell, id, got) = (self.tell.clone(), id.to_owned(), got.clone());
        thread("vision-pov-tool", move || {
            let found = tool(&mut |part| got.store((part * 100.0) as u32, Relaxed)).map_err(|e| e.to_string());
            let _ = tell.send(Event::Tool(id, found));
        });
    }

    fn ask(&mut self, who: u128, name: &str) {
        self.unwatch();
        if who == self.me {
            return self.says.push("That's you.".into());
        }
        if self.token.is_none() {
            return self.says.push(self.down.unwrap_or("Still connecting. Try again in a moment.").into());
        }
        let Some(id) = random(8) else { return };
        let got = Arc::default();
        self.fetch(&id, &got);
        self.watch = Some(Watch {
            id,
            who,
            name: name.into(),
            stage: Stage::Tool,
            got,
            path: None,
            live: Arc::default(),
            theirs: None,
            photo: None,
        });
    }

    fn unwatch(&mut self) {
        if let Some(watch) = self.watch.take() {
            watch.live.end();
            self.say(watch.who, json!({"t": "stop", "id": watch.id}));
        }
    }

    fn unshare(&mut self) {
        if let Some(share) = self.share.take() {
            share.live.end();
            self.say(share.who, json!({"t": "stop", "id": share.id}));
        }
    }

    fn answer(&mut self, yes: bool) {
        let Some(asking) = self.asking.take() else { return };
        if !yes {
            self.rest.push((asking.who, Instant::now()));
            return self.say(asking.who, json!({"t": "no", "id": asking.id}));
        }
        self.unshare();
        // So that they wait while the video tool is fetched.
        self.say(asking.who, json!({"t": "soon", "id": asking.id}));
        let got = Arc::default();
        self.fetch(&asking.id, &got);
        let (shots, from) = sync_channel(2);
        self.share = Some(Share {
            id: asking.id,
            who: asking.who,
            name: asking.name.unwrap_or_default(),
            stage: Stage::Tool,
            got,
            live: Arc::default(),
            direct: asking.direct && !LIVE_POV.get().hide,
            theirs: None,
            shots,
            from: Some(from),
        });
    }

    /// Both know what they need: looks for the way on a thread, and goes on with `then` there.
    fn connect(&self, plan: Plan, who: u128, live: Arc<Live>, then: impl FnOnce(link::Link) -> Result<(), String> + Send + 'static, id: String) -> Sender<Vec<SocketAddr>> {
        let (send, theirs) = channel();
        let (tell, out) = (self.tell.clone(), self.post.as_ref().map(Post::sender));
        thread("vision-pov-link", move || {
            let of = id.clone();
            let here = move |at: Vec<SocketAddr>| {
                let at: Vec<String> = at.iter().map(SocketAddr::to_string).collect();
                if let Some(out) = &out {
                    out(who, json!({"t": "at", "id": of, "at": at}));
                }
            };
            let ended = link::connect(&plan, &theirs, here, live.flag()).and_then(|link| {
                let _ = tell.send(Event::Linked(id.clone(), link.direct));
                then(link)
            });
            let _ = tell.send(Event::Ended(id, ended));
        });
        send
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Name(who, name) => {
                if let Some(asking) = self.asking.as_mut().filter(|a| a.who == who) {
                    match name {
                        Some(name) => {
                            self.names.insert(who, name.clone());
                            asking.name = Some(name);
                            asking.since = Instant::now();
                        }
                        // Nobody is asked about someone without a name.
                        None => self.asking = None,
                    }
                }
            }
            Event::Tool(id, found) => {
                if self.watch.as_ref().is_some_and(|w| w.id == id) {
                    self.watch_tool(found);
                } else if self.share.as_ref().is_some_and(|s| s.id == id) {
                    self.share_tool(found);
                }
            }
            Event::Linked(id, direct) => {
                if let Some(watch) = self.watch.as_mut().filter(|w| w.id == id) {
                    watch.stage = Stage::Live(direct);
                } else if let Some(share) = self.share.as_mut().filter(|s| s.id == id) {
                    share.stage = Stage::Live(direct);
                }
            }
            Event::Ended(id, why) => {
                if let Some(watch) = self.watch.take_if(|w| w.id == id) {
                    watch.live.end();
                    self.says.push(why.err().unwrap_or_else(|| format!("{}'s Live POV ended.", watch.name)));
                } else if let Some(share) = self.share.take_if(|s| s.id == id) {
                    share.live.end();
                    self.says.push(why.err().unwrap_or_else(|| format!("{} doesn't watch you any more.", share.name)));
                }
            }
        }
    }

    fn watch_tool(&mut self, found: Result<PathBuf, String>) {
        let Some(mut watch) = self.watch.take() else { return };
        match found {
            Ok(path) => {
                watch.path = Some(path);
                watch.stage = Stage::Waits(Instant::now(), PATIENCE);
                self.say(watch.who, json!({"t": "ask", "id": watch.id, "direct": !LIVE_POV.get().hide}));
                self.watch = Some(watch);
            }
            Err(error) => self.says.push(error),
        }
    }

    fn share_tool(&mut self, found: Result<PathBuf, String>) {
        let Some(mut share) = self.share.take() else { return };
        let (session, secret) = (random(16), random(16));
        let (path, session, secret, token) = match (found, session, secret, self.token.clone()) {
            (Ok(path), Some(session), Some(secret), Some(token)) => (path, session, secret, token),
            (found, ..) => {
                self.says.push(found.err().unwrap_or_else(|| "Vision's server can't be reached.".into()));
                return self.say(share.who, json!({"t": "no", "id": share.id}));
            }
        };
        self.say(share.who, json!({"t": "yes", "id": share.id, "session": session, "secret": secret, "direct": share.direct}));
        let set = LIVE_POV.get();
        let quality = match set.quality {
            Quality::Low => 0.5,
            Quality::Medium => 1.0,
            Quality::High => 1.75,
        };
        let fps = fps(set.speed);
        let (live, shots) = (share.live.clone(), share.from.take());
        let plan = Plan { role: Role::Host, session, secret, direct: share.direct, token };
        let then = move |link: link::Link| {
            let shots = shots.ok_or("no picture")?;
            let sending = if link.direct {
                Sending { fps, quality, most: 20_000_000 }
            } else {
                Sending { fps: fps.min(SERVER.1), quality: quality.min(1.0), most: SERVER.2 }
            };
            stream::send(link, &path, sending, &shots, &live)
        };
        share.theirs = Some(self.connect(plan, share.who, share.live.clone(), then, share.id.clone()));
        share.stage = Stage::Connects;
        self.share = Some(share);
    }

    /// What another player says. Nothing of it is believed but who they are, which the server knows.
    fn heard(&mut self, from: u128, say: &Json) {
        let Some(id) = id(say) else { return };
        let watched = self.watch.as_ref().is_some_and(|w| w.who == from && w.id == id);
        let shared = self.share.as_ref().is_some_and(|s| s.who == from && s.id == id);
        match say["t"].as_str().unwrap_or_default() {
            "ask" => {
                let set = LIVE_POV.get();
                self.rest.retain(|(_, since)| since.elapsed() < REST);
                let busy = self.asking.is_some() || self.share.is_some() || self.rest.iter().any(|(who, _)| *who == from);
                if !set.incoming || busy {
                    return;
                }
                let name = self.players.iter().find(|(who, _)| *who == from).map(|(_, name)| name.clone());
                let name = name.or_else(|| self.names.get(&from).cloned());
                if name.is_none() {
                    let tell = self.tell.clone();
                    thread("vision-pov-name", move || drop(tell.send(Event::Name(from, named(from)))));
                }
                self.asking = Some(Asking { id, who: from, name, direct: say["direct"] == true, since: Instant::now() });
            }
            "soon" if watched => {
                if let Some(Watch { stage: Stage::Waits(_, long), .. }) = &mut self.watch {
                    *long = LONG;
                }
            }
            "no" if watched => {
                let name = self.watch.take().map(|w| w.name).unwrap_or_default();
                self.says.push(format!("{name} said no."));
            }
            "yes" if watched => self.accepted(say),
            "at" if watched || shared => {
                let at = say["at"].as_array().into_iter().flatten().take(16);
                let at: Vec<SocketAddr> = at.filter_map(|a| a.as_str()?.parse().ok()).collect();
                let theirs = if watched { self.watch.as_ref().and_then(|w| w.theirs.as_ref()) } else { self.share.as_ref().and_then(|s| s.theirs.as_ref()) };
                if let Some(theirs) = theirs {
                    let _ = theirs.send(at);
                }
            }
            "stop" if watched => {
                if let Some(watch) = self.watch.take() {
                    watch.live.end();
                    self.says.push(format!("{} stopped showing you their game.", watch.name));
                }
            }
            "stop" if shared => {
                if let Some(share) = self.share.take() {
                    share.live.end();
                    self.says.push(format!("{} doesn't watch you any more.", share.name));
                }
            }
            "stop" => self.asking = self.asking.take().filter(|a| a.who != from || a.id != id),
            _ => {}
        }
    }

    fn accepted(&mut self, say: &Json) {
        let text = |key: &str| say[key].as_str().filter(|t| t.len() == 32 && t.bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_owned);
        let Some(mut watch) = self.watch.take() else { return };
        if let (Stage::Waits(..), Some(session), Some(secret), Some(token), Some(path)) = (watch.stage, text("session"), text("secret"), self.token.clone(), watch.path.clone()) {
            let direct = say["direct"] == true && !LIVE_POV.get().hide;
            let plan = Plan { role: Role::Guest, session, secret, direct, token };
            let live = watch.live.clone();
            let then = move |link| stream::watch(link, &path, &live);
            watch.theirs = Some(self.connect(plan, watch.who, watch.live.clone(), then, watch.id.clone()));
            watch.stage = Stage::Connects;
        }
        self.watch = Some(watch);
    }

    fn frame(&mut self, now: &Now) {
        let on = LIVE_POV.get().enabled;
        self.window = now.window;
        let me = post::stand_in().or(now.me.as_ref().map(|(me, _)| *me)).unwrap_or_default();
        if !on || me != self.me {
            self.unwatch();
            self.unshare();
            (self.asking, self.post, self.token, self.down) = (None, None, None, None);
            self.me = me;
        }
        if !on {
            return;
        }
        if self.post.is_none() && me != 0 {
            let badge = now.me.as_ref().map(|(_, badge)| badge.clone());
            self.post = Some(Post::start(badge.unwrap_or_else(|| Arc::new(|_| None))));
        }
        if self.looked.is_none_or(|at| at.elapsed() > Duration::from_secs(1)) {
            self.looked = Some(Instant::now());
            self.players = (now.players)();
            self.players.sort_by_cached_key(|(_, name)| name.to_lowercase());
        }
        let came: Vec<Came> = self.post.as_ref().map(|p| p.came.try_iter().collect()).unwrap_or_default();
        for came in came {
            match came {
                Came::Up(token) => (self.token, self.down) = (Some(token), None),
                Came::Down(why) => (self.token, self.down) = (None, Some(why)),
                Came::Say { from, say } => self.heard(from, &say),
            }
        }
        while let Ok(event) = self.told.try_recv() {
            self.event(event);
        }
        if let Some(Watch { stage: Stage::Waits(since, long), name, .. }) = &self.watch
            && since.elapsed() > *long
        {
            self.says.push(format!("{name} didn't answer. They need Vision with Live POV on."));
            self.unwatch();
        }
        self.asking.take_if(|a| a.since.elapsed() > PATIENCE);
        if !now.playing && self.share.is_some() {
            self.unshare();
            self.says.push("You left the world, so Live POV stopped.".into());
        }
        if let Some(watch) = &mut self.watch
            && let Some(([w, h], pixels)) = watch.live.take()
        {
            watch.photo = Photo::new(w, h, pixels, Ready { most: u32::MAX, ..Ready::default() });
        }
    }
}

fn fps(speed: Speed) -> u32 {
    match speed {
        Speed::Slow => 15,
        Speed::Plain => 30,
        Speed::Quick => 60,
    }
}

/// A frame begins. What the player is to read.
pub fn frame(now: &Now) -> Vec<String> {
    if !LIVE_POV.get().enabled && STATE.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        return Vec::new();
    }
    state(|s| {
        s.frame(now);
        std::mem::take(&mut s.says)
    })
}

/// What the renderer is to copy, and where to. Nothing while nobody watches.
pub fn wants() -> Option<(ShareOptions, SyncSender<SharedFrame>)> {
    if !LIVE_POV.get().enabled {
        return None;
    }
    state(|s| {
        let share = s.share.as_ref()?;
        let Stage::Live(direct) = share.stage else { return None };
        let set = LIVE_POV.get();
        let lines = match set.lines {
            Lines::Small => 480,
            Lines::Middle => 720,
            Lines::Large => 1080,
        };
        let (lines, fps) = if direct { (lines, fps(set.speed)) } else { (lines.min(SERVER.0), fps(set.speed).min(SERVER.1)) };
        Some((ShareOptions { size: size(s.window, lines), fps, hud: set.hud }, share.shots.clone()))
    })
}

pub fn ask(who: u128, name: &str) {
    state(|s| s.ask(who, name));
}

/// Asks somebody who is not on this server.
pub fn ask_name(name: &str) {
    let name = name.trim().to_owned();
    if name.is_empty() || name.len() > 16 || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return state(|s| s.says.push("That's no player's name.".into()));
    }
    thread("vision-pov-who", move || {
        let found = known(&name);
        state(|s| match found {
            Some((who, name)) => s.ask(who, &name),
            None => s.says.push(format!("There is no player called {name}.")),
        });
    });
}

pub fn answer(yes: bool) {
    state(|s| s.answer(yes));
}

/// Ends both, or what waits for an answer.
pub fn stop() {
    state(|s| {
        s.unwatch();
        s.unshare();
    });
}
pub fn stop_watching() {
    state(State::unwatch);
}
pub fn stop_sharing() {
    state(State::unshare);
}

/// What the menu's page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub ready: bool,
    pub down: Option<&'static str>,
    /// Who is watched and how far that is.
    pub watches: Option<(String, String)>,
    pub watched_by: Option<(String, String)>,
    pub players: Vec<(u128, String)>,
}

pub fn shown() -> Shown {
    state(|s| Shown {
        ready: s.token.is_some(),
        down: s.down,
        watches: s.watch.as_ref().map(|w| (w.name.clone(), w.stage.says(&w.got))),
        watched_by: s.share.as_ref().map(|w| (w.name.clone(), w.stage.says(&w.got))),
        players: s.players.iter().filter(|(who, _)| *who != s.me).cloned().collect(),
    })
}

impl Stage {
    fn says(self, got: &AtomicU32) -> String {
        match self {
            Stage::Tool => match got.load(Relaxed) {
                0 => "Getting ready".into(),
                part => format!("Getting the video tool: {part}%"),
            },
            Stage::Waits(..) => "Waiting for an answer".into(),
            Stage::Connects => "Connecting".into(),
            Stage::Live(true) => "Live".into(),
            Stage::Live(false) => "Live, through Vision's server".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_keeps_its_shape_and_is_even() {
        assert_eq!(size([1920, 1080], 720), [1280, 720]);
        assert_eq!(size([2560, 1440], 1080), [1920, 1080]);
        assert_eq!(size([854, 480], 720), [854, 480]);
        assert_eq!(size([3440, 1440], 720), [1720, 720]);
        for window in [[1, 1], [7680, 100], [100, 7680], [1366, 768]] {
            let of = size(window, 1080);
            assert!(of[0] % 2 == 0 && of[1] % 2 == 0 && of[0] <= video::MOST[0], "{window:?}: {of:?}");
        }
    }

    /// What others say only counts where the player asked for it.
    #[test]
    fn nobody_gets_in_without_a_yes() {
        let (tell, told) = channel();
        let mut s = State {
            me: 1, post: None, token: Some("t".into()), down: None, watch: None, share: None, asking: None,
            names: HashMap::from([(2, "Ann".into()), (3, "Eve".into())]), rest: Vec::new(), tell, told,
            says: Vec::new(), window: [1280, 720], players: Vec::new(), looked: None, hand: draw::Hand::default(),
        };
        let (a, b) = ("0123456789abcdef", "ffffffffffffffff");
        let yes = json!({"t": "yes", "id": a, "session": "0".repeat(32), "secret": "0".repeat(32), "direct": true});
        s.heard(2, &yes);
        s.heard(2, &json!({"t": "at", "id": a, "at": ["1.2.3.4:5000"]}));
        assert!(s.watch.is_none() && s.share.is_none());
        // A question only asks, one at a time, and with an id of ours.
        s.heard(2, &json!({"t": "ask", "id": "../../etc", "direct": true}));
        assert!(s.asking.is_none());
        s.heard(2, &json!({"t": "ask", "id": a, "direct": true}));
        s.heard(3, &json!({"t": "ask", "id": b, "direct": true}));
        assert_eq!(s.asking.as_ref().unwrap().name.as_deref(), Some("Ann"));
        assert!(s.share.is_none());
        // Where its buttons and a picture were, other things are clicked once they are gone.
        let all = Some([0.0, 0.0, 9.0, 9.0]);
        (s.hand.yes, s.hand.picture) = (all, all);
        s.forget_gone();
        assert_eq!((s.hand.yes, s.hand.picture), (all, None));
        // Who was declined has to wait.
        s.answer(false);
        s.forget_gone();
        assert_eq!(s.hand.yes, None);
        s.heard(2, &json!({"t": "ask", "id": a, "direct": true}));
        assert!(s.asking.is_none() && s.share.is_none());
        s.heard(3, &json!({"t": "ask", "id": b, "direct": true}));
        s.answer(true);
        let share = s.share.as_ref().unwrap();
        assert_eq!((share.who, share.name.as_str(), share.stage), (3, "Eve", Stage::Tool));
        // Somebody else can't end it, and it copies nothing yet.
        s.heard(2, &json!({"t": "stop", "id": b}));
        assert!(s.share.is_some());
        s.heard(3, &json!({"t": "stop", "id": b}));
        assert!(s.share.is_none());
    }
}
