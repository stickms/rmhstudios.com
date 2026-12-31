//! Election night by the clock: the closing chart's rows (`site/MareyChart.tsx`), the hours of the table
//! (`PollClosings.tsx`) and what to watch (`lib/elections/watch.ts`).

use std::collections::HashMap;

use super::calendar::days;
use super::{Closing, Race};

/// Where the chart starts, and what it leaves on the right, in its own units.
pub const LEFT: f64 = 40.0;
pub const RIGHT: f64 = 64.0;
/// The least width the chart is drawn at, and the width it is sent at.
pub const LEAST: f64 = 720.0;
pub const SENT: f64 = 1000.0;

fn office_weight(office: &str) -> u8 {
    match office {
        "president" => 0,
        "senate" => 1,
        "governor" => 2,
        _ => 3,
    }
}

/// "7 p.m." or "7:30 p.m." to minutes after midnight.
pub fn minutes_of_et(display: &str) -> Option<u32> {
    let text = display.to_ascii_lowercase();
    let bytes = text.as_bytes();
    let digit = |i: usize| bytes.get(i).filter(|b| b.is_ascii_digit()).map(|b| u32::from(b - b'0'));
    (0..bytes.len()).find_map(|start| {
        let mut at = start;
        let mut hour = digit(at)?;
        at += 1;
        if let Some(second) = digit(at) {
            hour = hour * 10 + second;
            at += 1;
        }
        let mut minute = 0;
        if bytes.get(at) == Some(&b':') {
            minute = digit(at + 1)? * 10 + digit(at + 2)?;
            at += 3;
        }
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        let half = *bytes.get(at)?;
        if half != b'a' && half != b'p' {
            return None;
        }
        at += 1;
        if bytes.get(at) == Some(&b'.') {
            at += 1;
        }
        (bytes.get(at) == Some(&b'm')).then(|| (hour % 12 + if half == b'p' { 12 } else { 0 }) * 60 + minute)
    })
}

pub fn clock24(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

/// The Eastern wall clock at an instant, `HH:MM`.
pub fn et_clock(at: i64) -> String {
    let day = at.div_euclid(86_400_000);
    let mut year = 1970 + day / 366;
    while days(year + 1, 1, 1) <= day {
        year += 1;
    }
    let sunday = |month: i64, n: i64| {
        let first = days(year, month, 1);
        first + (7 - (first + 4).rem_euclid(7)) % 7 + 7 * n
    };
    // Since 2007: from 07:00 UTC on March's second Sunday to 06:00 UTC on November's first.
    let summer = at >= sunday(3, 1) * 86_400_000 + 7 * 3_600_000 && at < sunday(11, 0) * 86_400_000 + 6 * 3_600_000;
    let local = at - if summer { 4 } else { 5 } * 3_600_000;
    let minutes = local.rem_euclid(86_400_000) / 60_000;
    clock24(minutes as u32)
}

/// One state's line of the chart.
pub struct Line {
    pub postal: String,
    pub at: i64,
    /// As the feed prints it.
    pub display: String,
    pub hhmm: String,
    pub called: bool,
    /// The winner's letter: `D`, `R` or `I`.
    pub party: Option<&'static str>,
}

/// A line for each state, in the order its polls close. `ms` reads an instant.
pub fn lines(closings: &HashMap<String, Closing>, races: &[Race], ms: impl Fn(&str) -> i64) -> Vec<Line> {
    let mut best: HashMap<&str, &Race> = HashMap::new();
    for race in races {
        match best.get(race.state.as_str()) {
            Some(kept) if office_weight(&race.office) >= office_weight(&kept.office) => {}
            _ => drop(best.insert(&race.state, race)),
        }
    }
    let mut lines: Vec<Line> = closings
        .iter()
        .map(|(postal, closing)| {
            let race = best.get(postal.as_str());
            let called = race.is_some_and(|race| race.status == "called");
            let party = race.filter(|_| called).and_then(|race| race.winner_party.as_deref()).map(|p| match p {
                "DEM" => "D",
                "GOP" => "R",
                _ => "I",
            });
            Line {
                postal: postal.clone(),
                at: ms(&closing.iso),
                display: closing.display_et.clone(),
                hhmm: minutes_of_et(&closing.display_et).map_or_else(|| closing.display_et.clone(), clock24),
                called,
                party,
            }
        })
        .collect();
    lines.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.postal.cmp(&b.postal)));
    lines
}

/// The chart's time scale: where an instant falls, from 0 to 1 across the drawing between [`LEFT`] and [`RIGHT`].
pub fn scale(lines: &[Line]) -> (f64, f64) {
    let first = lines.first().map_or(0, |l| l.at) as f64;
    let last = lines.last().map_or(0, |l| l.at) as f64;
    let span = (last - first).max(30.0 * 60_000.0);
    (first - span * 0.04, first + span * 1.04)
}

/// The states closing at each instant.
pub struct Hour {
    pub iso: String,
    pub display: String,
    pub states: Vec<String>,
}

pub fn hours(closings: &HashMap<String, Closing>) -> Vec<Hour> {
    let mut by: Vec<(&String, &Closing)> = closings.iter().collect();
    by.sort_by(|a, b| a.1.iso.cmp(&b.1.iso).then_with(|| a.0.cmp(b.0)));
    let mut hours: Vec<Hour> = Vec::new();
    for (postal, closing) in by {
        match hours.last_mut() {
            Some(hour) if hour.iso == closing.iso => hour.states.push(postal.clone()),
            _ => hours.push(Hour {
                iso: closing.iso.clone(),
                display: closing.display_et.clone(),
                states: vec![postal.clone()],
            }),
        }
    }
    hours
}

/// The competitive races still open whose polls close together.
pub struct Watch<'a> {
    /// Empty when the source gave no time.
    pub iso: String,
    pub display: String,
    pub races: Vec<&'a Race>,
}

fn competitive(race: &Race) -> bool {
    match (race.status.as_str(), race.rating.as_deref()) {
        ("called", _) | (_, None) => false,
        (_, Some("tossup")) => true,
        (_, Some(rating)) => race.office != "house" && matches!(rating, "lean-dem" | "lean-rep"),
    }
}

pub fn watch<'a>(races: &'a [Race], closings: &HashMap<String, Closing>) -> Vec<Watch<'a>> {
    let mut groups: Vec<Watch<'a>> = Vec::new();
    for race in races.iter().filter(|race| competitive(race)) {
        let closing = closings.get(&race.state);
        let iso = closing.map_or("", |c| c.iso.as_str());
        match groups.iter_mut().find(|g| g.iso == iso) {
            Some(group) => group.races.push(race),
            None => groups.push(Watch {
                iso: iso.to_owned(),
                display: closing.map_or_else(String::new, |c| c.display_et.clone()),
                races: vec![race],
            }),
        }
    }
    groups.sort_by(|a, b| match (a.iso.is_empty(), b.iso.is_empty()) {
        (false, false) => a.iso.cmp(&b.iso),
        (a, b) => a.cmp(&b),
    });
    for group in &mut groups {
        group.races.sort_by(|a, b| {
            let toss = |r: &Race| r.rating.as_deref() != Some("tossup");
            toss(a)
                .cmp(&toss(b))
                .then_with(|| office_weight(&a.office).cmp(&office_weight(&b.office)))
                .then_with(|| a.label.cmp(&b.label))
        });
        group.races.truncate(8);
    }
    groups
}
