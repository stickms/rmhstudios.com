//! Which posts a viewer may see (`lib/moderation.server.ts`, `lib/feed/audience.server.ts`). Every read of posts goes
//! through here. When it cannot be found out who is blocked, the read fails and shows nothing.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::App;
use crate::cache::Keep;
use crate::db::{Arg, Sql};
use crate::fail::Fail;
use crate::js::{At, Json};
use crate::posts::Card;

/// Blocks and mutes are kept this long, and dropped when one changes.
const KEEP: Keep = Keep::ms(30_000);

#[derive(Default, Serialize, Deserialize)]
struct Hidden {
    always: Vec<String>,
    /// A mute that ends, and when, in milliseconds.
    timed: HashMap<String, f64>,
}

/// The ids in one column.
pub async fn ids(app: &App, name: &'static str, sql: &str, of: &str) -> Result<Vec<String>, Fail> {
    app.db.all(name, sql, &[&of]).await?.iter().map(|row| Ok(row.try_get(0)?)).collect()
}

async fn blocks(app: &App, viewer: &str) -> Result<Vec<String>, Fail> {
    let (mut blocked, by) = tokio::try_join!(
        ids(app, "userBlock.blocked", r#"select "blockedId" from user_block where "blockerId" = $1"#, viewer),
        ids(app, "userBlock.blockedBy", r#"select "blockerId" from user_block where "blockedId" = $1"#, viewer),
    )?;
    for id in by {
        if !blocked.contains(&id) {
            blocked.push(id);
        }
    }
    Ok(blocked)
}

/// `getBlockedAuthorIds`: whose posts the viewer may not read at all, whoever of the two blocked the other.
pub async fn blocked(app: &App, viewer: Option<&str>) -> Result<Vec<String>, Fail> {
    let Some(viewer) = viewer else { return Ok(Vec::new()) };
    let kept = app.cache.get(&format!("blocked-authors:{viewer}"), KEEP, async || blocks(app, viewer).await).await?;
    Ok((*kept).clone())
}

/// `getHiddenAuthorIds`: those and whom the viewer has muted, for feeds. A list that cannot be read is empty, as in
/// Node, so it is no protection: a read that must respect blocks asks `blocked` as well.
pub async fn hidden(app: &App, viewer: Option<&str>) -> Vec<String> {
    let Some(viewer) = viewer else { return Vec::new() };
    let load = async || {
        let now = At::now();
        let sql = r#"select "mutedId", "expiresAt" from user_mute
            where "muterId" = $1 and ("expiresAt" is null or "expiresAt" > $2)"#;
        let args: [&dyn Arg; 2] = [&viewer, &now];
        let (always, muted) = tokio::try_join!(blocks(app, viewer), app.db.all("userMute.active", sql, &args))?;
        let mut hidden = Hidden { always, timed: HashMap::new() };
        for row in &muted {
            let (id, until): (String, Option<At>) = (row.try_get(0)?, row.try_get(1)?);
            match until {
                Some(until) => drop(hidden.timed.insert(id, until.0 as f64)),
                None if !hidden.always.contains(&id) => hidden.always.push(id),
                None => {}
            }
        }
        Ok(hidden)
    };
    match app.cache.get(&format!("hidden-authors:v2:{viewer}"), KEEP, load).await {
        Ok(hidden) => {
            let now = At::now().0 as f64;
            let timed = hidden.timed.iter().filter(|(id, until)| **until > now && !hidden.always.contains(id));
            hidden.always.iter().chain(timed.map(|(id, _)| id)).cloned().collect()
        }
        Err(error) => {
            eprintln!("[api] whom {viewer} has hidden: {error:?}");
            Vec::new()
        }
    }
}

/// `audienceWhereExact`: the posts of `p` (a row of `rmheet`) whose author lets the viewer read them.
pub fn audience(sql: &mut Sql, p: &str, viewer: Option<&str>) {
    let Some(viewer) = viewer else {
        sql.push(&format!(" and {p}.audience = 'PUBLIC'"));
        return;
    };
    let (viewer, now) = (sql.arg(viewer.to_owned()), sql.arg(At::now()));
    sql.push(&format!(
        r#" and ({p}.audience = 'PUBLIC' or {p}."userId" = {viewer}
            or ({p}.audience = 'FOLLOWERS' and exists (select 1 from follow af
                where af."followingId" = {p}."userId" and af."followerId" = {viewer}))
            or ({p}.audience = 'SUPPORTERS' and exists (select 1 from creator_membership am
                where am."creatorId" = {p}."userId" and am."supporterId" = {viewer} and am."expiresAt" > {now}))
            or ({p}.audience = 'CIRCLE' and exists (select 1 from close_friend ac
                where ac."ownerId" = {p}."userId" and ac."memberId" = {viewer})))"#
    ));
}

/// `communityVisibleWhere`: not a post of a private community the viewer is no member of.
pub fn community(sql: &mut Sql, p: &str, viewer: Option<&str>) {
    let member = viewer.map(|viewer| {
        let viewer = sql.arg(viewer.to_owned());
        format!(r#" and not exists (select 1 from community_member vm where vm."communityId" = vc.id and vm."userId" = {viewer})"#)
    });
    sql.push(&format!(
        r#" and not exists (select 1 from community vc where vc.id = {p}."communityId" and vc."isPrivate"{})"#,
        member.unwrap_or_default()
    ));
}

/// `column` is none of these.
pub fn not_by_column(sql: &mut Sql, column: &str, authors: Vec<String>) {
    if !authors.is_empty() {
        let authors = sql.arg(authors);
        sql.push(&format!(" and not {column} = any({authors})"));
    }
}

/// Not by one of these.
pub fn not_by(sql: &mut Sql, p: &str, authors: Vec<String>) {
    if !authors.is_empty() {
        let authors = sql.arg(authors);
        sql.push(&format!(r#" and not {p}."userId" = any({authors})"#));
    }
}

/// `viewerVisiblePostWhere`: all of it at once, for a post by anybody. `feed` leaves out muted authors too.
pub async fn posts(app: &App, sql: &mut Sql, p: &str, viewer: Option<&str>, feed: bool) -> Result<(), Fail> {
    sql.push(&format!(r#" and {p}."deletedAt" is null"#));
    audience(sql, p, viewer);
    community(sql, p, viewer);
    let mut authors = blocked(app, viewer).await?;
    if feed {
        authors.extend(hidden(app, viewer).await);
    }
    not_by(sql, p, authors);
    Ok(())
}

/// `discoverablePostWhere`: not from a community that an admin took out of discovery.
pub fn discoverable(sql: &mut Sql, p: &str) {
    sql.push(&format!(
        r#" and ({p}."communityId" is null
            or {p}."communityId" not in (select id from community where "delistedAt" is not null))"#
    ));
}

/// `leaderboardHiddenUserIds`: who is on no public board, for having said so, for a ban, or because their account is
/// about to be deleted.
pub async fn hidden_from_boards(app: &App) -> Result<Arc<Vec<String>>, Fail> {
    const MOST: usize = 5000;
    let load = async || {
        let left = r#"select "userId" from user_profile where "hideFromLeaderboards" order by id limit $1"#;
        let gone = r#"select id from "user" where "bannedUntil" > $1 or "deletionScheduledAt" is not null
            order by id limit $2"#;
        let (now, most) = (At::now(), MOST as i64);
        let args: [&dyn Arg; 2] = [&now, &most];
        let (left, gone) = tokio::try_join!(
            app.db.all("userProfile.offBoards", left, &args[1..]),
            app.db.all("user.offBoards", gone, &args),
        )?;
        let mut ids: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for row in left.iter().chain(&gone) {
            let id: String = row.try_get(0)?;
            if ids.len() < MOST && seen.insert(id.clone()) {
                ids.push(id);
            }
        }
        Ok(ids)
    };
    app.cache.get("leaderboard:hidden-users", Keep::ms(60_000).here(), load).await
}

/// The words a viewer does not want to read, in small letters, and when the next of them may be read again.
type Muted = (Vec<String>, Option<f64>);

/// `getMutedWords`.
pub async fn muted_words(app: &App, viewer: Option<&str>) -> Result<Vec<String>, Fail> {
    let Some(viewer) = viewer else { return Ok(Vec::new()) };
    let load = async || {
        let sql = r#"select "mutedWords", "mutedWordExpiries" from user_profile where "userId" = $1"#;
        let Some(row) = app.db.one("userProfile.mutedWords", sql, &[&viewer]).await? else {
            return Ok((Vec::new(), None));
        };
        let (words, ends): (Option<Vec<String>>, Json) = (row.try_get(0)?, row.try_get(1)?);
        let now = At::now().0 as f64;
        let end = |word: &str| ends.get(word).and_then(Json::as_f64);
        let words: Vec<String> =
            words.unwrap_or_default().into_iter().filter(|word| end(word).is_none_or(|end| end > now)).collect();
        let next = words.iter().filter_map(|word| end(word)).reduce(f64::min);
        Ok((words, next))
    };
    let ttl = |(_, next): &Muted| {
        let left = next.map_or(60_000.0, |next| (next - At::now().0 as f64).clamp(1000.0, 60_000.0));
        Duration::from_millis(left as u64)
    };
    Ok(app.cache.through(&format!("muted-words:{viewer}"), Keep::ms(60_000).here(), ttl, load).await?.0.clone())
}

/// `applyMutedWords`: without the cards that say one of them, or quote a post that does.
pub fn without_muted(cards: Vec<Card>, words: &[String]) -> Vec<Card> {
    cards.into_iter().filter(|card| !is_muted(card, words)).collect()
}

pub fn is_muted(card: &Card, words: &[String]) -> bool {
    let says = |text: &str| {
        let text = text.to_lowercase();
        words.iter().any(|word| !word.is_empty() && text.contains(word.as_str()))
    };
    says(&card.content) || card.original.as_ref().is_some_and(|quote| says(&quote.content))
}
