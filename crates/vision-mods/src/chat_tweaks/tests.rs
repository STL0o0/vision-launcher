use super::*;

#[test]
fn only_somebody_elses_word_counts() {
    let named = |line| is_named(line, "Steve");
    assert!(named("<Alex> hi steve!"));
    assert!(named("[MVP+] Alex: steve, come here"));
    assert!(!named("<Steve> Steve here"));
    assert!(!named("Steve joined the game"));
    assert!(!named("<Alex> Steven is here"));
    assert!(!is_named("<Alex> hi", ""));
}

#[test]
fn a_click_is_told_in_words() {
    let run = ClickEvent::RunCommand("/home".into());
    assert_eq!(does(&run).as_deref(), Some("Runs /home"));
    let long = ClickEvent::OpenUrl(format!("https://{}", "a".repeat(500)));
    assert!(does(&long).unwrap().chars().count() < 220);
    assert_eq!(does(&ClickEvent::ChangePage(2)), None);
}

#[test]
fn the_chat_is_told_nothing_while_this_is_off() {
    let mut set = ChatTweaks::default();
    assert_eq!(set.engine(), None);
    set.enabled = true;
    let engine = set.engine().unwrap();
    assert_eq!(engine.times, None);
    assert_eq!(engine.stack.unwrap().around, ("(", ")"));
    set.times = When::Always;
    set.clock = Clock::Half;
    assert_eq!(set.engine().unwrap().times.unwrap().format, "%-I:%M %p");
}
