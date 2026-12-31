//! `server/shared/rate-limit.ts` with the hub's part of `SOCKET_RATE_LIMITS`: a count for each socket and event, in
//! windows that begin with the first event.

use std::collections::HashMap;

use socketioxide::socket::Sid;

/// How many of an event a socket may send in a window of so many milliseconds. A test holds these to
/// `server/socket-server/config.ts`. An event with no rule passes.
pub type Rule = (&'static str, u32, u64);

pub const RULES: &[Rule] = &[
    ("space:join", 20, 60_000),
    ("space:leave", 30, 60_000),
    ("space:chat", 30, 60_000),
    ("space:react", 60, 60_000),
    ("space:pin", 20, 60_000),
    ("space:end", 10, 60_000),
    ("safety:slowmode:space:set", 20, 60_000),
    ("call:invite", 20, 60_000),
    ("call:accept", 30, 60_000),
    ("call:decline", 30, 60_000),
    ("call:cancel", 30, 60_000),
    ("call:hangup", 30, 60_000),
    ("call:signal", 60, 60_000),
    ("call:ice", 600, 60_000),
    ("call:mute", 60, 60_000),
    ("gcall:start", 20, 60_000),
    ("gcall:invite", 20, 60_000),
    ("gcall:join", 30, 60_000),
    ("gcall:decline", 30, 60_000),
    ("gcall:leave", 30, 60_000),
    ("gcall:end", 20, 60_000),
    ("gcall:signal", 420, 60_000),
    ("gcall:ice", 1800, 60_000),
    ("gcall:state", 60, 60_000),
    ("gcall:lookup", 30, 60_000),
];

#[derive(Default)]
pub struct Limits(HashMap<Sid, HashMap<&'static str, (u32, u64)>>);

impl Limits {
    pub fn check(&mut self, socket: Sid, event: &str, now: u64) -> bool {
        let mut rules = RULES.iter().chain(crate::games::RULES.iter().copied().flatten());
        let Some(&(event, most, window)) = rules.find(|rule| rule.0 == event) else { return true };
        let (count, began) = self.0.entry(socket).or_default().entry(event).or_insert((0, now));
        if now.saturating_sub(*began) >= window {
            (*count, *began) = (0, now);
        }
        if *count >= most {
            return false;
        }
        *count += 1;
        true
    }

    pub fn forget(&mut self, socket: Sid) {
        self.0.remove(&socket);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_fills_and_empties() {
        let (mut limits, socket) = (Limits::default(), Sid::new());
        for _ in 0..10 {
            assert!(limits.check(socket, "space:end", 5));
        }
        assert!(!limits.check(socket, "space:end", 60_004));
        assert!(limits.check(socket, "space:end", 60_005));
        assert!(limits.check(socket, "no:rule", 0));
    }

    #[test]
    fn the_rules_are_the_node_hubs() {
        let config =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../server/socket-server/config.ts"))
                .unwrap();
        let mut theirs: Vec<(String, u32, u64)> = config
            .lines()
            .filter_map(|line| {
                let (name, rule) = line.trim().strip_prefix('\'')?.split_once("': { max: ")?;
                let (most, rest) = rule.split_once(", windowMs: ")?;
                let window = rest.split_once(' ')?.0.replace('_', "");
                let mine = ["space:", "call:", "gcall:", "safety:slowmode:space"];
                mine.iter()
                    .any(|p| name.starts_with(p))
                    .then(|| (name.to_owned(), most.replace('_', "").parse().unwrap(), window.parse().unwrap()))
            })
            .collect();
        let mut ours: Vec<(String, u32, u64)> = RULES.iter().map(|r| (r.0.to_owned(), r.1, r.2)).collect();
        theirs.sort();
        ours.sort();
        assert_eq!(ours, theirs);
    }
}
