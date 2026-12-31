//! End crystals without the wait for the server: one you hit is gone at once, so the next one can
//! be placed on the next click. Vision's own, off until it is asked for.
use std::time::Duration;
use vision_config::{Category, Opt, settings};

settings! {
    pub struct CrystalOptimizer in CRYSTAL_OPTIMIZER = ("crystal_optimizer", "Crystal Optimizer",
        "An end crystal you hit is gone at once instead of after your ping. Some servers don't allow it, so read their rules first.",
        Category::Combat, "enabled", icon = "cube") {
        enabled: bool = false => Opt::switch("Enabled"),
    }
}

/// How long a crystal that was hit stays away without a word from the server. After that it
/// survived, in a protected place for example, and is shown again.
pub fn patience(ping: Option<i64>) -> Duration {
    let ping = ping.unwrap_or(0).clamp(0, 1000) as u64;
    Duration::from_millis((ping * 3).max(600))
}

/// Whether a hit this strong breaks a crystal: weakness can take all of it.
pub fn breaks(damage: f32) -> bool {
    CRYSTAL_OPTIMIZER.get().enabled && damage > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_off_until_asked_for_and_waits_longer_with_a_slow_connection() {
        assert!(!breaks(1.0));
        assert_eq!(patience(None), Duration::from_millis(600));
        assert_eq!(patience(Some(400)), Duration::from_millis(1200));
        assert_eq!(patience(Some(90_000)), Duration::from_millis(3000));
    }
}
