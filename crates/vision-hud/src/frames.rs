//! How long frames take: the FPS widget's averages, percentiles and lows.
use std::collections::VecDeque;

const SECOND: u64 = 1_000_000_000;
const RECENT: u64 = 50_000_000;
/// The lows look at ten seconds, worked out once a second and only while someone reads them.
const LOWS: u64 = 10 * SECOND;

/// All times in nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameData {
    /// Frames a second over the last 50 ms.
    pub recent: f64,
    pub mean: f64,
    pub median: f64,
    pub p95: f64,
    pub p99: f64,
    /// The mean of the slowest 1% and 0.1%.
    pub low1: f64,
    pub low01: f64,
    /// 100 when every frame takes as long as the next.
    pub steady: f64,
    /// What the player's FPS usually is.
    pub usual: f64,
}

impl FrameData {
    pub fn example() -> Self {
        Self {
            recent: 141.0,
            mean: 7_142_857.0,
            median: 7_092_198.0,
            p95: 8_000_000.0,
            p99: 9_000_000.0,
            low1: 9_500_000.0,
            low01: 12_000_000.0,
            steady: 92.0,
            usual: 144.0,
        }
    }
}

/// Frames a second at `nanos` a frame.
pub fn fps(nanos: f64) -> f64 {
    if nanos > 0.0 {
        SECOND as f64 / nanos
    } else {
        0.0
    }
}

/// The last frames that fit in a span of time.
#[derive(Debug)]
struct Window {
    span: u64,
    sum: u64,
    times: VecDeque<u64>,
}

impl Window {
    fn new(span: u64) -> Self {
        Self {
            span,
            sum: 0,
            times: VecDeque::new(),
        }
    }

    fn add(&mut self, nanos: u64) {
        self.times.push_back(nanos);
        self.sum += nanos;
        while self.times.len() > 2 && self.sum > self.span {
            self.sum -= self.times.pop_front().unwrap_or(0);
        }
    }
}

/// Fed every frame, whether or not the HUD is drawn in it.
#[derive(Debug)]
pub struct Frames {
    second: Window,
    recent: Window,
    lows: Window,
    since_sample: u64,
    since_lows: u64,
    pub now: FrameData,
}

impl Default for Frames {
    fn default() -> Self {
        Self {
            second: Window::new(SECOND),
            recent: Window::new(RECENT),
            lows: Window::new(LOWS),
            since_sample: 0,
            since_lows: SECOND,
            now: FrameData::default(),
        }
    }
}

impl Frames {
    /// A frame took `nanos`; `lows` says whether any widget shows them.
    pub fn frame(&mut self, nanos: u64, lows: bool) {
        self.second.add(nanos);
        self.recent.add(nanos);
        self.lows.add(nanos);
        self.since_sample += nanos;
        self.since_lows += nanos;
        if self.since_sample < SECOND / 10 {
            return;
        }
        self.since_sample = 0;
        let count = self.second.times.len();
        if count < 2 {
            return;
        }
        let mut sorted: Vec<u64> = self.second.times.iter().copied().collect();
        sorted.sort_unstable();
        let sum = self.second.sum as f64;
        let mean = sum / count as f64;
        let now = &mut self.now;
        now.recent = self.recent.times.len() as f64 * SECOND as f64 / self.recent.sum.max(1) as f64;
        now.mean = mean;
        now.median = percentile(&sorted, 0.50);
        now.p95 = percentile(&sorted, 0.95);
        now.p99 = percentile(&sorted, 0.99);
        now.steady = (1.0 - (sorted[count - 1] - sorted[0]) as f64 / count as f64 / sum) * 100.0;
        let average = fps(mean);
        now.usual = if now.usual <= 0.0 {
            average
        } else {
            now.usual + (average - now.usual) * 0.004
        };
        if lows && self.since_lows >= SECOND {
            self.since_lows = 0;
            let mut times: Vec<u64> = self.lows.times.iter().copied().collect();
            now.low1 = slowest(&mut times, 0.01);
            now.low01 = slowest(&mut times, 0.001);
        }
    }
}

fn percentile(sorted: &[u64], at: f64) -> f64 {
    let place = sorted.len() as f64 * at - 1.0;
    let low = place.max(0.0) as usize;
    let high = (low + 1).min(sorted.len() - 1);
    let (from, to) = (sorted[low] as f64, sorted[high] as f64);
    from + (to - from) * (place - low as f64).max(0.0)
}

/// The mean of the slowest `share` of `times`, at least one of them.
fn slowest(times: &mut [u64], share: f64) -> f64 {
    let count = ((times.len() as f64 * share).ceil() as usize).clamp(1, times.len());
    let from = times.len() - count;
    times.select_nth_unstable(from);
    times[from..].iter().sum::<u64>() as f64 / count as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_frames_have_even_numbers() {
        let mut frames = Frames::default();
        for _ in 0..400 {
            frames.frame(10_000_000, true);
        }
        let now = frames.now;
        for nanos in [now.mean, now.median, now.p95, now.p99, now.low1, now.low01] {
            assert_eq!(fps(nanos).round(), 100.0);
        }
        assert_eq!(now.steady, 100.0);
        assert_eq!(now.usual.round(), 100.0);
    }

    #[test]
    fn lows_are_the_slowest_frames() {
        let mut times: Vec<u64> = (1..=1000).collect();
        assert_eq!(slowest(&mut times, 0.01), 995.5);
        assert_eq!(slowest(&mut times, 0.001), 1000.0);
        assert_eq!(slowest(&mut [7], 0.001), 7.0);
    }
}
