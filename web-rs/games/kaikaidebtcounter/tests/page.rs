//! The page without a browser: a visitor, a member who adds a line and asks a question, the log, and every tab.

use kaikaidebtcounter::ui::{App, Msg};
use kit::cx::User;
use kit::headless::Stage;
use kit::{Answer, Piece, Pointer, Pointing, Start};
use serde_json::{Value, json};

const NOW: f64 = 1_800_000_000_000.0;

fn entry(id: &str, cents: u32, source: &str) -> Value {
    json!({ "id": id, "source": source, "item": "A burrito", "note": "He said soon.", "category": "food",
        "amountCents": cents, "claim": null, "createdAtMs": NOW - 90_000_000.0,
        "addedBy": { "id": "u2", "name": "Bo", "handle": "bo", "image": null }, "creditor": null })
}

fn snapshot() -> Value {
    json!({ "basisCents": 5000.0, "principalCents": 9000, "memberPrincipalCents": 600, "entryCount": 2,
        "memberEntryCount": 1, "contributorCount": 1, "oldestMs": NOW - 4.0e10, "categoryCount": 1, "asOfMs": NOW,
        "entries": [entry("e1", 600, "member"), entry("e2", 8400, "ledger")], "nextCursor": "123", "aiEnabled": true })
}

fn books() -> Value {
    let group = |extra: Value| {
        let mut all = json!({ "count": 2, "principalCents": 9000, "basisCents": 5000.0 });
        all.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        all
    };
    json!({ "asOfMs": NOW,
        "totals": group(json!({ "memberPrincipalCents": 600, "memberEntryCount": 1, "contributorCount": 1, "creditorCount": 1 })),
        "categories": [group(json!({ "category": "food", "maxCents": 8400 }))],
        "timeline": [group(json!({ "startMs": NOW - 6.0e9 })), group(json!({ "startMs": NOW - 3.0e9 }))],
        "grid": [group(json!({ "startMs": NOW - 3.0e9, "category": "food" }))],
        "distribution": [{ "index": 0, "loCents": 1, "hiCents": null, "count": 2, "principalCents": 9000, "basisCents": 1.0 }],
        "rhythm": [group(json!({ "weekday": 6, "hour": 3 }))],
        "creditors": [group(json!({ "person": { "id": "u2", "name": "Bo", "handle": "bo", "image": null } }))],
        "contributors": [], "largest": [entry("e2", 8400, "ledger")],
        "moments": { "p10Cents": 1, "p50Cents": 4500, "p99Cents": 8400, "meanCents": 4500, "stdevCents": 3900, "gini": 0.43, "hhi": 0.56 },
        "sources": [group(json!({ "source": "member" }))], "span": { "oldestMs": NOW - 4.0e10, "newestMs": NOW } })
}

fn open(signed_in: bool, kept: &[(&str, &str)]) -> Stage<App> {
    let user = signed_in.then(|| User { id: "u1".into(), name: Some("Ada".into()), ..User::default() });
    let mut stage = Stage::new(Start::with(user, kept));
    assert!(stage.answer("/api/kaikai-debt", 200, snapshot()));
    assert!(stage.answer("/api/kaikai-debt/stats", 200, books()));
    stage
}

#[test]
fn a_visitor_reads_and_is_asked_to_sign_in() {
    let stage = open(false, &[]);
    for part in [
        "$90.00",
        "Sign in to add debt",
        "Sign in to ask",
        "A burrito",
        "added by @bo",
        "recovered from the archive",
        "data-seen=",
    ] {
        assert!(stage.html.contains(part), "{part}");
    }
    assert!(!stage.html.contains("<textarea"));
}

#[test]
fn a_member_adds_a_line_and_is_refused_one() {
    let mut stage = open(true, &[]);
    stage.send(Msg::Claim("He owes me a pizza".into()));
    stage.send(Msg::Add);
    assert_eq!(stage.asked[0].path, "/api/kaikai-debt/entries");
    assert_eq!(stage.asked[0].sent()["claim"], "He owes me a pizza");
    stage.answer("/api/kaikai-debt/entries", 422, json!({ "error": "That is not a debt." }));
    assert!(stage.html.contains("That is not a debt.") && !stage.sounds.is_empty());
    stage.send(Msg::Add);
    stage.answer(
        "/api/kaikai-debt/entries",
        200,
        json!({ "entry": entry("e3", 1200, "member"), "basisCents": 6000.0, "contributorCount": 2 }),
    );
    assert!(
        stage.html.contains("Added to his tab: A burrito")
            && stage.html.contains("$102.00")
            && stage.html.contains("kd-flash")
    );
}

#[test]
fn muted_is_kept_and_says_nothing() {
    let mut stage = open(true, &[("rmh-kaikai-debt-muted", "1")]);
    assert!(stage.html.contains("Turn sound on"));
    stage.send(Msg::Claim("abc".into()));
    stage.send(Msg::Add);
    stage.answer("/api/kaikai-debt/entries", 500, json!({}));
    assert!(stage.sounds.is_empty() && stage.html.contains("Could not add that to his tab."));
    stage.press(&Msg::Sound);
    assert_eq!(stage.stored["rmh-kaikai-debt-muted"], "0");
}

#[test]
fn an_answer_comes_in_pieces_split_anywhere() {
    let mut stage = open(true, &[]);
    stage.send(Msg::Question("why so much".into()));
    stage.send(Msg::Ask);
    assert!(stage.piece(0, Piece::Text("data: {\"type\":\"delta\",\"text\":\"Bur".into())));
    stage.piece(0, Piece::Text("ritos.\"}\n\ndata: {\"type\":\"done\"}\n\n".into()));
    stage.piece(0, Piece::End);
    assert!(stage.html.contains("Burritos."));
    stage.send(Msg::Ask);
    stage.piece(0, Piece::Refused(Answer { status: 429, text: "{\"error\":\"Too many\"}".into() }));
    assert!(stage.html.contains("Too many"));
}

#[test]
fn the_log_digs_further_and_waits_once() {
    let mut stage = open(false, &[]);
    stage.send(Msg::More);
    let page = json!({ "entries": [], "nextCursor": "123", "generated": false, "basisCents": 5000.0, "principalCents": 9000, "entryCount": 2 });
    assert!(stage.answer("/api/kaikai-debt/ledger?cursor=123", 200, page.clone()));
    assert!(stage.html.contains("outrun the archive"));
    stage.wait(2_600.0);
    assert!(stage.answer("/api/kaikai-debt/ledger?cursor=123", 200, page));
}

#[test]
fn a_line_from_the_stream_is_taken_once() {
    let mut stage = open(false, &[]);
    let event = json!({ "entry": entry("e9", 100, "member"), "basisCents": 5100.0, "principalCents": 9100,
        "memberPrincipalCents": 700, "entryCount": 3, "memberEntryCount": 2, "contributorCount": 1 })
    .to_string();
    stage.send(Msg::Heard(event.clone(), true));
    stage.send(Msg::Heard(event, true));
    assert_eq!(stage.html.matches("data-key=\"e9\"").count(), 1);
    assert_eq!(stage.sounds.len(), 2);
}

fn pointer(stage: &mut Stage<App>, on: &str, what: Pointing, x: f64, y: f64) {
    stage.pointer(&Pointer { on: on.into(), what, x, y, width: 720.0, height: 300.0, ..Pointer::default() });
}

#[test]
fn every_tab_draws_and_every_chart_is_read() {
    let mut stage = open(true, &[]);
    for tab in 0..7 {
        stage.press(&Msg::Tab(tab));
        for on in ["accrual", "bars", "tree", "hist", "rhythm", "credit", "stage"] {
            for what in [Pointing::Down, Pointing::Move, Pointing::Up, Pointing::Leave] {
                for (x, y) in [(2.0, 2.0), (360.0, 150.0), (700.0, 280.0)] {
                    pointer(&mut stage, on, what, x, y);
                }
            }
        }
    }
    stage.send(Msg::Tab(1));
    stage.send(Msg::ClearFilter);
    pointer(&mut stage, "bars", Pointing::Down, 200.0, 20.0);
    assert!(stage.html.contains("Clear (1 selected)"));
    for press in stage.presses() {
        if press != kit::act(&Msg::Sound) {
            stage.press_text(&press);
        }
    }
    stage.wait(130_000.0);
    assert!(stage.asked.iter().any(|a| a.path == "/api/kaikai-debt/stats"));
}

#[test]
fn what_did_not_load_says_so() {
    let mut stage: Stage<App> = Stage::new(Start::with(None, &[]));
    stage.answer("/api/kaikai-debt", 503, json!({}));
    stage.press(&Msg::Reload);
}

#[test]
fn the_cover_is_the_file() {
    kit::headless::cover::<App>(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/cover.html")));
}
