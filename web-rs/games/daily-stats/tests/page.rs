//! The statistics without a browser.

use daily::persist::KEY;
use daily_stats::{Msg, Page};
use kit::Start;
use kit::cx::User;
use kit::headless::{Stage, cover};
use serde_json::json;

#[test]
fn the_cover_is_the_start_of_the_page() {
    cover::<Page>(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn a_visitor_with_nothing_is_asked_to_play() {
    let stage = Stage::<Page>::new(Start::with(None, &[]));
    assert!(stage.asked.is_empty());
    assert!(stage.html.contains("No puzzles solved yet") && stage.html.contains("callbackURL"));
}

#[test]
fn a_visitor_sees_this_devices_figures_and_can_walk_the_months() {
    let run = |date: &str, score: u32| json!({ "puzzleDate": date, "score": score, "timeSeconds": 61, "resultJson": {}, "completedAt": "x" });
    let kept = json!({ "version": 1, "results": { "alibi": { "2027-01-15": run("2027-01-15", 150), "2026-11-02": run("2026-11-02", 100) } } }).to_string();
    let mut stage = Stage::<Page>::new(Start::with(None, &[(KEY, &kept)]));
    let stats = stage.game.stats().unwrap();
    assert_eq!((stats.total_solves, stats.days_played, stats.current_streak), (2, 2, 1));
    for part in ["2027-01", "1 puzzle solved", "Best score", "125–249", "100%", "Not played yet."] {
        assert!(stage.html.contains(part), "{part}");
    }
    stage.press(&Msg::Month(-1));
    stage.press(&Msg::Month(-1));
    assert!(stage.html.contains("2026-11"));
    assert!(!stage.presses().contains(&kit::act(&Msg::Month(-1))));
    stage.send(Msg::Mode("outcast".into()));
    assert!(!stage.html.contains("1 puzzle solved"));
}

#[test]
fn a_member_gets_the_servers_figures_and_can_ask_again() {
    let user = User { id: "u".into(), ..User::default() };
    let mut stage = Stage::<Page>::new(Start::with(Some(user), &[]));
    assert!(stage.html.contains("Loading your statistics"));
    assert!(stage.answer("/api/daily-puzzles/stats", 500, json!({})));
    stage.press(&Msg::Retry);
    let body = json!({ "currentStreak": 4, "longestStreak": 9, "daysPlayed": 30, "totalSolves": 55, "modes": [{ "mode": "globeset", "metric": "time", "played": 3, "solved": 3, "solveRate": 1, "currentStreak": 1, "longestStreak": 2, "best": 75, "average": 90.5, "distribution": [{ "min": 0, "max": 59, "count": 0 }, { "min": 60, "max": null, "count": 3 }] }], "days": {}, "firstDay": null });
    assert!(stage.answer("/api/daily-puzzles/stats", 200, body));
    for part in ["1:15", "1:31", "Fastest time", "0:00–0:59", "1:00+"] {
        assert!(stage.html.contains(part), "{part}");
    }
}
