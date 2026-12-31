//! Who a handshake is (`server/shared/{session-auth,protocol}.ts` and the hub's soft auth): a connection is always
//! allowed, and a Better Auth session token in `auth.token` makes it a member's. No other credential is taken: a
//! Discord Activity's token leaves the socket a guest's here, and none of the pages that come to this hub sends one.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde_json::Value;
use site_api::js::At;

use crate::log;
use crate::store::Store;

/// The version of the events the site's pages know (`PROTOCOL_VERSION`); a test holds it to the TypeScript.
pub const PROTOCOL_VERSION: &str = "9e476e3a182eb810";
/// A revoked session is honoured for at most this.
pub const CACHE_MS: i64 = 60_000;
const CACHE_MOST: usize = 10_000;

#[derive(Clone, Debug)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

pub enum Found {
    Member(Member),
    /// No session of that token that may sign in.
    Gone,
    /// The database did not say.
    Unknown,
}

/// What `checkProtocol` refuses: what the page declared, when it is to be turned away.
pub fn outdated(auth: &Value, strict: bool) -> Option<String> {
    match auth.get("protocol").and_then(Value::as_str).unwrap_or_default() {
        PROTOCOL_VERSION => None,
        "" if !strict => None,
        other => Some(other.to_owned()),
    }
}

pub struct Sessions {
    store: Store,
    /// By token: the member, when the session ends and when it was read.
    cache: Mutex<HashMap<String, (Member, i64, i64)>>,
}

impl Sessions {
    pub fn new(store: Store) -> Sessions {
        Sessions { store, cache: Mutex::default() }
    }

    pub async fn member(&self, token: &str) -> Found {
        let now = At::now().0;
        if let Some((member, ends, read)) = self.cache.lock().unwrap_or_else(PoisonError::into_inner).get(token)
            && now - read < CACHE_MS
            && *ends > now
        {
            return Found::Member(member.clone());
        }
        let row = match self.store.session(token).await {
            Ok(Some(row)) => row,
            Ok(None) => return Found::Gone,
            Err(error) => {
                log::warn("soft_auth_error", serde_json::json!({ "error": format!("{error:?}") }));
                return Found::Unknown;
            }
        };
        if row.expires_at.0 <= now {
            return Found::Gone;
        }
        let member = Member {
            id: row.user_id,
            name: row.name.filter(|name| !name.is_empty()).unwrap_or_else(|| "Player".to_owned()),
            image: row.image.filter(|image| !image.is_empty()),
        };
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        if cache.len() >= CACHE_MOST {
            cache.retain(|_, (_, ends, read)| now - *read < CACHE_MS && *ends > now);
            if cache.len() >= CACHE_MOST {
                cache.clear();
            }
        }
        cache.insert(token.to_owned(), (member.clone(), row.expires_at.0, now));
        Found::Member(member)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// `hashEvents` of `lib/shared/realtime/protocol.ts`.
    fn hash(input: &str, offset: u32) -> String {
        let hash = input.encode_utf16().fold(offset, |h, c| (h ^ u32::from(c)).wrapping_mul(16_777_619));
        format!("{hash:08x}")
    }

    #[test]
    fn the_protocols_version_is_the_pages() {
        let source =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../lib/shared/realtime/protocol.ts"))
                .unwrap();
        let list = source.split_once("PROTOCOL_EVENTS: readonly string[] = [").unwrap().1.split_once("];").unwrap().0;
        let events: Vec<&str> =
            list.lines().filter_map(|l| l.trim().strip_prefix('\'')?.split_once('\'')).map(|e| e.0).collect();
        let revision = source.split_once("PROTOCOL_REVISION = ").unwrap().1.split_once(';').unwrap().0;
        let input = format!("v{revision}\n{}", events.join("\n"));
        assert_eq!([hash(&input, 0x811c_9dc5), hash(&input, 0x0100_0193)].concat(), PROTOCOL_VERSION);
    }

    #[test]
    fn only_another_version_is_turned_away() {
        assert_eq!(outdated(&json!({}), false), None);
        assert_eq!(outdated(&json!({}), true), Some(String::new()));
        assert_eq!(outdated(&json!({ "protocol": PROTOCOL_VERSION }), true), None);
        assert_eq!(outdated(&json!({ "protocol": "old" }), false), Some("old".into()));
    }
}
