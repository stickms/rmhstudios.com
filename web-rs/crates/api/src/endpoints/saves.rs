//! What the site keeps for a member: saved games, what they told us, what they deleted and the clearing up they started
//! (`lib/game-saves/snapshots.server.ts`, `lib/feedback/inbox.server.ts`, `lib/trash`, `lib/bulk`).

use std::collections::{HashMap, HashSet};

use http::Method;
use serde::Serialize;
use tokio_postgres::Row;

use crate::db::Sql;
use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, endpoint};
use crate::entitle::{self, BULK_CONTENT, TRASH_EXTENDED};
use crate::fail::Fail;
use crate::js::{self, At, Cut, DAY};
use crate::limit::READ;
use crate::reply::Json;
use crate::valid::{No, boolean, integer, object, text};

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/game-saves", game_saves).limit(READ),
        endpoint(Method::GET, "/api/feedback/mine", feedback).limit(READ),
        endpoint(Method::GET, "/api/trash", trash).limit(READ),
        endpoint(Method::GET, "/api/bulk", bulk).feature(BULK_CONTENT).limit(READ),
    ]
}

#[derive(Serialize)]
struct Saves {
    saves: Vec<Save>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Save {
    game_id: String,
    saved_at: Option<At>,
    size_bytes: Option<i32>,
    snapshot_count: i64,
}

/// A row for each game that saves here, and one for any other they have a save of.
async fn game_saves(ctx: Ctx, (): ()) -> Result<Json<Saves>, Fail> {
    let me = &ctx.me()?.id;
    // In no order, as Node asks: only a game that is not listed any more shows it.
    let saves = r#"select "gameId", "updatedAt", octet_length("saveData"::text) from game_save where "userId" = $1"#;
    let counts = r#"select "gameId", count(*) from game_save_snapshot where "userId" = $1 group by "gameId""#;
    let args: [&dyn crate::db::Arg; 1] = [me];
    let (saves, counts) = tokio::try_join!(
        ctx.db.all("gameSave.own", saves, &args),
        ctx.db.all("gameSaveSnapshot.count", counts, &args),
    )?;
    let counts = counts.iter().map(|row| Ok((row.try_get(0)?, row.try_get(1)?)));
    let counts = counts.collect::<Result<HashMap<String, i64>, Fail>>()?;
    let empty = |id: &String| Save { game_id: id.clone(), saved_at: None, size_bytes: None, snapshot_count: 0 };
    let mut all: Vec<Save> = ctx.build.saved_games.iter().map(empty).collect();
    for row in &saves {
        let id: String = row.try_get(0)?;
        let at = all.iter().position(|save| save.game_id == id).unwrap_or(all.len());
        let save = Save { saved_at: Some(row.try_get(1)?), size_bytes: Some(row.try_get(2)?), ..empty(&id) };
        if at == all.len() { all.push(save) } else { all[at] = save }
    }
    for save in &mut all {
        save.snapshot_count = counts.get(&save.game_id).copied().unwrap_or(0);
    }
    Ok(Json(Saves { saves: all }))
}

#[derive(Serialize)]
struct Mine {
    rows: Vec<Feedback>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Feedback {
    id: String,
    category: String,
    first_line: Cut,
    message: String,
    status: String,
    outcome: Option<String>,
    reply: Option<String>,
    replied_at: Option<At>,
    created_at: At,
}

/// Their own, with any answer. What the staff noted beside it is not read.
async fn feedback(ctx: Ctx, (): ()) -> Result<Json<Mine>, Fail> {
    let sql = r#"select id, category, message, status, outcome, reply, "repliedAt", "createdAt" from feedback
        where "userId" = $1 order by "createdAt" desc, id desc limit 100"#;
    let rows = ctx.db.all("feedback.own", sql, &[&ctx.me()?.id]).await?;
    let rows = rows.iter().map(|row| {
        let message: String = row.try_get(2)?;
        let first = message.split('\n').map(js::trim).find(|line| !line.is_empty()).unwrap_or_default();
        Ok(Feedback {
            id: row.try_get(0)?,
            category: row.try_get(1)?,
            first_line: Cut::dotted(first, 120, 119)?,
            status: row.try_get(3)?,
            outcome: row.try_get(4)?,
            reply: row.try_get(5)?,
            replied_at: row.try_get(6)?,
            created_at: row.try_get(7)?,
            message,
        })
    });
    Ok(Json(Mine { rows: rows.collect::<Result<_, Fail>>()? }))
}

const TRASH_PAGE: usize = 30;

struct Bin {
    posts: bool,
    comments: bool,
    /// The last post and the last comment that a page showed.
    after: [Option<String>; 2],
}

impl Input for Bin {
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let kind = given.query.one_of("kind", &["post", "comment"])?;
        let cursor = given.query.text("cursor", 0..=120)?.unwrap_or_default();
        let mut ids = cursor.split('~').map(|id| Some(id.to_owned()).filter(|id| !id.is_empty()));
        Ok(Bin {
            posts: kind != Some("comment"),
            comments: kind != Some("post"),
            after: [ids.next().flatten(), ids.next().flatten()],
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Trash {
    items: Vec<Deleted>,
    next_cursor: Option<String>,
    window_days: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Deleted {
    kind: &'static str,
    id: String,
    excerpt: Cut,
    created_at: At,
    deleted_at: At,
    expires_at: At,
    days_remaining: i64,
    restorable: bool,
    /// Why it cannot be put back.
    reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    image_count: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    post_id: Option<String>,
}

/// The rows of `table t` that a member deleted, beginning behind `after`. `rest` is what a row says beside it:
/// its pictures or its post, and whether each thing it hangs on is `gone` or `deleted`.
async fn deleted(
    ctx: &Ctx,
    [name, table, only, rest]: [&'static str; 4],
    after: Option<&String>,
) -> Result<Vec<Row>, Fail> {
    let mut sql = Sql::new(&format!(
        r#"select t.id, t.content, t."createdAt", t."deletedAt", t."deletedBy", t."deletedByAdmin", {rest} from {table} t"#
    ));
    let me = sql.arg(ctx.me()?.id.clone());
    sql.push(&format!(r#" where t."userId" = {me} and t."deletedAt" is not null{only}"#));
    if let Some(after) = after {
        // From its own place on, and one less. The place may be of a row that is back, which was deleted never.
        let after = sql.arg(after.clone());
        sql.push(&format!(
            r#" and exists (select 1 from {table} c where c.id = {after} and (c."deletedAt" is null
                or t."deletedAt" < c."deletedAt" or (t."deletedAt" = c."deletedAt" and t.id <= c.id)))"#
        ));
    }
    let (most, skip) = (sql.arg(TRASH_PAGE as i64 + 1), sql.arg(i64::from(after.is_some())));
    sql.push(&format!(r#" order by t."deletedAt" desc, t.id desc limit {most} offset {skip}"#));
    sql.all(&ctx.db, name).await
}

/// Their bin: what they deleted, and whether it can be put back, by the rules the button follows
/// (`checkRestoreEligibility`).
async fn trash(ctx: Ctx, bin: Bin) -> Result<Json<Trash>, Fail> {
    let window_days = if entitle::tier(&ctx, &ctx.me()?.id).await? >= TRASH_EXTENDED.least { 90 } else { 30 };
    let now = At::now();
    let posts = [
        "rmheet.trash",
        "rmheet",
        // What is held for a moderator to look at was not deleted by them.
        r#" and (t."deletedBy" is null or t."deletedBy" <> 'automod_hold')"#,
        r#"coalesce(cardinality(t."imageUrls"), 0),
            case when coalesce(t."originalId", '') = '' then null
                else coalesce((select case when o."deletedAt" is null then '' else 'deleted' end
                    from rmheet o where o.id = t."originalId"), 'gone') end,
            case when coalesce(t."threadRootId", '') = '' then null
                else coalesce((select case when o."deletedAt" is null then '' else 'deleted' end
                    from rmheet o where o.id = t."threadRootId"), 'gone') end"#,
    ];
    let comments = [
        "rmheetComment.trash",
        "rmheet_comment",
        "",
        r#"t."rmheetId",
            coalesce((select case when o."deletedAt" is null then '' else 'deleted' end
                from rmheet o where o.id = t."rmheetId"), 'gone'),
            case when coalesce(t."parentId", '') = '' then null
                else coalesce((select case when o."deletedAt" is null then '' else 'deleted' end
                    from rmheet_comment o where o.id = t."parentId"), 'gone') end"#,
    ];
    let [after_post, after_comment] = &bin.after;
    let (posts, comments) = tokio::try_join!(
        async { if bin.posts { deleted(&ctx, posts, after_post.as_ref()).await } else { Ok(Vec::new()) } },
        async { if bin.comments { deleted(&ctx, comments, after_comment.as_ref()).await } else { Ok(Vec::new()) } },
    )?;
    let item = |kind: &'static str, row: &Row| {
        let (deleted_at, by, by_admin): (At, Option<&str>, bool) = (row.try_get(3)?, row.try_get(4)?, row.try_get(5)?);
        let expires_at = deleted_at.plus(window_days * DAY);
        let left = expires_at.0 - now.0;
        let days_remaining = if left <= 0 { 0 } else { (left + DAY - 1) / DAY };
        let parents: [Option<&str>; 2] = [row.try_get(7)?, row.try_get(8)?];
        let reason = if by_admin || by.is_some_and(|by| by != "author") {
            Some("moderated")
        } else if days_remaining <= 0 {
            Some("expired")
        } else {
            parents.into_iter().flatten().find_map(|parent| match parent {
                "gone" => Some("parent-missing"),
                "deleted" => Some("parent-deleted"),
                _ => None,
            })
        };
        let is_post = kind == "post";
        Ok(Deleted {
            kind,
            id: row.try_get(0)?,
            excerpt: Cut::dotted(&js::one_line(row.try_get(1)?), 160, 159)?,
            created_at: row.try_get(2)?,
            deleted_at,
            expires_at,
            days_remaining,
            restorable: reason.is_none(),
            reason,
            image_count: if is_post { Some(row.try_get(6)?) } else { None },
            post_id: if is_post { None } else { Some(row.try_get(6)?) },
        })
    };
    let posts = posts.iter().map(|row| item("post", row));
    let mut items = posts.chain(comments.iter().map(|row| item("comment", row))).collect::<Result<Vec<_>, Fail>>()?;
    items.sort_by_key(|item| std::cmp::Reverse(item.deleted_at));
    let has_more = items.len() > TRASH_PAGE;
    items.truncate(TRASH_PAGE);
    let last = |kind: &str, before: &Option<String>| {
        let last = items.iter().rev().find(|item| item.kind == kind).map(|item| item.id.clone());
        last.or(before.clone()).unwrap_or_default()
    };
    let next = format!("{}~{}", last("post", after_post), last("comment", after_comment));
    Ok(Json(Trash { items, next_cursor: Some(next).filter(|next| has_more && next != "~"), window_days }))
}

#[derive(Serialize)]
struct Operations {
    operations: Vec<Operation>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Operation {
    id: String,
    kind: String,
    filter: Filter,
    status: String,
    total: i32,
    processed: i32,
    error: Option<String>,
    created_at: At,
    finished_at: Option<At>,
    reclaims: i32,
}

/// Which rows it takes, in the order `bulkFilterSchema` has them.
#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Filter {
    #[serde(skip_serializing_if = "Option::is_none")]
    older_than_days: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_likes: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    only_replies: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag: Option<String>,
}

impl Filter {
    fn read(stored: &js::Json) -> Result<Filter, No> {
        let fields = object(stored)?.only(&["olderThanDays", "before", "maxLikes", "onlyReplies", "tag"])?;
        let is_word = |c: char| js::is_letter(c) || c.is_numeric() || c == '_';
        Ok(Filter {
            older_than_days: fields.maybe("olderThanDays", integer(0..=3650))?,
            before: fields.maybe("before", |value| {
                value.as_str().filter(|text| is_datetime(text)).map(str::to_owned).ok_or(No)
            })?,
            max_likes: fields.maybe("maxLikes", integer(0..=1_000_000))?,
            only_replies: fields.maybe("onlyReplies", boolean)?,
            tag: fields.maybe("tag", |value| {
                Some(text(1..=64)(value)?).filter(|tag| tag.chars().all(is_word)).map(str::to_owned).ok_or(No)
            })?,
        })
    }
}

/// `z.string().datetime()`: a day that there is, a time with its seconds, and `Z`.
pub(super) fn is_datetime(text: &str) -> bool {
    let Some((day, time)) = text.strip_suffix('Z').and_then(|text| text.split_once('T')) else { return false };
    let (clock, fraction) = time.split_once('.').map_or((time, None), |(clock, rest)| (clock, Some(rest)));
    clock.len() == 8
        && !clock.starts_with("24")
        && fraction.is_none_or(|rest| !rest.is_empty())
        && At::parse(text).is_some()
        && At::parse(day).is_some_and(|at| at.to_string().starts_with(day))
}

/// What they last asked to be cleared up, and how far each is.
async fn bulk(ctx: Ctx, (): ()) -> Result<Json<Operations>, Fail> {
    let kinds = HashSet::from([
        "delete-posts",
        "delete-comments",
        "unfollow",
        "clear-history",
        "clear-bookmarks",
        "unlike-posts",
        "delete-reposts",
    ]);
    let sql = r#"select id, kind, filter, status, total, processed, error, "createdAt", "finishedAt", reclaims
        from bulk_operation where "userId" = $1 order by "createdAt" desc, id limit 20"#;
    let rows = ctx.db.all("bulkOperation.own", sql, &[&ctx.me()?.id]).await?;
    let operations = rows.iter().map(|row| {
        let kind: &str = row.try_get(1)?;
        Ok(Operation {
            id: row.try_get(0)?,
            kind: if kinds.contains(kind) { kind } else { "delete-posts" }.to_owned(),
            filter: Filter::read(&row.try_get(2)?).unwrap_or_default(),
            status: row.try_get(3)?,
            total: row.try_get(4)?,
            processed: row.try_get(5)?,
            error: row.try_get(6)?,
            created_at: row.try_get(7)?,
            finished_at: row.try_get(8)?,
            reclaims: row.try_get(9)?,
        })
    });
    Ok(Json(Operations { operations: operations.collect::<Result<_, Fail>>()? }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_there_is_not_is_no_date() {
        for good in ["2024-02-29T00:00:00Z", "2026-12-31T23:59:59.123456789Z"] {
            assert!(is_datetime(good), "{good}");
        }
        for bad in [
            "2026-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:00Z",
            "2026-01-01T00:00:00.Z",
            "2026-01-01T00:00:00+00:00",
            "2026-01-01T00:00:00+00:00Z",
            "2026-01-01 00:00:00Z",
            "2026-01-01T00:00:00z",
            "2026-01-01",
        ] {
            assert!(!is_datetime(bad), "{bad}");
        }
    }

    #[test]
    fn a_filter_that_is_not_understood_is_no_filter() {
        let read = |json: &str| Filter::read(&js::Json::parse(json.as_bytes()).unwrap());
        assert_eq!(read(r#"{"tag":"é_1","maxLikes":0}"#).unwrap().tag.as_deref(), Some("é_1"));
        for bad in [r#"{"more":1}"#, r#"{"tag":"a b"}"#, r#"{"olderThanDays":3651}"#, r#"{"onlyReplies":null}"#, "[]"] {
            assert_eq!(read(bad), Err(No), "{bad}");
        }
    }
}
