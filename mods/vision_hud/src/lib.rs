//! What you want to know at a glance: frame rate, ping, where you are, your clicks, keys, armour
//! and effects. The widgets of Vision's HUD, after EvergreenHUD and OneConfig's (Polyfrost).
use mod_api::{
    ClientHost, DrawContext, EquipmentSlot, Flow, GuiRenderPostEvent, Hooks, MouseButtonPreEvent,
    Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
};
use std::sync::Mutex;
use vision_config::{Category, Colour, Opt, Page, choice, clock, settings};

choice! {
    pub enum Spot {
        Off "off" "Off",
        TopLeft "top_left" "Top left",
        TopRight "top_right" "Top right",
        BottomLeft "bottom_left" "Bottom left",
        BottomRight "bottom_right" "Bottom right",
    }
}

macro_rules! widgets {
    ($($name:ident $title:literal $spot:ident;)*) => {
        settings! {
            pub struct Hud in HUD = ("vision_hud", "HUD", "", Category::Hud) {
                $($name: Spot = Spot::$spot => Opt::dropdown($title, Spot::CHOICES).at("General", "Widgets"),)*
                size: f32 = 100.0 => Opt::slider("Size", 50.0, 200.0).step(5.0).at("General", "Look"),
                colour: Colour = Colour::WHITE => Opt::colour("Text").at("General", "Look"),
                labels: Colour = Colour::new(0xFF7C_93FF) => Opt::colour("Names").about("FPS, Ping and so on.").at("General", "Look"),
                behind: Colour = Colour::new(0x8011_171C) => Opt::colour("Background").at("General", "Look"),
                pressed: Colour = Colour::new(0xB040_5DFF) => Opt::colour("Pressed keys").at("General", "Look"),
                shadow: bool = true => Opt::switch("Text shadow").at("General", "Look"),
                gap: f32 = 2.0 => Opt::slider("Space between", 0.0, 10.0).step(1.0).at("General", "Look"),
                edge: f32 = 4.0 => Opt::slider("Space to the edge", 0.0, 100.0).step(1.0).at("General", "Look"),
            }
        }
        /// The widgets in the order they stand under each other.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[allow(non_camel_case_types)]
        enum Widget { $($name),* }
        const ALL: &[Widget] = &[$(Widget::$name),*];
        impl Hud {
            fn spot(&self, widget: Widget) -> Spot {
                match widget { $(Widget::$name => self.$name),* }
            }
        }
    };
}

widgets! {
    fps "FPS" TopLeft;
    ping "Ping" TopLeft;
    cps "Clicks a second" TopLeft;
    position "Coordinates" TopLeft;
    facing "Direction" Off;
    speed "Speed" Off;
    day "Day and time" Off;
    biome "Biome" Off;
    server "Server" Off;
    played "Time played" Off;
    effects "Effects" Off;
    armour "Armour" BottomRight;
    keys "Keystrokes" Off;
}
static PAGE: Page = Page::new(&HUD);

/// What a widget is made of.
enum Piece {
    /// Its name and what it says.
    Line(&'static str, String),
    Items(Vec<(mod_api::ItemStack, Option<String>)>),
    /// W, A, S, D, the mouse and jump, as they are held.
    Keys([bool; 7], [usize; 2]),
}

const LINE: f32 = 12.0;
const KEY: f32 = 18.0;

impl Piece {
    fn size(&self, draw: &dyn DrawContext) -> [f32; 2] {
        match self {
            Piece::Line(name, text) => {
                let space = if name.is_empty() { 0.0 } else { draw.text_width(" ") };
                [draw.text_width(name) + space + draw.text_width(text) + 6.0, LINE]
            }
            Piece::Items(items) => {
                let words = items.iter().filter_map(|(_, left)| left.as_deref());
                let words = words.map(|left| draw.text_width(left) + 3.0).fold(0.0, f32::max);
                [20.0 + words, items.len() as f32 * 17.0 + 2.0]
            }
            Piece::Keys(..) => [KEY * 3.0 + 4.0, KEY * 3.0 + 18.0],
        }
    }

    fn draw(&self, draw: &mut dyn DrawContext, set: &Hud, [x, y]: [f32; 2], s: f32, size: [f32; 2]) {
        let (ink, behind) = (set.colour.now(), set.behind.now());
        match self {
            Piece::Line(name, text) => {
                draw.fill([x, y, size[0] * s, size[1] * s], behind);
                let mut at = x + 3.0 * s;
                if !name.is_empty() {
                    draw.text_scaled(name, [at, y + 2.0 * s], set.labels.now(), set.shadow, s);
                    at += (draw.text_width(name) + draw.text_width(" ")) * s;
                }
                draw.text_scaled(text, [at, y + 2.0 * s], ink, set.shadow, s);
            }
            Piece::Items(items) => {
                draw.fill([x, y, size[0] * s, size[1] * s], behind);
                for (n, (stack, left)) in items.iter().enumerate() {
                    let y = y + (1.0 + n as f32 * 17.0) * s;
                    draw.item_stack(stack, [x + 2.0 * s, y], 16.0 * s);
                    if let Some(left) = left {
                        draw.text_scaled(left, [x + 20.0 * s, y + 4.0 * s], ink, set.shadow, s);
                    }
                }
            }
            Piece::Keys(held, clicks) => {
                let step = KEY + 2.0;
                let half = (KEY * 3.0 + 2.0) / 2.0;
                let mut key = |n: usize, label: &str, at: [f32; 2], room: [f32; 2]| {
                    let rect = [x + at[0] * s, y + at[1] * s, room[0] * s, room[1] * s];
                    draw.fill(rect, if held[n] { set.pressed.now() } else { behind });
                    let wide = draw.text_width(label);
                    let word = [
                        rect[0] + (room[0] - wide) / 2.0 * s,
                        rect[1] + (room[1] - 8.0) / 2.0 * s,
                    ];
                    draw.text_scaled(label, word, ink, set.shadow, s);
                };
                key(0, "W", [step, 0.0], [KEY, KEY]);
                for (n, label) in ["A", "S", "D"].into_iter().enumerate() {
                    key(n + 1, label, [n as f32 * step, step], [KEY, KEY]);
                }
                let label = |name, clicks| if clicks > 0 { format!("{clicks}") } else { String::from(name) };
                key(4, &label("LMB", clicks[0]), [0.0, step * 2.0], [half, KEY]);
                key(5, &label("RMB", clicks[1]), [half + 2.0, step * 2.0], [half, KEY]);
                key(6, "-", [0.0, step * 3.0], [KEY * 3.0 + 4.0, 12.0]);
            }
        }
    }
}

/// The presses of a mouse button in the last second.
#[derive(Default)]
struct Clicks(Vec<clock::Instant>);

impl Clicks {
    fn now(&self) -> usize {
        self.0.iter().filter(|at| at.elapsed().as_secs_f32() < 1.0).count()
    }
    fn press(&mut self) {
        self.0.retain(|at| at.elapsed().as_secs_f32() < 1.0);
        self.0.push(clock::Instant::now());
    }
}

/// `3:07`, or `1:02:09`.
fn lasted(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The day and hour of a world's clock, whose days begin at six in the morning.
fn day(ticks: i64) -> String {
    let minutes = (ticks.rem_euclid(24_000) * 60 / 1000 + 360) % 1440;
    format!("Day {}, {:02}:{:02}", ticks.div_euclid(24_000) + 1, minutes / 60, minutes % 60)
}

fn facing(yaw: f32) -> &'static str {
    const NAMES: [&str; 8] = [
        "South (+Z)", "South-west", "West (-X)", "North-west",
        "North (-Z)", "North-east", "East (+X)", "South-east",
    ];
    NAMES[(yaw.rem_euclid(360.0) / 45.0).round() as usize % 8]
}

/// `minecraft:dark_forest` as `Dark forest`.
fn titled(id: &str) -> String {
    let name = id.rsplit(':').next().unwrap_or(id).replace('_', " ");
    let mut letters = name.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

fn roman(level: i32) -> String {
    match level {
        ..=1 => String::new(),
        2 => " II".into(),
        3 => " III".into(),
        4 => " IV".into(),
        5 => " V".into(),
        n => format!(" {n}"),
    }
}

#[derive(Default)]
struct State {
    left: Clicks,
    right: Clicks,
    playing: Option<clock::Instant>,
}

#[derive(Default)]
pub struct Mod {
    state: Mutex<State>,
}

impl Mod {
    fn pieces(&self, host: &dyn ClientHost, widget: Widget) -> Option<Vec<Piece>> {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let me = host.camera_entity();
        let line = |name, text| Some(vec![Piece::Line(name, text)]);
        match widget {
            Widget::fps => line("FPS", format!("{:.0}", host.client_session().client_frame_stats()?.fps)),
            Widget::ping => line("Ping", format!("{} ms", host.client_session().client_latency()?)),
            Widget::cps => line("CPS", format!("{} | {}", state.left.now(), state.right.now())),
            Widget::position => {
                let [x, y, z] = me?.position(host)?.map(f64::floor);
                line("XYZ", format!("{x:.0} {y:.0} {z:.0}"))
            }
            Widget::facing => line("", facing(host.local_rotation()?[0]).to_owned()),
            Widget::speed => {
                let [x, _, z] = me?.velocity(host)?;
                line("Speed", format!("{:.2} m/s", x.hypot(z) * 20.0))
            }
            Widget::day => line("", day(host.clock()?.day_time)),
            Widget::biome => {
                let me = me?;
                let at = me.position(host)?.map(|v| v.floor() as i32);
                line("Biome", titled(&me.level(host)?.client_biome(host, at)?.to_string()))
            }
            Widget::server => {
                let server = host.client_session().client_server()?;
                let address = server.address.filter(|_| !server.integrated_local);
                line("", address.unwrap_or_else(|| "Singleplayer".into()))
            }
            Widget::played => line("Played", lasted(state.playing?.elapsed().as_secs())),
            Widget::effects => {
                let all = host.living(me?)?.effects(host)?.into_iter().map(|effect| {
                    let name = titled(&effect.id.id(host)) + &roman(effect.amplifier + 1);
                    let left = u64::try_from(effect.duration).map_or_else(|_| "forever".into(), |t| lasted(t / 20));
                    Piece::Line("", format!("{name} {left}"))
                });
                Some(all.collect())
            }
            Widget::armour => {
                use EquipmentSlot::{Chest, Feet, Head, Legs, MainHand};
                let worn = [Head, Chest, Legs, Feet, MainHand].into_iter().filter_map(|slot| {
                    let stack = host.local_equipment(slot)?;
                    let most = host.max_damage(stack.item()).filter(|most| *most > 0);
                    let left = most.map(|most| most.saturating_sub(stack.damage()).to_string());
                    let count = (stack.count() > 1).then(|| stack.count().to_string());
                    Some((stack, left.or(count)))
                });
                let worn: Vec<_> = worn.collect();
                (!worn.is_empty()).then(|| vec![Piece::Items(worn)])
            }
            Widget::keys => {
                let held = ["w", "a", "s", "d"].map(|key| host.is_key_down(&format!("key.keyboard.{key}")));
                let held = [
                    held[0], held[1], held[2], held[3],
                    host.is_key_down("key.mouse.left"),
                    host.is_key_down("key.mouse.right"),
                    host.is_key_down("key.keyboard.space"),
                ];
                Some(vec![Piece::Keys(held, [state.left.now(), state.right.now()])])
            }
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !host.playing() {
            state.playing = None;
        } else if state.playing.is_none() {
            state.playing = Some(clock::Instant::now());
        }
    }

    fn mouse_button_pre(&self, host: &mut dyn ClientHost, event: &mut MouseButtonPreEvent) -> Flow {
        if event.pressed && host.current_screen().is_none() {
            let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
            match event.button {
                0 => state.left.press(),
                1 => state.right.press(),
                _ => {}
            }
        }
        Flow::Continue
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || host.debug_overlay_visible() || host.current_screen().is_some() {
            return;
        }
        let set = HUD.get();
        let s = set.size / 100.0;
        let [width, height] = event.batch.size();
        for corner in [Spot::TopLeft, Spot::TopRight, Spot::BottomLeft, Spot::BottomRight] {
            let mut down = set.edge;
            for widget in ALL.iter().filter(|widget| set.spot(**widget) == corner) {
                for piece in self.pieces(host, *widget).unwrap_or_default() {
                    let size = piece.size(event.batch);
                    let right = matches!(corner, Spot::TopRight | Spot::BottomRight);
                    let bottom = matches!(corner, Spot::BottomLeft | Spot::BottomRight);
                    let x = if right { width - set.edge - size[0] * s } else { set.edge };
                    let y = if bottom { height - down - size[1] * s } else { down };
                    piece.draw(event.batch, &set, [x, y], s, size);
                    down += size[1] * s + set.gap;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_begins_on_its_first_day_at_six() {
        assert_eq!(day(0), "Day 1, 06:00");
        assert_eq!(day(24_000 + 6_500), "Day 2, 12:30");
    }

    #[test]
    fn yaw_is_a_direction_and_times_read_well() {
        assert_eq!([0.0, 90.0, 180.0, -90.0].map(facing), ["South (+Z)", "West (-X)", "North (-Z)", "East (+X)"]);
        assert_eq!((lasted(187).as_str(), lasted(3729).as_str()), ("3:07", "1:02:09"));
        assert_eq!(titled("minecraft:dark_forest"), "Dark forest");
        assert_eq!(roman(2), " II");
    }
}
