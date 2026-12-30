//! This device's match history (`mp/history.ts`) and the key-value store it and the session keep things in.

use std::cell::RefCell;

use kit::json;
use serde::Serialize;

use super::value::Value;

/// `localStorage`: a private window or blocked storage answers None and keeps nothing.
pub trait KeyValue {
    fn get_item(&self, key: &str) -> Option<String>;
    fn set_item(&self, key: &str, value: &str);
    fn remove_item(&self, key: &str);
}

#[derive(Default)]
pub struct MemoryKv(RefCell<Vec<(String, String)>>);

impl KeyValue for MemoryKv {
    fn get_item(&self, key: &str) -> Option<String> {
        self.0.borrow().iter().find(|e| e.0 == key).map(|e| e.1.clone())
    }
    fn set_item(&self, key: &str, value: &str) {
        self.remove_item(key);
        self.0.borrow_mut().push((key.to_owned(), value.to_owned()));
    }
    fn remove_item(&self, key: &str) {
        self.0.borrow_mut().retain(|e| e.0 != key);
    }
}

pub fn kv_get(kv: Option<&dyn KeyValue>, key: &str) -> Option<String> {
    kv?.get_item(key)
}

pub fn kv_set(kv: Option<&dyn KeyValue>, key: &str, value: Option<&str>) {
    match (kv, value) {
        (Some(kv), Some(value)) => kv.set_item(key, value),
        (Some(kv), None) => kv.remove_item(key),
        (None, _) => {}
    }
}

pub const HISTORY_KEY: &str = "rmh-balatro-mp-history";
const MAX_DAYS: usize = 400;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MatchHistory {
    pub wins: u64,
    pub losses: u64,
    pub games: u64,
    pub pvp_games: u64,
    /// Current win streak.
    pub streak: u64,
    /// Distinct days played (count).
    pub days: u64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    wins: u64,
    losses: u64,
    games: u64,
    pvp_games: u64,
    streak: u64,
    day_list: Vec<String>,
}

fn non_neg(v: Option<&Value>) -> u64 {
    v.and_then(Value::as_f64).filter(|n| n.is_finite() && *n >= 0.0).map_or(0, |n| n.floor() as u64)
}

fn is_day(d: &str) -> bool {
    d.len() == 10
        && d.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn load(kv: Option<&dyn KeyValue>) -> Stored {
    let Some(o) = kv_get(kv, HISTORY_KEY).and_then(|raw| Value::parse(&raw)) else { return Stored::default() };
    let n = |key| non_neg(o.get(key));
    let mut day_list: Vec<String> = o
        .get("dayList")
        .and_then(Value::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .filter(|d| is_day(d))
        .map(str::to_owned)
        .collect();
    let extra = day_list.len().saturating_sub(MAX_DAYS);
    day_list.drain(..extra);
    Stored {
        wins: n("wins"),
        losses: n("losses"),
        games: n("games"),
        pvp_games: n("pvpGames"),
        streak: n("streak"),
        day_list,
    }
}

fn view(s: &Stored) -> MatchHistory {
    MatchHistory {
        wins: s.wins,
        losses: s.losses,
        games: s.games,
        pvp_games: s.pvp_games,
        streak: s.streak,
        days: s.day_list.len() as u64,
    }
}

pub fn read_history(kv: Option<&dyn KeyValue>) -> MatchHistory {
    view(&load(kv))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchResultKind {
    Win,
    Lose,
    Draw,
    Practice,
}

/// `new Date(ms).toISOString().slice(0, 10)` (years 1 to 9999).
fn iso_day(ms: f64) -> String {
    let days = (ms / 86_400_000.0).floor() as i64 + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Records one finished game at `at_ms`; returns the new history.
pub fn record_result(kv: Option<&dyn KeyValue>, result: MatchResultKind, at_ms: f64) -> MatchHistory {
    let mut s = load(kv);
    s.games += 1;
    if result != MatchResultKind::Practice {
        s.pvp_games += 1;
    }
    if result == MatchResultKind::Win {
        s.wins += 1;
        s.streak += 1;
    } else if result == MatchResultKind::Lose {
        s.losses += 1;
        s.streak = 0;
    }
    let day = iso_day(at_ms);
    if !s.day_list.contains(&day) {
        s.day_list.push(day);
        let extra = s.day_list.len().saturating_sub(MAX_DAYS);
        s.day_list.drain(..extra);
    }
    kv_set(kv, HISTORY_KEY, json::write(&s).as_deref());
    view(&s)
}
