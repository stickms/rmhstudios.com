//! WebSocket `/v1/stream` (Apache maps `/exchange-ws/` here). Client ops: `subscribe` / `unsubscribe`
//! with `channels`, and `auth` with a stream token. Public channels: `ticker:SYM`, `book:SYM`, `trades:SYM`,
//! `candles:SYM:IV`, `news`.
//!
//! `book:SYM` sends a snapshot `{bids, asks}`, then one update per 50 ms window with changes:
//! `{bids: [[px, qty]], asks: [[px, qty]]}` where each touched level appears once with its absolute quantity
//! ("0" = removed). `seq` rises by exactly one per update; a gap means resubscribe. Updates are absolute, so
//! one that overlaps the snapshot re-applies harmlessly. Feed pacing (spec): trades, private channels and
//! news immediately; tickers and the live candle at most every 250 ms. `candles:SYM:IV` takes 1s, 5s and 15s
//! too (memory-only bars, see [`crate::fine`]).
//! Private after `auth`: `orders`, `fills`, `account`. Each connection's outbox is bounded; a client that
//! falls [`OUTBOX`] messages behind is closed with code 4001 `slow_consumer`.
//!
//! Colocated order entry, after `auth` with a token whose claims carry `colo: true`:
//! `{"op":"order","id":<req id>,"data":<POST /v1/orders body>}`, `{"op":"cancel","id":..,"data":{"orderId":..}}`,
//! `{"op":"cancel_all","id":..,"data":{"symbol"?:..}}`, answered `{"op":"ack"|"reject","id":..,"data":..}` where
//! data is the order (`{cancelled}` for cancel_all) or `{error:{code,message}}`. Same validation and fees as
//! REST, 10/s burst 20 per account; without the claim every op is rejected with `colo_not_entitled`, and once
//! the token's `exp` passes with `unauthorized` until the client sends `auth` with a fresh token.
//!
//! Limits (review S5): at most [`WsLimits::max_total`] sockets, and [`WsLimits::max_per_ip`] per client address,
//! refused with 429 at the upgrade. The address is the last `X-Forwarded-For` entry, the one Apache appends after
//! mod_remoteip has taken it from Cloudflare; a request without the header comes from inside the compose network and
//! only counts toward the total. A socket with no subscriptions that sends nothing for [`WsLimits::idle_ms`] gets an
//! `idle_timeout` error and is closed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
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
pub const IDLE_CLOSE_CODE: u16 = 4002;

static NEXT_CONN: AtomicU64 = AtomicU64::new(1);

/// Connection limits for `/v1/stream`.
#[derive(Debug, Clone, Copy)]
pub struct WsLimits {
    pub max_total: usize,
    pub max_per_ip: usize,
    pub idle_ms: u64,
}

impl Default for WsLimits {
    fn default() -> Self {
        WsLimits {
            max_total: 2_000,
            max_per_ip: 16,
            idle_ms: 60_000,
        }
    }
}

/// Open sockets, in total and per client address.
#[derive(Debug, Default)]
pub struct WsConns {
    total: usize,
    per_ip: HashMap<String, usize>,
}

/// One counted socket; dropping it (the connection ended, or the upgrade never completed) gives the slot back.
struct ConnSlot {
    s: Shared,
    ip: Option<String>,
}

impl Drop for ConnSlot {
    fn drop(&mut self) {
        let mut c = self.s.ws_conns.lock().expect("lock");
        c.total = c.total.saturating_sub(1);
        if let Some(ip) = &self.ip {
            if let Some(n) = c.per_ip.get_mut(ip) {
                *n -= 1;
                if *n == 0 {
                    c.per_ip.remove(ip);
                }
            }
        }
    }
}

/// The client Apache appended to `X-Forwarded-For` (the last entry; earlier ones are the client's own), as the key
/// the per-address cap counts: an IPv4 address, or an IPv6 /64, since one host is handed a whole /64. A value that is
/// not an address counts under itself.
fn client_ip(headers: &HeaderMap) -> Option<String> {
    let xff = headers.get("x-forwarded-for")?.to_str().ok()?;
    let ip = xff.rsplit(',').next()?.trim();
    if ip.is_empty() {
        return None;
    }
    Some(match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3])
        }
        Ok(v4) => v4.to_string(),
        Err(_) => ip.to_string(),
    })
}

fn take_slot(s: &Shared, ip: Option<String>) -> Result<ConnSlot, &'static str> {
    let lim = s.ws_limits;
    let mut c = s.ws_conns.lock().expect("lock");
    if c.total >= lim.max_total {
        return Err("The exchange stream is full; try again shortly.");
    }
    if let Some(ip) = &ip {
        let n = c.per_ip.entry(ip.clone()).or_default();
        if *n >= lim.max_per_ip {
            return Err("Too many stream connections from this address.");
        }
        *n += 1;
    }
    c.total += 1;
    drop(c);
    Ok(ConnSlot { s: s.clone(), ip })
}

pub async fn upgrade(
    State(s): State<Shared>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let slot = match take_slot(&s, client_ip(&headers)) {
        Ok(slot) => slot,
        Err(message) => {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                axum::Json(err("too_many_connections", message)),
            )
                .into_response()
        }
    };
    ws.max_message_size(16 * 1024)
        .on_upgrade(move |socket| async move {
            let _slot = slot;
            serve(s, socket).await
        })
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
    let mut writer = tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                _ = killed(&mut writer_kill) => {
                    let _ = sink.send(Message::Close(Some(CloseFrame { code: SLOW_CLOSE_CODE, reason: "slow_consumer".into() }))).await;
                    return;
                }
                m = rx.recv() => match m {
                    Some(text) => if sink.send(Message::Text(text.as_ref().into())).await.is_err() { return },
                    // Every sender is gone only when the reader closed an idle socket: say why.
                    None => {
                        let _ = sink.send(Message::Close(Some(CloseFrame { code: IDLE_CLOSE_CODE, reason: "idle_timeout".into() }))).await;
                        return;
                    }
                },
            }
        }
    });

    let mut account: Option<AccountId> = None;
    // Colocated entry: allowed until this time (the token's exp); 0 = not entitled.
    let mut colo_until: i64 = 0;
    let mut channels = 0usize;
    let mut reader_kill = kill.subscribe();
    let idle = Duration::from_millis(s.ws_limits.idle_ms);
    let mut idle_closed = false;
    while let Some(Ok(msg)) = tokio::select! {
        m = stream.next() => m,
        _ = killed(&mut reader_kill) => None,
        // A socket that subscribes to nothing and says nothing holds a slot for no one.
        _ = tokio::time::sleep(idle), if channels == 0 => {
            let _ = handle.tx.try_send(Arc::from(
                err("idle_timeout", "Closed: no subscriptions and no messages.").to_string(),
            ));
            idle_closed = true;
            None
        }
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
    // Let the writer finish a slow-consumer or idle close; otherwise end it.
    if idle_closed {
        drop(handle);
        if tokio::time::timeout(Duration::from_secs(2), &mut writer)
            .await
            .is_err()
        {
            writer.abort();
        }
    } else if !*kill.borrow() {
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

#[cfg(test)]
mod tests {
    use super::client_ip;
    use axum::http::HeaderMap;

    fn ip(xff: &str) -> Option<String> {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", xff.parse().unwrap());
        client_ip(&h)
    }

    #[test]
    fn keys_on_the_last_entry_and_groups_ipv6_by_64() {
        assert_eq!(ip("1.1.1.1, 203.0.113.9").as_deref(), Some("203.0.113.9"));
        assert_eq!(
            ip("2001:db8:1:2:aaaa::1").as_deref(),
            Some("2001:db8:1:2::/64")
        );
        assert_eq!(ip("2001:db8:1:2:ffff::9"), ip("2001:db8:1:2::77"));
        assert_ne!(ip("2001:db8:1:2::1"), ip("2001:db8:1:3::1"));
        assert_eq!(ip(" "), None);
    }
}
