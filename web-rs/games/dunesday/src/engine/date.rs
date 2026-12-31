//! Plain `YYYY-MM-DD` arithmetic, as `lib/dunesday/schedule.ts` does it in UTC.

/// Days since 1970-01-01.
pub fn days_of(year: i64, month: i64, day: i64) -> i64 {
    // `Date.UTC` carries months past December into the next year.
    let year = year + (month - 1).div_euclid(12);
    let month = (month - 1).rem_euclid(12) + 1;
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + day - 1
}

/// `(year, month, day)`.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

pub fn parse(day: &str) -> i64 {
    let mut parts = day.split('-').map(|part| part.parse::<i64>().unwrap_or(0));
    let year = parts.next().unwrap_or(1970);
    days_of(year, parts.next().unwrap_or(1), parts.next().unwrap_or(1))
}

pub fn format(days: i64) -> String {
    let (year, month, day) = civil(days);
    let two = |n: i64| if n < 10 { format!("0{n}") } else { n.to_string() };
    format!("{year}-{}-{}", two(month), two(day))
}

pub fn add(day: &str, n: i64) -> String {
    format(parse(day) + n)
}

pub fn between(from: &str, to: &str) -> i64 {
    parse(to) - parse(from)
}

/// 0 is Sunday.
pub fn weekday(days: i64) -> usize {
    (days + 4).rem_euclid(7) as usize
}

/// Whether text is `\d{4}-\d{2}-\d{2}`.
pub fn is_day(text: &str) -> bool {
    text.len() == 10
        && text.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_go_and_come_back() {
        assert_eq!(parse("1970-01-01"), 0);
        assert_eq!(add("2024-02-28", 1), "2024-02-29");
        assert_eq!(between("2026-12-17", "2026-12-18"), 1);
        assert_eq!(weekday(parse("2026-12-18")), 5);
        assert!(is_day("2026-01-02") && !is_day("2026-1-02"));
    }
}
