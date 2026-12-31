//! `streak.reminder-sweep` (`lib/streak-reminders.server.ts`): a check-in streak that is about to lapse gets a notice
//! and a push.

use site_api::db::Db;
use site_api::fail::Fail;
use site_api::js::{At, Json};
use site_api::notify::Payload;
use site_api::{id, push};
use tokio::task::JoinSet;

const LINK: &str = "/progress?tab=today";
const HOUR: i64 = 3_600_000;

/// `NOTICE_TEMPLATES['streak-continues']`. The comparison test holds it to the TypeScript.
fn words(days: i32) -> String {
    format!("Your {days}-day streak continues if you check in today.")
}

pub async fn sweep(db: &Db, now: At) -> Result<(), Fail> {
    if std::env::var("STREAK_REMINDER_ENABLED").is_ok_and(|said| said == "false") {
        return Ok(());
    }
    let sql = r#"select s."userId", s."current" from streak s
                 left join notification_preference np on np."userId" = s."userId"
                 where s."kind" = 'daily' and s."current" >= 3
                   and s."lastCheckIn" is not null and s."lastCheckIn" < $1 and s."lastCheckIn" > $2
                   and (np.system is null or np.system = true)
                   and not exists (select 1 from notification n where n."userId" = s."userId"
                     and n."entityType" = 'streak_reminder' and n."createdAt" > $1)
                 limit 500"#;
    // Last check-in between 20 and 44 hours ago; no reminder within 20 hours.
    let (lower, upper) = (At(now.0 - 20 * HOUR), At(now.0 - 44 * HOUR));
    let due = db.all("streak.atRisk", sql, &[&lower, &upper]).await?;
    let mut sends = JoinSet::new();
    for row in &due {
        let user: String = row.try_get(0)?;
        let days: i32 = row.try_get(1)?;
        let preview = words(days);
        let params = Json::Object(vec![("days".to_owned(), Json::Number(f64::from(days)))]);
        let sql = r#"insert into notification (id, "userId", type, "entityType", "entityId", preview, "previewKey",
                       "previewParams", link, read)
                     values ($1, $2, 'SYSTEM', 'streak_reminder', $3, $4, 'streak-continues', $5, $6, false)"#;
        let (notice, entity) = (id::cuid(), days.to_string());
        let written = db.all("notification.streak", sql, &[&notice, &user, &entity, &preview, &params, &LINK]).await;
        // One bad row costs only itself.
        if let Err(error) = written {
            eprintln!("[rmh-jobs] streak-saver: insert reminder failed: {error:?}");
            continue;
        }
        let db = db.clone();
        sends.spawn(async move {
            let payload = Payload {
                title: "Daily check-in",
                body: Some(&preview),
                url: Some(LINK),
                tag: Some("streak-reminder"),
            };
            push::to_user(&db, &user, &payload).await;
        });
    }
    sends.join_all().await;
    Ok(())
}
