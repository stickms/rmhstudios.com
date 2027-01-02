//! Context notes under a post (`lib/context-notes/notes.server.ts`, `bridging.ts`). A note is shown once raters who
//! usually disagree both found it helpful. Who may not read the post is told nothing of its notes.

use std::collections::HashMap;

use http::{Method, StatusCode, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::id;
use crate::js::At;
use crate::limit::{Limit, READ, WRITE};
use crate::reply::Reply;
use crate::restrictions;
use crate::valid;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/context-notes", notes).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/context-notes", propose).limit(Limit::new(
            "context-note-propose",
            10.0,
            86_400_000,
        )),
        endpoint(Method::DELETE, "/api/context-notes/$id", withdraw).limit(WRITE),
        endpoint(Method::POST, "/api/context-notes/$id/rate", rate).limit(Limit::new(
            "context-note-rate",
            60.0,
            60_000,
        )),
    ]
}

const MOST_NOTES: i64 = 10;
const MIN_HELPFUL: usize = 3;
const MIN_OVERLAP: usize = 3;
const MIN_HISTORY: usize = 5;

fn refused(status: u16, message: &str) -> Fail {
    Reply::error(status, message).into()
}

/// `viewablePost`: there, and `canViewPost`.
async fn viewable(ctx: &Ctx, post: &str, viewer: Option<&str>) -> Result<bool, Fail> {
    let mut sql = Sql::new(r#"select 1 from rmheet p where p."deletedAt" is null"#);
    let id = sql.arg(post.to_owned());
    sql.push(&format!(" and p.id = {id}"));
    visible::audience(&mut sql, "p", viewer);
    visible::community(&mut sql, "p", viewer);
    Ok(sql.one(&ctx.db, "rmheet.viewable").await?.is_some())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    body: String,
    mine: bool,
    my_rating: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    helpful_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    not_count: Option<i32>,
}

#[derive(Serialize)]
struct Notes {
    shown: Vec<Note>,
    pending: Vec<Note>,
}

async fn notes(ctx: Ctx, asked: PostId) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    if !viewable(&ctx, &asked.0, viewer.as_deref()).await? {
        return Err(refused(404, "Post not found"));
    }
    const SELECT: &str = r#"select n.id, n.body, n."helpfulCount", n."notCount", n."authorId", r.helpful
        from context_note n left join context_note_rating r on r."noteId" = n.id and r."raterId" = $2
        where n."postId" = $1 and not n.hidden"#;
    let read = |row: &Row, counted: bool| -> Result<Note, Fail> {
        let author: String = row.try_get(4)?;
        Ok(Note {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            mine: viewer.as_deref() == Some(author.as_str()),
            my_rating: row.try_get(5)?,
            helpful_count: if counted { Some(row.try_get(2)?) } else { None },
            not_count: if counted { Some(row.try_get(3)?) } else { None },
        })
    };
    let sql = format!(r#"{SELECT} and n.visible order by n."helpfulCount" desc, n.id limit 3"#);
    let shown = ctx.db.all("contextNote.shown", &sql, &[&asked.0, &viewer]).await?;
    let pending = if viewer.is_some() {
        let sql = format!(r#"{SELECT} and not n.visible order by n."createdAt" desc, n.id limit 10"#);
        ctx.db.all("contextNote.pending", &sql, &[&asked.0, &viewer]).await?
    } else {
        Vec::new()
    };
    let body = Notes {
        shown: shown.iter().map(|row| read(row, true)).collect::<Result<_, _>>()?,
        pending: pending.iter().map(|row| read(row, false)).collect::<Result<_, _>>()?,
    };
    Ok(Reply::json(&body)?.header(header::CACHE_CONTROL, "private, no-store"))
}

struct PostId(String);

impl Input for PostId {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(PostId(given.query.text("postId", 1..=40)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// `noteBodySchema`.
struct Proposed {
    post: String,
    body: String,
}

impl Input for Proposed {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        Ok(Proposed {
            post: fields.must("postId", valid::text(1..=40))?.to_owned(),
            body: fields.must("body", valid::trimmed(10..=500))?.to_owned(),
        })
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn propose(ctx: Ctx, proposed: Proposed) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    // A note is public text others read under a post, so a timeout on replying holds for it.
    restrictions::refusal(&ctx, &me, "comment").await?;
    if !viewable(&ctx, &proposed.post, Some(&me)).await? {
        return Err(refused(404, "Post not found"));
    }
    let sql = r#"select count(*) filter (where not hidden), count(*) filter (where "authorId" = $2)
        from context_note where "postId" = $1"#;
    let row = ctx.db.one("contextNote.counts", sql, &[&proposed.post, &me]).await?;
    let row = row.ok_or_else(|| Fail::broke("no count"))?;
    if row.try_get::<_, i64>(0)? >= MOST_NOTES {
        return Err(refused(409, "This post already has enough proposed notes"));
    }
    if row.try_get::<_, i64>(1)? > 0 {
        return Err(refused(409, "You already proposed a note on this post"));
    }
    let id = id::cuid();
    let sql = r#"insert into context_note (id, "postId", "authorId", body) values ($1, $2, $3, $4)"#;
    ctx.db.all("contextNote.create", sql, &[&id, &proposed.post, &me, &proposed.body]).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

/// How often two raters said the same of the notes both rated.
fn agreement(a: &HashMap<String, bool>, b: &HashMap<String, bool>) -> (usize, f64) {
    let (mut overlap, mut same) = (0_usize, 0_usize);
    for (note, said) in a {
        let Some(other) = b.get(note) else { continue };
        overlap += 1;
        same += usize::from(said == other);
    }
    (overlap, if overlap > 0 { same as f64 / overlap as f64 } else { 1.0 })
}

/// `shouldShowNote`.
fn should_show(helpful: &[String], not_helpful: i64, history: &HashMap<String, HashMap<String, bool>>) -> bool {
    let n = helpful.len();
    if n < MIN_HELPFUL || (n as f64) / (n as f64 + not_helpful as f64) < 0.7 {
        return false;
    }
    let eligible: Vec<&HashMap<String, bool>> =
        helpful.iter().filter_map(|rater| history.get(rater)).filter(|rated| rated.len() >= MIN_HISTORY).collect();
    eligible.iter().enumerate().any(|(i, a)| {
        eligible[i + 1..].iter().any(|b| {
            let (overlap, agreed) = agreement(a, b);
            overlap >= MIN_OVERLAP && agreed < 0.4
        })
    })
}

/// `syncHasNote`: `rmheet.hasNote` in step with what is shown.
async fn sync_has_note(ctx: &Ctx, post: &str) -> Result<(), Fail> {
    let sql = r#"update rmheet set "hasNote" = s.shown, "updatedAt" = $2
        from (select exists (select 1 from context_note where "postId" = $1 and visible and not hidden) as shown) s
        where id = $1 and "hasNote" <> s.shown"#;
    ctx.db.all("rmheet.hasNote", sql, &[&post, &At::now()]).await?;
    Ok(())
}

/// `refreshNote`: the counts, the rule, and the post's flag.
async fn refresh(ctx: &Ctx, note: &str) -> Result<(), Fail> {
    let sql = r#"select "postId", hidden from context_note where id = $1"#;
    let Some(row) = ctx.db.one("contextNote.refreshed", sql, &[&note]).await? else { return Ok(()) };
    let (post, hidden): (String, bool) = (row.try_get(0)?, row.try_get(1)?);
    let counts = r#"select count(*) filter (where helpful), count(*) filter (where not helpful)
        from context_note_rating where "noteId" = $1"#;
    let latest = r#"select "raterId" from context_note_rating where "noteId" = $1 and helpful
        order by "createdAt" desc, id limit 40"#;
    let args: [&dyn crate::db::Arg; 1] = [&note];
    let (counts, raters) = tokio::try_join!(
        ctx.db.one("contextNoteRating.counts", counts, &args),
        ctx.db.all("contextNoteRating.helpful", latest, &args),
    )?;
    let counts = counts.ok_or_else(|| Fail::broke("no count"))?;
    let (helpful, not_helpful): (i64, i64) = (counts.try_get(0)?, counts.try_get(1)?);
    let raters = raters.iter().map(|row| Ok(row.try_get(0)?)).collect::<Result<Vec<String>, Fail>>()?;
    let mut history: HashMap<String, HashMap<String, bool>> = HashMap::new();
    if raters.len() >= MIN_HELPFUL {
        let sql = r#"select "raterId", "noteId", helpful from context_note_rating
            where "raterId" = any($1) and "noteId" <> $2 order by "createdAt" desc, id limit 4000"#;
        for row in ctx.db.all("contextNoteRating.history", sql, &[&raters, &note]).await? {
            history.entry(row.try_get(0)?).or_default().insert(row.try_get(1)?, row.try_get(2)?);
        }
    }
    let visible = !hidden && should_show(&raters, not_helpful, &history);
    let sql = r#"update context_note set "helpfulCount" = $2, "notCount" = $3, visible = $4 where id = $1"#;
    let (helpful, not_helpful) =
        (i32::try_from(helpful).map_err(Fail::broke)?, i32::try_from(not_helpful).map_err(Fail::broke)?);
    ctx.db.all("contextNote.counted", sql, &[&note, &helpful, &not_helpful, &visible]).await?;
    sync_has_note(ctx, &post).await
}

/// `rateNoteSchema`.
struct Rating(bool);

impl Input for Rating {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Rating(valid::object(given.body)?.must("helpful", valid::boolean)?))
    }
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn rate(ctx: Ctx, Rating(helpful): Rating) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let note = ctx.param("id").to_owned();
    let sql = r#"select "authorId", "postId", hidden from context_note where id = $1"#;
    let Some(row) = ctx.db.one("contextNote.rated", sql, &[&note]).await? else {
        return Err(refused(404, "Note not found"));
    };
    let (author, post, hidden): (String, String, bool) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
    if hidden || !viewable(&ctx, &post, Some(&me)).await? {
        return Err(refused(404, "Note not found"));
    }
    if author == me {
        return Err(refused(403, "You cannot rate your own note"));
    }
    let sql = r#"insert into context_note_rating (id, "noteId", "raterId", helpful) values ($1, $2, $3, $4)
        on conflict ("noteId", "raterId") do update set helpful = excluded.helpful"#;
    ctx.db.all("contextNoteRating.upsert", sql, &[&id::cuid(), &note, &me, &helpful]).await?;
    refresh(&ctx, &note).await?;
    Reply::json(&Done { ok: true })
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let note = ctx.param("id").to_owned();
    let sql = r#"delete from context_note where id = $1 and "authorId" = $2 returning "postId""#;
    let Some(row) = ctx.db.one("contextNote.withdraw", sql, &[&note, &me]).await? else {
        return Err(refused(404, "Not found"));
    };
    sync_has_note(&ctx, &row.try_get::<_, String>(0)?).await?;
    Reply::json(&Done { ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_needs_raters_who_disagree() {
        let rated = |said: [bool; 5]| said.iter().enumerate().map(|(i, said)| (i.to_string(), *said)).collect();
        let history = HashMap::from([
            ("a".to_owned(), rated([true; 5])),
            ("b".to_owned(), rated([false, false, false, false, true])),
            ("c".to_owned(), rated([true; 5])),
        ]);
        let raters = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert!(should_show(&raters(&["a", "b", "c"]), 0, &history));
        assert!(!should_show(&raters(&["a", "c", "d"]), 0, &history));
        assert!(!should_show(&raters(&["a", "b"]), 0, &history));
        assert!(!should_show(&raters(&["a", "b", "c"]), 2, &history));
    }
}
