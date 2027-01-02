//! Beside a member's inbox: how much is unread, their chat folders, and ending an away message
//! (`lib/messages/api`, `lib/chat-plus/folders.server.ts`).

use std::time::Duration;

use http::{Method, StatusCode};
use serde::Serialize;

use crate::chats::{self, Dm};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::WRITE;
use crate::reply::{Json, Reply};
use crate::valid::{boolean, object, one_of, text, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/messages/unread-count", unread).for_whom(Who::Anybody),
        endpoint(Method::DELETE, "/api/messages/away", back).limit(WRITE),
        endpoint(Method::POST, "/api/chat-folders", create).limit(WRITE),
        endpoint(Method::PATCH, "/api/chat-folders/$id", rename).limit(WRITE),
        endpoint(Method::DELETE, "/api/chat-folders/$id", delete).limit(WRITE),
        endpoint(Method::PUT, "/api/chat-folders/$id/items", put).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Unread {
    count: i64,
}

async fn count_unread(ctx: &Ctx, member: &str) -> Result<i64, Fail> {
    let sql = format!(
        r#"select count(*) from chat_message m join chat c on c.id = m."chatId"
        where m."senderId" <> $1 and not m.read and {} and c.kind = 'dm'
          and exists (select 1 from chat_member im where im."chatId" = c.id and im."userId" = $1)"#,
        chats::live("m", "$2")
    );
    let row = ctx.db.one("chatMessage.unread", &sql, &[&member, &At::now()]).await?;
    Ok(row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0))
}

/// Kept a minute in Redis, under Node's key. Nothing is told as none.
async fn unread(ctx: Ctx, (): ()) -> Result<Json<Unread>, Fail> {
    let Some(me) = ctx.member().map(|user| user.id.clone()) else { return Ok(Json(Unread { count: 0 })) };
    let key = format!("dm:unread:{me}");
    if let Some(redis) = &ctx.redis {
        let kept = redis.get(&key).await.and_then(|raw| js::Json::parse(&raw)).and_then(|value| value.as_f64());
        if let Some(count) = kept.filter(|count| *count >= 0.0 && count.fract() == 0.0) {
            return Ok(Json(Unread { count: count as i64 }));
        }
    }
    let Ok(count) = count_unread(&ctx, &me).await else { return Ok(Json(Unread { count: 0 })) };
    if let Some(redis) = &ctx.redis {
        redis.set(&key, count.to_string().as_bytes(), Duration::from_secs(60)).await;
    }
    Ok(Json(Unread { count }))
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

async fn back(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    ctx.db.all("awayMessage.delete", r#"delete from away_message where "userId" = $1"#, &[&ctx.me()?.id]).await?;
    Ok(Json(Success { success: true }))
}

struct Name(String);

impl Input for Name {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Name(object(given.body)?.must("name", trimmed(1..=40))?.to_owned()))
    }
}

fn no_folder() -> Reply {
    Reply::code(404, "CHAT_FOLDER_NOT_FOUND", "Folder not found")
}

#[derive(Serialize)]
struct Made<T> {
    folder: T,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    id: String,
    name: String,
    position: i32,
    scope_keys: [String; 0],
}

async fn create(ctx: Ctx, Name(name): Name) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let row = ctx.db.one("chatFolder.count", r#"select count(*) from chat_folder where "userId" = $1"#, &[me]).await?;
    let count: i64 = row.map(|row| row.try_get(0)).transpose()?.unwrap_or(0);
    if count >= 10 {
        return Ok(Reply::code(409, "CHAT_FOLDER_LIMIT", "You can have up to 10 folders"));
    }
    let (id, position) = (id::cuid(), count as i32);
    let sql = r#"insert into chat_folder (id, "userId", name, position) values ($1, $2, $3, $4)"#;
    ctx.db.all("chatFolder.create", sql, &[&id, me, &name, &position]).await?;
    let folder = Folder { id, name, position, scope_keys: [] };
    Ok(Reply::json(&Made { folder })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Renamed {
    id: String,
    name: String,
}

async fn rename(ctx: Ctx, Name(name): Name) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let sql = r#"update chat_folder set name = $3 where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("chatFolder.rename", sql, &[&id, &ctx.me()?.id, &name]).await?.is_empty() {
        return Ok(no_folder());
    }
    Reply::json(&Made { folder: Renamed { id, name } })
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"delete from chat_folder where id = $1 and "userId" = $2 returning id"#;
    if ctx.db.all("chatFolder.delete", sql, &[&ctx.param("id"), &ctx.me()?.id]).await?.is_empty() {
        return Ok(no_folder());
    }
    Reply::json(&Success { success: true })
}

struct Item {
    kind: &'static str,
    chat: String,
    member: bool,
}

impl Input for Item {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let chat = fields.must("chat", object)?;
        Ok(Item {
            kind: chat.must("kind", one_of(&["dm", "group"]))?,
            chat: chat.must("id", text(1..=60))?.to_owned(),
            member: fields.must("member", boolean)?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Membership {
    scope_key: String,
    member: bool,
}

/// A chat goes into a folder only of one who is in it.
async fn put(ctx: Ctx, item: Item) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let folder = ctx.param("id");
    let sql = r#"select 1 from chat_folder where id = $1 and "userId" = $2"#;
    if ctx.db.one("chatFolder.owned", sql, &[&folder, me]).await?.is_none() {
        return Ok(no_folder());
    }
    let scope_key = format!("{}:{}", item.kind, item.chat);
    let done = Membership { scope_key: scope_key.clone(), member: item.member };
    if !item.member {
        let sql = r#"delete from chat_folder_item where "folderId" = $1 and "scopeKey" = $2"#;
        ctx.db.all("chatFolderItem.delete", sql, &[&folder, &scope_key]).await?;
        return Reply::json(&done);
    }
    let in_it = match item.kind {
        "dm" => Dm::of(&ctx, &item.chat, me).await?.is_some(),
        _ => {
            let sql = r#"select 1 from chat_member m join chat c on c.id = m."chatId"
                where m."chatId" = $1 and m."userId" = $2 and c.kind = 'group'"#;
            ctx.db.one("chatMember.ofGroup", sql, &[&item.chat, me]).await?.is_some()
        }
    };
    if !in_it {
        return Ok(Reply::code(404, "CHAT_NOT_FOUND", "Chat not found"));
    }
    let sql = r#"select count(*) from chat_folder_item where "folderId" = $1"#;
    let row = ctx.db.one("chatFolderItem.count", sql, &[&folder]).await?;
    if row.map(|row| row.try_get::<_, i64>(0)).transpose()?.unwrap_or(0) >= 200 {
        return Ok(Reply::code(409, "CHAT_FOLDER_FULL", "That folder is full"));
    }
    let sql = r#"insert into chat_folder_item ("folderId", "scopeKey") values ($1, $2)
        on conflict ("folderId", "scopeKey") do nothing"#;
    ctx.db.all("chatFolderItem.upsert", sql, &[&folder, &scope_key]).await?;
    Reply::json(&done)
}
