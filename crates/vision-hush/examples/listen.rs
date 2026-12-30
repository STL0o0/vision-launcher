//! Says for some seconds how much of the music would be heard: `listen [seconds]`.
use std::time::{Duration, Instant};

fn main() {
    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let start = Instant::now();
    let mut last = -1.0;
    while start.elapsed() < Duration::from_secs(seconds) {
        let level = vision_hush::level(true);
        if (level - last).abs() >= 0.1 || level != last && (level == 0.0 || level == 1.0) {
            println!("{:6.2} s  {level:.2}", start.elapsed().as_secs_f32());
            last = level;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}
