//! `lights-out.recap` (`lib/lights-out/recap.server.ts` and `recap-embed.ts`): a channel whose recap is due gets the
//! day's players as an embed. The schedule is cleared before the post, and put back when the post may work later.

use std::time::Duration;

use serde::Serialize;
use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::{self, At};
use site_api::outbound;

use super::puzzle;

#[derive(Serialize)]
struct Url<'a> {
    url: &'a str,
}

#[derive(Serialize)]
struct Footer {
    text: &'static str,
}

#[derive(Serialize)]
struct Embed<'a> {
    title: &'static str,
    description: String,
    color: u32,
    image: Url<'a>,
    footer: Footer,
    timestamp: At,
}

#[derive(Serialize)]
struct Message<'a> {
    embeds: [Embed<'a>; 1],
}

struct Player {
    name: String,
    status: String,
    moves: Option<i32>,
    emoji: Option<String>,
    label: Option<String>,
}

fn set(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn description(players: &[Player], date: &str, app: Option<&str>) -> String {
    let (label, optimal) = puzzle::meta(date);
    let mut header = format!("**{date}** · {label}");
    if let Some(optimal) = optimal {
        header.push_str(&format!(" · Optimal: {optimal} moves"));
    }
    let count = players.len();
    let attempted = format!("**{count}** player{} attempted yesterday’s puzzle:", plural(count));
    let mut lines = vec![header, attempted];
    for (i, player) in players.iter().filter(|player| player.status == "completed").enumerate() {
        let medal = ["\u{1F947}", "\u{1F948}", "\u{1F949}"].get(i).copied().unwrap_or("▪️");
        let emoji = player.emoji.as_deref().filter(|emoji| !emoji.is_empty()).unwrap_or("\u{1F4A1}");
        let moves = player.moves.unwrap_or(0);
        let plural = if moves == 1 { "" } else { "s" };
        let mut line = format!("{medal} **{}** — {emoji} {moves} move{plural}", player.name);
        if let Some(label) = player.label.as_deref().filter(|label| !label.is_empty()) {
            line.push_str(&format!(" ({label})"));
        }
        lines.push(line);
    }
    let playing = players.iter().filter(|player| player.status == "playing").count();
    if playing > 0 {
        lines.push(format!("\u{1F3F3}️ {playing} player{} did not finish", plural(playing)));
    }
    if let Some(app) = app {
        lines.push(format!("[▶️ Play today’s puzzle](https://discord.com/activities/{app})"));
    }
    lines.join("\n")
}

/// Discord's answer, 0 where posting is off.
async fn post(channel: &str, body: Vec<u8>) -> Result<u16, Fail> {
    let Some(token) = set("DISCORD_ACTIVITY_BOT_TOKEN") else { return Ok(0) };
    let base = "https://discord.com/api/v10".to_owned();
    // A fake Discord on this machine, in a debug build alone.
    #[cfg(debug_assertions)]
    let base = set("WEB_RS_DISCORD_FAKE").filter(|url| url.starts_with("http://127.0.0.1:")).unwrap_or(base);
    let url = format!("{base}/channels/{}/messages", js::encode_component(channel));
    outbound::post_json(&url, &format!("Bot {token}"), body, Duration::from_secs(15)).await
}

pub async fn run(db: &Db, now: At) -> Result<(), Fail> {
    let sql = r#"select id, "guildId", "channelId", "recapDateKey" from discord_activity_channel
                 where activity = 'lights-out' and "recapDueAt" is not null and "recapDueAt" <= $1
                   and "recapDateKey" is not null order by id"#;
    let app = set("VITE_DISCORD_ACTIVITY_CLIENT_ID").or_else(|| set("DISCORD_ACTIVITY_CLIENT_ID"));
    let site = set("SITE_URL").or_else(|| set("VITE_BETTER_AUTH_URL"));
    let site = site.as_deref().unwrap_or("https://rmhstudios.com").trim_end_matches('/');
    for row in &db.all("discordActivityChannel.due", sql, &[&now]).await? {
        let (id, guild): (String, String) = (row.try_get(0)?, row.try_get(1)?);
        let (channel, date): (String, String) = (row.try_get(2)?, row.try_get(3)?);
        let work = one(db, now, &id, &guild, &channel, &date, app.as_deref(), site);
        if let Err(error) = work.await {
            eprintln!("[rmh-jobs] recap: failed for guild={guild}: {error:?}");
        }
    }
    Ok(())
}

#[expect(clippy::too_many_arguments)]
async fn one(
    db: &Db,
    now: At,
    id: &str,
    guild: &str,
    channel: &str,
    date: &str,
    app: Option<&str>,
    site: &str,
) -> Result<(), Fail> {
    let sql = r#"select username, status, moves, "ratingEmoji", "ratingLabel" from discord_daily_participant
                 where "guildId" = $1 and "dateKey" = $2 order by moves"#;
    let mut players = Vec::new();
    for row in &db.all("discordDailyParticipant.ofDay", sql, &[&guild, &date]).await? {
        players.push(Player {
            name: row.try_get(0)?,
            status: row.try_get(1)?,
            moves: row.try_get(2)?,
            emoji: row.try_get(3)?,
            label: row.try_get(4)?,
        });
    }
    // The claim: of two passes, one clears the schedule.
    let clear = r#"update discord_activity_channel set "recapDateKey" = null, "recapDueAt" = null, "updatedAt" = $3
                   where id = $1 and "recapDateKey" = $2 and "recapDueAt" is not null returning 1"#;
    let cleared = !db.all("discordActivityChannel.clear", clear, &[&id, &date, &now]).await?.is_empty();
    if players.is_empty() || !cleared {
        return Ok(());
    }
    let image = format!("{site}/api/discord/activity-image?type=leaderboard&guildId={guild}&dateKey={date}&recap=1");
    let embed = Embed {
        title: "\u{1F526} Lights Out — Daily Recap",
        description: description(&players, date, app),
        color: 0x00f5_9e0b,
        image: Url { url: &image },
        footer: Footer { text: "Lights Out · Daily Puzzle" },
        timestamp: now,
    };
    let body = js::stringify(&Message { embeds: [embed] })?;
    let again = match post(channel, body).await {
        Ok(status) => status == 429 || status >= 500,
        Err(error) => {
            eprintln!("[rmh-jobs] recap: post error, will retry guild={guild}: {error:?}");
            true
        }
    };
    if again {
        let restore = r#"update discord_activity_channel set "recapDateKey" = $2, "recapDueAt" = $3, "updatedAt" = $3
                         where id = $1 and "recapDateKey" is null and "recapDueAt" is null"#;
        db.all("discordActivityChannel.restore", restore, &[&id, &date, &now]).await?;
    }
    Ok(())
}
