//! Emoji by their name: `:heart:` becomes a heart as you send it. After
//! PolyPlus's chat emoji (Polyfrost, GPL-3.0).
use mod_api::{ClientChatEvent, ClientHost, Flow, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Emoji in EMOJI = ("vision_chat_emoji", "Chat Emoji", "", Category::Utility) {
        names: bool = true => Opt::switch("Names").about(":heart:, :skull:, :fire: and more."),
        faces: bool = false => Opt::switch("Faces of letters too").about("<3, :) and :( as well."),
    }
}
static PAGE: Page = Page::new(&EMOJI);

/// Signs that Minecraft's own font has, so that everybody sees them.
const NAMES: &[(&str, &str)] = &[
    ("heart", "\u{2764}"), ("skull", "\u{2620}"), ("star", "\u{2605}"), ("sparkles", "\u{2728}"),
    ("sun", "\u{2600}"), ("cloud", "\u{2601}"), ("umbrella", "\u{2602}"), ("snowman", "\u{2603}"),
    ("snowflake", "\u{2744}"), ("comet", "\u{2604}"), ("zap", "\u{26a1}"), ("fire", "\u{1f525}"),
    ("smile", "\u{263a}"), ("frown", "\u{2639}"), ("check", "\u{2714}"), ("x", "\u{2718}"),
    ("sword", "\u{1f5e1}"), ("swords", "\u{2694}"), ("pickaxe", "\u{26cf}"), ("bow", "\u{1f3f9}"),
    ("shield", "\u{1f6e1}"), ("trident", "\u{1f531}"), ("potion", "\u{1f9ea}"), ("flag", "\u{2691}"),
    ("music", "\u{266b}"), ("note", "\u{266a}"), ("peace", "\u{262e}"), ("yinyang", "\u{262f}"),
    ("flower", "\u{2740}"), ("crown", "\u{265b}"), ("king", "\u{265a}"), ("knight", "\u{265e}"),
    ("dice", "\u{2684}"), ("recycle", "\u{267b}"), ("warning", "\u{26a0}"), ("hourglass", "\u{231b}"),
    ("watch", "\u{231a}"), ("mail", "\u{2709}"), ("pencil", "\u{270e}"), ("scissors", "\u{2702}"),
    ("left", "\u{2190}"), ("up", "\u{2191}"), ("right", "\u{2192}"), ("down", "\u{2193}"),
    ("point", "\u{261e}"), ("victory", "\u{270c}"), ("infinity", "\u{221e}"), ("degree", "\u{b0}"),
];
const FACES: &[(&str, &str)] = &[("<3", "\u{2764}"), (":)", "\u{263a}"), (":(", "\u{2639}")];

fn named(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while let Some(start) = rest.find(':') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let found = rest[1..].find(':').and_then(|end| {
            let name = rest[1..=end].to_lowercase();
            let sign = NAMES.iter().find(|(known, _)| *known == name)?.1;
            Some((sign, end + 2))
        });
        let (sign, long) = found.unwrap_or((":", 1));
        out.push_str(sign);
        rest = &rest[long..];
    }
    out + rest
}

fn faced(message: &str) -> String {
    let words = message.split(' ').map(|word| {
        FACES.iter().find(|(face, _)| *face == word).map_or(word, |(_, sign)| sign)
    });
    words.collect::<Vec<_>>().join(" ")
}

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
    }

    fn client_chat(&self, _: &mut dyn ClientHost, event: &mut ClientChatEvent<'_>) -> Flow {
        let set = EMOJI.get();
        // A command goes as it was typed.
        if !event.message.starts_with('/') {
            if set.names {
                *event.message = named(event.message);
            }
            if set.faces {
                *event.message = faced(event.message);
            }
        }
        Flow::Continue
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_names_become_signs_and_the_rest_stays() {
        assert_eq!(named("a :heart: b :Skull::star:"), "a \u{2764} b \u{2620}\u{2605}");
        assert_eq!(named("at 12:30:15 :nothing: :"), "at 12:30:15 :nothing: :");
        assert_eq!(faced("i <3 you :) <3x"), "i \u{2764} you \u{263a} <3x");
    }
}
