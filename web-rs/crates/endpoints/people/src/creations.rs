//! Pages and characters that members had made for them (`lib/rmhvibe`, `lib/personas`).

use std::sync::Arc;

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::App;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, LIVE_LIST, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At};
use crate::limit::READ;
use crate::people::{self, Person};
use crate::ranking::{self, MOST_RANKED, Rankable, Sort};
use crate::reply::Json;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/vibe/gallery", gallery).for_whom(Who::Unasked).limit(READ).cached(LIVE_LIST),
        endpoint(Method::GET, "/api/personas", personas).for_whom(Who::Anybody),
    ]
}

/// What `q` asks for, without the space around it. None for nothing.
fn words(q: Option<&str>) -> Option<String> {
    q.map(js::trim).filter(|q| !q.is_empty()).map(|q| format!("%{q}%"))
}

/// The rows that `sql` finds, to be ranked: an id, how much it is used, and since when it is there.
async fn ranked(app: &App, name: &'static str, sql: &Sql) -> Result<Vec<Rankable>, Fail> {
    let row = |row: &Row| {
        Ok(Rankable { id: row.try_get(0)?, engagement: row.try_get::<_, i32>(1)?.into(), created_at: row.try_get(2)? })
    };
    sql.all(&app.db, name).await?.iter().map(row).collect()
}

struct Search {
    q: Option<String>,
    cursor: Option<String>,
    sort: Sort,
}

impl Input for Search {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Search {
            q: words(given.query.text("q", 0..=100)?),
            cursor: given.query.text("cursor", 0..=200)?.map(str::to_owned),
            sort: Sort::read(given.query.one_of("sort", &["best", "popular", "newest"])?),
        })
    }
}

/// `GALLERY_PAGE_SIZE`.
const PAGES: usize = 24;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gallery {
    items: Vec<Page>,
    next_cursor: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    #[serde(skip)]
    id: String,
    slug: String,
    title: Option<String>,
    description: Option<String>,
    prompt: String,
    thumbnail_url: Option<String>,
    kind: &'static str,
    created_at: At,
}

async fn gallery(ctx: Ctx, search: Search) -> Result<Json<Gallery>, Fail> {
    // It has neither likes nor views. Each version after the first is somebody who came back to it.
    let mut sql = Sql::new(
        r#"select p.id, greatest(0, (select count(*) from vibe_page_version v where v."pageId" = p.id) - 1)::int,
            p."createdAt" from vibe_page p where p.status = 'ready'"#,
    );
    if let Some(q) = search.q {
        let q = sql.arg(q);
        sql.push(&format!(" and (p.title ilike {q} or p.prompt ilike {q} or p.description ilike {q})"));
    }
    sql.push(&format!(r#" order by p."createdAt" desc, p.id desc limit {MOST_RANKED}"#));
    let rows = ranked(&ctx, "vibePage.ranked", &sql).await?;
    let (ids, next_cursor) = ranking::page(rows, search.sort, search.cursor.as_deref(), PAGES);
    let sql = r#"select id, slug, title, description, prompt, "thumbnailUrl", kind, "createdAt" from vibe_page
        where id = any($1)"#;
    let page = |row: &Row| {
        Ok(Page {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            title: row.try_get(2)?,
            description: row.try_get(3)?,
            prompt: row.try_get(4)?,
            thumbnail_url: row.try_get(5)?,
            kind: if row.try_get::<_, &str>(6)? == "widget" { "widget" } else { "page" },
            created_at: row.try_get(7)?,
        })
    };
    let rows = ctx.db.all("vibePage.cards", sql, &[&ids]).await?;
    let mut items = rows.iter().map(page).collect::<Result<Vec<_>, Fail>>()?;
    ranking::in_order(&ids, &mut items, |page| &page.id);
    Ok(Json(Gallery { items, next_cursor }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Personas {
    personas: Vec<Persona>,
    mine: Vec<Persona>,
    signed_in: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Persona {
    id: String,
    name: String,
    tagline: Option<String>,
    emoji: Option<String>,
    avatar_url: Option<String>,
    chat_count: i32,
    /// On one's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    is_public: Option<bool>,
    /// On everybody's.
    #[serde(skip_serializing_if = "Option::is_none")]
    owner: Option<Arc<Person>>,
}

const PERSONA: &str =
    r#"select id, name, tagline, emoji, "avatarUrl", "chatCount", "isPublic", "ownerId" from ai_persona"#;

impl Persona {
    fn read(row: &Row) -> Result<Persona, Fail> {
        Ok(Persona {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            tagline: row.try_get(2)?,
            emoji: row.try_get(3)?,
            avatar_url: row.try_get(4)?,
            chat_count: row.try_get(5)?,
            is_public: None,
            owner: None,
        })
    }
}

async fn personas(ctx: Ctx, query: Query) -> Result<Json<Personas>, Fail> {
    let mut sql = Sql::new(r#"select id, "chatCount", "createdAt" from ai_persona where "isPublic""#);
    if let Some(q) = words(query.first("q")) {
        let q = sql.arg(q);
        sql.push(&format!(" and (name ilike {q} or tagline ilike {q})"));
    }
    sql.push(&format!(r#" order by "createdAt" desc, id desc limit {MOST_RANKED}"#));
    let mine = async {
        let Some(me) = ctx.member() else { return Ok(Vec::new()) };
        let sql = format!(r#"{PERSONA} where "ownerId" = $1 order by "createdAt" desc, id desc"#);
        let rows = ctx.db.all("aiPersona.ofMember", &sql, &[&me.id]).await?;
        rows.iter().map(|row| Ok(Persona { is_public: Some(row.try_get(6)?), ..Persona::read(row)? })).collect()
    };
    let (rows, mine) = tokio::try_join!(ranked(&ctx, "aiPersona.ranked", &sql), mine)?;
    let (ids, _) = ranking::page(rows, Sort::read(query.first("sort")), None, 50);

    let rows = ctx.db.all("aiPersona.cards", &format!("{PERSONA} where id = any($1)"), &[&ids]).await?;
    let owners = rows.iter().map(|row| Ok(row.try_get(7)?)).collect::<Result<Vec<String>, Fail>>()?;
    let people = people::fresh(&ctx, &owners).await?;
    let mut personas = rows
        .iter()
        .zip(&owners)
        .map(|(row, owner)| {
            let owner = people.get(owner).cloned().ok_or_else(|| Fail::broke("a persona's owner is not there"))?;
            Ok(Persona { owner: Some(owner), ..Persona::read(row)? })
        })
        .collect::<Result<Vec<_>, Fail>>()?;
    ranking::in_order(&ids, &mut personas, |persona| &persona.id);
    Ok(Json(Personas { personas, mine, signed_in: ctx.member().is_some() }))
}
