//! WebSocket `/v1/stream` (Apache maps `/exchange-ws/` here). Client ops: `subscribe` / `unsubscribe`
//! with `channels`, and `auth` with a stream token. Public channels: `ticker:SYM`, `book:SYM` (snapshot,
//! then deltas whose `seq` rises by one; a gap means resubscribe), `trades:SYM`, `candles:SYM:IV`, `news`.
//! Private after `auth`: `orders`, `fills`, `account`. Each connection's outbox is bounded; a client that
//! falls [`OUTBOX`] messages behind is closed with code 4001 `slow_consumer`.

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
use crate::http::{resolve, Shared};
use crate::state::{interval_ms, private_key, INDEX_SYMBOL};

pub const OUTBOX: usize = 512;
const MAX_CHANNELS: usize = 200;
pub const SLOW_CLOSE_CODE: u16 = 4001;

static NEXT_CONN: AtomicU64 = AtomicU64::new(1);

pub async fn upgrade(State(s): State<Shared>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(16 * 1024).on_upgrade(move |socket| serve(s, socket))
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
        ["candles", s, iv] => (symbol_id(s).is_some() || *s == INDEX_SYMBOL) && interval_ms(iv).is_some(),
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
    let handle = ConnTx { tx, kill: kill.clone() };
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
            reply(err("invalid_request", "Messages are JSON objects with an op."));
            continue;
        };
        match req.get("op").and_then(Value::as_str) {
            Some("auth") => {
                let token = req.get("token").and_then(Value::as_str).unwrap_or("");
                match crate::token::verify(token, &s.secret, now_ms()) {
                    Some(user) => match resolve(&s, &user).await {
                        Ok(id) => {
                            account = Some(id);
                            reply(json!({ "type": "auth", "ok": true }));
                        }
                        Err(e) => reply(err(e.code, &e.message)),
                    },
                    None => reply(err("unauthorized", "Invalid or expired stream token.")),
                }
            }
            Some(op @ ("subscribe" | "unsubscribe")) => {
                let list: Vec<String> = req
                    .get("channels")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|c| c.as_str().map(str::to_string)).collect())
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
                        reply(err("too_many_channels", "Too many subscriptions on one connection."));
                        continue;
                    }
                    channels += 1;
                    let h = handle.clone();
                    s.actor.cast(move |c| subscribe(c, conn, ch, key, h));
                }
            }
            _ => reply(err("invalid_request", "op must be subscribe, unsubscribe or auth")),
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

/// On the engine thread: send the channel's snapshot (if it has one), then register, so no update can
/// slip between the snapshot and the first delta.
fn subscribe(c: &mut Core, conn: crate::core::ConnId, ch: String, key: String, h: ConnTx) {
    let parts: Vec<&str> = ch.split(':').collect();
    let snap = match parts.as_slice() {
        ["book", s] => {
            let id = symbol_id(s).expect("validated");
            let b = c.book_json(id, 1000);
            Some(json!({ "ch": ch, "type": "snapshot", "seq": b["seq"], "data": { "bids": b["bids"], "asks": b["asks"] } }))
        }
        ["ticker", s] => {
            let id = symbol_id(s).expect("validated");
            Some(json!({ "ch": ch, "type": "snapshot", "seq": c.state.last_seq, "data": c.ticker_json(id) }))
        }
        ["candles", s, iv] => {
            let d = symbol_id(s).map_or(0, |id| rmx_core::INSTRUMENTS[id.0 as usize].qty_decimals);
            c.state.candle(s, iv).map(|k| json!({ "ch": ch, "type": "snapshot", "seq": c.state.last_seq, "data": k.json(d) }))
        }
        ["account"] => {
            let a: AccountId = key.rsplit('#').next().and_then(|a| a.parse().ok()).unwrap_or(0);
            c.account_json(a).map(|d| json!({ "ch": ch, "type": "snapshot", "seq": c.state.last_seq, "data": d }))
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
