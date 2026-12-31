//! What the hub asks the site's other processes: the web tier to send an automatic reply
//! (`server/socket-server/call-auto-reply.ts`), and the Node hub who is in a party, which only it knows.

use std::time::Duration;

use serde_json::{Value, json};

use crate::config::Config;
use crate::log;

pub struct Outside {
    http: reqwest::Client,
    web: String,
    node: Option<String>,
    secret: Option<String>,
}

impl Outside {
    pub fn new(config: &Config) -> Outside {
        Outside {
            http: reqwest::Client::builder().timeout(Duration::from_secs(15)).build().unwrap_or_default(),
            web: config.web_url.clone(),
            node: config.node_url.clone(),
            secret: config.secret.clone(),
        }
    }

    pub fn secret(&self) -> Option<&str> {
        self.secret.as_deref()
    }

    /// Nothing waits for it: a missing reply must not hold a call up.
    pub fn auto_reply(&self, caller: &str, callee: &str, trigger: &str) {
        let Some(secret) = &self.secret else { return };
        let request = self
            .http
            .post(format!("{}/api/internal/call-auto-reply", self.web))
            .header("x-internal-secret", secret)
            .json(&json!({ "callerId": caller, "calleeId": callee, "trigger": trigger }));
        tokio::spawn(async move {
            match request.send().await {
                Ok(answer) if answer.status().is_success() => {}
                Ok(answer) => log::warn("call_auto_reply_http", json!({ "status": answer.status().as_u16() })),
                Err(error) => log::warn("call_auto_reply_failed", json!({ "error": error.without_url().to_string() })),
            }
        });
    }

    /// Whether the member is in the party, or None when the Node hub cannot say.
    pub async fn party_member(&self, party: &str, user_id: &str) -> Option<bool> {
        let (node, secret) = (self.node.as_ref()?, self.secret.as_ref()?);
        let request = self
            .http
            .get(format!("{node}/internal/party-member"))
            .query(&[("partyId", party), ("userId", user_id)])
            .header("x-internal-secret", secret)
            .timeout(Duration::from_secs(3));
        let answer = async { request.send().await?.error_for_status()?.json::<Value>().await };
        match answer.await {
            Ok(body) => body.get("member").and_then(Value::as_bool),
            Err(error) => {
                log::warn("party_member_check_failed", json!({ "error": error.without_url().to_string() }));
                None
            }
        }
    }
}
