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
//! Limits (review S5): at most [`WsLimits::max_total`] sockets, [`WsLimits::max_per_ip`] per client address and
//! [`WsLimits::max_per_net48`] per IPv6 /48, refused with 429 at the upgrade. The address is the last
//! `X-Forwarded-For` entry, the one Apache appends after mod_remoteip has taken it from Cloudflare; a request without
//! the header comes from inside the compose network and only counts toward the total. A socket with no subscriptions
//! that sends nothing for [`WsLimits::idle_ms`] gets an `idle_timeout` error and is closed.
//!
//! Subscription ops (every one is a job on the engine thread, which also matches orders): a connection holds at most
//! [`MAX_CHANNELS`] distinct channels, and one message names at most that many. Subscribing to a channel the
//! connection already has answers `already_subscribed` and sends no second snapshot (unsubscribe first for a fresh
//! one); unsubscribing from one it does not have does nothing. Channel entries are metered at [`OP_RATE`] a second
//! (burst [`OP_BURST`]); past that the socket gets `rate_limited` and is closed with code 4003. At most
//! [`CONN_JOBS`] of a connection's jobs, and [`STREAM_JOBS`] in all, wait for the engine; a reader that gets ahead
//! stops reading its socket until they run, so stream traffic never queues more than that in front of order flow.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use futures_util::{SinkExt, StreamExt};
use rmx_core::{symbol_id, AccountId};
use serde_json::{json, Value};
use tokio::sync::{mpsc, Semaphore};

use crate::core::{now_ms, ConnTx, Core};
use crate::http::{
    cancel_all_orders, cancel_order, resolve, submit_order, ApiError, OrderBody, Shared,
};
use crate::state::{interval_ms, private_key, INDEX_SYMBOL};
use axum::http::StatusCode;

pub const OUTBOX: usize = 512;
pub const MAX_CHANNELS: usize = 200;
/// Subscribe/unsubscribe channel entries a connection may send per second, after a burst of [`OP_BURST`] (enough
/// for a full [`MAX_CHANNELS`] subscribe at connect, then the private channels).
pub const OP_RATE: f64 = 20.0;
pub const OP_BURST: f64 = MAX_CHANNELS as f64 + 40.0;
/// Stream jobs one connection may have waiting for the engine thread.
pub const CONN_JOBS: usize = 32;
/// Stream jobs all connections together may have waiting for the engine thread.
pub const STREAM_JOBS: usize = 512;
pub const SLOW_CLOSE_CODE: u16 = 4001;
pub const IDLE_CLOSE_CODE: u16 = 4002;
pub const RATE_CLOSE_CODE: u16 = 4003;

static NEXT_CONN: AtomicU64 = AtomicU64::new(1);

/// Connection limits for `/v1/stream`.
#[derive(Debug, Clone, Copy)]
pub struct WsLimits {
    /// Keep this below Apache's `MaxRequestWorkers` (deploy/apache/mpm_event.conf): every proxied socket holds a
    /// worker, so the exchange's own 429 has to come before Apache's pool is full for the whole site.
    pub max_total: usize,
    /// Per IPv4 address or IPv6 /64.
    pub max_per_ip: usize,
    /// Per IPv6 /48: one end site (a free tunnel-broker allocation, say) holds 65,536 /64s.
    pub max_per_net48: usize,
    pub idle_ms: u64,
}

impl Default for WsLimits {
    fn default() -> Self {
        WsLimits {
            max_total: 1_000,
            max_per_ip: 16,
            max_per_net48: 64,
            idle_ms: 60_000,
        }
    }
}

/// Where a socket counts toward the per-address caps.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Client {
    /// An IPv4 address or an IPv6 /64.
    ip: String,
    /// The IPv6 /48 the /64 sits in; None for IPv4 and for a value that is not an address.
    net48: Option<String>,
}

/// Open sockets, in total, per client address and per IPv6 /48.
#[derive(Debug, Default)]
pub struct WsConns {
    total: usize,
    per_ip: HashMap<String, usize>,
    per_net48: HashMap<String, usize>,
}

fn release(m: &mut HashMap<String, usize>, k: &str) {
    if let Some(n) = m.get_mut(k) {
        *n = n.saturating_sub(1);
        if *n == 0 {
            m.remove(k);
        }
    }
}

impl WsConns {
    fn take(&mut self, lim: &WsLimits, who: Option<&Client>) -> Result<(), &'static str> {
        if self.total >= lim.max_total {
            return Err("The exchange stream is full; try again shortly.");
        }
        if let Some(c) = who {
            if self.per_ip.get(&c.ip).copied().unwrap_or(0) >= lim.max_per_ip {
                return Err("Too many stream connections from this address.");
            }
            if let Some(n) = &c.net48 {
                if self.per_net48.get(n).copied().unwrap_or(0) >= lim.max_per_net48 {
                    return Err("Too many stream connections from this network.");
                }
                *self.per_net48.entry(n.clone()).or_default() += 1;
            }
            *self.per_ip.entry(c.ip.clone()).or_default() += 1;
        }
        self.total += 1;
        Ok(())
    }

    fn give_back(&mut self, who: Option<&Client>) {
        self.total = self.total.saturating_sub(1);
        if let Some(c) = who {
            release(&mut self.per_ip, &c.ip);
            if let Some(n) = &c.net48 {
                release(&mut self.per_net48, n);
            }
        }
    }
}

/// One counted socket; dropping it (the connection ended, or the upgrade never completed) gives the slot back.
struct ConnSlot {
    s: Shared,
    who: Option<Client>,
}

impl Drop for ConnSlot {
    fn drop(&mut self) {
        self.s
            .ws_conns
            .lock()
            .expect("lock")
            .give_back(self.who.as_ref());
    }
}

/// The client Apache appended to `X-Forwarded-For` (the last entry; earlier ones are the client's own), as the keys
/// the per-address caps count: an IPv4 address, or an IPv6 /64 (one host is handed a whole /64) and the /48 it sits
/// in (one site is handed a whole /48). A value that is not an address counts under itself.
fn client_ip(headers: &HeaderMap) -> Option<Client> {
    let xff = headers.get("x-forwarded-for")?.to_str().ok()?;
    let ip = xff.rsplit(',').next()?.trim();
    if ip.is_empty() {
        return None;
    }
    Some(match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => {
            let s = v6.segments();
            Client {
                ip: format!("{:x}:{:x}:{:x}:{:x}::/64", s[0], s[1], s[2], s[3]),
                net48: Some(format!("{:x}:{:x}:{:x}::/48", s[0], s[1], s[2])),
            }
        }
        Ok(v4) => Client {
            ip: v4.to_string(),
            net48: None,
        },
        Err(_) => Client {
            ip: ip.to_string(),
            net48: None,
        },
    })
}

fn take_slot(s: &Shared, who: Option<Client>) -> Result<ConnSlot, &'static str> {
    s.ws_conns
        .lock()
        .expect("lock")
        .take(&s.ws_limits, who.as_ref())?;
    Ok(ConnSlot { s: s.clone(), who })
}

/// Token bucket for one connection's subscription ops: [`OP_RATE`] a second, up to [`OP_BURST`].
struct OpBucket {
    tokens: f64,
    at: Instant,
}

impl OpBucket {
    fn new(now: Instant) -> Self {
        OpBucket {
            tokens: OP_BURST,
            at: now,
        }
    }

    /// Takes `n` tokens; false (taking none) when there are not that many.
    fn take(&mut self, n: usize, now: Instant) -> bool {
        self.tokens =
            (self.tokens + now.duration_since(self.at).as_secs_f64() * OP_RATE).min(OP_BURST);
        self.at = now;
        if self.tokens >= n as f64 {
            self.tokens -= n as f64;
            true
        } else {
            false
        }
    }
}

/// The channels one connection is subscribed to, by hub key.
#[derive(Default)]
struct Subs(HashSet<String>);

impl Subs {
    /// Adds `key`; the error is the refusal (code, message) to send back.
    fn add(&mut self, key: &str) -> Result<(), (&'static str, &'static str)> {
        if self.0.contains(key) {
            return Err((
                "already_subscribed",
                "Already subscribed; unsubscribe first for a fresh snapshot.",
            ));
        }
        if self.0.len() >= MAX_CHANNELS {
            return Err((
                "too_many_channels",
                "Too many subscriptions on one connection.",
            ));
        }
        self.0.insert(key.to_string());
        Ok(())
    }

    /// Removes `key`; false when the connection was not subscribed to it.
    fn remove(&mut self, key: &str) -> bool {
        self.0.remove(key)
    }
}

/// Queues `f` on the engine thread once this connection (`mine`) and the server (`AppState::stream_jobs`) have room
/// for another stream job. The permits ride in the job and are given back when it has run (or is dropped with the
/// engine).
async fn queue(s: &Shared, mine: &Arc<Semaphore>, f: impl FnOnce(&mut Core) + Send + 'static) {
    let Ok(a) = mine.clone().acquire_owned().await else {
        return;
    };
    let Ok(b) = s.stream_jobs.clone().acquire_owned().await else {
        return;
    };
    s.actor.cast(move |c| {
        let _held = (a, b);
        f(c)
    });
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

    // Set when the server closes the socket itself (idle or rate limited): the close frame's code and reason.
    let closing: Arc<OnceLock<(u16, &'static str)>> = Arc::new(OnceLock::new());
    let why = closing.clone();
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
                    // Every sender is gone only when the reader closed the socket itself: say why.
                    None => {
                        let (code, reason) = why.get().copied().unwrap_or((IDLE_CLOSE_CODE, "idle_timeout"));
                        let _ = sink.send(Message::Close(Some(CloseFrame { code, reason: reason.into() }))).await;
                        return;
                    }
                },
            }
        }
    });

    let mut account: Option<AccountId> = None;
    // Colocated entry: allowed until this time (the token's exp); 0 = not entitled.
    let mut colo_until: i64 = 0;
    let mut subs = Subs::default();
    let mut ops = OpBucket::new(Instant::now());
    let jobs = Arc::new(Semaphore::new(CONN_JOBS));
    let mut reader_kill = kill.subscribe();
    let idle = Duration::from_millis(s.ws_limits.idle_ms);
    while let Some(Ok(msg)) = tokio::select! {
        m = stream.next() => m,
        _ = killed(&mut reader_kill) => None,
        // A socket that subscribes to nothing and says nothing holds a slot for no one.
        _ = tokio::time::sleep(idle), if subs.0.is_empty() => {
            let _ = handle.tx.try_send(Arc::from(
                err("idle_timeout", "Closed: no subscriptions and no messages.").to_string(),
            ));
            let _ = closing.set((IDLE_CLOSE_CODE, "idle_timeout"));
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
                if list.len() > MAX_CHANNELS {
                    reply(err(
                        "invalid_request",
                        &format!("At most {MAX_CHANNELS} channels per message."),
                    ));
                    continue;
                }
                // Every entry is engine work (a snapshot, a registration): meter them, and cut off a client that
                // keeps sending past the limit instead of queueing its work.
                if !ops.take(list.len().max(1), Instant::now()) {
                    reply(err(
                        "rate_limited",
                        "Too many subscription changes; reconnect and subscribe more slowly.",
                    ));
                    let _ = closing.set((RATE_CLOSE_CODE, "rate_limited"));
                    break;
                }
                for ch in list {
                    if *kill.borrow() {
                        break;
                    }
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
                        if subs.remove(&key) {
                            queue(&s, &jobs, move |c| c.hub.unsubscribe(conn, &key)).await;
                        }
                        continue;
                    }
                    if let Err((code, message)) = subs.add(&key) {
                        reply(err(code, message));
                        continue;
                    }
                    let h = handle.clone();
                    queue(&s, &jobs, move |c| subscribe(c, conn, ch, key, h)).await;
                }
            }
            _ => reply(err(
                "invalid_request",
                "op must be subscribe, unsubscribe, auth, order, cancel or cancel_all",
            )),
        }
    }
    // Unsubscribe before dropping: `drop_conn` on a connection that still has channels marks it a slow consumer,
    // which would cut an idle or rate-limit close (and the error queued ahead of it) short.
    let keys = subs.0;
    s.actor.cast(move |c| {
        for k in &keys {
            c.hub.unsubscribe(conn, k);
        }
        c.hub.drop_conn(conn, None)
    });
    // Let the writer finish a slow-consumer, idle or rate-limit close; otherwise end it.
    if closing.get().is_some() {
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
    // The connection went away while this waited: build no snapshot for it.
    if *h.kill.borrow() || h.tx.is_closed() {
        return;
    }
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
    use super::*;
    use axum::http::HeaderMap;

    fn who(xff: &str) -> Option<Client> {
        let mut h = HeaderMap::new();
        h.insert("x-forwarded-for", xff.parse().unwrap());
        client_ip(&h)
    }

    fn ip(xff: &str) -> Option<String> {
        who(xff).map(|c| c.ip)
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
        // The /48 groups the /64s one site is handed; IPv4 has none.
        assert_eq!(
            who("2001:db8:1:2::1").and_then(|c| c.net48).as_deref(),
            Some("2001:db8:1::/48")
        );
        assert_eq!(
            who("2001:db8:1:2::1").and_then(|c| c.net48),
            who("2001:db8:1:ffff::1").and_then(|c| c.net48)
        );
        assert_eq!(who("203.0.113.9").and_then(|c| c.net48), None);
    }

    #[test]
    fn caps_sockets_per_64_per_48_and_in_total_and_gives_them_back() {
        let lim = WsLimits {
            max_total: 100,
            max_per_ip: 2,
            max_per_net48: 3,
            idle_ms: 60_000,
        };
        let mut c = WsConns::default();
        let a = who("2001:db8:1:1::1");
        let b = who("2001:db8:1:2::1");
        assert!(c.take(&lim, a.as_ref()).is_ok());
        assert!(c.take(&lim, a.as_ref()).is_ok());
        assert!(c.take(&lim, a.as_ref()).is_err(), "per /64");
        // A different /64 in the same /48 only gets what is left of the /48's share.
        assert!(c.take(&lim, b.as_ref()).is_ok());
        assert_eq!(
            c.take(&lim, who("2001:db8:1:3::1").as_ref()),
            Err("Too many stream connections from this network.")
        );
        // Another /48 and IPv4 are not affected.
        assert!(c.take(&lim, who("2001:db8:2:1::1").as_ref()).is_ok());
        assert!(c.take(&lim, who("203.0.113.9").as_ref()).is_ok());
        assert_eq!(c.total, 5);
        // A closed socket gives back its /64 and /48 slots.
        c.give_back(a.as_ref());
        assert!(c.take(&lim, who("2001:db8:1:3::1").as_ref()).is_ok());
        for k in [&a, &b] {
            c.give_back(k.as_ref());
        }
        assert!(!c.per_ip.contains_key("2001:db8:1:1::/64"));
        // The total binds even without an address.
        let mut full = WsConns::default();
        let one = WsLimits {
            max_total: 1,
            ..lim
        };
        assert!(full.take(&one, None).is_ok());
        assert!(full.take(&one, who("203.0.113.9").as_ref()).is_err());
        assert!(
            full.per_ip.is_empty(),
            "a refused socket counts toward nothing"
        );
    }

    #[test]
    fn op_bucket_allows_a_full_subscribe_then_meters_the_rest() {
        let t0 = Instant::now();
        let mut b = OpBucket::new(t0);
        assert!(b.take(MAX_CHANNELS, t0));
        assert!(b.take(40, t0));
        assert!(!b.take(1, t0), "burst spent");
        assert!(!b.take(30, t0 + Duration::from_secs(1)), "20 a second");
        assert!(b.take(20, t0 + Duration::from_secs(1)));
        assert!(
            b.take(OP_BURST as usize, t0 + Duration::from_secs(3600)),
            "refills to the burst"
        );
        assert!(!b.take(1, t0 + Duration::from_secs(3600)));
    }

    #[test]
    fn subscriptions_are_a_set_so_the_cap_cannot_be_reset() {
        let mut s = Subs::default();
        assert!(s.add("book:PEAR").is_ok());
        assert_eq!(s.add("book:PEAR").unwrap_err().0, "already_subscribed");
        assert_eq!(s.0.len(), 1);
        // Unsubscribing from something never subscribed frees nothing.
        assert!(!s.remove("book:MHRD"));
        for i in 1..MAX_CHANNELS {
            assert!(s.add(&format!("k{i}")).is_ok());
        }
        assert!(!s.remove("never"));
        assert_eq!(s.add("one-more").unwrap_err().0, "too_many_channels");
        assert!(s.remove("book:PEAR"));
        assert!(s.add("one-more").is_ok());
    }
}
