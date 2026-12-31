//! Rows of `verification`: the things that work once (`db/internal-adapter.mjs`,
//! `db/verification-token-storage.mjs`). A reset link's row is kept under a hash of its name (`lib/auth.ts`,
//! `verification.storeIdentifier`), every other under its name.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

use super::session::random_id;
use super::wire::Stop;
use crate::App;
use crate::js::At;

pub const RESET_PREFIX: &str = "reset-password:";

/// The name a row is kept under, and the name an older one may still have.
pub fn stored(identifier: &str) -> (String, Option<&str>) {
    if identifier.starts_with(RESET_PREFIX) {
        let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(identifier.as_bytes()));
        (format!("{RESET_PREFIX}{hash}"), Some(identifier))
    } else {
        (identifier.to_owned(), None)
    }
}

pub struct Row {
    pub value: String,
    pub expires_at: At,
}

/// `createVerificationValue`.
pub async fn create(app: &App, identifier: &str, value: &str, expires_at: At) -> Result<(), Stop> {
    let (name, _) = stored(identifier);
    let now = At::now();
    let sql = r#"insert into verification (id, identifier, value, "expiresAt", "createdAt", "updatedAt")
        values ($1, $2, $3, $4, $5, $6)"#;
    app.db.all("auth.verification.create", sql, &[&random_id(32), &name, &value, &expires_at, &now, &now]).await?;
    Ok(())
}

async fn newest(app: &App, name: &str) -> Result<Option<Row>, Stop> {
    let sql =
        r#"select value, "expiresAt" from verification where identifier = $1 order by "createdAt" desc, id limit 1"#;
    let Some(row) = app.db.one("auth.verification.find", sql, &[&name]).await? else { return Ok(None) };
    Ok(Some(Row { value: row.try_get(0)?, expires_at: row.try_get(1)? }))
}

/// `findVerificationValue`: the newest row of the name, over or not, so look at `expires_at`. What is over is removed.
pub async fn find(app: &App, identifier: &str) -> Result<Option<Row>, Stop> {
    let (name, plain) = stored(identifier);
    let mut found = newest(app, &name).await?;
    if found.is_none()
        && let Some(plain) = plain
    {
        found = newest(app, plain).await?;
    }
    let now = At::now();
    if found.as_ref().is_some_and(|row| row.expires_at < now) {
        let sql = r#"delete from verification where identifier = $1 and "expiresAt" < $2"#;
        app.db.all("auth.verification.expired", sql, &[&name, &now]).await?;
    }
    Ok(found)
}

/// `consumeVerificationValue`: of two who ask at once, one gets the row and the other nothing. None for one that is over.
pub async fn consume(app: &App, identifier: &str) -> Result<Option<Row>, Stop> {
    let (name, plain) = stored(identifier);
    for name in [Some(name.as_str()), plain].into_iter().flatten() {
        let tx = app.db.begin().await?;
        let sql = r#"select id, "createdAt" from verification where identifier = $1 order by "createdAt" desc, id
            limit 1 for update"#;
        let Some(latest) = tx.one("auth.verification.latest", sql, &[&name]).await? else { continue };
        let id: String = latest.try_get(0)?;
        let sql = r#"delete from verification where identifier = $1 and id <> $2
            and "createdAt" <= (select "createdAt" from verification where id = $2)"#;
        tx.all("auth.verification.older", sql, &[&name, &id]).await?;
        let sql = r#"delete from verification where id = $1 returning value, "expiresAt""#;
        let Some(row) = tx.one("auth.verification.consume", sql, &[&id]).await? else { continue };
        let row = Row { value: row.try_get(0)?, expires_at: row.try_get(1)? };
        tx.commit().await?;
        return Ok((row.expires_at >= At::now()).then_some(row));
    }
    Ok(None)
}

/// `deleteVerificationByIdentifier`.
pub async fn delete(app: &App, identifier: &str) -> Result<(), Stop> {
    let (name, _) = stored(identifier);
    app.db.all("auth.verification.delete", "delete from verification where identifier = $1", &[&name]).await?;
    Ok(())
}
