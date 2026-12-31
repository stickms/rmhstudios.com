//! `server/shared/rate-limit.ts` and the guesses of `server/socket-server/p2p/room-password.ts`.
//!
//! One thing is stricter than Node: there, the sweep drops every counter older than two minutes, so a window longer than
//! that (the password's five minutes, an hour of invites) ends early. Here a counter lives for its whole window.

use indexmap::IndexMap;
use unicode_normalization::UnicodeNormalization;

#[derive(Clone, Copy)]
pub struct Rule {
    pub max: u32,
    pub window_ms: i64,
}

const fn per_minute(max: u32) -> Option<Rule> {
    Some(Rule { max, window_ms: 60_000 })
}

/// `SOCKET_RATE_LIMITS`. An event without a rule is not limited.
pub fn rule(event: &str) -> Option<Rule> {
    match event {
        "rmhtube:room:create" => per_minute(3),
        "rmhtube:room:join" => per_minute(10),
        "rmhtube:room:leave" => per_minute(20),
        "rmhtube:room:kick" => per_minute(20),
        "rmhtube:room:transfer_host" => per_minute(10),
        "rmhtube:room:update_settings" => per_minute(30),
        "rmhtube:room:browse" => per_minute(30),
        "rmhtube:room:set_leader" => per_minute(10),
        "rmhtube:room:ban" => per_minute(10),
        "rmhtube:room:unban" => per_minute(10),
        "rmhtube:room:create_invite" => Some(Rule { max: 5, window_ms: 3_600_000 }),
        "rmhtube:room:set_status" => per_minute(10),
        "rmhtube:room:check_history" => per_minute(10),
        "rmhtube:room:request_control" => per_minute(3),
        "rmhtube:party:sync" => per_minute(30),
        "rmhtube:party:predict_open" => per_minute(10),
        "rmhtube:party:predict_pick" => per_minute(20),
        "rmhtube:party:predict_resolve" => per_minute(10),
        "rmhtube:party:bingo_start" => per_minute(5),
        "rmhtube:party:bingo_call" => per_minute(60),
        "rmhtube:party:bingo_claim" => per_minute(10),
        "rmhtube:party:bingo_end" => per_minute(10),
        "rmhtube:sync:host_state" => per_minute(120),
        "rmhtube:sync:play" => per_minute(60),
        "rmhtube:sync:pause" => per_minute(60),
        "rmhtube:sync:seek" => per_minute(60),
        "rmhtube:sync:set_speed" => per_minute(20),
        "rmhtube:sync:ping" => per_minute(120),
        "rmhtube:sync:request" => per_minute(60),
        "rmhtube:sync:stall" => per_minute(60),
        "rmhtube:queue:add" => per_minute(20),
        "rmhtube:queue:add_playlist" => per_minute(5),
        "rmhtube:queue:remove" => per_minute(30),
        "rmhtube:queue:reorder" => per_minute(60),
        "rmhtube:queue:play_item" => per_minute(30),
        "rmhtube:queue:skip" => per_minute(30),
        "rmhtube:queue:vote_skip" => per_minute(10),
        "rmhtube:queue:vote" => per_minute(20),
        "rmhtube:queue:shuffle" => per_minute(5),
        "rmhtube:queue:meta" => per_minute(30),
        "rmhtube:room:chat" => per_minute(30),
        "rmhtube:chat:typing" => per_minute(30),
        "rmhtube:chat:react" => per_minute(30),
        "rmhtube:chat:pin" => per_minute(10),
        "safety:slowmode:tube:set" => per_minute(20),
        "rmhtube:reaction:send" => per_minute(30),
        "rmhtube:subtitle:add" => per_minute(6),
        "rmhtube:subtitle:remove" => per_minute(20),
        _ => None,
    }
}

const MAX_KEYS: usize = 50_000;

struct Count {
    n: u32,
    start: i64,
    window: i64,
}

#[derive(Default)]
pub struct Limiter {
    by_key: IndexMap<String, Vec<(String, Count)>>,
}

impl Limiter {
    pub fn check(&mut self, key: &str, event: &str, rule: Rule, now: i64) -> bool {
        if !self.by_key.contains_key(key) {
            if self.by_key.len() >= MAX_KEYS {
                self.by_key.shift_remove_index(0);
            }
            self.by_key.insert(key.to_owned(), Vec::new());
        }
        let Some(events) = self.by_key.get_mut(key) else { return false };
        match events.iter_mut().find(|(name, _)| name == event) {
            Some((_, count)) if now - count.start < rule.window_ms => {
                let fits = count.n < rule.max;
                count.n += u32::from(fits);
                fits
            }
            Some((_, count)) => {
                *count = Count { n: 1, start: now, window: rule.window_ms };
                true
            }
            None => {
                events.push((event.to_owned(), Count { n: 1, start: now, window: rule.window_ms }));
                true
            }
        }
    }

    pub fn forget(&mut self, key: &str) {
        self.by_key.shift_remove(key);
    }

    pub fn sweep(&mut self, now: i64) {
        self.by_key.retain(|_, events| {
            events.retain(|(_, count)| now - count.start < count.window);
            !events.is_empty()
        });
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    Ok,
    Wrong,
    RateLimited,
}

/// Guesses at a locked room: five an account, ten a socket, three hundred a room, in five minutes.
#[derive(Default)]
pub struct Guard {
    limiter: Limiter,
}

fn same(a: &str, b: &str) -> bool {
    use sha2::{Digest, Sha256};
    let digest = |text: &str| Sha256::digest(text.nfkc().collect::<String>().as_bytes());
    digest(a).iter().zip(digest(b).iter()).fold(0, |differs, (x, y)| differs | (x ^ y)) == 0
}

impl Guard {
    pub fn attempt(
        &mut self,
        password: &str,
        candidate: &str,
        room: &str,
        user: &str,
        socket: &str,
        now: i64,
    ) -> Verdict {
        const WINDOW: i64 = 5 * 60_000;
        let account = format!("{room}:{user}");
        // All three are counted, whatever the first says.
        let a = self.limiter.check(&account, "pw:account", Rule { max: 5, window_ms: WINDOW }, now);
        let s = self.limiter.check(socket, "pw:socket", Rule { max: 10, window_ms: WINDOW }, now);
        let r = self.limiter.check(room, "pw:room", Rule { max: 300, window_ms: WINDOW }, now);
        if !a || !s || !r {
            return Verdict::RateLimited;
        }
        if !same(password, candidate) {
            return Verdict::Wrong;
        }
        self.limiter.forget(&account);
        Verdict::Ok
    }

    pub fn forget(&mut self, key: &str) {
        self.limiter.forget(key);
    }

    pub fn sweep(&mut self, now: i64) {
        self.limiter.sweep(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_ends_only_at_its_end() {
        let mut limiter = Limiter::default();
        let invites = rule("rmhtube:room:create_invite").unwrap();
        for _ in 0..5 {
            assert!(limiter.check("s", "rmhtube:room:create_invite", invites, 0));
        }
        limiter.sweep(600_000);
        assert!(!limiter.check("s", "rmhtube:room:create_invite", invites, 600_000));
        assert!(limiter.check("s", "rmhtube:room:create_invite", invites, 3_600_000));
    }

    #[test]
    fn five_guesses_an_account_on_any_socket() {
        let mut guard = Guard::default();
        for i in 0..5 {
            assert_eq!(guard.attempt("secret", "no", "R", "u", &format!("s{i}"), 0), Verdict::Wrong);
        }
        assert_eq!(guard.attempt("secret", "secret", "R", "u", "s9", 0), Verdict::RateLimited);
        assert_eq!(guard.attempt("secret", "secret", "R", "v", "s9", 0), Verdict::Ok);
        assert_eq!(guard.attempt("①", "1", "R", "w", "s9", 0), Verdict::Ok);
    }
}
