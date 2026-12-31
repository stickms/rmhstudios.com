//! ICE servers (`ice-core.ts`, and the check `ice.ts` makes of a list from outside).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// `urls`: one string or a list, written as it was read.
#[derive(Clone, Debug, PartialEq)]
pub enum Urls {
    One(String),
    Many(Vec<String>),
}

impl Urls {
    pub fn list(&self) -> &[String] {
        match self {
            Self::One(url) => std::slice::from_ref(url),
            Self::Many(urls) => urls,
        }
    }
}

impl Serialize for Urls {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::One(url) => url.serialize(to),
            Self::Many(urls) => urls.serialize(to),
        }
    }
}

/// Read by `kit::json` only.
impl<'de> Deserialize<'de> for Urls {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = kit::json::Raw::deserialize(from)?.0;
        kit::json::read(&raw)
            .map(Self::One)
            .or_else(|| kit::json::read(&raw).map(Self::Many))
            .ok_or_else(|| serde::de::Error::custom("urls"))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IceServerConfig {
    pub urls: Urls,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// Absent is fine, null is not.
fn present<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    String::deserialize(from).map(Some)
}

/// Google's and Cloudflare's public STUN servers.
pub fn default_ice_servers() -> Vec<IceServerConfig> {
    let urls = ["stun:stun.l.google.com:19302", "stun:stun.cloudflare.com:3478"];
    vec![IceServerConfig { urls: Urls::Many(urls.map(String::from).to_vec()), username: None, credential: None }]
}

/// Whether a list has a TURN server (the wait before the hub relay is longer then).
pub fn has_turn(servers: &[IceServerConfig]) -> bool {
    servers.iter().any(|s| s.urls.list().iter().any(|u| u.starts_with("turn:") || u.starts_with("turns:")))
}

/// `^(stun|stuns|turn|turns):[^\s]{1,250}$`, counted and spaced as script does.
fn ice_url(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once(':') else {
        return false;
    };
    let space = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}';
    matches!(scheme, "stun" | "stuns" | "turn" | "turns")
        && (1..=250).contains(&rest.encode_utf16().count())
        && !rest.chars().any(space)
}

/// The bounds of `zIceServers`.
pub fn valid_ice_servers(list: &[IceServerConfig]) -> bool {
    let short = |s: &Option<String>| s.as_ref().is_none_or(|s| s.encode_utf16().count() <= 256);
    list.len() <= 8
        && list.iter().all(|s| {
            (1..=8).contains(&s.urls.list().len())
                && s.urls.list().iter().all(|u| ice_url(u))
                && short(&s.username)
                && short(&s.credential)
        })
}

/// A list as it came from outside, or None.
pub fn parse_ice_servers(text: &str) -> Option<Vec<IceServerConfig>> {
    if !super::wire::is_json(text) {
        return None;
    }
    kit::json::read::<Vec<IceServerConfig>>(text).filter(|list| valid_ice_servers(list))
}

/// The hub's list when it is valid and not empty, else the public STUN defaults.
pub fn resolve_ice_servers(from_hub: Option<&str>) -> Vec<IceServerConfig> {
    from_hub.and_then(parse_ice_servers).filter(|list| !list.is_empty()).unwrap_or_else(default_ice_servers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_a_valid_non_empty_hub_list() {
        let hub = r#"[{"urls":["turn:t.example:3478"],"username":"u","credential":"p","more":1}]"#;
        let list = resolve_ice_servers(Some(hub));
        assert_eq!(
            kit::json::write(&list).unwrap(),
            r#"[{"urls":["turn:t.example:3478"],"username":"u","credential":"p"}]"#
        );
        assert!(has_turn(&list));
        assert!(!has_turn(&default_ice_servers()));
        for bad in [None, Some("[]"), Some(r#"[{"urls":"ftp:x"}]"#), Some("nope")] {
            assert_eq!(resolve_ice_servers(bad), default_ice_servers(), "{bad:?}");
        }
        assert_eq!(parse_ice_servers(r#"[{"urls":"stun:a"}]"#).unwrap()[0].urls, Urls::One("stun:a".into()));
    }

    #[test]
    fn refuses_what_the_schema_does() {
        let long = format!(r#"[{{"urls":"stun:a","username":"{}"}}]"#, "x".repeat(257));
        let nine = format!("[{}]", [r#"{"urls":"stun:a"}"#; 9].join(","));
        for bad in [
            r#"{}"#,
            r#"[{}]"#,
            r#"[{"urls":[]}]"#,
            r#"[{"urls":1}]"#,
            r#"[{"urls":"stun:a b"}]"#,
            r#"[{"urls":"stun:"}]"#,
            r#"[{"urls":"stun:a","username":null}]"#,
            r#"[{"urls":"stun:a","x":[,]}]"#,
            &long,
            &nine,
        ] {
            assert_eq!(parse_ice_servers(bad), None, "{bad}");
        }
    }
}
