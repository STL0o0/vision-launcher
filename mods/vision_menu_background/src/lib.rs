//! How dark and how blurred the world is behind your inventory and other menus. After the options
//! of BetterScreens (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Flow, Hooks, Registrar, RegistrationContext, RenderFramePreEvent,
    ScreenTransparentBackgroundEvent, SettingChangedEvent,
};
use vision_config::{Category, Colour, Opt, Page, clock, settings};

settings! {
    pub struct Background in BACKGROUND = ("vision_menu_background", "Menu Background", "", Category::Render) {
        top: Colour = Colour::new(0x6011_171C) => Opt::colour("Colour at the top"),
        bottom: Colour = Colour::new(0x9011_171C) => Opt::colour("Colour at the bottom"),
        blur: f32 = 0.0 => Opt::slider("Blur", 0.0, 20.0).step(1.0),
    }
}
static PAGE: Page = Page::new(&BACKGROUND);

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

    fn render_frame_pre(&self, host: &mut dyn ClientHost, event: &mut RenderFramePreEvent) {
        clock::advance(event.elapsed);
        PAGE.sync(host);
    }

    fn screen_transparent_background(
        &self,
        _: &dyn ClientHost,
        event: &mut ScreenTransparentBackgroundEvent<'_>,
    ) -> Flow {
        let set = BACKGROUND.get();
        let [width, height] = event.batch.size();
        let all = [0.0, 0.0, width, height];
        if set.blur > 0.0 {
            event.batch.blur_region(all, 0.0, Some(set.blur));
        }
        event.batch.fill_gradient(all, set.top.now(), set.bottom.now());
        Flow::Cancel
    }
}
