//! The calculator as a member has it: tabs, presses, a run heard piece by piece, saves and links, without a browser.

use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::js::mulberry32;
use kit::{Piece, Start};
use rmhcalculator::ui::{App, GRAPH, Mode, Msg, SCI, graph, notebook, sci};
use serde_json::{Value, json};

const GRAPHS: &str = "/api/rmhcalculator/graphs";
const NOTEBOOKS: &str = "/api/calc-notebooks";

fn start(kept: &[(&str, &str)]) -> Start {
    let user = User { id: "u1".into(), name: Some("Ada".into()), ..User::default() };
    Start::with(Some(user), kept)
}

fn member(kept: &[(&str, &str)]) -> Stage<App> {
    Stage::new(start(kept))
}

fn event(value: Value) -> Piece {
    Piece::Text(format!("data: {value}\n\n"))
}

fn graph_data() -> Value {
    json!({
        "view": { "xMin": -2, "xMax": 2, "yMin": -1, "yMax": 5 },
        "xTicks": [-2, 0, 2], "yTicks": [0, 2, 4],
        "series": [{ "expression": "x^2", "points": [[-2, 4], [-1, 1], [0, 0], [1, null], [2, 4]] }],
        "notes": "A parabola."
    })
}

#[test]
fn the_cover_is_what_the_page_begins_with() {
    cover::<App>(&Path::new(env!("CARGO_MANIFEST_DIR")).join("cover.html"));
}

#[test]
fn an_answer_is_heard_piece_by_piece() {
    let mut stage = member(&[("rmhcalc:model", "chat")]);
    assert!(stage.html.contains("Chat shows no reasoning"));
    stage.press(&Msg::Model("reasoner".into()));
    assert_eq!(stage.stored["rmhcalc:model"], "reasoner");

    for key in ["k1", "k5", "percent"] {
        stage.press(&Msg::Sci(sci::Msg::Press(key.into())));
        stage.wait(1.0);
    }
    assert_eq!(stage.game.sci.expression, "15%");
    stage.send(Msg::Sci(sci::Msg::FieldKey("Enter".into())));
    let (path, body, _) = &stage.streams[&SCI];
    assert_eq!(path, "/api/rmhcalculator/compute");
    assert_eq!(body, r#"{"expression":"15%","model":"reasoner","angleMode":"rad"}"#);
    assert!(stage.html.contains("Working"));

    stage.piece(SCI, event(json!({ "type": "thinking", "text": "First.\n\nSecond" })));
    // A frame cut in two.
    let whole =
        "data: {\"type\":\"result\",\"data\":{\"result\":\"0.15\",\"exact\":\"3/20\",\"steps\":[\"a\",\"b\"]}}\n\n";
    stage.piece(SCI, Piece::Text(whole[..20].into()));
    assert!(!stage.html.contains("0.15"));
    stage.piece(SCI, Piece::Text(whole[20..].into()));
    stage.piece(SCI, event(json!({ "type": "done" })));
    stage.piece(SCI, Piece::End);
    assert!(stage.html.contains("0.15") && stage.html.contains("mfrac") && stage.html.contains("Show steps"));
    assert!(stage.html.contains("Done") && stage.html.contains("Second"));
    assert_eq!(stage.html.matches("rmhcalc-ledger__row").count(), 2, "both ledgers");
    stage.press(&Msg::Sci(sci::Msg::Steps));
    stage.press(&Msg::Sci(sci::Msg::Copy));
    stage.wait(0.0);
    assert_eq!(stage.copied.last().map(String::as_str), Some("0.15"));
    assert!(stage.html.contains("Copied to clipboard"));
    stage.wait(5_000.0);
    assert!(!stage.html.contains("Copied to clipboard"));

    stage.press(&Msg::Sci(sci::Msg::Press("clear".into())));
    stage.wait(1.0);
    assert_eq!(stage.game.sci.expression, "");
    stage.press(&Msg::Sci(sci::Msg::Pick(1)));
    stage.wait(1.0);
    assert_eq!(stage.game.sci.expression, "15%");
}

#[test]
fn a_refused_run_says_why_and_can_be_tried_again() {
    let mut stage = member(&[]);
    stage.press(&Msg::Sci(sci::Msg::Example(2)));
    stage.wait(1.0);
    stage.press(&Msg::Sci(sci::Msg::Press("equals".into())));
    stage.piece(SCI, Piece::Refused(kit::Answer { status: 429, text: r#"{"error":"Too many requests"}"#.into() }));
    assert!(stage.html.contains("Not computed") && stage.html.contains("Too many requests"));
    stage.press(&Msg::Sci(sci::Msg::Retry));
    stage.piece(SCI, event(json!({ "type": "error", "message": "The calculation failed." })));
    assert!(stage.html.contains("The calculation failed.") && stage.streams.is_empty());
    stage.press(&Msg::Sci(sci::Msg::Retry));
    stage.piece(SCI, event(json!({ "type": "result", "data": { "result": "", "error": "Divide by zero" } })));
    stage.piece(SCI, Piece::End);
    assert!(stage.html.contains("No answer") && stage.html.contains("Divide by zero"));
}

#[test]
fn a_graph_is_plotted_saved_opened_and_deleted() {
    let mut stage = member(&[]);
    stage.press(&Msg::Mode(Mode::Graphing));
    assert!(stage.answer(GRAPHS, 200, json!({ "graphs": [] })));
    assert!(stage.html.contains("No saved graphs yet"));
    stage.press(&Msg::Graph(graph::Msg::Plot));
    let (path, body, _) = &stage.streams[&GRAPH];
    assert_eq!(path, "/api/rmhcalculator/graph");
    assert_eq!(body, r#"{"functions":["sin(x)"],"model":"reasoner","angleMode":"rad"}"#);
    stage.piece(GRAPH, event(json!({ "type": "graph", "data": graph_data() })));
    stage.piece(GRAPH, Piece::End);
    assert!(stage.html.contains("rmhcalc-plot__svg") && stage.html.contains("A parabola."));
    assert!(stage.html.contains("x \u{2068}\u{2212}2\u{2069} to \u{2068}2\u{2069}"));
    stage.wait(5_000.0);
    assert!(!stage.html.contains("<mask"));
    stage.press(&Msg::Graph(graph::Msg::Points));
    assert!(stage.html.contains("rmhcalc-points__table"));

    stage.press(&Msg::Graph(graph::Msg::Save));
    stage.press(&Msg::DialogOk);
    let asked = stage.asked.iter().find(|a| a.path == GRAPHS && a.method == "POST").expect("a save");
    let sent = asked.sent();
    assert_eq!(sent["title"], "sin(x)");
    assert_eq!(sent["domainMin"], Value::Null);
    assert_eq!(sent["result"]["series"][0]["points"][3], json!([1, null]));
    let kept = sent["result"].clone();
    assert!(stage.answer(GRAPHS, 201, json!({ "id": "g1" })));
    let row = json!({ "id": "g1", "title": "sin(x)", "functions": ["sin(x)"], "domainMin": null, "domainMax": null, "updatedAt": "2026-12-30T00:00:00Z" });
    assert!(stage.answer(GRAPHS, 200, json!({ "graphs": [row.clone()] })));
    assert!(
        stage.html.contains("Graph saved") && stage.html.contains("Saved</span>") || stage.html.contains("data-saved")
    );

    stage.press(&Msg::Graph(graph::Msg::Open("g1".into())));
    let mut full = row;
    full["result"] = kept;
    assert!(stage.answer("/api/rmhcalculator/graphs/g1", 200, json!({ "graph": full })));
    assert!(stage.streams.is_empty(), "no model call");

    stage.press(&Msg::Graph(graph::Msg::Rename("g1".into())));
    stage.send(Msg::DialogValue("  ".into()));
    stage.press(&Msg::DialogOk);
    assert!(stage.html.contains("Enter a name"));
    stage.key("Escape");
    assert!(!stage.html.contains("aria-modal"));
    stage.press(&Msg::Graph(graph::Msg::Delete("g1".into())));
    stage.press(&Msg::DialogOk);
    assert!(stage.answer("/api/rmhcalculator/graphs/g1", 200, json!({ "ok": true })));
    assert!(stage.html.contains("Graph deleted"));
}

#[test]
fn a_bad_domain_sends_nothing_and_a_link_waits_for_plot() {
    let mut stage: Stage<App> = Stage::new(start(&[]).at("?tab=graph&f=x%5E2&min=-5&max=5"));
    assert_eq!(stage.game.mode, Mode::Graphing);
    assert!(stage.streams.is_empty() && stage.html.contains("shared with you"));
    stage.press(&Msg::Graph(graph::Msg::Copy));
    stage.wait(0.0);
    assert_eq!(
        stage.copied.last().map(String::as_str),
        Some("https://rmhstudios.com/rmhcalculator?tab=graph&f=x%5E2&min=-5&max=5")
    );
    stage.send(Msg::Graph(graph::Msg::XMax("-9".into())));
    stage.press(&Msg::Graph(graph::Msg::Plot));
    assert!(stage.streams.is_empty() && stage.html.contains("Enter a valid domain"));
    stage.send(Msg::Graph(graph::Msg::XMax("5".into())));
    stage.press(&Msg::Graph(graph::Msg::Plot));
    assert!(stage.streams[&GRAPH].1.ends_with(r#""domain":{"min":-5,"max":5}}"#));

    let bad: Stage<App> = Stage::new(start(&[]).at("?tab=graph&f=x&min=1"));
    assert!(bad.html.contains("could not be read"));
}

#[test]
fn a_notebook_computes_and_saves() {
    let mut stage = member(&[]);
    stage.press(&Msg::Mode(Mode::Notebook));
    assert!(stage.html.contains("$483.33") && stage.html.contains("152.4 cm"));
    assert!(stage.answer(NOTEBOOKS, 500, json!({ "error": "no" })));
    assert!(stage.html.contains("Could not load your notebooks"));
    stage.press(&Msg::Note(notebook::Msg::Retry));
    assert!(stage.answer(NOTEBOOKS, 200, json!({ "notebooks": [] })));
    stage.send(Msg::Note(notebook::Msg::Body("2 + 2\n1/0".into())));
    stage.send(Msg::Note(notebook::Msg::Caret("7".into())));
    stage.wait(600.0);
    assert!(
        stage.html.contains("Line 2") && stage.html.contains("Division by zero") && stage.html.contains("Not saved")
    );
    stage.press(&Msg::Note(notebook::Msg::Save));
    let sent = stage.asked.iter().find(|a| a.method == "POST").expect("a save").sent();
    assert_eq!(sent, json!({ "title": "Untitled notebook", "body": "2 + 2\n1/0" }));
    assert!(stage.answer(NOTEBOOKS, 201, json!({ "id": "n1" })));
    assert!(stage.html.contains("Notebook saved") && !stage.html.contains("Not saved"));
    stage.press(&Msg::Note(notebook::Msg::Delete));
    stage.press(&Msg::DialogOk);
    assert!(stage.answer("/api/calc-notebooks/n1", 200, json!({ "ok": true })));
    stage.wait(600.0);
    assert!(!stage.html.contains("Division by zero"));
}

#[test]
fn anything_pressed_in_any_order_draws() {
    let mut dice = 11;
    let mut seen = std::collections::BTreeSet::new();
    let mut stage = member(&[]);
    for _ in 0..1500 {
        let presses = stage.presses();
        let at = (mulberry32(&mut dice) * presses.len() as f64) as usize;
        stage.press_text(&presses[at]);
        match (mulberry32(&mut dice) * 6.0) as u32 {
            0 => {
                stage.piece(SCI, event(json!({ "type": "result", "data": { "result": "4" } })));
                stage.piece(SCI, Piece::End);
            }
            1 => {
                stage.piece(GRAPH, event(json!({ "type": "graph", "data": graph_data() })));
                stage.piece(GRAPH, Piece::End);
            }
            2 => drop(stage.answer(GRAPHS, 200, json!({ "graphs": [] }))),
            _ => stage.wait(200.0),
        }
        for (part, name) in
            [("rmhcalc-plot__svg", "plot"), ("rmhcalc-nb__body", "notebook"), ("rmhcalc-ledger__row", "ledger")]
        {
            if stage.html.contains(part) {
                seen.insert(name);
            }
        }
    }
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["ledger", "notebook", "plot"]);
}
