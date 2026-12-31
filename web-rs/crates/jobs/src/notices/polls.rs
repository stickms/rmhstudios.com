//! Votes that have closed: a jam's theme and a poll's result.

use std::collections::{HashMap, HashSet};

use site_api::fail::Fail;
use site_api::js::{self, Json};
use site_api::notify::{Notice, Preview};

use super::fanouts::texts;
use super::{system, tell};
use crate::Ctx;

/// `resolveDueThemes` (`lib/competitive/jam-themes.server.ts`).
pub async fn jam_themes(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let due = db
        .all(
            "jobs.jamsDue",
            r#"select id, slug, title, theme from game_jam
               where "themeVoting" and "themeResolvedAt" is null and "startsAt" <= $1 order by "startsAt" asc limit 25"#,
            &[&now],
        )
        .await?;
    for row in due {
        let (id, slug, title): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        // `winnerOf`: the most marks of members not banned, the earlier candidate on a tie.
        let winner = db
            .one(
                "jobs.jamWinner",
                r#"select c.text from game_jam_theme_candidate c where c."jamId" = $1
                   order by (select count(*) from game_jam_theme_vote v join "user" u on u.id = v."userId"
                     where v."jamId" = $1 and v."candidateId" = c.id
                       and (u."bannedUntil" is null or u."bannedUntil" <= $2)) desc, c.position asc limit 1"#,
                &[&id, &now],
            )
            .await?;
        let theme: String = match winner {
            Some(winner) => winner.try_get(0)?,
            None => row.try_get(3)?,
        };
        let claimed = db
            .all(
                "jobs.jamClaim",
                r#"update game_jam set theme = $2, "themeResolvedAt" = $3
                   where id = $1 and "themeResolvedAt" is null returning 1"#,
                &[&id, &theme, &now],
            )
            .await?;
        if claimed.is_empty() {
            continue;
        }
        // The claim is made: a failure to tell does not fail the job.
        let told = async {
            let mut after: Option<String> = None;
            let link = format!("/jams/{slug}");
            loop {
                let voters = texts(
                    ctx,
                    "jobs.jamVoters",
                    r#"select distinct v."userId" from game_jam_theme_vote v join "user" u on u.id = v."userId"
                       where v."jamId" = $1 and (u."bannedUntil" is null or u."bannedUntil" <= $2)
                         and ($3::text is null or v."userId" > $3) order by v."userId" asc limit 200"#,
                    &[&id, &now, &after],
                )
                .await?;
                for user in &voters {
                    let preview = Preview::key(
                        "jam-theme-revealed",
                        vec![("jam", title.as_str().into()), ("theme", theme.as_str().into())],
                    );
                    tell(ctx, &system(user, ("jam_theme", &id), preview, &link)).await?;
                }
                if voters.len() < 200 {
                    return Ok::<(), Fail>(());
                }
                after = voters.last().cloned();
            }
        };
        if let Err(error) = told.await {
            eprintln!("[jams] voters not told: {error:?}");
        }
    }
    Ok(())
}

/// The first choices among those still in, and how many ballots had one.
fn tallied<'a>(ballots: &[Vec<String>], remaining: &[&'a str]) -> (Vec<(&'a str, usize)>, usize) {
    let mut tally: Vec<(&str, usize)> = remaining.iter().map(|option| (*option, 0)).collect();
    let mut counted = 0;
    for ballot in ballots {
        let Some(top) = ballot.iter().find(|choice| remaining.contains(&choice.as_str())) else { continue };
        if let Some(entry) = tally.iter_mut().find(|(option, _)| option == top) {
            entry.1 += 1;
            counted += 1;
        }
    }
    (tally, counted)
}

/// `instantRunoff` (`lib/feed/poll-count.ts`) over each member's ranking, as `computeRankedResult` stores it. Answers
/// the winner and the JSON of `resultJson`.
fn count(ballots: &[Vec<String>], options: &[String]) -> (Option<String>, Json) {
    let mut remaining: Vec<&str> = options.iter().map(String::as_str).collect();
    let mut rounds: Vec<Json> = Vec::new();
    let round = |tally: &[(&str, usize)], out: Option<&str>| {
        let tally = tally.iter().map(|(option, n)| ((*option).to_owned(), Json::Number(*n as f64))).collect();
        let out = out.map_or(Json::Null, |out| Json::String(out.to_owned()));
        Json::Object(vec![("tally".to_owned(), Json::Object(tally)), ("eliminatedOptionId".to_owned(), out)])
    };
    let result = |winner: Option<&str>, rounds: Vec<Json>, exhausted: usize, by_elimination: bool| {
        let winner = winner.map(str::to_owned);
        let json = Json::Object(vec![
            ("winnerOptionId".to_owned(), winner.clone().map_or(Json::Null, Json::String)),
            ("rounds".to_owned(), Json::Array(rounds)),
            ("exhausted".to_owned(), Json::Number(exhausted as f64)),
            ("ballots".to_owned(), Json::Number(ballots.len() as f64)),
            ("byElimination".to_owned(), Json::Bool(by_elimination)),
        ]);
        (winner, json)
    };
    if options.is_empty() {
        return result(None, rounds, ballots.len(), false);
    }
    while remaining.len() > 1 {
        let (tally, counted) = tallied(ballots, &remaining);
        if counted == 0 {
            rounds.push(round(&tally, None));
            return result(None, rounds, ballots.len(), false);
        }
        let leader = tally.iter().copied().reduce(|best, next| if next.1 > best.1 { next } else { best });
        if let Some((leader, _)) = leader.filter(|(_, n)| n * 2 > counted) {
            rounds.push(round(&tally, None));
            let by_elimination = rounds.len() > 1;
            return result(Some(leader), rounds, ballots.len() - counted, by_elimination);
        }
        // The fewest first choices, then the fewest mentions, then the lower id.
        let mentions = |option: &str| ballots.iter().flatten().filter(|choice| *choice == option).count();
        let Some((loser, _)) = tally.iter().copied().min_by_key(|(option, n)| (*n, mentions(option), *option)) else {
            break;
        };
        rounds.push(round(&tally, Some(loser)));
        remaining.retain(|option| *option != loser);
    }
    let (tally, counted) = tallied(ballots, &remaining);
    rounds.push(round(&tally, None));
    let by_elimination = rounds.len() > 1;
    result(remaining.first().copied(), rounds, ballots.len() - counted, by_elimination)
}

/// `parseStoredResult`: the winner of a result already stored, or None for what is not one.
fn stored(json: Option<&Json>) -> Option<Option<String>> {
    let json = json?;
    json.get("rounds")?.as_array()?;
    json.get("ballots")?.as_f64()?;
    json.get("exhausted")?.as_f64()?;
    let winner = json.get("winnerOptionId")?;
    if winner.is_null() { Some(None) } else { winner.as_str().map(|winner| Some(winner.to_owned())) }
}

/// `computeAndStoreResult`: counted once, inside the end claim.
async fn ranked_winner(ctx: &Ctx, poll: &str) -> Result<Option<String>, Fail> {
    let read = r#"select "resultJson" from rmheet_poll where id = $1"#;
    let row = ctx.db.one("jobs.pollResult", read, &[&poll]).await?;
    let before: Option<Json> = row.map(|row| row.try_get(0)).transpose()?.flatten();
    if let Some(winner) = stored(before.as_ref()) {
        return Ok(winner);
    }
    let options =
        texts(ctx, "jobs.pollOptionIds", r#"select id from rmheet_poll_option where "pollId" = $1"#, &[&poll]).await?;
    let votes = ctx
        .db
        .all(
            "jobs.pollRanks",
            r#"select v."userId", v."optionId" from rmheet_poll_vote v
                 join rmheet_poll_option o on o.id = v."optionId"
               where o."pollId" = $1 order by coalesce(v.rank, 1)"#,
            &[&poll],
        )
        .await?;
    let mut ballots: HashMap<String, Vec<String>> = HashMap::new();
    for vote in votes {
        ballots.entry(vote.try_get(0)?).or_default().push(vote.try_get(1)?);
    }
    let (winner, json) = count(&ballots.into_values().collect::<Vec<_>>(), &options);
    let won = ctx
        .db
        .all(
            "jobs.pollStore",
            r#"update rmheet_poll set "resultJson" = $2 where id = $1 and "resultJson" is null returning 1"#,
            &[&poll, &json],
        )
        .await?;
    if !won.is_empty() {
        return Ok(winner);
    }
    let again = ctx.db.one("jobs.pollResult", read, &[&poll]).await?;
    let again: Option<Json> = again.map(|row| row.try_get(0)).transpose()?.flatten();
    Ok(stored(again.as_ref()).unwrap_or(winner))
}

/// `Intl.ListFormat('en', { type: 'conjunction' })`.
fn list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// `authorNotice`.
fn author_notice<'a>(options: &[(String, String, i32)]) -> Preview<'a> {
    let total: i64 = options.iter().map(|(_, _, n)| i64::from(*n)).sum();
    let top = options.iter().map(|(_, _, n)| *n).max().unwrap_or(0).max(0);
    let winners: Vec<String> = options
        .iter()
        .filter(|(_, _, n)| top > 0 && *n == top)
        .map(|(_, text, _)| if js::len(text) > 60 { format!("{}…", js::head(text, 59)) } else { text.clone() })
        .collect();
    if winners.is_empty() {
        return Preview::key("poll-ended-no-votes", Vec::new());
    }
    let percent = if total > 0 { (f64::from(top) / total as f64 * 100.0 + 0.5).floor() as i64 } else { 0 };
    let key = if winners.len() == 1 { "poll-ended-won" } else { "poll-ended-tie" };
    Preview::key(key, vec![("names", list(&winners).into()), ("percent", percent.into())])
}

/// `runPollEndNotices` and `announce` (`lib/feed/poll-lifecycle.server.ts`).
pub async fn poll_ended(ctx: &Ctx) -> Result<(), Fail> {
    let (db, now) = (&ctx.db, ctx.now);
    let ended = r#""endNotifiedAt" is null and ("closedAt" <= $1 or ("closedAt" is null and "closesAt" <= $1))"#;
    let due = texts(
        ctx,
        "jobs.pollsDue",
        &format!(r#"select id from rmheet_poll where {ended} order by "createdAt" asc limit 200"#),
        &[&now],
    )
    .await?;
    for poll in due {
        let claimed = db
            .all(
                "jobs.pollClaim",
                &format!(r#"update rmheet_poll set "endNotifiedAt" = $1 where id = $2 and {ended} returning 1"#),
                &[&now, &poll],
            )
            .await?;
        if !claimed.is_empty() {
            announce(ctx, &poll).await?;
        }
    }
    Ok(())
}

async fn announce(ctx: &Ctx, poll: &str) -> Result<(), Fail> {
    let row = ctx
        .db
        .one(
            "jobs.pollPost",
            r#"select p.ranked, m.id, m."userId", m."deletedAt" is not null, coalesce(u.handle, m."userId")
               from rmheet_poll p join rmheet m on m.id = p."rmheetId" join "user" u on u.id = m."userId"
               where p.id = $1"#,
            &[&poll],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    let ranked: bool = row.try_get(0)?;
    let winner = if ranked { ranked_winner(ctx, poll).await? } else { None };
    if row.try_get::<_, bool>(3)? {
        return Ok(());
    }
    let (post, author, handle): (String, String, String) = (row.try_get(1)?, row.try_get(2)?, row.try_get(4)?);
    let options = ctx
        .db
        .all(
            "jobs.pollOptions",
            r#"select id, text, "voteCount" from rmheet_poll_option where "pollId" = $1 order by position asc"#,
            &[&poll],
        )
        .await?;
    let options: Vec<(String, String, i32)> = options
        .iter()
        .map(|row| Ok((row.try_get(0)?, row.try_get(1)?, row.try_get(2)?)))
        .collect::<Result<_, Fail>>()?;
    let winner = winner.and_then(|id| options.iter().find(|o| o.0 == id).map(|o| o.1.clone()));
    // An empty winner's text reads as none, as in JavaScript.
    let winner = winner.filter(|text| !text.is_empty());
    let link = format!("/u/{handle}/post/{post}");
    let group = format!("poll-ended:{poll}");
    let mine = match (ranked, winner.as_deref()) {
        (false, _) => author_notice(&options),
        (true, Some(winner)) => Preview::key("poll-ranked-ended", vec![("winner", winner.into())]),
        (true, None) => Preview::key("poll-ranked-ended-no-votes", Vec::new()),
    };
    let notice = system(&author, ("poll_result", poll), mine, &link);
    tell(ctx, &Notice { group_key: Some(&group), ..notice }).await?;

    let total: i64 = options.iter().map(|(_, _, n)| i64::from(*n)).sum();
    if total > 2000 {
        return Ok(());
    }
    let mut after = String::new();
    loop {
        let ids = texts(
            ctx,
            "jobs.pollVoters",
            r#"select distinct v."userId" from rmheet_poll_vote v join rmheet_poll_option o on o.id = v."optionId"
               where o."pollId" = $1 and v."userId" > $2 and v."userId" <> $3 order by v."userId" asc limit 500"#,
            &[&poll, &after, &author],
        )
        .await?;
        let Some(last) = ids.last().cloned() else { break };
        let withheld: HashSet<String> = texts(
            ctx,
            "jobs.pollWithheld",
            r#"select case when "blockerId" = $1 then "blockedId" else "blockerId" end from user_block
               where ("blockerId" = $1 and "blockedId" = any($2)) or ("blockedId" = $1 and "blockerId" = any($2))
               union select "muterId" from user_mute where "mutedId" = $1 and "muterId" = any($2)
                 and ("expiresAt" is null or "expiresAt" > $3)"#,
            &[&author, &ids, &ctx.now],
        )
        .await?
        .into_iter()
        .collect();
        for user in ids.iter().filter(|id| !withheld.contains(*id)) {
            let preview = match (ranked, winner.as_deref()) {
                (false, _) => Preview::key("poll-voter-ended", Vec::new()),
                (true, Some(winner)) => Preview::key("poll-ranked-voter-ended-winner", vec![("winner", winner.into())]),
                (true, None) => Preview::key("poll-ranked-voter-ended", Vec::new()),
            };
            let notice = system(user, ("poll_result", poll), preview, &link);
            tell(ctx, &Notice { group_key: Some(&group), ..notice }).await?;
        }
        if ids.len() < 500 {
            break;
        }
        after = last;
    }
    Ok(())
}
