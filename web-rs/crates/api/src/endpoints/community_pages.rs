//! Writing a community's wiki, and its history (`lib/communities/pages.server.ts`). Who may read and write is asked of
//! `communities::access`, as the reads there do.

use http::{Method, StatusCode};
use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

use super::communities::{Access, Page, Pages, access, policy_refusal};
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::guard;
use crate::id;
use crate::js::{self, At, Json};
use crate::limit::{Limit, READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid::{self, No};
use crate::zod;

pub fn endpoints() -> Vec<Endpoint> {
    let limit = |most| Limit::new("community-page", most, 3_600_000).by_member();
    vec![
        endpoint(Method::POST, "/api/community-pages", create).limit(limit(20.0)),
        endpoint(Method::PATCH, "/api/community-pages/$id", update).limit(limit(40.0)),
        endpoint(Method::DELETE, "/api/community-pages/$id", delete).limit(WRITE),
        endpoint(Method::GET, "/api/community-pages/$id/revisions", revisions).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/community-pages/$id/revisions", rollback).limit(limit(20.0)),
    ]
}

const POLICIES: &[&str] = &["mods", "members", "trusted"];

/// `slugifyPageTitle`.
fn slugify(title: &str) -> String {
    let lower = title.to_lowercase();
    let mut slug = String::new();
    for c in lower.nfkd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    slug.truncate(slug.trim_end_matches('-').len());
    slug.truncate(60);
    slug.truncate(slug.trim_end_matches('-').len());
    if slug.is_empty() { "page".to_owned() } else { slug }
}

fn refused(status: u16, message: &str) -> Fail {
    Reply::error(status, message).into()
}

/// A wiki policy nobody knows is the strictest.
fn known_policy(policy: String) -> String {
    if POLICIES.contains(&policy.as_str()) { policy } else { "mods".to_owned() }
}

/// The body of a write that a community sanction or a ban of the site refuses (`refusalBody`).
#[derive(Serialize)]
struct Sanctioned {
    error: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    #[serde(rename = "endsAt", skip_serializing_if = "Option::is_none")]
    ends_at: Option<Option<At>>,
}

/// `assertWritable`.
async fn writable(ctx: &Ctx, community: &str) -> Result<Access, Fail> {
    let me = ctx.me()?.id.clone();
    let asked = Pages { community_id: Some(community.to_owned()), community_slug: None, slug: None };
    let Some(access) = access(ctx, &asked, Some(&me), ctx.is_admin()).await? else {
        return Err(refused(404, "Page not found"));
    };
    let Some((reason, ends)) = access.refusal else { return Ok(access) };
    let (error, code) = match reason {
        "SITE_BANNED" => ("Your account cannot edit pages right now", None),
        "COMMUNITY_BANNED" => ("You are banned from this community", Some("community_banned")),
        "TIMED_OUT" => ("You are timed out of this community", Some("community_timed_out")),
        _ => ("Sign in to edit pages", None),
    };
    let body = Sanctioned { error, code, ends_at: code.map(|_| ends) };
    Err(Reply::json(&body)?.status(StatusCode::FORBIDDEN).into())
}

fn moderates(access: &Access) -> bool {
    matches!(access.role.as_deref(), Some("MOD" | "ADMIN"))
}

async fn strikes(ctx: &Ctx, user: &str) -> Result<i64, Fail> {
    let sql = r#"select count(*) from user_strike where "userId" = $1 and ("expiresAt" is null or "expiresAt" > $2)"#;
    let row = ctx.db.one("userStrike.live", sql, &[&user, &At::now()]).await?;
    Ok(row.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?)
}

/// A page's row and what may be done with it, after a write.
async fn shown(ctx: &Ctx, id: &str, access: &Access, strikes: i64, status: StatusCode) -> Result<Reply, Fail> {
    let sql = r#"select "communityId", slug, title, body, "editPolicy", pinned, "updatedAt" from community_page
        where id = $1"#;
    let row = ctx.db.one("communityPage.byId", sql, &[&id]).await?.ok_or_else(|| Fail::broke("the page is gone"))?;
    let policy = known_policy(row.try_get(4)?);
    let refusal = policy_refusal(&policy, access.role.as_deref(), access.joined_at, strikes, ctx.is_admin());
    let page = Page {
        id: id.to_owned(),
        community_id: row.try_get(0)?,
        slug: row.try_get(1)?,
        title: row.try_get(2)?,
        body: row.try_get(3)?,
        edit_policy: policy,
        pinned: row.try_get(5)?,
        updated_at: row.try_get(6)?,
        can_edit: refusal.is_none(),
        refusal,
        refusal_ends_at: None,
    };
    Ok(Reply::json(&page)?.status(status))
}

/// `communityPageCreateSchema`.
struct New {
    community: String,
    title: String,
    body: String,
    slug: Option<String>,
    policy: Option<&'static str>,
    pinned: bool,
}

/// `z.string().cuid()`.
fn is_cuid(id: &str) -> bool {
    let rest = id.strip_prefix(['c', 'C']).unwrap_or_default();
    rest.len() >= 6 && rest.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let community = fields.must("communityId", |v| v.as_str().filter(|id| is_cuid(id)).ok_or(No))?;
        Ok(New {
            community: community.to_owned(),
            title: js::stored(fields.must("title", valid::trimmed(2..=120))?, 120),
            body: js::stored(fields.must("body", valid::text(1..=100_000))?, 100_000),
            slug: fields.maybe("slug", valid::trimmed(0..=60))?.map(str::to_owned),
            policy: fields.maybe("editPolicy", valid::one_of(POLICIES))?,
            pinned: fields.maybe("pinned", valid::boolean)?.unwrap_or(false),
        })
    }
}

fn not_empty(body: &str) -> Result<(), Fail> {
    if js::trim(body).is_empty() { Err(refused(400, "The page cannot be empty")) } else { Ok(()) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Logged<'a> {
    slug: &'a str,
    edit_policy: &'a str,
    pinned: bool,
}

fn detail(value: &impl Serialize) -> Result<Option<Json>, Fail> {
    Ok(Some(serde_json::from_slice(&js::stringify(value)?)?))
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let access = writable(&ctx, &new.community).await?;
    let strikes = strikes(&ctx, &me).await?;
    if !ctx.is_admin() && !moderates(&access) {
        return Err(refused(403, "Only moderators can create pages"));
    }
    not_empty(&new.body)?;
    let slug = slugify(new.slug.as_deref().filter(|slug| !slug.is_empty()).unwrap_or(&new.title));
    let policy = new.policy.unwrap_or("mods");
    let sql = r#"select 1 from community_page where "communityId" = $1 and slug = $2"#;
    if ctx.db.one("communityPage.slugTaken", sql, &[&new.community, &slug]).await?.is_some() {
        return Err(refused(409, "A page with that slug already exists"));
    }
    let id = id::cuid();
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community_page
            (id, "communityId", slug, title, body, "editPolicy", pinned, "updatedAt")
        values ($1, $2, $3, $4, $5, $6, $7, $8)"#;
    let args: [&dyn crate::db::Arg; 8] =
        [&id, &new.community, &slug, &new.title, &new.body, &policy, &new.pinned, &At::now()];
    tx.all("communityPage.create", sql, &args).await?;
    let logged = detail(&Logged { slug: &slug, edit_policy: policy, pinned: new.pinned })?;
    guard::log(&tx, &new.community, &me, "wiki_page_created", "page", &id, logged).await?;
    tx.commit().await?;
    shown(&ctx, &id, &access, strikes, StatusCode::CREATED).await
}

/// `communityPageUpdateSchema`.
struct Change {
    title: Option<String>,
    body: Option<String>,
    summary: Option<String>,
    base: At,
    policy: Option<&'static str>,
    pinned: Option<bool>,
}

fn base_of(value: &Json) -> Result<At, No> {
    value.as_str().and_then(zod::moment).ok_or(No)
}

impl Input for Change {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let change = Change {
            title: fields.maybe("title", valid::trimmed(2..=120))?.map(|title| js::stored(title, 120)),
            body: fields.maybe("body", valid::text(1..=100_000))?.map(|body| js::stored(body, 100_000)),
            summary: fields
                .nullable("summary", valid::trimmed(0..=200))?
                .flatten()
                .map(|summary| js::stored(summary, 200)),
            base: fields.must("baseUpdatedAt", base_of)?,
            policy: fields.maybe("editPolicy", valid::one_of(POLICIES))?,
            pinned: fields.maybe("pinned", valid::boolean)?,
        };
        if change.title.is_none() && change.body.is_none() && change.policy.is_none() && change.pinned.is_none() {
            return Err(Invalid::Body);
        }
        Ok(change)
    }
}

/// A page as it is before a write.
struct Stored {
    community: String,
    slug: String,
    title: String,
    body: String,
    policy: String,
    pinned: bool,
}

async fn stored(ctx: &Ctx, id: &str) -> Result<Stored, Fail> {
    let sql = r#"select "communityId", slug, title, body, "editPolicy", pinned from community_page where id = $1"#;
    let Some(row) = ctx.db.one("communityPage.stored", sql, &[&id]).await? else {
        return Err(refused(404, "Page not found"));
    };
    Ok(Stored {
        community: row.try_get(0)?,
        slug: row.try_get(1)?,
        title: row.try_get(2)?,
        body: row.try_get(3)?,
        policy: known_policy(row.try_get(4)?),
        pinned: row.try_get(5)?,
    })
}

/// The page, the access and the strikes of somebody who may edit it.
async fn editable(ctx: &Ctx, id: &str) -> Result<(Stored, Access, i64), Fail> {
    let me = ctx.me()?.id.clone();
    let page = stored(ctx, id).await?;
    let access = writable(ctx, &page.community).await?;
    let strikes = strikes(ctx, &me).await?;
    if policy_refusal(&page.policy, access.role.as_deref(), access.joined_at, strikes, ctx.is_admin()).is_some() {
        return Err(refused(403, "You cannot edit this page"));
    }
    Ok((page, access, strikes))
}

const CONFLICT: &str = "Someone else edited this page; reload to see their changes";

async fn revision(tx: &crate::db::Tx, page: &str, editor: &str, body: &str, summary: Option<&str>) -> Result<(), Fail> {
    let sql = r#"insert into community_page_revision ("pageId", "editorId", body, summary) values ($1, $2, $3, $4)"#;
    tx.all("communityPageRevision.create", sql, &[&page, &editor, &body, &summary]).await?;
    Ok(())
}

async fn update(ctx: Ctx, change: Change) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let (page, access, strikes) = editable(&ctx, &id).await?;
    let settings = change.policy.is_some() || change.pinned.is_some();
    if settings && !ctx.is_admin() && !moderates(&access) {
        return Err(refused(403, "Only moderators can change page settings"));
    }
    let title = change.title.as_deref().unwrap_or(&page.title);
    let body = change.body.as_deref().unwrap_or(&page.body);
    if change.body.is_some() {
        not_empty(body)?;
    }
    let policy = change.policy.unwrap_or(&page.policy);
    let pinned = change.pinned.unwrap_or(page.pinned);

    let tx = ctx.db.begin().await?;
    let sql = r#"update community_page set title = $3, body = $4, "editPolicy" = $5, pinned = $6, "updatedAt" = $7
        where id = $1 and "updatedAt" = $2 returning 1"#;
    let args: [&dyn crate::db::Arg; 7] = [&id, &change.base, &title, &body, &policy, &pinned, &At::now()];
    if tx.one("communityPage.update", sql, &args).await?.is_none() {
        return Err(refused(409, CONFLICT));
    }
    if body != page.body {
        let summary = change.summary.as_deref().filter(|summary| !summary.is_empty());
        revision(&tx, &id, &me, &page.body, summary).await?;
    }
    if policy != page.policy || pinned != page.pinned {
        let logged = detail(&Logged { slug: &page.slug, edit_policy: policy, pinned })?;
        guard::log(&tx, &page.community, &me, "wiki_policy_changed", "page", &id, logged).await?;
    }
    tx.commit().await?;
    shown(&ctx, &id, &access, strikes, StatusCode::OK).await
}

#[derive(Serialize)]
struct Gone {
    ok: bool,
}

#[derive(Serialize)]
struct Slug<'a> {
    slug: &'a str,
}

async fn delete(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let page = stored(&ctx, &id).await?;
    let access = writable(&ctx, &page.community).await?;
    if !ctx.is_admin() && !moderates(&access) {
        return Err(refused(403, "Only moderators can delete pages"));
    }
    let tx = ctx.db.begin().await?;
    let sql = "delete from community_page where id = $1 returning 1";
    if tx.one("communityPage.delete", sql, &[&id]).await?.is_none() {
        return Err(Fail::broke("the page was deleted meanwhile"));
    }
    let logged = detail(&Slug { slug: &page.slug })?;
    guard::log(&tx, &page.community, &me, "wiki_page_deleted", "page", &id, logged).await?;
    tx.commit().await?;
    Reply::json(&Gone { ok: true })
}

#[derive(Serialize)]
struct Editor {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Revision {
    id: String,
    body: String,
    summary: Option<String>,
    created_at: At,
    editor: Option<Editor>,
}

#[derive(Serialize)]
struct History {
    revisions: Vec<Revision>,
}

async fn revisions(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let id = ctx.param("id").to_owned();
    let not_found = || refused(404, "Not found");
    let sql = r#"select "communityId" from community_page where id = $1"#;
    let Some(row) = ctx.db.one("communityPage.community", sql, &[&id]).await? else { return Err(not_found()) };
    let asked = Pages { community_id: Some(row.try_get(0)?), community_slug: None, slug: None };
    let viewer = ctx.member().map(|user| user.id.as_str());
    if access(&ctx, &asked, viewer, ctx.is_admin()).await?.is_none() {
        return Err(not_found());
    }
    let sql = format!(
        r#"select r.id, r.body, r.summary, r."createdAt", {} from community_page_revision r
            join {} on u.id = r."editorId" where r."pageId" = $1 order by r."createdAt" desc, r.id limit 50"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("communityPageRevision.of", &sql, &[&id]).await?;
    let revision = |row: &tokio_postgres::Row| {
        let editor = Person::read(&ctx, row, 4)?;
        Ok(Revision {
            id: row.try_get::<_, i64>(0)?.to_string(),
            body: row.try_get(1)?,
            summary: row.try_get(2)?,
            created_at: row.try_get(3)?,
            editor: Some(Editor { id: editor.id, name: editor.name, handle: editor.handle, image: editor.image }),
        })
    };
    Reply::json(&History { revisions: rows.iter().map(revision).collect::<Result<_, Fail>>()? })
}

/// `communityPageRollbackSchema`.
struct Back {
    revision: String,
    base: At,
}

impl Input for Back {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let fields = valid::object(given.body)?;
        let digits = |id: &str| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
        let revision = fields.must("revisionId", |v| v.as_str().filter(|id| digits(id)).ok_or(No))?;
        Ok(Back { revision: revision.to_owned(), base: fields.must("baseUpdatedAt", base_of)? })
    }
}

#[derive(Serialize)]
struct RolledBack<'a> {
    slug: &'a str,
    revision: &'a str,
}

async fn rollback(ctx: Ctx, back: Back) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id").to_owned();
    let (page, access, strikes) = editable(&ctx, &id).await?;
    // A number past the column's range is the database's error in Node, and a failure here too.
    let key: i64 = back.revision.parse().map_err(|_| Fail::broke("a revision out of range"))?;
    let sql = r#"select body from community_page_revision where id = $1 and "pageId" = $2"#;
    let Some(row) = ctx.db.one("communityPageRevision.byId", sql, &[&key, &id]).await? else {
        return Err(refused(404, "Revision not found"));
    };
    let old: String = row.try_get(0)?;

    let tx = ctx.db.begin().await?;
    let sql = r#"update community_page set body = $3, "updatedAt" = $4 where id = $1 and "updatedAt" = $2
        returning 1"#;
    if tx.one("communityPage.rollback", sql, &[&id, &back.base, &old, &At::now()]).await?.is_none() {
        return Err(refused(409, CONFLICT));
    }
    let summary = format!("Rolled back to revision {}", back.revision);
    revision(&tx, &id, &me, &page.body, Some(js::head(&summary, 200))).await?;
    let logged = detail(&RolledBack { slug: &page.slug, revision: &back.revision })?;
    guard::log(&tx, &page.community, &me, "wiki_page_rolled_back", "page", &id, logged).await?;
    tx.commit().await?;
    shown(&ctx, &id, &access, strikes, StatusCode::OK).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_is_the_titles_letters() {
        for (title, slug) in [
            ("  Règles & Ünïts!  ", "regles-units"),
            ("ﬁrst²", "first2"),
            ("---", "page"),
            ("👍", "page"),
            // As JavaScript lowers it: an `i` and a dot above, which is then taken off.
            ("İz", "iz"),
        ] {
            assert_eq!(slugify(title), slug, "{title}");
        }
        assert_eq!(slugify(&format!("{} b", "a".repeat(59))), "a".repeat(59));
    }
}
