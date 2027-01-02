//! The mods from Horizon's list that are installed beside Vision's: a card each on the Mods page,
//! which opens the settings the mod brings itself.
use crate::{
    canvas::{Align, LABEL, Rect, SMALL, blend, inside},
    mods::FOOT,
    shell::Hub,
    theme::{MD, fade},
    ui::{Request, Sound, Ui, id},
};
use vision_config::Keybind;
use vision_hud::photo::Photo;

const LOGO: f32 = 52.0;

/// One of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Added {
    pub id: String,
    pub name: String,
    pub version: String,
    pub about: String,
    pub picture: Option<Photo>,
    pub on: bool,
    /// Whether it can be switched on and off.
    pub switch: bool,
    /// Why it doesn't run.
    pub problem: Option<String>,
    /// It brings a page of settings.
    pub settings: bool,
    /// What its keys do, and Minecraft's names of the keys.
    pub keys: Vec<(String, String)>,
}

impl Added {
    pub(crate) fn fits(&self, words: &str) -> bool {
        let text = format!("{} {} horizon", self.name, self.about).to_lowercase();
        words.split_whitespace().all(|w| text.contains(w))
    }

    /// How to get to what it does, for one without a page.
    fn way(&self, ui: &Ui) -> String {
        if let Some(problem) = &self.problem {
            return problem.clone();
        }
        if !self.on {
            return "It is off. Turn it on at the bottom of its card.".into();
        }
        let key = |(what, key): &(String, String)| {
            format!("{what}: {}", Keybind::key(key).label(|k| ui.host.key_name(k)))
        };
        let keys: Vec<_> = self.keys.iter().filter(|(_, key)| !key.ends_with(".unknown")).map(key).collect();
        if keys.is_empty() {
            "It has no settings. It works by itself while it is on.".into()
        } else {
            format!("It has no settings page. Its keys are {}.", keys.join(", "))
        }
    }
}

impl Hub {
    /// The mods there are beside Vision's.
    pub fn set_added(&mut self, added: Vec<Added>) {
        let on = added.iter().filter(|m| m.on && m.problem.is_none());
        crate::mods::others(on.map(|m| (m.id.clone(), m.name.clone())).collect());
        self.added = added;
    }

    pub(crate) fn added_card(&mut self, ui: &mut Ui, i: usize, rect: Rect) {
        let m = self.added[i].clone();
        let [x, y, w, h] = rect;
        let of = id(("added", &m.id));
        let runs = m.on && m.problem.is_none();
        let t = ui.flag(id((of, "on")), runs);
        let hover = {
            let over = ui.over(rect);
            ui.flag(id((of, "over")), over)
        };
        let foot = [x, y + h - FOOT, w, FOOT];
        ui.c.rect(rect, MD, ui.t.card);
        ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * hover));
        let fill = blend(ui.t.chip, ui.t.accent, t);
        ui.clip(foot, |ui| ui.c.rect([x, y + h - 2.0 * MD - FOOT, w, FOOT + 2.0 * MD], MD, fill));
        ui.c.border(rect, MD, blend(ui.t.border, fade(ui.t.accent, 0.8), t));
        let mid = (x + w / 2.0, y + (h - FOOT) / 2.0 + 2.0);
        let logo = [mid.0 - LOGO / 2.0, mid.1 - LOGO / 2.0, LOGO, LOGO];
        let seen = 0.55 + 0.45 * t.max(hover);
        match &m.picture {
            Some(picture) => ui.c.photo(picture, [0.0, 0.0, 1.0, 1.0], logo, fade(!0, seen)),
            None => ui.c.icon("cube", mid, 44.0, blend(ui.t.muted, ui.t.text, t.max(hover))),
        }
        let version = ui.c.fit(&m.version, w / 2.0, SMALL);
        ui.text(&version, (x + 12.0, y + 17.0), SMALL, Align::Left, ui.t.muted);
        if m.problem.is_some() {
            ui.c.icon("warning", (x + w - 20.0, y + 18.0), 16.0, ui.t.warning);
        } else {
            ui.c.dot((x + w - 18.0, y + 18.0), 4.0, blend(ui.t.track, ui.t.accent, t));
        }
        let name = ui.c.fit(&m.name, w - 24.0, LABEL);
        let ink = blend(ui.t.text, ui.t.on_accent, t);
        ui.text(&name, (x + w / 2.0, y + h - FOOT / 2.0), LABEL, Align::Centre, ink);
        let on_foot = inside(foot, ui.mouse) && m.switch;
        if let Some(problem) = &m.problem {
            ui.tip(rect, problem);
        } else if on_foot {
            ui.tip(foot, if m.on { "Click to turn off" } else { "Click to turn on" });
        } else {
            ui.tip([x, y, w, h - FOOT], if m.about.is_empty() { "A Horizon mod" } else { &m.about });
        }
        if !ui.touch(of, rect).clicked {
            return;
        }
        if on_foot {
            ui.mem.sound(if m.on { Sound::Off } else { Sound::On });
            ui.mem.requests.push(Request::SwitchMod(m.id));
        } else if m.settings && runs {
            ui.mem.sound(Sound::Click);
            ui.mem.requests.push(Request::OpenMod(m.id));
        } else {
            ui.mem.sound(Sound::Click);
            let way = m.way(ui);
            self.toasts.say(&m.name, &way);
        }
    }
}
