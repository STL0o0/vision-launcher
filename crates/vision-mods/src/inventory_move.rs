//! Walking while an inventory or a chest is open. Vision's own.
use std::sync::atomic::{AtomicBool, Ordering};
use vision_config::{Category, Opt, settings};

settings! {
    pub struct InventoryMove in INVENTORY_MOVE = ("inventory_move", "Inventory Move",
        "Keep walking while you sort your inventory or a chest. Off on Hypixel, which doesn't allow it.",
        Category::Utility, "enabled", icon = "move") {
        enabled: bool = false => Opt::switch("Enabled").about("Typing into a search box doesn't move you."),
        jump: bool = true => Opt::switch("Jump too").needs("enabled"),
        sneak: bool = false => Opt::switch("Sneak too")
            .about("Shift also moves whole stacks, so you would sneak whenever you do that.").needs("enabled"),
    }
}

pub const REFUSED: &str = "Inventory Move is disabled on Hypixel.";

static REFUSES: AtomicBool = AtomicBool::new(false);

/// Whether the player is on a server that doesn't allow it. True once when they join one with it
/// switched on, to say so. What they chose stays as it is (`vision_config::refuse`).
pub fn server(refuses: bool) -> bool {
    !REFUSES.swap(refuses, Ordering::Relaxed) && refuses && INVENTORY_MOVE.kept().enabled
}

/// What moves the player with a menu open: nothing, or walking, jumping and sneaking.
pub fn moves(menu: bool, typing: bool) -> Option<(bool, bool)> {
    let set = INVENTORY_MOVE.get();
    let may = set.enabled && !REFUSES.load(Ordering::Relaxed);
    (may && menu && !typing).then_some((set.jump, set.sneak))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypixel_turns_it_off_and_gives_it_back() {
        INVENTORY_MOVE.change(|set| set.enabled = true);
        assert!(!server(false));
        assert_eq!(moves(true, false), Some((true, false)));
        assert_eq!((moves(true, true), moves(false, false)), (None, None));
        assert!(server(true), "said once");
        assert!(!server(true), "and not again in the next lobby");
        assert_eq!(moves(true, false), None);
        assert!(INVENTORY_MOVE.get().enabled, "the choice is kept");
        server(false);
        assert!(moves(true, false).is_some());
        INVENTORY_MOVE.change(|set| set.enabled = false);
        assert!(!server(true), "nothing to say to somebody who doesn't use it");
        server(false);
        assert_eq!(moves(true, false), None);
    }
}
