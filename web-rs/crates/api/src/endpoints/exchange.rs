//! `/api/v1/exchange/*` and the trade-share preview: the edge in front of rmx-server, the exchange's engine
//! (`lib/exchange/api.server.ts`, `client.server.ts`, `contracts.ts`, `trade-share.ts`, `trade-share.server.ts`,
//! `stream-token.server.ts`). The engine alone matches orders and moves money: nothing here writes a coin or an order.
//!
//! These routes take three kinds of caller: a developer key (the whole of `withDeveloperApi`), the site's session, and
//! nobody for market data. A key always wins over a cookie. The member the engine acts for is the one authenticated
//! here and nothing a request says.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use base64::Engine;
use bytes::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use http::{HeaderMap, HeaderName, Method, Request, StatusCode, header};
use http_body_util::Full;
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::client_ip::client_ip;
use crate::developer::{self, Dev};
use crate::endpoint::{
    BODY_PATIENCE, Ctx, Endpoint, Query, RawBody, Unread, decode, endpoint, is_cross_site, read_body,
};
use crate::entitle::{self, Tier};
use crate::fail::Fail;
use crate::idempotency::{self, Claim};
use crate::js::{self, At, Json};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::{outbound, session, visible};

const DEFAULT_URL: &str = "http://exchange:7020";
/// A member waiting on a dead engine sees "offline" fast. For the whole call, the body too.
const PATIENCE: Duration = Duration::from_millis(2500);
const MOST_ANSWER: usize = 16 << 20;
/// `DEFAULT_JSON_LIMIT`.
const MOST_BODY: usize = 1_000_000;
const AWAY: &str = "The exchange is unavailable. Try again shortly.";

// ─── The engine ──────────────────────────────────────────────────────────

/// rmx-server could not be reached, timed out, is not configured, or answered what it should not.
struct Unavailable(String);

enum Stop {
    Unavailable(Unavailable),
    Fail(Fail),
}

impl From<Unavailable> for Stop {
    fn from(why: Unavailable) -> Stop {
        Stop::Unavailable(why)
    }
}

impl From<Fail> for Stop {
    fn from(failed: Fail) -> Stop {
        Stop::Fail(failed)
    }
}

enum Upstream {
    /// The status, and the body unless it is a 204.
    Ok(u16, Option<Json>),
    /// The engine's own refusal (a 4xx): status, code, message.
    Refused(u16, String, String),
}

struct Call {
    method: Method,
    path: String,
    query: Vec<(&'static str, String)>,
    body: Option<String>,
}

fn read(path: impl Into<String>) -> Call {
    Call { method: Method::GET, path: path.into(), query: Vec::new(), body: None }
}

fn secret() -> String {
    std::env::var("RMX_INTERNAL_SECRET").unwrap_or_default()
}

/// `rmxRequest`. The headers are made here from nothing: nothing of the caller's request goes on.
async fn request(call: Call, member: Option<&str>) -> Result<Upstream, Stop> {
    let secret = secret();
    if secret.is_empty() {
        return Err(Unavailable("RMX_INTERNAL_SECRET is not set".into()).into());
    }
    let base = std::env::var("RMX_URL").ok().filter(|url| !url.is_empty());
    let mut url = url::Url::parse(base.as_deref().unwrap_or(DEFAULT_URL))
        .and_then(|base| base.join(&call.path))
        .map_err(|error| Fail::broke(format!("RMX_URL: {error}")))?;
    if !call.query.is_empty() {
        url.query_pairs_mut().extend_pairs(&call.query);
    }
    let mut asked = Request::builder()
        .method(call.method)
        .uri(url.as_str())
        .header("x-rmx-internal", &secret)
        .header(header::ACCEPT, "application/json");
    if let Some(member) = member.filter(|member| !member.is_empty()) {
        asked = asked.header("x-rmx-account", member);
    }
    if call.body.is_some() {
        asked = asked.header(header::CONTENT_TYPE, "application/json");
    }
    let asked = asked
        .body(Full::new(Bytes::from(call.body.unwrap_or_default())))
        .map_err(|error| Unavailable(error.to_string()))?;
    let answered = tokio::time::timeout(PATIENCE, async {
        let response = outbound::send(asked, PATIENCE).await?;
        let status = response.status().as_u16();
        if status >= 500 {
            return Ok::<_, Fail>((status, Bytes::new()));
        }
        Ok((status, outbound::read(response.into_body(), MOST_ANSWER, PATIENCE).await?))
    })
    .await;
    let (status, body) = match answered {
        Ok(Ok(answered)) => answered,
        Ok(Err(_)) => return Err(Unavailable("fetch failed".into()).into()),
        Err(_) => return Err(Unavailable("TimeoutError".into()).into()),
    };
    // `redirect: 'error'`.
    if status >= 500 || matches!(status, 301 | 302 | 303 | 307 | 308) {
        return Err(Unavailable(format!("upstream {status}")).into());
    }
    let text = decode(&body);
    let json = if text.is_empty() {
        Json::Null
    } else {
        Json::parse(text.as_bytes()).ok_or_else(|| Unavailable("upstream sent non-JSON".into()))?
    };
    if !(200..300).contains(&status) {
        let (code, message) = upstream_error(&json)
            .unwrap_or_else(|| ("invalid_request".into(), "The exchange refused the request.".into()));
        return Ok(Upstream::Refused(status, code, message));
    }
    Ok(Upstream::Ok(status, (status != 204).then_some(json)))
}

/// `upstreamError`.
fn upstream_error(json: &Json) -> Option<(String, String)> {
    let error = json.get("error")?;
    let code = error.get("code")?.as_str()?;
    let plain = |c: u8| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_';
    let named = code.len() <= 64 && code.bytes().all(plain) && code.starts_with(|c: char| c.is_ascii_lowercase());
    if !named {
        return None;
    }
    let message = match error.get("message") {
        None => code,
        Some(message) => message.as_str().filter(|message| js::points(message) <= 500)?,
    };
    Some((code.to_owned(), message.to_owned()))
}

// ─── What the engine answers (`contracts.ts`) ────────────────────────────

/// A zod schema, as far as the responses need one. What is not named is left out.
enum S {
    Str,
    Bool,
    Decimal,
    /// `union([number().int(), string()])`.
    Ts,
    /// Digits or a small number, a string from here on.
    Id,
    Seq,
    /// `union([number(), decimal])`.
    Ratio,
    Int(i64, i64),
    OneOf(&'static [&'static str]),
    Null(&'static S),
    List(&'static S),
    /// A price level: two decimals.
    Level,
    Of(&'static [Field]),
}

struct Field(&'static str, &'static S, bool);

const fn must(name: &'static str, of: &'static S) -> Field {
    Field(name, of, false)
}
const fn may(name: &'static str, of: &'static S) -> Field {
    Field(name, of, true)
}

const SAFE: f64 = 9_007_199_254_740_991.0;

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit())
}

/// `^\d+(\.\d+)?$`.
fn positive(text: &str) -> bool {
    match text.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(text),
    }
}

fn decimal(text: &str) -> bool {
    positive(text.strip_prefix('-').unwrap_or(text))
}

fn whole(n: f64) -> bool {
    n.is_finite() && n.fract() == 0.0 && n.abs() <= SAFE
}

fn written(n: f64) -> String {
    ryu_js::Buffer::new().format(n).to_owned()
}

/// `schema.safeParse(value).data`.
fn shape(of: &S, value: &Json) -> Option<Json> {
    let text = value.as_str();
    let number = value.as_f64();
    let kept = |ok: bool| ok.then(|| value.clone());
    match of {
        S::Str => kept(text.is_some()),
        S::Bool => kept(value.as_bool().is_some()),
        S::Decimal => kept(text.is_some_and(decimal)),
        S::Ts => kept(text.is_some() || number.is_some_and(whole)),
        S::Id => match (text, number) {
            (Some(text), _) if digits(text) => Some(value.clone()),
            (_, Some(n)) if whole(n) && n >= 0.0 => Some(Json::String(written(n))),
            _ => None,
        },
        S::Seq => kept(text.is_some_and(digits) || number.is_some_and(whole)),
        S::Ratio => kept(text.is_some_and(decimal) || number.is_some_and(f64::is_finite)),
        S::Int(least, most) => kept(number.is_some_and(|n| whole(n) && n >= *least as f64 && n <= *most as f64)),
        S::OneOf(names) => kept(text.is_some_and(|text| names.contains(&text))),
        S::Null(of) => {
            if value.is_null() {
                Some(Json::Null)
            } else {
                shape(of, value)
            }
        }
        S::List(of) => value.as_array()?.iter().map(|one| shape(of, one)).collect::<Option<Vec<_>>>().map(Json::Array),
        S::Level => {
            let pair = value.as_array()?;
            kept(pair.len() == 2 && pair.iter().all(|one| one.as_str().is_some_and(decimal)))
        }
        S::Of(fields) => {
            value.as_object()?;
            let mut out = Vec::with_capacity(fields.len());
            for Field(name, of, optional) in *fields {
                match value.get(name) {
                    Some(one) => out.push(((*name).to_owned(), shape(of, one)?)),
                    None if *optional => {}
                    None => return None,
                }
            }
            Some(Json::Object(out))
        }
    }
}

const SIDE: S = S::OneOf(&["buy", "sell"]);
const ORDER_TYPE: S = S::OneOf(&["limit", "market"]);
const TIF: S = S::OneOf(&["gtc", "ioc", "day"]);
const COUNT: S = S::Int(0, i64::MAX);

const MARKET: S = S::Of(&[
    must("symbol", &S::Str),
    must("name", &S::Str),
    must("kind", &S::OneOf(&["stock", "crypto"])),
    must("sector", &S::Str),
    must("tickSize", &S::Decimal),
    must("qtyDecimals", &S::Int(0, 8)),
    must("status", &S::OneOf(&["open", "closed"])),
    must("nextChange", &S::Null(&S::Ts)),
]);
const MARKETS: S = S::List(&MARKET);
const MAYBE: S = S::Null(&S::Decimal);
const TICKER: S = S::Of(&[
    must("symbol", &S::Str),
    must("last", &MAYBE),
    must("bid", &MAYBE),
    must("ask", &MAYBE),
    must("bidSize", &MAYBE),
    must("askSize", &MAYBE),
    must("sessionOpen", &S::Bool),
    must("high", &MAYBE),
    must("low", &MAYBE),
    must("volume", &S::Decimal),
    must("change", &MAYBE),
    must("changePct", &MAYBE),
    must("ts", &S::Ts),
]);
const BOOK: S = S::Of(&[
    must("seq", &S::Seq),
    must("ts", &S::Ts),
    must("bids", &S::List(&S::Level)),
    must("asks", &S::List(&S::Level)),
]);
const TRADES: S = S::List(&S::Of(&[
    must("id", &S::Id),
    must("px", &S::Decimal),
    must("qty", &S::Decimal),
    must("aggressor", &SIDE),
    must("ts", &S::Ts),
]));
const CANDLES: S = S::List(&S::Of(&[
    must("t", &S::Ts),
    must("o", &S::Decimal),
    must("h", &S::Decimal),
    must("l", &S::Decimal),
    must("c", &S::Decimal),
    must("v", &S::Decimal),
]));
const NEWS: S = S::List(&S::Of(&[
    must("id", &S::Id),
    must("ts", &S::Ts),
    must("symbols", &S::List(&S::Str)),
    must("headline", &S::Str),
]));
const SEASON: S = S::Of(&[must("id", &S::Id), must("startsAt", &S::Ts), must("endsAt", &S::Ts)]);
const ACCOUNT: S = S::Of(&[
    must("cash", &S::Decimal),
    must("reserved", &S::Decimal),
    must("equity", &S::Decimal),
    must(
        "positions",
        &S::List(&S::Of(&[
            must("symbol", &S::Str),
            must("qty", &S::Decimal),
            must("avgPx", &S::Decimal),
            must("last", &MAYBE),
            must("unrealizedPnl", &S::Decimal),
            may("side", &S::OneOf(&["long", "short"])),
            may("realizedPnl", &S::Decimal),
            may("locked", &S::Decimal),
            may("buyInPx", &MAYBE),
        ])),
    ),
    must("season", &SEASON),
    must("feeTier", &S::Int(0, 3)),
    must("volume30d", &S::Decimal),
    must("nextTierAt", &MAYBE),
    may("marginUsed", &S::Decimal),
    may("available", &S::Decimal),
    may("shortValue", &S::Decimal),
    may("maintenance", &S::Decimal),
    may("marginStatus", &S::OneOf(&["none", "ok", "warning", "buy_in"])),
    may("realizedPnl", &S::Decimal),
    may("borrowFees", &S::Decimal),
    may("borrowRatePct", &S::Decimal),
    may(
        "lastBuyIn",
        &S::Null(&S::Of(&[
            must("symbol", &S::Str),
            must("qty", &S::Decimal),
            must("mark", &S::Decimal),
            must("ts", &S::Ts),
        ])),
    ),
]);
const ORDER: S = S::Of(&[
    must("id", &S::Id),
    may("clientOrderId", &S::Null(&S::Str)),
    must("symbol", &S::Str),
    must("side", &SIDE),
    must("type", &ORDER_TYPE),
    may("price", &MAYBE),
    must("qty", &S::Decimal),
    may("filledQty", &S::Decimal),
    must("tif", &TIF),
    may("postOnly", &S::Bool),
    must("status", &S::OneOf(&["open", "filled", "cancelled", "expired", "rejected"])),
    may("createdAt", &S::Ts),
    may("updatedAt", &S::Ts),
]);
const ORDERS: S = S::List(&ORDER);
const CANCELLED: S = S::Of(&[must("cancelled", &COUNT)]);
const FILLS: S = S::List(&S::Of(&[
    must("id", &S::Id),
    must("orderId", &S::Id),
    must("symbol", &S::Str),
    must("side", &SIDE),
    must("px", &S::Decimal),
    must("qty", &S::Decimal),
    must("fee", &S::Decimal),
    must("liquidity", &S::OneOf(&["maker", "taker"])),
    must("ts", &S::Ts),
]));
const LEADERBOARD: S = S::List(&S::Of(&[
    must("rank", &S::Int(1, i64::MAX)),
    must("userId", &S::Str),
    must("returnPct", &S::Ratio),
    must("equity", &S::Decimal),
]));
const FIRMS: S = S::List(&S::Of(&[
    must("id", &S::Str),
    must("name", &S::Str),
    must("instruments", &S::List(&S::Str)),
    must("equity", &S::Decimal),
    must("pnlDay", &S::Decimal),
    must("pnlSeason", &S::Decimal),
    must("volume", &S::Decimal),
    must("marketSharePct", &S::Decimal),
    must("avgSpreadBp", &S::Decimal),
    must("asOf", &S::Ts),
]));
/// A call whose 2xx body must match `of`.
async fn ask(call: Call, member: Option<&str>, of: &S) -> Result<Upstream, Stop> {
    Ok(match request(call, member).await? {
        Upstream::Ok(status, Some(json)) => {
            let data =
                shape(of, &json).ok_or_else(|| Unavailable("upstream response does not match the contract".into()))?;
            Upstream::Ok(status, Some(data))
        }
        other => other,
    })
}

// ─── The caller ──────────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
enum Access {
    Market,
    Account,
    Trade,
}

impl Access {
    fn name(self) -> &'static str {
        match self {
            Access::Market => "market",
            Access::Account => "account",
            Access::Trade => "trade",
        }
    }

    fn scope(self) -> &'static str {
        match self {
            Access::Market => "read:market",
            Access::Account => "read:account",
            Access::Trade => "trade:orders",
        }
    }

    /// `LIMITS`.
    fn limit(self) -> (f64, Duration) {
        match self {
            Access::Market | Access::Account => (20.0, Duration::from_millis(1000)),
            Access::Trade => (20.0, Duration::from_millis(2000)),
        }
    }
}

/// How an answer is dressed: a key's, or the session's.
enum Say {
    Key(Box<Dev>),
    Session(String),
}

impl Say {
    fn session_reply(request_id: &str, status: u16, body: Vec<u8>) -> Reply {
        let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut reply = Reply { stream: None, status, headers: HeaderMap::new(), body: body.into() };
        reply = reply.header(header::CONTENT_TYPE, "application/json");
        reply = reply.header(HeaderName::from_static("x-request-id"), request_id);
        for (name, value) in developer::CORS {
            reply = reply.header(HeaderName::from_static(name), value);
        }
        reply
    }

    fn json<T: Serialize + ?Sized>(&self, status: u16, value: &T) -> Result<Reply, Fail> {
        match self {
            Say::Key(dev) => dev.json_as(status, value),
            Say::Session(id) => Ok(Self::session_reply(id, status, js::stringify(value)?)),
        }
    }

    fn error(&self, app: &crate::App, code: &str, message: &str, status: u16) -> Reply {
        match self {
            Say::Key(dev) => dev.error_as(code, message, status),
            Say::Session(id) => refused(app, id, code, message, status),
        }
    }

    fn no_content(&self) -> Reply {
        match self {
            Say::Key(dev) => dev.no_content(),
            Say::Session(id) => {
                let mut reply = Self::session_reply(id, 204, Vec::new());
                reply.headers.insert(header::CONTENT_TYPE, http::HeaderValue::from_static(""));
                reply
            }
        }
    }
}

/// `errorBody`, for the session's path.
fn refused(app: &crate::App, request_id: &str, code: &str, message: &str, status: u16) -> Reply {
    #[derive(Serialize)]
    struct Body<'a> {
        error: Said<'a>,
    }
    #[derive(Serialize)]
    struct Said<'a> {
        #[serde(rename = "type")]
        kind: &'a str,
        code: &'a str,
        message: &'a str,
        request_id: &'a str,
    }
    let kind = app.build.developer.error_types.get(code).map_or("api_error", String::as_str);
    let body = Body { error: Said { kind, code, message, request_id } };
    Say::session_reply(request_id, status, js::stringify(&body).unwrap_or_default())
}

/// What a route has at hand (`ExchangeCtx`).
struct Edge {
    app: Arc<crate::App>,
    say: Say,
    /// None only on anonymous market data.
    member: Option<String>,
    can_trade: bool,
    params: crate::paths::Params,
    query: Query,
    body: Bytes,
}

impl Edge {
    fn json<T: Serialize + ?Sized>(&self, value: &T) -> Result<Reply, Fail> {
        self.say.json(200, value)
    }

    fn error(&self, code: &str, message: &str, status: u16) -> Reply {
        self.say.error(&self.app, code, message, status)
    }

    fn invalid(&self, message: &str) -> Reply {
        self.error("invalid_request", message, 400)
    }

    fn param(&self, name: &str) -> &str {
        self.params.iter().find(|(known, _)| *known == name).map_or("", |(_, value)| value)
    }

    /// `forward`, up to the answer.
    fn answer(&self, upstream: Upstream) -> Result<Reply, Fail> {
        match upstream {
            Upstream::Refused(status, code, message) => Ok(self.error(&code, &message, status)),
            Upstream::Ok(_, None | Some(Json::Null)) => Ok(self.say.no_content()),
            Upstream::Ok(status, Some(data)) => self.say.json(status, &data),
        }
    }

    async fn forward(&self, call: Call, of: &S) -> Result<Reply, Stop> {
        Ok(self.answer(ask(call, self.member.as_deref(), of).await?)?)
    }
}

type Work = Pin<Box<dyn Future<Output = Result<Reply, Stop>> + Send>>;
type Handler = Arc<dyn Fn(Edge) -> Work + Send + Sync>;

/// Runs the handler, an engine that cannot be reached being 503 `exchange_unavailable`.
async fn run(handler: Handler, edge: Edge) -> Result<Reply, Fail> {
    let app = edge.app.clone();
    let say = match &edge.say {
        Say::Session(id) => Ok(id.clone()),
        Say::Key(dev) => Err(dev.error_as("exchange_unavailable", AWAY, 503)),
    };
    match handler(edge).await {
        Ok(reply) => Ok(reply),
        Err(Stop::Unavailable(why)) => {
            eprintln!("[exchange] exchange unavailable: {}", why.0);
            let reply = match say {
                Ok(id) => refused(&app, &id, "exchange_unavailable", AWAY, 503),
                Err(reply) => reply,
            };
            Ok(reply.header(header::RETRY_AFTER, "5"))
        }
        Err(Stop::Fail(failed)) => Err(failed),
    }
}

async fn limited(app: &crate::App, bucket: Option<Access>, access: Access, identity: &str) -> Option<i64> {
    // Signed-out market data, per address.
    let (most, window) = bucket.map_or((10.0, Duration::from_millis(5000)), Access::limit);
    let spent = app.limiter.spend(&format!("exchange-{}:{identity}", access.name()), most, window, false).await;
    (!spent.allowed).then_some(spent.retry_after)
}

/// `exchangeHandler`.
fn exchange(
    method: Method,
    path: &'static str,
    access: Access,
    idempotent: bool,
    handler: impl Fn(Edge) -> Work + Send + Sync + 'static,
) -> Endpoint {
    let handler: Handler = Arc::new(handler);
    let mut options = developer::scope(access.scope());
    if idempotent {
        options = options.idempotent();
    }
    endpoint(method, path, move |ctx: Ctx, (): ()| {
        let handler = handler.clone();
        async move {
            let bearer = ctx.header("authorization").is_some_and(|auth| {
                auth.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("bearer"))
                    && auth[6..].chars().next().is_some_and(js::is_space)
            });
            if bearer || ctx.headers.contains_key("x-api-key") {
                let run_it = move |dev: Dev| keyed(access, handler.clone(), dev);
                return developer::guarded(ctx, options, Arc::new(run_it)).await;
            }
            let id = format!("req_{}", crate::id::hex::<12>());
            let app = ctx.app.clone();
            match via_session(ctx, access, idempotent, handler, &id).await {
                Ok(reply) => Ok(reply),
                Err(failed) => {
                    let why = match &failed {
                        Fail::Broke(broke) => broke.why.as_str(),
                        _ => "it gave up",
                    };
                    eprintln!("[exchange] handler error: {why}");
                    Ok(refused(&app, &id, "internal_error", "Something went wrong handling the request.", 500))
                }
            }
        }
    })
    .reads_itself()
}

async fn keyed(access: Access, handler: Handler, dev: Dev) -> Result<Reply, Fail> {
    if let Some(retry) = limited(&dev.ctx.app, Some(access), access, &format!("key:{}", dev.key_id)).await {
        let reply = dev.error_as("rate_limited", "Too many exchange requests. Slow down.", 429);
        return Ok(reply.header(header::RETRY_AFTER, &retry.to_string()));
    }
    let edge = Edge {
        app: dev.ctx.app.clone(),
        member: Some(dev.user_id.clone()),
        can_trade: dev.has_scope(Access::Trade.scope()),
        params: dev.ctx.params.clone(),
        query: dev.ctx.query.clone(),
        body: dev.body.clone(),
        say: Say::Key(Box::new(dev)),
    };
    run(handler, edge).await
}

async fn via_session(
    mut ctx: Ctx,
    access: Access,
    idempotent: bool,
    handler: Handler,
    id: &str,
) -> Result<Reply, Fail> {
    let app = ctx.app.clone();
    let cookie = ctx.cookie();
    // An order from another *.rmhstudios.com page would carry the member's cookie.
    if is_cross_site(&app, &ctx.method, &ctx.headers, &cookie) {
        return Ok(refused(&app, id, "forbidden", "Cross-site requests cannot use your session.", 403));
    }
    let mut body = Bytes::new();
    if ctx.method != Method::GET && ctx.method != Method::HEAD {
        let declared = ctx.header("content-length").map_or(0.0, |length| js::number(&length));
        let unread: Option<RawBody> = ctx.body.get_mut().unwrap_or_else(PoisonError::into_inner).take();
        let read = match (declared.is_finite() && declared > MOST_BODY as f64, unread) {
            (true, _) => Err(Unread::TooLong),
            (false, Some(unread)) => read_body::<RawBody>(unread, MOST_BODY, BODY_PATIENCE).await,
            (false, None) => Ok(Bytes::new()),
        };
        match read {
            Ok(read) => body = read,
            Err(Unread::TooLong) => {
                let message = format!("Request body is larger than {MOST_BODY} bytes.");
                return Ok(refused(&app, id, "payload_too_large", &message, 413));
            }
            Err(Unread::TooSlow) => return Ok(Reply::error(408, "Request Timeout")),
            Err(Unread::Broken) => {}
        }
    }
    // A session that cannot be looked up is none. A banned member is not told apart here, as in Node.
    let member = session::of(&app, &cookie, matches!(ctx.method, Method::GET | Method::HEAD))
        .await
        .ok()
        .flatten()
        .map(|known| known.user.id);
    if member.is_none() && access != Access::Market {
        return Ok(refused(&app, id, "missing_key", "Sign in or send an API key.", 401));
    }
    let retry = match &member {
        Some(member) => limited(&app, Some(access), access, &format!("user:{member}")).await,
        None => {
            let ip = developer::address::limited(&client_ip(&ctx.headers, app.trusted_hops));
            limited(&app, None, access, &format!("ip:{ip}")).await
        }
    };
    if let Some(retry) = retry {
        let reply = refused(&app, id, "rate_limited", "Too many exchange requests. Slow down.", 429);
        return Ok(reply.header(header::RETRY_AFTER, &retry.to_string()));
    }
    let again = if idempotent && member.is_some() {
        ctx.header("idempotency-key").map(|key| js::trim(&key).to_owned()).filter(|key| !key.is_empty())
    } else {
        None
    };
    let path = developer::pathname(&ctx.path);
    let method = ctx.method.clone();
    let hash = idempotency::hash(&decode(&body));
    let edge = Edge {
        app: app.clone(),
        say: Say::Session(id.to_owned()),
        can_trade: member.is_some(),
        member: member.clone(),
        params: ctx.params.clone(),
        query: ctx.query.clone(),
        body,
    };
    let Some((again, member)) = again.zip(member) else { return run(handler, edge).await };
    match idempotency::claim(&app, &member, &again, method.as_str(), &path, &hash).await {
        Claim::Ours => {}
        Claim::TooLong => {
            let message = "Idempotency-Key must be at most 255 characters.";
            return Ok(refused(&app, id, "invalid_request", message, 400));
        }
        Claim::Other => {
            let message = "This Idempotency-Key was already used with a different request body.";
            return Ok(refused(&app, id, "idempotency_conflict", message, 409));
        }
        Claim::Running => {
            let message = "This request is already being processed.";
            let reply = refused(&app, id, "idempotency_conflict", message, 409);
            return Ok(reply.header(header::RETRY_AFTER, "1"));
        }
        Claim::Again { status, body } => {
            let status = u16::try_from(status).ok().and_then(|status| StatusCode::from_u16(status).ok());
            let status = status.unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            let mut reply = Reply { stream: None, status, headers: HeaderMap::new(), body: body.into() };
            reply = reply.header(header::CONTENT_TYPE, "application/json");
            reply = reply.header(HeaderName::from_static("idempotency-replayed"), "true");
            for (name, value) in developer::CORS {
                reply = reply.header(HeaderName::from_static(name), value);
            }
            return Ok(reply);
        }
    }
    match run(handler, edge).await {
        Ok(reply) => {
            idempotency::record(&app, &member, &again, reply.status.as_u16(), &reply.body).await;
            Ok(reply)
        }
        Err(failed) => {
            idempotency::release(&app, &member, &again).await;
            Err(failed)
        }
    }
}

// ─── What the routes take ────────────────────────────────────────────────

/// What zod says of the first thing that is wrong.
type Said = String;

fn one_of(value: Option<&str>, names: &[&str]) -> Result<String, Said> {
    match value.filter(|value| names.contains(value)) {
        Some(value) => Ok(value.to_owned()),
        None => Err(format!(
            "Invalid option: expected one of {}",
            names.iter().map(|name| format!("\"{name}\"")).collect::<Vec<_>>().join("|")
        )),
    }
}

/// `z.coerce.number().int().min(least).max(most)`.
fn counted(query: &Query, name: &str, least: i64, most: i64) -> Result<Option<String>, Said> {
    let Some(text) = query.last(name) else { return Ok(None) };
    let n = js::number(text);
    if n.is_nan() {
        return Err("Invalid input: expected number, received NaN".into());
    }
    if n.is_infinite() {
        let sign = if n < 0.0 { "-" } else { "" };
        return Err(format!("Invalid input: expected number, received {sign}Infinity"));
    }
    if n.fract() != 0.0 {
        return Err("Invalid input: expected int, received number".into());
    }
    if n > SAFE {
        return Err("Too big: expected int to be <=9007199254740991".into());
    }
    if n < -SAFE {
        return Err("Too small: expected int to be >=-9007199254740991".into());
    }
    if n < least as f64 {
        return Err(format!("Too small: expected number to be >={least}"));
    }
    if n > most as f64 {
        return Err(format!("Too big: expected number to be <={most}"));
    }
    Ok(Some(written(n)))
}

fn symbol(text: &str) -> Result<String, Said> {
    let fits = (1..=8).contains(&text.len()) && text.bytes().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    if fits { Ok(text.to_owned()) } else { Err("Unknown symbol format".into()) }
}

fn numeric_id(text: &str) -> Result<String, Said> {
    if digits(text) && text.len() <= 20 { Ok(text.to_owned()) } else { Err("Expected a numeric id".into()) }
}

/// `^(\d{1,15}|\d{4}-\d{2}-\d{2}T[\d:.]+Z?)$`.
fn time(text: &str) -> Result<String, Said> {
    let iso = || {
        let b = text.as_bytes();
        let day = b.len() > 11
            && (0..10).all(|i| if i == 4 || i == 7 { b[i] == b'-' } else { b[i].is_ascii_digit() })
            && b[10] == b'T';
        day && {
            let rest = &b[11..];
            let rest = rest.strip_suffix(b"Z").unwrap_or(rest);
            !rest.is_empty() && rest.iter().all(|c| c.is_ascii_digit() || *c == b':' || *c == b'.')
        }
    };
    if (digits(text) && text.len() <= 15) || iso() {
        Ok(text.to_owned())
    } else {
        Err("Expected epoch ms or an ISO time".into())
    }
}

/// A query on its way to the engine, its names in the schema's order.
#[derive(Default)]
struct Passed(Vec<(&'static str, String)>);

impl Passed {
    fn put(&mut self, name: &'static str, value: Option<String>) {
        self.0.extend(value.map(|value| (name, value)));
    }

    fn take(&mut self, query: &Query, name: &'static str, read: fn(&str) -> Result<String, Said>) -> Result<(), Said> {
        self.put(name, query.last(name).map(read).transpose()?);
        Ok(())
    }

    fn count(&mut self, query: &Query, name: &'static str, most: i64) -> Result<(), Said> {
        self.put(name, counted(query, name, 1, most)?);
        Ok(())
    }
}

type Asked = fn(&Query, &mut Passed) -> Result<(), Said>;

const NOTHING: Asked = |_, _| Ok(());
const BOOK_QUERY: Asked = |query, out| out.count(query, "depth", 100);
const TRADES_QUERY: Asked = |query, out| {
    out.count(query, "limit", 1000)?;
    out.take(query, "before", numeric_id)
};
const CANDLES_QUERY: Asked = |query, out| {
    let every = ["1s", "5s", "15s", "1m", "5m", "15m", "1h", "1d"];
    out.put("interval", Some(one_of(query.last("interval"), &every)?));
    out.take(query, "from", time)?;
    out.take(query, "to", time)?;
    out.count(query, "limit", 1000)
};
const NEWS_QUERY: Asked = |query, out| {
    out.take(query, "symbol", symbol)?;
    out.count(query, "limit", 200)?;
    out.take(query, "before", numeric_id)
};
const ORDERS_QUERY: Asked = |query, out| {
    out.put("status", query.last("status").map(|status| one_of(Some(status), &["open", "all"])).transpose()?);
    out.take(query, "symbol", symbol)?;
    out.count(query, "limit", 500)
};
const CANCEL_QUERY: Asked = |query, out| out.take(query, "symbol", symbol);
const FILLS_QUERY: Asked = |query, out| {
    out.take(query, "symbol", symbol)?;
    out.count(query, "limit", 500)?;
    out.take(query, "before", numeric_id)
};

fn kind(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(Json::Null) => "null",
        Some(Json::Bool(_)) => "boolean",
        Some(Json::Number(n)) if n.is_infinite() => "Infinity",
        Some(Json::Number(_)) => "number",
        Some(Json::String(_)) => "string",
        Some(Json::Array(_)) => "array",
        Some(Json::Object(_)) => "object",
    }
}

fn text_of(value: Option<&Json>) -> Result<&str, Said> {
    value.and_then(Json::as_str).ok_or_else(|| format!("Invalid input: expected string, received {}", kind(value)))
}

/// `newOrderBody`: what goes on to the engine, in the schema's order.
fn new_order(body: &Json) -> Result<Json, Said> {
    if body.as_object().is_none() {
        return Err(format!("Invalid input: expected object, received {}", kind(Some(body))));
    }
    let mut out: Vec<(String, Json)> = Vec::new();
    let mut put = |name: &str, value: Json| out.push((name.to_owned(), value));
    let string = |value: &str| Json::String(value.to_owned());
    let choice = |name: &str, names: &[&str]| one_of(body.get(name).and_then(Json::as_str), names);
    let price_text = |value: Option<&Json>| -> Result<Json, Said> {
        let text = text_of(value)?;
        if positive(text) { Ok(string(text)) } else { Err("Expected a positive decimal string".into()) }
    };

    let sym = text_of(body.get("symbol"))?;
    put("symbol", string(&symbol(sym)?));
    put("side", string(&choice("side", &["buy", "sell"])?));
    let order_type = choice("type", &["limit", "market"])?;
    put("type", string(&order_type));
    put("qty", price_text(body.get("qty"))?);
    let price = body.get("price");
    if price.is_some() {
        put("price", price_text(price)?);
    }
    put("tif", string(&choice("tif", &["gtc", "ioc", "day"])?));
    let post_only = body.get("postOnly");
    if let Some(value) = post_only {
        if value.as_bool().is_none() {
            return Err(format!("Invalid input: expected boolean, received {}", kind(post_only)));
        }
        put("postOnly", value.clone());
    }
    if let Some(value) = body.get("clientOrderId") {
        let text = text_of(Some(value))?;
        if text.is_empty() {
            return Err("Too small: expected string to have >=1 characters".into());
        }
        if js::points(text) > 64 {
            return Err("Too big: expected string to have <=64 characters".into());
        }
        if !text.bytes().all(|c| c.is_ascii_alphanumeric() || b"_.:-".contains(&c)) {
            return Err("Invalid string: must match pattern /^[\\w.:-]+$/".into());
        }
        put("clientOrderId", value.clone());
    }
    if (order_type == "limit") != price.is_some() {
        return Err("A limit order needs a price and a market order takes none.".into());
    }
    if order_type == "market" && post_only.and_then(Json::as_bool) == Some(true) {
        return Err("A market order cannot be post-only.".into());
    }
    Ok(Json::Object(out))
}

// ─── The routes ──────────────────────────────────────────────────────────

/// A read with a query that is passed on.
fn passing(path: &'static str, access: Access, upstream: &'static str, query: Asked, of: &'static S) -> Endpoint {
    exchange(Method::GET, path, access, false, move |edge| {
        Box::pin(async move {
            let mut passed = Passed::default();
            if let Err(message) = query(&edge.query, &mut passed) {
                return Ok(edge.invalid(&message));
            }
            let call = Call { query: passed.0, ..read(upstream) };
            edge.forward(call, of).await
        })
    })
}

/// A read of one symbol: `/v1/{before}/{sym}/{after}`.
fn of_symbol(path: &'static str, before: &'static str, after: &'static str, query: Asked, of: &'static S) -> Endpoint {
    exchange(Method::GET, path, Access::Market, false, move |edge| {
        Box::pin(async move {
            let sym = match symbol(edge.param("sym")) {
                Ok(sym) => sym,
                Err(message) => return Ok(edge.invalid(&message)),
            };
            let mut passed = Passed::default();
            if let Err(message) = query(&edge.query, &mut passed) {
                return Ok(edge.invalid(&message));
            }
            let call = Call { query: passed.0, ..read(format!("/v1/{before}/{sym}/{after}")) };
            edge.forward(call, of).await
        })
    })
}

#[derive(Serialize)]
struct Named {
    rank: usize,
    #[serde(rename = "returnPct")]
    return_pct: Json,
    equity: Json,
    name: Option<String>,
    handle: Option<String>,
}

/// `withDisplayNames`: without whoever is on no board, ranked anew, and by name and handle only.
async fn named(app: &crate::App, rows: &[Json]) -> Result<Vec<Named>, Fail> {
    let hidden = visible::hidden_from_boards(app).await?;
    let hidden: std::collections::HashSet<&str> = hidden.iter().map(String::as_str).collect();
    let id = |row: &Json| row.get("userId").and_then(Json::as_str).unwrap_or_default().to_owned();
    let kept: Vec<&Json> = rows.iter().filter(|row| !hidden.contains(id(row).as_str())).collect();
    let ids: Vec<String> = kept.iter().map(|row| id(row)).collect();
    let mut users = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select id, name, handle from "user" where id = any($1)"#;
        for row in app.db.all("user.exchangeNames", sql, &[&ids]).await? {
            users.insert(row.try_get::<_, String>(0)?, (row.try_get(1)?, row.try_get(2)?));
        }
    }
    let field = |row: &Json, name: &str| row.get(name).cloned().unwrap_or(Json::Null);
    Ok(kept
        .iter()
        .enumerate()
        .map(|(at, row)| {
            let (name, handle) = users.get(&id(row)).cloned().unwrap_or((None, None));
            Named { rank: at + 1, return_pct: field(row, "returnPct"), equity: field(row, "equity"), name, handle }
        })
        .collect())
}

fn leaderboard() -> Endpoint {
    exchange(Method::GET, "/api/v1/exchange/leaderboard", Access::Market, false, |edge| {
        Box::pin(async move {
            let season = match edge.query.last("season").map(numeric_id).transpose() {
                Ok(season) => season,
                Err(message) => return Ok(edge.invalid(&message)),
            };
            let call = Call {
                query: season.map(|season| ("season", season)).into_iter().collect(),
                ..read("/v1/leaderboard")
            };
            match ask(call, edge.member.as_deref(), &LEADERBOARD).await? {
                Upstream::Ok(status, Some(data)) => {
                    let rows = named(&edge.app, data.as_array().unwrap_or_default()).await?;
                    Ok(edge.say.json(status, &rows)?)
                }
                other => Ok(edge.answer(other)?),
            }
        })
    })
}

fn place_order() -> Endpoint {
    exchange(Method::POST, "/api/v1/exchange/orders", Access::Trade, true, |edge| {
        Box::pin(async move {
            let body = Json::parse(decode(&edge.body).as_bytes()).unwrap_or(Json::Null);
            let order = match new_order(&body) {
                Ok(order) => order,
                Err(message) => return Ok(edge.invalid(&message)),
            };
            let text = String::from_utf8(js::stringify(&order).map_err(Fail::from)?)
                .map_err(|_| Fail::broke("JSON that is no text"))?;
            let call = Call { method: Method::POST, body: Some(text), ..read("/v1/orders") };
            edge.forward(call, &ORDER).await
        })
    })
}

fn cancel_all() -> Endpoint {
    exchange(Method::DELETE, "/api/v1/exchange/orders", Access::Trade, false, |edge| {
        Box::pin(async move {
            let mut passed = Passed::default();
            if let Err(message) = CANCEL_QUERY(&edge.query, &mut passed) {
                return Ok(edge.invalid(&message));
            }
            let call = Call { method: Method::DELETE, query: passed.0, ..read("/v1/orders") };
            edge.forward(call, &CANCELLED).await
        })
    })
}

fn cancel_one() -> Endpoint {
    exchange(Method::DELETE, "/api/v1/exchange/orders/$id", Access::Trade, false, |edge| {
        Box::pin(async move {
            let id = match numeric_id(edge.param("id")) {
                Ok(id) => id,
                Err(message) => return Ok(edge.invalid(&message)),
            };
            let call = Call { method: Method::DELETE, ..read(format!("/v1/orders/{id}")) };
            edge.forward(call, &ORDER).await
        })
    })
}

// ─── The stream's token ──────────────────────────────────────────────────

#[derive(Serialize)]
struct Claims<'a> {
    #[serde(rename = "userId")]
    user_id: &'a str,
    exp: i64,
    colo: bool,
}

#[derive(Serialize)]
struct Token {
    token: String,
    exp: i64,
}

/// `mintStreamToken`, which rmx-server verifies byte for byte.
fn mint(member: &str, secret: &str, now_ms: i64, colo: bool) -> Result<Token, Fail> {
    let base64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let exp = now_ms.div_euclid(1000) + 5 * 60;
    let payload = base64.encode(js::stringify(&Claims { user_id: member, exp, colo })?);
    let mut mac = <Hmac<Sha256>>::new_from_slice(secret.as_bytes()).map_err(|_| Fail::broke("no key"))?;
    mac.update(payload.as_bytes());
    let signature = base64.encode(mac.finalize().into_bytes());
    Ok(Token { token: format!("{payload}.{signature}"), exp })
}

fn stream_token() -> Endpoint {
    exchange(Method::POST, "/api/v1/exchange/stream-token", Access::Account, false, |edge| {
        Box::pin(async move {
            let secret = secret();
            if secret.is_empty() {
                return Err(Unavailable("RMX_INTERNAL_SECRET is not set".into()).into());
            }
            let member = edge.member.clone().unwrap_or_default();
            // The colocated order entry needs Pro (`starter`) and up, and a caller that may trade.
            let colo = edge.can_trade && entitle::tier(&edge.app, &member).await? >= Tier::Starter;
            Ok(edge.json(&mint(&member, &secret, At::now().0, colo)?)?)
        })
    })
}

// ─── The trade-share preview ─────────────────────────────────────────────

/// One of `INSTRUMENTS`, from the build.
#[derive(Clone, Default, Deserialize)]
pub struct Instrument {
    pub symbol: String,
    pub name: String,
    pub kind: String,
}

/// The most fills read per symbol: 10 pages of 500. A longer history refuses the share.
const MAX_FILL_PAGES: usize = 10;

/// A sum that does not fit is left to Node, whose numbers have no end.
fn fits(n: Option<i128>) -> Result<i128, Fail> {
    n.ok_or(Fail::Node)
}

/// `decToUnits`.
fn units(text: &str, decimals: usize) -> Result<i128, Fail> {
    let text = js::trim(text);
    let (negative, text) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, part) = text.split_once('.').unwrap_or((text, ""));
    let mut all = whole.to_owned();
    all.extend(part.chars().chain(std::iter::repeat('0')).take(decimals));
    let value: i128 = all.parse().map_err(|_| Fail::Node)?;
    // Far under what would overflow a sum of five thousand products.
    if value > 1_000_000_000_000_000_000 {
        return Err(Fail::Node);
    }
    Ok(if negative { -value } else { value })
}

/// `tsMs`. None is `NaN`, or a date that only JavaScript reads.
fn ts_ms(value: &Json) -> Option<i64> {
    match value {
        Json::Number(n) => Some(*n as i64),
        Json::String(text) => At::parse(text).map(|at| at.0),
        _ => None,
    }
}

struct Fill {
    id: String,
    order_id: String,
    buy: bool,
    px: i128,
    qty: i128,
    fee: i128,
    ts: i64,
}

#[derive(Clone, Copy)]
struct Lot {
    qty: i128,
    px: i128,
    fee: i128,
    ts: i64,
}

#[derive(Default)]
struct Trip {
    qty: i128,
    entry: i128,
    exit: i128,
    buy_fees: i128,
    sell_fees: i128,
    entry_at: i64,
    exit_at: i64,
    incomplete: bool,
}

struct Priced {
    qty: i128,
    entry_px: i128,
    exit_px: i128,
    entry_at: i64,
    exit_at: i64,
    pnl: i128,
    pnl_bp: f64,
}

/// `divRound`: half away from zero.
fn div_round(a: i128, b: i128) -> Result<i128, Fail> {
    let negative = (a < 0) != (b < 0);
    let (x, y) = (fits(a.checked_abs())?, fits(b.checked_abs())?);
    let top = fits(x.checked_mul(2).and_then(|x| x.checked_add(y)))?;
    let quotient = fits(top.checked_div(fits(y.checked_mul(2))?))?;
    Ok(if negative { -quotient } else { quotient })
}

fn result(trip: &Trip, scale: i128) -> Result<Priced, Fail> {
    let cost = div_round(trip.entry, scale)? + trip.buy_fees;
    let pnl = div_round(trip.exit - trip.entry, scale)? - trip.buy_fees - trip.sell_fees;
    Ok(Priced {
        qty: trip.qty,
        entry_px: div_round(trip.entry, trip.qty)?,
        exit_px: div_round(trip.exit, trip.qty)?,
        entry_at: trip.entry_at,
        exit_at: trip.exit_at,
        pnl,
        pnl_bp: if cost > 0 { div_round(fits(pnl.checked_mul(10_000))?, cost)? as f64 } else { 0.0 },
    })
}

fn add(to: &mut i128, a: i128, b: i128) -> Result<(), Fail> {
    *to = fits(a.checked_mul(b).and_then(|product| to.checked_add(product)))?;
    Ok(())
}

/// `matchFifo`: the closed round trips by sell order, and the lots still open.
fn match_fifo(mut fills: Vec<Fill>, scale: i128) -> Result<(HashMap<String, Priced>, Vec<Lot>), Fail> {
    let rank = |id: &str| {
        let id = id.trim_start_matches('0');
        (id.len(), id.to_owned())
    };
    fills.sort_by(|a, b| a.ts.cmp(&b.ts).then_with(|| rank(&a.id).cmp(&rank(&b.id))));
    let mut lots: std::collections::VecDeque<Lot> = Default::default();
    let mut trips: HashMap<String, Trip> = HashMap::new();
    for fill in fills {
        if fill.buy {
            lots.push_back(Lot { qty: fill.qty, px: fill.px, fee: fill.fee, ts: fill.ts });
            continue;
        }
        let trip = trips.entry(fill.order_id).or_insert_with(|| Trip {
            entry_at: fill.ts,
            exit_at: fill.ts,
            ..Trip::default()
        });
        trip.qty += fill.qty;
        add(&mut trip.exit, fill.px, fill.qty)?;
        trip.sell_fees += fill.fee;
        trip.exit_at = trip.exit_at.max(fill.ts);
        let mut left = fill.qty;
        while left > 0 {
            let Some(lot) = lots.front_mut() else { break };
            let take = if left < lot.qty { left } else { lot.qty };
            let fee = if take == lot.qty {
                lot.fee
            } else {
                fits(lot.fee.checked_mul(take).and_then(|n| n.checked_div(lot.qty)))?
            };
            add(&mut trip.entry, lot.px, take)?;
            trip.buy_fees += fee;
            trip.entry_at = trip.entry_at.min(lot.ts);
            lot.qty -= take;
            lot.fee -= fee;
            left -= take;
            if lot.qty == 0 {
                lots.pop_front();
            }
        }
        if left > 0 {
            trip.incomplete = true;
        }
    }
    let mut closed = HashMap::new();
    for (order, trip) in &trips {
        if !trip.incomplete && trip.qty > 0 {
            closed.insert(order.clone(), result(trip, scale)?);
        }
    }
    Ok((closed, lots.into()))
}

/// `openResult`.
fn open_result(lots: &[Lot], mark: i128, scale: i128, now: i64) -> Result<Option<Priced>, Fail> {
    let mut trip = Trip { exit_at: now, ..Trip::default() };
    for lot in lots {
        trip.qty += lot.qty;
        add(&mut trip.entry, lot.px, lot.qty)?;
        trip.buy_fees += lot.fee;
    }
    if trip.qty <= 0 {
        return Ok(None);
    }
    add(&mut trip.exit, mark, trip.qty)?;
    trip.entry_at = lots.iter().map(|lot| lot.ts).min().unwrap_or(now);
    result(&trip, scale).map(Some)
}

/// `centsToDec`.
fn cents(value: i128) -> String {
    let text = format!("{:03}", value.unsigned_abs());
    let (whole, part) = text.split_at(text.len() - 2);
    format!("{}{whole}.{part}", if value < 0 { "-" } else { "" })
}

/// `unitsToDec`.
fn in_units(value: i128, decimals: usize) -> String {
    if decimals == 0 {
        return value.to_string();
    }
    let mut text = value.to_string();
    while text.len() < decimals + 1 {
        text.insert(0, '0');
    }
    let (whole, part) = text.split_at(text.len() - decimals);
    format!("{whole}.{part}")
}

/// `thinPoints`, to at most 120.
fn thin(points: Vec<(i64, f64)>) -> Vec<(i64, f64)> {
    const MOST: usize = 120;
    if points.len() <= MOST {
        return points;
    }
    let step = (points.len() - 1) as f64 / (MOST - 1) as f64;
    (0..MOST).map(|i| points[(i as f64 * step + 0.5).floor() as usize]).collect()
}

#[derive(Serialize)]
struct Chart {
    interval: &'static str,
    points: Vec<(i64, f64)>,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: &'static str,
    post_id: &'static str,
    symbol: String,
    name: String,
    side: &'static str,
    status: &'static str,
    qty: String,
    entry_px: String,
    exit_px: String,
    entry_at: i64,
    exit_at: i64,
    pnl_bp: f64,
    pnl: String,
    season: String,
    chart: Chart,
    author: Author,
    created_at: At,
}

/// Why a trade cannot be shared.
struct Refusal(u16, &'static str);

fn refusal(status: u16, code: &'static str) -> Result<Result<Card, Refusal>, Stop> {
    Ok(Err(Refusal(status, code)))
}

/// `buildTradeSnapshot` and `toTradeCard`: priced from the member's own fills. The client names a symbol and, for a
/// closed trade, the sell order; no figure of theirs is used.
async fn card(
    app: &crate::App,
    member: &str,
    instrument: &Instrument,
    order: Option<&str>,
) -> Result<Result<Card, Refusal>, Stop> {
    let now = At::now().0;
    let decimals: usize = if instrument.kind == "crypto" { 4 } else { 0 };
    let scale = 10_i128.pow(decimals as u32);
    let Upstream::Ok(_, account) = ask(read("/v1/account"), Some(member), &ACCOUNT).await? else {
        return refusal(404, "trade_not_found");
    };
    let season = account
        .as_ref()
        .and_then(|account| account.get("season")?.get("id")?.as_str())
        .ok_or_else(|| Fail::broke("no season"))?
        .to_owned();

    let mut fills: Vec<Fill> = Vec::new();
    let mut before: Option<String> = None;
    let mut all = false;
    for _ in 0..MAX_FILL_PAGES {
        let mut query = vec![("symbol", instrument.symbol.clone()), ("limit", "500".to_owned())];
        query.extend(before.take().map(|before| ("before", before)));
        let Upstream::Ok(_, Some(page)) = ask(Call { query, ..read("/v1/fills") }, Some(member), &FILLS).await? else {
            return refusal(422, "history_unavailable");
        };
        let page = page.as_array().unwrap_or_default();
        for fill in page {
            let text = |name: &str| fill.get(name).and_then(Json::as_str).unwrap_or_default();
            fills.push(Fill {
                id: text("id").to_owned(),
                order_id: text("orderId").to_owned(),
                buy: text("side") == "buy",
                px: units(text("px"), 2)?,
                qty: units(text("qty"), decimals)?,
                fee: units(text("fee"), 2)?,
                ts: fill.get("ts").and_then(ts_ms).ok_or(Fail::Node)?,
            });
        }
        if page.len() < 500 {
            all = true;
            break;
        }
        before = page.last().and_then(|fill| fill.get("id")?.as_str()).map(str::to_owned);
    }
    if !all {
        return refusal(422, "history_unavailable");
    }
    let (mut closed, open) = match_fifo(fills, scale)?;

    let trade = match order {
        Some(order) => match closed.remove(order) {
            Some(trade) => trade,
            None => return refusal(404, "trade_not_found"),
        },
        None => {
            if open.is_empty() {
                return refusal(404, "no_position");
            }
            let call = read(format!("/v1/markets/{}/ticker", instrument.symbol));
            let ticker = match ask(call, None, &TICKER).await? {
                Upstream::Ok(_, ticker) => ticker,
                Upstream::Refused(..) => None,
            };
            let price = |name: &str| {
                let text = ticker.as_ref().and_then(|ticker| ticker.get(name)?.as_str());
                text.filter(|text| !text.is_empty()).map(|text| units(text, 2)).transpose()
            };
            let mark = match (price("bid")?, price("ask")?) {
                (Some(bid), Some(ask)) => (bid + ask) / 2,
                _ => match price("last")? {
                    Some(last) => last,
                    None => return refusal(503, "no_price"),
                },
            };
            match open_result(&open, mark, scale, now)? {
                Some(trade) => trade,
                None => return refusal(404, "no_position"),
            }
        }
    };

    // `chartWindow`: the hold, padded each side by a tenth of it, at least two buckets.
    let hold = trade.exit_at - trade.entry_at;
    let (interval, bucket) = if hold <= 3 * 3_600_000 {
        ("1m", 60_000)
    } else if hold <= 2 * js::DAY {
        ("5m", 300_000)
    } else {
        ("1h", 3_600_000)
    };
    let pad = (2 * bucket).max((hold as f64 / 10.0 + 0.5).floor() as i64);
    let (from, to) = (trade.entry_at - pad, trade.exit_at + pad);
    let call = Call {
        query: vec![
            ("interval", interval.to_owned()),
            ("from", from.to_string()),
            ("to", to.to_string()),
            ("limit", "1000".to_owned()),
        ],
        ..read(format!("/v1/markets/{}/candles", instrument.symbol))
    };
    let mut points: Vec<(i64, f64)> = Vec::new();
    if let Upstream::Ok(_, Some(candles)) = ask(call, None, &CANDLES).await? {
        for candle in candles.as_array().unwrap_or_default() {
            let close = units(candle.get("c").and_then(Json::as_str).unwrap_or_default(), 2)?;
            // A time that is none is in no window.
            if let Some(t) = candle.get("t").and_then(ts_ms)
                && t >= from
                && t <= to
            {
                points.push((t, close as f64));
            }
        }
    }
    points.sort_by_key(|point| point.0);

    let sql = r#"select u.name, u.image, u.handle, p."displayName", p."customImage"
        from "user" u left join user_profile p on p."userId" = u.id where u.id = $1"#;
    let author = match app.db.one("user.shareAuthor", sql, &[&member]).await? {
        Some(row) => Author {
            name: row.try_get::<_, Option<String>>(3).map_err(Fail::from)?.or(row.try_get(0).map_err(Fail::from)?),
            handle: row.try_get(2).map_err(Fail::from)?,
            image: row.try_get::<_, Option<String>>(4).map_err(Fail::from)?.or(row.try_get(1).map_err(Fail::from)?),
        },
        None => Author { name: None, handle: None, image: None },
    };
    let season = season.trim_start_matches('0');
    Ok(Ok(Card {
        id: "",
        post_id: "",
        symbol: instrument.symbol.clone(),
        name: instrument.name.clone(),
        side: "long",
        status: if order.is_some() { "closed" } else { "open" },
        qty: in_units(trade.qty, decimals),
        entry_px: cents(trade.entry_px),
        exit_px: cents(trade.exit_px),
        entry_at: trade.entry_at,
        exit_at: trade.exit_at,
        pnl_bp: trade.pnl_bp,
        pnl: cents(trade.pnl),
        season: if season.is_empty() { "0".to_owned() } else { season.to_owned() },
        chart: Chart { interval, points: thin(points) },
        author,
        created_at: At::now(),
    }))
}

#[derive(Serialize)]
struct Cannot {
    error: &'static str,
    code: &'static str,
}

async fn preview(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let invalid = || Reply::error(400, "Invalid trade");
    let Some(symbol) = query.last("symbol").and_then(|text| symbol(text).ok()) else { return Ok(invalid()) };
    let order = match query.last("kind") {
        Some("open") => None,
        Some("closed") => match query.last("orderId").and_then(|text| numeric_id(text).ok()) {
            Some(order) => Some(order),
            None => return Ok(invalid()),
        },
        _ => return Ok(invalid()),
    };
    let limit = Limit::new("exchange-share-preview", 20.0, 60_000);
    if let Some(refused) = ctx.limiter.check(&limit, &me).await {
        let reply = Reply::error(429, "Too many requests");
        let after = refused.headers.get(header::RETRY_AFTER).and_then(|after| after.to_str().ok());
        return Ok(reply.header(header::RETRY_AFTER, after.unwrap_or("60")));
    }
    let Some(instrument) = ctx.build.exchange_instruments.iter().find(|known| known.symbol == symbol) else {
        let cannot = Cannot { error: "That trade cannot be shared.", code: "unknown_symbol" };
        return Ok(Reply { status: StatusCode::BAD_REQUEST, ..Reply::json(&cannot)? });
    };
    match card(&ctx.app, &me, instrument, order.as_deref()).await {
        Ok(Ok(card)) => Ok(Reply::json(&card)?.header(header::CACHE_CONTROL, "private, no-store")),
        Ok(Err(Refusal(status, code))) => {
            let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            Ok(Reply { status, ..Reply::json(&Cannot { error: "That trade cannot be shared.", code })? })
        }
        Err(Stop::Unavailable(_)) => Ok(Reply::error(503, AWAY)),
        Err(Stop::Fail(failed)) => Err(failed),
    }
}

pub(super) fn endpoints() -> Vec<Endpoint> {
    use Access::{Account, Market};
    vec![
        passing("/api/v1/exchange/account", Account, "/v1/account", NOTHING, &ACCOUNT),
        passing("/api/v1/exchange/fills", Account, "/v1/fills", FILLS_QUERY, &FILLS),
        passing("/api/v1/exchange/firms", Market, "/v1/firms", NOTHING, &FIRMS),
        passing("/api/v1/exchange/markets", Market, "/v1/markets", NOTHING, &MARKETS),
        passing("/api/v1/exchange/news", Market, "/v1/news", NEWS_QUERY, &NEWS),
        passing("/api/v1/exchange/orders", Account, "/v1/orders", ORDERS_QUERY, &ORDERS),
        passing("/api/v1/exchange/seasons/current", Market, "/v1/seasons/current", NOTHING, &SEASON),
        of_symbol("/api/v1/exchange/markets/$sym/book", "markets", "book", BOOK_QUERY, &BOOK),
        of_symbol("/api/v1/exchange/markets/$sym/candles", "markets", "candles", CANDLES_QUERY, &CANDLES),
        of_symbol("/api/v1/exchange/markets/$sym/ticker", "markets", "ticker", NOTHING, &TICKER),
        of_symbol("/api/v1/exchange/markets/$sym/trades", "markets", "trades", TRADES_QUERY, &TRADES),
        of_symbol("/api/v1/exchange/index/$sym/candles", "index", "candles", CANDLES_QUERY, &CANDLES),
        leaderboard(),
        place_order(),
        cancel_all(),
        cancel_one(),
        stream_token(),
        endpoint(Method::GET, "/api/rmexchange/share/preview", preview),
    ]
}
