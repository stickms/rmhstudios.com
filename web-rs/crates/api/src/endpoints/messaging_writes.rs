//! Writes of direct messages that tell somebody else (`lib/messages/api`, `lib/messages/requests.server.ts`): a
//! conversation started, typing, read, and the answer to a message request. What the other one's open pages hear goes
//! on the channel `msg` (`lib/message-events.ts`).
//!
//! Reacting stays Node's: which texts are one emoji is the table behind `\p{RGI_Emoji}`, which this side does not have.

use std::time::Duration;

use http::Method;
use serde::Serialize;

use crate::chats::{self, Dm, Request};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::{Json, Reply};
use crate::storage::keys;
use crate::valid::{boolean, object};
use crate::{App, id, restrictions};

pub fn endpoints() -> Vec<Endpoint> {
    const SEND: Limit = Limit::new("send-message", 30.0, 60_000);
    vec![
        endpoint(Method::POST, "/api/messages", start).limit(SEND),
        endpoint(Method::POST, "/api/messages/$conversationId/typing", typing),
        endpoint(Method::POST, "/api/messages/$conversationId/read", read),
        endpoint(Method::POST, "/api/messages/read-all", read_all),
        endpoint(Method::POST, "/api/messages/requests/$id", decide).limit(WRITE),
    ]
}

const CAP: &str = "You have sent too many message requests today. Try again tomorrow.";
const PENDING: &str = "Your message request is waiting for a reply.";
const INCOMING: &str = "This person sent you a message request. Accept it from Requests to reply.";

#[derive(Serialize)]
struct Done {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    suppressed: Option<bool>,
}

const DONE: Done = Done { success: true, suppressed: None };
const SUPPRESSED: Done = Done { success: true, suppressed: Some(true) };

/// `notifyUser`.
async fn tell<T: Serialize + ?Sized>(app: &App, user: &str, event: &T) {
    app.bus.publish("msg", user, event).await;
}

#[derive(Serialize)]
struct Unread {
    r#type: &'static str,
}

const UNREAD: Unread = Unread { r#type: "unread" };

/// `redisDel` of the unread badge's counter, so that the next read counts again.
async fn forget_unread(app: &App, user: &str) {
    if let Some(redis) = &app.redis {
        redis.delete(&format!("dm:unread:{user}")).await;
    }
}

/// `adjustDmUnread`: one more for a counter that is warm.
async fn count_unread(app: &App, user: &str) {
    let Some(redis) = &app.redis else { return };
    let key = format!("dm:unread:{user}");
    let warm = redis.get(&key).await.is_some_and(|value| Any::parse(&value).is_some_and(|v| v.as_f64().is_some()));
    if !warm {
        return;
    }
    let ttl = Duration::from_secs(60);
    if let Some(next) = redis.incr_by(&key, 1, ttl).await.filter(|next| *next < 0) {
        redis.incr_by(&key, -next, ttl).await;
    }
}

// ─── The request gate ───────────────────────────────────────────────────────

/// `GateDecision`.
enum Gate {
    Allowed,
    /// May ask. The recipient's rule, for the refusal a lost race gets.
    Ask(&'static str),
    /// `NONE`, `FOLLOWERS`, `pending`, `incoming` or `cap`.
    Refused(&'static str),
}

fn cooling(request: &Request, now: At) -> bool {
    request.decided_at.is_some_and(|at| now.0 - at.0 < 30 * DAY)
}

/// `requestGate` and `decideGate`, with the request the caller has read with the chat.
async fn gate(app: &App, sender: &str, recipient: &str, request: Option<&Request>) -> Result<Gate, Fail> {
    if sender == recipient {
        return Ok(Gate::Allowed);
    }
    let now = At::now();
    let sql = r#"select "dmPrivacy"::text, "dmRequests" from user_profile where "userId" = $1"#;
    let (privacy, takes_requests): (String, bool) = match app.db.one("userProfile.dmRules", sql, &[&recipient]).await? {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => ("EVERYONE".to_owned(), false),
    };
    let status = request.map(|request| request.status.as_str());
    let settled = matches!(status, Some("pending" | "accepted"));
    let follows = privacy == "FOLLOWERS" && !settled && {
        let sql = r#"select 1 from follow where "followerId" = $1 and "followingId" = $2"#;
        app.db.one("follow.one", sql, &[&recipient, &sender]).await?.is_some()
    };
    let allows = privacy == "EVERYONE" || (privacy == "FOLLOWERS" && follows);
    if let Some(request) = request.filter(|request| request.status == "pending") {
        return Ok(Gate::Refused(if request.sender == sender { "pending" } else { "incoming" }));
    }
    if status == Some("accepted") || allows {
        return Ok(Gate::Allowed);
    }
    let rule = if privacy == "NONE" { "NONE" } else { "FOLLOWERS" };
    if !takes_requests {
        return Ok(Gate::Refused(rule));
    }
    match request {
        Some(request) => {
            if request.sender != sender || (request.status == "declined" && cooling(request, now)) {
                return Ok(Gate::Refused(rule));
            }
        }
        None => {
            let (one, two) = pair(sender, recipient);
            let sql = r#"select 1 from chat_message m join chat c on c.id = m."chatId" where c."dmKey" = $1 limit 1"#;
            if app.db.one("chatMessage.pairHistory", sql, &[&format!("{one}:{two}")]).await?.is_some() {
                return Ok(Gate::Refused(rule));
            }
        }
    }
    let sql = r#"select count(*) from message_request
        where "senderId" = $1 and status <> 'draft' and "createdAt" >= $2"#;
    let row = app.db.one("messageRequest.sentToday", sql, &[&sender, &now.plus(-DAY)]).await?;
    let sent: i64 = row.ok_or_else(|| Fail::broke("nothing was counted"))?.try_get(0)?;
    Ok(if sent >= 20 { Gate::Refused("cap") } else { Gate::Ask(rule) })
}

fn pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a < b { (a, b) } else { (b, a) }
}

fn hidden_from(request: Option<&Request>, viewer: &str) -> bool {
    request.is_some_and(|r| r.recipient == viewer && matches!(r.status.as_str(), "pending" | "draft"))
}

/// `findDm`: whoever's it is. What a member may do with it is asked by the caller.
async fn find(app: &App, by: &'static str, value: &str) -> Result<Option<Dm>, Fail> {
    let sql = format!(r#"select {} from {} where {by} = $1 and c.kind = 'dm'"#, Dm::COLUMNS, Dm::FROM);
    match app.db.one("chat.dmRow", &sql, &[&value]).await? {
        Some(row) => Dm::read(&row),
        None => Ok(None),
    }
}

fn no_conversation() -> Fail {
    Reply::code(404, "CONVERSATION_NOT_FOUND", "Conversation not found").into()
}

/// The conversation of the address, if the reader is one of its two.
async fn theirs(ctx: &Ctx, me: &str) -> Result<Dm, Fail> {
    let dm = find(ctx, "c.id", ctx.param("conversationId")).await?.ok_or_else(no_conversation)?;
    if dm.one != me && dm.two != me {
        return Err(Reply::error(403, "Forbidden").into());
    }
    Ok(dm)
}

// ─── Typing and reading ─────────────────────────────────────────────────────

struct IsTyping(bool);

impl Input for IsTyping {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(IsTyping(object(given.body)?.must("isTyping", boolean)?))
    }
}

#[derive(Serialize)]
struct TypingEvent<'a> {
    r#type: &'static str,
    typing: Typing<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Typing<'a> {
    conversation_id: &'a str,
    sender_id: &'a str,
    is_typing: bool,
}

async fn typing(ctx: Ctx, IsTyping(is_typing): IsTyping) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let dm = theirs(&ctx, me).await?;
    let other = dm.other(me);
    if other != me {
        // While it is a request nothing about its sender reaches the recipient.
        if hidden_from(dm.request.as_ref(), me) {
            return Ok(Json(SUPPRESSED));
        }
        // `requestWriteRefusal`.
        let refused = match gate(&ctx, me, other, dm.request.as_ref()).await? {
            Gate::Allowed => false,
            Gate::Ask(_) => true,
            Gate::Refused(reason) => {
                matches!(reason, "pending" | "incoming")
                    || dm
                        .request
                        .as_ref()
                        .is_some_and(|r| r.sender == me && matches!(r.status.as_str(), "declined" | "draft"))
            }
        };
        if refused {
            return Ok(Json(SUPPRESSED));
        }
        // One of the two who does not show it is shown nothing of the other's either.
        let sql = r#"select exists (select 1 from conversation_pref
                where "scopeKey" = $1 and "userId" = any($2) and "hideTyping")
            or exists (select 1 from user_profile where "userId" = any($2) and not "typingIndicators")"#;
        let members = vec![dm.one.clone(), dm.two.clone()];
        let row = ctx.db.one("conversationPref.hideTyping", sql, &[&format!("dm:{}", dm.id), &members]).await?;
        if row.ok_or_else(|| Fail::broke("no switches"))?.try_get(0)? {
            return Ok(Json(SUPPRESSED));
        }
    }
    let typing = Typing { conversation_id: &dm.id, sender_id: me, is_typing };
    tell(&ctx, other, &TypingEvent { r#type: "typing", typing }).await;
    Ok(Json(DONE))
}

#[derive(Serialize)]
struct ReadEvent<'a> {
    r#type: &'static str,
    update: ReadUpdate<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ReadUpdate<'a> {
    kind: &'static str,
    chat_id: &'a str,
    op: &'static str,
}

async fn read(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let dm = theirs(&ctx, me).await?;
    if hidden_from(dm.request.as_ref(), me) {
        return Err(no_conversation());
    }
    let sql = r#"update chat_message set read = true where "chatId" = $1 and "senderId" <> $2 and read = false
        returning 1"#;
    let marked = ctx.db.all("chatMessage.read", sql, &[&ctx.param("conversationId"), &me]).await?.len();
    if marked > 0 {
        forget_unread(&ctx, me).await;
    }
    tell(&ctx, me, &UNREAD).await;
    let other = dm.other(me);
    if marked > 0 && other != me && !dm.hides_receipts(&ctx).await? {
        let update = ReadUpdate { kind: "dm", chat_id: &dm.id, op: "read" };
        tell(&ctx, other, &ReadEvent { r#type: "chat-update", update }).await;
    }
    Ok(Json(DONE))
}

async fn read_all(ctx: Ctx, (): ()) -> Result<Json<Done>, Fail> {
    let me = ctx.me()?.id.as_str();
    let sql = r#"update chat_message m set read = true where m."senderId" <> $1 and m.read = false
        and exists (select 1 from chat c where c.id = m."chatId" and c.kind = 'dm'
            and exists (select 1 from chat_member im where im."chatId" = c.id and im."userId" = $1))
        returning 1"#;
    if !ctx.db.all("chatMessage.readAll", sql, &[&me]).await?.is_empty() {
        forget_unread(&ctx, me).await;
    }
    tell(&ctx, me, &UNREAD).await;
    Ok(Json(DONE))
}

// ─── Answering a request ────────────────────────────────────────────────────

struct Answered {
    accept: bool,
}

impl Input for Answered {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        match object(given.body)?.get("action").and_then(Any::as_str) {
            Some("accept") => Ok(Answered { accept: true }),
            Some("decline") => Ok(Answered { accept: false }),
            _ => Err(Invalid::Body),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Decided {
    success: bool,
    conversation_id: String,
}

async fn decide(ctx: Ctx, Answered { accept }: Answered) -> Result<Json<Decided>, Fail> {
    let me = ctx.me()?.id.as_str();
    let not_found = || Fail::from(Reply::code(404, "MESSAGE_REQUEST_NOT_FOUND", "Request not found"));
    let sql = r#"select id, "chatId", "senderId" from message_request
        where id = $1 and "recipientId" = $2 and status = 'pending'"#;
    let row = ctx.db.one("messageRequest.pending", sql, &[&ctx.param("id"), &me]).await?.ok_or_else(not_found)?;
    let (request, chat, sender): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let tx = ctx.db.begin().await?;
    let status = if accept { "accepted" } else { "declined" };
    let sql = r#"update message_request set status = $3, "decidedAt" = $4
        where id = $1 and "recipientId" = $2 and status = 'pending' returning 1"#;
    if tx.all("messageRequest.decide", sql, &[&request, &me, &status, &At::now()]).await?.len() != 1 {
        return Err(not_found());
    }
    if accept {
        // It was stored as read, so that it never counted while it waited.
        let sql = r#"update chat_message set read = false
            where "chatId" = $1 and "senderId" = $2 and read = true and "deletedAt" is null"#;
        tx.all("chatMessage.unreadAgain", sql, &[&chat, &sender]).await?;
    }
    tx.commit().await?;
    if accept {
        forget_unread(&ctx, me).await;
        tell(&ctx, me, &UNREAD).await;
        let link = format!("/messages/{chat}");
        notify::create(
            &ctx.app,
            &Notice {
                actor: Some(me),
                entity: Some(("message-request", &request)),
                preview: Preview::key("message-request-accepted", Vec::new()),
                link: Some(&link),
                ..Notice::new(&sender, Type::System)
            },
        )
        .await;
    }
    Ok(Json(Decided { success: true, conversation_id: chat }))
}

// ─── Starting a conversation ────────────────────────────────────────────────

/// The bytes of a body that the handler reads itself, after its other checks: what is no JSON is Node's exception.
struct Unparsed(Option<Any>);

impl Input for Unparsed {
    const BODY: bool = true;
    const RAW: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Unparsed(Any::parse(String::from_utf8_lossy(given.raw).as_bytes())))
    }
}

/// `sendMessageSchema`, parsed.
struct Sent<'a> {
    recipient: &'a str,
    content: Option<&'a str>,
    gif_url: Option<String>,
    gif_alt: Option<&'a str>,
    images: Vec<&'a str>,
    alts: Option<Vec<&'a str>>,
}

/// What Zod 4 says of a value of the wrong kind.
fn expected(kind: &str, got: Option<&Any>) -> String {
    let got = match got {
        None => "undefined",
        Some(Any::Null) => "null",
        Some(Any::Bool(_)) => "boolean",
        Some(Any::Number(n)) if n.is_infinite() => "Infinity",
        Some(Any::Number(_)) => "number",
        Some(Any::String(_)) => "string",
        Some(value) if value.as_array().is_some() => "array",
        Some(_) => "object",
    };
    format!("Invalid input: expected {kind}, received {got}")
}

fn string(value: Option<&Any>) -> Result<&str, String> {
    value.and_then(Any::as_str).ok_or_else(|| expected("string", value))
}

fn too_long(most: usize) -> String {
    format!("Too big: expected string to have <={most} characters")
}

/// An array of at most four texts, each read by `one`. Too many is said before what is wrong with one of them.
fn texts<'a>(value: &'a Any, one: impl Fn(&'a str) -> Result<&'a str, String>) -> Result<Vec<&'a str>, String> {
    let items = value.as_array().ok_or_else(|| expected("array", Some(value)))?;
    if items.len() > 4 {
        return Err("Too big: expected array to have <=4 items".to_owned());
    }
    items.iter().map(|item| string(Some(item)).and_then(&one)).collect()
}

/// `gifUrlSchema`: what is stored of it is trimmed, without tabs and line breaks.
fn gif_url(value: &str) -> Result<String, String> {
    let address: String = js::trim(value).chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    let parsed = url::Url::parse(&address).map_err(|_| "Must be a valid URL".to_owned())?;
    let host = parsed.host_str().unwrap_or_default();
    let path = parsed.path().to_ascii_lowercase();
    let is_picture = [".gif", ".png", ".jpg", ".jpeg", ".webp", ".avif"].iter().any(|end| path.ends_with(end));
    if host.ends_with("tenor.com") || host.ends_with("giphy.com") || is_picture {
        Ok(address)
    } else {
        Err("Must be a Tenor/Giphy link or a direct image URL".to_owned())
    }
}

/// The first issue of the schema, in the order of its fields.
fn parse<'a>(body: &'a Any, cdn: &str) -> Result<Sent<'a>, String> {
    if body.as_object().is_none() {
        return Err(expected("object", Some(body)));
    }
    let recipient = string(body.get("recipientId"))?;
    if recipient.is_empty() {
        return Err("Too small: expected string to have >=1 characters".to_owned());
    }
    let content = body.get("content").map(|value| string(Some(value))).transpose()?;
    if content.is_some_and(|content| js::points(content) > 2000) {
        return Err(too_long(2000));
    }
    let gif_url = body.get("gifUrl").map(|value| string(Some(value)).and_then(gif_url)).transpose()?;
    let described = |alt: &'a str| {
        if js::points(alt) > 1000 { Err("A description must be at most 1000 characters".to_owned()) } else { Ok(alt) }
    };
    let gif_alt = body.get("gifAlt").map(|value| string(Some(value)).and_then(described)).transpose()?;
    let image = |address: &'a str| match keys::feed_image_filename(cdn, address) {
        Some(_) => Ok(address),
        None => Err("Invalid image reference".to_owned()),
    };
    let images = body.get("imageUrls").map(|value| texts(value, image)).transpose()?.unwrap_or_default();
    let alts = body.get("imageAlts").map(|value| texts(value, described)).transpose()?;
    if alts.as_ref().is_some_and(|alts| alts.len() != images.len()) {
        return Err("Provide exactly one description per image".to_owned());
    }
    Ok(Sent { recipient, content, gif_url, gif_alt, images, alts })
}

/// `normalizeGifAlt`: one line of plain text, or nothing.
fn gif_alt(gif: Option<&str>, alt: Option<&str>) -> Option<String> {
    let (Some(_), Some(alt)) = (gif.filter(|gif| !gif.is_empty()), alt) else { return None };
    let plain: String =
        alt.chars().map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c }).collect();
    let line = plain.split(js::is_space).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let cut = js::stored(&line, 1000);
    Some(js::trim(&cut).to_owned()).filter(|alt| !alt.is_empty())
}

/// `computeAttachFlags`: media, and a link in the text.
fn attach_flags(content: &str, media: bool) -> i32 {
    let lower = content.to_ascii_lowercase();
    let linked = ["http://", "https://"].iter().any(|scheme| {
        lower.match_indices(scheme).any(|(at, _)| {
            let next = lower[at + scheme.len()..].chars().next();
            next.is_some_and(|c| !js::is_space(c) && !"<>\"'`".contains(c))
        })
    });
    i32::from(media) | if linked { 2 } else { 0 }
}

fn expiry(disappear_after: Option<i32>, now: At) -> Option<At> {
    disappear_after.filter(|seconds| *seconds > 0).map(|seconds| now.plus(i64::from(seconds) * 1000))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    conversation_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<Message>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    conversation_id: String,
    content: String,
    sender_id: String,
    read: bool,
    created_at: At,
    gif_url: Option<String>,
    /// Not there in a request's.
    #[serde(skip_serializing_if = "Option::is_none")]
    gif_alt: Option<Option<String>>,
    image_urls: Vec<String>,
    image_alts: Vec<String>,
    reactions: [(); 0],
    expires_at: Option<At>,
}

#[derive(Serialize)]
struct NewMessage<'a> {
    r#type: &'static str,
    message: &'a Message,
}

fn refused(status: u16, code: &str, text: &str) -> Result<Reply, Fail> {
    Ok(Reply::code(status, code, text))
}

/// `requestRefusal`: a draft that lost a race answers as the gate would have.
fn draft_refused(reason: &str) -> Result<Reply, Fail> {
    match reason {
        "NONE" => refused(403, "MESSAGE_NOT_ACCEPTING", "This user is not accepting messages."),
        "FOLLOWERS" => refused(403, "MESSAGE_FOLLOWS_ONLY", "This user only accepts messages from people they follow."),
        "cap" => Ok(Reply::error(429, CAP)),
        _ => Ok(Reply::error(403, PENDING)),
    }
}

/// `gateFailure` of the send path, which has no codes.
fn send_refused(reason: &str) -> Reply {
    match reason {
        "NONE" => Reply::error(403, "This user is no longer accepting messages."),
        "FOLLOWERS" => Reply::error(403, "This user only accepts messages from people they follow."),
        "cap" => Reply::error(429, CAP),
        "incoming" => Reply::error(403, INCOMING),
        _ => Reply::error(403, PENDING),
    }
}

/// `upsertDm`.
async fn make(app: &App, key: &str, one: &str, two: &str) -> Result<Dm, Fail> {
    if let Some(dm) = find(app, r#"c."dmKey""#, key).await? {
        return Ok(dm);
    }
    let tx = app.db.begin().await?;
    let chat = id::cuid();
    let sql = r#"insert into chat (id, kind, "dmKey") values ($1, 'dm', $2) on conflict ("dmKey") do nothing
        returning 1"#;
    if !tx.all("chat.createDm", sql, &[&chat, &key]).await?.is_empty() {
        let sql = r#"insert into chat_member (id, "chatId", "userId", slot) values ($1, $2, $3, 1), ($4, $2, $5, 2)"#;
        tx.all("chatMember.createDm", sql, &[&id::cuid(), &chat, &one, &id::cuid(), &two]).await?;
    }
    tx.commit().await?;
    find(app, r#"c."dmKey""#, key).await?.ok_or_else(|| Fail::broke("DM upsert lost a race and found no row"))
}

/// What `openRequest` came to.
enum Opened {
    Draft,
    Sent(Box<Message>),
    Refused(&'static str),
}

/// `openRequest`: under the sender's lock, so that two sends cannot both pass the cap. With `message` its one text is
/// written in the same transaction, without it the chat is only a draft.
async fn open(app: &App, sender: &str, dm: &Dm, privacy: &'static str, message: Option<&str>) -> Result<Opened, Fail> {
    let now = At::now();
    let chat = dm.id.as_str();
    let tx = app.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("advisory.lock", lock, &[&format!("dm-request:{sender}")]).await?;
    let sql = r#"select "senderId", status, "decidedAt" from message_request where "chatId" = $1"#;
    let found = tx.all("messageRequest.ofChat", sql, &[&chat]).await?;
    let exists = !found.is_empty();
    if let Some(row) = found.first() {
        let (by, status): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        if by != sender {
            return Ok(Opened::Refused(privacy));
        }
        if status == "pending" {
            return Ok(Opened::Refused("pending"));
        }
        let cooling = row.try_get::<_, Option<At>>(2)?.is_some_and(|at| now.0 - at.0 < 30 * DAY);
        if status == "accepted" || (status == "declined" && cooling) {
            return Ok(Opened::Refused(privacy));
        }
    } else {
        let sql = r#"select 1 from chat_message where "chatId" = $1 limit 1"#;
        if !tx.all("chatMessage.any", sql, &[&chat]).await?.is_empty() {
            return Ok(Opened::Refused(privacy));
        }
    }
    let create = async |status: &str| -> Result<bool, Fail> {
        let sql = r#"select "userId" from chat_member where "chatId" = $1 and "userId" <> $2 limit 1"#;
        let other = tx.all("chatMember.other", sql, &[&chat, &sender]).await?;
        let Some(other) = other.first() else { return Ok(false) };
        let recipient: String = other.try_get(0)?;
        let sql = r#"insert into message_request (id, "chatId", "senderId", "recipientId", status, "createdAt")
            values ($1, $2, $3, $4, $5, $6)"#;
        tx.all("messageRequest.create", sql, &[&id::cuid(), &chat, &sender, &recipient, &status, &now]).await?;
        Ok(true)
    };
    let Some(content) = message else {
        if !exists {
            if !create("draft").await? {
                return Ok(Opened::Refused(privacy));
            }
            tx.commit().await?;
        }
        return Ok(Opened::Draft);
    };
    let sql = r#"select count(*) from message_request
        where "senderId" = $1 and status <> 'draft' and "createdAt" >= $2 and "chatId" <> $3"#;
    let sent = tx.all("messageRequest.sentElsewhere", sql, &[&sender, &now.plus(-DAY), &chat]).await?;
    let sent: i64 = sent.first().ok_or_else(|| Fail::broke("nothing was counted"))?.try_get(0)?;
    if sent >= 20 {
        return Ok(Opened::Refused("cap"));
    }
    if exists {
        let sql = r#"update message_request set status = 'pending', "createdAt" = $2, "decidedAt" = null
            where "chatId" = $1 returning 1"#;
        tx.must("messageRequest.reopen", sql, &[&chat, &now]).await?;
    } else if !create("pending").await? {
        return Ok(Opened::Refused(privacy));
    }
    let message_id = id::cuid();
    let expires = expiry(dm.disappear_after, now);
    let sql = r#"insert into chat_message (id, "chatId", "senderId", content, read, "expiresAt", "attachFlags")
        values ($1, $2, $3, $4, true, $5, $6) returning "createdAt""#;
    let flags = attach_flags(content, false);
    let row = tx.all("chatMessage.request", sql, &[&message_id, &chat, &sender, &content, &expires, &flags]).await?;
    let created_at = row.first().ok_or_else(|| Fail::broke("no message"))?.try_get(0)?;
    let sql = r#"update chat set "lastMessageAt" = $2 where id = $1 returning 1"#;
    tx.must("chat.bump", sql, &[&chat, &At::now()]).await?;
    tx.commit().await?;
    Ok(Opened::Sent(Box::new(Message {
        id: message_id,
        conversation_id: chat.to_owned(),
        content: content.to_owned(),
        sender_id: sender.to_owned(),
        read: false,
        created_at,
        gif_url: None,
        gif_alt: None,
        image_urls: Vec::new(),
        image_alts: Vec::new(),
        reactions: [],
        expires_at: expires,
    })))
}

async fn start(ctx: Ctx, Unparsed(body): Unparsed) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    restrictions::check(&ctx, me, "message").await?;
    let body = body.ok_or_else(|| Fail::broke("the body is no JSON"))?;
    let sent = match parse(&body, &ctx.build.cdn) {
        Ok(sent) => sent,
        Err(why) => return Ok(Reply::error(400, &why)),
    };
    let recipient = sent.recipient;
    if recipient == me {
        return refused(400, "MESSAGE_SELF", "Cannot message yourself");
    }
    if sent.images.iter().any(|address| !keys::owns_feed_image(&ctx.build.cdn, address, me)) {
        return refused(400, "MESSAGE_IMAGE_INVALID", "Invalid image reference");
    }
    let undescribed = (0..sent.images.len())
        .any(|i| sent.alts.as_ref().and_then(|alts| alts.get(i)).is_none_or(|alt| js::trim(alt).is_empty()));
    if undescribed {
        let sql = r#"select "requireAltText" from "user" where id = $1"#;
        let row = ctx.db.one("user.requireAltText", sql, &[&me]).await?;
        if row.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
            #[derive(Serialize)]
            struct Required {
                error: &'static str,
                code: &'static str,
            }
            let body = Required {
                error: "Add a description to every image (you have \"Require alt text\" turned on)",
                code: "alt-text-required",
            };
            return Ok(Reply::json(&body)?.status(http::StatusCode::UNPROCESSABLE_ENTITY));
        }
    }
    let has_gif = sent.gif_url.as_deref().is_some_and(|url| !url.is_empty());
    let has_media = has_gif || !sent.images.is_empty();
    let has_words = sent.content.is_some_and(|content| !content.is_empty());
    let sql = r#"select 1 from "user" where id = $1"#;
    if ctx.db.one("user.exists", sql, &[&recipient]).await?.is_none() {
        return refused(404, "MESSAGE_USER_NOT_FOUND", "User not found");
    }
    let sql = r#"select 1 from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    if ctx.db.one("userBlock.pair", sql, &[&me, &recipient]).await?.is_some() {
        return refused(403, "MESSAGE_NO_LONGER_ALLOWED", "You can no longer message this person");
    }
    let (one, two) = pair(me, recipient);
    let key = format!("{one}:{two}");
    // Nothing is made for a sender the gate refuses.
    let existing = find(&ctx, r#"c."dmKey""#, &key).await?;
    let decision = gate(&ctx, me, recipient, existing.as_ref().and_then(|dm| dm.request.as_ref())).await?;
    if let Gate::Refused(reason) = decision {
        return match reason {
            "NONE" | "FOLLOWERS" | "cap" => draft_refused(reason),
            "incoming" => Ok(Reply::error(403, INCOMING)),
            _ => Ok(Reply::error(403, PENDING)),
        };
    }
    // The request on the chat as it was before: a new chat has none.
    let was_draft = existing.as_ref().and_then(|dm| dm.request.as_ref()).is_some_and(|r| r.status == "draft");
    let dm = match existing {
        Some(dm) => dm,
        None => make(&ctx, &key, one, two).await?,
    };

    if let Gate::Ask(privacy) = decision {
        if !has_words && !has_media {
            return match open(&ctx, me, &dm, privacy, None).await? {
                Opened::Refused(reason) => draft_refused(reason),
                _ => Reply::json(&Started { conversation_id: dm.id.clone(), message: None }),
            };
        }
        let content = sent.content.unwrap_or_default();
        if has_media {
            return Ok(Reply::error(400, "A message request can only contain text."));
        }
        if js::trim(content).is_empty() {
            return Ok(Reply::error(400, "Empty message"));
        }
        return match open(&ctx, me, &dm, privacy, Some(content)).await? {
            Opened::Sent(message) => Reply::json(&Started { conversation_id: dm.id.clone(), message: Some(*message) }),
            Opened::Refused(reason) => Ok(send_refused(reason)),
            Opened::Draft => Err(Fail::broke("message request was opened without its message")),
        };
    }

    if was_draft {
        let sql = r#"delete from message_request where "chatId" = $1 and status = 'draft'"#;
        ctx.db.all("messageRequest.dropDraft", sql, &[&dm.id]).await?;
    }
    if !has_words && !has_media {
        return Reply::json(&Started { conversation_id: dm.id.clone(), message: None });
    }
    let content = sent.content.unwrap_or_default();
    let images: Vec<String> = sent.images.iter().map(|url| (*url).to_owned()).collect();
    let alts: Vec<String> = sent.alts.iter().flatten().map(|alt| (*alt).to_owned()).collect();
    let alts = chats::image_alts(images.len(), &alts);
    let alt = gif_alt(sent.gif_url.as_deref(), sent.gif_alt);
    let now = At::now();
    let expires = expiry(dm.disappear_after, now);
    let flags = attach_flags(content, has_media);
    let message_id = id::cuid();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into chat_message
            (id, "chatId", "senderId", content, "gifUrl", "gifAlt", "imageUrls", "imageAlts", "expiresAt", "attachFlags")
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) returning read, "createdAt""#;
    let row = tx
        .all(
            "chatMessage.create",
            sql,
            &[&message_id, &dm.id, &me, &content, &sent.gif_url, &alt, &images, &alts, &expires, &flags],
        )
        .await?;
    let row = row.first().ok_or_else(|| Fail::broke("no message"))?;
    let (read, created_at): (bool, At) = (row.try_get(0)?, row.try_get(1)?);
    let sql = r#"update chat set "lastMessageAt" = $2 where id = $1 returning 1"#;
    tx.must("chat.bump", sql, &[&dm.id, &At::now()]).await?;
    tx.commit().await?;
    let message = Message {
        id: message_id,
        conversation_id: dm.id.clone(),
        content: content.to_owned(),
        sender_id: me.to_owned(),
        read,
        created_at,
        gif_url: sent.gif_url,
        gif_alt: Some(alt),
        image_urls: images,
        image_alts: alts,
        reactions: [],
        expires_at: expires,
    };
    count_unread(&ctx, recipient).await;
    tell(&ctx, recipient, &NewMessage { r#type: "new-message", message: &message }).await;
    Reply::json(&Started { conversation_id: dm.id.clone(), message: Some(message) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_issue_is_zods() {
        let said = |body: &str| {
            let body = Any::parse(body.as_bytes()).unwrap_or(Any::Null);
            parse(&body, "").err().unwrap_or_default()
        };
        assert_eq!(said("[]"), "Invalid input: expected object, received array");
        assert_eq!(said("{}"), "Invalid input: expected string, received undefined");
        assert_eq!(said(r#"{"recipientId":"a","imageUrls":[1,1,1,1,1]}"#), "Too big: expected array to have <=4 items");
        assert_eq!(said(r#"{"recipientId":"a","gifUrl":"nope"}"#), "Must be a valid URL");
        assert_eq!(said(r#"{"recipientId":"a","imageAlts":["x"]}"#), "Provide exactly one description per image");
        assert_eq!(said(r#"{"recipientId":"a","gifUrl":" https://media.giphy.com/a\n "}"#), "");
    }

    #[test]
    fn a_link_is_flagged() {
        assert_eq!(attach_flags("see HTTPS://x", false), 2);
        assert_eq!(attach_flags("https:// x", true), 1);
        assert_eq!(gif_alt(Some("g"), Some(" a\n\u{7}b ")), Some("a b".to_owned()));
        assert_eq!(gif_alt(None, Some("a")), None);
    }
}
