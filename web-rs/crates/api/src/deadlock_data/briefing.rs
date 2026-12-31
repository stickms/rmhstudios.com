//! The daily briefing (`briefing.server.ts`, `briefing-format.ts`): the model sees only figures computed here.

use std::time::Duration;

use serde::Serialize;

use super::assets::{Assets, assets, show};
use super::object;
use super::stats::{self, Days, Mode, ModeInputs, SECONDS_A_DAY, Weights};
use super::store::{self, Line};
use crate::App;
use crate::ai::{self, Call};
use crate::fail::Fail;
use crate::js::{self, At, Json};

/// The newest briefings.
pub async fn recent(app: &App, limit: i64) -> Result<Vec<Json>, Fail> {
    let sql = r#"select day, body, "updatedAt" from deadlock_briefing order by day desc limit $1"#;
    let rows = app.db.all("deadlockBriefing.recent", sql, &[&limit]).await?;
    rows.iter()
        .map(|r| {
            let day: At = r.try_get(0)?;
            let updated: At = r.try_get(2)?;
            Ok(object([
                ("day", Json::String(Days::key(day.0.div_euclid(js::DAY)))),
                ("body", Json::String(r.try_get(1)?)),
                ("updatedAt", Json::Number(updated.0 as f64)),
            ]))
        })
        .collect()
}

#[derive(Serialize)]
struct Brawl {
    games: f64,
    wins: f64,
    losses: f64,
    kills: f64,
    deaths: f64,
    assists: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MemberFacts {
    name: String,
    matches: f64,
    wins: f64,
    losses: f64,
    kills: f64,
    deaths: f64,
    assists: f64,
    kda: f64,
    souls_per_min: f64,
    heroes: Vec<String>,
    best_game: Option<String>,
    worst_game: Option<String>,
    rank_after: Option<String>,
    rank_points: f64,
    mvps: f64,
    impact: f64,
    street_brawl: Option<Brawl>,
}

#[derive(Serialize)]
struct PartyGame {
    players: Vec<String>,
    won: bool,
    heroes: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    day: String,
    last_match_at: f64,
    matches: usize,
    wins: f64,
    losses: f64,
    members: Vec<MemberFacts>,
    street_brawl_games: usize,
    party_games: Vec<PartyGame>,
    standouts: Json,
}

fn kda(m: &Line) -> f64 {
    (m.kills + m.assists) / m.deaths.max(1.0)
}

const LED: &str = "led the day by impact (kills, assists, deaths, souls, damage, healing, objectives and wins together; \
ranked games count most, Street Brawl least)";

/// The member who has the most of a figure among those with `min` matches, the first of equals.
type Figure = fn(&MemberFacts) -> f64;

fn top(members: &[MemberFacts], min: f64, pick: Figure) -> Option<&MemberFacts> {
    let mut eligible: Vec<&MemberFacts> = members.iter().filter(|f| f.matches >= min).collect();
    eligible.sort_by(|a, b| pick(b).total_cmp(&pick(a)));
    eligible.first().copied()
}

fn build_facts(
    day: &str,
    lines: &[&Line],
    names: &[(i64, String)],
    assets: &Assets,
    weights: Weights,
) -> Option<Facts> {
    let today: Vec<&Line> = lines.iter().copied().filter(|m| stats::is_matchmade(m)).collect();
    let brawl: Vec<&Line> = lines.iter().copied().filter(|m| stats::impact_mode(m) == Some(Mode::Brawl)).collect();
    if today.is_empty() && brawl.is_empty() {
        return None;
    }
    let mut members = Vec::new();
    let mut inputs = Vec::new();
    for (account, name) in names {
        let of = |m: &&Line| m.account_id == Some(*account as f64);
        let mut mine: Vec<&Line> = today.iter().copied().filter(of).collect();
        mine.sort_by(|a, b| a.started_at.total_cmp(&b.started_at));
        let my_brawl: Vec<&Line> = brawl.iter().copied().filter(of).collect();
        if mine.is_empty() && my_brawl.is_empty() {
            continue;
        }
        let s = stats::summarize(&mine);
        let b = (!my_brawl.is_empty()).then(|| stats::summarize(&my_brawl));
        let mut best = mine.clone();
        best.sort_by(|x, y| kda(y).total_cmp(&kda(x)));
        let mut worst = mine.clone();
        worst.sort_by(|x, y| kda(x).total_cmp(&kda(y)));
        let describe = |m: &&Line| {
            format!(
                "{} {}/{}/{}, {}",
                assets.hero_name(m.hero_id),
                show(m.kills),
                show(m.deaths),
                show(m.assists),
                if m.won { "won" } else { "lost" }
            )
        };
        let ranked = mine.iter().rev().find_map(|m| m.rank_badge.filter(|b| *b != 0.0));
        let mut heroes: Vec<String> = Vec::new();
        for m in &mine {
            let hero = assets.hero_name(m.hero_id);
            if !heroes.contains(&hero) {
                heroes.push(hero);
            }
        }
        members.push(MemberFacts {
            name: name.clone(),
            matches: s.matches,
            wins: s.wins,
            losses: s.losses,
            kills: s.kills,
            deaths: s.deaths,
            assists: s.assists,
            kda: stats::round(s.kda * 100.0) / 100.0,
            souls_per_min: stats::round(s.souls_per_min),
            heroes,
            best_game: best.first().map(describe),
            worst_game: worst.first().filter(|_| mine.len() > 1).map(describe),
            rank_after: ranked.and_then(|badge| assets.rank_name(badge)),
            rank_points: s.rank_delta,
            mvps: s.mvps,
            impact: 50.0,
            street_brawl: b.map(|b| Brawl {
                games: b.matches,
                wins: b.wins,
                losses: b.losses,
                kills: b.kills,
                deaths: b.deaths,
                assists: b.assists,
            }),
        });
        let by_mode = stats::MODES.into_iter().filter_map(|mode| {
            let from = if mode == Mode::Brawl { &my_brawl } else { &mine };
            let of_mode: Vec<&Line> = from.iter().copied().filter(|m| stats::impact_mode(m) == Some(mode)).collect();
            (!of_mode.is_empty()).then(|| (mode, stats::impact_input(&stats::summarize(&of_mode))))
        });
        inputs.push(ModeInputs(by_mode.collect()));
    }
    let impact = stats::mode_impact(&inputs, weights);
    for &(at, rating) in &impact {
        members[at].impact = rating;
    }

    // Games two or more members played on the same side.
    let mut by_match: Vec<(f64, Vec<&Line>)> = Vec::new();
    for &m in &today {
        match by_match.iter_mut().find(|g| g.0 == m.match_id) {
            Some(group) => group.1.push(m),
            None => by_match.push((m.match_id, vec![m])),
        }
    }
    let name_of = |m: &Line| {
        let id = m.account_id.unwrap_or_default();
        names.iter().find(|n| n.0 as f64 == id).map_or_else(|| show(id), |n| n.1.clone())
    };
    let mut party_games = Vec::new();
    for (_, group) in &by_match {
        let mut sides: Vec<(f64, Vec<&Line>)> = Vec::new();
        for &m in group {
            match sides.iter_mut().find(|s| s.0 == m.team) {
                Some(side) => side.1.push(m),
                None => sides.push((m.team, vec![m])),
            }
        }
        for (_, side) in sides.iter().filter(|s| s.1.len() >= 2) {
            party_games.push(PartyGame {
                players: side.iter().map(|m| name_of(m)).collect(),
                won: side[0].won,
                heroes: side.iter().map(|m| assets.hero_name(m.hero_id)).collect(),
            });
        }
    }

    let mut standouts: Vec<(String, Json)> = Vec::new();
    let mut say = |label: &str, what: String| standouts.push((label.to_owned(), Json::String(what)));
    if impact.len() > 1 {
        say(LED, format!("{} (impact {})", members[impact[0].0].name, show(impact[0].1)));
    }
    let figures: [(&str, f64, Figure); 6] = [
        ("most kills", 1.0, |f| f.kills),
        ("most deaths", 1.0, |f| f.deaths),
        ("most assists", 1.0, |f| f.assists),
        ("best KDA, 2+ games", 2.0, |f| f.kda),
        ("most games", 1.0, |f| f.matches),
        ("most souls per minute", 1.0, |f| f.souls_per_min),
    ];
    for (label, min, pick) in figures {
        if let Some(f) = top(&members, min, pick) {
            say(label, format!("{} ({})", f.name, show(pick(f))));
        }
    }
    if members.len() > 1
        && let Some(f) = members.iter().min_by(|a, b| a.kda.total_cmp(&b.kda))
    {
        say("lowest KDA", format!("{} ({})", f.name, show(f.kda)));
    }

    let brawls: std::collections::HashSet<u64> = brawl.iter().map(|m| m.match_id.to_bits()).collect();
    Some(Facts {
        day: day.to_owned(),
        last_match_at: today.iter().chain(&brawl).fold(f64::NEG_INFINITY, |most, m| most.max(m.started_at)),
        matches: by_match.len(),
        wins: members.iter().map(|f| f.wins).sum(),
        losses: members.iter().map(|f| f.losses).sum(),
        members,
        street_brawl_games: brawls.len(),
        party_games,
        standouts: Json::Object(standouts),
    })
}

const SYSTEM: &str = "You are the RMH PMC Department of Propaganda. You write the daily Deadlock briefing on the RMH \
Stack, a group of friends who play Valve’s game Deadlock together, in the house style of the RMH PMC blog: a Pete \
Hegseth press briefing turned up to eleven. Fired-up, unapologetic, absolutely certain. Short declarative sentences. \
Fragments for effect (\"Not wounded. Not arrested. Killed.\" becomes \"Not traded. Not split. Taken.\"). Deadpan \
escalation: state the absurd as policy. The players are \"warriors\" or \"warfighters\"; the enemy team is \"the \
enemy\" or \"the opposition\". Stock lines to use, at most two or three a briefing: \"maximum lethality, not tepid \
legality\", \"the warrior ethos\", \"no committees\", \"no apologies\", \"we do not do listening sessions\", \
\"accountability\", \"the standard\", \"this is the only accurate account of today\". A loss is never a loss in the \
record: it is \"a lesson\", \"a learning environment for the enemy\" or \"under review for its wording, not its \
spirit\". Deaths are owned, loudly, then reframed as commitment. A bad game gets tough love (\"Nine deaths is not the \
standard.\"); a great one gets lavish, absurd praise. The blog’s favourite move is a list that starts \"Here is what \
we know about them\" and justifies something ridiculous with four short bullet points; use it once, about the enemy \
team or a feed. Format, exactly: start with the line \"## The bottom line\", then 3 to 5 lines starting with \"- \" \
(one short claim each, the record first). Then 2 or 3 sections, each a line starting with \"## \" and a short title \
(for example \"## The record\", \"## On the deaths\", \"## What happens now\", \"## To the warriors\"), each followed \
by one or two short paragraphs or a \"- \" list. End with a one-line sign-off paragraph. Separate blocks with a blank \
line. No other markdown: no bold, no italics, no numbered lists, no emoji, no title line, no date line. Rules: use \
ONLY the figures in the facts JSON; never invent a number, hero, player, match or event. Refer to players by the names \
given. Keep every word about these games: no real-world politics, policy, news, wars, weapons, or real people other \
than the players, and never claim to be or quote any real person. No slurs, nothing hateful, nothing about real \
violence, PG-13 at most. 220 to 380 words. The figures are 6v6 games; \"streetBrawl\" is the short 4v4 Street Brawl \
mode, counted apart: a side show worth a line at most, never mixed into the 6v6 record.";

/// Headings and list lines are kept; anything else a model adds is flattened.
fn clean(text: &str) -> String {
    let lines = text.replace('\r', "");
    let lines = lines.split('\n').map(|line| {
        let l = line.replace("**", "").replace("__", "");
        let l = l.trim_end_matches(js::is_space);
        let hashes = l.len() - l.trim_start_matches('#').len();
        let spaced = |rest: &str| rest.starts_with(js::is_space);
        if (1..=6).contains(&hashes) && spaced(&l[hashes..]) {
            return format!("## {}", js::trim(&l[hashes..]));
        }
        let at = l.trim_start_matches(js::is_space);
        let digits = at.len() - at.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let rest = at
            .strip_prefix(['-', '*', '•'])
            .or_else(|| (digits > 0).then(|| at[digits..].strip_prefix(['.', ')'])).flatten());
        match rest {
            Some(rest) if spaced(rest) => format!("- {}", js::trim(rest)),
            _ => js::trim(l).to_owned(),
        }
    });
    let mut joined = lines.collect::<Vec<_>>().join("\n");
    while joined.contains("\n\n\n") {
        joined = joined.replace("\n\n\n", "\n\n");
    }
    js::head(js::trim(&joined), 4000).to_owned()
}

/// Writes, or rewrites, today's briefing. Nothing is written when there is nothing to write about.
pub async fn write_today(app: &App) -> Result<(), Fail> {
    let now = At::now().0.div_euclid(1000) as f64;
    let sql = r#"select m."accountId"::int8, m."displayName", p."personaName"
        from deadlock_stack_member m join deadlock_player p on p."accountId" = m."accountId""#;
    let rows = app.db.all("deadlockStackMember.names", sql, &[]).await?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut names = Vec::new();
    for r in rows {
        let id: i64 = r.try_get(0)?;
        let name: Option<String> = r.try_get::<_, Option<String>>(1)?.or(r.try_get(2)?);
        names.push((id, name.unwrap_or_else(|| format!("Player {id}"))));
    }
    let ids: Vec<i64> = names.iter().map(|n| n.0).collect();
    // Two days back covers any day in the window whatever the offset.
    let all = store::load_lines(app, &ids, Some(now - 3.0 * SECONDS_A_DAY)).await?;
    let days = Days::of(app, now, all.iter().map(|l| l.started_at)).await?;
    let day = Days::key(days.today);
    let lines: Vec<&Line> = all.iter().filter(|m| days.day(m.started_at) == days.today).collect();
    let (assets, weights) = (assets(app).await, store::impact_weights(app).await?);
    let Some(facts) = build_facts(&day, &lines, &names, &assets, weights) else { return Ok(()) };
    let json = String::from_utf8_lossy(&js::stringify(&facts)?).into_owned();
    let call = Call::new(SYSTEM.to_owned(), format!("Facts for {day}:\n{json}"), 900, 0.95);
    let body = clean(&ai::complete(app, Call { timeout: Duration::from_secs(20), ..call }).await?);
    if body.is_empty() {
        return Ok(());
    }
    let stored = Json::parse(json.as_bytes()).unwrap_or_default();
    let sql = r#"insert into deadlock_briefing (day, body, facts, "updatedAt") values ($1::text::date, $2, $3::jsonb, $4)
        on conflict (day) do update set body = $2, facts = $3::jsonb, "updatedAt" = $4"#;
    app.db.all("deadlockBriefing.save", sql, &[&day, &body, &stored, &At::now()]).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reply_is_flattened_to_heads_lists_and_paragraphs() {
        assert_eq!(clean("### A\n\n\n\n1. **one**\n* two\nend  "), "## A\n\n- one\n- two\nend");
    }
}
