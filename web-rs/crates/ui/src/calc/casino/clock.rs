//! The tables' countdowns (`useBettingCountdown` and the like). One starts over when the number the hub gave changes, or
//! the table comes to where it counts; the same number said again does not.

use super::{Game, Table, Time, view::int};

#[derive(Clone, Copy, Default, Debug)]
struct Ticker(Option<(i64, f64)>);

impl Ticker {
    fn left(&mut self, from: Option<i64>, now: f64) -> Option<i64> {
        let Some(from) = from else {
            self.0 = None;
            return None;
        };
        let (value, since) = match self.0 {
            Some(running) if running.0 == from => running,
            _ => (from, now),
        };
        self.0 = Some((value, since));
        let gone = ((now - since) / 1000.0).floor() as i64;
        Some((value - gone).max(0).min(value.max(0)))
    }
}

#[derive(Clone, Default, Debug)]
pub struct Clocks {
    betting: Ticker,
    turn: Ticker,
    insurance: Ticker,
    results: Ticker,
}

impl Clocks {
    pub fn time(&mut self, table: &Table, now: f64) -> Time {
        let phase = table.phase();
        let given = |key: &str| {
            let value = table.store.get(key);
            (!value.is_null()).then(|| int(value))
        };
        let playing = !table.store.text("currentTurnUserId").is_empty();
        let turn = match table.game {
            Game::Blackjack => playing && phase == "player_turns",
            Game::Holdem => playing && !matches!(phase, "results" | "showdown" | "waiting"),
            _ => false,
        };
        let betting = table.game != Game::Holdem && phase == "betting";
        let insurance = table.game == Game::Blackjack && phase == "insurance";
        let results = given("resultsCountdown").filter(|left| table.game == Game::Holdem && *left > 0);
        Time {
            betting: self.betting.left(given("bettingCountdown").filter(|_| betting), now),
            turn: self.turn.left(given("turnTimeout").filter(|_| turn), now),
            insurance: self.insurance.left(given("insuranceTimeout").filter(|_| insurance), now),
            results: self.results.left(results, now),
            live: true,
        }
    }
}
