//! What the library says about a song's chart (`song-status.ts`).

/// How long after upload a `pending` song still counts as being charted, ms.
pub const CHARTING_LIVE_MS: f64 = 10.0 * 60.0 * 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowChartState {
    Charting,
    Failed,
}

/// `analysis_state` is the row's "ready", "pending" or "failed"; `now` is in ms since 1970.
pub fn row_chart_state(analysis_state: Option<&str>, created_at: &str, now: f64) -> Option<RowChartState> {
    if analysis_state == Some("failed") {
        return Some(RowChartState::Failed);
    }
    if analysis_state != Some("pending") {
        return None;
    }
    let created = parse_date(created_at)?;
    (now - created < CHARTING_LIVE_MS).then_some(RowChartState::Charting)
}

/// `Date.parse` of the forms a server writes: `2026-12-30`, `2026-12-30T10:20:30.123Z`, or with `+02:00`. Ms since
/// 1970. A time with no zone is taken as UTC.
pub fn parse_date(text: &str) -> Option<f64> {
    let digits = |from: usize, len: usize| -> Option<i64> {
        let part = text.get(from..from + len)?;
        part.bytes().all(|b| b.is_ascii_digit()).then(|| part.parse().ok())?
    };
    let is = |at: usize, what: u8| text.as_bytes().get(at) == Some(&what);
    let (year, month, day) = (digits(0, 4)?, digits(5, 2)?, digits(8, 2)?);
    if !is(4, b'-') || !is(7, b'-') || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days since 1970 of a date of the Gregorian calendar, counting the year from March.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let of_era = y - era * 400;
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    let mut ms = days * 86_400_000;
    if text.len() == 10 {
        return Some(ms as f64);
    }
    if !(is(10, b'T') || is(10, b' ')) || !is(13, b':') {
        return None;
    }
    let (hour, minute) = (digits(11, 2)?, digits(14, 2)?);
    if hour > 24 || minute > 59 {
        return None;
    }
    ms += (hour * 60 + minute) * 60_000;
    let mut at = 16;
    if is(at, b':') {
        let second = digits(at + 1, 2)?;
        if second > 59 {
            return None;
        }
        ms += second * 1000;
        at += 3;
        if is(at, b'.') {
            at += 1;
            let mut scale = 100;
            let from = at;
            while let Some(b) = text.as_bytes().get(at).filter(|b| b.is_ascii_digit()) {
                ms += i64::from(b - b'0') * scale;
                scale /= 10;
                at += 1;
            }
            if at == from {
                return None;
            }
        }
    }
    match text.get(at..)? {
        "" | "Z" => {}
        zone => {
            let sign = if zone.starts_with('+') {
                1
            } else if zone.starts_with('-') {
                -1
            } else {
                return None;
            };
            if zone.len() != 6 || !is(at + 3, b':') {
                return None;
            }
            ms -= sign * (digits(at + 1, 2)? * 60 + digits(at + 4, 2)?) * 60_000;
        }
    }
    Some(ms as f64)
}
