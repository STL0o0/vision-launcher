//! Says a line of yours, or runs a command, with one key.
//!
//! AutoText. Copyright (C) Polyfrost Inc. and contributors, AGPL-3.0; ported to Rust for Vision.
use mod_api::{ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent};
use vision_config::{Category, Keybind, Opt, Page, clock, settings};

const ID: &str = "vision_auto_text";

settings! {
    pub struct AutoText in AUTO_TEXT = ("vision_auto_text", "Auto Text", "", Category::Utility) {
        text_1: String = String::new() => Opt::text("Text 1").about("A message, or a command with its /."),
        key_1: Keybind = Keybind::none() => Opt::keys("Say text 1"),
        text_2: String = String::new() => Opt::text("Text 2").about("A message, or a command with its /."),
        key_2: Keybind = Keybind::none() => Opt::keys("Say text 2"),
        text_3: String = String::new() => Opt::text("Text 3").about("A message, or a command with its /."),
        key_3: Keybind = Keybind::none() => Opt::keys("Say text 3"),
        text_4: String = String::new() => Opt::text("Text 4").about("A message, or a command with its /."),
        key_4: Keybind = Keybind::none() => Opt::keys("Say text 4"),
        text_5: String = String::new() => Opt::text("Text 5").about("A message, or a command with its /."),
        key_5: Keybind = Keybind::none() => Opt::keys("Say text 5"),
        text_6: String = String::new() => Opt::text("Text 6").about("A message, or a command with its /."),
        key_6: Keybind = Keybind::none() => Opt::keys("Say text 6"),
        open: bool = false => Opt::switch("Write it only")
            .about("Opens the chat with the text in it, so that you can change it first."),
    }
}
static PAGE: Page = Page::new(&AUTO_TEXT);

#[derive(Default)]
pub struct Mod;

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
        let set = AUTO_TEXT.get();
        let texts = [&set.text_1, &set.text_2, &set.text_3, &set.text_4, &set.text_5, &set.text_6];
        for (n, text) in texts.into_iter().enumerate() {
            // One press is one line: servers mute for more.
            if !host.consume_click(ID, &format!("key_{}", n + 1)) || !host.playing() || text.trim().is_empty() {
                continue;
            }
            let said = if set.open { host.open_chat(text) } else { host.send_chat(text) };
            if let Err(why) = said {
                let _ = host.chat_line(mod_api::text::Text::literal(why));
            }
        }
    }
}
