//! The time, for a mod in Horizon's sandbox, which has no clock of its own: the frames'
//! lengths added up. Until the first frame it stands at zero.
use std::{
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

static MICROS: AtomicU64 = AtomicU64::new(0);

/// A frame took this long (`render_frame_pre`).
pub fn advance(elapsed: Duration) {
    MICROS.fetch_add(elapsed.as_micros() as u64, Ordering::Relaxed);
}

/// The part of [`std::time::Instant`] the mods use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(Duration);

impl Instant {
    pub fn now() -> Self {
        Self(Duration::from_micros(MICROS.load(Ordering::Relaxed)))
    }
    pub fn elapsed(self) -> Duration {
        Self::now().duration_since(self)
    }
    pub fn duration_since(self, earlier: Self) -> Duration {
        self.0.saturating_sub(earlier.0)
    }
    pub fn checked_sub(self, by: Duration) -> Option<Self> {
        self.0.checked_sub(by).map(Self)
    }
}

impl std::ops::Add<Duration> for Instant {
    type Output = Self;
    fn add(self, by: Duration) -> Self {
        Self(self.0 + by)
    }
}
