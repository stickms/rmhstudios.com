//! Context notes under a post (`lib/context-notes/notes.server.ts`): reading them, and an author taking one back.
//! Only who may read the post may read what is said under it (`canViewPost`).

use http::{Method, header};
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::visible;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/context-notes", notes).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::DELETE, "/api/context-notes/$id", withdraw).limit(WRITE),
    ]
}

struct Of(String);

impl Input for Of {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let post = given.query.text("postId", 1..=40)?.ok_or(Invalid::Query)?;
        Ok(Of(post.to_owned()))
    }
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

const NOTE: &str = r#"select n.id, n.body, n."authorId", n."helpfulCount", n."notCount",
    (select r.helpful from context_note_rating r where r."noteId" = n.id and r."raterId" = $2)
    from context_note n where n."postId" = $1 and not n.hidden and "#;

async fn notes(ctx: Ctx, Of(post): Of) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let mut sql = Sql::new("select 1 from rmheet p where p.id = ");
    let id = sql.arg(post.clone());
    sql.push(&format!(r#"{id} and p."deletedAt" is null"#));
    visible::audience(&mut sql, "p", viewer.as_deref());
    visible::community(&mut sql, "p", viewer.as_deref());
    if sql.one(&ctx.db, "contextNote.post").await?.is_none() {
        return Err(Reply::error(404, "Post not found").into());
    }
    let note = |row: &Row, counted: bool| -> Result<Note, Fail> {
        let author: String = row.try_get(2)?;
        Ok(Note {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            mine: viewer.as_deref() == Some(&author),
            my_rating: row.try_get(5)?,
            helpful_count: counted.then(|| row.try_get(3)).transpose()?,
            not_count: counted.then(|| row.try_get(4)).transpose()?,
        })
    };
    let shown = format!(r#"{NOTE} n.visible order by n."helpfulCount" desc, n.id limit 3"#);
    let shown = ctx.db.all("contextNote.shown", &shown, &[&post, &viewer]).await?;
    // Those still to be rated are shown to members.
    let pending = if viewer.is_some() {
        let pending = format!(r#"{NOTE} not n.visible order by n."createdAt" desc, n.id limit 10"#);
        ctx.db.all("contextNote.pending", &pending, &[&post, &viewer]).await?
    } else {
        Vec::new()
    };
    let notes = Notes {
        shown: shown.iter().map(|row| note(row, true)).collect::<Result<_, _>>()?,
        pending: pending.iter().map(|row| note(row, false)).collect::<Result<_, _>>()?,
    };
    Ok(Reply::json(&notes)?.header(header::CACHE_CONTROL, "private, no-store"))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let (id, me) = (ctx.param("id"), ctx.me()?.id.as_str());
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from context_note where id = $1 and "authorId" = $2 returning "postId""#;
    let Some(row) = tx.one("contextNote.withdraw", sql, &[&id, &me]).await? else {
        return Err(Reply::error(404, "Not found").into());
    };
    let post: String = row.try_get(0)?;
    // The post says whether it has a note (`syncHasNote`).
    let sql = r#"update rmheet set "hasNote" = s.shown, "updatedAt" = $2
        from (select count(*) > 0 as shown from context_note where "postId" = $1 and visible and not hidden) s
        where id = $1 and "hasNote" <> s.shown"#;
    tx.all("rmheet.hasNote", sql, &[&post, &At::now()]).await?;
    tx.commit().await?;
    Reply::json(&Done { ok: true })
}
