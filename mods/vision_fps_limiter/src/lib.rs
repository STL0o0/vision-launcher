//! Frame rates of your own for the game, the main menu and a window behind others. A port of
//! FPSLimiter (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, FramerateLimitEvent, Hooks, Registrar, RegistrationContext, RenderFramePreEvent,
    SettingChangedEvent,
};
use vision_config::{Category, Opt, Page, settings};

settings! {
    pub struct Limits in LIMITS = ("vision_fps_limiter", "FPS Limiter", "", Category::Performance) {
        game: bool = false => Opt::switch("Limit in the game")
            .about("Your own limit in place of Minecraft's Max Framerate."),
        game_fps: f32 = 120.0 => Opt::slider("Most FPS", 5.0, 255.0).step(5.0).only_with("game"),
        menu: bool = false => Opt::switch("Limit on the main menu").about("Minecraft has 60 there."),
        menu_fps: f32 = 30.0 => Opt::slider("Main menu FPS", 5.0, 255.0).step(5.0).only_with("menu"),
        away: bool = true => Opt::switch("Limit while you are away")
            .about("When another window has the keyboard."),
        away_fps: f32 = 60.0 => Opt::slider("Background FPS", 5.0, 255.0).step(5.0).only_with("away"),
    }
}
static PAGE: Page = Page::new(&LIMITS);

/// The frame rate, where Minecraft's rules have a limit; None leaves it be. 0 is never one.
fn pick(set: &Limits, playing: bool, focused: bool) -> Option<i32> {
    let limit = match () {
        _ if !focused && set.away => set.away_fps,
        // The main menu's own rate, a window behind others' too.
        _ if !playing && set.menu => set.menu_fps,
        _ if playing && focused && set.game => set.game_fps,
        _ => return None,
    };
    Some((limit as i32).max(1))
}

#[derive(Default)]
pub struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, registrar: &mut dyn Registrar, _: &RegistrationContext) {
        PAGE.register(registrar);
    }

    fn setting_changed(&self, _: &mut dyn ClientHost, _: &mut SettingChangedEvent<'_>) {
        PAGE.changed();
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _: &mut RenderFramePreEvent) {
        PAGE.sync(host);
    }

    fn framerate_limit(&self, _: &dyn ClientHost, event: &mut FramerateLimitEvent) {
        if let Some(limit) = pick(&LIMITS.get(), event.in_world, event.focused) {
            event.limit = limit;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_in_the_back_is_slower() {
        let set = Limits { game: true, ..Limits::default() };
        assert_eq!(pick(&set, true, true), Some(120));
        assert_eq!(pick(&set, true, false), Some(60));
        assert_eq!(pick(&set, false, true), None);
    }
}
