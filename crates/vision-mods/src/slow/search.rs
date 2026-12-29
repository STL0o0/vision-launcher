//! What is fast and what is slow (PolyDebug's `FpsOracle`), and the search by halves
//! (`BinarySearch`).

/// A loss smaller than this many frames a second, or this part of them, isn't one.
const LEAST_GAP: f64 = 5.0;
const LEAST_PART: f64 = 0.05;
/// How far from the threshold a rate has to be, at least and in times of the noise.
const LEAST_BAND: f64 = 2.0;
const BAND: f64 = 2.0;
/// How much of the loss counts as slow. PolyDebug's half lets two mods off that cost the same.
const PART: f64 = 0.3;

pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    match sorted.len() {
        0 => 0.0,
        n if n % 2 == 1 => sorted[n / 2],
        n => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    }
}

pub fn deviation(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let sum: f64 = values.iter().map(|v| (v - mean).powi(2)).sum();
    (sum / (values.len() - 1) as f64).sqrt()
}

/// How far apart the runs of one set of mods are, as a part of their rate.
pub fn instability(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let (low, high) = values
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), v| (low.min(*v), high.max(*v)));
    match median(values) {
        middle if middle > 0.0 => (high - low) / middle,
        _ => f64::INFINITY,
    }
}

/// How far runs are from their middle, but for a few strays.
fn spread(values: &[f64]) -> f64 {
    let middle = median(values);
    match values {
        [] | [_] => 0.0,
        [a, b] => (a - b).abs() / 2.0,
        _ => {
            let away: Vec<_> = values.iter().map(|v| (v - middle).abs()).collect();
            1.4826 * median(&away)
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verdict {
    Fast,
    Slow,
    #[default]
    Close,
}

/// Tells a slow run from a fast one.
pub struct Oracle {
    /// The rate without the mods, and with all of them.
    pub fast: f64,
    pub slow: f64,
    pub noise: f64,
    pub threshold: f64,
    band: f64,
}

impl Oracle {
    pub fn new(without: &[f64], with: &[f64]) -> Self {
        let (fast, slow) = (median(without), median(with));
        let noise = match spread(without).max(spread(with)) {
            noise if noise > 0.0 => noise,
            _ => fast * 0.02,
        };
        Self {
            fast,
            slow,
            noise,
            threshold: fast - (fast - slow) * PART,
            band: LEAST_BAND.max(BAND * noise),
        }
    }

    pub fn judge(&self, fps: f64) -> Verdict {
        match fps {
            _ if fps < self.threshold - self.band => Verdict::Slow,
            _ if fps > self.threshold + self.band => Verdict::Fast,
            _ => Verdict::Close,
        }
    }

    pub fn gap(&self) -> f64 {
        self.fast - self.slow
    }

    /// Whether the mods cost anything to look for.
    pub fn loses(&self) -> bool {
        self.gap() >= LEAST_GAP.max(self.noise * 2.0) && self.gap() >= self.fast * LEAST_PART
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Running,
    /// The mod, and whether it is slow on its own.
    Found {
        at: usize,
        alone: bool,
    },
    /// No single one is to blame.
    Nothing,
    Unmeasurable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Half,
    Other,
    Alone,
    /// All of them but the one.
    Without,
}

/// Halves the mods until one is left, then tries that one alone and, where it is fast, all the
/// others: only when they are fast without it is it to blame.
pub struct Search {
    all: Vec<usize>,
    left: Vec<usize>,
    /// Known to be fine: they stay on, as the slow one may need them.
    cleared: Vec<usize>,
    step: Step,
    outcome: Outcome,
}

impl Search {
    pub fn new(mods: Vec<usize>) -> Self {
        let mut this = Self {
            all: mods.clone(),
            left: Vec::new(),
            cleared: Vec::new(),
            step: Step::Half,
            outcome: match mods.is_empty() {
                true => Outcome::Unmeasurable,
                false => Outcome::Running,
            },
        };
        this.narrow(mods);
        this
    }

    fn halves(&self) -> (&[usize], &[usize]) {
        self.left.split_at(self.left.len().div_ceil(2))
    }

    /// What to try next and the mods that are on for it.
    pub fn plan(&self) -> Option<(&'static str, Vec<usize>)> {
        if self.outcome != Outcome::Running {
            return None;
        }
        let (half, other) = self.halves();
        let with = |some: &[usize]| [&self.cleared[..], some].concat();
        Some(match self.step {
            Step::Half => ("half", with(half)),
            Step::Other => ("other half", with(other)),
            Step::Alone => ("one alone", self.left.clone()),
            Step::Without => {
                let others = self.all.iter().filter(|at| !self.left.contains(at));
                ("without it", others.copied().collect())
            }
        })
    }

    pub fn record(&mut self, verdict: Verdict) {
        let (half, other) = self.halves();
        let (half, other) = (half.to_vec(), other.to_vec());
        let (tried, rest) = match self.step {
            Step::Half => (half, other),
            Step::Other => (other, half),
            Step::Alone => {
                match verdict {
                    Verdict::Slow => self.found(true),
                    _ => self.step = Step::Without,
                }
                return;
            }
            Step::Without => {
                match verdict {
                    Verdict::Fast => self.found(false),
                    _ => self.outcome = Outcome::Nothing,
                }
                return;
            }
        };
        match verdict {
            Verdict::Slow => self.narrow(tried),
            Verdict::Fast => {
                self.cleared.extend(tried);
                self.narrow(rest);
            }
            Verdict::Close if self.step == Step::Half => self.step = Step::Other,
            Verdict::Close => self.outcome = Outcome::Unmeasurable,
        }
    }

    fn found(&mut self, alone: bool) {
        let at = self.left[0];
        self.outcome = Outcome::Found { at, alone };
    }

    fn narrow(&mut self, left: Vec<usize>) {
        self.step = match left.len() {
            1 => Step::Alone,
            _ => Step::Half,
        };
        self.left = left;
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// About how many tries are left.
    pub fn steps_left(&self) -> usize {
        self.left.len().next_power_of_two().ilog2() as usize + 1
    }
}
