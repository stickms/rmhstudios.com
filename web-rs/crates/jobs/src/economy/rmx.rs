//! `lib/exchange/client.server.ts`, `rmxRequest`, and the answers of `lib/exchange/contracts.ts` that the jobs read.
//! An error here is Node's `ExchangeUnavailableError`: down, too slow, 5xx, or an answer that is not what was agreed.

use std::time::{Duration, Instant};

use bytes::Bytes;
use http::Request;
use http_body_util::Full;
use serde_json::Value;
use site_api::fail::Fail;
use site_api::outbound;

const TIMEOUT: Duration = Duration::from_millis(2_500);

fn down(why: impl std::fmt::Display) -> Fail {
    Fail::broke(format_args!("exchange unavailable: {why}"))
}

pub fn secret() -> String {
    std::env::var("RMX_INTERNAL_SECRET").unwrap_or_default()
}

pub enum Answer {
    Ok(Value),
    /// rmx-server refused with its own error code (4xx).
    Refused(String),
}

impl Answer {
    pub fn ok(self) -> Option<Value> {
        match self {
            Answer::Ok(value) => Some(value),
            Answer::Refused(_) => None,
        }
    }
}

/// One call. `user` is the member it is made for, `shape` what a success must look like.
pub async fn request(
    method: &str,
    path: &str,
    query: &[(&str, String)],
    user: Option<&str>,
    body: Option<&Value>,
    shape: Option<&T>,
) -> Result<Answer, Fail> {
    let secret = secret();
    if secret.is_empty() {
        return Err(down("RMX_INTERNAL_SECRET is not set"));
    }
    let base = std::env::var("RMX_URL").ok().filter(|url| !url.is_empty());
    let base = url::Url::parse(base.as_deref().unwrap_or("http://exchange:7020")).map_err(down)?;
    let mut url = base.join(path).map_err(down)?;
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    let mut request = Request::builder()
        .method(method)
        .uri(url.as_str())
        .header("x-rmx-internal", &secret)
        .header("accept", "application/json");
    if let Some(user) = user {
        request = request.header("x-rmx-account", user);
    }
    let body = match body {
        Some(body) => {
            request = request.header("content-type", "application/json");
            Bytes::from(serde_json::to_vec(body).map_err(down)?)
        }
        None => Bytes::new(),
    };
    let request = request.body(Full::new(body)).map_err(down)?;
    let began = Instant::now();
    let response = outbound::send(request, TIMEOUT).await.map_err(|_| down("fetch failed"))?;
    let status = response.status();
    if status.is_server_error() || status.is_redirection() {
        return Err(down(format_args!("upstream {status}")));
    }
    let left = TIMEOUT.saturating_sub(began.elapsed());
    let text = outbound::read(response.into_body(), 16 << 20, left).await.map_err(|_| down("fetch failed"))?;
    let json: Value = match text.is_empty() {
        true => Value::Null,
        false => serde_json::from_slice(&text).map_err(|_| down("upstream sent non-JSON"))?,
    };
    if !status.is_success() {
        let code = json["error"]["code"].as_str().unwrap_or("invalid_request");
        return Ok(Answer::Refused(code.to_owned()));
    }
    match shape {
        Some(shape) if status != http::StatusCode::NO_CONTENT => {
            if !shape.fits(&json) {
                eprintln!("[exchange] {method} {path}: response does not match the contract");
                return Err(down("upstream response does not match the contract"));
            }
            Ok(Answer::Ok(json))
        }
        _ => Ok(Answer::Ok(Value::Null)),
    }
}

/// The zod types those answers use.
pub enum T {
    Str,
    Bool,
    /// A decimal string.
    Dec,
    /// Epoch milliseconds or an ISO string.
    Ts,
    /// A string of digits or a whole number.
    Id,
    Int(i64, i64),
    OneOf(&'static [&'static str]),
    Arr(&'static T),
    /// A name ending in `?` may be missing, one ending in `~` may be null.
    Obj(&'static [(&'static str, T)]),
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn decimal(text: &str) -> bool {
    let text = text.strip_prefix('-').unwrap_or(text);
    match text.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(text),
    }
}

fn whole(value: &Value) -> Option<i64> {
    let number = value.as_f64()?;
    (number.fract() == 0.0 && number.abs() <= 9_007_199_254_740_991.0).then_some(number as i64)
}

impl T {
    pub fn fits(&self, value: &Value) -> bool {
        match self {
            T::Str => value.is_string(),
            T::Bool => value.is_boolean(),
            T::Dec => value.as_str().is_some_and(decimal),
            T::Ts => value.is_string() || whole(value).is_some(),
            T::Id => value.as_str().map_or_else(|| whole(value).is_some_and(|n| n >= 0), digits),
            T::Int(least, most) => whole(value).is_some_and(|n| (*least..=*most).contains(&n)),
            T::OneOf(of) => value.as_str().is_some_and(|text| of.contains(&text)),
            T::Arr(item) => value.as_array().is_some_and(|all| all.iter().all(|one| item.fits(one))),
            T::Obj(fields) => value.as_object().is_some_and(|object| {
                fields.iter().all(|(name, kind)| {
                    let optional = name.contains('?');
                    let nullable = name.contains('~');
                    match object.get(name.trim_end_matches(['?', '~'])) {
                        None => optional,
                        Some(Value::Null) if nullable => true,
                        Some(found) => kind.fits(found),
                    }
                })
            }),
        }
    }
}

const SIDE: T = T::OneOf(&["buy", "sell"]);

pub const MARKETS: T = T::Arr(&T::Obj(&[
    ("symbol", T::Str),
    ("name", T::Str),
    ("kind", T::OneOf(&["stock", "crypto"])),
    ("sector", T::Str),
    ("tickSize", T::Dec),
    ("qtyDecimals", T::Int(0, 8)),
    ("status", T::OneOf(&["open", "closed"])),
    ("nextChange~", T::Ts),
]));

pub const TICKER: T = T::Obj(&[
    ("symbol", T::Str),
    ("last~", T::Dec),
    ("bid~", T::Dec),
    ("ask~", T::Dec),
    ("bidSize~", T::Dec),
    ("askSize~", T::Dec),
    ("sessionOpen", T::Bool),
    ("high~", T::Dec),
    ("low~", T::Dec),
    ("volume", T::Dec),
    ("change~", T::Dec),
    ("changePct~", T::Dec),
    ("ts", T::Ts),
]);

pub const CANDLES: T =
    T::Arr(&T::Obj(&[("t", T::Ts), ("o", T::Dec), ("h", T::Dec), ("l", T::Dec), ("c", T::Dec), ("v", T::Dec)]));

pub const NEWS: T =
    T::Arr(&T::Obj(&[("id", T::Id), ("ts", T::Ts), ("symbols", T::Arr(&T::Str)), ("headline", T::Str)]));

pub const ACCOUNT: T = T::Obj(&[
    ("cash", T::Dec),
    ("reserved", T::Dec),
    ("equity", T::Dec),
    (
        "positions",
        T::Arr(&T::Obj(&[
            ("symbol", T::Str),
            ("qty", T::Dec),
            ("avgPx", T::Dec),
            ("last~", T::Dec),
            ("unrealizedPnl", T::Dec),
            ("side?", T::OneOf(&["long", "short"])),
            ("realizedPnl?", T::Dec),
            ("locked?", T::Dec),
            ("buyInPx?~", T::Dec),
        ])),
    ),
    ("season", T::Obj(&[("id", T::Id), ("startsAt", T::Ts), ("endsAt", T::Ts)])),
    ("feeTier", T::Int(0, 3)),
    ("volume30d", T::Dec),
    ("nextTierAt~", T::Dec),
    ("marginUsed?", T::Dec),
    ("available?", T::Dec),
    ("shortValue?", T::Dec),
    ("maintenance?", T::Dec),
    ("marginStatus?", T::OneOf(&["none", "ok", "warning", "buy_in"])),
    ("realizedPnl?", T::Dec),
    ("borrowFees?", T::Dec),
    ("borrowRatePct?", T::Dec),
    ("lastBuyIn?~", T::Obj(&[("symbol", T::Str), ("qty", T::Dec), ("mark", T::Dec), ("ts", T::Ts)])),
]);

const ORDER_FIELDS: &[(&str, T)] = &[
    ("id", T::Id),
    ("clientOrderId?~", T::Str),
    ("symbol", T::Str),
    ("side", SIDE),
    ("type", T::OneOf(&["limit", "market"])),
    ("price?~", T::Dec),
    ("qty", T::Dec),
    ("filledQty?", T::Dec),
    ("tif", T::OneOf(&["gtc", "ioc", "day"])),
    ("postOnly?", T::Bool),
    ("status", T::OneOf(&["open", "filled", "cancelled", "expired", "rejected"])),
    ("createdAt?", T::Ts),
    ("updatedAt?", T::Ts),
];
pub const ORDER: T = T::Obj(ORDER_FIELDS);
pub const ORDERS: T = T::Arr(&ORDER);
