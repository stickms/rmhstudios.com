//! The Deadlock tracker's data (`features/deadlock/engine/*.server.ts`): the community Deadlock API and Steam, the
//! stored games, and what is made of both. The community API is a place the site names, so it is asked with
//! `outbound::send`; its host is fixed and only numbers and an escaped search go into an address.

pub mod advisor;
pub mod assets;
pub mod briefing;
pub mod builds;
pub mod meta;
pub mod read;
pub mod screen;
pub mod stats;
pub mod store;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

use bytes::Bytes;
use http::{Request, header};
use http_body_util::Full;
use serde::{Deserialize, Serialize};

use crate::fail::Fail;
use crate::js::{self, Json};
use crate::outbound;
use crate::reply::Reply;
use crate::steam::Steam;

/// What the Vite build knows of the tracker (`scripts/web-rs/bridge.ts`).
#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Catalogue {
    /// `ART_BASE`: where the repo's own art is served.
    pub art_base: String,
    /// `HERO_ART`: a hero's name and file slug by its id.
    pub heroes: BTreeMap<u32, (String, String)>,
    /// `RANK_ART_TIERS`.
    pub ranks: Vec<u32>,
    /// `ITEM_ART`.
    pub items: HashSet<u64>,
    /// `Intl.DisplayNames(['en'])` of the two-letter codes it knows.
    pub languages: HashMap<String, String>,
}

/// Why the community API gave nothing: an `UpstreamError`, or what is a 500 in Node.
#[derive(Debug)]
pub enum Up {
    Api { message: String, status: Option<u16> },
    Other(Fail),
}

fn refusal() -> Box<Reply> {
    let text = "The Deadlock stats service is not answering. Try again in a few minutes.";
    Box::new(Reply::code(503, "DEADLOCK_UPSTREAM_UNAVAILABLE", text))
}

/// An `UpstreamError` is the 503 of `upstream()`. One for a 404 is told apart, for those who make "not there" of it, by
/// being `Thrown`: the two differ only under an `Idempotency-Key`, which no endpoint here takes.
impl From<Up> for Fail {
    fn from(up: Up) -> Fail {
        match up {
            Up::Api { status: Some(404), .. } => Fail::Thrown(refusal()),
            Up::Api { .. } => Fail::Refused(refusal()),
            Up::Other(fail) => fail,
        }
    }
}

impl From<Fail> for Up {
    fn from(fail: Fail) -> Up {
        Up::Other(fail)
    }
}

/// `err instanceof UpstreamError && err.status === 404`.
pub fn is_missing(fail: &Fail) -> bool {
    matches!(fail, Fail::Thrown(reply) if reply.body == refusal().body)
}

pub fn not_found_upstream() -> Fail {
    Up::Api { message: "not found".into(), status: Some(404) }.into()
}

/// Where the community API and Steam are.
pub struct Client {
    base: String,
    pub steam: Steam,
    steam_key: bool,
}

const MOST: usize = 48 << 20;

impl Client {
    pub fn from_env() -> Client {
        let set = |name: &str| std::env::var(name).ok().map(|v| js::trim(&v).to_owned()).filter(|v| !v.is_empty());
        let base = set("DEADLOCK_API_BASE_URL").unwrap_or_else(|| "https://api.deadlock-api.com".to_owned());
        Client { base, steam: Steam::from_env(), steam_key: set("STEAM_API_KEY").is_some() }
    }

    pub async fn get_json(&self, path: &str, timeout_ms: u64) -> Result<Json, Up> {
        let patience = Duration::from_millis(timeout_ms);
        let unreachable = |why: &str| Up::Api { message: format!("deadlock-api unreachable: {why}"), status: None };
        let request = Request::get(format!("{}{path}", self.base))
            .header(header::USER_AGENT, "rmh-deadlock-tracker/1.0")
            .header(header::ACCEPT, "application/json")
            .body(Full::new(Bytes::new()))
            .map_err(Fail::broke)?;
        let started = tokio::time::Instant::now();
        let response = outbound::send(request, patience).await.map_err(|_| unreachable("TypeError"))?;
        let status = response.status().as_u16();
        if status == 404 {
            return Err(Up::Api { message: "not found".into(), status: Some(404) });
        }
        if !response.status().is_success() {
            return Err(Up::Api { message: format!("deadlock-api {status}"), status: Some(status) });
        }
        let left = patience.saturating_sub(started.elapsed());
        let body = outbound::read(response.into_body(), MOST, left).await?;
        Json::parse(&body).ok_or_else(|| Up::Other(Fail::broke("deadlock-api did not answer with JSON")))
    }

    pub async fn match_history(&self, account: i64) -> Result<Vec<store::Line>, Up> {
        let data = self.get_json(&format!("/v1/players/{account}/match-history"), 45_000).await?;
        Ok(rows(Some(&data)).filter_map(match_line).collect())
    }

    pub async fn ranks(&self, accounts: &[i64]) -> Result<HashMap<i64, f64>, Up> {
        if accounts.is_empty() {
            return Ok(HashMap::new());
        }
        let data = self.get_json(&format!("/v1/players/rank?{}", ids(accounts)), 20_000).await?;
        Ok(rows(Some(&data)).map(|r| (num(r, "account_id") as i64, num(r, "badge"))).collect())
    }

    async fn community_profiles(&self, accounts: &[i64]) -> Result<HashMap<i64, SteamProfile>, Up> {
        let mut out = HashMap::new();
        for chunk in accounts.chunks(100) {
            let data = self.get_json(&format!("/v1/players/steam?{}", ids(chunk)), 20_000).await?;
            for row in rows(Some(&data)) {
                let profile = to_profile(row);
                out.insert(profile.account_id as i64, profile);
            }
        }
        Ok(out)
    }

    /// Steam's own answer when the key is set, the community API's copy for whatever Steam did not answer.
    pub async fn steam_profiles(&self, accounts: &[i64]) -> Result<HashMap<i64, SteamProfile>, Up> {
        let mut steam = HashMap::new();
        if self.steam_key {
            let asked: Vec<u32> = accounts.iter().filter_map(|id| u32::try_from(*id).ok()).collect();
            match self.steam.player_summaries(&asked).await {
                Ok(found) => {
                    for (id, p) in found {
                        steam.insert(
                            i64::from(id),
                            SteamProfile {
                                account_id: f64::from(id),
                                persona_name: p.persona_name,
                                avatar: p.avatar,
                                profile_url: p.profile_url,
                                country_code: p.country_code,
                                matches_last_30d: None,
                            },
                        );
                    }
                }
                Err(error) => eprintln!("[deadlock:steam-summaries] {}", error.message),
            }
        }
        let missing: Vec<i64> = accounts
            .iter()
            .copied()
            .filter(|id| steam.get(id).is_none_or(|p: &SteamProfile| p.avatar.is_none()))
            .collect();
        if missing.is_empty() {
            return Ok(steam);
        }
        let community = match self.community_profiles(&missing).await {
            Ok(found) => found,
            Err(error) if !steam.is_empty() => {
                eprintln!("[deadlock:community-profiles] {error:?}");
                HashMap::new()
            }
            Err(error) => return Err(error),
        };
        for (id, p) in community {
            let merged = match steam.remove(&id) {
                Some(own) => SteamProfile {
                    avatar: own.avatar.clone().or(p.avatar),
                    matches_last_30d: p.matches_last_30d,
                    ..own
                },
                None => p,
            };
            steam.insert(id, merged);
        }
        Ok(steam)
    }

    pub async fn search_steam(&self, query: &str) -> Result<Vec<SteamProfile>, Up> {
        let q = js::encode_component(js::head(query, 64));
        let path = format!("/v1/players/steam-search?search_query={q}&limit=12&min_matches_played_last_30d=0");
        Ok(rows(Some(&self.get_json(&path, 20_000).await?)).map(to_profile).collect())
    }

    pub async fn hero_stats(&self, accounts: &[i64]) -> Result<HashMap<i64, Vec<Json>>, Up> {
        let mut out: HashMap<i64, Vec<Json>> = HashMap::new();
        if accounts.is_empty() {
            return Ok(out);
        }
        let data = self.get_json(&format!("/v1/players/hero-stats?{}", ids(accounts)), 45_000).await?;
        for r in rows(Some(&data)) {
            let fields = [
                ("heroId", "hero_id"),
                ("damagePerMin", "damage_per_min"),
                ("accuracy", "accuracy"),
                ("critRate", "crit_shot_rate"),
                ("objDamagePerMin", "obj_damage_per_min"),
                ("damageMitigatedPerMin", "damage_mitigated_per_min"),
            ];
            let line = object(fields.map(|(to, from)| (to, Json::Number(num(r, from)))));
            out.entry(num(r, "account_id") as i64).or_default().push(line);
        }
        Ok(out)
    }

    /// The mates most played with, at most twelve.
    pub async fn mate_stats(&self, account: i64) -> Result<Vec<Mate>, Up> {
        let path = format!("/v1/players/{account}/mate-stats?min_matches_played=3");
        let data = self.get_json(&path, 45_000).await?;
        let mut mates: Vec<Mate> = rows(Some(&data))
            .map(|r| Mate { mate_id: num(r, "mate_id"), matches: num(r, "matches_played"), wins: num(r, "wins") })
            .filter(|m| m.mate_id > 0.0)
            .collect();
        mates.sort_by(|a, b| b.matches.total_cmp(&a.matches));
        mates.truncate(12);
        Ok(mates)
    }

    pub async fn match_metadata(&self, id: i64) -> Result<Option<Metadata>, Up> {
        Ok(parse_metadata(&self.get_json(&format!("/v1/matches/{id}/metadata"), 45_000).await?))
    }
}

fn ids(accounts: &[i64]) -> String {
    accounts.iter().map(|id| format!("account_ids={id}")).collect::<Vec<_>>().join("&")
}

/// An object with these fields, in this order.
pub fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Object(fields.into_iter().map(|(name, value)| (name.to_owned(), value)).collect())
}

// ── Reading rows defensively ──

/// The objects of a list; nothing of what is no list.
pub fn rows(value: Option<&Json>) -> impl Iterator<Item = &Json> {
    let list = value.and_then(Json::as_array).unwrap_or_default();
    list.iter().filter(|r| matches!(r, Json::Object(_) | Json::Array(_)))
}

pub fn finite(value: Option<&Json>) -> Option<f64> {
    value.and_then(Json::as_f64).filter(|n| n.is_finite())
}

pub fn num(row: &Json, name: &str) -> f64 {
    finite(row.get(name)).unwrap_or(0.0)
}

/// `str`: a text that is not empty.
pub fn text<'a>(row: &'a Json, name: &str) -> Option<&'a str> {
    row.get(name).and_then(Json::as_str).filter(|s| !s.is_empty())
}

pub fn owned(row: &Json, name: &str) -> Option<String> {
    text(row, name).map(str::to_owned)
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SteamProfile {
    pub account_id: f64,
    pub persona_name: Option<String>,
    pub avatar: Option<String>,
    pub profile_url: Option<String>,
    pub country_code: Option<String>,
    #[serde(rename = "matchesLast30d")]
    pub matches_last_30d: Option<f64>,
}

fn to_profile(r: &Json) -> SteamProfile {
    SteamProfile {
        account_id: num(r, "account_id"),
        persona_name: owned(r, "personaname"),
        avatar: owned(r, "avatarfull").or_else(|| owned(r, "avatarmedium")).or_else(|| owned(r, "avatar")),
        profile_url: owned(r, "profileurl"),
        country_code: owned(r, "countrycode"),
        matches_last_30d: finite(r.get("matches_played_last_30d")),
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Mate {
    pub mate_id: f64,
    pub matches: f64,
    pub wins: f64,
}

/// One `PlayerMatchHistoryEntry` as a match line.
fn match_line(r: &Json) -> Option<store::Line> {
    let match_id = num(r, "match_id");
    if match_id == 0.0 {
        return None;
    }
    let team = num(r, "player_team");
    let not_zero = |name: &str| finite(r.get(name)).filter(|n| *n != 0.0);
    Some(store::Line {
        account_id: None,
        match_id,
        hero_id: num(r, "hero_id"),
        started_at: num(r, "start_time"),
        duration_s: num(r, "match_duration_s"),
        game_mode: num(r, "game_mode"),
        match_mode: num(r, "match_mode"),
        team,
        won: finite(r.get("match_result")).unwrap_or(-1.0) == team,
        kills: num(r, "player_kills"),
        deaths: num(r, "player_deaths"),
        assists: num(r, "player_assists"),
        net_worth: num(r, "net_worth"),
        last_hits: num(r, "last_hits"),
        denies: num(r, "denies"),
        hero_level: num(r, "hero_level"),
        abandoned_s: not_zero("abandoned_time_s"),
        rank_badge: not_zero("ranked_display_badge"),
        rank_delta: finite(r.get("ranked_delta")),
        details: None,
    })
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    pub player_damage: f64,
    pub damage_taken: f64,
    pub healing: f64,
    pub obj_damage: f64,
    pub creep_damage: f64,
    pub neutral_damage: f64,
    pub shots_hit: f64,
    pub shots_missed: f64,
    pub hero_bullets_hit: f64,
    pub hero_bullets_crit: f64,
    pub mvp_rank: Option<f64>,
    pub items: Vec<f64>,
    pub team_badge: Option<f64>,
}

pub struct MetadataPlayer {
    pub account_id: f64,
    pub team: f64,
    pub hero_id: f64,
    pub level: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub net_worth: f64,
    pub last_hits: f64,
    pub denies: f64,
    pub abandoned: bool,
    pub details: Details,
}

pub struct Metadata {
    pub match_id: f64,
    pub started_at: f64,
    pub duration_s: f64,
    pub game_mode: f64,
    pub match_mode: f64,
    pub winning_team: f64,
    pub team_badges: [Option<f64>; 2],
    pub players: Vec<MetadataPlayer>,
}

pub fn parse_metadata(raw: &Json) -> Option<Metadata> {
    let info = raw.get("match_info").filter(|i| matches!(i, Json::Object(_) | Json::Array(_)))?;
    let badge = |name: &str| finite(info.get(name)).filter(|n| *n != 0.0);
    let team_badges = [badge("average_badge_team0"), badge("average_badge_team1")];
    let players = rows(info.get("players"))
        .map(|p| {
            let team = num(p, "team");
            let last = rows(p.get("stats")).last();
            let stat = |name: &str| last.map_or(0.0, |last| num(last, name));
            let mut items: Vec<f64> = Vec::new();
            for it in rows(p.get("items")) {
                let id = num(it, "item_id");
                // Upgrades are bought in steps; keep one of each, in purchase order.
                if num(it, "sold_time_s") == 0.0 && id > 0.0 && !items.contains(&id) {
                    items.push(id);
                }
            }
            MetadataPlayer {
                account_id: num(p, "account_id"),
                team,
                hero_id: num(p, "hero_id"),
                level: num(p, "level"),
                kills: num(p, "kills"),
                deaths: num(p, "deaths"),
                assists: num(p, "assists"),
                net_worth: num(p, "net_worth"),
                last_hits: num(p, "last_hits"),
                denies: num(p, "denies"),
                abandoned: num(p, "abandon_match_time_s") > 0.0,
                details: Details {
                    player_damage: stat("player_damage"),
                    damage_taken: stat("player_damage_taken"),
                    healing: stat("player_healing"),
                    obj_damage: stat("boss_damage"),
                    creep_damage: stat("creep_damage"),
                    neutral_damage: stat("neutral_damage"),
                    shots_hit: stat("shots_hit"),
                    shots_missed: stat("shots_missed"),
                    hero_bullets_hit: stat("hero_bullets_hit"),
                    hero_bullets_crit: stat("hero_bullets_hit_crit"),
                    mvp_rank: finite(p.get("mvp_rank")).filter(|n| *n > 0.0),
                    items,
                    team_badge: team_badges[usize::from(team == 1.0)],
                },
            }
        })
        .collect();
    Some(Metadata {
        match_id: num(info, "match_id"),
        started_at: num(info, "start_time"),
        duration_s: num(info, "duration_s"),
        game_mode: num(info, "game_mode"),
        match_mode: num(info, "match_mode"),
        winning_team: num(info, "winning_team"),
        team_badges,
        players,
    })
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// A community API on this machine that answers once.
    async fn fake(status: u16, body: &'static str) -> Client {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut asked = vec![0; 8192];
            let _ = stream.read(&mut asked).await.unwrap();
            let head = format!("HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            stream.write_all(format!("{head}{body}").as_bytes()).await.unwrap();
        });
        Client { base, steam: Steam::from_env(), steam_key: false }
    }

    #[tokio::test]
    async fn a_history_is_read_defensively() {
        let client = fake(200, r#"[{"match_id":7,"player_team":1,"match_result":1,"player_kills":"x"},{}, 3]"#).await;
        let lines = client.match_history(1).await.unwrap();
        assert_eq!((lines.len(), lines[0].won, lines[0].kills), (1, true, 0.0));
    }

    #[tokio::test]
    async fn what_is_not_there_is_told_apart() {
        let missing: Fail = fake(404, "").await.get_json("/x", 2000).await.unwrap_err().into();
        let broken: Fail = fake(500, "").await.get_json("/x", 2000).await.unwrap_err().into();
        assert!(is_missing(&missing) && !is_missing(&broken));
        assert!(matches!(broken, Fail::Refused(reply) if reply.status == 503));
    }
}
