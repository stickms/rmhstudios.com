//! `Idempotency-Key`: a write that is sent twice is done once (`lib/api/idempotency.server.ts`). Both servers keep the
//! keys in one table, so it does not matter which of them a retry reaches.

use sha2::{Digest, Sha256};

use crate::App;
use crate::fail::Fail;
use crate::js::{At, DAY};

/// A longer answer is given but not kept.
const MOST_KEPT: usize = 64 * 1024;

pub enum Claim {
    /// The first time. Do it, then `record` it.
    Ours,
    Again {
        status: i32,
        body: String,
    },
    /// Somebody is at it right now.
    Running,
    /// The same key for something else.
    Other,
    TooLong,
}

pub fn hash(body: &str) -> String {
    Sha256::digest(body.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Takes the key, or says who has it. When the database fails the write goes on without it, as in Node: it is a net
/// under the write, and must not stop it.
pub async fn claim(app: &App, member: &str, key: &str, method: &str, path: &str, hash: &str) -> Claim {
    if key.is_empty() || crate::js::len(key) > 255 {
        return Claim::TooLong;
    }
    match take(app, member, key, method, path, hash).await {
        Ok(claim) => claim,
        Err(error) if error.is_unique_violation() => Claim::Running,
        Err(error) => {
            eprintln!("[api] idempotency: not claimed, going on without: {error:?}");
            Claim::Ours
        }
    }
}

async fn take(app: &App, member: &str, key: &str, method: &str, path: &str, hash: &str) -> Result<Claim, Fail> {
    let sql = r#"select "requestHash", "statusCode", "responseBody", "createdAt" from site_idempotency_key
        where "userId" = $1 and idempotency = $2"#;
    if let Some(row) = app.db.one("siteIdempotencyKey.find", sql, &[&member, &key]).await? {
        let (known, status, body): (&str, Option<i32>, Option<String>) =
            (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        let made: At = row.try_get(3)?;
        if At::now().0 - made.0 <= DAY {
            return Ok(match status {
                _ if known != hash => Claim::Other,
                None => Claim::Running,
                Some(status) => Claim::Again { status, body: body.unwrap_or_default() },
            });
        }
        release(app, member, key).await;
    }
    let sql = r#"insert into site_idempotency_key (id, "userId", idempotency, method, path, "requestHash")
        values ($1, $2, $3, $4, $5, $6)"#;
    let id = crate::id::cuid();
    app.db.all("siteIdempotencyKey.create", sql, &[&id, &member, &key, &method, &path, &hash]).await?;
    Ok(Claim::Ours)
}

/// Keeps the answer for a retry. A 5xx is not kept: it would be the answer for a day.
pub async fn record(app: &App, member: &str, key: &str, status: u16, body: &[u8]) {
    if status >= 500 {
        return release(app, member, key).await;
    }
    let body = String::from_utf8_lossy(body);
    let kept = Some(&*body).filter(|body| crate::js::len(body) <= MOST_KEPT);
    let sql = r#"update site_idempotency_key set "statusCode" = $3, "responseBody" = $4
        where "userId" = $1 and idempotency = $2"#;
    if let Err(error) = app.db.all("siteIdempotencyKey.record", sql, &[&member, &key, &i32::from(status), &kept]).await
    {
        eprintln!("[api] idempotency: not recorded: {error:?}");
    }
}

/// Gives the key back, so that a retry can do the work.
pub async fn release(app: &App, member: &str, key: &str) {
    let sql = r#"delete from site_idempotency_key where "userId" = $1 and idempotency = $2"#;
    let _ = app.db.all("siteIdempotencyKey.delete", sql, &[&member, &key]).await;
}
