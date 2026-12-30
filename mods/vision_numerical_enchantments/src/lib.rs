//! Levels of enchantments as numbers, or as Roman numerals however high they are. A port of
//! NumericalEnchantments (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Hooks, ItemTooltipEvent, Registrar, RegistrationContext, RenderFramePreEvent,
    SettingChangedEvent, text::TextContent,
};
use vision_config::{Category, Opt, Page, clock, settings};

settings! {
    pub struct Numerals in NUMERALS = ("vision_numerical_enchantments", "Numerical Enchantments", "", Category::Utility) {
        numbers: bool = true => Opt::switch("Numbers")
            .about("Sharpness 5 rather than Sharpness V. Off, levels Minecraft has no name for, such as 12, are Roman numerals too."),
    }
}
static PAGE: Page = Page::new(&NUMERALS);

fn roman(mut n: u32) -> String {
    const PARTS: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, letters) in PARTS {
        while n >= value {
            out += letters;
            n -= value;
        }
    }
    out
}

/// The language's text for `key`, or the key itself, as Minecraft shows it.
fn worded(translate: &dyn Fn(&str) -> Option<String>, key: String) -> String {
    translate(&key).unwrap_or(key)
}

/// `line` with the level at its end, or before a potion's time in brackets, written out. Horizon
/// gives a tooltip as finished text, so the level is found by what the language calls it. `levels`
/// are those of the item's enchantments. None if there is no level in it.
fn rewrite(line: &str, levels: &[u32], potion: bool, numbers: bool, translate: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let shown = |level: u32| if numbers { level.to_string() } else { roman(level) };
    for &level in levels {
        let word = worded(translate, format!("enchantment.level.{level}"));
        if let Some(name) = line.strip_suffix(&word).filter(|name| name.ends_with(' ')) {
            return Some(format!("{name}{}", shown(level)));
        }
    }
    if !potion {
        return None;
    }
    let (effect, time) = line.split_at(line.find(" (").unwrap_or(line.len()));
    let (name, word) = effect.rsplit_once(' ')?;
    // A potion's amplifier is one less than its level; the language names five of them.
    let amplifier = match word.strip_prefix("potion.potency.") {
        Some(n) => n.parse().ok()?,
        None => (1..=5).find(|n| translate(&format!("potion.potency.{n}")).as_deref() == Some(word))?,
    };
    Some(format!("{name} {}{time}", shown(amplifier + 1)))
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

    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        let numbers = NUMERALS.get().numbers;
        let levels: Vec<u32> =
            event.stack.enchantments().into_iter().chain(event.stack.stored_enchantments()).map(|(_, level)| level).collect();
        let potion = ["potion", "splash_potion", "lingering_potion", "tipped_arrow"].iter().any(|id| {
            let id = mod_api::Identifier::parse(&format!("minecraft:{id}"));
            id.ok().and_then(|id| host.item_key(&id)) == Some(event.stack.item())
        });
        if levels.is_empty() && !potion {
            return;
        }
        // The first line is the item's name.
        for (line, _) in event.lines.iter_mut().skip(1) {
            if let Some(text) = rewrite(&line.plain(), &levels, potion, numbers, &|key| host.translate(key)) {
                line.content = TextContent::Literal(text);
                line.children.clear();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_written_out() {
        let english = |key: &str| match key {
            "enchantment.level.3" => Some("III".to_owned()),
            "enchantment.level.5" => Some("V".to_owned()),
            "potion.potency.1" => Some("II".to_owned()),
            _ => None,
        };
        let one = |line: &str, levels: &[u32], potion, numbers| rewrite(line, levels, potion, numbers, &english);
        assert_eq!(one("Sharpness V", &[3, 5], false, true).as_deref(), Some("Sharpness 5"));
        assert_eq!(one("Looting III", &[3, 5], false, true).as_deref(), Some("Looting 3"));
        assert_eq!(one("Mending", &[1], false, true), None);
        assert_eq!(one("Sharpness enchantment.level.12", &[12], false, false).as_deref(), Some("Sharpness XII"));
        assert_eq!(one("Speed II (1:30)", &[], true, true).as_deref(), Some("Speed 2 (1:30)"));
        assert_eq!(one("Night Vision (3:00)", &[], true, true), None);
        assert_eq!(one("Speed potion.potency.6", &[], true, true).as_deref(), Some("Speed 7"));
    }
}
