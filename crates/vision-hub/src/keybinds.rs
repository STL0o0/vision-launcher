//! Every bind in one place: the keyboard with what is on it, then a list by mod.
use crate::{
    canvas::{Align, BODY, CAPTION, HEADING, LABEL, Rect, SMALL, Type, blend},
    options::Target,
    popups::Popup,
    prefs::{Keys, PREFS, flip},
    shell::{GUTTER, Hub, KeysFor},
    theme::{MD, XS, fade},
    ui::{SLOW, Sound, Ui, id},
    widgets::Look,
};
use vision_config::{Keybind, Kind, Module, Value, option::Cell};

/// One bind of a mod or of the game.
#[derive(Clone)]
pub struct Bind {
    pub of: KeysFor,
    pub title: String,
    pub about: String,
    pub group: String,
    pub icon: &'static str,
    pub bind: Keybind,
    pub is_default: bool,
}

/// Every bind there is, the mods' first.
pub fn all(ui: &Ui) -> Vec<Bind> {
    let mut out = Vec::new();
    let own: &'static dyn Module = &PREFS;
    let others = ui.modules.iter().copied().filter(|m| m.id() != own.id());
    for m in std::iter::once(own).chain(others) {
        for o in m.options() {
            if let Kind::Rows(cells, _) = o.kind {
                rows(&mut out, m, o.key, cells);
            }
            if !matches!(o.kind, Kind::Keys) || o.internal {
                continue;
            }
            out.push(Bind {
                of: KeysFor::Option(Target::new(m, o.key)),
                title: o.title.into(),
                about: o.about.into(),
                group: m.about().name.into(),
                icon: crate::mods::icon(m),
                bind: m
                    .value(o.key)
                    .and_then(|v| v.as_keys().cloned())
                    .unwrap_or_default(),
                is_default: m.is_default(o.key),
            });
        }
    }
    out.extend(ui.host.game_keys().into_iter().map(|k| Bind {
        of: KeysFor::Game(k.id),
        title: k.title,
        about: String::new(),
        group: k.group,
        icon: "keyboard",
        bind: k.bind,
        is_default: k.is_default,
    }));
    out
}

/// The binds in the rows of an option, by the text beside them.
fn rows(out: &mut Vec<Bind>, m: &'static dyn Module, key: &'static str, cells: &[Cell]) {
    let list = m.value(key);
    let list = list.as_ref().and_then(Value::as_list).unwrap_or_default();
    let text = cells.iter().position(|c| matches!(c, Cell::Text(_)));
    for (i, row) in list.iter().enumerate() {
        let row = row.as_list().unwrap_or_default();
        let named = text.and_then(|at| row.get(at)?.as_text());
        let title: String = named.unwrap_or_default().chars().take(40).collect();
        for (part, bind) in row.iter().enumerate() {
            let Some(bind) = bind.as_keys() else { continue };
            out.push(Bind {
                of: KeysFor::Option(Target::new(m, key).at(i).part(part)),
                title: if title.is_empty() {
                    "Untitled".into()
                } else {
                    title.clone()
                },
                about: String::new(),
                group: m.about().name.into(),
                icon: crate::mods::icon(m),
                bind: bind.clone(),
                is_default: !bind.is_bound(),
            });
        }
    }
}

/// Binds `of`, or puts back its default for `None`.
pub fn bind(ui: &mut Ui, of: &KeysFor, to: Option<Keybind>) {
    match (of, to) {
        (KeysFor::Option(t), Some(bind)) => _ = t.set(Value::Keys(bind)),
        // One in a list has no default of its own.
        (KeysFor::Option(t), None) if t.part.is_some() => _ = t.set(Value::Keys(Keybind::none())),
        (KeysFor::Option(t), None) => _ = t.module.reset(t.key),
        (KeysFor::Game(name), to) => ui.host.set_game_key(name, to),
    }
}

struct Cap {
    /// Minecraft's name without `key.keyboard.`.
    key: &'static str,
    /// What is printed on it; an icon's name after an @.
    label: String,
    rect: Rect,
}

const NUMBERS: [&str; 13] = [
    "grave.accent",
    "1",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "0",
    "minus",
    "equal",
];
const TOP: [&str; 12] = [
    "q",
    "w",
    "e",
    "r",
    "t",
    "y",
    "u",
    "i",
    "o",
    "p",
    "left.bracket",
    "right.bracket",
];
const HOME: [&str; 11] = [
    "a",
    "s",
    "d",
    "f",
    "g",
    "h",
    "j",
    "k",
    "l",
    "semicolon",
    "apostrophe",
];
const BOTTOM: [&str; 10] = [
    "z", "x", "c", "v", "b", "n", "m", "comma", "period", "slash",
];
const F: [&str; 12] = [
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
];

/// The number, top, home and bottom rows as they are printed; whether Enter is tall.
fn printed(keys: Keys) -> ([&'static str; 4], bool) {
    match keys {
        Keys::Us => (
            [
                "`1234567890-=",
                "QWERTYUIOP[]\\",
                "ASDFGHJKL;'",
                "ZXCVBNM,./",
            ],
            false,
        ),
        Keys::Uk => (
            [
                "`1234567890-=",
                "QWERTYUIOP[]",
                "ASDFGHJKL;'#",
                "\\ZXCVBNM,./",
            ],
            true,
        ),
        Keys::Azerty => (
            [
                "²&é\"'(-è_çà)=",
                "AZERTYUIOP^$",
                "QSDFGHJKLMù*",
                "<WXCVBN,;:!",
            ],
            true,
        ),
        Keys::Qwertz => (
            [
                "^1234567890ß´",
                "QWERTZUIOPÜ+",
                "ASDFGHJKLÖÄ#",
                "<YXCVBNM,.-",
            ],
            true,
        ),
        Keys::Dvorak => (
            [
                "`1234567890[]",
                "',.PYFGCRL/=\\",
                "AOEUIDHTNS-",
                ";QJKXBMWVZ",
            ],
            false,
        ),
        Keys::Colemak => (
            [
                "`1234567890-=",
                "QWFPGJLUY;[]\\",
                "ARSTDHNEIO'",
                "ZXCVBKM,./",
            ],
            false,
        ),
    }
}

struct Row<'c> {
    caps: &'c mut Vec<Cap>,
    x: f32,
    y: f32,
}

impl Row<'_> {
    fn key(&mut self, key: &'static str, label: &str, w: f32) {
        self.tall(key, label, w, 1.0);
    }
    fn tall(&mut self, key: &'static str, label: &str, w: f32, h: f32) {
        self.caps.push(Cap {
            key,
            label: label.into(),
            rect: [self.x, self.y, w, h],
        });
        self.x += w;
    }
    fn print(&mut self, keys: &[&'static str], labels: &str) {
        let mut labels = labels.chars();
        for key in keys {
            let label = labels.next().map_or_else(String::new, String::from);
            self.key(key, &label, 1.0);
        }
    }
}

/// The keyboard in units of one key: the letters, the cursor keys and the number pad.
fn caps(keys: Keys) -> Vec<Cap> {
    let ([numbers, top, home, bottom], iso) = printed(keys);
    let mut caps = Vec::with_capacity(104);
    let mut row = |x: f32, y: f32, draw: &dyn Fn(&mut Row)| {
        draw(&mut Row {
            caps: &mut caps,
            x,
            y,
        })
    };
    row(0.0, 0.0, &|r| {
        r.key("escape", "Esc", 1.0);
        for (i, key) in F.iter().enumerate() {
            r.x += [1.0, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0, 0.5, 0.0, 0.0, 0.0][i];
            r.key(key, &key.to_uppercase(), 1.0);
        }
    });
    row(0.0, 1.25, &|r| {
        r.print(&NUMBERS, numbers);
        r.key("backspace", "Backspace", 2.0);
    });
    row(0.0, 2.25, &|r| {
        r.key("tab", "Tab", 1.5);
        r.print(&TOP, top);
        if iso {
            r.x += 0.25;
            r.tall("enter", "Enter", 1.25, 2.0);
        } else {
            let last = top.chars().nth(12).map_or_else(String::new, String::from);
            r.key("backslash", &last, 1.5);
        }
    });
    row(0.0, 3.25, &|r| {
        r.key("caps.lock", "Caps Lock", 1.75);
        r.print(&HOME, home);
        if iso {
            let last = home.chars().nth(11).map_or_else(String::new, String::from);
            r.key("backslash", &last, 1.0);
        } else {
            r.key("enter", "Enter", 2.25);
        }
    });
    row(0.0, 4.25, &|r| {
        if iso {
            r.key("left.shift", "Shift", 1.25);
            r.key("world.2", &bottom.chars().take(1).collect::<String>(), 1.0);
            r.print(&BOTTOM, &bottom.chars().skip(1).collect::<String>());
        } else {
            r.key("left.shift", "Shift", 2.25);
            r.print(&BOTTOM, bottom);
        }
        r.key("right.shift", "Shift", 2.75);
    });
    row(0.0, 5.25, &|r| {
        for (key, label, w) in [
            ("left.control", "Ctrl", 1.25),
            ("left.win", "Win", 1.25),
            ("left.alt", "Alt", 1.25),
            ("space", "", 6.25),
            ("right.alt", "Alt", 1.25),
            ("right.win", "Win", 1.25),
            ("menu", "Menu", 1.25),
            ("right.control", "Ctrl", 1.25),
        ] {
            r.key(key, label, w);
        }
    });
    for (y, keys) in [
        (
            0.0,
            [
                ("print.screen", "PrtSc"),
                ("scroll.lock", "ScrLk"),
                ("pause", "Pause"),
            ],
        ),
        (
            1.25,
            [("insert", "Ins"), ("home", "Home"), ("page.up", "PgUp")],
        ),
        (
            2.25,
            [("delete", "Del"), ("end", "End"), ("page.down", "PgDn")],
        ),
        (
            5.25,
            [
                ("left", "@left-arrow"),
                ("down", "@down"),
                ("right", "@right-arrow"),
            ],
        ),
    ] {
        row(15.6, y, &|r| {
            keys.iter().for_each(|(k, l)| r.key(k, l, 1.0))
        });
    }
    row(16.6, 4.25, &|r| r.key("up", "@up", 1.0));
    for (y, keys) in [
        (
            1.25,
            &[
                ("num.lock", "Num"),
                ("keypad.divide", "/"),
                ("keypad.multiply", "*"),
                ("keypad.subtract", "-"),
            ][..],
        ),
        (
            2.25,
            &[("keypad.7", "7"), ("keypad.8", "8"), ("keypad.9", "9")],
        ),
        (
            3.25,
            &[("keypad.4", "4"), ("keypad.5", "5"), ("keypad.6", "6")],
        ),
        (
            4.25,
            &[("keypad.1", "1"), ("keypad.2", "2"), ("keypad.3", "3")],
        ),
    ] {
        row(19.2, y, &|r| {
            keys.iter().for_each(|(k, l)| r.key(k, l, 1.0))
        });
    }
    row(22.2, 2.25, &|r| r.tall("keypad.add", "+", 1.0, 2.0));
    row(22.2, 4.25, &|r| r.tall("keypad.enter", "Enter", 1.0, 2.0));
    row(19.2, 5.25, &|r| r.key("keypad.0", "0", 2.0));
    row(21.2, 5.25, &|r| r.key("keypad.decimal", ".", 1.0));
    caps
}

/// The units across: the three blocks of keys, and the mouse beside them.
const WIDE: f32 = 23.2;
const MOUSE: f32 = 3.4;
const HIGH: f32 = 6.25;
const PAD: f32 = 14.0;

/// What a key does, for its colour.
#[derive(Clone, Copy, PartialEq)]
enum State {
    Free,
    Bound,
    Clash,
}

impl Hub {
    pub(crate) fn keybinds(&mut self, ui: &mut Ui, area: Rect) {
        let all = all(ui);
        let clashes: Vec<Vec<usize>> = all
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let same = |(j, o): &(usize, &Bind)| *j != i && b.bind.conflicts_with(&o.bind);
                all.iter()
                    .enumerate()
                    .filter(same)
                    .map(|(j, _)| j)
                    .collect()
            })
            .collect();
        let words = self.filter.to_lowercase();
        ui.scroll(id("keybinds"), area, |ui, top| {
            let (x, w) = (area[0] + GUTTER, area[2] - 2.0 * GUTTER);
            let mut y = top;
            if words.is_empty() {
                y = self.keyboard(ui, [x, y, w, 0.0], &all, &clashes);
            }
            let mut at = 0;
            let mut any = false;
            while at < all.len() {
                let group = &all[at].group;
                let n = all[at..].iter().take_while(|b| b.group == *group).count();
                let whole = group.to_lowercase().contains(&words);
                let rows: Vec<usize> = (at..at + n)
                    .filter(|&i| whole || all[i].title.to_lowercase().contains(&words))
                    .collect();
                at += n;
                if rows.is_empty() {
                    continue;
                }
                any = true;
                y = self.key_group(
                    ui,
                    group,
                    &rows,
                    &all,
                    &clashes,
                    [x, y, w, 0.0],
                    !words.is_empty(),
                );
            }
            if !any {
                let text = format!("No keybinds match “{}”.", self.filter);
                ui.empty([area[0], y, area[2], 200.0], "search", &text);
                y += 200.0;
            }
            y + 16.0
        });
    }

    fn keyboard(&mut self, ui: &mut Ui, area: Rect, all: &[Bind], clashes: &[Vec<usize>]) -> f32 {
        let [x, mut y, w, _] = area;
        ui.c.icon("keyboard", (x + 9.0, y + 14.0), 18.0, ui.t.muted);
        ui.text(
            "Keyboard and mouse",
            (x + 26.0, y + 14.0),
            LABEL,
            Align::Left,
            ui.t.muted,
        );
        let picked = PREFS.get().keys;
        let button = [x + w - 180.0, y, 180.0, 28.0];
        if ui.button(
            id("layout"),
            button,
            picked.label(),
            Some("keyboard"),
            Look::Plain,
            true,
        ) {
            self.popup = Some(Popup::Choices {
                target: Target::new(&PREFS, "keys"),
                anchor: button,
            });
        }
        y += 40.0;
        let unit = (w - 4.0 * PAD - 14.0) / (WIDE + MOUSE);
        let h = unit * HIGH + 2.0 * PAD - 4.0;
        let case = [x, y, unit * WIDE + 2.0 * PAD - 4.0, h];
        let side = [
            case[0] + case[2] + 14.0,
            y,
            x + w - case[0] - case[2] - 14.0,
            h,
        ];
        for rect in [case, side] {
            ui.c.rect(rect, MD, ui.t.card);
            ui.c.border(rect, MD, ui.t.border);
        }
        let on = |key: &str| -> Vec<usize> {
            all.iter()
                .enumerate()
                .filter(|(_, b)| b.bind.keys.iter().any(|k| k == key))
                .map(|(i, _)| i)
                .collect()
        };
        for cap in caps(picked) {
            let key = format!("key.keyboard.{}", cap.key);
            let [cx, cy, cw, ch] = cap.rect;
            let rect = [
                x + PAD + cx * unit,
                y + PAD + cy * unit,
                cw * unit - 4.0,
                ch * unit - 4.0,
            ];
            self.cap(ui, rect, &key, &cap.label, &on(&key), all, clashes, 1.0);
        }
        // The mouse: two buttons, the wheel between them, and the two at its side.
        let (mw, mh) = (unit * 2.5, unit * 4.6);
        let (mx, my) = (side[0] + (side[2] - mw) / 2.0, y + (h - mh) / 2.0);
        ui.c.rect([mx, my, mw, mh], mw / 2.0, fade(ui.t.text, 0.05));
        ui.c.border([mx, my, mw, mh], mw / 2.0, ui.t.border);
        let half = mw / 2.0 - 3.0;
        for (key, label, rect) in [
            ("key.mouse.left", "L", [mx + 2.0, my + 2.0, half, mh * 0.42]),
            (
                "key.mouse.right",
                "R",
                [mx + mw / 2.0 + 1.0, my + 2.0, half, mh * 0.42],
            ),
            (
                "key.mouse.middle",
                "",
                [mx + mw / 2.0 - 7.0, my + mh * 0.12, 14.0, mh * 0.2],
            ),
            (
                "key.mouse.5",
                "5",
                [mx - 4.0, my + mh * 0.47, 20.0, mh * 0.14],
            ),
            (
                "key.mouse.4",
                "4",
                [mx - 4.0, my + mh * 0.63, 20.0, mh * 0.14],
            ),
        ] {
            let key_binds = on(key);
            self.cap(ui, rect, key, label, &key_binds, all, clashes, 1.6);
        }
        y += h + 12.0;
        let mut lx = x;
        for (ink, label) in [
            (ui.t.accent, "In use"),
            (ui.t.danger, "Clashing"),
            (blend(ui.t.control, ui.t.text, 0.2), "Free"),
        ] {
            ui.c.circle((lx + 4.0, y + 6.0), 3.5, ink);
            lx +=
                14.0 + ui.text(
                    label,
                    (lx + 14.0, y + 6.0),
                    CAPTION,
                    Align::Left,
                    ui.t.muted,
                ) + 16.0;
        }
        let hint = "Hover a key to see what it does. Click it to change it.";
        ui.text(hint, (x + w, y + 6.0), CAPTION, Align::Right, ui.t.muted);
        y += 24.0;
        if let Some(key) = self.picked_key.clone() {
            y = self.key_panel(ui, &key, &on(&key), all, clashes, [x, y, w, 0.0]);
        }
        ui.c.rect([x, y + 6.0, w, 1.0], 0.0, ui.t.border);
        y + 20.0
    }

    #[allow(clippy::too_many_arguments)]
    fn cap(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        key: &str,
        label: &str,
        on: &[usize],
        all: &[Bind],
        clashes: &[Vec<usize>],
        round: f32,
    ) {
        let state = if on.iter().any(|&i| !clashes[i].is_empty()) {
            State::Clash
        } else if on.is_empty() {
            State::Free
        } else {
            State::Bound
        };
        let of = id(("cap", key));
        let touch = ui.touch(of, rect);
        let lit = ui.flag(id((of, "lit")), touch.over);
        let (fill, ink) = match state {
            State::Free => (ui.t.control, ui.t.muted),
            State::Bound => (blend(ui.t.control, ui.t.accent, 0.75), ui.t.on_accent),
            State::Clash => (blend(ui.t.control, ui.t.danger, 0.7), ui.t.on_accent),
        };
        let radius = XS * round;
        ui.c.rect(rect, radius, fill);
        ui.c.rect(rect, radius, fade(ui.t.text, 0.14 * lit));
        ui.c.border(rect, radius, ui.t.border);
        if self.picked_key.as_deref() == Some(key) {
            let ring = crate::canvas::inset(rect, -3.0);
            ui.c.outline(ring, radius + 3.0, 1.5, ui.t.accent);
        }
        let mid = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
        if let Some(icon) = label.strip_prefix('@') {
            ui.c.icon(icon, mid, 14.0, ink);
        } else {
            // As large as fits: the words on small keys are the longest.
            let sizes = [12.0, 11.0, 10.0, 9.0, 8.0];
            let kind = sizes.map(|size| Type { size, ..SMALL });
            let fits = |k: &&Type| ui.c.width(label, **k) <= rect[2] - 3.0;
            let kind = *kind.iter().find(fits).unwrap_or(&kind[4]);
            ui.text(label, mid, kind, Align::Centre, ink);
        }
        if touch.over {
            let mut lines: Vec<String> = on
                .iter()
                .take(5)
                .map(|&i| format!("{}: {}", all[i].group, all[i].title))
                .collect();
            if on.len() > 5 {
                lines.push(format!("and {} more", on.len() - 5));
            }
            if lines.is_empty() {
                lines.push("Free".into());
            }
            let name = ui.host.key_name(key);
            ui.tip(rect, &format!("{name}\n{}", lines.join("\n")));
        }
        if touch.clicked {
            ui.mem.sound(Sound::Click);
            let same = self.picked_key.as_deref() == Some(key);
            self.picked_key = (!same).then(|| key.into());
        }
    }

    /// What the picked key does, and a way to change it.
    fn key_panel(
        &mut self,
        ui: &mut Ui,
        key: &str,
        on: &[usize],
        all: &[Bind],
        clashes: &[Vec<usize>],
        area: Rect,
    ) -> f32 {
        let [x, y, w, _] = area;
        let h = 52.0 + on.len() as f32 * 40.0;
        let card = [x, y, w, h];
        ui.c.rect(card, MD, ui.t.card);
        ui.c.border(card, MD, fade(ui.t.accent, 0.7));
        let name = ui.host.key_name(key);
        ui.text(&name, (x + 16.0, y + 26.0), HEADING, Align::Left, ui.t.text);
        let add = [x + w - 166.0, y + 10.0, 150.0, 32.0];
        if ui.button(
            id("assign"),
            add,
            "Bind something",
            Some("plus"),
            Look::Plain,
            true,
        ) {
            self.search_anew();
            self.popup = Some(Popup::Assign {
                key: key.into(),
                text: String::new(),
                at: 0,
            });
        }
        for (n, &i) in on.iter().enumerate() {
            let b = &all[i];
            let mid = y + 52.0 + n as f32 * 40.0 + 16.0;
            ui.c.icon(b.icon, (x + 26.0, mid), 18.0, ui.t.muted);
            let ink = if clashes[i].is_empty() {
                ui.t.text
            } else {
                ui.t.danger
            };
            let words = format!("{}: {}", b.group, b.title);
            ui.text_in(&words, (x + 44.0, mid), w - 300.0, BODY, ink);
            let off = [x + w - 116.0, mid - 14.0, 100.0, 28.0];
            if ui.button(id(("unbind", i)), off, "Unbind", None, Look::Ghost, true) {
                bind(ui, &b.of, Some(Keybind::none()));
            }
        }
        y + h + 8.0
    }

    #[allow(clippy::too_many_arguments)]
    fn key_group(
        &mut self,
        ui: &mut Ui,
        group: &str,
        rows: &[usize],
        all: &[Bind],
        clashes: &[Vec<usize>],
        area: Rect,
        open: bool,
    ) -> f32 {
        let [x, y, w, _] = area;
        let name = format!("keys/{group}");
        let shut = !open && PREFS.get().folded.contains(&name);
        let head = [x, y, w, 36.0];
        let touch = ui.touch(id(("key group", group)), head);
        if touch.clicked && !open {
            PREFS.change(|p| flip(&mut p.folded, &name));
            ui.mem.sound(Sound::Click);
        }
        let ink = if touch.over {
            ui.t.text
        } else {
            blend(ui.t.text, ui.t.muted, 0.2)
        };
        ui.c.icon(all[rows[0]].icon, (x + 10.0, y + 18.0), 18.0, ink);
        let used = ui.text(group, (x + 28.0, y + 18.0), HEADING, Align::Left, ink);
        let count = if rows.len() == 1 {
            "1 keybind".into()
        } else {
            format!("{} keybinds", rows.len())
        };
        ui.text(
            &count,
            (x + 38.0 + used, y + 18.5),
            SMALL,
            Align::Left,
            ui.t.muted,
        );
        ui.c.icon(
            if shut { "down" } else { "up" },
            (x + w - 14.0, y + 18.0),
            16.0,
            ui.t.muted,
        );
        let t = ui.ease(id(("key group open", group)), f32::from(!shut), SLOW);
        let high = |i: usize| {
            56.0 + if all[i].about.is_empty() { 0.0 } else { 14.0 }
                + if clashes[i].is_empty() { 0.0 } else { 16.0 }
        };
        let full: f32 = rows.iter().map(|&i| high(i)).sum::<f32>() + 8.0;
        let y = y + 40.0;
        if t > 0.0 {
            ui.clip([x, y, w, full * t], |ui| {
                ui.c.rect([x, y, w, full], MD, ui.t.card);
                ui.c.border([x, y, w, full], MD, ui.t.border);
                let mut at = y + 4.0;
                for &i in rows {
                    let rect = [x, at, w, high(i)];
                    if ui.seen(rect) {
                        self.key_row(ui, &all[i], &clashes[i], all, rect);
                    }
                    at += rect[3];
                }
            });
        }
        y + full * t + 10.0
    }

    fn key_row(
        &mut self,
        ui: &mut Ui,
        b: &Bind,
        clashes: &[usize],
        all: &[Bind],
        [x, y, w, h]: Rect,
    ) {
        let of = id(("key row", &b.group, &b.title));
        let mut ty = y + h / 2.0;
        let extra = [!b.about.is_empty(), !clashes.is_empty()]
            .iter()
            .filter(|e| **e)
            .count() as f32;
        ty -= extra * 8.0;
        let used = ui.text_in(&b.title, (x + 16.0, ty), w - 300.0, HEADING, ui.t.text);
        if !b.is_default {
            let rect = [x + 24.0 + used, ty - 10.0, 24.0, 20.0];
            if ui.icon_button(id((of, "reset")), rect, "undo", 14.0, "Reset", true) {
                bind(ui, &b.of, None);
            }
        }
        ty += 18.0;
        if !b.about.is_empty() {
            ui.text_in(&b.about, (x + 16.0, ty), w - 260.0, SMALL, ui.t.muted);
            ty += 16.0;
        }
        if !clashes.is_empty() {
            let names: Vec<&str> = clashes.iter().map(|&i| all[i].title.as_str()).collect();
            ui.c.icon("alert-circle", (x + 22.0, ty), 12.0, ui.t.danger);
            let text = format!("Clashes with {}", names.join(", "));
            ui.text_in(&text, (x + 32.0, ty), w - 280.0, CAPTION, ui.t.danger);
        }
        let label = b.bind.label(|k| ui.host.key_name(k));
        let rect = [x + w - 206.0, y + (h - 32.0) / 2.0, 190.0, 32.0];
        self.key_button(
            ui,
            b.of.clone(),
            rect,
            &label,
            b.bind.is_bound(),
            !clashes.is_empty(),
            true,
        );
    }
}
