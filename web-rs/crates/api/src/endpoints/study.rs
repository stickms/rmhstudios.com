//! Flashcards, the member's own side of them: folders (`lib/study/folders.server.ts`), a card's history, starting it
//! over and setting it aside (`card-history.server.ts`, `queue.server.ts`) and practice tests (`tests.server.ts`).

use http::{Method, StatusCode};
use serde::Serialize;

use crate::db::{Arg, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::{READ, WRITE};
use crate::reply::{Json, Reply};
use crate::valid::{No, array, boolean, integer, object, one_of, text, trimmed};

const MOST_FOLDERS: usize = 30;
const LEECH_RESET: i32 = 4;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/study/folders", folders).limit(READ),
        endpoint(Method::POST, "/api/study/folders", create_folder).limit(WRITE),
        endpoint(Method::PATCH, "/api/study/folders/$id", change_folder).limit(WRITE),
        endpoint(Method::DELETE, "/api/study/folders/$id", delete_folder).limit(WRITE),
        endpoint(Method::PUT, "/api/study/decks/$id/folder", move_deck).limit(WRITE),
        endpoint(Method::GET, "/api/study/cards/$id/history", history).limit(READ),
        endpoint(Method::POST, "/api/study/cards/$id/restart", restart).limit(WRITE),
        endpoint(Method::PUT, "/api/study/cards/$id/suspend", suspend).limit(WRITE),
        endpoint(Method::GET, "/api/study/decks/$id/tests", tests).limit(READ),
        endpoint(Method::POST, "/api/study/decks/$id/tests", record_test).limit(WRITE),
    ]
}

#[derive(Serialize)]
struct Success {
    success: bool,
}

const DONE: Json<Success> = Json(Success { success: true });

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

/// Whether `me` may read a deck (`canReadDeck`): a public one, their own, or one they are an accepted editor of, with no
/// block either way and no ban.
pub async fn can_read(ctx: &Ctx, me: &str, deck: &str, owner: &str, public: bool) -> Result<bool, Fail> {
    if public || owner == me {
        return Ok(true);
    }
    let sql = r#"select 1 from deck_editor e where e."deckId" = $1 and e."userId" = $2 and e.status = 'accepted'
        and not exists (select 1 from user_block b where (b."blockerId" = $2 and b."blockedId" = $3)
            or (b."blockerId" = $3 and b."blockedId" = $2))
        and not exists (select 1 from "user" u where u.id = $2 and u."bannedUntil" > $4)"#;
    let args: [&dyn Arg; 4] = [&deck.to_owned(), &me.to_owned(), &owner.to_owned(), &At::now()];
    Ok(ctx.db.one("deckEditor.role", sql, &args).await?.is_some())
}

// ── Folders ──

#[derive(Serialize)]
pub struct Folder {
    id: String,
    name: String,
    position: i32,
    collapsed: bool,
}

#[derive(Serialize)]
struct Folders {
    folders: Vec<Folder>,
}

async fn folders(ctx: Ctx, (): ()) -> Result<Json<Folders>, Fail> {
    Ok(Json(Folders { folders: folders_of(&ctx, &ctx.me()?.id).await? }))
}

/// `listFolders`.
pub async fn folders_of(ctx: &Ctx, me: &str) -> Result<Vec<Folder>, Fail> {
    let sql = r#"select id, name, position, collapsed from deck_folder where "userId" = $1
        order by position, "createdAt", id"#;
    let rows = ctx.db.all("deckFolder.own", sql, &[&me.to_owned()]).await?;
    let folders = rows.iter().map(|row| {
        Ok(Folder { id: row.try_get(0)?, name: row.try_get(1)?, position: row.try_get(2)?, collapsed: row.try_get(3)? })
    });
    folders.collect()
}

/// `normalizeFolderName`.
fn folder_name(raw: &str) -> Option<String> {
    let mut name = String::new();
    for c in raw.chars() {
        if !js::is_space(c) {
            name.push(c);
        } else if !name.ends_with(' ') {
            name.push(' ');
        }
    }
    let name = js::trim(&name).to_owned();
    (!name.is_empty() && js::len(&name) <= 40).then_some(name)
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn invalid_name() -> Fail {
    Reply::code(400, "STUDY_NAME_INVALID", "Invalid name").into()
}

fn name_taken() -> Fail {
    Reply::code(409, "STUDY_NAME_TAKEN", "Name taken").into()
}

async fn lock_folders(tx: &Tx, me: &str) -> Result<(), Fail> {
    let lock = "select pg_advisory_xact_lock(hashtext($1))::text";
    tx.all("deckFolder.lock", lock, &[&format!("deck-folders:{me}")]).await?;
    Ok(())
}

struct NewFolder(String);

impl Input for NewFolder {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(NewFolder(object(given.body)?.must("name", trimmed(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Added {
    success: bool,
    folder: Folder,
}

async fn create_folder(ctx: Ctx, NewFolder(raw): NewFolder) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let name = folder_name(&raw).ok_or_else(invalid_name)?;
    let tx = ctx.db.begin().await?;
    lock_folders(&tx, me).await?;
    let names = r#"select name, position from deck_folder where "userId" = $1"#;
    let held = tx.all("deckFolder.names", names, &[me]).await?;
    if held.len() >= MOST_FOLDERS {
        return Err(Reply::code(400, "STUDY_FOLDER_LIMIT", "Too many folders").into());
    }
    let mut position = -1;
    for row in &held {
        if same_name(row.try_get(0)?, &name) {
            return Err(name_taken());
        }
        position = position.max(row.try_get::<_, i32>(1)?);
    }
    let folder = Folder { id: id::cuid(), name, position: position + 1, collapsed: false };
    let sql = r#"insert into deck_folder (id, "userId", name, position) values ($1, $2, $3, $4)"#;
    tx.all("deckFolder.create", sql, &[&folder.id, me, &folder.name, &folder.position]).await?;
    tx.commit().await?;
    Ok(Reply::json(&Added { success: true, folder })?.status(StatusCode::CREATED))
}

enum Change {
    Name(String),
    Collapsed(bool),
    Move(&'static str),
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let name = fields.maybe("name", trimmed(1..=40))?;
        let collapsed = fields.maybe("collapsed", boolean)?;
        let step = fields.maybe("move", one_of(&["up", "down"]))?;
        match (name, collapsed, step) {
            (Some(name), None, None) => Ok(Change::Name(name.to_owned())),
            (None, Some(collapsed), None) => Ok(Change::Collapsed(collapsed)),
            (None, None, Some(step)) => Ok(Change::Move(step)),
            _ => Err(Invalid::Body),
        }
    }
}

async fn change_folder(ctx: Ctx, change: Change) -> Result<Json<Success>, Fail> {
    let (me, folder) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    match change {
        Change::Name(raw) => {
            let name = folder_name(&raw).ok_or_else(invalid_name)?;
            let tx = ctx.db.begin().await?;
            lock_folders(&tx, &me).await?;
            let names = r#"select id, name from deck_folder where "userId" = $1"#;
            let all = tx.all("deckFolder.names", names, &[&me]).await?;
            let mut found = false;
            let mut taken = false;
            for row in &all {
                if row.try_get::<_, &str>(0)? == folder {
                    found = true;
                } else if same_name(row.try_get(1)?, &name) {
                    taken = true;
                }
            }
            if !found {
                return Err(not_found());
            }
            if taken {
                return Err(name_taken());
            }
            let sql = r#"update deck_folder set name = $1 where id = $2 and "userId" = $3"#;
            tx.all("deckFolder.rename", sql, &[&name, &folder, &me]).await?;
            tx.commit().await?;
        }
        Change::Collapsed(collapsed) => {
            let sql = r#"update deck_folder set collapsed = $1 where id = $2 and "userId" = $3 returning id"#;
            if ctx.db.all("deckFolder.collapse", sql, &[&collapsed, &folder, &me]).await?.is_empty() {
                return Err(not_found());
            }
        }
        Change::Move(step) => {
            let tx = ctx.db.begin().await?;
            lock_folders(&tx, &me).await?;
            let sql = r#"select id from deck_folder where "userId" = $1 order by position, "createdAt", id"#;
            let rows = tx.all("deckFolder.order", sql, &[&me]).await?;
            let mut ids: Vec<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
            let from = ids.iter().position(|id| *id == folder).ok_or_else(not_found)?;
            let to = if step == "up" { from.checked_sub(1) } else { Some(from + 1) };
            if let Some(to) = to.filter(|to| *to < ids.len()) {
                ids.swap(from, to);
            }
            for (place, id) in ids.iter().enumerate() {
                let sql = r#"update deck_folder set position = $1 where id = $2 and "userId" = $3"#;
                tx.all("deckFolder.place", sql, &[&(place as i32), id, &me]).await?;
            }
            tx.commit().await?;
        }
    }
    Ok(DONE)
}

async fn delete_folder(ctx: Ctx, (): ()) -> Result<Json<Success>, Fail> {
    let sql = r#"delete from deck_folder where id = $1 and "userId" = $2 returning id"#;
    let done = ctx.db.all("deckFolder.delete", sql, &[&ctx.param("id").to_owned(), &ctx.me()?.id]).await?;
    if done.is_empty() { Err(not_found()) } else { Ok(DONE) }
}

/// `[A-Za-z0-9_-]{1,64}`.
fn folder_id(text: &str) -> bool {
    (1..=64).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

struct Target(Option<String>);

impl Input for Target {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let folder = object(given.body)?.must("folderId", |value| {
            if value.is_null() {
                return Ok(None);
            }
            value.as_str().filter(|text| folder_id(text)).map(|text| Some(text.to_owned())).ok_or(No)
        })?;
        Ok(Target(folder))
    }
}

async fn move_deck(ctx: Ctx, Target(folder): Target) -> Result<Json<Success>, Fail> {
    // Both the deck and the folder must be the caller's. Either failing is a 404.
    let sql = r#"update flashcard_deck set "folderId" = $1, "updatedAt" = $4 where id = $2 and "userId" = $3
        and ($1::text is null or exists (select 1 from deck_folder f where f."userId" = $3 and f.id = $1))
        returning id"#;
    let args: [&dyn Arg; 4] = [&folder, &ctx.param("id").to_owned(), &ctx.me()?.id, &At::now()];
    if ctx.db.all("flashcardDeck.move", sql, &args).await?.is_empty() { Err(not_found()) } else { Ok(DONE) }
}

// ── One card ──

struct Card {
    deck: String,
    owner: String,
    public: bool,
    /// An authored cloze or occlusion card only holds what its generated cards are made from.
    reviewable: bool,
}

async fn card(ctx: &Ctx, id: &str) -> Result<Option<Card>, Fail> {
    let sql = r#"select c."deckId", d."userId", d."isPublic",
        not (c.kind in ('cloze', 'occlusion') and c."sourceId" is null)
        from flashcard c join flashcard_deck d on d.id = c."deckId" where c.id = $1"#;
    let Some(row) = ctx.db.one("flashcard.byId", sql, &[&id.to_owned()]).await? else { return Ok(None) };
    Ok(Some(Card {
        deck: row.try_get(0)?,
        owner: row.try_get(1)?,
        public: row.try_get(2)?,
        reviewable: row.try_get(3)?,
    }))
}

/// `readableCard`.
async fn readable_card(ctx: &Ctx, me: &str, id: &str) -> Result<bool, Fail> {
    Ok(match card(ctx, id).await? {
        Some(card) if card.reviewable => can_read(ctx, me, &card.deck, &card.owner, card.public).await?,
        _ => false,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct History {
    state: &'static str,
    due_at: Option<At>,
    interval_days: i32,
    ease_factor: f64,
    lapses: i32,
    total: i64,
    reset_at: Option<At>,
    reviews: Vec<Review>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    reviewed_at: At,
    grade: i32,
    interval_days: i32,
}

async fn history(ctx: Ctx, (): ()) -> Result<Json<History>, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if !readable_card(&ctx, &me, &id).await? {
        return Err(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into());
    }
    let review = r#"select "easeFactor", "intervalDays", repetitions, "dueAt", "suspendedAt", "suspendReason", lapses,
        "resetAt" from flashcard_review where "userId" = $1 and "cardId" = $2"#;
    let count = r#"select count(*) from flashcard_review_log where "userId" = $1 and "cardId" = $2"#;
    let log = r#"select "reviewedAt", grade, "intervalDays" from flashcard_review_log
        where "userId" = $1 and "cardId" = $2 order by "reviewedAt" desc, id desc limit 100"#;
    let args: [&dyn Arg; 2] = [&me, &id];
    let (review, count, log) = tokio::try_join!(
        ctx.db.one("flashcardReview.one", review, &args),
        ctx.db.one("flashcardReviewLog.count", count, &args),
        ctx.db.all("flashcardReviewLog.page", log, &args),
    )?;
    let reviews = log
        .iter()
        .map(|row| Ok(Review { reviewed_at: row.try_get(0)?, grade: row.try_get(1)?, interval_days: row.try_get(2)? }))
        .collect::<Result<Vec<_>, Fail>>()?;
    let total = match count {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    let mut out = History {
        state: "new",
        due_at: None,
        interval_days: 0,
        ease_factor: 2.5,
        lapses: 0,
        total,
        reset_at: None,
        reviews,
    };
    if let Some(row) = review {
        let repetitions: i32 = row.try_get(2)?;
        let suspended: Option<At> = row.try_get(4)?;
        let reason: Option<String> = row.try_get(5)?;
        out.ease_factor = row.try_get(0)?;
        out.interval_days = row.try_get(1)?;
        out.due_at = Some(row.try_get(3)?);
        out.lapses = row.try_get(6)?;
        out.reset_at = row.try_get(7)?;
        let since_reset =
            out.reviews.first().is_some_and(|newest| out.reset_at.is_none_or(|reset| newest.reviewed_at >= reset));
        out.state = if suspended.is_some() {
            if reason.as_deref() == Some("leech") { "leech" } else { "suspended" }
        } else if repetitions > 0 {
            "review"
        } else if since_reset {
            "learning"
        } else {
            "new"
        };
    }
    Ok(Json(out))
}

#[derive(Serialize)]
struct Restarted {
    ok: bool,
}

/// The card is new again on the member's own schedule. The log is history and stays.
async fn restart(ctx: Ctx, (): ()) -> Result<Json<Restarted>, Fail> {
    let (me, card) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    if !readable_card(&ctx, &me, &card).await? {
        return Err(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)").into());
    }
    let sql = r#"insert into flashcard_review (id, "userId", "cardId", "easeFactor", "intervalDays", repetitions,
            lapses, "dueAt", "suspendedAt", "suspendReason", "resetAt", "updatedAt")
        values ($1, $2, $3, 2.5, 0, 0, 0, $4, null, null, $4, $4)
        on conflict ("userId", "cardId") do update set "easeFactor" = 2.5, "intervalDays" = 0, repetitions = 0,
            lapses = 0, "dueAt" = $4, "suspendedAt" = null, "suspendReason" = null, "resetAt" = $4, "updatedAt" = $4"#;
    let args: [&dyn Arg; 4] = [&id::cuid(), &me, &card, &At::now()];
    ctx.db.all("flashcardReview.restart", sql, &args).await?;
    Ok(Json(Restarted { ok: true }))
}

struct Suspend(bool);

impl Input for Suspend {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Suspend(object(given.body)?.must("suspended", boolean)?))
    }
}

#[derive(Serialize)]
struct Suspended {
    success: bool,
    suspended: bool,
    reason: Option<&'static str>,
}

/// An authored card stands for the cards made from it, so they are set aside together. Twice changes nothing, and a
/// leech is never overwritten with a choice.
async fn suspend(ctx: Ctx, Suspend(suspended): Suspend) -> Result<Json<Suspended>, Fail> {
    let (me, id) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    let Some(found) = card(&ctx, &id).await? else { return Err(not_found()) };
    if !can_read(&ctx, &me, &found.deck, &found.owner, found.public).await? {
        return Err(not_found());
    }
    let sql = r#"select id from flashcard where (id = $1 or "sourceId" = $1)
        and not (kind in ('cloze', 'occlusion') and "sourceId" is null)"#;
    let rows = ctx.db.all("flashcard.generated", sql, &[&id]).await?;
    let ids: Vec<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    if ids.is_empty() {
        return Err(not_found());
    }
    let now = At::now();
    let tx = ctx.db.begin().await?;
    if suspended {
        let sql = r#"update flashcard_review set "suspendedAt" = $1, "suspendReason" = 'manual', "updatedAt" = $1
            where "userId" = $2 and "cardId" = any($3) and "suspendedAt" is null"#;
        tx.all("flashcardReview.suspend", sql, &[&now, &me, &ids]).await?;
        for card in &ids {
            let sql = r#"insert into flashcard_review (id, "userId", "cardId", "suspendedAt", "suspendReason",
                    "updatedAt") values ($1, $2, $3, $4, 'manual', $4) on conflict do nothing"#;
            tx.all("flashcardReview.create", sql, &[&id::cuid(), &me, card, &now]).await?;
        }
    } else {
        let sql = r#"update flashcard_review set "suspendedAt" = null, "suspendReason" = null, lapses = $1,
            "updatedAt" = $2 where "userId" = $3 and "cardId" = any($4) and "suspendedAt" is not null
            and "suspendReason" = 'leech'"#;
        tx.all("flashcardReview.unleech", sql, &[&LEECH_RESET, &now, &me, &ids]).await?;
        // A row with no reason is neither: `NOT (reason = 'leech')` does not match it, as Node asks.
        let sql = r#"update flashcard_review set "suspendedAt" = null, "suspendReason" = null, "updatedAt" = $1
            where "userId" = $2 and "cardId" = any($3) and "suspendedAt" is not null
            and not ("suspendReason" = 'leech')"#;
        tx.all("flashcardReview.unsuspend", sql, &[&now, &me, &ids]).await?;
    }
    tx.commit().await?;
    Ok(Json(Suspended { success: true, suspended, reason: suspended.then_some("manual") }))
}

// ── Practice tests ──

const KINDS: [&str; 4] = ["multiple-choice", "written", "true-false", "matching"];
/// `MAX_QUESTIONS * MAX_MATCH_PAIRS`.
const MOST_POINTS: i64 = 300;
const LONGEST_TEST: f64 = 14_400_000.0;

/// A deck the viewer may test: theirs, one they edit, or any public one. Anything else reads as missing.
async fn testable(ctx: &Ctx, me: &str, deck: &str) -> Result<(), Fail> {
    let sql = r#"select "userId", "isPublic" from flashcard_deck where id = $1"#;
    let row = ctx.db.one("flashcardDeck.byId", sql, &[&deck.to_owned()]).await?.ok_or_else(not_found)?;
    let owner: String = row.try_get(0)?;
    if can_read(ctx, me, deck, &owner, row.try_get(1)?).await? { Ok(()) } else { Err(not_found()) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Taking {
    id: i64,
    total: i32,
    correct: i32,
    kinds: Vec<String>,
    duration_ms: i32,
    seed: i32,
    created_at: At,
}

#[derive(Serialize)]
struct Results {
    results: Vec<Taking>,
}

async fn tests(ctx: Ctx, (): ()) -> Result<Json<Results>, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    testable(&ctx, &me, &deck).await?;
    let sql = r#"select id, total, correct, coalesce(kinds, '{}'), "durationMs", seed, "createdAt"
        from flashcard_test_result where "userId" = $1 and "deckId" = $2 order by "createdAt" desc, id limit 20"#;
    let rows = ctx.db.all("flashcardTestResult.recent", sql, &[&me, &deck]).await?;
    let results = rows.iter().map(|row| {
        let mut kinds: Vec<String> = row.try_get(3)?;
        kinds.retain(|kind| KINDS.contains(&kind.as_str()));
        Ok(Taking {
            id: row.try_get(0)?,
            total: row.try_get(1)?,
            correct: row.try_get(2)?,
            kinds,
            duration_ms: row.try_get(4)?,
            seed: row.try_get(5)?,
            created_at: row.try_get(6)?,
        })
    });
    Ok(Json(Results { results: results.collect::<Result<_, Fail>>()? }))
}

struct Taken {
    total: i64,
    correct: i64,
    kinds: Vec<String>,
    duration: f64,
    missed: Vec<String>,
    seed: i64,
}

impl Input for Taken {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let kind = |value| one_of(&KINDS)(value).map(str::to_owned);
        let missed = |value| text(1..=64)(value).map(str::to_owned);
        let taken = Taken {
            total: fields.must("total", integer(1..=MOST_POINTS))?,
            correct: fields.must("correct", integer(0..=MOST_POINTS))?,
            kinds: fields.must("kinds", array(1..=KINDS.len(), kind))?,
            duration: fields.must("durationMs", |v| v.as_f64().filter(|n| n.is_finite() && *n >= 0.0).ok_or(No))?,
            missed: fields.must("missedCardIds", array(0..=MOST_POINTS as usize, missed))?,
            seed: fields.must("seed", integer(0..=i64::from(i32::MAX)))?,
        };
        let repeated = taken.kinds.iter().enumerate().any(|(at, kind)| taken.kinds[..at].contains(kind));
        if repeated || taken.correct > taken.total {
            return Err(Invalid::Body);
        }
        Ok(taken)
    }
}

#[derive(Serialize)]
struct Recorded {
    success: bool,
    id: i64,
}

async fn record_test(ctx: Ctx, taken: Taken) -> Result<Reply, Fail> {
    let (me, deck) = (ctx.me()?.id.clone(), ctx.param("id").to_owned());
    testable(&ctx, &me, &deck).await?;
    let refused = |why: &str| Fail::from(Reply::error(400, why));
    // A card is asked about at most once: at most a point for each card there is to review.
    let count = r#"select count(*) from flashcard where "deckId" = $1
        and not (kind in ('cloze', 'occlusion') and "sourceId" is null)"#;
    let size: i64 = match ctx.db.one("flashcard.count", count, &[&deck]).await? {
        Some(row) => row.try_get(0)?,
        None => 0,
    };
    if taken.total > size {
        return Err(refused("Total exceeds the deck"));
    }
    let mut missed: Vec<String> = Vec::new();
    for card in taken.missed {
        if !missed.contains(&card) {
            missed.push(card);
        }
    }
    if missed.len() as i64 > taken.total - taken.correct {
        return Err(refused("Too many missed cards"));
    }
    if !missed.is_empty() {
        let count = r#"select count(*) from flashcard where "deckId" = $1 and id = any($2)
            and not (kind in ('cloze', 'occlusion') and "sourceId" is null)"#;
        let owned: i64 = match ctx.db.one("flashcard.countNamed", count, &[&deck, &missed]).await? {
            Some(row) => row.try_get(0)?,
            None => 0,
        };
        if owned != missed.len() as i64 {
            return Err(refused("Unknown card"));
        }
    }
    let duration = (taken.duration.min(LONGEST_TEST) + 0.5).floor() as i32;
    let sql = r#"insert into flashcard_test_result (id, "userId", "deckId", total, correct, kinds, "durationMs",
            "missedCardIds", seed)
        values (nextval(pg_get_serial_sequence('flashcard_test_result', 'id')), $1, $2, $3, $4, $5, $6, $7, $8)
        returning id"#;
    let args: [&dyn Arg; 8] = [
        &me,
        &deck,
        &(taken.total as i32),
        &(taken.correct as i32),
        &taken.kinds,
        &duration,
        &missed,
        &(taken.seed as i32),
    ];
    let row = ctx.db.one("flashcardTestResult.create", sql, &args).await?;
    let id = row.ok_or_else(|| Fail::broke("no row was made"))?.try_get(0)?;
    Ok(Reply::json(&Recorded { success: true, id })?.status(StatusCode::CREATED))
}
