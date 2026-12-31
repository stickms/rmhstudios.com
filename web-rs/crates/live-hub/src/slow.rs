//! `lib/spaces/slow-mode.ts` and `server/shared/room-slow-mode.ts`: how often one may write in a live room.

use std::collections::HashMap;

/// `SLOW_MODE_CHOICES_S`: what a host may set, in seconds.
pub const CHOICES_S: [u64; 6] = [0, 5, 10, 30, 60, 300];
const BURST_MESSAGES: usize = 40;
const BURST_WINDOW: u64 = 10_000;
const AUTO_COOLDOWN: u64 = 10_000;
const CALM: u64 = 60_000;
const MIN_ACCOUNT_AGE: i64 = 24 * 60 * 60 * 1000;
const MAX_ROOMS: usize = 2_000;

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Fine,
    Cooldown { retry_in: u64 },
    NewAccount,
}

#[derive(Default)]
pub struct Gate {
    cooldown: u64,
    last: HashMap<String, u64>,
    recent: Vec<u64>,
    until_calm: Option<u64>,
}

impl Gate {
    pub fn auto_engaged(&mut self, now: u64) -> bool {
        self.trim(now);
        if self.until_calm.is_some_and(|until| now >= until) {
            self.until_calm = None;
        }
        self.until_calm.is_some()
    }

    /// Whether `id` may write, and if so that it did. `born` is when the account was made.
    pub fn attempt(&mut self, id: &str, exempt: bool, born: i64, now: u64) -> Verdict {
        if !exempt {
            let auto = self.auto_engaged(now);
            if auto && now as i64 - born < MIN_ACCOUNT_AGE {
                return Verdict::NewAccount;
            }
            let cooldown = if auto { self.cooldown.max(AUTO_COOLDOWN) } else { self.cooldown };
            if let Some(&last) = self.last.get(id)
                && cooldown > 0
                && now.saturating_sub(last) < cooldown
            {
                return Verdict::Cooldown { retry_in: cooldown - now.saturating_sub(last) };
            }
        }
        self.last.insert(id.to_owned(), now);
        self.recent.push(now);
        self.trim(now);
        if self.recent.len() > BURST_MESSAGES {
            self.until_calm = Some(now + CALM);
        }
        Verdict::Fine
    }

    fn trim(&mut self, now: u64) {
        self.recent.retain(|&at| at + BURST_WINDOW > now);
    }
}

/// One gate for each live room.
#[derive(Default)]
pub struct Rooms {
    gates: HashMap<String, Gate>,
    /// Rooms in the order their gates were made: the oldest goes when there are too many.
    order: Vec<String>,
}

impl Rooms {
    pub fn gate(&mut self, room: &str) -> &mut Gate {
        if !self.gates.contains_key(room) {
            if self.gates.len() >= MAX_ROOMS && !self.order.is_empty() {
                let oldest = self.order.remove(0);
                self.gates.remove(&oldest);
            }
            self.order.push(room.to_owned());
        }
        self.gates.entry(room.to_owned()).or_default()
    }

    /// The host's setting. False for a number of seconds that is not offered.
    pub fn set_cooldown(&mut self, room: &str, seconds: f64) -> bool {
        let Some(&seconds) = CHOICES_S.iter().find(|&&choice| choice as f64 == seconds) else { return false };
        self.gate(room).cooldown = seconds * 1000;
        true
    }

    pub fn state(&mut self, room: &str, now: u64) -> serde_json::Value {
        let gate = self.gate(room);
        let auto = gate.auto_engaged(now);
        serde_json::json!({ "roomId": room, "cooldownMs": gate.cooldown, "autoEngaged": auto })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cooldown_holds_all_but_the_host_and_a_burst_shuts_new_accounts_out() {
        let mut rooms = Rooms::default();
        assert!(!rooms.set_cooldown("r", 7.0));
        assert!(rooms.set_cooldown("r", 5.0));
        let gate = rooms.gate("r");
        assert_eq!(gate.attempt("a", false, 0, 100_000_000), Verdict::Fine);
        assert_eq!(gate.attempt("a", false, 0, 100_001_000), Verdict::Cooldown { retry_in: 4000 });
        assert_eq!(gate.attempt("h", true, 0, 100_001_000), Verdict::Fine);
        assert_eq!(gate.attempt("h", true, 0, 100_001_000), Verdict::Fine);
        for n in 0..40 {
            gate.attempt(&format!("u{n}"), true, 0, 100_002_000);
        }
        assert_eq!(gate.attempt("young", false, 100_000_000, 100_003_000), Verdict::NewAccount);
        assert_eq!(gate.attempt("old", false, 0, 100_003_000), Verdict::Fine);
    }
}
