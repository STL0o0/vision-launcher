//! Frame rates of your own for the game, the main menu and a window behind others. A port of
//! FPSLimiter (Polyfrost, GPL-3.0).
use vision_config::{Category, Opt, settings};

settings! {
    pub struct FpsLimiter in FPS_LIMITER = ("fps_limiter", "FPS Limiter",
        "Any limit for the frame rate, and lower ones for the main menu and while you do something else.",
        Category::Performance, "enabled", icon = "clock") {
        enabled: bool = false => Opt::switch("Enabled"),
        game: bool = false => Opt::switch("Limit in the game").about("Your own limit in place of Minecraft's Max Framerate.").at("General", "Game").needs("enabled"),
        game_fps: f32 = 120.0 => Opt::number("Most FPS", 5.0, 2000.0).step(1.0).at("General", "Game").needs("enabled").needs("game"),
        menu: bool = false => Opt::switch("Limit on the main menu").about("Minecraft has 60 there.").at("General", "Main menu").needs("enabled"),
        menu_fps: f32 = 30.0 => Opt::slider("Main menu FPS", 5.0, 255.0).step(5.0).at("General", "Main menu").needs("enabled").needs("menu"),
        away: bool = false => Opt::switch("Limit while you are away").about("When another window has the keyboard.").at("General", "In the background").needs("enabled"),
        away_fps: f32 = 60.0 => Opt::slider("Background FPS", 5.0, 255.0).step(5.0).at("General", "In the background").needs("enabled").needs("away"),
        away_sound: f32 = 1.0 => Opt::slider("Background volume", 0.0, 1.0).step(0.05)
            .format(|v| format!("{:.0}%", v * 100.0)).about("How loud the game is while another window has the keyboard.").at("General", "In the background").needs("enabled"),
    }
}

/// The frame rate, where Minecraft's rules have `limit`; None leaves it be. 0 is never one.
pub fn limit(playing: bool, focused: bool) -> Option<i32> {
    pick(&FPS_LIMITER.get(), playing, focused)
}

fn pick(set: &FpsLimiter, playing: bool, focused: bool) -> Option<i32> {
    let limit = match () {
        _ if !set.enabled => return None,
        _ if !focused && set.away => set.away_fps,
        // The main menu's own rate, a window behind others' too.
        _ if !playing && set.menu => set.menu_fps,
        _ if playing && focused && set.game => set.game_fps,
        _ => return None,
    };
    Some((limit as i32).max(1))
}

/// How loud everything is, 0 to 1.
pub fn volume(focused: bool) -> f32 {
    let set = FPS_LIMITER.get();
    match set.enabled && !focused {
        true => set.away_sound.clamp(0.0, 1.0),
        false => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_has_its_own_rate() {
        let mut set = FpsLimiter {
            game: true,
            game_fps: 360.0,
            menu: true,
            away: true,
            ..Default::default()
        };
        assert_eq!(pick(&set, true, true), None);
        set.enabled = true;
        assert_eq!(pick(&set, true, true), Some(360));
        assert_eq!(pick(&set, true, false), Some(60));
        assert_eq!(pick(&set, false, true), Some(30));
        assert_eq!(pick(&set, false, false), Some(60));
        set.away = false;
        assert_eq!(pick(&set, true, false), None);
        assert_eq!(pick(&set, false, false), Some(30));
    }
}
