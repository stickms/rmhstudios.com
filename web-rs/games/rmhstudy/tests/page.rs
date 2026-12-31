//! The pages, drawn and pressed without a browser.

use kit::cx::User;
use kit::headless::Stage;
use kit::{Live, Start, act};
use rmhstudy::ui::{App, Msg, history, landing, planner, room};
use serde_json::json;

fn start() -> Stage<App> {
    let user = User { id: "me".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), &[]))
}

fn went(stage: &mut Stage<App>, path: &str) {
    stage.send(Msg::Went { path: path.into(), search: String::new() });
}

fn room_state(host: &str, phase: &str) -> String {
    json!({
        "roomCode": "AB12CD", "hostUserId": host, "isPublic": false, "myUserId": "me",
        "settings": { "workDurationMs": 1_500_000, "shortBreakMs": 300_000, "longBreakMs": 900_000,
                      "sessionsBeforeLongBreak": 4, "autoStartBreaks": true, "autoStartWork": false },
        "members": [
            { "userId": "me", "userName": "Ada", "avatarUrl": null, "isHost": host == "me", "isConnected": true,
              "status": "idle", "tasksCompleted": 0, "tasksTotal": 0 },
            { "userId": "u2", "userName": "<b>Bo</b>", "avatarUrl": null, "isHost": host == "u2", "isConnected": true,
              "status": "studying", "tasksCompleted": 1, "tasksTotal": 2 }
        ],
        "bannedUsers": [],
        "chat": [{ "id": "c1", "userId": "u2", "userName": "Bo", "message": "hi https://x.test/a.png", "timestamp": 1,
                   "reactions": { "👍": ["me"] } }],
        "timer": { "phase": phase, "remainingMs": 1_000, "totalMs": 1_500_000, "sessionNumber": 1, "totalSessions": 4,
                   "isPaused": false }
    })
    .to_string()
}

fn hub(stage: &mut Stage<App>, name: &str, data: String) {
    stage.hear(Live::Event(name.into(), data));
}

fn sent(stage: &Stage<App>, name: &str) -> Option<String> {
    stage.emitted.iter().rev().find(|(n, _)| n == name).map(|(_, data)| data.clone())
}

#[test]
fn a_build_without_a_hub_says_so() {
    let mut stage = start();
    went(&mut stage, "/rmhstudy");
    assert!(stage.joined.is_none());
    assert!(stage.html.contains("Connection lost") && stage.html.contains("Create Study Room"));
    assert!(!stage.presses().contains(&act(&Msg::Landing(landing::Msg::Create))));
}

#[test]
fn the_history_shows_what_it_was_told_and_saves_a_goal() {
    let mut stage = start();
    went(&mut stage, "/rmhstudy/history");
    let asked: Vec<String> = stage.asked.iter().map(|a| a.path.clone()).collect();
    let history = asked.iter().find(|p| p.starts_with("/api/rmhstudy/history?")).unwrap().clone();
    assert!(stage.answer(
        &history,
        200,
        json!({ "today": "2026-12-31", "firstDay": 1, "thisWeekMinutes": 90, "lastWeekMinutes": 0,
                "goalMinutes": null, "streak": { "current": 1, "longest": 2, "days": ["2026-12-31"], "studiedToday": true },
                "thisWeekBreaks": null, "week": { "start": "2026-12-28", "days": [{ "date": "2026-12-31", "minutes": 90 }] },
                "year": [{ "date": "2026-12-31", "minutes": 90 }],
                "records": { "longestRunMinutes": 50, "bestDay": { "date": "2026-12-31", "minutes": 90 },
                             "bestWeek": null, "totalSessions": 2 } })
    ));
    assert!(stage.answer("/api/rmhstudy/history/sessions", 200, json!({ "sessions": [], "nextCursor": null })));
    assert!(stage.html.contains("1 hr 30 min") && stage.html.contains("No sessions yet"));
    assert!(!stage.presses().contains(&act(&Msg::History(history::Msg::Save))));
    stage.send(Msg::History(history::Msg::Draft("120".into())));
    stage.press(&Msg::History(history::Msg::Save));
    let put = stage.asked.iter().find(|a| a.path == "/api/rmhstudy/goal").unwrap();
    assert_eq!((put.method, put.sent()), ("PUT", json!({ "minutes": 120 })));
}

#[test]
fn a_plan_is_saved_as_react_sends_it() {
    let mut stage = start();
    went(&mut stage, "/rmhstudy/planner");
    assert!(stage.answer(
        "/api/study-plans",
        200,
        json!({ "plans": [{
        "id": "p1", "title": "Finals", "examDate": "2099-01-01",
        "topics": [{ "id": "t1", "name": "Maths", "hours": 2, "confidence": 0.5 }],
        "hoursByWeekday": [1, 1, 1, 1, 1, 1, 1] }] })
    ));
    assert!(stage.html.contains("Day-by-day plan") && stage.html.contains("Maths"));
    stage.press(&Msg::Planner(planner::Msg::Save));
    let put = stage.asked.iter().find(|a| a.path == "/api/study-plans/p1").unwrap();
    assert_eq!(put.method, "PUT");
    assert_eq!(
        put.sent(),
        json!({ "title": "Finals", "examDate": "2099-01-01",
                "topics": [{ "id": "t1", "name": "Maths", "hours": 2, "confidence": 0.5 }],
                "hoursByWeekday": [1, 1, 1, 1, 1, 1, 1] })
    );
}

fn hubbed() -> Stage<App> {
    let user = User { id: "me".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), &[]).hubbed())
}

#[test]
fn a_room_is_drawn_from_what_the_hub_says_and_its_names_are_only_text() {
    let mut stage = hubbed();
    went(&mut stage, "/rmhstudy/ab12cd");
    assert_eq!(stage.joined.as_deref(), Some("/socket/"));
    stage.hear(Live::Connected { again: false });
    assert_eq!(sent(&stage, "rmhstudy:room:join").unwrap(), r#"{"roomCode":"AB12CD","timeZone":"UTC"}"#);
    hub(&mut stage, "rmhstudy:room:state", room_state("me", "idle"));
    assert!(stage.html.contains("25:00") && stage.html.contains("&lt;b&gt;Bo&lt;/b&gt;"));
    assert!(stage.html.contains("src=\"https://x.test/a.png\""));
    stage.press(&Msg::Room(room::Msg::Timer(room::Control::Start)));
    assert_eq!(sent(&stage, "rmhstudy:timer:start").unwrap(), r#"{"roomCode":"AB12CD"}"#);
    stage.press(&Msg::Room(room::Msg::Settings(true)));
    stage.press(&Msg::Room(room::Msg::Set(room::Setting::Work, 2_700_000.0)));
    let set = sent(&stage, "rmhstudy:room:settings").unwrap();
    assert!(set.contains(r#""workDurationMs":2700000"#) && set.contains(r#""autoStartWork":false"#), "{set}");
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Room(room::Msg::AskBan("u2".into())));
    stage.press(&Msg::Room(room::Msg::Ban));
    assert_eq!(sent(&stage, "rmhstudy:room:ban").unwrap(), r#"{"roomCode":"AB12CD","targetUserId":"u2"}"#);
    stage.press(&Msg::Room(room::Msg::React("c1".into(), "👍".into())));
    assert!(sent(&stage, "rmhstudy:chat:react").is_some());
    stage.press(&Msg::Back);
    assert_eq!(sent(&stage, "rmhstudy:room:leave").unwrap(), r#"{"roomCode":"AB12CD"}"#);
    assert!(stage.html.contains("Create Study Room"));
}

#[test]
fn a_member_who_is_not_the_host_has_no_controls() {
    let mut stage = hubbed();
    went(&mut stage, "/rmhstudy/AB12CD");
    stage.hear(Live::Connected { again: false });
    hub(&mut stage, "rmhstudy:room:state", room_state("u2", "working"));
    for control in [room::Control::Start, room::Control::Pause, room::Control::Skip, room::Control::Reset] {
        assert!(!stage.presses().contains(&act(&Msg::Room(room::Msg::Timer(control)))));
    }
    assert!(!stage.presses().contains(&act(&Msg::Room(room::Msg::Kick("u2".into())))));
    assert!(!stage.presses().contains(&act(&Msg::Room(room::Msg::Public))));
}

#[test]
fn the_quiz_is_answered_and_a_kick_leads_back() {
    let mut stage = hubbed();
    went(&mut stage, "/rmhstudy/AB12CD");
    stage.hear(Live::Connected { again: false });
    hub(&mut stage, "rmhstudy:room:state", room_state("u2", "short_break"));
    hub(
        &mut stage,
        "rmhstudy:quiz:question",
        json!({ "deckTitle": "Deck", "index": 0, "total": 5, "prompt": "2+2?", "options": ["3", "4"],
                "deadline": 1_900_000_000_000.0_f64, "durationMs": 20_000 })
        .to_string(),
    );
    stage.press(&Msg::Room(room::Msg::Answer(1)));
    assert_eq!(sent(&stage, "rmhstudy:quiz:answer").unwrap(), r#"{"choice":1}"#);
    hub(
        &mut stage,
        "rmhstudy:quiz:reveal",
        json!({ "index": 0, "total": 5, "answerIndex": 1, "counts": [0, 1], "correctUserIds": [],
                "standings": [], "last": false })
        .to_string(),
    );
    assert!(stage.html.contains("The answer is 4."));
    hub(&mut stage, "rmhstudy:room:kicked", "{}".into());
    assert!(stage.html.contains("Create Study Room") && stage.html.contains("kicked"));
}
