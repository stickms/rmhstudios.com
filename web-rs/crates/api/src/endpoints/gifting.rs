//! Gifts paid for now and given on a date, and what a gifted membership costs
//! (`lib/gifting/scheduled-gift.server.ts`, `lib/gifting/api/gift-sub.server.ts`).
//!
//! Gifting a membership, a coin gift and a drawn partner's gift stay with Node: each tells the recipient, which needs
//! notifications and Web Push.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY, Json as Any};
use crate::ledger::{self, Entry, Paid};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid;

const SEND: Limit = Limit::new("sgift-send", 10.0, 60_000).by_member();

/// `SCHEDULE_MIN_LEAD_MS`, `SCHEDULE_MAX_LEAD_MS`, `SCHEDULED_GIFT_MAX_PENDING`.
const LEAST_LEAD: i64 = 5 * 60_000;
const MOST_LEAD: i64 = 366 * DAY;
const MOST_PENDING: i64 = 20;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/gift-sub", prices).for_whom(Who::Unasked),
        endpoint(Method::GET, "/api/gifts/scheduled", list).limit(READ),
        endpoint(Method::POST, "/api/gifts/scheduled", send).limit(SEND).idempotent(),
        endpoint(Method::DELETE, "/api/gifts/scheduled/$id", cancel).limit(WRITE),
        endpoint(Method::POST, "/api/gifts/scheduled/$id/unwrap", unwrap).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Prices {
    prices: ByTier<u32>,
    labels: ByTier<&'static str>,
}

#[derive(Serialize)]
struct ByTier<T> {
    starter: T,
    pro: T,
}

/// `GIFT_PRICES` and `GIFT_TIER_LABELS` (`lib/gifting/gift.server.ts`).
async fn prices(_: Ctx, (): ()) -> Result<Json<Prices>, Fail> {
    Ok(Json(Prices {
        prices: ByTier { starter: 600, pro: 1800 },
        labels: ByTier { starter: "Pro", pro: "Max" },
    }))
}

/// `z.string().datetime()`: a day that is in the calendar, a time with its seconds, and `Z`.
pub(crate) fn datetime(value: &Any) -> Result<At, valid::No> {
    let text = value.as_str().ok_or(valid::No)?;
    let bytes = text.as_bytes();
    let digit = |at: usize| bytes.get(at).is_some_and(u8::is_ascii_digit);
    let shaped = bytes.len() >= 20
        && (0..19).all(|at| match at {
            4 | 7 => bytes[at] == b'-',
            10 => bytes[at] == b'T',
            13 | 16 => bytes[at] == b':',
            _ => digit(at),
        });
    let rest = text.get(19..).and_then(|rest| rest.strip_suffix('Z'));
    let fraction = rest.is_some_and(|rest| {
        rest.is_empty()
            || rest.strip_prefix('.').is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
    });
    if !shaped || !fraction {
        return Err(valid::No);
    }
    let number = |from: usize, to: usize| text[from..to].parse::<i64>().map_err(|_| valid::No);
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(valid::No),
    };
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !(1..=days).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return Err(valid::No);
    }
    let seconds = At::parse(&format!("{}Z", &text[..19])).ok_or(valid::No)?;
    let millis: String = rest.unwrap_or_default().chars().skip(1).chain("000".chars()).take(3).collect();
    Ok(seconds.plus(millis.parse().map_err(|_| valid::No)?))
}

/// `scheduleGiftSchema`.
struct Send {
    recipient: String,
    item_id: String,
    deliver_at: At,
    message: Option<String>,
}

impl Input for Send {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let recipient = fields.must("recipient", valid::trimmed(1..=40))?;
        Ok(Send {
            recipient: recipient.strip_prefix('@').unwrap_or(recipient).to_owned(),
            item_id: fields.must("itemId", valid::text(1..=64))?.to_owned(),
            deliver_at: fields.must("deliverAt", datetime)?,
            message: fields.maybe("message", valid::trimmed(0..=200))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Sent {
    id: String,
    price: i32,
}

fn refusal(status: u16, code: &str) -> Result<Reply, Fail> {
    Ok(Reply::error(status, code))
}

async fn send(ctx: Ctx, asked: Send) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let Some(item) = ctx.build.shop.item(&asked.item_id) else { return refusal(400, "UNKNOWN_ITEM") };
    let price = item.get("price").and_then(Any::as_f64).unwrap_or(0.0);
    // Tier-gated items are bought through a tier check the recipient may not pass.
    if item.get("requiresTier").is_some_and(|tier| !tier.is_null()) || price <= 0.0 {
        return refusal(400, "NOT_GIFTABLE");
    }
    let price = i32::try_from(price as i64).map_err(|_| Fail::broke("a price is no number of coins"))?;
    let text = |field: &str| item.get(field).and_then(Any::as_str).unwrap_or_default();
    let (item_id, name) = (text("id").to_owned(), text("name").to_owned());

    let lead = asked.deliver_at.0 - At::now().0;
    if !(LEAST_LEAD..=MOST_LEAD).contains(&lead) {
        return refusal(400, "BAD_DATE");
    }
    // `equals` without regard to case is `ilike`, whose `%` and `_` Node does not escape either.
    let sql = r#"select id from "user" where handle ilike $1 limit 1"#;
    let Some(row) = ctx.db.one("user.byHandle", sql, &[&asked.recipient]).await? else {
        return refusal(404, "NO_SUCH_MEMBER");
    };
    let recipient: String = row.try_get(0)?;
    if &recipient == me {
        return refusal(400, "SELF");
    }
    let blocked = r#"select id from user_block
        where ("blockerId" = $1 and "blockedId" = $2) or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let owns = r#"select id from user_inventory where "userId" = $1 and "itemId" = $2"#;
    let waiting = r#"select id from scheduled_gift
        where "recipientId" = $1 and "itemId" = $2 and status = 'SCHEDULED' limit 1"#;
    let pending = r#"select count(*) from scheduled_gift where "senderId" = $1 and status = 'SCHEDULED'"#;
    let pair: [&dyn crate::db::Arg; 2] = [me, &recipient];
    let owned: [&dyn crate::db::Arg; 2] = [&recipient, &item_id];
    let sender: [&dyn crate::db::Arg; 1] = [me];
    let (blocked, owns, waiting, pending) = tokio::try_join!(
        ctx.db.one("userBlock.between", blocked, &pair),
        ctx.db.one("userInventory.ofItem", owns, &owned),
        ctx.db.one("scheduledGift.waiting", waiting, &owned),
        ctx.db.one("scheduledGift.pending", pending, &sender),
    )?;
    if blocked.is_some() {
        return refusal(400, "BLOCKED");
    }
    if owns.is_some() {
        return refusal(400, "RECIPIENT_OWNS");
    }
    if waiting.is_some() {
        return refusal(400, "DUPLICATE");
    }
    if pending.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_PENDING {
        return refusal(400, "TOO_MANY");
    }

    // The row first: its id is the ledger's key, so every paid gift is attributable.
    let tx = ctx.db.begin().await?;
    let gift = id::cuid();
    let message = asked.message.as_deref().filter(|message| !message.is_empty());
    let sql = r#"insert into scheduled_gift (id, "senderId", "recipientId", "itemId", price, message, "deliverAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    tx.all("scheduledGift.create", sql, &[&gift, me, &recipient, &item_id, &price, &message, &asked.deliver_at]).await?;
    let note = format!("Scheduled gift: {name}");
    let key = format!("sgift-pay:{gift}");
    let entry = Entry {
        kind: "GIFT",
        note: Some(&note),
        entity_type: Some("sgift"),
        entity_id: Some(&gift),
        key: Some(&key),
    };
    if ledger::debit(&tx, me, i64::from(price), &entry, false).await? == Paid::Not {
        return refusal(400, "INSUFFICIENT_COINS");
    }
    tx.commit().await?;
    Ok(Reply::json(&Sent { id: gift, price })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn cancel(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, gift) = (&ctx.me()?.id, ctx.param("id"));
    let tx = ctx.db.begin().await?;
    let sql = r#"update scheduled_gift set status = 'CANCELLED'
        where id = $1 and "senderId" = $2 and status = 'SCHEDULED' returning price"#;
    let Some(row) = tx.one("scheduledGift.cancel", sql, &[&gift, me]).await? else {
        let sql = r#"select id from scheduled_gift where id = $1 and "senderId" = $2"#;
        return match tx.one("scheduledGift.ofSender", sql, &[&gift, me]).await? {
            Some(_) => refusal(409, "BAD_STATE"),
            None => refusal(404, "NOT_FOUND"),
        };
    };
    let price: i32 = row.try_get(0)?;
    let key = format!("sgift-refund:{gift}");
    let entry = Entry {
        kind: "GIFT",
        note: Some("Scheduled gift cancelled"),
        entity_type: Some("sgift"),
        entity_id: Some(gift),
        key: Some(&key),
    };
    ledger::credit(&tx, me, i64::from(price), &entry).await?;
    tx.commit().await?;
    Reply::json(&Done { ok: true })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened<'a> {
    ok: bool,
    item_id: &'a str,
    item_name: &'a str,
    message: Option<&'a str>,
}

async fn unwrap(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, gift) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"update scheduled_gift set "unwrappedAt" = $3
        where id = $1 and "recipientId" = $2 and status = 'DELIVERED' and "unwrappedAt" is null"#;
    ctx.db.all("scheduledGift.unwrap", sql, &[&gift, me, &At::now()]).await?;
    let sql = r#"select "itemId", message from scheduled_gift
        where id = $1 and "recipientId" = $2 and status = 'DELIVERED' limit 1"#;
    let Some(row) = ctx.db.one("scheduledGift.opened", sql, &[&gift, me]).await? else {
        return refusal(404, "NOT_FOUND");
    };
    let item: &str = row.try_get(0)?;
    let name = ctx.build.shop.text(item, "name").unwrap_or(item);
    Reply::json(&Opened { ok: true, item_id: item, item_name: name, message: row.try_get(1)? })
}

#[derive(Serialize)]
struct Party {
    id: String,
    handle: Option<String>,
    name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    id: String,
    item_id: String,
    item_name: String,
    from: Option<Party>,
    delivered_at: At,
    unwrapped: bool,
    message: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Outgoing {
    id: String,
    item_id: String,
    item_name: String,
    price: i32,
    recipient: Option<Party>,
    deliver_at: At,
    status: String,
    unwrapped: bool,
}

#[derive(Serialize)]
struct Gifts {
    received: Vec<Received>,
    sent: Vec<Outgoing>,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let received = r#"select id, "itemId", message, "deliveredAt", "unwrappedAt" is not null, "senderId"
        from scheduled_gift where "recipientId" = $1 and status = 'DELIVERED'
        order by "deliveredAt" desc, id asc limit 30"#;
    let sent = r#"select id, "itemId", price, "deliverAt", status, "unwrappedAt" is not null, "recipientId"
        from scheduled_gift where "senderId" = $1 order by "createdAt" desc, id asc limit 30"#;
    let mine: [&dyn crate::db::Arg; 1] = [me];
    let (received, sent) = tokio::try_join!(
        ctx.db.all("scheduledGift.received", received, &mine),
        ctx.db.all("scheduledGift.sent", sent, &mine),
    )?;
    let ids = |rows: &[Row], at: usize| -> Result<Vec<String>, Fail> {
        let ids = rows.iter().map(|row| row.try_get::<_, Option<String>>(at));
        Ok(ids.collect::<Result<Vec<_>, _>>()?.into_iter().flatten().collect())
    };
    let mut others = ids(&received, 5)?;
    others.extend(ids(&sent, 6)?);
    let sql = r#"select id, handle, name from "user" where id = any($1)"#;
    let mut people: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    for row in &ctx.db.all("user.parties", sql, &[&others]).await? {
        people.insert(row.try_get(0)?, (row.try_get(1)?, row.try_get(2)?));
    }
    let party = |id: Option<String>| {
        id.and_then(|id| {
            let (handle, name) = people.get(&id)?.clone();
            Some(Party { id, handle, name })
        })
    };
    let name = |item: &str| ctx.build.shop.text(item, "name").unwrap_or(item).to_owned();
    let received = received
        .iter()
        .map(|row| {
            let item: String = row.try_get(1)?;
            let unwrapped: bool = row.try_get(4)?;
            // The note stays sealed until the box is opened.
            let message: Option<String> = row.try_get(2)?;
            Ok(Received {
                id: row.try_get(0)?,
                item_name: name(&item),
                item_id: item,
                from: party(Some(row.try_get(5)?)),
                delivered_at: row.try_get::<_, Option<At>>(3)?.unwrap_or(At(0)),
                unwrapped,
                message: message.filter(|_| unwrapped),
            })
        })
        .collect::<Result<_, Fail>>()?;
    let sent = sent
        .iter()
        .map(|row| {
            let item: String = row.try_get(1)?;
            Ok(Outgoing {
                id: row.try_get(0)?,
                item_name: name(&item),
                item_id: item,
                price: row.try_get(2)?,
                recipient: party(row.try_get(6)?),
                deliver_at: row.try_get(3)?,
                status: row.try_get(4)?,
                unwrapped: row.try_get(5)?,
            })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Reply::json(&Gifts { received, sent })?.header(header::CACHE_CONTROL, "private, no-store"))
}
