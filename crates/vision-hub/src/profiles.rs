//! The profiles page: a card for each, and one to make another.
use crate::{
    canvas::{Align, LABEL, Rect, SMALL, blend},
    popups::{Act, Item, Naming, Popup, ProfileAct},
    prefs::PREFS,
    shell::{GUTTER, Hub},
    theme::{MD, fade},
    ui::{Request, Sound, Ui, id},
};
use std::path::{Path, PathBuf};

const COLUMNS: usize = 4;
const GAP: f32 = 19.0;
const CARD_H: f32 = 140.0;
const FOOT: f32 = 36.0;

/// The default profile's name is empty.
pub fn title(name: &str) -> &str {
    if name.is_empty() { "Default" } else { name }
}

impl Hub {
    pub(crate) fn profiles(&mut self, ui: &mut Ui, area: Rect) {
        let all = ui.store.profile_names();
        let starred = all.iter().filter(|p| ui.store.is_favourite(p)).count();
        let at = (area[0] + GUTTER, area[1]);
        let tabs = [("All", Some(all.len())), ("Favourites", Some(starred))];
        if let Some(tab) = ui.tabs(id("profile tabs"), at, tabs, self.profiles_tab) {
            self.profiles_tab = tab;
        }
        let right = area[0] + area[2] - GUTTER;
        let own = ui.store.controls_per_profile();
        ui.text(
            "Own controls for each",
            (right - 52.0, area[1] + 16.0),
            SMALL,
            Align::Right,
            ui.t.muted,
        );
        if let Some(on) = ui.switch(id("own controls"), (right - 42.0, area[1] + 5.5), own, true) {
            self.profile_act(ui, ProfileAct::Controls(on));
        }

        let words = self.filter.to_lowercase();
        let shown: Vec<String> = all
            .into_iter()
            .filter(|p| self.profiles_tab == 0 || ui.store.is_favourite(p))
            .filter(|p| title(p).to_lowercase().contains(&words))
            .collect();
        let create = self.profiles_tab == 0 && words.is_empty();
        let list = [area[0], area[1] + 46.0, area[2], area[3] - 46.0];
        if shown.is_empty() && !create {
            let (icon, text) = if words.is_empty() {
                ("star", "No favourite profiles.".to_owned())
            } else {
                ("search", format!("No profiles match “{}”.", self.filter))
            };
            ui.empty(list, icon, &text);
            return;
        }
        let w = (area[2] - 2.0 * GUTTER - GAP * (COLUMNS - 1) as f32) / COLUMNS as f32;
        ui.scroll(id("profiles"), list, |ui, top| {
            let slot = |i: usize| {
                let (col, row) = ((i % COLUMNS) as f32, (i / COLUMNS) as f32);
                [
                    area[0] + GUTTER + col * (w + GAP),
                    top + 2.0 + row * (CARD_H + GAP),
                    w,
                    CARD_H,
                ]
            };
            for (i, name) in shown.iter().enumerate() {
                self.profile_card(ui, name, slot(i));
            }
            let mut n = shown.len();
            if create {
                let rect = slot(n);
                n += 1;
                let touch = ui.touch(id("new profile"), rect);
                let lit = ui.flag(id("new profile lit"), touch.over);
                ui.c.rect(rect, MD, fade(ui.t.card, 0.5 + 0.5 * lit));
                ui.c.border(rect, MD, ui.t.border);
                let mid = (rect[0] + w / 2.0, rect[1] + CARD_H / 2.0);
                let ink = blend(ui.t.muted, ui.t.text, lit);
                ui.c.icon("plus", (mid.0, mid.1 - 14.0), 28.0, ink);
                ui.text(
                    "New profile",
                    (mid.0, mid.1 + 20.0),
                    LABEL,
                    Align::Centre,
                    ink,
                );
                if touch.clicked {
                    self.profile_act(ui, ProfileAct::AskNew);
                }
            }
            top + n.div_ceil(COLUMNS) as f32 * (CARD_H + GAP) + 6.0
        });
    }

    fn profile_card(&mut self, ui: &mut Ui, name: &str, rect: Rect) {
        let [x, y, w, h] = rect;
        let of = id(("profile", name));
        let active = ui.store.profile() == name;
        let favourite = ui.store.is_favourite(name);
        let hover = ui.over(rect);
        let lit = ui.flag(id((of, "lit")), hover);
        let on = ui.flag(id((of, "on")), active);
        ui.c.rect(rect, MD, ui.t.card);
        ui.c.rect(rect, MD, fade(ui.t.text, 0.05 * lit));
        let fill = blend(ui.t.chip, ui.t.accent, on);
        let foot = [x, y + h - FOOT, w, FOOT];
        ui.clip(foot, |ui| {
            ui.c.rect([x, y + h - 2.0 * MD - FOOT, w, FOOT + 2.0 * MD], MD, fill)
        });
        ui.c.border(rect, MD, blend(ui.t.border, fade(ui.t.accent, 0.8), on));
        let mid = (x + w / 2.0, y + (h - FOOT) / 2.0 + 2.0);
        ui.c.glow(mid, 46.0, fade(ui.t.accent, 0.28 * on.max(lit * 0.5)));
        let icon = ui.store.profile_icon(name).to_owned();
        let icon = if crate::popups::PROFILE_ICONS.contains(&icon.as_str()) {
            &icon
        } else {
            "profiles"
        };
        ui.c.icon(icon, mid, 44.0, blend(ui.t.muted, ui.t.text, on.max(lit)));
        let ink = blend(ui.t.text, ui.t.on_accent, on);
        let label = ui.c.fit(title(name), w - 24.0, LABEL);
        ui.text(
            &label,
            (x + w / 2.0, y + h - FOOT / 2.0),
            LABEL,
            Align::Centre,
            ink,
        );

        let star = [x + 8.0, y + 8.0, 24.0, 24.0];
        let more = [x + w - 32.0, y + 8.0, 24.0, 24.0];
        let (on_star, on_more) = (ui.over(star), ui.over(more));
        if favourite || lit > 0.0 {
            let (i, c) = if favourite {
                ("star-filled", ui.t.star)
            } else {
                ("star", ui.t.muted)
            };
            let c = if on_star { ui.t.star } else { c };
            ui.c.icon(
                i,
                (star[0] + 12.0, star[1] + 12.0),
                16.0,
                fade(c, if favourite { 1.0 } else { lit }),
            );
        }
        let c = if on_more { ui.t.text } else { ui.t.muted };
        ui.c.icon(
            "dots-vertical",
            (more[0] + 12.0, more[1] + 12.0),
            16.0,
            fade(c, 0.6 + 0.4 * lit),
        );
        let touch = ui.touch(of, rect);
        if touch.menu || touch.clicked && on_more {
            self.popup = Some(Popup::Menu {
                at: ui.mouse,
                items: menu(name, active, favourite),
            });
        } else if touch.clicked && on_star {
            self.profile_act(ui, ProfileAct::Favourite(name.into()));
        } else if touch.clicked && !active {
            self.profile_act(ui, ProfileAct::Open(name.into()));
        }
    }

    pub(crate) fn profile_act(&mut self, ui: &mut Ui, act: ProfileAct) {
        let done = match act {
            ProfileAct::Open(name) => {
                let done = ui.store.open_profile(&name);
                if done.is_ok() {
                    ui.mem.sound(Sound::On);
                    if PREFS.get().profile_toast {
                        self.toasts.say("Profile opened", title(&name));
                    }
                }
                done
            }
            ProfileAct::Favourite(name) => {
                let on = ui.store.is_favourite(&name);
                ui.mem.sound(Sound::Click);
                ui.store.set_favourite(&name, !on)
            }
            ProfileAct::Controls(on) => ui.store.set_controls_per_profile(on),
            ProfileAct::Delete(name) => ui.store.delete_profile(&name),
            ProfileAct::Export(name) => {
                let folder = ui.host.export_folder();
                let file = free(&folder, title(&name));
                let done = ui.store.export_profile(&name, &file);
                if done.is_ok() {
                    let text = format!("Saved as {}.", file.display());
                    self.toasts.say("Profile exported", &text);
                    ui.mem.requests.push(Request::OpenFolder(folder));
                }
                done
            }
            ProfileAct::AskNew => {
                self.ask_name("New profile", "Create", String::new(), Naming::New);
                Ok(())
            }
            ProfileAct::AskName { of, copy: true } => {
                let name = format!("{} copy", title(&of));
                self.ask_name("Copy profile", "Copy", name, Naming::Copy(of));
                Ok(())
            }
            ProfileAct::AskName { of, copy: false } => {
                self.ask_name("Rename profile", "Rename", of.clone(), Naming::Rename(of));
                Ok(())
            }
            ProfileAct::AskImport => {
                self.ask_name("Import a profile", "Import", String::new(), Naming::Import);
                Ok(())
            }
            ProfileAct::AskIcon(profile) => {
                self.popup = Some(Popup::Icon { profile });
                Ok(())
            }
            ProfileAct::AskDelete(name) => {
                self.confirm = Some(Popup::Ask {
                    title: "Delete profile?".into(),
                    text: format!(
                        "The profile “{}” and all its settings will be deleted.",
                        title(&name)
                    ),
                    button: "Delete",
                    act: Act::Profile(ProfileAct::Delete(name)),
                });
                Ok(())
            }
        };
        if let Err(e) = done {
            ui.mem.sound(Sound::Error);
            self.toasts.warn("That did not work", &e.to_string());
        }
    }

    fn ask_name(&mut self, title: &'static str, button: &'static str, text: String, of: Naming) {
        self.popup = Some(Popup::Name {
            title,
            button,
            text,
            error: None,
            of,
        });
    }

    /// Does what a name was typed for, or says why it can't.
    pub(crate) fn named(&mut self, ui: &mut Ui, of: &Naming, name: &str) -> Result<(), String> {
        let name = name.trim();
        let done = match of {
            Naming::New => ui.store.create_profile(name),
            Naming::Copy(profile) => ui.store.copy_profile(profile, name),
            Naming::Rename(profile) => ui.store.rename_profile(profile, name),
            Naming::Import => {
                let path = PathBuf::from(name.trim_matches('"'));
                return self.import(ui, &path);
            }
            Naming::Piece(what, file) => {
                let done = vision_wardrobe::with(|w| w.rename(*what, file, name));
                return done.unwrap_or(Ok(()));
            }
        };
        done.map_err(|e| e.to_string())
    }

    pub(crate) fn import(&mut self, ui: &mut Ui, path: &Path) -> Result<(), String> {
        let name = ui.store.import_profile(path).map_err(|e| e.to_string())?;
        self.toasts.say("Profile imported", &name);
        Ok(())
    }
}

/// A name for the export that takes nobody's place.
fn free(folder: &Path, name: &str) -> PathBuf {
    let mut file = folder.join(format!("{name}.zip"));
    let mut n = 2;
    while file.exists() {
        file = folder.join(format!("{name} ({n}).zip"));
        n += 1;
    }
    file
}

fn menu(name: &str, active: bool, favourite: bool) -> Vec<Item> {
    let own = !name.is_empty();
    let act = |act| Act::Profile(act);
    let to = |copy| ProfileAct::AskName {
        of: name.into(),
        copy,
    };
    let star = if favourite {
        "Take out of favourites"
    } else {
        "Add to favourites"
    };
    vec![
        Item::new("check-circle", "Open", act(ProfileAct::Open(name.into()))).on(!active),
        Item::new("star", star, act(ProfileAct::Favourite(name.into()))),
        Item::new("text-input", "Rename…", act(to(false))).on(own),
        Item::new("copy-plus", "Copy…", act(to(true))),
        Item::new(
            "paintbrush",
            "Change icon…",
            act(ProfileAct::AskIcon(name.into())),
        ),
        Item::new("upload", "Export", act(ProfileAct::Export(name.into()))),
        Item::new("trash", "Delete…", act(ProfileAct::AskDelete(name.into()))).on(own),
    ]
}
