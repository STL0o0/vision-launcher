use super::*;

/// Runs the search on a pretended game whose frame rate `fps` works out of what is on.
fn find(mods: usize, set: SlowMods, fps: impl Fn(&[bool], usize) -> f64) -> Finder {
    let names = (0..mods).map(|i| format!("Mod {i}")).collect();
    let mut finder = Finder::new(names, set, 0.0);
    let mut now = 0.0;
    let mut frame = 0;
    loop {
        now += 1.0 / fps(finder.on(), frame);
        frame += 1;
        if finder.frame(now) == Next::Done {
            return finder;
        }
        assert!(now < 3600.0, "it never ends");
    }
}

#[test]
fn it_finds_the_one_slow_mod() {
    for slow in 0..13 {
        let found = find(13, SlowMods::default(), |on, _| {
            if on[slow] { 200.0 } else { 300.0 }
        });
        assert_eq!(found.conclusion(), Some(Conclusion::Found));
        assert_eq!(found.found(), [format!("Mod {slow}")]);
        assert!(found.report().contains("on its own"), "{}", found.report());
    }
}

#[test]
fn it_finds_two_slow_mods_unless_told_to_stop() {
    let fps = |on: &[bool], _| 300.0 - 90.0 * f64::from(on[2]) - 80.0 * f64::from(on[7]);
    let found = find(9, SlowMods::default(), fps);
    let mut names = found.found();
    names.sort_unstable();
    assert_eq!(names, ["Mod 2", "Mod 7"]);
    let one = SlowMods {
        all: false,
        ..SlowMods::default()
    };
    assert_eq!(find(9, one, fps).found().len(), 1);
}

#[test]
fn a_mod_that_is_slow_only_with_another_is_said_to_be() {
    let found = find(6, SlowMods::default(), |on, _| {
        if on[0] && on[5] { 200.0 } else { 300.0 }
    });
    assert_eq!(found.found(), ["Mod 5"]);
    assert!(found.report().contains("along with your other mods"));
}

#[test]
fn it_blames_nobody_for_nothing() {
    let nothing = find(8, SlowMods::default(), |_, _| 300.0);
    assert_eq!(nothing.conclusion(), Some(Conclusion::NoLoss));
    // Each costs a little.
    let spread = find(8, SlowMods::default(), |on, _| {
        300.0 - 12.0 * on.iter().filter(|on| **on).count() as f64
    });
    assert_ne!(spread.conclusion(), Some(Conclusion::NoLoss));
    assert_eq!(spread.conclusion(), Some(Conclusion::Spread));
    // The rate jumps about by itself.
    let wild = find(8, SlowMods::default(), |_, frame| {
        if frame / 400 % 2 == 0 { 100.0 } else { 400.0 }
    });
    assert_eq!(wild.conclusion(), Some(Conclusion::Unstable));
}

#[test]
fn the_frame_rate_runs_free_only_while_it_measures() {
    // Alone in its process this would be false before; other tests may be measuring.
    let finder = Finder::new(vec!["One".into()], SlowMods::default(), 0.0);
    assert!(running());
    assert!(
        finder
            .says()
            .starts_with("Finding the slow mod: 1 of about")
    );
}
