//! Sight reading, the Daily board and Friends as a member has them: the answers made up by hand.

use kit::Start;
use kit::cx::User;
use kit::headless::Stage;
use rmhmusic::device::{Event, NoteEvent, Source};
use rmhmusic::engine::learn::schemas::Instrument;
use rmhmusic::engine::sprint::generate::{daily_run, prompt_midis, utc_date};
use rmhmusic::engine::sprint::levels::LevelId;
use rmhmusic::ui::{App, Msg, social, sprint};
use serde_json::{Value, json};

const PROFILE: &str = "/api/rmhmusic/learn/profile";

fn open(path: &str, input: &str) -> Stage<App> {
    let user = Some(User { id: "u1".into(), name: Some("Ada".into()), ..User::default() });
    let mut stage = Stage::new(Start::with(user, &[]).at(path));
    let profile = json!({
        "instrument": "piano", "input": input, "latencyMs": 0, "dailyGoal": 1, "sound": null, "voiceRange": null,
        "practiceMode": "test"
    });
    assert!(stage.answer(PROFILE, 200, json!({ "profile": profile, "progress": [] })));
    stage.wait(0.0);
    stage
}

fn overview(daily: &str) -> Value {
    json!({ "bests": [{ "level": "note", "bestScore": 90, "bestAvgMs": 1400 }], "daily": daily, "streak": 2 })
}

fn play(stage: &mut Stage<App>, midi: i32) {
    let note = NoteEvent { on: true, midi, velocity: 0.8, time: stage.now, source: Source::Screen, cents: None };
    stage.send(Msg::Device(Event::Note(note).live()));
}

/// The notes the sheet shows are the run's: the test deals the same day and plays it.
#[test]
fn the_daily_challenge_is_played_to_the_end_and_sent_once() {
    let mut stage = open("/rmhmusic/sprint", "screen");
    assert!(stage.answer("/api/rmhmusic/learn/cards", 200, json!({ "cards": [] })));
    let date = utc_date(1_800_000_000_000.0);
    let url = format!("/api/rmhmusic/sprint?date={date}");
    assert!(stage.answer(&url, 200, overview("open")));
    assert!(stage.html.contains("Best score 90, fastest average 1.4 s."), "{}", stage.html);
    stage.send(Msg::Sprint(sprint::Msg::Tab(sprint::Tab::Daily)));
    stage.send(Msg::Sprint(sprint::Msg::PlayDaily));
    assert!(stage.answer(&url, 200, overview("open")));
    stage.send(Msg::Sprint(sprint::Msg::Start));
    assert!(
        stage.asked.iter().any(|a| a.path == "/api/rmhmusic/sprint/daily-start" && a.sent()["date"] == json!(date))
    );
    stage.wait(1800.0);

    let prompts = daily_run(&date, Instrument::Piano, None);
    assert_eq!(prompts.len(), 30);
    for prompt in &prompts {
        stage.wait(20.0);
        assert!(!stage.html.contains("A, S, D"), "the on-screen keys are the input");
        stage.wait(500.0);
        for midi in prompt_midis(prompt, Instrument::Piano) {
            play(&mut stage, midi);
        }
        // A chord's window, then the feedback's pause.
        stage.wait(600.0);
        stage.wait(700.0);
    }
    let sent = stage.asked.iter().find(|a| a.path == "/api/rmhmusic/sprint/daily").expect("the run is sent").sent();
    assert_eq!(sent["date"], json!(date));
    let results = sent["results"].as_array().unwrap();
    assert_eq!(results.len(), 30);
    assert!(results.iter().all(|r| r["correct"] == json!(true) && r["points"] == json!(100)), "{sent}");
    assert!(sent["durationMs"].as_f64().unwrap() > 10_000.0);
    let board = json!({ "state": "private", "rank": 3, "total": 9, "score": 100 });
    assert!(stage.answer("/api/rmhmusic/sprint/daily", 200, json!({ "outcome": "saved", "board": board })));
    assert!(stage.html.contains("Your 100 would place 3 of 9."), "{}", stage.html);
    assert!(stage.html.contains("Saved."));
    // A daily run teaches the scheduler nothing.
    assert!(!stage.asked.iter().any(|a| a.method == "POST" && a.path == "/api/rmhmusic/learn/cards"));
}

#[test]
fn a_freeplay_run_saves_its_level_and_reviews() {
    let mut stage = open("/rmhmusic/sprint", "screen");
    stage.send(Msg::Sprint(sprint::Msg::Freeplay(LevelId::Note)));
    stage.send(Msg::Sprint(sprint::Msg::Start));
    stage.wait(1800.0);
    for _ in 0..20 {
        stage.wait(500.0);
        // Every natural in turn: one of them is right, and the first struck is the answer.
        play(&mut stage, 60);
        stage.wait(700.0);
    }
    let sent = stage.asked.iter().find(|a| a.path == "/api/rmhmusic/sprint/freeplay").expect("saved").sent();
    assert_eq!(sent["level"], "note");
    assert_eq!(sent["results"].as_array().unwrap().len(), 20);
    let reviews = stage
        .asked
        .iter()
        .find(|a| a.method == "POST" && a.path == "/api/rmhmusic/learn/cards")
        .expect("reviews")
        .sent();
    assert!(!reviews["reviews"].as_array().unwrap().is_empty());
    assert!(stage.answer("/api/rmhmusic/sprint/freeplay", 500, json!({})));
    assert!(stage.html.contains("Couldn&#39;t save this result.") || stage.html.contains("Couldn't save this result."));
    stage.send(Msg::Sprint(sprint::Msg::Retry));
    assert!(stage.asked.iter().any(|a| a.path == "/api/rmhmusic/sprint/freeplay"));
    stage.send(Msg::Sprint(sprint::Msg::Choose));
}

#[test]
fn the_board_shows_rows_reports_one_and_turns_the_switch() {
    let mut stage = open("/rmhmusic/daily", "screen");
    let date = utc_date(1_800_000_000_000.0);
    let row = |rank: u32, you: bool| {
        json!({ "rank": rank, "rowId": format!("r{rank}"), "user": { "name": null, "image": null }, "score": 92,
                "avgMs": 900, "withoutChords": false, "you": you })
    };
    let board = json!({ "date": date, "final": false, "total": 2, "rows": [row(1, false), row(2, true)],
                        "around": null, "me": { "state": "ranked", "rank": 2, "total": 2, "score": 92 } });
    assert!(stage.answer(&format!("/api/rmhmusic/sprint/board?date={date}&scope=everyone"), 200, board));
    assert!(stage.answer("/api/rmhmusic/social", 200, json!({ "board": false, "friends": false })));
    assert!(stage.html.contains("Place 2 of 2"));
    stage.send(Msg::Daily(social::daily::Msg::ShowBoard(true)));
    assert_eq!(stage.asked.iter().find(|a| a.method == "PUT").unwrap().sent(), json!({ "board": true }));
    stage.send(Msg::Daily(social::daily::Msg::Report("r1".into())));
    stage.send(Msg::Daily(social::daily::Msg::Reported(social::report::Msg::Reason(0))));
    stage.send(Msg::Daily(social::daily::Msg::Reported(social::report::Msg::Submit)));
    let report = stage.asked.iter().find(|a| a.path == "/api/moderation/report").unwrap().sent();
    assert_eq!(report, json!({ "entityType": "music-score", "entityId": "r1", "reason": "SPAM" }));
}

#[test]
fn friends_show_their_progress_and_links_stop() {
    let mut stage = open("/rmhmusic/friends", "screen");
    assert!(stage.answer("/api/rmhmusic/social", 200, json!({ "board": false, "friends": true })));
    let friend = json!({ "user": { "name": "Lin", "image": null }, "daily": { "streak": 3, "today": true },
        "units": { "finished": 1, "total": 5, "last": "Notes" },
        "songs": [{ "songId": "ode", "title": "Ode to Joy", "composer": "Beethoven", "mode": "play", "bestScore": 98 }] });
    assert!(stage.answer(
        "/api/rmhmusic/friends?limit=100",
        200,
        json!({ "optedIn": true, "total": 1, "friends": [friend] })
    ));
    let share = json!({ "id": "s1", "path": "/rmhmusic/r/abc", "showName": false, "createdAt": "2026-12-01T00:00:00.000Z",
        "expiresAt": "2027-03-01T00:00:00.000Z",
        "payload": { "v": 1, "kind": "daily", "date": "2026-12-01", "score": 80, "stars": 2, "right": 24, "played": 30,
                     "skipped": 0, "avgMs": 1500 } });
    assert!(stage.answer("/api/rmhmusic/share", 200, json!({ "shares": [share] })));
    assert!(stage.html.contains("Daily challenge: 3 days in a row, done today"), "{}", stage.html);
    assert!(stage.html.contains("Ode to Joy, Play along: 98"));
    stage.send(Msg::Friends(social::friends::Msg::Stop("s1".into())));
    assert!(stage.asked.iter().any(|a| a.method == "DELETE" && a.path == "/api/rmhmusic/share/s1"));
}
