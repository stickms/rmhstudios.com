//! `/api/og/sohumtracker`, the dossier and any day, week or month of it (`lib/sohumtracker/og.server.ts`). A day and a
//! period are read from the tables; the front page's figures are asked of the page's own address, which sums them.

use std::sync::Arc;
use std::time::Duration;

use http::Method;
use serde_json::Value;
use site_api::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use site_api::fail::Fail;
use site_api::js::{self, At};
use site_api::reply::Reply;

use crate::chrome::Stat;
use crate::page_card::{self, PageCard};
use crate::{Env, OG_LIMIT, png, undrawn};

const SUBJECT: &str = "169194892269060096";
const NAME: &str = "Sohum Joshi";
const ZONE: &str = "America/New_York";

pub fn endpoints(env: &Arc<Env>) -> Vec<Endpoint> {
    let env = env.clone();
    vec![
        endpoint(Method::GET, "/api/og/sohumtracker", move |ctx, asked: Asked| card(env.clone(), ctx, asked))
            .for_whom(Who::Unasked)
            .limit(OG_LIMIT),
    ]
}

struct Asked {
    date: Option<String>,
    week: Option<String>,
    month: Option<String>,
}

impl Input for Asked {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let at_most = |name, most| match given.query.last(name) {
            Some(value) if js::len(value) > most => Err(Invalid::Query),
            value => Ok(value.filter(|value| !value.is_empty()).map(str::to_owned)),
        };
        Ok(Asked { date: at_most("date", 10)?, week: at_most("week", 8)?, month: at_most("month", 7)? })
    }
}

/// `formatDuration`.
fn duration(seconds: i64) -> String {
    if seconds <= 0 {
        return "—".to_owned();
    }
    let (hours, minutes) = (seconds / 3600, seconds % 3600 / 60);
    match (hours, minutes) {
        (0, 0) => format!("{seconds}s"),
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

/// `formatCount`.
fn count(n: i64) -> String {
    let digits = n.max(0).to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Whether `text` is digits and the given marks, in the places of `shape`, where `0` is any digit.
fn shaped(text: &str, shape: &str) -> bool {
    text.len() == shape.len()
        && text.bytes().zip(shape.bytes()).all(|(c, s)| if s == b'0' { c.is_ascii_digit() } else { c == s })
}

/// A date the calendar has.
fn is_date(text: &str) -> bool {
    if !shaped(text, "0000-00-00") {
        return false;
    }
    let number = |from: usize, to: usize| text[from..to].parse::<u32>().unwrap_or(0);
    let (year, month, day) = (number(0, 4), number(5, 7), number(8, 10));
    let leap = year % 4 == 0 && year % 100 != 0 || year % 400 == 0;
    let days = match month {
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        1..=12 => 31,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&day)
}

fn three(signed_in: i64, voice: i64, messages: i64) -> Vec<Stat> {
    vec![
        Stat::new(duration(signed_in), "Signed in"),
        Stat::new(duration(voice), "In voice"),
        Stat::new(count(messages), "Messages"),
    ]
}

fn page(key: String, eyebrow: &str, title: String, subtitle: String, stats: Vec<Stat>, path: String) -> PageCard {
    PageCard {
        key,
        eyebrow: eyebrow.to_owned(),
        lead: NAME.to_owned(),
        title,
        subtitle,
        stats,
        path: Some(path),
        ..PageCard::default()
    }
}

async fn day(ctx: &Ctx, date: &str) -> Result<Option<PageCard>, Fail> {
    if !is_date(date) {
        return Ok(None);
    }
    // No row for a day is a day of nothing; a day that has not come is none.
    let sql = r#"select to_char($1::text::date, 'FMDay, FMMonth FMDD'),
            coalesce(d."onlineSec" + d."idleSec" + d."dndSec", 0)::bigint, coalesce(d."voiceSec", 0)::bigint,
            coalesce(d.messages, 0)::bigint, coalesce(d."gamingSec", 0)::bigint, d."updatedAt", s.headline, s.verdict
        from (select 1) one
            left join discord_watch_day d on d."discordId" = $2 and d."dateKey" = $1
            left join discord_watch_summary s on s."discordId" = $2 and s.period::text = 'day' and s."periodKey" = $1
        where $1 <= to_char(now() at time zone $3, 'YYYY-MM-DD') limit 1"#;
    let Some(row) = ctx.db.one("og.sohum.day", sql, &[&date, &SUBJECT, &ZONE]).await? else { return Ok(None) };
    let long: String = row.try_get(0)?;
    let signed_in: i64 = row.try_get(1)?;
    let voice: i64 = row.try_get(2)?;
    let messages: i64 = row.try_get(3)?;
    let gaming: i64 = row.try_get(4)?;
    let updated: Option<At> = row.try_get(5)?;
    let headline: Option<String> = row.try_get(6)?;
    let verdict: Option<String> = row.try_get(7)?;
    let figures = if signed_in == 0 && voice == 0 && messages == 0 && gaming == 0 {
        "Nothing recorded. Not online, no voice, no messages, no games.".to_owned()
    } else {
        format!(
            "{} signed in, {} in voice, {} messages, {} in games.",
            duration(signed_in),
            duration(voice),
            count(messages),
            duration(gaming)
        )
    };
    let key = format!("sohumtracker:day:{date}:{}", updated.map_or_else(|| "empty".into(), |at| at.0.to_string()));
    Ok(Some(page(
        key,
        "Activity Report",
        headline.filter(|h| !h.is_empty()).unwrap_or(long),
        verdict.filter(|v| !v.is_empty()).unwrap_or(figures),
        three(signed_in, voice, messages),
        format!("/sohumtracker/{date}"),
    )))
}

/// A week or a month, up to today. None for one that has not begun or is no period.
async fn period(ctx: &Ctx, week: bool, key: &str) -> Result<Option<PageCard>, Fail> {
    let found = if week {
        let shaped = shaped(key, "0000-W00")
            && !key.starts_with("0000")
            && (1..=53).contains(&key[6..].parse::<u32>().unwrap_or(0));
        if !shaped {
            return Ok(None);
        }
        // A week 53 that its year does not have reads back as another week.
        let sql = r#"select to_char(d, 'YYYY-MM-DD'), to_char(d + 6, 'YYYY-MM-DD'),
                'Week of ' || to_char(d, 'Mon FMDD') || ' – ' || to_char(d + 6, 'Mon FMDD'),
                to_char(now() at time zone $2, 'YYYY-MM-DD')
            from (select to_date($1, 'IYYY-"W"IW') as d) week where to_char(d, 'IYYY-"W"IW') = $1"#;
        ctx.db.one("og.sohum.week", sql, &[&key, &ZONE]).await?
    } else {
        if !(shaped(key, "0000-00") && is_date(&format!("{key}-01"))) {
            return Ok(None);
        }
        let sql = r#"select to_char(d, 'YYYY-MM-DD'), to_char(d + interval '1 month - 1 day', 'YYYY-MM-DD'),
                to_char(d, 'FMMonth YYYY'), to_char(now() at time zone $2, 'YYYY-MM-DD')
            from (select ($1::text || '-01')::date as d) month"#;
        ctx.db.one("og.sohum.month", sql, &[&key, &ZONE]).await?
    };
    let Some(row) = found else { return Ok(None) };
    let first: String = row.try_get(0)?;
    let end: String = row.try_get(1)?;
    let label: String = row.try_get(2)?;
    let today: String = row.try_get(3)?;
    if first > today {
        return Ok(None);
    }
    // A period in progress ends today.
    let last = end.min(today);
    let period = if week { "week" } else { "month" };
    let sql = r#"select coalesce(sum("onlineSec" + "idleSec" + "dndSec"), 0)::bigint,
            coalesce(sum("voiceSec"), 0)::bigint, coalesce(sum(messages), 0)::bigint,
            count(*) filter (where "voiceSec" > 0 or messages > 0 or "gamingSec" > 0),
            max("updatedAt"), ($3::text::date - $2::text::date + 1)::bigint
        from discord_watch_day where "discordId" = $1 and "dateKey" >= $2 and "dateKey" <= $3"#;
    let totals = ctx.db.one("og.sohum.period", sql, &[&SUBJECT, &first, &last]).await?;
    let totals = totals.ok_or_else(|| Fail::broke("no totals"))?;
    let presence: i64 = totals.try_get(0)?;
    let voice: i64 = totals.try_get(1)?;
    let messages: i64 = totals.try_get(2)?;
    let active: i64 = totals.try_get(3)?;
    let updated: Option<At> = totals.try_get(4)?;
    let days: i64 = totals.try_get(5)?;
    let sql = r#"select headline, verdict from discord_watch_summary
        where "discordId" = $1 and period::text = $2 and "periodKey" = $3 limit 1"#;
    let summary = ctx.db.one("og.sohum.summary", sql, &[&SUBJECT, &period, &key]).await?;
    let (headline, verdict): (Option<String>, Option<String>) = match summary {
        Some(row) => (row.try_get(0)?, row.try_get(1)?),
        None => (None, None),
    };
    let figures = if presence == 0 && voice == 0 && messages == 0 {
        "Nothing recorded across the whole period.".to_owned()
    } else {
        format!(
            "{} signed in, {} in voice, {} messages, on {active} of {days} days.",
            duration(presence),
            duration(voice),
            count(messages)
        )
    };
    let stamp = updated.map_or_else(|| "empty".into(), |at| at.0.to_string());
    Ok(Some(page(
        format!("sohumtracker:{period}:{key}:{stamp}"),
        if week { "Weekly Review" } else { "Monthly Review" },
        headline.filter(|h| !h.is_empty()).unwrap_or(label),
        verdict.filter(|v| !v.is_empty()).unwrap_or(figures),
        three(presence, voice, messages),
        format!("/sohumtracker/{period}/{key}"),
    )))
}

/// The front page's card, from 30 days of `/api/sohumtracker/activity`.
async fn overview(env: &Env) -> Option<PageCard> {
    let body = env.host.own("/api/sohumtracker/activity?days=30").await?;
    let state: Value = serde_json::from_slice(&body).ok()?;
    let totals = state.get("totals")?;
    let total = |name: &str| totals.get(name).and_then(Value::as_i64);
    let (presence, voice, mobile) = (total("presenceSec")?, total("voiceSec")?, total("mobileSec")?);
    let days = total("days")?;
    let jobs = match total("daysSinceJobMention") {
        None => format!("Work has not come up once in {days} days."),
        Some(0) => "He mentioned looking for work today.".to_owned(),
        Some(since) => format!("{since} days since he mentioned looking for work."),
    };
    let in_voice = state.pointer("/live/voice/durationSec").and_then(Value::as_i64);
    let subtitle = match in_voice {
        Some(so_far) => format!("In voice right now — {} and counting. {jobs}", duration(so_far)),
        None => format!(
            "{} signed in to Discord over the last {days} days, {} of it on his phone. {jobs}",
            duration(presence),
            duration(mobile)
        ),
    };
    // To the minute, so that a burst of crawlers shares one picture.
    let minute = js::head(state.get("generatedAt")?.as_str()?, 16);
    let live = if in_voice.is_some() { "live" } else { "idle" };
    Some(page(
        format!("sohumtracker:overview:{minute}:{live}"),
        "Standing Review",
        "What Is Sohum Doing Right Now?".to_owned(),
        subtitle,
        vec![
            Stat::new(duration(presence), "Signed in, 30d"),
            Stat::new(duration(voice), "In voice"),
            Stat::new(duration(mobile), "On mobile"),
        ],
        "/sohumtracker".to_owned(),
    ))
}

/// The most specific first. None when nothing could be read.
async fn read(env: &Env, ctx: &Ctx, asked: &Asked) -> Result<Option<PageCard>, Fail> {
    if let Some(date) = &asked.date
        && let Some(card) = day(ctx, date).await?
    {
        return Ok(Some(card));
    }
    if let Some(week) = &asked.week
        && let Some(card) = period(ctx, true, week).await?
    {
        return Ok(Some(card));
    }
    if let Some(month) = &asked.month
        && let Some(card) = period(ctx, false, month).await?
    {
        return Ok(Some(card));
    }
    Ok(overview(env).await)
}

async fn card(env: Arc<Env>, ctx: Ctx, asked: Asked) -> Result<Reply, Fail> {
    // A database that is briefly down must give a card and not a broken picture.
    let found = read(&env, &ctx, &asked).await.unwrap_or_else(|why| {
        eprintln!("[cards] sohumtracker: {why:?}");
        None
    });
    let cache = match found {
        Some(_) => "public, max-age=300, s-maxage=900, stale-while-revalidate=3600",
        None => "public, max-age=30, s-maxage=30",
    };
    let card = found.unwrap_or_else(|| {
        page(
            "sohumtracker:unavailable".into(),
            "Standing Review",
            "What Is Sohum Doing Right Now?".into(),
            "The record is briefly unavailable. He is not.".into(),
            Vec::new(),
            "/sohumtracker".into(),
        )
    });
    let body = page_card::png(&env, card, Duration::from_secs(30 * 60)).await.map_err(undrawn)?;
    Ok(png(body, cache))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_is_one_the_calendar_has() {
        assert!(is_date("2028-02-29") && !is_date("2027-02-29") && !is_date("2027-13-01"));
        assert_eq!((duration(0), duration(59), duration(3660)), ("—".into(), "59s".into(), "1h 1m".into()));
        assert_eq!(count(12_345), "12,345");
    }
}
