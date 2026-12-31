//! The queue of appeals against strikes (`lib/admin/api/admin.appeals.server.ts`), read. Deciding one notifies the
//! member, and stays Node's.

use std::sync::Arc;

use http::Method;
use serde::Serialize;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::GET, "/api/admin/appeals", appeals).for_whom(Who::Admin)]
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
