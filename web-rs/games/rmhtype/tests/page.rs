//! The screens without a browser: a member on every page, a solo run, a race and the daily passage, and a walk that
//! presses anything.

use kit::cx::User;
use kit::headless::Stage;
use kit::{Live, Start};
use rmhtype::ui::{App, Msg};
use serde_json::json;

fn member(path: &str, query: &str, kept: &[(&str, &str)]) -> Stage<App> {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Stage::new(Start::with(Some(user), kept).at(&[path, "?", query].concat()))
}

fn event(stage: &mut Stage<App>, name: &str, data: serde_json::Value) {
    stage.hear(Live::Event(name.into(), data.to_string()));
}

fn connected(path: &str) -> Stage<App> {
    let mut stage = member(path, "", &[]);
    // A page that only asks the site's API joins no hub.
    if stage.joined.is_some() {
        stage.hear(Live::Connected { again: false });
    }
    stage
}

fn typed(stage: &mut Stage<App>, make: fn(String) -> Msg, text: &str) {
    for end in text.char_indices().map(|(i, c)| i + c.len_utf8()) {
        stage.wait(120.0);
        stage.send(make(text[..end].into()));
    }
}

fn sent(stage: &Stage<App>, name: &str) -> serde_json::Value {
    let found = stage.emitted.iter().rev().find(|(event, _)| event == name);
    serde_json::from_str(&found.unwrap_or_else(|| panic!("{name} was not sent")).1).unwrap()
}

const PAGES: [&str; 11] = [
    "/rmhtype",
    "/rmhtype/solo",
    "/rmhtype/multiplayer",
    "/rmhtype/ABC123",
    "/rmhtype/texts",
    "/rmhtype/progress",
    "/rmhtype/challenges",
    "/rmhtype/daily",
    "/rmhtype/lessons",
    "/rmhtype/lessons/l01",
    "/rmhtype/lessons/practice",
];

#[test]
fn every_page_is_drawn_while_it_waits_and_when_the_site_fails() {
    for path in PAGES {
        let mut stage = member(path, "", &[]);
        assert!(stage.html.contains("rmhtype-theme"), "{path}");
        while let Some(path) = stage.asked.first().map(|asked| asked.path.clone()) {
            stage.answer(&path, 500, json!({ "error": "no" }));
        }
    }
}

#[test]
fn a_ranked_run_is_counted_and_sent_as_react_sends_it() {
    let mut stage = connected("/rmhtype/solo");
    stage.press_text(r#"{"Solo":"Start"}"#);
    assert_eq!(
        sent(&stage, "rmhtype:solo:start"),
        json!({ "difficulty": "medium", "passageLength": "medium", "source": "standard" })
    );
    event(&mut stage, "rmhtype:solo:started", json!({ "passage": "cat sat", "passageId": "p1" }));
    assert!(stage.asked.iter().any(|asked| asked.path == "/api/rmhtype/ghosts/p1"));
    typed(&mut stage, |v| Msg::Solo(rmhtype::ui::solo::SoloMsg::Typed(v)), "cat sot");
    let finish = sent(&stage, "rmhtype:solo:finish");
    assert_eq!((finish["position"].as_f64(), finish["errors"].as_f64()), (Some(7.0), Some(1.0)));
    assert_eq!(finish["samples"].as_array().unwrap().last().unwrap().as_f64(), Some(7.0));
    let stats = stage.asked.iter().find(|asked| asked.path == "/api/rmhtype/keystats").unwrap().sent();
    assert_eq!(stats["layout"], "qwerty");
    event(
        &mut stage,
        "rmhtype:solo:result",
        json!({ "wpm": 61.5, "accuracy": 86, "timeMs": 1400, "scorePosted": false }),
    );
    assert!(stage.html.contains("61.5") && stage.html.contains("90% accuracy required"));
}

#[test]
fn a_custom_run_is_not_ranked_and_the_stats_switch_is_kept() {
    let settings = r#"{"state":{"settings":{"recordKeyStats":false,"theme":"dark"}},"version":0}"#;
    let mut stage = member("/rmhtype/progress", "", &[("rmhtype-settings", settings)]);
    stage.send(Msg::Library(rmhtype::ui::library::LibraryMsg::Pasted("the cat".into())));
    stage.send(Msg::Library(rmhtype::ui::library::LibraryMsg::StartCustom));
    assert_eq!(stage.address.as_deref(), Some("/rmhtype/solo"));
    typed(&mut stage, |v| Msg::Solo(rmhtype::ui::solo::SoloMsg::Typed(v)), "the cat");
    assert!(stage.emitted.iter().all(|(name, _)| name != "rmhtype:solo:finish"));
    assert!(stage.asked.iter().all(|asked| asked.path != "/api/rmhtype/keystats" || asked.method == "GET"));
    assert!(stage.html.contains("Practice, not on the boards."));
}

#[test]
fn a_race_is_joined_typed_and_finished() {
    let mut stage = connected("/rmhtype/multiplayer");
    stage.press_text(r#"{"Race":"Create"}"#);
    assert_eq!(sent(&stage, "rmhtype:room:create")["settings"]["rounds"], 3);
    let player = |id: &str, host: bool| json!({ "userId": id, "userName": id, "isHost": host, "isReady": true });
    let room = json!({ "roomCode": "ABC123", "hostUserId": "u1", "status": "WAITING", "myUserId": "u1", "totalRounds": 3,
        "settings": { "difficulty": "easy", "passageLength": "short" }, "players": [player("u1", true), player("u2", false)],
        "chat": [], "bannedUsers": [{ "userId": "u3", "userName": "Bo", "bannedAt": 0, "reason": null }], "progress": [] });
    event(&mut stage, "rmhtype:room:state", room);
    assert_eq!(stage.address.as_deref(), Some("/rmhtype/ABC123"));
    stage.press_text(r#"{"Race":"Start"}"#);
    assert_eq!(sent(&stage, "rmhtype:game:start"), json!({ "roomCode": "ABC123" }));
    event(&mut stage, "rmhtype:game:countdown", json!({ "seconds": 3 }));
    assert!(stage.html.contains("Get ready to type!"));
    event(
        &mut stage,
        "rmhtype:game:passage",
        json!({ "passageId": "p", "text": "go on", "round": 1, "totalRounds": 3 }),
    );
    typed(&mut stage, |v| Msg::Race(rmhtype::ui::race::RaceMsg::Typed(v)), "go on");
    assert_eq!(sent(&stage, "rmhtype:game:progress"), json!({ "position": 5, "errors": 0 }));
    assert_eq!(sent(&stage, "rmhtype:game:finish")["position"], 5);
    let rank = json!({ "userId": "u1", "userName": "u1", "wpm": 80, "accuracy": 100, "score": 80, "rank": 1, "totalScore": 80 });
    event(&mut stage, "rmhtype:game:roundResults", json!({ "round": 1, "rankings": [rank], "isLastRound": false }));
    stage.wait(2100.0);
    assert!(stage.html.contains(">3</span>"));
    event(&mut stage, "rmhtype:game:finalResults", json!({ "rankings": [rank] }));
    assert!(stage.html.contains("Play Again"));
    event(&mut stage, "rmhtype:room:kicked", json!({}));
    assert_eq!(stage.address.as_deref(), Some("/rmhtype"));
}

#[test]
fn the_daily_passage_is_typed_once_and_its_counts_are_sent() {
    let mut stage = member("/rmhtype/daily", "", &[]);
    let state = |status: &str| {
        json!({ "day": "20261230", "status": status, "passageLength": 2, "streak": 1,
        "serverNow": "2027-01-15T08:00:00.000Z", "startedAt": "2027-01-15T08:00:00.000Z",
        "text": if status == "ready" { serde_json::Value::Null } else { json!("his") }, "result": null })
    };
    stage.answer("/api/rmhtype/daily", 200, state("ready"));
    stage.press_text(r#"{"Lessons":"Start"}"#);
    stage.answer("/api/rmhtype/daily/start", 200, state("running"));
    for key in ["h", "x", "Backspace", "i", "s"] {
        stage.wait(150.0);
        stage.key(key);
    }
    let finish = stage.asked.iter().find(|asked| asked.path == "/api/rmhtype/daily/finish").unwrap().sent();
    assert_eq!(finish, json!({ "day": "20261230", "correct": 3, "total": 4 }));
    stage.answer("/api/rmhtype/daily/finish", 422, json!({}));
    stage.answer("/api/rmhtype/daily", 200, state("missed"));
    assert!(stage.html.contains("rejected as implausible"));
}

#[test]
fn a_lesson_is_typed_and_recorded() {
    let mut stage = member("/rmhtype/lessons/l01", "", &[("rmh:rmhtype:layout", r#"{"v":1,"d":"dvorak"}"#)]);
    let text: String = stage
        .html
        .split("aria-hidden=\"true\">")
        .find(|part| part.starts_with("<span class=\"rmhtype"))
        .unwrap()
        .split("</div>")
        .next()
        .unwrap()
        .split("</span>")
        .filter_map(|span| span.split_once("\">").map(|x| x.1.to_owned()))
        .collect();
    assert!(text.len() > 20, "{text}");
    for c in text.chars() {
        stage.wait(100.0);
        stage.key(&c.to_string());
    }
    let run = stage.asked.iter().find(|asked| asked.path == "/api/rmhtype/lessons/progress").unwrap().sent();
    assert_eq!((run["lessonId"].as_str(), run["accuracy"].as_f64()), (Some("l01"), Some(100.0)));
    assert!(run["wpm"].as_f64().unwrap() > 100.0);
}

#[test]
fn its_lessons_are_the_addresses_the_server_draws() {
    let page: serde_json::Value = serde_json::from_str(include_str!("../page.json")).unwrap();
    let named: Vec<&str> = page["pages"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["path"].as_str()?.strip_prefix("/rmhtype/lessons/"))
        .collect();
    for (_, lessons) in rmhtype::engine::COURSES.iter() {
        for lesson in lessons.iter() {
            assert!(named.contains(&&*lesson.id), "{}", &*lesson.id);
        }
    }
}

#[test]
fn anything_may_be_pressed_in_any_order() {
    let mut dice = 7;
    for path in PAGES {
        let mut stage = connected(path);
        for _ in 0..400 {
            let presses = stage.presses();
            let at = (kit::js::mulberry32(&mut dice) * presses.len() as f64) as usize;
            if let Some(press) = presses.get(at) {
                stage.press_text(press);
            }
            if kit::js::mulberry32(&mut dice) < 0.2
                && let Some(path) = stage.asked.first().map(|asked| asked.path.clone())
            {
                stage.answer(&path, 200, json!({}));
            }
            stage.wait(200.0);
        }
    }
}
