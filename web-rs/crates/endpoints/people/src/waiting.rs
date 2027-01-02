//! What waits beside a member's conversations: requests to write to them, messages they send later, their away message,
//! and whom they may want to write to (`lib/messages/requests.server.ts`, `scheduled.server.ts`, `away.server.ts`).

use http::Method;
use serde::Serialize;

use crate::App;
use crate::chats;
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/messages/away", away).limit(READ),
        endpoint(Method::GET, "/api/messages/requests", requests).limit(READ),
        endpoint(Method::GET, "/api/messages/scheduled", scheduled).limit(READ),
        endpoint(Method::GET, "/api/messages/sidebar", sidebar).for_whom(Who::Anybody),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Away {
    away: Option<Absence>,
    auto_replied_chat_ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Absence {
    id: String,
    body: String,
    starts_at: At,
    ends_at: At,
    start_day: String,
    end_day: String,
    tz: String,
    show_on_profile: bool,
    active: bool,
}

/// A time zone as Postgres must be told it, behind `at time zone`, with the value of its parameter.
///
/// The name comes from a browser, and Node reads it with `Intl`. Postgres knows the same places, but takes three letters
/// for an abbreviation, which `Intl` takes for a place, and the sign of an offset the other way round.
fn zone(app: &App, tz: &str) -> (&'static str, String) {
    let is_offset = tz.starts_with(['+', '-']) && tz[1..].bytes().all(|b| b.is_ascii_digit() || b == b':');
    if is_offset {
        let digits: String = tz[1..].chars().filter(char::is_ascii_digit).collect();
        let (hours, minutes) = digits.split_at(digits.len().min(2));
        return ("$3::text::interval", format!("{}{hours}:{minutes:0<2}", &tz[..1]));
    }
    let place = app.build.zones.get(&tz.to_ascii_uppercase());
    ("$3::text", place.cloned().unwrap_or_else(|| tz.to_owned()))
}

async fn away(ctx: Ctx, (): ()) -> Result<Json<Away>, Fail> {
    let sql = r#"select id, body, "startsAt", "endsAt", tz, "showOnProfile" from away_message where "userId" = $1"#;
    let now = At::now();
    let row = ctx.db.one("awayMessage.ofMember", sql, &[&ctx.me()?.id]).await?;
    // One that has not begun is there, one that is over is not.
    let Some((row, ends)) = row.map(|row| row.try_get::<_, At>(3).map(|ends| (row, ends))).transpose()? else {
        return Ok(Json(Away { away: None, auto_replied_chat_ids: Vec::new() }));
    };
    if ends <= now {
        return Ok(Json(Away { away: None, auto_replied_chat_ids: Vec::new() }));
    }
    let (id, starts, tz): (String, At, String) = (row.try_get(0)?, row.try_get(2)?, row.try_get(4)?);
    let (place, value) = zone(&ctx, &tz);
    let day = |time: &str| format!("to_char({time} at time zone 'UTC' at time zone {place}, 'YYYY-MM-DD')");
    let days = format!("select {}, {}", day("$1"), day("$2"));
    // It is over when its last day is, so that day is the one a moment before.
    let last = ends.plus(-1);
    let days_args: [&dyn Arg; 3] = [&starts, &last, &value];
    let answered = r#"select "chatId" from away_reply_sent where "awayId" = $1"#;
    let answered_args: [&dyn Arg; 1] = [&id];
    let (days, answered) = tokio::try_join!(
        ctx.db.one("awayMessage.days", &days, &days_args),
        ctx.db.all("awayReplySent.chats", answered, &answered_args),
    )?;
    let days = days.ok_or_else(|| Fail::broke("no days"))?;
    Ok(Json(Away {
        away: Some(Absence {
            body: row.try_get(1)?,
            starts_at: starts,
            ends_at: ends,
            start_day: days.try_get(0)?,
            end_day: days.try_get(1)?,
            tz,
            show_on_profile: row.try_get(5)?,
            active: starts <= now,
            id,
        }),
        auto_replied_chat_ids: answered.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<_, Fail>>()?,
    }))
}

/// How a member is named in a list to write to.
#[derive(Serialize)]
struct Named {
    id: String,
    name: Option<String>,
    image: Option<String>,
    username: Option<String>,
}

impl Named {
    /// What `read` wants of `"user" u left join user_profile up`, as the first columns.
    const COLUMNS: &str =
        r#"u.id, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.username"#;

    fn read(row: &tokio_postgres::Row) -> Result<Named, Fail> {
        Ok(Named { id: row.try_get(0)?, name: row.try_get(1)?, image: row.try_get(2)?, username: row.try_get(3)? })
    }
}

/// `pendingWhere`: the requests `q` that wait for `me`, but those of somebody they blocked or who blocked them.
fn waiting(me: &str) -> String {
    format!(
        r#"q."recipientId" = {me} and q.status = 'pending' and not exists (select 1 from user_block b
            where b."blockerId" = q."senderId" and b."blockedId" = {me}
                or b."blockerId" = {me} and b."blockedId" = q."senderId")"#
    )
}

async fn count_waiting(app: &App, me: &str) -> Result<i64, Fail> {
    let sql = format!("select count(*) from message_request q where {}", waiting("$1"));
    let row = app.db.one("messageRequest.waiting", &sql, &[&me]).await?;
    row.map_or(Ok(0), |row| Ok(row.try_get(0)?))
}

struct Cursor(Option<String>);

impl Input for Cursor {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Cursor(given.query.text("cursor", 1..=64)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Requests {
    requests: Vec<Request>,
    total: i64,
    next_cursor: Option<String>,
    has_more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    id: String,
    sender: Named,
    content: String,
    created_at: At,
}

const REQUESTS: usize = 20;

async fn requests(ctx: Ctx, Cursor(cursor): Cursor) -> Result<Json<Requests>, Fail> {
    let me = &ctx.me()?.id;
    let mut sql = Sql::new(&format!(
        r#"select {}, q.id, q."createdAt", (select m.content from chat_message m where m."chatId" = q."chatId"
                and m."senderId" = q."senderId" and m."deletedAt" is null order by m."createdAt" desc limit 1)
        from message_request q join "user" u on u.id = q."senderId" left join user_profile up on up."userId" = u.id
        where "#,
        Named::COLUMNS
    ));
    let mine = sql.arg(me.clone());
    sql.push(&waiting(&mine));
    if let Some(cursor) = &cursor {
        let cursor = sql.arg(cursor.clone());
        sql.push(&format!(
            r#" and (q."createdAt", q.id) <= (select c."createdAt", c.id from message_request c where c.id = {cursor})"#
        ));
    }
    // The cursor's own row, when it still waits, is the first of these and was on the page before.
    let skip = i32::from(cursor.is_some());
    sql.push(&format!(r#" order by q."createdAt" desc, q.id desc limit {} offset {skip}"#, REQUESTS + 1));
    let (rows, total) = tokio::try_join!(sql.all(&ctx.db, "messageRequest.page"), count_waiting(&ctx, me))?;
    let requests = rows.iter().take(REQUESTS).map(|row| {
        Ok(Request {
            sender: Named::read(row)?,
            id: row.try_get(4)?,
            created_at: row.try_get(5)?,
            content: row.try_get::<_, Option<String>>(6)?.unwrap_or_default(),
        })
    });
    let requests = requests.collect::<Result<Vec<_>, Fail>>()?;
    let has_more = rows.len() > REQUESTS;
    let next_cursor = requests.last().filter(|_| has_more).map(|request| request.id.clone());
    Ok(Json(Requests { requests, total, next_cursor, has_more }))
}

struct Chat(Option<String>);

impl Input for Chat {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Chat(given.query.text("chatId", 1..=64)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
struct Scheduled {
    messages: Vec<Later>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Later {
    id: String,
    chat_id: String,
    content: String,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    send_at: At,
    status: &'static str,
    fail_code: Option<String>,
}

const FAIL_CODES: [&str; 7] =
    ["restricted", "not-member", "blocked", "cannot-message", "invalid-image", "invalid", "error"];

async fn scheduled(ctx: Ctx, Chat(chat): Chat) -> Result<Json<Scheduled>, Fail> {
    let mut sql = Sql::new(
        r#"select id, "chatId", content, "gifUrl", "gifAlt", coalesce("imageUrls", '{}'), coalesce("imageAlts", '{}'),
            "sendAt", status, "failCode" from scheduled_chat_message where "senderId" = "#,
    );
    let me = sql.arg(ctx.me()?.id.clone());
    sql.push(&me);
    if let Some(chat) = chat {
        let chat = sql.arg(chat);
        sql.push(&format!(r#" and "chatId" = {chat}"#));
    }
    sql.push(r#" order by "sendAt", id limit 200"#);
    let later = |row: &tokio_postgres::Row| {
        let gif_url: Option<String> = row.try_get(3)?;
        let has_gif = gif_url.as_deref().is_some_and(|url| !url.is_empty());
        let (image_urls, image_alts): (Vec<String>, Vec<String>) = (row.try_get(5)?, row.try_get(6)?);
        Ok(Later {
            id: row.try_get(0)?,
            chat_id: row.try_get(1)?,
            content: row.try_get(2)?,
            gif_alt: row.try_get::<_, Option<String>>(4)?.filter(|_| has_gif),
            gif_url,
            image_alts: chats::image_alts(image_urls.len(), &image_alts),
            image_urls,
            send_at: row.try_get(7)?,
            // One that is being sent just now still reads as waiting.
            status: if row.try_get::<_, &str>(8)? == "failed" { "failed" } else { "pending" },
            fail_code: row.try_get::<_, Option<String>>(9)?.filter(|code| FAIL_CODES.contains(&code.as_str())),
        })
    };
    let rows = sql.all(&ctx.db, "scheduledChatMessage.ofMember").await?;
    Ok(Json(Scheduled { messages: rows.iter().map(later).collect::<Result<_, Fail>>()? }))
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Sidebar {
    recent: Vec<Named>,
    suggested: Vec<Named>,
    request_count: i64,
}

async fn sidebar(ctx: Ctx, (): ()) -> Result<Json<Sidebar>, Fail> {
    let Some(me) = ctx.member() else { return Ok(Json(Sidebar::default())) };
    Ok(Json(beside(&ctx, &me.id).await.unwrap_or_else(|error| {
        eprintln!("[api] messages sidebar: {error:?}");
        Sidebar::default()
    })))
}

/// Whom `me` wrote with last, and whom of those they follow they have not.
async fn beside(app: &App, me: &str) -> Result<Sidebar, Fail> {
    let mut sql =
        Sql::new(&format!(r#"select {} from (select c.id, c."lastMessageAt" from chat c where"#, Named::COLUMNS));
    chats::inbox(&mut sql, "c", me);
    let (own, mine) = (sql.arg(chats::own_key(me)), sql.arg(me.to_owned()));
    sql.push(&format!(
        r#" and not c."dmKey" = {own} order by c."lastMessageAt" desc, c.id limit 5) c
        join lateral (select m."userId" from chat_member m where m."chatId" = c.id and m."userId" <> {mine}
            order by m.id limit 1) m on true
        join "user" u on u.id = m."userId" left join user_profile up on up."userId" = u.id
        order by c."lastMessageAt" desc, c.id"#
    ));
    let named = |rows: Vec<tokio_postgres::Row>| rows.iter().map(Named::read).collect::<Result<Vec<_>, Fail>>();
    let recent = named(sql.all(&app.db, "chat.recent").await?)?;
    let known: Vec<&str> = std::iter::once(me).chain(recent.iter().map(|person| person.id.as_str())).collect();
    let sql = format!(
        r#"select {} from follow f join "user" u on u.id = f."followingId"
            left join user_profile up on up."userId" = u.id
        where f."followerId" = $1 and f."followingId" <> all($2) order by f."createdAt" desc, f.id limit 5"#,
        Named::COLUMNS
    );
    let args: [&dyn Arg; 2] = [&me, &known];
    let (suggested, request_count) =
        tokio::try_join!(app.db.all("follow.notYetWritten", &sql, &args), count_waiting(app, me))?;
    Ok(Sidebar { suggested: named(suggested)?, recent, request_count })
}
