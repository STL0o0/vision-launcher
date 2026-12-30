//! Levels of enchantments as numbers, or as Roman numerals however high they are. A port of
//! NumericalEnchantments (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Hooks, ItemTooltipEvent, Registrar, RegistrationContext, RenderFramePreEvent,
    SettingChangedEvent, Text, text::TextContent,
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

/// The level a language's key stands for: `enchantment.level.5`, or a potion's `potion.potency.4`,
/// which is one less than its level.
fn level(key: &str) -> Option<u32> {
    if let Some(n) = key.strip_prefix("enchantment.level.") {
        return n.parse().ok();
    }
    let n: u32 = key.strip_prefix("potion.potency.")?.parse().ok()?;
    (n > 0).then_some(n + 1)
}

/// Writes the levels in a text out.
fn write(text: &mut Text, numbers: bool) {
    let found = match &mut text.content {
        TextContent::Translatable { key, arguments, .. } => {
            arguments.iter_mut().for_each(|part| write(part, numbers));
            level(key)
        }
        _ => None,
    };
    if let Some(level) = found {
        let shown = if numbers { level.to_string() } else { roman(level) };
        text.content = TextContent::Literal(shown);
    }
    text.children.iter_mut().for_each(|part| write(part, numbers));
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

    fn item_tooltip(&self, _: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        let numbers = NUMERALS.get().numbers;
        for (line, _) in event.lines.iter_mut() {
            write(line, numbers);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_numbers() {
        let level_of = |key: &str| Text::translate(key, Vec::new());
        let mut line = level_of("enchantment.minecraft.sharpness")
            .append(Text::literal(" "))
            .append(level_of("enchantment.level.5"));
        write(&mut line, true);
        assert_eq!(line.children[1].plain(), "5");
        let mut potion = Text::translate("potion.withAmplifier", vec![level_of("potion.potency.1")]);
        write(&mut potion, false);
        let TextContent::Translatable { arguments, .. } = &potion.content else {
            panic!("the effect keeps its name");
        };
        assert_eq!(arguments[0].plain(), "II");
        assert_eq!(roman(12), "XII");
    }
}
