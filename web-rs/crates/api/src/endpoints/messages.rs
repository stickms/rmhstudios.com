//! Direct messages (`lib/messages`, `lib/chat-plus`). Everything here is the reader's own: what is not theirs is as if
//! it were not there.

use http::{Method, header};
use serde::Serialize;

use crate::chats::{self, Body};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::READ;
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/chat-folders", folders).limit(READ),
        endpoint(Method::GET, "/api/messages/saved", saved).limit(READ),
        endpoint(Method::GET, "/api/preferences/conversation", preference),
    ]
}

/// An answer that not even its reader's browser keeps.
fn unkept<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

const MOST_FOLDERS: i64 = 10;
const MOST_IN_FOLDER: i64 = 200;

#[derive(Serialize)]
struct Folders {
    folders: Vec<Folder>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folder {
    id: String,
    name: String,
    position: i32,
    scope_keys: Vec<String>,
}

async fn folders(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"select f.id, f.name, f.position, array(select i."scopeKey"::text from chat_folder_item i
            where i."folderId" = f.id order by i."folderId", i."scopeKey" limit $3)
        from chat_folder f where f."userId" = $1 order by f.position, f."createdAt", f.id limit $2"#;
    let rows = ctx.db.all("chatFolder.ofMember", sql, &[&ctx.me()?.id, &MOST_FOLDERS, &MOST_IN_FOLDER]).await?;
    let folder = |row: &tokio_postgres::Row| {
        Ok(Folder {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            position: row.try_get(2)?,
            scope_keys: row.try_get(3)?,
        })
    };
    unkept(&Folders { folders: rows.iter().map(folder).collect::<Result<_, Fail>>()? })
}

#[derive(Serialize)]
struct Saved {
    saved: Option<Notes>,
}

/// The conversation with oneself, by its last note.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    conversation_id: String,
    preview: String,
    preview_kind: &'static str,
    last_message_at: At,
}

async fn saved(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = format!(
        r#"select c.id, c."lastMessageAt", m.content, m."gifUrl", coalesce(cardinality(m."imageUrls"), 0), m."audioUrl"
        from chat c left join lateral (select * from chat_message m
            where m."chatId" = c.id and m."deletedAt" is null and {} order by m."createdAt" desc limit 1) m on true
        where c."dmKey" = $1 and c.kind = 'dm'"#,
        chats::live("m", "$2")
    );
    let args = (chats::own_key(&ctx.me()?.id), At::now());
    let Some(row) = ctx.db.one("chat.saved", &sql, &[&args.0, &args.1]).await? else {
        return unkept(&Saved { saved: None });
    };
    let (kind, text) = chats::preview(&Body {
        content: row.try_get::<_, Option<&str>>(2)?.unwrap_or_default(),
        deleted: false,
        audio: row.try_get(5)?,
        images: row.try_get::<_, i32>(4)? as usize,
        gif: row.try_get(3)?,
    });
    let notes = Notes {
        conversation_id: row.try_get(0)?,
        preview: text.to_owned(),
        preview_kind: kind,
        last_message_at: row.try_get(1)?,
    };
    unkept(&Saved { saved: Some(notes) })
}

/// `<kind>:<id>`, the name of a conversation of any kind (`CONVERSATION_SCOPE_KEY`).
struct Scope(String);

impl Input for Scope {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let key = given.query.last("scopeKey").ok_or(Invalid::Query)?;
        let (kind, id) = key.split_once(':').ok_or(Invalid::Query)?;
        let is_id =
            (1..=60).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'));
        if !matches!(kind, "dm" | "group" | "space" | "post" | "game-thread") || !is_id {
            return Err(Invalid::Query);
        }
        Ok(Scope(key.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Preference {
    scope_key: String,
    mute_until: Option<At>,
    mentions_only: bool,
    pinned: bool,
    mode: &'static str,
}

/// Whether the reader is in the conversation is not asked: the row is theirs, and says nothing of anybody else.
async fn preference(ctx: Ctx, Scope(key): Scope) -> Result<Json<Preference>, Fail> {
    let sql = r#"select "muteUntil", "mentionsOnly", pinned from conversation_pref
        where "userId" = $1 and "scopeKey" = $2"#;
    let (mute_until, mentions_only, pinned): (Option<At>, bool, bool) =
        match ctx.db.one("conversationPref.ofMember", sql, &[&ctx.me()?.id, &key]).await? {
            Some(row) => (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?),
            None => (None, false, false),
        };
    let mode = if mute_until.is_some_and(|until| until > At::now()) {
        "none"
    } else if mentions_only {
        "mentions"
    } else {
        "all"
    };
    Ok(Json(Preference { scope_key: key, mute_until, mentions_only, pinned, mode }))
}
