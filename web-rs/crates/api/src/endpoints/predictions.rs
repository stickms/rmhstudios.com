//! A prediction market and what is said about it (`lib/forecasting`, `lib/predictions`): buying and selling shares of
//! one, priced by the market maker of `lib/predictions/lmsr.ts`. The list of the markets is Node's: to ask for it also
//! settles those that are due, which pays coins out.

use std::sync::LazyLock;

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::db::{Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At, Json};
use crate::ledger::{self, Entry, Paid};
use crate::limit::{Limit, Limiter, READ, WRITE};
use crate::reply::Reply;
use crate::valid;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    // A buy and a sale draw from one allowance.
    let traded = Limit::new("prediction-trade", 300.0, 60_000).by_member();
    vec![
        endpoint(Method::GET, "/api/predictions/$id/comments", comments).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/predictions/$id/comments", comment).limit(WRITE),
        endpoint(Method::DELETE, "/api/predictions/comments/$id", delete_comment).limit(WRITE),
        endpoint(Method::GET, "/api/predictions/$id", market).for_whom(Who::Anybody),
        endpoint(Method::POST, "/api/predictions", submit),
        endpoint(Method::POST, "/api/predictions/$id/trade", trade).limit(traded),
        endpoint(Method::POST, "/api/predictions/$id/sell", sell).limit(traded),
    ]
}

/// `COMMENT_PAGE_SIZE`.
const PAGE_SIZE: usize = 20;

/// The last comment of the page before.
struct From(Option<(At, String)>);

impl Input for From {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(From(given.query.text("cursor", 0..=80)?.and_then(place)))
    }
}

/// `decodeCommentCursor`. What is no cursor is the first page.
fn place(cursor: &str) -> Option<(At, String)> {
    let (at, id) = cursor.split_once('.').filter(|(at, id)| !at.is_empty() && !id.is_empty())?;
    let at = js::number(at);
    // The last moment of JavaScript's calendar.
    let is_date = at.fract() == 0.0 && (0.0..=8.64e15).contains(&at);
    is_date.then(|| (At(at as i64), id.to_owned()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    comments: Vec<Comment>,
    next_cursor: Option<String>,
    ai_available: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Comment {
    id: String,
    body: String,
    side: Option<String>,
    shares: i32,
    created_at: At,
    user: Author,
}

#[derive(Serialize)]
struct Author {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

async fn comments(ctx: Ctx, From(from): From) -> Result<Reply, Fail> {
    let (market, viewer) = (ctx.param("id"), ctx.member().map(|user| user.id.as_str()));
    // One that nobody has let through yet, or that was refused, is its maker's alone.
    let sql = r#"select 1 from prediction where id = $1 and (status not in ('PENDING', 'DENIED') or "creatorId" = $2)"#;
    let viewer_id = viewer.map(str::to_owned);
    if ctx.db.one("prediction.visible", sql, &[&market, &viewer_id]).await?.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    let hidden = visible::hidden(&ctx, viewer).await;
    let mut sql = Sql::new(
        r#"select c.id, c.body, c.side, c.shares, c."createdAt", u.id, u.handle, u.name, u.image
            from prediction_comment c join "user" u on u.id = c."userId""#,
    );
    let (market, now) = (sql.arg(market.to_owned()), sql.arg(At::now()));
    sql.push(&format!(
        r#" where c."predictionId" = {market} and (u."bannedUntil" is null or u."bannedUntil" <= {now})"#
    ));
    visible::not_by(&mut sql, "c", hidden);
    if let Some((at, id)) = from {
        // Node writes a year of five digits in a way that its database does not read.
        if at.date().0 > 9999 {
            return Err(Fail::broke("a cursor of a year past 9999"));
        }
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and (c."createdAt", c.id) < ({at}, {id})"#));
    }
    sql.push(&format!(r#" order by c."createdAt" desc, c.id desc limit {}"#, PAGE_SIZE + 1));
    let rows = sql.all(&ctx.db, "predictionComment.page").await?;
    let comments = rows.iter().take(PAGE_SIZE).map(read_comment).collect::<Result<Vec<_>, Fail>>()?;
    let last = comments.last().filter(|_| rows.len() > PAGE_SIZE);
    let page = Page {
        next_cursor: last.map(|last| format!("{}.{}", last.created_at.0, last.id)),
        comments,
        ai_available: std::env::var("DEEPSEEK_API_KEY").is_ok_and(|key| !key.is_empty()),
    };
    Ok(Reply::json(&page)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// The market maker (`lib/predictions/lmsr.ts`). The exponential and the logarithm are V8's own, those of fdlibm, to
/// the last bit: a sale is rounded down to whole coins, and a bit can be a coin.
mod lmsr {
    /// V8's `Math.exp`: fdlibm's, which is `libm`'s, but for one number it answers by name.
    pub fn exp(x: f64) -> f64 {
        if x == 1.0 { std::f64::consts::E } else { libm::exp(x) }
    }

    /// fdlibm's `__ieee754_log`, as V8 has it. The one in `libm` differs from it in the last bit of some numbers.
    pub fn ln(mut x: f64) -> f64 {
        const LN2_HI: f64 = f64::from_bits(0x3fe6_2e42_fee0_0000);
        const LN2_LO: f64 = f64::from_bits(0x3dea_39ef_3579_3c76);
        const TWO54: f64 = f64::from_bits(0x4350_0000_0000_0000);
        const LG: [f64; 7] = [
            f64::from_bits(0x3fe5_5555_5555_5593),
            f64::from_bits(0x3fd9_9999_9997_fa04),
            f64::from_bits(0x3fd2_4924_9422_9359),
            f64::from_bits(0x3fcc_71c5_1d8e_78af),
            f64::from_bits(0x3fc7_4664_96cb_03de),
            f64::from_bits(0x3fc3_9a09_d078_c69f),
            f64::from_bits(0x3fc2_f112_df3e_5244),
        ];
        let mut hx = (x.to_bits() >> 32) as i32;
        let lx = x.to_bits() as u32;
        let mut k: i32 = 0;
        if hx < 0x0010_0000 {
            if ((hx & 0x7fff_ffff) as u32 | lx) == 0 {
                return f64::NEG_INFINITY;
            }
            if hx < 0 {
                return f64::NAN;
            }
            k -= 54;
            x *= TWO54;
            hx = (x.to_bits() >> 32) as i32;
        }
        if hx >= 0x7ff0_0000 {
            return x + x;
        }
        k += (hx >> 20) - 1023;
        hx &= 0x000f_ffff;
        let i = (hx + 0x95f64) & 0x10_0000;
        let high = (hx | (i ^ 0x3ff0_0000)) as u32;
        x = f64::from_bits((u64::from(high) << 32) | (x.to_bits() & 0xffff_ffff));
        k += i >> 20;
        let f = x - 1.0;
        let dk = f64::from(k);
        if (0x000f_ffff & (2 + hx)) < 3 {
            if f == 0.0 {
                return if k == 0 { 0.0 } else { dk * LN2_HI + dk * LN2_LO };
            }
            let r = f * f * (0.5 - 0.333_333_333_333_333_3 * f);
            return if k == 0 { f - r } else { dk * LN2_HI - ((r - dk * LN2_LO) - f) };
        }
        let s = f / (2.0 + f);
        let z = s * s;
        let mut i = hx - 0x6147a;
        let w = z * z;
        let j = 0x6b851 - hx;
        let t1 = w * (LG[1] + w * (LG[3] + w * LG[5]));
        let t2 = z * (LG[0] + w * (LG[2] + w * (LG[4] + w * LG[6])));
        i |= j;
        let r = t2 + t1;
        if i > 0 {
            let hfsq = 0.5 * f * f;
            if k == 0 {
                f - (hfsq - s * (hfsq + r))
            } else {
                dk * LN2_HI - ((hfsq - (s * (hfsq + r) + dk * LN2_LO)) - f)
            }
        } else if k == 0 {
            f - s * (f - r)
        } else {
            dk * LN2_HI - ((s * (f - r) - dk * LN2_LO) - f)
        }
    }

    /// `logSumExp`. `Math.max` of a NaN is a NaN.
    fn log_sum_exp(x: f64, y: f64) -> f64 {
        let m = max(x, y);
        m + ln(exp(x - m) + exp(y - m))
    }

    fn max(x: f64, y: f64) -> f64 {
        if x.is_nan() || y.is_nan() { f64::NAN } else { x.max(y) }
    }

    fn cost(yes: f64, no: f64, b: f64) -> f64 {
        b * log_sum_exp(yes / b, no / b)
    }

    /// `priceYes`.
    pub fn price(yes: f64, no: f64, b: f64) -> f64 {
        let m = max(yes / b, no / b);
        let (y, n) = (exp(yes / b - m), exp(no / b - m));
        y / (y + n)
    }

    /// `sharesForBudget`.
    pub fn shares_for(yes: f64, no: f64, b: f64, on_yes: bool, budget: f64) -> f64 {
        if budget <= 0.0 {
            return 0.0;
        }
        let (x_yes, x_no) = (yes / b, no / b);
        let m = max(x_yes, x_no);
        let (a, c) = if on_yes { (exp(x_yes - m), exp(x_no - m)) } else { (exp(x_no - m), exp(x_yes - m)) };
        let em = exp(budget / b);
        let numerator = em * (a + c) - c;
        b * (ln(numerator) - ln(a))
    }

    /// `proceedsForShares`: rounded down, so that a buy and a sale never give back more than was paid.
    pub fn proceeds(yes: f64, no: f64, b: f64, on_yes: bool, shares: f64) -> f64 {
        if !shares.is_finite() || shares <= 0.0 {
            return 0.0;
        }
        let before = cost(yes, no, b);
        let after = if on_yes { cost(yes - shares, no, b) } else { cost(yes, no - shares, b) };
        let diff = before - after;
        if !diff.is_finite() || diff <= 0.0 { 0.0 } else { diff.floor() }
    }
}

/// `PredictionError`: the route answers it, so it is kept for nobody and thrown by nobody.
fn no(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

const PRICE_MOVED: (&str, &str) =
    ("PREDICTION_PRICE_MOVED", "The price moved while you were trading. Check the new quote and try again");
const NOT_ENOUGH: (&str, &str) = ("PREDICTION_NOT_ENOUGH_SHARES", "You do not hold that many shares");

fn refusal((code, text): (&str, &str)) -> Fail {
    Reply::code(409, code, text).into()
}

struct Market {
    id: String,
    title: String,
    description: Option<String>,
    status: String,
    is_ai: bool,
    resolver: Option<String>,
    subject: Option<String>,
    yes: f64,
    no: f64,
    b: f64,
    volume: i32,
    closes: Option<At>,
    resolved: Option<At>,
    created: At,
    creator: Option<String>,
}

const MARKET: &str = r#"select id, title, description, status::text, "isAiGenerated", "resolverKey", "subjectUrl",
    "qYes", "qNo", b, volume, "closesAt", "resolvedAt", "createdAt", "creatorId" from prediction where id = $1"#;

impl Market {
    fn read(row: &tokio_postgres::Row) -> Result<Market, Fail> {
        Ok(Market {
            id: row.try_get(0)?,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            status: row.try_get(3)?,
            is_ai: row.try_get(4)?,
            resolver: row.try_get(5)?,
            subject: row.try_get(6)?,
            yes: row.try_get(7)?,
            no: row.try_get(8)?,
            b: row.try_get(9)?,
            volume: row.try_get(10)?,
            closes: row.try_get(11)?,
            resolved: row.try_get(12)?,
            created: row.try_get(13)?,
            creator: row.try_get(14)?,
        })
    }

    async fn in_tx(tx: &Tx, market: &str) -> Result<Option<Market>, Fail> {
        tx.one("prediction.find", MARKET, &[&market]).await?.map(|row| Market::read(&row)).transpose()
    }
}

#[derive(Serialize)]
struct Creator {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Position {
    yes_shares: f64,
    no_shares: f64,
    spent: i32,
    received: i32,
    settled: bool,
}

/// `SerializedMarket`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown {
    id: String,
    title: String,
    description: Option<String>,
    status: String,
    is_ai_generated: bool,
    is_auto: bool,
    subject_url: Option<String>,
    yes_percent: f64,
    q_yes: f64,
    q_no: f64,
    b: f64,
    volume: i32,
    closes_at: Option<At>,
    resolved_at: Option<At>,
    created_at: At,
    creator: Option<Creator>,
    position: Option<Position>,
}

const CREATOR: &str = r#"select id, name, handle, image from "user" where id = $1"#;
const POSITION: &str = r#"select "yesShares", "noShares", spent, received, settled from prediction_position
    where "predictionId" = $1 and "userId" = $2"#;

/// `serializeMarket`, of the market with its maker and the viewer's position.
fn shown(
    m: Market,
    creator: Option<tokio_postgres::Row>,
    position: Option<tokio_postgres::Row>,
) -> Result<Shown, Fail> {
    let creator = match creator {
        None => None,
        Some(row) => Some(Creator {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
            image: row.try_get(3)?,
        }),
    };
    let position = match position {
        None => None,
        Some(row) => Some(Position {
            yes_shares: row.try_get(0)?,
            no_shares: row.try_get(1)?,
            spent: row.try_get(2)?,
            received: row.try_get(3)?,
            settled: row.try_get(4)?,
        }),
    };
    let percent = (lmsr::price(m.yes, m.no, m.b) * 100.0 + 0.5).floor();
    Ok(Shown {
        id: m.id,
        title: m.title,
        description: m.description,
        status: m.status,
        is_ai_generated: m.is_ai,
        is_auto: m.resolver.is_some(),
        subject_url: m.subject,
        yes_percent: percent.clamp(1.0, 99.0),
        q_yes: m.yes,
        q_no: m.no,
        b: m.b,
        volume: m.volume,
        closes_at: m.closes,
        resolved_at: m.resolved,
        created_at: m.created,
        creator,
        position,
    })
}

/// The market as it is now, inside a transaction.
async fn view(tx: &Tx, market: &str, user: &str) -> Result<Shown, Fail> {
    let m = Market::in_tx(tx, market).await?.ok_or_else(|| Fail::broke("the market has gone"))?;
    let creator = match &m.creator {
        Some(id) => tx.one("user.creator", CREATOR, &[id]).await?,
        None => None,
    };
    let position = tx.one("predictionPosition.mine", POSITION, &[&market, &user]).await?;
    shown(m, creator, position)
}

#[derive(Serialize)]
struct One {
    market: Shown,
}

async fn market(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (market, viewer) = (ctx.param("id"), ctx.member().map(|user| user.id.as_str()));
    let Some(row) = ctx.db.one("prediction.find", MARKET, &[&market]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let m = Market::read(&row)?;
    // One that nobody has let through is its maker's alone.
    if matches!(m.status.as_str(), "PENDING" | "DENIED") && (viewer.is_none() || m.creator.as_deref() != viewer) {
        return Ok(Reply::error(404, "Not found"));
    }
    let creator = match &m.creator {
        Some(id) => ctx.db.one("user.creator", CREATOR, &[id]).await?,
        None => None,
    };
    let position = match viewer {
        Some(viewer) => ctx.db.one("predictionPosition.mine", POSITION, &[&market, &viewer]).await?,
        None => None,
    };
    Reply::json(&One { market: shown(m, creator, position)? })
}

/// A refusal of a schema with `verboseValidationErrors`: Zod's own sentence for the first thing that is wrong.
fn saying(message: &str) -> Invalid {
    Invalid::Saying(Box::new(Reply::error(400, message)))
}

/// What Zod calls a value it did not expect.
fn received(value: Option<&Json>) -> &'static str {
    match value {
        None => "undefined",
        Some(Json::Null) => "null",
        Some(Json::Bool(_)) => "boolean",
        Some(Json::Number(n)) if *n == f64::INFINITY => "Infinity",
        Some(Json::Number(n)) if *n == f64::NEG_INFINITY => "-Infinity",
        Some(Json::Number(_)) => "number",
        Some(Json::String(_)) => "string",
        Some(Json::Array(_)) => "array",
        Some(Json::Object(_)) => "object",
    }
}

fn expected(kind: &str, value: Option<&Json>) -> Invalid {
    saying(&format!("Invalid input: expected {kind}, received {}", received(value)))
}

fn fields(body: &Json) -> Result<valid::Fields<'_>, Invalid> {
    valid::object(body).map_err(|_| expected("object", Some(body)))
}

/// `z.number()`, which no infinity is.
fn number(value: Option<&Json>) -> Result<f64, Invalid> {
    value.and_then(Json::as_f64).filter(|n| n.is_finite()).ok_or_else(|| expected("number", value))
}

/// `z.number().int().min(…).max(…)`: whole, exact in JavaScript, and then within its bounds.
fn whole(value: Option<&Json>, least: i64, most: Option<i64>) -> Result<i64, Invalid> {
    let n = number(value)?;
    if n.fract() != 0.0 {
        return Err(saying("Invalid input: expected int, received number"));
    }
    if n > js::MAX_SAFE_INTEGER as f64 {
        return Err(saying(&format!("Too big: expected int to be <={}", js::MAX_SAFE_INTEGER)));
    }
    if n < -js::MAX_SAFE_INTEGER as f64 {
        return Err(saying(&format!("Too small: expected int to be >=-{}", js::MAX_SAFE_INTEGER)));
    }
    let n = n as i64;
    if n < least {
        return Err(saying(&format!("Too small: expected number to be >={least}")));
    }
    if let Some(most) = most.filter(|most| n > *most) {
        return Err(saying(&format!("Too big: expected number to be <={most}")));
    }
    Ok(n)
}

/// `z.number().finite().positive()`.
fn positive(value: Option<&Json>) -> Result<f64, Invalid> {
    let n = number(value)?;
    if n > 0.0 { Ok(n) } else { Err(saying("Too small: expected number to be >0")) }
}

/// `z.enum(['YES', 'NO'])`.
fn side(value: Option<&Json>) -> Result<bool, Invalid> {
    match value.and_then(Json::as_str) {
        Some("YES") => Ok(true),
        Some("NO") => Ok(false),
        _ => Err(saying(r#"Invalid option: expected one of "YES"|"NO""#)),
    }
}

/// `z.string().min(…).max(…)`, or with `.trim()` what is left of it.
fn string(value: Option<&Json>, least: usize, most: usize, trim: bool) -> Result<&str, Invalid> {
    let text = value.and_then(Json::as_str).ok_or_else(|| expected("string", value))?;
    let text = if trim { js::trim(text) } else { text };
    if js::len(text) < least {
        return Err(saying(&format!("Too small: expected string to have >={least} characters")));
    }
    if js::len(text) > most {
        return Err(saying(&format!("Too big: expected string to have <={most} characters")));
    }
    Ok(text)
}

struct Buy {
    on_yes: bool,
    amount: i32,
    least: Option<f64>,
}

impl Input for Buy {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = fields(given.body)?;
        let on_yes = side(fields.get("side"))?;
        let amount = whole(fields.get("amount"), 1, Some(100_000))? as i32;
        let least = fields.get("minShares").map(|value| positive(Some(value))).transpose()?;
        Ok(Buy { on_yes, amount, least })
    }
}

/// Whether a market takes trades: the guards of a buy and a sale.
fn open(m: Option<Market>) -> Result<(), Fail> {
    let Some(m) = m else { return Err(no(404, "Market not found")) };
    if m.status != "OPEN" {
        return Err(no(400, "Market is not open for trading"));
    }
    if m.closes.is_some_and(|closes| closes <= At::now()) {
        return Err(no(400, "Trading has closed for this market"));
    }
    Ok(())
}

/// The row lock of a market, taken before any money moves: trades, sales and resolutions wait in one line. False when
/// it was resolved meanwhile.
async fn lock(tx: &Tx, market: &str, volume: i32) -> Result<bool, Fail> {
    let sql = r#"update prediction set volume = volume + $2, "updatedAt" = $3
        where id = $1 and status = 'OPEN' returning 1"#;
    Ok(!tx.all("prediction.lock", sql, &[&market, &volume, &At::now()]).await?.is_empty())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bought {
    market: Shown,
    shares_bought: f64,
    new_balance: i64,
}

/// `placeTrade`.
async fn trade(ctx: Ctx, Buy { on_yes, amount, least }: Buy) -> Result<Reply, Fail> {
    let (user, market) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let tx = ctx.db.begin().await?;
    open(Market::in_tx(&tx, &market).await?)?;
    if !lock(&tx, &market, amount).await? {
        return Err(no(400, "Market is not open for trading"));
    }
    let m = Market::in_tx(&tx, &market).await?.ok_or_else(|| Fail::broke("the market has gone"))?;
    ledger::ensure_profile(&tx, &user).await?;
    let shares = lmsr::shares_for(m.yes, m.no, m.b, on_yes, f64::from(amount));
    if !shares.is_finite() || shares <= 0.0 {
        return Err(no(400, "Trade too small"));
    }
    if least.is_some_and(|least| shares < least) {
        return Err(refusal(PRICE_MOVED));
    }
    let side = if on_yes { "YES" } else { "NO" };
    let note = format!("{side} position");
    let entry = Entry {
        kind: "WAGER",
        entity_type: Some("prediction"),
        entity_id: Some(&market),
        note: Some(&note),
        key: None,
    };
    if ledger::debit(&tx, &user, i64::from(amount), &entry, false).await? != Paid::Done {
        return Err(no(400, "Insufficient coins"));
    }
    let new_balance = ledger::balance(&tx, &user).await?;

    let (yes, no_) = if on_yes { (shares, 0.0) } else { (0.0, shares) };
    let sql = if on_yes {
        r#"update prediction set "qYes" = "qYes" + $2, "updatedAt" = $3 where id = $1"#
    } else {
        r#"update prediction set "qNo" = "qNo" + $2, "updatedAt" = $3 where id = $1"#
    };
    tx.all("prediction.bought", sql, &[&market, &shares, &At::now()]).await?;
    let last = lmsr::price(m.yes + yes, m.no + no_, m.b);
    let sql = r#"insert into prediction_position
        (id, "predictionId", "userId", "yesShares", "noShares", spent, "lastP", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)
        on conflict ("predictionId", "userId") do update set "lastP" = $7,
            "yesShares" = prediction_position."yesShares" + $4, "noShares" = prediction_position."noShares" + $5,
            spent = prediction_position.spent + $6, "updatedAt" = $8"#;
    let args: [&dyn crate::db::Arg; 8] = [&id::cuid(), &market, &user, &yes, &no_, &amount, &last, &At::now()];
    tx.all("predictionPosition.bought", sql, &args).await?;
    let shown = view(&tx, &market, &user).await?;
    tx.commit().await?;
    Reply::json(&Bought { market: shown, shares_bought: shares, new_balance })
}

struct Sale {
    on_yes: bool,
    shares: f64,
    least: i64,
    key: String,
}

impl Input for Sale {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = fields(given.body)?;
        let on_yes = side(fields.get("side"))?;
        let shares = positive(fields.get("shares"))?;
        let least = whole(fields.get("minProceeds"), 0, None)?;
        let key = string(fields.get("key"), 8, 36, false)?;
        if !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-') {
            return Err(saying("Invalid string: must match pattern /^[A-Za-z0-9_-]+$/"));
        }
        Ok(Sale { on_yes, shares, least, key: key.to_owned() })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sold {
    market: Shown,
    shares_sold: f64,
    proceeds: i64,
    new_balance: i64,
    replayed: bool,
}

/// The answer to a sale that was made before under this key, if it was.
async fn replay(tx: &Tx, key: &str, market: &str, user: &str) -> Result<Option<Sold>, Fail> {
    let sql = r#"select amount from coin_transaction where "idempotencyKey" = $1"#;
    let Some(row) = tx.one("coinTransaction.sale", sql, &[&key]).await? else { return Ok(None) };
    let proceeds = row.try_get(0)?;
    let shown = view(tx, market, user).await?;
    let new_balance = ledger::balance(tx, user).await?;
    Ok(Some(Sold { market: shown, shares_sold: 0.0, proceeds, new_balance, replayed: true }))
}

/// Fractional holdings: a sale may exceed the holding by this much and is clamped to it.
const EPSILON: f64 = 1e-9;

/// `sellShares`.
async fn sell(ctx: Ctx, asked: Sale) -> Result<Reply, Fail> {
    let (user, market) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let Sale { on_yes, shares: requested, least, key } = asked;
    let key = format!("prediction-sale:{market}:{user}:{key}");
    let tx = ctx.db.begin().await?;

    // Before anything is written.
    if let Some(sold) = replay(&tx, &key, &market, &user).await? {
        tx.commit().await?;
        return Reply::json(&sold);
    }
    open(Market::in_tx(&tx, &market).await?)?;
    let held_it = lock(&tx, &market, 0).await?;
    // A retry that waited for the lock behind the first: it has committed by now.
    if let Some(sold) = replay(&tx, &key, &market, &user).await? {
        tx.commit().await?;
        return Reply::json(&sold);
    }
    if !held_it {
        return Err(no(400, "Market is not open for trading"));
    }

    // Under the lock.
    let m = Market::in_tx(&tx, &market).await?.ok_or_else(|| Fail::broke("the market has gone"))?;
    let sql = r#"select id, "yesShares", "noShares" from prediction_position
        where "predictionId" = $1 and "userId" = $2"#;
    let Some(position) = tx.one("predictionPosition.held", sql, &[&market, &user]).await? else {
        return Err(refusal(NOT_ENOUGH));
    };
    let position_id: String = position.try_get(0)?;
    let held: f64 = position.try_get(if on_yes { 1 } else { 2 })?;
    if requested > held + EPSILON {
        return Err(refusal(NOT_ENOUGH));
    }
    let shares = requested.min(held);
    let proceeds = lmsr::proceeds(m.yes, m.no, m.b, on_yes, shares);
    if proceeds < 1.0 {
        return Err(no(400, "Trade too small"));
    }
    if proceeds < least as f64 {
        return Err(refusal(PRICE_MOVED));
    }
    // Beyond what the column holds: Node's write fails.
    let proceeds = i32::try_from(proceeds as i64).map_err(|_| Fail::broke("proceeds past an int"))?;

    let (yes, no_) = if on_yes { (shares, 0.0) } else { (0.0, shares) };
    let last = lmsr::price(m.yes - yes, m.no - no_, m.b);
    // The position first, and only if it still holds them.
    let sql = if on_yes {
        r#"update prediction_position set "yesShares" = "yesShares" - $2, received = received + $3, "lastP" = $4,
            "updatedAt" = $5 where id = $1 and "yesShares" >= $2 returning 1"#
    } else {
        r#"update prediction_position set "noShares" = "noShares" - $2, received = received + $3, "lastP" = $4,
            "updatedAt" = $5 where id = $1 and "noShares" >= $2 returning 1"#
    };
    let args: [&dyn crate::db::Arg; 5] = [&position_id, &shares, &proceeds, &last, &At::now()];
    if tx.all("predictionPosition.sold", sql, &args).await?.is_empty() {
        return Err(refusal(NOT_ENOUGH));
    }
    let sql = if on_yes {
        r#"update prediction set "qYes" = "qYes" - $2, "updatedAt" = $3 where id = $1"#
    } else {
        r#"update prediction set "qNo" = "qNo" - $2, "updatedAt" = $3 where id = $1"#
    };
    tx.all("prediction.sold", sql, &[&market, &shares, &At::now()]).await?;
    let side = if on_yes { "YES" } else { "NO" };
    let note = format!("{side} shares sold");
    let entry = Entry {
        kind: "WAGER",
        entity_type: Some("prediction"),
        entity_id: Some(&market),
        note: Some(&note),
        key: Some(&key),
    };
    // The key is there already: the shares must not leave unpaid, so all of the sale is undone.
    if ledger::credit(&tx, &user, i64::from(proceeds), &entry).await? != Paid::Done {
        return Err(no(409, "Sale already recorded"));
    }
    let shown = view(&tx, &market, &user).await?;
    let new_balance = ledger::balance(&tx, &user).await?;
    tx.commit().await?;
    let proceeds = i64::from(proceeds);
    Reply::json(&Sold { market: shown, shares_sold: shares, proceeds, new_balance, replayed: false })
}

/// `z.string().datetime()`: a day of the calendar, a time with seconds, and `Z`.
fn is_datetime(text: &str) -> bool {
    fn digits(part: &str) -> Option<&str> {
        (!part.is_empty() && part.bytes().all(|b| b.is_ascii_digit())).then_some(part)
    }
    let check = || {
        let (day, time) = text.strip_suffix('Z')?.split_once('T')?;
        let (clock, fraction) = time.split_once('.').map_or((time, None), |(clock, rest)| (clock, Some(rest)));
        if fraction.is_some_and(|fraction| digits(fraction).is_none()) {
            return None;
        }
        let parts = |text: &str, separator: char, lengths: [usize; 3]| -> Option<[u32; 3]> {
            let mut found = text.split(separator);
            let mut out = [0; 3];
            for (out, length) in out.iter_mut().zip(lengths) {
                *out = found.next().and_then(digits).filter(|part| part.len() == length)?.parse().ok()?;
            }
            found.next().is_none().then_some(out)
        };
        let [year, month, date] = parts(day, '-', [4, 2, 2])?;
        let [hour, minute, second] = parts(clock, ':', [2, 2, 2])?;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (date >= 1 && date <= days && hour < 24 && minute < 60 && second < 60).then_some(())
    };
    check().is_some()
}

struct Submitted {
    title: String,
    description: Option<String>,
    closes: Option<String>,
}

impl Input for Submitted {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = fields(given.body)?;
        let title = string(fields.get("title"), 8, 160, true)?.to_owned();
        let description = fields.get("description").map(|value| string(Some(value), 0, 1000, true)).transpose()?;
        let closes = match fields.get("closesAt") {
            None | Some(Json::Null) => None,
            Some(value) => {
                let text = value.as_str().ok_or_else(|| expected("string", Some(value)))?;
                if !is_datetime(text) {
                    return Err(saying("Invalid ISO datetime"));
                }
                Some(text.to_owned())
            }
        };
        let description = description.filter(|text| !text.is_empty()).map(str::to_owned);
        Ok(Submitted { title, description, closes })
    }
}

/// Submissions of one member from one address. Node counts them in its own memory, so does this.
static SUBMITTED: LazyLock<Limiter> =
    LazyLock::new(|| Limiter::new(None, std::env::var("RATE_LIMIT_MULTIPLIER").ok().as_deref()));

async fn submit(ctx: Ctx, asked: Submitted) -> Result<Reply, Fail> {
    let user = ctx.me()?.id.clone();
    let limit = Limit::new("prediction-create", 6.0, 60_000);
    if let Some(refused) = SUBMITTED.check(&limit, &format!("{user}:{}", ctx.ip())).await {
        let slow = Reply::error(429, "Slow down a moment before submitting another prediction.");
        let wait = refused.headers.get(header::RETRY_AFTER).and_then(|wait| wait.to_str().ok()).unwrap_or("60");
        return Ok(slow.header(header::RETRY_AFTER, wait));
    }
    let closes = match &asked.closes {
        None => None,
        Some(text) => {
            let at = At::parse(text).ok_or_else(|| Fail::broke("a date that could not be read"))?;
            if at <= At::now() {
                return Ok(Reply::error(400, "Close time must be in the future"));
            }
            Some(at)
        }
    };
    let sql = r#"select count(*) from prediction where "creatorId" = $1 and status = 'PENDING'"#;
    let pending = ctx.db.one("prediction.pending", sql, &[&user]).await?;
    if pending.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 10 {
        return Ok(Reply::error(400, "You already have several predictions awaiting approval."));
    }
    let market = id::cuid();
    let sql = r#"insert into prediction (id, title, description, "creatorId", "closesAt", status, "updatedAt")
        values ($1, $2, $3, $4, $5, 'PENDING', $6)"#;
    let args: [&dyn crate::db::Arg; 6] = [&market, &asked.title, &asked.description, &user, &closes, &At::now()];
    ctx.db.all("prediction.create", sql, &args).await?;
    let row = ctx.db.one("prediction.find", MARKET, &[&market]).await?;
    let m = Market::read(&row.ok_or_else(|| Fail::broke("the market has gone"))?)?;
    let creator = ctx.db.one("user.creator", CREATOR, &[&user]).await?;
    Ok(Reply::json(&One { market: shown(m, creator, None)? })?.status(StatusCode::CREATED))
}

/// `commentSchema`.
struct Said(String);

impl Input for Said {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Said(fields.must("body", valid::trimmed(1..=500))?.to_owned()))
    }
}

/// `restrictionResponse(userId, 'comment')`: a member a moderator has timed out of commenting.
async fn restricted(ctx: &Ctx, user: &str) -> Result<Option<Reply>, Fail> {
    let sql = r#"select "expiresAt" from feature_restriction
        where "userId" = $1 and feature = 'comment' and "liftedAt" is null
        and ("expiresAt" is null or "expiresAt" > $2)"#;
    let rows = ctx.db.all("featureRestriction.active", sql, &[&user, &At::now()]).await?;
    let mut ends: Option<Option<At>> = None;
    for row in &rows {
        let end: Option<At> = row.try_get(0)?;
        // The one that lasts longest; none ends last of all.
        ends = Some(match (ends, end) {
            (Some(None), _) | (_, None) => None,
            (Some(Some(known)), Some(end)) => Some(known.max(end)),
            (None, Some(end)) => Some(end),
        });
    }
    let Some(until) = ends else { return Ok(None) };
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Refusal<'a> {
        error: String,
        code: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        ends_at: Option<At>,
        feature: &'a str,
        until: Option<At>,
    }
    let (error, code) = match until {
        None => ("This is restricted on your account. See Settings, Account status".to_owned(), "FEATURE_RESTRICTED"),
        Some(until) => (
            format!("This is restricted on your account until {until}. See Settings, Account status"),
            "FEATURE_RESTRICTED_UNTIL",
        ),
    };
    let body = Refusal { error, code, ends_at: until, feature: "comment", until };
    Ok(Some(Reply::json(&body)?.status(StatusCode::FORBIDDEN)))
}

#[derive(Serialize)]
struct Posted {
    comment: Comment,
}

/// `addComment`, with the position the member holds as they say it.
async fn comment(ctx: Ctx, Said(body): Said) -> Result<Reply, Fail> {
    let (user, market) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if let Some(refused) = restricted(&ctx, &user).await? {
        return Ok(refused);
    }
    let sql = r#"select 1 from prediction where id = $1 and (status not in ('PENDING', 'DENIED') or "creatorId" = $2)"#;
    if ctx.db.one("prediction.visible", sql, &[&market, &user]).await?.is_none() {
        return Ok(Reply::error(404, "Not found"));
    }
    let (mut side, mut shares) = (None, 0);
    if let Some(row) = ctx.db.one("predictionPosition.mine", POSITION, &[&market, &user]).await? {
        let (yes, no_): (f64, f64) = (row.try_get(0)?, row.try_get(1)?);
        // `heldSide`.
        if yes >= 0.5 || no_ >= 0.5 {
            let (name, held) = if yes >= no_ { ("YES", yes) } else { ("NO", no_) };
            let held = (held + 0.5).floor();
            if held > f64::from(i32::MAX) {
                return Err(Fail::broke("shares past an int"));
            }
            (side, shares) = (Some(name), held as i32);
        }
    }
    let id = id::cuid();
    let sql = r#"insert into prediction_comment (id, "predictionId", "userId", body, side, shares)
        values ($1, $2, $3, $4, $5, $6)"#;
    let args: [&dyn crate::db::Arg; 6] = [&id, &market, &user, &body, &side, &shares];
    ctx.db.all("predictionComment.create", sql, &args).await?;
    let sql = r#"select c.id, c.body, c.side, c.shares, c."createdAt", u.id, u.handle, u.name, u.image
        from prediction_comment c join "user" u on u.id = c."userId" where c.id = $1"#;
    let row = ctx.db.one("predictionComment.find", sql, &[&id]).await?;
    let comment = read_comment(&row.ok_or_else(|| Fail::broke("the comment has gone"))?)?;
    Ok(Reply::json(&Posted { comment })?.status(StatusCode::CREATED))
}

/// `deleteComment`: its author, or an admin, whose removal of another's is on the record.
async fn delete_comment(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (user, admin, comment) = (ctx.me()?.id.clone(), ctx.is_admin(), ctx.param("id"));
    let not_found = || Ok(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    let sql = r#"select "userId", "predictionId" from prediction_comment where id = $1"#;
    let Some(row) = ctx.db.one("predictionComment.owner", sql, &[&comment]).await? else { return not_found() };
    let (author, market): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    if author != user && !admin {
        return not_found();
    }
    let tx = ctx.db.begin().await?;
    let sql = "delete from prediction_comment where id = $1 returning 1";
    let removed = !tx.all("predictionComment.delete", sql, &[&comment]).await?.is_empty();
    if removed && author != user {
        let sql = r#"insert into admin_audit_log (id, "adminId", action, "targetType", "targetId", detail)
            values ($1, $2, 'prediction-comment.delete', 'prediction-comment', $3, $4)"#;
        let detail = format!("market {market}");
        let detail = js::head(&detail, 500);
        tx.all("adminAuditLog.create", sql, &[&id::cuid(), &user, &comment, &detail]).await?;
    }
    tx.commit().await?;
    if !removed {
        return not_found();
    }
    #[derive(Serialize)]
    struct Deleted {
        deleted: bool,
    }
    Reply::json(&Deleted { deleted: true })
}

fn read_comment(row: &tokio_postgres::Row) -> Result<Comment, Fail> {
    Ok(Comment {
        id: row.try_get(0)?,
        body: row.try_get(1)?,
        side: row.try_get(2)?,
        shares: row.try_get(3)?,
        created_at: row.try_get(4)?,
        user: Author { id: row.try_get(5)?, handle: row.try_get(6)?, name: row.try_get(7)?, image: row.try_get(8)? },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Node 26 says, to the last bit.
    #[test]
    fn the_market_maker_is_nodes() {
        assert_eq!(lmsr::ln(2.0), std::f64::consts::LN_2);
        assert_eq!(lmsr::price(0.0, 0.0, 120.0), 0.5);
        // A budget of the market's own size, whose exponential V8 and fdlibm write differently.
        assert_eq!(lmsr::exp(1.0), std::f64::consts::E);
        assert_eq!(lmsr::shares_for(0.0, 351.302_025_385_115_14, 120.0, true, 120.0), 426.015_528_915_418_54);
        let shares = lmsr::shares_for(0.0, 0.0, 120.0, true, 100.0);
        assert!(lmsr::proceeds(shares, 0.0, 120.0, true, shares) <= 100.0);
        assert!(is_datetime("2030-01-01T00:00:00.5Z") && is_datetime("2028-02-29T23:59:59Z"));
        for text in ["2030-02-29T00:00:00Z", "2030-01-01T00:00Z", "2030-01-01T24:00:00Z", "2030-01-01T00:00:00+01:00"] {
            assert!(!is_datetime(text), "{text}");
        }
    }

    #[test]
    fn a_cursor_is_a_moment_and_an_id() {
        assert_eq!(place("12.c.d"), Some((At(12), "c.d".to_owned())));
        for text in ["", "12", "12.", ".c", "-1.c", "x.c", "1e99.c", "NaN.c"] {
            assert_eq!(place(text), None, "{text}");
        }
    }
}
