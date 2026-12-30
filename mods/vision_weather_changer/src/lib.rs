//! The weather only you see. A port of PolyWeather (Polyfrost, GPL-3.0).
use mod_api::{
    ClientHost, Hooks, Registrar, RegistrationContext, RenderFramePreEvent, SettingChangedEvent,
    SkyEnvironmentEvent,
};
use vision_config::{Category, Opt, Page, choice, settings};

choice! {
    pub enum Sky {
        Clear "clear" "Clear",
        Rain "rain" "Rain or snow",
        Storm "storm" "Thunderstorm",
    }
}

settings! {
    pub struct Weather in WEATHER = ("vision_weather_changer", "Weather Changer", "", Category::World) {
        weather: Sky = Sky::Clear => Opt::dropdown("Weather", Sky::CHOICES)
            .about("Rain falls as snow where it is cold, as in Minecraft."),
        rain: f32 = 1.0 => Opt::slider("How strong the rain is", 0.0, 1.0).step(0.1),
        thunder: f32 = 1.0 => Opt::slider("How strong the storm is", 0.0, 1.0).step(0.1)
            .only_if("weather", &["storm"]),
    }
}
static PAGE: Page = Page::new(&WEATHER);

impl Weather {
    fn levels(&self) -> (f32, f32) {
        match self.weather {
            Sky::Clear => (0.0, 0.0),
            Sky::Rain => (self.rain, 0.0),
            Sky::Storm => (self.rain, self.thunder),
        }
    }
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

    fn sky_environment(&self, _: &dyn ClientHost, event: &mut SkyEnvironmentEvent) {
        (event.rain, event.thunder) = WEATHER.get().levels();
    }
}
