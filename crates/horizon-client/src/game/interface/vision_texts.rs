//! Texts on keys (`vision_mods_agpl::text`), and the commands that open Vision's own screens.
use super::{Game, Screen, vision_hub::with};
use std::time::Instant;
use vision_client::agpl::text::{self, Do};

impl Game<'_> {
    /// A tick of the world: what a key asked for since the last.
    pub(in crate::game) fn vision_texts(&mut self) {
        let named = |r: &crate::game::remote::Remote| !r.brand.trim().is_empty();
        let strict = self.vision_hypixel() || !self.remote.as_ref().is_none_or(named);
        let due = text::due(strict, Instant::now());
        if self.screen != Screen::Playing || self.player.is_none() {
            return;
        }
        match due {
            None => {}
            Some(Do::Send(line)) => {
                // It was not typed: the arrow keys do not find it.
                let recent = self.ui.chat.recent.clone();
                self.handle_chat_input(&line);
                self.ui.chat.recent = recent;
            }
            Some(Do::Write(line)) => self.begin_chat_screen(&line, false),
            Some(Do::Refuse) => with(|v| {
                let says =
                    "This server only takes chat you typed. Set the text to \"Write in chat\".";
                v.tell("Auto Text", says);
            }),
        }
    }

    /// `/vision` opens the settings, `/vision hud` the HUD editor and `/vision` with a mod's name
    /// that mod's page; `/oldanimations on`, `off`, `1.7`, `1.8` or `today`. Whether `line` was one of them.
    pub(super) fn vision_says(&mut self, line: &str) -> bool {
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default();
        let name: String = match first {
            "/vision" => words.collect(),
            "/autotext" => "autotext".into(),
            "/oldanimations" => match words.next() {
                None => "oldanimations".into(),
                Some(word) => {
                    let says = vision_client::mods::old::command(word)
                        .unwrap_or("Use on, off, 1.7, 1.8 or today.");
                    with(|v| v.tell("Old Animations", says));
                    return true;
                }
            },
            _ => return false,
        };
        let name = name.to_lowercase();
        match name.as_str() {
            "" => self.open_vision(|v| v.open()),
            "hud" => self.open_vision(|v| v.edit()),
            name => {
                let plain = |s: &str| s.replace(['_', ' '], "").to_lowercase();
                let all = vision_client::modules();
                let found = all.iter().map(|m| m.about());
                match found
                    .filter(|a| !a.id.is_empty())
                    .find(|a| plain(a.name) == name || plain(a.id) == name)
                {
                    Some(about) => self.open_vision(|v| v.open_mod(about.id)),
                    None => with(|v| v.tell("Vision", "There is no mod of that name.")),
                }
            }
        }
        true
    }
}
