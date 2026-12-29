use super::*;

fn report(error: &str) -> String {
    format!(
        "---- Vision Crash Report ----\n// Oh.\n\nTime: 2026-12-29 09:00:00\nDescription: Unexpected \
         error\n\n{error}\n\tat horizon::pipeline::shader::draw (a.rs:1:2)\n\n\nA detailed walkthrough of \
         the error\n-- System Details --\n\tFirst graphics device loss: device lost\n"
    )
}

#[test]
fn a_crash_is_called_by_its_cause() {
    let cause = |error: &str| of_crash(&report(error)).cause;
    assert_eq!(cause("Manually triggered debug crash"), "You asked for it");
    assert_eq!(
        cause("panicked at a.rs:1:2:\nthe graphics driver stopped answering: the GPU"),
        "Your graphics driver"
    );
    assert_eq!(
        cause("memory allocation of 99 bytes failed"),
        "Not enough memory"
    );
    // The names in the stack and the details say nothing.
    assert_eq!(
        cause("panicked at a.rs:1:2:\nindex out of bounds"),
        "Something in the game itself"
    );
    assert_eq!(
        cause("panicked at a.rs:1:2:\nout of memory\nin native mod fancy_lights, hook tick"),
        "The mod fancy_lights"
    );
    assert_eq!(
        cause(
            "no\nin native mod runtime, hook tick\nin converted package lamps, export a, call site b"
        ),
        "The mod lamps"
    );
}

#[test]
fn a_lost_connection_is_explained_only_when_there_is_more_to_say() {
    let cause = |text: &str, key: &str| of_disconnect(text, &[key.into()]).map(|t| t.cause);
    assert_eq!(
        cause("Délai dépassé", "disconnect.timeout").as_deref(),
        Some("No answer in time")
    );
    assert_eq!(
        cause("You are not whitelisted on this server!", "").as_deref(),
        Some("The server's whitelist")
    );
    assert_eq!(
        cause("Kicked: no griefing", "multiplayer.disconnect.kicked"),
        None
    );
    assert_eq!(
        cause("Disconnected", "multiplayer.disconnect.generic"),
        None
    );
}

#[test]
fn what_is_shared_names_nobody() {
    let text = clean(
        "path C:\\Users\\Jane Doe\\AppData and /home/jane/x, --accessToken abcdefgh12345678, \
         \"access_token\":\"eyJhbGciOi.J9eyJz.dWI\" at 203.0.113.7:25565, version 26.3.0.1",
    );
    for secret in ["Jane", "jane", "abcdefgh", "eyJ", "203.0"] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
    assert!(text.contains("\\AppData") && text.contains("/x,") && text.contains("26.3.0.1"));
}

#[test]
fn only_the_sites_own_links_are_opened() {
    let mc = |url: &str| link(&json!(url), "https://mclo.gs/");
    assert_eq!(
        mc("https://mclo.gs/aBc12").as_deref(),
        Some("https://mclo.gs/aBc12")
    );
    assert_eq!(mc("https://mclo.gs/a?b"), None);
    assert_eq!(mc("https://mclo.gs.example/a"), None);
}

/// One test for the whole way, since the settings and the note are shared.
#[test]
fn a_crash_is_noted_shown_once_and_counted() {
    let home = std::env::temp_dir().join(format!("vision-crash-{}", std::process::id()));
    let file = home.join("report.txt");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(&file, report("boom")).unwrap();
    let again = || read_note(&note_at(&home)).unwrap()["again"] == true;
    let world = Place::World("My World".into());
    write_note(&home, &file, "boom", Some(world.clone()), 1000).unwrap();
    assert!(again());
    // It crashes again before it shows anything: the way back is still known.
    write_note(&home, &file, "boom", None, 1010).unwrap();
    let shown = take_note(&home, 1020).unwrap();
    assert_eq!((shown.kind, shown.place), (Kind::Crash, Some(world)));
    assert_eq!(shown.file.as_deref(), Some(file.as_path()));
    assert!(shown.tabs[1].text.contains("boom"));
    assert_eq!(take_note(&home, 1021), None);
    // The launcher starts it no more than it may, until there was peace for a while.
    write_note(&home, &file, "boom", None, 1030).unwrap();
    assert!(again());
    write_note(&home, &file, "boom", None, 1040).unwrap();
    assert!(!again());
    write_note(&home, &file, "boom", None, 1040 + TOGETHER).unwrap();
    assert!(again());
    // Without its report the note's own words do; an old one is not news.
    std::fs::remove_file(&file).unwrap();
    assert_eq!(take_note(&home, 1700).unwrap().file, None);
    write_note(&home, &file, "boom", None, 2000).unwrap();
    assert_eq!(take_note(&home, 2001 + STALE), None);
    std::fs::remove_dir_all(&home).unwrap();
}

/// Also one test, for what is shown is shared.
#[test]
fn a_reason_shows_until_it_is_closed_or_gone() {
    let keys = ["disconnect.timeout".to_owned()];
    let server = || Some(Place::Server("a.example".into()));
    lost(Some(("Timed out", &keys)), server);
    let shown = trouble().unwrap();
    assert_eq!((shown.kind, shown.place.clone()), (Kind::Lost, server()));
    dismiss();
    lost(Some(("Timed out", &keys)), server);
    assert_eq!(trouble(), None);
    lost(None, server);
    lost(Some(("Timed out", &keys)), server);
    assert!(trouble().is_some());
    lost(None, server);
    assert_eq!(trouble(), None);
}
