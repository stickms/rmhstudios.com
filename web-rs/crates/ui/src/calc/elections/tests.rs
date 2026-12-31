//! Against what the TypeScript answers (`cases.json`, written by `cases.ts`).

use serde_json::{Value, json};

use super::calendar::*;
use super::*;

fn cases() -> Value {
    serde_json::from_str(include_str!("cases.json")).unwrap()
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}

#[test]
fn days_are_read_as_the_typescript_reads_them() {
    for case in list(&cases()["calendar"]["parse"]) {
        let cycle = parse_day(case["raw"].as_str().unwrap());
        assert_eq!(serde_json::to_value(cycle).unwrap(), case["cycle"], "{}", case["raw"]);
    }
}

#[test]
fn the_calendar_agrees_at_every_moment() {
    for case in list(&cases()["calendar"]["now"]) {
        let at = case["at"].as_i64().unwrap();
        assert_eq!(json!(current_cycle(at).date), case["current"], "{at}");
        let options: Vec<String> = cycle_options(at).into_iter().map(|c| c.date).collect();
        assert_eq!(json!(options), case["options"], "{at}");
        for phase in list(&case["phases"]) {
            let date = phase[0].as_str().unwrap();
            assert_eq!(json!(phase_of(date, at)), phase[1], "{date} at {at}");
            assert_eq!(json!(days_to_first_close(date, at)), phase[2], "{date} at {at}");
        }
    }
}

#[test]
fn counts_and_headline_agree() {
    for case in list(&cases()["summary"]) {
        let snapshot: Snapshot = serde_json::from_value(case["snapshot"].clone()).unwrap();
        let line = headline(&snapshot);
        let cycle = cycle_for_year(2026);
        let board = Board::of(&Response { cycle, phase: "counting".into(), server_time: String::new(), snapshot });
        assert_eq!(
            json!([board.total, board.called, board.counting, board.flips, line]),
            json!([case["total"], case["called"], case["counting"], case["flips"], case["headline"]])
        );
    }
}

#[test]
fn the_same_events_alert() {
    for case in list(&cases()["alerts"]) {
        let prefs = AlertPrefs::parse(Some(&case["prefs"].to_string()));
        for one in list(&case["events"]) {
            let event: Event = serde_json::from_value(one["event"].clone()).unwrap();
            assert_eq!(json!(event.should_alert(&prefs)), one["alert"], "{}", one["event"]);
        }
    }
}
