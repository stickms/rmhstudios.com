//! Moving one's own coins and reading what moved (`lib/api/routes/coins.claim.server.ts`,
//! `lib/economy/api/coins.purchase.server.ts`, `coins.statement.server.ts`, `lib/economy/statement.ts`).
//!
//! Tips, coin gifts and bets stay with Node: the first two tell the recipient, which needs notifications and Web Push,
//! and a bet is decided by chance, so no comparison could show that it pays what Node pays.

use std::collections::HashMap;

use http::{HeaderName, Method, header};
use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json as Any};
use crate::ledger::{self, Entry, Paid};
use crate::limit::Limit;
use crate::reply::Reply;

const CLAIM: Limit = Limit::new("coins-claim", 3.0, 60_000);
const PURCHASE: Limit = Limit::new("coins-purchase", 5.0, 60_000);
const STATEMENT: Limit = Limit::new("coin-statement", 20.0, 60_000).by_member();

/// `STATEMENT_CSV_MAX_ROWS`.
const MOST_ROWS: i64 = 20_000;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/coins/statement", statement).limit(STATEMENT),
        endpoint(Method::POST, "/api/coins/claim", claim).limit(CLAIM),
        endpoint(Method::POST, "/api/coins/purchase", purchase).limit(PURCHASE),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Claimed {
    new_balance: f64,
}

/// `Number(profile?.coins ?? 0)`, as the database has it now.
pub async fn coins_of(app: &App, member: &str) -> Result<f64, Fail> {
    let sql = r#"select coins from user_profile where "userId" = $1"#;
    let row = app.db.one("userProfile.coins", sql, &[&member]).await?;
    Ok(row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) as f64)
}

async fn claim(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let entry = Entry {
        entity_type: Some("daily-claim"),
        note: Some("Low-balance top-up"),
        ..Entry::default()
    };
    let tx = ctx.db.begin().await?;
    if ledger::top_up(&tx, me, 10, 10, &entry).await? != Paid::Done {
        return Ok(Reply::error(400, "You can only claim coins when your balance is below 10"));
    }
    tx.commit().await?;
    Reply::json(&Claimed { new_balance: coins_of(&ctx, me).await? })
}

/// `purchaseSchema`, answering with Zod's first message.
struct Buy;

impl Input for Buy {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = match given.body {
            Any::Object(_) => None,
            Any::Null => Some("null"),
            Any::Array(_) => Some("array"),
            Any::String(_) => Some("string"),
            Any::Bool(_) => Some("boolean"),
            Any::Number(number) if number.is_finite() => Some("number"),
            Any::Number(number) => Some(if *number > 0.0 { "Infinity" } else { "-Infinity" }),
        };
        let message = match kind {
            Some(kind) => format!("Invalid input: expected object, received {kind}"),
            None if given.body.get("item").and_then(Any::as_str) == Some("profile-pet") => return Ok(Buy),
            None => r#"Invalid input: expected "profile-pet""#.to_owned(),
        };
        Err(Invalid::Saying(Box::new(Reply::error(400, &message))))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bought {
    success: bool,
    new_balance: f64,
}

async fn purchase(ctx: Ctx, _: Buy) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let owned = || Ok(Reply::error(409, "You already own this item"));
    let tx = ctx.db.begin().await?;
    ledger::ensure_profile(&tx, me).await?;
    let sql = r#"select "hasProfilePet" from user_profile where "userId" = $1"#;
    if tx.one("userProfile.pet", sql, &[me]).await?.map_or(Ok(false), |row| row.try_get(0))? {
        return owned();
    }
    // The flip claims it once, and goes back with the debit if that fails.
    let sql = r#"update user_profile set "hasProfilePet" = true, "updatedAt" = $2
        where "userId" = $1 and "hasProfilePet" = false returning 1"#;
    if tx.all("userProfile.claimPet", sql, &[me, &At::now()]).await?.is_empty() {
        return owned();
    }
    let entry = Entry {
        entity_type: Some("profile-item"),
        entity_id: Some("profile-pet"),
        note: Some("profile-pet"),
        ..Entry::default()
    };
    if ledger::debit(&tx, me, 50, &entry, false).await? != Paid::Done {
        return Ok(Reply::error(400, "Insufficient coins"));
    }
    let coins = ledger::balance(&tx, me).await?;
    tx.commit().await?;
    Reply::json(&Bought { success: true, new_balance: coins as f64 })
}

struct Month {
    month: String,
    year: i64,
    number: i64,
    csv: bool,
}

impl Input for Month {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let month = given.query.last("month").ok_or(Invalid::Query)?;
        // `^\d{4}-(0[1-9]|1[0-2])$`
        let bytes = month.as_bytes();
        let shaped = bytes.len() == 7
            && bytes[4] == b'-'
            && bytes.iter().enumerate().all(|(at, byte)| at == 4 || byte.is_ascii_digit());
        if !shaped {
            return Err(Invalid::Query);
        }
        let year: i64 = month[..4].parse().map_err(|_| Invalid::Query)?;
        let number: i64 = month[5..].parse().map_err(|_| Invalid::Query)?;
        if !(1..=12).contains(&number) {
            return Err(Invalid::Query);
        }
        let format = given.query.one_of("format", &["json", "csv"])?;
        Ok(Month { month: month.to_owned(), year, number, csv: format == Some("csv") })
    }
}

/// `monthRange`: from the first of the month to the first of the next. None for one still to come, or too long ago.
fn range(month: &Month) -> Option<(At, At)> {
    let first = |year: i64, number: i64| At::parse(&format!("{year:04}-{number:02}-01"));
    let (year, number) = (month.year, month.number);
    // `Date.UTC` takes a year below 100 for one of the last century: too long ago either way.
    if year < 100 {
        return None;
    }
    let start = first(year, number)?;
    let end = if number == 12 { first(year + 1, 1)? } else { first(year, number + 1)? };
    let now = At::now();
    (start <= now && now.0 - start.0 <= 3 * 366 * DAY).then_some((start, end))
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    month: String,
    opening_balance: f64,
    closing_balance: f64,
    categories: Vec<Category>,
    total_in: f64,
    total_out: f64,
    net: f64,
    row_count: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    category: String,
    in_total: f64,
    out_total: f64,
    count: i64,
}

/// `categorize`.
fn category(kind: &str, incoming: bool) -> &'static str {
    match kind {
        "WAGER" => "staked",
        "GIFT" | "TIP" => "gifted",
        _ if incoming => "earned",
        _ => "spent",
    }
}

async fn statement(ctx: Ctx, asked: Month) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let invalid = || Ok(Reply::error(400, "INVALID_MONTH"));
    let Some((start, end)) = range(&asked) else { return invalid() };
    if asked.csv {
        return csv(&ctx, me, &asked.month, start, end).await;
    }
    let key = format!("statement:{me}:{}", asked.month);
    let load = async || summary(&ctx, me, &asked.month, start, end).await;
    let summary = ctx.cache.get(&key, Keep::ms(60_000).here(), load).await?;
    Ok(Reply::json(&*summary)?.header(header::CACHE_CONTROL, "private, no-store"))
}

async fn summary(app: &App, me: &str, month: &str, start: At, end: At) -> Result<Summary, Fail> {
    let received = r#"select type::text, coalesce(sum(amount), 0)::text, count(*) from coin_transaction
        where "recipientId" = $1 and "createdAt" >= $2 and "createdAt" < $3 group by type"#;
    let sent = r#"select type::text, coalesce(sum(amount), 0)::text, count(*) from coin_transaction
        where "senderId" = $1 and "createdAt" >= $2 and "createdAt" < $3 group by type"#;
    let received_after = r#"select coalesce(sum(amount), 0)::text from coin_transaction
        where "recipientId" = $1 and "createdAt" >= $2"#;
    let sent_after = r#"select coalesce(sum(amount), 0)::text from coin_transaction
        where "senderId" = $1 and "createdAt" >= $2"#;
    let ranged: [&dyn Arg; 3] = [&me, &start, &end];
    let after_end: [&dyn Arg; 2] = [&me, &end];
    let (received, sent, received_after, sent_after, coins) = tokio::try_join!(
        app.db.all("coinTransaction.received", received, &ranged),
        app.db.all("coinTransaction.sent", sent, &ranged),
        app.db.all("coinTransaction.receivedAfter", received_after, &after_end),
        app.db.all("coinTransaction.sentAfter", sent_after, &after_end),
        coins_of(app, me),
    )?;
    let mut categories: Vec<Category> = ["earned", "spent", "gifted", "staked"]
        .map(|name| Category { category: name.to_owned(), in_total: 0.0, out_total: 0.0, count: 0 })
        .into();
    let (mut total_in, mut total_out, mut row_count) = (0.0, 0.0, 0);
    for (rows, incoming) in [(&received, true), (&sent, false)] {
        for row in rows {
            let (kind, total, count): (&str, &str, i64) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
            let total = js::number(total);
            let name = category(kind, incoming);
            let Some(bucket) = categories.iter_mut().find(|one| one.category == name) else { continue };
            if incoming {
                bucket.in_total += total;
                total_in += total;
            } else {
                bucket.out_total += total;
                total_out += total;
            }
            bucket.count += count;
            row_count += count;
        }
    }
    let after = |rows: &[tokio_postgres::Row]| -> Result<f64, Fail> {
        Ok(rows.first().map(|row| row.try_get::<_, &str>(0)).transpose()?.map_or(0.0, js::number))
    };
    let closing = coins - (after(&received_after)? - after(&sent_after)?);
    let net = total_in - total_out;
    Ok(Summary {
        month: month.to_owned(),
        opening_balance: closing - net,
        closing_balance: closing,
        categories,
        total_in,
        total_out,
        net,
        row_count,
    })
}

/// `csvCell`: a text that a spreadsheet would read as a formula gets a quote before it.
fn cell(value: &str, is_text: bool) -> String {
    let mut text = value.to_owned();
    if is_text && text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        text.insert(0, '\'');
    }
    if text.contains(['"', ',', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text }
}

async fn csv(app: &App, me: &str, month: &str, start: At, end: At) -> Result<Reply, Fail> {
    let sql = r#"select id, "senderId", "recipientId", amount, type::text, note, "createdAt" from coin_transaction
        where "createdAt" >= $1 and "createdAt" < $2 and ("recipientId" = $3 or "senderId" = $3)
        order by "createdAt" asc, id asc limit $4"#;
    let mut rows = app.db.all("coinTransaction.statement", sql, &[&start, &end, &me, &(MOST_ROWS + 1)]).await?;
    let truncated = rows.len() as i64 > MOST_ROWS;
    rows.truncate(MOST_ROWS as usize);
    let mut others: Vec<String> = Vec::new();
    for row in &rows {
        let (sender, recipient): (Option<String>, Option<String>) = (row.try_get(1)?, row.try_get(2)?);
        others.extend(if recipient.as_deref() == Some(me) { sender } else { recipient });
    }
    others.sort();
    others.dedup();
    let sql = r#"select id, handle, name from "user" where id = any($1)"#;
    let mut names: HashMap<String, String> = HashMap::new();
    for row in &app.db.all("user.chips", sql, &[&others]).await? {
        let (handle, name): (Option<&str>, Option<&str>) = (row.try_get(1)?, row.try_get(2)?);
        let shown = match handle.filter(|handle| !handle.is_empty()) {
            Some(handle) => format!("@{handle}"),
            None => name.unwrap_or("member").to_owned(),
        };
        names.insert(row.try_get(0)?, shown);
    }
    let mut out = String::from("date_utc,type,category,direction,amount,counterparty,note,reference\r\n");
    for row in &rows {
        let (id, sender, recipient): (&str, Option<&str>, Option<&str>) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let (amount, kind, note): (i64, &str, Option<&str>) = (row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
        let at: At = row.try_get(6)?;
        let incoming = recipient == Some(me);
        let other = if incoming { sender } else { recipient };
        let other = match other {
            Some(other) => names.get(other).map_or("deleted user", String::as_str),
            None => "RMH Studios",
        };
        let amount = if incoming { amount as f64 } else { -(amount as f64) };
        let cells = [
            cell(&at.to_string(), true),
            cell(kind, true),
            cell(category(kind, incoming), true),
            cell(if incoming { "in" } else { "out" }, true),
            cell(&String::from_utf8_lossy(&js::stringify(&amount)?), false),
            cell(other, true),
            cell(note.unwrap_or_default(), true),
            cell(id, true),
        ];
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    }
    let file = format!("attachment; filename=\"rmh-coin-statement-{month}.csv\"");
    let reply = Reply { status: http::StatusCode::OK, headers: http::HeaderMap::new(), body: out.into() };
    let reply = reply
        .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, &file)
        .header(header::CACHE_CONTROL, "private, no-store")
        .header(HeaderName::from_static("x-content-type-options"), "nosniff");
    Ok(if truncated { reply.header(HeaderName::from_static("x-statement-truncated"), "1") } else { reply })
}
