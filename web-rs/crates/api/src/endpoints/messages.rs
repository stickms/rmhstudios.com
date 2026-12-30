//! Direct messages (`lib/messages`, `lib/chat-plus`). Everything here is the reader's own: what is not theirs is as if
//! it were not there.

use std::collections::{HashMap, HashSet};

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::chats::{self, Body, Dm};
use crate::db::{Arg, Sql};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, Json as Any};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/chat-folders", folders).limit(READ),
        endpoint(Method::GET, "/api/messages/saved", saved).limit(READ),
        endpoint(Method::GET, "/api/preferences/conversation", preference),
        endpoint(Method::GET, "/api/messages", conversations),
        endpoint(Method::GET, "/api/messages/search", search).limit(SEARCHES),
        endpoint(Method::GET, "/api/messages/$conversationId/thread", thread).limit(READ),
        endpoint(Method::GET, "/api/chats/$kind/$id/meta", meta).limit(READ),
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
        let key = given.query.last("scopeKey").filter(|key| chats::is_scope_key(key)).ok_or(Invalid::Query)?;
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

const SEARCHES: Limit = Limit::new("messages-search", 30.0, 60_000);

/// The other one of a conversation.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Peer {
    id: String,
    name: Option<String>,
    image: Option<String>,
    username: Option<String>,
    is_bot: bool,
}

async fn peers(app: &App, ids: &[String]) -> Result<HashMap<String, Peer>, Fail> {
    let sql = r#"select u.id, coalesce(up."displayName", u.name), coalesce(up."customImage", u.image), u.username,
            u."isBot"
        from "user" u left join user_profile up on up."userId" = u.id where u.id = any($1)"#;
    let peer = |row: &Row| {
        Ok(Peer {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            image: row.try_get(2)?,
            username: row.try_get(3)?,
            is_bot: row.try_get(4)?,
        })
    };
    let rows = app.db.all("user.peers", sql, &[&ids]).await?;
    rows.iter().map(|row| peer(row).map(|peer| (peer.id.clone(), peer))).collect()
}

/// A conversation and its last message, as the lists show it.
struct Listed {
    dm: Dm,
    last: Option<Last>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Last {
    id: String,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview_kind: Option<&'static str>,
    sender_id: String,
    read: bool,
    created_at: At,
    gif_url: Option<String>,
    image_urls: Vec<String>,
}

impl Listed {
    /// Begins the statement whose rows `read` takes. What follows is a condition on the chat `c`.
    fn sql() -> Sql {
        let mut sql = Sql::new(&format!(
            r#"select {}, l.id, l.content, l."senderId", l.read, l."createdAt", l."gifUrl",
                coalesce(l."imageUrls", '{{}}'), l."deletedAt", l."audioUrl" from {}
            left join lateral (select * from chat_message m where m."chatId" = c.id and "#,
            Dm::COLUMNS,
            Dm::FROM
        ));
        let now = sql.arg(At::now());
        // One whose time is up is nobody's last message.
        sql.push(&chats::live("m", &now)).push(r#" order by m."createdAt" desc limit 1) l on true where"#);
        sql
    }

    fn read(row: &Row) -> Result<Option<Listed>, Fail> {
        const AT: usize = Dm::WIDTH;
        let Some(dm) = Dm::read(row)? else { return Ok(None) };
        let Some(id) = row.try_get(AT)? else { return Ok(Some(Listed { dm, last: None })) };
        let gif_url: Option<String> = row.try_get(AT + 5)?;
        let image_urls: Vec<String> = row.try_get(AT + 6)?;
        let deleted = row.try_get::<_, Option<At>>(AT + 7)?.is_some();
        // What was taken back stays in the row, for who reviews a report, and is told to neither of the two.
        let (kind, text) = chats::preview(&Body {
            content: row.try_get(AT + 1)?,
            deleted,
            audio: row.try_get(AT + 8)?,
            images: image_urls.len(),
            gif: gif_url.as_deref(),
        });
        let last = Last {
            id,
            content: text.to_owned(),
            preview_kind: Some(kind),
            sender_id: row.try_get(AT + 2)?,
            read: row.try_get(AT + 3)?,
            created_at: row.try_get(AT + 4)?,
            gif_url: gif_url.filter(|_| !deleted),
            image_urls: if deleted { Vec::new() } else { image_urls },
        };
        Ok(Some(Listed { dm, last: Some(last) }))
    }

    /// Takes the mark that it was read off `me`'s own last message, wherever they may not know it.
    async fn mask(all: &mut [Listed], app: &App, me: &str) -> Result<(), Fail> {
        let is_seen = |one: &Listed| one.last.as_ref().is_some_and(|last| last.sender_id == me && last.read);
        if !all.iter().any(is_seen) {
            return Ok(());
        }
        let hidden = chats::receipts_hidden(app, &all.iter().map(|one| &one.dm).collect::<Vec<_>>()).await?;
        for one in all.iter_mut() {
            let is_secret = hidden.contains(&one.dm.id) || one.dm.is_out_for(me);
            if let Some(last) = one.last.as_mut().filter(|last| last.sender_id == me && is_secret) {
                last.read = false;
            }
        }
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Conversations {
    conversations: Vec<Conversation>,
    next_cursor: Option<String>,
    has_more: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Conversation {
    id: String,
    other_user: Peer,
    last_message: Option<Last>,
    unread_count: i64,
    last_message_at: At,
    pinned: bool,
    muted: bool,
}

const A_PAGE: usize = 20;
/// Far more than can be pinned, so that no old pin hides one that counts.
const MOST_PINS: i64 = 50;

/// The ids behind `<kind>:` of the scope keys in the first column.
fn ids_of(rows: &[Row], kind: &str) -> Result<Vec<String>, Fail> {
    let mut ids = Vec::new();
    for row in rows {
        ids.extend(row.try_get::<_, &str>(0)?.strip_prefix(kind).filter(|id| !id.is_empty()).map(str::to_owned));
    }
    Ok(ids)
}

/// `folderChatIds`: the chats of one kind in a folder. None for a folder that is not `me`'s, which narrows nothing.
pub(super) async fn in_folder(app: &App, me: &str, folder: &str, kind: &str) -> Result<Option<Vec<String>>, Fail> {
    let sql = r#"select array(select i."scopeKey"::text from chat_folder_item i
            where i."folderId" = f.id and i."scopeKey" like $3 order by i."folderId", i."scopeKey" limit $4)
        from chat_folder f where f.id = $1 and f."userId" = $2"#;
    let like = format!("{kind}%");
    let row = app.db.one("chatFolder.chats", sql, &[&folder, &me, &like, &MOST_IN_FOLDER]).await?;
    let Some(row) = row else { return Ok(None) };
    let keys: Vec<String> = row.try_get(0)?;
    let ids = keys.iter().filter_map(|key| key.strip_prefix(kind).filter(|id| chats::is_scope_id(id)));
    Ok(Some(ids.map(str::to_owned).collect()))
}

async fn conversations(ctx: Ctx, query: Query) -> Result<Json<Conversations>, Fail> {
    let me = ctx.me()?.id.as_str();
    let given = |name| query.first(name).filter(|value| !value.is_empty());
    let (cursor, folder) = (given("cursor"), given("folder"));
    let unread_only = given("filter") == Some("unread");
    let inside = match folder {
        Some(folder) => in_folder(&ctx, me, folder, "dm:").await?,
        None => None,
    };
    // Only the whole inbox has its pins on top. They leave every page of it, so that the cursor walks one list.
    let pinned = if folder.is_none() && !unread_only {
        let sql = r#"select "scopeKey"::text from conversation_pref where "userId" = $1 and pinned
            and "scopeKey" like 'dm:%' order by "userId", "scopeKey" limit $2"#;
        ids_of(&ctx.db.all("conversationPref.pins", sql, &[&me, &MOST_PINS]).await?, "dm:")?
    } else {
        Vec::new()
    };
    let after = match cursor {
        Some(cursor) => {
            let sql = r#"select "lastMessageAt" from chat where id = $1"#;
            let Some(row) = ctx.db.one("chat.cursor", sql, &[&cursor]).await? else {
                return Ok(Json(Conversations { conversations: Vec::new(), next_cursor: None, has_more: false }));
            };
            Some((cursor.to_owned(), row.try_get::<_, At>(0)?))
        }
        None => None,
    };
    let inbox = || {
        let mut sql = Listed::sql();
        chats::inbox(&mut sql, "c", me);
        // The conversation with oneself has a place of its own.
        let own = sql.arg(chats::own_key(me));
        sql.push(&format!(r#" and not c."dmKey" = {own}"#));
        sql
    };
    let mut page = inbox();
    if let Some((id, at)) = after {
        let (id, at) = (page.arg(id), page.arg(at));
        page.push(&format!(r#" and (c."lastMessageAt", c.id) < ({at}, {id})"#));
    }
    if let Some(inside) = inside {
        let inside = page.arg(inside);
        page.push(&format!(" and c.id = any({inside})"));
    }
    if !pinned.is_empty() {
        let pinned = page.arg(pinned.clone());
        page.push(&format!(" and c.id <> all({pinned})"));
    }
    if unread_only {
        let (mine, now) = (page.arg(me.to_owned()), page.arg(At::now()));
        page.push(&format!(
            r#" and exists (select 1 from chat_message n where n."chatId" = c.id and n."senderId" <> {mine}
                and not n.read and n."deletedAt" is null and {})"#,
            chats::live("n", &now)
        ));
    }
    page.push(&format!(r#" order by c."lastMessageAt" desc, c.id desc limit {}"#, A_PAGE + 1));
    let on_top = async {
        if pinned.is_empty() || cursor.is_some() {
            return Ok(Vec::new());
        }
        let mut sql = inbox();
        let pinned = sql.arg(pinned.clone());
        // Two of one moment go by their ids.
        sql.push(&format!(r#" and c.id = any({pinned}) order by c."lastMessageAt" desc, c.id collate "C""#));
        sql.all(&ctx.db, "chat.pinned").await
    };
    let (rows, on_top) = tokio::try_join!(page.all(&ctx.db, "chat.inbox"), on_top)?;
    let has_more = rows.len() > A_PAGE;
    let rows = &rows[..rows.len().min(A_PAGE)];
    let next_cursor = rows.last().filter(|_| has_more).map(|row| row.try_get(0)).transpose()?;
    let mut all = Vec::with_capacity(on_top.len() + rows.len());
    for row in on_top.iter().chain(rows) {
        all.extend(Listed::read(row)?);
    }

    let ids: Vec<String> = all.iter().map(|one| one.dm.id.clone()).collect();
    let others: Vec<String> = all.iter().map(|one| one.dm.other(me).to_owned()).collect();
    let keys: Vec<String> = ids.iter().map(|id| format!("dm:{id}")).filter(|key| chats::is_scope_key(key)).collect();
    let now = At::now();
    let unread = format!(
        r#"select n."chatId", count(*) from chat_message n where n."chatId" = any($1) and n."senderId" <> $2
            and not n.read and {} group by n."chatId""#,
        chats::live("n", "$3")
    );
    let marks = r#"select "scopeKey"::text, "muteUntil", "mentionsOnly", pinned from conversation_pref
        where "userId" = $1 and "scopeKey" = any($2)"#;
    let (unread_args, marks_args): ([&dyn Arg; 3], [&dyn Arg; 2]) = ([&ids, &me, &now], [&me, &keys]);
    let (peers, unread, marks, ()) = tokio::try_join!(
        peers(&ctx, &others),
        ctx.db.all("chatMessage.unread", &unread, &unread_args),
        ctx.db.all("conversationPref.marks", marks, &marks_args),
        Listed::mask(&mut all, &ctx, me),
    )?;
    let unread = unread
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashMap<String, i64>, Fail>>()?;
    let marks = marks
        .iter()
        .map(|row| {
            let muted = row.try_get::<_, Option<At>>(1)?.is_some_and(|until| until > now) || row.try_get(2)?;
            Ok((row.try_get(0)?, (row.try_get(3)?, muted)))
        })
        .collect::<Result<HashMap<String, (bool, bool)>, Fail>>()?;
    let conversations = all.into_iter().filter_map(|Listed { dm, last }| {
        let other_user = peers.get(dm.other(me))?.clone();
        let (pinned, muted) = marks.get(&format!("dm:{}", dm.id)).copied().unwrap_or_default();
        Some(Conversation {
            other_user,
            last_message: last,
            unread_count: unread.get(&dm.id).copied().unwrap_or(0),
            last_message_at: dm.last_message_at,
            pinned,
            muted,
            id: dm.id,
        })
    });
    Ok(Json(Conversations { conversations: conversations.collect(), next_cursor, has_more }))
}

#[derive(Serialize)]
struct Found {
    conversations: Vec<Match>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Match {
    id: String,
    other_user: Peer,
    last_message: Option<Last>,
    match_snippet: Option<String>,
    unread_count: i32,
    last_message_at: At,
}

async fn search(ctx: Ctx, query: Query) -> Result<Json<Found>, Fail> {
    let me = ctx.me()?.id.as_str();
    let q = js::trim(query.first("q").unwrap_or_default());
    if q.is_empty() {
        return Ok(Json(Found { conversations: Vec::new() }));
    }
    let like = format!("%{q}%");
    let now = At::now();
    let mut sql = Listed::sql();
    chats::inbox(&mut sql, "c", me);
    let (words, mine) = (sql.arg(like.clone()), sql.arg(me.to_owned()));
    let (own, at) = (sql.arg(chats::own_key(me)), sql.arg(now));
    let named = format!("(u.name ilike {words} or u.username ilike {words} or u.handle ilike {words})");
    // What was taken back or removed is still in its row, and is never found.
    sql.push(&format!(
        r#" and (exists (select 1 from chat_member n join "user" u on u.id = n."userId"
                where n."chatId" = c.id and n."userId" <> {mine} and {named})
            or c."dmKey" = {own} and exists (select 1 from chat_member n join "user" u on u.id = n."userId"
                where n."chatId" = c.id and {named})
            or exists (select 1 from chat_message n where n."chatId" = c.id and n.content ilike {words}
                and n."deletedAt" is null and {}))
        order by c."lastMessageAt" desc, c.id limit 30"#,
        chats::live("n", &at)
    ));
    let mut all = Vec::new();
    for row in &sql.all(&ctx.db, "chat.search").await? {
        all.extend(Listed::read(row)?);
    }
    let ids: Vec<String> = all.iter().map(|one| one.dm.id.clone()).collect();
    let others: Vec<String> = all.iter().map(|one| one.dm.other(me).to_owned()).collect();
    let snippets = format!(
        r#"select distinct on (n."chatId") n."chatId", n.content from chat_message n where n."chatId" = any($1)
            and n.content ilike $2 and n."deletedAt" is null and {} order by n."chatId", n."createdAt" desc"#,
        chats::live("n", "$3")
    );
    let snippets_args: [&dyn Arg; 3] = [&ids, &like, &now];
    let (peers, snippets, ()) = tokio::try_join!(
        peers(&ctx, &others),
        ctx.db.all("chatMessage.snippets", &snippets, &snippets_args),
        Listed::mask(&mut all, &ctx, me),
    )?;
    let mut snippets = snippets
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<HashMap<String, String>, Fail>>()?;
    let found = all.into_iter().filter_map(|Listed { dm, last }| {
        Some(Match {
            other_user: peers.get(dm.other(me))?.clone(),
            last_message: last.map(|last| Last { preview_kind: None, ..last }),
            match_snippet: snippets.remove(&dm.id),
            unread_count: 0,
            last_message_at: dm.last_message_at,
            id: dm.id,
        })
    });
    Ok(Json(Found { conversations: found.collect() }))
}

struct Page {
    cursor: Option<String>,
    limit: i64,
}

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Page {
            cursor: given.query.text("cursor", 1..=64)?.map(str::to_owned),
            limit: given.query.integer("limit", 1..=100)?.unwrap_or(50),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    messages: Vec<Message>,
    next_cursor: Option<String>,
    has_more: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    request: Option<&'static str>,
    other: Option<Peer>,
}

/// `MessageView`: a message as the two of a conversation may see it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    sender_id: String,
    content: String,
    read: bool,
    created_at: At,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    edited_at: Option<At>,
    deleted_at: Option<At>,
    deleted_by: Option<String>,
    audio_url: Option<String>,
    audio_duration_ms: Option<i32>,
    audio_peaks: Vec<f64>,
    reactions: Vec<Reaction>,
    kind: String,
    meta: Any,
    forward_count: i32,
    expires_at: Option<At>,
    poll: Option<Poll>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Reaction {
    emoji: String,
    user_id: String,
}

/// The reactions of the message `m`, as they lie in the table, for `Reaction::list`.
pub(super) const REACTIONS: &str = r#"coalesce((select json_agg(json_build_array(e.emoji, e."userId"))
    from chat_message_reaction e where e."messageId" = m.id), '[]')"#;

impl Reaction {
    pub(super) fn list(pairs: &Any) -> Vec<Reaction> {
        let text = |value: &Any| value.as_str().unwrap_or_default().to_owned();
        let pair = |pair: &Any| match pair.as_array() {
            Some([emoji, user_id]) => Some(Reaction { emoji: text(emoji), user_id: text(user_id) }),
            _ => None,
        };
        pairs.as_array().unwrap_or_default().iter().filter_map(pair).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Poll {
    question: Any,
    options: Vec<Choice>,
    total_votes: i64,
    my_vote: Option<i32>,
}

#[derive(Serialize)]
struct Choice {
    text: Any,
    votes: i64,
}

/// How often each option of some messages was chosen, and which one by the reader.
pub(super) struct Votes {
    counts: HashMap<(String, i32), i64>,
    own: HashMap<String, i32>,
}

impl Votes {
    pub(super) async fn of(app: &App, ids: &[String], me: &str) -> Result<Votes, Fail> {
        let mut votes = Votes { counts: HashMap::new(), own: HashMap::new() };
        if ids.is_empty() {
            return Ok(votes);
        }
        let sql = r#"select "messageId", "optionIdx", count(*), bool_or("userId" = $2) from chat_poll_vote
            where "messageId" = any($1) group by "messageId", "optionIdx""#;
        for row in &app.db.all("chatPollVote.tally", sql, &[&ids, &me]).await? {
            let (id, option): (String, i32) = (row.try_get(0)?, row.try_get(1)?);
            if row.try_get(3)? {
                votes.own.insert(id.clone(), option);
            }
            votes.counts.insert((id, option), row.try_get(2)?);
        }
        Ok(votes)
    }

    pub(super) fn poll(&self, id: &str, question: Any, options: Vec<Any>) -> Poll {
        let votes = |i: usize| self.counts.get(&(id.to_owned(), i as i32)).copied().unwrap_or(0);
        let options: Vec<Choice> =
            options.into_iter().enumerate().map(|(i, text)| Choice { text, votes: votes(i) }).collect();
        Poll {
            question,
            total_votes: options.iter().map(|option| option.votes).sum(),
            options,
            my_vote: self.own.get(id).copied(),
        }
    }
}

impl Message {
    const COLUMNS: &str = r#"m.id, m."senderId", m.content, m.read, m."createdAt", m."gifUrl", m."gifAlt",
        coalesce(m."imageUrls", '{}'), coalesce(m."imageAlts", '{}'), m."editedAt", m."deletedAt", m."deletedBy",
        m."audioUrl", m."audioDurationMs", coalesce(m."audioPeaks", '{}'), m.kind, m.meta, m."forwardCount",
        m."expiresAt""#;

    /// `toMessageView`. Of what was taken back or removed is left that it was there, and whose it was.
    fn read(row: &Row, poll: Option<Poll>) -> Result<Message, Fail> {
        let gif_url: Option<String> = row.try_get(5)?;
        let has_gif = gif_url.as_deref().is_some_and(|url| !url.is_empty());
        let (image_urls, image_alts): (Vec<String>, Vec<String>) = (row.try_get(7)?, row.try_get(8)?);
        let deleted_at: Option<At> = row.try_get(10)?;
        let deleted_by: Option<String> = row.try_get(11)?;
        let whole = Message {
            id: row.try_get(0)?,
            sender_id: row.try_get(1)?,
            content: row.try_get(2)?,
            read: row.try_get(3)?,
            created_at: row.try_get(4)?,
            gif_alt: row.try_get::<_, Option<String>>(6)?.filter(|_| has_gif),
            gif_url,
            image_alts: chats::image_alts(image_urls.len(), &image_alts),
            image_urls,
            edited_at: row.try_get(9)?,
            deleted_at,
            deleted_by,
            audio_url: row.try_get(12)?,
            audio_duration_ms: row.try_get(13)?,
            audio_peaks: row.try_get(14)?,
            reactions: Reaction::list(&row.try_get(19)?),
            kind: row.try_get(15)?,
            meta: row.try_get::<_, Option<Any>>(16)?.unwrap_or_default(),
            forward_count: row.try_get(17)?,
            expires_at: row.try_get(18)?,
            poll,
        };
        if deleted_at.is_none() {
            return Ok(whole);
        }
        Ok(Message {
            content: String::new(),
            gif_url: None,
            gif_alt: None,
            image_urls: Vec::new(),
            image_alts: Vec::new(),
            audio_url: None,
            audio_duration_ms: None,
            audio_peaks: Vec::new(),
            reactions: Vec::new(),
            meta: Any::Null,
            deleted_by: Some(whole.deleted_by.unwrap_or_else(|| "sender".to_owned())),
            ..whole
        })
    }
}

async fn thread(ctx: Ctx, page: Page) -> Result<Json<Thread>, Fail> {
    let me = ctx.me()?.id.as_str();
    let id = ctx.param("conversationId");
    let Some(dm) = Dm::of(&ctx, id, me).await? else {
        return Err(Reply::code(404, "CONVERSATION_NOT_FOUND", "Conversation not found").into());
    };
    let mut sql =
        Sql::new(&format!(r#"select {}, {REACTIONS} from chat_message m where m."chatId" = "#, Message::COLUMNS));
    let (chat, now) = (sql.arg(id.to_owned()), sql.arg(At::now()));
    sql.push(&format!("{chat} and {}", chats::live("m", &now)));
    if let Some(cursor) = &page.cursor {
        // The moment of a message, whichever conversation it is in, as with Node. None for one that is not there.
        let cursor = sql.arg(cursor.clone());
        let of = |column: &str| format!("(select c.{column} from chat_message c where c.id = {cursor})");
        let (at, id) = (of(r#""createdAt""#), of("id"));
        sql.push(&format!(r#" and (m."createdAt" < {at} or m."createdAt" = {at} and m.id >= {id})"#));
    }
    let skip = i32::from(page.cursor.is_some());
    sql.push(&format!(r#" order by m."createdAt" desc, m.id limit {} offset {skip}"#, page.limit + 1));
    let rows = sql.all(&ctx.db, "chatMessage.thread").await?;
    let has_more = rows.len() as i64 > page.limit;
    let rows = &rows[..rows.len().min(page.limit as usize)];
    let next_cursor = rows.last().filter(|_| has_more).map(|row| row.try_get(0)).transpose()?;

    let ids = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let mut polls = HashMap::new();
    for (id, row) in ids.iter().zip(rows) {
        if row.try_get::<_, &str>(15)? == "poll"
            && let Some(meta) = row.try_get::<_, Option<Any>>(16)?.filter(is_truthy)
        {
            polls.insert(id.as_str(), meta);
        }
    }
    let with_poll: Vec<String> = polls.keys().map(|id| (*id).to_owned()).collect();
    let hidden = r#"select "messageId" from direct_message_hide where "userId" = $1 and "messageId" = any($2)"#;
    let hidden_args: [&dyn Arg; 2] = [&me, &ids];
    let other = dm.other(me).to_owned();
    let others = [other.clone()];
    // Whom the reader may only ask is told on the first page.
    let asks = async {
        if page.cursor.is_some() || dm.is_own() {
            return Ok(false);
        }
        chats::can_only_ask(&ctx, me, &other, dm.request.as_ref()).await
    };
    let (hidden, hides_receipts, votes, asks, mut peers) = tokio::try_join!(
        ctx.db.all("directMessageHide.ofPage", hidden, &hidden_args),
        dm.hides_receipts(&ctx),
        Votes::of(&ctx, &with_poll, me),
        asks,
        peers(&ctx, &others),
    )?;
    let hidden = hidden.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<HashSet<&str>, Fail>>()?;
    let is_out = dm.is_out_for(me);
    let mut messages = Vec::with_capacity(rows.len());
    // The oldest first, without what the reader has hidden.
    for (id, row) in ids.iter().zip(rows).rev().filter(|(id, _)| !hidden.contains(id.as_str())) {
        let poll = match polls.remove(id.as_str()) {
            Some(meta) => {
                let options = meta.get("options").and_then(Any::as_array);
                let options = options.ok_or_else(|| Fail::broke("a poll without options"))?.to_vec();
                Some(votes.poll(id, meta.get("question").cloned().unwrap_or_default(), options))
            }
            None => None,
        };
        let mut message = Message::read(row, poll)?;
        // Nobody learns that their own was read where one of the two does not want it known.
        message.read &= !(message.sender_id == me && (hides_receipts || is_out));
        messages.push(message);
    }
    let request =
        if asks { Some("compose") } else { (is_out && page.cursor.is_none() && !dm.is_own()).then_some("sent") };
    Ok(Json(Thread { messages, next_cursor, has_more, request, other: peers.remove(&other) }))
}

/// What JavaScript takes for true.
fn is_truthy(value: &Any) -> bool {
    match value {
        Any::Null | Any::Bool(false) => false,
        Any::Number(value) => *value != 0.0 && !value.is_nan(),
        Any::String(text) => !text.is_empty(),
        _ => true,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    disappear_after_sec: Option<i32>,
    theme_key: Option<String>,
    is_self: bool,
    prefs: Hides,
    account: Account,
    pins: Vec<Pin>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Hides {
    hide_receipts: bool,
    hide_typing: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Account {
    read_receipts: bool,
    typing_indicators: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pin {
    message_id: String,
    text: String,
    has_media: bool,
    sender_id: String,
    sender_name: Option<String>,
    created_at: At,
    pinned_by_id: String,
}

async fn meta(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let not_found = || Err(Reply::error(404, "Not found").into());
    let (kind, id) = (ctx.param("kind"), ctx.param("id"));
    let (disappear_after_sec, theme_key, is_self) = match kind {
        "dm" => {
            let Some(dm) = Dm::of(&ctx, id, me).await? else { return not_found() };
            let is_self = dm.is_own();
            (dm.disappear_after, dm.theme, is_self)
        }
        "group" => {
            let sql = r#"select c."disappearAfterSec", c."themeKey" from chat c
                join chat_member m on m."chatId" = c.id and m."userId" = $2 where c.id = $1 and c.kind = 'group'"#;
            let Some(row) = ctx.db.one("chat.groupOf", sql, &[&id, &me]).await? else { return not_found() };
            (row.try_get(0)?, row.try_get(1)?, false)
        }
        _ => return not_found(),
    };
    let is_dm = kind == "dm";
    let key = format!("{kind}:{id}");
    let sql = r#"select p."hideReceipts", p."hideTyping", a."readReceipts", a."typingIndicators" from (select 1) one
        left join conversation_pref p on p."userId" = $1 and p."scopeKey" = $2
        left join user_profile a on a."userId" = $1"#;
    // A pin whose message is gone is not shown.
    let pins = format!(
        r#"select m.id, m.content, cardinality(m."imageUrls") > 0, m."gifUrl", m."audioUrl", m."senderId",
            coalesce(up."displayName", u.name), m."createdAt", p."pinnedById"
        from (select * from chat_pin where "scopeKey" = $1 order by "createdAt" desc, id limit 10) p
        join chat_message m on m.id = p."messageId" and m."chatId" = $2 and m."deletedAt" is null and {}
        join "user" u on u.id = m."senderId" left join user_profile up on up."userId" = u.id
        order by p."createdAt" desc, p.id"#,
        chats::live("m", "$3")
    );
    let now = At::now();
    let (prefs_args, pins_args): ([&dyn Arg; 2], [&dyn Arg; 3]) = ([&me, &key], [&key, &id, &now]);
    let (prefs, pins) = tokio::try_join!(
        ctx.db.one("conversationPref.switches", sql, &prefs_args),
        ctx.db.all("chatPin.ofChat", &pins, &pins_args),
    )?;
    let prefs = prefs.ok_or_else(|| Fail::broke("no switches"))?;
    let switch = |at: usize, or: bool| Ok::<_, Fail>(prefs.try_get::<_, Option<bool>>(at)?.unwrap_or(or));
    let pin = |row: &Row| {
        let has = |at: usize| Ok::<_, Fail>(row.try_get::<_, Option<&str>>(at)?.is_some_and(|url| !url.is_empty()));
        let text = row.try_get::<_, &str>(1)?.split(js::is_space).filter(|word| !word.is_empty());
        Ok(Pin {
            message_id: row.try_get(0)?,
            text: js::head(&text.collect::<Vec<_>>().join(" "), 140).to_owned(),
            has_media: row.try_get::<_, Option<bool>>(2)?.unwrap_or(false) || has(3)? || has(4)?,
            sender_id: row.try_get(5)?,
            sender_name: row.try_get::<_, Option<String>>(6)?.filter(|_| !is_dm),
            created_at: row.try_get(7)?,
            pinned_by_id: row.try_get(8)?,
        })
    };
    unkept(&Meta {
        disappear_after_sec,
        theme_key,
        is_self,
        // Only of a conversation of two. In a group nobody has these.
        prefs: if is_dm {
            Hides { hide_receipts: switch(0, false)?, hide_typing: switch(1, false)? }
        } else {
            Hides::default()
        },
        account: Account { read_receipts: switch(2, true)?, typing_indicators: switch(3, true)? },
        pins: pins.iter().map(pin).collect::<Result<_, Fail>>()?,
    })
}
