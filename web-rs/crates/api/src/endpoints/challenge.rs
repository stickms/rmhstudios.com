//! A community's weekly challenge (`lib/communities/challenge.server.ts`). The one that names a winner flairs the post
//! and tells its author, which is Node's: a challenge that is due is left to it.

use http::{Method, StatusCode};
use serde::Serialize;
use tokio_postgres::Row;

use crate::endpoint::{Ctx, Endpoint, Given, Input, Invalid, Who, endpoint};
use crate::fail::Fail;
use crate::guard;
use crate::id;
use crate::js::{self, At, Cut, DAY};
use crate::limit::{READ, WRITE};
use crate::people::{self, Person};
use crate::reply::Reply;
use crate::valid;
use crate::zod;

pub fn endpoints() -> Vec<Endpoint> {
    vec![
        endpoint(Method::GET, "/api/communities/$slug/challenge", current).for_whom(Who::Anybody).limit(READ),
        endpoint(Method::POST, "/api/communities/$slug/challenge", create).limit(WRITE),
        endpoint(Method::DELETE, "/api/communities/$slug/challenge/$id", cancel).limit(WRITE),
        endpoint(Method::POST, "/api/communities/$slug/challenge/vote", vote).limit(WRITE),
    ]
}

const HOUR: i64 = 3_600_000;

/// `challengePhase`.
fn phase(submit: At, vote: At, now: At) -> &'static str {
    if now < submit {
        "submit"
    } else if now < vote {
        "vote"
    } else {
        "closed"
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    post_id: String,
    author: Person,
    content: Cut,
    image_url: Option<String>,
    image_alt: Option<String>,
    gif_url: Option<String>,
    gif_alt: Option<String>,
    vote_count: Option<i32>,
    mine: bool,
    is_winner: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Challenge {
    id: String,
    title: String,
    prompt: String,
    submit_ends_at: At,
    vote_ends_at: At,
    phase: &'static str,
    winner_entry_id: Option<String>,
    my_entry_id: Option<String>,
    my_vote_entry_id: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Serialize)]
struct Current {
    challenge: Option<Challenge>,
}

/// The community's latest, running or over.
async fn latest(ctx: &Ctx, community: &str) -> Result<Option<Row>, Fail> {
    let sql = r#"select id, title, prompt, "submitEndsAt", "voteEndsAt", "winnerEntryId", "finalizedAt"
        from community_challenge where "communityId" = $1 order by "createdAt" desc, id limit 1"#;
    ctx.db.one("communityChallenge.latest", sql, &[&community]).await
}

async fn current(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let viewer = ctx.member().map(|user| user.id.clone());
    let community = guard::readable(&ctx, ctx.param("slug"), viewer.as_deref()).await?;
    let Some(row) = latest(&ctx, &community.id).await? else { return Reply::json(&Current { challenge: None }) };
    let id: String = row.try_get(0)?;
    let (submit, ends): (At, At) = (row.try_get(3)?, row.try_get(4)?);
    let now = At::now();
    if row.try_get::<_, Option<At>>(6)?.is_none() && ends <= now {
        return Err(Fail::Node);
    }
    let phase = phase(submit, ends, now);
    let winner: Option<String> = row.try_get(5)?;
    let order = if phase == "closed" { r#"e."voteCount" desc, e."createdAt""# } else { r#"e."createdAt""# };
    let sql = format!(
        r#"select e.id, e."postId", e."userId", e."voteCount", p.content, p."imageUrls"[1], p."imageAlts"[1],
                p."gifUrl", p."gifAlt", p."contentWarning", {}
            from community_challenge_entry e join rmheet p on p.id = e."postId" and p."deletedAt" is null
            join {} on u.id = p."userId" where e."challengeId" = $1 order by {order}, e.id limit 60"#,
        people::COLUMNS,
        people::FROM
    );
    let rows = ctx.db.all("communityChallengeEntry.of", &sql, &[&id]).await?;
    let voted: Option<String> = match &viewer {
        None => None,
        Some(viewer) => {
            let sql = r#"select "entryId" from community_challenge_vote where "challengeId" = $1 and "userId" = $2"#;
            let row = ctx.db.one("communityChallengeVote.mine", sql, &[&id, viewer]).await?;
            row.map(|row| row.try_get(0)).transpose()?
        }
    };
    let mut mine = None;
    let mut entries = Vec::with_capacity(rows.len());
    for row in &rows {
        let entry: String = row.try_get(0)?;
        let by: String = row.try_get(2)?;
        let is_mine = viewer.as_deref() == Some(by.as_str());
        if is_mine && mine.is_none() {
            mine = Some(entry.clone());
        }
        let warning: Option<String> = row.try_get(9)?;
        // `previewTextFor`: a reason stands in place of the text, and a covered entry shows no picture.
        let reason = warning.as_deref().map(js::trim).filter(|reason| !reason.is_empty());
        let content = match reason {
            Some(reason) => format!("Content warning: {reason}"),
            None => row.try_get::<_, Option<String>>(4)?.unwrap_or_default(),
        };
        let covered = warning.as_deref().is_some_and(|warning| !warning.is_empty());
        let shown = |at: usize| -> Result<Option<String>, Fail> { Ok(if covered { None } else { row.try_get(at)? }) };
        entries.push(Entry {
            post_id: row.try_get(1)?,
            author: Person::read(&ctx, row, 10)?,
            content: Cut::at(&content, 280)?,
            image_url: shown(5)?,
            image_alt: shown(6)?,
            gif_url: shown(7)?,
            gif_alt: shown(8)?,
            vote_count: (phase == "closed").then_some(row.try_get(3)?),
            mine: is_mine,
            is_winner: winner.as_deref() == Some(entry.as_str()),
            id: entry,
        });
    }
    Reply::json(&Current {
        challenge: Some(Challenge {
            title: row.try_get(1)?,
            prompt: row.try_get(2)?,
            submit_ends_at: submit,
            vote_ends_at: ends,
            phase,
            winner_entry_id: winner,
            my_entry_id: mine,
            my_vote_entry_id: voted,
            entries,
            id,
        }),
    })
}

/// `challengeCreateSchema`, which says what is wrong with it.
struct New {
    title: String,
    prompt: String,
    submit: At,
    vote: At,
}

impl Input for New {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        let body = zod::object(Some(given.body))?;
        Ok(New {
            title: zod::trimmed(body.get("title"), 1, 80)?.to_owned(),
            prompt: zod::trimmed(body.get("prompt"), 1, 1000)?.to_owned(),
            submit: zod::datetime(body.get("submitEndsAt"))?,
            vote: zod::datetime(body.get("voteEndsAt"))?,
        })
    }
}

/// `validateChallengeWindows`.
fn window_error(submit: At, vote: At, now: At) -> Option<&'static str> {
    if submit.0 - now.0 < HOUR {
        Some("The submission window must last at least an hour")
    } else if vote.0 - submit.0 < HOUR {
        Some("The voting window must last at least an hour")
    } else if vote.0 - now.0 > 60 * DAY {
        Some("A challenge can run for at most 60 days")
    } else {
        None
    }
}

#[derive(Serialize)]
struct Made {
    id: String,
}

async fn create(ctx: Ctx, new: New) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::moderator(&ctx, ctx.param("slug"), &me).await?;
    if let Some(wrong) = window_error(new.submit, new.vote, At::now()) {
        return Err(Reply::error(400, wrong).into());
    }
    let sql = r#"select 1 from community_challenge where "communityId" = $1 and "voteEndsAt" > $2 limit 1"#;
    if ctx.db.one("communityChallenge.running", sql, &[&community.id, &At::now()]).await?.is_some() {
        return Err(Reply::error(409, "A challenge is already running — cancel it or wait for it to end").into());
    }
    let id = id::cuid();
    let sql = r#"insert into community_challenge
            (id, "communityId", title, prompt, "submitEndsAt", "voteEndsAt", "createdById")
        values ($1, $2, $3, $4, $5, $6, $7)"#;
    let args: [&dyn crate::db::Arg; 7] = [&id, &community.id, &new.title, &new.prompt, &new.submit, &new.vote, &me];
    ctx.db.all("communityChallenge.create", sql, &args).await?;
    Ok(Reply::json(&Made { id })?.status(StatusCode::CREATED))
}

#[derive(Serialize)]
struct Done {
    success: bool,
}

async fn cancel(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::moderator(&ctx, ctx.param("slug"), &me).await?;
    let challenge = ctx.param("id").to_owned();
    let tx = ctx.db.begin().await?;
    let sql = r#"delete from community_challenge where id = $1 and "communityId" = $2 and "finalizedAt" is null
        returning 1"#;
    if tx.one("communityChallenge.cancel", sql, &[&challenge, &community.id]).await?.is_none() {
        return Err(Reply::error(404, "Challenge not found or already finished").into());
    }
    guard::log(&tx, &community.id, &me, "challenge_cancelled", "challenge", &challenge, None).await?;
    tx.commit().await?;
    Reply::json(&Done { success: true })
}

/// `challengeVoteSchema`.
struct Vote(String);

impl Input for Vote {
    const BODY: bool = true;
    fn read(given: Given<'_>) -> Result<Self, Invalid> {
        Ok(Vote(valid::object(given.body)?.must("entryId", valid::text(0..=64))?.to_owned()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Voted {
    success: bool,
    my_vote_entry_id: String,
}

async fn vote(ctx: Ctx, Vote(entry): Vote) -> Result<Reply, Fail> {
    let me = ctx.me()?.id.clone();
    let community = guard::member(&ctx, ctx.param("slug"), &me).await?;
    let refused = |status, message| Fail::from(Reply::error(status, message));
    let Some(row) = latest(&ctx, &community.id).await? else { return Err(refused(404, "No challenge")) };
    let challenge: String = row.try_get(0)?;
    // One that is due is closed to votes. Its winner is named by the next read or by the worker.
    if phase(row.try_get(3)?, row.try_get(4)?, At::now()) != "vote" {
        return Err(refused(409, "Voting is not open for this challenge"));
    }
    let sql = r#"select "userId" from community_challenge_entry where id = $1 and "challengeId" = $2"#;
    let Some(found) = ctx.db.one("communityChallengeEntry.voted", sql, &[&entry, &challenge]).await? else {
        return Err(refused(404, "Entry not found"));
    };
    if found.try_get::<_, String>(0)? == me {
        return Err(refused(403, "You can't vote for your own entry"));
    }
    let tx = ctx.db.begin().await?;
    let sql = r#"insert into community_challenge_vote (id, "challengeId", "entryId", "userId")
        values ($1, $2, $3, $4)"#;
    if let Err(fail) = tx.all("communityChallengeVote.create", sql, &[&id::cuid(), &challenge, &entry, &me]).await {
        return Err(if fail.is_unique_violation() {
            refused(409, "You have already voted in this challenge")
        } else {
            fail
        });
    }
    let sql = r#"update community_challenge_entry set "voteCount" = "voteCount" + 1 where id = $1 returning 1"#;
    if tx.one("communityChallengeEntry.count", sql, &[&entry]).await?.is_none() {
        return Err(Fail::broke("the entry is gone"));
    }
    tx.commit().await?;
    Reply::json(&Voted { success: true, my_vote_entry_id: entry })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_and_phases_are_nodes() {
        let at = |hours: i64| At(hours * HOUR);
        assert_eq!(phase(at(2), at(4), at(1)), "submit");
        assert_eq!(phase(at(2), at(4), at(2)), "vote");
        assert_eq!(phase(at(2), at(4), at(4)), "closed");
        assert_eq!(window_error(at(1), at(2), at(0)), None);
        assert!(window_error(At(HOUR - 1), at(2), at(0)).is_some_and(|w| w.contains("submission")));
        assert!(window_error(at(2), At(3 * HOUR - 1), at(0)).is_some_and(|w| w.contains("voting")));
        assert!(window_error(at(2), At(60 * DAY + 1), at(0)).is_some_and(|w| w.contains("60 days")));
    }
}
