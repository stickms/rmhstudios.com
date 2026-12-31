//! Communities: the directory, one community, and its wiki pages (`lib/communities/directory.server.ts`,
//! `detail.server.ts`, `page-access.server.ts`, `pages.server.ts`). What is inside a private community is its members'.

use http::Method;
use serde::Serialize;

use crate::App;
use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Query, Who, endpoint};
use crate::fail::Fail;
use crate::js::{self, At, DAY};
use crate::limit::{Limit, READ};
use crate::reply::{Json, Reply};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities", communities).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/communities/$slug", community).for_whom(Who::Anybody),
        endpoint(Method::GET, "/api/communities/$slug/invite-preview", invite_preview)
            .for_whom(Who::Anybody)
            .limit(READ),
        endpoint(Method::GET, "/api/community-pages", pages).for_whom(Who::Anybody).limit(READ),
    ]
}

fn viewer(ctx: &Ctx) -> Option<String> {
    ctx.member().map(|user| user.id.clone())
}

/// A community in the directory.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    member_count: i32,
    post_count: i32,
    is_private: bool,
    joined: bool,
    role: Option<String>,
    locked: bool,
    request_state: Option<&'static str>,
}

#[derive(Serialize)]
struct Directory {
    communities: Vec<Listed>,
}

/// What a person is told of their own request. That they were removed reads as a refusal.
fn request_state(status: Option<&str>) -> Option<&'static str> {
    match status? {
        "PENDING" => Some("PENDING"),
        "DENIED" | "REMOVED" => Some("DENIED"),
        _ => None,
    }
}

async fn communities(ctx: Ctx, query: Query) -> Result<Json<Directory>, Fail> {
    let mut sql = Sql::new(
        r#"select c.id, c.slug, c.name, c.description, c.icon, c.color, c."memberCount", c."postCount", c."isPrivate",
            m.role::text, r.status::text from community c "#,
    );
    let viewer = sql.arg(viewer(&ctx));
    sql.push(&format!(
        r#"left join community_member m on m."communityId" = c.id and m."userId" = {viewer}
        left join community_join_request r on r."communityId" = c.id and r."userId" = {viewer}
        where c."delistedAt" is null"#
    ));
    if let Some(q) = query.first("q").map(js::trim).filter(|q| !q.is_empty()) {
        let q = sql.arg(format!("%{q}%"));
        sql.push(&format!(" and c.name ilike {q}"));
    }
    sql.push(r#" order by c."memberCount" desc, c.id limit 50"#);
    let listed = |row: &tokio_postgres::Row| {
        let (is_private, role): (bool, Option<String>) = (row.try_get(8)?, row.try_get(9)?);
        // A private community is shown to who is not in it as a locked card.
        let locked = is_private && role.is_none();
        let status: Option<String> = row.try_get(10)?;
        Ok(Listed {
            id: row.try_get(0)?,
            slug: row.try_get(1)?,
            name: row.try_get(2)?,
            description: row.try_get(3)?,
            icon: row.try_get(4)?,
            color: row.try_get(5)?,
            member_count: row.try_get(6)?,
            post_count: if locked { 0 } else { row.try_get(7)? },
            is_private,
            joined: role.is_some(),
            role,
            locked,
            request_state: request_state(status.as_deref()).filter(|_| locked),
        })
    };
    let rows = sql.all(&ctx.db, "community.directory").await?;
    Ok(Json(Directory { communities: rows.iter().map(listed).collect::<Result<_, Fail>>()? }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Announcement {
    id: String,
    body: String,
    created_at: At,
    author: Author,
}

#[derive(Serialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
struct Game {
    id: String,
    title: String,
}

/// A community, as its members and, when it is open, everybody sees it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    is_private: bool,
    member_count: i32,
    post_count: i32,
    created_by_id: String,
    created_at: At,
    flair_required: bool,
    star_threshold: i32,
    verification_level: String,
    verification_value: i32,
    joined: bool,
    role: Option<String>,
    announcements: Vec<Announcement>,
    locked: bool,
    request_state: Option<&'static str>,
    game: Option<Game>,
}

/// A private community, for who is not in it: that it exists, and nothing of what is inside or how it is run.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Locked {
    id: String,
    slug: String,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    is_private: bool,
    member_count: i32,
    created_by_id: &'static str,
    created_at: &'static str,
    post_count: i32,
    joined: bool,
    role: Option<String>,
    announcements: [(); 0],
    locked: bool,
    request_state: Option<&'static str>,
    flair_required: bool,
    star_threshold: i32,
    verification_level: &'static str,
    verification_value: i32,
    game: Option<Game>,
}

/// The locked card of a private community, from the row of `by_slug`.
fn locked(row: &tokio_postgres::Row, status: Option<&str>) -> Result<Locked, Fail> {
    Ok(Locked {
        id: row.try_get(0)?,
        slug: row.try_get(1)?,
        name: row.try_get(2)?,
        description: row.try_get(3)?,
        icon: row.try_get(4)?,
        color: row.try_get(5)?,
        is_private: true,
        member_count: row.try_get(7)?,
        created_by_id: "",
        created_at: "",
        post_count: 0,
        joined: false,
        role: None,
        announcements: [],
        locked: true,
        request_state: request_state(status),
        flair_required: false,
        star_threshold: 0,
        verification_level: "none",
        verification_value: 0,
        game: None,
    })
}

/// A community with what the viewer is in it and has asked of it.
async fn by_slug(ctx: &Ctx, viewer: Option<&str>) -> Result<Option<tokio_postgres::Row>, Fail> {
    let sql = r#"select c.id, c.slug, c.name, c.description, c.icon, c.color, c."isPrivate", c."memberCount",
            c."postCount", c."createdById", c."createdAt", c."flairRequired", c."starThreshold", c."verificationLevel",
            c."verificationValue", c."gameId", m.role::text, r.status::text
        from community c
        left join community_member m on m."communityId" = c.id and m."userId" = $2
        left join community_join_request r on r."communityId" = c.id and r."userId" = $2
        where c.slug = $1"#;
    ctx.db.one("community.bySlug", sql, &[&ctx.param("slug"), &viewer]).await
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
enum Preview {
    Invalid,
    Member { slug: String },
    Valid { community: Box<Locked> },
}

struct Code(String);

impl Input for Code {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Code(given.query.text("code", 0..=64)?.ok_or(Invalid::Query)?.to_owned()))
    }
}

/// `getInvitePreview`: a code that cannot be used says only that, and the lookup counts against the address.
async fn invite_preview(ctx: Ctx, Code(code): Code) -> Result<Json<Preview>, Fail> {
    let allowed = ctx.limiter.check(&Limit::new("community-invite-page", 30.0, 60_000), &ctx.ip()).await.is_none();
    if !allowed || js::len(&code) < 16 {
        return Ok(Json(Preview::Invalid));
    }
    let viewer = viewer(&ctx);
    let Some(row) = by_slug(&ctx, viewer.as_deref()).await? else { return Ok(Json(Preview::Invalid)) };
    let role: Option<String> = row.try_get(16)?;
    if !row.try_get::<_, bool>(6)? || role.is_some() {
        // Only who belongs is told so: the page is for private communities.
        return Ok(Json(match role {
            Some(_) => Preview::Member { slug: row.try_get(1)? },
            None => Preview::Invalid,
        }));
    }
    let id: String = row.try_get(0)?;
    let sql = r#"select 1 from community_invite
        where code = $1 and "communityId" = $2 and "revokedAt" is null and ("expiresAt" is null or "expiresAt" > $3)
            and ("maxUses" is null or uses < "maxUses") limit 1"#;
    if ctx.db.one("communityInvite.usable", sql, &[&code, &id, &At::now()]).await?.is_none() {
        return Ok(Json(Preview::Invalid));
    }
    let status: Option<String> = row.try_get(17)?;
    Ok(Json(Preview::Valid { community: Box::new(locked(&row, status.as_deref())?) }))
}

async fn community(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let row = by_slug(&ctx, viewer(&ctx).as_deref()).await?;
    let Some(row) = row else { return Err(Reply::error(404, "Not found").into()) };
    let id: String = row.try_get(0)?;
    let role: Option<String> = row.try_get(16)?;
    if row.try_get(6)? && role.is_none() {
        let status: Option<String> = row.try_get(17)?;
        return Reply::json(&locked(&row, status.as_deref())?);
    }
    let sql = r#"select a.id, a.body, a."createdAt", u.name, u.handle, u.image
        from community_announcement a join "user" u on u.id = a."authorId"
        where a."communityId" = $1 order by a."createdAt" desc, a.id limit 5"#;
    let announcements = ctx.db.all("communityAnnouncement.newest", sql, &[&id]).await?;
    let announcement = |row: &tokio_postgres::Row| {
        Ok(Announcement {
            id: row.try_get(0)?,
            body: row.try_get(1)?,
            created_at: row.try_get(2)?,
            author: Author { name: row.try_get(3)?, handle: row.try_get(4)?, image: row.try_get(5)? },
        })
    };
    let game: Option<String> = row.try_get(15)?;
    Reply::json(&Open {
        slug: row.try_get(1)?,
        name: row.try_get(2)?,
        description: row.try_get(3)?,
        icon: row.try_get(4)?,
        color: row.try_get(5)?,
        is_private: row.try_get(6)?,
        member_count: row.try_get(7)?,
        post_count: row.try_get(8)?,
        created_by_id: row.try_get(9)?,
        created_at: row.try_get(10)?,
        flair_required: row.try_get(11)?,
        star_threshold: row.try_get(12)?,
        verification_level: row.try_get(13)?,
        verification_value: row.try_get(14)?,
        joined: role.is_some(),
        role,
        announcements: announcements.iter().map(announcement).collect::<Result<_, Fail>>()?,
        locked: false,
        request_state: None,
        // A title that has left the catalog is no home any more.
        game: game.and_then(|id| ctx.build.titles.get(&id).map(|title| Game { title: title.title.clone(), id })),
        id,
    })
}

/// Which community's pages, and which one of them.
pub(super) struct Pages {
    pub(super) community_id: Option<String>,
    pub(super) community_slug: Option<String>,
    pub(super) slug: Option<String>,
}

impl Input for Pages {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let query = given.query;
        // `z.string().cuid()`.
        let is_cuid = |id: &str| {
            let rest = id.strip_prefix(['c', 'C']).unwrap_or_default();
            rest.len() >= 6 && rest.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        };
        let community_id = query.last("communityId").map(str::to_owned);
        if community_id.as_deref().is_some_and(|id| !is_cuid(id)) {
            return Err(Invalid::Query);
        }
        // An empty one is as if it were not there.
        let text = |name| -> Result<Option<String>, Invalid> {
            Ok(query.trimmed(name, 0..=60)?.filter(|text| !text.is_empty()).map(str::to_owned))
        };
        Ok(Pages { community_id, slug: text("slug")?, community_slug: text("communitySlug")? })
    }
}

/// Who the viewer is to one community's wiki, which they may read (`resolveWikiCommunity`, `pageAccess`).
pub(super) struct Access {
    pub(super) community: String,
    pub(super) role: Option<String>,
    pub(super) joined_at: Option<At>,
    /// Why they can write to none of it, and until when.
    pub(super) refusal: Option<(&'static str, Option<At>)>,
}

/// None for a community that is not there and for one the viewer may not read, which nobody is told apart.
pub(super) async fn access(
    app: &App,
    asked: &Pages,
    viewer: Option<&str>,
    is_admin: bool,
) -> Result<Option<Access>, Fail> {
    let (column, value) = match (&asked.community_id, &asked.community_slug) {
        (Some(id), _) => ("id", id),
        (None, Some(slug)) => ("slug", slug),
        (None, None) => return Ok(None),
    };
    // A ban ends by itself, judged at this moment.
    let sql = format!(
        r#"select c.id, c."isPrivate", m.role::text, m."joinedAt", b.kind, b."endsAt",
            (select u."bannedUntil" from "user" u where u.id = $2)
        from community c
        left join community_member m on m."communityId" = c.id and m."userId" = $2
        left join lateral (select kind, "endsAt" from community_ban
            where "communityId" = c.id and "userId" = $2 and "liftedAt" is null and ("endsAt" is null or "endsAt" > $3)
            order by "createdAt" desc limit 1) b on true
        where c.{column} = $1"#
    );
    let now = At::now();
    let row = app.db.one("community.pageAccess", &sql, &[value, &viewer.map(str::to_owned), &now]).await?;
    let Some(row) = row else { return Ok(None) };
    let (is_private, role): (bool, Option<String>) = (row.try_get(1)?, row.try_get(2)?);
    // No community sanction binds an admin of the site.
    let sanction: Option<String> = row.try_get::<_, Option<String>>(4)?.filter(|_| !is_admin);
    let ends: Option<At> = row.try_get(5)?;
    let banned = sanction.as_deref() == Some("ban");
    let may_read = !is_private || viewer.is_some() && (is_admin || role.is_some() && !banned);
    if !may_read {
        return Ok(None);
    }
    let refusal = if viewer.is_none() {
        Some(("SIGNED_OUT", None))
    } else if row.try_get::<_, Option<At>>(6)?.is_some_and(|until| until > now) {
        Some(("SITE_BANNED", None))
    } else {
        sanction.map(|_| (if banned { "COMMUNITY_BANNED" } else { "TIMED_OUT" }, ends))
    };
    Ok(Some(Access { community: row.try_get(0)?, role, joined_at: row.try_get(3)?, refusal }))
}

#[derive(Serialize)]
struct Index {
    pages: Vec<Summary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    id: String,
    slug: String,
    title: String,
    pinned: bool,
    updated_at: At,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Page {
    pub(super) id: String,
    pub(super) community_id: String,
    pub(super) slug: String,
    pub(super) title: String,
    pub(super) body: String,
    pub(super) edit_policy: String,
    pub(super) pinned: bool,
    pub(super) updated_at: At,
    pub(super) can_edit: bool,
    pub(super) refusal: Option<&'static str>,
    pub(super) refusal_ends_at: Option<At>,
}

/// How long somebody must have been a member to be trusted with a page.
const TRUSTED: i64 = 30 * DAY;

/// Why a page of this policy is not this member's to edit (`refusalReason`). None when it is.
pub(super) fn policy_refusal(
    policy: &str,
    role: Option<&str>,
    joined: Option<At>,
    strikes: i64,
    is_admin: bool,
) -> Option<&'static str> {
    if is_admin || matches!(role, Some("MOD" | "ADMIN")) {
        return None;
    }
    if role.is_none() {
        return Some("NOT_A_MEMBER");
    }
    match policy {
        "mods" => Some("MODS_ONLY"),
        "members" => None,
        _ if strikes > 0 => Some("HAS_STRIKES"),
        _ => joined.is_none_or(|joined| At::now().0 - joined.0 < TRUSTED).then_some("TOO_NEW"),
    }
}

async fn pages(ctx: Ctx, asked: Pages) -> Result<Reply, Fail> {
    let not_found = || Err(Reply::error(404, "Not found").into());
    let viewer = viewer(&ctx);
    let is_admin = ctx.is_admin();
    let Some(access) = access(&ctx, &asked, viewer.as_deref(), is_admin).await? else { return not_found() };
    let Some(slug) = &asked.slug else {
        let sql = r#"select id, slug, title, pinned, "updatedAt" from community_page where "communityId" = $1
            order by pinned desc, "updatedAt" desc, id limit 100"#;
        let rows = ctx.db.all("communityPage.index", sql, &[&access.community]).await?;
        let summary = |row: &tokio_postgres::Row| {
            Ok(Summary {
                id: row.try_get(0)?,
                slug: row.try_get(1)?,
                title: row.try_get(2)?,
                pinned: row.try_get(3)?,
                updated_at: row.try_get(4)?,
            })
        };
        return Reply::json(&Index { pages: rows.iter().map(summary).collect::<Result<_, Fail>>()? });
    };
    let sql = r#"select id, slug, title, body, "editPolicy", pinned, "updatedAt",
            (select count(*) from user_strike where "userId" = $3 and ("expiresAt" is null or "expiresAt" > $4))
        from community_page where "communityId" = $1 and slug = $2"#;
    let row = ctx.db.one("communityPage.bySlug", sql, &[&access.community, slug, &viewer, &At::now()]).await?;
    let Some(row) = row else { return not_found() };
    // A policy nobody knows is the strictest.
    let policy: String = row.try_get(4)?;
    let policy = if matches!(policy.as_str(), "mods" | "members" | "trusted") { policy } else { "mods".to_owned() };
    let refusal = policy_refusal(&policy, access.role.as_deref(), access.joined_at, row.try_get(7)?, is_admin);
    Reply::json(&Page {
        id: row.try_get(0)?,
        community_id: access.community,
        slug: row.try_get(1)?,
        title: row.try_get(2)?,
        body: row.try_get(3)?,
        edit_policy: policy,
        pinned: row.try_get(5)?,
        updated_at: row.try_get(6)?,
        can_edit: refusal.is_none() && access.refusal.is_none(),
        refusal: access.refusal.map(|(why, _)| why).or(refusal),
        refusal_ends_at: access.refusal.and_then(|(_, ends)| ends),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_edit_a_page() {
        let ago = |days: i64| Some(At::now().plus(-days * DAY));
        let member = Some("MEMBER");
        for (policy, role, joined, strikes, admin, refusal) in [
            ("mods", None, None, 0, false, Some("NOT_A_MEMBER")),
            ("mods", None, None, 0, true, None),
            ("mods", member, ago(99), 0, false, Some("MODS_ONLY")),
            ("mods", Some("MOD"), ago(0), 9, false, None),
            ("members", member, ago(0), 9, false, None),
            ("trusted", member, ago(31), 0, false, None),
            ("trusted", member, ago(31), 1, false, Some("HAS_STRIKES")),
            ("trusted", member, ago(29), 0, false, Some("TOO_NEW")),
        ] {
            assert_eq!(policy_refusal(policy, role, joined, strikes, admin), refusal, "{policy} {role:?}");
        }
    }
}
