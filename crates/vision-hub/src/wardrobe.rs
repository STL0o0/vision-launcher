//! The wardrobe page: capes, skins, the skin editor and the capes of the Minecraft account, beside
//! the player wearing them (`crates/vision-wardrobe`).
use crate::{
    canvas::{Align, BODY, CAPTION, LABEL, Rect, SMALL, TITLE_SMALL, inside},
    menus::kit::Turn,
    pick::{self, Picker},
    popups::{Act, Item, Naming, Popup},
    shell::{GUTTER, Hub, Page},
    theme::{MD, SM, XS, fade},
    ui::{Mouse, Request, Sound, Ui, id},
    widgets::{Field, Look, SMALL_H},
};
use std::path::Path;
use vision_config::{Colour, keybind::CTRL};
use vision_hud::photo::{Photo, Ready};
use vision_wardrobe::{
    AccountCape, Ask, WARDROBE, What,
    laby::{Found, Kind, Order},
    skin::{Drawing, LIMBS, Side, Tool},
    with,
};

/// The player's side of the page.
const PANEL: f32 = 290.0;
const GAP: f32 = 14.0;
const COLUMNS: usize = 5;
const CARD_H: f32 = 196.0;

const CAPES: usize = 0;
const SKINS: usize = 1;
const EDITOR: usize = 2;
const ACCOUNT: usize = 3;

/// What is asked for in a menu or a popup.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Wear(What, Option<String>),
    AskRename(What, String),
    AskDelete(What, String),
    Delete(What, String),
    Edit(String),
    AskUpload,
    Upload,
    AskAccountCape(Option<String>, String),
    AccountCape(Option<String>),
    /// Leaves the drawing.
    Leave,
    Take(Found),
    Link(String),
    /// Never shows this one of laby.net's again.
    Hide(String),
}

/// What the page keeps.
pub(crate) struct Closet {
    pub tab: usize,
    /// Whether the cards are laby.net's, of the capes and of the skins.
    online: [bool; 2],
    minecraft_capes: bool,
    order: Order,
    words: String,
    turn: Turn,
    picker: Picker,
    ink: u32,
    recent: Vec<u32>,
    /// One of the limbs, or all of the skin after them.
    limb: usize,
    outer: bool,
    sheet: Option<(u64, Photo)>,
}

impl Default for Closet {
    fn default() -> Self {
        let ink = 0xFF5B_6CFF;
        Self {
            tab: CAPES,
            online: [false; 2],
            minecraft_capes: false,
            order: Order::Trending,
            words: String::new(),
            turn: seen_from(CAPES),
            picker: Picker::new(Colour::new(ink)),
            ink,
            recent: vec![0xFFFF_FFFF, 0xFF1D_1F26, 0xFFD6_A381, 0xFF4A_3121],
            limb: 0,
            outer: false,
            sheet: None,
        }
    }
}

/// A cape is on the back.
fn seen_from(tab: usize) -> Turn {
    let yaw = if matches!(tab, CAPES | ACCOUNT) {
        202.0
    } else {
        18.0
    };
    Turn {
        yaw,
        ..Turn::default()
    }
}

fn bytes(argb: u32) -> [u8; 4] {
    let [a, r, g, b] = argb.to_be_bytes();
    [r, g, b, a]
}

fn wardrobe(what: impl FnOnce(&mut vision_wardrobe::Wardrobe)) {
    _ = with(what);
}

impl Hub {
    pub(crate) fn wardrobe(&mut self, ui: &mut Ui, area: Rect) {
        wardrobe(|w| w.tick());
        for note in with(|w| w.take_notes()).unwrap_or_default() {
            if note.good {
                self.toasts.say(&note.title, &note.text);
            } else {
                ui.mem.sound(Sound::Error);
                self.toasts.warn(&note.title, &note.text);
            }
        }
        let left = area[0] + GUTTER;
        let tabs = [
            ("Capes", None),
            ("Skins", None),
            ("Skin editor", None),
            ("Minecraft account", None),
        ];
        ui.mark("wardrobe tabs", [left - 4.0, area[1] - 4.0, 470.0, 40.0]);
        if let Some(tab) = ui.tabs(id("wardrobe tabs"), (left, area[1]), tabs, self.closet.tab) {
            self.closet_to(ui, tab);
        }
        let panel = [
            area[0] + area[2] - GUTTER - PANEL,
            area[1],
            PANEL,
            area[3] - GUTTER,
        ];
        let page = [left, area[1] + 46.0, panel[0] - 19.0 - left, area[3] - 46.0];
        match self.closet.tab {
            EDITOR => self.drawing_board(ui, page),
            ACCOUNT => self.account_capes(ui, page),
            tab => {
                let what = if tab == SKINS { What::Skin } else { What::Cape };
                self.racks(ui, page, what);
            }
        }
        ui.mark("wardrobe player", panel);
        self.mirror(ui, panel);
    }

    fn closet_to(&mut self, ui: &mut Ui, tab: usize) {
        if (self.closet.tab == CAPES) != (tab == CAPES) || tab == ACCOUNT {
            self.closet.turn = seen_from(tab);
        }
        self.closet.tab = tab;
        self.closet.words.clear();
        ui.mem.leave_edit();
        wardrobe(|w| {
            w.turned();
            // What is on the board shows on the player while it is worked on.
            w.trying |= tab == EDITOR;
        });
    }

    /// A file was dropped on the window. Whether the page took it.
    pub fn dropped(&mut self, file: &Path) -> bool {
        if *self.page() != Page::Wardrobe {
            return false;
        }
        let what = match self.closet.tab {
            SKINS | EDITOR => What::Skin,
            _ => What::Cape,
        };
        self.closet.online[usize::from(what == What::Skin)] = false;
        self.closet.tab = if what == What::Skin { SKINS } else { CAPES };
        wardrobe(|w| w.import(what, file));
        true
    }

    /// The cards of capes or skins, the player's own or laby.net's.
    fn racks(&mut self, ui: &mut Ui, area: Rect, what: What) {
        let [x, y, w, h] = area;
        let i = usize::from(what == What::Skin);
        let labels = match what {
            What::Cape => ["My capes", "laby.net"],
            What::Skin => ["My skins", "laby.net"],
        };
        let online = self.closet.online[i];
        let at = [x, y, 220.0, SMALL_H];
        ui.mark("wardrobe source", at);
        if let Some(to) = ui.segments(id(("rack", i)), at, &labels, usize::from(online), true) {
            self.closet.online[i] = to == 1;
            self.closet.words.clear();
            ui.mem.leave_edit();
            wardrobe(|w| w.turned());
        }
        let list = [x - 6.0, y + 44.0, w + 12.0, h - 44.0];
        if online {
            self.laby(ui, area, list, what);
        } else {
            self.own(ui, area, list, what);
        }
    }

    fn own(&mut self, ui: &mut Ui, [x, y, w, _]: Rect, list: Rect, what: What) {
        let mut right = x + w;
        let mut button = |ui: &mut Ui, name: &str, label: &str, icon: &str, tip: &str| {
            let wide = ui.button_width(label, true);
            right -= wide;
            let rect = [right, y, wide, SMALL_H];
            right -= 8.0;
            let hit = ui.button(
                id(("wardrobe", name)),
                rect,
                label,
                Some(icon),
                Look::Plain,
                true,
            );
            ui.tip(rect, tip);
            hit
        };
        let folder = with(|w| w.folder(what)).unwrap_or_default();
        if button(
            ui,
            "folder",
            "Folder",
            "folder",
            "Put picture files in here",
        ) {
            ui.mem.requests.push(Request::OpenFolder(folder));
        }
        if button(
            ui,
            "paste",
            "Paste",
            "clipboard",
            "A copied picture address or file path",
        ) {
            let text = ui.host.clipboard().get();
            wardrobe(|w| w.paste(what, &text));
        }
        if what == What::Cape
            && button(
                ui,
                "skinmc",
                "SkinMC",
                "external-link",
                "Opens skinmc.net. Drop a cape you download there on this window",
            )
        {
            let site = "https://skinmc.net/capes/custom";
            ui.mem.requests.push(Request::OpenLink(site.into()));
        }
        if what == What::Skin && button(ui, "new", "Draw one", "paintbrush", "Opens the editor") {
            self.closet_to(ui, EDITOR);
        }

        let pieces = with(|w| w.pieces(what).to_vec()).unwrap_or_default();
        if pieces.is_empty() {
            let (icon, text) = match what {
                What::Cape => ("image", "No capes yet."),
                What::Skin => ("person", "No skins yet."),
            };
            ui.empty([list[0], list[1], list[2], list[3] - 60.0], icon, text);
            let mid = (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0);
            let help = match what {
                What::Cape => {
                    "Drop a PNG, JPG, WebP or GIF on this window, or look on laby.net. GIFs move."
                }
                What::Skin => "Drop a skin file on this window, or look on laby.net.",
            };
            ui.text(
                help,
                (mid.0, mid.1 + 14.0),
                SMALL,
                Align::Centre,
                ui.t.muted,
            );
            return;
        }
        let worn = with(|w| w.worn(what).cloned()).flatten();
        ui.scroll(id(("own rack", what)), list, |ui, top| {
            let slot = grid(x, top, w);
            for (i, piece) in pieces.iter().enumerate() {
                let rect = slot(i);
                if !ui.seen(rect) {
                    continue;
                }
                let on = worn.as_ref() == Some(&piece.file);
                let look = with(|w| w.look(what, &piece.file).cloned()).flatten();
                let touch = card(ui, ("own", &piece.file), rect, look, &piece.name, "", on);
                if touch.clicked {
                    let to = (!on).then(|| piece.file.clone());
                    self.wardrobe_act(ui, Do::Wear(what, to));
                }
                if touch.menu {
                    self.popup = Some(Popup::Menu {
                        at: ui.mouse,
                        items: piece_menu(what, &piece.file, on),
                    });
                }
            }
            top + pieces.len().div_ceil(COLUMNS) as f32 * (CARD_H + GAP) + 10.0
        });
    }

    fn laby(&mut self, ui: &mut Ui, [x, y, w, _]: Rect, list: Rect, what: What) {
        if !WARDROBE.get().laby {
            let mid = (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0 - 40.0);
            ui.c.icon("globe", (mid.0, mid.1 - 40.0), 40.0, ui.t.muted);
            ui.text(
                "Search laby.net?",
                mid,
                TITLE_SMALL,
                Align::Centre,
                ui.t.text,
            );
            for (i, line) in [
                "While this page is open, Vision asks laby.net for pictures and what you search for.",
                "The site sees your internet address, as any site you visit does.",
            ]
            .iter()
            .enumerate()
            {
                let at = (mid.0, mid.1 + 28.0 + i as f32 * 19.0);
                ui.text(line, at, BODY, Align::Centre, ui.t.muted);
            }
            let rect = [mid.0 - 70.0, mid.1 + 70.0, 140.0, 36.0];
            if ui.button(id("laby on"), rect, "Turn it on", None, Look::Primary, true) {
                WARDROBE.change(|s| s.laby = true);
            }
            return;
        }
        let closet = &mut self.closet;
        let mut left = x + 232.0;
        if what == What::Cape {
            let picked = usize::from(closet.minecraft_capes);
            let rect = [left, y, 160.0, SMALL_H];
            let to = ui.segments(
                id("laby kind"),
                rect,
                &["LabyMod", "Minecraft"],
                picked,
                true,
            );
            if let Some(to) = to {
                closet.minecraft_capes = to == 1;
            }
            left += 172.0;
        }
        let orders = [Order::Trending, Order::MostUsed, Order::Latest];
        let at = orders.iter().position(|o| *o == closet.order).unwrap_or(0);
        let rect = [x + w - 210.0, y, 210.0, SMALL_H];
        let labels = ["Trending", "Popular", "New"];
        if let Some(to) = ui.segments(id("laby order"), rect, &labels, at, true) {
            closet.order = orders[to];
        }
        let field = [left, y, rect[0] - 12.0 - left, SMALL_H];
        ui.mark("wardrobe search", field);
        let look = Field {
            icon: Some("search"),
            stays: true,
            ..Field::default()
        };
        let (out, text) = ui.field(id("laby words"), field, &closet.words, "Search", look, true);
        if out.changed {
            closet.words = text;
        }
        if out.left {
            closet.words.clear();
        }
        let kind = match (what, closet.minecraft_capes) {
            (What::Skin, _) => Kind::Skin,
            (_, true) => Kind::Cape,
            _ => Kind::Cloak,
        };
        let rack = id(("laby rack", what));
        let (order, words) = (closet.order, closet.words.clone());
        let Some((found, more, failed, busy)) = with(|w| {
            if w.search.look(kind, order, &words) {
                w.turned();
                ui.mem.scroll_to(rack, 0.0);
            }
            let s = &w.search;
            (s.found.clone(), s.more, s.failed, s.is_busy())
        }) else {
            return;
        };
        let foot = 22.0;
        let list = [list[0], list[1], list[2], list[3] - foot];
        let under = (x, list[1] + list[3] + foot / 2.0 + 1.0);
        let credit = "From laby.net. Click one to wear it, right click to hide it or see its page.";
        ui.text(credit, under, CAPTION, Align::Left, ui.t.muted);
        if with(|w| w.is_getting()).unwrap_or(false) {
            let at = (x + w, under.1);
            ui.text("Getting it…", at, CAPTION, Align::Right, ui.t.accent);
        }
        if found.is_empty() {
            let (icon, text) = if failed {
                ("warning", "laby.net did not answer. Try again in a moment.")
            } else if busy {
                ("clock", "Looking…")
            } else {
                (
                    "search",
                    "Nothing found. Try another word, like “wolf” or “galaxy”.",
                )
            };
            ui.empty(list, icon, text);
            if failed {
                let mid = (list[0] + list[2] / 2.0, list[1] + list[3] / 2.0);
                let rect = [mid.0 - 60.0, mid.1 + 44.0, 120.0, SMALL_H];
                let again = Some("refresh");
                if ui.button(
                    id("laby again"),
                    rect,
                    "Try again",
                    again,
                    Look::Plain,
                    true,
                ) {
                    wardrobe(|w| w.search.next());
                }
            }
            return;
        }
        ui.scroll(rack, list, |ui, top| {
            let slot = grid(x, top, w);
            for (i, one) in found.iter().enumerate() {
                let rect = slot(i);
                if !ui.seen(rect) {
                    continue;
                }
                let look = with(|w| w.look_at(one).cloned()).flatten();
                let has = with(|w| w.has(one)).unwrap_or(false);
                let uses = format!("{} wear it", one.uses);
                let touch = card(ui, ("laby", &one.hash), rect, look, &one.name, &uses, has);
                if touch.clicked {
                    self.wardrobe_act(ui, Do::Take(one.clone()));
                }
                if touch.menu {
                    self.popup = Some(Popup::Menu {
                        at: ui.mouse,
                        items: vec![
                            Item::new("tick", "Wear it", Act::Wardrobe(Do::Take(one.clone()))),
                            Item::new(
                                "external-link",
                                "Open on laby.net",
                                Act::Wardrobe(Do::Link(one.page())),
                            ),
                            Item::new(
                                "eye-off",
                                "Never show this one",
                                Act::Wardrobe(Do::Hide(one.hash.clone())),
                            ),
                        ],
                    });
                }
            }
            let end = top + found.len().div_ceil(COLUMNS) as f32 * (CARD_H + GAP);
            let last = [x, end, w, 40.0];
            // More come when the end is in sight.
            if more && !busy && ui.seen(last) {
                wardrobe(|w| w.search.next());
            }
            if more || busy {
                let mid = (x + w / 2.0, end + 16.0);
                ui.text("Looking for more…", mid, SMALL, Align::Centre, ui.t.muted);
            }
            end + 40.0
        });
    }

    /// The capes the Minecraft account has.
    fn account_capes(&mut self, ui: &mut Ui, [x, y, w, h]: Rect) {
        wardrobe(|w| w.ask_capes());
        let account = with(|w| w.account.clone()).unwrap_or_default();
        let list = [x - 6.0, y + 44.0, w + 12.0, h - 44.0];
        ui.text(
            "The capes Mojang gave your account. Everybody sees the one you show.",
            (x, y + 16.0),
            BODY,
            Align::Left,
            ui.t.muted,
        );
        if !account.there {
            ui.empty(list, "person", "Nobody is signed in.");
            return;
        }
        let Some(capes) = account.capes else {
            ui.empty(list, "clock", "Asking Minecraft…");
            return;
        };
        if capes.is_empty() {
            ui.empty(list, "image", "This account has no capes.");
            return;
        }
        let none = AccountCape {
            id: String::new(),
            name: "No cape".into(),
            url: String::new(),
            active: capes.iter().all(|c| !c.active),
        };
        ui.scroll(id("account rack"), list, |ui, top| {
            let slot = grid(x, top, w);
            for (i, cape) in std::iter::once(&none).chain(&capes).enumerate() {
                let look = if cape.id.is_empty() {
                    None
                } else {
                    with(|w| w.look_at_own(cape).cloned()).flatten()
                };
                let (of, rect) = (("account", &cape.id), slot(i));
                let touch = if cape.id.is_empty() {
                    card(ui, of, rect, Some(None), &cape.name, "", cape.active)
                } else {
                    card(ui, of, rect, look, &cape.name, "", cape.active)
                };
                if touch.clicked && !cape.active && !account.busy {
                    let which = (!cape.id.is_empty()).then(|| cape.id.clone());
                    self.wardrobe_act(ui, Do::AskAccountCape(which, cape.name.clone()));
                }
            }
            top + (capes.len() + 1).div_ceil(COLUMNS) as f32 * (CARD_H + GAP) + 10.0
        });
    }

    /// The player, with what is worn and what to do with it.
    fn mirror(&mut self, ui: &mut Ui, panel: Rect) {
        let [x, y, w, h] = panel;
        ui.c.rect(panel, MD, ui.t.card);
        ui.c.border(panel, MD, ui.t.border);
        let mid = x + w / 2.0;
        let floor = y + 400.0;
        ui.c.glow((mid, y + 230.0), 170.0, fade(ui.t.accent, 0.16));
        let stage = [x + 1.0, y + 1.0, w - 2.0, 430.0];
        let mut turn = self.closet.turn;
        let lift = turn.drag(ui, stage);
        self.closet.turn = turn;
        let there = ui.player((mid, floor), 172.0, &turn, lift);
        if !there {
            let text = "Join a world to see yourself.";
            ui.text(text, (mid, y + 220.0), BODY, Align::Centre, ui.t.muted);
        } else {
            ui.text(
                "Drag to turn",
                (mid, y + 22.0),
                CAPTION,
                Align::Centre,
                ui.t.muted,
            );
        }
        let set = WARDROBE.get();
        let (cape, skin, drawing, account) = with(|w| {
            (
                w.worn(What::Cape).cloned(),
                w.worn(What::Skin).cloned(),
                w.drawing.is_some(),
                w.account.clone(),
            )
        })
        .unwrap_or_default();
        let row = |i: f32| [x + 16.0, y + h - 16.0 - 34.0 - i * 40.0, w - 32.0, 34.0];
        let half = |rect: Rect, i: f32| {
            let each = (rect[2] - 8.0) / 2.0;
            [rect[0] + i * (each + 8.0), rect[1], each, rect[3]]
        };
        if !set.enabled {
            let look = Look::Primary;
            if ui.button(
                id("wear all"),
                row(0.0),
                "Wear what I picked",
                None,
                look,
                true,
            ) {
                WARDROBE.change(|s| s.enabled = true);
            }
            return;
        }
        let name = |file: &Option<String>| {
            let file = file.as_deref()?;
            Some(file.rsplit_once('.').map_or(file, |f| f.0).to_owned())
        };
        let line = |ui: &mut Ui, text: &str, i: f32| {
            let at = (x + 16.0, row(i)[1] + 17.0);
            ui.text_in(text, at, w - 32.0, SMALL, ui.t.muted);
        };
        let send = if account.busy {
            "Asking Minecraft…"
        } else {
            "Upload to my account"
        };
        match self.closet.tab {
            CAPES => {
                let text = match name(&cape) {
                    Some(name) => format!("Cape: {name}"),
                    None => "Your account's own cape".into(),
                };
                line(ui, &text, 2.0);
                line(ui, "Only you see capes from here.", 1.4);
                let off = "Take it off";
                if ui.button(
                    id("cape off"),
                    row(0.0),
                    off,
                    None,
                    Look::Plain,
                    cape.is_some(),
                ) {
                    self.wardrobe_act(ui, Do::Wear(What::Cape, None));
                }
            }
            SKINS => {
                let text = match name(&skin) {
                    Some(name) => format!("Skin: {name}"),
                    None => "Your account's own skin".into(),
                };
                line(ui, &text, 2.4);
                let rect = row(1.0);
                let can = skin.is_some() && account.there && !account.busy;
                if ui.button(id("upload"), rect, send, Some("upload"), Look::Primary, can) {
                    self.wardrobe_act(ui, Do::AskUpload);
                }
                ui.tip(rect, "Until then only you see it");
                let pick = skin.is_some();
                if ui.button(
                    id("edit"),
                    half(row(0.0), 0.0),
                    "Edit",
                    None,
                    Look::Plain,
                    pick,
                ) && let Some(file) = skin.clone()
                {
                    self.wardrobe_act(ui, Do::Edit(file));
                }
                let off = half(row(0.0), 1.0);
                if ui.button(id("skin off"), off, "Take it off", None, Look::Plain, pick) {
                    self.wardrobe_act(ui, Do::Wear(What::Skin, None));
                }
            }
            EDITOR if drawing => {
                self.drawing_panel(ui, row(3.0), row(2.0), row(1.0), row(0.0), send, &account)
            }
            EDITOR => line(ui, "You see every line on yourself at once.", 0.0),
            _ => {
                let on = account.capes.iter().flatten().find(|c| c.active);
                let text = match on {
                    Some(cape) => format!("Everybody sees: {}", cape.name),
                    None => "Your account shows no cape.".into(),
                };
                line(ui, &text, 0.6);
                if cape.is_some() {
                    line(ui, "You see your own cape instead.", 0.0);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn drawing_panel(
        &mut self,
        ui: &mut Ui,
        naming: Rect,
        body: Rect,
        save: Rect,
        last: Rect,
        send: &str,
        account: &vision_wardrobe::Account,
    ) {
        let half = |rect: Rect, i: f32| {
            let each = (rect[2] - 8.0) / 2.0;
            [rect[0] + i * (each + 8.0), rect[1], each, rect[3]]
        };
        let Some((name, slim, saved)) = with(|w| {
            let d = w.drawing.as_ref()?;
            Some((d.name.clone(), d.slim(), d.saved))
        })
        .flatten() else {
            return;
        };
        let look = Field {
            icon: Some("text-input"),
            ..Field::default()
        };
        let (out, text) = ui.field(id("skin name"), naming, &name, "Name", look, true);
        if out.changed {
            wardrobe(|w| {
                if let Some(d) = &mut w.drawing {
                    d.name = text;
                    d.saved = false;
                }
            });
        }
        let arms = ["Wide arms", "Slim arms"];
        if let Some(to) = ui.segments(id("arms"), body, &arms, usize::from(slim), true) {
            draw(|d| d.set_slim(to == 1));
        }
        let label = if saved { "Saved" } else { "Save and wear" };
        if ui.button(
            id("save skin"),
            half(save, 0.0),
            label,
            None,
            Look::Primary,
            !saved,
        ) {
            wardrobe(|w| _ = w.save_drawing());
        }
        if ui.button(
            id("leave skin"),
            half(save, 1.0),
            "Close",
            None,
            Look::Plain,
            true,
        ) {
            if saved {
                self.wardrobe_act(ui, Do::Leave);
            } else {
                self.confirm = Some(Popup::Ask {
                    title: "Close the drawing?".into(),
                    text: "What you drew since you last saved it is lost.".into(),
                    button: "Close it",
                    act: Act::Wardrobe(Do::Leave),
                });
            }
        }
        let can = account.there && !account.busy;
        if ui.button(id("upload"), last, send, Some("upload"), Look::Plain, can) {
            self.wardrobe_act(ui, Do::AskUpload);
        }
    }

    /// The skin editor.
    fn drawing_board(&mut self, ui: &mut Ui, area: Rect) {
        let [x, y, w, h] = area;
        let Some((tool, brush, mirrored, undo, redo, version)) = with(|w| {
            let d = w.drawing.as_ref()?;
            let can = (d.can_undo(), d.can_redo());
            Some((d.tool, d.brush, d.mirrored, can.0, can.1, d.version))
        })
        .flatten() else {
            self.start_drawing(ui, area);
            return;
        };
        // The tools.
        const TOOLS: [(Tool, &str); 6] = [
            (Tool::Pencil, "Pencil"),
            (Tool::Eraser, "Eraser"),
            (Tool::Fill, "Fill"),
            (Tool::Picker, "Pick"),
            (Tool::Darker, "Darker"),
            (Tool::Lighter, "Lighter"),
        ];
        let at = TOOLS.iter().position(|t| t.0 == tool).unwrap_or(0);
        let rect = [x, y, 420.0, SMALL_H];
        ui.mark("skin tools", [x, y, w, SMALL_H]);
        if let Some(to) = ui.segments(id("tool"), rect, &TOOLS.map(|t| t.1), at, true) {
            draw(|d| d.tool = TOOLS[to].0);
        }
        let sizes = ["1", "2", "3", "4"];
        let rect = [x + 432.0, y, 112.0, SMALL_H];
        if let Some(to) = ui.segments(id("brush"), rect, &sizes, brush as usize - 1, true) {
            draw(|d| d.brush = to as u32 + 1);
        }
        ui.tip(rect, "How big the brush is");
        let mid = y + SMALL_H / 2.0;
        ui.text("Mirror", (x + 558.0, mid), SMALL, Align::Left, ui.t.muted);
        if let Some(on) = ui.switch(id("mirror"), (x + 604.0, y + 5.5), mirrored, true) {
            draw(|d| d.mirrored = on);
        }
        let button = |i: f32| [x + w - 32.0 - i * 36.0, y, 32.0, SMALL_H];
        let again = ui.take_key("key.keyboard.y", CTRL);
        if ui.icon_button(id("redo"), button(0.0), "redo", 18.0, "Redo", redo) || again {
            draw(Drawing::redo);
        }
        let back = ui.take_key("key.keyboard.z", CTRL);
        if ui.icon_button(id("undo"), button(1.0), "undo", 18.0, "Undo", undo) || back {
            draw(Drawing::undo);
        }

        // What is drawn on.
        let y = y + 44.0;
        let mut limbs = LIMBS.map(|l| l.label()).to_vec();
        limbs.push("All");
        let rect = [x, y, 520.0, SMALL_H];
        if let Some(to) = ui.segments(id("limb"), rect, &limbs, self.closet.limb, true) {
            self.closet.limb = to;
        }
        let rect = [x + 532.0, y, w - 532.0, SMALL_H];
        let layers = ["Body", "Clothes"];
        let whole = self.closet.limb == LIMBS.len();
        let on = usize::from(self.closet.outer);
        ui.mark("skin layer", rect);
        if let Some(to) = ui.segments(id("layer"), rect, &layers, on, !whole) {
            self.closet.outer = to == 1;
        }

        let y = y + 48.0;
        let colours = [x + w - pick::WIDTH, y, pick::WIDTH, h - 92.0];
        let canvas = [x, y, colours[0] - 14.0 - x, h - 92.0 - GUTTER];
        ui.mark("skin canvas", canvas);
        self.skin_sheet(ui, canvas, version);
        self.colours(ui, colours);
    }

    fn start_drawing(&mut self, ui: &mut Ui, [x, y, w, h]: Rect) {
        let mid = (x + w / 2.0, y + h / 2.0 - 60.0);
        ui.c.icon("paintbrush", (mid.0, mid.1 - 74.0), 40.0, ui.t.muted);
        ui.text(
            "Draw a skin",
            (mid.0, mid.1 - 30.0),
            TITLE_SMALL,
            Align::Centre,
            ui.t.text,
        );
        let text = "It is on you while you draw, in the world too. Pick where to start:";
        ui.text(text, (mid.0, mid.1 - 4.0), BODY, Align::Centre, ui.t.muted);
        let own = with(|w| w.own.clone()).flatten();
        let worn = with(|w| w.worn(What::Skin).cloned()).flatten();
        let row = |i: f32| [mid.0 - 130.0, mid.1 + 26.0 + i * 44.0, 260.0, 36.0];
        let ready = worn.is_some();
        let label = "The skin I wear from here";
        if ui.button(id("draw worn"), row(0.0), label, None, Look::Plain, ready)
            && let Some(file) = worn
        {
            self.wardrobe_act(ui, Do::Edit(file));
        }
        let label = "My account's skin";
        if ui.button(
            id("draw own"),
            row(1.0),
            label,
            None,
            Look::Primary,
            own.is_some(),
        ) && let Some((px, slim)) = own
        {
            wardrobe(|w| w.draw("My skin", px.to_vec(), slim));
        }
        for (i, (label, slim)) in [("Plain, wide", false), ("Plain, slim", true)]
            .into_iter()
            .enumerate()
        {
            let r = row(2.0);
            let rect = [r[0] + i as f32 * 134.0, r[1], 126.0, r[3]];
            if ui.button(id(("draw plain", i)), rect, label, None, Look::Plain, true) {
                let plain = Drawing::plain(slim);
                wardrobe(|w| w.draw("My skin", plain.pixels().to_vec(), slim));
            }
        }
    }

    fn skin_sheet(&mut self, ui: &mut Ui, area: Rect, version: u64) {
        ui.c.rect(area, MD, ui.t.card);
        ui.c.border(area, MD, ui.t.border);
        let closet = &mut self.closet;
        let Some((px, slim)) = with(|w| {
            let d = w.drawing.as_ref()?;
            let old = closet.sheet.as_ref().is_some_and(|(of, _)| *of == version);
            Some(((!old).then(|| d.pixels().to_vec()), d.slim()))
        })
        .flatten() else {
            return;
        };
        if let Some(px) = px {
            let ready = Ready {
                smooth: false,
                ..Ready::default()
            };
            closet.sheet = Photo::new(64, 64, px, ready).map(|photo| (version, photo));
        }
        let Some((_, photo)) = &closet.sheet else {
            return;
        };
        let limb = LIMBS.get(closet.limb).copied();
        let part = limb.map_or([0, 0, 64, 64], |l| l.sheet(closet.outer, slim));
        let faces: Vec<_> = match limb {
            Some(limb) => limb.faces(closet.outer, slim).to_vec(),
            None => LIMBS
                .iter()
                .flat_map(|l| [l.faces(false, slim), l.faces(true, slim)])
                .flatten()
                .collect(),
        };
        let [pu, pv, pw, ph] = part.map(|v| v as f32);
        let room = (area[2] - 28.0, area[3] - 44.0);
        let texel = (room.0 / pw).min(room.1 / ph).floor().max(1.0);
        let left = (area[0] + (area[2] - pw * texel) / 2.0).round();
        let top = (area[1] + 8.0 + (area[3] - 24.0 - ph * texel) / 2.0).round();
        let place = |u: u32, v: u32, w: u32, h: u32| {
            [
                left + (u as f32 - pu) * texel,
                top + (v as f32 - pv) * texel,
                w as f32 * texel,
                h as f32 * texel,
            ]
        };
        for f in &faces {
            // Squares behind what is see-through.
            let rect = place(f.x, f.y, f.w, f.h);
            ui.c.rect(rect, 0.0, 0xFF3A_3E4B);
            for (u, v) in (f.y..f.y + f.h).flat_map(|v| (f.x..f.x + f.w).map(move |u| (u, v))) {
                if (u + v) % 2 == 0 {
                    ui.c.rect(place(u, v, 1, 1), 0.0, 0xFF4A_4F5E);
                }
            }
            let uv = [f.x, f.y, f.w, f.h].map(|v| v as f32 / 64.0);
            ui.c.photo(photo, uv, rect, 0xFFFF_FFFF);
        }
        if texel >= 9.0 {
            for f in &faces {
                let [x, y, w, h] = place(f.x, f.y, f.w, f.h);
                for i in 1..f.w {
                    ui.c.rect([x + i as f32 * texel, y, 1.0, h], 0.0, 0x2600_0000);
                }
                for i in 1..f.h {
                    ui.c.rect([x, y + i as f32 * texel, w, 1.0], 0.0, 0x2600_0000);
                }
            }
        }
        for f in &faces {
            let rect = place(f.x, f.y, f.w, f.h);
            ui.c.outline(rect, 0.0, 1.0, fade(ui.t.text, 0.55));
            if limb.is_some() {
                let name = match f.side {
                    Side::Right => "Right",
                    Side::Front => "Front",
                    Side::Left => "Left",
                    Side::Back => "Back",
                    Side::Top => "Top",
                    Side::Bottom => "Below",
                };
                let y = match f.side {
                    Side::Top | Side::Bottom => rect[1] - 9.0,
                    _ => rect[1] + rect[3] + 9.0,
                };
                let at = (rect[0] + rect[2] / 2.0, y);
                ui.text(name, at, CAPTION, Align::Centre, ui.t.muted);
            }
        }

        let whole = [left, top, pw * texel, ph * texel];
        let over = |at: (f32, f32)| {
            let (u, v) = (pu + (at.0 - left) / texel, pv + (at.1 - top) / texel);
            let (u, v) = (u.floor().max(0.0) as u32, v.floor().max(0.0) as u32);
            faces.iter().find(|f| f.holds(u, v)).map(|_| (u, v))
        };
        let mouse = ui.over(whole).then_some(ui.mouse);
        if let Some((u, v)) = mouse.and_then(over) {
            ui.c.outline(place(u, v, 1, 1), 0.0, 2.0, 0xFFFF_FFFF);
            if ui.pressed(Mouse::Right) {
                let ink = with(|w| w.drawing.as_ref().map(|d| d.ink(u, v))).flatten();
                if let Some([r, g, b, a]) = ink
                    && a > 0
                {
                    closet.ink = u32::from_be_bytes([255, r, g, b]);
                }
            }
        }
        let from = ui.mem.held_at;
        let start = ui.pressed(Mouse::Left);
        if let Some(to) = ui.drag(id("skin canvas"), whole) {
            // Every pixel between the last frame and this one.
            let last = if start { to } else { ui.mem.last_mouse };
            let steps = ((to.0 - last.0).hypot(to.1 - last.1) / texel * 2.0)
                .ceil()
                .max(1.0) as u32;
            let inside = inside(whole, from);
            let ink = closet.ink;
            let mut picked = None;
            for i in 1..=steps {
                let t = i as f32 / steps as f32;
                let at = (last.0 + (to.0 - last.0) * t, last.1 + (to.1 - last.1) * t);
                if let Some((u, v)) = over(at).filter(|_| inside || start) {
                    draw(|d| picked = d.work(u, v, bytes(ink), start && i == 1).or(picked));
                }
            }
            if let Some([r, g, b, _]) = picked {
                closet.ink = u32::from_be_bytes([255, r, g, b]);
            } else if start && !closet.recent.contains(&ink) {
                closet.recent.insert(0, ink);
                closet.recent.truncate(16);
            }
        } else {
            draw(Drawing::let_go);
        }
    }

    fn colours(&mut self, ui: &mut Ui, rect: Rect) {
        let colour = Colour::new(self.closet.ink);
        let high = pick::plain_height();
        let sheet = [rect[0], rect[1], rect[2], high + 118.0];
        ui.c.rect(sheet, MD, ui.t.card);
        ui.c.border(sheet, MD, ui.t.border);
        let picker = &mut self.closet.picker;
        if let Some(new) = pick::plain(ui, picker, (rect[0], rect[1]), colour) {
            self.closet.ink = new.argb | 0xFF00_0000;
        }
        let y = rect[1] + high;
        ui.text(
            "Last used",
            (rect[0] + 16.0, y + 6.0),
            CAPTION,
            Align::Left,
            ui.t.muted,
        );
        let mut to = None;
        for (i, ink) in self.closet.recent.iter().enumerate() {
            let (col, row) = ((i % 8) as f32, (i / 8) as f32);
            let cell = [
                rect[0] + 16.0 + col * 33.0,
                y + 20.0 + row * 33.0,
                27.0,
                27.0,
            ];
            pick::swatch(ui, cell, Colour::new(*ink));
            if *ink == self.closet.ink {
                ui.c.outline(
                    [cell[0] - 2.0, cell[1] - 2.0, 31.0, 31.0],
                    XS,
                    2.0,
                    ui.t.accent,
                );
            }
            if ui.touch(id(("recent", i)), cell).clicked {
                to = Some(*ink);
            }
        }
        if let Some(ink) = to {
            self.closet.ink = ink;
        }
        let (w, y) = (rect[2], sheet[1] + sheet[3] + 10.0);
        let hint = "Right click takes the colour under the mouse.";
        ui.text(
            hint,
            (rect[0] + 2.0, y + 6.0),
            CAPTION,
            Align::Left,
            ui.t.muted,
        );
        let clear = [rect[0], y + 20.0, w, SMALL_H];
        if ui.button(
            id("no clothes"),
            clear,
            "Clear the clothes layer",
            None,
            Look::Plain,
            true,
        ) {
            draw(Drawing::clear_outer);
        }
    }

    pub(crate) fn wardrobe_act(&mut self, ui: &mut Ui, what: Do) {
        match what {
            Do::Wear(what, file) => {
                ui.mem.sound(if file.is_some() {
                    Sound::On
                } else {
                    Sound::Off
                });
                wardrobe(|w| w.wear(what, file.as_deref()));
            }
            Do::AskRename(what, file) => {
                let name = file.rsplit_once('.').map_or(file.as_str(), |f| f.0);
                self.popup = Some(Popup::Name {
                    title: "Rename",
                    button: "Rename",
                    text: name.into(),
                    error: None,
                    of: Naming::Piece(what, file),
                });
            }
            Do::AskDelete(what, file) => {
                self.confirm = Some(Popup::Ask {
                    title: "Delete it?".into(),
                    text: format!("The file “{file}” is deleted from your wardrobe."),
                    button: "Delete",
                    act: Act::Wardrobe(Do::Delete(what, file)),
                });
            }
            Do::Delete(what, file) => wardrobe(|w| w.delete(what, &file)),
            Do::Edit(file) => {
                let open = with(|w| w.open_skin(&file)).flatten();
                match open {
                    Some((px, slim)) => {
                        let name = file.trim_end_matches(".png").to_owned();
                        wardrobe(|w| w.draw(&name, px, slim));
                        self.closet_to(ui, EDITOR);
                    }
                    None => self
                        .toasts
                        .warn("Could not open it", "The file can't be read."),
                }
            }
            Do::AskUpload => {
                self.confirm = Some(Popup::Ask {
                    title: "Upload this skin?".into(),
                    text: "It takes the place of the skin on your Minecraft account, for everybody to see. Players on a server see it once you join again.".into(),
                    button: "Upload",
                    act: Act::Wardrobe(Do::Upload),
                });
            }
            Do::Upload => {
                let editing = self.closet.tab == EDITOR;
                wardrobe(|w| {
                    let skin = match (&w.drawing, w.worn(What::Skin).cloned()) {
                        (Some(d), _) if editing => Some((d.png(), d.slim())),
                        (_, Some(file)) => w
                            .open_skin(&file)
                            .map(|(px, slim)| (vision_wardrobe::png_of(64, 64, &px), slim)),
                        _ => None,
                    };
                    if let Some((png, slim)) = skin {
                        w.ask(Ask::Skin { png, slim });
                    }
                });
            }
            Do::AskAccountCape(which, name) => {
                let text = match which {
                    Some(_) => format!("Your Minecraft account shows “{name}” to everybody."),
                    None => "Your Minecraft account shows no cape. You keep all of them.".into(),
                };
                self.confirm = Some(Popup::Ask {
                    title: "Change your account's cape?".into(),
                    text,
                    button: "Change",
                    act: Act::Wardrobe(Do::AccountCape(which)),
                });
            }
            Do::AccountCape(which) => wardrobe(|w| w.ask(Ask::Cape(which))),
            Do::Leave => wardrobe(|w| w.drawing = None),
            Do::Take(found) => {
                ui.mem.sound(Sound::Click);
                wardrobe(|w| w.take(&found));
            }
            Do::Hide(hash) => wardrobe(|w| w.search.hide(&hash)),
            Do::Link(page) => ui.mem.requests.push(Request::OpenLink(page)),
        }
    }
}

fn draw(what: impl FnOnce(&mut Drawing)) {
    wardrobe(|w| {
        if let Some(d) = &mut w.drawing {
            what(d);
        }
    });
}

fn piece_menu(what: What, file: &str, on: bool) -> Vec<Item> {
    let act = Act::Wardrobe;
    let wear = if on {
        Item::new("close", "Take it off", act(Do::Wear(what, None)))
    } else {
        Item::new("tick", "Wear it", act(Do::Wear(what, Some(file.into()))))
    };
    let mut items = vec![wear];
    if what == What::Skin {
        items.push(Item::new("paintbrush", "Edit", act(Do::Edit(file.into()))));
    }
    items.push(Item::new(
        "text-input",
        "Rename…",
        act(Do::AskRename(what, file.into())),
    ));
    items.push(Item::new(
        "trash",
        "Delete…",
        act(Do::AskDelete(what, file.into())),
    ));
    items
}

/// Where the card `i` is.
fn grid(x: f32, top: f32, w: f32) -> impl Fn(usize) -> Rect {
    let each = (w - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
    move |i| {
        let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
        [
            x + col * (each + GAP),
            top + 2.0 + row * (CARD_H + GAP),
            each,
            CARD_H,
        ]
    }
}

/// One cape or skin. `look` is None while it is on its way and `Some(None)` without a picture.
fn card(
    ui: &mut Ui,
    of: (&str, &String),
    rect: Rect,
    look: Option<Option<vision_wardrobe::Look>>,
    name: &str,
    under: &str,
    on: bool,
) -> crate::ui::Touch {
    let of = id(("piece", of));
    let [x, y, w, h] = rect;
    let touch = ui.touch(of, rect);
    let lit = ui.flag(id((of, "lit")), touch.over);
    let on = ui.flag(id((of, "on")), on);
    ui.c.rect(rect, MD, ui.t.card);
    ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * lit));
    let line = crate::canvas::blend(ui.t.border, ui.t.accent, on);
    ui.c.border(rect, MD, line);
    let foot = if under.is_empty() { 30.0 } else { 42.0 };
    let mid = (x + w / 2.0, y + (h - foot) / 2.0 + 3.0);
    ui.c.glow(mid, 60.0, fade(ui.t.accent, 0.22 * on.max(lit * 0.6)));
    match &look {
        Some(Some(look)) => {
            // Moving ones move while they are looked at, and the one that is worn.
            let moves = ui.motion && (touch.over || on > 0.5);
            let photo = look.at(if moves { ui.now } else { 0.0 });
            let (pw, ph) = (photo.width as f32, photo.height as f32);
            let scale = ((h - foot - 18.0) / ph).min((w - 30.0) / pw);
            let (dw, dh) = (pw * scale, ph * scale);
            let at = [mid.0 - dw / 2.0, mid.1 - dh / 2.0, dw, dh];
            ui.c.photo(photo, [0.0, 0.0, 1.0, 1.0], at, 0xFFFF_FFFF);
            if look.photos.len() > 1 {
                let badge = [x + 8.0, y + 8.0, 42.0, 18.0];
                ui.c.rect(badge, SM, fade(ui.t.accent, 0.9));
                let at = (badge[0] + 21.0, badge[1] + 9.0);
                ui.text("Moves", at, CAPTION, Align::Centre, ui.t.on_accent);
            }
        }
        Some(None) => ui.c.icon("x-circle", mid, 30.0, fade(ui.t.muted, 0.6)),
        None => {
            let beat = if ui.motion {
                (ui.now * 4.0).sin() as f32 * 0.5 + 0.5
            } else {
                0.5
            };
            let at = [mid.0 - 30.0, mid.1 - 48.0, 60.0, 96.0];
            ui.c.rect(at, SM, fade(ui.t.text, 0.05 + 0.05 * beat));
        }
    }
    if on > 0.0 {
        let at = (x + w - 16.0, y + 16.0);
        ui.c.circle(at, 9.0, fade(ui.t.accent, on));
        ui.c.icon("tick", at, 11.0, fade(ui.t.on_accent, on));
    }
    let at = |down: f32| (x + w / 2.0, y + h - down);
    let words = ui.c.fit(name, w - 20.0, LABEL);
    let first = if under.is_empty() { 16.0 } else { 28.0 };
    ui.text(&words, at(first), LABEL, Align::Centre, ui.t.text);
    if !under.is_empty() {
        ui.text(under, at(12.0), CAPTION, Align::Centre, ui.t.muted);
    }
    touch
}
