//! The marathon planner's arithmetic (`lib/dunesday/{marathon,schedule}.ts`, "fit" mode: films, every day alike, 15%
//! over a day's share allowed) and the schedule it draws, for the server and the browser.

use serde::{Deserialize, Serialize};

use crate::calc::html::{apart, esc, isolated};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

const MAX_DAYS: usize = 3 * 365;
pub const MAX_ITEMS: usize = 150;

#[derive(Clone, Deserialize, Serialize, PartialEq, Debug)]
pub struct Item {
    pub title: String,
    pub minutes: u32,
}

/// A day as days since 1970-01-01, from `YYYY-MM-DD`.
pub fn day_of(text: &str) -> Option<i64> {
    let mut parts = text.splitn(3, '-').map(|p| p.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || !(1970..3000).contains(&year) {
        return None;
    }
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    Some(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468)
}

/// The year, month and date of a day.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let of_era = days.rem_euclid(146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    (year + era * 400 + i64::from(month <= 2), month, of_year - (153 * shifted + 2) / 5 + 1)
}

pub fn iso(day: i64) -> String {
    let (year, month, date) = civil(day);
    format!("{year:04}-{month:02}-{date:02}")
}

pub struct PlanDay {
    pub day: i64,
    /// Which items, by their place in the list.
    pub items: Vec<usize>,
    pub minutes: u32,
}

pub struct Plan {
    pub days: Vec<PlanDay>,
    pub total: u32,
    pub per_day: u32,
    pub impossible: bool,
}

fn pack(items: &[Item], per_day: u32, start: i64) -> Vec<PlanDay> {
    let limit = f64::from(per_day) * 1.15 + 0.5;
    let mut days = Vec::new();
    let mut i = 0;
    while i < items.len() && days.len() < MAX_DAYS {
        let mut day = PlanDay { day: start + days.len() as i64, items: Vec::new(), minutes: 0 };
        // Always one on a day, however long.
        while i < items.len() && (day.items.is_empty() || f64::from(day.minutes + items[i].minutes) <= limit) {
            day.minutes += items[i].minutes;
            day.items.push(i);
            i += 1;
        }
        days.push(day);
    }
    days
}

/// The smallest daily pace, in steps of 5 minutes, that finishes by `deadline`.
pub fn plan(items: &[Item], deadline: i64, today: i64) -> Plan {
    let fits = |days: &[PlanDay]| days.last().map_or(today, |d| d.day) <= deadline;
    let done = |days: Vec<PlanDay>, per_day, impossible| {
        let total = days.iter().map(|d| d.minutes).sum();
        Plan { days, total, per_day, impossible }
    };
    let (mut low, mut high) = (1u32, 24 * 60 / 5);
    let most = pack(items, high * 5, today);
    if !fits(&most) {
        return done(most, high * 5, true);
    }
    while low < high {
        let middle = (low + high) / 2;
        if fits(&pack(items, middle * 5, today)) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    done(pack(items, high * 5, today), high * 5, false)
}

/// `2h 05m`, `45m`.
pub fn minutes(total: u32) -> String {
    let (hours, rest) = (total / 60, total % 60);
    if hours == 0 { format!("{rest}m") } else { format!("{hours}h {rest:02}m") }
}

/// A day as written before the browser names it in the reader's way (`browser/marathon.rs`).
fn written(day: i64) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    let (_, month, date) = civil(day);
    format!("{}, {} {date}", DAYS[day.rem_euclid(7) as usize], MONTHS[month as usize - 1])
}

/// The schedule as a strip of days: the evenings in all at size, the pace under it, then each day with what to watch and a bar as long as the day.
/// Nothing when there is no list or no deadline.
pub fn schedule(items: &[Item], deadline: &str, today: i64) -> String {
    let t = use_t("f-tools");
    let Some(end) = day_of(deadline) else { return String::new() };
    if items.is_empty() {
        return String::new();
    }
    if end < today {
        let past = t.s("marathon-past", "That deadline has passed - pick a later date to see a schedule.");
        return [r#"<p class="mr-note" role="status">"#, &esc(past), "</p>"].concat();
    }
    let plan = plan(items, end, today);
    let label = t.s("marathon-schedule", "Schedule");
    let mut out = [r#"<section class="mr-plan" aria-label=""#, &esc(label), "\">"].concat();
    if plan.impossible {
        let no = t.s("marathon-impossible", "Even watching around the clock this does not fit before the deadline.");
        out += &[r#"<p class="mr-note" role="status">"#, &esc(no), "</p>"].concat();
    } else {
        let finish = plan.days.last().map_or(end, |d| d.day);
        let summary = t.with(
            "marathon-summary",
            "{{total}} in total - about {{perDay}} a day finishes on {{date}}.",
            &[
                ("total", &apart(minutes(plan.total))),
                ("perDay", &apart(minutes(plan.per_day))),
                ("date", &apart(iso(finish))),
            ],
        );
        out += &[
            r#"<p class="mr-pace" aria-hidden="true" dir="ltr">"#,
            &minutes(plan.total),
            r#"</p><p class="mr-summary" role="status">"#,
            &isolated(&summary),
            "</p>",
        ]
        .concat();
    }
    let most = plan.days.iter().map(|d| d.minutes).max().unwrap_or(1).max(1);
    out += r#"<ol class="mr-days">"#;
    for day in &plan.days {
        out += &[
            r#"<li class="mr-day"><h3><time data-day datetime=""#,
            &iso(day.day),
            r#"">"#,
            &written(day.day),
            r#"</time><span>"#,
            &minutes(day.minutes),
            r#"</span></h3><i class="mr-bar" style="--w:"#,
            &format!("{:.3}", f64::from(day.minutes) / f64::from(most)),
            r#"" aria-hidden="true"></i><ul>"#,
        ]
        .concat();
        for &i in &day.items {
            out += &[r#"<li><bdi>"#, &esc(&items[i].title), "</bdi><span>", &minutes(items[i].minutes), "</span></li>"]
                .concat();
        }
        out += "</ul></li>";
    }
    out + "</ol></section>"
}

/// A shared list's line over its schedule.
pub fn intro(items: usize, deadline: &str) -> String {
    let line = use_t("f-tools").count(
        "marathon-shared-intro",
        "{{count}} title, to finish by {{date}}. Planned from today.",
        "{{count}} titles, to finish by {{date}}. Planned from today.",
        items,
    );
    line.replace("{{date}}", deadline)
}

/// The list being written, each row with its moves and its removal.
pub fn editor(items: &[Item]) -> String {
    let t = use_t("f-tools");
    let button = |act: &str, label: &str, mark: Icon, off: bool| {
        [
            r#"<button type="button" class="mr-tool" data-act=""#,
            act,
            r#"" aria-label=""#,
            &esc(label),
            if off { r#"" disabled>"# } else { r#"">"# },
            &markup(mark, ""),
            "</button>",
        ]
        .concat()
    };
    let mut out = String::new();
    for (i, item) in items.iter().enumerate() {
        out += &[
            r#"<li data-i=""#,
            &i.to_string(),
            r#""><bdi class="mr-name">"#,
            &esc(&item.title),
            r#"</bdi><span class="mr-long">"#,
            &item.minutes.to_string(),
            " ",
            &esc(t.s("marathon-min", "min")),
            "</span>",
            &button("up", t.s("marathon-up", "Move up"), Icon::ArrowUp, i == 0),
            &button("down", t.s("marathon-down", "Move down"), Icon::ArrowDown, i + 1 == items.len()),
            &button("remove", t.s("marathon-remove", "Remove"), Icon::Trash2, false),
            "</li>",
        ]
        .concat();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_read_and_written() {
        assert_eq!(day_of("1970-01-01"), Some(0));
        assert_eq!(iso(day_of("2028-02-29").unwrap()), "2028-02-29");
        assert_eq!(day_of("nonsense"), None);
    }

    #[test]
    fn the_pace_is_the_smallest_that_finishes() {
        let items: Vec<Item> = (0..6).map(|n| Item { title: n.to_string(), minutes: 120 }).collect();
        let plan = plan(&items, 102, 100);
        assert!(!plan.impossible && plan.days.len() == 3 && plan.total == 720);
        // Two films a day, with the 15% allowed over.
        assert_eq!(plan.per_day, 210);
    }

    #[test]
    fn what_cannot_fit_is_said_to() {
        let items = vec![Item { title: "a".into(), minutes: 2000 }, Item { title: "b".into(), minutes: 2000 }];
        assert!(plan(&items, 100, 100).impossible);
    }
}
