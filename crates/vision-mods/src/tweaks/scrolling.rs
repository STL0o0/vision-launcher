//! What the mouse wheel does to the hotbar. A port of ScrollTweaks (Polyfrost, LGPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct HotbarScrolling in HOTBAR_SCROLLING = ("hotbar_scrolling", "Hotbar Scrolling",
        "Turns the hotbar's scrolling off or round, or stops it at the ends.",
        Category::Utility, "enabled", icon = "sort") {
        enabled: bool = false => Opt::switch("Enabled"),
        off: bool = false => Opt::switch("Don't scroll").about("The wheel doesn't change your slot.").needs("enabled"),
        invert: bool = false => Opt::switch("The other way round").needs("enabled"),
        stop: bool = false => Opt::switch("Stop at the ends")
            .about("Doesn't go from the last slot to the first or back.").needs("enabled"),
    }
}

/// The slot (0 to 8) a turn of the wheel by `steps` goes to from `slot`, where Minecraft goes to
/// `next(steps)`.
pub fn slot(slot: usize, steps: i32, next: impl Fn(i32) -> usize) -> usize {
    let set = HOTBAR_SCROLLING.get();
    go(&set, slot, steps, next)
}

fn go(set: &HotbarScrolling, slot: usize, steps: i32, next: impl Fn(i32) -> usize) -> usize {
    if !set.enabled {
        return next(steps);
    }
    if set.off {
        return slot;
    }
    let steps = if set.invert { -steps } else { steps };
    let to = next(steps);
    // Up the wheel is down the slots.
    let wraps = match steps.signum() {
        1 => to > slot,
        -1 => to < slot,
        _ => false,
    };
    if set.stop && wraps { slot } else { to }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_does_as_it_is_told() {
        let from =
            |slot: usize| move |steps: i32| (slot as i32 - steps.signum()).rem_euclid(9) as usize;
        let mut set = HotbarScrolling::default();
        assert_eq!(go(&set, 0, 1, from(0)), 8);
        set.enabled = true;
        assert_eq!(go(&set, 0, 1, from(0)), 8);
        set.stop = true;
        assert_eq!(go(&set, 0, 1, from(0)), 0);
        assert_eq!(go(&set, 8, -1, from(8)), 8);
        assert_eq!(go(&set, 4, -1, from(4)), 5);
        set.invert = true;
        assert_eq!(go(&set, 4, -1, from(4)), 3);
        assert_eq!(go(&set, 0, -1, from(0)), 0);
        set.off = true;
        assert_eq!(go(&set, 4, -1, from(4)), 4);
    }
}
