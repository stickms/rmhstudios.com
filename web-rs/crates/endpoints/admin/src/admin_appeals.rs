//! The queue of appeals against strikes (`lib/admin/api/admin.appeals.server.ts`), and deciding one
//! (`admin.appeals.$id.server.ts`, `liftAutoBanIfNoLongerApplies`).

use std::sync::Arc;

use http::Method;
use serde::Serialize;

use super::admin::log_action;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::WRITE;
use crate::notify::{self, Notice, Preview, Type};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{object, one_of, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/admin/appeals", appeals).for_whom(Who::Admin),
        endpoint(Method::POST, "/api/admin/appeals/$id", decide)
            .for_whom(Who::Admin)
            .limit(WRITE.by_member())
            .empty_body(),
    ]
}

const VIEWS: [&str; 3] = ["PENDING", "UPHELD", "OVERTURNED"];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Appeal {
    id: String,
    reason: String,
    created_at: At,
    expires_at: Option<At>,
    entity_type: Option<String>,
    entity_id: Option<String>,
    appeal_status: String,
    appeal_text: Option<String>,
    appealed_at: Option<At>,
    appeal_note: Option<String>,
    decided_at: Option<At>,
    user: Arc<Person>,
    issued_by: Arc<Person>,
    decided_by: Option<Arc<Person>>,
}

/// How many of each there are, in the order the database says them.
struct Counts(Vec<(String, i64)>);

impl Serialize for Counts {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(status, count)| (status, count)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    items: Vec<Appeal>,
    counts: Counts,
    next_cursor: Option<String>,
}

async fn appeals(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let asked = query.first("status").unwrap_or("PENDING");
    let status = VIEWS.into_iter().find(|view| *view == asked).unwrap_or("PENDING");
    let limit = js::page_size(query.first("limit"), 25, 50);
    let (column, order, past) =
        if status == "PENDING" { (r#""appealedAt""#, "asc", ">") } else { (r#""decidedAt""#, "desc", "<") };
    let mut sql = Sql::new(
        r#"select s.id, s.reason::text, s."createdAt", s."expiresAt", s."entityType"::text, s."entityId",
        s."appealStatus"::text, s."appealText", s."appealedAt", s."appealNote", s."decidedAt", s."userId",
        s."adminId", s."appealAdminId" from user_strike s where s."appealStatus"::text = "#,
    );
    let of = sql.arg(status);
    sql.push(&of);
    let mut skip = 0;
    if let Some(cursor) = query.first("cursor").filter(|cursor| !cursor.is_empty()) {
        let find = format!("select {column} is null from user_strike where id = $1");
        match ctx.db.one("userStrike.cursor", &find, &[&cursor]).await? {
            // A row without the moment the list is ordered by has its place where only Node knows it.
            Some(row) if row.try_get(0)? => return Err(Fail::Node),
            _ => {}
        }
        let cursor = sql.arg(cursor.to_owned());
        let of = format!("(select c.{column} from user_strike c where c.id = {cursor})");
        // A row without that moment comes after every other one when the oldest is first, and before when not.
        let none =
            if status == "PENDING" { format!(" or s.{column} is null and {of} is not null") } else { String::new() };
        sql.push(&format!(" and (s.{column} {past} {of} or s.{column} = {of} and s.id >= {cursor}{none})"));
        skip = 1;
    }
    sql.push(&format!(" order by s.{column} {order}, s.id limit {} offset {skip}", limit + 1));
    let rows = sql.all(&ctx.db, "userStrike.appeals").await?;
    let limit = usize::try_from(limit).unwrap_or(0);
    let mut members = Vec::new();
    for row in &rows {
        members.push(row.try_get::<_, String>(11)?);
        members.push(row.try_get::<_, String>(12)?);
        members.extend(row.try_get::<_, Option<String>>(13)?);
    }
    let people = people::fresh(&ctx, &members).await?;
    let person = |id: &str| people.get(id).cloned().unwrap_or_else(|| Arc::new(Person::nameless(id)));
    let mut items = Vec::new();
    for row in rows.iter().take(limit) {
        items.push(Appeal {
            id: row.try_get(0)?,
            reason: row.try_get(1)?,
            created_at: row.try_get(2)?,
            expires_at: row.try_get(3)?,
            entity_type: row.try_get(4)?,
            entity_id: row.try_get(5)?,
            appeal_status: row.try_get(6)?,
            appeal_text: row.try_get(7)?,
            appealed_at: row.try_get(8)?,
            appeal_note: row.try_get(9)?,
            decided_at: row.try_get(10)?,
            user: person(row.try_get(11)?),
            issued_by: person(row.try_get(12)?),
            decided_by: row.try_get::<_, Option<&str>>(13)?.map(person),
        });
    }
    let sql = r#"select "appealStatus"::text, count(*) from user_strike
        where "appealStatus"::text = any($1) group by "appealStatus""#;
    let mut counts = Vec::new();
    for row in ctx.db.all("userStrike.byAppeal", sql, &[&VIEWS.as_slice()]).await? {
        counts.push((row.try_get(0)?, row.try_get(1)?));
    }
    let next_cursor = items.last().filter(|_| rows.len() > limit).map(|last| last.id.clone());
    Reply::json(&Page { items, counts: Counts(counts), next_cursor })
}

struct Decision {
    overturn: bool,
    note: Option<String>,
}

impl Input for Decision {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Decision {
            overturn: fields.must("action", one_of(&["uphold", "overturn"]))? == "overturn",
            note: fields.maybe("note", trimmed(0..=1000))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Decided {
    success: bool,
    appeal_status: &'static str,
    ban_lifted: bool,
}

/// Only the ban that three strikes made, and only while fewer count.
async fn lift_auto_ban(ctx: &Ctx, user: &str) -> Result<bool, Fail> {
    let user = user.to_owned();
    let now = At::now();
    let sql = r#"select count(*) from user_strike where "userId" = $1 and "appealStatus"::text <> 'OVERTURNED'
        and ("expiresAt" is null or "expiresAt" > $2)"#;
    let row = ctx.db.one("userStrike.active", sql, &[&user, &now]).await?;
    if row.ok_or_else(|| Fail::broke("no count"))?.try_get::<_, i64>(0)? >= 3 {
        return Ok(false);
    }
    let sql = r#"update "user" set "bannedUntil" = null, "banReason" = null, "updatedAt" = $2 where id = $1
        and "banReason" = 'Reached 3 strikes' and "bannedUntil" > $2 returning id"#;
    if ctx.db.all("user.liftAutoBan", sql, &[&user, &now]).await?.is_empty() {
        return Ok(false);
    }
    // `dropLearnerBoardCaches`: the music boards of today and yesterday, and their own friends list.
    for at in [now, now.plus(-DAY)] {
        let (y, m, d) = at.date();
        let key = format!("rmhmusic:board:{y:04}-{m:02}-{d:02}");
        if let Some(redis) = ctx.redis.as_ref() {
            redis.incr_by(&format!("{key}:gen"), 1, std::time::Duration::from_millis(3 * DAY as u64)).await;
        }
        ctx.cache.drop_key(&key).await;
    }
    ctx.cache.drop_key(&format!("rmhmusic:friends:{user}")).await;
    Ok(true)
}

async fn decide(ctx: Ctx, Decision { overturn, note }: Decision) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let strike = ctx.param("id").to_owned();
    let sql = r#"select "userId", "appealStatus"::text from user_strike where id = $1"#;
    let Some(row) = ctx.db.one("userStrike.byId", sql, &[&strike]).await? else {
        return Ok(Reply::error(404, "Appeal not found"));
    };
    let decided = || Ok(Reply::error(409, "This appeal was already decided."));
    if row.try_get::<_, &str>(1)? != "PENDING" {
        return decided();
    }
    let user: String = row.try_get(0)?;
    let decision = if overturn { "OVERTURNED" } else { "UPHELD" };
    let kept = note.as_deref().filter(|note| !note.is_empty()).map(str::to_owned);
    let mut sql = Sql::new(r#"update user_strike set "appealStatus" = "#);
    let status = sql.arg(decision);
    let kept = sql.arg(kept);
    let admin = sql.arg(me.clone());
    let at = sql.arg(At::now());
    let id = sql.arg(strike.clone());
    sql.push(&format!(
        r#"{status}::text::"AppealStatus", "appealNote" = {kept}, "appealAdminId" = {admin}, "decidedAt" = {at}
        where id = {id} and "appealStatus" = 'PENDING' returning id"#
    ));
    if sql.all(&ctx.db, "userStrike.decide").await?.is_empty() {
        return decided();
    }
    let ban_lifted = overturn && lift_auto_ban(&ctx, &user).await?;
    let detail = if ban_lifted {
        Some(js::trim(&format!("{} (auto-ban lifted)", note.as_deref().unwrap_or(""))).to_owned())
    } else {
        note
    };
    let action = if overturn { "appeal.overturn" } else { "appeal.uphold" };
    log_action(&ctx, &me, action, "strike", &strike, detail.as_deref()).await;
    let key = if overturn { "appeal-accepted" } else { "appeal-upheld" };
    let notice = Notice {
        entity: Some(("strike", &strike)),
        preview: Preview::key(key, Vec::new()),
        ..Notice::new(&user, Type::System)
    };
    notify::create(&ctx.app, &notice).await;
    Reply::json(&Decided { success: true, appeal_status: decision, ban_lifted })
}
