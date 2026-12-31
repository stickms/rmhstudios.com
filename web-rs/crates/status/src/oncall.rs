//! The signed client for the off-box watchdog (go-services/pkg/oncall). The signature is checked by
//! deploy/oncall-watchdog/src/signing.ts.

use std::time::Duration;

use bytes::Bytes;
use hmac::{Hmac, KeyInit, Mac};
use http::{HeaderMap, HeaderValue, Method};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use site_svc::client::{Client, Trace};
use site_svc::gotime;

/// The Worker's floor; a shorter secret is as none.
pub const MIN_SECRET: usize = 32;

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Alert {
    pub state: String,
    pub id: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub instance: String,
    pub sev: i64,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub runbook: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attachment: Option<Attachment>,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
pub struct Attachment {
    pub name: String,
    pub content: String,
}

pub struct Oncall {
    base: String,
    secret: String,
    http: Client,
}

/// The hex HMAC-SHA256 of a message.
pub fn hmac_hex(secret: &str, parts: &[&[u8]]) -> String {
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret.as_bytes()) else { return String::new() };
    for p in parts {
        mac.update(p);
    }
    mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

/// The signature header of one request.
pub fn sign(secret: &str, ts: &str, nonce: &str, method: &str, path: &str, body: &[u8]) -> String {
    let head = format!("v1:{ts}:{nonce}:{}:{path}:", method.to_uppercase());
    format!("v1={}", hmac_hex(secret, &[head.as_bytes(), body]))
}

impl Oncall {
    /// `None` when on-call is not set up; every caller then does nothing.
    pub fn new(url: &str, secret: &str) -> Option<Oncall> {
        let url = url.trim().trim_end_matches('/');
        if !(url.starts_with("https://") || url.starts_with("http://")) || secret.len() < MIN_SECRET {
            return None;
        }
        Some(Oncall { base: url.into(), secret: secret.into(), http: Client::new() })
    }

    pub async fn heartbeat(&self, name: &str) -> Result<(), String> {
        self.send_signed(&format!("/v1/heartbeat/{name}"), Bytes::new()).await
    }

    pub async fn send(&self, alert: &Alert) -> Result<(), String> {
        self.send_signed("/v1/alert", crate::gofmt::marshal(alert).into()).await
    }

    async fn send_signed(&self, path: &str, body: Bytes) -> Result<(), String> {
        let mut last = String::new();
        for attempt in 0..2 {
            // Signed again each time: a lost answer has still spent its nonce.
            let mut n = [0u8; 16];
            getrandom::fill(&mut n).map_err(|e| e.to_string())?;
            let nonce: String = n.iter().map(|b| format!("{b:02x}")).collect();
            let ts = (gotime::unix_ms() / 1000).to_string();
            let signature = sign(&self.secret, &ts, &nonce, "POST", path, &body);
            let mut headers = HeaderMap::new();
            headers.insert("content-type", HeaderValue::from_static("application/json"));
            headers.insert("user-agent", HeaderValue::from_static("rmh-oncall-client/1"));
            headers.insert("content-length", HeaderValue::from(body.len()));
            for (name, value) in
                [("x-oncall-timestamp", &ts), ("x-oncall-nonce", &nonce), ("x-oncall-signature", &signature)]
            {
                if let Ok(v) = HeaderValue::from_str(value) {
                    headers.insert(name, v);
                }
            }
            let url = format!("{}{path}", self.base);
            let mut trace = Trace::default();
            let sent = tokio::time::timeout(
                Duration::from_secs(10),
                self.http.send(Method::POST, &url, &headers, body.clone(), false, &mut trace),
            )
            .await;
            match sent {
                Ok(Ok(exchange)) => {
                    let status = exchange.response.status().as_u16();
                    if status < 300 {
                        return Ok(());
                    }
                    last = format!("oncall: POST {path}: HTTP {status}");
                    if status < 500 {
                        return Err(last);
                    }
                }
                Ok(Err(e)) => last = e.message,
                Err(_) => last = "oncall: request timed out".into(),
            }
            if attempt == 0 {
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
        Err(last)
    }
}
