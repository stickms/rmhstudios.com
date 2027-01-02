//! Group chats, for who is in them (`lib/group-chats.server.ts`, `lib/group-chat`).

use std::collections::HashMap;
use std::sync::Arc;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use super::messages::{Poll, REACTIONS, Reaction, Votes, in_folder};
use crate::App;
use crate::chats;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::people::{self, Person};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/group-chats", groups).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/group-chats/$id", group),
    ]
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Groups {
    groups: Vec<Listed>,
    signed_in: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    name: String,
    member_count: i64,
    last_message: Option<String>,
    last_message_at: At,
    unread: bool,
}

async fn groups(ctx: Ctx, query: Query) -> Result<Json<Groups>, Fail> {
    let Some(me) = ctx.member().map(|user| user.id.as_str()) else {
        return Ok(Json(Groups { groups: Vec::new(), signed_in: false }));
    };
    let inside = match query.first("folder").filter(|folder| !folder.is_empty()) {
        Some(folder) => in_folder(&ctx, me, folder, "group:").await?,
        None => None,
    };
    // Neither a reply beside the talk, a line of the chat's own nor what is burnt is a last message.
    let mut sql = Sql::default();
    let (mine, now) = (sql.arg(me.to_owned()), sql.arg(At::now()));
    sql.push(&format!(
        r#"select c.id, coalesce(c.name, ''), (select count(*) from chat_member n where n."chatId" = c.id), l.content,
            c."lastMessageAt", coalesce(l."createdAt" > m."lastReadAt" and l."senderId" <> {mine}, false)
        from chat_member m join chat c on c.id = m."chatId" and c.kind = 'group'
        left join lateral (select l.content, l."createdAt", l."senderId" from chat_message l
            where l."chatId" = c.id and l."threadParentId" is null and l.kind <> all(array['system', 'tip']) and {}
            order by l."createdAt" desc limit 1) l on true
        where m."userId" = {mine}"#,
        chats::live("l", &now)
    ));
    if let Some(inside) = inside {
        let inside = sql.arg(inside);
        sql.push(&format!(r#" and m."chatId" = any({inside})"#));
    }
    let listed = |row: &Row| {
        Ok(Listed {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            member_count: row.try_get(2)?,
            last_message: row.try_get(3)?,
            last_message_at: row.try_get(4)?,
            unread: row.try_get(5)?,
        })
    };
    let rows = sql.all(&ctx.db, "chat.groups").await?;
    let mut groups = rows.iter().map(listed).collect::<Result<Vec<_>, Fail>>()?;
    groups.retain(|group| query.first("filter") != Some("unread") || group.unread);
    groups.sort_by_key(|group| std::cmp::Reverse(group.last_message_at));
    Ok(Json(Groups { groups, signed_in: true }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Opened {
    group: Group,
    has_more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    id: String,
    name: String,
    is_owner: bool,
    owner_id: Option<String>,
    members: Vec<Member>,
    messages: Vec<Message>,
}

#[derive(Serialize)]
struct Member {
    #[serde(flatten)]
    person: Arc<Person>,
    role: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    content: String,
    created_at: At,
    sender: Arc<Person>,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    poll: Option<Poll>,
    reactions: Vec<Reaction>,
    kind: String,
    meta: Any,
    forward_count: i32,
    reply_count: i32,
    expires_at: Option<At>,
}

const A_PAGE: i64 = 200;

/// `loadGroupPage`: the newest messages, or those before one of this chat. Another chat's message is no place in it.
async fn page(app: &App, id: &str, before: Option<&str>, limit: i64) -> Result<Vec<Row>, Fail> {
    let mut sql = Sql::new(&format!(
        r#"select m.id, m.content, m."createdAt", m."senderId", m."gifUrl", m."gifAlt", coalesce(m."imageUrls", '{{}}'),
            coalesce(m."imageAlts", '{{}}'), m."pollQuestion", coalesce(m."pollOptions", '{{}}'), {REACTIONS}, m.kind,
            m.meta, m."forwardCount", m."replyCount", m."expiresAt"
        from chat_message m where m."threadParentId" is null and "#
    ));
    let (chat, now) = (sql.arg(id.to_owned()), sql.arg(At::now()));
    sql.push(&format!(r#"m."chatId" = {chat} and {}"#, chats::live("m", &now)));
    if let Some(before) = before {
        let from = r#"select "createdAt" from chat_message where id = $1 and "chatId" = $2"#;
        let Some(from) = app.db.one("chatMessage.before", from, &[&before, &id]).await? else {
            return Ok(Vec::new());
        };
        let from = sql.arg(from.try_get::<_, At>(0)?);
        sql.push(&format!(r#" and m."createdAt" < {from}"#));
    }
    sql.push(&format!(r#" order by m."createdAt" desc, m.id limit {}"#, limit + 1));
    sql.all(&app.db, "chatMessage.group").await
}

async fn group(ctx: Ctx, query: Query) -> Result<Json<Opened>, Fail> {
    let me = &ctx.me()?.id;
    let id = ctx.param("id");
    // A direct conversation is no group, whoever is in it.
    let sql = r#"select c.name, c."ownerId" from chat c join chat_member m on m."chatId" = c.id and m."userId" = $2
        where c.id = $1 and c.kind = 'group'"#;
    let Some(chat) = ctx.db.one("chat.group", sql, &[&id, me]).await? else {
        return Err(Reply::error(404, "Not found").into());
    };
    let members = r#"select "userId", role from chat_member where "chatId" = $1"#;
    let members = ctx.db.all("chatMember.ofGroup", members, &[&id]).await?;
    // `Number(limit)`, and all of a page for none and for nonsense.
    let limit = query.first("limit").map_or(0.0, js::number);
    let limit = if limit == 0.0 || limit.is_nan() { A_PAGE } else { (limit.trunc() as i64).clamp(1, A_PAGE) };
    let mut rows = page(&ctx, id, query.first("before").filter(|id| !id.is_empty()), limit).await?;
    let has_more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    rows.reverse();

    // It has been read now.
    let read = r#"update chat_member set "lastReadAt" = $3 where "chatId" = $1 and "userId" = $2 returning id"#;
    let read = ctx.db.one("chatMember.read", read, &[&id, me, &At::now()]).await?;
    read.ok_or_else(|| Fail::broke("the member has left meanwhile"))?;

    let mut ids = Vec::new();
    for id in members.iter().map(|row| row.try_get(0)).chain(rows.iter().map(|row| row.try_get(3))) {
        ids.push(id?);
    }
    ids.sort_unstable();
    ids.dedup();
    let polls = rows.iter().filter(|row| question(row).is_ok_and(|question| question.is_some()));
    let polls = polls.map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let (people, votes) = tokio::try_join!(people::fresh(&ctx, &ids), Votes::of(&ctx, &polls, me))?;
    let person = |row: &Row, at: usize| person(&people, row.try_get(at)?);
    let members = members.iter().map(|row| {
        let role = if row.try_get::<_, &str>(1)? == "admin" { "admin" } else { "member" };
        Ok(Member { person: person(row, 0)?, role })
    });
    let messages = rows.iter().map(|row| {
        let id: String = row.try_get(0)?;
        let gif_url: Option<String> = row.try_get(4)?;
        let has_gif = gif_url.as_deref().is_some_and(|url| !url.is_empty());
        let poll = match question(row)? {
            Some(question) => {
                let options = row.try_get::<_, Vec<String>>(9)?.into_iter().map(Any::String).collect();
                Some(votes.poll(&id, Any::String(question.to_owned()), options))
            }
            None => None,
        };
        Ok(Message {
            content: row.try_get(1)?,
            created_at: row.try_get(2)?,
            sender: person(row, 3)?,
            gif_alt: row.try_get::<_, Option<String>>(5)?.filter(|_| has_gif),
            gif_url,
            image_urls: row.try_get(6)?,
            image_alts: row.try_get(7)?,
            poll,
            reactions: Reaction::list(&row.try_get(10)?),
            kind: row.try_get(11)?,
            meta: row.try_get::<_, Option<Any>>(12)?.unwrap_or_default(),
            forward_count: row.try_get(13)?,
            reply_count: row.try_get(14)?,
            expires_at: row.try_get(15)?,
            id,
        })
    });
    let owner_id: Option<String> = chat.try_get(1)?;
    Ok(Json(Opened {
        group: Group {
            id: id.to_owned(),
            name: chat.try_get::<_, Option<String>>(0)?.unwrap_or_default(),
            is_owner: owner_id.as_ref() == Some(me),
            owner_id,
            members: members.collect::<Result<_, Fail>>()?,
            messages: messages.collect::<Result<_, Fail>>()?,
        },
        has_more,
    }))
}

/// What a group's message asks, if it is a poll.
fn question(row: &Row) -> Result<Option<&str>, Fail> {
    Ok(row.try_get::<_, Option<&str>>(8)?.filter(|question| !question.is_empty()))
}

fn person(people: &HashMap<String, Arc<Person>>, id: &str) -> Result<Arc<Person>, Fail> {
    people.get(id).cloned().ok_or_else(|| Fail::broke(format_args!("a member {id} is not there")))
}
