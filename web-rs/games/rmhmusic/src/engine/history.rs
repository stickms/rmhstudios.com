//! The practice log's sums (`lib/rmhmusic/history.ts`, `lib/calendar/tz.ts`). Days are `YYYY-MM-DD` keys in the
//! learner's time zone; which day an instant falls on is the browser's to say.

pub const MAX_DURATION_MS: f64 = 7_200_000.0;
pub const HEATMAP_DAYS: i64 = 365;
pub const MAX_WEEK_OFFSET: i64 = 7;

/// `addDays`. A key that is not one reads as the first day of 1970, which the TypeScript refuses; none reaches here.
pub fn add_days(day: &str, n: i64) -> String {
    key_of(days_of(day) + n)
}

/// `Date#getUTCDay` of a day key: 0 is Sunday.
pub fn weekday(day: &str) -> i64 {
    (days_of(day) + 4).rem_euclid(7)
}

/// Days since 1970-01-01. A day of the month past its end runs on into the next, as `Date.UTC` does.
pub fn days_of(day: &str) -> i64 {
    let mut parts = day.split('-').map(|part| part.parse::<i64>().unwrap_or(0));
    let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) else { return 0 };
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The key of a day counted from 1970-01-01.
pub fn key_of(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Week {
    pub start: String,
    pub end: String,
    pub days: [String; 7],
}

pub fn week_from(start: &str) -> Week {
    Week { start: start.to_owned(), end: add_days(start, 6), days: std::array::from_fn(|i| add_days(start, i as i64)) }
}

/// `weekBounds`, from the day the instant falls on. `first_day` is 0 for Sunday.
pub fn week_bounds(today: &str, first_day: i64) -> Week {
    week_from(&add_days(today, -((weekday(today) - first_day + 7) % 7)))
}

#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Day {
    pub date: String,
    pub minutes: i64,
    pub count: i64,
}

pub fn week_minutes(days: &[Day], week: &Week) -> i64 {
    days.iter().filter(|d| d.date >= week.start && d.date <= week.end).map(|d| d.minutes).sum()
}

/// (met, elapsed).
pub fn goal_met_days(days: &[Day], week: &Week, daily_goal: i64, today: &str) -> (i64, i64) {
    let (mut met, mut elapsed) = (0, 0);
    for date in &week.days {
        if date.as_str() > today {
            break;
        }
        elapsed += 1;
        // The last row of a date wins, as in a `Map`.
        let count = days.iter().rev().find(|d| d.date == *date).map_or(0, |d| d.count);
        if count >= daily_goal.max(1) {
            met += 1;
        }
    }
    (met, elapsed)
}

/// The heatmap's value for each of the `count` days ending today: minutes, or the activities when no time is known.
pub fn heat_days(days: &[Day], today: &str, count: i64) -> Vec<(String, i64)> {
    (0..count)
        .map(|i| {
            let date = add_days(today, i - (count - 1));
            let day = days.iter().rev().find(|d| d.date == date);
            let value = day.map_or(0, |d| if d.minutes > 0 { d.minutes } else { d.count });
            (date, value)
        })
        .collect()
}

pub fn week_days(days: &[Day], week: &Week) -> Vec<Day> {
    week.days
        .iter()
        .map(|date| {
            let found = days.iter().rev().find(|d| d.date == *date).cloned();
            found.unwrap_or_else(|| Day { date: date.clone(), ..Day::default() })
        })
        .collect()
}

/// `clampDurationMs`.
pub fn clamp_duration_ms(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite()).map(|v| (v + 0.5).floor().clamp(0.0, MAX_DURATION_MS))
}
