//! Steam: every form of an account's id that people paste (`lib/steam/ids.ts`), and the Steam Web API and public
//! profile pages (`lib/steam/web-api.server.ts`).
//!
//! The key travels in the query string, so no URL is ever logged or returned: errors name the method and the status.

use std::collections::HashMap;
use std::time::Duration;

use bytes::Bytes;
use http::{Request, StatusCode, header};
use http_body_util::Full;
use serde::Serialize;

use crate::js::{self, Json};
use crate::outbound;

/// SteamID64 of account id 0 (individual account, public universe).
pub const STEAM64_BASE: u64 = 76_561_197_960_265_728;
pub const MAX_ACCOUNT_ID: u64 = 4_294_967_295;
const INVITE_ALPHABET: &str = "bcdfghjkmnpqrtvw";

/// The form an id was written in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Account,
    Steam64,
    Steam3,
    Steam2,
    ProfileLink,
    InviteLink,
    /// A custom profile name that Steam resolved.
    Vanity,
}

impl Form {
    pub fn name(self) -> &'static str {
        match self {
            Form::Account => "account",
            Form::Steam64 => "steam64",
            Form::Steam3 => "steam3",
            Form::Steam2 => "steam2",
            Form::ProfileLink => "profile-link",
            Form::InviteLink => "invite-link",
            Form::Vanity => "vanity",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    Account {
        account_id: u32,
        via: Form,
    },
    /// A custom profile link: needs Steam to resolve.
    Vanity(String),
    /// Free text. `vanity` is set when it could also be a custom profile name.
    Name {
        query: String,
        vanity: Option<String>,
    },
    Empty,
}

fn is_account_id(n: u64) -> Option<u32> {
    u32::try_from(n).ok().filter(|n| *n > 0)
}

fn all_digits(text: &str, length: std::ops::RangeInclusive<usize>) -> Option<u64> {
    (length.contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

pub fn steam64_to_account_id(id64: &str) -> Option<u32> {
    is_account_id(all_digits(id64, 17..=17)?.checked_sub(STEAM64_BASE)?)
}

pub fn account_id_to_steam64(account_id: u32) -> String {
    (u64::from(account_id) + STEAM64_BASE).to_string()
}

pub fn account_id_to_steam3(account_id: u32) -> String {
    format!("[U:1:{account_id}]")
}

/// The legacy SteamID2 spelling, universe 1.
pub fn account_id_to_steam2(account_id: u32) -> String {
    format!("STEAM_1:{}:{}", account_id % 2, account_id / 2)
}

pub fn profile_url_for(account_id: u32) -> String {
    format!("https://steamcommunity.com/profiles/{}", account_id_to_steam64(account_id))
}

/// A quick-invite code (`s.team/p/<code>`): hex digits written with Steam's sixteen letters.
pub fn invite_code_to_account_id(code: &str) -> Option<u32> {
    let letters: String = code.to_lowercase().chars().filter(|c| *c != '-').collect();
    if !(1..=8).contains(&letters.len()) {
        return None;
    }
    let n = letters.chars().try_fold(0u64, |n, c| Some(n * 16 + INVITE_ALPHABET.find(c)? as u64))?;
    is_account_id(n)
}

pub fn account_id_to_invite_code(account_id: u32) -> String {
    let letters: String = format!("{account_id:x}")
        .chars()
        .filter_map(|d| INVITE_ALPHABET.chars().nth(d.to_digit(16)? as usize))
        .collect();
    match letters.len() {
        0..=4 => letters,
        n => format!("{}-{}", &letters[..n - 4], &letters[n - 4..]),
    }
}

/// Steam's own rule for a custom profile name: 2 to 32 letters, digits, `_` or `-` (`VANITY_RE`).
pub fn is_vanity(text: &str) -> bool {
    (2..=32).contains(&text.len()) && text.bytes().all(is_vanity_byte)
}

fn is_vanity_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

/// What follows the first of `starts` that `read` accepts, letters in either case. A regular expression without `^`.
fn after<'a, T>(input: &'a str, starts: &[&str], read: impl Fn(&'a str) -> Option<T>) -> Option<T> {
    let low = input.to_ascii_lowercase();
    (0..low.len()).find_map(|at| {
        let start = starts.iter().find(|start| low.as_bytes()[at..].starts_with(start.as_bytes()))?;
        read(&input[at + start.len()..])
    })
}

/// The run of bytes `keep` takes, when its length is in range and `[/?#]` or the end follows it.
fn segment(text: &str, length: std::ops::RangeInclusive<usize>, keep: impl Fn(u8) -> bool) -> Option<&str> {
    let end = text.bytes().position(|b| !keep(b)).unwrap_or(text.len());
    let ends = matches!(text.as_bytes().get(end), None | Some(b'/' | b'?' | b'#'));
    (ends && length.contains(&end)).then(|| &text[..end])
}

fn prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.get(..prefix.len()).filter(|start| start.eq_ignore_ascii_case(prefix))?;
    text.get(prefix.len()..)
}

/// Read whatever was typed or pasted (`parseSteamId`).
pub fn parse_steam_id(raw: &str) -> Parsed {
    let input = js::trim(raw);
    if input.is_empty() {
        return Parsed::Empty;
    }
    let account = |n: Option<u32>, via| n.map(|account_id| Parsed::Account { account_id, via });
    let query = || js::head(input, 64).to_owned();
    let name = || Parsed::Name { query: query(), vanity: None };

    let bare = input.strip_prefix('[').unwrap_or(input);
    let bare = bare.strip_suffix(']').unwrap_or(bare);
    if let Some(n) = prefix_ci(bare, "U:1:").and_then(|digits| all_digits(digits, 1..=10)) {
        return account(is_account_id(n), Form::Steam3).unwrap_or_else(name);
    }

    if let Some(rest) = prefix_ci(input, "STEAM_")
        && let [universe, y, z] = rest.split(':').collect::<Vec<_>>()[..]
        && matches!(universe, "0" | "1" | "2" | "3" | "4" | "5")
        && matches!(y, "0" | "1")
        && let Some(z) = all_digits(z, 1..=10)
    {
        return account(is_account_id(z * 2 + u64::from(y == "1")), Form::Steam2).unwrap_or_else(name);
    }

    let digit = |b: u8| b.is_ascii_digit();
    let profile = after(input, &["steamcommunity.com/profiles/", "steamidpage/"], |rest| segment(rest, 17..=17, digit));
    if let Some(hit) = account(profile.and_then(steam64_to_account_id), Form::ProfileLink) {
        return hit;
    }
    let mini = after(input, &["steamcommunity.com/miniprofile/"], |rest| segment(rest, 1..=10, digit));
    if let Some(hit) = account(mini.and_then(|n| is_account_id(n.parse().ok()?)), Form::ProfileLink) {
        return hit;
    }
    let letter = |b: u8| b.is_ascii_alphabetic() || b == b'-';
    let invite = after(input, &["s.team/p/"], |rest| segment(rest, 1..=12, letter));
    if let Some(hit) = account(invite.and_then(invite_code_to_account_id), Form::InviteLink) {
        return hit;
    }
    if let Some(vanity) = after(input, &["steamcommunity.com/id/"], |rest| segment(rest, 2..=32, is_vanity_byte)) {
        return Parsed::Vanity(vanity.to_owned());
    }

    // Anyone's link that ends in an id (a tracker's /player/123456): read the id.
    if prefix_ci(input, "http://").or_else(|| prefix_ci(input, "https://")).is_some() {
        let path = input.strip_suffix('/').unwrap_or(input);
        if let Some((_, last)) = path.rsplit_once('/')
            && all_digits(last, 1..=17).is_some()
        {
            return parse_steam_id(last);
        }
    }

    if let Some(hit) = account(steam64_to_account_id(input), Form::Steam64) {
        return hit;
    }
    if let Some(hit) = account(all_digits(input, 1..=10).and_then(is_account_id), Form::Account) {
        return hit;
    }
    Parsed::Name { query: query(), vanity: is_vanity(input).then(|| input.to_owned()) }
}

/// Identifies the client without saying who runs it.
const USER_AGENT: &str = "rmh-steam/1.0";
const PATIENCE: Duration = Duration::from_secs(10);
const MOST_BYTES: usize = 4 << 20;

#[derive(Debug)]
pub struct SteamApiError {
    pub message: String,
    pub status: Option<u16>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummary {
    pub account_id: u32,
    #[serde(rename = "steamId64")]
    pub steam_id64: String,
    pub persona_name: Option<String>,
    /// The largest avatar Steam gives (184 px), else a smaller one.
    pub avatar: Option<String>,
    pub profile_url: Option<String>,
    pub country_code: Option<String>,
    /// 1 private, 3 public.
    pub visibility: Option<f64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Resolved {
    pub account_id: u32,
    pub steam_id64: String,
    pub via: Form,
}

/// Where Steam is and the key. A test points it at this machine.
pub struct Steam {
    api: String,
    community: String,
    key: Option<String>,
}

impl Steam {
    pub fn from_env() -> Steam {
        let key = std::env::var("STEAM_API_KEY").ok().map(|k| js::trim(&k).to_owned()).filter(|k| !k.is_empty());
        Steam { api: "https://api.steampowered.com".into(), community: "https://steamcommunity.com".into(), key }
    }

    async fn get(url: &str, accept: Option<&str>) -> Option<(StatusCode, Option<String>, Option<Bytes>)> {
        let mut request = Request::get(url).header(header::USER_AGENT, USER_AGENT);
        if let Some(accept) = accept {
            request = request.header(header::ACCEPT, accept);
        }
        let response = outbound::send(request.body(Full::default()).ok()?, PATIENCE).await.ok()?;
        let status = response.status();
        let location = response.headers().get(header::LOCATION).and_then(|l| l.to_str().ok()).map(str::to_owned);
        let body = match status.is_success() {
            true => outbound::read(response.into_body(), MOST_BYTES, PATIENCE).await.ok(),
            false => None,
        };
        Some((status, location, body))
    }

    /// Reads one Web API method.
    async fn json(&self, method: &str, name: &str, value: &str, key: &str) -> Result<Json, SteamApiError> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("key", key)
            .append_pair(name, value)
            .finish();
        let failed = |message: String, status| SteamApiError { message, status };
        let url = format!("{}/{method}?{query}", self.api);
        let (status, _, body) = Self::get(&url, Some("application/json"))
            .await
            .ok_or_else(|| failed(format!("steam web api unreachable: {method}"), None))?;
        if !status.is_success() {
            return Err(failed(format!("steam web api {}", status.as_u16()), Some(status.as_u16())));
        }
        body.and_then(|body| Json::parse(&body))
            .ok_or_else(|| failed(format!("steam web api did not answer with JSON: {method}"), None))
    }

    /// `getPlayerSummaries`: by account id, 100 at a time. An account Steam does not know is absent.
    pub async fn player_summaries(&self, account_ids: &[u32]) -> Result<HashMap<u32, PlayerSummary>, SteamApiError> {
        let key = self.key.as_deref().ok_or(SteamApiError { message: "no steam api key".into(), status: None })?;
        let mut out = HashMap::new();
        for chunk in account_ids.chunks(100) {
            let ids: Vec<String> = chunk.iter().map(|id| account_id_to_steam64(*id)).collect();
            let data = self.json("ISteamUser/GetPlayerSummaries/v2/", "steamids", &ids.join(","), key).await?;
            let players = data.get("response").and_then(|r| r.get("players")).and_then(Json::as_array);
            for row in players.unwrap_or_default() {
                let text = |name: &str| row.get(name).and_then(Json::as_str).filter(|s| !s.is_empty());
                let steam_id64 = row.get("steamid").and_then(Json::as_str).unwrap_or_default();
                let Some(account_id) = steam64_to_account_id(steam_id64) else { continue };
                let summary = PlayerSummary {
                    account_id,
                    steam_id64: steam_id64.to_owned(),
                    persona_name: text("personaname").map(str::to_owned),
                    avatar: text("avatarfull")
                        .or_else(|| text("avatarmedium"))
                        .or_else(|| text("avatar"))
                        .map(str::to_owned),
                    profile_url: text("profileurl").map(str::to_owned),
                    country_code: text("loccountrycode").map(str::to_owned),
                    visibility: row.get("communityvisibilitystate").and_then(Json::as_f64),
                };
                out.insert(account_id, summary);
            }
        }
        Ok(out)
    }

    /// `resolveVanityUrl`: asks the Web API with the key; without one, or when it is down, reads the profile's XML.
    pub async fn resolve_vanity_url(&self, vanity: &str) -> Option<u32> {
        if !is_vanity(vanity) {
            return None;
        }
        if let Some(key) = &self.key
            && let Ok(data) = self.json("ISteamUser/ResolveVanityURL/v1/", "vanityurl", vanity, key).await
            && let Some(response) = data.get("response")
        {
            let success = response.get("success").and_then(Json::as_f64);
            let id = response.get("steamid").and_then(Json::as_str).filter(|id| !id.is_empty());
            if success == Some(1.0)
                && let Some(id) = id
            {
                return steam64_to_account_id(id);
            }
            if success == Some(42.0) {
                return None; // Steam's "no match"
            }
        }
        // `is_vanity` leaves nothing to encode.
        let mut url = format!("{}/id/{vanity}/?xml=1", self.community);
        for _ in 0..4 {
            let Some((status, location, body)) = Self::get(&url, None).await else {
                eprintln!("[steam] profile xml unreachable");
                return None;
            };
            if status.is_redirection() {
                // Only within the site that was asked.
                let next = url::Url::parse(&url).ok()?.join(&location?).ok()?;
                let home = url::Url::parse(&self.community).ok()?;
                if next.origin() != home.origin() {
                    return None;
                }
                url = next.into();
                continue;
            }
            let body = body?;
            let xml = String::from_utf8_lossy(&body);
            let xml = js::head(&xml, 20_000);
            let id = xml.match_indices("<steamID64>").find_map(|(at, open)| {
                let rest = &xml[at + open.len()..];
                rest.get(17..)?
                    .starts_with("</steamID64>")
                    .then(|| &rest[..17])
                    .filter(|id| id.bytes().all(|b| b.is_ascii_digit()))
            })?;
            return steam64_to_account_id(id);
        }
        None
    }

    /// `resolveSteamAccount`: anything a person pastes to one account. A bare word is tried as a custom profile name
    /// unless `bare_names` is false.
    pub async fn resolve_account(&self, input: &str, bare_names: bool) -> Option<Resolved> {
        let found = |account_id, via| Resolved { account_id, steam_id64: account_id_to_steam64(account_id), via };
        let vanity = match parse_steam_id(input) {
            Parsed::Account { account_id, via } => return Some(found(account_id, via)),
            Parsed::Vanity(vanity) => vanity,
            Parsed::Name { vanity: Some(vanity), .. } if bare_names => vanity,
            _ => return None,
        };
        Some(found(self.resolve_vanity_url(&vanity).await?, Form::Vanity))
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    const ID: u32 = 399_289_886;
    const ID64: &str = "76561198359555614";

    /// `lib/steam/__tests__/ids.test.ts`.
    #[test]
    fn ids_are_converted_between_their_spellings() {
        assert_eq!(steam64_to_account_id(ID64), Some(ID));
        assert_eq!(account_id_to_steam64(ID), ID64);
        assert_eq!(steam64_to_account_id("76561197960265728"), None);
        assert_eq!(steam64_to_account_id("12345678901234567"), None);
        assert_eq!(account_id_to_steam3(ID), "[U:1:399289886]");
        assert_eq!(account_id_to_steam2(ID), "STEAM_1:0:199644943");
        assert_eq!(account_id_to_steam2(ID + 1), "STEAM_1:1:199644943");
        assert_eq!(profile_url_for(ID), format!("https://steamcommunity.com/profiles/{ID64}"));
        assert_eq!(account_id_to_invite_code(ID), "ckrr-pvcv");
        assert_eq!(invite_code_to_account_id("ckrr-pvcv"), Some(ID));
        assert_eq!(invite_code_to_account_id("CKRRPVCV"), Some(ID));
        for n in [1, 15, 16, 65535, u32::MAX] {
            assert_eq!(invite_code_to_account_id(&account_id_to_invite_code(n)), Some(n));
        }
        assert_eq!(invite_code_to_account_id("abc"), None);
    }

    #[test]
    fn every_form_is_read() {
        for (input, via) in [
            ("399289886", Form::Account),
            (ID64, Form::Steam64),
            ("[U:1:399289886]", Form::Steam3),
            ("U:1:399289886", Form::Steam3),
            ("STEAM_1:0:199644943", Form::Steam2),
            ("STEAM_0:0:199644943", Form::Steam2),
            ("https://steamcommunity.com/profiles/76561198359555614/", Form::ProfileLink),
            ("steamcommunity.com/profiles/76561198359555614", Form::ProfileLink),
            ("https://steamcommunity.com/profiles/76561198359555614/games/?tab=all", Form::ProfileLink),
            ("steam://url/SteamIDPage/76561198359555614", Form::ProfileLink),
            ("https://steamcommunity.com/miniprofile/399289886", Form::ProfileLink),
            ("https://s.team/p/ckrr-pvcv", Form::InviteLink),
            ("https://rmhstudios.com/deadlock/player/399289886", Form::Account),
        ] {
            assert_eq!(parse_steam_id(input), Parsed::Account { account_id: ID, via }, "{input}");
        }
        assert_eq!(parse_steam_id("STEAM_1:1:199644943"), Parsed::Account { account_id: ID + 1, via: Form::Steam2 });
    }

    #[test]
    fn names_and_what_is_no_account() {
        assert_eq!(parse_steam_id("https://steamcommunity.com/id/some_name/"), Parsed::Vanity("some_name".into()));
        assert_eq!(parse_steam_id("steamcommunity.com/id/gabelogannewell"), Parsed::Vanity("gabelogannewell".into()));
        let name =
            |query: &str, vanity: Option<&str>| Parsed::Name { query: query.into(), vanity: vanity.map(Into::into) };
        assert_eq!(parse_steam_id("keenan_99"), name("keenan_99", Some("keenan_99")));
        assert_eq!(parse_steam_id("C9 avg"), name("C9 avg", None));
        assert_eq!(parse_steam_id("0"), name("0", None));
        assert_eq!(parse_steam_id("  "), Parsed::Empty);
        for input in ["[U:1:0]", "4294967296", "12345678901234567"] {
            assert!(matches!(parse_steam_id(input), Parsed::Name { .. }), "{input}");
        }
    }

    /// Steam on this machine: answers by the path it is asked.
    async fn fake(key: Option<&str>, reply: fn(&str) -> (u16, String)) -> Steam {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut asked = vec![0; 8192];
                let n = stream.read(&mut asked).await.unwrap_or(0);
                let path = String::from_utf8_lossy(&asked[..n]).split(' ').nth(1).unwrap_or("/").to_owned();
                let (status, body) = reply(&path);
                let head =
                    format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(format!("{head}{body}").as_bytes()).await;
            }
        });
        Steam { api: base.clone(), community: base, key: key.map(Into::into) }
    }

    #[tokio::test]
    async fn profiles_and_custom_names_are_asked_of_steam() {
        let steam = fake(Some("k"), |path| {
            if path.contains("GetPlayerSummaries") {
                let players = r#"{"response":{"players":[{"steamid":"76561198359555614","personaname":"N","avatar":"a","avatarfull":"","communityvisibilitystate":3},{"steamid":"1"}]}}"#;
                (200, players.into())
            } else if path.contains("vanityurl=nobody") {
                (200, r#"{"response":{"success":42}}"#.into())
            } else if path.contains("ResolveVanityURL") {
                (500, String::new())
            } else {
                (200, "<profile><steamID64>76561198359555614</steamID64></profile>".into())
            }
        })
        .await;
        let found = steam.player_summaries(&[ID]).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[&ID].avatar.as_deref(), found[&ID].visibility), (Some("a"), Some(3.0)));
        assert_eq!(steam.resolve_vanity_url("nobody").await, None);
        // The API is down: the profile's XML says.
        let expected = Resolved { account_id: ID, steam_id64: ID64.into(), via: Form::Vanity };
        assert_eq!(steam.resolve_account("someone", true).await, Some(expected));
        assert_eq!(steam.resolve_account("someone", false).await, None);
        assert_eq!(steam.resolve_vanity_url("../x").await, None);
    }

    #[tokio::test]
    async fn without_a_key_and_when_steam_fails() {
        let steam = fake(None, |_| (503, String::new())).await;
        assert_eq!(steam.player_summaries(&[1]).await.unwrap_err().message, "no steam api key");
        assert_eq!(steam.resolve_vanity_url("someone").await, None);
        let steam = fake(Some("secret"), |_| (503, String::new())).await;
        let error = steam.player_summaries(&[1]).await.unwrap_err();
        assert_eq!((error.message.as_str(), error.status), ("steam web api 503", Some(503)));
    }
}
