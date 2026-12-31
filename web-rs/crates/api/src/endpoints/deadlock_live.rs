//! The Deadlock tracker's pages and what asks the community API, Steam or a model (`features/deadlock/api`). What is
//! read and shaped is in `deadlock_data`.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use http::{Method, header};
use serde::Serialize;

use crate::ai;
use crate::cache::Lru;
use crate::deadlock_data::advisor::{self, Turn};
use crate::deadlock_data::assets::{IMG_HOSTS, assets, is_allowed_image};
use crate::deadlock_data::briefing;
use crate::deadlock_data::meta::{self, Filters};
use crate::deadlock_data::read;
use crate::deadlock_data::store::{self, Added};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, Json as Any};
use crate::limit::{AI, Limit, READ, WRITE};
use crate::reply::Reply;
use crate::safe_fetch;
use crate::valid::{No, array, integer, object, one_of, text, trimmed};

const fn a_minute(prefix: &'static str, most: f64) -> Limit {
    Limit::new(prefix, most, 60_000)
}

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/deadlock/assets", all_assets).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/deadlock/heroes", heroes)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-meta", 60.0)),
        endpoint(Method::GET, "/api/deadlock/heroes/$heroId", hero)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-hero", 40.0)),
        endpoint(Method::GET, "/api/deadlock/heroes/$heroId/abilities", abilities)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-abilities", 60.0)),
        endpoint(Method::GET, "/api/deadlock/items", items)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-meta", 60.0)),
        endpoint(Method::GET, "/api/deadlock/builds", game_builds)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-builds", 40.0)),
        endpoint(Method::GET, "/api/deadlock/leaderboard", leaderboard)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-leaderboard", 40.0)),
        endpoint(Method::GET, "/api/deadlock/patches", patches)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-meta", 60.0)),
        endpoint(Method::GET, "/api/deadlock/lookup", lookup)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-lookup", 20.0)),
        endpoint(Method::GET, "/api/deadlock/matches/$matchId", one_match)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-match", 30.0)),
        endpoint(Method::GET, "/api/deadlock/players/$accountId", player)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-player", 40.0)),
        endpoint(Method::GET, "/api/deadlock/players/$accountId/matches", player_matches)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-matches", 60.0)),
        endpoint(Method::GET, "/api/deadlock/stack", stack).for_whom(Who::Unasked).limit(READ),
        endpoint(Method::GET, "/api/deadlock/img", picture)
            .for_whom(Who::Unasked)
            .limit(a_minute("deadlock-img", 600.0)),
        endpoint(Method::POST, "/api/deadlock/advisor", advise).limit(AI),
        endpoint(Method::POST, "/api/deadlock/briefing", rewrite_briefing).for_whom(Who::Admin).limit(Limit::new(
            "deadlock-briefing",
            6.0,
            10 * 60_000,
        )),
        endpoint(Method::POST, "/api/deadlock/members", add_member).for_whom(Who::Admin).limit(WRITE),
        endpoint(Method::POST, "/api/deadlock/members/$accountId/sync", sync_member)
            .for_whom(Who::Admin)
            .limit(a_minute("deadlock-sync", 10.0)),
    ]
}

fn not_found() -> Fail {
    Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into()
}

fn unreadable() -> Fail {
    let text = "Enter a Steam profile link, a SteamID64 or an account id.";
    Reply::code(400, "DEADLOCK_ACCOUNT_UNREADABLE", text).into()
}

/// `accountParam`.
fn account(ctx: &Ctx) -> Result<i64, Fail> {
    let raw = ctx.param("accountId");
    Some(raw)
        .filter(|raw| (1..=10).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|raw| raw.parse().ok())
        .filter(|id| (1..=4_294_967_295).contains(id))
        .ok_or_else(unreadable)
}

fn digits(ctx: &Ctx, name: &str, most: usize) -> Result<i64, Fail> {
    let raw = ctx.param(name);
    Some(raw)
        .filter(|raw| (1..=most).contains(&raw.len()) && raw.bytes().all(|b| b.is_ascii_digit()))
        .and_then(|raw| raw.parse().ok())
        .ok_or_else(not_found)
}

fn shown<T: Serialize + ?Sized>(value: &T, keep: &str) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, keep))
}

const TEN_MINUTES: &str = "public, max-age=600";

async fn all_assets(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    shown(&*assets(&ctx.app).await, "public, max-age=3600")
}

struct Meta {
    filters: Filters,
}

fn filters(given: &Given<'_>) -> Result<Filters, Invalid> {
    let rank = given.query.one_of("rank", &["all", "emissary", "oracle", "ascendant"])?;
    let window = given.query.one_of("window", &["patch", "week", "month"])?;
    Ok(Filters { rank: rank.unwrap_or("all").into(), window: window.unwrap_or("patch").into() })
}

impl Input for Meta {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Meta { filters: filters(&given)? })
    }
}

async fn heroes(ctx: Ctx, asked: Meta) -> Result<Reply, Fail> {
    shown(&*meta::hero_board(&ctx.app, &asked.filters).await?, TEN_MINUTES)
}

async fn hero(ctx: Ctx, asked: Meta) -> Result<Reply, Fail> {
    let id = digits(&ctx, "heroId", 6)?;
    let detail = meta::hero_detail(&ctx.app, &asked.filters, id).await?.ok_or_else(not_found)?;
    shown(&detail, TEN_MINUTES)
}

async fn abilities(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = digits(&ctx, "heroId", 6)?;
    let abilities = meta::abilities(&ctx.app, id).await?;
    if abilities.is_empty() {
        return Err(not_found());
    }
    shown(&*abilities, "public, max-age=3600")
}

struct Items {
    filters: Filters,
    hero: Option<i64>,
}

impl Input for Items {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Items { filters: filters(&given)?, hero: given.query.integer("hero", 1..=100_000)? })
    }
}

async fn items(ctx: Ctx, asked: Items) -> Result<Reply, Fail> {
    shown(&*meta::item_board(&ctx.app, &asked.filters, asked.hero).await?, TEN_MINUTES)
}

const LANGUAGES: &[&str] = &[
    "English",
    "German",
    "French",
    "Italian",
    "Korean",
    "SpanishSpain",
    "ChineseSimplified",
    "Russian",
    "Thai",
    "Japanese",
    "PortuguesePortugal",
    "Polish",
    "Czech",
    "Turkish",
    "PortugueseBrazil",
    "Ukrainian",
    "SpanishLatinAmerica",
    "Vietnamese",
    "any",
];

struct Builds {
    hero: Option<i64>,
    sort: &'static str,
    lang: Option<&'static str>,
    search: String,
    start: i64,
}

impl Input for Builds {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        Ok(Builds {
            hero: query.integer("hero", 1..=100_000)?,
            sort: query.one_of("sort", &["weekly", "favorites", "updated"])?.unwrap_or("weekly"),
            lang: query.one_of("lang", LANGUAGES)?.filter(|l| *l != "any"),
            search: query.trimmed("q", 0..=60)?.unwrap_or_default().to_owned(),
            start: query.integer("start", 0..=1_200)?.unwrap_or(0),
        })
    }
}

async fn game_builds(ctx: Ctx, q: Builds) -> Result<Reply, Fail> {
    let page = meta::builds(&ctx.app, q.hero, q.sort, q.lang, &q.search, q.start).await?;
    shown(&*page, "public, max-age=300")
}

struct Board {
    region: &'static str,
    hero: Option<i64>,
}

impl Input for Board {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let regions = &["NAmerica", "Europe", "Asia", "SAmerica", "Oceania"];
        Ok(Board {
            region: given.query.one_of("region", regions)?.unwrap_or("NAmerica"),
            hero: given.query.integer("hero", 1..=100_000)?,
        })
    }
}

async fn leaderboard(ctx: Ctx, q: Board) -> Result<Reply, Fail> {
    shown(&meta::leaderboard(&ctx.app, q.region, q.hero).await?, "public, max-age=300")
}

#[derive(Serialize)]
struct Notes<'a> {
    notes: &'a [meta::Note],
}

async fn patches(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    match meta::patch_notes(&ctx.app).await {
        Ok(notes) => shown(&Notes { notes: &notes }, TEN_MINUTES),
        Err(error) => {
            eprintln!("[deadlock:patches] {error:?}");
            let text = "The Deadlock stats service is not answering. Try again in a few minutes.";
            Err(Reply::code(503, "DEADLOCK_UPSTREAM_UNAVAILABLE", text).into())
        }
    }
}

struct Looked(String);

impl Input for Looked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.trimmed("q", 1..=200)?.map(|q| Looked(q.to_owned())).ok_or(Invalid::Query)
    }
}

#[derive(Serialize)]
struct Hits {
    hits: Vec<read::Hit>,
}

async fn lookup(ctx: Ctx, Looked(q): Looked) -> Result<Reply, Fail> {
    Reply::json(&Hits { hits: read::lookup(&ctx.app, &q).await? })
}

async fn one_match(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = digits(&ctx, "matchId", 12)?;
    Reply::json(&read::match_board(&ctx.app, id).await?.ok_or_else(not_found)?)
}

async fn player(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let account = account(&ctx)?;
    Reply::json(&read::player_report(&ctx.app, account).await?.ok_or_else(not_found)?)
}

struct Matches {
    offset: i64,
    filter: &'static str,
    hero: Option<i64>,
}

impl Input for Matches {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        let filters = &["all", "matchmade", "ranked", "unranked", "private"];
        Ok(Matches {
            offset: query.integer("offset", 0..=100_000)?.unwrap_or(0),
            filter: query.one_of("filter", filters)?.unwrap_or("all"),
            hero: query.integer("hero", 1..=10_000)?,
        })
    }
}

async fn player_matches(ctx: Ctx, q: Matches) -> Result<Reply, Fail> {
    let account = account(&ctx)?;
    let page = read::player_matches(&ctx.app, account, q.offset as usize, q.filter, q.hero).await?;
    Reply::json(&page.ok_or_else(not_found)?)
}

async fn stack(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    Reply::json(&*read::stack_overview(&ctx.app).await?)
}

// ── The picture proxy ──

const MOST_PICTURE: usize = 1_500_000;

/// The same few dozen pictures are asked for on every view, so this process keeps their bytes.
static PICTURES: LazyLock<Mutex<Lru>> = LazyLock::new(|| Mutex::new(Lru::new(600, 48 << 20)));

struct Picture {
    kind: String,
    body: Bytes,
}

struct Source(String);

impl Input for Source {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.text("src", 1..=600)?.map(|src| Source(src.to_owned())).ok_or(Invalid::Query)
    }
}

fn plain(status: u16, words: &'static str) -> Reply {
    let mut reply = Reply::empty(status).header(header::CONTENT_TYPE, "text/plain;charset=UTF-8");
    reply.body = words.into();
    reply
}

/// The proxy of design.md SR6: only the picture hosts, through the guard, and only pictures.
async fn picture(_: Ctx, Source(src): Source) -> Result<Reply, Fail> {
    if !is_allowed_image(&src) {
        return Ok(plain(404, "Not found"));
    }
    let store = || PICTURES.lock().unwrap_or_else(PoisonError::into_inner);
    let held = store().get(&src).and_then(|v| v.downcast::<Picture>().ok());
    let picture = match held {
        Some(held) => held,
        None => {
            let options = safe_fetch::Options {
                allowed_hosts: Some(&IMG_HOSTS),
                timeout: Duration::from_secs(8),
                ..Default::default()
            };
            let Ok(answer) = safe_fetch::fetch(&src, options).await else { return Ok(plain(502, "Unavailable")) };
            let kind = answer.header("content-type").unwrap_or_default();
            let kind = js::trim(kind.split(';').next().unwrap_or_default()).to_owned();
            let types = ["image/png", "image/jpeg", "image/webp", "image/gif", "image/avif"];
            if !answer.status.is_success() || !types.contains(&kind.as_str()) {
                return Ok(plain(404, "Not found"));
            }
            let body = match answer.bytes(MOST_PICTURE).await {
                Ok(Some(body)) => body,
                Ok(None) => return Ok(plain(404, "Too large")),
                Err(_) => return Ok(plain(502, "Unavailable")),
            };
            let bytes = body.len();
            let picture = std::sync::Arc::new(Picture { kind, body });
            store().set(&src, picture.clone(), Duration::from_secs(86_400), bytes);
            picture
        }
    };
    let mut reply = Reply::empty(200)
        .header(header::CONTENT_TYPE, &picture.kind)
        .header(header::CACHE_CONTROL, "public, max-age=86400, stale-while-revalidate=604800")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
    reply.body = picture.body.clone();
    Ok(reply)
}

// ── The advisor and the briefing ──

struct Asked {
    question: String,
    hero: Option<i64>,
    history: Vec<Turn>,
    locale: Option<String>,
}

/// `^[a-z]{2}(-[A-Za-z]{2,4})?$`.
fn locale(value: &Any) -> Result<String, No> {
    let tag = value.as_str().ok_or(No)?;
    let (language, region) = tag.split_once('-').map_or((tag, None), |(a, b)| (a, Some(b)));
    let spoken = language.len() == 2 && language.bytes().all(|b| b.is_ascii_lowercase());
    let placed = region.is_none_or(|r| (2..=4).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_alphabetic()));
    (spoken && placed).then(|| tag.to_owned()).ok_or(No)
}

impl Input for Asked {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        let turn = |value: &Any| {
            let turn = object(value)?;
            let user = turn.must("role", one_of(&["user", "assistant"]))? == "user";
            let content = turn.must("content", |v: &Any| text(0..=4800)(v).map(str::to_owned))?;
            Ok::<Turn, No>(Turn { user, content })
        };
        Ok(Asked {
            question: body.must("question", trimmed(2..=600))?.to_owned(),
            hero: body.maybe("heroId", integer(1..=100_000))?,
            history: body.maybe("history", array(0..=12, turn))?.unwrap_or_default(),
            locale: body.maybe("locale", locale)?,
        })
    }
}

/// `envCap`.
fn cap(name: &str, fallback: f64) -> f64 {
    let set = std::env::var(name).ok().filter(|raw| !raw.is_empty()).map(|raw| js::number(&raw));
    set.filter(|n| n.is_finite() && *n > 0.0).map_or(fallback, f64::floor)
}

async fn advise(ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    if ai::Provider::from_env().is_none() {
        return Ok(Reply::code(503, "AI_UNAVAILABLE", "AI features are offline"));
    }
    let daily = cap("DEADLOCK_ADVISOR_DAILY_CAP", 4_000.0);
    if let Some(wait) = ai::quota(&ctx.app, &me, "deadlock-advisor", 6.0, 120.0, daily).await {
        return Ok(
            Reply::code(429, "RATE_LIMITED", "Slow down for a moment").header(header::RETRY_AFTER, &wait.to_string())
        );
    }
    ai::assert_budget(&ctx.app, &me).await?;
    let locale = asked.locale.as_deref();
    let answer = advisor::ask(&ctx.app, &me, &asked.question, asked.hero, &asked.history, locale).await;
    match answer {
        Ok(answer) if !answer.answer.is_empty() => shown(&answer, "private, no-store"),
        other => {
            if let Err(error) = other {
                eprintln!("[deadlock-advisor] model call failed: {error:?}");
            }
            Ok(Reply::code(503, "AI_UNAVAILABLE", "AI features are offline"))
        }
    }
}

#[derive(Serialize)]
struct Rewritten {
    ok: bool,
    briefing: Option<Any>,
}

async fn rewrite_briefing(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    if ai::Provider::from_env().is_none() {
        return Ok(Reply::code(503, "AI_UNAVAILABLE", "AI features are offline"));
    }
    briefing::write_today(&ctx.app).await?;
    ctx.cache.drop_tag(read::TAG).await;
    let briefing = briefing::recent(&ctx.app, 1).await?.into_iter().next();
    Reply::json(&Rewritten { ok: true, briefing })
}

// ── The stack's care ──

struct NewMember {
    account: String,
    display_name: Option<String>,
}

impl Input for NewMember {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = object(given.body)?;
        Ok(NewMember {
            account: body.must("account", trimmed(1..=200))?.to_owned(),
            display_name: body
                .maybe("displayName", |v: &Any| trimmed(0..=48)(v).map(str::to_owned))?
                .filter(|name| !name.is_empty()),
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Joined {
    ok: bool,
    account_id: i64,
    added: usize,
}

async fn add_member(ctx: Ctx, new: NewMember) -> Result<Reply, Fail> {
    let by = ctx.me()?.id.clone();
    let conflict = |code: &str, text: &str| Err(Reply::code(409, code, text).into());
    match store::add_member(&ctx.app, &new.account, new.display_name, &by).await? {
        Added::Yes { account, added } => Reply::json(&Joined { ok: true, account_id: account, added }),
        Added::Exists => conflict("DEADLOCK_ALREADY_TRACKED", "That account is already on the RMH Stack."),
        Added::Full => conflict("DEADLOCK_STACK_FULL", "The RMH Stack is full. Remove a member first."),
        Added::Unreadable => Err(unreadable()),
    }
}

#[derive(Serialize)]
struct Synced {
    ok: bool,
    added: usize,
}

async fn sync_member(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let account = account(&ctx)?;
    let added = store::sync_member_now(&ctx.app, account).await?.ok_or_else(not_found)?;
    Reply::json(&Synced { ok: true, added })
}
