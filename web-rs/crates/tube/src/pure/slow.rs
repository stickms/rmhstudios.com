//! `lib/spaces/slow-mode.ts` and `server/shared/room-slow-mode.ts`: the host's cooldown and raid protection.

use std::collections::{HashMap, VecDeque};

use indexmap::IndexMap;

pub const CHOICES_S: [i64; 6] = [0, 5, 10, 30, 60, 300];
const BURST_MESSAGES: usize = 40;
const BURST_WINDOW_MS: i64 = 10_000;
const AUTO_COOLDOWN_MS: i64 = 10_000;
const CALM_MS: i64 = 60_000;
const MIN_ACCOUNT_AGE_MS: i64 = 24 * 60 * 60 * 1000;
const MAX_ROOMS: usize = 2_000;

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Cooldown { retry_in_ms: i64 },
    NewAccount,
}

#[derive(Default)]
pub struct Gate {
    cooldown_ms: i64,
    last_by: HashMap<String, i64>,
    recent: VecDeque<i64>,
    auto_until: Option<i64>,
}

impl Gate {
    fn trim(&mut self, now: i64) {
        while self.recent.front().is_some_and(|at| *at <= now - BURST_WINDOW_MS) {
            self.recent.pop_front();
        }
    }

    pub fn auto_engaged(&mut self, now: i64) -> bool {
        self.trim(now);
        if self.auto_until.is_some_and(|until| now >= until) {
            self.auto_until = None;
        }
        self.auto_until.is_some()
    }

    fn record(&mut self, user: &str, now: i64) {
        self.last_by.insert(user.to_owned(), now);
        self.recent.push_back(now);
        self.trim(now);
        if self.recent.len() > BURST_MESSAGES {
            self.auto_until = Some(now + CALM_MS);
        }
    }

    pub fn attempt(&mut self, user: &str, exempt: bool, account_created: i64, now: i64) -> Verdict {
        if !exempt {
            let auto = self.auto_engaged(now);
            if auto && now - account_created < MIN_ACCOUNT_AGE_MS {
                return Verdict::NewAccount;
            }
            let cooldown = if auto { self.cooldown_ms.max(AUTO_COOLDOWN_MS) } else { self.cooldown_ms };
            if let Some(last) = self.last_by.get(user)
                && cooldown > 0
                && now - last < cooldown
            {
                return Verdict::Cooldown { retry_in_ms: cooldown - (now - last) };
            }
        }
        self.record(user, now);
        Verdict::Ok
    }
}

/// One gate a room, kept as long as the process (the oldest goes first).
#[derive(Default)]
pub struct Rooms {
    gates: IndexMap<String, Gate>,
}

impl Rooms {
    pub fn gate(&mut self, room: &str) -> &mut Gate {
        if !self.gates.contains_key(room) && self.gates.len() >= MAX_ROOMS {
            self.gates.shift_remove_index(0);
        }
        self.gates.entry(room.to_owned()).or_default()
    }

    pub fn set_cooldown(&mut self, room: &str, seconds: i64) -> bool {
        let fits = CHOICES_S.contains(&seconds);
        if fits {
            self.gate(room).cooldown_ms = seconds * 1000;
        }
        fits
    }

    pub fn cooldown_ms(&mut self, room: &str) -> i64 {
        self.gate(room).cooldown_ms
    }
}
