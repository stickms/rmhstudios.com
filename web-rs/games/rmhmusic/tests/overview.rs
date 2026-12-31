//! The overview pages as a member has them: the home, Today, Insights, the practice log and the credits. Each asks the
//! site for what the React page asks, and what it sends is what React sends.

use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use rmhmusic::ui::home::history::{entries_url, song_url, summary_url};
use rmhmusic::ui::home::{self, history};
use rmhmusic::ui::{App, Msg};
use serde_json::{Value, json};

const PROFILE: &str = "/api/rmhmusic/learn/profile";
const CARDS: &str = "/api/rmhmusic/learn/cards";
const STREAK: &str = "/api/streak";

fn profile() -> Value {
    json!({
        "instrument": "piano", "input": "screen", "latencyMs": 0, "dailyGoal": 1, "sound": null, "voiceRange": null,
        "practiceMode": "digital", "micGain": 2, "micAuto": true, "micGate": 0.01, "micHum": "50",
        "retention": 0.9, "newPerDay": 10
    })
}

fn card(id: &str) -> Value {
    json!({
        "cardId": id, "due": "2020-01-02T00:00:00.000Z", "lastReviewAt": "2020-01-01T00:00:00.000Z",
        "stability": 3.2, "difficulty": 5, "reps": 2, "lapses": 0
    })
}

fn open(path: &str) -> Stage<App> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), &[]).at(path))
}

fn loaded(path: &str, cards: Value) -> Stage<App> {
    let mut stage = open(path);
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile(), "progress": [] })));
    assert!(stage.answer(CARDS, 200, json!({ "cards": cards })));
    stage
}

fn home_msg(msg: home::Msg) -> Msg {
    Msg::Home(msg)
}

#[test]
fn the_requests_are_those_of_the_contract() {
    assert_eq!(summary_url(2, 1, Some("Europe/Paris")), "/api/rmhmusic/history?week=2&firstDay=1&tz=Europe%2FParis");
    assert_eq!(summary_url(0, 0, None), "/api/rmhmusic/history?week=0&firstDay=0");
    assert_eq!(entries_url("all", None), "/api/rmhmusic/history/entries");
    assert_eq!(entries_url("song", Some("41")), "/api/rmhmusic/history/entries?kind=song&cursor=41");
    assert_eq!(song_url("abc", "all"), "/api/rmhmusic/history/songs/abc");
    assert_eq!(song_url("abc", "play"), "/api/rmhmusic/history/songs/abc?mode=play");
}

#[test]
fn the_home_checks_in_once_a_day_and_saves_the_instrument() {
    let mut stage = open("/rmhmusic");
    assert!(stage.html.contains("Learn piano"));
    let post = stage.asked.iter().find(|a| a.path == STREAK).map(|a| a.method);
    assert_eq!(post, Some("POST"));
    assert!(stage.answer(STREAK, 200, json!({ "current": 4, "reward": 0, "freezeUsed": 0 })));
    assert!(stage.stored.contains_key("rmh-streak-last-checkin"));
    assert!(stage.html.contains("4 day streak"));
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile(), "progress": [] })));
    assert!(stage.answer(CARDS, 200, json!({ "cards": [card("treble:64")] })));
    assert!(stage.html.contains("Playing with: On-screen keys"));
    assert!(stage.html.contains("/rmhmusic/today"));
    assert!(stage.answer(
        "/api/rmhmusic/friends?limit=3",
        200,
        json!({ "optedIn": true, "total": 1, "friends": [{
            "user": { "name": "Grace", "image": null }, "daily": { "streak": 2, "today": true },
            "units": { "finished": 1, "total": 5, "last": null }, "songs": [] }] })
    ));
    assert!(stage.html.contains("Grace"));
    stage.press(&home_msg(home::Msg::Instrument(rmhmusic::ui::learner::Instrument::Guitar)));
    assert!(stage.html.contains("Learn guitar"));
    let put = stage.asked.iter().find(|a| a.method == "PUT").expect("a save");
    assert_eq!(put.path, PROFILE);
    let mut wanted = profile();
    wanted["instrument"] = json!("guitar");
    wanted["micGain"] = put.sent()["micGain"].clone();
    assert_eq!(put.sent(), wanted);
}

#[test]
fn a_failed_load_says_so_and_asks_again() {
    let mut stage = open("/rmhmusic");
    assert!(stage.answer(PROFILE, 401, json!({})));
    assert!(stage.html.contains("Your session ended"));
    let mut stage = open("/rmhmusic/today");
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile(), "progress": [] })));
    assert!(stage.answer(CARDS, 500, json!({})));
    assert!(stage.html.contains("load your practice cards"));
    stage.press(&home_msg(home::Msg::Reload));
    assert!(stage.answer(CARDS, 200, json!({ "cards": [] })));
    assert!(stage.html.contains("Reading notes"));
}

#[test]
fn today_counts_what_is_due() {
    let stage = loaded("/rmhmusic/today", json!([card("treble:64")]));
    assert!(stage.html.contains("Due now: 1"), "{}", stage.html);
    assert!(stage.html.contains("href=\"/rmhmusic/practice\""));
}

#[test]
fn insights_show_the_cards_and_save_the_settings() {
    let mut stage = loaded("/rmhmusic/insights", json!([card("treble:64")]));
    assert!(stage.html.contains("Weak spots") && stage.html.contains("on the treble staff"), "{}", stage.html);
    stage.send(home_msg(home::Msg::Retention("85".into())));
    let put = stage.asked.iter().find(|a| a.method == "PUT").expect("a save");
    assert_eq!(put.sent()["retention"], json!(0.85));
    assert!(stage.answer(PROFILE, 500, json!({})));
    assert!(stage.html.contains("save that. Try again"));
    stage.press(&home_msg(home::Msg::NewPerDay(11)));
    let put = stage.asked.iter().find(|a| a.method == "PUT").expect("a save");
    assert_eq!(put.sent()["newPerDay"], json!(11));
}

#[test]
fn a_new_learner_has_no_insights_yet() {
    let stage = loaded("/rmhmusic/insights", json!([]));
    assert!(stage.html.contains("Nothing to show yet"));
}

fn summary() -> Value {
    let day = |date: &str, minutes: i64, count: i64| json!({ "date": date, "minutes": minutes, "count": count });
    json!({
        "today": "2026-12-30", "firstDay": 1, "dailyGoal": 2, "thisWeekMinutes": 75, "lastWeekMinutes": 0,
        "goalDays": { "met": 1, "elapsed": 3 },
        "week": { "start": "2026-12-28", "days": [day("2026-12-28", 75, 2), day("2026-12-29", 0, 1),
            day("2026-12-30", 0, 0), day("2026-12-31", 0, 0), day("2027-01-01", 0, 0), day("2027-01-02", 0, 0),
            day("2027-01-03", 0, 0)] },
        "year": [day("2026-12-28", 75, 2), day("2026-12-29", 0, 1)], "totalEntries": 2
    })
}

fn entry(id: &str, kind: &str, ref_id: &str, score: Value) -> Value {
    json!({ "id": id, "kind": kind, "refId": ref_id, "mode": null, "score": score, "durationMs": 65000,
        "createdAt": "2026-12-28T10:00:00.000Z", "title": null })
}

fn past(msg: history::Msg) -> Msg {
    home_msg(home::Msg::History(msg))
}

#[test]
fn the_log_is_read_filtered_paged_and_cleared() {
    let mut stage = open("/rmhmusic/history");
    let first = "/api/rmhmusic/history?week=0&firstDay=1";
    assert!(stage.answer(first, 200, summary()));
    assert!(stage.html.contains("1 hr 15 min"));
    assert!(stage.html.contains("1 of 3 days with your goal met"));
    let entries = "/api/rmhmusic/history/entries";
    assert!(stage.answer(
        entries,
        200,
        json!({ "entries": [entry("9", "cards", "cards", Value::Null)], "nextCursor": "9" })
    ));
    assert!(stage.html.contains("Card review"));
    stage.press(&past(history::Msg::More));
    assert!(stage.answer(
        &format!("{entries}?cursor=9"),
        200,
        json!({ "entries": [entry("8", "song", "s1", json!(91))], "nextCursor": null })
    ));
    assert!(stage.html.contains("href=\"/rmhmusic/history?song=s1\"") && stage.html.contains("Score 91"));
    stage.press(&past(history::Msg::Filter("sprint".into())));
    assert!(stage.answer(&format!("{entries}?kind=sprint"), 200, json!({ "entries": [], "nextCursor": null })));
    assert!(stage.html.contains("Nothing of this kind yet"));
    stage.send(past(history::Msg::Week("1".into())));
    assert!(stage.answer("/api/rmhmusic/history?week=1&firstDay=1", 200, summary()));

    stage.press(&past(history::Msg::AskClear));
    assert!(stage.html.contains("Clear your practice history?"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&past(history::Msg::AskClear));
    stage.press(&past(history::Msg::Clear));
    let ask = stage.asked.iter().find(|a| a.method == "DELETE").expect("a delete");
    assert_eq!((ask.path.as_str(), ask.body.as_deref()), ("/api/rmhmusic/history", None));
    assert!(stage.answer("/api/rmhmusic/history", 200, json!({ "deleted": 2 })));
    assert!(stage.html.contains("Practice history cleared."));
    stage.wait(5000.0);
    assert!(!stage.html.contains("Practice history cleared."));
}

#[test]
fn a_songs_attempts_are_drawn_and_read() {
    let mut stage = open("/rmhmusic/history?song=s1");
    let url = "/api/rmhmusic/history/songs/s1";
    let attempts = json!([entry("1", "song", "s1", json!(60)), entry("2", "song", "s1", json!(90))]);
    assert!(stage.answer(url, 200, json!({ "title": "Ode", "attempts": attempts })));
    assert!(stage.html.contains("2 attempts, best score 90.") && stage.html.contains("polyline"));
    stage.key("ArrowLeft");
    assert!(stage.html.contains("data-point-on"));
    stage.press(&past(history::Msg::Table));
    assert!(stage.html.contains("<table"));
    stage.press(&past(history::Msg::Mode("play".into())));
    assert!(stage.answer(&format!("{url}?mode=play"), 404, json!({})));
    assert!(stage.html.contains("Song not found"));
}

#[test]
fn the_credits_say_who_recorded_what() {
    let stage = open("/rmhmusic/credits");
    assert!(stage.html.contains("Alexander Holm") && stage.html.contains("MIT License"));
}
