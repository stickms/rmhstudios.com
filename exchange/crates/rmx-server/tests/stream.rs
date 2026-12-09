//! WebSocket stream over a real socket: book snapshot then gap-free deltas, private channels behind stream
//! tokens, and slow consumers dropped instead of buffered.

mod common;

use std::time::Duration;

use common::*;
use futures_util::{SinkExt, StreamExt};
use rmx_core::{symbol_id, NewOrder, OrderType, Side, TimeInForce};
use rmx_server::exchange::Cmd;
use rmx_server::App;
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::Message;

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn serve(app: &App) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = app.router.clone();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    format!("ws://{addr}/exchange-ws/v1/stream")
}

async fn connect(url: &str) -> Ws {
    tokio_tungstenite::connect_async(url).await.unwrap().0
}

async fn send(ws: &mut Ws, v: Value) {
    ws.send(Message::Text(v.to_string().into())).await.unwrap();
}

/// Next JSON message, failing after 5 s.
async fn next(ws: &mut Ws) -> Value {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("message in time")
            .unwrap()
            .unwrap();
        if let Message::Text(t) = m {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

/// A client-side book: apply a snapshot, then batches (absolute level quantities, "0" removes).
#[derive(Default, Debug, PartialEq)]
struct LocalBook {
    bids: std::collections::BTreeMap<String, String>,
    asks: std::collections::BTreeMap<String, String>,
}

impl LocalBook {
    fn apply(&mut self, data: &Value) {
        for (side, map) in [("bids", &mut self.bids), ("asks", &mut self.asks)] {
            for l in data[side].as_array().unwrap() {
                let (px, q) = (
                    l[0].as_str().unwrap().to_string(),
                    l[1].as_str().unwrap().to_string(),
                );
                if q.trim_start_matches(['0', '.']).is_empty() {
                    map.remove(&px);
                } else {
                    map.insert(px, q);
                }
            }
        }
    }
    fn from(data: &Value) -> Self {
        let mut b = LocalBook::default();
        b.apply(data);
        b
    }
}

fn rmhc_order(account: u64, side: Side, px: i64, qty: i64) -> Cmd {
    Cmd::Submit {
        order: NewOrder {
            account,
            symbol: symbol_id("RMHC").unwrap(),
            side,
            ty: OrderType::Limit { price: px },
            qty,
            tif: TimeInForce::Gtc,
            post_only: false,
            client_order_id: None,
        },
        now: rmx_server::core::now_ms(),
    }
}

#[tokio::test]
async fn book_deltas_arrive_in_seq_order_after_the_snapshot() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;
    let maker = endow(&app, "maker", "RMHC", 1_000_000).await;
    app.state
        .actor
        .call(move |c| c.run(rmhc_order(maker, Side::Sell, 400, 10_000)))
        .await
        .unwrap()
        .unwrap();

    let mut ws = connect(&ws_url).await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["book:RMHC", "trades:RMHC"] }),
    )
    .await;
    let snap = next(&mut ws).await;
    assert_eq!(
        (snap["ch"].as_str(), snap["type"].as_str()),
        (Some("book:RMHC"), Some("snapshot"))
    );
    assert_eq!(snap["data"]["asks"], json!([["4.00", "1.0000"]]));
    let mut seq = snap["seq"].as_u64().unwrap();

    // 30 new levels from HTTP, plus a crossing buy that trades and removes a level.
    for k in 0..30 {
        let px = format!("4.{:02}", k + 1);
        let (s, _) = call(
            &app,
            "POST",
            "/v1/orders",
            Some("maker"),
            Some(order("RMHC", "sell", "limit", "0.1", Some(&px))),
        )
        .await;
        assert_eq!(s.as_u16(), 201);
    }
    let (s, _) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("buyer"),
        Some(order("RMHC", "buy", "limit", "1", Some("4.00"))),
    )
    .await;
    assert_eq!(s.as_u16(), 201);

    // Apply batches to the snapshot until it matches the book REST serves now; seq must rise by one each time.
    let mut local = LocalBook::from(&snap["data"]);
    let (_, rest) = call(&app, "GET", "/v1/markets/RMHC/book?depth=100", None, None).await;
    let want = LocalBook::from(&rest);
    let mut trades = 0;
    let mut batches = 0;
    while local != want || trades < 1 {
        let m = next(&mut ws).await;
        match m["ch"].as_str().unwrap() {
            "book:RMHC" => {
                assert_eq!(m["type"], "update");
                assert_eq!(
                    m["seq"].as_u64().unwrap(),
                    seq + 1,
                    "no gaps, no reordering: {m}"
                );
                seq += 1;
                batches += 1;
                local.apply(&m["data"]);
            }
            "trades:RMHC" => {
                assert_eq!(
                    (m["data"]["px"].as_str(), m["data"]["qty"].as_str()),
                    (Some("4.00"), Some("1.0000"))
                );
                trades += 1;
            }
            other => panic!("unexpected channel {other}"),
        }
    }
    assert!(
        (1..=31).contains(&batches),
        "{batches} batches for 31 changes"
    );
    let (_, book) = call(&app, "GET", "/v1/markets/RMHC/book", None, None).await;
    assert_eq!(book["asks"][0][0], "4.01", "the 4.00 level was taken");

    // Unsubscribe stops deltas; bad channels are refused.
    send(
        &mut ws,
        json!({ "op": "unsubscribe", "channels": ["book:RMHC", "trades:RMHC"] }),
    )
    .await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["book:NOPE", "candles:RMHC:2m"] }),
    )
    .await;
    assert_eq!(next(&mut ws).await["error"]["code"], "invalid_channel");
    assert_eq!(next(&mut ws).await["error"]["code"], "invalid_channel");
    call(
        &app,
        "POST",
        "/v1/orders",
        Some("maker"),
        Some(order("RMHC", "sell", "limit", "0.1", Some("5.00"))),
    )
    .await;
    // The ticker snapshot proves the subscriptions were registered before news is published.
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["news", "ticker:RMHC"] }),
    )
    .await;
    assert_eq!(next(&mut ws).await["type"], "snapshot");
    app.state
        .actor
        .call(|c| {
            c.publish_news(vec![rmx_server::driver::News {
                ts: 1,
                symbols: vec![],
                headline: "x".into(),
            }])
        })
        .await
        .unwrap();
    assert_eq!(
        next(&mut ws).await["ch"],
        "news",
        "no book delta arrived after unsubscribe"
    );
    app.stop(false).await;
}

#[tokio::test]
async fn private_channels_need_a_valid_stream_token() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;
    let mut ws = connect(&ws_url).await;
    let now_s = rmx_server::core::now_ms() / 1000;

    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["orders"] }),
    )
    .await;
    assert_eq!(next(&mut ws).await["error"]["code"], "unauthorized");

    let forged = rmx_server::token::mint("alice", "not-the-secret", now_s + 300, false);
    let expired = rmx_server::token::mint("alice", SECRET, now_s - 1, false);
    let (payload, mac) = rmx_server::token::mint("alice", SECRET, now_s + 300, false)
        .split_once('.')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap();
    let swapped = format!(
        "{}.{mac}",
        rmx_server::token::mint("mallory", SECRET, now_s + 300, false)
            .split('.')
            .next()
            .unwrap()
    );
    for bad in [
        forged.as_str(),
        expired.as_str(),
        swapped.as_str(),
        "garbage",
        "",
    ] {
        send(&mut ws, json!({ "op": "auth", "token": bad })).await;
        assert_eq!(
            next(&mut ws).await["error"]["code"],
            "unauthorized",
            "{bad}"
        );
        send(&mut ws, json!({ "op": "subscribe", "channels": ["fills"] })).await;
        assert_eq!(next(&mut ws).await["error"]["code"], "unauthorized");
    }

    send(
        &mut ws,
        json!({ "op": "auth", "token": format!("{payload}.{mac}") }),
    )
    .await;
    assert_eq!(next(&mut ws).await, json!({ "type": "auth", "ok": true }));
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["orders", "account"] }),
    )
    .await;
    let snap = next(&mut ws).await;
    assert_eq!(
        (
            snap["ch"].as_str(),
            snap["type"].as_str(),
            snap["data"]["cash"].as_str()
        ),
        (Some("account"), Some("snapshot"), Some("100000.00"))
    );

    // Someone else's order never shows up; alice's does.
    call(
        &app,
        "POST",
        "/v1/orders",
        Some("bob"),
        Some(order("RMHC", "buy", "limit", "1", Some("1.00"))),
    )
    .await;
    let (_, o) = call(
        &app,
        "POST",
        "/v1/orders",
        Some("alice"),
        Some(order("RMHC", "buy", "limit", "1", Some("1.00"))),
    )
    .await;
    let mut got_order = false;
    for _ in 0..2 {
        let m = next(&mut ws).await;
        match m["ch"].as_str().unwrap() {
            "orders" => {
                assert_eq!(m["data"]["id"], o["id"]);
                got_order = true;
            }
            "account" => assert_eq!(
                m["data"]["reserved"], "1.01",
                "1.00 notional + 0.01 max fee held"
            ),
            other => panic!("{other}"),
        }
    }
    assert!(got_order);
    app.stop(false).await;
}

#[tokio::test]
async fn a_slow_consumer_is_disconnected_not_buffered() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;
    let maker = endow(&app, "maker", "RMHC", 100_000_000).await;

    let buyer = endow(&app, "buyer", "RMHC", 0).await;

    let mut slow = connect(&ws_url).await;
    let mut fast = connect(&ws_url).await;
    for ws in [&mut slow, &mut fast] {
        // Trades go out immediately (no conflation), so they can flood; the ticker snapshot syncs us.
        send(
            ws,
            json!({ "op": "subscribe", "channels": ["trades:RMHC", "ticker:RMHC"] }),
        )
        .await;
    }
    assert_eq!(next(&mut fast).await["type"], "snapshot");
    // The fast client drains concurrently; the slow one never reads.
    let reader = tokio::spawn(async move {
        let mut n = 0u64;
        while let Some(Ok(m)) = fast.next().await {
            if let Message::Text(t) = m {
                if t.contains("\"trades:RMHC\"") {
                    n += 1;
                    if n == 20_000 {
                        return (n, fast);
                    }
                }
            }
        }
        panic!("fast consumer was disconnected after {n}");
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        app.state.actor.call(|c| c.hub.conn_count()).await.unwrap(),
        2
    );

    // 20,000 trades = 20,000 immediate messages, far past the 512-message outbox plus socket buffers.
    for _ in 0..20 {
        app.state
            .actor
            .call(move |c| {
                for _ in 0..1000 {
                    c.run(rmhc_order(maker, Side::Sell, 100, 1)).unwrap();
                    c.run(rmhc_order(buyer, Side::Buy, 100, 1)).unwrap();
                }
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (n, _fast) = tokio::time::timeout(Duration::from_secs(20), reader)
        .await
        .expect("fast consumer keeps up")
        .unwrap();
    assert_eq!(n, 20_000);
    assert_eq!(
        app.state.actor.call(|c| c.hub.conn_count()).await.unwrap(),
        1,
        "only the slow one was dropped"
    );

    // The slow client, once it reads, finds a bounded backlog ending in a slow_consumer close.
    let mut backlog = 0;
    let close = loop {
        match tokio::time::timeout(Duration::from_secs(5), slow.next())
            .await
            .expect("closed in time")
        {
            Some(Ok(Message::Text(_))) => backlog += 1,
            Some(Ok(Message::Close(f))) => break f,
            Some(Ok(_)) => {}
            other => panic!("expected a close frame, got {other:?} after {backlog} messages"),
        }
    };
    let f = close.expect("close frame with a reason");
    assert_eq!(
        (u16::from(f.code), f.reason.as_str()),
        (4001, "slow_consumer")
    );
    assert!(
        backlog < 20_000,
        "the server stopped sending instead of buffering everything ({backlog})"
    );
    app.stop(false).await;
}

async fn colo_conn(ws_url: &str, user: &str, colo: bool) -> Ws {
    let mut ws = connect(ws_url).await;
    let t = rmx_server::token::mint(user, SECRET, rmx_server::core::now_ms() / 1000 + 300, colo);
    send(&mut ws, json!({ "op": "auth", "token": t })).await;
    assert_eq!(next(&mut ws).await, json!({ "type": "auth", "ok": true }));
    ws
}

#[tokio::test]
async fn colocated_order_entry_acks_and_trades() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;
    endow(&app, "colo_seller", "RMHC", 100_000).await;
    let mut ws = colo_conn(&ws_url, "colo_buyer", true).await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["fills", "book:RMHC"] }),
    )
    .await;
    assert_eq!(next(&mut ws).await["type"], "snapshot");

    send(
        &mut ws,
        json!({ "op": "order", "id": 1, "data": order("RMHC", "buy", "limit", "2", Some("3.00")) }),
    )
    .await;
    let mut ack = None;
    let mut delta = false;
    while ack.is_none() || !delta {
        let m = next(&mut ws).await;
        if m["op"] == "ack" {
            ack = Some(m);
        } else if m["ch"] == "book:RMHC" {
            assert_eq!(
                m["data"],
                json!({ "bids": [["3.00", "2.0000"]], "asks": [] })
            );
            delta = true;
        }
    }
    let ack = ack.unwrap();
    assert_eq!(
        (ack["id"].as_i64(), ack["data"]["status"].as_str()),
        (Some(1), Some("open"))
    );
    let (_, book) = call(&app, "GET", "/v1/markets/RMHC/book", None, None).await;
    assert_eq!(
        book["bids"],
        json!([["3.00", "2.0000"]]),
        "the colo order is on the book"
    );

    // A REST seller hits it; the colo connection gets its fill; fees as REST (0.15% taker for the seller).
    call(
        &app,
        "POST",
        "/v1/orders",
        Some("colo_seller"),
        Some(order("RMHC", "sell", "market", "1", None)),
    )
    .await;
    loop {
        let m = next(&mut ws).await;
        if m["ch"] == "fills" {
            assert_eq!(
                (m["data"]["liquidity"].as_str(), m["data"]["fee"].as_str()),
                (Some("maker"), Some("0.01"))
            );
            break;
        }
    }

    // Validation errors come back as rejects with the REST codes; cancel and cancel_all ack.
    send(&mut ws, json!({ "op": "order", "id": "x", "data": order("RMHC", "buy", "limit", "1", Some("3.001")) })).await;
    let r = loop {
        let m = next(&mut ws).await;
        if m["op"] == "reject" {
            break m;
        }
    };
    assert_eq!(
        (r["id"].as_str(), r["data"]["error"]["code"].as_str()),
        (Some("x"), Some("invalid_price"))
    );
    let oid = ack["data"]["id"].clone();
    send(
        &mut ws,
        json!({ "op": "cancel", "id": 2, "data": { "orderId": oid } }),
    )
    .await;
    let c = loop {
        let m = next(&mut ws).await;
        if m["op"].is_string() {
            break m;
        }
    };
    assert_eq!(
        (
            c["op"].as_str(),
            c["data"]["status"].as_str(),
            c["data"]["filledQty"].as_str()
        ),
        (Some("ack"), Some("cancelled"), Some("1.0000"))
    );
    send(&mut ws, json!({ "op": "cancel_all", "id": 3, "data": {} })).await;
    let c = loop {
        let m = next(&mut ws).await;
        if m["op"].is_string() {
            break m;
        }
    };
    assert_eq!(c["data"], json!({ "cancelled": 0 }));

    // Rate limit: burst 20, then rate_limited.
    let mut limited = 0;
    for i in 0..30 {
        send(
            &mut ws,
            json!({ "op": "cancel_all", "id": 100 + i, "data": { "symbol": "RMHC" } }),
        )
        .await;
    }
    for _ in 0..30 {
        let m = loop {
            let m = next(&mut ws).await;
            if m["op"].is_string() {
                break m;
            }
        };
        if m["op"] == "reject" {
            assert_eq!(m["data"]["error"]["code"], "rate_limited");
            limited += 1;
        }
    }
    // 4 tokens went on the ops above, so ~16 of the burst are left (plus a little refill): 30 - acks rejected.
    let acks = 30 - limited;
    assert!(
        (16..=20).contains(&acks),
        "burst 20 minus 4 used, plus refill: {acks} acked, {limited} limited"
    );
    app.stop(false).await;
}

#[tokio::test]
async fn order_entry_needs_a_genuine_colo_claim() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;

    // Not authenticated at all.
    let mut ws = connect(&ws_url).await;
    send(
        &mut ws,
        json!({ "op": "order", "id": 1, "data": order("RMHC", "buy", "limit", "1", Some("1.00")) }),
    )
    .await;
    let r = next(&mut ws).await;
    assert_eq!(
        (r["op"].as_str(), r["data"]["error"]["code"].as_str()),
        (Some("reject"), Some("unauthorized"))
    );

    // A valid token without colo (both the new format and the original one without the field).
    let old = rmx_server::token::sign_payload(
        &format!(
            r#"{{"userId":"plain","exp":{}}}"#,
            rmx_server::core::now_ms() / 1000 + 300
        ),
        SECRET,
    );
    for token in [
        rmx_server::token::mint(
            "plain",
            SECRET,
            rmx_server::core::now_ms() / 1000 + 300,
            false,
        ),
        old,
    ] {
        let mut ws = connect(&ws_url).await;
        send(&mut ws, json!({ "op": "auth", "token": token })).await;
        assert_eq!(next(&mut ws).await["ok"], true);
        for op in ["order", "cancel", "cancel_all"] {
            send(&mut ws, json!({ "op": op, "id": 7, "data": order("RMHC", "buy", "limit", "1", Some("1.00")) })).await;
            let r = next(&mut ws).await;
            assert_eq!(
                (
                    r["op"].as_str(),
                    r["id"].as_i64(),
                    r["data"]["error"]["code"].as_str()
                ),
                (Some("reject"), Some(7), Some("colo_not_entitled"))
            );
        }
    }

    // A forged colo claim: a real non-colo MAC on a payload that says colo, and a colo token signed with the wrong key.
    let exp = rmx_server::core::now_ms() / 1000 + 300;
    let real = rmx_server::token::mint("mallory", SECRET, exp, false);
    let mac = real.split('.').nth(1).unwrap();
    let colo_payload = rmx_server::token::mint("mallory", SECRET, exp, true);
    let forged = format!("{}.{mac}", colo_payload.split('.').next().unwrap());
    for bad in [
        forged,
        rmx_server::token::mint("mallory", "guess", exp, true),
    ] {
        let mut ws = connect(&ws_url).await;
        send(&mut ws, json!({ "op": "auth", "token": bad })).await;
        assert_eq!(next(&mut ws).await["error"]["code"], "unauthorized");
        send(&mut ws, json!({ "op": "order", "id": 9, "data": order("RMHC", "buy", "limit", "1", Some("1.00")) })).await;
        assert_eq!(next(&mut ws).await["data"]["error"]["code"], "unauthorized");
    }
    // A genuine colo token stops working at its exp, even on an open connection.
    let mut ws = connect(&ws_url).await;
    let exp = rmx_server::core::now_ms() / 1000 + 2;
    send(
        &mut ws,
        json!({ "op": "auth", "token": rmx_server::token::mint("shortlived", SECRET, exp, true) }),
    )
    .await;
    assert_eq!(next(&mut ws).await["ok"], true);
    tokio::time::sleep(Duration::from_millis(
        (exp * 1000 - rmx_server::core::now_ms()).max(0) as u64 + 50,
    ))
    .await;
    send(&mut ws, json!({ "op": "cancel_all", "id": 1, "data": {} })).await;
    let r = next(&mut ws).await;
    assert_eq!(
        (r["op"].as_str(), r["data"]["error"]["code"].as_str()),
        (Some("reject"), Some("unauthorized"))
    );

    let (_, book) = call(&app, "GET", "/v1/markets/RMHC/book", None, None).await;
    assert_eq!(book["bids"], json!([]), "no rejected op reached the book");
    app.stop(false).await;
}

#[tokio::test]
async fn a_burst_inside_one_window_arrives_as_one_merged_batch() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;
    let maker = endow(&app, "maker", "RMHC", 1_000_000).await;
    let buyer = endow(&app, "buyer", "RMHC", 0).await;
    let first = app
        .state
        .actor
        .call(move |c| c.run(rmhc_order(maker, Side::Sell, 500, 10_000)))
        .await
        .unwrap()
        .unwrap()
        .unwrap();

    let mut ws = connect(&ws_url).await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["book:RMHC"] }),
    )
    .await;
    let snap = next(&mut ws).await;
    let seq = snap["seq"].as_u64().unwrap();
    let mut local = LocalBook::from(&snap["data"]);

    // One engine-thread job (so inside one 50 ms window): new levels on both sides, the same level touched
    // three times, a level added then cancelled, a level taken by a trade, a partial fill.
    let deltas = app
        .state
        .actor
        .call(move |c| {
            let id = |r: Result<Option<u64>, _>| r.unwrap().unwrap();
            c.run(rmhc_order(maker, Side::Sell, 510, 5_000)).unwrap();
            c.run(rmhc_order(maker, Side::Sell, 510, 5_000)).unwrap();
            let gone = id(c.run(rmhc_order(maker, Side::Sell, 520, 1_000)));
            c.run(Cmd::Cancel {
                account: maker,
                order_id: gone,
                now: rmx_server::core::now_ms(),
            })
            .unwrap();
            c.run(rmhc_order(buyer, Side::Buy, 400, 2_000)).unwrap();
            c.run(rmhc_order(buyer, Side::Buy, 400, 3_000)).unwrap();
            c.run(rmhc_order(buyer, Side::Buy, 500, 10_000)).unwrap(); // takes the whole 5.00 level
            c.run(rmhc_order(buyer, Side::Buy, 510, 2_500)).unwrap(); // partial at 5.10
            let _ = first;
        })
        .await;
    deltas.unwrap();

    let m = next(&mut ws).await;
    assert_eq!(
        (m["ch"].as_str(), m["seq"].as_u64()),
        (Some("book:RMHC"), Some(seq + 1)),
        "one batch, next seq"
    );
    // Merged per level: each touched level once, with its final quantity.
    assert_eq!(
        m["data"]["asks"],
        json!([["5.00", "0.0000"], ["5.10", "0.7500"], ["5.20", "0.0000"]])
    );
    assert_eq!(m["data"]["bids"], json!([["4.00", "0.5000"]]));
    // Net result equals applying the changes one by one: the engine's own book.
    local.apply(&m["data"]);
    let (_, rest) = call(&app, "GET", "/v1/markets/RMHC/book", None, None).await;
    assert_eq!(local, LocalBook::from(&rest));
    // Nothing else follows for that burst.
    assert!(
        tokio::time::timeout(Duration::from_millis(300), ws.next())
            .await
            .is_err(),
        "no second batch"
    );
    app.stop(false).await;
}

async fn connect_from(url: &str, xff: &str) -> Result<Ws, u16> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut req = url.into_client_request().unwrap();
    req.headers_mut()
        .insert("X-Forwarded-For", xff.parse().unwrap());
    match tokio_tungstenite::connect_async(req).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(res)) => Err(res.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}

/// Review S5: per-address and total socket caps, keyed on the address Apache appends to X-Forwarded-For.
#[tokio::test]
async fn caps_sockets_per_address_and_in_total() {
    let Some(db) = fresh_db().await else { return };
    let limits = rmx_server::ws::WsLimits {
        max_total: 3,
        max_per_ip: 2,
        idle_ms: 60_000,
        ..Default::default()
    };
    let app = start_with(&db, limits).await;
    let url = serve(&app).await;
    // The client's own XFF entries come first; only the last one (Apache's) counts.
    let a1 = connect_from(&url, "6.6.6.6, 10.0.0.1").await.unwrap();
    let _a2 = connect_from(&url, "7.7.7.7, 10.0.0.1").await.unwrap();
    assert_eq!(
        connect_from(&url, "8.8.8.8, 10.0.0.1").await.err(),
        Some(429)
    );
    // Another address still gets in, up to the total.
    let _b1 = connect_from(&url, "10.0.0.2").await.unwrap();
    assert_eq!(connect_from(&url, "10.0.0.3").await.err(), Some(429));
    // A closed socket gives its slot back.
    drop(a1);
    let mut again = None;
    for _ in 0..50 {
        if let Ok(ws) = connect_from(&url, "10.0.0.1").await {
            again = Some(ws);
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(again.is_some(), "the slot was not released");
    app.stop(false).await;
}

/// Review S5: a socket with no subscriptions that sends nothing is closed; a subscribed one stays.
#[tokio::test]
async fn closes_idle_sockets_with_no_subscriptions() {
    let Some(db) = fresh_db().await else { return };
    let limits = rmx_server::ws::WsLimits {
        idle_ms: 300,
        ..Default::default()
    };
    let app = start_with(&db, limits).await;
    let url = serve(&app).await;
    let mut idle = connect(&url).await;
    let mut busy = connect(&url).await;
    send(
        &mut busy,
        json!({ "op": "subscribe", "channels": ["news"] }),
    )
    .await;
    let m = next(&mut idle).await;
    assert_eq!(m["error"]["code"], "idle_timeout", "{m}");
    let end = tokio::time::timeout(Duration::from_secs(5), idle.next())
        .await
        .expect("closed in time");
    assert!(
        matches!(end, None | Some(Err(_)) | Some(Ok(Message::Close(_)))),
        "{end:?}"
    );
    // The subscribed socket is still served after the idle window.
    tokio::time::sleep(Duration::from_millis(600)).await;
    send(
        &mut busy,
        json!({ "op": "subscribe", "channels": ["ticker:RMHC"] }),
    )
    .await;
    let m = next(&mut busy).await;
    assert!(m.get("error").is_none(), "{m}");
    app.stop(false).await;
}

/// A repeated subscribe builds no second snapshot, and unsubscribing from a channel never subscribed frees no slot.
#[tokio::test]
async fn a_repeated_subscribe_sends_one_snapshot() {
    let Some(db) = fresh_db().await else { return };
    let app = start(&db).await;
    let url = serve(&app).await;
    let mut ws = connect(&url).await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["book:RMHC", "book:RMHC", "book:RMHC"] }),
    )
    .await;
    let (mut snaps, mut dupes) = (0, 0);
    for _ in 0..3 {
        let m = next(&mut ws).await;
        if m["type"] == "snapshot" {
            assert_eq!(m["ch"], "book:RMHC");
            snaps += 1;
        } else {
            assert_eq!(m["error"]["code"], "already_subscribed", "{m}");
            dupes += 1;
        }
    }
    assert_eq!((snaps, dupes), (1, 2));
    // Unsubscribing from something this socket never had changes nothing: book:RMHC is still held.
    send(
        &mut ws,
        json!({ "op": "unsubscribe", "channels": ["book:PEAR"] }),
    )
    .await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["book:RMHC"] }),
    )
    .await;
    assert_eq!(next(&mut ws).await["error"]["code"], "already_subscribed");
    // A real unsubscribe, then a subscribe, gets a fresh snapshot.
    send(
        &mut ws,
        json!({ "op": "unsubscribe", "channels": ["book:RMHC"] }),
    )
    .await;
    send(
        &mut ws,
        json!({ "op": "subscribe", "channels": ["book:RMHC"] }),
    )
    .await;
    let m = next(&mut ws).await;
    assert_eq!(
        (m["ch"].as_str(), m["type"].as_str()),
        (Some("book:RMHC"), Some("snapshot"))
    );
    app.stop(false).await;
}

/// Subscription ops are metered per connection: an oversized message is refused, and a client that keeps sending
/// past the burst is told so and closed with 4003.
#[tokio::test]
async fn a_subscription_flood_is_cut_off() {
    let Some(db) = fresh_db().await else { return };
    let app = start(&db).await;
    let url = serve(&app).await;
    let mut ws = connect(&url).await;
    let too_many = vec!["news"; rmx_server::ws::MAX_CHANNELS + 1];
    send(&mut ws, json!({ "op": "subscribe", "channels": too_many })).await;
    assert_eq!(next(&mut ws).await["error"]["code"], "invalid_request");
    // 100 entries a message: the third goes past the burst (240) before any refill to speak of.
    let hundred = vec!["news"; 100];
    for _ in 0..3 {
        send(&mut ws, json!({ "op": "subscribe", "channels": hundred })).await;
    }
    let mut last = Value::Null;
    let close = loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .expect("closed in time")
        {
            Some(Ok(Message::Text(t))) => last = serde_json::from_str(&t).unwrap(),
            Some(Ok(Message::Close(f))) => break f,
            Some(Ok(_)) => {}
            other => panic!("expected a close frame, got {other:?}"),
        }
    };
    assert_eq!(last["error"]["code"], "rate_limited", "{last}");
    let f = close.expect("close frame with a reason");
    assert_eq!(
        (u16::from(f.code), f.reason.as_str()),
        (rmx_server::ws::RATE_CLOSE_CODE, "rate_limited")
    );
    // The server still serves everyone else.
    let mut other = connect(&url).await;
    send(
        &mut other,
        json!({ "op": "subscribe", "channels": ["ticker:RMHC"] }),
    )
    .await;
    assert_eq!(next(&mut other).await["type"], "snapshot");
    app.stop(false).await;
}
