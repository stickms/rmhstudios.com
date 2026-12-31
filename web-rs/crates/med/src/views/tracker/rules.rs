//! The private tracker's pure rules (`engine/tracker.ts`, `engine/timeline.ts`, `engine/cycle.ts`, and the parts of
//! `engine/import.ts` the import preview reads).

use site_ui::dates::{Day, Moment};

/// Display order on the tracker.
pub const MILESTONE_TYPES: [&str; 11] = [
    "SUBMITTED",
    "COMPLETE",
    "SECONDARY",
    "SECONDARY_SUBMITTED",
    "INTERVIEW",
    "WAITLIST",
    "REJECTION",
    "ACCEPTANCE",
    "MATRICULATED",
    "WITHDRAWN",
    "HOLD",
];

/// The 50 states, DC and the five inhabited territories.
pub const HOME_STATES: &str = "AL AK AZ AR CA CO CT DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH \
    NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY DC PR GU VI AS MP";

pub const LISTS: usize = 20;
pub const ITEMS_PER_LIST: usize = 200;
pub const LIST_NAME: usize = 60;
pub const NOTE: u32 = 500;
pub const TRACKER_NOTES: u32 = 1000;
pub const SHARE_DAYS: i64 = 7;
const DAY_MS: i64 = 86_400_000;

/// Midnight UTC of a `YYYY-MM-DD` day, or None when it is not a day on the calendar.
pub fn day_at(day: &str) -> Option<Moment> {
    if day.len() != 10 {
        return None;
    }
    let text = format!("{day}T00:00:00.000Z");
    let at = Moment::read(&text)?;
    (at.iso() == text).then_some(at)
}

/// A day as the page's language writes it, `Nov 20` or (with the year) `Nov 20, 2026`.
pub fn day_words(day: &str, year: bool) -> String {
    let at = day.get(..10).and_then(day_at);
    at.map_or_else(|| day.to_owned(), |at| crate::ui::when::written(at, if year { Day::Medium } else { Day::Short }))
}

/// `(year, month 1..12)` of a moment in UTC.
fn year_month(now_ms: f64) -> (i32, u32) {
    let iso = Moment::from_ms(now_ms as i64).iso();
    (iso[..4].parse().unwrap_or(2026), iso[5..7].parse().unwrap_or(1))
}

/// The UTC month (0-based) at which a milestone starts belonging to the next entry year.
fn rolls_at(kind: &str) -> u32 {
    match kind {
        "INTERVIEW" => 6,
        "WAITLIST" | "REJECTION" | "ACCEPTANCE" | "WITHDRAWN" | "HOLD" | "MATRICULATED" => 8,
        _ => 5,
    }
}

/// The entry year of the current cycle (secondaries roll over on June 1).
pub fn current_cycle(now_ms: f64) -> i32 {
    let (year, month) = year_month(now_ms);
    if month - 1 < 5 { year } else { year + 1 }
}

/// The cycles the server accepts, newest first.
pub fn cycle_choices(now_ms: f64) -> Vec<i32> {
    let current = current_cycle(now_ms);
    (current - 3..=current + 1).rev().collect()
}

/// `2026–2027` in a left-to-right isolate.
pub fn cycle_label(cycle: i32) -> String {
    format!("\u{2066}{}\u{2013}{cycle}\u{2069}", cycle - 1)
}

/// The `min` and `max` of a milestone date input.
pub fn date_window(cycle: i32, now_ms: f64) -> (String, String) {
    let tomorrow = Moment::from_ms(now_ms as i64 + DAY_MS).iso()[..10].to_owned();
    let end = format!("{cycle}-08-31");
    (format!("{}-05-01", cycle - 1), if end < tomorrow { end } else { tomorrow })
}

/// Why a milestone date cannot be written: not a day, outside the cycle's window, or after tomorrow.
pub fn date_problem(cycle: i32, date: &str, now_ms: f64) -> bool {
    if day_at(date).is_none() {
        return true;
    }
    let tomorrow = Moment::from_ms(now_ms as i64 + DAY_MS).iso();
    let (from, end) = (format!("{}-05-01", cycle - 1), format!("{cycle}-08-31"));
    date < from.as_str() || date > end.as_str() || date > &tomorrow[..10]
}

pub fn account_old_enough(created_ms: i64, now_ms: f64) -> bool {
    now_ms as i64 - created_ms >= SHARE_DAYS * DAY_MS
}

/// The milestone types an application has not set yet, in display order.
pub fn unset_types(set: &[&str]) -> Vec<&'static str> {
    MILESTONE_TYPES.into_iter().filter(|t| !set.contains(t)).collect()
}

/// Which earlier milestone a step is measured from, first match wins.
fn measured_from(kind: &str) -> &'static [&'static str] {
    match kind {
        "COMPLETE" => &["SUBMITTED"],
        "SECONDARY" => &["COMPLETE"],
        "SECONDARY_SUBMITTED" => &["SECONDARY"],
        "INTERVIEW" => &["COMPLETE", "SECONDARY_SUBMITTED"],
        "WAITLIST" | "REJECTION" | "ACCEPTANCE" | "HOLD" => &["INTERVIEW", "COMPLETE", "SECONDARY_SUBMITTED"],
        "MATRICULATED" => &["ACCEPTANCE"],
        _ => &[],
    }
}

/// The wait before a step: whole days since which earlier milestone of the same application.
pub fn wait(milestones: &[(&str, &str)], kind: &str, date: &str) -> Option<(i64, &'static str)> {
    let at = day_at(date)?.ms();
    measured_from(kind).iter().find_map(|from| {
        let (_, then) = milestones.iter().find(|(t, _)| t == from)?;
        let days = (at - day_at(then)?.ms()) / DAY_MS;
        (days >= 0).then_some((days, *from))
    })
}

/// Where a wait sits against the invites tracked for a school (`silenceOf`).
pub fn silence_position(weeks: i64, half: i64, most: i64, last: i64) -> &'static str {
    if weeks > last {
        "beyond-range"
    } else if weeks < half {
        "before-half"
    } else if weeks <= most {
        "before-most"
    } else {
        "after-most"
    }
}

/* ------------------------------ import ------------------------------ */

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
pub const IMPORT_FILE_BYTES: f64 = (2 * 1024 * 1024) as f64;
pub const IMPORT_PASTE_CHARS: u32 = 200_000;
pub const IMPORT_ACCEPT: &str = ".xlsx,.csv,.docx,.pdf,.txt";

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
fn kind_by_mime(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "text/csv" | "application/csv" | "text/comma-separated-values" => "csv",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/pdf" => "pdf",
        "text/plain" => "txt",
        _ => return None,
    })
}

#[cfg_attr(not(feature = "hydrate"), allow(dead_code))]
/// The kind of a file from its declared type and its name, or None when it is none we read.
pub fn import_kind(mime: &str, name: &str) -> Option<&'static str> {
    let mime = mime.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    let ext = name.trim().rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
    let by_ext = ext.and_then(|ext| match ext.as_str() {
        "xlsx" => Some("xlsx"),
        "csv" => Some("csv"),
        "docx" => Some("docx"),
        "pdf" => Some("pdf"),
        "txt" | "text" => Some("txt"),
        _ => None,
    });
    match mime.as_str() {
        // Windows' type for a CSV; it is a CSV only when the name says so.
        "application/vnd.ms-excel" => (by_ext == Some("csv")).then_some("csv"),
        "" | "application/octet-stream" => by_ext,
        mime => {
            let by_mime = kind_by_mime(mime)?;
            by_ext.is_none_or(|ext| ext == by_mime).then_some(by_mime)
        }
    }
}

fn cycle_of_date(kind: &str, year: i32, month: u32) -> i32 {
    if matches!(kind, "SUBMITTED" | "COMPLETE") && month == 5 {
        return year + 1;
    }
    if month - 1 < rolls_at(kind) { year } else { year + 1 }
}

/// The year a sheet left out, for a new cycle.
pub fn infer_year(kind: &str, month: u32, day: u32, cycle: i32) -> Option<i32> {
    [cycle - 1, cycle].into_iter().find(|&year| {
        let iso = format!("{year:04}-{month:02}-{day:02}");
        let (from, end) = (format!("{}-05-01", cycle - 1), format!("{cycle}-08-31"));
        // A day that has not come yet still counts: only the window decides.
        day_at(&iso).is_some() && cycle_of_date(kind, year, month) == cycle && iso >= from && iso <= end
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> f64 {
        day_at("2026-10-10").unwrap().ms() as f64
    }

    #[test]
    fn days_and_windows() {
        assert!(day_at("2026-02-30").is_none());
        assert!(date_problem(2027, "2026-04-30", now()));
        assert!(!date_problem(2027, "2026-10-11", now()));
        assert!(date_problem(2027, "2026-10-12", now()));
        assert_eq!(date_window(2027, now()), ("2026-05-01".into(), "2026-10-11".into()));
        assert_eq!(current_cycle(now()), 2027);
        assert_eq!(cycle_choices(now()), [2028, 2027, 2026, 2025, 2024]);
    }

    #[test]
    fn waits_count_from_the_right_step() {
        let steps = [("SECONDARY_SUBMITTED", "2026-07-01"), ("INTERVIEW", "2026-08-04")];
        assert_eq!(wait(&steps, "INTERVIEW", "2026-08-04"), Some((34, "SECONDARY_SUBMITTED")));
        assert_eq!(wait(&steps, "WITHDRAWN", "2026-08-04"), None);
        assert_eq!(silence_position(5, 5, 9, 20), "before-most");
        assert_eq!(silence_position(21, 5, 9, 20), "beyond-range");
    }

    #[test]
    fn files_and_years() {
        assert_eq!(import_kind("", "a.CSV"), Some("csv"));
        assert_eq!(import_kind("application/vnd.ms-excel", "a.xls"), None);
        assert_eq!(import_kind("application/pdf", "a.txt"), None);
        assert_eq!(import_kind("image/png", "a.pdf"), None);
        assert_eq!(infer_year("SECONDARY", 7, 20, 2027), Some(2026));
        assert_eq!(infer_year("INTERVIEW", 2, 3, 2027), Some(2027));
        assert_eq!(infer_year("ACCEPTANCE", 9, 3, 2027), Some(2026));
    }
}
