//! Draws the menu to PNGs without the game: `cargo run -p vision-hub --example preview -- OUT_DIR
//! [WIDTH HEIGHT]`. The pictures are for looking at while the menu is worked on.
use horizon_client_render::{
    clipboard::Clipboard,
    hud::{Blend, HudAtlas, HudBatch, HudVertex},
    resource_source::ResourceSource,
    vision,
};
use std::path::{Path, PathBuf};
use vision_config::{
    Category, Colour, Keybind, Module, Opt, Store, choice, option::Level, settings,
};
use vision_hub::{
    Bench, Event, Frame, GameKey, Host, Hub, Menus, Mouse, PREFS, Page,
    menus::{Figure, Kind, Row, Spot, State, Where, Which, scenes},
    prefs::{Main, PauseStyle},
};
use vision_hud::{Facts, LAYER, Stage, When, widgets};
use vision_mods::crash;

choice! { enum Shape { Cross "cross" "Cross", Dot "dot" "Dot", Circle "circle" "Circle" } }
choice! { enum Many { A "a" "First", B "b" "Second", C "c" "Third", D "d" "Fourth", E "e" "Fifth", F "f" "Sixth", G "g" "Seventh" } }

settings! {
    struct Demo in DEMO = ("demo", "Crosshair", "Draw your own crosshair, and colour it by what you aim at.", Category::Combat, "on") {
        on: bool = true => Opt::switch("Enabled").at("General", "Crosshair"),
        note: () = () => Opt::info(Level::Info, "The crosshair of a resource pack is replaced while this is on.").at("General", "Crosshair"),
        shape: Shape = Shape::Cross => Opt::radio("Shape", Shape::CHOICES).at("General", "Crosshair"),
        many: Many = Many::A => Opt::dropdown("Style", Many::CHOICES).about("One of many, from a list.").at("General", "Crosshair"),
        size: f32 = 1.0 => Opt::slider("Size", 0.5, 4.0).step(0.5).unit("x").about("How big it is. The lines stay whole pixels at every size, so a small one is never blurred by the screen it is drawn on.").at("General", "Crosshair"),
        gap: f32 = 32.0 => Opt::slider("Gap", 0.0, 100.0).unit(" px").at("General", "Crosshair"),
        colour: Colour = Colour::new(0xFFFF_5533) => Opt::colour("Colour").at("General", "Colours"),
        chroma: Colour = Colour::new(0x8000_FF66).with_chroma(1.0) => Opt::colour("Friend colour").at("General", "Colours"),
        fade: Colour = Colour::new(0xFF40_5DFF).with_gradient(0xFFFF_66CC) => Opt::colour("Enemy colour").at("General", "Colours"),
        key: Keybind = Keybind::key("key.keyboard.g") => Opt::keys("Toggle key").at("General", "Keys"),
        other: Keybind = Keybind::key("key.keyboard.c") => Opt::keys("Other key").at("General", "Keys"),
        count: f32 = 4.0 => Opt::number("Lines", 1.0, 16.0).at("Advanced", "Numbers"),
        range: [f32; 2] = [20.0, 60.0] => Opt::range("Range", 0.0, 100.0).unit("%").at("Advanced", "Numbers"),
        name: String = "Steve".into() => Opt::text("Name").placeholder("A name").at("Advanced", "Words"),
        words: Vec<String> = vec!["gg".into(), "good game".into()] => Opt::texts("Messages").about("Sent one after another.").at("Advanced", "Words"),
        deep: bool = false => Opt::switch("Deep option").at("Advanced", "Words").fold("More"),
        off: bool = false => Opt::switch("Needs the deep one").needs("deep").at("Advanced", "Words"),
        go: () = () => Opt::button("Import", "Choose…").at("Advanced", "Words"),
    }
}
macro_rules! more {
    ($($t:ident $l:ident $id:literal $name:literal $text:literal $c:ident $on:literal;)*) => {$(
        settings! { struct $t in $l = ($id, $name, $text, Category::$c, "on") {
            on: bool = $on => Opt::switch("Enabled"),
        } }
    )*};
}
more! {
    A1 L1 "zoom" "Zoom" "See far things close." Render true;
    A2 L2 "keys" "Keystrokes" "Shows the keys you hold." Hud true;
    A3 L3 "blur" "Motion Blur" "Smears fast movement." Render false;
    A4 L4 "time" "Time Changer" "Your own time of day." World false;
    A5 L5 "sprint" "Toggle Sprint" "Keeps you running." Utility true;
    A6 L6 "hitbox" "Hitboxes" "Boxes round what you can hit." Combat false;
    A7 L7 "chat" "Chat" "A better chat." Chat true;
    A8 L8 "servers" "Server Helper" "Shortcuts for servers." Server false;
    A9 L9 "tags" "Name Tags" "Name tags your way." Render false;
    B1 M1 "weather" "Weather Changer" "Your own weather." World false;
    B2 M2 "particles" "Particles" "More or fewer of them." Render true;
}

struct Board(String);
impl Clipboard for Board {
    fn get(&mut self) -> String {
        self.0.clone()
    }
    fn set(&mut self, text: &str) {
        self.0 = text.into();
    }
}
struct Game(Board, HudAtlas);
impl Host for Game {
    fn clipboard(&mut self) -> &mut dyn Clipboard {
        &mut self.0
    }
    fn key_name(&self, key: &str) -> String {
        let bare = key
            .trim_start_matches("key.keyboard.")
            .trim_start_matches("key.");
        bare.split('.')
            .map(|w| w[..1].to_uppercase() + &w[1..])
            .collect::<Vec<_>>()
            .join(" ")
    }
    fn game_keys(&self) -> Vec<GameKey> {
        [
            ("forward", "Walk Forwards", "w"),
            ("inventory", "Open Inventory", "e"),
            ("load", "Load Toolbar", "c"),
        ]
        .into_iter()
        .map(|(id, title, key)| GameKey {
            id: id.into(),
            title: title.into(),
            group: "Minecraft".into(),
            bind: Keybind::key(&format!("key.keyboard.{key}")),
            is_default: true,
        })
        .collect()
    }
    fn player(&self) -> String {
        "Player".into()
    }
    fn version(&self) -> String {
        "Vision 26.4.1".into()
    }
    fn export_folder(&self) -> PathBuf {
        std::env::temp_dir()
    }
    /// A dummy as high as a player.
    fn draw_player(&mut self, batch: &mut HudBatch, f: Figure) -> bool {
        let part = |x: f32, y: f32, w: f32, h: f32| {
            let px = f.block * 0.9375 / 16.0;
            [f.feet.0 + x * px, f.feet.1 - y * px, w * px, h * px]
        };
        for (at, ink) in [
            (part(-8.0, 24.0, 16.0, 12.0), 0xFF2A_9D8F),
            (part(-4.0, 24.0, 8.0, 12.0), 0xFF26_8C80),
            (part(-4.0, 12.0, 4.0, 12.0), 0xFF3B_4A8C),
            (part(0.0, 12.0, 4.0, 12.0), 0xFF3B_4A8C),
            (part(-4.0, 32.0, 8.0, 8.0), 0xFFC6_8E6D),
        ] {
            vision::rounded(batch, &self.1, at, 1.0, ink);
        }
        true
    }
}

struct Shot {
    size: [u32; 2],
    pixels: Vec<[f32; 3]>,
}

impl Shot {
    fn new(size: [u32; 2]) -> Self {
        // Something like a world behind it, to judge what is see-through by.
        let pixels = (0..size[1])
            .flat_map(|y| {
                (0..size[0]).map(move |x| {
                    let v = y as f32 / size[1] as f32;
                    let tile = ((x / 48 + y / 48) % 2) as f32 * 0.03;
                    if v < 0.55 {
                        [0.35 + tile, 0.55, 0.85]
                    } else {
                        [0.25, 0.42 + tile, 0.2]
                    }
                })
            })
            .collect();
        Self { size, pixels }
    }

    fn triangle(&mut self, v: [&HudVertex; 3], scale: f32, atlas: &[u8], [aw, ah]: [u32; 2]) {
        let p = v.map(|v| [v.pos[0] * scale, v.pos[1] * scale]);
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 1e-6 {
            return;
        }
        let low = |i: usize| {
            p.iter()
                .map(|p| p[i])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as u32
        };
        let high = |i: usize| {
            (p.iter()
                .map(|p| p[i])
                .fold(f32::MIN, f32::max)
                .ceil()
                .max(0.0) as u32)
                .min(self.size[i])
        };
        let colour = v.map(|v| v.color.to_le_bytes().map(|c| f32::from(c) / 255.0));
        for y in low(1)..high(1) {
            for x in low(0)..high(0) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let edge = |a: [f32; 2], b: [f32; 2]| {
                    (b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])
                };
                let w = [
                    edge(p[1], p[2]) / area,
                    edge(p[2], p[0]) / area,
                    edge(p[0], p[1]) / area,
                ];
                // Half-open on two edges, so that a quad's diagonal isn't drawn twice.
                if w.iter().any(|w| *w < 0.0) || w[2] == 0.0 {
                    continue;
                }
                let at = |f: &dyn Fn(usize) -> f32| w[0] * f(0) + w[1] * f(1) + w[2] * f(2);
                let mut c = [0, 1, 2, 3].map(|i| at(&|k| colour[k][i]));
                let uv = [0, 1].map(|i| at(&|k| v[k].uv[i]));
                if v[0].cit_tint != u32::MAX {
                    let packed = v[0].cit_tint;
                    let (radius, line) = (
                        (packed & 0xFFFF) as f32 / 256.0,
                        (packed >> 16) as f32 / 256.0,
                    );
                    let q = [0, 1].map(|i| uv[i].abs() - v[0].glint_uv[i] + radius);
                    let d = q[0].max(0.0).hypot(q[1].max(0.0)) + q[0].max(q[1]).min(0.0) - radius;
                    let mut cover = (0.5 - d * scale).clamp(0.0, 1.0);
                    if line > 0.0 {
                        cover *= (0.5 + (d + line) * scale).clamp(0.0, 1.0);
                    }
                    c[3] *= cover;
                } else {
                    let tx = ((uv[0] * aw as f32) as u32).min(aw - 1);
                    let ty = ((uv[1] * ah as f32) as u32).min(ah - 1);
                    let t = ((ty * aw + tx) * 4) as usize;
                    for i in 0..4 {
                        c[i] *= f32::from(atlas[t + i]) / 255.0;
                    }
                }
                let out = &mut self.pixels[(y * self.size[0] + x) as usize];
                for i in 0..3 {
                    out[i] += (c[i] - out[i]) * c[3];
                }
            }
        }
    }

    fn save(&self, path: &Path) {
        let bytes: Vec<u8> = self
            .pixels
            .iter()
            .flat_map(|p| p.map(|c| (c * 255.0).round() as u8))
            .collect();
        let file = std::fs::File::create(path).expect("the picture's file");
        let mut png = png::Encoder::new(std::io::BufWriter::new(file), self.size[0], self.size[1]);
        png.set_color(png::ColorType::Rgb);
        png.write_header()
            .and_then(|mut w| w.write_image_data(&bytes))
            .expect("the picture");
    }
}

struct Preview {
    out: PathBuf,
    size: [u32; 2],
    atlas: HudAtlas,
    pixels: Vec<u8>,
    hub: Hub,
    game: Game,
    store: Store,
    modules: Vec<&'static dyn Module>,
    now: f64,
    took: std::time::Duration,
    mouse: (f32, f32),
    modifiers: u8,
    stage: Stage,
    media: Option<vision_hud::media::Now>,
    menus: Option<Menus>,
    scenes: Vec<scenes::Scene>,
    nothing: bool,
    /// So many worlds more.
    many: usize,
}

/// Items and the player are the game's to draw: a square here.
struct Things;

impl vision_hud::Host for Things {
    fn item(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        _: &vision_hud::Stack,
        (x, y): (f32, f32),
        size: f32,
        _: bool,
    ) {
        let at = [x + size * 0.1, y + size * 0.1, size * 0.8, size * 0.8];
        vision::rounded(batch, atlas, at, 2.0, 0xFF9A_7B4F);
    }
    fn player(
        &mut self,
        _: &mut HudBatch,
        _: &HudAtlas,
        _: [f32; 4],
        _: vision_hud::paper::Turn,
    ) -> bool {
        false
    }
    fn sound(&mut self, _: &str, _: f32, _: f32) {}
}

impl Preview {
    fn frame(&mut self, events: Vec<Event>) -> HudBatch {
        let mut batch = HudBatch::scratch(self.size);
        self.atlas.font.begin_frame(batch.scale);
        let (screen, gui) = ((batch.width, batch.height), batch.scale);
        let started = std::time::Instant::now();
        let facts = Facts {
            editing: true,
            now: self.now,
            ..Facts::default()
        }
        .example();
        let facts = Facts {
            example: false,
            media: self.media.clone(),
            pointer: Some((self.mouse.0 / gui, self.mouse.1 / gui)),
            ..facts
        };
        let editing = self.hub.is_editing();
        if editing {
            let when = When::default();
            self.stage
                .draw(&mut batch, &self.atlas, &facts, &mut Things, when);
        }
        let frame = Frame {
            open: true,
            modifiers: self.modifiers,
            batch: &mut batch,
            atlas: &self.atlas,
            screen,
            gui,
            mouse: (self.mouse.0 / gui, self.mouse.1 / gui),
            events,
            now: self.now,
            host: &mut self.game,
            store: &mut self.store,
            modules: &self.modules,
        };
        if let Some(menus) = &mut self.menus {
            let (mut worlds, servers) = if self.nothing {
                Default::default()
            } else {
                spots()
            };
            for i in 0..self.many {
                let modes = ["Survival", "Creative", "Hardcore"];
                worlds.push(Spot {
                    id: format!("more {i}"),
                    name: ["Skyblock", "Base with friends", "Redstone tests", "Old survival"][i % 4].into(),
                    detail: format!("{}  ·  {} days ago", modes[i % 7 % 3], i + 3),
                    picture: None,
                    state: State::Ready,
                });
            }
            let rows = rows();
            let place = Where {
                kind: "Singleplayer".into(),
                name: "Survival with friends".into(),
                detail: "Overworld".into(),
                since: 4_512,
            };
            let facts = vision_hub::menus::Facts {
                accounts: &[],
                switching: &vision_hub::menus::Switching::No,
                worlds: &worlds,
                servers: &servers,
                rows: &rows,
                place: &place,
                song: self.media.clone(),
                scenes: &self.scenes,
                scene: self.scenes.first().map(|s| s.id.as_str()),
                scene_state: scenes::Making::Ready,
                stand: Default::default(),
                opened: 1.0,
                online: true,
                friends: true,
                replays: true,
                invite: (!self.nothing).then_some("brave-fox.eu.e4mc.link"),
            };
            menus.draw(frame, &facts, &[]);
            for request in menus.take_requests() {
                println!("  asked: {request:?}");
            }
        } else if editing {
            let bench = Bench {
                stage: &mut self.stage,
                host: &mut Things,
                facts: &facts,
            };
            self.hub.draw_editor(frame, bench);
        } else {
            self.hub.draw(frame);
        }
        self.took = started.elapsed();
        self.now += 0.05;
        self.patch(&batch);
        for request in self.hub.take_requests() {
            println!("  asked: {request:?}");
        }
        batch
    }

    /// Keeps the atlas as the batch left it.
    fn patch(&mut self, batch: &HudBatch) {
        let patches = self.atlas.font.take_patches();
        for p in patches.iter().chain(&batch.patches) {
            for row in 0..p.height {
                let to = (((p.y + row) * self.atlas.width + p.x) * 4) as usize;
                let from = (row * p.width * 4) as usize;
                let n = (p.width * 4) as usize;
                self.pixels[to..to + n].copy_from_slice(&p.rgba[from..from + n]);
            }
        }
    }

    fn rest(&mut self) {
        for _ in 0..14 {
            self.frame(Vec::new());
        }
    }

    /// Moves to a place in the window's own design pixels.
    fn to(&mut self, x: f32, y: f32) {
        let place = vision_hub::canvas::Place::centred(
            (self.size[0] as f32, self.size[1] as f32),
            1.0,
            (vision_hub::WIDTH, vision_hub::HEIGHT),
            PREFS.get().size,
        );
        self.mouse = place.to_gui((x, y));
    }

    fn click(&mut self, x: f32, y: f32, button: Mouse) {
        self.to(x, y);
        self.frame(Vec::new());
        self.frame(vec![Event::Press(button)]);
        self.frame(vec![Event::Release(button)]);
        self.rest();
    }

    fn key(&mut self, name: &str) {
        self.frame(vec![Event::Key {
            name: format!("key.keyboard.{name}"),
            modifiers: 0,
        }]);
        self.rest();
    }

    fn stage_size(&self) -> (f32, f32) {
        let batch = HudBatch::scratch(self.size);
        (batch.width, batch.height)
    }

    /// Moves to a place on the screen in GUI pixels.
    fn at(&mut self, (x, y): (f32, f32)) {
        let gui = HudBatch::scratch(self.size).scale;
        self.mouse = (x * gui, y * gui);
    }

    fn rect(&self, id: u32) -> [f32; 4] {
        let mut shown = self.stage.shown().iter();
        shown.find(|s| s.piece.id == id).expect("it shows").rect
    }

    fn typed(&mut self, text: &str) {
        self.frame(text.chars().map(Event::Text).collect());
        self.rest();
    }

    fn shot(&mut self, name: &str) {
        self.rest();
        let batch = self.frame(Vec::new());
        self.save(name, &batch);
    }

    fn save(&self, name: &str, batch: &HudBatch) {
        let mut shot = Shot::new(self.size);
        if self.menus.is_some() {
            // As light as a world by day.
            shot.pixels
                .iter_mut()
                .for_each(|p| *p = p.map(|c| c * 0.8 + 0.1));
        }
        for (i, quad) in batch.vertices.as_chunks::<3>().0.iter().enumerate() {
            let at = i as u32 * 3;
            let blend = batch.blends.iter().find(|(range, _)| range.contains(&at));
            if let Some((_, Blend::Picture(id))) = blend {
                let picture = batch.pictures.iter().find(|p| p.about().0 == *id).unwrap();
                let quad = [&quad[0], &quad[1], &quad[2]];
                shot.triangle(quad, batch.scale, picture.pixels(), picture.about().1);
                continue;
            }
            // The blur isn't drawn here.
            if quad[0].depth != 0.0 && quad[0].cit_tint == u32::MAX
                || quad[0].uv[0] < -1.0 && quad[0].cit_tint == u32::MAX
            {
                continue;
            }
            shot.triangle(
                [&quad[0], &quad[1], &quad[2]],
                batch.scale,
                &self.pixels,
                [self.atlas.width, self.atlas.height],
            );
        }
        shot.save(&self.out.join(format!("{name}.png")));
        println!(
            "{name}: {} quads in {:?}",
            batch.vertices.len() / 6,
            self.took
        );
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().expect("a folder for the pictures"));
    let mut number = |or| args.next().and_then(|a| a.parse().ok()).unwrap_or(or);
    let size = [number(1920), number(1080)];
    // The game's prepared resources: draws the menu in Minecraft's font.
    let resources = args.next();
    std::fs::create_dir_all(&out).expect("the folder");
    let root = out.join("settings");
    let modules: Vec<&'static dyn Module> = vec![
        &vision_mods::crosshair::CROSSHAIR,
        &DEMO,
        &L1,
        &L2,
        &L3,
        &L4,
        &L5,
        &L6,
        &L7,
        &L8,
        &L9,
        &M1,
        &M2,
    ];
    let mut documents: Vec<&'static dyn vision_config::Document> = vec![&PREFS];
    documents.extend(
        modules
            .iter()
            .map(|m| *m as &'static dyn vision_config::Document),
    );
    let atlas = match resources {
        Some(root) => {
            let mut atlas =
                HudAtlas::build(&ResourceSource::directory(root.into())).expect("the resources");
            atlas.font.set_minecraft(true);
            atlas
        }
        None => HudAtlas::boot(),
    };
    let mut p = Preview {
        pixels: atlas.pixels().into_owned(),
        store: Store::open(root, documents),
        out,
        size,
        atlas,
        hub: Hub::new(),
        game: Game(Board(String::new()), HudAtlas::boot()),
        modules,
        now: 1.0,
        mouse: (0.0, 0.0),
        modifiers: 0,
        stage: Stage::new(),
        took: Default::default(),
        media: None,
        menus: None,
        scenes: Vec::new(),
        nothing: false,
        many: 0,
    };
    PREFS.change(|p| p.first_tours = false);
    // A theme by its id, for the pictures that do not go through them all.
    if let Some(palette) = std::env::var("PALETTE").ok().and_then(|id| {
        vision_hub::theme::Palette::ALL.iter().copied().find(|p| p.id() == id)
    }) {
        wear(palette);
    }
    if std::env::var_os("ONLY_REPLAY").is_some() {
        studio(&mut p);
        return;
    }
    if std::env::var_os("ONLY_MUSIC").is_some() {
        p.hub.open_editor();
        music(&mut p);
        return;
    }
    if std::env::var_os("ONLY_CROSSHAIR").is_some() {
        crosshair(&mut p);
        return;
    }
    if let Some(files) = std::env::var_os("ONLY_WARDROBE") {
        wardrobe(&mut p, Path::new(&files));
        return;
    }
    if std::env::var_os("ONLY_THEMES").is_some() {
        themes(&mut p);
        return;
    }
    if std::env::var_os("ONLY_PACKS").is_some() {
        fonts(&mut p);
        packs(&mut p);
        return;
    }
    screens(&mut p);
    if std::env::var_os("ONLY_MENUS").is_some() {
        return;
    }
    p.hub.open();
    p.shot("mods");
    p.to(400.0, 190.0);
    p.shot("mods_hover");
    p.click(400.0, 190.0, Mouse::Right);
    p.shot("mods_menu");
    p.click(900.0, 680.0, Mouse::Left);
    p.click(400.0, 190.0, Mouse::Left);
    p.shot("options");
    p.to(1000.0, 300.0);
    p.frame(vec![Event::Scroll(-6.0)]);
    p.shot("options_down");
    p.hub.go(Page::Options {
        module: "demo",
        tab: "Advanced".into(),
    });
    p.shot("options_advanced");
    p.hub.go(Page::Keybinds);
    p.shot("keybinds");
    p.hub.go(Page::Profiles);
    p.shot("profiles");
    p.click(400.0, 230.0, Mouse::Right);
    p.shot("profiles_menu");
    p.click(1000.0, 650.0, Mouse::Left);
    p.hub.go(Page::Themes);
    p.shot("themes");
    p.hub.go(Page::Preferences);
    p.shot("preferences");
    p.click(546.0, 102.0, Mouse::Left);
    p.shot("preferences_pause");
    p.hub.go(Page::Credits);
    p.shot("credits");
    p.click(120.0, 88.0, Mouse::Left);
    p.typed("key");
    p.shot("search");
    p.key("escape");
    editor(&mut p);
    music(&mut p);
    p.hub.close_editor();
    PREFS.change(|p| p.first_tours = true);
    p.hub.go(Page::Mods);
    p.hub.open();
    for i in 1..=4 {
        p.rest();
        p.shot(&format!("tour_{i}"));
        p.key("enter");
    }
}

/// Puts a theme on, with its font, as the game does.
fn wear(palette: vision_hub::theme::Palette) {
    use horizon_client_render::vision::{self, fonts};
    let pixel = palette.theme().pixel;
    PREFS.change(|p| p.palette = palette);
    vision::set_look(vision::Look {
        pixel,
        ..vision::look()
    });
    fonts::choose(if pixel { fonts::MINECRAFT } else { fonts::VISION });
    vision_hud::look::set_menu_font(pixel);
}

/// The menu in some of its themes.
fn themes(p: &mut Preview) {
    use vision_hub::theme::Palette;
    p.hub.open();
    for palette in [Palette::Dark, Palette::MinecraftDark, Palette::MinecraftLight] {
        wear(palette);
        let pages = [
            ("themes", Page::Themes),
            ("mods", Page::Mods),
            ("preferences", Page::Preferences),
        ];
        for (name, page) in pages {
            p.hub.go(page);
            p.shot(&format!("theme_{}_{name}", palette.id()));
        }
    }
}

fn fonts(p: &mut Preview) {
    use horizon_client_render::vision::fonts;
    use vision_hub::prefs::PREFS;
    fonts::look_in(&p.out.join("fonts"));
    p.hub.open();
    p.hub.go(Page::Fonts);
    for _ in 0..60 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        p.frame(Vec::new());
    }
    println!("{} fonts", fonts::families().len());
    p.shot("fonts_page");
    for name in ["Geist", "Pixelify Sans", "Segoe UI", "Impact", "Comic Sans MS", fonts::VISION] {
        fonts::choose(name);
        PREFS.change(|p| p.font = name.into());
        for page in [Page::Fonts, Page::Preferences] {
            p.hub.go(page.clone());
            for _ in 0..30 {
                std::thread::sleep(std::time::Duration::from_millis(30));
                p.atlas.font.follow_choice();
                p.frame(Vec::new());
            }
            p.shot(&format!("fonts_{}_{}", name.replace(' ', "_"), page.title()));
        }
    }
}

/// The packs page. Asks Modrinth and Horizon's registry, and gets a shader pack.
fn packs(p: &mut Preview) {
    use vision_packs::{Kind, State, with};
    let game = p.out.join("packs");
    vision_packs::start(&game, &game.join("vision"));
    p.hub.open();
    let wait = |p: &mut Preview, frames: u32| {
        for _ in 0..frames {
            std::thread::sleep(std::time::Duration::from_millis(50));
            p.frame(Vec::new());
        }
    };
    for (kind, name) in [(Kind::Textures, "textures"), (Kind::Shaders, "shaders")] {
        p.hub.packs_of(kind);
        wait(p, 2);
        p.shot(&format!("packs_{name}_first"));
        wait(p, 120);
        p.shot(&format!("packs_{name}"));
    }
    with(|w| {
        for one in w.found.clone().iter().take(3) {
            w.press(one);
        }
    });
    wait(p, 80);
    with(|w| {
        let one = w.found[1].clone();
        println!("{}: {:?}", one.name, w.state(&one));
        assert_eq!(w.state(&one), State::Here);
        w.used = vec![format!("horizon:{}", one.id)];
    });
    wait(p, 10);
    p.shot("packs_got");
}

/// The wardrobe with the pictures of the folder `files` in it. Asks laby.net.
fn wardrobe(p: &mut Preview, files: &Path) {
    use vision_wardrobe::{WARDROBE, What, with};
    let wait = |p: &mut Preview, frames: u32| {
        for _ in 0..frames {
            std::thread::sleep(std::time::Duration::from_millis(50));
            with(|w| w.tick());
            p.frame(Vec::new());
        }
    };
    vision_wardrobe::start(&p.out.join("wardrobe"));
    p.hub.open();
    p.hub.go(Page::Wardrobe);
    wait(p, 10);
    p.shot("wardrobe_empty");
    for file in std::fs::read_dir(files).expect("the pictures").flatten() {
        let path = file.path();
        let name = file.file_name().to_string_lossy().into_owned();
        let what = if name.contains("skin") {
            What::Skin
        } else {
            What::Cape
        };
        with(|w| w.import(what, &path));
    }
    wait(p, 30);
    p.shot("wardrobe_capes");
    WARDROBE.change(|s| s.laby = true);
    // The second half of the first page's switch: laby.net.
    p.click(460.0, 150.0, Mouse::Left);
    wait(p, 80);
    p.shot("wardrobe_laby");
    for (i, x) in [395.0, 480.0, 590.0].into_iter().enumerate() {
        p.click(x, 106.0, Mouse::Left);
        wait(p, 40);
        p.shot(&format!("wardrobe_tab_{}", i + 2));
    }
}

/// The crosshair's canvas, drawn on.
fn crosshair(p: &mut Preview) {
    use vision_mods::crosshair::CROSSHAIR;
    p.hub.open();
    let go = |p: &mut Preview, tab: &str| {
        p.hub.go(Page::Options {
            module: "crosshair",
            tab: tab.into(),
        });
    };
    go(p, "General");
    p.shot("crosshair_general");
    CROSSHAIR.change(|c| c.general.enabled = true);
    go(p, "Normal");
    p.shot("crosshair");
    let marks = p.hub.canvas_at();
    let at = |x: f32, y: f32| (marks[0] + x * marks[2], marks[1] + y * marks[2]);
    let drag = |p: &mut Preview, a: (f32, f32), b: (f32, f32)| {
        p.to(a.0, a.1);
        p.frame(Vec::new());
        p.frame(vec![Event::Press(Mouse::Left)]);
        p.to(b.0, b.1);
        p.frame(Vec::new());
        p.frame(vec![Event::Release(Mouse::Left)]);
    };
    drag(p, at(2.5, 2.5), at(5.5, 5.5));
    p.key("w");
    p.key("w");
    p.key("w");
    p.key("c");
    drag(p, at(7.5, 7.5), at(7.5, 13.5));
    p.key("c");
    drag(p, at(1.0, 14.0), at(4.0, 14.0));
    println!("{}", CROSSHAIR.get().normal.circles);
    p.shot("crosshair_drawn");
    CROSSHAIR.change(|c| {
        let one = c.normal.image.clone();
        let two = format!("{one}|{}", c.normal.circles);
        c.general.saved = vec![one, two];
        c.normal.grid = vision_mods::crosshair::Grid::Three;
        c.normal.outline = true;
        c.normal.blending = false;
    });
    p.to(1100.0, 230.0);
    p.shot("crosshair_big");
    go(p, "Elytra");
    p.shot("crosshair_elytra");
    go(p, "Attack Indicator");
    p.shot("crosshair_indicator");
    go(p, "Debug");
    p.shot("crosshair_debug");
}

/// A song that plays.
fn song(title: &str, playing: bool) -> vision_hud::media::Now {
    use vision_hud::media::{Art, Can, Now, Playing};
    let mut bytes = Vec::new();
    let mut png = png::Encoder::new(&mut bytes, 200, 200);
    png.set_color(png::ColorType::Rgb);
    let pixels: Vec<u8> = (0..200 * 200)
        .flat_map(|i| {
            let (x, y) = (i % 200, i / 200);
            let sun = (x as f32 - 130.0).hypot(y as f32 - 70.0) < 40.0;
            if sun {
                [250, 170, 60]
            } else {
                [(40 + x / 3) as u8, 30, (90 + y / 2) as u8]
            }
        })
        .collect();
    let mut writer = png.write_header().expect("a cover");
    writer.write_image_data(&pixels).expect("a cover");
    writer.finish().expect("a cover");
    let art = std::sync::Arc::new(Art { bytes });
    Now {
        position: 83_000.0,
        playing: std::sync::Arc::new(Playing {
            source: "Spotify.exe".into(),
            title: title.into(),
            artist: "The Previewers".into(),
            album: "Examples".into(),
            playing,
            position: 83_000.0,
            length: 243_000.0,
            rate: 1.0,
            can: Can {
                previous: true,
                next: false,
                toggle: true,
                seek: true,
            },
            art: Some(art.clone()),
            read: std::time::Instant::now(),
        }),
    }
}

fn spots() -> (Vec<Spot>, Vec<Spot>) {
    let spot = |id: &str, name: &str, detail: &str, state| Spot {
        id: id.into(),
        name: name.into(),
        detail: detail.into(),
        picture: None,
        state,
    };
    let worlds = vec![
        spot(
            "a",
            "Survival with friends",
            "Survival  ·  2 hours ago",
            State::Ready,
        ),
        spot("b", "Redstone", "Creative  ·  yesterday", State::Ready),
        spot(
            "c",
            "From the future",
            "",
            State::Blocked("Made by a newer version".into()),
        ),
    ];
    let online = State::Online {
        players: Some(41_233),
        ms: 38,
    };
    let servers = vec![
        spot(
            "mc.example.net",
            "Example Network",
            "Games for everyone and a longer line that wraps",
            online,
        ),
        spot("smp.example.net", "The SMP", "", State::Asking),
        spot("old.example.net", "Old one", "", State::Offline),
    ];
    (worlds, servers)
}

fn rows() -> Vec<Row> {
    [
        (0, "Back to game", "play", Kind::Resume),
        (4, "Advancements", "star", Kind::Plain),
        (3, "Statistics", "info", Kind::Plain),
        (1, "Options", "cog", Kind::Plain),
        (9, "World options", "globe", Kind::Plain),
        (10, "Friends", "person", Kind::Plain),
        (15, "Other players", "eye-off", Kind::More),
        (12, "Report bugs", "alert-circle", Kind::More),
        (13, "Give feedback", "chat", Kind::More),
        (30, "Start recording", "camera", Kind::Plain),
        (2, "Save and quit to title", "close", Kind::Quit),
    ]
    .into_iter()
    .map(|(id, label, icon, kind)| Row {
        id,
        label: label.into(),
        icon,
        on: id != 9,
        tip: String::new(),
        kind,
        // As the game has them in a window of 1920 by 1080.
        at: match id {
            0 => Some([138.0, 76.0, 204.0, 20.0]),
            4 => Some([138.0, 100.0, 98.0, 20.0]),
            3 => Some([244.0, 100.0, 98.0, 20.0]),
            10 => Some([194.0, 124.0, 20.0, 20.0]),
            15 => Some([218.0, 124.0, 20.0, 20.0]),
            12 => Some([242.0, 124.0, 20.0, 20.0]),
            13 => Some([266.0, 124.0, 20.0, 20.0]),
            1 => Some([138.0, 148.0, 98.0, 20.0]),
            9 => Some([244.0, 148.0, 98.0, 20.0]),
            2 => Some([138.0, 172.0, 204.0, 20.0]),
            _ => None,
        },
    })
    .collect()
}

fn trouble(kind: crash::Kind, cause: &str, tips: &str, more: (&'static str, String)) {
    let tab = |name, text| crash::Tab { name, text };
    let crashed = kind == crash::Kind::Crash;
    crash::show(crash::Trouble {
        kind,
        cause: cause.into(),
        tabs: vec![tab("What to try", tips.into()), tab(more.0, more.1)],
        file: crashed.then(|| "report.txt".into()),
        place: Some(if crashed {
            crash::Place::World("b".into())
        } else {
            crash::Place::Server("smp.example.net".into())
        }),
    });
}

/// The lobby and the pause screen.
fn screens(p: &mut Preview) {
    p.menus = Some(Menus::default());
    let show = |p: &mut Preview, which| p.menus.as_mut().unwrap().show(Some(which));
    let tips = "•  Update the graphics driver from the site of whoever made your graphics card.\n•  Turn off overclocking of the graphics card, and look whether it gets very hot.\n•  Close recorders and overlays, then try again.\n•  If it happens again, choose another graphics API in the video settings.";
    let report = "Description: Unexpected error\n\tat horizon::a::b (c.rs:1:2)\n".repeat(60);
    trouble(
        crash::Kind::Crash,
        "Your graphics driver",
        tips,
        ("Crash report", report),
    );
    show(p, Which::Crash);
    p.shot("crash");
    trouble(
        crash::Kind::Lost,
        "No answer in time",
        tips,
        ("Reason", "Timed out".into()),
    );
    p.shot("crash_lost");
    crash::dismiss();
    p.media = Some(song("A Song With Quite a Long Name for a Card", true));
    show(p, Which::Lobby);
    p.shot("lobby");
    PREFS.change(|p| p.play_from = vision_hub::prefs::Source::Servers);
    p.menus.as_mut().unwrap().open_side(true);
    p.shot("lobby_customize");
    p.menus.as_mut().unwrap().open_side(false);
    p.shot("lobby_servers");
    let now = p.now;
    p.menus.as_mut().unwrap().show_planets(now);
    p.shot("space_servers");
    PREFS.change(|p| p.play_from = vision_hub::prefs::Source::Worlds);
    p.many = 19;
    p.rest();
    p.rest();
    p.shot("space_worlds");
    p.many = 0;
    p.rest();
    let stop = p.menus.as_ref().unwrap().stops((p.size[0] as f32 / 2.0, p.size[1] as f32 / 2.0), 2.0)[0];
    p.mouse = (2.0 * stop[0] + stop[2], 2.0 * stop[1] + stop[3]);
    p.shot("space_few");
    PREFS.change(|p| p.play_from = vision_hub::prefs::Source::Servers);
    p.menus = Some(Menus::default());
    show(p, Which::Lobby);
    p.nothing = true;
    p.shot("lobby_nothing");
    p.nothing = false;
    p.key("tab");
    p.key("right");
    p.shot("lobby_keys");
    for (style, name) in [
        (PauseStyle::Full, "pause_full"),
        (PauseStyle::Spotlight, "pause_spotlight"),
        (PauseStyle::Compact, "pause_compact"),
        (PauseStyle::Classic, "pause_classic"),
    ] {
        PREFS.change(|p| {
            p.pause_style = style;
            (p.card_time, p.card_speed) = (true, true);
        });
        show(p, Which::Lobby);
        show(p, Which::Pause);
        p.shot(name);
    }
    PREFS.change(|p| {
        p.first_tours = true;
        p.pause_style = PauseStyle::Full;
        p.main = Main::Lobby;
    });
    for (which, name) in [(Which::Lobby, "lobby"), (Which::Pause, "pause")] {
        show(p, which);
        for i in 1..=6 {
            p.rest();
            p.shot(&format!("tour_{name}_{i}"));
            p.key("enter");
        }
    }
    PREFS.change(|p| p.first_tours = false);
    (p.menus, p.media) = (None, None);
}

/// The media player in some of its looks, and the lyrics as they go along.
fn music(p: &mut Preview) {
    use vision_config::{Module, Value};
    for piece in LAYER.pieces().iter() {
        LAYER.remove(piece.id);
    }
    let (w, h) = p.stage_size();
    let pick = |id: &str| Value::Text(id.into());
    let looks: [(f32, f32, Vec<(&str, Value)>); 6] = [
        (0.03, 0.05, vec![]),
        (
            0.36,
            0.05,
            vec![
                ("behind", Value::Bool(true)),
                ("bar", pick("wave")),
                ("buttons", pick("material")),
            ],
        ),
        (
            0.68,
            0.05,
            vec![
                ("cutout", Value::Bool(true)),
                ("bar", pick("square")),
                ("font", pick("minecraft")),
            ],
        ),
        (
            0.03,
            0.3,
            vec![
                ("cutout", Value::Bool(true)),
                ("buttons", pick("material")),
                ("seek", pick("above")),
                ("cover", Value::Bool(false)),
            ],
        ),
        (
            0.36,
            0.3,
            vec![
                ("behind", Value::Bool(true)),
                ("background", Value::Bool(false)),
                ("text_from", pick("cover")),
            ],
        ),
        (
            0.68,
            0.3,
            vec![
                ("text_scale", Value::Number(1.5)),
                ("border", Value::Bool(true)),
            ],
        ),
    ];
    for (x, y, look) in looks {
        let piece = LAYER.add(widgets::find("media").expect("a widget"));
        for (key, value) in look {
            assert!(piece.set(key, value.clone()), "{key}");
        }
        piece.change(|s| s.place = vision_hud::Place::at((w * x, h * y), (40.0, 20.0), (w, h)));
    }
    let words: [(f32, f32, Vec<(&str, Value)>); 3] = [
        (0.03, 0.62, vec![("sites", Value::List(Vec::new()))]),
        (
            0.36,
            0.62,
            vec![
                ("sites", Value::List(Vec::new())),
                ("side", pick("middle")),
                ("behind", Value::Bool(true)),
                ("sung_from", pick("cover")),
            ],
        ),
        (
            0.68,
            0.62,
            vec![
                ("sites", Value::List(Vec::new())),
                ("font", pick("minecraft")),
                ("shadow", Value::Bool(true)),
            ],
        ),
    ];
    for (x, y, look) in words {
        let piece = LAYER.add(widgets::find("lyrics").expect("a widget"));
        for (key, value) in look {
            assert!(piece.set(key, value.clone()), "{key}");
        }
        piece.change(|s| s.place = vision_hud::Place::at((w * x, h * y), (40.0, 20.0), (w, h)));
    }
    for (x, shape) in [(0.03, "round"), (0.14, "square")] {
        let piece = LAYER.add(widgets::find("minimap").expect("a widget"));
        assert!(piece.set("shape", pick(shape)));
        piece.change(|s| s.place = vision_hud::Place::at((w * x, h * 0.75), (96.0, 96.0), (w, h)));
    }
    p.media = Some(song(
        "A Song With Quite a Long Name for a Card (Official Video)",
        true,
    ));
    p.at((w * 0.03 + 118.0, h * 0.05 + 40.0));
    for (i, at) in [1.6, 3.2, 7.0, 9.9].into_iter().enumerate() {
        p.now = 14.0 * 20.0 + at - 0.75;
        p.shot(&format!("music_{i}"));
        std::thread::sleep(std::time::Duration::from_millis(200));
        p.media = Some(song("Short", i % 2 == 0));
    }
    p.media = None;
    for piece in LAYER.pieces().iter() {
        LAYER.remove(piece.id);
    }
}

fn editor(p: &mut Preview) {
    p.hub.open_editor();
    p.to(700.0, 250.0);
    p.shot("editor_empty");
    p.key("n");
    p.shot("editor_add");
    p.key("escape");
    let (w, h) = (p.stage_size().0, p.stage_size().1);
    let spots = [
        ("fps", (4.0, 4.0)),
        ("ping", (4.0, 30.0)),
        ("position", (4.0, h * 0.3)),
        ("direction", (w / 2.0 - 90.0, 4.0)),
        ("clock", (w - 90.0, 10.0)),
        ("battery", (w - 80.0, h * 0.4)),
        ("shape", (w * 0.65, h * 0.6)),
        ("cps", (w * 0.4, h * 0.5)),
    ];
    let pieces: Vec<_> = spots
        .into_iter()
        .map(|(kind, at)| {
            let piece = LAYER.add(widgets::find(kind).expect("a widget"));
            piece.change(|s| s.place = vision_hud::Place::at(at, (40.0, 20.0), (w, h)));
            piece
        })
        .collect();
    pieces[1].change(|s| s.locked = true);
    pieces[5].change(|s| s.hidden = true);
    p.shot("editor");
    let [x, y, bw, bh] = p.rect(pieces[7].id);
    let middle = (x + bw / 2.0, y + bh / 2.0);
    p.at(middle);
    p.frame(Vec::new());
    p.frame(vec![Event::Press(Mouse::Left)]);
    p.at((middle.0 + 30.0, h * 0.5 + 2.0));
    p.shot("editor_drag");
    p.frame(vec![Event::Release(Mouse::Left)]);
    p.key("e");
    p.shot("editor_settings");
    p.at((w * 0.65 + 10.0, h * 0.6 + 10.0));
    p.modifiers = vision_config::keybind::ALT;
    p.shot("editor_measure");
    p.modifiers = 0;
    p.key("g");
    p.key("v");
    p.frame(vec![Event::Press(Mouse::Right)]);
    p.frame(vec![Event::Release(Mouse::Right)]);
    p.shot("editor_menu");
    p.key("escape");
    p.key("f1");
    p.shot("editor_shortcuts");
    p.key("escape");
}

/// The replay editor over recordings with nothing real in them.
fn studio(p: &mut Preview) {
    use vision_replay::{
        camera::{CameraKey, Pose},
        desk::{Desk, Shown},
        file::{Clip, Header, Highlight, Marker, Record, Writer, kind},
        library::{append_thumbnail, thumbnail},
        view::Studio,
    };
    let root = p.out.join("replays");
    let folders = vision_replay::settings::REPLAY.get().folders(&root);
    let demo = |name: &str, world: &str, end: i32, seed: u32| {
        let path = folders.file(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let header = Header {
            protocol: 1,
            game: "26.3".into(),
            uuid: 0,
            name: "Player".into(),
            local: true,
            world: world.into(),
        };
        let writer = Writer::create(&path, &header).unwrap();
        let write = |k, tick, bytes: Vec<u8>| writer.write(Record::new(k, tick, bytes));
        write(kind::WORLD, 0, Vec::new());
        write(kind::SPAWN, 0, Vec::new());
        write(kind::MARKER, 0, vec![Marker::Start as u8]);
        for tick in 0..end {
            let busy = (tick as f32 / 37.0 + seed as f32).sin().abs() * 9.0;
            for _ in 0..busy as i32 {
                write(kind::PLAY, tick, vec![0; 4]);
            }
            if tick == end / 2 {
                write(kind::SCREEN, tick, b"inventory".to_vec());
                write(kind::HIGHLIGHT, tick, Highlight::encode(0xFF_AA00, "Kill"));
            }
            if tick == end / 2 + 40 {
                write(kind::SCREEN, tick, Vec::new());
            }
        }
        write(kind::MARKER, end, vec![Marker::Stop as u8]);
        if name.contains(".clip.") {
            write(kind::CLIP, end, Clip::new(20, end - 20).encode());
        }
        writer.close().unwrap();
        for tick in (0..end).step_by(100) {
            let rgb: Vec<u8> = (0..160 * 90)
                .flat_map(|i| {
                    let (x, y) = (i % 160, i / 90);
                    [(x + tick) as u8, 120 + (seed * 30) as u8, (y / 2) as u8]
                })
                .collect();
            let picture = thumbnail(tick, [160, 90], &rgb).unwrap();
            append_thumbnail(&path, &picture).unwrap();
        }
    };
    let today = chrono::Local::now().format("%Y-%m-%d");
    demo(
        &format!("{today}_14-05-10-000.vreplay"),
        "Survival with friends",
        1400,
        1,
    );
    demo(&format!("{today}_12-30-00-000.vreplay"), "Bed Wars", 900, 2);
    demo("2026-12-01_20-00-00-000.vreplay", "Bed Wars", 2400, 3);
    demo(
        &format!("{today}_14-05-10-000.clip.vreplay"),
        "Survival with friends",
        400,
        4,
    );

    let mut studio = Studio::new(Desk::open(&root, 1));
    let look = Pose::new([0.0, 70.0, 0.0], 0.0, 10.0);
    let run = |p: &mut Preview, s: &mut Studio, events: Vec<Event>| {
        let clips = s.desk.clips();
        let at = vision_replay::timeline::locate(clips, s.desk.playhead);
        let shown = at.map(|at| Shown {
            file: folders.file(&clips[at.index].file),
            tick: clips[at.index].source_tick(at.offset),
            settled: true,
            view: Some(look),
        });
        s.desk.advance(shown);
        let mut batch = HudBatch::scratch(p.size);
        p.atlas.font.begin_frame(batch.scale);
        let (screen, gui) = ((batch.width, batch.height), batch.scale);
        s.draw(Frame {
            open: true,
            modifiers: p.modifiers,
            batch: &mut batch,
            atlas: &p.atlas,
            screen,
            gui,
            mouse: (p.mouse.0 / gui, p.mouse.1 / gui),
            events,
            now: p.now,
            host: &mut p.game,
            store: &mut p.store,
            modules: &p.modules,
        });
        p.now += 0.05;
        p.patch(&batch);
        for ask in s.take_asked() {
            println!("  asked: {ask:?}");
        }
        batch
    };
    let shot = |p: &mut Preview, s: &mut Studio, name: &str| {
        for _ in 0..14 {
            run(p, s, Vec::new());
        }
        let batch = run(p, s, Vec::new());
        p.save(name, &batch);
    };
    for _ in 0..100 {
        std::thread::sleep(std::time::Duration::from_millis(20));
        run(p, &mut studio, Vec::new());
        if !studio.desk.scanning() {
            break;
        }
    }
    shot(p, &mut studio, "replay_empty");
    let infos: Vec<_> = studio.desk.library.to_vec();
    studio.desk.add(&infos);
    studio.desk.change_clip(0, |c| {
        c.crossfade = 20;
        c.fade_in = 40;
    });
    studio.desk.add_title(60);
    studio
        .desk
        .change_title(0, |t| t.text = "Best moments".into());
    studio.desk.seek_to(80);
    shot(p, &mut studio, "replay_title");
    studio.desk.change_clip(0, |c| {
        c.camera = [(40, 0.0), (200, 12.0), (320, 40.0)]
            .map(|(t, x)| CameraKey::new(t, Pose::new([x, 72.0, 30.0], 180.0, 5.0)))
            .to_vec();
    });
    studio.desk.select_clip(0);
    let key = |name: &str, modifiers| Event::Key {
        name: format!("key.keyboard.{name}"),
        modifiers,
    };
    let press = |p: &mut Preview, s: &mut Studio, (x, y): (f32, f32), button| {
        p.mouse = (x, y);
        run(p, s, Vec::new());
        run(p, s, vec![Event::Press(button)]);
        run(p, s, vec![Event::Release(button)]);
    };
    run(p, &mut studio, vec![key("i", 1), key("f", 0)]);
    shot(p, &mut studio, "replay_clip");
    studio.desk.stop_flying();
    let at = vision_replay::layout::KeyRef { clip: 0, key: 1 };
    studio.desk.jump_to_key(at);
    studio.desk.selected = vision_replay::desk::Selected::Key(at);
    shot(p, &mut studio, "replay_key");
    let (w, h) = (p.size[0] as f32, p.size[1] as f32);
    press(p, &mut studio, (w * 0.3, h * 0.95), Mouse::Right);
    shot(p, &mut studio, "replay_menu");
    run(p, &mut studio, vec![key("escape", 0)]);
    run(p, &mut studio, vec![Event::Text('?')]);
    shot(p, &mut studio, "replay_keys");
    run(p, &mut studio, vec![key("escape", 0)]);
    studio.desk.deleting = Some(infos[..1].to_vec());
    shot(p, &mut studio, "replay_delete");
    studio.desk.deleting = None;
    // The Export tab.
    press(p, &mut studio, (w * 0.098, h * 0.026), Mouse::Left);
    shot(p, &mut studio, "replay_export");
}
