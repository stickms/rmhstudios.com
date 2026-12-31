//! The hub without a browser.

use daily::persist::KEY;
use daily_hub::{Filter, Hub, Msg};
use kit::Start;
use kit::cx::User;
use kit::headless::{Stage, cover};
use serde_json::json;

/// The stage's clock stands at 15 January 2027, New York.
const DAY: &str = "2027-01-15";

fn run(score: u32) -> String {
    json!({ "version": 1, "results": { "alibi": { DAY: { "puzzleDate": DAY, "score": score, "timeSeconds": 40, "resultJson": {}, "completedAt": "x" } } } })
        .to_string()
}

#[test]
fn the_cover_is_the_start_of_the_page() {
    cover::<Hub>(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_sees_what_the_device_has_done() {
    let kept = run(150);
    let save = json!({ "dateKey": DAY, "moves": 9, "solved": true, "dnf": false }).to_string();
    let mut stage = Stage::<Hub>::new(Start::with(None, &[(KEY, &kept), ("rmh-daily-puzzle", &save)]));
    assert!(stage.asked.is_empty());
    assert_eq!(
        (stage.game.solved(), stage.game.points(), stage.game.streak(), stage.game.all_time()),
        (2, 150.0, 1, 1)
    );
    for part in ["2/7", "150 pts", "9 moves", "href=\"/daily/alibi\""] {
        assert!(stage.html.contains(part), "{part}");
    }
    assert_eq!(
        stage.game.share_text(),
        "🧩 RMH Daily Puzzles #290 — 2/7\n\n🔦✅ 🔍✅ 🌈⬜ 🎭⬜ 🔗⬜ 🤥⬜ 🔮⬜\n🔥 1 · 🏆 150 pts\n\nhttps://rmhstudios.com/daily"
    );
    stage.press(&Msg::Share);
    assert_eq!(stage.copied.last().map(String::as_str), Some(stage.game.share_text().as_str()));
    stage.press(&Msg::Filter(Filter::Done));
    assert!(!stage.html.contains("href=\"/daily/spectrum\""));
    stage.key("2");
    assert_eq!(stage.gone.as_deref(), Some("/daily/alibi"));
    // The hub writes nothing of its own.
    assert_eq!(stage.stored.get(KEY), Some(&kept));
}

#[test]
fn a_member_gets_the_servers_runs_and_numbers() {
    let user = User { id: "u".into(), ..User::default() };
    let mut stage = Stage::<Hub>::new(Start::with(Some(user), &[]));
    let result =
        json!({ "puzzleDate": DAY, "score": 100, "timeSeconds": null, "resultJson": null, "completedAt": "x" });
    let path = "/api/daily-puzzles/results?gameMode=spectrum";
    assert!(stage.answer(path, 200, json!({ "results": { DAY: result }, "gameMode": "spectrum" })));
    assert!(stage.stored[KEY].contains("\"spectrum\""));
    let lights = format!("/api/daily-puzzles/results?gameMode=lights-out&date={DAY}");
    assert!(stage.answer(&lights, 200, json!({ "result": { "score": 7, "resultJson": { "moves": 7, "dnf": true } } })));
    assert_eq!(stage.game.solved(), 2);
    assert!(stage.answer("/api/daily-puzzles/stats", 200, json!({ "currentStreak": 12, "totalSolves": 80 })));
    assert_eq!((stage.game.streak(), stage.game.all_time()), (12, 80));
    let friends = format!("/api/daily-puzzles/following/summary?date={DAY}");
    let summary = json!({ "modes": [{ "gameMode": "alibi", "finished": 2, "best": { "displayName": "Ada", "score": 150 }, "you": null }] });
    assert!(stage.answer(&friends, 200, summary));
    assert!(stage.html.contains("2 friends finished") && stage.html.contains("150 pts") && stage.html.contains("DNF"));
}

#[test]
fn the_mutator_tab() {
    let mut stage = Stage::<Hub>::new(Start::with(None, &[]).at("?tab=mutator"));
    let body = json!({ "mutator": { "day": "2027-01-15", "gameId": "dream-rift", "seed": 1, "modifier": { "id": "x", "label": "Hard" } }, "board": [{ "rank": 1, "score": 12000, "isMe": false, "user": { "name": "Ada", "handle": "ada" } }], "mine": null });
    assert!(stage.answer("/api/arcade/daily", 200, body));
    for part in ["Dream Rift", "Hard", "12,000", "href=\"/login\""] {
        assert!(stage.html.contains(part), "{part}");
    }
}

#[test]
fn the_connections_tab_lists_the_grids_and_keeps_their_shape() {
    let mut stage =
        Stage::<Hub>::new(Start::with(None, &[("rmh-connections-shape", "1:0:2")]).at("/daily?tab=connections"));
    assert!(stage.html.contains("Loading grids"));
    let grid = json!({ "id": "g1", "title": "Birds", "author": { "name": null, "handle": "ann" }, "plays": 4, "solveRate": 50, "rating": 4.5, "ratingCount": 2, "dailyDate": null });
    assert!(stage.answer("/api/connections/grids", 200, json!({ "daily": null, "top": [], "recent": [grid] })));
    for part in ["href=\"/connections/u/g1\"", "by ann · 4 plays · 50% solved", "4.5", "/connections/new"] {
        assert!(stage.html.contains(part), "{part}");
    }
    assert_eq!(stage.stored["rmh-connections-shape"], "0:0:1");
}
