//! `server/shared/session-auth.ts` and `server/shared/protocol.ts`: who a handshake is, from the raw session token in
//! `auth.token` and nothing else.

use indexmap::IndexMap;

use crate::db::{Db, Error};
use crate::sio::User;

const TTL_MS: i64 = 60_000;
const MOST: usize = 10_000;

/// The protocol of `lib/shared/realtime/protocol.ts`: a hash of its event list, held to it by `tube-traces.ts`.
pub const PROTOCOL_VERSION: &str = "9e476e3a182eb810";

#[derive(Clone)]
struct Hit {
    user: User,
    expires_at: i64,
    cached_at: i64,
}

/// Only what was found is kept, for a minute and never past the session's own end.
#[derive(Default)]
pub struct Cache {
    hits: IndexMap<String, Hit>,
}

impl Cache {
    pub fn get(&self, token: &str, now: i64) -> Option<User> {
        let hit = self.hits.get(token)?;
        (now - hit.cached_at < TTL_MS && hit.expires_at > now).then(|| hit.user.clone())
    }

    pub fn put(&mut self, token: &str, user: User, expires_at: i64, now: i64) {
        if self.hits.len() >= MOST {
            self.hits.shift_remove_index(0);
        }
        self.hits.insert(token.to_owned(), Hit { user, expires_at, cached_at: now });
    }

    pub fn sweep(&mut self, now: i64) {
        self.hits.retain(|_, hit| now - hit.cached_at < TTL_MS && hit.expires_at > now);
    }
}

pub enum Lookup {
    Ok { user: User, expires_at: i64 },
    NotFound,
    Expired,
    Banned,
}

pub async fn look_up(db: &Db, token: &str, now: i64) -> Result<Lookup, Error> {
    // A banned account's session does not authenticate. The database says so by its own clock, as Node's query has it,
    // and the hub by UTC: banned if either does.
    let rows = db
        .query(
            r#"SELECT s."userId", (extract(epoch from s."expiresAt") * 1000)::float8, u."name", u."image",
                      (extract(epoch from u."bannedUntil") * 1000)::float8
                 FROM "session" s
                 JOIN "user" u ON u."id" = s."userId"
                WHERE s."token" = $1
                  AND (u."bannedUntil" IS NULL OR u."bannedUntil" <= now())
                LIMIT 1"#,
            &[crate::db::text(&token)],
        )
        .await?;
    let Some(row) = rows.first() else { return Ok(Lookup::NotFound) };
    let expires_at = row.try_get::<_, f64>(1)? as i64;
    if expires_at <= now {
        return Ok(Lookup::Expired);
    }
    if row.try_get::<_, Option<f64>>(4)?.is_some_and(|until| until as i64 > now) {
        return Ok(Lookup::Banned);
    }
    let name: Option<String> = row.try_get(2)?;
    let image: Option<String> = row.try_get(3)?;
    let user = User {
        id: row.try_get(0)?,
        name: name.filter(|name| !name.is_empty()).unwrap_or_else(|| "Viewer".to_owned()),
        avatar: image.filter(|image| !image.is_empty()),
        token: token.to_owned(),
    };
    Ok(Lookup::Ok { user, expires_at })
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Match,
    Absent,
    Mismatch,
}

pub fn check_protocol(declared: Option<&serde_json::Value>) -> Verdict {
    match declared.and_then(serde_json::Value::as_str) {
        None | Some("") => Verdict::Absent,
        Some(version) if version == PROTOCOL_VERSION => Verdict::Match,
        Some(_) => Verdict::Mismatch,
    }
}
