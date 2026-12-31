//! What a moderator has taken down (`lib/moderation/removal-reviews.server.ts`): the author's list, asking for a second
//! look, and the desk's list of those asked. Deciding one tells the author, which needs notifications: Node's.

use std::collections::HashMap;

use http::Method;
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::js::{At, DAY};
use crate::limit::{READ, WRITE};
use crate::reply::Reply;
use crate::valid::{object, trimmed};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/moderation/removals", mine).limit(READ),
        endpoint(Method::POST, "/api/moderation/removals/$id/review", ask).limit(WRITE).empty_body(),
        endpoint(Method::GET, "/api/admin/removal-reviews", reviews).for_whom(Who::Admin).limit(READ),
    ]
}

/// `REMOVAL_REVIEW_WINDOW_MS`.
const WINDOW: i64 = 14 * DAY;

/// `removedItemTitles`: by `type:id`. With an author, only their own things are named.
async fn titles(
    ctx: &Ctx,
    targets: &[(String, String)],
    author: Option<&str>,
) -> Result<HashMap<String, String>, Fail> {
    const TABLES: [(&str, &str, &str, &str); 9] = [
        ("study-deck", "flashcard_deck", "title", "userId"),
        ("persona", "ai_persona", "name", "ownerId"),
        ("home-listing", "home_listing", "title", "authorId"),
        ("rmhbox-pack", "rmhbox_pack", "name", "ownerId"),
        ("game-guide", "game_guide", "title", "authorId"),
        ("tf2-hud", "tf2_hud", "title", "ownerId"),
        ("tf2-loadout", "tf2_loadout", "title", "ownerId"),
        ("versecraft-seed", "versecraft_seed_listing", "title", "authorId"),
        ("deadlock-build", "deadlock_build", "name", "ownerId"),
    ];
    let mut out = HashMap::new();
    for (kind, table, column, owner) in TABLES {
        let ids: Vec<&str> = targets.iter().filter(|(known, _)| known == kind).map(|(_, id)| id.as_str()).collect();
        if ids.is_empty() {
            continue;
        }
        let mut sql = format!(r#"select id, "{column}" from {table} where id = any($1)"#);
        if author.is_some() {
            sql.push_str(&format!(r#" and "{owner}" = $2"#));
        }
        let rows = match author {
            Some(author) => ctx.db.all("contentRemoval.titles", &sql, &[&ids, &author]).await?,
            None => ctx.db.all("contentRemoval.titles", &sql, &[&ids]).await?,
        };
        for row in rows {
            let id: String = row.try_get(0)?;
            let title: Option<String> = row.try_get(1)?;
            if let Some(title) = title {
                out.insert(format!("{kind}:{id}"), title);
            }
        }
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Removal {
    id: String,
    kind: String,
    title: Option<String>,
    removed_at: At,
    state: &'static str,
    can_ask: bool,
    reversible: bool,
    review_requested_at: Option<At>,
    review_decided_at: Option<At>,
}

#[derive(Serialize)]
struct Removals {
    items: Vec<Removal>,
}

async fn mine(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let now = At::now();
    let sql = r#"select id, "entityType", "entityId", "removedAt", reversible, "reviewRequestedAt",
        "reviewDecidedAt", "reviewOutcome" from content_removal where "authorId" = $1
        order by "removedAt" desc, id limit 50"#;
    let rows = ctx.db.all("contentRemoval.mine", sql, &[&me]).await?;
    let mut targets = Vec::new();
    for row in &rows {
        targets.push((row.try_get::<_, String>(1)?, row.try_get::<_, String>(2)?));
    }
    let titles = titles(&ctx, &targets, Some(&me)).await?;
    let mut items = Vec::new();
    for (row, (kind, entity)) in rows.iter().zip(targets) {
        let removed_at: At = row.try_get(3)?;
        let reversible: bool = row.try_get(4)?;
        let requested: Option<At> = row.try_get(5)?;
        let decided: Option<At> = row.try_get(6)?;
        let outcome: Option<String> = row.try_get(7)?;
        let state = if decided.is_some() {
            if outcome.as_deref() == Some("restored") { "restored" } else { "upheld" }
        } else if requested.is_some() {
            "asked"
        } else {
            "removed"
        };
        items.push(Removal {
            id: row.try_get(0)?,
            title: titles.get(&format!("{kind}:{entity}")).cloned(),
            kind,
            removed_at,
            state,
            can_ask: reversible && requested.is_none() && removed_at >= now.plus(-WINDOW),
            reversible,
            review_requested_at: requested,
            review_decided_at: decided,
        });
    }
    Reply::json(&Removals { items })
}

struct Ask(Option<String>);

impl Input for Ask {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let note = object(given.body)?.maybe("note", trimmed(0..=500))?;
        Ok(Ask(note.filter(|note| !note.is_empty()).map(str::to_owned)))
    }
}

async fn ask(ctx: Ctx, Ask(note): Ask) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let id = ctx.param("id");
    let now = At::now();
    let cutoff = now.plus(-WINDOW);
    let sql = r#"select "authorId", reversible, "removedAt", "reviewRequestedAt" from content_removal where id = $1"#;
    let row = ctx.db.one("contentRemoval.byId", sql, &[&id]).await?;
    let not_found = || Reply::code(404, "NOT_FOUND", "That doesn't exist (or was removed)");
    let asked_already =
        || Reply::code(409, "REMOVAL_REVIEW_ALREADY_ASKED", "You have already asked for a second look at this");
    let closed = || Reply::code(409, "REMOVAL_REVIEW_CLOSED", "This removal can no longer be reviewed");
    let Some(row) = row else { return Ok(not_found()) };
    if row.try_get::<_, String>(0)? != me {
        return Ok(not_found());
    }
    if row.try_get::<_, Option<At>>(3)?.is_some() {
        return Ok(asked_already());
    }
    if !row.try_get::<_, bool>(1)? || row.try_get::<_, At>(2)? < cutoff {
        return Ok(closed());
    }
    let sql = r#"update content_removal set "reviewRequestedAt" = $3, "reviewNote" = $4 where id = $1
        and "authorId" = $2 and reversible and "reviewRequestedAt" is null and "removedAt" >= $5 returning id"#;
    let done = ctx.db.all("contentRemoval.ask", sql, &[&id, &me, &now, &note, &cutoff]).await?;
    if done.len() == 1 {
        #[derive(Serialize)]
        struct Done {
            success: bool,
        }
        return Reply::json(&Done { success: true });
    }
    let sql = r#"select "reviewRequestedAt" from content_removal where id = $1"#;
    let after = ctx.db.one("contentRemoval.asked", sql, &[&id]).await?;
    let asked = match after {
        Some(row) => row.try_get::<_, Option<At>>(0)?.is_some(),
        None => false,
    };
    Ok(if asked { asked_already() } else { closed() })
}

#[derive(Serialize)]
struct Author {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Review {
    id: String,
    kind: String,
    title: Option<String>,
    author: Author,
    removed_at: At,
    review_requested_at: At,
    review_note: Option<String>,
    review_decided_at: Option<At>,
    outcome: Option<&'static str>,
}

#[derive(Serialize)]
struct Counts {
    pending: i64,
    decided: i64,
}

#[derive(Serialize)]
struct Reviews {
    items: Vec<Review>,
    counts: Counts,
}

struct Tab(Option<&'static str>);

impl Input for Tab {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Tab(given.query.one_of("status", &["pending", "decided"])?))
    }
}

async fn reviews(ctx: Ctx, Tab(status): Tab) -> Result<Reply, Fail> {
    let (decided, order) = match status {
        Some("decided") => ("is not null", r#"r."reviewDecidedAt" desc"#),
        _ => ("is null", r#"r."reviewRequestedAt""#),
    };
    let sql = format!(
        r#"select r.id, r."entityType", r."entityId", r."removedAt", r."reviewRequestedAt", r."reviewNote",
            r."reviewDecidedAt", r."reviewOutcome", u.id, coalesce(up."displayName", u.name), u.handle,
            coalesce(up."customImage", u.image)
            from content_removal r join "user" u on u.id = r."authorId"
            left join user_profile up on up."userId" = u.id
            where r."reviewRequestedAt" is not null and r."reviewDecidedAt" {decided}
            order by {order}, r.id limit 50"#
    );
    let rows = ctx.db.all("contentRemoval.reviews", &sql, &[]).await?;
    let sql = r#"select count(*) filter (where "reviewDecidedAt" is null),
        count(*) filter (where "reviewDecidedAt" is not null)
        from content_removal where "reviewRequestedAt" is not null"#;
    let counted = ctx.db.one("contentRemoval.counts", sql, &[]).await?.ok_or_else(|| Fail::broke("no counts"))?;
    let mut targets = Vec::new();
    for row in &rows {
        targets.push((row.try_get::<_, String>(1)?, row.try_get::<_, String>(2)?));
    }
    let titles = titles(&ctx, &targets, None).await?;
    let mut items = Vec::new();
    for (row, (kind, entity)) in rows.iter().zip(targets) {
        let outcome: Option<String> = row.try_get(7)?;
        items.push(Review {
            id: row.try_get(0)?,
            title: titles.get(&format!("{kind}:{entity}")).cloned(),
            kind,
            author: Author {
                id: row.try_get(8)?,
                name: row.try_get(9)?,
                handle: row.try_get(10)?,
                image: row.try_get(11)?,
            },
            removed_at: row.try_get(3)?,
            review_requested_at: row.try_get(4)?,
            review_note: row.try_get(5)?,
            review_decided_at: row.try_get(6)?,
            outcome: match outcome.as_deref() {
                Some("restored") => Some("restored"),
                Some("upheld") => Some("upheld"),
                _ => None,
            },
        });
    }
    let counts = Counts { pending: counted.try_get(0)?, decided: counted.try_get(1)? };
    Reply::json(&Reviews { items, counts })
}
