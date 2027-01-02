//! A community's census (`lib/communities/census.server.ts`, `census.ts`). An answer is kept only as counts, and that a
//! member answered is kept without what: no row says who chose what. Counts are shown once it is closed with five.

use http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::guard;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::zod::{self, Issue};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities/$slug/census", latest).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/census", create).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/census/$id/answer", answer).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/census/$id/close", close).limit(WRITE),
    ]
}

const MOST_QUESTIONS: usize = 10;
const MOST_OPTIONS: usize = 8;
const LEAST_RESPONSES: i32 = 5;

#[derive(Serialize, Deserialize)]
struct Choice {
    id: String,
    label: String,
}

#[derive(Serialize, Deserialize)]
struct Question {
    id: String,
    prompt: String,
    kind: String,
    options: Vec<Choice>,
}

fn questions(stored: &Json) -> Result<Vec<Question>, Fail> {
    Ok(serde_json::from_slice(&js::stringify(stored)?)?)
}

/// `isCensusClosed`.
fn is_closed(closes: Option<At>, closed: Option<At>) -> bool {
    closed.is_some() || closes.is_some_and(|closes| closes <= At::now())
}

#[derive(Serialize)]
struct Counted {
    id: String,
    label: String,
    count: i32,
    pct: i64,
}

#[derive(Serialize)]
struct Outcome {
    id: String,
    prompt: String,
    kind: String,
    options: Vec<Counted>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Census {
    id: String,
    title: String,
    description: Option<String>,
    closes_at: Option<At>,
    closed: bool,
    response_count: i32,
    answered: bool,
    questions: Option<Json>,
    results: Option<Vec<Outcome>>,
    min_responses: i32,
    withheld: bool,
}

#[derive(Serialize)]
struct Latest {
    census: Option<Census>,
}

async fn latest(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.as_str());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer).await?;
    let sql = r#"select id, title, description, "closesAt", "closedAt", "responseCount", questions
        from community_census where "communityId" = $1 order by "createdAt" desc, id limit 1"#;
    let Some(row) = ctx.db.one("communityCensus.latest", sql, &[&community.id]).await? else {
        return Reply::json(&Latest { census: None });
    };
    let id: String = row.try_get(0)?;
    let closes: Option<At> = row.try_get(3)?;
    let closed = is_closed(closes, row.try_get(4)?);
    let count: i32 = row.try_get(5)?;
    let stored: Json = row.try_get(6)?;
    let answered = match viewer {
        None => false,
        Some(viewer) => {
            let sql = r#"select 1 from community_census_participant where "censusId" = $1 and "userId" = $2"#;
            ctx.db.one("communityCensusParticipant.mine", sql, &[&id, &viewer]).await?.is_some()
        }
    };
    let results = if closed && count >= LEAST_RESPONSES {
        let sql = r#"select "questionId", "optionId", count from community_census_tally where "censusId" = $1
            limit 200"#;
        let tallies = ctx.db.all("communityCensusTally.of", sql, &[&id]).await?;
        let tallies = tallies
            .iter()
            .map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?)))
            .collect::<Result<Vec<(String, String, i32)>, Fail>>()?;
        let counted = |question: &str, option: Choice| {
            let found = tallies.iter().find(|(q, o, _)| q == question && *o == option.id);
            let n = found.map_or(0, |(_, _, n)| *n);
            let pct = (f64::from(n) / f64::from(count) * 100.0 + 0.5).floor() as i64;
            Counted { id: option.id, label: option.label, count: n, pct }
        };
        let outcome = |question: Question| Outcome {
            options: question.options.into_iter().map(|option| counted(&question.id, option)).collect(),
            id: question.id,
            prompt: question.prompt,
            kind: question.kind,
        };
        Some(questions(&stored)?.into_iter().map(outcome).collect())
    } else {
        None
    };
    Reply::json(&Latest {
        census: Some(Census {
            title: row.try_get(1)?,
            description: row.try_get(2)?,
            closes_at: closes,
            closed,
            response_count: count,
            answered,
            questions: (!closed && !answered).then_some(stored),
            results,
            min_responses: LEAST_RESPONSES,
            withheld: closed && count < LEAST_RESPONSES,
            id,
        }),
    })
}

/// `censusCreateSchema`.
struct Opened {
    title: String,
    description: Option<String>,
    questions: Vec<Question>,
    closes: Option<At>,
}

fn question(value: &Json) -> Result<Question, Issue> {
    let value = zod::object(Some(value))?;
    let prompt = zod::trimmed(value.get("prompt"), 1, 140)?.to_owned();
    let kind = zod::one_of(value.get("kind"), &["single", "multi"])?.to_owned();
    let label = |value| zod::trimmed(Some(value), 1, 60).map(str::to_owned);
    let labels = zod::array(value.get("options"), 2, MOST_OPTIONS, label)?;
    // The ids are given when the list is whole.
    let options = labels.into_iter().map(|label| Choice { id: String::new(), label }).collect();
    Ok(Question { id: String::new(), prompt, kind, options })
}

fn opened(body: &Json) -> Result<Opened, Issue> {
    let body = zod::object(Some(body))?;
    let title = zod::trimmed(body.get("title"), 1, 100)?.to_owned();
    let description = body.get("description").map(|value| zod::trimmed(Some(value), 0, 500)).transpose()?;
    let mut questions = zod::array(body.get("questions"), 1, MOST_QUESTIONS, question)?;
    let closes = body.get("closesAt").map(|value| zod::datetime(Some(value))).transpose()?;
    // `buildCensusQuestions`.
    for (q, question) in questions.iter_mut().enumerate() {
        question.id = format!("q{}", q + 1);
        for (o, option) in question.options.iter_mut().enumerate() {
            option.id = format!("q{}o{}", q + 1, o + 1);
        }
    }
    let description = description.filter(|text| !text.is_empty()).map(str::to_owned);
    Ok(Opened { title, description, questions, closes })
}

impl Input for Opened {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(opened(given.body)?)
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, asked: Opened) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::moderator(&ctx, ctx.param("slug"), &me).await?;
    let sql = r#"select "closesAt" from community_census where "communityId" = $1 and "closedAt" is null limit 5"#;
    for row in ctx.db.all("communityCensus.open", sql, &[&community.id]).await? {
        if !is_closed(row.try_get(0)?, None) {
            return Err(Reply::error(409, "A census is already open — close it first").into());
        }
    }
    if asked.closes.is_some_and(|closes| closes <= At::now()) {
        return Err(Reply::error(400, "The closing date must be in the future").into());
    }
    let id = id::cuid();
    let stored: Json = serde_json::from_slice(&js::stringify(&asked.questions)?)?;
    let sql = r#"insert into community_census
            (id, "communityId", title, description, questions, "closesAt", "createdById")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let args: [&dyn crate::db::Arg; 7] =
        [&id, &community.id, &asked.title, &asked.description, &stored, &asked.closes, &me];
    ctx.db.all("communityCensus.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

/// `censusAnswerSchema`: for each question, the options picked.
struct Answers(Vec<(String, Vec<String>)>);

fn answers(body: &Json) -> Result<Answers, Issue> {
    let body = zod::object(Some(body))?;
    let one = |value| {
        let value = zod::object(Some(value))?;
        let question = zod::text(value.get("questionId"), 0, 24)?.to_owned();
        let option = |value| zod::text(Some(value), 0, 24).map(str::to_owned);
        Ok((question, zod::array(value.get("optionIds"), 1, MOST_OPTIONS, option)?))
    };
    Ok(Answers(zod::array(body.get("answers"), 1, MOST_QUESTIONS, one)?))
}

impl Input for Answers {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(answers(given.body)?)
    }
}

/// `validateCensusAnswers`: each question's picks, or what is wrong with them.
fn picks(questions: &[Question], answers: &[(String, Vec<String>)]) -> Result<Vec<(String, String)>, &'static str> {
    for (i, (question, _)) in answers.iter().enumerate() {
        if answers[..i].iter().any(|(known, _)| known == question) {
            return Err("Duplicate answer");
        }
    }
    if answers.len() != questions.len() {
        return Err("Please answer every question");
    }
    let mut picked = Vec::new();
    for question in questions {
        let Some((_, ids)) = answers.iter().find(|(id, _)| *id == question.id) else {
            return Err("Please answer every question");
        };
        let mut unique: Vec<&String> = Vec::new();
        for id in ids {
            if !unique.contains(&id) {
                unique.push(id);
            }
        }
        if question.kind == "single" && unique.len() != 1 {
            return Err("Pick one option");
        }
        if unique.is_empty() || unique.iter().any(|id| question.options.iter().all(|option| option.id != **id)) {
            return Err("Unknown option");
        }
        picked.extend(unique.into_iter().map(|option| (question.id.clone(), option.clone())));
    }
    Ok(picked)
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn answer(ctx: Ctx, asked: Answers) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::member(&ctx, ctx.param("slug"), &me).await?;
    let census = ctx.param("id").to_owned();
    let sql = r#"select questions, "closesAt", "closedAt" from community_census
        where id = $1 and "communityId" = $2"#;
    let row: Option<Row> = ctx.db.one("communityCensus.answered", sql, &[&census, &community.id]).await?;
    let Some(row) = row else { return Err(Reply::error(404, "Census not found").into()) };
    if is_closed(row.try_get(1)?, row.try_get(2)?) {
        return Err(Reply::error(409, "This census is closed").into());
    }
    let picked = picks(&questions(&row.try_get(0)?)?, &asked.0).map_err(|why| Fail::from(Reply::error(400, why)))?;

    let tx = ctx.db.begin().await?;
    // The key makes it once for each member, also for two clicks at one moment.
    let sql = r#"insert into community_census_participant ("censusId", "userId") values ($1, $2)"#;
    if let Err(fail) = tx.all("communityCensusParticipant.create", sql, &[&census, &me]).await {
        return Err(if fail.is_unique_violation() {
            Reply::error(409, "You have already answered this census").into()
        } else {
            fail
        });
    }
    let sql = r#"insert into community_census_tally ("censusId", "questionId", "optionId", count)
        values ($1, $2, $3, 1) on conflict ("censusId", "questionId", "optionId")
        do update set count = community_census_tally.count + 1"#;
    for (question, option) in &picked {
        tx.all("communityCensusTally.add", sql, &[&census, question, option]).await?;
    }
    let sql = r#"update community_census set "responseCount" = "responseCount" + 1 where id = $1"#;
    tx.all("communityCensus.count", sql, &[&census]).await?;
    tx.commit().await?;
    Ok(Reply::json(&Done { success: true })?.status(StatusCode::CREATED))
}

async fn close(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::moderator(&ctx, ctx.param("slug"), &me).await?;
    let census = ctx.param("id").to_owned();
    let tx = ctx.db.begin().await?;
    let sql = r#"update community_census set "closedAt" = $3
        where id = $1 and "communityId" = $2 and "closedAt" is null returning 1"#;
    if tx.one("communityCensus.close", sql, &[&census, &community.id, &At::now()]).await?.is_none() {
        return Err(Reply::error(404, "Census not found or already closed").into());
    }
    guard::log(&tx, &community.id, &me, "census_closed", "census", &census, None).await?;
    tx.commit().await?;
    Reply::json(&Done { success: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refusal(body: &str) -> String {
        opened(&Json::parse(body.as_bytes()).unwrap()).err().map_or_else(String::new, |issue| issue.0)
    }

    #[test]
    fn the_first_issue_is_said_as_zod_says_it() {
        for (body, said) in [
            ("null", "Invalid input: expected object, received null"),
            ("{}", "Invalid input: expected string, received undefined"),
            (r#"{"title":"  "}"#, "Too small: expected string to have >=1 characters"),
            (r#"{"title":"a","description":null}"#, "Invalid input: expected string, received null"),
            (r#"{"title":"a","questions":[]}"#, "Too small: expected array to have >=1 items"),
            (r#"{"title":"a","questions":[{"prompt":"p"}]}"#, r#"Invalid option: expected one of "single"|"multi""#),
            (
                r#"{"title":"a","questions":[{"prompt":"p","kind":"multi","options":["x"]}]}"#,
                "Too small: expected array to have >=2 items",
            ),
            (
                r#"{"title":"a","questions":[{"prompt":"p","kind":"multi","options":["x","y"]}],"closesAt":"soon"}"#,
                "Invalid ISO datetime",
            ),
        ] {
            assert_eq!(refusal(body), said, "{body}");
        }
    }

    #[test]
    fn answers_are_checked_as_in_node() {
        let q = |id: &str, kind: &str| Question {
            id: id.to_owned(),
            prompt: String::new(),
            kind: kind.to_owned(),
            options: vec![
                Choice { id: "a".into(), label: String::new() },
                Choice { id: "b".into(), label: String::new() },
            ],
        };
        let questions = [q("q1", "single"), q("q2", "multi")];
        let given = |answers: &[(&str, &[&str])]| {
            let answers: Vec<(String, Vec<String>)> =
                answers.iter().map(|(q, o)| ((*q).to_owned(), o.iter().map(|o| (*o).to_owned()).collect())).collect();
            picks(&questions, &answers).map(|picked| picked.len())
        };
        assert_eq!(given(&[("q1", &["a", "a"]), ("q2", &["a", "b"])]), Ok(3));
        assert_eq!(given(&[("q1", &["a"]), ("q1", &["a"])]), Err("Duplicate answer"));
        assert_eq!(given(&[("q1", &["a"])]), Err("Please answer every question"));
        assert_eq!(given(&[("q1", &["a"]), ("q3", &["a"])]), Err("Please answer every question"));
        assert_eq!(given(&[("q1", &["a", "b"]), ("q2", &["a"])]), Err("Pick one option"));
        assert_eq!(given(&[("q1", &["c"]), ("q2", &["a"])]), Err("Unknown option"));
    }
}
