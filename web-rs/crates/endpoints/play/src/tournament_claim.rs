//! Taking back a reported result before it is answered (`withdrawClaim`). No coin moves and nobody is told.

use http::{Method, StatusCode};
use serde::Serialize;

use crate::endpoint::{Ctx, Endpoint, endpoint};
use crate::fail::Fail;
use crate::js::At;
use crate::limit::Limit;
use crate::reply::Reply;

pub fn endpoints() -> Vec<Endpoint> {
    vec![endpoint(Method::POST, "/api/tournaments/$id/matches/$matchId/withdraw", withdraw).limit(Limit::new(
        "tournament-withdraw-claim",
        30.0,
        60_000,
    ))]
}

#[derive(Serialize)]
struct Refusal<'a> {
    error: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    refusal: Option<&'a str>,
    code: &'a str,
}

fn refused(status: StatusCode, error: &str, refusal: Option<&str>, code: &str) -> Result<Reply, Fail> {
    Ok(Reply::json(&Refusal { error, refusal, code })?.status(status))
}

#[derive(Serialize)]
struct Done {
    ok: bool,
}

async fn withdraw(ctx: Ctx, (): ()) -> Result<Reply, Fail> {
    let me = &ctx.me()?.id;
    let (id, match_id) = (ctx.param("id"), ctx.param("matchId"));
    let tx = ctx.db.begin().await?;
    let key = format!("tournament-match:{match_id}");
    tx.all("lock.key", "select pg_advisory_xact_lock(hashtext($1::text))::text", &[&key]).await?;
    let sql = r#"select state::text, "entrantAId", "entrantBId", "claimedAt", "disputedAt", "claimedById"
        from tournament_match where id = $1 and "tournamentId" = $2"#;
    let Some(found) = tx.one("tournamentMatch.forClaim", sql, &[&match_id, &id]).await? else {
        let refusal = Some("TOURNAMENT_MATCH_NOT_FOUND");
        return refused(StatusCode::NOT_FOUND, "Match not found", refusal, "NOT_FOUND");
    };
    let sql = "select status::text from tournament where id = $1";
    let Some(tournament) = tx.one("tournament.status", sql, &[&id]).await? else {
        let refusal = Some("TOURNAMENT_NOT_FOUND");
        return refused(StatusCode::NOT_FOUND, "Tournament not found", refusal, "NOT_FOUND");
    };
    let state: &str = found.try_get(0)?;
    if state == "CANCELLED" {
        let error = "This match was cancelled with its tournament";
        return refused(StatusCode::CONFLICT, error, None, "MATCH_CANCELLED");
    }
    if tournament.try_get::<_, &str>(0)? != "LIVE" {
        let refusal = Some("TOURNAMENT_NOT_LIVE");
        return refused(StatusCode::CONFLICT, "Tournament is not live", refusal, "NOT_LIVE");
    }
    let side = |at| found.try_get::<_, Option<&str>>(at).map(|side| side.is_some_and(|side| !side.is_empty()));
    if !matches!(state, "READY" | "LIVE") || !side(1)? || !side(2)? {
        let refusal = Some("TOURNAMENT_MATCH_NOT_READY");
        return refused(StatusCode::CONFLICT, "Match is not ready", refusal, "NOT_READY");
    }
    let claimed: Option<At> = found.try_get(3)?;
    let Some(claimed) = claimed else {
        let refusal = Some("TOURNAMENT_NO_RESULT_TO_WITHDRAW");
        return refused(StatusCode::CONFLICT, "There is no result to withdraw", refusal, "NO_CLAIM");
    };
    if found.try_get::<_, Option<At>>(4)?.is_some() || found.try_get::<_, Option<&str>>(5)? != Some(me.as_str()) {
        let error = "Only the person who reported can withdraw, before it is answered";
        return refused(StatusCode::FORBIDDEN, error, None, "FORBIDDEN");
    }
    let sql = r#"update tournament_match set "claimedWinnerId" = null, "claimedById" = null, "claimedAt" = null,
            "disputedAt" = null, "disputedById" = null, "disputeNote" = null, "updatedAt" = $3
        where id = $1 and "claimedAt" = $2 and "disputedAt" is null returning id"#;
    if tx.all("tournamentMatch.withdrawClaim", sql, &[&match_id, &claimed, &At::now()]).await?.is_empty() {
        let refusal = Some("TOURNAMENT_RESULT_ANSWERED");
        return refused(StatusCode::CONFLICT, "This result was already answered", refusal, "CLAIM_GONE");
    }
    tx.commit().await?;
    Reply::json(&Done { ok: true })
}
