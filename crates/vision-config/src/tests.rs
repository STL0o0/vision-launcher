use crate::{
    Category, Colour, Document, Keybind, Live, Module, Opt, Settings, Store, Value, choice, colour,
    keybind,
    option::{Range, Shown},
    profiles::{self, check_name},
    settings, share,
    store::Notice,
};
use serde_json::{Map, json};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

choice! { enum Shape { Cross "cross" "Cross", Dot "dot" "Dot", Circle "circle" "Circle" } }

settings! {
    struct Sample in SAMPLE = ("sample", "Sample", "For the tests.", Category::Utility, "enabled") {
        enabled: bool = false => Opt::switch("Enabled"),
        scale: f32 = 1.0 => Opt::slider("Scale", 0.0, 2.0).step(0.1).needs("enabled"),
        count: i32 = 3 => Opt::number("Count", 1.0, 10.0).was(&["amount"]),
        shape: Shape = Shape::Dot => Opt::dropdown("Shape", Shape::CHOICES),
        dot_size: u8 = 2 => Opt::slider("Dot size", 1.0, 8.0).only_if("shape", &["dot"]),
        colour: Colour = Colour::WHITE => Opt::colour("Colour"),
        key: Keybind = Keybind::key("key.keyboard.g") => Opt::keys("Key"),
        words: Vec<String> = vec!["hi".into()] => Opt::texts("Words"),
        shown: Vec<Shape> = vec![Shape::Cross] => Opt::multi("Shown", Shape::CHOICES),
        span: [f32; 2] = [1.0, 4.0] => Opt::range("Span", 0.0, 10.0),
        token: String = String::new() => Opt::text("Token").secret(),
        go: () = () => Opt::button("Go", "Run"),
    }
}

/// A module of its own for each test, so they can run at the same time.
fn sample() -> &'static Live<Sample> {
    Box::leak(Box::new(Live::new()))
}

fn store(root: &Path, live: &'static Live<Sample>) -> Store {
    Store::open(root.join("vision"), vec![live])
}

fn text(s: &str) -> Value {
    Value::Text(s.into())
}

#[test]
fn a_value_is_held_to_what_its_option_takes() {
    let live = sample();
    assert!(live.set("scale", Value::Number(9.0)));
    assert_eq!(live.get().scale, 2.0);
    assert!(live.set("shape", text("CIRCLE")));
    assert_eq!(live.get().shape, Shape::Circle);
    assert!(!live.set("shape", text("star")));
    assert!(!live.set("scale", text("big")));
    assert!(!live.set("nothing", Value::Bool(true)));
    assert!(!live.set("go", Value::Bool(true)));
    // The ends of a span come out in order.
    let ends = |a, b| Value::List(vec![Value::Number(a), Value::Number(b)]);
    assert!(live.set("span", ends(12.0, 3.0)));
    assert_eq!(live.get().span, [3.0, 10.0]);
    // Unknown choices leave the list, the rest stays.
    let picks = Value::List(vec![text("dot"), text("star"), text("circle")]);
    assert!(live.set("shown", picks));
    assert_eq!(live.get().shown, [Shape::Dot, Shape::Circle]);
}

#[test]
fn only_a_real_change_counts_as_one() {
    let live = sample();
    let before = live.version();
    assert!(live.set("count", Value::Number(3.0)));
    assert_eq!(live.version(), before);
    assert!(!live.take_unsaved());
    assert!(live.set("count", Value::Number(4.0)));
    assert_ne!(live.version(), before);
    assert!(!live.is_default("count"));
    assert!(live.reset("count"));
    assert!(live.is_default("count"));
}

#[test]
fn options_grey_out_or_leave_with_the_option_they_need() {
    let live = sample();
    let shown = |key| live.shown(live.option(key).unwrap());
    assert_eq!(shown("scale"), Shown::Greyed);
    assert_eq!(shown("dot_size"), Shown::Yes);
    live.set("enabled", Value::Bool(true));
    live.set("shape", text("cross"));
    assert_eq!(shown("scale"), Shown::Yes);
    assert_eq!(shown("dot_size"), Shown::Hidden);
    assert!(live.enabled());
}

#[test]
fn every_condition_names_an_option_that_is_there() {
    for option in Sample::options() {
        for when in &option.when {
            assert!(SAMPLE.option(when.key).is_some(), "{}", option.key);
        }
    }
}

#[test]
fn settings_come_back_from_their_file() {
    let dir = tempfile::tempdir().unwrap();
    let live = sample();
    let mut s = store(dir.path(), live);
    live.change(|v| {
        v.scale = 0.3;
        v.words = vec!["a".into(), "b".into()];
        v.colour = Colour::new(0x80FF_0010)
            .with_chroma(2.0)
            .with_gradient(0xFF00_FF00);
        v.key = Keybind {
            keys: vec!["key.mouse.4".into()],
            modifiers: keybind::CTRL | keybind::SHIFT,
        };
        v.shape = Shape::Circle;
    });
    let saved = live.get();
    s.save();
    let file = fs::read_to_string(dir.path().join("vision/config/sample.json")).unwrap();
    assert!(file.contains(r#""scale": 0.3,"#), "{file}");

    let again = sample();
    store(dir.path(), again);
    assert_eq!(again.get(), saved);
    assert!(!again.take_unsaved());
}

#[test]
fn an_old_name_and_an_unknown_entry_are_kept() {
    let live = sample();
    let file = json!({ "amount": 7, "from_the_future": { "x": 1 }, "shape": 0 });
    assert!(live.load(file.as_object().unwrap()).is_empty());
    assert_eq!(live.get().count, 7);
    // Choices were once kept by their place.
    assert_eq!(live.get().shape, Shape::Cross);
    let out = live.to_json();
    assert_eq!(out["from_the_future"], json!({ "x": 1 }));
    assert_eq!(out["count"], json!(7));
    assert!(!out.contains_key("amount"));
    assert!(!out.contains_key("go"));
}

#[test]
fn a_bad_option_goes_back_to_its_default_and_the_file_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("vision/config");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("sample.json"), r#"{"scale":"large","count":9}"#).unwrap();
    let live = sample();
    let mut s = store(dir.path(), live);
    assert_eq!((live.get().scale, live.get().count), (1.0, 9));
    let reset = |options| Notice::Reset {
        id: "sample",
        options,
    };
    assert_eq!(s.take_notices(), [reset(vec!["Scale"])]);
    assert!(folder.join("sample.json.corrupted").exists());

    fs::write(folder.join("sample.json"), "{ not json").unwrap();
    let live = sample();
    let mut s = store(dir.path(), live);
    assert_eq!(*live.get(), Sample::default());
    assert_eq!(s.take_notices(), [reset(vec![])]);
}

#[test]
fn changes_are_written_once_they_settle_and_outside_changes_are_read() {
    let dir = tempfile::tempdir().unwrap();
    let live = sample();
    let mut s = store(dir.path(), live);
    let file = dir.path().join("vision/config/sample.json");
    let start = Instant::now() + Duration::from_secs(1);
    live.set("count", Value::Number(5.0));
    s.tick(start);
    assert!(!file.exists());
    s.tick(start + Duration::from_millis(600));
    assert!(file.exists());

    fs::write(&file, r#"{"count":8}"#).unwrap();
    let later = fs::metadata(&file).unwrap().modified().unwrap() + Duration::from_secs(5);
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(later)
        .unwrap();
    s.tick(start + Duration::from_secs(2));
    assert_eq!(live.get().count, 8);
}

#[test]
fn each_profile_has_its_own_settings() {
    let dir = tempfile::tempdir().unwrap();
    let live = sample();
    let mut s = store(dir.path(), live);
    live.set("count", Value::Number(5.0));
    s.create_profile(" PvP ").unwrap();
    assert_eq!((s.profile(), live.get().count), ("PvP", 3));
    live.set("count", Value::Number(9.0));
    s.set_favourite("PvP", true).unwrap();
    s.set_profile_icon("PvP", "sword").unwrap();
    s.open_profile("").unwrap();
    assert_eq!(live.get().count, 5);

    s.copy_profile("PvP", "Bridge").unwrap();
    s.rename_profile("PvP", "Duels").unwrap();
    assert_eq!(s.profile_names(), ["", "Bridge", "Duels"]);
    assert!(s.is_favourite("Duels") && !s.is_favourite("PvP"));
    assert_eq!(s.profile_icon("Duels"), "sword");
    assert_eq!(s.profile_icon("Bridge"), "sword");
    s.rename_profile("Duels", "duels").unwrap();
    s.open_profile("Bridge").unwrap();
    assert_eq!(live.get().count, 9);

    // It is still open the next time.
    let again = sample();
    let mut s = store(dir.path(), again);
    assert_eq!((s.profile(), again.get().count), ("Bridge", 9));
    s.delete_profile("Bridge").unwrap();
    assert_eq!((s.profile(), again.get().count), ("", 5));
    assert_eq!(s.profile_names(), ["", "duels"]);

    assert!(
        matches!(s.create_profile("Duels"), Err(profiles::Error::Exists(_)))
            || cfg!(target_os = "linux")
    );
    assert!(matches!(
        s.open_profile("gone"),
        Err(profiles::Error::Missing(_))
    ));
    assert!(s.delete_profile("").is_err());
}

#[test]
fn a_profile_name_works_on_every_system() {
    assert_eq!(check_name("  Bed Wars 4v4 ").unwrap(), "Bed Wars 4v4");
    for bad in [
        "", "  ", ".", "..", "a/b", r"a\b", "a:b", "end.", ".hidden", "con", "COM1.x", "a$b",
    ] {
        assert!(check_name(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_exported_profile_can_be_taken_in_and_keeps_secrets_out() {
    let dir = tempfile::tempdir().unwrap();
    let live = sample();
    let mut s = store(dir.path(), live);
    s.create_profile("Mine").unwrap();
    live.set("count", Value::Number(6.0));
    live.set("token", text("hunter2"));
    let zip = dir.path().join("Shared.zip");
    s.export_profile("Mine", &zip).unwrap();

    assert_eq!(s.import_profile(&zip).unwrap(), "Shared");
    assert_eq!(s.import_profile(&zip).unwrap(), "Shared 2");
    s.open_profile("Shared").unwrap();
    assert_eq!((live.get().count, live.get().token.as_str()), (6, ""));
    s.open_profile("Mine").unwrap();
    assert_eq!(live.get().token, "hunter2");

    // An archive dropped in the folder joins the list and is gone after.
    let dropped = dir.path().join("vision/profiles/Dropped.zip");
    fs::copy(&zip, &dropped).unwrap();
    assert!(s.profile_names().contains(&"Dropped".into()));
    assert!(!dropped.exists());
}

#[test]
fn an_archive_can_not_write_outside_its_profile() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let s = store(dir.path(), sample());
    let path = dir.path().join("Bad.zip");
    let mut zip = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    zip.start_file(
        "../../escaped.json",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(b"{}").unwrap();
    zip.finish().unwrap();
    assert!(s.import_profile(&path).is_err());
    assert!(!dir.path().join("escaped.json").exists());
    assert!(!dir.path().join("vision/profiles/Bad").exists());
}

#[test]
fn a_share_code_carries_settings_but_no_secrets() {
    let (from, to) = (sample(), sample());
    from.set("count", Value::Number(8.0));
    from.set("token", text("hunter2"));
    let mut code = share::code(from);
    code.insert(20, '\n');
    assert_eq!(share::code_mod(&code).unwrap(), "sample");
    to.set("token", text("mine"));
    let done = share::apply(to, &code).unwrap();
    assert!(done.skipped.is_empty(), "{done:?}");
    assert_eq!((to.get().count, to.get().token.as_str()), (8, "mine"));

    assert_eq!(share::apply(to, "hello"), Err(share::Refused::NotACode));
    assert_eq!(share::apply(to, &code[..40]), Err(share::Refused::Damaged));
    assert_eq!(share::apply(to, "VISION1:!!"), Err(share::Refused::Damaged));
}

#[test]
fn colours_read_every_form_and_chroma_runs_the_wheel() {
    let red = Colour::new(0xFFFF_0000);
    assert_eq!(Colour::from_json(&json!("#f00")), Some(red));
    assert_eq!(Colour::from_json(&json!("FF0000")), Some(red));
    assert_eq!(Colour::from_json(&json!([255, 0, 0, 255])), Some(red));
    assert_eq!(Colour::from_json(&json!(-65536)), Some(red));
    assert_eq!(Colour::from_json(&json!("#ff00zz")), None);
    assert_eq!(red.to_json(), json!([255, 0, 0, 255]));

    let chroma = red.with_chroma(1.0);
    assert_eq!(chroma.at(0.0), 0xFFFF_0000);
    assert_eq!(chroma.at(colour::CHROMA_CYCLE / 3.0), 0xFF00_FF00);
    assert_eq!(chroma.at(colour::CHROMA_CYCLE), 0xFFFF_0000);
    // The speed is kept while chroma is off.
    let off = Colour {
        chroma: false,
        ..red.with_chroma(3.0)
    };
    assert_eq!(Colour::from_json(&off.to_json()).unwrap().speed, 3.0);
    for argb in [
        0xFF12_3456,
        0x80AB_CDEF,
        0xFF00_0000,
        0xFFFF_FFFF,
        0xFF44_FF88,
    ] {
        assert_eq!(colour::from_hsva(colour::to_hsva(argb)), argb);
    }
    assert_eq!(red.with_gradient(0xFF00_00FF).along(0.5), 0xFF80_0080);
}

#[test]
fn a_bind_needs_every_key_held() {
    let bind = Keybind {
        keys: vec!["key.keyboard.g".into(), "key.mouse.4".into()],
        modifiers: keybind::SHIFT,
    };
    let held = |k: &str| k == "key.mouse.4";
    assert!(bind.pressed_by("key.keyboard.g", keybind::SHIFT | keybind::CTRL, held));
    assert!(!bind.pressed_by("key.keyboard.g", 0, held));
    assert!(!bind.pressed_by("key.keyboard.h", keybind::SHIFT, held));
    assert!(!Keybind::none().is_down(0, |_| true));
    let mut other = bind.clone();
    other.keys.reverse();
    assert!(bind.conflicts_with(&other));
    assert!(!Keybind::none().conflicts_with(&Keybind::none()));
    let name = |k: &str| k.rsplit('.').next().unwrap().to_uppercase();
    assert_eq!(bind.label(name), "Shift + G + 4");
    assert_eq!(Keybind::from_json(&bind.to_json()), Some(bind));
    assert_eq!(
        Keybind::from_json(&json!("key.keyboard.unknown")),
        Some(Keybind::none())
    );
}

#[test]
fn a_range_snaps_and_writes_clean_numbers() {
    let mut r = Range::new(0.0, 1.0);
    r.step = 0.1;
    assert_eq!(r.snap(0.31), 0.3);
    assert_eq!(r.snap(7.0), 1.0);
    r.unit = "x";
    assert_eq!(r.label(0.3), "0.3x");
    assert_eq!(r.label(1.0), "1x");
    assert_eq!(r.label(100.0), "100x");
    assert_eq!(r.label(-0.001), "0x");
}

#[test]
fn an_empty_file_is_every_default() {
    let live = sample();
    live.set("count", Value::Number(9.0));
    live.load(&Map::new());
    assert_eq!(*live.get(), Sample::default());
}

#[test]
fn a_refused_mod_is_off_and_cannot_be_switched_on() {
    crate::settings! {
        pub struct Flying in FLYING = ("test_flying", "Flying", "x", Category::Utility, "enabled") {
            enabled: bool = false => Opt::switch("Enabled"),
            speed: f32 = 1.0 => Opt::slider("Speed", 0.0, 9.0),
        }
    }
    assert!(FLYING.set("enabled", Value::Bool(true)));
    let before = FLYING.version();
    crate::refuse(&["test_flying"]);
    assert!(!FLYING.get().enabled && !FLYING.enabled());
    assert_ne!(FLYING.version(), before, "whoever keeps something of it looks again");
    assert!(!FLYING.set("enabled", Value::Bool(true)));
    assert!(!FLYING.get().enabled);
    assert!(FLYING.set("speed", Value::Number(5.0)), "the rest can be changed");
    // A profile that has it on changes nothing either, and the file keeps the choice.
    let file = FLYING.to_json();
    assert_eq!(file["enabled"], true);
    FLYING.load(&file);
    assert!(!FLYING.get().enabled);
    crate::refuse(&[]);
    assert!(FLYING.get().enabled && FLYING.get().speed == 5.0, "left again, it is as it was");
    assert!(!crate::refused("test_flying"));
}
