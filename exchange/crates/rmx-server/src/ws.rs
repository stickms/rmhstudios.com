//! WebSocket `/v1/stream` (Apache maps `/exchange-ws/` here). Client ops: `subscribe` / `unsubscribe`
//! with `channels`, and `auth` with a stream token. Public channels: `ticker:SYM`, `book:SYM`, `trades:SYM`,
//! `candles:SYM:IV`, `news`.
//!
//! `book:SYM` sends a snapshot `{bids, asks}`, then one update per 50 ms window with changes:
//! `{bids: [[px, qty]], asks: [[px, qty]]}` where each touched level appears once with its absolute quantity
//! ("0" = removed). `seq` rises by exactly one per update; a gap means resubscribe. Updates are absolute, so
//! one that overlaps the snapshot re-applies harmlessly. Feed pacing (spec): trades, private channels and
//! news immediately; tickers at most every 250 ms; the live candle at most every 1 s.
//! Private after `auth`: `orders`, `fills`, `account`. Each connection's outbox is bounded; a client that
//! falls [`OUTBOX`] messages behind is closed with code 4001 `slow_consumer`.
//!
//! Colocated order entry, after `auth` with a token whose claims carry `colo: true`:
//! `{"op":"order","id":<req id>,"data":<POST /v1/orders body>}`, `{"op":"cancel","id":..,"data":{"orderId":..}}`,
//! `{"op":"cancel_all","id":..,"data":{"symbol"?:..}}`, answered `{"op":"ack"|"reject","id":..,"data":..}` where
//! data is the order (`{cancelled}` for cancel_all) or `{error:{code,message}}`. Same validation and fees as
//! REST, 10/s burst 20 per account; without the claim every op is rejected with `colo_not_entitled`, and once
//! the token's `exp` passes with `unauthorized` until the client sends `auth` with a fresh token.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use rmx_core::{symbol_id, AccountId};
use serde_json::{json, Value};
use tokio::sync::mpsc;

use crate::core::{now_ms, ConnTx, Core};
use crate::http::{
    cancel_all_orders, cancel_order, resolve, submit_order, ApiError, OrderBody, Shared,
};
use crate::state::{interval_ms, private_key, INDEX_SYMBOL};
use axum::http::StatusCode;

pub const OUTBOX: usize = 512;
const MAX_CHANNELS: usize = 200;
pub const SLOW_CLOSE_CODE: u16 = 4001;

static NEXT_CONN: AtomicU64 = AtomicU64::new(1);

pub async fn upgrade(State(s): State<Shared>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(16 * 1024)
        .on_upgrade(move |socket| serve(s, socket))
}

fn err(code: &str, message: &str) -> Value {
    json!({ "type": "error", "error": { "code": code, "message": message } })
}

/// Validates a public channel name.
fn public_channel(ch: &str) -> bool {
    if ch == "news" {
        return true;
    }
    let parts: Vec<&str> = ch.split(':').collect();
    match parts.as_slice() {
        ["ticker" | "book" | "trades", s] => symbol_id(s).is_some(),
        ["candles", s, iv] => {
            (symbol_id(s).is_some() || *s == INDEX_SYMBOL) && interval_ms(iv).is_some()
        }
        _ => false,
    }
}

/// Resolves once the connection is marked for dropping (the guard `wait_for` returns is not `Send`).
async fn killed(rx: &mut tokio::sync::watch::Receiver<bool>) {
    let _ = rx.wait_for(|k| *k).await;
}

async fn serve(s: Shared, socket: WebSocket) {
    let conn = NEXT_CONN.fetch_add(1, Ordering::Relaxed);
    let (tx, mut rx) = mpsc::channel::<Arc<str>>(OUTBOX);
    let kill = Arc::new(tokio::sync::watch::Sender::new(false));
    let handle = ConnTx {
        tx,
        kill: kill.clone(),
    };
    let (mut sink, mut stream) = socket.split();

    let mut writer_kill = kill.subscribe();
    let writer = tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                _ = killed(&mut writer_kill) => {
                    let _ = sink.send(Message::Close(Some(CloseFrame { code: SLOW_CLOSE_CODE, reason: "slow_consumer".into() }))).await;
                    return;
                }
                m = rx.recv() => match m {
                    Some(text) => if sink.send(Message::Text(text.as_ref().into())).await.is_err() { return },
                    None => return,
                },
            }
        }
    });

    let mut account: Option<AccountId> = None;
    // Colocated entry: allowed until this time (the token's exp); 0 = not entitled.
    let mut colo_until: i64 = 0;
    let mut channels = 0usize;
    let mut reader_kill = kill.subscribe();
    while let Some(Ok(msg)) = tokio::select! {
        m = stream.next() => m,
        _ = killed(&mut reader_kill) => None,
    } {
        let text = match msg {
            Message::Text(t) => t,
            Message::Close(_) => break,
            _ => continue,
        };
        let reply = |v: Value| {
            let _ = handle.tx.try_send(Arc::from(v.to_string()));
        };
        let Ok(req) = serde_json::from_str::<Value>(&text) else {
            reply(err(
                "invalid_request",
                "Messages are JSON objects with an op.",
            ));
            continue;
        };
        match req.get("op").and_then(Value::as_str) {
            Some("auth") => {
                let token = req.get("token").and_then(Value::as_str).unwrap_or("");
                match crate::token::verify(token, &s.secret, now_ms()) {
                    Some(claims) => match resolve(&s, &claims.user_id).await {
                        Ok(id) => {
                            account = Some(id);
                            colo_until = if claims.colo { claims.exp_ms } else { 0 };
                            reply(json!({ "type": "auth", "ok": true }));
                        }
                        Err(e) => reply(err(e.code, &e.message)),
                    },
                    None => reply(err("unauthorized", "Invalid or expired stream token.")),
                }
            }
            Some(op @ ("order" | "cancel" | "cancel_all")) => {
                let id = req.get("id").cloned().unwrap_or(Value::Null);
                let data = req.get("data").cloned().unwrap_or(Value::Null);
                let (kind, body) = match colo_op(&s, account, colo_until, op, data).await {
                    Ok(v) => ("ack", v),
                    Err(e) => (
                        "reject",
                        json!({ "error": { "code": e.code, "message": e.message } }),
                    ),
                };
                reply(json!({ "op": kind, "id": id, "data": body }));
            }
            Some(op @ ("subscribe" | "unsubscribe")) => {
                let list: Vec<String> = req
                    .get("channels")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|c| c.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                for ch in list {
                    let key = if matches!(ch.as_str(), "orders" | "fills" | "account") {
                        match account {
                            Some(a) => private_key(&ch, a),
                            None => {
                                reply(err("unauthorized", &format!("{ch} needs auth first")));
                                continue;
                            }
                        }
                    } else if public_channel(&ch) {
                        ch.clone()
                    } else {
                        reply(err("invalid_channel", &format!("unknown channel {ch}")));
                        continue;
                    };
                    if op == "unsubscribe" {
                        channels = channels.saturating_sub(1);
                        s.actor.cast(move |c| c.hub.unsubscribe(conn, &key));
                        continue;
                    }
                    if channels >= MAX_CHANNELS {
                        reply(err(
                            "too_many_channels",
                            "Too many subscriptions on one connection.",
                        ));
                        continue;
                    }
                    channels += 1;
                    let h = handle.clone();
                    s.actor.cast(move |c| subscribe(c, conn, ch, key, h));
                }
            }
            _ => reply(err(
                "invalid_request",
                "op must be subscribe, unsubscribe, auth, order, cancel or cancel_all",
            )),
        }
    }
    s.actor.cast(move |c| c.hub.drop_conn(conn, None));
    // Let the writer finish a slow-consumer close; otherwise end it.
    if !*kill.borrow() {
        writer.abort();
    } else {
        let _ = writer.await;
    }
}

async fn colo_op(
    s: &Shared,
    account: Option<AccountId>,
    colo_until: i64,
    op: &str,
    data: Value,
) -> Result<Value, ApiError> {
    let id = account
        .ok_or_else(|| ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "auth first"))?;
    if colo_until == 0 {
        return Err(ApiError::new(
            StatusCode::FORBIDDEN,
            "colo_not_entitled",
            "This stream token is not entitled to colocated order entry.",
        ));
    }
    // The entitlement was checked when the token was minted; it lapses with the token, so a member who loses
    // the tier (or a revoked key) stops trading here within the token's 5 minutes.
    if now_ms() >= colo_until {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "The stream token expired; send auth with a fresh one.",
        ));
    }
    if !s.colo_allow(id) {
        return Err(ApiError::new(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            "Order entry is limited to 10/s (burst 20).",
        ));
    }
    let bad = |m: String| ApiError::new(StatusCode::BAD_REQUEST, "invalid_request", m);
    match op {
        "order" => {
            let body: OrderBody = serde_json::from_value(data).map_err(|e| bad(e.to_string()))?;
            submit_order(s, id, body).await
        }
        "cancel" => {
            let oid = match data.get("orderId") {
                Some(Value::String(v)) => v.parse::<u64>().ok(),
                Some(v) => v.as_u64(),
                None => None,
            }
            .ok_or_else(|| bad("data.orderId must be an order id".into()))?;
            cancel_order(s, id, oid).await
        }
        _ => {
            let symbol = data
                .get("symbol")
                .and_then(Value::as_str)
                .map(str::to_string);
            cancel_all_orders(s, id, symbol.as_deref()).await
        }
    }
}

/// On the engine thread: send the channel's snapshot (if it has one), then register, so no update can
/// slip between the snapshot and the first delta.
fn subscribe(c: &mut Core, conn: crate::core::ConnId, ch: String, key: String, h: ConnTx) {
    let parts: Vec<&str> = ch.split(':').collect();
    let snap = match parts.as_slice() {
        ["book", s] => {
            let id = symbol_id(s).expect("validated");
            let b = c.book_json(id, 1000);
            Some(
                json!({ "ch": ch, "type": "snapshot", "seq": b["seq"], "data": { "bids": b["bids"], "asks": b["asks"] } }),
            )
        }
        ["ticker", s] => {
            let id = symbol_id(s).expect("validated");
            Some(
                json!({ "ch": ch, "type": "snapshot", "seq": c.state.last_seq, "data": c.ticker_json(id) }),
            )
        }
        ["candles", s, iv] => {
            let d = symbol_id(s).map_or(0, |id| rmx_core::INSTRUMENTS[id.0 as usize].qty_decimals);
            c.state.candle(s, iv).map(|k| json!({ "ch": ch, "type": "snapshot", "seq": c.state.last_seq, "data": k.json(d) }))
        }
        ["account"] => {
            let a: AccountId = key
                .rsplit('#')
                .next()
                .and_then(|a| a.parse().ok())
                .unwrap_or(0);
            c.account_json(a).map(
                |d| json!({ "ch": ch, "type": "snapshot", "seq": c.state.last_seq, "data": d }),
            )
        }
        _ => None,
    };
    if let Some(m) = snap {
        if !c.hub.send_to(conn, &h, &m) {
            return;
        }
    }
    c.hub.subscribe(conn, key, h);
}
