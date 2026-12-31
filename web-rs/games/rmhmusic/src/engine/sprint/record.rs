//! The part of `sprint/record.ts` the screens use. What the server checks stays on the server, which is Node.

use crate::engine::history::{days_of, key_of};

/// Days in a row with a scored daily run, ending today or yesterday.
pub fn daily_streak(dates: &[String], today: &str) -> u32 {
    let has = |day: i64| dates.iter().any(|d| *d == key_of(day));
    let mut day = days_of(today);
    if !dates.iter().any(|d| d == today) {
        day -= 1;
    }
    let mut n = 0;
    while has(day) {
        n += 1;
        day -= 1;
    }
    n
}
