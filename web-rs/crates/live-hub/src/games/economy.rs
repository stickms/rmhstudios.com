//! `server/socket-server/economy.ts`: XP and quests for finishing something in a hub app.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use site_api::db::Arg;
use site_api::fail::Fail;
use site_api::id;
use site_api::js::At;
use tokio::sync::Semaphore;

use crate::hub::{Hub, now};

const COOLDOWN_MS: u64 = 30_000;
/// A burst of finishing games must not take the whole pool.
static RUNNING: Semaphore = Semaphore::const_new(2);
/// When each member may next be rewarded. Its own lock: a handler may award while it holds the world's.
static COOLDOWN: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);

/// `QUESTS` (`lib/quests/catalog.ts`): id, daily, type, target. A test holds these to it.
const QUESTS: &[(&str, bool, &str, i32)] = &[
    ("d.post", true, "post", 1),
    ("d.like", true, "like_given", 3),
    ("d.comment", true, "comment", 2),
    ("d.game", true, "game_play", 1),
    ("d.study", true, "study", 10),
    ("d.checkin", true, "checkin", 1),
    ("w.posts", false, "post", 10),
    ("w.games", false, "game_play", 5),
    ("w.likes", false, "like_given", 25),
];

const DAY_MS: i64 = 86_400_000;

fn within_cooldown(user_id: &str) -> bool {
    let at = now();
    let mut held = COOLDOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let map = held.get_or_insert_default();
    if at < map.get(user_id).copied().unwrap_or(0) {
        return true;
    }
    map.insert(user_id.to_owned(), at + COOLDOWN_MS);
    if map.len() > 5000 {
        map.retain(|_, expires| *expires >= at);
    }
    false
}

/// `currentSeasonId`: eight weeks each, counted from 7 July 2026.
fn season_id(at: At) -> String {
    let epoch = At::parse("2026-07-07T00:00:00.000Z").map_or(0, |at| at.0);
    format!("S{}", ((at.0 - epoch).div_euclid(56 * DAY_MS) + 1).max(1))
}

/// `dailyKey` and `weeklyKey` (the ISO week).
fn period_keys(at: At) -> (String, String) {
    let (year, month, day) = at.date();
    let days = at.0.div_euclid(DAY_MS);
    // 1970-01-01 was a Thursday; the week's Thursday says which year and week it is in.
    let thursday = At((days - (days + 3).rem_euclid(7) + 3) * DAY_MS);
    let week_year = thursday.date().0;
    let first = At::parse(&format!("{week_year}-01-01T00:00:00.000Z")).map_or(0, |at| at.0 / DAY_MS);
    let week = (thursday.0 / DAY_MS - first) / 7 + 1;
    (format!("{year:04}-{month:02}-{day:02}"), format!("{week_year}-W{week:02}"))
}

async fn grant(hub: &Hub, user: &str, xp: i64, quest: Option<(&'static str, i64)>) -> Result<(), Fail> {
    let at = At::now();
    let xp = i32::try_from(xp).unwrap_or(i32::MAX);
    if xp > 0 {
        let season = season_id(at);
        let (profile, progress) = (id::cuid(), id::cuid());
        let first: [&dyn Arg; 4] = [&profile, &user, &xp, &at];
        let second: [&dyn Arg; 5] = [&progress, &user, &season, &xp, &at];
        tokio::try_join!(
            hub.db.all(
                "live.xp.profile",
                r#"insert into "user_profile" (id, "userId", coins, xp, "updatedAt") values ($1, $2, 10, $3, $4)
                   on conflict ("userId") do update set xp = "user_profile".xp + $3, "updatedAt" = $4"#,
                &first,
            ),
            hub.db.all(
                "live.xp.season",
                r#"insert into "user_season_progress" (id, "userId", "seasonId", "seasonXp", "updatedAt")
                   values ($1, $2, $3, $4, $5) on conflict ("userId", "seasonId")
                   do update set "seasonXp" = "user_season_progress"."seasonXp" + $4, "updatedAt" = $5"#,
                &second,
            ),
        )?;
    }
    let Some((kind, by)) = quest else { return Ok(()) };
    let (daily, weekly) = period_keys(at);
    for &(quest_id, is_daily, _, target) in QUESTS.iter().filter(|q| q.2 == kind) {
        let key = if is_daily { &daily } else { &weekly };
        let row = id::cuid();
        let by = i32::try_from(by).unwrap_or(i32::MAX);
        // One statement for read and write; a finished quest is left as it is.
        hub.db
            .all(
                "live.xp.quest",
                r#"insert into "user_quest" (id, "userId", "questId", "periodKey", progress, completed, "updatedAt")
                   values ($1, $2, $3, $4, least($5, $6), $5 >= $6, $7)
                   on conflict ("userId", "questId", "periodKey") do update
                   set progress = least("user_quest".progress + $5, $6),
                       completed = "user_quest".progress + $5 >= $6, "updatedAt" = $7
                   where not "user_quest".completed"#,
                &[&row, &user, &quest_id, key, &by, &target, &at],
            )
            .await?;
    }
    Ok(())
}

/// `awardAppProgress`: `quest` is its type and by how much.
pub fn award(hub: &Arc<Hub>, user_id: &str, xp: i64, quest: Option<(&'static str, i64)>) {
    if user_id.is_empty() || within_cooldown(user_id) {
        return;
    }
    let (inner, user) = (hub.clone(), user_id.to_owned());
    hub.write("app_progress_award", async move {
        let _turn = RUNNING.acquire().await;
        grant(&inner, &user, xp, quest).await
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seasons_and_weeks() {
        let at = At::parse("2026-12-31T12:00:00.000Z").unwrap();
        assert_eq!(season_id(at), "S4");
        assert_eq!(period_keys(at), ("2026-12-31".into(), "2026-W53".into()));
        let at = At::parse("2027-01-04T00:00:00.000Z").unwrap();
        assert_eq!(period_keys(at).1, "2027-W01");
    }
}
