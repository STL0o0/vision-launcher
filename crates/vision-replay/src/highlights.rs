//! The moments worth a clip: combos, kills and broken beds, found as they happen.
use crate::{file::Clip, timeline::TICKS_PER_SECOND};
use std::collections::HashMap;

const HIT_CONFIRM_TICKS: i32 = 10;
const COMBO_TIMEOUT_TICKS: i32 = 60;
const KILL_CREDIT_TICKS: i32 = 100;
const DUPLICATE_TICKS: i32 = 40;
const BREAK_CONFIRM_TICKS: i32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Combo,
    Kill,
    FinalKill,
    Bed,
}

impl Kind {
    pub const ALL: [Self; 4] = [Self::Combo, Self::Kill, Self::FinalKill, Self::Bed];
    pub const fn colour(self) -> u32 {
        match self {
            Self::Combo => 0xFFAA00,
            Self::Kill => 0xFF5555,
            Self::FinalKill => 0xFF55FF,
            Self::Bed => 0x55FFFF,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Self::Combo => "Combo",
            Self::Kill => "Kill",
            Self::FinalKill => "Final kill",
            Self::Bed => "Bed broken",
        }
    }
}

/// What a chat line says `name` did.
pub fn classify(text: &str, name: &str) -> Option<Kind> {
    if name.is_empty() || text.contains(':') || text.starts_with(name) || !says_by(text, name) {
        return None;
    }
    let lower = text.to_lowercase();
    Some(if lower.contains("bed") {
        Kind::Bed
    } else if lower.contains("final kill") {
        Kind::FinalKill
    } else {
        Kind::Kill
    })
}

/// "by `name`", as words of their own.
fn says_by(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let phrase = format!("by {name}");
    text.match_indices(&phrase).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + phrase.len()..].chars().next();
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

/// The clip around something that happened at `now`, `seconds` of it after.
pub fn clip_around(now: i32, seconds: i32, length: i32) -> Clip {
    let end = now + seconds.min(length) * TICKS_PER_SECOND;
    Clip::new((end - length * TICKS_PER_SECOND).max(0), end)
}

#[derive(Debug, Default)]
pub struct Detector {
    marked: HashMap<Kind, i32>,
    /// When this player last hit each.
    hit: HashMap<i32, i32>,
    beds: HashMap<[i32; 3], i32>,
    target: Option<(i32, i32)>,
    last_hit: Option<i32>,
    combo: i32,
    found: Vec<(Kind, i32)>,
}

impl Detector {
    pub fn attacked(&mut self, entity: i32, now: i32) {
        self.target = Some((entity, now));
    }

    pub fn damaged(&mut self, entity: i32, own: i32, now: i32, combo_hits: i32) {
        if entity == own {
            self.combo = 0;
            return;
        }
        let confirmed =
            |(target, at): (i32, i32)| target == entity && now - at <= HIT_CONFIRM_TICKS;
        if !self.target.is_some_and(confirmed) {
            return;
        }
        if self
            .last_hit
            .is_none_or(|at| now - at > COMBO_TIMEOUT_TICKS)
        {
            self.combo = 0;
        }
        self.last_hit = Some(now);
        self.hit.insert(entity, now);
        self.combo += 1;
        if self.combo == combo_hits {
            self.detected(Kind::Combo, now);
        }
    }

    pub fn bed_broken(&mut self, at: [i32; 3], now: i32) {
        self.beds.insert(at, now);
    }

    pub fn message(&mut self, text: &str, name: &str, now: i32) {
        if let Some(kind) = classify(text, name) {
            self.detected(kind, now);
        }
    }

    pub fn tick(&mut self, now: i32, dead: impl Fn(i32) -> bool, bed: impl Fn([i32; 3]) -> bool) {
        let mut killed = false;
        self.hit.retain(|entity, at| {
            let credited = now - *at <= KILL_CREDIT_TICKS;
            let died = credited && dead(*entity);
            killed |= died;
            credited && !died
        });
        let mut broken = false;
        self.beds.retain(|at, tick| {
            let confirmed = now - *tick >= BREAK_CONFIRM_TICKS;
            broken |= confirmed && !bed(*at);
            !confirmed
        });
        if killed {
            self.detected(Kind::Kill, now);
        }
        if broken {
            self.detected(Kind::Bed, now);
        }
    }

    fn detected(&mut self, kind: Kind, now: i32) {
        // The death and the message about it are one kill.
        let same = if kind == Kind::FinalKill {
            Kind::Kill
        } else {
            kind
        };
        let last = self.marked.get(&same);
        if last.is_some_and(|last| now - last < DUPLICATE_TICKS) {
            return;
        }
        self.marked.insert(same, now);
        self.found.push((kind, now));
    }

    /// What was found since this was last asked.
    pub fn take(&mut self) -> Vec<(Kind, i32)> {
        std::mem::take(&mut self.found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const OWN: i32 = 1;
    const ENEMY: i32 = 2;

    #[derive(Default)]
    struct Fight(Detector, Vec<(Kind, i32)>);
    impl Fight {
        fn hit(&mut self, now: i32) {
            self.0.attacked(ENEMY, now);
            self.0.damaged(ENEMY, OWN, now, 5);
        }
        fn hits(&mut self, from: i32, count: i32) {
            (0..count).for_each(|i| self.hit(from + i * 10));
        }
        fn tick(&mut self, now: i32, dead: bool, bed: bool) {
            self.0.tick(now, |_| dead, |_| bed);
        }
        fn message(&mut self, text: &str, now: i32) {
            self.0.message(text, "Alex", now);
        }
        fn found(&mut self) -> &[(Kind, i32)] {
            self.1.extend(self.0.take());
            &self.1
        }
    }

    #[test]
    fn the_fifth_hit_is_a_combo() {
        let mut fight = Fight::default();
        fight.hits(0, 4);
        assert_eq!(fight.found(), []);
        fight.hits(40, 2);
        assert_eq!(fight.found(), [(Kind::Combo, 40)]);
    }

    #[test]
    fn a_long_gap_or_a_hit_taken_starts_the_count_again() {
        let mut fight = Fight::default();
        fight.hits(0, 4);
        fight.hit(90);
        assert_eq!(fight.found(), [(Kind::Combo, 90)]);
        let mut late = Fight::default();
        late.hits(0, 4);
        late.hits(91, 4);
        assert_eq!(late.found(), []);
        late.hit(131);
        assert_eq!(late.found(), [(Kind::Combo, 131)]);
        let mut hurt = Fight::default();
        hurt.hits(0, 4);
        hurt.0.damaged(OWN, OWN, 35, 5);
        hurt.hits(40, 4);
        assert_eq!(hurt.found(), []);
        hurt.hit(80);
        assert_eq!(hurt.found(), [(Kind::Combo, 80)]);
    }

    #[test]
    fn a_kill_needs_a_hit_and_a_death_soon_after() {
        let mut fight = Fight::default();
        fight.0.attacked(ENEMY, 0);
        fight.0.damaged(ENEMY + 1, OWN, 1, 5);
        fight.0.damaged(ENEMY, OWN, 11, 5);
        fight.tick(12, true, false);
        assert_eq!(fight.found(), []);
        fight.0.attacked(ENEMY, 20);
        fight.0.damaged(ENEMY, OWN, 30, 5);
        fight.tick(31, true, false);
        assert_eq!(fight.found(), [(Kind::Kill, 31)]);
        for (death, kills) in [(100, 1), (101, 0)] {
            let mut fight = Fight::default();
            fight.hit(0);
            fight.tick(50, false, false);
            fight.tick(death, true, false);
            assert_eq!(fight.found().len(), kills);
        }
    }

    #[test]
    fn a_broken_bed_is_confirmed_ten_ticks_later() {
        let mut fight = Fight::default();
        fight.0.bed_broken([7; 3], 0);
        fight.tick(9, false, false);
        assert_eq!(fight.found(), []);
        fight.tick(10, false, false);
        assert_eq!(fight.found(), [(Kind::Bed, 10)]);
        let mut denied = Fight::default();
        denied.0.bed_broken([7; 3], 0);
        denied.tick(10, false, true);
        denied.tick(20, false, false);
        assert_eq!(denied.found(), []);
    }

    #[test]
    fn one_thing_is_told_once() {
        let mut fight = Fight::default();
        for now in [0, 39, 40] {
            fight.message("Steve was slain by Alex", now);
        }
        assert_eq!(fight.found(), [(Kind::Kill, 0), (Kind::Kill, 40)]);
        let mut last = Fight::default();
        last.message("Steve was slain by Alex", 0);
        last.message("Red Bed was destroyed by Alex", 1);
        last.message("Steve fell. FINAL KILL by Alex", 10);
        last.message("Steve fell. FINAL KILL by Alex", 40);
        let found = [(Kind::Kill, 0), (Kind::Bed, 1), (Kind::FinalKill, 40)];
        assert_eq!(last.found(), found);
    }

    #[test]
    fn chat_lines_say_who_did_it() {
        for (text, name, kind) in [
            (
                "BED DESTRUCTION > Red Bed was torn apart by Alex!",
                "Alex",
                Some(Kind::Bed),
            ),
            (
                "Steve was knocked off by Alex. FINAL KILL!",
                "Alex",
                Some(Kind::FinalKill),
            ),
            ("Steve was slain by Alex", "Alex", Some(Kind::Kill)),
            ("<Steve> killed by Alex: gg", "Alex", None),
            ("Alex was slain by Alex", "Alex", None),
            ("Steve was slain by Alexander", "Alex", None),
            ("Steve was slain by Zombie", "Alex", None),
            ("Steve was slain by A.ex", "A.ex", Some(Kind::Kill)),
            ("Steve was slain by Alex", "A.ex", None),
        ] {
            assert_eq!(classify(text, name), kind, "{text}");
        }
    }

    #[test]
    fn a_clip_ends_a_while_after_its_moment() {
        assert_eq!(clip_around(1000, 3, 30), Clip::new(460, 1060));
        assert_eq!(clip_around(100, 3, 30), Clip::new(0, 160));
        assert_eq!(clip_around(1000, 15, 5), Clip::new(1000, 1100));
        assert_eq!(clip_around(1000, 0, 25), Clip::new(500, 1000));
    }
}
