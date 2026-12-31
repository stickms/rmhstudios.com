//! GlobeSet pressed without a browser.

use daily::persist::{KEY, Store};
use daily_globeset::engine::save::{RUN_KEY, STATS_KEY, Snapshot, Stats};
use daily_globeset::engine::{deal_for_date, find_smallest};
use daily_globeset::ui::{Globeset, Msg};
use kit::Live;
use kit::Start;
use kit::cx::User;
use kit::headless::Stage;

/// The day of the test's clock, in New York.
fn today() -> String {
    daily::seed::today(1_800_000_000_000.0).key()
}

fn member() -> Option<User> {
    Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() })
}

fn board(stage: &Stage<Globeset>) -> Vec<u8> {
    stage.presses().iter().filter_map(|p| p.strip_prefix("{\"Toggle\":")?.strip_suffix('}')?.parse().ok()).collect()
}

/// Presses the smallest GlobeSet on the board.
fn claim(stage: &mut Stage<Globeset>) {
    let board = board(stage);
    let found = find_smallest(&board).unwrap_or_else(|| panic!("{board:?} {}", stage.html));
    let cards: Vec<u8> = found.iter().map(|&i| board[i]).collect();
    for card in cards {
        stage.press(&Msg::Toggle(card));
    }
}

fn clear_deck(stage: &mut Stage<Globeset>) {
    while !board(stage).is_empty() && !stage.html.contains("Your result") {
        stage.wait(1000.0);
        claim(stage);
    }
}

#[test]
fn a_visitor_plays_the_deck_to_the_end() {
    let mut stage: Stage<Globeset> = Stage::new(Start::with(None, &[]));
    assert!(stage.html.contains("GlobeSet") && stage.html.contains("data-canvas"));
    assert_eq!(board(&stage), deal_for_date(&today())[..7]);
    stage.press(&Msg::View);
    assert_eq!(stage.stored.get("rmh-globeset-view").map(String::as_str), Some("board"));
    stage.press(&Msg::Hint);
    stage.press(&Msg::Shapes);
    clear_deck(&mut stage);
    assert!(stage.html.contains("Your result"), "{}", stage.html);
    assert!(!stage.stored.contains_key(RUN_KEY));
    let store = Store::parse(stage.stored.get(KEY).map(String::as_str));
    let result = store.result("globeset", &today()).unwrap();
    assert!(result.result_json.0.contains("\"solverFrom\":null"), "{}", result.result_json.0);
    assert!(result.score > 0.0 && result.time_seconds.is_some_and(|s| s > 0.0));
    let stats = Stats::load(stage.stored.get(STATS_KEY).cloned());
    assert_eq!((stats.runs, stats.played_dates), (1, vec![today()]));
    stage.press(&Msg::Copy);
    stage.press(&Msg::History);

    // Coming back shows the result and deals nothing.
    let kept = stage.stored.get(KEY).unwrap().clone();
    let again: Stage<Globeset> = Stage::new(Start::with(None, &[(KEY, &kept)]));
    assert!(again.html.contains("Your result") && board(&again).is_empty());
}

#[test]
fn a_run_in_reacts_shape_goes_on() {
    let deck = deal_for_date(&today());
    let saved = format!(
        r#"{{"dateKey":"{}","board":{:?},"drawIndex":7,"found":[],"misses":2,"hints":1,"solverUsed":false,"elapsedMs":65000,"v":1,"updatedAt":1}}"#,
        today(),
        &deck[..7]
    );
    let mut stage: Stage<Globeset> = Stage::new(Start::with(member(), &[(RUN_KEY, &saved)]));
    assert!(stage.html.contains("Hint (1)") && stage.html.contains("1:05"), "{}", stage.html);
    stage.wait(2000.0);
    let kept: Snapshot = kit::json::read(&stage.stored[RUN_KEY]).unwrap();
    assert_eq!((kept.misses, kept.board.len(), kept.elapsed_ms), (2, 7, 67_000.0));
    // What the device keeps of another day is not this day's.
    let old = saved.replace(&today(), "2001-01-01");
    let fresh: Stage<Globeset> = Stage::new(Start::with(None, &[(RUN_KEY, &old)]));
    assert!(fresh.html.contains("0:00"));
}

#[test]
fn the_solver_finishes_and_a_members_run_goes_up() {
    let mut stage: Stage<Globeset> = Stage::new(Start::with(member(), &[]));
    claim(&mut stage);
    stage.press(&Msg::GiveUp);
    stage.press(&Msg::Confirm(true));
    stage.wait(120_000.0);
    assert!(stage.html.contains("Solved out"), "{}", stage.html);
    let posts: Vec<_> = stage.asked.iter().filter(|a| a.path == "/api/daily-puzzles/score").collect();
    assert!(!posts.is_empty());
    let sent = posts[0].sent();
    assert_eq!(
        (sent["gameMode"].as_str(), sent["score"].as_f64(), sent["dnf"].as_bool()),
        (Some("globeset"), Some(0.0), Some(true))
    );
    assert_eq!(sent["resultJson"]["solverFrom"], 1);
    assert_eq!(Stats::load(stage.stored.get(STATS_KEY).cloned()).best_seconds, None);
}

#[test]
fn two_race_on_the_hub() {
    let mut stage: Stage<Globeset> = Stage::new(Start::with(None, &[]).hubbed());
    stage.press(&Msg::Tab(true));
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(stage.emitted.last().unwrap(), &("globeset:browse".to_owned(), "{}".to_owned()));
    let hear = |stage: &mut Stage<Globeset>, name: &str, data: &str| {
        stage.hear(Live::Event(["globeset:", name].concat(), data.to_owned()));
    };
    hear(
        &mut stage,
        "browseResult",
        r#"{"lobbies":[{"code":"ABCD","hostName":"Bo","playerCount":1,"maxPlayers":8,"goal":"clear","sprintTarget":10}]}"#,
    );
    stage.press_text(r#"{"Race":{"Join":"ABCD"}}"#);
    assert_eq!(stage.emitted.last().unwrap().1, r#"{"code":"ABCD"}"#);
    hear(&mut stage, "joined", r#"{"code":"ABCD","socketId":"me"}"#);
    let lobby = |phase: &str| {
        format!(
            r#"{{"code":"ABCD","phase":"{phase}","hostSocketId":"me","isPublic":true,"goal":"clear","sprintTarget":10,"maxPlayers":8,"players":[{{"socketId":"me","userId":"u","name":"Me","avatarUrl":null,"ready":false,"isHost":true}},{{"socketId":"b","userId":"v","name":"Bo","avatarUrl":null,"ready":true,"isHost":false}}]}}"#
        )
    };
    hear(&mut stage, "lobby", &lobby("waiting"));
    stage.press_text(r#"{"Race":"Start"}"#);
    assert_eq!(stage.emitted.last().unwrap().0, "globeset:start");
    hear(&mut stage, "lobby", &lobby("playing"));
    hear(
        &mut stage,
        "countdown",
        r#"{"seed":5,"goal":"clear","sprintTarget":10,"startsAt":0,"roster":[{"socketId":"b","name":"Bo"}]}"#,
    );
    let deck = daily_globeset::engine::deal_from_seed(5);
    hear(
        &mut stage,
        "board",
        &format!(
            r#"{{"board":{:?},"drawIndex":7,"cleared":0,"globeSets":0,"misses":0,"finishedAtMs":null}}"#,
            &deck[..7]
        ),
    );
    assert_eq!(board(&stage), deck[..7]);
    claim(&mut stage);
    let (name, data) = stage.emitted.last().unwrap();
    assert!(name == "globeset:submit" && data.starts_with(r#"{"cards":["#), "{name} {data}");
    hear(
        &mut stage,
        "results",
        r#"{"standings":[{"socketId":"me","name":"Me","placement":1,"timeMs":61000,"cleared":63,"globeSets":16}]}"#,
    );
    assert!(stage.answer(
        "/api/globeset/record",
        200,
        serde_json::json!({ "record": { "racesPlayed": 3, "racesWon": 1, "bestRaceMs": 61000, "setsFound": 9 } })
    ));
    assert!(stage.html.contains("1:01") && stage.html.contains("Best race"));
    stage.press_text(r#"{"Race":"Leave"}"#);
    stage.press(&Msg::Tab(false));
    assert!(stage.joined.is_none());
}

#[test]
fn anything_may_be_pressed() {
    let mut seen = std::collections::BTreeSet::new();
    let mut dice = 1u32;
    let mut stage: Stage<Globeset> = Stage::new(Start::with(None, &[]));
    for _ in 0..600 {
        let presses = stage.presses();
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let press = presses[(dice >> 8) as usize % presses.len()].clone();
        stage.press_text(&press);
        stage.wait(300.0);
        stage.frame();
        for (name, mark) in [
            ("rules", "gs-rules"),
            ("confirm", "gs-confirm"),
            ("history", "Play"),
            ("flat", "Cards in play"),
            ("race", "race server"),
        ] {
            if stage.html.contains(mark) {
                seen.insert(name);
            }
        }
    }
    assert!(seen.len() >= 4, "{seen:?}");
}

#[test]
fn the_device_is_offered_what_it_says_it_can_do() {
    let mut stage: Stage<Globeset> = Stage::new(Start::with(None, &[]));
    let say = |stage: &mut Stage<Globeset>, said: &str| stage.send(Msg::Device(said.to_owned()));
    assert!(!stage.html.contains("Walk around it") && !stage.html.contains("View in your room"));
    say(&mut stage, r#"{"Can":{"ar":false,"room":true}}"#);
    say(&mut stage, r#"{"Motion":{"offered":true,"enabled":true}}"#);
    say(&mut stage, r#"{"Tilt":[0,0.7,0,0.7]}"#);
    assert!(stage.html.contains("Walk around it") && stage.html.contains("View in your room"));
    stage.press(&Msg::EnterRoom);
    say(&mut stage, r#"{"Camera":"live"}"#);
    assert!(stage.html.contains("gs-camera") && stage.html.contains("data-canvas"));
    stage.press(&Msg::LeaveRoom);
    assert!(!stage.html.contains("gs-camera"));
    stage.press(&Msg::EnterRoom);
    say(&mut stage, r#"{"Camera":"denied"}"#);
    assert!(stage.html.contains("Camera access was declined") && !stage.html.contains("gs-camera"));
}
