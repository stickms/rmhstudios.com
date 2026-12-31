//! What a member earns by doing things: XP and levels (`lib/xp/`), achievements (`lib/achievements/engine.server.ts`)
//! with their tracking and the referral they set off, quests and the arcade's challenges (`lib/quests/engine.server.ts`,
//! `lib/game/results.server.ts`) and the daily streak (`lib/streak.server.ts`).
//!
//! Like the TypeScript these never fail what set them off, take the `App`, and are called **after `commit`**. Claims and
//! purchases, which move coins with a row of their own, say what went wrong.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::App;
use crate::coins::{self, Kind, Move};
use crate::db::Arg;
use crate::fail::Fail;
use crate::id;
use crate::js::{self, At};
use crate::limit::Limit;
use crate::notify::{self, Notice, Param, Preview, Type};

/// What the build knows of all this (`scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Catalog {
    pub quests: Vec<Quest>,
    pub arcade: Vec<Challenge>,
    pub score_rules: Vec<crate::scores::Rules>,
    /// The game of each group of achievements.
    pub achievement_games: HashMap<String, String>,
    /// The assists a game heeds, where it does not heed all of them.
    pub assist_honoured: HashMap<String, Vec<String>>,
    pub season_epoch: i64,
    pub season_ms: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Quest {
    pub id: String,
    pub period: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub target: i32,
    pub xp: i64,
    pub coins: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Challenge {
    pub game: String,
    pub title: String,
    pub metric: String,
    pub target: f64,
    pub xp: i64,
    pub coins: i64,
}

fn logged<T>(what: &str, done: Result<T, Fail>) -> Option<T> {
    done.map_err(|error| eprintln!("[api] {what}: {error:?}")).ok()
}

/// "2026-12-31".
pub fn day_key(at: At) -> String {
    let (year, month, day) = at.date();
    format!("{year:04}-{month:02}-{day:02}")
}

/// The ISO week, "2026-W53".
pub fn week_key(at: At) -> String {
    let days = at.0.div_euclid(js::DAY);
    // 1970-01-01 was a Thursday: the week belongs to the year its Thursday is in.
    let thursday = days - (days + 3).rem_euclid(7) + 3;
    let (year, _, _) = At(thursday * js::DAY).date();
    let january = At::parse(&format!("{year:04}-01-01T00:00:00.000Z")).unwrap_or(At(0)).0 / js::DAY;
    format!("{year:04}-W{:02}", (thursday - january) / 7 + 1)
}

fn period_key(period: &str, now: At) -> String {
    if period == "daily" { day_key(now) } else { week_key(now) }
}

pub fn level_from_xp(xp: i64) -> i64 {
    if xp <= 0 { 0 } else { (xp as f64 / 100.0).sqrt().floor() as i64 }
}

fn notice<'a>(user: &'a str, entity: (&'a str, &'a str), preview: Preview<'a>, link: &'a str) -> Notice<'a> {
    Notice { entity: Some(entity), preview, link: Some(link), ..Notice::new(user, Type::System) }
}

async fn add_xp(app: &App, user: &str, amount: i64) -> Result<i64, Fail> {
    let amount = i32::try_from(amount).map_err(Fail::broke)?;
    let now = At::now();
    let catalog = &app.build.progress;
    let season = if catalog.season_ms > 0 {
        ((now.0 - catalog.season_epoch).div_euclid(catalog.season_ms) + 1).max(1)
    } else {
        return Err(Fail::broke("the build says nothing of seasons"));
    };
    let season = format!("S{season}");
    let (profile_id, progress_id) = (id::cuid(), id::cuid());
    let profile_args: [&dyn Arg; 4] = [&profile_id, &user, &amount, &now];
    let season_args: [&dyn Arg; 5] = [&progress_id, &user, &season, &amount, &now];
    let (profile, _) = tokio::try_join!(
        app.db.all(
            "xp.profile",
            r#"insert into user_profile (id, "userId", coins, xp, "updatedAt") values ($1, $2, 10, $3, $4)
               on conflict ("userId") do update set xp = user_profile.xp + $3, "updatedAt" = $4 returning xp"#,
            &profile_args,
        ),
        app.db.all(
            "xp.season",
            r#"insert into user_season_progress (id, "userId", "seasonId", "seasonXp", "updatedAt")
               values ($1, $2, $3, $4, $5) on conflict ("userId", "seasonId")
               do update set "seasonXp" = user_season_progress."seasonXp" + $4, "updatedAt" = $5"#,
            &season_args,
        ),
    )?;
    let xp: i32 = profile.first().ok_or_else(|| Fail::broke("no profile"))?.try_get(0)?;
    Ok(i64::from(xp))
}

/// `awardXp`: lifetime and season XP, with the level's notice and achievements. The new lifetime XP, or None.
pub async fn award_xp(app: &Arc<App>, user: &str, amount: i64) -> Option<i64> {
    if amount <= 0 {
        return None;
    }
    let xp = logged("xp: award failed", add_xp(app, user, amount).await)?;
    let level = level_from_xp(xp);
    if level > level_from_xp(xp - amount) {
        let id = level.to_string();
        let preview = Preview::key("level-reached", vec![("level", Param::from(level))]);
        notify::create(app, &notice(user, ("level", &id), preview, "/progress")).await;
        for (at, achievement) in [(10, "special.level_10"), (25, "special.level_25"), (50, "special.level_50")] {
            if level >= at {
                grant_achievement(app, user, achievement).await;
            }
        }
    }
    Some(xp)
}

/// `claimSocialXp`: may `user` be paid social XP now? `once` names what must not pay twice in a week: `("like", post)`,
/// `("follow", member)`, `("poll", poll)`. Saying yes uses up the allowance.
pub async fn claim_social_xp(app: &App, user: &str, once: Option<(&str, &str)>) -> bool {
    const ONCE: Limit = Limit::new("social-xp-once", 1.0, 7 * 24 * 3_600_000).exact();
    const DAILY: Limit = Limit::new("social-xp-day", 100.0, 24 * 3_600_000).exact();
    if let Some((kind, target)) = once
        && app.limiter.check(&ONCE, &format!("{kind}:{user}:{target}")).await.is_some()
    {
        return false;
    }
    app.limiter.check(&DAILY, user).await.is_none()
}

fn percent(progress: i32, target: f64) -> f64 {
    if target <= 0.0 { 0.0 } else { (f64::from(progress) / target * 100.0).clamp(0.0, 100.0) }
}

/// `onProgress`: the halfway and almost-there notices of a tracked achievement, and the end of its tracking.
async fn tracked(app: &Arc<App>, user: &str, achievement: &str, before: i32, next: i32) -> Result<(), Fail> {
    let Some(def) = app.build.achievements.iter().find(|def| def.id == achievement) else { return Ok(()) };
    if next == before {
        return Ok(());
    }
    let row = app
        .db
        .one(
            "achievementTrack.one",
            r#"select "notifiedPct" from achievement_track where "userId" = $1 and "achievementId" = $2"#,
            &[&user, &achievement],
        )
        .await?;
    let Some(row) = row else { return Ok(()) };
    if f64::from(next) >= def.target {
        let sql = r#"delete from achievement_track where "userId" = $1 and "achievementId" = $2"#;
        app.db.all("achievementTrack.done", sql, &[&user, &achievement]).await?;
        return Ok(());
    }
    let (was, is) = (percent(before, def.target), percent(next, def.target));
    let milestone: i32 = match () {
        () if is <= was => return Ok(()),
        () if was < 90.0 && is >= 90.0 => 90,
        () if was < 50.0 && is >= 50.0 => 50,
        () => return Ok(()),
    };
    if milestone <= row.try_get::<_, i32>(0)? {
        return Ok(());
    }
    let claimed = app
        .db
        .all(
            "achievementTrack.notified",
            r#"update achievement_track set "notifiedPct" = $3
               where "userId" = $1 and "achievementId" = $2 and "notifiedPct" < $3 returning 1"#,
            &[&user, &achievement, &milestone],
        )
        .await?;
    if claimed.is_empty() {
        return Ok(());
    }
    let key = if milestone == 90 { "achievement-almost" } else { "achievement-halfway" };
    let preview = Preview::key(key, vec![("name", Param::from(def.name.as_str()))]);
    notify::create(app, &notice(user, ("achievement", achievement), preview, "/progress?tab=achievements")).await;
    Ok(())
}

pub const REFERRAL_REWARD: i64 = 50;

/// `maybeRewardReferral`: the first unlock of an invited member pays both, once.
async fn reward_referral(app: &Arc<App>, referee: &str) -> Result<(), Fail> {
    let claimed = app
        .db
        .all(
            "referral.claim",
            r#"update referral set "rewardedAt" = $2 where "refereeId" = $1 and "rewardedAt" is null returning "referrerId""#,
            &[&referee, &At::now()],
        )
        .await?;
    let Some(row) = claimed.first() else { return Ok(()) };
    let referrer: String = row.try_get(0)?;
    let name = app.db.one("referral.referee", r#"select name, handle from "user" where id = $1"#, &[&referee]).await?;
    let name = name.and_then(|row| {
        let of = |i: usize| row.try_get::<_, Option<String>>(i).ok().flatten().filter(|text| !text.is_empty());
        of(0).or_else(|| of(1))
    });
    let name = name.unwrap_or_else(|| "A friend you invited".to_owned());
    tokio::join!(
        coins::award(
            app,
            &referrer,
            REFERRAL_REWARD,
            Move::default().note("Referral reward — a friend you invited is active").about("referral", referee),
        ),
        coins::award(
            app,
            referee,
            REFERRAL_REWARD,
            Move::default().note("Referral bonus — welcome to RMH Studios").about("referral", &referrer),
        ),
    );
    let coins = Param::from(REFERRAL_REWARD);
    let active = Preview::key("referral-active", vec![("name", Param::from(name)), ("coins", coins.clone())]);
    let bonus = Preview::key("referral-bonus", vec![("coins", coins)]);
    tokio::join!(
        async { notify::create(app, &notice(&referrer, ("coins", referee), active, "/wallet")).await },
        async { notify::create(app, &notice(referee, ("coins", &referrer), bonus, "/wallet")).await },
    );
    Ok(())
}

/// What an unlock sets off. Reached only by whoever claimed `unlockedAt`, so once.
async fn unlocked(app: &Arc<App>, user: &str, achievement: &str) {
    let Some(def) = app.build.achievements.iter().find(|def| def.id == achievement) else { return };
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Unlocked<'a> {
        achievement_id: &'a str,
        name: &'a str,
        game_id: Option<&'a str>,
        unlocked_at: At,
    }
    let games = &app.build.progress.achievement_games;
    let data = Unlocked {
        achievement_id: achievement,
        name: &def.name,
        game_id: def.group.as_ref().and_then(|group| games.get(group)).map(String::as_str),
        unlocked_at: At::now(),
    };
    crate::webhooks::emit(app, user, "achievement.unlocked", &data).await;
    let reward = def.coin_reward as i64;
    if reward > 0 {
        let opts = Move::new(Kind::Reward).note(&def.name).about("achievement", achievement);
        if let Err(error) = coins::credit_now(app, user, reward, opts).await {
            eprintln!("[api] achievements: coin reward failed: {error:?}");
        }
    }
    let name = Param::from(def.name.as_str());
    let preview = if reward > 0 {
        Preview::key("achievement-unlocked-coins", vec![("name", name), ("coins", Param::from(reward))])
    } else {
        Preview::key("achievement-unlocked", vec![("name", name)])
    };
    notify::create(app, &notice(user, ("achievement", achievement), preview, "/progress?tab=achievements")).await;
    logged("referrals: reward failed", reward_referral(app, user).await);
}

/// Makes the row if there is none, locked.
async fn ensure_achievement(app: &App, user: &str, achievement: &str, progress: i32) -> Result<(), Fail> {
    app.db
        .all(
            "userAchievement.ensure",
            r#"insert into user_achievement (id, "userId", "achievementId", progress, "updatedAt") values ($1, $2, $3, $4, $5)
               on conflict ("userId", "achievementId") do nothing"#,
            &[&id::cuid(), &user, &achievement, &progress, &At::now()],
        )
        .await?;
    Ok(())
}

async fn grant(app: &Arc<App>, user: &str, achievement: &str) -> Result<bool, Fail> {
    let Some(target) = app.build.achievements.iter().find(|def| def.id == achievement).map(|def| def.target) else {
        return Ok(false);
    };
    ensure_achievement(app, user, achievement, target as i32).await?;
    let claimed = app
        .db
        .all(
            "userAchievement.grant",
            r#"update user_achievement set progress = $3, "unlockedAt" = $4, "updatedAt" = $4
               where "userId" = $1 and "achievementId" = $2 and "unlockedAt" is null returning 1"#,
            &[&user, &achievement, &(target as i32), &At::now()],
        )
        .await?;
    if claimed.is_empty() {
        return Ok(false);
    }
    logged("achievements: tracking failed", tracked(app, user, achievement, 0, target as i32).await);
    unlocked(app, user, achievement).await;
    Ok(true)
}

/// `grantAchievement`: a one-shot unlock. True if this call unlocked it.
pub async fn grant_achievement(app: &Arc<App>, user: &str, achievement: &str) -> bool {
    logged("achievements: grant failed", grant(app, user, achievement).await).unwrap_or(false)
}

/// How an incremental achievement moves.
#[derive(Clone, Copy, Debug)]
pub enum Progress {
    By(i32),
    /// The count is known, such as of followers.
    To(i32),
}

async fn advance(app: &Arc<App>, user: &str, achievement: &str, progress: Progress) -> Result<bool, Fail> {
    let Some(target) = app.build.achievements.iter().find(|def| def.id == achievement).map(|def| def.target) else {
        return Ok(false);
    };
    ensure_achievement(app, user, achievement, 0).await?;
    let read = r#"select progress from user_achievement where "userId" = $1 and "achievementId" = $2"#;
    let of = async || {
        let row = app.db.one("userAchievement.progress", read, &[&user, &achievement]).await?;
        row.map_or(Ok(0), |row| row.try_get::<_, i32>(0).map_err(Fail::from))
    };
    let before = of().await?;
    let (set, value) = match progress {
        Progress::By(by) => ("progress = progress + $3", by),
        Progress::To(to) => ("progress = $3", to),
    };
    let sql = format!(
        r#"update user_achievement set {set}, "updatedAt" = $4
           where "userId" = $1 and "achievementId" = $2 and "unlockedAt" is null returning 1"#
    );
    if app.db.all("userAchievement.advance", &sql, &[&user, &achievement, &value, &At::now()]).await?.is_empty() {
        return Ok(false);
    }
    let next = of().await?;
    logged("achievements: tracking failed", tracked(app, user, achievement, before, next).await);
    if f64::from(next) < target {
        return Ok(false);
    }
    let claimed = app
        .db
        .all(
            "userAchievement.unlock",
            r#"update user_achievement set "unlockedAt" = $3, "updatedAt" = $3
               where "userId" = $1 and "achievementId" = $2 and "unlockedAt" is null returning 1"#,
            &[&user, &achievement, &At::now()],
        )
        .await?;
    if claimed.is_empty() {
        return Ok(false);
    }
    unlocked(app, user, achievement).await;
    Ok(true)
}

/// `progressAchievement`. True if this call unlocked it.
pub async fn progress_achievement(app: &Arc<App>, user: &str, achievement: &str, progress: Progress) -> bool {
    logged("achievements: progress failed", advance(app, user, achievement, progress).await).unwrap_or(false)
}

/// `writeQuestProgress`: never takes a completion back, whoever else wrote in the meantime.
async fn write_quest(
    app: &App,
    user: &str,
    quest: &str,
    period: &str,
    exists: bool,
    progress: i32,
    completed: bool,
) -> Result<(), Fail> {
    if !exists {
        let made = app
            .db
            .all(
                "userQuest.create",
                r#"insert into user_quest (id, "userId", "questId", "periodKey", progress, completed, "updatedAt")
                   values ($1, $2, $3, $4, $5, $6, $7) on conflict ("userId", "questId", "periodKey") do nothing returning 1"#,
                &[&id::cuid(), &user, &quest, &period, &progress, &completed, &At::now()],
            )
            .await?;
        if !made.is_empty() {
            return Ok(());
        }
    }
    app.db
        .all(
            "userQuest.advance",
            r#"update user_quest set progress = $4, completed = $5, "updatedAt" = $6
               where "userId" = $1 and "questId" = $2 and "periodKey" = $3 and not completed"#,
            &[&user, &quest, &period, &progress, &completed, &At::now()],
        )
        .await?;
    Ok(())
}

async fn quest_row(app: &App, user: &str, quest: &str, period: &str) -> Result<Option<(i32, bool)>, Fail> {
    let row = app
        .db
        .one(
            "userQuest.one",
            r#"select progress, completed from user_quest where "userId" = $1 and "questId" = $2 and "periodKey" = $3"#,
            &[&user, &quest, &period],
        )
        .await?;
    row.map(|row| Ok((row.try_get(0)?, row.try_get(1)?))).transpose()
}

async fn advance_quests(app: &App, user: &str, kind: &str, by: i32) -> Result<(), Fail> {
    let now = At::now();
    let matching = app.build.progress.quests.iter().filter(|quest| quest.kind == kind);
    let writes = matching.map(|quest| async move {
        let period = period_key(&quest.period, now);
        let row = quest_row(app, user, &quest.id, &period).await?;
        if row.is_some_and(|(_, completed)| completed) {
            return Ok(());
        }
        let next = row.map_or(0, |(progress, _)| progress).saturating_add(by).min(quest.target);
        write_quest(app, user, &quest.id, &period, row.is_some(), next, next >= quest.target).await
    });
    futures_util::future::join_all(writes).await.into_iter().collect()
}

/// `progressQuests`: every running quest of `kind` moves by `by`. `post`, `like_given`, `comment`, `vote`, `game_play`,
/// `checkin`, `bookmark`, `follow`, `study`.
pub async fn progress_quests(app: &App, user: &str, kind: &str, by: i32) {
    logged("quests: progress failed", advance_quests(app, user, kind, by).await);
}

/// `recordGamePlay`: a little XP and the "play a game" quests, once a minute: a score a browser reports is no proof of
/// a play of its own.
pub async fn record_game_play(app: &Arc<App>, user: &str) {
    const ONCE: Limit = Limit::new("quest-game-play", 1.0, 60_000).exact();
    if app.limiter.check(&ONCE, user).await.is_none() {
        award_xp(app, user, 8).await;
        progress_quests(app, user, "game_play", 1).await;
    }
}

/// `recordStudyReview`.
pub async fn record_study_review(app: &Arc<App>, user: &str) {
    const ONCE: Limit = Limit::new("study-review-xp", 1.0, 20_000).exact();
    progress_quests(app, user, "study", 1).await;
    if app.limiter.check(&ONCE, user).await.is_none() {
        award_xp(app, user, 4).await;
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Reward {
    pub xp: i64,
    pub coins: i64,
}

/// Flips a completed row to claimed and pays its coins in one transaction. False if there was nothing to claim.
async fn claim(app: &App, user: &str, quest: &str, period: &str, coins: i64, opts: Move<'_>) -> Result<bool, Fail> {
    let tx = app.db.begin().await?;
    let claimed = tx
        .all(
            "userQuest.claim",
            r#"update user_quest set claimed = true, "updatedAt" = $4
               where "userId" = $1 and "questId" = $2 and "periodKey" = $3 and completed and not claimed returning 1"#,
            &[&user, &quest, &period, &At::now()],
        )
        .await?;
    if claimed.is_empty() {
        return Ok(false);
    }
    if coins > 0 {
        coins::credit(&tx, user, coins, opts).await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// `claimQuest`: None if there is no such quest, or nothing to claim.
pub async fn claim_quest(app: &Arc<App>, user: &str, quest: &str) -> Result<Option<Reward>, Fail> {
    let Some(def) = app.build.progress.quests.iter().find(|def| def.id == quest) else { return Ok(None) };
    let period = period_key(&def.period, At::now());
    let key = format!("quest-claim:{user}:{quest}:{period}");
    let opts = Move::new(Kind::Reward).note(&def.name).about("quest", quest).key(&key);
    if !claim(app, user, quest, &period, def.coins, opts).await? {
        return Ok(None);
    }
    if def.xp > 0 {
        award_xp(app, user, def.xp).await;
    }
    let count = app
        .db
        .one("userQuest.claimed", r#"select count(*)::int4 from user_quest where "userId" = $1 and claimed"#, &[&user])
        .await?;
    let count: i32 = count.map_or(Ok(0), |row| row.try_get(0))?;
    progress_achievement(app, user, "special.quest_master", Progress::To(count)).await;
    Ok(Some(Reward { xp: def.xp, coins: def.coins }))
}

/// FNV-1a over the UTF-16 units, as `hashStr` of `lib/quests/arcade.ts`.
fn hash(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |h: u32, unit| (h ^ u32::from(unit)).wrapping_mul(0x0100_0193))
}

/// `challengesForDay`: three games, one challenge of each, with its id.
pub fn challenges<'a>(catalog: &'a Catalog, day: &str) -> Vec<(String, &'a Challenge)> {
    let mut games: Vec<&str> = Vec::new();
    for challenge in &catalog.arcade {
        if !games.contains(&challenge.game.as_str()) {
            games.push(&challenge.game);
        }
    }
    (0..games.len().min(3))
        .filter_map(|i| {
            let game = games.remove(hash(&format!("{day}#g{i}")) as usize % games.len());
            let variants: Vec<&Challenge> = catalog.arcade.iter().filter(|c| c.game == game).collect();
            let chosen = *variants.get(hash(&format!("{day}#m{game}")) as usize % variants.len().max(1))?;
            Some((format!("a.{day}.{game}.{}", chosen.metric), chosen))
        })
        .collect()
}

/// What one finished game says for the arcade's challenges.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameResult<'a> {
    pub game: &'a str,
    pub score: Option<f64>,
    pub won: bool,
    pub cleared: Option<f64>,
    pub daily: bool,
    pub accuracy: Option<f64>,
    pub full_combo: bool,
}

/// The progress in the column, which is a whole number.
fn evaluate(challenge: &Challenge, result: &GameResult<'_>, before: f64) -> (f64, bool) {
    let target = challenge.target;
    let best = |value: Option<f64>| before.max(value.unwrap_or(0.0).min(target));
    let done = |done: bool| (if done { target } else { before }, done);
    match challenge.metric.as_str() {
        "score" => (best(result.score), best(result.score) >= target),
        "clear" => (best(result.cleared), best(result.cleared) >= target),
        "accuracy" => (best(result.accuracy), best(result.accuracy) >= target),
        "win" => done(result.won),
        "daily" => done(result.daily),
        "fullCombo" => done(result.full_combo),
        "plays" => {
            let next = (before + 1.0).min(target);
            (next, next >= target)
        }
        _ => (before, false),
    }
}

async fn touch_arcade_streak(app: &App, user: &str) -> Result<(), Fail> {
    let now = At::now();
    let (today, yesterday) = (day_key(now), day_key(now.plus(-js::DAY)));
    let row = app
        .db
        .one(
            "streak.arcade",
            r#"select current, longest, "lastDay" from streak where "userId" = $1 and kind = 'arcade'"#,
            &[&user],
        )
        .await?;
    let existing = match &row {
        Some(row) => Some((row.try_get::<_, i32>(0)?, row.try_get::<_, i32>(1)?, row.try_get::<_, Option<String>>(2)?)),
        None => None,
    };
    if existing.as_ref().is_some_and(|(_, _, last)| last.as_deref() == Some(&today)) {
        return Ok(());
    }
    let current = match &existing {
        Some((current, _, last)) if last.as_deref() == Some(&yesterday) => current + 1,
        _ => 1,
    };
    let longest = existing.as_ref().map_or(0, |(_, longest, _)| *longest).max(current);
    let sql = if existing.is_none() {
        r#"insert into streak ("userId", kind, current, longest, "lastDay", "lastCheckIn", "totalDays", "updatedAt")
           values ($1, 'arcade', $2, $3, $4, $5, 1, $5) on conflict ("userId", kind) do nothing"#
    } else {
        r#"update streak set current = $2, longest = $3, "lastDay" = $4, "lastCheckIn" = $5, "totalDays" = "totalDays" + 1,
             "updatedAt" = $5 where "userId" = $1 and kind = 'arcade' and "lastDay" <> $4"#
    };
    app.db.all("streak.arcadeDay", sql, &[&user, &current, &longest, &today, &now]).await?;
    Ok(())
}

async fn count_result(app: &App, user: &str, result: &GameResult<'_>) -> Result<(), Fail> {
    let day = day_key(At::now());
    let mut completed_now = false;
    for (quest, challenge) in challenges(&app.build.progress, &day) {
        if challenge.game != result.game {
            continue;
        }
        let row = quest_row(app, user, &quest, &day).await?;
        if row.is_some_and(|(_, completed)| completed) {
            continue;
        }
        let (progress, completed) = evaluate(challenge, result, row.map_or(0.0, |(p, _)| f64::from(p)));
        // The column is a whole number; Postgres rounds what Node gives it.
        let progress = progress.round_ties_even() as i32;
        write_quest(app, user, &quest, &day, row.is_some(), progress, completed).await?;
        completed_now |= completed;
    }
    if completed_now {
        touch_arcade_streak(app, user).await?;
    }
    Ok(())
}

/// `reportGameResult`: the day's arcade challenges of the game move, and the arcade streak with a completion.
pub async fn report_game_result(app: &App, user: &str, result: &GameResult<'_>) {
    logged("arcade: reportGameResult failed", count_result(app, user, result).await);
}

/// `claimArcadeChallenge`.
pub async fn claim_challenge(app: &Arc<App>, user: &str, challenge: &str) -> Result<Option<Reward>, Fail> {
    let Some(day) = challenge.strip_prefix("a.").and_then(|rest| rest.split_once('.')).map(|(day, _)| day) else {
        return Ok(None);
    };
    if day.len() != 10 || !day.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Ok(None);
    }
    let found = challenges(&app.build.progress, day).into_iter().find(|(id, _)| id == challenge);
    let Some((_, def)) = found else { return Ok(None) };
    let key = format!("arcade-claim:{user}:{challenge}");
    let note = format!("Arcade: {}", def.title);
    let opts = Move::new(Kind::Reward).note(&note).about("arcade", challenge).key(&key);
    if !claim(app, user, challenge, day, def.coins, opts).await? {
        return Ok(None);
    }
    if def.xp > 0 {
        award_xp(app, user, def.xp).await;
    }
    Ok(Some(Reward { xp: def.xp, coins: def.coins }))
}

pub const FREEZE_COST: i64 = 150;
pub const MOST_FREEZES: i32 = 3;

/// `checkInReward`: 5 coins, and 2 more for each full week, up to 25.
pub fn check_in_reward(streak: i32) -> i64 {
    (5 + i64::from((streak.max(1) - 1) / 7) * 2).min(25)
}

/// `StreakState`, as Node's endpoint sends it.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    pub current: i32,
    pub longest: i32,
    pub total_check_ins: i32,
    pub checked_in_today: bool,
    pub reward: i64,
    pub freeze_tokens: i32,
    pub freeze_used: i32,
}

struct Row {
    current: i32,
    longest: i32,
    total: i32,
    freezes: i32,
    last: Option<String>,
}

async fn streak_row(app: &App, user: &str) -> Result<Option<Row>, Fail> {
    let row = app
        .db
        .one(
            "streak.daily",
            r#"select current, longest, "totalDays", "freezeTokens", "lastDay" from streak
               where "userId" = $1 and kind = 'daily'"#,
            &[&user],
        )
        .await?;
    row.map(|row| {
        Ok(Row {
            current: row.try_get(0)?,
            longest: row.try_get(1)?,
            total: row.try_get(2)?,
            freezes: row.try_get(3)?,
            last: row.try_get(4)?,
        })
    })
    .transpose()
}

fn already(row: &Row) -> Streak {
    Streak {
        current: row.current,
        longest: row.longest,
        total_check_ins: row.total,
        checked_in_today: true,
        reward: 0,
        freeze_tokens: row.freezes,
        freeze_used: 0,
    }
}

/// `checkIn`: today's, once. Freezes bridge missed days.
pub async fn check_in(app: &Arc<App>, user: &str) -> Result<Streak, Fail> {
    let now = At::now();
    let today = day_key(now);
    let existing = streak_row(app, user).await?;
    if let Some(row) = existing.as_ref().filter(|row| row.last.as_deref() == Some(&today)) {
        return Ok(already(row));
    }
    let (mut current, mut used) = (1, 0);
    if let Some(row) = &existing
        && let Some(last) = row.last.as_deref().filter(|last| !last.is_empty())
        && let Some(last) = At::parse(&format!("{last}T00:00:00Z"))
    {
        let gap = i32::try_from(now.0.div_euclid(js::DAY) - last.0.div_euclid(js::DAY)).unwrap_or(i32::MAX);
        if gap == 1 {
            current = row.current + 1;
        } else if gap > 1 && gap - 1 <= row.freezes {
            used = gap - 1;
            current = row.current + 1;
        }
    }
    let longest = existing.as_ref().map_or(0, |row| row.longest).max(current);
    let reward = check_in_reward(current);

    let tx = app.db.begin().await?;
    tx.all(
        "streak.ensure",
        r#"insert into streak ("userId", kind, current, longest, "totalDays", "lastCheckIn", "lastDay", "updatedAt")
           values ($1, 'daily', 0, 0, 0, $2, '', $2) on conflict ("userId", kind) do nothing"#,
        &[&user, &now],
    )
    .await?;
    let booked = tx
        .all(
            "streak.checkIn",
            r#"update streak set current = $2, longest = $3, "totalDays" = "totalDays" + 1, "lastCheckIn" = $4,
                 "lastDay" = $5, "freezeTokens" = "freezeTokens" - $6, "updatedAt" = $4
               where "userId" = $1 and kind = 'daily' and "lastDay" <> $5 returning 1"#,
            &[&user, &current, &longest, &now, &today, &used],
        )
        .await?;
    if booked.is_empty() {
        drop(tx);
        let row = streak_row(app, user).await?;
        return Ok(row.as_ref().map(already).unwrap_or(Streak {
            current,
            longest,
            total_check_ins: existing.map_or(0, |row| row.total) + 1,
            checked_in_today: true,
            reward: 0,
            freeze_tokens: 0,
            freeze_used: 0,
        }));
    }
    coins::credit(&tx, user, reward, Move::new(Kind::Reward).note("Daily streak reward").about_type("streak")).await?;
    tx.commit().await?;

    if current >= 7 {
        grant_achievement(app, user, "special.streak_7").await;
    }
    if current >= 30 {
        grant_achievement(app, user, "special.streak_30").await;
    }
    award_xp(app, user, 20).await;
    progress_quests(app, user, "checkin", 1).await;

    Ok(Streak {
        current,
        longest,
        total_check_ins: existing.as_ref().map_or(0, |row| row.total) + 1,
        checked_in_today: true,
        reward,
        freeze_tokens: (existing.as_ref().map_or(0, |row| row.freezes) - used).max(0),
        freeze_used: used,
    })
}

#[derive(Debug)]
pub enum FreezeError {
    /// `MAX_FREEZES`.
    Most,
    /// Too few coins (`coins::Error::Insufficient`), a guard of the ledger's, or a failure.
    Coins(coins::Error),
}

impl<E: Into<coins::Error>> From<E> for FreezeError {
    fn from(error: E) -> FreezeError {
        FreezeError::Coins(error.into())
    }
}

/// `buyFreeze`: the freezes now held and the balance.
pub async fn buy_freeze(app: &App, user: &str) -> Result<(i32, i64), FreezeError> {
    let tx = app.db.begin().await?;
    // One purchase of a member at a time, under Node's lock: two together would both read the count below the limit.
    tx.all("streak.freezeLock", "select pg_advisory_xact_lock(hashtext($1))", &[&format!("streak-freeze:{user}")])
        .await?;
    let held = tx
        .one("streak.freezes", r#"select "freezeTokens" from streak where "userId" = $1 and kind = 'daily'"#, &[&user])
        .await?;
    if held.map_or(Ok(0), |row| row.try_get::<_, i32>(0)).map_err(Fail::from)? >= MOST_FREEZES {
        return Err(FreezeError::Most);
    }
    let opts = Move::new(Kind::Purchase).note("Streak freeze").about_type("streak-freeze");
    coins::debit(&tx, user, FREEZE_COST, opts).await?;
    let row = tx
        .one(
            "streak.addFreeze",
            r#"insert into streak ("userId", kind, "freezeTokens", "updatedAt") values ($1, 'daily', 1, $2)
               on conflict ("userId", kind) do update set "freezeTokens" = streak."freezeTokens" + 1, "updatedAt" = $2
               returning "freezeTokens""#,
            &[&user, &At::now()],
        )
        .await?;
    let freezes: i32 = row.ok_or_else(|| Fail::broke("no streak"))?.try_get(0).map_err(Fail::from)?;
    let balance = tx
        .one("coins.balance", r#"select coins from user_profile where "userId" = $1"#, &[&user])
        .await?
        .map_or(Ok(0), |row| row.try_get::<_, i64>(0))
        .map_err(Fail::from)?;
    tx.commit().await?;
    Ok((freezes, balance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weeks_are_iso_weeks() {
        for (day, week) in [
            ("2026-01-01", "2026-W01"),
            ("2025-12-29", "2026-W01"),
            ("2026-12-31", "2026-W53"),
            ("2027-01-03", "2026-W53"),
            ("2027-01-04", "2027-W01"),
        ] {
            assert_eq!(week_key(At::parse(&format!("{day}T12:00:00.000Z")).unwrap()), week, "{day}");
        }
    }
}
