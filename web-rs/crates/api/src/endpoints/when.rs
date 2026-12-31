//! Availability polls (`lib/calendar/polls.server.ts`). Making one and locking it in tell people, and an answer is
//! measured against the slots of a time zone, which needs a database of them: those are Node's.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use http::{Method, header};
use serde::Serialize;

use crate::App;
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::endpoints::office_hours::{escape, fold, stamp};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/when", list).limit(READ),
        endpoint(Method::GET, "/api/when/$id", view).limit(READ),
        endpoint(Method::DELETE, "/api/when/$id", remove).limit(WRITE),
        endpoint(Method::GET, "/api/when/$id/ics", ics).limit(READ),
    ]
}

fn private<T: Serialize>(value: &T) -> Result<Reply, Fail> {
    Ok(Reply::json(value)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    title: String,
    role: &'static str,
    locked_start_min: Option<i32>,
    last_day_ms: i64,
    respondent_count: i64,
}

/// Midnight UTC of the day after the last of `days` days from `first`, or 0 for what is no day (`parseDay`).
fn last_day(first: &str, days: i32) -> i64 {
    At::parse(first)
        .filter(|at| first.len() == 10 && at.to_string().starts_with(first))
        .map_or(0, |at| at.0 + i64::from(days) * DAY)
}

const ITEM: &str = r#"p.id, p.title, p."lockedStartMin", p."firstDay", p.days,
    (select count(*) from availability_poll_response c where c."pollId" = p.id)"#;

async fn listed(app: &App, name: &'static str, rest: &str, member: &str) -> Result<Vec<tokio_postgres::Row>, Fail> {
    let sql = format!("select {ITEM} from availability_poll p {rest} limit 30");
    app.db.all(name, &sql, &[&member]).await
}

async fn list(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let (mine, invited, answered) = tokio::try_join!(
        listed(&ctx, "availabilityPoll.mine", r#"where p."creatorId" = $1 order by p."createdAt" desc, p.id"#, me),
        listed(
            &ctx,
            "availabilityPollInvitee.mine",
            r#"join availability_poll_invitee i on i."pollId" = p.id where i."userId" = $1 order by i.id desc"#,
            me,
        ),
        listed(
            &ctx,
            "availabilityPollResponse.mine",
            r#"join availability_poll_response r on r."pollId" = p.id where r."userId" = $1
            order by r."updatedAt" desc, r.id"#,
            me,
        ),
    )?;
    let mut seen = HashSet::new();
    let mut polls = Vec::new();
    for (role, rows) in [("organiser", mine), ("invitee", invited), ("respondent", answered)] {
        for row in rows {
            let id: String = row.try_get(0)?;
            if seen.insert(id.clone()) {
                polls.push(Item {
                    id,
                    title: row.try_get(1)?,
                    role,
                    locked_start_min: row.try_get(2)?,
                    last_day_ms: last_day(row.try_get(3)?, row.try_get(4)?),
                    respondent_count: row.try_get(5)?,
                });
            }
        }
    }

    #[derive(Serialize)]
    struct Polls {
        polls: Vec<Item>,
    }
    private(&Polls { polls })
}

#[derive(Serialize)]
struct CalPerson<'a> {
    id: &'a str,
    name: Option<&'a str>,
    handle: Option<&'a str>,
    image: Option<&'a str>,
}

fn cal(person: &Person) -> CalPerson<'_> {
    CalPerson {
        id: &person.id,
        name: person.name.as_deref(),
        handle: person.handle.as_deref(),
        image: person.image.as_deref(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Params {
    tz: String,
    first_day: String,
    days: i32,
    day_start_hour: i32,
    day_end_hour: i32,
    slot_min: i32,
}

#[derive(Serialize)]
struct Respondent<'a> {
    user: CalPerson<'a>,
    answers: &'a str,
    required: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Viewer<'a> {
    is_creator: bool,
    answers: Option<&'a str>,
    can_lock: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Poll<'a> {
    id: &'a str,
    title: String,
    description: String,
    params: Params,
    creator: CalPerson<'a>,
    community_id: Option<String>,
    group_chat_id: Option<String>,
    community_name: Option<String>,
    locked_start_min: Option<i32>,
    locked_end_min: Option<i32>,
    locked_at: Option<At>,
    locked_event_id: Option<String>,
    created_at: At,
    pending: Vec<CalPerson<'a>>,
    respondents: Vec<Respondent<'a>>,
    viewer: Viewer<'a>,
}

async fn view(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.as_str();
    let id = ctx.param("id");
    let sql = r#"select p."creatorId", p.title, p.description, p.tz, p."firstDay", p.days, p."dayStartHour",
            p."dayEndHour", p."slotMin", p."communityId", p."groupChatId", p."lockedStartMin", p."lockedEndMin",
            p."lockedAt", p."createdAt",
            (select c.name from community c where c.id = p."communityId"),
            case when p."lockedAt" is not null then (select e.id from event e where e."pollId" = p.id) end,
            array(select i."userId" from availability_poll_invitee i where i."pollId" = p.id order by i.id limit 50)
        from availability_poll p where p.id = $1"#;
    let Some(row) = ctx.db.one("availabilityPoll.view", sql, &[&id]).await? else {
        return Ok(Reply::error(404, "Not found"));
    };
    let sql = r#"select "userId", answers from availability_poll_response where "pollId" = $1
        order by "createdAt", id limit 200"#;
    let responses = ctx.db.all("availabilityPollResponse.of", sql, &[&id]).await?;
    let responses = responses
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?)))
        .collect::<Result<Vec<(String, String)>, Fail>>()?;
    let creator: String = row.try_get(0)?;
    let invited: Vec<String> = row.try_get(17)?;
    let pending: Vec<&String> = invited.iter().filter(|id| !responses.iter().any(|(by, _)| by == *id)).collect();
    let mut wanted: Vec<String> = responses.iter().map(|(by, _)| by.clone()).collect();
    wanted.extend(pending.iter().map(|id| (*id).clone()));
    wanted.push(creator.clone());
    let people: HashMap<String, Arc<Person>> = people::fresh(&ctx, &wanted).await?;
    let mine = responses.iter().find(|(by, _)| by == me).map(|(_, answers)| answers.as_str());
    let locked_at: Option<At> = row.try_get(13)?;
    let is_creator = creator == me;

    #[derive(Serialize)]
    struct One<'a> {
        poll: Poll<'a>,
    }
    private(&One {
        poll: Poll {
            id,
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            params: Params {
                tz: row.try_get(3)?,
                first_day: row.try_get(4)?,
                days: row.try_get(5)?,
                day_start_hour: row.try_get(6)?,
                day_end_hour: row.try_get(7)?,
                slot_min: row.try_get(8)?,
            },
            creator: cal(people.get(&creator).ok_or_else(|| Fail::broke("a poll's creator is not there"))?),
            community_id: row.try_get(9)?,
            group_chat_id: row.try_get(10)?,
            community_name: row.try_get(15)?,
            locked_start_min: row.try_get(11)?,
            locked_end_min: row.try_get(12)?,
            locked_at,
            locked_event_id: row.try_get(16)?,
            created_at: row.try_get(14)?,
            pending: pending.iter().filter_map(|id| people.get(*id)).map(|person| cal(person)).collect(),
            respondents: responses
                .iter()
                .filter_map(|(by, answers)| {
                    Some(Respondent { user: cal(people.get(by)?), answers, required: invited.contains(by) })
                })
                .collect(),
            viewer: Viewer { is_creator, answers: mine, can_lock: is_creator && locked_at.is_none() },
        },
    })
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from availability_poll where id = $1 and "creatorId" = $2 returning 1"#;
    if ctx.db.all("availabilityPoll.delete", sql, &[&ctx.param("id"), me]).await?.is_empty() {
        return Ok(Reply::error(404, "Not found"));
    }

    #[derive(Serialize)]
    struct Done {
        ok: bool,
    }
    Reply::json(&Done { ok: true })
}

/// `pollIcs`: the time that was locked in, for whoever takes part.
async fn ics(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let poll = ctx.param("id");
    let sql = r#"select id, title, description, "lockedStartMin", "lockedEndMin" from availability_poll p
        where id = $1 and ("creatorId" = $2
            or exists (select 1 from availability_poll_invitee i where i."pollId" = p.id and i."userId" = $2)
            or exists (select 1 from availability_poll_response a where a."pollId" = p.id and a."userId" = $2))"#;
    let missing = || Ok(Reply::error(404, "Not found"));
    let Some(row) = ctx.db.one("availabilityPoll.ics", sql, &[&poll, me]).await? else { return missing() };
    let (Some(starts), Some(ends)) = (row.try_get::<_, Option<i32>>(3)?, row.try_get::<_, Option<i32>>(4)?) else {
        return missing();
    };
    let (id, title, description): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    let at = |minute: i32| At(i64::from(minute) * 60_000);
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//RMH Studios//RMHEvents//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:poll-{id}@rmhstudios.com"),
        format!("DTSTAMP:{}", stamp(At::now())),
        format!("DTSTART:{}", stamp(at(starts))),
        format!("DTEND:{}", stamp(at(ends))),
        format!("SUMMARY:{}", escape(&title)),
    ];
    if !description.is_empty() {
        lines.push(format!("DESCRIPTION:{}", escape(&description)));
    }
    let url = url::Url::parse(&format!("https://rmhstudios.com/when/{id}")).map_err(Fail::broke)?;
    lines.push(format!("URL:{url}"));
    lines.extend(["STATUS:CONFIRMED".to_owned(), "END:VEVENT".to_owned(), "END:VCALENDAR".to_owned()]);
    let body = lines.iter().map(|line| fold(line)).collect::<Vec<_>>().join("\r\n") + "\r\n";
    let mut reply = Reply::empty(200)
        .header(header::CONTENT_TYPE, "text/calendar; charset=utf-8")
        .header(header::CONTENT_DISPOSITION, "attachment; filename=\"poll.ics\"")
        .header(header::CACHE_CONTROL, "private, no-store");
    reply.body = body.into();
    Ok(reply)
}
