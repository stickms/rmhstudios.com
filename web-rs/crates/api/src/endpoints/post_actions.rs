//! What a member does with a post that is there: silences its thread, pins it to their profile or pins a reply under
//! it, ends or lengthens its poll, reads what quotes it (`lib/feed/conversation-controls.server.ts`,
//! `profile-pins.server.ts`, `poll-lifecycle.server.ts`, `quotes.server.ts`).

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::cursor::Cursor;
use crate::db::{Sql, Tx, Upsert};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::{READ, WRITE};
use crate::posts::{self, Card};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of, text};
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id/mute", mute).limit(READ),
        endpoint(Method::PUT, "/api/rmharks/$id/mute", set_mute).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmharks/$id/mute", clear_mute).limit(WRITE),
        endpoint(Method::GET, "/api/rmharks/$id/pin", pin_state).limit(READ),
        endpoint(Method::POST, "/api/rmharks/$id/pin", toggle_pin).limit(WRITE),
        endpoint(Method::POST, "/api/rmharks/$id/pin/move", move_pin).limit(WRITE),
        endpoint(Method::PUT, "/api/rmharks/$id/pin-reply", pin_reply).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmharks/$id/pin-reply", unpin_reply).limit(WRITE),
        endpoint(Method::POST, "/api/rmharks/$id/poll/end", end_poll).limit(WRITE),
        endpoint(Method::POST, "/api/rmharks/$id/poll/extend", extend_poll).limit(WRITE),
        endpoint(Method::GET, "/api/rmharks/$id/quotes", quotes).for_whom(Who::Anybody).limit(READ),
    ]
}

fn own<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

fn post_not_found() -> Fail {
    Reply::code(404, "POST_NOT_FOUND", "Post not found").into()
}

/// The thread's first post, if the member may read the one they named (`visibleConversationRoot`).
async fn visible_root(ctx: &Ctx) -> Result<Option<String>, Fail> {
    let me = &ctx.me()?.id;
    let mut sql = Sql::new(r#"select coalesce(p."threadRootId", p.id) from rmheet p where p.id = "#);
    let id = sql.arg(ctx.param("id").to_owned());
    sql.push(&id);
    visible::posts(ctx, &mut sql, "p", Some(me), false).await?;
    Ok(sql.one(&ctx.db, "rmheet.conversationRoot").await?.map(|row| row.try_get(0)).transpose()?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MuteState {
    mode: &'static str,
    mute_until: Option<At>,
    indefinite: bool,
}

/// `Date.UTC(3000, 0, 1)`: a mute until then or later has no end.
const NO_END: At = At(32_503_680_000_000);
/// `9999-12-31T00:00:00.000Z`.
const FOREVER: At = At(253_402_214_400_000);

fn mute_state(until: Option<At>, mentions_only: bool) -> MuteState {
    let until = until.filter(|until| *until > At::now());
    let mode = match until {
        Some(_) => "none",
        None if mentions_only => "mentions",
        None => "all",
    };
    let indefinite = until.is_some_and(|until| until >= NO_END);
    MuteState { mode, mute_until: until.filter(|_| !indefinite), indefinite }
}

async fn mute(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let Some(root) = visible_root(&ctx).await? else { return Err(post_not_found()) };
    let sql = r#"select "muteUntil", "mentionsOnly" from conversation_pref where "userId" = $1 and "scopeKey" = $2"#;
    let scope = format!("post:{root}");
    let (until, only) = match ctx.db.one("conversationPref.ofThread", sql, &[&ctx.me()?.id, &scope]).await? {
        // A key that is none has nothing kept under it.
        Some(row) if crate::chats::is_scope_key(&scope) => (row.try_get(0)?, row.try_get(1)?),
        _ => (None, false),
    };
    own(&mute_state(until, only))
}

struct Choice(&'static str);

impl Input for Choice {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Choice(object(given.body)?.must("choice", one_of(&["mentions", "24h", "7d", "forever"]))?))
    }
}

async fn set_mute(ctx: Ctx, Choice(choice): Choice) -> Result<Json<MuteState>, Fail> {
    let Some(root) = visible_root(&ctx).await? else { return Err(post_not_found()) };
    let (until, only) = match choice {
        "mentions" => (None, true),
        "forever" => (Some(FOREVER), false),
        "24h" => (Some(At::now().plus(DAY)), false),
        _ => (Some(At::now().plus(7 * DAY)), false),
    };
    let mut row = Upsert::new();
    row.new_only("userId", ctx.me()?.id.clone())
        .new_only("scopeKey", format!("post:{root}"))
        .set("muteUntil", until)
        .set("mentionsOnly", only)
        .set("updatedAt", At::now());
    let key = r#""userId", "scopeKey""#;
    let returning = r#""muteUntil", "mentionsOnly""#;
    let row = row.run(&ctx.db, "conversationPref.muteThread", "conversation_pref", key, returning).await?;
    Ok(Json(mute_state(row.try_get(0)?, row.try_get(1)?)))
}

/// Silence can be ended on a post that cannot be read any more.
async fn clear_mute(ctx: Ctx, (): ()) -> Result<Json<MuteState>, Fail> {
    let sql = r#"select coalesce("threadRootId", id) from rmheet where id = $1"#;
    let Some(row) = ctx.db.one("rmheet.root", sql, &[&ctx.param("id")]).await? else { return Err(post_not_found()) };
    let scope = format!("post:{}", row.try_get::<_, &str>(0)?);
    let sql = r#"delete from conversation_pref where "userId" = $1 and "scopeKey" = $2 returning "userId""#;
    ctx.db.all("conversationPref.unmuteThread", sql, &[&ctx.me()?.id, &scope]).await?;
    Ok(Json(MuteState { mode: "all", mute_until: None, indefinite: false }))
}

/// `PIN_LIMIT`.
const MOST_PINS: usize = 3;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PinState {
    pinned: bool,
    pinned_order: Option<usize>,
    pinned_count: usize,
    limit: usize,
}

#[derive(Serialize)]
struct Pinned {
    success: bool,
    #[serde(flatten)]
    state: PinState,
}

fn refused(status: u16, error: &str) -> Fail {
    Reply::error(status, error).into()
}

/// The pins of a profile, oldest first.
type Pins = Vec<(String, At)>;

fn state(pins: &[(String, At)], post: &str) -> PinState {
    let mut sorted: Vec<&(String, At)> = pins.iter().collect();
    sorted.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let order = sorted.iter().position(|(id, _)| id == post).map(|at| at + 1);
    PinState { pinned: order.is_some(), pinned_order: order, pinned_count: pins.len(), limit: MOST_PINS }
}

const OWN_POST: &str = r#"select "userId", "deletedAt", "communityId" from rmheet where id = $1"#;
const LIVE_PINS: &str = r#"select id, "pinnedAt" from rmheet where "userId" = $1 and "pinnedAt" is not null
    and "deletedAt" is null and ("expiresAt" is null or "expiresAt" > $2) order by "pinnedAt", id"#;

/// Whether the post is in a community, if it is the member's own and there.
fn own_post(row: Option<Row>, me: &str) -> Result<bool, Fail> {
    let Some(row) = row else { return Err(refused(404, "Post not found")) };
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        return Err(refused(404, "Post not found"));
    }
    if row.try_get::<_, &str>(0)? != me {
        return Err(refused(403, "You can only pin your own posts"));
    }
    Ok(row.try_get::<_, Option<String>>(2)?.is_some())
}

fn pins(rows: &[Row]) -> Result<Pins, Fail> {
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

async fn pin_state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, post) = (&ctx.me()?.id, ctx.param("id"));
    own_post(ctx.db.one("rmheet.ownPin", OWN_POST, &[&post]).await?, me)?;
    let rows = ctx.db.all("rmheet.pins", LIVE_PINS, &[me, &At::now()]).await?;
    own(&state(&pins(&rows)?, post))
}

/// The pins of the member, held still until the transaction ends, after the post was found to be theirs.
async fn locked_pins(ctx: &Ctx, now: At) -> Result<(Tx, bool, Pins), Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("rmheet.lockPins", lock, &[&format!("profile-pins:{me}")]).await?;
    let in_community = own_post(tx.one("rmheet.ownPin", OWN_POST, &[&ctx.param("id")]).await?, me)?;
    let held = pins(&tx.all("rmheet.pins", LIVE_PINS, &[me, &now]).await?)?;
    Ok((tx, in_community, held))
}

const SET_PIN: &str = r#"update rmheet set "pinnedAt" = $2, "updatedAt" = $3 where id = $1 returning id"#;

async fn toggle_pin(ctx: Ctx, (): ()) -> Result<Json<Pinned>, Fail> {
    let (post, now) = (ctx.param("id").to_owned(), At::now());
    let (tx, in_community, mut held) = locked_pins(&ctx, now).await?;
    if held.iter().any(|(id, _)| *id == post) {
        tx.must("rmheet.unpin", SET_PIN, &[&post, &None::<At>, &now]).await?;
        held.retain(|(id, _)| *id != post);
    } else {
        // A community's posts are pinned by its moderators, not on a member's profile.
        if in_community {
            return Err(refused(400, "Only your own top-level posts can be pinned to your profile"));
        }
        if held.len() >= MOST_PINS {
            return Err(refused(409, "You can pin up to 3 posts. Unpin one first."));
        }
        // After every other, even if two are pinned within a millisecond.
        let at = held.iter().map(|(_, at)| at.plus(1)).fold(now, Ord::max);
        tx.must("rmheet.pin", SET_PIN, &[&post, &at, &now]).await?;
        held.push((post.clone(), at));
    }
    tx.commit().await?;
    Ok(Json(Pinned { success: true, state: state(&held, &post) }))
}

struct Direction(bool);

impl Input for Direction {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Direction(object(given.body)?.must("direction", one_of(&["up", "down"]))? == "up"))
    }
}

async fn move_pin(ctx: Ctx, Direction(up): Direction) -> Result<Json<Pinned>, Fail> {
    let (post, now) = (ctx.param("id").to_owned(), At::now());
    let (tx, _, mut held) = locked_pins(&ctx, now).await?;
    held.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    let Some(at) = held.iter().position(|(id, _)| *id == post) else {
        return Err(refused(409, "This post is not pinned"));
    };
    let other = if up { at.checked_sub(1) } else { Some(at + 1).filter(|other| *other < held.len()) };
    let Some(other) = other else { return Err(refused(409, "This post cannot move further")) };
    // The two trade their moments.
    let (mine, theirs) = (held[at].1, held[other].1);
    (held[at].1, held[other].1) = (theirs, mine);
    for place in [at, other] {
        tx.must("rmheet.movePin", SET_PIN, &[&held[place].0, &held[place].1, &now]).await?;
    }
    tx.commit().await?;
    Ok(Json(Pinned { success: true, state: state(&held, &post) }))
}

struct Comment(String);

impl Input for Comment {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Comment(object(given.body)?.must("commentId", text(1..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PinnedReply {
    pinned_reply_id: Option<String>,
}

/// The post, if it is there and the member wrote it.
async fn authored(ctx: &Ctx, verb: &str) -> Result<(), Fail> {
    let sql = r#"select "userId", "deletedAt" from rmheet where id = $1"#;
    let row = ctx.db.one("rmheet.author", sql, &[&ctx.param("id")]).await?;
    let Some(row) = row else { return Err(refused(404, "Post not found")) };
    if row.try_get::<_, Option<At>>(1)?.is_some() {
        return Err(refused(404, "Post not found"));
    }
    if row.try_get::<_, &str>(0)? != ctx.me()?.id {
        return Err(refused(403, &format!("Only the post author can {verb} a reply")));
    }
    Ok(())
}

const SET_PINNED_REPLY: &str =
    r#"update rmheet set "pinnedCommentId" = $2, "updatedAt" = $3 where id = $1 returning id"#;

async fn pin_reply(ctx: Ctx, Comment(comment): Comment) -> Result<Json<PinnedReply>, Fail> {
    authored(&ctx, "pin").await?;
    let sql = r#"select "rmheetId", "parentId", "hiddenAt", "deletedAt" from rmheet_comment where id = $1"#;
    let row = ctx.db.one("rmheetComment.pinnable", sql, &[&comment]).await?;
    let Some(row) = row.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|post| post == ctx.param("id"))) else {
        return Err(refused(404, "Reply not found"));
    };
    let (parent, hidden): (Option<String>, Option<At>) = (row.try_get(1)?, row.try_get(2)?);
    if hidden.is_some() || row.try_get::<_, Option<At>>(3)?.is_some() {
        return Err(refused(409, "A hidden or deleted reply cannot be pinned"));
    }
    if parent.is_some_and(|parent| !parent.is_empty()) {
        return Err(refused(422, "Only a direct reply to the post can be pinned"));
    }
    ctx.db.one("rmheet.pinReply", SET_PINNED_REPLY, &[&ctx.param("id"), &comment, &At::now()]).await?;
    Ok(Json(PinnedReply { pinned_reply_id: Some(comment) }))
}

async fn unpin_reply(ctx: Ctx, (): ()) -> Result<Json<PinnedReply>, Fail> {
    authored(&ctx, "unpin").await?;
    ctx.db.one("rmheet.unpinReply", SET_PINNED_REPLY, &[&ctx.param("id"), &None::<String>, &At::now()]).await?;
    Ok(Json(PinnedReply { pinned_reply_id: None }))
}

struct Times {
    closes: Option<At>,
    closed: Option<At>,
    extended: Option<At>,
    created: At,
}

/// A poll runs this many days at most, and is lengthened by one of these.
const MOST_DAYS: i64 = 30;
const EXTENSIONS: [i64; 3] = [1, 3, 7];

impl Times {
    fn read(row: &Row) -> Result<Times, Fail> {
        Ok(Times {
            closes: row.try_get(0)?,
            closed: row.try_get(1)?,
            extended: row.try_get(2)?,
            created: row.try_get(3)?,
        })
    }

    fn end(&self) -> Option<At> {
        self.closed.or(self.closes)
    }

    fn is_ended(&self, now: At) -> bool {
        self.end().is_some_and(|end| end <= now)
    }

    fn extensions(&self, now: At) -> Vec<i64> {
        let Some(closes) = self.closes.filter(|_| !self.is_ended(now)) else { return Vec::new() };
        let latest = self.created.plus(MOST_DAYS * DAY);
        EXTENSIONS.into_iter().filter(|days| closes.plus(days * DAY) <= latest).collect()
    }

    fn view(&self, now: At) -> PollView {
        PollView {
            closes_at: self.end(),
            ended: self.is_ended(now),
            extended: self.extended.is_some(),
            extend_days: self.extensions(now),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PollView {
    closes_at: Option<At>,
    ended: bool,
    extended: bool,
    extend_days: Vec<i64>,
}

fn poll_refused(status: u16, code: &str, error: &str) -> Fail {
    Reply::code(status, code, error).into()
}

fn poll_closed() -> Fail {
    poll_refused(409, "POLL_CLOSED", "This poll has ended")
}

/// The author's own poll, held still until the transaction ends (`lockAuthorsPoll`).
async fn authors_poll(ctx: &Ctx) -> Result<(Tx, String, Times), Fail> {
    let me = &ctx.me()?.id;
    let missing = || poll_refused(404, "NOT_FOUND", "Poll not found");
    let tx = ctx.db.begin().await?;
    let sql = r#"select p."userId", p."deletedAt", l.id from rmheet p left join rmheet_poll l on l."rmheetId" = p.id
        where p.id = $1"#;
    let row = tx.one("rmheet.pollOwner", sql, &[&ctx.param("id")]).await?.ok_or_else(missing)?;
    let poll: Option<String> = row.try_get(2)?;
    let poll = poll.filter(|_| row.try_get::<_, Option<At>>(1).is_ok_and(|at| at.is_none())).ok_or_else(missing)?;
    if row.try_get::<_, &str>(0)? != me {
        return Err(poll_refused(403, "FORBIDDEN", "Only the author can change this poll"));
    }
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("rmheetPoll.lock", lock, &[&format!("poll:{poll}")]).await?;
    let sql = r#"select "closesAt", "closedAt", "extendedAt", "createdAt" from rmheet_poll where id = $1"#;
    let times = Times::read(&tx.one("rmheetPoll.times", sql, &[&poll]).await?.ok_or_else(missing)?)?;
    Ok((tx, poll, times))
}

async fn end_poll(ctx: Ctx, (): ()) -> Result<Json<PollView>, Fail> {
    let now = At::now();
    let (tx, poll, mut times) = authors_poll(&ctx).await?;
    if times.is_ended(now) {
        return Err(poll_closed());
    }
    let sql = r#"update rmheet_poll set "closedAt" = $2 where id = $1 returning id"#;
    tx.must("rmheetPoll.end", sql, &[&poll, &now]).await?;
    tx.commit().await?;
    times.closed = Some(now);
    Ok(Json(times.view(now)))
}

/// `{ days }` and nothing else.
struct Days(i64);

impl Input for Days {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let days = object(given.body)?
            .only(&["days"])?
            .must("days", |value| EXTENSIONS.into_iter().find(|days| value.as_f64() == Some(*days as f64)).ok_or(No))?;
        Ok(Days(days))
    }
}

async fn extend_poll(ctx: Ctx, Days(days): Days) -> Result<Json<PollView>, Fail> {
    let now = At::now();
    let (tx, poll, mut times) = authors_poll(&ctx).await?;
    if times.is_ended(now) {
        return Err(poll_closed());
    }
    let Some(closes) = times.closes else {
        return Err(poll_refused(409, "NOT_TIMED", "This poll has no end to extend"));
    };
    if !times.extensions(now).contains(&days) {
        return Err(poll_refused(409, "TOO_LONG", "A poll can run for 30 days at most"));
    }
    let closes = closes.plus(days * DAY);
    let sql = r#"update rmheet_poll set "closesAt" = $2, "extendedAt" = $3 where id = $1 returning id"#;
    tx.must("rmheetPoll.extend", sql, &[&poll, &closes, &now]).await?;
    tx.commit().await?;
    (times.closes, times.extended) = (Some(closes), Some(now));
    Ok(Json(times.view(now)))
}

struct Page(Option<String>);

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Page(given.query.text("cursor", 0..=200)?.map(str::to_owned)))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quotes {
    items: Vec<QuoteNode>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
struct QuoteNode {
    item: Card,
    quotes: Vec<Card>,
}

const QUOTES: usize = 20;
/// Quotes of a quote that come with it.
const NESTED: usize = 3;

async fn quotes(ctx: Ctx, Page(cursor): Page) -> Result<Reply, Fail> {
    let cursor = Cursor::of(cursor.as_deref())?;
    let viewer = ctx.member().map(|member| member.id.as_str());
    let mut sql = Sql::new(r#"select 1 from rmheet p where p."deletedAt" is null and p.id = "#);
    let id = sql.arg(ctx.param("id").to_owned());
    sql.push(&id);
    // `canViewPost`: who has blocked whom does not come into it here.
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    if sql.one(&ctx.db, "rmheet.quotedPost").await?.is_none() {
        return Err(post_not_found());
    }
    let hidden = visible::hidden(&ctx, viewer).await;
    let found = async |name, ids: Vec<String>, after: Option<Cursor>, most: usize| {
        let hidden = hidden.clone();
        posts::rows(&ctx, name, viewer, async |sql| {
            let ids = sql.arg(ids);
            sql.push(&format!(r#" and p."originalId" = any({ids}) and p."deletedAt" is null"#));
            visible::audience(sql, "p", viewer);
            visible::community(sql, "p", viewer);
            visible::not_by(sql, "p", hidden);
            if let Some(after) = &after {
                after.before(sql, "p");
            }
            let most = sql.arg(most as i64);
            sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {most}"#));
            Ok(())
        })
        .await
    };
    let mut page = found("rmheet.quotes", vec![ctx.param("id").to_owned()], cursor, QUOTES + 1).await?;
    let has_more = page.len() > QUOTES;
    page.truncate(QUOTES);
    let nested = if page.is_empty() {
        Vec::new()
    } else {
        let ids = page.iter().map(|post| post.id.clone()).collect();
        found("rmheet.quotesOfQuotes", ids, None, QUOTES * NESTED).await?
    };
    let next_cursor = page.last().filter(|_| has_more).map(|last| Cursor::write(last.created_at, &last.id));
    let shown = page.len();
    let parents: Vec<Option<String>> = nested.iter().map(|post| post.original_id.clone()).collect();
    let mut all = page;
    all.extend(nested);
    let mut cards = posts::cards(&ctx, &all, viewer).await?;
    // The quoted post is the one the reader is already looking at.
    for card in &mut cards {
        card.original = None;
    }
    let below = cards.split_off(shown.min(cards.len()));
    let mut items: Vec<QuoteNode> = cards.into_iter().map(|item| QuoteNode { item, quotes: Vec::new() }).collect();
    for (card, parent) in below.into_iter().zip(parents) {
        if let Some(node) = items.iter_mut().find(|node| Some(&node.item.id) == parent.as_ref())
            && node.quotes.len() < NESTED
        {
            node.quotes.push(card);
        }
    }
    own(&Quotes { items, next_cursor })
}
