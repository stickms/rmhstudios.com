//! Smaller pages of the desk: deleting a Log, hiding a context note, the coming daily puzzles and their reports, the
//! DeepSeek balance that was recorded, the coin supply and which email designers are set up.

use std::collections::HashMap;
use std::time::Duration;

use bytes::Bytes;
use http::{Method, Request, StatusCode, header};
use http_body_util::{BodyExt, Full, Limited};
use serde::{Deserialize, Serialize};

use super::admin::{log_action, record_action};
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY, Json};
use crate::limit::{READ, WRITE};
use crate::notify::{self, Notice, Preview, Type};
use crate::reply::Reply;
use crate::valid::{No, boolean, object, one_of, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::DELETE, "/api/admin/blog", delete_log).limit(WRITE.by_member()),
        endpoint(Method::PATCH, "/api/admin/context-notes/$id", hide_note).limit(WRITE),
        endpoint(Method::GET, "/api/admin/daily-puzzles", puzzles).limit(READ),
        endpoint(Method::POST, "/api/admin/daily-puzzles/review", review).limit(WRITE),
        endpoint(Method::GET, "/api/admin/deepseek/balance", balance).limit(READ),
        endpoint(Method::GET, "/api/admin/deepseek/history", deepseek).limit(READ),
        endpoint(Method::POST, "/api/admin/deepseek/refresh", refresh_balance).limit(WRITE).empty_body(),
        endpoint(Method::GET, "/api/admin/economy", economy),
        endpoint(Method::GET, "/api/admin/email/ai/design", designers),
    ]
    .into_iter()
    .map(|endpoint| endpoint.for_whom(Who::Admin))
    .collect()
}

// --- a Log ---------------------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn delete_log(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let Some(slug) = query.first("slug").filter(|slug| !slug.is_empty()) else {
        return Ok(Reply::error(400, "Slug is required"));
    };
    let slug = slug.to_owned();
    if ctx.db.one("blogPost.delete", "delete from blog_post where slug = $1 returning id", &[&slug]).await?.is_none() {
        // Node means to answer 404 here, and its driver's error gets past the check: a 500.
        return Err(Fail::broke("no such Log"));
    }
    super::admin_logs::drop_log_caches(&ctx).await;
    log_action(&ctx, &me, "blog.delete", "BlogPost", &slug, None).await;
    Reply::json(&Done { success: true })
}

// --- a context note ------------------------------------------------------------------------------------------------

struct Hide(bool);

impl Input for Hide {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Hide(object(given.body)?.must("hidden", boolean)?))
    }
}

/// `syncHasNote`.
async fn sync_has_note(ctx: &Ctx, post: &str) -> Result<(), Fail> {
    let sql = r#"update rmheet set "hasNote" = not "hasNote", "updatedAt" = $2 where id = $1 and "hasNote" =
        ((select count(*) from context_note where "postId" = $1 and visible and not hidden) = 0)"#;
    ctx.db.all("rmheet.hasNote", sql, &[&post.to_owned(), &At::now()]).await?;
    Ok(())
}

/// `shouldShowNote` (lib/context-notes/bridging.ts): raters who usually disagree both found it helpful.
fn bridges(raters: &[String], not_helpful: i64, history: &HashMap<String, HashMap<String, bool>>) -> bool {
    let helpful = raters.len();
    if helpful < 3 || (helpful as f64) / ((helpful as i64 + not_helpful) as f64) < 0.7 {
        return false;
    }
    let eligible: Vec<&HashMap<String, bool>> =
        raters.iter().filter_map(|r| history.get(r)).filter(|h| h.len() >= 5).collect();
    eligible.iter().enumerate().any(|(i, a)| {
        eligible[i + 1..].iter().any(|b| {
            let both: Vec<bool> = a.iter().filter_map(|(note, said)| b.get(note).map(|other| other == said)).collect();
            both.len() >= 3 && (both.iter().filter(|same| **same).count() as f64) / (both.len() as f64) < 0.4
        })
    })
}

/// `refreshNote`.
async fn refresh(ctx: &Ctx, note: &str) -> Result<(), Fail> {
    let note = note.to_owned();
    let sql = r#"select "postId", hidden from context_note where id = $1"#;
    let Some(row) = ctx.db.one("contextNote.byId", sql, &[&note]).await? else { return Ok(()) };
    let (post, hidden): (String, bool) = (row.try_get(0)?, row.try_get(1)?);
    let counts = r#"select count(*) filter (where helpful), count(*) filter (where not helpful)
        from context_note_rating where "noteId" = $1"#;
    let sample = r#"select "raterId" from context_note_rating where "noteId" = $1 and helpful
        order by "createdAt" desc, id limit 40"#;
    let of_note: [&dyn crate::db::Arg; 1] = [&note];
    let (counts, sample) = tokio::try_join!(
        ctx.db.one("contextNoteRating.counts", counts, &of_note),
        ctx.db.all("contextNoteRating.helpful", sample, &of_note),
    )?;
    let counts = counts.ok_or_else(|| Fail::broke("no counts"))?;
    let (helpful, not_helpful): (i64, i64) = (counts.try_get(0)?, counts.try_get(1)?);
    let raters = sample.iter().map(|row| row.try_get(0)).collect::<Result<Vec<String>, _>>()?;
    let mut history = HashMap::<String, HashMap<String, bool>>::new();
    if raters.len() >= 3 {
        let sql = r#"select "raterId", "noteId", helpful from context_note_rating
            where "raterId" = any($1) and "noteId" <> $2 order by "createdAt" desc, id limit 4000"#;
        for row in ctx.db.all("contextNoteRating.history", sql, &[&raters, &note]).await? {
            history.entry(row.try_get(0)?).or_default().insert(row.try_get(1)?, row.try_get(2)?);
        }
    }
    let visible = !hidden && bridges(&raters, not_helpful, &history);
    let sql = r#"update context_note set "helpfulCount" = $2, "notCount" = $3, visible = $4 where id = $1"#;
    let args: [&dyn crate::db::Arg; 4] = [&note, &(helpful as i32), &(not_helpful as i32), &visible];
    ctx.db.all("contextNote.counts", sql, &args).await?;
    sync_has_note(ctx, &post).await
}

#[derive(Serialize)]
struct Hidden {
    ok: bool,
}

async fn hide_note(ctx: Ctx, Hide(hidden): Hide) -> Result<Reply, Fail> {
    let note = ctx.param("id").to_owned();
    let sql = r#"select "postId" from context_note where id = $1"#;
    let Some(row) = ctx.db.one("contextNote.post", sql, &[&note]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let post: String = row.try_get(0)?;
    let sql = if hidden {
        "update context_note set hidden = true, visible = false where id = $1"
    } else {
        "update context_note set hidden = false where id = $1"
    };
    ctx.db.all("contextNote.hide", sql, &[&note]).await?;
    if hidden {
        sync_has_note(&ctx, &post).await?;
    } else {
        refresh(&ctx, &note).await?;
    }
    Reply::json(&Hidden { ok: true })
}

// --- the daily puzzles ---------------------------------------------------------------------------------------------

struct Mode(&'static str);

impl Input for Mode {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        given.query.one_of("mode", MODES)?.map(Mode).ok_or(Invalid::Query)
    }
}

/// `str`: a text, or a number as JavaScript writes it.
fn said(value: Option<&Json>) -> String {
    match value {
        Some(Json::String(text)) => text.clone(),
        Some(Json::Number(n)) => ryu_js::Buffer::new().format(*n).to_owned(),
        _ => String::new(),
    }
}

/// `Number(value)`.
fn as_number(value: Option<&Json>) -> f64 {
    match value {
        Some(Json::Number(n)) => *n,
        Some(Json::String(text)) => js::number(text),
        Some(Json::Null) => 0.0,
        Some(Json::Bool(yes)) => f64::from(u8::from(*yes)),
        _ => f64::NAN,
    }
}

fn list(value: Option<&Json>) -> &[Json] {
    value.and_then(Json::as_array).unwrap_or_default()
}

fn lines(parts: impl IntoIterator<Item = String>) -> String {
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join("\n")
}

/// `describePuzzle`: what a player sees, and the answer.
fn describe(mode: &str, data: &Json) -> (String, String) {
    let of = |value: &Json, key: &str| said(value.get(key));
    let solution = data.get("_solution");
    match mode {
        "alibi" => {
            let contradiction = solution.and_then(|s| s.get("contradiction"));
            let alibis = list(data.get("suspects")).iter().map(|s| format!("{}: {}", of(s, "name"), of(s, "alibi")));
            (
                lines(std::iter::once(of(data, "scenario")).chain(alibis)),
                lines([
                    format!("Guilty: {}", said(solution.and_then(|s| s.get("guiltyName")))),
                    said(contradiction.and_then(|c| c.get("explanation"))),
                ]),
            )
        }
        "spectrum" => {
            let names = list(data.get("items")).iter().map(|i| of(i, "name"));
            let mut ranked: Vec<&Json> = list(solution).iter().collect();
            ranked.sort_by(|a, b| {
                (as_number(a.get("trueRank")) - as_number(b.get("trueRank")))
                    .partial_cmp(&0.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let answers = ranked
                .into_iter()
                .map(|i| format!("{}. {} ({})", of(i, "trueRank"), of(i, "name"), of(i, "displayValue")));
            (
                lines(std::iter::once(of(data, "label")).chain(names)),
                lines(answers.chain(std::iter::once(of(data, "_funFact")))),
            )
        }
        "outcast" => {
            let rounds = list(data.get("rounds"));
            let puzzle = rounds.iter().map(|round| {
                let items: Vec<String> = list(round.get("items")).iter().map(|i| of(i, "name")).collect();
                format!("Round {}: {}", of(round, "roundNumber"), items.join(", "))
            });
            let answer = rounds.iter().map(|round| {
                let sol = |key: &str| said(round.get("_solution").and_then(|s| s.get(key)));
                let (name, number) = (sol("outcastName"), of(round, "roundNumber"));
                format!("Round {number}: {name} ({}; red herring: {})", sol("trait"), sol("redHerring"))
            });
            (lines(puzzle), lines(answer))
        }
        "chainlink" => {
            let chain: Vec<String> = list(data.get("_exampleChain")).iter().map(|w| said(Some(w))).collect();
            let why = list(data.get("_connectionExplanations")).iter().map(|w| said(Some(w)));
            (
                lines([
                    format!("{} to {}", of(data, "startWord"), of(data, "endWord")),
                    format!("Par: {} links", of(data, "parLinks")),
                ]),
                lines(std::iter::once(chain.join(" > ")).chain(why)),
            )
        }
        _ => {
            let shown = list(data.get("statements")).iter().map(|s| of(s, "text"));
            let answers = list(solution).iter().map(|s| {
                let kind = if s.get("isFake").and_then(Json::as_bool) == Some(true) { "Fake" } else { "True" };
                format!("{kind}: {} ({})", of(s, "text"), of(s, "explanation"))
            });
            (lines(std::iter::once(of(data, "topic")).chain(shown)), lines(answers))
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Puzzle {
    id: String,
    created_at: At,
    source: String,
    puzzle_text: String,
    answer_text: String,
}

#[derive(Serialize, Default)]
struct Counts {
    #[serde(rename = "two-answers")]
    two_answers: i64,
    #[serde(rename = "wrong-answer")]
    wrong_answer: i64,
    unclear: i64,
    other: i64,
}

impl Counts {
    fn of(&mut self, kind: &str) -> Option<&mut i64> {
        match kind {
            "two-answers" => Some(&mut self.two_answers),
            "wrong-answer" => Some(&mut self.wrong_answer),
            "unclear" => Some(&mut self.unclear),
            "other" => Some(&mut self.other),
            _ => None,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    id: String,
    handle: Option<String>,
    kind: String,
    note: Option<String>,
    at: At,
    reviewed_at: Option<At>,
}

#[derive(Serialize)]
struct Review {
    outcome: String,
    note: Option<String>,
    #[serde(skip)]
    at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    date_key: String,
    relation: &'static str,
    puzzle: Option<Puzzle>,
    score_count: i64,
    replaceable: bool,
    generatable: bool,
    report_counts: Counts,
    reports: Vec<Report>,
    open_report_count: i64,
    review: Option<Review>,
}

#[derive(Serialize)]
struct Puzzles {
    mode: &'static str,
    today: String,
    days: Vec<Day>,
}

async fn puzzles(ctx: Ctx, Mode(mode): Mode) -> Result<Reply, Fail> {
    let now = At::now();
    // The days are New York's: today and two ahead, seven behind, and when each starts.
    let sql = r#"select to_char(t.today + n, 'YYYY-MM-DD'), n,
        (extract(epoch from ((t.today + n)::timestamp at time zone 'America/New_York')) * 1000)::int8
        from (select ($1::timestamp at time zone 'UTC' at time zone 'America/New_York')::date as today) t,
        generate_series(2, -7, -1) n order by n desc"#;
    let calendar = ctx.db.all("dailyPuzzle.days", sql, &[&now]).await?;
    let mut days = Vec::new();
    let mut today = String::new();
    for row in &calendar {
        let date_key: String = row.try_get(0)?;
        let n: i32 = row.try_get(1)?;
        let starts: i64 = row.try_get(2)?;
        if n == 0 {
            today.clone_from(&date_key);
        }
        days.push((
            starts - now.0 > 10 * 60_000,
            Day {
                date_key,
                relation: if n > 0 {
                    "future"
                } else if n == 0 {
                    "today"
                } else {
                    "past"
                },
                puzzle: None,
                score_count: 0,
                replaceable: false,
                generatable: n > 0,
                report_counts: Counts::default(),
                reports: Vec::new(),
                open_report_count: 0,
                review: None,
            },
        ));
    }
    let keys: Vec<String> = days.iter().map(|(_, day)| day.date_key.clone()).collect();
    let mode_asked = mode.to_owned();
    let puzzles = r#"select id, "dateKey", source::text, data, "createdAt" from daily_puzzle
        where "gameMode"::text = $1 and "dateKey" = any($2)"#;
    let scores = r#"select "dateKey", count(*) from daily_puzzle_score
        where "gameMode"::text = $1 and "dateKey" = any($2) group by "dateKey""#;
    let grouped = r#"select "dateKey", kind::text, count(*) from daily_puzzle_report
        where "gameMode"::text = $1 and "dateKey" = any($2) group by "gameMode", "dateKey", kind"#;
    let rows = r#"select r.id, r."dateKey", r.kind::text, r.note, r."updatedAt", r."reviewedAt",
        r."reviewOutcome"::text, r."reviewNote", u.handle from daily_puzzle_report r join "user" u on u.id = r."userId"
        where r."gameMode"::text = $1 and r."dateKey" = any($2) order by r."updatedAt" desc, r.id limit 500"#;
    let args: [&dyn crate::db::Arg; 2] = [&mode_asked, &keys];
    let (puzzles, scores, grouped, rows) = tokio::try_join!(
        ctx.db.all("dailyPuzzle.days", puzzles, &args),
        ctx.db.all("dailyPuzzleScore.days", scores, &args),
        ctx.db.all("dailyPuzzleReport.counts", grouped, &args),
        ctx.db.all("dailyPuzzleReport.list", rows, &args),
    )?;
    let place = |days: &[(bool, Day)], key: &str| days.iter().position(|(_, day)| day.date_key == key);
    for row in &puzzles {
        let Some(i) = place(&days, row.try_get(1)?) else { continue };
        let (puzzle_text, answer_text) = describe(mode, &row.try_get::<_, Json>(3)?);
        days[i].1.puzzle = Some(Puzzle {
            id: row.try_get(0)?,
            source: row.try_get(2)?,
            created_at: row.try_get(4)?,
            puzzle_text,
            answer_text,
        });
    }
    for row in &scores {
        let Some(i) = place(&days, row.try_get(0)?) else { continue };
        days[i].1.score_count = row.try_get(1)?;
    }
    for row in &grouped {
        let Some(i) = place(&days, row.try_get(0)?) else { continue };
        if let Some(count) = days[i].1.report_counts.of(row.try_get(1)?) {
            *count = row.try_get(2)?;
        }
    }
    for row in &rows {
        let Some(i) = place(&days, row.try_get(1)?) else { continue };
        let kind: String = row.try_get(2)?;
        if days[i].1.report_counts.of(&kind).is_none() {
            continue;
        }
        let reviewed: Option<At> = row.try_get(5)?;
        let day = &mut days[i].1;
        day.reports.push(Report {
            id: row.try_get(0)?,
            handle: row.try_get(8)?,
            kind,
            note: row.try_get(3)?,
            at: row.try_get(4)?,
            reviewed_at: reviewed,
        });
        match reviewed {
            None => day.open_report_count += 1,
            Some(at) => {
                let outcome: Option<String> = row.try_get(6)?;
                if let Some(outcome) = outcome.filter(|o| o == "fault" || o == "stands")
                    && day.review.as_ref().is_none_or(|known| at.0 > known.at)
                {
                    day.review = Some(Review { outcome, note: row.try_get(7)?, at: at.0 });
                }
            }
        }
    }
    let days = days
        .into_iter()
        .map(|(in_time, mut day)| {
            day.replaceable = day.puzzle.is_some() && day.score_count == 0 && day.generatable && in_time;
            day.generatable = day.puzzle.is_none() && day.generatable;
            day
        })
        .collect();
    Reply::json(&Puzzles { mode, today, days })
}

const MODES: &[&str] = &["alibi", "spectrum", "outcast", "chainlink", "impostor"];

struct Outcome {
    mode: &'static str,
    day: String,
    fault: bool,
    note: Option<String>,
}

impl Input for Outcome {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = object(given.body)?;
        let day = fields.must("dateKey", text(10..=10))?;
        let shaped =
            day.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
        if !shaped {
            return Err(No.into());
        }
        Ok(Outcome {
            mode: fields.must("gameMode", one_of(MODES))?,
            day: day.to_owned(),
            fault: fields.must("outcome", one_of(&["fault", "stands"]))? == "fault",
            note: fields.maybe("note", text(0..=300))?.map(str::to_owned),
        })
    }
}

#[derive(Serialize)]
struct Reviewed {
    ok: bool,
    reviewed: usize,
}

/// `reviewReports`: each open report of the day is claimed once, and only the claimed reporters are told.
async fn review(ctx: Ctx, Outcome { mode, day, fault, note }: Outcome) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    // A real day, from thirteen before New York's today up to it. The text sorts as the days do.
    let sql = r#"select to_char(t.today, 'YYYY-MM-DD'), to_char(t.today - 13, 'YYYY-MM-DD')
        from (select ($1::timestamp at time zone 'UTC' at time zone 'America/New_York')::date as today) t"#;
    let row = ctx.db.one("dailyPuzzle.window", sql, &[&At::now()]).await?.ok_or_else(|| Fail::broke("no day"))?;
    let (today, oldest): (String, String) = (row.try_get(0)?, row.try_get(1)?);
    let real = At::parse(&day).is_some_and(|at| at.to_string().starts_with(day.as_str()));
    if !real || day > today || day < oldest {
        return Ok(Reply::code(400, "INVALID_INPUT", "Check the form and try again"));
    }
    let note = note.as_deref().map(js::trim).filter(|note| !note.is_empty()).map(str::to_owned);
    let outcome = if fault { "fault" } else { "stands" };
    let mode_asked = mode.to_owned();

    let tx = ctx.db.begin().await?;
    let key = format!("daily-puzzle-report:{mode}:{day}");
    tx.all("advisory.lock", "select pg_advisory_xact_lock(hashtext($1))", &[&key]).await?;
    let sql = r#"select id, "userId" from daily_puzzle_report where "gameMode"::text = $1 and "dateKey" = $2
        and "reviewedAt" is null order by "createdAt", id limit 500"#;
    let open = tx.all("dailyPuzzleReport.open", sql, &[&mode_asked, &day]).await?;
    let reviewed_at = At::now();
    let mut won: Vec<(String, String)> = Vec::new();
    for row in &open {
        let id: String = row.try_get(0)?;
        let sql = r#"update daily_puzzle_report set "reviewedAt" = $2, "reviewOutcome" = $3, "reviewNote" = $4,
            "updatedAt" = $5 where id = $1 and "reviewedAt" is null returning id"#;
        let args: [&dyn crate::db::Arg; 5] = [&id, &reviewed_at, &outcome, &note, &At::now()];
        if !tx.all("dailyPuzzleReport.claim", sql, &args).await?.is_empty() {
            won.push((id, row.try_get(1)?));
        }
    }
    if !won.is_empty() {
        let target = format!("{mode}:{day}");
        let detail = format!("{mode} {day}: {outcome}, {} reports", won.len());
        record_action(&tx, &me, "daily-puzzle-report-review", "daily_puzzle", &target, Some(&detail)).await?;
    }
    tx.commit().await?;

    let verdict = if fault {
        "You were right: the puzzle had a fault. Thank you."
    } else {
        "We checked the puzzle and its answer stands."
    };
    let said = note.as_ref().map(|note| format!(" {note}")).unwrap_or_default();
    let fallback = format!("Your report on the {mode} puzzle for {day}: {verdict}{said}");
    let link = format!("/daily/{mode}");
    for (id, user) in &won {
        let params = vec![
            ("mode", mode.into()),
            ("dateKey", day.as_str().into()),
            ("outcome", outcome.into()),
            ("note", note.as_deref().unwrap_or("").into()),
        ];
        let notice = Notice {
            entity: Some(("puzzle_report", id)),
            preview: Preview::Said { text: &fallback, key: "puzzle-report-reviewed", params },
            link: Some(&link),
            ..Notice::new(user, Type::System)
        };
        notify::create(&ctx.app, &notice).await;
    }
    Reply::json(&Reviewed { ok: true, reviewed: won.len() })
}

// --- the DeepSeek balance as it was recorded -----------------------------------------------------------------------

struct Hours(i64);

impl Input for Hours {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Hours(given.query.integer("hours", 1..=9600)?.unwrap_or(168)))
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Point {
    hour: At,
    total: f64,
    granted: f64,
    topped_up: f64,
    source: String,
    delta: Option<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Burn {
    spent: f64,
    span_hours: f64,
    per_hour: Option<f64>,
    per_day: Option<f64>,
    hours_remaining: Option<f64>,
    days_remaining: Option<f64>,
    latest: Option<f64>,
    topped_up: f64,
}

#[derive(Serialize)]
struct Series {
    currency: String,
    points: Vec<Point>,
    summary: Burn,
}

#[derive(Serialize)]
struct History {
    hours: i64,
    series: Vec<Series>,
}

const HOUR: i64 = 3_600_000;

fn round4(n: f64) -> f64 {
    (n * 10_000.0 + 0.5).floor() / 10_000.0
}

/// `summarizeBurn`.
fn burn(points: &[Point]) -> Burn {
    let latest = points.last().map(|p| p.total);
    let (mut spent, mut topped_up) = (0.0, 0.0);
    for delta in points.iter().filter_map(|p| p.delta) {
        if delta < 0.0 {
            spent += -delta;
        } else {
            topped_up += delta;
        }
    }
    let span = match points {
        [first, .., last] => ((last.hour.0 - first.hour.0) as f64 / HOUR as f64 + 0.5).floor(),
        _ => 0.0,
    };
    let per_hour = (span > 0.0).then(|| spent / span);
    let hours = per_hour.filter(|rate| *rate > 0.0).zip(latest).map(|(rate, latest)| latest / rate);
    Burn {
        spent: round4(spent),
        span_hours: span,
        per_hour,
        per_day: per_hour.map(|rate| rate * 24.0),
        hours_remaining: hours,
        days_remaining: hours.map(|hours| hours / 24.0),
        latest,
        topped_up: round4(topped_up),
    }
}

async fn deepseek(ctx: Ctx, Hours(hours): Hours) -> Result<Reply, Fail> {
    let since = At::now().plus(-hours * HOUR);
    let sql = r#"select "createdAt", currency, "totalBalance"::float8, "grantedBalance"::float8,
        "toppedUpBalance"::float8, source from deepseek_balance_snapshot where "createdAt" >= $1 order by "createdAt""#;
    // One point an hour for each currency, the latest of the hour; and how often each currency was sampled.
    let mut found: Vec<(String, usize, Vec<Point>)> = Vec::new();
    for row in ctx.db.all("deepseekBalanceSnapshot.since", sql, &[&since]).await? {
        let at: At = row.try_get(0)?;
        let currency: String = row.try_get(1)?;
        let point = Point {
            hour: At(at.0.div_euclid(HOUR) * HOUR),
            total: row.try_get(2)?,
            granted: row.try_get(3)?,
            topped_up: row.try_get(4)?,
            source: row.try_get(5)?,
            delta: None,
        };
        let place = found.iter().position(|(known, ..)| *known == currency).unwrap_or_else(|| {
            found.push((currency, 0, Vec::new()));
            found.len() - 1
        });
        let (_, samples, points) = &mut found[place];
        *samples += 1;
        match points.last_mut() {
            Some(last) if last.hour.0 == point.hour.0 => *last = point,
            _ => points.push(point),
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| js::compare_ids(&a.0, &b.0)));
    let series = found
        .into_iter()
        .map(|(currency, _, mut points)| {
            for i in 1..points.len() {
                points[i].delta = Some(round4(points[i].total - points[i - 1].total));
            }
            let summary = burn(&points);
            Series { currency, points, summary }
        })
        .collect();
    Ok(Reply::json(&History { hours, series })?.header(header::CACHE_CONTROL, "no-store"))
}

// --- the DeepSeek balance as it is now ------------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Purse {
    currency: String,
    total_balance: f64,
    granted_balance: f64,
    topped_up_balance: f64,
}

/// The value that both servers keep for half a minute.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Balance {
    is_available: bool,
    balances: Vec<Purse>,
    fetched_at: String,
}

/// The answer of `GET /user/balance` as the schema takes it.
fn balance_of(said: &Json) -> Option<Balance> {
    let amount = |of: &Json, name: &str| {
        let text = js::trim(of.get(name)?.as_str()?);
        Some(js::number(text)).filter(|n| !text.is_empty() && n.is_finite())
    };
    let purse = |of: &Json| {
        let currency = of.get("currency")?.as_str().filter(|c| (1..=8).contains(&js::len(c)))?;
        Some(Purse {
            currency: currency.to_owned(),
            total_balance: amount(of, "total_balance")?,
            granted_balance: amount(of, "granted_balance")?,
            topped_up_balance: amount(of, "topped_up_balance")?,
        })
    };
    let now = String::from_utf8(js::stringify(&At::now()).ok()?).ok()?;
    Some(Balance {
        is_available: said.get("is_available")?.as_bool()?,
        balances: said.get("balance_infos")?.as_array()?.iter().map(purse).collect::<Option<_>>()?,
        fetched_at: now.trim_matches('"').to_owned(),
    })
}

/// `fetchDeepseekBalance`. A refusal is the code alone: never the address or the key.
async fn fetch_balance() -> Result<Balance, Fail> {
    let set = |name: &str| std::env::var(name).ok().map(|v| js::trim(&v).to_owned()).filter(|v| !v.is_empty());
    let Some(key) = set("DEEPSEEK_API_KEY") else { return Err(Fail::broke("not_configured")) };
    let base = set("DEEPSEEK_BASE_URL").unwrap_or_else(|| "https://api.deepseek.com".to_owned());
    let base = base.trim_end_matches('/');
    let base = base.strip_suffix("/v1").unwrap_or(base);
    let request = Request::get(format!("{base}/user/balance"))
        .header("authorization", format!("Bearer {key}"))
        .header("accept", "application/json")
        .body(Full::new(Bytes::new()))
        .map_err(|_| Fail::broke("http_502"))?;
    let patience = Duration::from_secs(10);
    let asked = async {
        let answer = crate::outbound::send(request, patience).await.map_err(|_| Fail::broke("http_502"))?;
        if !answer.status().is_success() {
            return Err(Fail::broke(format_args!("http_{}", answer.status().as_u16())));
        }
        let body = Limited::new(answer.into_body(), 1 << 20).collect().await;
        let body = body.map_err(|_| Fail::broke("invalid_response"))?.to_bytes();
        Json::parse(&body).as_ref().and_then(balance_of).ok_or_else(|| Fail::broke("invalid_response"))
    };
    tokio::time::timeout(patience, asked).await.map_err(|_| Fail::broke("timeout"))?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snap {
    created_at: At,
    currency: String,
    is_available: bool,
    total_balance: f64,
    granted_balance: f64,
    topped_up_balance: f64,
    source: String,
}

#[derive(Serialize)]
struct Upstream<'a> {
    error: &'a str,
    #[serde(rename = "upstreamStatus", skip_serializing_if = "Option::is_none")]
    status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    latest: Option<Vec<Snap>>,
}

/// `deepseekErrorResponse`: trouble over there is never a 500. Anything else is.
fn upstream(fail: Fail, latest: Option<Vec<Snap>>) -> Result<Reply, Fail> {
    let code = match &fail {
        Fail::Broke(broke) => broke.why.clone(),
        _ => return Err(fail),
    };
    let status = code.strip_prefix("http_").and_then(|n| n.parse().ok());
    let said = match code.as_str() {
        "not_configured" => StatusCode::SERVICE_UNAVAILABLE,
        "timeout" => StatusCode::GATEWAY_TIMEOUT,
        "invalid_response" => StatusCode::BAD_GATEWAY,
        _ if status.is_some() => StatusCode::BAD_GATEWAY,
        _ => return Err(fail),
    };
    let body = Upstream { error: &code, status, latest };
    Ok(Reply::json(&body)?.status(said).header(header::CACHE_CONTROL, "no-store"))
}

/// `getLatestDeepseekSnapshots`: the newest row of each currency.
async fn latest(ctx: &Ctx) -> Result<Vec<Snap>, Fail> {
    let sql = r#"select "createdAt", currency, "isAvailable", "totalBalance"::float8, "grantedBalance"::float8,
        "toppedUpBalance"::float8, source from deepseek_balance_snapshot order by "createdAt" desc, id limit 20"#;
    let mut out: Vec<Snap> = Vec::new();
    for row in ctx.db.all("deepseekBalanceSnapshot.latest", sql, &[]).await? {
        let currency: String = row.try_get(1)?;
        if out.iter().any(|known| known.currency == currency) {
            continue;
        }
        out.push(Snap {
            created_at: row.try_get(0)?,
            currency,
            is_available: row.try_get(2)?,
            total_balance: row.try_get(3)?,
            granted_balance: row.try_get(4)?,
            topped_up_balance: row.try_get(5)?,
            source: row.try_get(6)?,
        });
    }
    Ok(out)
}

#[derive(Serialize)]
struct Live<'a> {
    live: &'a Balance,
    latest: Vec<Snap>,
}

async fn balance(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let latest = latest(&ctx).await?;
    match ctx.cache.get("deepseek:balance", crate::cache::Keep::ms(30_000), fetch_balance).await {
        Ok(live) => Ok(Reply::json(&Live { live: &live, latest })?.header(header::CACHE_CONTROL, "no-store")),
        Err(fail) => upstream(fail, Some(latest)),
    }
}

#[derive(Serialize)]
struct Refreshed<'a> {
    live: &'a Balance,
    snapshots: Vec<Snap>,
}

/// `recordDeepseekBalance('manual')`: one row for each currency and hour.
async fn refresh_balance(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let live = match fetch_balance().await {
        Ok(live) => live,
        Err(fail) => return upstream(fail, None),
    };
    let at = At::parse(&live.fetched_at).ok_or_else(|| Fail::broke("no moment"))?;
    let hour = At(at.0.div_euclid(HOUR) * HOUR);
    let mut snapshots = Vec::new();
    for purse in &live.balances {
        let sql = r#"insert into deepseek_balance_snapshot (id, "createdAt", "hourBucket", currency, "isAvailable",
            "totalBalance", "grantedBalance", "toppedUpBalance", source)
            values ($1, $2, $3, $4, $5, $6::float8, $7::float8, $8::float8, 'manual')
            on conflict (currency, "hourBucket", source) do update set "createdAt" = excluded."createdAt",
            "isAvailable" = excluded."isAvailable", "totalBalance" = excluded."totalBalance",
            "grantedBalance" = excluded."grantedBalance", "toppedUpBalance" = excluded."toppedUpBalance""#;
        let id = crate::id::cuid();
        let args: [&dyn crate::db::Arg; 8] = [
            &id,
            &at,
            &hour,
            &purse.currency,
            &live.is_available,
            &purse.total_balance,
            &purse.granted_balance,
            &purse.topped_up_balance,
        ];
        ctx.db.all("deepseekBalanceSnapshot.upsert", sql, &args).await?;
        snapshots.push(Snap {
            created_at: at,
            currency: purse.currency.clone(),
            is_available: live.is_available,
            total_balance: purse.total_balance,
            granted_balance: purse.granted_balance,
            topped_up_balance: purse.topped_up_balance,
            source: "manual".to_owned(),
        });
    }
    Ok(Reply::json(&Refreshed { live: &live, snapshots })?.header(header::CACHE_CONTROL, "no-store"))
}

// --- the coin supply -----------------------------------------------------------------------------------------------

#[derive(Serialize, Clone, Default)]
struct Flow {
    #[serde(rename = "type")]
    kind: String,
    faucet: f64,
    sink: f64,
    transfer: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    window_days: f64,
    faucet: f64,
    sink: f64,
    transfer: f64,
    net_issuance: f64,
    sink_ratio: f64,
    total_float: f64,
    holders: i64,
    mean_balance: f64,
    #[serde(rename = "top1PctShare")]
    top_share: f64,
    by_type: Vec<Flow>,
    negative_balances: i64,
}

#[derive(Serialize)]
struct Economy<'a> {
    snapshot: Snapshot,
    flows: &'a Json,
    shape: &'a Json,
}

async fn economy(ctx: Ctx, query: Query) -> Result<Reply, Fail> {
    // `Number(searchParams.get('days'))`: none is 0, which is then 1.
    let raw = query.first("days").map_or(0.0, js::number);
    let days = if raw.is_finite() { raw.trunc().clamp(1.0, 365.0) } else { 30.0 };
    let since = At::now().plus(-(days as i64) * DAY);
    let grouped = |sides: &str| {
        let mut sql = Sql::new(
            r#"select type::text, coalesce(sum(amount), 0)::float8 from coin_transaction where "createdAt" >= "#,
        );
        let since = sql.arg(since);
        sql.push(&since).push(sides).push(" group by type");
        sql
    };
    let faucets = grouped(r#" and "senderId" is null"#);
    let sinks = grouped(r#" and "recipientId" is null"#);
    let transfers = grouped(r#" and "senderId" is not null and "recipientId" is not null"#);
    let float = r#"select coalesce(sum(coins), 0)::float8, count(*) filter (where coins > 0),
        count(*) filter (where coins < 0) from user_profile"#;
    let top = r#"select coins::float8 from user_profile where coins > 0 order by coins desc, id limit 1000"#;
    let (faucets, sinks, transfers, float, top) = tokio::try_join!(
        faucets.all(&ctx.db, "coinTransaction.faucets"),
        sinks.all(&ctx.db, "coinTransaction.sinks"),
        transfers.all(&ctx.db, "coinTransaction.transfers"),
        ctx.db.one("userProfile.float", float, &[]),
        ctx.db.all("userProfile.top", top, &[]),
    )?;
    let mut by_type: Vec<Flow> = Vec::new();
    for (side, rows) in [faucets, sinks, transfers].iter().enumerate() {
        for row in rows {
            let kind: String = row.try_get(0)?;
            let amount: f64 = row.try_get(1)?;
            let place = by_type.iter().position(|flow| flow.kind == kind).unwrap_or_else(|| {
                by_type.push(Flow { kind, ..Flow::default() });
                by_type.len() - 1
            });
            let flow = &mut by_type[place];
            *[&mut flow.faucet, &mut flow.sink, &mut flow.transfer][side] = amount;
        }
    }
    let total = |f: &Flow| f.faucet + f.sink + f.transfer;
    by_type.sort_by(|a, b| total(b).total_cmp(&total(a)));
    let faucet: f64 = by_type.iter().fold(0.0, |n, f| n + f.faucet);
    let sink: f64 = by_type.iter().fold(0.0, |n, f| n + f.sink);
    let transfer: f64 = by_type.iter().fold(0.0, |n, f| n + f.transfer);
    let float = float.ok_or_else(|| Fail::broke("no float"))?;
    let (total_float, holders, negative): (f64, i64, i64) = (float.try_get(0)?, float.try_get(1)?, float.try_get(2)?);
    let head = ((holders as f64 * 0.01).ceil() as usize).max(1);
    let mut richest = 0.0;
    for row in top.iter().take(head) {
        richest += row.try_get::<_, f64>(0)?;
    }
    let snapshot = Snapshot {
        window_days: days,
        faucet,
        sink,
        transfer,
        net_issuance: faucet - sink,
        sink_ratio: if faucet > 0.0 { sink / faucet } else { 0.0 },
        total_float,
        holders,
        mean_balance: if holders > 0 { (total_float / holders as f64 + 0.5).floor() } else { 0.0 },
        top_share: if total_float > 0.0 { richest / total_float } else { 0.0 },
        by_type,
        negative_balances: negative,
    };
    let said = Economy { snapshot, flows: &ctx.build.coin_flows, shape: &ctx.build.supply_shape };
    Ok(Reply::json(&said)?.header(header::CACHE_CONTROL, "private, max-age=30"))
}

// --- the email designers -------------------------------------------------------------------------------------------

#[derive(Serialize)]
struct Designers {
    deepseek: bool,
    #[serde(rename = "deepseek-reasoning")]
    reasoning: bool,
    kimi: bool,
}

async fn designers(_: Ctx, (): ()) -> Result<Reply, Fail> {
    let set = |name: &str| std::env::var(name).is_ok_and(|value| !value.is_empty());
    let deepseek = set("DEEPSEEK_API_KEY");
    Reply::json(&Designers { deepseek, reasoning: deepseek, kimi: set("KIMI_API_KEY") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_needs_raters_who_differ() {
        let history = |said: [bool; 5]| (0..5).map(|i| (i.to_string(), said[i])).collect::<HashMap<_, _>>();
        let raters: Vec<String> = ["a", "b", "c"].map(str::to_owned).into();
        let mut known = HashMap::from([("a".to_owned(), history([true; 5])), ("b".to_owned(), history([true; 5]))]);
        assert!(!bridges(&raters, 0, &known));
        known.insert("c".to_owned(), history([false; 5]));
        assert!(bridges(&raters, 0, &known));
        assert!(!bridges(&raters, 2, &known));
    }
}
