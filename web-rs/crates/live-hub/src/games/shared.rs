//! What two of the handlers' modules both use: `server/socket-server/utils.ts`, a timer, a count kept by name.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use site_api::js;

use crate::hub::{Hub, now};
use crate::limit::Rule;

/// `Math.random()`.
pub fn random() -> f64 {
    let mut bytes = [0; 8];
    let _ = getrandom::fill(&mut bytes);
    (u64::from_le_bytes(bytes) >> 11) as f64 / (1u64 << 53) as f64
}

pub fn pick(most: usize) -> usize {
    ((random() * most as f64) as usize).min(most.saturating_sub(1))
}

fn from_alphabet(alphabet: &[u8], length: usize) -> String {
    (0..length).map(|_| char::from(alphabet[pick(alphabet.len())])).collect()
}

/// `generateRoomCode(6)`.
pub fn room_code() -> String {
    from_alphabet(b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789", 6)
}

/// `Math.random().toString(36).slice(2, 2 + length)`.
pub fn random36(length: usize) -> String {
    from_alphabet(b"0123456789abcdefghijklmnopqrstuvwxyz", length)
}

pub fn base36(mut value: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(char::from_digit((value % 36) as u32, 36).unwrap_or('0'));
        value /= 36;
        if value == 0 {
            return digits.into_iter().rev().collect();
        }
    }
}

/// A member of the payload that is a string, or nothing.
pub fn text<'a>(data: &'a Value, key: &str) -> &'a str {
    data.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// `sanitizeString`.
pub fn clean(raw: &str, most: usize) -> String {
    let kept: String = js::trim(raw).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"' | '\'')).collect();
    js::head(&kept, most).to_owned()
}

/// `sanitizeUserName`.
pub fn user_name(raw: &str) -> String {
    let kept: String =
        js::trim(raw).chars().filter(|c| c.is_ascii_alphanumeric() || "_-. ".contains(*c)).take(32).collect();
    if kept.is_empty() { "Player".to_owned() } else { kept }
}

/// A number as JavaScript writes it: no `.0` on a whole one.
pub fn num(value: f64) -> Value {
    if value.fract() == 0.0 && value.abs() < 9e15 { json!(value as i64) } else { json!(value) }
}

/// Runs `then` after so long. It looks for itself whether it is still wanted.
pub fn after(hub: &Arc<Hub>, ms: u64, then: impl FnOnce(&Arc<Hub>) + Send + 'static) {
    let hub = hub.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        then(&hub);
    });
}

/// A count kept by a name rather than by a socket, so that reconnecting does not start it again.
#[derive(Default)]
pub struct Keyed(HashMap<(String, &'static str), (u32, u64)>);

impl Keyed {
    pub fn check(&mut self, rules: &[Rule], key: &str, event: &str) -> bool {
        let Some(&(event, most, window)) = rules.iter().find(|rule| rule.0 == event) else { return true };
        let at = now();
        if self.0.len() > 10_000 {
            self.0.retain(|_, (_, began)| at.saturating_sub(*began) < 60_000);
        }
        let (count, began) = self.0.entry((key.to_owned(), event)).or_insert((0, at));
        if at.saturating_sub(*began) >= window {
            (*count, *began) = (0, at);
        }
        if *count >= most {
            return false;
        }
        *count += 1;
        true
    }
}
