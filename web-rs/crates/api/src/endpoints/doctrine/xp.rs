//! `awardXp` and `updateStreak` (`engine/reputation.ts`): the statements Node runs, in its order.

use crate::App;
use crate::cache::Keep;
use crate::fail::Fail;
use crate::id::cuid;
use crate::js::{At, DAY, Json};

/// `XP_ACTIONS`. A streak's bonus is by its length.
pub fn worth(action: &str, streak: i64) -> i64 {
    match action {
        "PUZZLE_SOLVE" => 10,
        "PUZZLE_SOLVE_STREAK_BONUS" => (streak as f64 * 2.5).floor() as i64,
        "PUZZLE_TOP_10_PERCENT" => 25,
        "PUZZLE_FIRST_SOLVE" => 50,
        "PUZZLE_REPLAY_SOLVE" => 3,
        "SAFEHOUSE_POST_REACTION" => 2,
        "SAFEHOUSE_COMMENT" => 5,
        "DISCLOSURE_EARLY_VIEW" => 10,
        "RECRUIT_SIGNUP" => 50,
        "RECRUIT_CONVERT_TO_PAID" => 200,
        "INCIDENT_FIRST_REPORT" => 30,
        "INCIDENT_REACTION" => 1,
        "SAHUR_PARTICIPATION" => 15,
        "SAHUR_CHALLENGE_COMPLETE" => 40,
        "NIGHTFALL_ACHIEVEMENT" => 20,
        "STOA_SPACE_CREATED" => 15,
        _ => 0,
    }
}

/// The reputation row and its line in the ledger. `metadata` is kept in the order given.
pub async fn award(app: &App, user: &str, action: &str, metadata: Vec<(&str, Json)>) -> Result<(), Fail> {
    let streak = metadata.iter().find(|(name, _)| *name == "streak").and_then(|(_, value)| value.as_f64());
    let delta = worth(action, streak.unwrap_or(0.0) as i64);
    if delta == 0 {
        return Ok(());
    }
    let delta = i32::try_from(delta).map_err(|_| Fail::broke("more XP than a row holds"))?;
    let upsert = r#"insert into doctrine_reputation (id, "userId", "totalXp", "lastActiveAt") values ($1, $2, $3, $4)
        on conflict ("userId") do update set
            "totalXp" = doctrine_reputation."totalXp" + excluded."totalXp", "lastActiveAt" = excluded."lastActiveAt"
        returning id"#;
    let (id, now) = (cuid(), At::now());
    let row = app.db.one("doctrineReputation.award", upsert, &[&id, &user, &delta, &now]).await?;
    let reputation: String = row.ok_or_else(|| Fail::broke("no reputation row"))?.try_get(0)?;
    let ledger = r#"insert into doctrine_reputation_ledger
        (id, "reputationId", action, "xpDelta", reason, metadata, "createdAt") values ($1, $2, $3, $4, $5, $6, $7)"#;
    let metadata = Json::Object(metadata.into_iter().map(|(name, value)| (name.to_owned(), value)).collect());
    let (id, reason, now) = (cuid(), format!("{action} +{delta}XP"), At::now());
    app.db
        .all("doctrineReputationLedger.create", ledger, &[&id, &reputation, &action, &delta, &reason, &metadata, &now])
        .await?;
    app.cache.drop_key(&format!("doctrine:rep:{user}")).await;
    app.cache.drop_prefix("doctrine:leaderboard").await;
    Ok(())
}

/// Consecutive puzzle days, read from the last correct solve before this one. The streak, and whether this solve moved
/// it, so that the bonus is paid once a day.
pub async fn streak(app: &App, user: &str, puzzle: At, submission: &str) -> Result<(i64, bool), Fail> {
    let rep = r#"select "currentStreak", "longestStreak" from doctrine_reputation where "userId" = $1"#;
    let before = r#"select p.date from doctrine_puzzle_submission s join doctrine_puzzle p on p.id = s."puzzleId"
        where s."userId" = $1 and s.correct and s.id <> $2 order by p.date desc limit 1"#;
    let args: [&dyn crate::db::Arg; 2] = [&user, &submission];
    let (rep, before) = tokio::try_join!(
        app.db.one("doctrineReputation.streak", rep, &args[..1]),
        app.db.one("doctrinePuzzleSubmission.previous", before, &args),
    )?;
    let Some(rep) = rep else { return Ok((0, false)) };
    let (current, longest): (i32, i32) = (rep.try_get(0)?, rep.try_get(1)?);
    let today = puzzle.0.div_euclid(DAY);
    let last = before.map(|row| row.try_get::<_, At>(0)).transpose()?.map(|at| at.0.div_euclid(DAY));
    if last.is_some_and(|last| last >= today) {
        return Ok((i64::from(current.max(1)), false));
    }
    let new = if last == Some(today - 1) { current.saturating_add(1) } else { 1 };
    let longest = longest.max(new);
    let update = r#"update doctrine_reputation set "currentStreak" = $2, "longestStreak" = $3, "lastActiveAt" = $4
        where "userId" = $1"#;
    let now = At::now();
    app.db.all("doctrineReputation.setStreak", update, &[&user, &new, &longest, &now]).await?;
    app.cache.drop_key(&format!("doctrine:rep:{user}")).await;
    Ok((i64::from(new), true))
}

/// A minute or half of one in this process alone, as Node's `l2: false`.
pub const fn here(ms: u64) -> Keep {
    Keep::ms(ms).here()
}
