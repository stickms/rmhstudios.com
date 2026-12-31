//! The sums of the focus history (`lib/rmhstudy/history.ts`).

use serde::{Deserialize, Serialize};

use super::date;

pub const GOAL_MIN_MINUTES: i64 = 30;
pub const GOAL_MAX_MINUTES: i64 = 3000;
pub const MAX_WEEK_OFFSET: i64 = 7;
pub const HEATMAP_DAYS: i64 = 365;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct DayMinutes {
    pub date: String,
    pub minutes: f64,
}

/// The first day of the week that holds `today`; `first_day` as `getUTCDay()` numbers.
pub fn week_start(today: &str, first_day: i64) -> String {
    let Some(days) = date::parse(today) else { return today.to_owned() };
    date::key(days - (date::weekday(days) - first_day + 7).rem_euclid(7))
}

pub struct Progress {
    /// May be over 100.
    pub percent: i64,
    pub bar: i64,
    pub remaining: i64,
    pub reached: bool,
}

/// None when no goal is set.
pub fn goal_progress(minutes: i64, goal: Option<i64>) -> Option<Progress> {
    let goal = goal.filter(|goal| *goal > 0)?;
    let done = minutes.max(0);
    let percent = i64::from(kit::js::round(done as f64 / goal as f64 * 100.0));
    Some(Progress { percent, bar: percent.min(100), remaining: (goal - done).max(0), reached: done >= goal })
}

/// One entry a day for the `count` days that end on `today`.
pub fn fill_minutes(days: &[DayMinutes], today: &str, count: i64) -> Vec<DayMinutes> {
    (0..count)
        .map(|i| {
            let date = date::add(today, i - (count - 1));
            // The last of a day that is there twice, as a `Map` keeps it.
            let minutes = days.iter().rev().find(|day| day.date == date).map_or(0.0, |day| day.minutes);
            DayMinutes { date, minutes }
        })
        .collect()
}

/// The hours and minutes a duration is said in.
pub fn hours_and_minutes(minutes: f64) -> (i64, i64) {
    let total = i64::from(kit::js::round(minutes).max(0));
    (total / 60, total % 60)
}

/// The shade of a day in the heatmap, 0 to 4 (`heatLevel`).
pub fn heat_level(count: f64, max: f64) -> usize {
    if count <= 0.0 || max <= 0.0 {
        return 0;
    }
    match count / max {
        r if r > 0.75 => 4,
        r if r > 0.5 => 3,
        r if r > 0.25 => 2,
        _ => 1,
    }
}
