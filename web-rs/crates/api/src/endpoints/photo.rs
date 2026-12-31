//! The photo of the day (`lib/delight/photo.server.ts`): one nomination and one vote a member a day, in UTC.
//! A nomination's picture is taken in as a post's is.

use std::collections::HashMap;
use std::sync::Arc;

use http::{Method, StatusCode, header};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::multipart::Form;
use crate::{id, media};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid;

const UPLOAD: Limit = Limit::new("potd-upload", 5.0, 60_000).by_member();

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/photo-of-the-day", page).for_whom(Who::Anybody).limit(READ),
        // The `post` surface's ceiling, the caption and the envelope.
        endpoint(Method::POST, "/api/photo-of-the-day", nominate)
            .limit(UPLOAD)
            .most_body(media::POST.most_bytes + 1024 * 1024),
        endpoint(Method::POST, "/api/photo-of-the-day/vote", vote).limit(WRITE),
        endpoint(Method::DELETE, "/api/photo-of-the-day/$id", remove).limit(WRITE),
    ]
}

/// `utcDay`.
fn day(at: At) -> String {
    at.to_string()[..10].to_owned()
}

struct Nomination {
    id: String,
    day_key: String,
    image_url: String,
    caption: String,
    votes: i32,
    by: String,
}

const COLUMNS: &str = r#"id, "dayKey", "imageUrl", caption, votes, "userId""#;

fn read(rows: &[tokio_postgres::Row]) -> Result<Vec<Nomination>, Fail> {
    rows.iter()
        .map(|row| {
            Ok(Nomination {
                id: row.try_get(0)?,
                day_key: row.try_get(1)?,
                image_url: row.try_get(2)?,
                caption: row.try_get(3)?,
                votes: row.try_get(4)?,
                by: row.try_get(5)?,
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View<'a> {
    id: &'a str,
    day_key: &'a str,
    image_url: &'a str,
    caption: &'a str,
    votes: i32,
    mine: bool,
    by: &'a Person,
}

fn views<'a>(rows: &[&'a Nomination], people: &'a HashMap<String, Arc<Person>>, viewer: Option<&str>) -> Vec<View<'a>> {
    rows.iter()
        .filter_map(|row| {
            Some(View {
                id: &row.id,
                day_key: &row.day_key,
                image_url: &row.image_url,
                caption: &row.caption,
                votes: row.votes,
                mine: viewer == Some(row.by.as_str()),
                by: people.get(&row.by)?,
            })
        })
        .collect()
}

async fn page(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|member| member.id.as_str());
    let now = At::now();
    let (today, week) = (day(now), day(now.plus(-7 * DAY)));
    let of_today = format!(
        r#"select {COLUMNS} from photo_nomination where "dayKey" = $1 order by votes desc, "createdAt", id limit 60"#
    );
    let recent = format!(
        r#"select {COLUMNS} from photo_nomination where "dayKey" >= $1 and "dayKey" < $2 and votes > 0
        order by "dayKey" desc, votes desc, "createdAt", id limit 200"#
    );
    let voted = r#"select "nominationId" from photo_vote where "userId" = $1 and "dayKey" = $2"#;
    let (nominations, voted, recent) = tokio::try_join!(
        async { read(&ctx.db.all("photoNomination.today", &of_today, &[&today]).await?) },
        async {
            let Some(viewer) = viewer else { return Ok(None) };
            let row = ctx.db.one("photoVote.mine", voted, &[&viewer, &today]).await?;
            Ok::<Option<String>, Fail>(row.map(|row| row.try_get(0)).transpose()?)
        },
        async { read(&ctx.db.all("photoNomination.recent", &recent, &[&week, &today]).await?) },
    )?;
    // Best first within each day, so the first of each day is its winner.
    let mut winners: Vec<&Nomination> = Vec::new();
    for row in &recent {
        if winners.last().is_none_or(|last| last.day_key != row.day_key) {
            winners.push(row);
        }
    }
    let shown: Vec<&Nomination> = nominations.iter().collect();
    let by: Vec<String> = shown.iter().chain(&winners).map(|row| row.by.clone()).collect();
    let people = people::fresh(&ctx, &by).await?;

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Photos<'a> {
        today: &'a str,
        voted_for: Option<String>,
        nominations: Vec<View<'a>>,
        winners: Vec<View<'a>>,
    }
    let photos = Photos {
        today: &today,
        voted_for: voted,
        nominations: views(&shown, &people, viewer),
        winners: views(&winners, &people, viewer),
    };
    Ok(Reply::json(&photos)?.header(header::CACHE_CONTROL, "private, no-store"))
}

/// `photoVoteSchema`.
struct Vote(String);

impl Input for Vote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Vote(valid::object(given.body)?.must("nominationId", valid::text(1..=40))?.to_owned()))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn vote(ctx: Ctx, Vote(nomination): Vote) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let today = day(At::now());
    let sql = r#"select "userId", "dayKey" from photo_nomination where id = $1"#;
    let found = ctx.db.one("photoNomination.one", sql, &[&nomination]).await?;
    let by = match found {
        Some(row) if row.try_get::<_, String>(1)? == today => row.try_get::<_, String>(0)?,
        _ => return Ok(Reply::error(404, "That photo is not on today’s board")),
    };
    if by == *me {
        return Ok(Reply::error(400, "You cannot vote for your own photo"));
    }
    // One vote a day is the table's own rule: of two at once, one fails and counts nothing.
    let cast = async {
        let tx = ctx.db.begin().await?;
        let sql = r#"insert into photo_vote (id, "nominationId", "userId", "dayKey") values ($1, $2, $3, $4)"#;
        tx.all("photoVote.create", sql, &[&id::cuid(), &nomination, me, &today]).await?;
        let sql = "update photo_nomination set votes = votes + 1 where id = $1";
        tx.all("photoNomination.voted", sql, &[&nomination]).await?;
        tx.commit().await
    };
    match cast.await {
        Ok(()) => Reply::json(&Done { ok: true }),
        // Whatever went wrong, as Node catches it.
        Err(_) => Ok(Reply::error(409, "You already voted today")),
    }
}

async fn remove(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let sql = r#"delete from photo_nomination where id = $1 and ($2 or "userId" = $3) returning 1"#;
    let gone = ctx.db.all("photoNomination.delete", sql, &[&ctx.param("id"), &ctx.is_admin(), me]).await?;
    if gone.is_empty() { Ok(Reply::error(404, "Not found")) } else { Reply::json(&Done { ok: true }) }
}

async fn nominate(ctx: Ctx, form: Form) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    // `formData()` throws on what is no form.
    if form.0.is_none() {
        return Err(Fail::broke("no form"));
    }
    let Some(file) = form.file("image") else { return Ok(Reply::error(400, "No image provided")) };
    // `String(…)` of a file is its class's name.
    let caption = match form.text("caption") {
        Some(text) => text,
        None if form.parts().iter().any(|part| part.name == "caption") => "[object File]".to_owned(),
        None => String::new(),
    };
    let caption = js::head(js::trim(&caption), 140);
    let prepared = match media::prepare(&ctx, file.data.clone(), media::POST, None).await? {
        Ok(prepared) => prepared,
        Err(refusal) => return Ok(refusal.reply()),
    };
    let (stored, _) = prepared.store(&ctx, me, None).await?;
    let today = day(At::now());
    let taken = || Ok(Reply::error(409, "You already nominated a photo today"));
    let sql = r#"insert into photo_nomination (id, "userId", "dayKey", "imageUrl", caption) values ($1, $2, $3, $4, $5)
        on conflict ("userId", "dayKey") do nothing returning id"#;
    let made = id::cuid();
    // Whatever goes wrong here, Node says that there is one already.
    match ctx.db.all("photoNomination.create", sql, &[&made, me, &today, &stored.url, &caption]).await {
        Ok(rows) if !rows.is_empty() => {
            #[derive(Serialize)]
            struct Made {
                id: String,
            }
            Ok(Reply::json(&Made { id: made })?.status(StatusCode::CREATED))
        }
        _ => taken(),
    }
}
