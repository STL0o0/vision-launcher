//! The switch and the way into the schematics, which are Rustematica (`extras/mods/schematics`).
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use vision_config::{Category, Opt, settings};

settings! {
    pub struct Schematics in SCHEMATICS = ("schematics", "Schematics",
        "Shows .litematic and .schem builds in the world and helps you build them. Rustematica by Unknownday, after Litematica by masa.",
        Category::Render, "enabled", icon = "cube") {
        enabled: bool = true => Opt::switch("Enabled"),
        open: () = () => Opt::button("Your schematics", "Open")
            .about("Or press O in a world. Files from Litematica's schematics folder are in the list already. Its other keys work once you have opened it or placed something; change them in Options, Controls.").needs("enabled"),
    }
}

static WANTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn press(key: &str) -> bool {
    if key == "open" {
        WANTED.store(true, Relaxed);
    }
    key == "open"
}

/// Whether the player asked for the schematics' own menu since this was last called.
pub fn wanted() -> bool {
    WANTED.load(Relaxed) && WANTED.swap(false, Relaxed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_button_opens_it_once() {
        assert!(!super::press("enabled"));
        assert!(super::press("open"));
        assert!(super::wanted());
        assert!(!super::wanted());
    }
}
