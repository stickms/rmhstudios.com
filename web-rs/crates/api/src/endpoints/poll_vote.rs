//! Voting on a post's poll, with one option or a ranking (`lib/feed/api/rmharks.$id.vote.server.ts`,
//! `lib/feed/ranked-poll.server.ts`). Every write runs under the poll's lock, which ending a poll takes too.

use std::collections::HashSet;

use http::Method;
use serde::Serialize;

use crate::db::{Sql, Tx};
use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{self, At, Json as Any};
use crate::limit::Limit;
use crate::reply::Reply;
use crate::{progress, visible};

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/rmharks/$id/vote", vote).limit(Limit::new("poll-vote", 20.0, 60_000)).own_body()]
}

fn refused(status: u16, code: &str, error: &str) -> Fail {
    Reply::code(status, code, error).into()
}

fn not_found() -> Fail {
    Reply::error(404, "Not found").into()
}

fn closed() -> Fail {
    refused(409, "POLL_CLOSED", "This poll has ended")
}

fn answered() -> Fail {
    refused(409, "ALREADY_ANSWERED", "A quiz answer cannot be changed")
}

fn bad_ballot(error: &str) -> Fail {
    refused(400, "BAD_BALLOT", error)
}

/// `isPollEnded`: the author closed it, or its end has passed.
fn ended(closes: Option<At>, closed: Option<At>) -> bool {
    closed.or(closes).is_some_and(|end| end <= At::now())
}

async fn readable(ctx: &Ctx, post: &str, viewer: &str) -> Result<bool, Fail> {
    let mut sql = Sql::new("select 1 from rmheet p where p.id = ");
    let id = sql.arg(post.to_owned());
    sql.push(&id);
    visible::posts(ctx, &mut sql, "p", Some(viewer), false).await?;
    Ok(sql.one(&ctx.db, "rmheet.readable").await?.is_some())
}

/// The lock, held until the transaction ends.
async fn lock(tx: &Tx, key: String) -> Result<(), Fail> {
    tx.all("poll.lock", "select pg_advisory_xact_lock(hashtext($1))::text", &[&key]).await?;
    Ok(())
}

/// `lockOpenPoll`.
async fn lock_open(tx: &Tx, poll: &str) -> Result<(), Fail> {
    lock(tx, format!("poll:{poll}")).await?;
    let sql = r#"select "closesAt", "closedAt" from rmheet_poll where id = $1"#;
    let Some(row) = tx.one("rmheetPoll.times", sql, &[&poll]).await? else { return Err(closed()) };
    if ended(row.try_get(0)?, row.try_get(1)?) {
        return Err(closed());
    }
    Ok(())
}

/// A poll pays once, however often the vote moves.
async fn paid(ctx: &Ctx, me: &str, poll: &str) {
    if progress::claim_social_xp(ctx, me, Some(("poll", poll))).await {
        progress::award_xp(&ctx.app, me, 3).await;
    }
    progress::progress_quests(ctx, me, "vote", 1).await;
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Tally {
    id: String,
    vote_count: i32,
}

async fn lower(tx: &Tx, option: &str) -> Result<(), Fail> {
    let sql = r#"update rmheet_poll_option set "voteCount" = "voteCount" - 1 where id = $1 and "voteCount" > 0"#;
    tx.all("rmheetPollOption.lower", sql, &[&option]).await?;
    Ok(())
}

async fn raise(tx: &Tx, option: &str) -> Result<(), Fail> {
    let sql = r#"update rmheet_poll_option set "voteCount" = "voteCount" + 1 where id = $1 returning 1"#;
    tx.must("rmheetPollOption.raise", sql, &[&option]).await?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Ballot<'a> {
    success: bool,
    my_ranking: &'a [String],
    total_votes: i64,
    options: Vec<Tally>,
}

/// `{ ranking }`, most preferred first (`rankedBallotSchema`).
fn ranking(body: &Any) -> Option<Vec<String>> {
    let Any::Object(fields) = body else { return None };
    if fields.iter().any(|(name, _)| name != "ranking") {
        return None;
    }
    let list = body.get("ranking")?.as_array()?;
    if !(1..=6).contains(&list.len()) {
        return None;
    }
    list.iter().map(|id| id.as_str().filter(|id| (1..=64).contains(&js::points(id))).map(str::to_owned)).collect()
}

async fn ranked(ctx: &Ctx, post: &str, me: &str, body: &Any) -> Result<Reply, Fail> {
    let Some(ranking) = ranking(body) else { return Err(bad_ballot("Invalid ranking")) };
    let sql = r#"select id, ranked, "closesAt", "closedAt" from rmheet_poll where "rmheetId" = $1"#;
    let row = ctx.db.one("rmheetPoll.ofPost", sql, &[&post]).await?.ok_or_else(not_found)?;
    let (poll, is_ranked): (String, bool) = (row.try_get(0)?, row.try_get(1)?);
    let not_ranked = || refused(400, "NOT_RANKED", "This poll is not ranked");
    if !is_ranked {
        return Err(not_ranked());
    }
    if ended(row.try_get(2)?, row.try_get(3)?) {
        return Err(closed());
    }
    if !readable(ctx, post, me).await? {
        return Err(not_found());
    }

    let tx = ctx.db.begin().await?;
    lock(&tx, format!("poll-ballot:{poll}:{me}")).await?;
    lock_open(&tx, &poll).await?;
    let sql = "select ranked from rmheet_poll where id = $1";
    let still = tx.one("rmheetPoll.ranked", sql, &[&poll]).await?;
    if !still.map(|row| row.try_get::<_, bool>(0)).transpose()?.unwrap_or(false) {
        return Err(not_ranked());
    }
    let sql = r#"select id from rmheet_poll_option where "pollId" = $1 order by position asc"#;
    let rows = tx.all("rmheetPollOption.ofPoll", sql, &[&poll]).await?;
    let options: Vec<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    let mut seen = HashSet::new();
    let valid = ranking.len() <= options.len() && ranking.iter().all(|id| options.contains(id) && seen.insert(id));
    if !valid {
        return Err(bad_ballot("That ranking is not valid"));
    }
    let sql = r#"select "optionId", rank from rmheet_poll_vote where "optionId" = any($1) and "userId" = $2"#;
    let prior = tx.all("rmheetPollVote.prior", sql, &[&options, &me]).await?;
    let sql = r#"delete from rmheet_poll_vote where "optionId" = any($1) and "userId" = $2"#;
    tx.all("rmheetPollVote.clear", sql, &[&options, &me]).await?;
    for row in &prior {
        if row.try_get::<_, Option<i32>>(1)?.unwrap_or(1) == 1 {
            lower(&tx, row.try_get(0)?).await?;
        }
    }
    for (at, option) in ranking.iter().enumerate() {
        let sql = r#"insert into rmheet_poll_vote (id, "optionId", "userId", rank) values ($1, $2, $3, $4)"#;
        tx.all("rmheetPollVote.rank", sql, &[&cuid(), option, &me, &(at as i32 + 1)]).await?;
    }
    if let Some(first) = ranking.first() {
        raise(&tx, first).await?;
    }
    let tallies = tallies_in(&tx, &poll).await?;
    tx.commit().await?;

    paid(ctx, me, &poll).await;
    let total_votes = tallies.iter().map(|option| i64::from(option.vote_count)).sum();
    Reply::json(&Ballot { success: true, my_ranking: &ranking, total_votes, options: tallies })
}

const TALLIES: &str = r#"select id, "voteCount" from rmheet_poll_option where "pollId" = $1 order by position asc"#;

fn tally(row: &tokio_postgres::Row) -> Result<Tally, Fail> {
    Ok(Tally { id: row.try_get(0)?, vote_count: row.try_get(1)? })
}

async fn tallies_in(tx: &Tx, poll: &str) -> Result<Vec<Tally>, Fail> {
    tx.all("rmheetPollOption.tallies", TALLIES, &[&poll]).await?.iter().map(tally).collect()
}

struct Poll {
    id: String,
    multi: bool,
    closes: Option<At>,
    closed: Option<At>,
    correct: Option<String>,
    explanation: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Voted {
    success: bool,
    my_votes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quiz: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    correct_option_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    explanation: Option<String>,
    total_votes: i64,
    options: Vec<Tally>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Unreadable {
    success: bool,
    my_votes: Vec<String>,
}

async fn vote(ctx: Ctx, body: Any) -> Result<Reply, Fail> {
    let (me, post) = (&ctx.me()?.id, ctx.param("id"));
    // Node reads the body itself: what is no JSON, or is `null`, is its exception.
    if body.is_null() {
        return Err(Fail::broke("no body"));
    }
    if body.get("ranking").is_some() {
        return ranked(&ctx, post, me, &body).await;
    }
    let Some(option) = body.get("optionId").and_then(Any::as_str).filter(|id| !id.is_empty()) else {
        return Err(Reply::error(400, "optionId is required").into());
    };

    let sql = r#"select p."rmheetId", p."multiSelect", p.ranked, p.id, p."closesAt", p."closedAt", p."correctOptionId",
            p.explanation
        from rmheet_poll_option o join rmheet_poll p on p.id = o."pollId" where o.id = $1"#;
    let row = ctx.db.one("rmheetPollOption.byId", sql, &[&option]).await?;
    let Some(row) = row.filter(|row| row.try_get::<_, &str>(0).is_ok_and(|of| of == post)) else {
        return Err(refused(400, "CHAT_POLL_OPTION_INVALID", "Invalid option"));
    };
    let poll = Poll {
        id: row.try_get(3)?,
        multi: row.try_get(1)?,
        closes: row.try_get(4)?,
        closed: row.try_get(5)?,
        correct: row.try_get::<_, Option<String>>(6)?.filter(|id| !id.is_empty()),
        explanation: row.try_get(7)?,
    };
    if ended(poll.closes, poll.closed) {
        return Err(closed());
    }
    if row.try_get(2)? {
        return Err(refused(400, "RANKED_POLL", "This poll takes a ranking"));
    }

    let sql = r#"select id from rmheet_poll_vote where "optionId" = $1 and "userId" = $2"#;
    let existing = ctx.db.one("rmheetPollVote.mine", sql, &[&option, me]).await?;
    let existing: Option<String> = existing.map(|row| row.try_get(0)).transpose()?;

    const ANY: &str = r#"select 1 from rmheet_poll_vote v join rmheet_poll_option o on o.id = v."optionId"
        where v."userId" = $1 and o."pollId" = $2 limit 1"#;
    let is_quiz = poll.correct.is_some();
    // A quiz vote is final, and its author knows the answer.
    if is_quiz {
        if !ctx.db.all("rmheetPollVote.any", ANY, &[me, &poll.id]).await?.is_empty() {
            return Err(answered());
        }
        let author = ctx.db.one("rmheet.author", r#"select "userId" from rmheet where id = $1"#, &[&post]).await?;
        if author.map(|row| row.try_get::<_, String>(0)).transpose()?.as_ref() == Some(me) {
            return Err(refused(403, "OWN_QUIZ", "You cannot answer your own quiz"));
        }
    }
    // Voting needs a readable post; taking a vote back is always allowed.
    if existing.is_none() && !readable(&ctx, post, me).await? {
        return Err(not_found());
    }

    let tx = ctx.db.begin().await?;
    lock_open(&tx, &poll.id).await?;
    if is_quiz && !tx.all("rmheetPollVote.anyLocked", ANY, &[me, &poll.id]).await?.is_empty() {
        return Err(answered());
    }
    if let Some(cast) = &existing {
        let sql = "delete from rmheet_poll_vote where id = $1 returning 1";
        tx.must("rmheetPollVote.delete", sql, &[cast]).await?;
        lower(&tx, option).await?;
    } else {
        if !poll.multi {
            // The vote moves: every one the member has on this poll goes first.
            let sql = r#"select v."optionId" from rmheet_poll_vote v join rmheet_poll_option o on o.id = v."optionId"
                where o."pollId" = $1 and v."userId" = $2"#;
            let prior = tx.all("rmheetPollVote.prior", sql, &[&poll.id, me]).await?;
            let sql = r#"delete from rmheet_poll_vote where "userId" = $2
                and "optionId" in (select id from rmheet_poll_option where "pollId" = $1)"#;
            tx.all("rmheetPollVote.clear", sql, &[&poll.id, me]).await?;
            for row in &prior {
                lower(&tx, row.try_get(0)?).await?;
            }
        }
        let sql = r#"insert into rmheet_poll_vote (id, "optionId", "userId") values ($1, $2, $3)"#;
        tx.all("rmheetPollVote.create", sql, &[&cuid(), &option, me]).await?;
        raise(&tx, option).await?;
    }
    tx.commit().await?;

    let cast = existing.is_none();
    let unreadable = !cast && !readable(&ctx, post, me).await?;
    let sql = r#"select v."optionId" from rmheet_poll_vote v
        where v."optionId" in (select id from rmheet_poll_option where "pollId" = $1) and v."userId" = $2"#;
    let rows = ctx.db.all("rmheetPollVote.ofMember", sql, &[&poll.id, me]).await?;
    let my_votes: Vec<String> = rows.iter().map(|row| row.try_get(0)).collect::<Result<_, _>>()?;
    if unreadable {
        return Reply::json(&Unreadable { success: true, my_votes });
    }
    let rows = ctx.db.all("rmheetPollOption.tallies", TALLIES, &[&poll.id]).await?;
    let options: Vec<Tally> = rows.iter().map(tally).collect::<Result<_, _>>()?;
    let total_votes = options.iter().map(|option| i64::from(option.vote_count)).sum();
    if cast {
        paid(&ctx, me, &poll.id).await;
    }
    // `quizRevealFor` for a voter: the answer once they have one, or once it is over.
    let reveal = is_quiz && (!my_votes.is_empty() || ended(poll.closes, poll.closed));
    Reply::json(&Voted {
        success: true,
        my_votes,
        quiz: is_quiz.then_some(true),
        correct_option_id: poll.correct.filter(|_| reveal),
        explanation: poll.explanation.filter(|why| reveal && !why.is_empty()),
        total_votes,
        options,
    })
}
