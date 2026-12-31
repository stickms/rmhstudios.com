//! Gift and mixtape exchanges (`lib/gifting/exchange.server.ts`). The draw and the drawn partner's gift stay with Node:
//! both tell members, and the gift moves coins with that.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;
use url::Url;

use super::gifting::datetime;
use crate::db::Arg;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::valid;

const CREATE: Limit = Limit::new("exchange-create", 10.0, 3_600_000);

/// `EXCHANGE_MAX_MEMBERS`, `EXCHANGE_MAX_EXCLUDES`, `MIXTAPE_MAX_TRACKS`, `MAX_OPEN_PER_ORGANIZER`.
const MOST_MEMBERS: i64 = 100;
const MOST_EXCLUDES: usize = 10;
const MOST_TRACKS: usize = 10;
const MOST_OPEN: i64 = 5;
const LEAST_LEAD: i64 = 10 * 60_000;
const MOST_LEAD: i64 = 120 * DAY;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/gift-exchanges", list).limit(READ),
        endpoint(Method::POST, "/api/gift-exchanges", create).limit(CREATE),
        endpoint(Method::GET, "/api/gift-exchanges/$id", one).limit(READ),
        endpoint(Method::DELETE, "/api/gift-exchanges/$id", cancel).limit(WRITE),
        endpoint(Method::POST, "/api/gift-exchanges/$id/join", join).limit(WRITE),
        endpoint(Method::DELETE, "/api/gift-exchanges/$id/join", leave).limit(WRITE),
        endpoint(Method::PUT, "/api/gift-exchanges/$id/me", update).limit(WRITE),
    ]
}

fn refusal(status: u16, error: &str) -> Result<Reply, Fail> {
    Ok(Reply::error(status, error))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

#[derive(Serialize)]
struct Exchanges {
    exchanges: Vec<Summary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    kind: String,
    title: String,
    status: String,
    draw_at: At,
    member_count: i64,
    is_organizer: bool,
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select e.id, e.kind, e.title, e.status, e."drawAt",
            (select count(*) from gift_exchange_member m where m."exchangeId" = e.id), e."organizerId" = $1
        from gift_exchange e
        where e."organizerId" = $1
            or exists (select 1 from gift_exchange_member m where m."exchangeId" = e.id and m."userId" = $1)
        order by e."createdAt" desc, e.id asc limit 30"#;
    let rows = ctx.db.all("giftExchange.mine", sql, &[me]).await?;
    let summary = |row: &Row| {
        Ok(Summary {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            title: row.try_get(2)?,
            status: row.try_get(3)?,
            draw_at: row.try_get(4)?,
            member_count: row.try_get(5)?,
            is_organizer: row.try_get(6)?,
        })
    };
    let exchanges = rows.iter().map(summary).collect::<Result<_, Fail>>()?;
    Ok(Reply::json(&Exchanges { exchanges })?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `createExchangeSchema`.
struct New {
    kind: &'static str,
    title: String,
    theme: Option<String>,
    budget: Option<i64>,
    draw_at: At,
    reveal_at: At,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let new = New {
            kind: fields.must("kind", valid::one_of(&["GIFT", "MIXTAPE"]))?,
            title: fields.must("title", valid::trimmed(3..=80))?.to_owned(),
            theme: fields.maybe("theme", valid::trimmed(0..=80))?.map(str::to_owned),
            budget: fields.maybe("budget", valid::integer(10..=10_000))?,
            draw_at: fields.must("drawAt", datetime)?,
            reveal_at: fields.must("revealAt", datetime)?,
        };
        if (new.kind == "GIFT" && new.budget.is_none()) || new.reveal_at <= new.draw_at {
            return Err(Invalid::Body);
        }
        Ok(new)
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let lead = new.draw_at.0 - At::now().0;
    if !(LEAST_LEAD..=MOST_LEAD).contains(&lead) {
        return refusal(400, "Pick a draw date in the next 120 days");
    }
    let sql = r#"select count(*) from gift_exchange where "organizerId" = $1 and status = 'OPEN'"#;
    let open = ctx.db.one("giftExchange.open", sql, &[me]).await?;
    if open.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_OPEN {
        return refusal(429, "You have too many open exchanges");
    }
    let exchange = id::cuid();
    let theme = new.theme.filter(|theme| !theme.is_empty());
    let budget = new.budget.filter(|_| new.kind == "GIFT").and_then(|budget| i32::try_from(budget).ok());
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into gift_exchange (id, "organizerId", kind, title, theme, budget, "drawAt", "revealAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let args: [&dyn Arg; 8] = [&exchange, me, &new.kind, &new.title, &theme, &budget, &new.draw_at, &new.reveal_at];
    tx.all("giftExchange.create", sql, &args).await?;
    let sql = r#"insert into gift_exchange_member (id, "exchangeId", "userId") values ($1, $2, $3)"#;
    tx.all("giftExchangeMember.create", sql, &[&id::cuid(), &exchange, me]).await?;
    tx.commit().await?;
    Ok(Reply::json(&Made { id: exchange })?.status(StatusCode::CREATED))
}

/// `userChipSelect`.
#[derive(Clone, Serialize)]
struct Chip {
    id: String,
    handle: Option<String>,
    name: Option<String>,
    image: Option<String>,
}

struct Member {
    user_id: String,
    recipient: Option<String>,
    excluded: Vec<String>,
    tracks: Option<Any>,
    gifted_at: Option<At>,
    user: Chip,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View<'a> {
    id: String,
    kind: &'a str,
    title: String,
    theme: Option<String>,
    budget: Option<i32>,
    status: &'a str,
    draw_at: At,
    reveal_at: At,
    single_cycle: Option<bool>,
    organizer: Chip,
    members: Vec<&'a Chip>,
    is_organizer: bool,
    is_member: bool,
    can_join: bool,
    revealed: bool,
    pairings: Option<Vec<Pairing<'a>>>,
    me: Option<Mine<'a>>,
}

#[derive(Serialize)]
struct Pairing<'a> {
    giver: &'a Chip,
    recipient: &'a Chip,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mine<'a> {
    exclude_handles: Vec<String>,
    tracks: Any,
    gifted_at: Option<At>,
    recipient: Option<&'a Chip>,
    received_tracks: Option<Any>,
    left_out: bool,
}

/// `asTracks`.
fn tracks(value: Option<&Any>) -> Any {
    match value {
        Some(Any::Array(tracks)) => Any::Array(tracks.clone()),
        _ => Any::Array(Vec::new()),
    }
}

async fn one(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, exchange) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"select e.id, e.kind, e.title, e.theme, e.budget, e.status, e."drawAt", e."revealAt", e."singleCycle",
            e."organizerId", u.handle, u.name, u.image
        from gift_exchange e join "user" u on u.id = e."organizerId" where e.id = $1"#;
    let Some(row) = ctx.db.one("giftExchange.byId", sql, &[&exchange]).await? else {
        return refusal(404, "Not found");
    };
    let sql = r#"select m."userId", m."recipientId", coalesce(m."excludeIds", '{}'), m.tracks, m."giftedAt",
            u.id, u.handle, u.name, u.image
        from gift_exchange_member m join "user" u on u.id = m."userId"
        where m."exchangeId" = $1 order by m."createdAt" asc limit $2"#;
    let members = ctx.db.all("giftExchangeMember.ofExchange", sql, &[&exchange, &MOST_MEMBERS]).await?;
    let members = members
        .iter()
        .map(|row| {
            Ok(Member {
                user_id: row.try_get(0)?,
                recipient: row.try_get(1)?,
                excluded: row.try_get(2)?,
                tracks: row.try_get(3)?,
                gifted_at: row.try_get(4)?,
                user: Chip {
                    id: row.try_get(5)?,
                    handle: row.try_get(6)?,
                    name: row.try_get(7)?,
                    image: row.try_get(8)?,
                },
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let (kind, status): (&str, &str) = (row.try_get(1)?, row.try_get(5)?);
    let (draw_at, reveal_at): (At, At) = (row.try_get(6)?, row.try_get(7)?);
    let organizer: String = row.try_get(9)?;
    let by_id: HashMap<&str, &Chip> = members.iter().map(|one| (one.user_id.as_str(), &one.user)).collect();
    let mine = members.iter().find(|one| &one.user_id == me);
    let now = At::now();
    let revealed = status == "DRAWN" && now >= reveal_at;

    let mine_view = match mine {
        None => None,
        Some(mine) => {
            let mut handles = Vec::new();
            if !mine.excluded.is_empty() {
                let sql = r#"select handle from "user" where id = any($1)"#;
                for row in &ctx.db.all("user.handles", sql, &[&mine.excluded]).await? {
                    handles.extend(row.try_get::<_, Option<String>>(0)?.filter(|handle| !handle.is_empty()));
                }
            }
            let target = mine.recipient.as_ref().and_then(|drawn| members.iter().find(|one| &one.user_id == drawn));
            Some(Mine {
                exclude_handles: handles,
                tracks: tracks(mine.tracks.as_ref()),
                gifted_at: mine.gifted_at,
                recipient: mine.recipient.as_deref().and_then(|drawn| by_id.get(drawn).copied()),
                received_tracks: target.filter(|_| kind == "MIXTAPE").map(|target| tracks(target.tracks.as_ref())),
                left_out: kind == "MIXTAPE" && status == "DRAWN" && mine.recipient.is_none(),
            })
        }
    };
    let pairings = revealed.then(|| {
        members
            .iter()
            .filter_map(|one| {
                let recipient = by_id.get(one.recipient.as_deref()?)?;
                Some(Pairing { giver: &one.user, recipient })
            })
            .collect()
    });
    let view = View {
        id: row.try_get(0)?,
        kind,
        title: row.try_get(2)?,
        theme: row.try_get(3)?,
        budget: row.try_get(4)?,
        status,
        draw_at,
        reveal_at,
        single_cycle: row.try_get(8)?,
        is_organizer: &organizer == me,
        organizer: Chip { id: organizer, handle: row.try_get(10)?, name: row.try_get(11)?, image: row.try_get(12)? },
        members: members.iter().map(|one| &one.user).collect(),
        is_member: mine.is_some(),
        can_join: mine.is_none() && status == "OPEN" && now < draw_at && (members.len() as i64) < MOST_MEMBERS,
        revealed,
        pairings,
        me: mine_view,
    };
    Ok(Reply::json(&view)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `openExchange`: its kind and organiser, or why nobody may sign up now.
async fn open(ctx: &Ctx, exchange: &str) -> Result<Result<(String, String), Reply>, Fail> {
    let sql = r#"select kind, status, "drawAt", "organizerId" from gift_exchange where id = $1"#;
    let Some(row) = ctx.db.one("giftExchange.open", sql, &[&exchange]).await? else {
        return Ok(Err(Reply::error(404, "Not found")));
    };
    let (status, draw_at): (&str, At) = (row.try_get(1)?, row.try_get(2)?);
    if status != "OPEN" || At::now() >= draw_at {
        return Ok(Err(Reply::error(409, "Sign-ups are closed")));
    }
    Ok(Ok((row.try_get(0)?, row.try_get(3)?)))
}

async fn join(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, exchange) = (&ctx.me()?.id, ctx.param("id"));
    if let Err(refused) = open(&ctx, exchange).await? {
        return Ok(refused);
    }
    let sql = r#"select count(*) from gift_exchange_member where "exchangeId" = $1"#;
    let count = ctx.db.one("giftExchangeMember.count", sql, &[&exchange]).await?;
    if count.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_MEMBERS {
        return refusal(409, "This exchange is full");
    }
    let sql = r#"insert into gift_exchange_member (id, "exchangeId", "userId") values ($1, $2, $3)
        on conflict ("exchangeId", "userId") do nothing"#;
    ctx.db.all("giftExchangeMember.join", sql, &[&id::cuid(), &exchange, me]).await?;
    Reply::json(&Done { ok: true })
}

async fn leave(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, exchange) = (&ctx.me()?.id, ctx.param("id"));
    let (_, organizer) = match open(&ctx, exchange).await? {
        Ok(open) => open,
        Err(refused) => return Ok(refused),
    };
    if &organizer == me {
        return refusal(400, "Organisers cancel instead of leaving");
    }
    let sql = r#"delete from gift_exchange_member where "exchangeId" = $1 and "userId" = $2"#;
    ctx.db.all("giftExchangeMember.leave", sql, &[&exchange, me]).await?;
    Reply::json(&Done { ok: true })
}

/// `spotifyHost`.
fn spotify(address: &str) -> bool {
    Url::parse(address).is_ok_and(|url| {
        let host = url.host_str().unwrap_or_default();
        url.scheme() == "https"
            && (host == "scdn.co" || host.ends_with(".scdn.co") || host.ends_with(".spotifycdn.com"))
    })
}

/// `mixtapeTrackSchema`: what it names, in its order.
fn track(value: &Any) -> Result<Any, valid::No> {
    let fields = valid::object(value)?;
    let id = fields.must("id", valid::text(10..=32))?;
    if !id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        return Err(valid::No);
    }
    let text = |text: &str| Any::String(text.to_owned());
    let mut kept = vec![
        ("id".to_owned(), text(id)),
        ("title".to_owned(), text(fields.must("title", valid::trimmed(1..=200))?)),
        ("artist".to_owned(), text(fields.must("artist", valid::trimmed(1..=200))?)),
    ];
    for name in ["albumArt", "previewUrl"] {
        if let Some(address) = fields.nullable(name, valid::text(0..=500))? {
            if address.is_some_and(|address| !spotify(address)) {
                return Err(valid::No);
            }
            kept.push((name.to_owned(), address.map_or(Any::Null, text)));
        }
    }
    Ok(Any::Object(kept))
}

/// `updateMemberSchema`.
struct Settings {
    handles: Option<Vec<String>>,
    tracks: Option<Vec<Any>>,
}

impl Input for Settings {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let handle = |value| valid::trimmed(1..=40)(value).map(str::to_owned);
        Ok(Settings {
            handles: fields.maybe("excludeHandles", valid::array(0..=MOST_EXCLUDES, handle))?,
            tracks: fields.maybe("tracks", valid::array(0..=MOST_TRACKS, track))?,
        })
    }
}

async fn update(ctx: Ctx, settings: Settings) -> Result<Reply, Fail> {
    let (me, exchange) = (&ctx.me()?.id, ctx.param("id"));
    let (kind, _) = match open(&ctx, exchange).await? {
        Ok(open) => open,
        Err(refused) => return Ok(refused),
    };
    let mut sql = crate::db::Sql::new("update gift_exchange_member set ");
    let mut sets = Vec::new();
    if let Some(handles) = settings.handles {
        let handles: Vec<String> =
            handles.iter().map(|handle| handle.strip_prefix('@').unwrap_or(handle).to_owned()).collect();
        let mut excluded: Vec<String> = Vec::new();
        if !handles.is_empty() {
            // Each is an `ilike` of its own, as Node's `equals` without regard to case.
            let mut users = crate::db::Sql::new(r#"select id from "user" where "#);
            let matching: Vec<String> =
                handles.into_iter().map(|handle| format!("handle ilike {}", users.arg(handle))).collect();
            users.push(&matching.join(" or "));
            for row in &users.all(&ctx.db, "user.byHandles").await? {
                let user: String = row.try_get(0)?;
                if &user != me {
                    excluded.push(user);
                }
            }
        }
        sets.push(format!(r#""excludeIds" = {}"#, sql.arg(excluded)));
    }
    if let Some(tracks) = settings.tracks {
        if kind != "MIXTAPE" {
            return refusal(400, "Only mixtape exchanges have tracks");
        }
        sets.push(format!("tracks = {}", sql.arg(Any::Array(tracks))));
    }
    let changed = if sets.is_empty() {
        // With nothing to change, Node only counts.
        let sql = r#"select id from gift_exchange_member where "exchangeId" = $1 and "userId" = $2"#;
        ctx.db.one("giftExchangeMember.mine", sql, &[&exchange, me]).await?.is_some()
    } else {
        sql.push(&sets.join(", "));
        let (exchange, user) = (sql.arg(exchange.to_owned()), sql.arg(me.clone()));
        sql.push(&format!(r#" where "exchangeId" = {exchange} and "userId" = {user} returning 1"#));
        !sql.all(&ctx.db, "giftExchangeMember.update").await?.is_empty()
    };
    if changed { Reply::json(&Done { ok: true }) } else { refusal(403, "Join the exchange first") }
}

async fn cancel(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, exchange) = (&ctx.me()?.id, ctx.param("id"));
    let sql = r#"update gift_exchange set status = 'CANCELLED'
        where id = $1 and "organizerId" = $2 and status = 'OPEN' returning 1"#;
    if ctx.db.all("giftExchange.cancel", sql, &[&exchange, me]).await?.is_empty() {
        return refusal(409, "Only an open exchange you organise can be cancelled");
    }
    Reply::json(&Done { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_spotify_hosts_its_own_pictures() {
        assert!(spotify("https://i.scdn.co/image/x") && spotify("https://SCDN.co/x"));
        for wrong in ["http://i.scdn.co/x", "https://scdn.co.evil.example/x", "https://evilscdn.co/x", "scdn.co"] {
            assert!(!spotify(wrong), "{wrong}");
        }
    }
}
