//! Going from one thing to the next: the old one fades out while the new one comes in.

/// How long it takes in seconds.
pub const LONG: f64 = 0.35;

#[derive(Clone, Debug)]
pub struct Turn<T> {
    now: Option<T>,
    old: Option<T>,
    since: f64,
}

impl<T> Default for Turn<T> {
    fn default() -> Self {
        Self {
            now: None,
            old: None,
            since: f64::NEG_INFINITY,
        }
    }
}

impl<T: Clone + PartialEq> Turn<T> {
    /// What is left of the one before `to`, and how far `to` has come in, 0 to 1. Another change
    /// on the way starts from what is there by then, and `soft` off jumps.
    pub fn look(&mut self, to: &T, seconds: f64, soft: bool) -> (Option<&T>, f32) {
        if self.now.as_ref() != Some(to) {
            self.old = self.now.replace(to.clone());
            self.since = seconds;
        }
        let share = ((seconds - self.since) / LONG).clamp(0.0, 1.0) as f32;
        if !soft || share >= 1.0 {
            self.old = None;
        }
        if self.old.is_none() {
            return (None, 1.0);
        }
        (self.old.as_ref(), share * share * (3.0 - 2.0 * share))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_fades_and_a_skip_forgets_what_was_before() {
        let mut turn = Turn::default();
        assert_eq!(turn.look(&1, 10.0, true), (None, 1.0), "the first one is simply there");
        assert_eq!(turn.look(&1, 11.0, true), (None, 1.0), "pausing and seeking change nothing");
        assert_eq!(turn.look(&2, 12.0, true), (Some(&1), 0.0));
        let (old, half) = turn.look(&2, 12.0 + LONG / 2.0, true);
        assert!(old == Some(&1) && (half - 0.5).abs() < 0.01);
        assert_eq!(turn.look(&3, 12.2, true), (Some(&2), 0.0), "1 is gone");
        assert_eq!(turn.look(&3, 13.0, true), (None, 1.0));
        assert_eq!(turn.look(&4, 14.0, false), (None, 1.0), "without animations it jumps");
    }
}
