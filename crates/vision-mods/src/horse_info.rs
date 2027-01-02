//! How good a horse is: its speed, how high it jumps and its health, in numbers. Vision's own.
use vision_config::{Category, Colour, Opt, settings};

settings! {
    pub struct HorseInfo in HORSE_INFO = ("horse_info", "Horse Info",
        "Look at a horse, donkey, mule or camel to see how fast it is, how high it jumps and its health.",
        Category::World, "enabled", icon = "info") {
        enabled: bool = true => Opt::switch("Enabled"),
        looking: bool = true => Opt::switch("When I look at one").needs("enabled"),
        riding: bool = true => Opt::switch("While I ride").about("Beside the hotbar.").needs("enabled"),
        overhead: bool = true => Opt::switch("Over every horse near you").at("General", "Over their heads").needs("enabled"),
        range: f32 = 24.0 => Opt::slider("Range", 4.0, 64.0).step(2.0).unit(" blocks").at("General", "Over their heads").needs("enabled").needs("overhead"),
        fastest: bool = true => Opt::switch("Mark the fastest").about("Of those in range, by how fast they can run. Several when they are equal.").at("General", "Over their heads").needs("enabled").needs("overhead"),
        fastest_ink: Colour = Colour::new(0xFFFF_D24A) => Opt::colour("Its colour").at("General", "Over their heads").needs("enabled").needs("overhead").needs("fastest"),
        coloured: bool = true => Opt::switch("Colour by how good it is").about("From red for the worst there is to green for the best.").needs("enabled"),
    }
}

/// A steed as its attributes have it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steed {
    pub speed: f64,
    /// None for one that can't jump, like a llama.
    pub jump: Option<f64>,
    pub health: f32,
    pub most: f32,
}

/// Blocks a second for a movement speed, on flat ground.
fn blocks(speed: f64) -> f64 {
    speed * 42.157_796
}

/// How many blocks high a jump strength carries, after the game's gravity and drag.
fn high(strength: f64) -> f64 {
    let mut up = strength;
    let mut at: f64 = 0.0;
    while up > 0.0 {
        at += up;
        up = (up - 0.08) * 0.98;
    }
    at
}

fn colour(value: f64, worst: f64, best: f64) -> u32 {
    if !HORSE_INFO.get().coloured {
        return 0xFFFF_FFFF;
    }
    let good = ((value - worst) / (best - worst)).clamp(0.0, 1.0);
    let mix = |a: f64, b: f64, t: f64| (a + (b - a) * t).round() as u32;
    let [r, g, b] = if good < 0.5 {
        let t = good * 2.0;
        [mix(255.0, 255.0, t), mix(96.0, 214.0, t), mix(96.0, 90.0, t)]
    } else {
        let t = good * 2.0 - 1.0;
        [mix(255.0, 105.0, t), mix(214.0, 232.0, t), mix(90.0, 120.0, t)]
    };
    0xFF00_0000 | r << 16 | g << 8 | b
}

/// Its lines, each with its colour. The ranges are those a horse is born with.
pub fn lines(steed: Steed) -> Vec<(String, u32)> {
    let speed = (format!("Speed {:.1} blocks/s", blocks(steed.speed)), colour(steed.speed, 0.1125, 0.3375));
    let jump = steed.jump.map(|jump| (format!("Jump {:.1} blocks", high(jump)), colour(jump, 0.4, 1.0)));
    let round = |v: f32| (v * 10.0).round() / 10.0;
    let health = format!("Health {} of {}", round(steed.health), round(steed.most));
    let health = (health, colour(steed.most.into(), 15.0, 30.0));
    [Some(speed), jump, Some(health)].into_iter().flatten().collect()
}

/// Which of these speeds are the fastest, all that are equal.
pub fn fastest(speeds: &[f64]) -> Vec<bool> {
    let best = speeds.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    speeds.iter().map(|speed| (best - speed).abs() < 1e-6).collect()
}

/// One line for over its head.
pub fn short(steed: Steed) -> String {
    let jump = steed.jump.map_or(String::new(), |jump| format!("  {:.1} high", high(jump)));
    format!("{:.1} blocks/s{jump}", blocks(steed.speed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_horses_are_ranked_and_equal_ones_share() {
        assert_eq!(fastest(&[0.2, 0.3, 0.1]), [false, true, false]);
        assert_eq!(fastest(&[0.3, 0.3, 0.1]), [true, true, false]);
        assert_eq!(fastest(&[0.1]), [true]);
        assert!(fastest(&[]).is_empty());
        let steed = Steed { speed: 0.3375, jump: Some(1.0), health: 20.0, most: 20.0 };
        assert_eq!(short(steed), "14.2 blocks/s  5.9 high");
    }

    #[test]
    fn a_jump_goes_as_high_as_in_the_game() {
        assert!((blocks(0.3375) - 14.23).abs() < 0.01);
        assert!((high(1.0) - 5.92).abs() < 0.01, "{}", high(1.0));
        // A player's own jump, which goes the same way.
        assert!((high(0.42) - 1.2522).abs() < 0.001, "{}", high(0.42));
        let steed = Steed { speed: 0.225, jump: None, health: 20.0, most: 22.0 };
        let shown = lines(steed);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[1].0, "Health 20 of 22");
    }
}
