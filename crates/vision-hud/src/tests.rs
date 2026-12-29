//! What the widgets say, without a screen.
use crate::{
    Facts, Happened, Kind, LAYER, Piece,
    canvas::{Place as Spot, Ruler, Slant},
    kind::{Content, Pen, Set, Values, Widget},
    look::{Look, STYLE},
    widgets,
};
use horizon_client_render::hud::HudAtlas;
use std::sync::{Mutex, MutexGuard};
use vision_config::{Document, Module, Value};

/// The layer and the style are the game's one and only.
pub(crate) fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    ONE.lock().unwrap_or_else(|e| e.into_inner())
}

fn atlas() -> &'static HudAtlas {
    // It is not made to be shared, so every test has its own.
    thread_local!(static ATLAS: &'static HudAtlas = Box::leak(Box::new(HudAtlas::boot())));
    ATLAS.with(|atlas| *atlas)
}

fn content(
    kind: &'static Kind,
    widget: &mut dyn Widget,
    values: &Values,
    facts: &Facts,
) -> Content {
    let look = Look::read(kind, Set(values));
    let ruler = Ruler {
        atlas: atlas(),
        place: Spot {
            origin: (0.0, 0.0),
            scale: 1.0,
            gui: 2.0,
        },
        slant: Slant::default(),
    };
    widget.hear(Set(values), facts);
    widget.content(Set(values), facts, &Pen { ruler, look: &look })
}

fn says(id: &str, facts: &Facts, change: &[(&'static str, Value)]) -> String {
    let kind = widgets::find(id).unwrap();
    let mut values = kind.start().clone();
    for (key, value) in change {
        assert!(
            values.insert(key, value.clone()).is_some(),
            "{id} has no {key}"
        );
    }
    match content(kind, kind.widget().as_mut(), &values, facts) {
        Content::Value(text, _) => text,
        Content::Cells(lines, _) => {
            let cell = |cell: &crate::text::Line| crate::text::plain(cell);
            let line = |line: &Vec<_>| line.iter().map(cell).collect::<String>();
            lines.iter().map(line).collect::<Vec<_>>().join("\n")
        }
        other => format!("{other:?}"),
    }
}

fn yes() -> Value {
    Value::Bool(true)
}
fn no() -> Value {
    Value::Bool(false)
}
fn pick(id: &str) -> Value {
    Value::Text(id.into())
}

#[test]
fn every_widget_shows_an_example() {
    let example = Facts::default().example();
    let mut ids = std::collections::HashSet::new();
    for kind in widgets::ALL {
        assert!(ids.insert(kind.id), "{} twice", kind.id);
        let shown = content(kind, kind.widget().as_mut(), kind.start(), &example);
        assert_ne!(shown, Content::Nothing, "{}", kind.id);
        assert!(
            horizon_client_render::vision::icon(kind.icon).is_some(),
            "no icon {}",
            kind.icon
        );
        let mut keys = std::collections::HashSet::new();
        for opt in kind.options() {
            assert!(keys.insert(opt.key), "{}: {} twice", kind.id, opt.key);
            let start = kind.start()[opt.key].clone();
            assert_eq!(
                opt.accept(start.clone()),
                Some(start),
                "{}: {}",
                kind.id,
                opt.key
            );
            for when in &opt.when {
                assert!(
                    kind.start().contains_key(when.key),
                    "{}: no {}",
                    kind.id,
                    when.key
                );
            }
        }
    }
}

#[test]
fn they_say_what_they_should() {
    let facts = Facts::default().example();
    let cases: &[(&str, &[(&str, Value)], &str)] = &[
        ("fps", &[], "141"),
        (
            "fps",
            &[("format", pick("#fps/#low1/#low01"))],
            "141/105/83",
        ),
        ("position", &[], "X: 128.50\nY: 64.00\nZ: -256.50"),
        (
            "position",
            &[
                ("across", pick("across")),
                ("zeros", no()),
                ("dimension", pick("nether")),
            ],
            "X: 16.06, Y: 64, Z: -32.06",
        ),
        (
            "position",
            &[("facing", yes()), ("y", no())],
            "X: 128.50  (+)\nZ: -256.50  (-)",
        ),
        (
            "facing",
            &[("bearing", yes()), ("axis", yes())],
            "North East +X -Z (45°)",
        ),
        ("facing", &[("style", pick("short"))], "NE"),
        ("game_time", &[], "14:30"),
        ("game_time", &[("half", yes())], "02:30 PM"),
        ("digital_clock", &[("full", no())], "10:09:30 AM"),
        ("day", &[], "42"),
        ("memory", &[], "3.4 GB"),
        ("memory", &[("show", pick("percent"))], "42.5%"),
        ("shaders", &[], "Evergreen Shaders v2.1"),
        ("entities", &[], "24/87"),
        ("speed", &[("places", Value::Number(1.0))], "5.6 m/s"),
        ("tps", &[], "19.97"),
        (
            "ping",
            &[("format", pick("#ping (#avg, #high)"))],
            "42 (48, 87)",
        ),
        ("cps", &[], "9 | 4"),
        ("reach", &[], "2.87"),
        ("placed", &[], "7"),
    ];
    for (id, change, expected) in cases {
        assert_eq!(&says(id, &facts, change), expected, "{id} {change:?}");
    }
}

#[test]
fn a_combo_ends_when_you_are_hit() {
    let kind = widgets::find("combo").unwrap();
    let mut combo = kind.widget();
    let mut facts = Facts::default();
    let mut say = |now: f64, happened: Vec<Happened>| {
        facts.now = now;
        facts.happened = happened.into_iter().map(|h| (now, h)).collect();
        match content(kind, combo.as_mut(), kind.start(), &facts) {
            Content::Value(text, _) => text,
            other => format!("{other:?}"),
        }
    };
    let hit = |target| Happened::Hit {
        target,
        player: true,
    };
    assert_eq!(say(10.0, vec![]), "0");
    assert_eq!(say(10.1, vec![hit(5), hit(5)]), "2");
    assert_eq!(say(11.0, vec![hit(5)]), "3");
    assert_eq!(say(11.1, vec![hit(6)]), "1");
    assert_eq!(say(11.2, vec![Happened::Hurt]), "0");
    assert_eq!(say(11.3, vec![hit(6)]), "1");
    assert_eq!(say(13.4, vec![]), "0");
}

#[test]
fn clicks_are_counted_for_a_second() {
    let kind = widgets::find("cps").unwrap();
    let mut cps = kind.widget();
    let click = |i| (f64::from(i) / 10.0, Happened::Click(false));
    let mut facts = Facts {
        now: 0.75,
        happened: (0..8).map(click).collect(),
        ..Facts::default()
    };
    let shown = content(kind, cps.as_mut(), kind.start(), &facts);
    assert_eq!(shown, Content::value("8 | 0"));
    facts.happened.clear();
    facts.now = 1.35;
    let shown = content(kind, cps.as_mut(), kind.start(), &facts);
    assert_eq!(shown, Content::value("4 | 0"));
}

#[test]
fn the_tick_rate_comes_from_the_servers_clock() {
    let kind = widgets::find("tps").unwrap();
    let mut tps = kind.widget();
    let mut facts = Facts::default();
    let mut shown = Content::Nothing;
    for second in 0..6 {
        // Fifteen ticks every second.
        facts.now = f64::from(second);
        facts.happened = vec![(facts.now, Happened::Time(1000 + i64::from(second) * 15))];
        shown = content(kind, tps.as_mut(), kind.start(), &facts);
    }
    assert_eq!(shown, Content::value("15.00"));
}

fn find(id: u32) -> &'static Piece {
    LAYER.find(id).unwrap()
}

#[test]
fn the_layer_reads_back_what_it_wrote() {
    let _one = alone();
    LAYER.load(&serde_json::Map::new());
    let fps = LAYER.add(widgets::find("fps").unwrap());
    let shape = LAYER.add(widgets::find("shape").unwrap());
    assert!(fps.set("prefix", Value::Text("Frames ".into())));
    assert!(!fps.set("nothing", yes()));
    shape.change(|state| {
        state.locked = true;
        state.place = crate::Place::at((900.0, 20.0), (48.0, 48.0), (960.0, 540.0));
    });
    let mut file = LAYER.to_json();
    let huds = file["huds"].as_array_mut().unwrap();
    huds.push(serde_json::json!({"kind": "from_the_future", "id": 9000, "set": {"a": 1}}));
    let kept = shape.state();

    LAYER.load(&serde_json::Map::new());
    assert!(LAYER.pieces().is_empty());
    assert!(LAYER.load(&file).is_empty());
    assert_eq!(LAYER.pieces().len(), 2);
    assert_eq!(
        find(fps.id).value("prefix"),
        Some(Value::Text("Frames ".into()))
    );
    assert_eq!(*find(shape.id).state(), *kept);
    assert_eq!(LAYER.to_json()["huds"], file["huds"]);

    // A broken option is its default again and the rest stays.
    let huds = file["huds"].as_array_mut().unwrap();
    huds[0]["set"]["text_scale"] = "big".into();
    assert_eq!(LAYER.load(&file), ["FPS"]);
    assert_eq!(
        find(fps.id).value("prefix"),
        Some(Value::Text("Frames ".into()))
    );
    assert_eq!(find(fps.id).value("text_scale"), Some(Value::Number(1.0)));
    LAYER.load(&serde_json::Map::new());
}

#[test]
fn the_style_changes_the_widgets_that_have_it() {
    let _one = alone();
    LAYER.load(&serde_json::Map::new());
    let (a, b) = (
        LAYER.add(widgets::find("fps").unwrap()),
        LAYER.add(widgets::find("cps").unwrap()),
    );
    b.set("radius", Value::Number(9.0));
    let before = STYLE.get();
    STYLE.change(|style| style.radius = 2.0);
    LAYER.restyle(&before);
    assert_eq!(a.value("radius"), Some(Value::Number(2.0)));
    assert_eq!(b.value("radius"), Some(Value::Number(9.0)));
    let new = LAYER.add(widgets::find("day").unwrap());
    assert_eq!(new.value("radius"), Some(Value::Number(2.0)));
    STYLE.reset_all();
    LAYER.load(&serde_json::Map::new());
}
