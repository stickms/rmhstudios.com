//! `server/shared/rate-limit.ts`: a fixed window for each key and event.

use std::collections::HashMap;

const MAX_ENTRIES: usize = 50_000;

#[derive(Default)]
pub struct Limiter {
    keys: HashMap<String, HashMap<&'static str, (u32, u64)>>,
    entries: usize,
}

impl Limiter {
    pub fn check(&mut self, key: &str, event: &'static str, max: u32, window_ms: u64, now: u64) -> bool {
        let entry = self.keys.get(key).and_then(|events| events.get(event)).copied();
        match entry {
            Some((count, start)) if now.saturating_sub(start) < window_ms => {
                if count >= max {
                    return false;
                }
                if let Some(e) = self.keys.get_mut(key).and_then(|events| events.get_mut(event)) {
                    e.0 += 1;
                }
                true
            }
            _ => {
                if entry.is_none() && self.entries >= MAX_ENTRIES {
                    let other = self.keys.keys().find(|k| *k != key).cloned();
                    if let Some(other) = other {
                        self.cleanup(&other);
                    }
                }
                if entry.is_none() {
                    self.entries += 1;
                }
                self.keys.entry(key.to_owned()).or_default().insert(event, (1, now));
                true
            }
        }
    }

    pub fn cleanup(&mut self, key: &str) {
        if let Some(events) = self.keys.remove(key) {
            self.entries -= events.len();
        }
    }

    /// Drops windows older than two minutes.
    pub fn collect(&mut self, now: u64) {
        let entries = &mut self.entries;
        self.keys.retain(|_, events| {
            let before = events.len();
            events.retain(|_, (_, start)| now.saturating_sub(*start) < 120_000);
            *entries -= before - events.len();
            !events.is_empty()
        });
    }
}

/// `SOCKET_RATE_LIMITS`: max and window for an inbound event, if it has a rule.
pub fn rule(event: &str) -> Option<(&'static str, u32, u64)> {
    let rules: [(&str, u32, u64); 8] = [
        ("rmhbox:lobby:create", 5, 60_000),
        ("rmhbox:lobby:join", 10, 60_000),
        ("rmhbox:lobby:auto_join", 10, 60_000),
        ("rmhbox:lobby:chat", 20, 60_000),
        ("rmhbox:game:input", 100, 10_000),
        ("rmhbox:game:cast_vote", 10, 60_000),
        ("rmhbox:game:sync_request", 20, 60_000),
        ("rmhbox:leaderboard:fetch", 10, 60_000),
    ];
    rules.into_iter().find(|r| r.0 == event)
}
