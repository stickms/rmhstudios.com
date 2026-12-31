//! The game as a player has it: pages, presses, keys, a hand and other players, without a browser.

use std::collections::BTreeSet;
use std::path::Path;

use kit::cx::{Finger, Live, User};
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Start, act};
use laundry_sort::engine::data::Difficulty;
use laundry_sort::ui::{Laundry, Msg, Which};
use serde_json::{Value, json};

const RUN: &str = "/api/games/laundry-sort/assist-run";
const SCORE: &str = "/api/laundry-sort/score";
const ASSISTS: &str = "/api/settings/game-assists";
const BASKET: &str = "/api/arcade/basket";
const RUNS: &str = "/api/arcade/runs";
const SOLO: &str = "/api/laundry-sort/leaderboard?mode=solo&limit=10";

fn member() -> Start {
    Start::with(Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() }), &[])
}

fn plain() -> Value {
    json!({ "profile": { "ranked": true, "holdToPress": false, "speedFloor": 1, "calmVisuals": false,
        "colorSafe": false, "noTimedInput": false } })
}

fn sent(stage: &Stage<Laundry>, path: &str) -> Value {
    let asked = stage.asked.iter().rev().find(|asked| asked.path == path);
    asked.unwrap_or_else(|| panic!("{path} is not asked")).sent()
}

/// Presses Start, and the server says it is a ranked round.
fn begin(stage: &mut Stage<Laundry>) {
    stage.press(&Msg::Solo);
    assert!(stage.answer(RUN, 200, plain()));
    assert!(stage.html.contains("ls-legend") && kit::Game::playing(&stage.game));
}

/// Frames of a round, until it ends or so many seconds are over.
fn frames(stage: &mut Stage<Laundry>, seconds: f64) {
    let until = stage.now + seconds * 1000.0;
    while stage.now < until && kit::Game::moving(&stage.game) {
        stage.wait(50.0);
        stage.frame();
    }
}

#[test]
fn the_cover_is_what_the_page_begins_with() {
    cover::<Laundry>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
    let begins = "<main class=\"fixed inset-0 overflow-hidden bg-black\"><div class=\"laundry-root ls-letterbox";
    assert!(Stage::<Laundry>::new(Start::default()).html.starts_with(begins));
}

#[test]
fn a_visitor_reads_the_boards_and_is_asked_to_sign_in() {
    let mut stage = Stage::<Laundry>::new(Start::default().asked("lobby=AB12"));
    assert!(stage.html.contains("href=\"/login?callbackURL=%2Flaundry-sort%3Flobby%3DAB12\""));
    assert!(!stage.html.contains("Start solo run") && stage.joined.is_none());
    let row = json!({ "username": "Bo", "highScore": 12345, "gamesPlayed": 3, "versusWins": 1, "versusPlayed": 1,
        "versusBest": 10, "bestCombo": 2, "totalSorted": 9 });
    stage.answer(SOLO, 200, json!([row]));
    assert!(stage.html.contains("12,345"));
    stage.press(&Msg::Which(Which::Versus));
    assert!(!stage.html.contains("12,345"));
    stage.answer("/api/laundry-sort/leaderboard?mode=versus&limit=10", 200, json!([row]));
    assert!(stage.html.contains("1 race<") && stage.html.contains("1W"));
    stage.answer(
        BASKET,
        200,
        json!({ "basket": {}, "mine": null,
        "board": [{ "rank": 1, "score": 900, "isMe": false, "user": { "handle": "cy" } }] }),
    );
    assert!(stage.html.contains("1. cy ") && stage.html.contains("Sign in to take the daily attempt."));
    // No round begins for them, whatever is sent.
    stage.send(Msg::Solo);
    stage.send(Msg::Basket);
    assert!(!stage.asked.iter().any(|asked| asked.method == "POST"));
}

#[test]
fn a_round_is_played_with_a_finger_and_its_score_is_sent() {
    let mut stage = Stage::<Laundry>::new(member().asked("seed=77&v=frantic-60"));
    assert!(stage.html.contains("Shared seed loaded."));
    begin(&mut stage);
    // The finger rests over the first bin's place and sweeps: something comes along in a minute of laundry.
    stage.hands.fingers = vec![Finger { on: "room".into(), id: 4, at: (0.0, -60.0) }];
    let mut beat = 0;
    while kit::Game::moving(&stage.game) {
        beat += 1;
        let (x, y) = if beat % 20 < 8 { (f64::from(beat % 8) * 100.0 - 400.0, -100.0) } else { (-420.0, 20.0) };
        stage.hands.fingers[0].at = (x, y);
        match beat % 20 {
            0 => stage.send(Msg::Press(4)),
            18 => stage.send(Msg::Lift(4)),
            _ => {}
        }
        // A second finger changes nothing.
        stage.send(Msg::Lift(5));
        stage.wait(33.0);
        stage.frame();
        assert!(stage.now < 90_000.0, "the round never ends");
    }
    assert!(stage.html.contains("Round over"));
    let score = sent(&stage, SCORE);
    assert_eq!((&score["durationSec"], &score["difficulty"]), (&json!(60), &json!("frantic")));
    let keys: Vec<_> = score.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["bestCombo", "difficulty", "durationSec", "missed", "score", "sorted", "wrong"]);
    let sum = |key: &str| score[key].as_i64().unwrap();
    assert!(sum("sorted") + sum("wrong") > 0 && sum("missed") > 0, "{score}");
    // The seed's board gets it, and is shown.
    let run = sent(&stage, RUNS);
    assert_eq!(
        (&run["kind"], &run["seedKey"], &run["score"]),
        (&json!("seed"), &json!("77:frantic-60"), &score["score"])
    );
    assert_eq!(run["detail"], json!({ "sorted": score["sorted"] }));
    stage.answer(RUNS, 200, json!({ "counted": true, "best": 1 }));
    let board = json!({ "board": [{ "rank": 1, "score": 4321, "isMe": true, "user": { "name": "Ada" } }] });
    assert!(stage.answer("/api/arcade/runs?gameId=laundry-sort&seedKey=77%3Afrantic-60", 200, board));
    assert!(stage.html.contains("4,321"));
    stage.press(&Msg::Share);
    assert_eq!(stage.copied, ["https://rmh.test/laundry-sort?seed=77&v=frantic-60"]);
    assert!(stage.html.contains("Saving score"));
    stage.answer(SCORE, 200, json!({ "ok": true, "personalBest": true, "ranked": true }));
    assert!(stage.html.contains("New personal best") && stage.html.contains("Score saved"));
    stage.press(&Msg::Menu);
    assert!(stage.html.contains("Sort the laundry") && stage.asked.iter().any(|asked| asked.path == SOLO));
}

#[test]
fn a_score_that_does_not_arrive_is_said() {
    let mut stage = Stage::<Laundry>::new(member());
    stage.press(&Msg::Seconds(60));
    stage.press(&Msg::Pace(Difficulty::Relaxed));
    stage.press(&Msg::Solo);
    // Nobody answers: it is the plain game, and the server decides at the end.
    stage.answer(RUN, 500, Value::Null);
    frames(&mut stage, 90.0);
    stage.answer(SCORE, 400, json!({ "error": "Implausible result" }));
    assert!(stage.html.contains("save that score"));
    // A free run is on no board until it is shared, and then once.
    assert!(!stage.asked.iter().any(|asked| asked.path == RUNS));
    stage.press(&Msg::Share);
    stage.press(&Msg::Share);
    assert_eq!(stage.asked.iter().filter(|asked| asked.path == RUNS).count(), 1);
    assert!(sent(&stage, RUNS)["seedKey"].as_str().unwrap().ends_with(":relaxed-60"));
    // The answer to an older round is no answer to this one.
    stage.press(&Msg::Again);
    stage.answer(RUN, 200, plain());
    assert!(kit::Game::playing(&stage.game));
}

#[test]
fn an_assisted_round_has_no_clock_and_says_it_is_not_ranked() {
    let mut stage = Stage::<Laundry>::new(member());
    let on =
        json!({ "holdToPress": false, "speedFloor": 1, "calmVisuals": false, "colorSafe": true, "noTimedInput": true });
    stage.answer(ASSISTS, 200, json!({ "assists": on, "honouredBy": [] }));
    assert!(stage.html.contains("Assists on: this run will not be ranked."));
    stage.press(&Msg::Solo);
    let mut profile = on;
    profile["ranked"] = json!(false);
    stage.answer(RUN, 200, json!({ "profile": profile }));
    assert!(stage.html.contains("Untimed") && !stage.html.contains("data-urgent"));
    frames(&mut stage, 130.0);
    assert!(kit::Game::playing(&stage.game), "it goes on");
    stage.press(&Msg::Finish);
    stage.answer(SCORE, 200, json!({ "ok": true, "personalBest": false, "ranked": false }));
    assert!(stage.html.contains("Assisted, not ranked") && !stage.html.contains("New personal best"));
}

#[test]
fn the_basket_counts_once() {
    let mut stage = Stage::<Laundry>::new(member());
    let options = json!({ "difficulty": "standard", "durationSec": 90 });
    for counted in [true, false] {
        stage.press(&Msg::Basket);
        stage.answer(RUN, 200, plain());
        let basket = json!({ "day": "2026-12-30", "seed": 4_000_000_000_u32, "options": options });
        assert!(stage.answer("/api/arcade/basket/start", 200, json!({ "counted": counted, "basket": basket })));
        frames(&mut stage, 120.0);
        assert!(stage.html.contains("Daily basket 2026-12-30"));
        let filed = stage.answer("/api/arcade/basket/finish", 200, json!({ "counted": true }));
        assert_eq!(filed, counted);
        assert_eq!(stage.html.contains("Saved to today’s basket leaderboard."), counted);
        assert_eq!(stage.html.contains("today’s attempt was already used"), !counted);
        stage.press(&Msg::Share);
        assert!(stage.copied.last().unwrap().ends_with("https://rmh.test/laundry-sort?basket=1"));
        stage.press(&Msg::Menu);
    }
    // The next one is a free one.
    begin(&mut stage);
}

#[test]
fn the_daily_run_is_filed_under_its_day() {
    let mut stage = Stage::<Laundry>::new(member().asked("daily=1"));
    stage.press(&Msg::Solo);
    stage.answer(RUN, 200, plain());
    let modifier = json!({ "id": "relaxed-120", "options": { "difficulty": "relaxed", "durationSec": 120 } });
    let mutator = json!({ "gameId": "laundry-sort", "seed": 9, "modifier": modifier });
    stage.answer("/api/arcade/daily/start", 200, json!({ "counted": true, "mutator": mutator }));
    frames(&mut stage, 150.0);
    let run = sent(&stage, RUNS);
    // The stage's clock begins on 15 January 2027.
    assert_eq!((&run["kind"], &run["seedKey"]), (&json!("daily"), &json!("2027-01-15")));
    assert_eq!(sent(&stage, SCORE)["durationSec"], 120);
    stage.answer(RUNS, 200, json!({ "counted": false, "best": null }));
    assert!(stage.html.contains("Assisted run: saved to your history"));
}

#[test]
fn the_keyboard_plays_too() {
    let mut stage = Stage::<Laundry>::new(member());
    begin(&mut stage);
    let key = |stage: &mut Stage<Laundry>, code: &str| {
        let key = kit::Key { key: " ".into(), code: code.into(), repeat: false, dialog: false };
        let msg = kit::Game::key(&stage.game, &key).expect("a key that does something");
        stage.send(msg);
    };
    let mut counted = false;
    for round in 0..120 {
        key(&mut stage, if round % 2 == 0 { "Space" } else { "Enter" });
        stage.hands.keys = vec![["ArrowLeft", "KeyD", "KeyW", "ArrowDown"][round % 4].into()];
        frames(&mut stage, 0.5);
        counted |= stage.html.contains("ls-popup");
    }
    assert!(counted);
    // Looking away opens the hand.
    let away = kit::Game::away(&stage.game).unwrap();
    stage.send(away);
}

fn lobby(state: &str, host: &str, ready: bool) -> String {
    json!({ "code": "QWERTY", "hostSocketId": host, "isPublic": true, "durationSec": 60, "difficulty": "frantic",
        "state": state, "maxPlayers": 8, "players": [
            { "socketId": "s1", "userId": "u1", "name": "Ada", "avatarUrl": null, "ready": ready, "isHost": host == "s1" },
            { "socketId": "s2", "userId": "u2", "name": "Bo", "avatarUrl": "https://a.b/c.png", "ready": true, "isHost": host == "s2" },
        ] })
    .to_string()
}

fn hear(stage: &mut Stage<Laundry>, name: &str, data: impl ToString) {
    stage.hear(Live::Event(name.into(), data.to_string()));
}

fn names(stage: &Stage<Laundry>) -> Vec<&str> {
    stage.emitted.iter().map(|(name, _)| name.as_str()).collect()
}

#[test]
fn a_race_from_the_menu_to_the_rematch() {
    let mut stage = Stage::<Laundry>::new(member().on_hub());
    stage.press(&Msg::Create);
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    assert!(stage.html.contains("Connecting…") && stage.emitted.is_empty());
    stage.hear(Live::Connected { again: false });
    let create = r#"{"isPublic":true,"durationSec":90,"difficulty":"standard"}"#;
    assert_eq!(stage.emitted, [("ls:create".to_owned(), create.to_owned())]);
    hear(&mut stage, "ls:joined", json!({ "code": "QWERTY", "socketId": "s1" }));
    hear(&mut stage, "ls:lobby", lobby("waiting", "s1", false));
    assert!(stage.html.contains("QWERTY") && stage.html.contains("(you)") && stage.html.contains("Remove Bo"));
    assert!(stage.html.contains("/api/image-proxy?url=https%3A%2F%2Fa.b%2Fc.png&amp;w=160"));
    stage.press(&Msg::RoomSeconds(120));
    stage.press(&Msg::Public(false));
    stage.press(&Msg::Kick("s2".into()));
    stage.press(&Msg::CopyLink);
    assert_eq!(stage.copied, ["https://rmh.test/laundry-sort?lobby=QWERTY"]);
    stage.press(&Msg::Start);
    let said: Vec<_> = stage.emitted[1..].iter().map(|(name, data)| format!("{name} {data}")).collect();
    assert_eq!(
        said,
        [
            r#"ls:settings {"durationSec":120}"#,
            r#"ls:settings {"isPublic":false}"#,
            r#"ls:kick {"socketId":"s2"}"#,
            "ls:start {}",
        ]
    );
    hear(&mut stage, "ls:lobby", lobby("countdown", "s1", false));
    hear(&mut stage, "ls:countdown", json!({ "seconds": 3 }));
    assert!(!stage.presses().contains(&act(&Msg::Start)), "it is held while it counts");
    // Called off, the count goes too.
    hear(&mut stage, "ls:lobby", lobby("waiting", "s1", false));
    assert!(stage.presses().contains(&act(&Msg::Start)));
    let roster = json!([{ "socketId": "s1", "userId": "u1", "name": "Ada", "avatarUrl": null },
        { "socketId": "s2", "userId": "u2", "name": "Bo", "avatarUrl": null }]);
    let start = json!({ "seed": 4_294_967_295_u32, "durationSec": 60, "difficulty": "frantic", "roster": roster, "startedAt": 1 });
    hear(&mut stage, "ls:start", &start);
    // The clock stays, and the marks are the player's own.
    let on =
        json!({ "holdToPress": false, "speedFloor": 1, "calmVisuals": false, "colorSafe": true, "noTimedInput": true });
    stage.answer(ASSISTS, 200, json!({ "assists": {} }));
    stage.answer(ASSISTS, 200, json!({ "assists": on }));
    assert!(stage.html.contains("data-urgent"));
    stage.emitted.clear();
    frames(&mut stage, 3.0);
    let scores = names(&stage).len();
    assert!((6..=8).contains(&scores) && names(&stage).iter().all(|name| *name == "ls:score"), "{scores}");
    assert_eq!(stage.emitted[0].1, r#"{"score":0,"combo":0,"sorted":0,"wrong":0,"missed":0,"bestCombo":0}"#);
    let live = |socket: &str, score: i32, done: bool| json!({ "socketId": socket, "score": score, "combo": 0, "sorted": 1, "missed": 0, "done": done });
    hear(&mut stage, "ls:scores", json!([live("s1", 100, false), live("s2", 2300, true)]));
    let (first, second) = (stage.html.find("2,300").unwrap(), stage.html.rfind(">Ada<").unwrap());
    assert!(first < second && stage.html.contains("aria-label=\"Finished\""));

    // The connection goes and comes: the race goes on, and the room is entered again before anything else is said.
    stage.hear(Live::Lost);
    assert!(stage.html.contains("Reconnecting…"));
    stage.emitted.clear();
    frames(&mut stage, 2.0);
    assert!(stage.emitted.is_empty());
    stage.hear(Live::Connected { again: true });
    assert_eq!(stage.emitted, [("ls:join".to_owned(), r#"{"code":"QWERTY"}"#.to_owned())]);
    hear(&mut stage, "ls:joined", json!({ "code": "QWERTY", "socketId": "s1" }));
    assert!(kit::Game::playing(&stage.game) && !stage.html.contains("Reconnecting…"));

    // A round that ends while it is away is reported when it is back.
    stage.hear(Live::Lost);
    stage.emitted.clear();
    frames(&mut stage, 90.0);
    assert!(stage.html.contains("waiting for the rest of the room"));
    stage.hear(Live::Connected { again: true });
    assert_eq!(names(&stage), ["ls:join", "ls:finish"]);
    stage.wait(21_000.0);
    assert!(stage.presses().contains(&act(&Msg::Leave)), "a way out of a room that never answers");
    let row = |socket: &str, name: &str, score: i32, place: i32| {
        json!({ "socketId": socket, "userId": "u", "name": name, "avatarUrl": null, "score": score, "sorted": 1,
            "wrong": 0, "missed": 2, "bestCombo": 1, "place": place })
    };
    let results = json!({ "standings": [row("s2", "Bo", 2300, 1), row("s1", "Ada", 0, 2)], "durationSec": 60, "difficulty": "frantic" });
    hear(&mut stage, "ls:results", results);
    assert!(stage.html.contains("Race over") && stage.html.contains("code QWERTY"));
    assert!(!stage.asked.iter().any(|asked| asked.path == SCORE), "the hub writes a race's scores");
    // The room is open again, and does not take the standings away.
    hear(&mut stage, "ls:lobby", lobby("waiting", "s2", false));
    assert!(stage.html.contains("Race over"));
    stage.press(&Msg::Again);
    assert_eq!(names(&stage).last(), Some(&"ls:rematch"));
    stage.press(&Msg::Ready(true));
    stage.press(&Msg::Leave);
    assert_eq!(names(&stage)[3..], ["ls:ready", "ls:leave"]);
    assert!(stage.html.contains("Sort the laundry"));
    // What comes late for a room that was left does nothing.
    hear(&mut stage, "ls:start", &start);
    assert!(!kit::Game::playing(&stage.game));
}

#[test]
fn refusals_and_a_member_who_is_sent_away() {
    let mut stage = Stage::<Laundry>::new(member().on_hub().asked("lobby=qwerty"));
    assert_eq!(stage.address.as_deref(), Some("/laundry-sort"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(stage.emitted, [("ls:join".to_owned(), r#"{"code":"QWERTY"}"#.to_owned())]);
    hear(&mut stage, "ls:error", json!({ "message": "lobby-full" }));
    assert!(stage.html.contains("That lobby is full."));
    stage.wait(6_000.0);
    assert!(!stage.html.contains("That lobby is full."));
    stage.press(&Msg::Browse);
    assert!(stage.html.contains("Loading…"));
    hear(
        &mut stage,
        "ls:browseResult",
        json!([{ "code": "ABCDEF", "hostName": "Cy", "playerCount": 1,
        "maxPlayers": 8, "durationSec": 90, "difficulty": "standard" }]),
    );
    stage.press(&Msg::Join("ABCDEF".into()));
    hear(&mut stage, "ls:joined", json!({ "code": "QWERTY", "socketId": "s1" }));
    hear(&mut stage, "ls:lobby", lobby("waiting", "s2", false));
    assert!(!stage.presses().contains(&act(&Msg::Start)), "only the host starts");
    hear(&mut stage, "ls:kicked", json!({}));
    assert!(stage.html.contains("The host removed you from the lobby.") && stage.html.contains("Sort the laundry"));
    // Lost for long, a new connection is offered.
    hear(&mut stage, "ls:joined", json!({ "code": "QWERTY", "socketId": "s1" }));
    hear(&mut stage, "ls:lobby", lobby("waiting", "s2", false));
    stage.hear(Live::Lost);
    stage.wait(21_000.0);
    stage.press(&Msg::Retry);
    assert!(stage.html.contains("Connecting…"));
}

#[test]
fn a_hub_that_does_not_answer_is_said() {
    let mut stage = Stage::<Laundry>::new(member().on_hub());
    stage.press(&Msg::Quick);
    assert!(!stage.presses().contains(&act(&Msg::Quick)), "it is held while it connects");
    stage.wait(13_000.0);
    assert!(stage.html.contains("Could not reach the game server.") && stage.presses().contains(&act(&Msg::Quick)));
    // Without one at all, nothing is waited for.
    let mut none = Stage::<Laundry>::new(member());
    none.press(&Msg::Quick);
    assert!(none.html.contains("Could not reach the game server.") && none.joined.is_none());
}

#[test]
fn a_party_ticket_is_redeemed() {
    let user = Some(User { id: "u1".into(), ..User::default() });
    let ticket = [("history:partyTicket", r#"{"game":"laundry-sort","token":"t0k"}"#)];
    let mut stage = Stage::<Laundry>::new(Start::with(user, &ticket).on_hub());
    stage.hear(Live::Connected { again: false });
    assert_eq!(stage.emitted, [("ls:ticket".to_owned(), r#"{"token":"t0k"}"#.to_owned())]);
}

/// Presses anything the page offers, in any order, and names the screens it must have seen.
#[test]
fn anything_can_be_pressed_in_any_order() {
    let mut dice = 11;
    let mut seen = BTreeSet::new();
    let mut stage = Stage::<Laundry>::new(member().on_hub());
    for step in 0..3000 {
        let presses = stage.presses();
        if !presses.is_empty() && mulberry32(&mut dice) < 0.7 {
            let press = presses[(mulberry32(&mut dice) * presses.len() as f64) as usize].clone();
            stage.press_text(&press);
        }
        if stage.joined.is_some() {
            match (mulberry32(&mut dice) * 14.0) as i32 {
                0 => stage.hear(Live::Connected { again: true }),
                1 => stage.hear(Live::Lost),
                2 => hear(&mut stage, "ls:joined", json!({ "code": "QWERTY", "socketId": "s1" })),
                3 | 4 => hear(&mut stage, "ls:lobby", lobby("waiting", if step % 2 == 0 { "s1" } else { "s2" }, true)),
                5 => hear(&mut stage, "ls:countdown", json!({ "seconds": 2 })),
                6 => hear(
                    &mut stage,
                    "ls:start",
                    json!({ "seed": step, "durationSec": 60, "difficulty": "relaxed",
                    "roster": [], "startedAt": 0 }),
                ),
                7 => hear(
                    &mut stage,
                    "ls:results",
                    json!({ "standings": [], "durationSec": 60, "difficulty": "relaxed" }),
                ),
                8 => hear(&mut stage, "ls:kicked", json!({})),
                9 => hear(&mut stage, "ls:browseResult", json!([])),
                10 => hear(&mut stage, "ls:lobby", "{\"code\":1}"),
                _ => {}
            }
        }
        for path in [RUN, SCORE, ASSISTS, BASKET, SOLO, RUNS, "/api/arcade/basket/start", "/api/arcade/basket/finish"] {
            stage.answer(path, if step % 5 == 0 { 500 } else { 200 }, if path == RUN { plain() } else { json!({}) });
        }
        stage.gone = None;
        frames(&mut stage, if step % 40 == 0 { 70.0 } else { 0.1 });
        stage.wait(300.0);
        for mark in [
            "Sort the laundry",
            "Open lobbies",
            "Race over",
            "Round over",
            "waiting for the rest",
            "ls-legend",
            "Room code copied",
            "Connection lost",
            "Start race",
            "Ready up",
        ] {
            if stage.html.contains(mark) {
                seen.insert(mark);
            }
        }
    }
    assert_eq!(seen.len(), 10, "{seen:?}");
}

#[test]
fn a_message_reads_as_it_was_written() {
    for msg in [Msg::Pace(Difficulty::Frantic), Msg::Which(Which::Versus), Msg::Kick("a\"b".into()), Msg::Solo] {
        let text = act(&msg);
        assert_eq!(act(&kit::json::read::<Msg>(&text).unwrap()), text);
    }
}
