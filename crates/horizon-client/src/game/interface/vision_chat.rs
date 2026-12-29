//! Where Vision's Better Chat (`vision_mods::chat`) reaches the chat: the lines get its look
//! (`horizon_client::chat::vision`), and here are the tabs, buttons, search box and pictures
//! round them, and the key to look back.
use super::{Game, Screen, vision_hub::with};
use horizon_client::{
    chat::{
        picture::picture,
        vision::{self, BUTTON, Face, Heads, Look, Mine, People, Plate, Press, Shade, coded},
    },
    clipboard::{Clipboard, EditShortcut},
    hud::HudBatch,
    hud_layout::{self, GuiDraw},
    scoreboard::comp_text,
    screen_draw::{self, Measure, TextField},
    text::Text,
    widgets,
};
use std::{collections::HashMap, sync::Arc, time::Instant};
use vision_client::{
    mods::chat::{self as mods, BETTER_CHAT, BetterChat, HeadShadow, Keep, own, tabs},
    vision_hud::vanilla::Fix,
};
use winit::keyboard::KeyCode;

const COPY: [&str; 9] = [
    ".........",
    ".#####...",
    ".#...#...",
    ".#.#####.",
    ".#.#...#.",
    ".###...#.",
    "...#...#.",
    "...#####.",
    ".........",
];
const DELETE: [&str; 9] = [
    ".........",
    "...###...",
    ".#######.",
    "..#.#.#..",
    "..#.#.#..",
    "..#.#.#..",
    "..#.#.#..",
    "..#####..",
    ".........",
];
const PICTURE: [&str; 9] = [
    ".........",
    ".##..##..",
    ".#....#..",
    ".........",
    ".........",
    ".#....#..",
    ".##..###.",
    "......#..",
    ".........",
];
const SEARCH: [&str; 9] = [
    ".........",
    "...##....",
    "..#..#...",
    ".#....#..",
    ".#....#..",
    "..#..#...",
    "...##.#..",
    ".......#.",
    "........#",
];

/// How far above the screen's bottom the tabs and the search box begin, and their height.
const ROW: i32 = 26;
const ROW_HEIGHT: i32 = 12;

#[derive(Default)]
pub(in crate::game) struct VisionChat {
    /// The tick the players were last looked at.
    seen: Option<u64>,
    /// The chat was open.
    open: bool,
    search: Option<(TextField, Instant)>,
    /// The whole chat shows over the game.
    peeking: bool,
    /// Where the HUD editor put the chat.
    pub(super) fix: Option<Fix>,
    /// The average colours of skins, by their names.
    averages: HashMap<String, u32>,
}

impl VisionChat {
    pub(super) fn close_search(&mut self) {
        self.search = None;
    }

    /// What the search box holds.
    pub(super) fn query(&self) -> Option<&str> {
        self.search.as_ref().map(|(field, _)| field.value.as_str())
    }
}

/// A button at the lower right.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Corner {
    Picture,
    Clear,
    Search,
}

fn look(set: &BetterChat) -> Look {
    let back = set.back.now();
    let closed = if set.apart {
        set.closed_back.now()
    } else {
        back
    };
    let heads = set.heads.then_some(Heads {
        deep: set.deep,
        shade: match set.head_shadow {
            HeadShadow::Off => Shade::Off,
            HeadShadow::Detailed => Shade::Detailed,
            HeadShadow::Simple => Shade::Simple,
        },
        centre: set.centre,
        line_up: set.line_up,
        once: set.once,
    });
    let mine = set.mine.then(|| Mine {
        back: set.mine_fill.then(|| set.mine_back.now()),
        ink: set.mine_ink.then(|| set.mine_colour.now()),
        bold: set.mine_bold,
    });
    let seconds = |on: bool, ms: f32| if on { ms / 1000.0 } else { 0.0 };
    Look {
        width: set.own_width.then_some(set.width as i32),
        height: set
            .own_height
            .then(|| [set.open_height, set.closed_height].map(|h| h as i32)),
        shadow: set.shadow,
        links: set.links,
        back: [back, closed],
        hover: set.hover.then(|| set.hover_back.now()),
        corners: if set.rounded { set.radius } else { 0.0 },
        stays: set.fade.then_some(set.fade_time),
        mine,
        intro: seconds(set.smooth, set.smooth_time),
        glide: seconds(set.scrolling, set.scrolling_time),
        bar: !set.no_bar,
        heads,
        copy: set.copy,
        delete: set.delete,
        extend: set.extend,
    }
}

fn tab_shows(text: &Text) -> bool {
    tabs::shows(&tabs::Message {
        plain: &text.strip_legacy().plain(),
        formatted: &|| coded(text),
    })
}

/// The average colour of the face on a skin of 64 by 64 pixels.
fn average(skin: &[u8]) -> Option<u32> {
    let mut sum = [0u32; 3];
    for (x, y) in (8..16).flat_map(|y| (8..16).map(move |x| (x, y))) {
        let at = (y * 64 + x) * 4;
        let pixel = skin.get(at..at + 3)?;
        sum.iter_mut()
            .zip(pixel)
            .for_each(|(s, c)| *s += u32::from(*c));
    }
    let [r, g, b] = sum.map(|s| s / 64);
    Some(r << 16 | g << 8 | b)
}

fn inside((x, y): (i32, i32), [left, top, w, h]: [i32; 4]) -> bool {
    (left..left + w).contains(&x) && (top..top + h).contains(&y)
}

fn button(
    out: &mut Vec<GuiDraw>,
    icon: [&str; 9],
    (x, y): (i32, i32),
    over: bool,
    set: &BetterChat,
) {
    let (back, ink) = if over {
        (set.button_hover, set.icon_hover)
    } else {
        (set.button, set.icon)
    };
    out.push(hud_layout::fill(x, y, x + BUTTON, y + BUTTON, back.now()));
    vision::icon(out, icon, (x, y), ink.now());
}

fn corners(set: &BetterChat, w: i32, h: i32) -> Vec<(Corner, (i32, i32))> {
    let all = [
        (set.picture, Corner::Picture),
        (set.clear, Corner::Clear),
        (set.search, Corner::Search),
    ];
    let on = all.into_iter().filter(|(on, _)| *on).enumerate();
    on.map(|(i, (_, which))| (which, (w - 12 - i as i32 * (BUTTON + 2), h - ROW + 2)))
        .collect()
}

impl Game<'_> {
    /// A frame begins: the lines get the player's look and are told who is there.
    pub(in crate::game) fn vision_chat_frame(&mut self) {
        mods::at_hypixel(self.vision_hypixel());
        if mods::wants_file() {
            let folder = with(|v| v.folder());
            tabs::load(&folder);
            if let Some(file) = tabs::file()
                && let Err(error) = horizon_client::desktop::open_path(&file)
            {
                log::warn!("Vision: could not open {}: {error}", file.display());
            }
        }
        let peeks = mods::peeking() && self.screen == Screen::Playing;
        if self.vision_chat.peeking && !peeks && self.screen != Screen::Chat {
            self.ui.chat.reset_scroll();
        }
        self.vision_chat.peeking = peeks;
        let set = BETTER_CHAT.get();
        if !set.enabled {
            self.vision_chat.search = None;
            self.ui.chat.set_vision(&self.gui.atlas, None, None);
            return;
        }
        let open = self.ui.chat_screen.is_some();
        if !open || !set.search {
            self.vision_chat.search = None;
        }
        let opened = open && !std::mem::replace(&mut self.vision_chat.open, open);
        let shown = mods::has_tabs().then(|| {
            if opened || tabs::file().is_none() {
                tabs::load(&with(|v| v.folder()));
            }
            (tabs::version(), tab_shows as fn(&Text) -> bool)
        });
        self.vision_people();
        self.ui
            .chat
            .set_vision(&self.gui.atlas, Some(look(&set)), shown);
        if set.heads {
            self.vision_faces(set.head_shadow == HeadShadow::Simple);
        }
    }

    fn vision_people(&mut self) {
        let new = self.ui.chat.vision.is_none();
        if self.vision_chat.seen.replace(self.ticks) == Some(self.ticks) && !new {
            return;
        }
        let Some(r) = &self.remote else { return };
        let people = People {
            names: r
                .players
                .iter()
                .map(|(id, name)| (name.clone(), *id))
                .collect(),
            shown: r
                .tab_players
                .values()
                .filter_map(|p| Some((comp_text(p.display_name.as_ref()?).plain(), p.uuid)))
                .collect(),
            me: r.players.get(&r.profile).cloned().unwrap_or_default(),
            is_own: Some(own::is_own),
        };
        self.ui.chat.set_people(Arc::new(people));
    }

    /// The skins of the heads in view.
    fn vision_faces(&mut self, averages: bool) {
        let open = self.screen == Screen::Chat || self.vision_chat.peeking;
        let mut faces = HashMap::new();
        for id in self.ui.chat.heads_in_view(open) {
            let skin = self.player_face_skin(id);
            let known = self.vision_chat.averages.get(&skin).copied();
            let average = known.unwrap_or_else(|| {
                let downloads = self.skin_downloads.borrow();
                let found = averages
                    .then(|| downloads.image(&skin).and_then(average))
                    .flatten();
                if let Some(found) = found {
                    self.vision_chat.averages.insert(skin.clone(), found);
                }
                found.unwrap_or(0x7F_7F7F)
            });
            faces.insert(id, Face { skin, average });
        }
        if let Some(state) = &mut self.ui.chat.vision {
            state.faces = faces;
        }
    }

    pub(super) fn vision_peeks(&self) -> bool {
        self.vision_chat.peeking
    }

    /// Whether the whole chat shows over the game and took the wheel.
    pub(in crate::game) fn vision_chat_scrolls(&mut self, steps: [i32; 2]) -> bool {
        let up = if steps[1] == 0 { -steps[0] } else { steps[1] };
        if up == 0 || !self.vision_chat.peeking || !BETTER_CHAT.get().peek_scroll {
            return false;
        }
        let far = if self.has_shift_down() { 1 } else { 7 };
        self.ui.chat.glide_by(up.signum() * far, true);
        true
    }

    /// The mouse where it would be if the chat was where Minecraft has it.
    pub(super) fn vision_chat_point(&self, (x, y): (f32, f32)) -> (f64, f64) {
        let (x, y) = self.vision_chat.fix.map_or((x, y), |fix| fix.back((x, y)));
        (f64::from(x), f64::from(y))
    }

    /// Before the open chat is drawn: what the mouse is over.
    pub(super) fn vision_chat_mouse(&mut self) {
        let free = self.screen == Screen::Chat && !self.prompt_open();
        let mouse = free.then(|| self.vision_chat_point(self.cursor.pixel()));
        let ctrl = self.has_control_down_with_quirk();
        if let Some(state) = &mut self.ui.chat.vision {
            (state.mouse, state.ctrl) = (mouse, ctrl);
        }
    }

    /// The box behind what is typed, and the tabs. What the game is still to draw behind the
    /// text for its `background`.
    pub(super) fn vision_chat_under(&self, batch: &mut HudBatch, background: i32) -> i32 {
        let set = BETTER_CHAT.get();
        if !set.enabled {
            return background;
        }
        let (w, h) = (batch.width as i32, batch.height as i32);
        let ink = set.box_back.now();
        let alpha = (background as u32 >> 24) * (ink >> 24) / 255;
        let ink = ink & 0xFF_FFFF | alpha << 24;
        let mut draws = Vec::new();
        let radius = if set.box_rounded { set.box_radius } else { 0.0 };
        let rect = [2, h - 14, w - 2, h - 2].map(|v| v as f32);
        draws.push(vision::rounded(rect, [radius; 2], ink));
        if mods::has_tabs() {
            let mouse = self.cursor.pixel_i32();
            for (label, [x, y, w, h]) in self.vision_tabs(h) {
                let over = inside(mouse, [x, y, w, h]);
                let back = if over { set.button_hover } else { set.button };
                draws.push(hud_layout::fill(x, y, x + w, y + h, back.now()));
                draws.push(GuiDraw::Text {
                    text: Text::literal(&label.name),
                    x: x + 2,
                    y: y + 2,
                    color: label.inks[usize::from(over)] & 0xFF_FFFF | 0xFF00_0000,
                    shadow: set.button_shadow,
                });
                if over {
                    widgets::request_cursor(widgets::Cursor::PointingHand);
                }
            }
        }
        hud_layout::paint(batch, &self.gui.atlas, &draws);
        0
    }

    /// The tabs and where they are.
    fn vision_tabs(&self, height: i32) -> Vec<(tabs::Label, [i32; 4])> {
        let mut x = 4;
        let place = |label: tabs::Label| {
            let wide = hud_layout::width(&self.gui.atlas.font, &Text::literal(&label.name));
            let rect = [x - 2, height - ROW, wide + 4, ROW_HEIGHT];
            x += wide + 6;
            (label, rect)
        };
        tabs::labels().into_iter().map(place).collect()
    }

    /// The buttons, the search box and what they say, over everything else of the chat.
    pub(super) fn vision_chat_over(&self, batch: &mut HudBatch) {
        let set = BETTER_CHAT.get();
        if !set.enabled {
            return;
        }
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width as i32, batch.height as i32);
        let mouse = self.cursor.pixel_i32();
        let mut tip = None;

        // The ones on a line are moved and sized with the chat.
        let scale = self.ui.chat.options.scale as f32;
        let over = self.ui.chat.pointed(h).and_then(|p| p.button);
        let start = batch.vertices.len();
        for (press, [x, y]) in self.ui.chat.line_buttons(h) {
            let icon = match press {
                Press::Copy => COPY,
                Press::Delete => DELETE,
            };
            let mut draws = vec![GuiDraw::Push(vec![
                hud_layout::PoseOp::Translate(x, y),
                hud_layout::PoseOp::Scale(scale, scale),
            ])];
            button(&mut draws, icon, (0, 0), over == Some(press), &set);
            draws.push(GuiDraw::Pop);
            hud_layout::paint(batch, atlas, &draws);
        }
        if let Some(fix) = &self.vision_chat.fix {
            fix.apply(
                batch,
                start,
                vision_client::vision_hud::vanilla::Keep::Turned,
            );
        }
        match over {
            Some(Press::Copy) => {
                let ctrl = if cfg!(target_os = "macos") {
                    "Cmd"
                } else {
                    "Ctrl"
                };
                let alt = if cfg!(target_os = "macos") {
                    "Option"
                } else {
                    "Alt"
                };
                let line = |key: &str, does: &str| Text::legacy(&format!("§b{key} §8- §7{does}"));
                tip = Some((
                    vec![
                        Text::legacy("§eCopy"),
                        line("Click", "The whole message"),
                        line(&format!("{ctrl} + Click"), "One line"),
                        line("Shift + Click", "A picture of it"),
                        line(&format!("With {alt}"), "Keep the colour codes"),
                    ],
                    None,
                ));
            }
            Some(Press::Delete) => tip = Some((vec![Text::legacy("§eDelete this message")], None)),
            None => {}
        }

        let mut draws = Vec::new();
        for (which, (x, y)) in corners(&set, w, h) {
            let over = inside(mouse, [x, y, BUTTON, BUTTON]);
            let (icon, says) = match which {
                Corner::Picture => (PICTURE, "Picture of the chat"),
                Corner::Clear => (DELETE, "Clear the chat"),
                Corner::Search => (SEARCH, "Search the chat"),
            };
            button(&mut draws, icon, (x, y), over, &set);
            if over {
                tip = Some((vec![Text::legacy(&format!("§e{says}"))], Some((x, y))));
            }
        }
        hud_layout::paint(batch, atlas, &draws);
        if let Some((field, since)) = &self.vision_chat.search {
            let mut draws = Vec::new();
            let hovered = field.contains(f64::from(mouse.0), f64::from(mouse.1));
            let blink = since.elapsed().as_millis() as u64;
            field.draw_hovered(&mut draws, &Measure(&atlas.font), blink, None, hovered);
            screen_draw::paint(batch, atlas, &draws);
        }
        let Some((lines, fixed)) = tip else { return };
        widgets::request_cursor(widgets::Cursor::PointingHand);
        let wide = lines
            .iter()
            .map(|l| hud_layout::width(&atlas.font, l))
            .max();
        // A tooltip starts 12 right of and 12 above its point.
        let (x, y) = fixed.map_or(self.cursor.pixel(), |(x, y)| {
            let left = x + (BUTTON - wide.unwrap_or(0)) / 2 - 12;
            (left as f32, (y - 8 - 8 + 12) as f32)
        });
        let lines: Vec<(Text, u32)> = lines.into_iter().map(|l| (l, u32::MAX)).collect();
        self.draw_tooltip_lines(batch, &lines, x, y);
    }

    /// A left click on the open chat that is not the text box's. Whether it was on a tab or a
    /// button.
    pub(super) fn vision_chat_click(&mut self) -> bool {
        let set = BETTER_CHAT.get();
        if !set.enabled {
            return false;
        }
        let (w, h) = self.gui_size();
        let (w, h) = (w as i32, h as i32);
        let mouse = self.cursor.pixel_i32();
        let shift = self.has_shift_down();
        if let Some((field, since)) = &mut self.vision_chat.search {
            let (x, y) = (f64::from(mouse.0), f64::from(mouse.1));
            if field.contains(x, y) {
                field.click(&Measure(&self.gui.atlas.font), x, shift, false);
                *since = Instant::now();
                return true;
            }
        }
        let corner = corners(&set, w, h);
        let corner = corner
            .iter()
            .find(|(_, (x, y))| inside(mouse, [*x, *y, BUTTON, BUTTON]));
        if let Some((which, _)) = corner {
            match which {
                Corner::Picture => self.vision_picture(None),
                Corner::Clear => _ = self.clear_chat_unless_kept(false),
                Corner::Search => self.vision_toggle_search(w, h),
            }
            return true;
        }
        self.vision_chat.search = None;
        if mods::has_tabs() {
            let all = self.vision_tabs(h);
            if let Some(i) = all.iter().position(|(_, rect)| inside(mouse, *rect)) {
                tabs::click(i, shift);
                return true;
            }
        }
        self.vision_chat_mouse();
        let Some(at) = self.ui.chat.pointed(h) else {
            return false;
        };
        match at.button {
            Some(Press::Copy) if shift => self.vision_picture(Some(at.line)),
            Some(Press::Copy) => {
                let (alone, codes) = (self.has_control_down_with_quirk(), self.modifiers.alt_key());
                self.vision_copy(at.line, alone, codes);
            }
            Some(Press::Delete) => self.ui.chat.delete_at(&self.gui.atlas, at.line),
            None => return false,
        }
        true
    }

    /// A right click on the open chat.
    pub(in crate::game) fn vision_chat_right_click(&mut self) {
        let set = BETTER_CHAT.get();
        let asked = !set.right_ctrl || self.has_control_down_with_quirk();
        if !(set.enabled && set.right_copy && asked) || self.prompt_open() {
            return;
        }
        self.vision_chat_mouse();
        if let Some(at) = self.ui.chat.pointed(self.gui_size().1 as i32) {
            self.vision_copy(at.line, false, false);
        }
    }

    fn vision_copy(&mut self, line: usize, alone: bool, codes: bool) {
        if let Some(text) = self.ui.chat.copied(line, alone, codes) {
            self.clipboard.set(&text);
            with(|v| v.tell("Copied", &text));
        }
    }

    fn vision_toggle_search(&mut self, w: i32, h: i32) {
        self.vision_chat.search = match self.vision_chat.search.take() {
            Some(_) => None,
            None => {
                let wide = w / 4;
                let mut field = TextField::new(w - wide - 45, h - ROW, wide, ROW_HEIGHT);
                field.max_length = 100;
                field.focused = true;
                Some((field, Instant::now()))
            }
        };
    }

    /// A key while the chat is open. Whether the search box took it.
    pub(super) fn vision_chat_key(&mut self, key: KeyCode, text: Option<&str>) -> bool {
        use KeyCode as K;
        if matches!(key, K::Escape | K::PageUp | K::PageDown) {
            return false;
        }
        let (shift, ctrl) = (self.has_shift_down(), self.has_control_down_with_quirk());
        let types = self.types_text();
        let Some((field, since)) = &mut self.vision_chat.search else {
            return false;
        };
        *since = Instant::now();
        let m = Measure(&self.gui.atlas.font);
        let still = matches!(
            key,
            K::Enter | K::NumpadEnter | K::ArrowUp | K::ArrowDown | K::Tab
        );
        if !still
            && field.key(&m, key, shift, ctrl).is_none()
            && let Some(text) = text
            && types
        {
            field.insert_text(&m, text);
        }
        true
    }

    /// Text typed while the chat is open. Whether the search box took it.
    pub(super) fn vision_chat_types(&mut self, text: &str) -> bool {
        let Some((field, _)) = &mut self.vision_chat.search else {
            return false;
        };
        field.insert_text(&Measure(&self.gui.atlas.font), text);
        true
    }

    /// Copy and paste while the chat is open. Whether the search box took it.
    pub(super) fn vision_chat_shortcut(&mut self, shortcut: EditShortcut) -> bool {
        let Some((field, _)) = &mut self.vision_chat.search else {
            return false;
        };
        field.shortcut(
            &Measure(&self.gui.atlas.font),
            shortcut,
            &mut self.clipboard,
        );
        true
    }

    /// Makes a picture of the chat in view, or of the message `line` is of.
    fn vision_picture(&mut self, line: Option<usize>) {
        let set = BETTER_CHAT.get();
        let atlas = &self.gui.atlas;
        let shadow = set.shadow || set.picture_shadow;
        let how = Plate {
            shadow,
            edge: set.edge && !shadow && !set.picture_back,
            back: set
                .picture_back
                .then(|| self.settings.text_background(0.5) & 0xFF00_0000),
        };
        let lines = self.ui.chat.pictured(line);
        let Some((draws, size)) = self.ui.chat.picture(&atlas.font, &lines, how) else {
            with(|v| v.tell("Better Chat", "There is nothing to take a picture of."));
            return;
        };
        let window = self
            .renderer
            .as_ref()
            .map_or([1280, 720], |r| [r.config.width, r.config.height]);
        let mut batch = HudBatch::new(window, self.settings.gui_scale_inputs());
        batch.scale = batch.scale.max(2.0);
        let size = size.map(|v| (v as f32 * batch.scale).ceil() as u32);
        // The letters come anew, to have their pictures here too, and then again for the window.
        atlas.font.reset_cache();
        hud_layout::paint(&mut batch, atlas, &draws);
        let mut letters = std::mem::take(&mut batch.patches);
        letters.extend(atlas.font.take_patches());
        atlas.font.reset_cache();
        let faces = self.ui.chat.vision.iter().flat_map(|v| v.faces.values());
        let skins: Vec<_> = {
            let downloads = self.skin_downloads.borrow();
            let skin = |f: &Face| Some((f.skin.clone(), downloads.image(&f.skin)?.to_vec()));
            faces.filter_map(skin).collect()
        };
        let pixels = picture(&batch, size, atlas, &letters, &skins);
        self.vision_keep_picture(size, pixels, set.keep);
    }

    fn vision_keep_picture(&mut self, size: [u32; 2], pixels: Vec<u8>, keep: Keep) {
        let saved = (keep != Keep::Clipboard).then(|| save_picture(size, &pixels));
        let copied = (keep != Keep::File).then(|| self.clipboard.set_image(size, pixels));
        let says = match (saved, copied) {
            (Some(Err(error)), _) => {
                log::warn!("Vision: could not save a picture of the chat: {error}");
                "The picture could not be saved."
            }
            (Some(Ok(())), Some(true)) => "The picture is saved and copied.",
            (Some(Ok(())), Some(false)) => "The picture is saved. It could not be copied.",
            (Some(Ok(())), None) => "The picture is saved.",
            (None, Some(true)) => "The picture is copied.",
            (None, _) => "The picture could not be copied.",
        };
        with(|v| v.tell("Better Chat", says));
    }
}

/// Puts a picture in `screenshots/chat`, named after the time.
fn save_picture([w, h]: [u32; 2], pixels: &[u8]) -> std::io::Result<()> {
    let folder = horizon_client::logging::player_dir()
        .join("screenshots")
        .join("chat");
    std::fs::create_dir_all(&folder)?;
    let name = chrono::Local::now().format("%Y-%m-%d_%H.%M.%S").to_string();
    let names = std::iter::once(format!("{name}.png"));
    let mut names = names.chain((2..).map(|i| format!("{name}_{i}.png")));
    let path = names.find_map(|n| Some(folder.join(n)).filter(|p| !p.exists()));
    let file = std::fs::File::create(path.expect("one of all numbers"))?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    png.set_color(png::ColorType::Rgba);
    png.write_header()?.write_image_data(pixels)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_faces_colour_and_the_corners_places() {
        let mut skin = vec![0; 64 * 64 * 4];
        for (x, y) in (8..16).flat_map(|y| (8..12).map(move |x| (x, y))) {
            skin[(y * 64 + x) * 4] = 200;
        }
        assert_eq!(average(&skin), Some(100 << 16));
        assert_eq!(average(&[0; 9]), None);
        let set = BetterChat {
            clear: false,
            ..Default::default()
        };
        let at: Vec<_> = corners(&set, 480, 270)
            .into_iter()
            .map(|(_, at)| at)
            .collect();
        assert_eq!(at, [(468, 246), (457, 246)]);
        for icon in [COPY, DELETE, PICTURE, SEARCH] {
            assert!(icon.iter().all(|row| row.len() == 9));
        }
    }
}
