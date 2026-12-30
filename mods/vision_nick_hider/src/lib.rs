//! Hides your name, or everyone's, on your own screen: for recordings and streams. A port of
//! NickHider (Polyfrost, GPL-3.0).
use mod_api::{
    ClientChatReceivedEvent, ClientHost, DrawnTextEvent, Flow, Hooks, Registrar,
    RegistrationContext, RenderFramePreEvent, RenderNameTagEvent, SettingChangedEvent,
    text::{Text, TextContent},
};
use std::sync::{Arc, RwLock};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct NickHider in NICKS = ("vision_nick_hider", "Nick Hider", "", Category::Utility) {
        mine: bool = true => Opt::switch("Hide my name").about("Only you see the changed name."),
        name: String = "You".into() => Opt::text("Name to show").only_with("mine"),
        others: bool = false => Opt::switch("Hide other players"),
        prefix: String = "Player-".into() => Opt::text("Their names start with").only_with("others"),
    }
}
static PAGE: Page = Page::new(&NICKS);

/// What each name is shown as.
type Names = Vec<(String, String)>;

/// The same three signs for a name each time.
fn number(name: &str) -> u32 {
    name.bytes().fold(2_166_136_261u32, |hash, byte| (hash ^ u32::from(byte)).wrapping_mul(16_777_619)) % 10_000
}

/// `text` with every name in it replaced where it stands as a word; `None` when there is none.
fn hidden(text: &str, names: &Names) -> Option<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut at = 0;
    let mut changed = false;
    while at < text.len() {
        let here = &text[at..];
        let long = here.find(|c: char| !word(c)).unwrap_or(here.len());
        if long == 0 {
            let next = here.chars().next().map_or(1, char::len_utf8);
            out.push_str(&here[..next]);
            at += next;
            // The letter after a paragraph sign is a colour, not the start of a word.
            if here.starts_with('\u{a7}') && let Some(code) = text[at..].chars().next() {
                out.push(code);
                at += code.len_utf8();
            }
            continue;
        }
        let found = names.iter().find(|(name, _)| *name == here[..long]);
        changed |= found.is_some();
        out.push_str(found.map_or(&here[..long], |(_, shown)| shown));
        at += long;
    }
    changed.then_some(out)
}

/// Hides the names in a text and in all it is made of.
fn hide(text: &mut Text, names: &Names) {
    if let TextContent::Literal(words) = &mut text.content
        && let Some(new) = hidden(words, names)
    {
        *words = new;
    }
    if let TextContent::Translatable { arguments, .. } = &mut text.content {
        arguments.iter_mut().for_each(|part| hide(part, names));
    }
    text.children.iter_mut().for_each(|part| hide(part, names));
}

#[derive(Default)]
pub struct Mod {
    names: RwLock<Arc<Names>>,
}

impl Mod {
    fn names(&self) -> Arc<Names> {
        self.names.read().unwrap_or_else(|e| e.into_inner()).clone()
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
        let set = NICKS.get();
        let me = host.local_player().map(|me| me.uuid());
        let entries = host.client_session().client_tab_list().map(|list| list.entries).unwrap_or_default();
        let names: Names = entries
            .into_iter()
            .filter_map(|entry| {
                let shown = if Some(entry.uuid) == me {
                    set.mine.then(|| set.name.clone())
                } else {
                    set.others.then(|| format!("{}{:04}", set.prefix, number(&entry.name)))
                };
                shown.map(|shown| (entry.name, shown))
            })
            .collect();
        if *self.names() != names {
            *self.names.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(names);
        }
    }

    fn drawn_text(&self, _: &dyn ClientHost, event: &mut DrawnTextEvent<'_>) {
        hide(event.text, &self.names());
    }

    fn client_chat_received(&self, _: &mut dyn ClientHost, event: &mut ClientChatReceivedEvent<'_>) -> Flow {
        hide(event.message, &self.names());
        Flow::Continue
    }

    #[listener(priority = -1000)]
    fn render_name_tag(&self, host: &dyn ClientHost, event: &mut RenderNameTagEvent<'_>) {
        if event.kind != "minecraft:player" {
            return;
        }
        let names = self.names();
        if names.is_empty() {
            return;
        }
        let text = event.text.clone().or_else(|| {
            let uuid = host.entity(event.entity_id)?.known_uuid(host)?;
            let entries = host.client_session().client_tab_list()?.entries;
            Some(entries.into_iter().find(|entry| entry.uuid == uuid)?.display.plain())
        });
        if let Some(new) = text.and_then(|text| hidden(&text, &names)) {
            *event.text = Some(new);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_replaced_where_it_is_a_word() {
        let names = vec![("Steve".to_owned(), "You".to_owned())];
        assert_eq!(hidden("[VIP] Steve: hi Steve2", &names).as_deref(), Some("[VIP] You: hi Steve2"));
        assert_eq!(hidden("\u{a7}aSteve", &names).as_deref(), Some("\u{a7}aYou"));
        assert_eq!(hidden("nobody", &names), None);
        assert_eq!(number("Alex"), number("Alex"));
    }
}
