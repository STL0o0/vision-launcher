//! The weather only you see. A port of PolyWeather (Polyfrost, GPL-3.0).
use horizon_hooks::look::{Look, SkyWeather};
use std::{
    sync::LazyLock,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use vision_config::{Category, Opt, choice, settings};
use vision_net::Wire;

choice! {
    pub enum Weather {
        Clear "clear" "Clear",
        Rain "rain" "Rain",
        Storm "storm" "Storm",
        Snow "snow" "Snow",
    }
}

settings! {
    pub struct WeatherChanger in WEATHER_CHANGER = ("weather_changer", "Weather Changer",
        "Pick the weather you see. It falls in every biome, and the world's own stays as it is.",
        Category::World, "enabled", icon = "cloud") {
        enabled: bool = false => Opt::switch("Enabled"),
        weather: Weather = Weather::Clear => Opt::dropdown("Weather", Weather::CHOICES).needs("enabled").only_without("real"),
        real: bool = false => Opt::switch("Real weather")
            .about("The weather outside your window, from open-meteo.com. ipwho.is is asked where your internet address is.")
            .needs("enabled"),
        sounds: bool = true => Opt::switch("Sounds and splashes")
            .about("Those of the weather you see. Off, they are the world's.").needs("enabled"),
        rain: f32 = 1.0 => Opt::slider("How strong the rain is", 0.0, 1.0).step(0.1)
            .needs("enabled").only_without("real").only_if("weather", &["rain", "storm"]),
        snow: f32 = 1.0 => Opt::slider("How strong the snow is", 0.0, 1.0).step(0.1)
            .needs("enabled").only_without("real").only_if("weather", &["snow"]),
        thunder: f32 = 1.0 => Opt::slider("How strong the storm is", 0.0, 1.0).step(0.1)
            .needs("enabled").only_without("real").only_if("weather", &["storm"]),
    }
}

/// How the WMO's weather code `code` looks: the rain's strength, the thunder's, and whether what
/// falls is snow.
fn looks(code: u8) -> (f32, f32, bool) {
    match code {
        51 | 61 | 80 => (0.25, 0.0, false),
        53 | 63 | 81 => (0.6, 0.0, false),
        55 => (0.8, 0.0, false),
        65 | 82 => (1.0, 0.0, false),
        56 | 66 | 71 | 77 | 85 => (0.25, 0.0, true),
        73 => (0.6, 0.0, true),
        57 => (0.8, 0.0, true),
        67 | 75 | 86 => (1.0, 0.0, true),
        95 => (0.6, 0.6, false),
        96 => (0.6, 0.25, false),
        99 => (1.0, 1.0, false),
        _ => (0.0, 0.0, false),
    }
}

/// The codes of the hours to come, from the first one's Unix time.
type Hours = (u64, Vec<u8>);
static FORECAST: LazyLock<Wire<Hours>> = LazyLock::new(Wire::default);

fn read(json: &serde_json::Value) -> Option<Hours> {
    let hourly = &json["hourly"];
    let start = hourly["time"].as_array()?.first()?.as_u64()?;
    let codes = hourly["weather_code"].as_array()?;
    let codes: Vec<u8> = codes
        .iter()
        .map(|code| {
            code.as_u64()
                .and_then(|c| u8::try_from(c).ok())
                .unwrap_or(0)
        })
        .collect();
    (codes.len() > 1).then_some((start, codes))
}

fn outside() -> Option<Hours> {
    let place = crate::time_changer::place()?;
    const HOURS: Duration = Duration::from_secs(6 * 3600);
    FORECAST.poll("here", HOURS, Duration::from_secs(60), move || {
        read(&vision_net::json(&format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&hourly=weather_code\
             &timezone=UTC&timeformat=unixtime&forecast_days=2",
            place.0, place.1
        ))?)
    })
}

/// The weather `now` (Unix time), on its way from this hour's to the next one's.
fn at_hour((start, codes): &Hours, now: u64) -> Option<(f32, f32, bool)> {
    let past = now.checked_sub(*start)?;
    let hour = usize::try_from(past / 3600).ok()?;
    let (this, next) = (looks(*codes.get(hour)?), looks(*codes.get(hour + 1)?));
    let t = (past % 3600) as f32 / 3600.0;
    let mix = |a: f32, b: f32| a + (b - a) * t;
    // Below this it isn't there yet.
    let shown = |level: f32| if level > 0.05 { level } else { 0.0 };
    Some((
        shown(mix(this.0, next.0)),
        shown(mix(this.1, next.1)),
        this.2,
    ))
}

impl WeatherChanger {
    fn sky(&self) -> SkyWeather {
        let (rain, thunder, snow) = if self.real {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
            outside()
                .and_then(|hours| at_hour(&hours, now.as_secs()))
                .unwrap_or((0.0, 0.0, false))
        } else {
            match self.weather {
                Weather::Clear => (0.0, 0.0, false),
                Weather::Rain => (self.rain, 0.0, false),
                Weather::Storm => (self.rain, self.thunder, false),
                Weather::Snow => (self.snow, 0.0, true),
            }
        };
        SkyWeather {
            rain,
            thunder,
            snow,
            sounds: self.sounds,
        }
    }
}

/// The settings as the renderer has them.
pub(crate) fn dress(look: &mut Look) {
    let w = WEATHER_CHANGER.get();
    look.sky = w.enabled.then(|| w.sky());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forecast_goes_from_hour_to_hour() {
        let json = serde_json::json!({"hourly": {"time": [7200, 10800, 14400], "weather_code": [0, 65, 75]}});
        let hours = read(&json).unwrap();
        assert_eq!(at_hour(&hours, 7200), Some((0.0, 0.0, false)));
        assert_eq!(at_hour(&hours, 9000), Some((0.5, 0.0, false)));
        assert_eq!(at_hour(&hours, 10800), Some((1.0, 0.0, false)));
        assert_eq!(at_hour(&hours, 14400), None, "its next hour isn't known");
        assert_eq!(at_hour(&hours, 60), None);
        assert_eq!(read(&serde_json::json!({"error": true})), None);
    }

    #[test]
    fn a_storm_rains_too() {
        let mut w = WeatherChanger {
            weather: Weather::Storm,
            thunder: 0.5,
            ..Default::default()
        };
        assert_eq!(
            w.sky(),
            SkyWeather {
                rain: 1.0,
                thunder: 0.5,
                snow: false,
                sounds: true
            }
        );
        w.weather = Weather::Snow;
        assert!(w.sky().snow);
    }
}
