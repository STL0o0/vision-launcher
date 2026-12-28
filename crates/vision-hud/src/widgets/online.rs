//! What comes from the internet: the weather outside and a channel's numbers.
use crate::{
    Facts,
    kind::{Content, Group, Kind, Pen, Set, Widget},
    net::{self, Wire},
    rows,
    text::thousands,
};
use serde_json::Value as Json;
use std::time::Duration;
use vision_config::Opt;

pub static WEATHER: Kind = Kind::new(
    ("weather", "Weather", Group::Info, "cloud"),
    "The weather outside your own window.",
    || rows![
        "units": Opt::radio("Units", &[("metric", "°C, km/h, mm"), ("imperial", "°F, mph, in")]) => "metric",
        "format": Opt::text("What it says").about("#cond the weather, #temp the temperature, #feels what it feels like, #humidity, #wind, #precip what falls, #daynight day or night.") => "#cond, #temp",
        "manual": Opt::switch("Set the place myself").about("Otherwise ipwho.is is asked where your internet address is. The weather comes from open-meteo.com.").at("General", "Place") => false,
        "latitude": Opt::text("Latitude").placeholder("52.52").at("General", "Place").needs("manual") => "",
        "longitude": Opt::text("Longitude").placeholder("13.41").at("General", "Place").needs("manual") => "",
        "hide": Opt::switch("Hide when unknown").at("General", "Shown") => false,
    ],
    || Box::new(Weather::default()),
)
.affix("Weather: ", "")
.tags(&["temperature", "rain", "forecast"]);

#[derive(Default)]
struct Weather {
    place: Wire<(f64, f64)>,
    now: Wire<Sky>,
}

#[derive(Clone, Debug, PartialEq)]
struct Sky {
    code: i64,
    degrees: f64,
    feels: f64,
    humidity: i64,
    wind: f64,
    fall: f64,
    day: bool,
}

const SECOND: Duration = Duration::from_secs(1);

fn here() -> Option<(f64, f64)> {
    let json = net::json("https://ipwho.is/?fields=latitude,longitude")?;
    Some((json["latitude"].as_f64()?, json["longitude"].as_f64()?))
}

impl Sky {
    fn at((latitude, longitude): (f64, f64)) -> Option<Self> {
        Self::read(&net::json(&format!(
            "https://api.open-meteo.com/v1/forecast?latitude={latitude}&longitude={longitude}\
             &current=temperature_2m,relative_humidity_2m,apparent_temperature,precipitation,\
             weather_code,wind_speed_10m,is_day"
        ))?)
    }
    fn read(json: &Json) -> Option<Self> {
        let now = &json["current"];
        Some(Self {
            code: now["weather_code"].as_i64()?,
            degrees: now["temperature_2m"].as_f64()?,
            feels: now["apparent_temperature"].as_f64()?,
            humidity: now["relative_humidity_2m"].as_f64()?.round() as i64,
            wind: now["wind_speed_10m"].as_f64()?,
            fall: now["precipitation"].as_f64()?,
            day: now["is_day"].as_i64()? != 0,
        })
    }

    /// The names of the WMO's weather codes.
    fn name(&self) -> &'static str {
        match self.code {
            0 => "Clear",
            1 => "Mainly Clear",
            2 => "Partly Cloudy",
            3 => "Overcast",
            45 => "Fog",
            48 => "Rime Fog",
            51 => "Light Drizzle",
            53 => "Drizzle",
            55 => "Heavy Drizzle",
            56 => "Light Freezing Drizzle",
            57 => "Freezing Drizzle",
            61 => "Light Rain",
            63 => "Rain",
            65 => "Heavy Rain",
            66 => "Light Freezing Rain",
            67 => "Freezing Rain",
            71 => "Light Snow",
            73 => "Snow",
            75 => "Heavy Snow",
            77 => "Snow Grains",
            80 => "Light Showers",
            81 => "Showers",
            82 => "Heavy Showers",
            85 => "Light Snow Showers",
            86 => "Snow Showers",
            95 => "Thunderstorm",
            96 => "Thunderstorm with Hail",
            99 => "Thunderstorm with Heavy Hail",
            _ => "Unknown",
        }
    }

    fn say(&self, format: &str, imperial: bool) -> String {
        let degrees = |c: f64| {
            if imperial {
                format!("{:.0}°F", c * 1.8 + 32.0)
            } else {
                // Not "-0".
                format!("{}°C", c.round() as i64)
            }
        };
        let (wind, fall) = if imperial {
            (
                format!("{:.0} mph", self.wind * 0.621_371),
                format!("{:.2}in", self.fall / 25.4),
            )
        } else {
            (
                format!("{:.0} km/h", self.wind),
                format!("{:.1}mm", self.fall),
            )
        };
        format
            .replace("#cond", self.name())
            .replace("#temp", &degrees(self.degrees))
            .replace("#feels", &degrees(self.feels))
            .replace("#humidity", &format!("{}%", self.humidity))
            .replace("#wind", &wind)
            .replace("#precip", &fall)
            .replace("#daynight", if self.day { "Day" } else { "Night" })
    }
}

impl Widget for Weather {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let sky = if facts.example {
            Some(Sky {
                code: 2,
                degrees: 21.0,
                feels: 20.0,
                humidity: 62,
                wind: 11.0,
                fall: 0.0,
                day: true,
            })
        } else {
            let place = if set.on("manual") {
                let read = |key: &str, most: f64| {
                    let at: f64 = set.text(key).trim().parse().ok()?;
                    (at.abs() <= most).then_some(at)
                };
                read("latitude", 90.0).zip(read("longitude", 180.0))
            } else {
                self.place.poll("here", 21_600 * SECOND, 60 * SECOND, here)
            };
            place.and_then(|at| {
                let of = format!("{at:?}");
                self.now
                    .poll(&of, 600 * SECOND, 60 * SECOND, move || Sky::at(at))
            })
        };
        match sky {
            Some(sky) => Content::value(sky.say(set.text("format"), set.is("units", "imperial"))),
            None if set.on("hide") && !facts.editing => Content::Nothing,
            None => Content::value("Unavailable"),
        }
    }
}

pub static SOCIAL: Kind = Kind::new(
    ("social_stats", "Social Media Stats", Group::Info, "star"),
    "A YouTube or Twitch channel's followers, live.",
    || rows![
        "site": Opt::radio("Platform", &[("youtube", "YouTube"), ("twitch", "Twitch")]).about("YouTube's numbers come from mixerno.space, Twitch's from decapi.me.") => "youtube",
        "channel": Opt::text("Channel").about("A name, an address or an id.").placeholder("@name") => "",
        "format": Opt::text("What it says").about("#count for followers, #goal how many to the next milestone, #views and #videos on YouTube, #viewers on Twitch.") => "Subscribers: #count",
        "compact": Opt::switch("Short numbers").about("2,670,869 as 2.7M.") => false,
        "hide": Opt::switch("Hide when unknown") => false,
    ],
    || Box::new(Social::default()),
)
.affix("", "")
.tags(&["youtube", "twitch", "subscribers", "followers"]);

#[derive(Default)]
struct Social {
    stats: Wire<Answer>,
}

#[derive(Clone, Debug, PartialEq)]
enum Answer {
    Nobody,
    Is(Stats),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Stats {
    count: i64,
    goal: i64,
    views: i64,
    videos: i64,
    viewers: i64,
}

/// The next round number: 90 after 83, 3,000,000 after 2,670,869.
fn milestone(count: i64) -> i64 {
    let mut step = 1;
    while step * 10 <= count && step < 1_000_000 {
        step *= 10;
    }
    (count / step + 1) * step
}

fn is_channel_id(id: &str) -> bool {
    let rest = id.strip_prefix("UC").unwrap_or_default();
    rest.len() == 22
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c))
}

/// What an address, `@name` or id says after the site.
fn channel_path(input: &str) -> String {
    let mut path = input.trim();
    for start in [
        "https://",
        "http://",
        "www.",
        "m.",
        "youtube.com/",
        "twitch.tv/",
    ] {
        path = path.strip_prefix(start).unwrap_or(path);
    }
    let path = path.split(['?', '#']).next().unwrap_or_default();
    path.trim_matches('/').to_owned()
}

/// Only what may stand in an address.
fn safe(path: &str) -> bool {
    !path.is_empty()
        && path
            .chars()
            .all(|c| c.is_alphanumeric() || "@/_-.".contains(c))
        && !path.contains("..")
}

/// None when the site didn't answer, an empty one when it knows no such channel.
fn youtube_id(input: &str) -> Option<String> {
    let path = channel_path(input);
    let path = path
        .strip_prefix("channel/")
        .or(path.strip_prefix("c/"))
        .unwrap_or(&path);
    if is_channel_id(path) {
        return Some(path.into());
    }
    if !safe(path) {
        return Some(String::new());
    }
    let page = if path.starts_with("user/") || path.starts_with('@') {
        net::text(&format!("https://www.youtube.com/{path}"))?
    } else {
        net::text(&format!("https://www.youtube.com/@{path}"))?
    };
    let after = |key: &str| {
        let at = page.find(key)? + key.len();
        page.get(at..at + 24).filter(|id| is_channel_id(id))
    };
    let id = after("<link rel=\"canonical\" href=\"https://www.youtube.com/channel/")
        .or_else(|| after("\"externalId\":\""));
    Some(id.unwrap_or_default().into())
}

fn youtube(input: &str) -> Option<Answer> {
    let id = youtube_id(input)?;
    if id.is_empty() {
        return Some(Answer::Nobody);
    }
    let url = format!("https://mixerno.space/api/youtube-channel-counter/user/{id}");
    youtube_stats(&net::json(&url)?).map(Answer::Is)
}

fn youtube_stats(json: &Json) -> Option<Stats> {
    let counts = json["counts"].as_array()?;
    let of = |name: &str| {
        let one = counts.iter().find(|c| c["value"] == name)?;
        one["count"].as_f64().map(|n| n as i64)
    };
    let count = of("subscribers").or_else(|| of("apisubscribers"))?;
    Some(Stats {
        count,
        goal: of("goal").unwrap_or(milestone(count) - count),
        views: of("views").or_else(|| of("apiviews")).unwrap_or(0),
        videos: of("videos").or_else(|| of("apivideos")).unwrap_or(0),
        viewers: 0,
    })
}

fn twitch(input: &str, viewers: bool) -> Option<Answer> {
    let name = channel_path(input).trim_matches('@').to_lowercase();
    if !safe(&name) || name.contains('/') {
        return Some(Answer::Nobody);
    }
    let ask = |what: &str| net::text(&format!("https://decapi.me/twitch/{what}/{name}"));
    let said = ask("followcount")?;
    let Ok(count) = said.trim().parse::<i64>() else {
        // It answers a mistake in words, its own troubles by their number.
        let trouble = ["429", "500", "503", "Too Many Requests"];
        return (!trouble.iter().any(|t| said.contains(t))).then_some(Answer::Nobody);
    };
    let viewers = viewers.then(|| ask("viewercount")).flatten();
    Some(Answer::Is(Stats {
        count,
        goal: milestone(count) - count,
        // "name is offline" is nobody.
        viewers: viewers.and_then(|v| v.trim().parse().ok()).unwrap_or(0),
        ..Stats::default()
    }))
}

fn short(count: i64) -> String {
    let size = count.unsigned_abs() as f64;
    let (by, unit) = match size {
        n if n >= 1e9 => (1e9, "B"),
        n if n >= 1e6 => (1e6, "M"),
        n if n >= 1e3 => (1e3, "K"),
        _ => return count.to_string(),
    };
    let places = usize::from(size / by < 100.0);
    format!("{:.places$}{unit}", count as f64 / by)
}

impl Widget for Social {
    fn content(&mut self, set: Set, facts: &Facts, _: &Pen) -> Content {
        let channel = set.text("channel").trim();
        let format = set.text("format");
        let answer = if facts.example {
            Some(Answer::Is(Stats {
                count: 2_670_869,
                goal: 329_131,
                views: 357_228_439,
                videos: 6086,
                viewers: 1204,
            }))
        } else if channel.is_empty() {
            None
        } else {
            let (on_twitch, viewers) = (set.is("site", "twitch"), format.contains("#viewers"));
            let of = format!("{on_twitch}{viewers}{channel}");
            let own = channel.to_owned();
            self.stats.poll(&of, 15 * SECOND, 30 * SECOND, move || {
                if on_twitch {
                    twitch(&own, viewers)
                } else {
                    youtube(&own)
                }
            })
        };
        let Some(Answer::Is(stats)) = answer else {
            if set.on("hide") && !facts.editing {
                return Content::Nothing;
            }
            return Content::value(match answer {
                Some(_) => "Unknown Channel",
                None if channel.is_empty() => "No Channel",
                None => "Unavailable",
            });
        };
        let say = |n: i64| {
            if set.on("compact") {
                short(n)
            } else {
                thousands(n)
            }
        };
        // The longer word first: `#view` is in both.
        Content::value(
            format
                .replace("#count", &say(stats.count))
                .replace("#goal", &say(stats.goal))
                .replace("#viewers", &say(stats.viewers))
                .replace("#views", &say(stats.views))
                .replace("#videos", &say(stats.videos)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_weather_reads_and_says() {
        let sky = Sky::read(&json!({"current": {
            "temperature_2m": -0.3, "relative_humidity_2m": 81, "apparent_temperature": -4.6,
            "precipitation": 1.27, "weather_code": 73, "wind_speed_10m": 16.1, "is_day": 0,
        }}))
        .unwrap();
        let all = "#cond #temp #feels #humidity #wind #precip #daynight";
        assert_eq!(sky.say(all, false), "Snow 0°C -5°C 81% 16 km/h 1.3mm Night");
        assert_eq!(sky.say(all, true), "Snow 31°F 24°F 81% 10 mph 0.05in Night");
        assert_eq!(Sky::read(&json!({"error": true})), None);
    }

    #[test]
    fn a_channel_is_found_however_it_is_written() {
        assert_eq!(channel_path("https://www.youtube.com/@Name/?a=b"), "@Name");
        assert_eq!(channel_path("https://m.twitch.tv/name"), "name");
        assert!(is_channel_id("UCabcdefghijklmnopqrst-_"));
        assert!(!is_channel_id("UCshort"));
        assert!(!safe("a b") && !safe("../x") && safe("@some.name"));
        let counts = json!({"counts": [
            {"value": "subscribers", "count": 2_670_869.0}, {"value": "views", "count": 5},
        ]});
        let stats = youtube_stats(&counts).unwrap();
        assert_eq!(
            (stats.count, stats.goal, stats.views),
            (2_670_869, 329_131, 5)
        );
        assert_eq!((milestone(83), milestone(0), milestone(999)), (90, 1, 1000));
        assert_eq!(
            (short(999), short(2_670_869), short(357_228_439)),
            ("999".into(), "2.7M".into(), "357M".into())
        );
    }
}
