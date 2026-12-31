//! What a session is started with that needs no browser (`mp/index.ts`): the content hash, ids and the block list.
//! The browser's wiring is `host::mp_session`.

use super::value::Value;
use crate::engine::pack;
use crate::net::limits::{MP_PROTOCOL_VERSION, balatro};

/// `<core sha12><mp sha12>-v<protocol>`. None when the build's pack list is unreadable.
pub fn content_hash() -> Option<String> {
    let packs = pack::packs()?;
    let mp = packs.mp.as_ref().map_or_else(|| "0".repeat(12), |p| p.sha256.chars().take(12).collect());
    let core: String = packs.core.sha256.chars().take(12).collect();
    let hash = [core.as_str(), &mp, "-v", &MP_PROTOCOL_VERSION.to_string()].concat();
    balatro::is_content_hash(&hash).then_some(hash)
}

/// A run id from CSPRNG bytes.
pub fn random_id(bytes: [u8; 12]) -> String {
    const ABC: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    bytes.iter().map(|&b| char::from(ABC[usize::from(b % 36)])).collect()
}

/// The ids of `GET /api/moderation/block` (`{blocked: string[]}`); none on any failure.
pub fn parse_blocked(body: &str) -> Vec<String> {
    Value::parse(body)
        .as_ref()
        .and_then(|v| v.get("blocked"))
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_ids_and_block_list() {
        let hash = content_hash().unwrap();
        assert!(hash.ends_with("-v1") && balatro::is_content_hash(&hash), "{hash}");
        assert_eq!(random_id([0, 1, 25, 26, 35, 36, 255, 2, 3, 4, 5, 6]), "abz09adcdefg");
        assert_eq!(parse_blocked(r#"{"blocked":["a",1,"b"]}"#), ["a", "b"]);
        assert_eq!(parse_blocked("nonsense"), Vec::<String>::new());
    }
}
