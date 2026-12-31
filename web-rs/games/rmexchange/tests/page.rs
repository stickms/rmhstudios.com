//! The app without a browser: what a press sends, what is refused and what is sent once.

use std::path::Path;

use kit::cx::User;
use kit::headless::{Stage, cover};
use kit::{Sock, Start};
use rmexchange::app::{App, Menu, Msg, Page, TradeRef};
use rmexchange::engine::types::Side;
use serde_json::{Value, json};

const API: &str = "/api/v1/exchange";

fn path(rest: &str) -> String {
    [API, rest].concat()
}

fn account() -> Value {
    json!({
        "cash": "1000.00", "reserved": "0.00", "equity": "2800.00", "feeTier": 0, "volume30d": "0.00",
        "nextTierAt": "1000000.00", "season": { "id": "3", "startsAt": 0, "endsAt": 1 },
        "available": "500.00", "shortValue": "0.00", "marginStatus": "none", "marginUsed": "0.00",
        "positions": [{ "symbol": "PEAR", "qty": "10", "avgPx": "170.00", "last": "180.00", "unrealizedPnl": "100.00" }]
    })
}

fn markets() -> Value {
    json!([{ "symbol": "PEAR", "name": "Pear", "kind": "stock", "sector": "tech", "tickSize": "0.01",
             "qtyDecimals": 0, "status": "open", "nextChange": null }])
}

fn order(id: &str, status: &str) -> Value {
    json!({ "id": id, "symbol": "PEAR", "side": "buy", "type": "limit", "price": "150.00", "qty": "5",
            "tif": "gtc", "status": status, "createdAt": 1 })
}

fn frame(stage: &mut Stage<App>, message: Value) {
    stage.sock(Sock::Frames(vec![message.to_string()]));
}

/// A member on a live screen: a ticker, a position, an open order and a book.
fn live() -> Stage<App> {
    let user = User { id: "u1".into(), ..User::default() };
    let mut stage = Stage::<App>::new(Start::with(Some(user), &[]));
    assert!(stage.answer(&path("/markets"), 200, markets()));
    stage.sock(Sock::Open);
    assert!(stage.answer(&path("/account"), 200, account()));
    assert!(stage.answer(&path("/orders?status=open"), 200, json!([order("11", "open")])));
    frame(
        &mut stage,
        json!({ "ch": "ticker:PEAR", "type": "snapshot", "seq": 1,
                "data": { "symbol": "PEAR", "last": "180.00", "bid": "179.98", "ask": "180.02" } }),
    );
    frame(
        &mut stage,
        json!({ "ch": "book:PEAR", "type": "snapshot", "seq": 5,
                "data": { "bids": [["179.98", "10"]], "asks": [["180.02", "12"]] } }),
    );
    stage
}

fn sent(stage: &Stage<App>, method: &str, to: &str) -> usize {
    stage.asked.iter().filter(|a| a.method == method && a.path == path(to)).count()
}

#[test]
fn the_cover_is_what_the_app_draws() {
    cover::<App>(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/cover.html")));
}

#[test]
fn an_order_is_checked_and_sent_once() {
    let mut stage = live();
    stage.send(Msg::Submit);
    assert_eq!(sent(&stage, "POST", "/orders"), 0, "no quantity");
    for bad in ["1.5", "0", "-1", "x"] {
        stage.send(Msg::Qty(bad.into()));
        stage.send(Msg::Submit);
    }
    stage.send(Msg::Qty("3".into()));
    stage.send(Msg::Price("180.001".into()));
    stage.send(Msg::Submit);
    assert_eq!(sent(&stage, "POST", "/orders"), 0, "off the tick");
    stage.send(Msg::Price(String::new()));
    stage.send(Msg::PostOnly);
    stage.send(Msg::Submit);
    assert_eq!(sent(&stage, "POST", "/orders"), 0, "post-only that would cross");
    stage.send(Msg::PostOnly);
    // A sell past the holding and the free cash.
    stage.send(Msg::Side(Side::Sell));
    stage.send(Msg::Qty("500".into()));
    stage.send(Msg::Submit);
    assert_eq!(sent(&stage, "POST", "/orders"), 0, "no margin");
    assert!(stage.html.contains("data-rmx-short-preview"));
    stage.send(Msg::Side(Side::Buy));
    stage.send(Msg::Qty("3".into()));
    stage.send(Msg::Submit);
    stage.send(Msg::Submit);
    stage.key("Enter");
    assert_eq!(sent(&stage, "POST", "/orders"), 1);
    let body = &stage.asked.iter().find(|a| a.method == "POST" && a.path == path("/orders")).unwrap().body;
    assert_eq!(
        body.as_deref(),
        Some(r#"{"symbol":"PEAR","side":"buy","type":"limit","qty":"3","price":"180.02","tif":"gtc"}"#)
    );
    assert!(stage.answer(&path("/orders"), 429, json!({ "error": { "code": "rate_limited" } })));
    assert!(stage.html.contains("Too many requests"));
    stage.send(Msg::Submit);
    assert_eq!(sent(&stage, "POST", "/orders"), 1, "a new press after the answer");
}

#[test]
fn close_cancel_and_cancel_all_are_sent_once() {
    let mut stage = live();
    stage.send(Msg::Close("PEAR".into()));
    stage.send(Msg::Close("PEAR".into()));
    assert_eq!(sent(&stage, "POST", "/orders"), 1);
    assert!(stage.answer(&path("/orders"), 200, order("12", "filled")));
    stage.send(Msg::Close("PEAR".into()));
    assert_eq!(sent(&stage, "POST", "/orders"), 0, "held until the account is read again");
    frame(&mut stage, json!({ "ch": "account", "type": "update", "seq": 2, "data": {} }));
    stage.wait(500.0);
    assert!(stage.answer(&path("/account"), 200, account()));
    stage.send(Msg::Close("PEAR".into()));
    assert_eq!(sent(&stage, "POST", "/orders"), 1);

    stage.send(Msg::Cancel("11".into()));
    stage.send(Msg::Cancel("11".into()));
    assert_eq!(sent(&stage, "DELETE", "/orders/11"), 1);
    stage.send(Msg::Cancel("404".into()));
    assert_eq!(sent(&stage, "DELETE", "/orders/404"), 0, "no such order");

    stage.key("Escape");
    assert!(stage.html.contains("Keep them"));
    assert_eq!(sent(&stage, "DELETE", "/orders?symbol=PEAR"), 0, "it asks first");
    stage.send(Msg::ConfirmYes);
    stage.send(Msg::ConfirmYes);
    stage.key("Escape");
    stage.send(Msg::ConfirmYes);
    assert_eq!(sent(&stage, "DELETE", "/orders?symbol=PEAR"), 1);
}

#[test]
fn a_trade_is_posted_once() {
    let mut stage = live();
    let target = TradeRef { symbol: "PEAR".into(), order: None };
    let card = json!({ "id": "", "symbol": "PEAR", "name": "Pear", "status": "open", "qty": "10", "entryPx": "170.00",
                       "exitPx": "180.00", "entryAt": 1, "exitAt": 9000000, "pnlBp": 588, "pnl": "100.00",
                       "season": "3", "chart": { "interval": "1m", "points": [[1, 17000], [2, 18000]] },
                       "author": { "name": "A", "handle": "a", "image": null } });
    stage.send(Msg::Share(target.clone()));
    assert!(stage.answer("/api/rmexchange/share/preview?kind=open&symbol=PEAR", 200, card.clone()));
    stage.send(Msg::Post);
    stage.send(Msg::Post);
    stage.send(Msg::ShareClose);
    stage.send(Msg::Share(target));
    assert!(stage.answer("/api/rmexchange/share/preview?kind=open&symbol=PEAR", 200, card));
    stage.send(Msg::Post);
    assert_eq!(stage.asked.iter().filter(|a| a.path == "/api/rmharks").count(), 1);
}

#[test]
fn the_stream_is_followed_and_dialled_again() {
    let mut stage = live();
    // A gap in the book asks for it anew.
    stage.written.clear();
    frame(&mut stage, json!({ "ch": "book:PEAR", "type": "update", "seq": 9, "data": { "bids": [], "asks": [] } }));
    stage.wait(1.0);
    assert_eq!(
        stage.written,
        [r#"{"op":"unsubscribe","channels":["book:PEAR"]}"#, r#"{"op":"subscribe","channels":["book:PEAR"]}"#]
    );
    stage.sock(Sock::Closed);
    assert!(!stage.html.contains("Exchange offline"), "a grace period first");
    stage.wait(600.0);
    assert!(stage.socket.is_some());
    stage.sock(Sock::Closed);
    stage.wait(3_000.0);
    assert!(stage.html.contains("Exchange offline"));
}

#[test]
fn a_visitor_sees_the_markets_and_every_page() {
    let mut stage = Stage::<App>::new(Start::with(None, &[("rmexchange.chartInterval", "10T")]));
    assert!(stage.answer(&path("/markets"), 503, json!({})));
    assert!(stage.html.contains("Exchange offline"));
    stage.wait(15_000.0);
    assert!(stage.answer(&path("/markets"), 200, markets()));
    stage.sock(Sock::Open);
    stage.answer(&path("/account"), 401, json!({ "error": { "code": "unauthorized" } }));
    assert!(stage.html.contains("No positions yet"));
    assert!(stage.asked.iter().any(|a| a.path == path("/markets/PEAR/trades?limit=1000")));
    let mut moves = 0;
    for page in Page::ALL {
        stage.address = None;
        stage.send(Msg::Nav(page));
        moves += usize::from(stage.address.is_some());
        assert!(stage.html.contains("aria-current=\"page\""));
    }
    assert_eq!(moves, 4, "the screen it began on is no move");
}

/// Presses anything the screen offers, in any order.
#[test]
fn anything_may_be_pressed() {
    let mut stage = live();
    let mut seed = 7u64;
    for i in 0..3000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        let presses = stage.presses();
        assert!(!presses.is_empty());
        let at = (seed >> 33) as usize % presses.len();
        stage.press_text(&presses[at]);
        match i % 11 {
            0 => stage.key(["b", "s", "Escape", "Enter", "Delete"][(seed >> 7) as usize % 5]),
            1 => stage.send(Msg::Qty(["", "3", "0.5", "999999"][(seed >> 9) as usize % 4].into())),
            2 => stage.send(Msg::Menu(Some(Menu::Indicators))),
            _ => {}
        }
        // No two writes of a kind are ever under way at once.
        let mut writes: Vec<_> =
            stage.asked.iter().filter(|a| a.method != "GET" && !a.path.ends_with("stream-token")).collect();
        let had = writes.len();
        writes.sort_by(|a, b| (&a.path, &a.body).cmp(&(&b.path, &b.body)));
        writes.dedup_by(|a, b| a.path == b.path && a.body == b.body && a.method == "DELETE");
        assert_eq!(had, writes.len(), "press {i}");
    }
}
