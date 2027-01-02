//! RMHType's own pages (`lib/rmhtype/api`): saved texts, key counts, lessons, progress, the daily run, ghosts and
//! challenges. Sending a challenge stays Node's, which tells the other member, and so does the practice test, whose
//! words are Node's alone.

use std::collections::{HashMap, HashSet};

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::cache::Keep;
use crate::db::{Arg, Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, DAY, Json as Any};
use crate::limit::{Limit, READ, WRITE};
use crate::play_lists::{Lesson, Passage};
use crate::reply::{Json, Reply};
use crate::valid::{Fields, No, array, boolean, integer, object, one_of, text};
use crate::{App, visible};

pub fn endpoints() -> Vec<Endpoint> {
    const KEYSTATS: Limit = Limit::new("rmhtype-keystats", 60.0, 60_000).by_member();
    const TEXT_RUN: Limit = Limit::new("rmhtype-text-run", 60.0, 60_000).by_member();
    vec![
        endpoint(Method::GET, "/api/rmhtype/texts", texts).limit(READ),
        endpoint(Method::POST, "/api/rmhtype/texts", create_text).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtype/texts/$textId", one_text).limit(READ),
        endpoint(Method::PATCH, "/api/rmhtype/texts/$textId", update_text).limit(WRITE),
        endpoint(Method::DELETE, "/api/rmhtype/texts/$textId", delete_text).limit(WRITE),
        endpoint(Method::POST, "/api/rmhtype/texts/$textId/runs", text_run).limit(TEXT_RUN),
        endpoint(Method::GET, "/api/rmhtype/keystats", key_stats).limit(READ),
        endpoint(Method::POST, "/api/rmhtype/keystats", record_key_stats).limit(KEYSTATS),
        endpoint(Method::DELETE, "/api/rmhtype/keystats", clear_key_stats).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtype/lessons/progress", lessons).limit(READ),
        endpoint(Method::POST, "/api/rmhtype/lessons/progress", record_lesson).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtype/progress", progress).limit(READ),
        endpoint(Method::GET, "/api/rmhtype/progress/runs", runs).limit(READ),
        endpoint(Method::GET, "/api/rmhtype/daily", daily).limit(READ),
        endpoint(Method::POST, "/api/rmhtype/daily/start", start_daily).limit(WRITE),
        endpoint(Method::POST, "/api/rmhtype/daily/finish", finish_daily).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtype/daily/leaderboard", daily_board).limit(READ),
        endpoint(Method::GET, "/api/rmhtype/ghosts/$passageId", ghost).limit(READ),
        endpoint(Method::DELETE, "/api/rmhtype/ghosts", clear_ghosts).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtype/challenges", challenges).limit(READ),
        endpoint(Method::POST, "/api/rmhtype/challenges/$id/decline", decline).limit(WRITE),
        endpoint(Method::GET, "/api/rmhtype/challenges/mutuals", mutuals).limit(READ),
        endpoint(Method::GET, "/api/rmhtype/challenges/runs", challengeable).limit(READ),
        endpoint(Method::PUT, "/api/rmhtype/challenges/settings", challenge_settings).limit(WRITE),
    ]
}

/// `MAX_WPM`.
const MAX_WPM: f64 = 250.0;

/// `Math.round(value * 10) / 10`.
fn round1(value: f64) -> f64 {
    (value * 10.0 + 0.5).floor() / 10.0
}

/// `z.number().min(…).max(…)`.
fn number(value: &Any, least: f64, most: f64) -> Result<f64, No> {
    value.as_f64().filter(|n| n.is_finite() && *n >= least && *n <= most).ok_or(No)
}

async fn lock(tx: &Tx, key: String) -> Result<(), Fail> {
    tx.all("lock.key", "select pg_advisory_xact_lock(hashtext($1))::text", &[&key]).await?;
    Ok(())
}

#[derive(Serialize)]
struct Deleted {
    deleted: usize,
}

// ── Saved texts (`texts.server.ts`) ────────────────────────────────────────

const MOST_TEXTS: i64 = 50;
const MOST_RUNS: i64 = 50;
const NO_TEXT: &str = "Text not found";

/// Control characters other than the line break, the line and paragraph separators, and bidi overrides.
fn is_refused(c: char) -> bool {
    matches!(c, '\u{0}'..='\u{9}' | '\u{b}'..='\u{1f}' | '\u{7f}'..='\u{9f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `normaliseTextTitle`.
fn title_of(raw: &str) -> Option<String> {
    // Tabs and the other breaks of a line are space in a title.
    if raw.chars().any(|c| is_refused(c) && !matches!(c, '\u{9}' | '\u{b}'..='\u{d}')) {
        return None;
    }
    Some(js::one_line(raw)).filter(|title| (1..=80).contains(&js::len(title)))
}

/// `normaliseTextBody`.
fn body_of(raw: &str) -> Option<String> {
    let value = raw.replace("\r\n", "\n").replace('\r', "\n").replace('\t', "  ");
    let value = js::trim(&value);
    (!value.chars().any(is_refused) && (20..=3000).contains(&js::len(value))).then(|| value.to_owned())
}

/// The two fields as a schema takes them, already made normal.
fn title_field(value: &Any) -> Result<String, No> {
    title_of(text(0..=320)(value)?).ok_or(No)
}

fn body_field(value: &Any) -> Result<String, No> {
    body_of(text(0..=6000)(value)?).ok_or(No)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Text {
    id: String,
    title: String,
    best_wpm: Option<f64>,
    best_accuracy: Option<f64>,
    runs: i32,
    last_run_at: Option<At>,
    updated_at: At,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<String>,
}

const SUMMARY: &str = r#"id, title, "bestWpm", "bestAccuracy", runs, "lastRunAt", "updatedAt""#;

fn summary(row: &Row) -> Result<Text, Fail> {
    Ok(Text {
        id: row.try_get(0)?,
        title: row.try_get(1)?,
        best_wpm: row.try_get(2)?,
        best_accuracy: row.try_get(3)?,
        runs: row.try_get(4)?,
        last_run_at: row.try_get(5)?,
        updated_at: row.try_get(6)?,
        body: None,
    })
}

fn detail(row: &Row) -> Result<Text, Fail> {
    Ok(Text { body: Some(row.try_get(7)?), ..summary(row)? })
}

#[derive(Serialize)]
struct Texts {
    texts: Vec<Text>,
}

async fn texts(ctx: Ctx, (): ()) -> Result<Json<Texts>, Fail> {
    let sql =
        format!(r#"select {SUMMARY} from rmhtype_text where "userId" = $1 order by "updatedAt" desc, id limit 50"#);
    let rows = ctx.db.all("rmhTypeText.list", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Texts { texts: rows.iter().map(summary).collect::<Result<_, _>>()? }))
}

struct NewText {
    title: String,
    body: String,
}

impl Input for NewText {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(NewText { title: fields.must("title", title_field)?, body: fields.must("body", body_field)? })
    }
}

#[derive(Serialize)]
struct OneText {
    text: Text,
}

async fn create_text(ctx: Ctx, new: NewText) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let tx = ctx.db.begin().await?;
    lock(&tx, format!("rmhtype-texts:{me}")).await?;
    let sql = r#"select count(*) from rmhtype_text where "userId" = $1"#;
    let row = tx.one("rmhTypeText.count", sql, &[me]).await?;
    if row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? >= MOST_TEXTS {
        return Ok(Reply::error(409, "You can keep up to 50 texts"));
    }
    let sql = format!(
        r#"insert into rmhtype_text (id, "userId", title, body, runs, "createdAt", "updatedAt")
        values ($1, $2, $3, $4, 0, $5, $5) returning {SUMMARY}, body"#
    );
    let (id, now) = (cuid(), At::now());
    let row = tx.one("rmhTypeText.create", &sql, &[&id, me, &new.title, &new.body, &now]).await?;
    let text = detail(&row.ok_or_else(|| Fail::broke("nothing was written"))?)?;
    tx.commit().await?;
    Ok(Reply::json(&OneText { text })?.status(StatusCode::CREATED))
}

fn is_text_id(id: &str) -> bool {
    (1..=40).contains(&js::points(id))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run {
    id: String,
    wpm: f64,
    accuracy: f64,
    time_ms: i32,
    created_at: At,
}

#[derive(Serialize)]
struct Detail {
    text: Text,
    runs: Vec<Run>,
}

async fn one_text(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("textId"));
    if !is_text_id(id) {
        return Ok(Reply::error(404, NO_TEXT));
    }
    let sql = format!(r#"select {SUMMARY}, body from rmhtype_text where id = $1 and "userId" = $2 limit 1"#);
    let Some(row) = ctx.db.one("rmhTypeText.one", &sql, &[&id, me]).await? else {
        return Ok(Reply::error(404, NO_TEXT));
    };
    let text = detail(&row)?;
    let sql = r#"select id, wpm, accuracy, "timeMs", "createdAt" from rmhtype_text_run
        where "textId" = $1 and "userId" = $2 order by "createdAt" desc, id desc limit $3"#;
    let rows = ctx.db.all("rmhTypeTextRun.ofText", sql, &[&id, me, &MOST_RUNS]).await?;
    let mut runs = rows
        .iter()
        .map(|row| {
            Ok(Run {
                id: row.try_get(0)?,
                wpm: row.try_get(1)?,
                accuracy: row.try_get(2)?,
                time_ms: row.try_get(3)?,
                created_at: row.try_get(4)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    runs.reverse();
    Reply::json(&Detail { text, runs })
}

struct TextChange {
    title: Option<String>,
    body: Option<String>,
}

impl Input for TextChange {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let change = TextChange { title: fields.maybe("title", title_field)?, body: fields.maybe("body", body_field)? };
        if change.title.is_none() && change.body.is_none() { Err(Invalid::Body) } else { Ok(change) }
    }
}

#[derive(Serialize)]
struct Updated {
    text: Text,
    reset: bool,
}

async fn update_text(ctx: Ctx, change: TextChange) -> Result<Reply, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("textId").to_owned());
    if !is_text_id(&id) {
        return Ok(Reply::error(404, NO_TEXT));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select body from rmhtype_text where id = $1 and "userId" = $2 limit 1"#;
    let Some(current) = tx.one("rmhTypeText.body", sql, &[&id, me]).await? else {
        return Ok(Reply::error(404, NO_TEXT));
    };
    let current: String = current.try_get(0)?;
    let body = change.body.filter(|body| *body != current);
    let reset = body.is_some();
    if reset {
        let sql = r#"delete from rmhtype_text_run where "textId" = $1 and "userId" = $2"#;
        tx.all("rmhTypeTextRun.reset", sql, &[&id, me]).await?;
        let sql = r#"delete from rmhtype_ghost where "userId" = $1 and "passageId" = $2"#;
        tx.all("rmhTypeGhost.ofText", sql, &[me, &format!("text:{id}")]).await?;
    }
    let row = if change.title.is_none() && !reset {
        // Nothing differs, so nothing is written, not even the time.
        let sql = format!("select {SUMMARY}, body from rmhtype_text where id = $1");
        tx.one("rmhTypeText.unchanged", &sql, &[&id]).await?
    } else {
        let sql = format!(
            r#"update rmhtype_text set title = coalesce($2, title), body = coalesce($3, body),
                "bestWpm" = case when $4 then null else "bestWpm" end,
                "bestAccuracy" = case when $4 then null else "bestAccuracy" end,
                runs = case when $4 then 0 else runs end,
                "lastRunAt" = case when $4 then null else "lastRunAt" end,
                "updatedAt" = $5
            where id = $1 returning {SUMMARY}, body"#
        );
        tx.one("rmhTypeText.update", &sql, &[&id, &change.title, &body, &reset, &At::now()]).await?
    };
    let text = detail(&row.ok_or_else(|| Fail::broke("the text is gone"))?)?;
    tx.commit().await?;
    Reply::json(&Updated { text, reset })
}

#[derive(Serialize)]
struct Gone {
    deleted: bool,
}

async fn delete_text(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("textId"));
    if !is_text_id(id) {
        return Ok(Reply::error(404, NO_TEXT));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from rmhtype_text where id = $1 and "userId" = $2 returning id"#;
    if tx.all("rmhTypeText.delete", sql, &[&id, me]).await?.is_empty() {
        return Ok(Reply::error(404, NO_TEXT));
    }
    let sql = r#"delete from rmhtype_ghost where "userId" = $1 and "passageId" = $2"#;
    tx.all("rmhTypeGhost.ofText", sql, &[me, &format!("text:{id}")]).await?;
    tx.commit().await?;
    Reply::json(&Gone { deleted: true })
}

struct Figures {
    wpm: f64,
    accuracy: f64,
    time_ms: i64,
    typed: i64,
    samples: Option<Vec<i64>>,
}

impl Input for Figures {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let step = integer(0..=js::MAX_SAFE_INTEGER);
        Ok(Figures {
            wpm: fields.must("wpm", |v| number(v, 0.0, MAX_WPM))?,
            accuracy: fields.must("accuracy", |v| number(v, 0.0, 100.0))?,
            time_ms: fields.must("timeMs", integer(1..=js::MAX_SAFE_INTEGER))?,
            typed: fields.must("typedLength", integer(1..=3000))?,
            samples: fields.maybe("samples", array(1..=2400, step))?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ran {
    text: Text,
    new_best: bool,
    ghost: &'static str,
}

async fn text_run(ctx: Ctx, run: Figures) -> Result<Reply, Fail> {
    let (me, id) = (&ctx.me()?.id, ctx.param("textId").to_owned());
    if !is_text_id(&id) {
        return Ok(Reply::error(404, NO_TEXT));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"select body from rmhtype_text where id = $1 and "userId" = $2 limit 1"#;
    let Some(row) = tx.one("rmhTypeText.body", sql, &[&id, me]).await? else {
        return Ok(Reply::error(404, NO_TEXT));
    };
    let length = js::len(&row.try_get::<_, String>(0)?) as i64;
    // `validateTextRun`: never faster than the gross speed of what was typed.
    let gross = run.typed as f64 / 5.0 / (run.time_ms as f64 / 60_000.0);
    if run.typed > length || run.wpm > gross * 1.01 + 0.1 {
        return Ok(Reply::error(400, "Invalid run"));
    }
    let sql = r#"insert into rmhtype_text_run (id, "textId", "userId", wpm, accuracy, "timeMs", "createdAt")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let (run_id, now) = (cuid(), At::now());
    tx.all("rmhTypeTextRun.create", sql, &[&run_id, &id, me, &run.wpm, &run.accuracy, &run.time_ms, &now]).await?;
    let sql = r#"delete from rmhtype_text_run where id in (select id from rmhtype_text_run
        where "textId" = $1 and "userId" = $2 order by "createdAt" desc, id desc offset $3)"#;
    tx.all("rmhTypeTextRun.trim", sql, &[&id, me, &MOST_RUNS]).await?;
    let sql = r#"update rmhtype_text set "bestWpm" = $3, "updatedAt" = $4
        where id = $1 and "userId" = $2 and ("bestWpm" is null or "bestWpm" < $3) returning id"#;
    let new_best = !tx.all("rmhTypeText.bestWpm", sql, &[&id, me, &run.wpm, &At::now()]).await?.is_empty();
    let sql = r#"update rmhtype_text set "bestAccuracy" = $3, "updatedAt" = $4
        where id = $1 and "userId" = $2 and ("bestAccuracy" is null or "bestAccuracy" < $3) returning id"#;
    tx.all("rmhTypeText.bestAccuracy", sql, &[&id, me, &run.accuracy, &At::now()]).await?;
    let sql = format!(
        r#"update rmhtype_text set runs = runs + 1, "lastRunAt" = $2, "updatedAt" = $2 where id = $1
        returning {SUMMARY}"#
    );
    let row = tx.one("rmhTypeText.ran", &sql, &[&id, &At::now()]).await?;
    let text = summary(&row.ok_or_else(|| Fail::broke("the text is gone"))?)?;
    tx.commit().await?;
    let ghost = match &run.samples {
        None => "none",
        Some(samples) => save_ghost(&ctx, me, &format!("text:{id}"), length, &run, samples).await?,
    };
    Reply::json(&Ran { text, new_best, ghost })
}

/// `saveGhostIfBest`: the curve of a best run, when it is a believable one.
async fn save_ghost(
    app: &App,
    me: &str,
    passage: &str,
    length: i64,
    run: &Figures,
    samples: &[i64],
) -> Result<&'static str, Fail> {
    // `MIN_GHOST_ACCURACY`.
    if run.accuracy < 90.0 {
        return Ok("not-eligible");
    }
    if !is_plausible(samples, length, run.time_ms) {
        return Ok("implausible");
    }
    let samples: Vec<i32> = samples.iter().map(|&n| n as i32).collect();
    let tx = app.db.begin().await?;
    lock(&tx, format!("rmhtype-ghost:{me}")).await?;
    let sql = r#"select wpm from rmhtype_ghost where "userId" = $1 and "passageId" = $2"#;
    let existing = tx.one("rmhTypeGhost.wpm", sql, &[&me, &passage]).await?;
    let existing = existing.map(|row| row.try_get::<_, f64>(0)).transpose()?;
    if existing.is_some_and(|wpm| wpm >= run.wpm) {
        return Ok("not-a-best");
    }
    let sql = r#"insert into rmhtype_ghost ("userId", "passageId", wpm, "timeMs", samples, "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $6) on conflict ("userId", "passageId")
        do update set wpm = $3, "timeMs" = $4, samples = $5, "updatedAt" = $6"#;
    tx.all("rmhTypeGhost.save", sql, &[&me, &passage, &run.wpm, &run.time_ms, &samples, &At::now()]).await?;
    if existing.is_none() {
        // `MAX_GHOSTS_PER_MEMBER`: the most recently raced stay.
        let sql = r#"delete from rmhtype_ghost where "userId" = $1 and "passageId" in (select "passageId"
            from rmhtype_ghost where "userId" = $1 order by "updatedAt" desc, "userId", "passageId" offset 500)"#;
        tx.all("rmhTypeGhost.evict", sql, &[&me]).await?;
    }
    tx.commit().await?;
    Ok("saved")
}

/// `isPlausibleGhost`, of samples that are whole numbers already.
fn is_plausible(samples: &[i64], length: i64, time_ms: i64) -> bool {
    // A step of 250 ms, and the most characters one can add at `MAX_WPM`.
    const STEP: f64 = 250.0;
    const MOST_A_STEP: i64 = 6;
    if length <= 0 || time_ms <= 0 || samples.last() != Some(&length) {
        return false;
    }
    let tolerance = f64::max(500.0, time_ms as f64 * 0.05);
    if (samples.len() as f64 * STEP - time_ms as f64).abs() > tolerance {
        return false;
    }
    let mut before = 0;
    samples.iter().all(|&n| {
        let fits = n >= before && n - before <= MOST_A_STEP;
        before = n;
        fits
    })
}

// ── Key counts (`keystats.server.ts`) ──────────────────────────────────────

const LAYOUTS: &[&str] = &["qwerty", "azerty", "dvorak", "colemak"];

struct Layout(&'static str);

impl Input for Layout {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Layout(given.query.one_of("layout", LAYOUTS)?.unwrap_or("qwerty")))
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    key: String,
    attempts: i64,
    errors: i64,
    total_ms: i64,
    ms_per_key: f64,
    error_rate: f64,
    weakness: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Typing {
    total_attempts: i64,
    total_errors: i64,
    accuracy: f64,
    ms_per_key: f64,
    implied_wpm: f64,
    tracked_keys: usize,
}

#[derive(Serialize)]
struct KeyView {
    layout: &'static str,
    keys: Vec<Key>,
    worst: Vec<Key>,
    summary: Typing,
}

#[derive(Serialize)]
struct Stats {
    stats: KeyView,
}

async fn key_stats(ctx: Ctx, Layout(layout): Layout) -> Result<Json<Stats>, Fail> {
    // The place of each key as `localeCompare` sorts, for keys that are as weak as each other.
    let sql = r#"select key, attempts, errors, "totalMs", row_number() over (order by key collate "en-x-icu")
        from rmhtype_key_stat where "userId" = $1 and layout = $2 order by key limit 256"#;
    let rows = ctx.db.all("rmhTypeKeyStat.ofLayout", sql, &[&ctx.me()?.id, &layout]).await?;
    let mut keys = Vec::new();
    let mut places = HashMap::new();
    let (mut attempts, mut errors, mut total) = (0i64, 0i64, 0i64);
    for row in &rows {
        let (key, a, e, t): (String, i32, i32, i32) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
        places.insert(key.clone(), row.try_get::<_, i64>(4)?);
        let (a, e, t) = (i64::from(a), i64::from(e), i64::from(t));
        let of = a.max(1) as f64;
        let (ms_per_key, error_rate) = (t as f64 / of, e as f64 / of);
        attempts += a;
        errors += e;
        total += t;
        let weakness = ms_per_key * (1.0 + error_rate * 4.0);
        keys.push(Key { key, attempts: a, errors: e, total_ms: t, ms_per_key, error_rate, weakness });
    }
    // `worstKeys`: enough attempts to say anything, and never the space bar.
    let mut worst: Vec<Key> = keys.iter().filter(|key| key.attempts >= 5 && key.key != " ").cloned().collect();
    worst.sort_by(|a, b| b.weakness.total_cmp(&a.weakness).then_with(|| places[&a.key].cmp(&places[&b.key])));
    worst.truncate(10);
    let ms_per_key = if attempts > 0 { total as f64 / attempts as f64 } else { 0.0 };
    let summary = Typing {
        total_attempts: attempts,
        total_errors: errors,
        accuracy: if attempts > 0 { (attempts - errors) as f64 / attempts as f64 } else { 0.0 },
        ms_per_key,
        implied_wpm: if ms_per_key > 0.0 { 60_000.0 / (ms_per_key * 5.0) } else { 0.0 },
        tracked_keys: keys.len(),
    };
    Ok(Json(Stats { stats: KeyView { layout, keys, worst, summary } }))
}

struct Count {
    key: String,
    attempts: i64,
    errors: i64,
    total_ms: i64,
}

struct Counts {
    layout: &'static str,
    keys: Vec<Count>,
}

fn count(value: &Any) -> Result<Count, No> {
    let fields: Fields<'_> = object(value)?;
    Ok(Count {
        key: fields.must("key", text(1..=2))?.to_owned(),
        attempts: fields.must("attempts", integer(1..=5000))?,
        errors: fields.must("errors", integer(0..=5000))?,
        total_ms: fields.must("totalMs", integer(0..=10_000_000))?,
    })
}

impl Input for Counts {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Counts {
            layout: fields.must("layout", one_of(LAYOUTS))?,
            keys: fields.must("keys", array(1..=128, count))?,
        })
    }
}

/// `normalizeKey`: one character in small letters, any space being the space bar.
fn key_of(raw: &str) -> Option<String> {
    let mut chars = raw.chars();
    let (first, None) = (chars.next()?, chars.next()) else { return None };
    if js::is_space(first) {
        return Some(" ".to_owned());
    }
    (first >= ' ').then(|| first.to_lowercase().collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recorded {
    keys_recorded: usize,
}

async fn record_key_stats(ctx: Ctx, new: Counts) -> Result<Json<Recorded>, Fail> {
    let me = &ctx.me()?.id;
    // `sanitizeAggregates`: a key that is named twice is written once.
    let mut keys: Vec<Count> = Vec::new();
    for count in new.keys {
        let Some(key) = key_of(&count.key) else { continue };
        let errors = count.errors.min(count.attempts);
        let total_ms = count.total_ms.min(count.attempts * 2000);
        match keys.iter_mut().find(|known| known.key == key) {
            Some(known) => {
                known.attempts += count.attempts;
                known.errors += errors;
                known.total_ms += total_ms;
            }
            None => keys.push(Count { key, attempts: count.attempts, errors, total_ms }),
        }
    }
    let sql = r#"insert into rmhtype_key_stat as s ("userId", key, layout, attempts, errors, "totalMs", "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7) on conflict ("userId", key, layout) do update set
        attempts = s.attempts + $4, errors = s.errors + $5, "totalMs" = s."totalMs" + $6, "updatedAt" = $7"#;
    for key in &keys {
        let args = (At::now(), new.layout);
        ctx.db
            .all(
                "rmhTypeKeyStat.add",
                sql,
                &[me, &key.key, &args.1, &key.attempts, &key.errors, &key.total_ms, &args.0],
            )
            .await?;
    }
    Ok(Json(Recorded { keys_recorded: keys.len() }))
}

async fn clear_key_stats(ctx: Ctx, Layout(layout): Layout) -> Result<Json<Deleted>, Fail> {
    let sql = r#"delete from rmhtype_key_stat where "userId" = $1 and layout = $2 returning key"#;
    let rows = ctx.db.all("rmhTypeKeyStat.clear", sql, &[&ctx.me()?.id, &layout]).await?;
    Ok(Json(Deleted { deleted: rows.len() }))
}

// ── Lessons (`lessons.server.ts`) ──────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LessonRow {
    lesson_id: String,
    best_wpm: f64,
    best_accuracy: f64,
    stars: i32,
    attempts: i32,
    completed_at: Option<At>,
}

const LESSON: &str = r#""lessonId", "bestWpm", "bestAccuracy", stars, attempts, "completedAt""#;

fn lesson_row(row: &Row) -> Result<LessonRow, Fail> {
    Ok(LessonRow {
        lesson_id: row.try_get(0)?,
        best_wpm: row.try_get(1)?,
        best_accuracy: row.try_get(2)?,
        stars: row.try_get(3)?,
        attempts: row.try_get(4)?,
        completed_at: row.try_get(5)?,
    })
}

#[derive(Serialize)]
struct Lessons {
    progress: Vec<LessonRow>,
}

async fn lessons(ctx: Ctx, (): ()) -> Result<Json<Lessons>, Fail> {
    let sql = format!(r#"select {LESSON} from rmhtype_lesson_progress where "userId" = $1 order by "lessonId""#);
    let rows = ctx.db.all("rmhTypeLessonProgress.ofMember", &sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Lessons { progress: rows.iter().map(lesson_row).collect::<Result<_, _>>()? }))
}

struct LessonRun {
    lesson: String,
    wpm: f64,
    accuracy: f64,
}

impl Input for LessonRun {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(LessonRun {
            lesson: fields.must("lessonId", text(1..=32))?.to_owned(),
            wpm: fields.must("wpm", |v| number(v, 0.0, MAX_WPM))?,
            accuracy: fields.must("accuracy", |v| number(v, 0.0, 100.0))?,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LessonRecorded {
    progress: LessonRow,
    run_stars: i32,
    next_lesson_id: Option<String>,
}

/// `starsFor`.
fn stars(wpm: f64, accuracy: f64, lesson: &Lesson) -> i32 {
    if accuracy < lesson.accuracy { 0 } else { lesson.wpm.iter().filter(|&&target| wpm >= target).count() as i32 }
}

async fn record_lesson(ctx: Ctx, run: LessonRun) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let course = &ctx.build.play.lessons;
    let Some(lesson) = course.iter().find(|lesson| lesson.id == run.lesson) else {
        return Ok(Reply::error(400, "Unknown lesson"));
    };
    let run_stars = stars(run.wpm, run.accuracy, lesson);
    let tx = ctx.db.begin().await?;
    let sql = format!(r#"select {LESSON} from rmhtype_lesson_progress where "userId" = $1 and "lessonId" = $2"#);
    let existing = tx.one("rmhTypeLessonProgress.one", &sql, &[me, &lesson.id]).await?;
    let existing = existing.as_ref().map(lesson_row).transpose()?;
    let now = At::now();
    let (wpm, accuracy, total, attempts, completed) = match &existing {
        Some(row) => (
            row.best_wpm.max(run.wpm),
            row.best_accuracy.max(run.accuracy),
            row.stars.max(run_stars),
            row.attempts + 1,
            row.completed_at,
        ),
        None => (run.wpm, run.accuracy, run_stars, 1, None),
    };
    // The first run that earned a star, never moved after.
    let completed = completed.or((run_stars >= 1).then_some(now));
    let sql = format!(
        r#"insert into rmhtype_lesson_progress ("userId", "lessonId", "bestWpm", "bestAccuracy", stars, attempts,
            "completedAt", "updatedAt") values ($1, $2, $3, $4, $5, $6, $7, $8)
        on conflict ("userId", "lessonId") do update set "bestWpm" = $3, "bestAccuracy" = $4, stars = $5,
            attempts = $6, "completedAt" = $7, "updatedAt" = $8 returning {LESSON}"#
    );
    let saved = tx
        .one(
            "rmhTypeLessonProgress.save",
            &sql,
            &[me, &lesson.id, &wpm, &accuracy, &total, &attempts, &completed, &now],
        )
        .await?;
    let progress = lesson_row(&saved.ok_or_else(|| Fail::broke("nothing was written"))?)?;
    let sql = r#"select "lessonId", stars from rmhtype_lesson_progress where "userId" = $1"#;
    let all = tx.all("rmhTypeLessonProgress.stars", sql, &[me]).await?;
    let all =
        all.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).collect::<Result<HashMap<String, i32>, Fail>>()?;
    tx.commit().await?;
    // `recommendedNext`: the first of its course with no star, then the first with fewer than three.
    let of = |id: &str| all.get(id).copied().unwrap_or(0);
    let same = || course.iter().filter(|other| other.layout == lesson.layout);
    let next = same().find(|other| of(&other.id) < 1).or_else(|| same().find(|other| of(&other.id) < 3));
    Reply::json(&LessonRecorded { progress, run_stars, next_lesson_id: next.map(|lesson| lesson.id.clone()) })
}

// ── Progress (`progress.server.ts`) ────────────────────────────────────────

const RANGES: &[&str] = &["30d", "90d", "1y", "all"];
const MODES: &[&str] = &["all", "solo", "races"];
const MOST_ROWS: usize = 5000;

struct Asked {
    range: &'static str,
    mode: &'static str,
    tz: String,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query: &Query = given.query;
        let range = query.one_of("range", RANGES)?.ok_or(Invalid::Query)?;
        let mode = query.one_of("mode", MODES)?.ok_or(Invalid::Query)?;
        let tz = query.text("tz", 1..=64)?.ok_or(Invalid::Query)?.to_owned();
        Ok(Asked { range, mode, tz })
    }
}

/// The match-side filter of a mode: `solo` is one-player runs, `races` is the rest.
fn of_mode(mode: &str) -> &'static str {
    match mode {
        "solo" => r#" and m."isSolo""#,
        "races" => r#" and not m."isSolo""#,
        _ => "",
    }
}

const JOINED: &str = r#"rmhtype_match_player p join rmhtype_match m on m.id = p."matchId""#;

#[derive(Serialize)]
struct Day {
    day: String,
    runs: i64,
    wpm: f64,
    accuracy: f64,
}

#[derive(Clone, Serialize)]
struct Fastest {
    wpm: f64,
    accuracy: f64,
    at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    runs: usize,
    median_wpm: Option<f64>,
    change_wpm: Option<f64>,
    best: Option<Fastest>,
    consistency: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Best {
    passage_length: String,
    difficulty: String,
    wpm: f64,
    accuracy: f64,
    at: At,
    cursor: String,
}

#[derive(Serialize)]
struct Progress {
    daily: Vec<Day>,
    truncated: bool,
    capped: bool,
    summary: Summary,
    bests: Vec<Best>,
}

/// As `percentile_cont` does, of numbers that are in order.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (sorted.len() as f64 - 1.0) * p;
    let low = sorted[rank.floor() as usize];
    let high = sorted[rank.ceil() as usize];
    low + (high - low) * (rank - rank.floor())
}

fn summarize(current: &[Fastest], mut before: Vec<f64>) -> Summary {
    let mut wpms: Vec<f64> = current.iter().map(|run| run.wpm).collect();
    wpms.sort_by(f64::total_cmp);
    before.sort_by(f64::total_cmp);
    let median = |values: &[f64]| (!values.is_empty()).then(|| percentile(values, 0.5));
    let now = median(&wpms);
    let best = current.iter().fold(None::<&Fastest>, |best, run| match best {
        Some(best) if !(run.wpm > best.wpm || (run.wpm == best.wpm && run.accuracy > best.accuracy)) => Some(best),
        _ => Some(run),
    });
    Summary {
        runs: current.len(),
        median_wpm: now.map(round1),
        change_wpm: now.zip(median(&before)).map(|(now, then)| round1(now - then)),
        best: best.cloned(),
        consistency: (wpms.len() >= 4).then(|| round1(percentile(&wpms, 0.75) - percentile(&wpms, 0.25))),
    }
}

async fn progress(ctx: Ctx, asked: Asked) -> Result<Json<Progress>, Fail> {
    // A zone spelled another way than `Intl` lists it, or none at all, is Node's to judge.
    if !ctx.build.play.time_zones.contains(&asked.tz) {
        return Err(Fail::Node);
    }
    let me = &ctx.me()?.id;
    let now = At::now().0;
    let days: Option<i64> = match asked.range {
        "30d" => Some(30),
        "90d" => Some(90),
        "1y" => Some(365),
        _ => None,
    };
    let since = days.map(|days| now - days * DAY);
    let mode = of_mode(asked.mode);
    let scan = format!(
        r#"select p."createdAt", p.wpm, p.accuracy from {JOINED} where p."userId" = $1 and p."createdAt" >= $2{mode}
        order by p."createdAt" desc, p.id limit 5000"#
    );
    let daily = format!(
        r#"with runs as (select p."createdAt" as at, p.wpm, p.accuracy from {JOINED}
            where p."userId" = $1 and p."createdAt" >= $2{mode} order by p."createdAt" desc limit 5000)
        select to_char((at at time zone 'UTC') at time zone $3::text, 'YYYY-MM-DD') as day, count(*),
            percentile_cont(0.5) within group (order by wpm), percentile_cont(0.5) within group (order by accuracy)
        from runs group by 1 order by 1"#
    );
    let bests = format!(
        r#"with runs as (select p."createdAt" as at, p.wpm, p.accuracy, m."passageLength", m.difficulty from {JOINED}
            where p."userId" = $1{mode} order by p."createdAt" desc limit 5000)
        select distinct on ("passageLength", difficulty) at, wpm, accuracy, "passageLength", difficulty from runs
        order by "passageLength", difficulty, wpm desc, accuracy desc, at"#
    );
    let scan_from = At(days.map_or(0, |days| now - 2 * days * DAY));
    let from = At(since.unwrap_or(0));
    let scanned: [&dyn Arg; 2] = [me, &scan_from];
    let dated: [&dyn Arg; 3] = [me, &from, &asked.tz];
    let own: [&dyn Arg; 1] = [me];
    let (rows, daily_rows, best_rows) = tokio::try_join!(
        ctx.db.all("rmhTypeMatchPlayer.scan", &scan, &scanned),
        ctx.db.all("rmhTypeMatchPlayer.daily", &daily, &dated),
        ctx.db.all("rmhTypeMatchPlayer.bests", &bests, &own),
    )?;

    let (mut current, mut before) = (Vec::new(), Vec::new());
    for row in &rows {
        let run = Fastest { at: row.try_get(0)?, wpm: row.try_get(1)?, accuracy: row.try_get(2)? };
        if since.is_none_or(|since| run.at.0 >= since) { current.push(run) } else { before.push(run.wpm) }
    }
    let mut daily = daily_rows
        .iter()
        .map(|row| {
            Ok(Day {
                day: row.try_get(0)?,
                runs: row.try_get(1)?,
                wpm: round1(row.try_get(2)?),
                accuracy: round1(row.try_get(3)?),
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    // `MAX_CHART_POINTS`: the most recent.
    let truncated = daily.len() > 400;
    daily.drain(..daily.len().saturating_sub(400));
    let mut bests = best_rows
        .iter()
        .map(|row| {
            let at: At = row.try_get(0)?;
            Ok(Best {
                passage_length: row.try_get(3)?,
                difficulty: row.try_get(4)?,
                wpm: row.try_get(1)?,
                accuracy: row.try_get(2)?,
                at,
                cursor: at.to_string(),
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let place = |order: &[&str], of: &str| order.iter().position(|known| *known == of).unwrap_or(order.len());
    bests.sort_by_key(|best| {
        (
            place(&["short", "medium", "long"], &best.passage_length),
            place(&["easy", "medium", "hard"], &best.difficulty),
        )
    });
    let capped = rows.len() >= MOST_ROWS;
    Ok(Json(Progress { daily, truncated, capped, summary: summarize(&current, before), bests }))
}

struct Page {
    mode: &'static str,
    cursor: Option<String>,
}

impl Input for Page {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let mode = given.query.one_of("mode", MODES)?.ok_or(Invalid::Query)?;
        let cursor = given.query.text("cursor", 0..=80)?.map(str::to_owned);
        Ok(Page { mode, cursor })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchRun {
    id: String,
    at: At,
    solo: bool,
    passage_length: String,
    difficulty: String,
    wpm: f64,
    accuracy: f64,
    rank: Option<i32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MatchRuns {
    runs: Vec<MatchRun>,
    next_cursor: Option<String>,
}

async fn runs(ctx: Ctx, page: Page) -> Result<Json<MatchRuns>, Fail> {
    let me = ctx.me()?.id.clone();
    let mut sql = Sql::new(&format!(
        r#"select p.id, p."createdAt", p.wpm, p.accuracy, p.rank, m."isSolo", m."passageLength", m.difficulty
        from {JOINED} where"#
    ));
    let member = sql.arg(me);
    sql.push(&format!(r#" p."userId" = {member}{}"#, of_mode(page.mode)));
    if let Some(cursor) = &page.cursor {
        // `parseRunCursor`. A date that only JavaScript reads, or none at all, is Node's to judge.
        let mut parts = cursor.split('~');
        let at = parts.next().and_then(At::parse).ok_or(Fail::Node)?;
        let at = sql.arg(at);
        match parts.next().filter(|id| !id.is_empty()) {
            Some(id) => {
                let id = sql.arg(id.to_owned());
                sql.push(&format!(r#" and (p."createdAt" < {at} or (p."createdAt" = {at} and p.id < {id}))"#));
            }
            None => {
                sql.push(&format!(r#" and p."createdAt" <= {at}"#));
            }
        }
    }
    sql.push(r#" order by p."createdAt" desc, p.id desc limit 26"#);
    let rows = sql.all(&ctx.db, "rmhTypeMatchPlayer.runs").await?;
    let mut runs = rows
        .iter()
        .map(|row| {
            let solo: bool = row.try_get(5)?;
            Ok(MatchRun {
                id: row.try_get(0)?,
                at: row.try_get(1)?,
                solo,
                passage_length: row.try_get(6)?,
                difficulty: row.try_get(7)?,
                wpm: row.try_get(2)?,
                accuracy: row.try_get(3)?,
                rank: (!solo).then(|| row.try_get(4)).transpose()?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let more = runs.len() > 25;
    runs.truncate(25);
    let next_cursor = runs.last().filter(|_| more).map(|last| format!("{}~{}", last.at, last.id));
    Ok(Json(MatchRuns { runs, next_cursor }))
}

// ── The daily run (`daily.server.ts`, `daily.ts`) ──────────────────────────

/// A started run that is not finished within this long is a miss.
const WINDOW: i64 = 15 * 60 * 1000;

/// `YYYYMMDD` in UTC.
fn day_key(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}{month:02}{day:02}")
}

fn day_start(day: &str) -> Option<At> {
    At::parse(&format!("{}-{}-{}", day.get(..4)?, day.get(4..6)?, day.get(6..8)?))
}

/// `mulberry32`, the seeded generator of `lib/core/rng.ts`.
fn mulberry32(seed: u32) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_add(0x6d2b_79f5);
        let mut t = (state ^ (state >> 15)).wrapping_mul(1 | state);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

/// `passageForDay`: the year shuffles the list, and the day of the year picks from it.
fn passage_for<'a>(day: &str, passages: &'a [Passage]) -> Option<&'a Passage> {
    let year: u32 = day.get(..4)?.parse().ok()?;
    let mut order: Vec<&Passage> = passages.iter().collect();
    order.sort_by(|a, b| a.id.cmp(&b.id));
    let mut random = mulberry32(year);
    for i in (1..order.len()).rev() {
        order.swap(i, (random() * (i + 1) as f64).floor() as usize);
    }
    let first = day_start(&format!("{}0101", day.get(..4)?))?;
    let index = (day_start(day)?.0 - first.0).div_euclid(DAY);
    order.get((index.max(0) as usize).checked_rem(order.len())?).copied()
}

struct Entry {
    day: String,
    passage: String,
    started: At,
    finished: Option<At>,
    wpm: Option<f64>,
    accuracy: Option<f64>,
    time_ms: Option<i32>,
}

async fn entry(app: &App, me: &str, day: &str) -> Result<Option<Entry>, Fail> {
    let sql = r#"select day, "passageId", "startedAt", "finishedAt", wpm, accuracy, "timeMs" from rmhtype_daily_entry
        where "userId" = $1 and day = $2"#;
    let Some(row) = app.db.one("rmhTypeDailyEntry.one", sql, &[&me, &day]).await? else { return Ok(None) };
    Ok(Some(Entry {
        day: row.try_get(0)?,
        passage: row.try_get(1)?,
        started: row.try_get(2)?,
        finished: row.try_get(3)?,
        wpm: row.try_get(4)?,
        accuracy: row.try_get(5)?,
        time_ms: row.try_get(6)?,
    }))
}

/// Which members a board may show: these and no hidden one, or everybody but the hidden.
async fn shown(app: &App, sql: &mut Sql, friends: Option<&[String]>) -> Result<(), Fail> {
    let hidden = visible::hidden_from_boards(app).await?;
    match friends {
        Some(friends) => {
            let hidden: HashSet<&String> = hidden.iter().collect();
            let friends: Vec<String> = friends.iter().filter(|id| !hidden.contains(id)).cloned().collect();
            let friends = sql.arg(friends);
            sql.push(&format!(r#" and e."userId" = any({friends})"#));
        }
        None if !hidden.is_empty() => {
            let hidden = sql.arg(hidden.to_vec());
            sql.push(&format!(r#" and e."userId" <> all({hidden})"#));
        }
        None => {}
    }
    Ok(())
}

/// `rankOf`: one more than those ahead, by speed, then accuracy, then who finished first.
async fn rank_of(
    app: &App,
    day: &str,
    wpm: f64,
    accuracy: f64,
    finished: At,
    friends: Option<&[String]>,
) -> Result<i64, Fail> {
    let mut sql = Sql::new("select count(*) from rmhtype_daily_entry e where e.wpm is not null");
    let (day, wpm, accuracy, finished) = (sql.arg(day.to_owned()), sql.arg(wpm), sql.arg(accuracy), sql.arg(finished));
    sql.push(&format!(
        r#" and e.day = {day} and (e.wpm > {wpm} or (e.wpm = {wpm} and e.accuracy > {accuracy})
            or (e.wpm = {wpm} and e.accuracy = {accuracy} and e."finishedAt" < {finished}))"#
    ));
    shown(app, &mut sql, friends).await?;
    let row = sql.one(&app.db, "rmhTypeDailyEntry.ahead").await?;
    Ok(row.map_or(Ok(0), |row| row.try_get::<_, i64>(0))? + 1)
}

async fn streak(app: &App, me: &str, today: At) -> Result<usize, Fail> {
    let sql = r#"select day from rmhtype_daily_entry where "userId" = $1 and wpm is not null
        order by day desc, id limit 400"#;
    let rows = app.db.all("rmhTypeDailyEntry.days", sql, &[&me]).await?;
    let done = rows.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<HashSet<String>, Fail>>()?;
    let mut at = if done.contains(&day_key(today)) { today } else { today.plus(-DAY) };
    let mut streak = 0;
    while done.contains(&day_key(at)) {
        streak += 1;
        at = at.plus(-DAY);
    }
    Ok(streak)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Score {
    wpm: f64,
    accuracy: f64,
    time_ms: i32,
    rank: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State {
    day: String,
    passage_length: usize,
    server_now: At,
    streak: usize,
    status: &'static str,
    text: Option<String>,
    started_at: Option<At>,
    result: Option<Score>,
}

/// `stateOf`.
async fn state(app: &App, me: &str, day: String, entry: Option<Entry>, now: At) -> Result<State, Fail> {
    let passages = &app.build.play.passages;
    let text = match &entry {
        Some(entry) => passages.iter().find(|passage| passage.id == entry.passage),
        None => Some(passage_for(&day, passages).ok_or_else(|| Fail::broke("No passages to choose from"))?),
    }
    .map(|passage| passage.text.clone());
    let passage_length = text.as_deref().map_or(0, js::len);
    let streak = streak(app, me, now).await?;
    let mut state = State {
        day,
        passage_length,
        server_now: now,
        streak,
        status: "ready",
        text: None,
        started_at: None,
        result: None,
    };
    let Some(entry) = entry else { return Ok(state) };
    state.text = text;
    state.started_at = Some(entry.started);
    if let (Some(wpm), Some(accuracy), Some(time_ms), Some(finished)) =
        (entry.wpm, entry.accuracy, entry.time_ms, entry.finished)
    {
        let rank = rank_of(app, &entry.day, wpm, accuracy, finished, None).await?;
        state.status = "done";
        state.result = Some(Score { wpm, accuracy, time_ms, rank });
    } else {
        let open = entry.finished.is_none() && now.0 - entry.started.0 <= WINDOW;
        state.status = if open { "running" } else { "missed" };
    }
    Ok(state)
}

async fn daily(ctx: Ctx, (): ()) -> Result<Json<State>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let day = day_key(now);
    let found = entry(&ctx, me, &day).await?;
    Ok(Json(state(&ctx, me, day, found, now).await?))
}

async fn start_daily(ctx: Ctx, (): ()) -> Result<Json<State>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let day = day_key(now);
    let mut found = entry(&ctx, me, &day).await?;
    if found.is_none() {
        let passage = passage_for(&day, &ctx.build.play.passages);
        let passage = passage.ok_or_else(|| Fail::broke("No passages to choose from"))?.id.clone();
        // A second Start must never touch the first one's `startedAt`.
        let sql = r#"insert into rmhtype_daily_entry (id, "userId", day, "passageId", "startedAt")
            values ($1, $2, $3, $4, $5) on conflict ("userId", day) do nothing"#;
        ctx.db.all("rmhTypeDailyEntry.start", sql, &[&cuid(), me, &day, &passage, &now]).await?;
        found = entry(&ctx, me, &day).await?;
    }
    Ok(Json(state(&ctx, me, day, found, now).await?))
}

fn is_day(value: &Any) -> Result<&str, No> {
    value.as_str().filter(|day| day.len() == 8 && day.bytes().all(|b| b.is_ascii_digit())).ok_or(No)
}

struct Report {
    day: String,
    correct: i64,
    total: i64,
}

impl Input for Report {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        Ok(Report {
            day: fields.must("day", is_day)?.to_owned(),
            correct: fields.must("correct", integer(0..=100_000))?,
            total: fields.must("total", integer(0..=100_000))?,
        })
    }
}

/// `scoreOf`: net speed and accuracy, by the server's clock.
fn score_of(report: &Report, elapsed: i64, length: i64) -> (f64, f64) {
    let minutes = elapsed as f64 / 60_000.0;
    let characters = report.correct.min(length) as f64;
    let wpm = if minutes > 0.0 { round1(characters / 5.0 / minutes) } else { 0.0 };
    let accuracy = if report.total > 0 { round1(report.correct as f64 / report.total as f64 * 100.0) } else { 0.0 };
    (wpm, accuracy)
}

/// `plausible`: the passage struck out in full, inside the window, at a speed a person can type.
fn plausible(report: &Report, elapsed: i64, length: i64) -> bool {
    report.correct <= report.total
        && report.total >= length
        && report.total <= length * 5
        && elapsed > 0
        && elapsed <= WINDOW
        && score_of(report, elapsed, length).0 <= MAX_WPM
}

async fn finish_daily(ctx: Ctx, report: Report) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let Some(found) = entry(&ctx, me, &report.day).await? else {
        return Ok(Reply::error(409, "Start the attempt first"));
    };
    let finished = || Reply::error(409, "Already finished");
    if found.finished.is_some() {
        return Ok(finished());
    }
    let elapsed = now.0 - found.started.0;
    let passage = ctx.build.play.passages.iter().find(|passage| passage.id == found.passage);
    let length = passage.map_or(0, |passage| js::len(&passage.text)) as i64;
    let late = elapsed > WINDOW;
    let rejected = !late && !plausible(&report, elapsed, length);
    let score = (!late && !rejected).then(|| score_of(&report, elapsed, length));
    // `"finishedAt" is null` is what makes a result accepted once, however many ask at the same time.
    let sql = r#"update rmhtype_daily_entry set "finishedAt" = $3, wpm = coalesce($4, wpm),
            accuracy = coalesce($5, accuracy), "timeMs" = coalesce($6, "timeMs")
        where "userId" = $1 and day = $2 and "finishedAt" is null returning id"#;
    let (wpm, accuracy) = (score.map(|score| score.0), score.map(|score| score.1));
    let time_ms = score.map(|_| elapsed);
    let written =
        ctx.db.all("rmhTypeDailyEntry.finish", sql, &[me, &report.day, &now, &wpm, &accuracy, &time_ms]).await?;
    if written.is_empty() {
        return Ok(finished());
    }
    // It uses the attempt up, like a late one.
    if rejected {
        return Ok(Reply::error(422, "Result rejected"));
    }
    ctx.cache.drop_tag(&format!("rmhtype-daily:{}", report.day)).await;
    let stored = entry(&ctx, me, &report.day).await?;
    Reply::json(&state(&ctx, me, report.day, stored, now).await?)
}

struct Board {
    day: String,
    scope: &'static str,
}

impl Input for Board {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let day = given.query.last("day").filter(|day| day.len() == 8 && day.bytes().all(|b| b.is_ascii_digit()));
        let scope = given.query.one_of("scope", &["global", "friends"])?;
        Ok(Board { day: day.ok_or(Invalid::Query)?.to_owned(), scope: scope.ok_or(Invalid::Query)? })
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoardRow {
    rank: i64,
    user_id: String,
    name: String,
    image: Option<String>,
    wpm: f64,
    accuracy: f64,
    time_ms: i32,
}

#[derive(Serialize)]
struct DayBoard {
    day: String,
    scope: &'static str,
    rows: Vec<BoardRow>,
    me: Option<BoardRow>,
}

/// `getFollowingIds`, under Node's key.
async fn following(app: &App, me: &str) -> Result<Vec<String>, Fail> {
    let sql = r#"select "followingId" from follow where "followerId" = $1 order by "createdAt" desc limit 5000"#;
    let load = async || visible::ids(app, "follow.ids", sql, me).await;
    Ok((*app.cache.get(&format!("following-ids:{me}"), Keep::ms(30_000), load).await?).clone())
}

/// Node keeps a board for thirty seconds under a tag, which only its own process has. This reads it each time.
async fn daily_board(ctx: Ctx, board: Board) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let today = At::now();
    if board.day != day_key(today) && board.day != day_key(today.plus(-DAY)) {
        return Ok(Reply::error(400, "Only today and yesterday have a board"));
    }
    let friends = if board.scope == "friends" {
        let mut ids = vec![me.clone()];
        ids.extend(following(&ctx, me).await?);
        Some(ids)
    } else {
        None
    };
    let mut sql = Sql::new(
        r#"select e."userId", coalesce(u.name, u.handle, ''), u.image, e.wpm, coalesce(e.accuracy, 0),
            coalesce(e."timeMs", 0) from rmhtype_daily_entry e join "user" u on u.id = e."userId"
        where e.wpm is not null"#,
    );
    let day = sql.arg(board.day.clone());
    sql.push(&format!(" and e.day = {day}"));
    shown(&ctx, &mut sql, friends.as_deref()).await?;
    sql.push(r#" order by e.wpm desc, e.accuracy desc, e."finishedAt", e.id limit 50"#);
    let rows = sql.all(&ctx.db, "rmhTypeDailyEntry.board").await?;
    let rows = rows
        .iter()
        .zip(1..)
        .map(|(row, rank)| {
            Ok(BoardRow {
                rank,
                user_id: row.try_get(0)?,
                name: row.try_get(1)?,
                image: row.try_get(2)?,
                wpm: row.try_get(3)?,
                accuracy: row.try_get(4)?,
                time_ms: row.try_get(5)?,
            })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    let mine = entry(&ctx, me, &board.day).await?;
    let mine = match mine {
        Some(Entry { wpm: Some(wpm), accuracy: Some(accuracy), finished: Some(finished), time_ms, .. }) => {
            Some(match rows.iter().find(|row| row.user_id == *me) {
                Some(own) => own.clone(),
                None => BoardRow {
                    rank: rank_of(&ctx, &board.day, wpm, accuracy, finished, friends.as_deref()).await?,
                    user_id: me.clone(),
                    name: String::new(),
                    image: None,
                    wpm,
                    accuracy,
                    time_ms: time_ms.unwrap_or(0),
                },
            })
        }
        _ => None,
    };
    Reply::json(&DayBoard { day: board.day, scope: board.scope, rows, me: mine })
}

// ── Ghosts (`ghost.server.ts`) ─────────────────────────────────────────────

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ghost {
    passage_id: String,
    wpm: f64,
    time_ms: i32,
    samples: Vec<i32>,
}

#[derive(Serialize)]
struct OneGhost {
    ghost: Option<Ghost>,
}

async fn ghost(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (me, passage) = (&ctx.me()?.id, ctx.param("passageId"));
    if !(1..=80).contains(&js::points(passage)) {
        return Ok(Reply::error(400, "Invalid passage"));
    }
    // A saved text's ghost is read only after the text is shown to be theirs.
    if let Some(text) = passage.strip_prefix("text:").filter(|text| !text.is_empty()) {
        let sql = r#"select id from rmhtype_text where id = $1 and "userId" = $2 limit 1"#;
        if ctx.db.one("rmhTypeText.owns", sql, &[&text, me]).await?.is_none() {
            return Ok(Reply::error(404, NO_TEXT));
        }
    }
    let sql = r#"select "passageId", wpm, "timeMs", coalesce(samples, '{}') from rmhtype_ghost
        where "userId" = $1 and "passageId" = $2"#;
    let row = ctx.db.one("rmhTypeGhost.one", sql, &[me, &passage]).await?;
    let ghost = row
        .map(|row| {
            Ok::<_, Fail>(Ghost {
                passage_id: row.try_get(0)?,
                wpm: row.try_get(1)?,
                time_ms: row.try_get(2)?,
                samples: row.try_get(3)?,
            })
        })
        .transpose()?;
    Reply::json(&OneGhost { ghost })
}

async fn clear_ghosts(ctx: Ctx, (): ()) -> Result<Json<Deleted>, Fail> {
    let sql = r#"delete from rmhtype_ghost where "userId" = $1 returning "passageId""#;
    let rows = ctx.db.all("rmhTypeGhost.clear", sql, &[&ctx.me()?.id]).await?;
    Ok(Json(Deleted { deleted: rows.len() }))
}

// ── Challenges (`challenges.server.ts`) ────────────────────────────────────

/// Everybody in a block with them, either way.
async fn blocked_with(app: &App, me: &str) -> Result<HashSet<String>, Fail> {
    let sql = r#"select case when "blockerId" = $1 then "blockedId" else "blockerId" end from user_block
        where "blockerId" = $1 or "blockedId" = $1 limit 5000"#;
    Ok(visible::ids(app, "userBlock.either", sql, me).await?.into_iter().collect())
}

#[derive(Serialize)]
struct Member {
    id: String,
    name: String,
    handle: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    role: &'static str,
    passage_id: String,
    title: String,
    status: String,
    challenger_wpm: f64,
    challenger_accuracy: f64,
    challenger_time_ms: i32,
    opponent_wpm: Option<f64>,
    opponent_accuracy: Option<f64>,
    opponent_time_ms: Option<i32>,
    outcome: Option<String>,
    finished: Option<bool>,
    created_at: At,
    expires_at: At,
    settled_at: Option<At>,
    challenger: Member,
    opponent: Member,
}

/// `passageTitle`.
fn title(app: &App, id: &str) -> String {
    let play = &app.build.play;
    let found = play.passages.iter().chain(&play.code_snippets).find(|passage| passage.id == id);
    found.map_or_else(|| id.to_owned(), |passage| passage.title.clone())
}

async fn challenge_list(app: &App, me: &str, sql: &str, args: &[&dyn Arg]) -> Result<Vec<Challenge>, Fail> {
    let sql = format!(
        r#"select c.id, c."challengerId", c."opponentId", c."passageId", c.status, c."challengerWpm",
            c."challengerAccuracy", c."challengerTimeMs", c."opponentWpm", c."opponentAccuracy", c."opponentTimeMs",
            c.outcome, c.finished, c."createdAt", c."expiresAt", c."settledAt",
            coalesce(ap."displayName", a.name, a.handle, ''), a.handle,
            coalesce(bp."displayName", b.name, b.handle, ''), b.handle
        from rmhtype_challenge c
        join "user" a on a.id = c."challengerId" left join user_profile ap on ap."userId" = a.id
        join "user" b on b.id = c."opponentId" left join user_profile bp on bp."userId" = b.id
        {sql}"#
    );
    let rows = app.db.all("rmhTypeChallenge.list", &sql, args).await?;
    rows.iter()
        .map(|row| {
            let (challenger, opponent, passage): (String, String, String) =
                (row.try_get(1)?, row.try_get(2)?, row.try_get(3)?);
            Ok(Challenge {
                id: row.try_get(0)?,
                role: if challenger == me { "challenger" } else { "opponent" },
                title: title(app, &passage),
                passage_id: passage,
                status: row.try_get(4)?,
                challenger_wpm: row.try_get(5)?,
                challenger_accuracy: row.try_get(6)?,
                challenger_time_ms: row.try_get(7)?,
                opponent_wpm: row.try_get(8)?,
                opponent_accuracy: row.try_get(9)?,
                opponent_time_ms: row.try_get(10)?,
                outcome: row.try_get(11)?,
                finished: row.try_get(12)?,
                created_at: row.try_get(13)?,
                expires_at: row.try_get(14)?,
                settled_at: row.try_get(15)?,
                challenger: Member { id: challenger, name: row.try_get(16)?, handle: row.try_get(17)? },
                opponent: Member { id: opponent, name: row.try_get(18)?, handle: row.try_get(19)? },
            })
        })
        .collect()
}

#[derive(Serialize)]
struct Challenges {
    enabled: bool,
    received: Vec<Challenge>,
    sent: Vec<Challenge>,
    settled: Vec<Challenge>,
}

async fn challenges(ctx: Ctx, (): ()) -> Result<Json<Challenges>, Fail> {
    let me = &ctx.me()?.id;
    let now = At::now();
    let opted_out = r#"select "userId" from rmhtype_challenge_opt_out where "userId" = $1"#;
    const OPEN: &str = r#"(c.status = 'pending' and c."expiresAt" > $2 or c.status = 'racing')"#;
    let received = format!(r#"where c."opponentId" = $1 and {OPEN} order by c."createdAt" desc, c.id limit 50"#);
    let sent = format!(r#"where c."challengerId" = $1 and {OPEN} order by c."createdAt" desc, c.id limit 10"#);
    let settled = r#"where c.status = 'done' and (c."challengerId" = $1 or c."opponentId" = $1)
        order by c."settledAt" desc, c.id limit 50"#;
    let both: [&dyn Arg; 2] = [me, &now];
    let one: [&dyn Arg; 1] = [me];
    let (opted_out, mut received, mut sent, mut settled, blocked) = tokio::try_join!(
        ctx.db.one("rmhTypeChallengeOptOut.one", opted_out, &one),
        challenge_list(&ctx, me, &received, &both),
        challenge_list(&ctx, me, &sent, &both),
        challenge_list(&ctx, me, settled, &one),
        blocked_with(&ctx, me),
    )?;
    for list in [&mut received, &mut sent, &mut settled] {
        list.retain(|row| {
            !blocked.contains(if row.role == "challenger" { &row.opponent.id } else { &row.challenger.id })
        });
    }
    Ok(Json(Challenges { enabled: opted_out.is_none(), received, sent, settled }))
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn decline(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let sql = r#"update rmhtype_challenge set status = 'declined', "settledAt" = $3
        where id = $1 and "opponentId" = $2 and status = 'pending' returning id"#;
    let (id, now) = (ctx.param("id"), At::now());
    if ctx.db.all("rmhTypeChallenge.decline", sql, &[&id, &ctx.me()?.id, &now]).await?.len() != 1 {
        return Ok(Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)"));
    }
    Reply::json(&Done { success: true })
}

struct Switch(bool);

impl Input for Switch {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Switch(object(given.body)?.must("enabled", boolean)?))
    }
}

#[derive(Serialize)]
struct Switched {
    success: bool,
    enabled: bool,
}

async fn challenge_settings(ctx: Ctx, Switch(enabled): Switch) -> Result<Json<Switched>, Fail> {
    let me = &ctx.me()?.id;
    if enabled {
        let sql = r#"delete from rmhtype_challenge_opt_out where "userId" = $1"#;
        ctx.db.all("rmhTypeChallengeOptOut.delete", sql, &[me]).await?;
    } else {
        let sql = r#"insert into rmhtype_challenge_opt_out ("userId", "createdAt") values ($1, $2)
            on conflict ("userId") do nothing"#;
        ctx.db.all("rmhTypeChallengeOptOut.create", sql, &[me, &At::now()]).await?;
    }
    Ok(Json(Switched { success: true, enabled }))
}

#[derive(Serialize)]
struct Mutuals {
    mutuals: Vec<Member>,
}

async fn mutuals(ctx: Ctx, (): ()) -> Result<Json<Mutuals>, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"select u.id, coalesce(up."displayName", u.name, u.handle, ''), u.handle
        from "user" u left join user_profile up on up."userId" = u.id
        where u.id <> $1 and u."deletionScheduledAt" is null and (u."bannedUntil" is null or u."bannedUntil" <= $2)
            and not exists (select 1 from rmhtype_challenge_opt_out o where o."userId" = u.id)
            and exists (select 1 from follow f where f."followingId" = u.id and f."followerId" = $1)
            and exists (select 1 from follow f where f."followerId" = u.id and f."followingId" = $1)
        order by u.handle, u.id limit 200"#;
    let rows = ctx.db.all("user.mutuals", sql, &[me, &At::now()]).await?;
    let blocked = blocked_with(&ctx, me).await?;
    let mut mutuals = Vec::new();
    for row in &rows {
        let member = Member { id: row.try_get(0)?, name: row.try_get(1)?, handle: row.try_get(2)? };
        if !blocked.contains(&member.id) {
            mutuals.push(member);
        }
    }
    Ok(Json(Mutuals { mutuals }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Sendable {
    passage_id: String,
    title: String,
    wpm: f64,
    time_ms: i32,
}

#[derive(Serialize)]
struct Sendables {
    runs: Vec<Sendable>,
}

async fn challengeable(ctx: Ctx, (): ()) -> Result<Json<Sendables>, Fail> {
    let play = &ctx.build.play;
    let ids: Vec<&str> = play.passages.iter().chain(&play.code_snippets).map(|passage| passage.id.as_str()).collect();
    let sql = r#"select "passageId", wpm, "timeMs" from rmhtype_ghost where "userId" = $1 and "passageId" = any($2)
        order by wpm desc, "passageId" limit 100"#;
    let rows = ctx.db.all("rmhTypeGhost.sendable", sql, &[&ctx.me()?.id, &ids]).await?;
    let runs = rows
        .iter()
        .map(|row| {
            let passage_id: String = row.try_get(0)?;
            let title = title(&ctx, &passage_id);
            Ok(Sendable { passage_id, title, wpm: row.try_get(1)?, time_ms: row.try_get(2)? })
        })
        .collect::<Result<_, Fail>>()?;
    Ok(Json(Sendables { runs }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seeded_generator_is_javascripts() {
        let mut random = mulberry32(2026);
        let first = [random(), random(), random()];
        assert_eq!(first, [0.45540769933722913, 0.30849614599719644, 0.6611574492417276]);
        assert_eq!(day_key(At::parse("2026-12-30T23:00:00Z").unwrap()), "20261230");
    }

    #[test]
    fn a_text_is_made_normal_or_refused() {
        assert_eq!(title_of("  a\t\n b "), Some("a b".to_owned()));
        assert_eq!(title_of("a\u{1}b"), None);
        assert_eq!(body_of("a line of text\r\n\tand one more"), Some("a line of text\n  and one more".to_owned()));
        assert_eq!(body_of("too short"), None);
    }
}
