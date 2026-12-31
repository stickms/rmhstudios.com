//! Time-zone arithmetic on the browser's own `Intl` (`lib/toolbox/timezones.ts`): the caller says what a zone's wall
//! clock reads at an instant, and this works out offsets and goes the other way. No zone database is carried.

use crate::calc::html::esc;
use crate::calc::toolbox::time::{Date, days};
use crate::icons::{Icon, markup};
use crate::ui::button::GHOST_ICON_SM;

pub const STORAGE_KEY: &str = "rmh.toolbox.timezones";
pub const DEFAULT_ZONES: [&str; 4] = ["UTC", "America/New_York", "Europe/London", "Asia/Tokyo"];
pub const MAX_ZONES: usize = 24;

/// A starting list for a browser that cannot say which zones it has.
pub const FALLBACK_ZONES: [&str; 19] = [
    "UTC",
    "America/Los_Angeles",
    "America/Denver",
    "America/Chicago",
    "America/New_York",
    "America/Sao_Paulo",
    "Europe/London",
    "Europe/Paris",
    "Europe/Berlin",
    "Europe/Moscow",
    "Africa/Lagos",
    "Africa/Johannesburg",
    "Asia/Dubai",
    "Asia/Kolkata",
    "Asia/Shanghai",
    "Asia/Tokyo",
    "Asia/Singapore",
    "Australia/Sydney",
    "Pacific/Auckland",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Wall {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
}

impl Wall {
    pub fn date(&self) -> Date {
        Date { year: self.year, month: self.month, day: self.day }
    }

    /// The instant it would be in UTC.
    pub fn naive(&self) -> f64 {
        (days(self.date()) * 86_400 + self.hour * 3600 + self.minute * 60 + self.second) as f64 * 1000.0
    }
}

/// Minutes ahead of UTC at `ms`, in the zone `wall` reads.
pub fn offset_minutes(ms: f64, wall: &impl Fn(f64) -> Wall) -> i64 {
    let truncated = (ms / 1000.0).floor() * 1000.0;
    ((wall(ms).naive() - truncated) / 60_000.0).round() as i64
}

/// The instant at which the zone's wall clock reads `at`. A time skipped by a spring change lands past the gap; one
/// repeated in the autumn takes the first.
pub fn to_utc(at: Wall, wall: &impl Fn(f64) -> Wall) -> f64 {
    let naive = at.naive();
    let before = offset_minutes(naive - 43_200_000.0, wall);
    let after = offset_minutes(naive + 43_200_000.0, wall);
    for offset in [before.max(after), before.min(after)] {
        let guess = naive - offset as f64 * 60_000.0;
        if offset_minutes(guess, wall) == offset {
            return guess;
        }
    }
    naive - before.min(after) as f64 * 60_000.0
}

/// `UTC+05:30`, `UTC−03:00`, `UTC`.
pub fn format_offset(minutes: i64) -> String {
    if minutes == 0 {
        return "UTC".to_owned();
    }
    let sign = if minutes > 0 { '+' } else { '−' };
    let abs = minutes.abs();
    format!("UTC{sign}{:02}:{:02}", abs / 60, abs % 60)
}

/// +1 when `b` is the next calendar day after `a`.
pub fn day_difference(a: &Wall, b: &Wall) -> i64 {
    days(b.date()) - days(a.date())
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum DayPart {
    Work,
    Edge,
    Night,
}

pub fn day_part(hour: i64) -> DayPart {
    match hour {
        9..18 => DayPart::Work,
        7..9 | 18..22 => DayPart::Edge,
        _ => DayPart::Night,
    }
}

impl DayPart {
    pub fn id(self) -> &'static str {
        match self {
            DayPart::Work => "work",
            DayPart::Edge => "edge",
            DayPart::Night => "night",
        }
    }
}

pub fn label(zone: &str) -> String {
    zone.replace('_', " ").replace('/', " / ")
}

/// The saved list, if every name in it is a zone; the usual four if not.
pub fn saved(json: Option<&str>, valid: impl Fn(&str) -> bool) -> Vec<String> {
    json.and_then(|json| serde_json::from_str::<Vec<String>>(json).ok())
        .filter(|list| list.iter().all(|zone| valid(zone)))
        .map(|mut list| {
            list.truncate(MAX_ZONES);
            list
        })
        .unwrap_or_else(|| DEFAULT_ZONES.map(str::to_owned).to_vec())
}

/// The listed zone that what was typed names.
pub fn find<'a>(typed: &str, zones: &'a [String]) -> Option<&'a String> {
    let wanted = typed.trim().to_lowercase().replace(' ', "_");
    zones.iter().find(|zone| zone.to_lowercase() == wanted)
}

/// `asia/ho_chi_minh` as zone names are written; a name with a capital in it is left as typed.
pub fn capitalised(name: &str) -> String {
    if name.chars().any(char::is_uppercase) {
        return name.to_owned();
    }
    let mut start = true;
    name.chars()
        .map(|c| {
            let out = if start { c.to_ascii_uppercase() } else { c };
            start = matches!(c, '/' | '_' | '-');
            out
        })
        .collect()
}

/// One zone of the board.
pub struct Row {
    pub zone: String,
    /// `UTC+05:30 · working hours`.
    pub meta: String,
    pub time: String,
    pub day: String,
    /// The local hour and its part of the day, for the 24 hours around the moment; the 13th is the moment.
    pub hours: Vec<(i64, DayPart)>,
    pub remove: String,
}

/// A zone not yet read: the size of what comes.
pub fn blank(zone: &str) -> Row {
    Row {
        zone: zone.to_owned(),
        meta: "—".to_owned(),
        time: "--:--".to_owned(),
        day: "—".to_owned(),
        hours: Vec::new(),
        remove: String::new(),
    }
}

pub fn row(r: &Row) -> String {
    let cells: String = (0..24)
        .map(|i| {
            let now = if i == 12 { " data-now" } else { "" };
            match r.hours.get(i) {
                Some((hour, part)) => format!(r#"<i data-part="{}"{now}><b></b>{hour}</i>"#, part.id()),
                None => format!("<i{now}><b></b>·</i>"),
            }
        })
        .collect();
    format!(
        r#"<li class="ck-zone" data-zone="{zone}"><span class="ck-where"><bdi class="ck-name">{name}</bdi><span class="t-meta">{meta}</span></span><span class="ck-at"><span class="ck-time" dir="ltr">{time}</span><span class="t-meta">{day}</span></span><button type="button" data-slot="button" data-variant="ghost" data-size="icon" class="{GHOST_ICON_SM} ck-remove" data-act="remove" aria-label="{remove}" title="{remove}">{icon}</button><span class="ck-strip" dir="ltr" aria-hidden="true">{cells}</span></li>"#,
        zone = esc(&r.zone),
        name = esc(&label(&r.zone)),
        meta = esc(&r.meta),
        time = esc(&r.time),
        day = esc(&r.day),
        remove = esc(&r.remove),
        icon = markup(Icon::Trash2, ""),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::calc::toolbox::time::from_days;

    fn at(y: i64, mo: i64, d: i64, h: i64, mi: i64) -> Wall {
        Wall { year: y, month: mo, day: d, hour: h, minute: mi, second: 0 }
    }

    /// A zone of the tests: `std` minutes ahead of UTC, an hour more between the two UTC instants.
    fn zone(std: i64, summer: Option<(Wall, Wall)>) -> impl Fn(f64) -> Wall {
        move |ms: f64| {
            let ahead = match summer {
                Some((from, to)) if ms >= from.naive() && ms < to.naive() => std + 60,
                _ => std,
            };
            let s = (ms / 1000.0).floor() as i64 + ahead * 60;
            let date = from_days(s.div_euclid(86_400));
            let t = s.rem_euclid(86_400);
            at(date.year, date.month, date.day, t / 3600, t / 60 % 60)
        }
    }

    fn berlin() -> impl Fn(f64) -> Wall {
        zone(60, Some((at(2026, 3, 29, 1, 0), at(2026, 10, 25, 1, 0))))
    }

    #[test]
    fn reads_offsets() {
        let now = at(2026, 7, 15, 12, 0).naive();
        assert_eq!(offset_minutes(now, &zone(330, None)), 330);
        assert_eq!(offset_minutes(now, &zone(-300, None)), -300);
        assert_eq!(offset_minutes(now, &berlin()), 120);
        assert_eq!(format_offset(330), "UTC+05:30");
        assert_eq!(format_offset(-180), "UTC−03:00");
        assert_eq!(format_offset(0), "UTC");
    }

    #[test]
    fn goes_from_a_wall_time_to_the_instant() {
        let zone = berlin();
        assert_eq!(to_utc(at(2026, 3, 1, 9, 0), &zone), at(2026, 3, 1, 8, 0).naive());
        // Skipped by the spring change: past the gap.
        let gap = to_utc(at(2026, 3, 29, 2, 30), &zone);
        assert_eq!(gap, at(2026, 3, 29, 1, 30).naive());
        assert_eq!(zone(gap).hour, 3);
        // Repeated by the autumn change: the first one.
        assert_eq!(to_utc(at(2026, 10, 25, 2, 30), &zone), at(2026, 10, 25, 0, 30).naive());
    }

    #[test]
    fn counts_days_and_names_parts() {
        let instant = at(2026, 11, 20, 22, 0).naive();
        let (la, auckland) = (zone(-480, None), zone(780, None));
        assert_eq!(day_difference(&la(instant), &auckland(instant)), 1);
        assert_eq!(day_part(10), DayPart::Work);
        assert_eq!(day_part(19), DayPart::Edge);
        assert_eq!(day_part(8), DayPart::Edge);
        assert_eq!(day_part(3), DayPart::Night);
    }

    #[test]
    fn keeps_a_list_only_when_every_name_is_a_zone() {
        let valid = |z: &str| z != "Mars/Olympus";
        assert_eq!(saved(Some(r#"["Europe/Paris"]"#), valid), ["Europe/Paris"]);
        assert_eq!(saved(Some("[]"), valid), Vec::<String>::new());
        assert_eq!(saved(Some(r#"["Mars/Olympus"]"#), valid), DEFAULT_ZONES);
        assert_eq!(saved(Some("7"), valid), DEFAULT_ZONES);
        assert_eq!(saved(None, valid), DEFAULT_ZONES);
        let many = serde_json::to_string(&vec!["UTC"; 30]).unwrap_or_default();
        assert_eq!(saved(Some(&many), valid).len(), MAX_ZONES);
        let zones = vec!["America/New_York".to_owned()];
        assert_eq!(find(" america/new york ", &zones), zones.first());
        assert_eq!(find("Atlantis", &zones), None);
        assert_eq!(capitalised("asia/ho_chi_minh"), "Asia/Ho_Chi_Minh");
        assert_eq!(capitalised("America/Port-au-Prince"), "America/Port-au-Prince");
    }
}
