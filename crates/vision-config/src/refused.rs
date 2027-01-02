//! Mods a server doesn't allow. While the player is there every one of them reads as switched off,
//! whoever asks and whatever the file says, and nothing can switch it on. What the player chose is
//! kept, and is back when they leave.
use std::sync::{
    Mutex, RwLock,
    atomic::{AtomicU64, Ordering},
};

static REFUSED: RwLock<&'static [&'static str]> = RwLock::new(&[]);
static RISKY: RwLock<&'static [&'static str]> = RwLock::new(&[]);
/// Goes up with every change: odd while something is refused.
static TURN: AtomicU64 = AtomicU64::new(0);
static CHANGE: Mutex<()> = Mutex::new(());

/// From now on these mods, by their ids, can't be on. None lets go of them.
pub fn refuse(ids: &'static [&'static str]) {
    let _one = CHANGE.lock().unwrap_or_else(|e| e.into_inner());
    if *REFUSED.read().unwrap_or_else(|e| e.into_inner()) == ids {
        return;
    }
    *REFUSED.write().unwrap_or_else(|e| e.into_inner()) = ids;
    let turn = TURN.load(Ordering::Acquire);
    let next = turn + 1;
    TURN.store(next + u64::from((next % 2 == 1) == ids.is_empty()), Ordering::Release);
}

pub fn refused(id: &str) -> bool {
    TURN.load(Ordering::Acquire) % 2 == 1
        && REFUSED.read().unwrap_or_else(|e| e.into_inner()).contains(&id)
}

/// These work, but the server the player is on may not want them.
pub fn warn(ids: &'static [&'static str]) {
    *RISKY.write().unwrap_or_else(|e| e.into_inner()) = ids;
}

pub fn risky(id: &str) -> bool {
    RISKY.read().unwrap_or_else(|e| e.into_inner()).contains(&id)
}

/// A number that changes when what is refused does.
pub(crate) fn turn() -> u64 {
    TURN.load(Ordering::Acquire)
}
