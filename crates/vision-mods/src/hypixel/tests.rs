use super::{chat::*, games::*, place::*, *};
use horizon_client_render::text::{self, Text};
use std::time::{Duration, Instant};

fn on() -> Hypixel {
    Hypixel {
        enabled: true,
        ..Hypixel::default()
    }
}

fn at(place: &str) -> State {
    let mut state = State::default();
    state.moved(Place::pretend(place));
    state
}

const ME: Me<'_> = Me {
    name: "Alex",
    idle: Duration::ZERO,
};

fn hear(state: &mut State, set: &Hypixel, text: &str) -> Option<String> {
    let shown = state.hear(set, &Text::literal(text), &ME, Instant::now());
    shown.map(|shown| shown.text.plain())
}

/// Everything that is sent within a minute.
fn sent(state: &mut State) -> Vec<String> {
    let start = Instant::now();
    let times = (0..1200).map(|i| start + Duration::from_millis(100 * i));
    times.filter_map(|now| state.next(now)).collect()
}

#[test]
fn the_server_says_where_the_player_is() {
    let mut bytes = vec![1, 1, 7];
    bytes.extend(b"mini104");
    for text in ["BEDWARS", "", "BEDWARS_EIGHT_ONE", "Aquarium"] {
        bytes.push(u8::from(!text.is_empty()));
        if !text.is_empty() {
            bytes.push(text.len() as u8);
            bytes.extend(text.bytes());
        }
    }
    let place = Place::read(&bytes).unwrap();
    assert!(place.in_game() && !place.in_lobby());
    assert_eq!(
        (place.game(), place.mode()),
        ("BEDWARS", "BEDWARS_EIGHT_ONE")
    );
    assert_eq!(place.heights(), Some((65, 111)));
    assert_eq!(place.play().as_deref(), Some("bedwars_eight_one"));
    // An error, a cut message and one of another version.
    assert_eq!(Place::read(&[0, 1]), None);
    assert_eq!(Place::read(&bytes[..12]), None);
    assert_eq!(Place::read(&[1, 9]), None);
    assert!(Place::pretend("BEDWARS").in_lobby());
    assert!(Place::pretend("limbo").limbo());
    let blitz = Place::pretend("SURVIVAL_GAMES,SOLO_NORMAL");
    assert_eq!(blitz.play().as_deref(), Some("blitz_solo_normal"));
    assert_eq!(
        register(),
        [&[1, 1, 16], b"hyevent:location".as_slice(), &[1]].concat()
    );
    assert_eq!(has_rank(&[1, 1, 0, 1, 0, 0]), Some(false));
    assert_eq!(has_rank(&[1, 1, 0, 4, 0, 0]), Some(true));
}

#[test]
fn short_names_for_play() {
    assert_eq!(alias("SkyBlock"), "sb");
    assert_eq!(alias("something_new"), "something_new");
    assert!(names("skywars_solo_n").contains(&"skywars_solo_normal"));
}

#[test]
fn good_game_is_said_once() {
    let mut set = on();
    set.gg_more = true;
    let mut state = at("BEDWARS,BEDWARS_EIGHT_ONE");
    hear(
        &mut state,
        &set,
        "                          1st Killer - [MVP+] Steve - 12",
    );
    hear(
        &mut state,
        &set,
        "                          1st Killer - [MVP+] Steve - 12",
    );
    assert_eq!(sent(&mut state), ["/ac gg", "/ac Have a good day!"]);
    // Nobody is there to read it in the next world.
    let mut state = at("BEDWARS,BEDWARS_EIGHT_ONE");
    hear(
        &mut state,
        &set,
        "                          1st Killer - [MVP+] Steve - 12",
    );
    state.arrives(Instant::now());
    assert!(sent(&mut state).is_empty());
}

#[test]
fn the_next_game_waits_for_a_key() {
    let mut set = on();
    set.gg = false;
    set.queue = true;
    let mut state = at("SURVIVAL_GAMES,SOLO_NORMAL");
    hear(
        &mut state,
        &set,
        "                          1st Killer - Steve - 12",
    );
    assert!(sent(&mut state).is_empty());
    state.input(&set, Instant::now());
    assert_eq!(sent(&mut state), ["/play blitz_solo_normal"]);
    state.input(&set, Instant::now());
    assert!(sent(&mut state).is_empty());
}

#[test]
fn filters_hide_what_they_say() {
    let mut set = on();
    let mut state = at("BEDWARS");
    let begs = "[VIP] Steve: can somebody gift me mvp please";
    assert!(hear(&mut state, &set, begs).is_some());
    set.no_ads = true;
    assert!(hear(&mut state, &set, begs).is_none());
    // The rank of who writes is not what they beg for, and the player's own name is no advert.
    assert!(hear(&mut state, &set, "[MVP+] Steve: hello there").is_some());
    assert!(hear(&mut state, &set, "Steve: Alex please").is_some());
    set.no_karma = true;
    assert!(hear(&mut state, &set, "\u{a7}d+25 Karma!").is_none());
    set.no_fishing = true;
    assert!(
        hear(
            &mut state,
            &set,
            "[MVP+] Steve caught Nemo! Maybe he's lost again?"
        )
        .is_none()
    );
    assert!(hear(&mut state, &set, "You caught Nemo! Maybe he's lost again?").is_some());
    set.no_bed_ads = true;
    assert!(hear(&mut state, &set, "[1] Steve: 2/4 need two").is_none());
    set.strike = true;
    let shown = state
        .hear(&set, &Text::literal("+5 Karma!"), &ME, Instant::now())
        .unwrap();
    assert!(
        shown
            .text
            .spans
            .iter()
            .all(|s| s.style.strikethrough == Some(true))
    );
}

#[test]
fn the_message_of_the_day_is_hidden_whole() {
    let mut set = on();
    set.no_motd = true;
    let mut state = at("BEDWARS");
    assert!(
        hear(
            &mut state,
            &set,
            "--------  Guild: Message Of The Day  --------"
        )
        .is_none()
    );
    assert!(hear(&mut state, &set, "Be nice").is_none());
    assert!(hear(&mut state, &set, "----------------------").is_none());
    assert!(hear(&mut state, &set, "Be nice").is_some());
}

#[test]
fn join_and_leave_messages() {
    let mut set = on();
    let mut state = at("BEDWARS,BEDWARS_EIGHT_ONE");
    assert_eq!(
        hear(&mut state, &set, "Steve has joined (3/16)!").unwrap(),
        "+ (3/16) Steve"
    );
    assert_eq!(
        hear(&mut state, &set, "Steve has quit!").unwrap(),
        "- (2/16) Steve"
    );
    set.count_first = false;
    set.count_pad = true;
    assert_eq!(
        hear(&mut state, &set, "Steve has joined (3/16)!").unwrap(),
        "+ Steve (03/16)"
    );
    set.status = false;
    assert_eq!(
        hear(&mut state, &set, "Steve has joined (4/16)!").unwrap(),
        "Steve has joined (04/16)!"
    );
}

#[test]
fn a_countdown_is_one_message() {
    let set = on();
    let mut state = at("SKYWARS,solo_normal");
    let now = Instant::now();
    let say = |n| Text::literal(format!("The game starts in {n} seconds!"));
    let first = state.hear(&set, &say(20), &ME, now).unwrap();
    assert!(first.instead_of.is_none());
    assert_eq!(
        first.text.plain(),
        "\u{204e} The game starts in 20 seconds!"
    );
    let second = state.hear(&set, &say(10), &ME, now).unwrap();
    assert_eq!(second.instead_of.unwrap().plain(), first.text.plain());
}

#[test]
fn colours_of_messages() {
    let mut set = on();
    set.white = true;
    let mut state = at("BEDWARS");
    let colour_of = |text: &Text, word: &str| {
        let span = text.spans.iter().find(|s| s.text.contains(word)).unwrap();
        span.style.color
    };
    let now = Instant::now();
    let line = Text::literal("\u{a7}7Steve\u{a7}7: hello");
    let shown = state.hear(&set, &line, &ME, now).unwrap();
    assert_eq!(colour_of(&shown.text, "hello"), Some(text::WHITE));
    assert_eq!(colour_of(&shown.text, "Steve"), Some(text::GRAY));
    let line = Text::literal("\u{a7}dFrom \u{a7}b[MVP] Steve\u{a7}7: hello");
    let shown = state.hear(&set, &line, &ME, now).unwrap();
    assert_eq!(colour_of(&shown.text, "hello"), Some(text::WHITE));
    set.short_pm = true;
    let shown = state.hear(&set, &line, &ME, now).unwrap();
    assert_eq!(shown.text.plain(), "PM < [MVP] Steve: hello");
    let line = Text::literal("\u{a7}aFriend > \u{a7}bSteve \u{a7}ejoined.");
    set.short = true;
    let shown = state.hear(&set, &line, &ME, now).unwrap();
    assert_eq!(shown.text.plain(), "F > Steve joined.");
    assert_eq!(colour_of(&shown.text, "joined"), Some(text::GREEN));
}

#[test]
fn emotes_change() {
    let mut set = on();
    set.emotes = true;
    let mut state = at("BEDWARS");
    let line = "\u{a7}bSteve\u{a7}f: hi \u{a7}c\u{2764} \u{a7}fyou";
    assert_eq!(hear(&mut state, &set, line).unwrap(), "Steve: hi  you");
    set.emotes_how = Emotes::Short;
    assert_eq!(hear(&mut state, &set, line).unwrap(), "Steve: hi <3 you");
    // Not in its colour, so somebody typed the letter.
    let line = "Steve: hi \u{2764}";
    assert_eq!(hear(&mut state, &set, line).unwrap(), line);
}

#[test]
fn answers_and_commands() {
    let mut set = on();
    set.afk = true;
    set.friend = true;
    set.warp = true;
    set.swap = true;
    set.swap_tab = true;
    let mut state = at("BEDWARS");
    let now = Instant::now();
    let away = Me {
        name: "Alex",
        idle: Duration::from_secs(600),
    };
    let from = Text::literal("From [MVP+] Steve: are you there?");
    state.hear(&set, &from, &ME, now);
    assert!(sent(&mut state).is_empty());
    state.hear(&set, &from, &away, now);
    assert_eq!(
        sent(&mut state),
        ["/msg Steve Hey Steve, I am currently AFK!"]
    );
    let ask = "-----\nFriend request from [VIP] Steve\n[ACCEPT] - [DENY] - [BLOCK]\n-----";
    hear(&mut state, &set, ask);
    assert_eq!(sent(&mut state), ["/friend Steve"]);
    let warp = "Some players are still in-game, run the command again to confirm warp!";
    assert_eq!(hear(&mut state, &set, warp), None);
    assert_eq!(sent(&mut state), ["/p warp"]);
    state.take_done();
    hear(&mut state, &set, "You have joined [MVP+] Steve's party!");
    assert_eq!(sent(&mut state), ["/chat party"]);
    assert_eq!(state.take_done(), [Do::Tab(None)]);
    assert_eq!(
        hear(&mut state, &set, "You're already in this channel!"),
        None
    );
    hear(&mut state, &set, "You left the party.");
    assert_eq!(sent(&mut state), ["/chat all"]);

    assert!(
        state
            .command(&set, "rq", now)
            .is_some_and(|said| said.len() == 1)
    );
    state.moved(Place::pretend("BEDWARS,BEDWARS_EIGHT_ONE"));
    state.command(&set, "rq", now);
    state.command(&set, "play skyblock", now);
    assert_eq!(sent(&mut state), ["/play bedwars_eight_one", "/play sb"]);
    state.command(&set, "hvisit Steve", now);
    assert_eq!(sent(&mut state), ["/l housing"]);
    state.arrives(now);
    assert_eq!(sent(&mut state), ["/visit Steve"]);
    state.command(&set, "sremove add Steve", now);
    hear(&mut state, &set, "Friend > Steve left.");
    assert_eq!(sent(&mut state), ["/f remove Steve"]);
    assert!(state.command(&set, "gamemode", now).is_none());
}

#[test]
fn cooldowns_keep_the_message() {
    let mut set = on();
    set.wait = true;
    let mut state = at("BEDWARS,BEDWARS_FOUR_FOUR");
    let now = Instant::now();
    assert!(state.send(&set, "/shout hi", now).is_ok());
    let held = state.send(&set, "/shout hi", now).unwrap_err();
    assert!(held.plain().contains("60 more seconds"), "{}", held.plain());
    hear(
        &mut state,
        &set,
        "You can't use /shout before the game has started.",
    );
    assert!(state.send(&set, "/shout hi", now).is_ok());
    // Only for players that are known to have no rank.
    assert!(state.send(&set, "a", now).is_ok() && state.send(&set, "b", now).is_ok());
    state.rank = Some(false);
    assert!(state.send(&set, "a", now).is_ok() && state.send(&set, "b", now).is_err());
}

#[test]
fn what_games_do_not_need() {
    let mut set = on();
    set.bars = true;
    set.armour = true;
    set.limit = true;
    let place = Place::pretend("BEDWARS,BEDWARS_EIGHT_ONE,Aquarium");
    let bars = hidden_bars(&set, &place, true, true);
    assert_eq!(
        bars,
        Bars {
            hunger: true,
            ..Bars::default()
        }
    );
    assert_eq!(hidden_armour(&set, &place), (true, false));
    let limit = limit(&set, &place).unwrap();
    assert_eq!(
        (limit.high, limit.low, limit.by, limit.own),
        (110, None, 0.5, None)
    );
    assert_eq!(limit_colour("minecraft:red_terracotta"), Some(0));
    assert_eq!(limit_colour("minecraft:black_wool"), Some(15));
    assert_eq!(limit_colour("minecraft:orange_terracotta"), None);
    let lobby = Place::pretend("BEDWARS");
    assert!(hides_boss_bar(&set, &lobby, "Hello"));
    assert!(hides_boss_bar(
        &set,
        &place,
        "Playing BED WARS on MC.HYPIXEL.NET"
    ));
    assert!(!hides_boss_bar(&set, &place, "Ender Dragon"));
    set.quiet_doors = true;
    assert!(mutes(&set, &lobby, "minecraft:block.wooden_trapdoor.open"));
    assert!(!mutes(&set, &place, "minecraft:block.wooden_door.open"));
    set.npcs = true;
    let hidden = Hidden::here(&set, &lobby);
    assert!(hidden.hides(2 << 76, false, false));
    assert!(!hidden.hides(4 << 76, false, false) && !hidden.hides(2 << 76, false, true));
}

#[test]
fn titles_tell_that_the_bed_is_gone() {
    let mut set = on();
    let mut state = at("BEDWARS,BEDWARS_EIGHT_ONE");
    assert!(!state.title(&set, "VICTORY!", ""));
    set.titles_end = true;
    assert!(state.title(&set, "Victory!", ""));
    assert!(!state.hardcore);
    state.title(&set, "BED DESTROYED!", "You will no longer respawn!");
    assert!(state.hardcore);
    state.arrives(Instant::now());
    assert!(!state.hardcore);
}

#[test]
fn the_tab_list() {
    let mut set = on();
    set.tab_no_rank = true;
    set.tab_no_guild = true;
    set.star = Star::Left;
    let lobby = Place::pretend("BEDWARS");
    let name = Text::literal("\u{a7}b[MVP\u{a7}c+\u{a7}b] Steve \u{a7}6[ABC]");
    let shown = tab_name(&set, &lobby, name.clone(), true);
    assert_eq!(shown.plain(), "\u{272f} Steve");
    assert_eq!(tab_name(&set, &lobby, name, false).plain(), "Steve");
    let foot = "\u{a7}aHello\n\n\u{a7}aRanks, Boosters & MORE! \u{a7}c\u{a7}lSTORE.HYPIXEL.NET";
    assert_eq!(
        tab_edge(&set, &Text::literal(foot)).unwrap().plain(),
        "Hello"
    );
    let head = Text::literal("\u{a7}bYou are playing on \u{a7}e\u{a7}lMC.HYPIXEL.NET");
    assert!(tab_edge(&set, &head).is_none());
}
