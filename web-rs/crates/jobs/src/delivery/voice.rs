//! `sohumtracker.voice-alert` (`lib/sohumtracker/alerts.server.ts`): a session that has just opened is claimed, and
//! everyone who asked and was not told lately gets a push.

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::At;
use site_api::notify::Payload;
use site_api::push;
use tokio::task::JoinSet;

/// `lib/sohumtracker/config.ts` and `SITE_URL` of `lib/seo.ts`.
const SUBJECT: &str = "169194892269060096";
const TITLE: &str = "Sohum Joshi is in voice";
const PAGE: &str = "https://rmhstudios.com/sohumtracker";

const GRACE: i64 = 10 * 60_000;
const COOLDOWN: i64 = 3 * 3_600_000;

pub async fn sweep(db: &Db, now: At) -> Result<(), Fail> {
    // One statement claims every candidate: of two sweeps, one gets each row.
    let sql = r#"with claimed as (
                   update discord_watch_voice_session set "alertedAt" = $2, "updatedAt" = $2
                   where "discordId" = $1 and "leftAt" is null and "alertedAt" is null and "joinedAt" >= $3
                   returning "channelName", "joinedAt")
                 select "channelName" from claimed order by "joinedAt" desc limit 1"#;
    let since = At(now.0 - GRACE);
    let Some(session) = db.one("discordWatchVoiceSession.claim", sql, &[&SUBJECT, &now, &since]).await? else {
        return Ok(());
    };
    let channel: Option<String> = session.try_get(0)?;
    let sql = r#"select id, "userId" from discord_watch_alert
                 where "discordId" = $1 and kind = 'voice' and ("lastNotifiedAt" is null or "lastNotifiedAt" < $2)"#;
    let subscribers = db.all("discordWatchAlert.due", sql, &[&SUBJECT, &At(now.0 - COOLDOWN)]).await?;
    if subscribers.is_empty() {
        return Ok(());
    }
    let place = match channel.filter(|name| !name.is_empty()) {
        Some(name) => format!("#{name}"),
        None => "a voice channel".to_owned(),
    };
    let body = format!("He just joined {place}.");
    let mut sends = JoinSet::new();
    let mut ids = Vec::new();
    for row in &subscribers {
        ids.push(row.try_get::<_, String>(0)?);
        let user: String = row.try_get(1)?;
        let (db, body) = (db.clone(), body.clone());
        sends.spawn(async move {
            let payload = Payload { title: TITLE, body: Some(&body), url: Some(PAGE), tag: Some("sohumtracker-voice") };
            push::to_user(&db, &user, &payload).await;
        });
    }
    sends.join_all().await;
    let sql = r#"update discord_watch_alert set "lastNotifiedAt" = $2 where id = any($1)"#;
    db.all("discordWatchAlert.notified", sql, &[&ids, &now]).await?;
    Ok(())
}
