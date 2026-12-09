//! The internal HTTP API (spec "Internal HTTP API"). Every route except `/health` and the WebSocket needs
//! `X-RMX-Internal: RMX_INTERNAL_SECRET`; member routes act on `X-RMX-Account`. Shapes follow
//! `lib/exchange/contracts.ts`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::{Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use rmx_core::{
    symbol_id, AccountId, Kind, NewOrder, OrderType, Reject, Side, SymbolId, TimeInForce,
    INSTRUMENTS,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};

use crate::core::{now_ms, Actor, ActorGone, Core, FIRM_DELAY_MS, START_CASH};
use crate::exchange::Cmd;
use crate::fmt::{cents, dec, parse_units};
use crate::state::{interval_ms, qty_decimals, INDEX_SYMBOL};
use crate::token::ct_eq;

pub struct AppState {
    pub actor: Actor,
    pub pool: PgPool,
    pub secret: String,
    /// user id -> (season id, account id). Entries from an earlier season are ignored.
    pub members: Mutex<HashMap<String, (i64, AccountId)>>,
    /// Colocated order-entry token buckets per account (REST is limited at the TS edge).
    pub colo_buckets: Mutex<HashMap<AccountId, Bucket>>,
    /// How far the persister is behind; past its limits member orders are refused and `/health` fails.
    pub lag: Arc<crate::db::PersistLag>,
    /// Archive rows dropped because the writer was behind; None when archiving is off.
    pub archive_dropped: Option<Arc<std::sync::atomic::AtomicU64>>,
    pub ws_limits: crate::ws::WsLimits,
    pub ws_conns: Mutex<crate::ws::WsConns>,
    /// Stream jobs (subscribe, unsubscribe) allowed to wait for the engine thread at once, so stream traffic stays
    /// a bounded queue in front of order flow ([`crate::ws::STREAM_JOBS`]).
    pub stream_jobs: Arc<tokio::sync::Semaphore>,
}

/// Token bucket: `rate` per second, up to `burst`.
#[derive(Debug, Clone, Copy)]
pub struct Bucket {
    tokens: f64,
    at: std::time::Instant,
}

pub const COLO_RATE: f64 = 10.0;
pub const COLO_BURST: f64 = 20.0;

impl AppState {
    /// Takes one order-entry token for `account`; false when it is over 10/s (burst 20).
    pub fn colo_allow(&self, account: AccountId) -> bool {
        let now = std::time::Instant::now();
        let mut m = self.colo_buckets.lock().expect("lock");
        let b = m.entry(account).or_insert(Bucket {
            tokens: COLO_BURST,
            at: now,
        });
        b.tokens = (b.tokens + now.duration_since(b.at).as_secs_f64() * COLO_RATE).min(COLO_BURST);
        b.at = now;
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

pub type Shared = Arc<AppState>;

#[derive(Debug)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        ApiError {
            status,
            code,
            message: message.into(),
        }
    }
    fn bad(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, code, message)
    }
    fn unknown_symbol() -> Self {
        Self::new(StatusCode::NOT_FOUND, "unknown_symbol", "No such market.")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({ "error": { "code": self.code, "message": self.message } })),
        )
            .into_response()
    }
}

impl From<ActorGone> for ApiError {
    fn from(_: ActorGone) -> Self {
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "exchange_unavailable",
            "The engine is not running.",
        )
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(e: sqlx::Error) -> Self {
        eprintln!("rmx-server: database error: {e}");
        ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "exchange_unavailable",
            "The exchange database is unavailable.",
        )
    }
}

fn reject(r: Reject) -> ApiError {
    let status = match r {
        Reject::NotFound => StatusCode::NOT_FOUND,
        Reject::UnknownSymbol => StatusCode::NOT_FOUND,
        _ => StatusCode::BAD_REQUEST,
    };
    let message = match r {
        Reject::InsufficientFunds => "Not enough available cash.",
        Reject::InsufficientPosition => "Not enough available position.",
        Reject::InsufficientMargin => {
            "Not enough free cash for the short's initial margin (150% of its value: the proceeds plus 50%)."
        }
        Reject::MarketClosed => "The market is closed.",
        Reject::PostOnlyWouldCross => "A post-only order would cross the book.",
        Reject::UnknownSymbol => "No such market.",
        Reject::InvalidQty => "Invalid quantity.",
        Reject::InvalidPrice => "Invalid price.",
        Reject::NotFound => "No such open order.",
        Reject::UnknownAccount => "No such account.",
    };
    ApiError::new(status, r.code(), message)
}

type ApiResult = Result<Json<Value>, ApiError>;

pub fn router(state: Shared) -> Router {
    let api = Router::new()
        .route("/v1/markets", get(markets))
        .route("/v1/markets/{sym}/ticker", get(ticker))
        .route("/v1/markets/{sym}/book", get(book))
        .route("/v1/markets/{sym}/trades", get(trades))
        .route("/v1/markets/{sym}/candles", get(candles))
        .route("/v1/index/{sym}/candles", get(index_candles))
        .route("/v1/news", get(news))
        .route("/v1/account", get(account))
        .route(
            "/v1/orders",
            get(list_orders).post(place_order).delete(cancel_all),
        )
        .route("/v1/orders/{id}", delete(cancel_one))
        .route("/v1/fills", get(fills))
        .route("/v1/leaderboard", get(leaderboard))
        .route("/v1/seasons/current", get(season))
        .route("/v1/firms", get(firms))
        .layer(middleware::from_fn_with_state(state.clone(), internal_auth));
    Router::new()
        .route("/health", get(health))
        .route("/v1/stream", get(crate::ws::upgrade))
        .route("/exchange-ws/v1/stream", get(crate::ws::upgrade))
        .merge(api)
        .with_state(state)
}

async fn internal_auth(State(s): State<Shared>, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get("x-rmx-internal")
        .is_some_and(|v| !s.secret.is_empty() && ct_eq(v.as_bytes(), s.secret.as_bytes()));
    if !ok {
        return ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Internal credentials required.",
        )
        .into_response();
    }
    next.run(req).await
}

async fn health(State(s): State<Shared>) -> Response {
    if s.lag.lagging(now_ms()) {
        // Unhealthy, so compose and the status page see a database that has fallen behind.
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "ok": false, "persistBacklog": s.lag.queued() })),
        )
            .into_response();
    }
    match s.actor.call(|c| c.state.last_seq).await {
        Ok(seq) => {
            let dropped = s
                .archive_dropped
                .as_ref()
                .map(|d| d.load(std::sync::atomic::Ordering::Relaxed));
            Json(json!({ "ok": true, "seq": seq, "archiveDropped": dropped })).into_response()
        }
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "ok": false })),
        )
            .into_response(),
    }
}

fn sym(s: &str) -> Result<SymbolId, ApiError> {
    symbol_id(s).ok_or_else(ApiError::unknown_symbol)
}

/// The member from `X-RMX-Account`.
fn member(h: &HeaderMap) -> Result<String, ApiError> {
    let u = h
        .get("x-rmx-account")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if u.is_empty() || u.len() > 128 || !u.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "An account is required.",
        ));
    }
    Ok(u.to_string())
}

/// The member's account in the current season, opening it (100,000.00) on first use.
pub async fn resolve(s: &Shared, user: &str) -> Result<AccountId, ApiError> {
    let (season, closed) = s.actor.call(|c| (c.season.id, c.season_closed)).await?;
    if let Some((sid, id)) = s.members.lock().expect("lock").get(user) {
        if *sid == season {
            return Ok(*id);
        }
    }
    let closing = || ApiError::bad("market_closed", "The season is closing; try again shortly.");
    if closed {
        return Err(closing());
    }
    let id = crate::db::upsert_member(&s.pool, season, user, START_CASH).await?;
    let volume = crate::db::volume_window(&s.pool, user, now_ms()).await?;
    let u = user.to_string();
    // Re-check on the engine thread: a rollover may have started since the season was read.
    let opened = s
        .actor
        .call(move |c| {
            if c.season.id != season || c.season_closed {
                return None;
            }
            c.state.users.insert(id, u);
            Some(c.run(Cmd::OpenAccount {
                account: id,
                cash: START_CASH,
                is_bot: false,
                volume,
            }))
        })
        .await?;
    opened.ok_or_else(closing)?.map_err(reject)?;
    s.members
        .lock()
        .expect("lock")
        .insert(user.to_string(), (season, id));
    Ok(id)
}

async fn markets(State(s): State<Shared>) -> ApiResult {
    let v = s
        .actor
        .call(|c| {
            INSTRUMENTS
                .iter()
                .enumerate()
                .map(|(i, inst)| {
                    let id = SymbolId(i as u16);
                    let open = c.ex.engine().session_open(id);
                    json!({
                        "symbol": inst.symbol,
                        "name": inst.name,
                        "kind": if inst.kind == Kind::Stock { "stock" } else { "crypto" },
                        "sector": format!("{:?}", inst.sector).to_lowercase(),
                        "tickSize": cents(inst.tick_size),
                        "qtyDecimals": inst.qty_decimals,
                        "status": if open { "open" } else { "closed" },
                        // Crypto never closes; its next change is only a Day-order expiry.
                        "nextChange": if inst.kind == Kind::Stock { json!(c.ex.engine().next_change(id)) } else { Value::Null },
                    })
                })
                .collect::<Vec<_>>()
        })
        .await?;
    Ok(Json(Value::Array(v)))
}

async fn ticker(State(s): State<Shared>, Path(p): Path<String>) -> ApiResult {
    let id = sym(&p)?;
    Ok(Json(s.actor.call(move |c| c.ticker_json(id)).await?))
}

#[derive(Deserialize)]
struct BookQ {
    depth: Option<String>,
}

fn int_param(
    v: &Option<String>,
    name: &str,
    min: i64,
    max: i64,
    default: i64,
) -> Result<i64, ApiError> {
    match v {
        None => Ok(default),
        Some(s) => s
            .parse::<i64>()
            .ok()
            .filter(|n| (min..=max).contains(n))
            .ok_or_else(|| {
                ApiError::bad(
                    "invalid_request",
                    format!("{name} must be an integer in {min}..{max}"),
                )
            }),
    }
}

fn id_param(v: &Option<String>, name: &str) -> Result<Option<i64>, ApiError> {
    v.as_ref()
        .map(|s| {
            s.parse::<i64>()
                .ok()
                .filter(|n| *n >= 0)
                .ok_or_else(|| ApiError::bad("invalid_request", format!("{name} must be an id")))
        })
        .transpose()
}

async fn book(State(s): State<Shared>, Path(p): Path<String>, Query(q): Query<BookQ>) -> ApiResult {
    let id = sym(&p)?;
    let depth = int_param(&q.depth, "depth", 1, 100, 20)? as usize;
    Ok(Json(s.actor.call(move |c| c.book_json(id, depth)).await?))
}

#[derive(Deserialize)]
struct PageQ {
    limit: Option<String>,
    before: Option<String>,
    symbol: Option<String>,
}

async fn trades(
    State(s): State<Shared>,
    Path(p): Path<String>,
    Query(q): Query<PageQ>,
) -> ApiResult {
    let id = sym(&p)?;
    let limit = int_param(&q.limit, "limit", 1, 1000, 100)?;
    let before = id_param(&q.before, "before")?;
    let d = INSTRUMENTS[id.0 as usize].qty_decimals;
    let rows = crate::db::trades(&s.pool, INSTRUMENTS[id.0 as usize].symbol, before, limit).await?;
    Ok(Json(Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "id": r.get::<i64, _>("id").to_string(),
                    "px": cents(r.get("price")),
                    "qty": dec(r.get::<i64, _>("qty") as i128, d),
                    "aggressor": r.get::<String, _>("aggressor"),
                    "ts": r.get::<i64, _>("ts"),
                })
            })
            .collect(),
    )))
}

#[derive(Deserialize)]
struct CandleQ {
    interval: Option<String>,
    from: Option<String>,
    to: Option<String>,
    limit: Option<String>,
}

/// Epoch ms or an ISO time (`2026-12-03T15:00:00Z`).
fn time_param(v: &Option<String>, name: &str) -> Result<Option<i64>, ApiError> {
    let Some(s) = v else { return Ok(None) };
    if let Ok(n) = s.parse::<i64>() {
        return Ok(Some(n));
    }
    parse_iso(s).map(Some).ok_or_else(|| {
        ApiError::bad(
            "invalid_request",
            format!("{name} must be epoch ms or an ISO time"),
        )
    })
}

fn parse_iso(s: &str) -> Option<i64> {
    let s = s.strip_suffix('Z').unwrap_or(s);
    let (date, time) = s.split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':');
    let h: i64 = t.next()?.parse().ok()?;
    let mi: i64 = t.next().unwrap_or("0").parse().ok()?;
    let sec: f64 = t.next().unwrap_or("0").parse().ok()?;
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400_000 + h * 3_600_000 + mi * 60_000 + (sec * 1000.0) as i64)
}

async fn candle_rows(s: &Shared, symbol: &str, d: u32, q: CandleQ) -> ApiResult {
    let iv = q.interval.as_deref().unwrap_or("");
    if interval_ms(iv).is_none() {
        return Err(ApiError::bad(
            "invalid_request",
            "interval must be one of 1s, 5s, 15s, 1m, 5m, 15m, 1h, 1d",
        ));
    }
    let limit = int_param(&q.limit, "limit", 1, 1000, 500)?;
    let (from, to) = (time_param(&q.from, "from")?, time_param(&q.to, "to")?);
    let rows = if crate::fine::is_fine(iv) {
        // Sub-minute bars live in the engine's memory only (last 2 h of 1s, 6 h of 5s, 12 h of 15s).
        let (sym, iv) = (symbol.to_string(), iv.to_string());
        let (from, to) = (from.unwrap_or(0), to.unwrap_or(i64::MAX));
        s.actor
            .call(move |c| c.state.fine.range(&sym, &iv, from, to, limit as usize))
            .await?
    } else {
        crate::db::candles(&s.pool, symbol, iv, from, to, limit).await?
    };
    Ok(Json(Value::Array(rows.iter().map(|c| c.json(d)).collect())))
}

async fn candles(
    State(s): State<Shared>,
    Path(p): Path<String>,
    Query(q): Query<CandleQ>,
) -> ApiResult {
    let id = sym(&p)?;
    let inst = &INSTRUMENTS[id.0 as usize];
    candle_rows(&s, inst.symbol, inst.qty_decimals, q).await
}

async fn index_candles(
    State(s): State<Shared>,
    Path(p): Path<String>,
    Query(q): Query<CandleQ>,
) -> ApiResult {
    if p != INDEX_SYMBOL {
        return Err(ApiError::unknown_symbol());
    }
    candle_rows(&s, INDEX_SYMBOL, 0, q).await
}

async fn news(State(s): State<Shared>, Query(q): Query<PageQ>) -> ApiResult {
    let limit = int_param(&q.limit, "limit", 1, 200, 50)?;
    let before = id_param(&q.before, "before")?;
    if let Some(sy) = &q.symbol {
        sym(sy)?;
    }
    let rows = crate::db::news(&s.pool, q.symbol.as_deref(), before, limit).await?;
    Ok(Json(Value::Array(
        rows.iter()
            .map(|r| {
                json!({
                    "id": r.get::<i64, _>("id").to_string(),
                    "ts": r.get::<i64, _>("ts"),
                    "symbols": r.get::<Vec<String>, _>("symbols"),
                    "headline": r.get::<String, _>("headline"),
                })
            })
            .collect(),
    )))
}

async fn account(State(s): State<Shared>, h: HeaderMap) -> ApiResult {
    let id = resolve(&s, &member(&h)?).await?;
    let v = s.actor.call(move |c| c.account_json(id)).await?;
    v.map(Json).ok_or_else(|| reject(Reject::UnknownAccount))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderBody {
    symbol: String,
    side: String,
    #[serde(rename = "type")]
    ty: String,
    qty: String,
    price: Option<String>,
    tif: String,
    post_only: Option<bool>,
    client_order_id: Option<String>,
}

fn parse_order(b: OrderBody, account: AccountId) -> Result<NewOrder, ApiError> {
    let symbol = sym(&b.symbol)?;
    let inst = &INSTRUMENTS[symbol.0 as usize];
    let side = match b.side.as_str() {
        "buy" => Side::Buy,
        "sell" => Side::Sell,
        _ => return Err(ApiError::bad("invalid_request", "side must be buy or sell")),
    };
    let tif = match b.tif.as_str() {
        "gtc" => TimeInForce::Gtc,
        "ioc" => TimeInForce::Ioc,
        "day" => TimeInForce::Day,
        _ => {
            return Err(ApiError::bad(
                "invalid_request",
                "tif must be gtc, ioc or day",
            ))
        }
    };
    let qty = parse_units(&b.qty, inst.qty_decimals)
        .filter(|q| *q > 0)
        .ok_or_else(|| {
            ApiError::bad(
                "invalid_qty",
                format!(
                    "qty must be positive with at most {} decimals",
                    inst.qty_decimals
                ),
            )
        })?;
    let ty = match (b.ty.as_str(), &b.price) {
        ("limit", Some(p)) => OrderType::Limit {
            price: parse_units(p, 2).filter(|p| *p > 0).ok_or_else(|| {
                ApiError::bad(
                    "invalid_price",
                    "price must be positive with at most 2 decimals",
                )
            })?,
        },
        ("market", None) => OrderType::Market,
        _ => {
            return Err(ApiError::bad(
                "invalid_request",
                "A limit order needs a price and a market order takes none.",
            ))
        }
    };
    if let Some(c) = &b.client_order_id {
        if c.is_empty()
            || c.len() > 64
            || !c
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b"_.:-".contains(&x))
        {
            return Err(ApiError::bad(
                "invalid_request",
                "clientOrderId must be 1-64 of [A-Za-z0-9_.:-]",
            ));
        }
    }
    Ok(NewOrder {
        account,
        symbol,
        side,
        ty,
        qty,
        tif,
        post_only: b.post_only.unwrap_or(false),
        client_order_id: b.client_order_id,
    })
}

async fn place_order(
    State(s): State<Shared>,
    h: HeaderMap,
    body: Result<Json<OrderBody>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let user = member(&h)?;
    let Json(b) = body.map_err(|e| ApiError::bad("invalid_request", e.body_text()))?;
    let id = resolve(&s, &user).await?;
    Ok((StatusCode::CREATED, Json(submit_order(&s, id, b).await?)))
}

/// Validates and submits an order for `id` (REST and colocated entry share this path).
pub async fn submit_order(s: &Shared, id: AccountId, b: OrderBody) -> Result<Value, ApiError> {
    let order = parse_order(b, id)?;
    if s.lag.lagging(now_ms()) {
        // Acknowledging an order Postgres cannot keep would lose it on the next restart.
        return Err(ApiError::new(
            StatusCode::SERVICE_UNAVAILABLE,
            "exchange_unavailable",
            "The exchange is catching up; try again shortly.",
        ));
    }
    s.actor
        .call(move |c: &mut Core| {
            // A rollover between `resolve` and here would leave `id` in the settled season.
            if c.season_closed || !c.state.users.contains_key(&id) {
                return Err(ApiError::bad(
                    "market_closed",
                    "The season is closing; try again shortly.",
                ));
            }
            let oid = c
                .run(Cmd::Submit {
                    order,
                    now: now_ms(),
                })
                .map_err(reject)?
                .expect("accepted");
            let m = c
                .state
                .orders
                .get(&oid)
                .or_else(|| c.ended.get(&oid))
                .expect("order known");
            Ok(m.json())
        })
        .await?
}

/// Cancels one of `id`'s open orders and returns it.
pub async fn cancel_order(s: &Shared, id: AccountId, oid: u64) -> Result<Value, ApiError> {
    s.actor
        .call(move |c| {
            c.run(Cmd::Cancel {
                account: id,
                order_id: oid,
                now: now_ms(),
            })
            .map_err(reject)?;
            Ok::<_, ApiError>(c.ended.get(&oid).expect("cancelled order recorded").json())
        })
        .await?
}

/// Cancels all of `id`'s open orders (in one symbol) and returns `{cancelled}`.
pub async fn cancel_all_orders(
    s: &Shared,
    id: AccountId,
    symbol: Option<&str>,
) -> Result<Value, ApiError> {
    let symbol = symbol.map(sym).transpose()?;
    let n = s
        .actor
        .call(move |c| {
            let _ = c.run(Cmd::CancelAll {
                account: id,
                symbol,
                now: now_ms(),
            });
            c.ended.len()
        })
        .await?;
    Ok(json!({ "cancelled": n }))
}

#[derive(Deserialize)]
struct OrdersQ {
    status: Option<String>,
    symbol: Option<String>,
    limit: Option<String>,
}

async fn list_orders(State(s): State<Shared>, h: HeaderMap, Query(q): Query<OrdersQ>) -> ApiResult {
    let id = resolve(&s, &member(&h)?).await?;
    let limit = int_param(&q.limit, "limit", 1, 500, 100)? as usize;
    if let Some(sy) = &q.symbol {
        sym(sy)?;
    }
    let all = match q.status.as_deref() {
        None | Some("open") => false,
        Some("all") => true,
        _ => {
            return Err(ApiError::bad(
                "invalid_request",
                "status must be open or all",
            ))
        }
    };
    let sym_f = q.symbol.clone();
    let live: Vec<crate::state::OrderMeta> = s
        .actor
        .call(move |c| {
            c.open_orders(id, sym_f.as_deref())
                .into_iter()
                .cloned()
                .collect()
        })
        .await?;
    let mut out = live.clone();
    if all {
        let seen: std::collections::HashSet<u64> = live.iter().map(|o| o.id).collect();
        out.extend(
            crate::db::orders(&s.pool, id, q.symbol.as_deref(), limit as i64)
                .await?
                .into_iter()
                .filter(|o| !seen.contains(&o.id)),
        );
        out.sort_by_key(|o| std::cmp::Reverse(o.id));
    }
    out.truncate(limit);
    Ok(Json(Value::Array(out.iter().map(|o| o.json()).collect())))
}

async fn cancel_one(State(s): State<Shared>, h: HeaderMap, Path(p): Path<String>) -> ApiResult {
    let oid: u64 = p.parse().map_err(|_| reject(Reject::NotFound))?;
    let id = resolve(&s, &member(&h)?).await?;
    Ok(Json(cancel_order(&s, id, oid).await?))
}

async fn cancel_all(State(s): State<Shared>, h: HeaderMap, Query(q): Query<OrdersQ>) -> ApiResult {
    let id = resolve(&s, &member(&h)?).await?;
    Ok(Json(cancel_all_orders(&s, id, q.symbol.as_deref()).await?))
}

async fn fills(State(s): State<Shared>, h: HeaderMap, Query(q): Query<PageQ>) -> ApiResult {
    let id = resolve(&s, &member(&h)?).await?;
    let limit = int_param(&q.limit, "limit", 1, 500, 100)?;
    let before = id_param(&q.before, "before")?;
    if let Some(sy) = &q.symbol {
        sym(sy)?;
    }
    let rows = crate::db::fills(&s.pool, id, q.symbol.as_deref(), before, limit).await?;
    Ok(Json(Value::Array(
        rows.iter()
            .map(|r| {
                let symbol: String = r.get("symbol");
                json!({
                    "id": r.get::<i64, _>("id").to_string(),
                    "orderId": r.get::<i64, _>("order_id").to_string(),
                    "side": r.get::<String, _>("side"),
                    "px": cents(r.get("price")),
                    "qty": dec(r.get::<i64, _>("qty") as i128, qty_decimals(&symbol)),
                    "fee": cents(r.get("fee")),
                    "liquidity": r.get::<String, _>("liquidity"),
                    "ts": r.get::<i64, _>("ts"),
                    "symbol": symbol,
                })
            })
            .collect(),
    )))
}

#[derive(Deserialize)]
struct SeasonQ {
    season: Option<String>,
}

async fn leaderboard(State(s): State<Shared>, Query(q): Query<SeasonQ>) -> ApiResult {
    let current = s.actor.call(|c| c.season.id).await?;
    let season = id_param(&q.season, "season")?.unwrap_or(current);
    let rows = crate::db::leaderboard_accounts(&s.pool, season).await?;
    let mut ranked: Vec<(String, i64)> = if season == current {
        s.actor
            .call(move |c| {
                rows.into_iter()
                    .map(|(a, u, cash)| (u, c.equity(a).unwrap_or(cash)))
                    .collect()
            })
            .await?
    } else {
        rows.into_iter().map(|(_, u, cash)| (u, cash)).collect()
    };
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked.truncate(100);
    Ok(Json(Value::Array(
        ranked
            .iter()
            .enumerate()
            .map(|(i, (u, eq))| {
                json!({
                    "rank": i + 1,
                    "userId": u,
                    // Percent with 2 decimals: (equity - start) / start * 100.
                    "returnPct": dec((*eq - START_CASH) as i128 * 10_000 / START_CASH as i128, 2),
                    "equity": cents(*eq),
                })
            })
            .collect(),
    )))
}

async fn season(State(s): State<Shared>) -> ApiResult {
    Ok(Json(s.actor.call(|c| c.season.json()).await?))
}

/// Firm stats as of 15 minutes ago (spec: published late so live inventory cannot leak the value).
async fn firms(State(s): State<Shared>) -> ApiResult {
    let v = s
        .actor
        .call(|c| {
            let cutoff = now_ms() - FIRM_DELAY_MS;
            let Some((ts, stats)) = c.state.firm_samples.iter().rev().find(|(t, _)| *t <= cutoff) else {
                return vec![];
            };
            stats
                .iter()
                .map(|f| {
                    json!({
                        "id": f.id, "name": f.name, "instruments": f.instruments,
                        "equity": cents(f.equity), "pnlDay": cents(f.pnl_day), "pnlSeason": cents(f.pnl_season),
                        "volume": cents(f.volume), "marketSharePct": dec(f.market_share_bp as i128, 2),
                        "avgSpreadBp": format!("{:.2}", f.avg_spread_bp), "asOf": ts,
                    })
                })
                .collect()
        })
        .await?;
    Ok(Json(Value::Array(v)))
}
