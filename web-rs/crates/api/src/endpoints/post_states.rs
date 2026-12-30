//! What stands beside a post: the member's notices of its conversation, its place among the author's pins, the end of
//! its poll and the take meter (`lib/feed/conversation-controls.server.ts`, `profile-pins.server.ts`,
//! `poll-lifecycle.server.ts`, `take.server.ts`).

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{At, DAY};
use crate::limit::{Limit, READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, object, one_of};
use crate::visible;

const TAKE_VOTE: Limit = Limit::new("take-vote", 30.0, 60_000);

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/rmharks/$id/mute", mute_state).limit(READ),
        endpoint(Method::PUT, "/api/rmharks/$id/mute", set_mute).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmharks/$id/mute", clear_mute).limit(WRITE),
        endpoint(Method::GET, "/api/rmharks/$id/pin", pin_state).limit(READ),
        endpoint(Method::POST, "/api/rmharks/$id/pin", toggle_pin).limit(WRITE),
        endpoint(Method::POST, "/api/rmharks/$id/pin/move", move_pin).limit(WRITE),
        endpoint(Method::POST, "/api/rmharks/$id/poll/end", end_poll).limit(WRITE),
        endpoint(Method::POST, "/api/rmharks/$id/poll/extend", extend_poll).limit(WRITE),
        endpoint(Method::GET, "/api/rmharks/$id/take", take_state).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/rmharks/$id/take", vote_take).limit(TAKE_VOTE),
    ]
}

/// An answer that nobody may keep.
fn unkept<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `pg_advisory_xact_lock`: whoever holds the same key goes first.
async fn lock(tx: &Tx, key: &str) -> Result<(), Fail> {
    tx.all("lockKey", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    Ok(())
}

/* ── Notices of a conversation ──────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Mute {
    mode: &'static str,
    mute_until: Option<At>,
    indefinite: bool,
}

const ALL: Mute = Mute { mode: "all", mute_until: None, indefinite: false };
/// `MUTE_FOREVER`, 9999-12-31, and what is shown as no date: from the year 3000.
const FOREVER: At = At(253_402_214_400_000);
const INDEFINITE_FROM: i64 = 32_503_680_000_000;

/// A row of `muteUntil, mentionsOnly`, or none.
fn state(row: Option<&Row>) -> Result<Mute, Fail> {
    let Some(row) = row else { return Ok(ALL) };
    let (until, mentions): (Option<At>, bool) = (row.try_get(0)?, row.try_get(1)?);
    let muted = until.filter(|until| *until > At::now());
    let mode = match muted {
        Some(_) => "none",
        None if mentions => "mentions",
        None => "all",
    };
    let indefinite = muted.is_some_and(|until| until.0 >= INDEFINITE_FROM);
    Ok(Mute { mode, mute_until: muted.filter(|_| !indefinite), indefinite })
}

fn post_not_found() -> Fail {
    Reply::code(404, "POST_NOT_FOUND", "Post not found").into()
}

/// The thread of a post that the member may read.
async fn root(app: &App, me: &str, post: &str) -> Result<String, Fail> {
    let mut sql = Sql::new(r#"select coalesce(p."threadRootId", p.id) from rmheet p where p.id = "#);
    let post = sql.arg(post.to_owned());
    sql.push(&post);
    visible::posts(app, &mut sql, "p", Some(me), false).await?;
    let Some(row) = sql.one(&app.db, "rmheet.conversation").await? else { return Err(post_not_found()) };
    Ok(row.try_get(0)?)
}

/// `CONVERSATION_SCOPE_KEY` of a post: one that is no key is not looked up.
fn is_key(root: &str) -> bool {
    (1..=60).contains(&root.len()) && root.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

async fn mute_state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let root = root(&ctx, me, ctx.param("id")).await?;
    let row = if is_key(&root) {
        let sql =
            r#"select "muteUntil", "mentionsOnly" from conversation_pref where "userId" = $1 and "scopeKey" = $2"#;
        let key = format!("post:{root}");
        let args: [&dyn Arg; 2] = [me, &key];
        ctx.db.one("conversationPref.one", sql, &args).await?
    } else {
        None
    };
    unkept(&state(row.as_ref())?)
}

struct Choice(&'static str);

impl Input for Choice {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let choice = object(given.body)?.must("choice", one_of(&["mentions", "24h", "7d", "forever"]))?;
        Ok(Choice(choice))
    }
}

async fn set_mute(ctx: Ctx, choice: Choice) -> Result<Json<Mute>, Fail> {
    let me = &ctx.me()?.id;
    let root = root(&ctx, me, ctx.param("id")).await?;
    let now = At::now();
    let (until, mentions) = match choice.0 {
        "mentions" => (None, true),
        "forever" => (Some(FOREVER), false),
        "24h" => (Some(now.plus(DAY)), false),
        _ => (Some(now.plus(7 * DAY)), false),
    };
    let sql = r#"insert into conversation_pref ("userId", "scopeKey", "muteUntil", "mentionsOnly", "updatedAt")
        values ($1, $2, $3, $4, $5)
        on conflict ("userId", "scopeKey") do update set "muteUntil" = excluded."muteUntil",
            "mentionsOnly" = excluded."mentionsOnly", "updatedAt" = excluded."updatedAt"
        returning "muteUntil", "mentionsOnly""#;
    let key = format!("post:{root}");
    let args: [&dyn Arg; 5] = [me, &key, &until, &mentions, &now];
    let row = ctx.db.one("conversationPref.set", sql, &args).await?;
    Ok(Json(state(row.as_ref())?))
}

/// Unmuting is open for a conversation that can no longer be read.
async fn clear_mute(ctx: Ctx, (): ()) -> Result<Json<Mute>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select coalesce("threadRootId", id) from rmheet where id = $1"#;
    let Some(row) = ctx.db.one("rmheet.root", sql, &[&ctx.param("id")]).await? else { return Err(post_not_found()) };
    let key = format!("post:{}", row.try_get::<_, String>(0)?);
    let sql = r#"delete from conversation_pref where "userId" = $1 and "scopeKey" = $2"#;
    let args: [&dyn Arg; 2] = [me, &key];
    ctx.db.all("conversationPref.clear", sql, &args).await?;
    Ok(Json(ALL))
}

/* ── Pins on a profile ──────────────────────────────────────────────────── */

const PIN_LIMIT: usize = 3;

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

type Slot = (String, At);

fn standing(pins: &[Slot], post: &str) -> PinState {
    let mut sorted: Vec<&Slot> = pins.iter().collect();
    sorted.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.0.cmp(&b.0)));
    let order = sorted.iter().position(|(id, _)| id == post).map(|at| at + 1);
    PinState { pinned: order.is_some(), pinned_order: order, pinned_count: pins.len(), limit: PIN_LIMIT }
}

const OWN: &str = r#"select "userId", "deletedAt", "communityId" from rmheet where id = $1"#;
const PINS: &str = r#"select id, "pinnedAt" from rmheet where "userId" = $1 and "pinnedAt" is not null
    and "deletedAt" is null and ("expiresAt" is null or "expiresAt" > $2) order by "pinnedAt", id"#;

/// The post must exist, be the caller's and still be there. Says whether it is in a community.
fn own_live(row: Option<&Row>, me: &str) -> Result<bool, Fail> {
    let found = row.map(|row| {
        Ok::<_, Fail>((
            row.try_get::<_, String>(0)?,
            row.try_get::<_, Option<At>>(1)?,
            row.try_get::<_, Option<String>>(2)?,
        ))
    });
    let Some((author, None, community)) = found.transpose()? else {
        return Err(Reply::error(404, "Post not found").into());
    };
    if author != me {
        return Err(Reply::error(403, "You can only pin your own posts").into());
    }
    Ok(community.is_some_and(|community| !community.is_empty()))
}

fn slots(rows: &[Row]) -> Result<Vec<Slot>, Fail> {
    rows.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect()
}

async fn pin_state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let post = ctx.param("id");
    let row = ctx.db.one("rmheet.pinnable", OWN, &[&post]).await?;
    own_live(row.as_ref(), me)?;
    let now = At::now();
    let args: [&dyn Arg; 2] = [me, &now];
    let pins = slots(&ctx.db.all("rmheet.pins", PINS, &args).await?)?;
    unkept(&standing(&pins, post))
}

/// The post and the member's pins, under the member's lock.
async fn locked_pins(tx: &Tx, me: &str, post: &str, now: At) -> Result<(bool, Vec<Slot>), Fail> {
    lock(tx, &format!("profile-pins:{me}")).await?;
    let community = own_live(tx.one("rmheet.pinnable", OWN, &[&post]).await?.as_ref(), me)?;
    let args: [&dyn Arg; 2] = [&me, &now];
    Ok((community, slots(&tx.all("rmheet.pins", PINS, &args).await?)?))
}

async fn set_pinned_at(tx: &Tx, post: &str, at: Option<At>) -> Result<(), Fail> {
    let sql = r#"update rmheet set "pinnedAt" = $2, "updatedAt" = $3 where id = $1 returning id"#;
    let now = At::now();
    let args: [&dyn Arg; 3] = [&post, &at, &now];
    if tx.all("rmheet.pin", sql, &args).await?.is_empty() {
        return Err(Fail::broke("the post is gone"));
    }
    Ok(())
}

/// Pins the post as the last of the member's pins, or unpins one that is pinned.
async fn toggle_pin(ctx: Ctx, (): ()) -> Result<Json<Pinned>, Fail> {
    let me = &ctx.me()?.id;
    let post = ctx.param("id");
    let tx = ctx.db.begin().await?;
    let now = At::now();
    let (community, mut pins) = locked_pins(&tx, me, post, now).await?;
    if pins.iter().any(|(id, _)| id == post) {
        set_pinned_at(&tx, post, None).await?;
        pins.retain(|(id, _)| id != post);
    } else {
        // A community's posts are pinned by its moderators, not on a member's profile.
        if community {
            let text = "Only your own top-level posts can be pinned to your profile";
            return Err(Reply::error(400, text).into());
        }
        if pins.len() >= PIN_LIMIT {
            let text = format!("You can pin up to {PIN_LIMIT} posts. Unpin one first.");
            return Err(Reply::error(409, &text).into());
        }
        // Now, but never before or at the last pin, whatever the clocks say.
        let at = At(pins.iter().map(|(_, at)| at.0 + 1).fold(now.0, i64::max));
        set_pinned_at(&tx, post, Some(at)).await?;
        pins.push((post.to_owned(), at));
    }
    tx.commit().await?;
    Ok(Json(Pinned { success: true, state: standing(&pins, post) }))
}

struct Move {
    up: bool,
}

impl Input for Move {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let direction = object(given.body)?.must("direction", one_of(&["up", "down"]))?;
        Ok(Move { up: direction == "up" })
    }
}

/// A pinned post and its neighbour take each other's time.
async fn move_pin(ctx: Ctx, asked: Move) -> Result<Json<Pinned>, Fail> {
    let me = &ctx.me()?.id;
    let post = ctx.param("id");
    let tx = ctx.db.begin().await?;
    let (_, mut pins) = locked_pins(&tx, me, post, At::now()).await?;
    pins.sort_by(|a, b| a.1.0.cmp(&b.1.0).then_with(|| a.0.cmp(&b.0)));
    let Some(at) = pins.iter().position(|(id, _)| id == post) else {
        return Err(Reply::error(409, "This post is not pinned").into());
    };
    let other = if asked.up { at.checked_sub(1) } else { Some(at + 1).filter(|other| *other < pins.len()) };
    let Some(other) = other else { return Err(Reply::error(409, "This post cannot move further").into()) };
    let (mine, theirs) = (pins[at].1, pins[other].1);
    pins[at].1 = theirs;
    pins[other].1 = mine;
    set_pinned_at(&tx, post, Some(theirs)).await?;
    set_pinned_at(&tx, &pins[other].0, Some(mine)).await?;
    tx.commit().await?;
    Ok(Json(Pinned { success: true, state: standing(&pins, post) }))
}

/* ── The end of a poll ──────────────────────────────────────────────────── */

const POLL_MAX_DAYS: i64 = 30;

#[derive(Serialize)]
struct Refusal<'a> {
    error: &'a str,
    code: &'a str,
}

/// `PollLifecycleError`, whose codes are its own.
fn refused(status: StatusCode, error: &str, code: &str) -> Fail {
    match Reply::json(&Refusal { error, code }) {
        Ok(reply) => reply.status(status).into(),
        Err(fail) => fail,
    }
}

struct Times {
    id: String,
    closes_at: Option<At>,
    closed_at: Option<At>,
    extended_at: Option<At>,
    created_at: At,
}

const TIMES: &str = r#"id, "closesAt", "closedAt", "extendedAt", "createdAt""#;

impl Times {
    fn read(row: &Row) -> Result<Times, Fail> {
        Ok(Times {
            id: row.try_get(0)?,
            closes_at: row.try_get(1)?,
            closed_at: row.try_get(2)?,
            extended_at: row.try_get(3)?,
            created_at: row.try_get(4)?,
        })
    }

    fn end(&self) -> Option<At> {
        self.closed_at.or(self.closes_at)
    }

    fn is_ended(&self, now: At) -> bool {
        self.end().is_some_and(|end| end <= now)
    }

    /// The extensions still open to the author.
    fn extensions(&self, now: At) -> Vec<i64> {
        let Some(closes) = self.closes_at.filter(|_| !self.is_ended(now)) else { return Vec::new() };
        let latest = self.created_at.plus(POLL_MAX_DAYS * DAY);
        [1, 3, 7].into_iter().filter(|days| closes.plus(days * DAY) <= latest).collect()
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lifecycle {
    closes_at: Option<At>,
    ended: bool,
    extended: bool,
    extend_days: Vec<i64>,
}

impl Lifecycle {
    fn of(poll: &Times, now: At) -> Lifecycle {
        Lifecycle {
            closes_at: poll.end(),
            ended: poll.is_ended(now),
            extended: poll.extended_at.is_some(),
            extend_days: poll.extensions(now),
        }
    }
}

/// The author's own poll on a live post, which is still open, locked and read again.
async fn open_poll(tx: &Tx, me: &str, post: &str, now: At) -> Result<Times, Fail> {
    let sql = r#"select p."userId", p."deletedAt", l.id from rmheet p
        left join rmheet_poll l on l."rmheetId" = p.id where p.id = $1"#;
    let row = tx.one("rmheet.poll", sql, &[&post]).await?;
    let found = row.map(|row| {
        Ok::<_, Fail>((
            row.try_get::<_, String>(0)?,
            row.try_get::<_, Option<At>>(1)?,
            row.try_get::<_, Option<String>>(2)?,
        ))
    });
    let missing = || refused(StatusCode::NOT_FOUND, "Poll not found", "NOT_FOUND");
    let Some((author, None, Some(poll))) = found.transpose()? else { return Err(missing()) };
    if author != me {
        return Err(refused(StatusCode::FORBIDDEN, "Only the author can change this poll", "FORBIDDEN"));
    }
    lock(tx, &format!("poll:{poll}")).await?;
    let sql = format!("select {TIMES} from rmheet_poll where id = $1");
    let Some(row) = tx.one("rmheetPoll.times", &sql, &[&poll]).await? else { return Err(missing()) };
    let poll = Times::read(&row)?;
    if poll.is_ended(now) {
        return Err(refused(StatusCode::CONFLICT, "This poll has ended", "POLL_CLOSED"));
    }
    Ok(poll)
}

async fn end_poll(ctx: Ctx, (): ()) -> Result<Json<Lifecycle>, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let now = At::now();
    let mut poll = open_poll(&tx, me, ctx.param("id"), now).await?;
    let sql = r#"update rmheet_poll set "closedAt" = $2 where id = $1"#;
    let args: [&dyn Arg; 2] = [&poll.id, &now];
    tx.all("rmheetPoll.end", sql, &args).await?;
    tx.commit().await?;
    poll.closed_at = Some(now);
    Ok(Json(Lifecycle::of(&poll, now)))
}

struct Days(i64);

impl Input for Days {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?.only(&["days"])?;
        let days = fields
            .must("days", |value| [1.0, 3.0, 7.0].into_iter().find(|days| value.as_f64() == Some(*days)).ok_or(No))?;
        Ok(Days(days as i64))
    }
}

async fn extend_poll(ctx: Ctx, days: Days) -> Result<Json<Lifecycle>, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    let now = At::now();
    let mut poll = open_poll(&tx, me, ctx.param("id"), now).await?;
    let Some(closes) = poll.closes_at else {
        return Err(refused(StatusCode::CONFLICT, "This poll has no end to extend", "NOT_TIMED"));
    };
    if !poll.extensions(now).contains(&days.0) {
        return Err(refused(StatusCode::CONFLICT, "A poll can run for 30 days at most", "TOO_LONG"));
    }
    let closes = closes.plus(days.0 * DAY);
    let sql = r#"update rmheet_poll set "closesAt" = $2, "extendedAt" = $3 where id = $1"#;
    let args: [&dyn Arg; 3] = [&poll.id, &closes, &now];
    tx.all("rmheetPoll.extend", sql, &args).await?;
    tx.commit().await?;
    poll.closes_at = Some(closes);
    poll.extended_at = Some(now);
    Ok(Json(Lifecycle::of(&poll, now)))
}

/* ── The take meter ─────────────────────────────────────────────────────── */

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Take {
    is_take: bool,
    is_author: bool,
    my_vote: Option<&'static str>,
    /// The split is for the author and for who has voted. Nobody else is sent it.
    counts: Option<Split>,
}

#[derive(Serialize)]
struct Split {
    agree: i32,
    disagree: i32,
}

/// A take that the viewer may see (`canViewPost`, which asks of no block).
async fn take(app: &App, viewer: Option<&str>, post: &str) -> Result<Option<(String, i32, i32)>, Fail> {
    let mut sql =
        Sql::new(r#"select p."userId", p."takeAgreeCount", p."takeDisagreeCount" from rmheet p where p.id = "#);
    let post = sql.arg(post.to_owned());
    sql.push(&format!(r#"{post} and p."deletedAt" is null and p."isTake""#));
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    let row = sql.one(&app.db, "rmheet.take").await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?))).transpose()
}

async fn told(app: &App, viewer: Option<&str>, post: &str, of: (String, i32, i32)) -> Result<Take, Fail> {
    let (author, agree, disagree) = of;
    let my_vote = match viewer {
        Some(viewer) => {
            let sql = r#"select agree from rmheet_take_vote where "rmheetId" = $1 and "userId" = $2"#;
            let args: [&dyn Arg; 2] = [&post, &viewer];
            let row = app.db.one("rmheetTakeVote.own", sql, &args).await?;
            row.map(|row| row.try_get::<_, bool>(0)).transpose()?.map(|agree| if agree { "agree" } else { "disagree" })
        }
        None => None,
    };
    let is_author = viewer == Some(author.as_str());
    let counts = (is_author || my_vote.is_some()).then_some(Split { agree, disagree });
    Ok(Take { is_take: true, is_author, my_vote, counts })
}

fn no_take() -> Fail {
    Reply::error(404, "Take not found").into()
}

async fn take_state(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let post = ctx.param("id");
    let Some(of) = take(&ctx, viewer, post).await? else { return Err(no_take()) };
    unkept(&told(&ctx, viewer, post, of).await?)
}

struct Vote {
    agree: bool,
}

impl Input for Vote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let vote = object(given.body)?.must("vote", one_of(&["agree", "disagree"]))?;
        Ok(Vote { agree: vote == "agree" })
    }
}

/// One vote each, which cannot be changed, and none for the author.
async fn vote_take(ctx: Ctx, vote: Vote) -> Result<Json<Take>, Fail> {
    let me = &ctx.me()?.id;
    let post = ctx.param("id");
    let Some((author, ..)) = take(&ctx, Some(me), post).await? else { return Err(no_take()) };
    if author == *me {
        return Err(Reply::error(403, "You cannot vote on your own take").into());
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into rmheet_take_vote (id, "rmheetId", "userId", agree) values ($1, $2, $3, $4)
        on conflict ("rmheetId", "userId") do nothing returning id"#;
    let row = id::cuid();
    let args: [&dyn Arg; 4] = [&row, &post, me, &vote.agree];
    if !tx.all("rmheetTakeVote.create", sql, &args).await?.is_empty() {
        let column = if vote.agree { "takeAgreeCount" } else { "takeDisagreeCount" };
        let sql = format!(r#"update rmheet set "{column}" = "{column}" + 1, "updatedAt" = $2 where id = $1"#);
        let now = At::now();
        let args: [&dyn Arg; 2] = [&post, &now];
        tx.all("rmheet.countTake", &sql, &args).await?;
    }
    tx.commit().await?;
    let Some(of) = take(&ctx, Some(me), post).await? else { return Err(no_take()) };
    Ok(Json(told(&ctx, Some(me), post, of).await?))
}
