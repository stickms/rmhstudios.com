//! What signing back in gives back of a deletion request (`restoreAfterCancel`, `lib/account/deletion-hold.server.ts`):
//! the keys and webhooks it paused, the membership it stopped from renewing, and word of the posts that waited.

use std::sync::Arc;

use crate::App;
use crate::fail::Fail;
use crate::js::{self, At};
use crate::notify::{self, Notice, Preview, Type};

/// `DELETION_REQUESTED`: the reason a deletion request writes on a key it suspends.
const REQUESTED: &str = "Account deletion requested";
/// `BILLING_SYNC_QUEUE`.
const BILLING_SYNC: &str = "account.billing-sync";

/// Lifts what the hold paused and is still as the hold left it. No hold, nothing to do. A failure leaves the hold for
/// the next sign-in.
pub async fn restore(app: &Arc<App>, user_id: &str) -> Result<(), Fail> {
    let member = user_id.to_owned();
    let now = At::now();
    let sql = r#"select "keyIds", "webhookIds", "createdAt" from deletion_hold where "userId" = $1"#;
    let Some(hold) = app.db.one("auth.deletion.hold", sql, &[&member]).await? else { return Ok(()) };
    let keys: Vec<String> = hold.try_get::<_, Option<Vec<String>>>(0)?.unwrap_or_default();
    let hooks: Vec<String> = hold.try_get::<_, Option<Vec<String>>>(1)?.unwrap_or_default();
    let held_since: At = hold.try_get(2)?;

    let tx = app.db.begin().await?;
    // `planRestore` is in the conditions: a key an admin has suspended, lifted or revoked since stays as it is.
    let sql = r#"update developer_api_key set "suspendedAt" = null, "suspendReason" = null
        where "userId" = $1 and id = any($2) and "suspendedAt" is not null and "suspendReason" = $3
          and "revokedAt" is null returning 1"#;
    tx.all("auth.deletion.keys", sql, &[&member, &keys, &REQUESTED]).await?;
    // An endpoint an admin switched off while the hold was in place stays off.
    let sql = r#"update webhook_endpoint set enabled = true, "failureCount" = 0, "updatedAt" = $3
        where "userId" = $1 and id = any($2) and not enabled and "adminDisabledAt" is null returning 1"#;
    tx.all("auth.deletion.webhooks", sql, &[&member, &hooks, &now]).await?;
    // The hold stays, with its subscriptions, for the billing sync to resume them and delete it.
    let sql = r#"update deletion_hold set "keyIds" = '{}', "webhookIds" = '{}', "billingSyncedAt" = null
        where "userId" = $1 returning 1"#;
    tx.all("auth.deletion.emptied", sql, &[&member]).await?;
    tx.commit().await?;

    // After the commit, never inside it. A queue that is down is only logged: the hourly sweep finds the hold.
    if let Err(fail) = queue_billing_sync(app, user_id).await {
        eprintln!("[account] billing sync could not be queued: {fail:?}");
    }

    let sql = r#"select count(*)::int4 from scheduled_post where "userId" = $1 and "publishedId" is null
        and "scheduledAt" is not null and "scheduledAt" >= $2 and "scheduledAt" <= $3"#;
    let row = app.db.one("auth.deletion.waited", sql, &[&member, &held_since, &now]).await?;
    let waited: i32 = row.ok_or_else(|| Fail::broke("no count"))?.try_get(0)?;
    if waited > 0 {
        let preview = if waited == 1 {
            Preview::key("deletion-drafts-waited-one", Vec::new())
        } else {
            Preview::key("deletion-drafts-waited", vec![("count", i64::from(waited).into())])
        };
        let entity = format!("deletion-hold:{}", held_since.0);
        let notice = Notice {
            entity: Some(("deletion-drafts-waited", &entity)),
            preview,
            link: Some("/drafts"),
            ..Notice::new(user_id, Type::System)
        };
        notify::create(app, &notice).await;
    }
    Ok(())
}

/// `enqueueBillingSync`: the row pg-boss's `send` writes, with the options of `billingSyncSendOptions`. The queue is
/// the jobs worker's to make (its `short` policy keeps one waiting job for a member); without it nothing is queued.
async fn queue_billing_sync(app: &App, user_id: &str) -> Result<(), Fail> {
    let schema = std::env::var("PGBOSS_SCHEMA").ok().filter(|schema| !schema.is_empty());
    let schema = schema.as_deref().unwrap_or("pgboss");
    if !schema.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(Fail::broke("PGBOSS_SCHEMA is no name"));
    }
    let data = js::stringify(&std::collections::HashMap::from([("userId", user_id)]))?;
    let data = String::from_utf8(data).map_err(Fail::broke)?;
    let singleton = format!("billing-sync:{user_id}");
    let sql = format!(
        r#"insert into {schema}.job (id, name, data, priority, start_after, created_on, singleton_key, expire_seconds,
            deletion_seconds, keep_until, retry_limit, retry_delay, retry_backoff, retry_delay_max, policy,
            dead_letter, heartbeat_seconds)
        select gen_random_uuid(), q.name, $2::text::jsonb, 0, t.at, {schema}.job_now(), $3, 3600,
            coalesce(q.deletion_seconds, 604800), t.at + coalesce(q.retention_seconds, 1209600) * interval '1s',
            5, 30, true, q.retry_delay_max, q.policy, q.dead_letter, q.heartbeat_seconds
        from {schema}.queue q, (select {schema}.job_now() as at) t
        where q.name = $1
        on conflict do nothing returning 1"#
    );
    let queue = BILLING_SYNC.to_owned();
    app.db.all("auth.deletion.billingSync", &sql, &[&queue, &data, &singleton]).await?;
    Ok(())
}
