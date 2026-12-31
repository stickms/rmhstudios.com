//! The developer API's reads of a key owner's own things: practice, reading, deletions, decks and games
//! (`lib/api/v1/*.server.ts`, `lib/api/games-data.server.ts`, `personal-bests-data.server.ts`). Every query names the
//! owner of the key; no route takes another member's id, except a handle for playtime, which `plays_for` decides.

use std::collections::{HashMap, HashSet};

use base64::Engine;
use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::{Arg, Sql};
use crate::developer::{Dev, UNSCOPED, scope, v1};
use crate::developer_input::{b64, buffer, filled, is_datetime, is_day, last, no_option, one_of, text, unb64, whole};
use crate::endpoint::Endpoint;
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        v1(Method::GET, "/api/v1/me/typing", scope("read:practice"), typing),
        v1(Method::GET, "/api/v1/me/typing/daily", scope("read:practice"), typing_daily),
        v1(Method::GET, "/api/v1/me/typing/keys", scope("read:practice"), typing_keys),
        v1(Method::GET, "/api/v1/me/music/practice", scope("read:practice"), music_practice),
        v1(Method::GET, "/api/v1/me/focus-sessions", scope("read:practice"), focus_sessions),
        v1(Method::GET, "/api/v1/me/highlights", scope("read:reading"), highlights),
        v1(Method::GET, "/api/v1/me/shelves", scope("read:reading"), shelves),
        v1(Method::GET, "/api/v1/me/reading-goal", scope("read:reading"), reading_goal),
        v1(Method::GET, "/api/v1/me/deleted", UNSCOPED, deleted),
        v1(Method::GET, "/api/v1/me/decks", scope("read:study"), decks),
        v1(Method::GET, "/api/v1/me/decks/$id", scope("read:study"), deck),
        v1(Method::GET, "/api/v1/me/decks/$id/cards", scope("read:study"), cards),
        v1(Method::GET, "/api/v1/me/decks/$id/due", scope("read:study"), due),
        v1(Method::GET, "/api/v1/me/games", scope("read:games"), my_games),
        v1(Method::GET, "/api/v1/me/games/$gameId/days", scope("read:games"), game_days),
        v1(Method::GET, "/api/v1/users/$handle/games", scope("read:games"), their_games),
        v1(Method::GET, "/api/v1/me/achievements", scope("read:games"), achievements),
        v1(Method::GET, "/api/v1/me/personal-bests", scope("read:games"), personal_bests),
    ]
}

#[derive(Serialize)]
struct Data<T> {
    data: Vec<T>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Paged<T> {
    data: Vec<T>,
    next_cursor: Option<String>,
}

fn invalid(dev: &Dev, message: &str) -> Result<Reply, Fail> {
    Ok(dev.error_as("invalid_request", message, 400))
}

/// The value, or the schema's refusal as the answer.
macro_rules! read {
    ($dev:expr, $value:expr) => {
        match $value {
            Ok(value) => value,
            Err(why) => return invalid(&$dev, &why),
        }
    };
}

/// The rows of a page that asked for one more, and whether there were more.
fn page(mut rows: Vec<Row>, limit: i64) -> (Vec<Row>, bool) {
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    (rows, more)
}

fn mapped<T>(rows: &[Row], read: impl Fn(&Row) -> Result<T, Fail>) -> Result<Vec<T>, Fail> {
    rows.iter().map(read).collect()
}

// ─── Practice ────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TypingProfile {
    difficulty: String,
    total_games_played: i32,
    total_wins: i32,
    best_wpm: f64,
    best_wpm_accuracy: f64,
    avg_wpm: f64,
    best_accuracy: f64,
    avg_accuracy: f64,
    total_chars_typed: i32,
    total_time_ms: i32,
    current_streak: i32,
    best_streak: i32,
    updated_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Lesson {
    lesson_id: String,
    best_wpm: f64,
    best_accuracy: f64,
    stars: i32,
    attempts: i32,
    completed_at: Option<At>,
}

#[derive(Serialize)]
struct Typing {
    profiles: Vec<TypingProfile>,
    lessons: Vec<Lesson>,
}

async fn typing(dev: Dev) -> Result<Reply, Fail> {
    let profiles = r#"select difficulty, "totalGamesPlayed", "totalWins", "bestWpm", "bestWpmAccuracy", "avgWpm",
        "bestAccuracy", "avgAccuracy", "totalCharsTyped", "totalTimeMs", "currentStreak", "bestStreak", "updatedAt"
        from rmhtype_profile where "userId" = $1 order by difficulty asc, id asc limit 20"#;
    let lessons = r#"select "lessonId", "bestWpm", "bestAccuracy", stars, attempts, "completedAt"
        from rmhtype_lesson_progress where "userId" = $1 order by "lessonId" asc limit 500"#;
    let args: [&dyn Arg; 1] = [&dev.user_id];
    let (profiles, lessons) = tokio::try_join!(
        dev.db.all("v1.typing.profiles", profiles, &args),
        dev.db.all("v1.typing.lessons", lessons, &args),
    )?;
    let profiles = mapped(&profiles, |row| {
        Ok(TypingProfile {
            difficulty: row.try_get(0)?,
            total_games_played: row.try_get(1)?,
            total_wins: row.try_get(2)?,
            best_wpm: row.try_get(3)?,
            best_wpm_accuracy: row.try_get(4)?,
            avg_wpm: row.try_get(5)?,
            best_accuracy: row.try_get(6)?,
            avg_accuracy: row.try_get(7)?,
            total_chars_typed: row.try_get(8)?,
            total_time_ms: row.try_get(9)?,
            current_streak: row.try_get(10)?,
            best_streak: row.try_get(11)?,
            updated_at: row.try_get(12)?,
        })
    })?;
    let lessons = mapped(&lessons, |row| {
        Ok(Lesson {
            lesson_id: row.try_get(0)?,
            best_wpm: row.try_get(1)?,
            best_accuracy: row.try_get(2)?,
            stars: row.try_get(3)?,
            attempts: row.try_get(4)?,
            completed_at: row.try_get(5)?,
        })
    })?;
    dev.json(&Typing { profiles, lessons })
}

/// `normalizeDay`: `YYYYMMDD` or `YYYY-MM-DD` of a day there is, as its first instant.
fn stored_day(raw: &str) -> Option<At> {
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let b = raw.as_bytes();
    if !raw.is_ascii() || b.len() < 8 {
        return None;
    }
    let (year, rest) = raw.split_at(4);
    let rest = rest.strip_prefix('-').unwrap_or(rest);
    let (month, rest) = rest.split_at(2.min(rest.len()));
    let day = rest.strip_prefix('-').unwrap_or(rest);
    if !(digits(year) && month.len() == 2 && digits(month) && day.len() == 2 && digits(day)) {
        return None;
    }
    let iso = format!("{year}-{month}-{day}");
    is_day(&iso).then(|| At::parse(&iso))?
}

fn day_text(at: At) -> String {
    at.to_string()[..10].to_owned()
}

#[derive(Serialize)]
struct Daily {
    from: String,
    to: String,
    data: Vec<DailyEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DailyEntry {
    day: String,
    passage_id: String,
    wpm: Option<f64>,
    accuracy: Option<f64>,
    time_ms: Option<i32>,
    finished_at: Option<At>,
}

async fn typing_daily(dev: Dev) -> Result<Reply, Fail> {
    let (from, to) = (filled(&dev, "from"), filled(&dev, "to"));
    if [from, to].into_iter().flatten().any(|value| js::points(value) > 10) {
        return invalid(&dev, "Invalid `from` or `to`.");
    }
    let today = At(At::now().0.div_euclid(DAY) * DAY);
    let Some(to) = to.map_or(Some(today), stored_day) else {
        return invalid(&dev, "`to` must be a day, YYYYMMDD or YYYY-MM-DD.");
    };
    let Some(from) = from.map_or(Some(to.plus(-29 * DAY)), stored_day) else {
        return invalid(&dev, "`from` must be a day, YYYYMMDD or YYYY-MM-DD.");
    };
    if from > to {
        return invalid(&dev, "`from` must not be after `to`.");
    }
    if (to.0 - from.0) / DAY + 1 > 366 {
        return invalid(&dev, "The range may span at most 366 days.");
    }
    let (from, to) = (day_text(from).replace('-', ""), day_text(to).replace('-', ""));
    let sql = r#"select day, "passageId", wpm, accuracy, "timeMs", "finishedAt" from rmhtype_daily_entry
        where "userId" = $1 and day >= $2 and day <= $3 order by day asc limit 400"#;
    let args: [&dyn Arg; 3] = [&dev.user_id, &from, &to];
    let data = mapped(&dev.db.all("v1.typing.daily", sql, &args).await?, |row| {
        Ok(DailyEntry {
            day: row.try_get(0)?,
            passage_id: row.try_get(1)?,
            wpm: row.try_get(2)?,
            accuracy: row.try_get(3)?,
            time_ms: row.try_get(4)?,
            finished_at: row.try_get(5)?,
        })
    })?;
    dev.json(&Daily { from, to, data })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Keys {
    min_attempts: i32,
    data: Vec<KeyMetrics>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyMetrics {
    key: String,
    layout: String,
    attempts: i32,
    errors: i32,
    total_ms: i32,
    ms_per_key: f64,
    error_rate: f64,
    weakness: f64,
}

async fn typing_keys(dev: Dev) -> Result<Reply, Fail> {
    let layout = match one_of(filled(&dev, "layout"), &["qwerty", "azerty", "dvorak", "colemak"]) {
        Ok(layout) => layout,
        Err(_) => return invalid(&dev, "Invalid `layout`."),
    };
    // `keyMetrics`, and its order: the weakest first, then by the key as `localeCompare` has it.
    let mut sql = Sql::new(
        r#"select key, layout, attempts, errors, "totalMs", per, rate, per * (1 + rate * 4) as weakness from (
        select key, layout, attempts, errors, "totalMs",
            "totalMs"::float8 / greatest(attempts, 1) as per, errors::float8 / greatest(attempts, 1) as rate
        from rmhtype_key_stat"#,
    );
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me} and attempts >= 5"#));
    if let Some(layout) = layout {
        let layout = sql.arg(layout.to_owned());
        sql.push(&format!(" and layout = {layout}"));
    }
    sql.push(
        r#" order by key, layout limit 600) stats order by weakness desc, key collate "en-x-icu" asc, key, layout"#,
    );
    let data = mapped(&sql.all(&dev.db, "v1.typing.keys").await?, |row| {
        Ok(KeyMetrics {
            key: row.try_get(0)?,
            layout: row.try_get(1)?,
            attempts: row.try_get(2)?,
            errors: row.try_get(3)?,
            total_ms: row.try_get(4)?,
            ms_per_key: row.try_get(5)?,
            error_rate: row.try_get(6)?,
            weakness: row.try_get(7)?,
        })
    })?;
    dev.json(&Keys { min_attempts: 5, data })
}

/// `pagedQuery`: `?limit`, `?cursor` and `?since`, a blank one being absent.
struct Practice<'a> {
    limit: i64,
    cursor: Option<&'a str>,
    since: Option<At>,
}

fn practice_query(dev: &Dev) -> Result<Practice<'_>, String> {
    let limit = whole(filled(dev, "limit"), 1, 100)?.unwrap_or(50);
    let cursor = text(filled(dev, "cursor"), 0, 120)?;
    let since = match filled(dev, "since") {
        None => None,
        Some(since) if is_datetime(since, true) => At::parse(since),
        Some(_) => return Err("Invalid ISO datetime".to_owned()),
    };
    Ok(Practice { limit, cursor, since })
}

/// `decodePracticeCursor`: `time|id`.
fn practice_cursor(raw: &str, fits: impl Fn(&str) -> bool) -> Option<(At, &str)> {
    let mut parts = raw.split('|');
    let (iso, id) = (parts.next()?, parts.next()?);
    if iso.is_empty() || id.is_empty() || parts.next().is_some() || !fits(id) {
        return None;
    }
    Some((At::parse(iso)?, id))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Practised {
    id: i64,
    kind: String,
    ref_id: String,
    mode: Option<String>,
    score: Option<i32>,
    duration_ms: Option<i32>,
    created_at: At,
}

async fn music_practice(dev: Dev) -> Result<Reply, Fail> {
    let q = read!(dev, practice_query(&dev));
    let fits = |id: &str| (1..=18).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    let cursor = match q.cursor {
        None => None,
        Some(raw) => match practice_cursor(raw, fits).and_then(|(at, id)| Some((at, id.parse::<i64>().ok()?))) {
            Some(cursor) => Some(cursor),
            None => return invalid(&dev, "Invalid cursor."),
        },
    };
    let mut sql =
        Sql::new(r#"select id, kind, "refId", mode, score, "durationMs", "createdAt" from music_practice_entry"#);
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me}"#));
    if let Some(since) = q.since {
        let since = sql.arg(since);
        sql.push(&format!(r#" and "createdAt" >= {since}"#));
    }
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("createdAt" < {at} or ("createdAt" = {at} and id < {id}))"#));
    }
    let limit = sql.arg(q.limit + 1);
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {limit}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.music.practice").await?, q.limit);
    let data = mapped(&rows, |row| {
        Ok(Practised {
            id: row.try_get(0)?,
            kind: row.try_get(1)?,
            ref_id: row.try_get(2)?,
            mode: row.try_get(3)?,
            score: row.try_get(4)?,
            duration_ms: row.try_get(5)?,
            created_at: row.try_get(6)?,
        })
    })?;
    let next_cursor = data.last().filter(|_| more).map(|last| format!("{}|{}", last.created_at, last.id));
    dev.json(&Paged { data, next_cursor })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    weekly_goal_minutes: Option<i32>,
    time_zone: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Focus {
    id: String,
    focus_time_ms: i32,
    break_time_ms: i32,
    sessions_in_run: i32,
    started_at: At,
    ended_at: Option<At>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Focused {
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<Summary>,
    data: Vec<Focus>,
    next_cursor: Option<String>,
}

async fn focus_sessions(dev: Dev) -> Result<Reply, Fail> {
    let q = read!(dev, practice_query(&dev));
    let fits = |id: &str| {
        (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let cursor = match q.cursor {
        None => None,
        Some(raw) => match practice_cursor(raw, fits) {
            Some(cursor) => Some(cursor),
            None => return invalid(&dev, "Invalid cursor."),
        },
    };
    let mut sql = Sql::new(
        r#"select id, "focusTimeMs", "breakTimeMs", "sessionsInRun", "startedAt", "endedAt" from rmhstudy_session"#,
    );
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me}"#));
    if let Some(since) = q.since {
        let since = sql.arg(since);
        sql.push(&format!(r#" and "startedAt" >= {since}"#));
    }
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id.to_owned()));
        sql.push(&format!(r#" and ("startedAt" < {at} or ("startedAt" = {at} and id < {id}))"#));
    }
    let limit = sql.arg(q.limit + 1);
    sql.push(&format!(r#" order by "startedAt" desc, id desc limit {limit}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.focus.sessions").await?, q.limit);
    // The summary rides the first page only.
    let summary = if cursor.is_some() {
        None
    } else {
        let sql = r#"select "weeklyGoalMinutes", "timeZone" from rmhstudy_profile where "userId" = $1"#;
        Some(match dev.db.one("v1.focus.profile", sql, &[&dev.user_id]).await? {
            Some(row) => Summary { weekly_goal_minutes: row.try_get(0)?, time_zone: row.try_get(1)? },
            None => Summary { weekly_goal_minutes: None, time_zone: None },
        })
    };
    let data = mapped(&rows, |row| {
        Ok(Focus {
            id: row.try_get(0)?,
            focus_time_ms: row.try_get(1)?,
            break_time_ms: row.try_get(2)?,
            sessions_in_run: row.try_get(3)?,
            started_at: row.try_get(4)?,
            ended_at: row.try_get(5)?,
        })
    })?;
    let next_cursor = data.last().filter(|_| more).map(|last| format!("{}|{}", last.started_at, last.id));
    dev.json(&Focused { summary, data, next_cursor })
}

// ─── Reading ─────────────────────────────────────────────────────────────

/// `z.string().max(40)` that `Date.parse` takes. Of the dates, the ISO ones.
fn instant(value: Option<&str>) -> Result<Option<At>, String> {
    let Some(value) = text(value, 0, 40)? else { return Ok(None) };
    At::parse(value).map(Some).ok_or_else(|| "Not an ISO 8601 date and time.".to_owned())
}

struct Highlights<'a> {
    limit: i64,
    cursor: Option<&'a str>,
    kind: Option<&'static str>,
    since: Option<At>,
    has_note: Option<&'static str>,
    visibility: Option<&'static str>,
}

fn highlights_query(dev: &Dev) -> Result<Highlights<'_>, String> {
    Ok(Highlights {
        limit: whole(filled(dev, "limit"), 1, 100)?.unwrap_or(30),
        cursor: text(filled(dev, "cursor"), 0, 200)?,
        kind: one_of(filled(dev, "kind"), &["library", "blog", "news"])?,
        since: instant(filled(dev, "since"))?,
        has_note: one_of(filled(dev, "hasNote"), &["true", "false"])?,
        visibility: one_of(filled(dev, "visibility"), &["public", "private"])?,
    })
}

/// `decodeHighlightCursor`: the mode, the time and the id.
fn highlight_cursor(raw: &str) -> Option<(String, At, String)> {
    let raw = unb64(raw)?;
    let parts: Vec<&str> = raw.split('|').collect();
    let [mode, iso, id] = parts[..] else { return None };
    if !matches!(mode, "c" | "u") || id.is_empty() || js::len(id) > 64 {
        return None;
    }
    Some((mode.to_owned(), At::parse(iso)?, id.to_owned()))
}

#[derive(Serialize)]
struct Document {
    title: String,
    url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Highlight {
    id: String,
    kind: String,
    key: String,
    document: Option<Document>,
    quote: String,
    note: Option<String>,
    is_public: bool,
    created_at: At,
    updated_at: At,
}

/// The titles of those documents that are still there, by kind and key (`liveDocumentTitles`).
async fn titles(dev: &Dev, rows: &[Row]) -> Result<HashMap<(String, String), String>, Fail> {
    let mut titles = HashMap::new();
    for kind in ["blog", "news", "library"] {
        let mut keys = Vec::new();
        for row in rows {
            if row.try_get::<_, &str>(1)? == kind {
                keys.push(row.try_get::<_, String>(2)?);
            }
        }
        if keys.is_empty() {
            continue;
        }
        let sql = match kind {
            "blog" => {
                r#"select slug, title from blog_post where slug = any($1) and status = 'published'
                and "newsroomOnly" = false and "publishedAt" <= $2"#
            }
            "news" => r#"select slug, title from news_article where slug = any($1) and status::text = 'PUBLISHED'"#,
            _ => r#"select slug, title from library_document where slug = any($1) and not hidden"#,
        };
        let now = At::now();
        let args: [&dyn Arg; 2] = [&keys, &now];
        let found = dev.db.all("v1.highlights.titles", sql, if kind == "blog" { &args } else { &args[..1] }).await?;
        for row in found {
            titles.insert((kind.to_owned(), row.try_get(0)?), row.try_get(1)?);
        }
    }
    Ok(titles)
}

async fn highlights(dev: Dev) -> Result<Reply, Fail> {
    let q = read!(dev, highlights_query(&dev));
    let syncing = q.since.is_some();
    let mode = if syncing { "u" } else { "c" };
    let cursor = match q.cursor {
        None => None,
        Some(raw) => match highlight_cursor(raw).filter(|cursor| cursor.0 == mode) {
            Some(cursor) => Some(cursor),
            None => return invalid(&dev, "Invalid cursor."),
        },
    };
    let (field, beyond, way) = if syncing { (r#""updatedAt""#, ">", "asc") } else { (r#""createdAt""#, "<", "desc") };
    let mut sql = Sql::new(
        r#"select id, "docKind"::text, "docKey", exact, note, "isPublic", "createdAt", "updatedAt" from reading_highlight"#,
    );
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me}"#));
    if let Some(kind) = q.kind {
        let kind = sql.arg(kind.to_owned());
        sql.push(&format!(r#" and "docKind"::text = {kind}"#));
    }
    if let Some(visibility) = q.visibility {
        sql.push(if visibility == "public" { r#" and "isPublic""# } else { r#" and not "isPublic""# });
    }
    if let Some(has_note) = q.has_note {
        sql.push(if has_note == "true" { " and note is not null" } else { " and note is null" });
    }
    if let Some(since) = q.since {
        let since = sql.arg(since);
        sql.push(&format!(r#" and "updatedAt" > {since}"#));
    }
    if let Some((_, at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(" and ({field} {beyond} {at} or ({field} = {at} and id {beyond} {id}))"));
    }
    let limit = sql.arg(q.limit + 1);
    sql.push(&format!(" order by {field} {way}, id {way} limit {limit}"));
    let (rows, more) = page(sql.all(&dev.db, "v1.highlights").await?, q.limit);
    let titles = titles(&dev, &rows).await?;
    let data = mapped(&rows, |row| {
        let (kind, key): (String, String) = (row.try_get(1)?, row.try_get(2)?);
        let path = match kind.as_str() {
            "blog" => "/blog/",
            "news" => "/news/",
            _ => "/library/",
        };
        let document = titles
            .get(&(kind.clone(), key.clone()))
            .map(|title| Document { title: title.clone(), url: format!("https://rmhstudios.com{path}{key}") });
        Ok(Highlight {
            id: row.try_get(0)?,
            kind,
            key,
            document,
            quote: row.try_get(3)?,
            note: row.try_get(4)?,
            is_public: row.try_get(5)?,
            created_at: row.try_get(6)?,
            updated_at: row.try_get(7)?,
        })
    })?;
    let next_cursor = data.last().filter(|_| more).map(|last| {
        let at = if syncing { last.updated_at } else { last.created_at };
        b64(&format!("{mode}|{at}|{}", last.id))
    });
    dev.json(&Paged { data, next_cursor })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shelved {
    slug: String,
    title: String,
    shelf: String,
    pages: i32,
    finished_at: Option<At>,
    updated_at: At,
}

async fn shelves(dev: Dev) -> Result<Reply, Fail> {
    let shelf = read!(dev, one_of(filled(&dev, "shelf"), &["want", "reading", "read"]));
    let sql = r#"select "docSlug", title, shelf::text, pages, "finishedAt", "updatedAt" from reading_shelf_entry
        where "userId" = $1 order by "updatedAt" desc, id asc limit 500"#;
    let mut data = mapped(&dev.db.all("v1.shelves", sql, &[&dev.user_id]).await?, |row| {
        Ok(Shelved {
            slug: row.try_get(0)?,
            title: row.try_get(1)?,
            shelf: row.try_get(2)?,
            pages: row.try_get(3)?,
            finished_at: row.try_get(4)?,
            updated_at: row.try_get(5)?,
        })
    })?;
    if let Some(shelf) = shelf {
        data.retain(|entry| entry.shelf == shelf);
    }
    dev.json(&Data { data })
}

#[derive(Serialize)]
struct GoalOfYear {
    year: i64,
    goal: Option<Goal>,
}

#[derive(Serialize)]
struct Goal {
    unit: String,
    target: i32,
    books: i64,
    pages: i64,
    done: i64,
}

async fn reading_goal(dev: Dev) -> Result<Reply, Fail> {
    let year = read!(dev, whole(filled(&dev, "year"), 2000, 2200)).unwrap_or_else(|| At::now().date().0);
    let sql = r#"select unit::text, target from reading_goal where "userId" = $1 and year = $2"#;
    let number = year as i32;
    let args: [&dyn Arg; 2] = [&dev.user_id, &number];
    let Some(row) = dev.db.one("v1.goal", sql, &args).await? else {
        return dev.json(&GoalOfYear { year, goal: None });
    };
    let (unit, target): (String, i32) = (row.try_get(0)?, row.try_get(1)?);
    let first = |year: i64| At::parse(&format!("{year:04}-01-01")).ok_or_else(|| Fail::broke("no such year"));
    let (from, to) = (first(year)?, first(year + 1)?);
    let sql = r#"select count(*), coalesce(sum(pages), 0)::bigint from reading_shelf_entry
        where "userId" = $1 and shelf::text = 'read' and "finishedAt" >= $2 and "finishedAt" < $3"#;
    let args: [&dyn Arg; 3] = [&dev.user_id, &from, &to];
    let row = dev.db.one("v1.goal.read", sql, &args).await?.ok_or_else(|| Fail::broke("no sum"))?;
    let (books, pages): (i64, i64) = (row.try_get(0)?, row.try_get(1)?);
    let done = if unit == "books" { books } else { pages };
    dev.json(&GoalOfYear { year, goal: Some(Goal { unit, target, books, pages, done }) })
}

// ─── Deletions ───────────────────────────────────────────────────────────

const KINDS: [&str; 5] = ["highlight", "deck", "card", "bookmark", "shelf_entry"];

type Deletions<'a> = (&'static str, Option<At>, Option<&'a str>, i64);

fn deleted_query(dev: &Dev) -> Result<Deletions<'_>, String> {
    let kind = one_of(last(dev, "kind"), &KINDS)?.ok_or_else(|| no_option(&KINDS))?;
    let since = instant(filled(dev, "since"))?;
    let cursor = text(filled(dev, "cursor"), 0, 200)?;
    let limit = whole(filled(dev, "limit"), 1, 500)?.unwrap_or(100);
    Ok((kind, since, cursor, limit))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Tombstone {
    id: String,
    kind: &'static str,
    deleted_at: At,
}

async fn deleted(dev: Dev) -> Result<Reply, Fail> {
    let (kind, since, cursor, limit) = read!(dev, deleted_query(&dev));
    let needs = match kind {
        "deck" | "card" => "read:study",
        "bookmark" => "read:bookmarks",
        _ => "read:reading",
    };
    if !dev.has_scope(needs) {
        let message =
            format!("Deletions of kind \"{kind}\" require the \"{needs}\" scope, which this key does not have.");
        let reply = dev.error_as("insufficient_scope", &message, 403);
        return Ok(reply.header(http::HeaderName::from_static("x-accepted-scope"), needs));
    }
    let window = At::now().plus(-90 * DAY);
    if since.is_some_and(|since| since < window) {
        let message = "That sync point is older than 90 days, so deletions since then are no longer kept. Do a full \
                       resync, then sync from the time it started.";
        return Ok(dev.error_as("sync_window_expired", message, 410));
    }
    let after = match cursor {
        None => None,
        Some(raw) => {
            let read = unb64(raw).and_then(|raw| {
                let (at, id) = raw.split_once('|').filter(|(at, _)| !at.is_empty())?;
                let digits = (1..=18).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
                Some((At::parse(at)?, id.parse::<i64>().ok().filter(|_| digits)?))
            });
            match read {
                Some(after) => Some(after),
                None => return invalid(&dev, "Invalid cursor."),
            }
        }
    };
    let from = since.filter(|since| *since > window).unwrap_or(window);
    let mut sql = Sql::new(r#"select id, "entityId", "deletedAt" from sync_tombstone"#);
    let (me, of, from) = (sql.arg(dev.user_id.clone()), sql.arg(kind.to_owned()), sql.arg(from));
    sql.push(&format!(r#" where "userId" = {me} and kind = {of} and "deletedAt" > {from}"#));
    if let Some((at, id)) = after {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("deletedAt" > {at} or ("deletedAt" = {at} and id > {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by "deletedAt" asc, id asc limit {most}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.deleted").await?, limit);
    let data = mapped(&rows, |row| Ok(Tombstone { id: row.try_get(1)?, kind, deleted_at: row.try_get(2)? }))?;
    let next_cursor = match rows.last() {
        Some(last) if more => {
            let (id, at): (i64, At) = (last.try_get(0)?, last.try_get(2)?);
            Some(b64(&format!("{at}|{id}")))
        }
        _ => None,
    };
    dev.json(&Paged { data, next_cursor })
}

// ─── Decks ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Deck {
    id: String,
    title: String,
    description: Option<String>,
    is_public: bool,
    card_count: i32,
    due_count: i32,
    suspended: i32,
    updated_at: At,
}

const DECK: &str = r#"select id, title, description, "isPublic", "cardCount", "updatedAt" from flashcard_deck"#;

#[derive(Clone, Copy, Default)]
struct Due {
    now: i32,
    soon: i32,
    suspended: i32,
}

/// `dueCounts`.
async fn due_counts(dev: &Dev, ids: &[String], now: At) -> Result<HashMap<String, Due>, Fail> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let soon = now.plus(DAY);
    let sql = r#"select c."deckId",
        count(*) filter (where r.id is null or (r."suspendedAt" is null and r."dueAt" <= $1))::int,
        count(*) filter (where r."suspendedAt" is null and r."dueAt" > $1 and r."dueAt" <= $2)::int,
        count(*) filter (where r."suspendedAt" is not null)::int
        from flashcard c left join flashcard_review r on r."cardId" = c.id and r."userId" = $3
        where c."deckId" = any($4) and not (c.kind = 'cloze' and c."sourceId" is null)
        and not (c.kind = 'occlusion' and c."sourceId" is null) group by c."deckId""#;
    let args: [&dyn Arg; 4] = [&now, &soon, &dev.user_id, &ids];
    let mut counts = HashMap::new();
    for row in dev.db.all("v1.decks.due", sql, &args).await? {
        let due = Due { now: row.try_get(1)?, soon: row.try_get(2)?, suspended: row.try_get(3)? };
        counts.insert(row.try_get(0)?, due);
    }
    Ok(counts)
}

async fn shown_decks(dev: &Dev, rows: &[Row]) -> Result<Vec<Deck>, Fail> {
    let ids = rows.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let counts = due_counts(dev, &ids, At::now()).await?;
    mapped(rows, |row| {
        let id: String = row.try_get(0)?;
        let due = counts.get(&id).copied().unwrap_or_default();
        Ok(Deck {
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            is_public: row.try_get(3)?,
            card_count: row.try_get(4)?,
            due_count: due.now,
            suspended: due.suspended,
            updated_at: row.try_get(5)?,
            id,
        })
    })
}

fn page_query(dev: &Dev) -> Result<(i64, Option<&str>), String> {
    let limit = whole(last(dev, "limit"), 1, 100)?.unwrap_or(20);
    Ok((limit, text(last(dev, "cursor"), 1, 200)?))
}

async fn decks(dev: Dev) -> Result<Reply, Fail> {
    let (limit, cursor) = read!(dev, page_query(&dev));
    let mut sql = Sql::new(DECK);
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me}"#));
    if let Some(cursor) = cursor {
        let at = unb64(cursor).and_then(|raw| {
            let (at, id) = raw.split_once('|').filter(|(at, _)| !at.is_empty())?;
            let id = Some(id).filter(|id| !id.is_empty() && js::len(id) <= 64)?;
            Some((At::parse(at)?, id.to_owned()))
        });
        let Some((at, id)) = at else { return invalid(&dev, "Invalid cursor.") };
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("updatedAt" < {at} or ("updatedAt" = {at} and id < {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by "updatedAt" desc, id desc limit {most}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.decks").await?, limit);
    let data = shown_decks(&dev, &rows).await?;
    let next_cursor = data.last().filter(|_| more).map(|last| b64(&format!("{}|{}", last.updated_at, last.id)));
    dev.json(&Paged { data, next_cursor })
}

fn deck_not_found(dev: &Dev) -> Result<Reply, Fail> {
    Ok(dev.error_as("not_found", "Deck not found.", 404))
}

/// `deckPath`: the id as the router hands it over, of 1 to 64 units.
fn deck_id(dev: &Dev) -> Result<String, String> {
    Ok(text(Some(dev.param("id")), 1, 64)?.unwrap_or_default().to_owned())
}

async fn owns_deck(dev: &Dev, id: &str) -> Result<bool, Fail> {
    let sql = r#"select id from flashcard_deck where id = $1 and "userId" = $2"#;
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    Ok(dev.db.one("v1.decks.owned", sql, &args).await?.is_some())
}

async fn deck(dev: Dev) -> Result<Reply, Fail> {
    let id = read!(dev, deck_id(&dev));
    let sql = format!(r#"{DECK} where id = $1 and "userId" = $2"#);
    let args: [&dyn Arg; 2] = [&id, &dev.user_id];
    let rows = dev.db.all("v1.decks.one", &sql, &args).await?;
    match shown_decks(&dev, &rows).await?.pop() {
        Some(deck) => dev.json(&deck),
        None => deck_not_found(&dev),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DueNow {
    deck_id: String,
    due_now: i32,
    due_next24h: i32,
    as_of: At,
}

async fn due(dev: Dev) -> Result<Reply, Fail> {
    let id = read!(dev, deck_id(&dev));
    let now = At::now();
    if !owns_deck(&dev, &id).await? {
        return deck_not_found(&dev);
    }
    let counts = due_counts(&dev, std::slice::from_ref(&id), now).await?;
    let due = counts.get(&id).copied().unwrap_or_default();
    dev.json(&DueNow { deck_id: id, due_now: due.now, due_next24h: due.soon, as_of: now })
}

#[derive(Serialize)]
struct Picture {
    url: String,
    alt: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sound {
    url: String,
    transcript: String,
    duration_ms: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: String,
    kind: String,
    front: String,
    back: String,
    position: i32,
    external_id: Option<String>,
    front_image: Option<Picture>,
    back_image: Option<Picture>,
    front_sound: Option<Sound>,
    back_sound: Option<Sound>,
    occlusion: Option<Occlusion>,
}

#[derive(Serialize)]
struct Occlusion {
    mode: String,
    masks: Vec<Mask>,
}

#[derive(Serialize)]
struct Mask {
    id: f64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    label: String,
}

/// `readOcclusion` (`checkOcclusion` in `lib/study/occlusion.ts`): a stored value that is no occlusion is none.
fn occlusion(value: &Json) -> Option<Occlusion> {
    const MOST_ID: f64 = 1_000_000.0;
    const SLACK: f64 = 1e-6;
    let mode = value.get("mode")?.as_str().filter(|mode| matches!(*mode, "hide-all" | "hide-one"))?;
    let list = value.get("masks")?.as_array().filter(|list| (1..=20).contains(&list.len()))?;
    let mut given = HashSet::new();
    let mut top = 0.0_f64;
    for raw in list {
        raw.as_object()?;
        match raw.get("id") {
            None | Some(Json::Null) => {}
            Some(id) => {
                let id = id.as_f64().filter(|id| id.fract() == 0.0 && *id >= 1.0 && *id <= MOST_ID)?;
                if !given.insert(id as u64) {
                    return None;
                }
                top = top.max(id);
            }
        }
    }
    let mut masks = Vec::new();
    for raw in list {
        let side = |name: &str| raw.get(name)?.as_f64().filter(|n| n.is_finite());
        let (x, y, w, h) = (side("x")?, side("y")?, side("w")?, side("h")?);
        let label = js::trim(raw.get("label")?.as_str()?);
        if label.is_empty() || js::len(label) > 200 {
            return None;
        }
        let round = |v: f64| (v * 10_000.0 + 0.5).floor() / 10_000.0;
        let (x, y, w, h) = (round(x), round(y), round(w), round(h));
        if x < 0.0 || y < 0.0 || x + w > 1.0 + SLACK || y + h > 1.0 + SLACK {
            return None;
        }
        if w < 0.02 - SLACK || h < 0.02 - SLACK {
            return None;
        }
        let id = raw.get("id").and_then(Json::as_f64).unwrap_or_else(|| {
            top += 1.0;
            top
        });
        masks.push(Mask { id, x, y, w, h, label: label.to_owned() });
    }
    Some(Occlusion { mode: mode.to_owned(), masks })
}

fn card(row: &Row) -> Result<Card, Fail> {
    let text = |name: &str| row.try_get::<_, Option<String>>(name);
    let filled = |name: &str| text(name).map(|value| value.filter(|value| !value.is_empty()));
    let picture = |url: &str, alt: &str| -> Result<Option<Picture>, Fail> {
        let alt = text(alt)?.unwrap_or_default();
        Ok(filled(url)?.map(|url| Picture { url, alt }))
    };
    let sound = |url: &str, said: &str, ms: &str| -> Result<Option<Sound>, Fail> {
        let transcript = text(said)?.unwrap_or_default();
        let duration_ms = row.try_get::<_, Option<i32>>(ms)?.unwrap_or(0);
        Ok(filled(url)?.map(|url| Sound { url, transcript, duration_ms }))
    };
    let kind: String = row.try_get("kind")?;
    let stored: Option<Json> = row.try_get("occlusion")?;
    Ok(Card {
        id: row.try_get("id")?,
        front: row.try_get("front")?,
        back: row.try_get("back")?,
        position: row.try_get("position")?,
        external_id: row.try_get("externalId")?,
        front_image: picture("frontImageUrl", "frontImageAlt")?,
        back_image: picture("backImageUrl", "backImageAlt")?,
        front_sound: sound("frontSoundUrl", "frontSoundText", "frontSoundMs")?,
        back_sound: sound("backSoundUrl", "backSoundText", "backSoundMs")?,
        occlusion: stored.filter(|_| kind == "occlusion").as_ref().and_then(occlusion),
        kind,
    })
}

async fn cards(dev: Dev) -> Result<Reply, Fail> {
    let id = read!(dev, deck_id(&dev));
    let (limit, cursor) = read!(dev, page_query(&dev));
    let since = read!(dev, instant(filled(&dev, "since")));
    let after = match cursor {
        None => None,
        Some(raw) => {
            let read = unb64(raw).and_then(|raw| {
                let (position, id) = raw.split_once('|').filter(|(position, _)| !position.is_empty())?;
                let digits = position.len() <= 9 && position.bytes().all(|b| b.is_ascii_digit());
                let id = Some(id).filter(|id| !id.is_empty() && js::len(id) <= 64)?;
                Some((position.parse::<i32>().ok().filter(|_| digits)?, id.to_owned()))
            });
            match read {
                Some(after) => Some(after),
                None => return invalid(&dev, "Invalid cursor."),
            }
        }
    };
    if !owns_deck(&dev, &id).await? {
        return deck_not_found(&dev);
    }
    let mut sql = Sql::new(
        r#"select id, kind, front, back, position, "externalId", occlusion, "frontImageUrl", "frontImageAlt",
        "backImageUrl", "backImageAlt", "frontSoundUrl", "frontSoundText", "frontSoundMs", "backSoundUrl",
        "backSoundText", "backSoundMs" from flashcard"#,
    );
    let deck = sql.arg(id);
    sql.push(&format!(r#" where "deckId" = {deck} and "sourceId" is null"#));
    if let Some(since) = since {
        let since = sql.arg(since);
        sql.push(&format!(r#" and "createdAt" > {since}"#));
    }
    if let Some((position, id)) = after {
        let (position, id) = (sql.arg(position), sql.arg(id));
        sql.push(&format!(" and (position > {position} or (position = {position} and id > {id}))"));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(" order by position asc, id asc limit {most}"));
    let (rows, more) = page(sql.all(&dev.db, "v1.decks.cards").await?, limit);
    let data = mapped(&rows, card)?;
    let next_cursor = data.last().filter(|_| more).map(|last| b64(&format!("{}|{}", last.position, last.id)));
    dev.json(&Paged { data, next_cursor })
}

// ─── Games ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Played {
    game_id: String,
    total_minutes: i64,
    last_played_at: At,
    minutes_last7_days: i64,
    minutes_last30_days: i64,
}

/// `loadPlaytime`.
async fn playtime(dev: &Dev, member: &str) -> Result<Vec<Played>, Fail> {
    let today = At::now().0.div_euclid(DAY) * DAY;
    let (week, month) = (At(today - 6 * DAY), At(today - 29 * DAY));
    // The days are a `date` column, compared with the first instant of one.
    let sql = r#"select p."gameId", p."totalSeconds", p."lastPlayedAt",
        coalesce(sum(d.seconds) filter (where d.day >= $2::timestamp::date), 0)::bigint,
        coalesce(sum(d.seconds), 0)::bigint
        from game_playtime p left join game_playtime_day d
            on d."userId" = p."userId" and d."gameId" = p."gameId" and d.day >= $3::timestamp::date
        where p."userId" = $1 group by p."gameId", p."totalSeconds", p."lastPlayedAt"
        order by p."lastPlayedAt" desc, p."gameId" asc"#;
    let args: [&dyn Arg; 3] = [&member, &week, &month];
    let minutes = |seconds: i64| seconds.max(0) / 60;
    mapped(&dev.db.all("v1.games.playtime", sql, &args).await?, |row| {
        Ok(Played {
            game_id: row.try_get(0)?,
            total_minutes: minutes(row.try_get::<_, i32>(1)?.into()),
            last_played_at: row.try_get(2)?,
            minutes_last7_days: minutes(row.try_get(3)?),
            minutes_last30_days: minutes(row.try_get(4)?),
        })
    })
}

async fn my_games(dev: Dev) -> Result<Reply, Fail> {
    let data = playtime(&dev, &dev.user_id).await?;
    dev.json(&Data { data })
}

fn trackable(dev: &Dev, id: &str) -> bool {
    dev.build.developer.trackable.iter().any(|known| known == id)
}

#[derive(Serialize)]
struct Minutes {
    date: String,
    minutes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Days {
    game_id: String,
    from: String,
    to: String,
    data: Vec<Minutes>,
}

async fn game_days(dev: Dev) -> Result<Reply, Fail> {
    let game = dev.param("gameId").to_owned();
    if !trackable(&dev, &game) {
        return Ok(dev.error_as("not_found", "Game not found.", 404));
    }
    let (from, to) = (dev.query().first("from"), dev.query().first("to"));
    if [from, to].into_iter().flatten().any(|day| !is_day(day)) {
        return invalid(&dev, "`from` and `to` must be ISO dates, YYYY-MM-DD.");
    }
    let today = At(At::now().0.div_euclid(DAY) * DAY);
    let to = to.and_then(At::parse).unwrap_or(today);
    let from = from.and_then(At::parse).unwrap_or(to.plus(-29 * DAY));
    if from > to {
        return invalid(&dev, "`from` must not be after `to`.");
    }
    if (to.0 - from.0) / DAY + 1 > 90 {
        return invalid(&dev, "The range may cover at most 90 days.");
    }
    let sql = r#"select day, seconds from game_playtime_day where "userId" = $1 and "gameId" = $2
        and day >= $3::timestamp::date and day <= $4::timestamp::date"#;
    let args: [&dyn Arg; 4] = [&dev.user_id, &game, &from, &to];
    let mut seconds: HashMap<String, i64> = HashMap::new();
    for row in dev.db.all("v1.games.days", sql, &args).await? {
        *seconds.entry(day_text(row.try_get(0)?)).or_default() += i64::from(row.try_get::<_, i32>(1)?);
    }
    let data = (0..=(to.0 - from.0) / DAY)
        .map(|n| {
            let date = day_text(from.plus(n * DAY));
            let minutes = seconds.get(&date).copied().unwrap_or(0).max(0) / 60;
            Minutes { date, minutes }
        })
        .collect();
    dev.json(&Days { game_id: game, from: day_text(from), to: day_text(to), data })
}

/// `resolveVisiblePlaytimeOwner`: whose playtime the key's owner may read by this handle. A hidden one and an
/// unknown one are the same answer.
async fn plays_for(dev: &Dev) -> Result<Option<String>, Fail> {
    let handle = dev.param("handle");
    let handle = handle.strip_prefix('@').unwrap_or(handle).to_lowercase();
    let sql = r#"select id, "playtimePrivacy"::text, "bannedUntil", "deletionScheduledAt" from "user"
        where handle = $1"#;
    let Some(row) = dev.db.one("v1.games.owner", sql, &[&handle]).await? else { return Ok(None) };
    let owner: String = row.try_get(0)?;
    if owner == dev.user_id {
        return Ok(Some(owner));
    }
    let banned = row.try_get::<_, Option<At>>(2)?.is_some_and(|until| until > At::now());
    if banned || row.try_get::<_, Option<At>>(3)?.is_some() {
        return Ok(None);
    }
    let blocked = r#"select id from user_block where ("blockerId" = $1 and "blockedId" = $2)
        or ("blockerId" = $2 and "blockedId" = $1) limit 1"#;
    let args: [&dyn Arg; 2] = [&dev.user_id, &owner];
    if dev.db.one("v1.games.blocked", blocked, &args).await?.is_some() {
        return Ok(None);
    }
    let setting: Option<String> = row.try_get(1)?;
    let seen = match setting.as_deref() {
        Some("public") => true,
        Some("followers") => {
            let sql = r#"select id from follow where "followerId" = $1 and "followingId" = $2 limit 1"#;
            dev.db.one("v1.games.follows", sql, &args).await?.is_some()
        }
        _ => false,
    };
    Ok(seen.then_some(owner))
}

async fn their_games(dev: Dev) -> Result<Reply, Fail> {
    let Some(owner) = plays_for(&dev).await? else {
        return Ok(dev.error_as("not_found", "User not found.", 404));
    };
    let data = playtime(&dev, &owner).await?;
    dev.json(&Data { data })
}

/// `parsePage` with a ceiling of 100.
fn wide_page(dev: &Dev) -> (i64, Option<&str>) {
    let asked = dev.query().first("limit").filter(|limit| !limit.is_empty()).map_or(Some(20.0), js::parse_int);
    let limit = asked.filter(|limit| limit.is_finite() && *limit > 0.0).unwrap_or(20.0).min(100.0);
    (limit as i64, dev.query().first("cursor").filter(|cursor| !cursor.is_empty()))
}

/// `[a-z0-9][a-z0-9-]{0,63}`.
fn is_game_id(id: &str) -> bool {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    (1..=64).contains(&id.len()) && plain(id.as_bytes()[0]) && id.bytes().all(|b| plain(b) || b == b'-')
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Unlocked {
    id: String,
    game_id: Option<String>,
    title: String,
    unlocked_at: At,
    rarity_percent: Option<f64>,
}

async fn achievements(dev: Dev) -> Result<Reply, Fail> {
    let (limit, raw) = wide_page(&dev);
    let game = dev.query().first("gameId");
    if game.is_some_and(|game| !is_game_id(game)) {
        return invalid(&dev, "Invalid `gameId`.");
    }
    if game.is_some_and(|game| !trackable(&dev, game)) {
        return invalid(&dev, "Unknown game.");
    }
    let cursor = match raw {
        None => None,
        Some(raw) => {
            let text = buffer(raw);
            let read = text.split_once(':').and_then(|(ms, id)| {
                let digits = (1..=15).contains(&ms.len()) && ms.bytes().all(|b| b.is_ascii_digit());
                let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
                let id = Some(id).filter(|id| (1..=64).contains(&id.len()) && id.bytes().all(word))?;
                Some((At(ms.parse().ok().filter(|_| digits)?), id.to_owned()))
            });
            match read {
                Some(cursor) => Some(cursor),
                None => return invalid(&dev, "Invalid cursor."),
            }
        }
    };
    let groups = &dev.build.developer.achievement_groups;
    let group = game.map(|game| groups.iter().find(|(id, _)| id == game).map(|(_, group)| group.as_str()));
    let listed: Vec<String> = dev
        .build
        .achievements
        .iter()
        .filter(|def| !def.secret)
        .filter(|def| match group {
            None => true,
            Some(group) => group.is_some() && def.group.as_deref() == group,
        })
        .map(|def| def.id.clone())
        .collect();
    if listed.is_empty() {
        return dev.json(&Paged::<Unlocked> { data: Vec::new(), next_cursor: None });
    }
    let mut sql = Sql::new(r#"select id, "achievementId", "unlockedAt" from user_achievement"#);
    let (me, listed) = (sql.arg(dev.user_id.clone()), sql.arg(listed));
    sql.push(&format!(r#" where "userId" = {me} and "achievementId" = any({listed}) and "unlockedAt" is not null"#));
    if let Some((at, id)) = cursor {
        let (at, id) = (sql.arg(at), sql.arg(id));
        sql.push(&format!(r#" and ("unlockedAt" < {at} or ("unlockedAt" = {at} and id < {id}))"#));
    }
    let most = sql.arg(limit + 1);
    sql.push(&format!(r#" order by "unlockedAt" desc, id desc limit {most}"#));
    let (rows, more) = page(sql.all(&dev.db, "v1.achievements").await?, limit);
    let ids = rows.iter().map(|row| row.try_get(1)).collect::<Result<Vec<String>, _>>()?;
    let mut rarity: HashMap<String, f64> = HashMap::new();
    if !ids.is_empty() {
        let sql = r#"select "achievementId", pct from achievement_rarity where "achievementId" = any($1)"#;
        for row in dev.db.all("v1.achievements.rarity", sql, &[&ids]).await? {
            rarity.insert(row.try_get(0)?, row.try_get(1)?);
        }
    }
    let mut data = Vec::new();
    for row in &rows {
        let id: String = row.try_get(1)?;
        let Some(def) = dev.build.achievements.iter().find(|def| def.id == id && !def.secret) else { continue };
        let game_id = def.group.as_ref().and_then(|group| groups.iter().rev().find(|(_, of)| of == group));
        let pct = rarity.get(&id).copied().filter(|pct| pct.is_finite() && *pct >= 0.0);
        data.push(Unlocked {
            game_id: game_id.map(|(game, _)| game.clone()),
            title: def.name.clone(),
            unlocked_at: row.try_get(2)?,
            rarity_percent: pct.map(|pct| (pct * 10_000.0 + 0.5).floor() / 100.0),
            id,
        });
    }
    let next_cursor = match rows.last() {
        Some(last) if more => {
            let (id, at): (String, At) = (last.try_get(0)?, last.try_get(2)?);
            Some(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{}:{id}", at.0)))
        }
        _ => None,
    };
    dev.json(&Paged { data, next_cursor })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Best {
    game_id: String,
    game_title: String,
    score: i32,
    previous_score: Option<i32>,
    achieved_at: At,
}

async fn personal_bests(dev: Dev) -> Result<Reply, Fail> {
    let (limit, raw) = wide_page(&dev);
    let game = dev.query().first("gameId");
    let since = dev.query().first("since");
    if game.is_some_and(|game| !is_game_id(game)) || since.is_some_and(|since| !is_datetime(since, false)) {
        return invalid(&dev, "Invalid `gameId` or `since`.");
    }
    if game.is_some_and(|game| !trackable(&dev, game)) {
        return invalid(&dev, "Unknown game.");
    }
    let cursor = match raw {
        None => None,
        Some(raw) => match Some(buffer(raw)).filter(|id| is_game_id(id)) {
            Some(cursor) => Some(cursor),
            None => return invalid(&dev, "Invalid cursor."),
        },
    };
    let mut sql =
        Sql::new(r#"select distinct on ("gameId") "gameId", score, previous, "createdAt" from game_personal_best"#);
    let me = sql.arg(dev.user_id.clone());
    sql.push(&format!(r#" where "userId" = {me}"#));
    if let Some(game) = game {
        let game = sql.arg(game.to_owned());
        sql.push(&format!(r#" and "gameId" = {game}"#));
    } else if let Some(cursor) = cursor {
        let cursor = sql.arg(cursor);
        sql.push(&format!(r#" and "gameId" > {cursor}"#));
    }
    sql.push(r#" order by "gameId" asc, "createdAt" desc, id desc"#);
    let since = since.and_then(At::parse);
    let titles = &dev.build.developer.game_titles;
    let mut data = Vec::new();
    for row in sql.all(&dev.db, "v1.personalBests").await? {
        let achieved_at: At = row.try_get(3)?;
        if since.is_some_and(|since| achieved_at < since) {
            continue;
        }
        let game_id: String = row.try_get(0)?;
        data.push(Best {
            game_title: titles.get(&game_id).unwrap_or(&game_id).clone(),
            score: row.try_get(1)?,
            previous_score: row.try_get(2)?,
            achieved_at,
            game_id,
        });
    }
    let more = data.len() as i64 > limit;
    data.truncate(limit as usize);
    let next_cursor =
        data.last().filter(|_| more).map(|last| base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&last.game_id));
    dev.json(&Paged { data, next_cursor })
}
