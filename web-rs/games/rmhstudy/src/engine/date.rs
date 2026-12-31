//! Calendar days as `YYYY-MM-DD` keys (`lib/study/stats.ts`). No time zone is in them.

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar.
fn days_of(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

fn date_of(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z - era * 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let mp = (5 * of_year + 2) / 153;
    let day = of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (year + era * 400 + i64::from(month <= 2), month, day)
}

/// None for what is no date.
pub fn parse(key: &str) -> Option<i64> {
    let mut parts = key.splitn(3, '-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let number = |text: &str| text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse::<i64>().ok()).flatten();
    let (year, month, day) = (number(year)?, number(month)?, number(day)?);
    let days = days_of(year, month, day);
    (date_of(days) == (year, month, day)).then_some(days)
}

pub fn key(days: i64) -> String {
    let (year, month, day) = date_of(days);
    let two = |n: i64| [if n < 10 { "0" } else { "" }, &n.to_string()].concat();
    [year.to_string(), two(month), two(day)].join("-")
}

/// `key` shifted by `n` days; itself when it is no date.
pub fn add(day: &str, n: i64) -> String {
    parse(day).map_or_else(|| day.to_owned(), |days| key(days + n))
}

/// `getUTCDay()`: 0 is Sunday.
pub fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

/// The day of an instant in UTC.
pub fn utc(ms: f64) -> String {
    key((ms / 86_400_000.0).floor() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_go_over_months_and_leap_years() {
        assert_eq!([add("2026-02-28", 1), add("2028-02-28", 1)], ["2026-03-01", "2028-02-29"]);
        assert_eq!(add("2026-01-01", -1), "2025-12-31");
        assert_eq!(weekday(parse("2026-12-31").unwrap()), 4);
        assert_eq!([parse("2026-02-30"), parse(""), parse("2026-1-01")], [None, None, None]);
    }
}
