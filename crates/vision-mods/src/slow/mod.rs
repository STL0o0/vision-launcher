//! Finds the mod that costs frames. A port of PolyDebug (Polyfrost, GPL-3.0-only): it measures
//! the game without and with the mods, then halves them until one is left. PolyDebug starts the
//! game anew for each measurement; Vision's mods can be switched while it runs, which takes a
//! minute or two instead of an hour.
mod search;
#[cfg(test)]
mod tests;

pub use search::{Outcome, Search, Verdict};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use vision_config::{Category, Opt, option::Level, settings};

settings! {
    pub struct SlowMods in SLOW_MODS = ("slow_mods", "Slow Mod Finder",
        "Finds out which of your mods costs FPS, by trying them in halves.",
        Category::Performance, icon = "search") {
        how: () = () => Opt::info(Level::Info, "Stand still somewhere usual in a world and press Start. Your mods switch on and off for a minute or two and end up as they were. Opening a menu stops it."),
        start: () = () => Opt::button("Find the slow mod", "Start"),
        report: () = () => Opt::button("The last report", "Open"),
        all: bool = true => Opt::switch("Look for more than one").about("Goes on after the first, without it."),
        settle: f32 = 3.0 => Opt::slider("Wait after a switch", 1.0, 20.0).step(1.0).unit(" s").at("General", "Measuring"),
        measure: f32 = 5.0 => Opt::slider("Measure for", 2.0, 60.0).step(1.0).unit(" s").about("Longer is more certain.").at("General", "Measuring"),
        runs: f32 = 3.0 => Opt::slider("Measurements to compare with", 2.0, 6.0).step(1.0).at("General", "Measuring"),
        repeats: f32 = 3.0 => Opt::slider("Tries when it is close", 1.0, 6.0).step(1.0).at("General", "Measuring"),
    }
}

/// Whether the frame rate is let run free for now.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// Whether it is being measured: nothing may hold the frame rate back meanwhile.
pub fn running() -> bool {
    RUNNING.load(Relaxed)
}

/// Runs of the same mods that differ by more than this part say nothing.
const UNSTABLE: f64 = 0.25;
const MOST_EXTRA: usize = 3;

/// How it ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conclusion {
    Found,
    /// Without the mods it isn't faster.
    NoLoss,
    /// It is, but no single mod is to blame.
    Spread,
    /// The measurements don't agree with each other.
    Unstable,
    /// Halves kept being too close to call.
    Halted,
}

struct Culprit {
    at: usize,
    alone: bool,
}

struct Test {
    round: usize,
    what: &'static str,
    mods: usize,
    fps: f64,
    verdict: Verdict,
}

/// The run being measured.
struct Run {
    from: f64,
    /// When it began to count, once it did.
    counting: Option<f64>,
    frames: u32,
    /// Where the current half second began, and its frames; and the ones before as rates.
    slice: (f64, u32),
    slices: Vec<f64>,
}

enum Phase {
    /// Measures without and with the mods, in turn.
    Compare,
    Search(Search),
    Done(Conclusion),
}

/// What has to happen after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Nothing.
    Go,
    /// Switch the mods to [`Finder::on`].
    Switch,
    /// It is over; the mods go back to how they were.
    Done,
}

pub struct Finder {
    names: Vec<String>,
    set: SlowMods,
    /// The mods still in question.
    left: Vec<usize>,
    on: Vec<bool>,
    phase: Phase,
    run: Run,
    without: Vec<f64>,
    /// With those still in question.
    with: Vec<f64>,
    /// With all of them.
    all: Vec<f64>,
    /// The tries at the search's current half.
    tries: Vec<f64>,
    oracle: Option<search::Oracle>,
    swing: f64,
    round: usize,
    done_runs: usize,
    culprits: Vec<Culprit>,
    tests: Vec<Test>,
    began: f64,
    ended: f64,
}

impl Finder {
    pub fn new(names: Vec<String>, set: SlowMods, now: f64) -> Self {
        RUNNING.store(true, Relaxed);
        Self {
            left: (0..names.len()).collect(),
            on: vec![false; names.len()],
            names,
            set,
            phase: Phase::Compare,
            run: Run::new(now),
            without: Vec::new(),
            with: Vec::new(),
            all: Vec::new(),
            tries: Vec::new(),
            oracle: None,
            swing: 0.0,
            round: 1,
            done_runs: 0,
            culprits: Vec::new(),
            tests: Vec::new(),
            began: now,
            ended: now,
        }
    }

    /// Which mods are on for now, in the order of the names given.
    pub fn on(&self) -> &[bool] {
        &self.on
    }

    /// A frame reached the screen at `now`, in seconds.
    pub fn frame(&mut self, now: f64) -> Next {
        if matches!(self.phase, Phase::Done(_)) {
            return Next::Done;
        }
        let (settle, measure) = (f64::from(self.set.settle), f64::from(self.set.measure));
        let Some(fps) = self.run.frame(now, settle, measure) else {
            return Next::Go;
        };
        self.swing = self.swing.max(self.run.swing());
        self.done_runs += 1;
        match self.phase {
            Phase::Compare => self.compared(fps),
            _ => self.tried(fps),
        }
        self.ended = now;
        if matches!(self.phase, Phase::Done(_)) {
            return Next::Done;
        }
        self.run = Run::new(now);
        Next::Switch
    }

    fn compared(&mut self, fps: f64) {
        let full = self.on.iter().any(|on| *on);
        match full {
            true => self.with.push(fps),
            false => self.without.push(fps),
        }
        // They take turns, so a game that slowly warms up counts for both.
        let runs = self.set.runs as usize;
        let needs = |samples: &[f64]| {
            samples.len() < runs
                || samples.len() < runs + MOST_EXTRA && search::instability(samples) > UNSTABLE
        };
        let (without, with) = (needs(&self.without), needs(&self.with));
        if without || with {
            let next = if without && with { !full } else { with };
            self.on.fill(false);
            for at in &self.left {
                self.on[*at] = next;
            }
            return;
        }
        if self.all.is_empty() {
            self.all.clone_from(&self.with);
        }
        let oracle = search::Oracle::new(&self.without, &self.with);
        let unstable =
            search::instability(&self.without).max(search::instability(&self.with)) > UNSTABLE;
        let loses = oracle.loses();
        let first = self.culprits.is_empty();
        if first || loses && !unstable {
            self.oracle = Some(oracle);
        }
        if !first && (unstable || !loses) {
            // What was found was all there is.
            self.phase = Phase::Done(Conclusion::Found);
        } else if unstable || self.swing > UNSTABLE {
            self.phase = Phase::Done(Conclusion::Unstable);
        } else if !loses {
            self.phase = Phase::Done(Conclusion::NoLoss);
        } else {
            self.search();
        }
    }

    fn search(&mut self) {
        let search = Search::new(self.left.clone());
        if search.plan().is_none() {
            return self.finish(search.outcome());
        }
        self.phase = Phase::Search(search);
        self.switch();
    }

    /// Turns on what the search asks for next.
    fn switch(&mut self) {
        self.tries.clear();
        if let Phase::Search(search) = &mut self.phase
            && let Some((_, mods)) = search.plan()
        {
            self.on.fill(false);
            for at in mods {
                self.on[at] = true;
            }
        }
    }

    fn tried(&mut self, fps: f64) {
        self.tries.push(fps);
        let (Some(oracle), Phase::Search(search)) = (&self.oracle, &mut self.phase) else {
            return;
        };
        let fps = search::median(&self.tries);
        let verdict = oracle.judge(fps);
        if verdict == Verdict::Close && self.tries.len() < self.set.repeats as usize {
            return;
        }
        let (what, mods) = search.plan().unwrap_or_default();
        self.tests.push(Test {
            round: self.round,
            what,
            mods: mods.len(),
            fps,
            verdict,
        });
        search.record(verdict);
        if search.plan().is_some() {
            return self.switch();
        }
        let outcome = search.outcome();
        match outcome {
            Outcome::Found { at, alone } => {
                self.culprits.push(Culprit { at, alone });
                self.left.retain(|left| *left != at);
                if self.set.all && !self.left.is_empty() {
                    // Without it the others lose less than all of them did: that is measured
                    // anew, or a second one could not be told from none.
                    self.round += 1;
                    self.with.clear();
                    self.tries.clear();
                    self.on.fill(false);
                    self.left.iter().for_each(|at| self.on[*at] = true);
                    self.phase = Phase::Compare;
                    return;
                }
                self.finish(outcome);
            }
            _ => self.finish(outcome),
        }
    }

    fn finish(&mut self, outcome: Outcome) {
        self.phase = Phase::Done(match outcome {
            _ if !self.culprits.is_empty() => Conclusion::Found,
            Outcome::Unmeasurable => Conclusion::Halted,
            _ => Conclusion::Spread,
        });
    }

    /// Where it is, for the player to read while it runs.
    pub fn says(&self) -> String {
        let halvings = |n: usize| n.max(2).next_power_of_two().ilog2() as usize + 1;
        let compare = 2 * self.set.runs as usize;
        let all = match &self.phase {
            Phase::Compare if self.round > 1 => {
                self.done_runs + self.set.runs as usize + halvings(self.left.len())
            }
            Phase::Compare => compare.max(self.done_runs + 1) + halvings(self.left.len()),
            Phase::Search(search) => self.done_runs + search.steps_left(),
            Phase::Done(_) => self.done_runs,
        };
        format!(
            "Finding the slow mod: {} of about {all}. Stand still.",
            self.done_runs + 1
        )
    }

    pub fn conclusion(&self) -> Option<Conclusion> {
        match self.phase {
            Phase::Done(conclusion) => Some(conclusion),
            _ => None,
        }
    }

    /// The names of the mods to blame.
    pub fn found(&self) -> Vec<&str> {
        let names = self.culprits.iter().map(|c| self.names[c.at].as_str());
        names.collect()
    }

    /// What came of it in one line.
    pub fn headline(&self) -> String {
        let gap = search::median(&self.without) - search::median(&self.all);
        match self.conclusion() {
            Some(Conclusion::Found) => match self.found()[..] {
                [one] => format!("{one} costs you frames."),
                ref more => format!("These cost you frames: {}.", more.join(", ")),
            },
            Some(Conclusion::NoLoss) => "No mod costs you frames worth speaking of.".into(),
            Some(Conclusion::Spread) => {
                format!("Your mods cost {gap:.0} FPS together, and no single one is to blame.")
            }
            Some(Conclusion::Unstable) => {
                "The FPS changed too much by itself to tell. Stand still, close other programs or measure for longer.".into()
            }
            Some(Conclusion::Halted) => {
                "It was too close to tell. Try again and measure for longer.".into()
            }
            None => "The search did not finish.".into(),
        }
    }

    /// The whole of it, for a file.
    pub fn report(&self) -> String {
        let mut out = format!("Vision: Slow Mod Finder\n\n{}\n", self.headline());
        let mut line = |text: String| {
            let _ = writeln!(out, "{text}");
        };
        if !self.culprits.is_empty() {
            line("\nMods to blame".into());
            for culprit in &self.culprits {
                line(format!("  {}", self.names[culprit.at]));
                line(match culprit.alone {
                    true => "    It costs frames on its own.".into(),
                    false => {
                        "    It was fine on its own and costs frames along with your other mods."
                            .to_owned()
                    }
                });
            }
        }
        let list = |samples: &[f64]| {
            let samples: Vec<_> = samples.iter().map(|fps| format!("{fps:.0}")).collect();
            samples.join(", ")
        };
        line("\nMeasured".into());
        line(format!(
            "  Without these mods   {} FPS",
            list(&self.without)
        ));
        line(format!("  With all of them     {} FPS", list(&self.all)));
        if let Some(oracle) = &self.oracle {
            line(format!(
                "  At the end {:.1} and {:.1} FPS, give or take {:.1}; slow is below {:.1}",
                oracle.fast, oracle.slow, oracle.noise, oracle.threshold
            ));
        }
        line(format!(
            "  {} runs of {:.0} s, {:.0} s after each switch, {:.0} s in all",
            self.done_runs,
            self.set.measure,
            self.set.settle,
            self.ended - self.began
        ));
        if !self.tests.is_empty() {
            line("\nThe search".into());
            line("  round  step         mods      FPS  it was".into());
            for t in &self.tests {
                let verdict = match t.verdict {
                    Verdict::Fast => "fast",
                    Verdict::Slow => "slow",
                    Verdict::Close => "too close to tell",
                };
                line(format!(
                    "  {:<6} {:<12} {:>4} {:>8.1}  {verdict}",
                    t.round, t.what, t.mods, t.fps
                ));
            }
        }
        line("\nTried".into());
        for name in &self.names {
            line(format!("  {name}"));
        }
        out
    }
}

impl Drop for Finder {
    fn drop(&mut self) {
        RUNNING.store(false, Relaxed);
    }
}

impl Run {
    /// How long the frames are counted for a rate of their own.
    const SLICE: f64 = 0.5;

    fn new(from: f64) -> Self {
        Self {
            from,
            counting: None,
            frames: 0,
            slice: (from, 0),
            slices: Vec::new(),
        }
    }

    /// Counts a frame; the frame rate once it was measured for long enough.
    fn frame(&mut self, now: f64, settle: f64, measure: f64) -> Option<f64> {
        let Some(counting) = self.counting else {
            if now - self.from >= settle {
                self.counting = Some(now);
                self.slice = (now, 0);
            }
            return None;
        };
        self.frames += 1;
        self.slice.1 += 1;
        let took = now - self.slice.0;
        if took >= Self::SLICE {
            self.slices.push(f64::from(self.slice.1) / took);
            self.slice = (now, 0);
        }
        let took = now - counting;
        (took >= measure).then(|| f64::from(self.frames) / took)
    }

    /// How much the rate moved within the run, as a part of it.
    fn swing(&self) -> f64 {
        let median = search::median(&self.slices);
        if self.slices.len() < 2 || median <= 0.0 {
            return 0.0;
        }
        search::deviation(&self.slices) / median
    }
}
