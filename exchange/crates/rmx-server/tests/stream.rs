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

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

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
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("message in time").unwrap().unwrap();
        if let Message::Text(t) = m {
            return serde_json::from_str(&t).unwrap();
        }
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
    app.state.actor.call(move |c| c.run(rmhc_order(maker, Side::Sell, 400, 10_000))).await.unwrap().unwrap();

    let mut ws = connect(&ws_url).await;
    send(&mut ws, json!({ "op": "subscribe", "channels": ["book:RMHC", "trades:RMHC"] })).await;
    let snap = next(&mut ws).await;
    assert_eq!((snap["ch"].as_str(), snap["type"].as_str()), (Some("book:RMHC"), Some("snapshot")));
    assert_eq!(snap["data"]["asks"], json!([["4.00", "1.0000"]]));
    let mut seq = snap["seq"].as_u64().unwrap();

    // 30 new levels from HTTP, plus a crossing buy that trades and removes a level.
    for k in 0..30 {
        let px = format!("4.{:02}", k + 1);
        let (s, _) = call(&app, "POST", "/v1/orders", Some("maker"), Some(order("RMHC", "sell", "limit", "0.1", Some(&px)))).await;
        assert_eq!(s.as_u16(), 201);
    }
    let (s, _) = call(&app, "POST", "/v1/orders", Some("buyer"), Some(order("RMHC", "buy", "limit", "1", Some("4.00")))).await;
    assert_eq!(s.as_u16(), 201);

    let mut deltas = 0;
    let mut trades = 0;
    while deltas < 31 || trades < 1 {
        let m = next(&mut ws).await;
        match m["ch"].as_str().unwrap() {
            "book:RMHC" => {
                assert_eq!(m["type"], "update");
                assert_eq!(m["seq"].as_u64().unwrap(), seq + 1, "no gaps, no reordering: {m}");
                seq += 1;
                deltas += 1;
            }
            "trades:RMHC" => {
                assert_eq!((m["data"]["px"].as_str(), m["data"]["qty"].as_str()), (Some("4.00"), Some("1.0000")));
                trades += 1;
            }
            other => panic!("unexpected channel {other}"),
        }
    }
    // The last delta removed the 4.00 level.
    let (_, book) = call(&app, "GET", "/v1/markets/RMHC/book", None, None).await;
    assert_eq!(book["seq"].as_u64().unwrap(), seq);
    assert_eq!(book["asks"][0][0], "4.01");

    // Unsubscribe stops deltas; bad channels are refused.
    send(&mut ws, json!({ "op": "unsubscribe", "channels": ["book:RMHC", "trades:RMHC"] })).await;
    send(&mut ws, json!({ "op": "subscribe", "channels": ["book:NOPE", "candles:RMHC:2m"] })).await;
    assert_eq!(next(&mut ws).await["error"]["code"], "invalid_channel");
    assert_eq!(next(&mut ws).await["error"]["code"], "invalid_channel");
    call(&app, "POST", "/v1/orders", Some("maker"), Some(order("RMHC", "sell", "limit", "0.1", Some("5.00")))).await;
    // The ticker snapshot proves the subscriptions were registered before news is published.
    send(&mut ws, json!({ "op": "subscribe", "channels": ["news", "ticker:RMHC"] })).await;
    assert_eq!(next(&mut ws).await["type"], "snapshot");
    app.state.actor.call(|c| c.publish_news(vec![rmx_server::driver::News { ts: 1, symbols: vec![], headline: "x".into() }])).await.unwrap();
    assert_eq!(next(&mut ws).await["ch"], "news", "no book delta arrived after unsubscribe");
    app.stop(false).await;
}

#[tokio::test]
async fn private_channels_need_a_valid_stream_token() {
    let Some(url) = fresh_db().await else { return };
    let app = start(&url).await;
    let ws_url = serve(&app).await;
    let mut ws = connect(&ws_url).await;
    let now_s = rmx_server::core::now_ms() / 1000;

    send(&mut ws, json!({ "op": "subscribe", "channels": ["orders"] })).await;
    assert_eq!(next(&mut ws).await["error"]["code"], "unauthorized");

    let forged = rmx_server::token::mint("alice", "not-the-secret", now_s + 300);
    let expired = rmx_server::token::mint("alice", SECRET, now_s - 1);
    let (payload, mac) = rmx_server::token::mint("alice", SECRET, now_s + 300).split_once('.').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
    let swapped = format!("{}.{mac}", rmx_server::token::mint("mallory", SECRET, now_s + 300).split('.').next().unwrap());
    for bad in [forged.as_str(), expired.as_str(), swapped.as_str(), "garbage", ""] {
        send(&mut ws, json!({ "op": "auth", "token": bad })).await;
        assert_eq!(next(&mut ws).await["error"]["code"], "unauthorized", "{bad}");
        send(&mut ws, json!({ "op": "subscribe", "channels": ["fills"] })).await;
        assert_eq!(next(&mut ws).await["error"]["code"], "unauthorized");
    }

    send(&mut ws, json!({ "op": "auth", "token": format!("{payload}.{mac}") })).await;
    assert_eq!(next(&mut ws).await, json!({ "type": "auth", "ok": true }));
    send(&mut ws, json!({ "op": "subscribe", "channels": ["orders", "account"] })).await;
    let snap = next(&mut ws).await;
    assert_eq!((snap["ch"].as_str(), snap["type"].as_str(), snap["data"]["cash"].as_str()), (Some("account"), Some("snapshot"), Some("100000.00")));

    // Someone else's order never shows up; alice's does.
    call(&app, "POST", "/v1/orders", Some("bob"), Some(order("RMHC", "buy", "limit", "1", Some("1.00")))).await;
    let (_, o) = call(&app, "POST", "/v1/orders", Some("alice"), Some(order("RMHC", "buy", "limit", "1", Some("1.00")))).await;
    let mut got_order = false;
    for _ in 0..2 {
        let m = next(&mut ws).await;
        match m["ch"].as_str().unwrap() {
            "orders" => {
                assert_eq!(m["data"]["id"], o["id"]);
                got_order = true;
            }
            "account" => assert_eq!(m["data"]["reserved"], "1.01", "1.00 notional + 0.01 max fee held"),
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

    let mut slow = connect(&ws_url).await;
    let mut fast = connect(&ws_url).await;
    for ws in [&mut slow, &mut fast] {
        send(ws, json!({ "op": "subscribe", "channels": ["book:RMHC"] })).await;
    }
    assert_eq!(next(&mut fast).await["type"], "snapshot");
    // The fast client drains concurrently; the slow one never reads.
    let reader = tokio::spawn(async move {
        let mut n = 0u64;
        while let Some(Ok(m)) = fast.next().await {
            if let Message::Text(_) = m {
                n += 1;
                if n == 20_000 {
                    return (n, fast);
                }
            }
        }
        panic!("fast consumer was disconnected after {n}");
    });
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(app.state.actor.call(|c| c.hub.conn_count()).await.unwrap(), 2);

    // 20,000 new price levels = 20,000 book deltas, far past the 512-message outbox plus socket buffers.
    for chunk in 0..20 {
        app.state
            .actor
            .call(move |c| {
                for k in 0..1000 {
                    c.run(rmhc_order(maker, Side::Sell, 10_000 + chunk * 1000 + k, 1)).unwrap();
                }
            })
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let (n, _fast) = tokio::time::timeout(Duration::from_secs(20), reader).await.expect("fast consumer keeps up").unwrap();
    assert_eq!(n, 20_000);
    assert_eq!(app.state.actor.call(|c| c.hub.conn_count()).await.unwrap(), 1, "only the slow one was dropped");

    // The slow client, once it reads, finds a bounded backlog ending in a slow_consumer close.
    let mut backlog = 0;
    let close = loop {
        match tokio::time::timeout(Duration::from_secs(5), slow.next()).await.expect("closed in time") {
            Some(Ok(Message::Text(_))) => backlog += 1,
            Some(Ok(Message::Close(f))) => break f,
            Some(Ok(_)) => {}
            other => panic!("expected a close frame, got {other:?} after {backlog} messages"),
        }
    };
    let f = close.expect("close frame with a reason");
    assert_eq!((u16::from(f.code), f.reason.as_str()), (4001, "slow_consumer"));
    assert!(backlog < 20_000, "the server stopped sending instead of buffering everything ({backlog})");
    app.stop(false).await;
}
