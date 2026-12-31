//! Discord's word on which voice channel an Activity instance runs in (`server/shared/discord-instance.ts`).

use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Value, json};

use crate::auth::Cache;
use crate::limit::Limiter;
use crate::log;

const MEMBERS_TTL_MS: u64 = 30_000;
const UNKNOWN_TTL_MS: u64 = 60_000;
const REFRESH_AFTER_MS: u64 = 5_000;

/// Guild and channel.
pub type Location = (Option<String>, String);

#[derive(Clone)]
struct Members {
    users: Vec<String>,
    location: Option<Location>,
    at: u64,
}

#[derive(Default)]
struct State {
    members: Cache<Members>,
    unknown: Cache<()>,
    budget: Limiter,
}

pub struct Instances {
    app_id: String,
    bot_token: String,
    http: reqwest::Client,
    state: Mutex<State>,
}

/// Where Discord says the instance runs, if this user is in it.
pub fn read_instance(body: &Value) -> Option<(Vec<String>, Option<Location>)> {
    let users = body["users"].as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect();
    let location = &body["location"];
    let channel = location["channel_id"].as_str().filter(|c| !c.is_empty());
    let guild = location["guild_id"].as_str().filter(|g| !g.is_empty()).map(str::to_owned);
    Some((users, channel.map(|c| (guild, c.to_owned()))))
}

impl Instances {
    /// With no application id or bot token, voice auto-join is off and players join by code.
    pub fn new(app_id: String, bot_token: String) -> Self {
        if app_id.is_empty() || bot_token.is_empty() {
            log::warn("rmhbox_voice_auto_join_disabled", Value::Null);
        }
        let http = reqwest::Client::builder().timeout(Duration::from_secs(5)).build().unwrap_or_default();
        Self { app_id, bot_token, http, state: Mutex::default() }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Fails closed: None unless Discord lists the user in the instance.
    pub async fn locate(&self, discord_id: &str, instance_id: &str) -> Option<Location> {
        if self.app_id.is_empty() || self.bot_token.is_empty() {
            return None;
        }
        let now = log::now_ms();
        let listed = |m: &Members| m.users.iter().any(|u| u == discord_id);
        {
            let mut state = self.state();
            if state.unknown.get(instance_id, now).is_some() {
                return None;
            }
            if let Some(cached) = state.members.get(instance_id, now) {
                if listed(&cached) {
                    return cached.location;
                }
                if now - cached.at < REFRESH_AFTER_MS {
                    return None;
                }
            }
            if !state.budget.check(discord_id, "instance:lookup", 20, 60_000, now) {
                log::warn("rmhbox_voice_channel_unverified", json!({ "reason": "over_budget" }));
                return None;
            }
        }
        let mut url = reqwest::Url::parse("https://discord.com/api/v10/applications").ok()?;
        url.path_segments_mut().ok()?.extend([&self.app_id, "activity-instances", instance_id]);
        let response = self.http.get(url).header("Authorization", format!("Bot {}", self.bot_token)).send().await;
        let unavailable = |status: Option<u16>| {
            log::warn("rmhbox_voice_channel_unverified", json!({ "reason": "unavailable", "status": status }));
        };
        let Ok(response) = response else {
            unavailable(None);
            return None;
        };
        let status = response.status().as_u16();
        if matches!(status, 401 | 403 | 429) || status >= 500 {
            unavailable(Some(status));
            return None;
        }
        let found = if response.status().is_success() {
            let body: Value = response.json().await.ok()?;
            read_instance(&body)
        } else {
            None
        };
        let Some((users, location)) = found else {
            if !(200..300).contains(&status) {
                self.state().unknown.set(instance_id, (), now + UNKNOWN_TTL_MS, now);
            }
            return None;
        };
        let members = Members { users, location, at: now };
        let answer = listed(&members).then(|| members.location.clone()).flatten();
        self.state().members.set(instance_id, members, now + MEMBERS_TTL_MS, now);
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_channel_is_discords_word() {
        let body = json!({ "users": ["1", 2], "location": { "channel_id": "c", "guild_id": "g" } });
        assert_eq!(read_instance(&body), Some((vec!["1".into()], Some((Some("g".into()), "c".into())))));
        assert_eq!(read_instance(&json!({ "users": [] })), Some((Vec::new(), None)));
        assert_eq!(read_instance(&json!({})), None);
    }
}
