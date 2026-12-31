//! The calendar file (`buildIcs` in `lib/dunesday/state.ts`), and `encodeURIComponent` for the addresses that carry one.

use super::date;

pub struct Day {
    pub date: String,
    pub minutes: f64,
    pub summary: String,
    pub lines: Vec<String>,
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace('\n', "\\n")
}

/// RFC 5545 line folding, counted in UTF-16 units as the TypeScript counts them.
fn fold(line: &str) -> String {
    let mut rest: Vec<u16> = line.encode_utf16().collect();
    let mut out = String::new();
    while rest.len() > 74 {
        let tail = rest.split_off(74);
        out.push_str(&String::from_utf16_lossy(&rest));
        out.push_str("\r\n");
        rest = [u16::from(b' ')].into_iter().chain(tail).collect();
    }
    out.push_str(&String::from_utf16_lossy(&rest));
    out
}

/// `toISOString` without its punctuation and milliseconds.
fn stamp(ms: f64) -> String {
    let secs = (ms / 1000.0).floor() as i64;
    let (y, m, d) = date::civil(secs.div_euclid(86_400));
    let s = secs.rem_euclid(86_400);
    format!("{y}{m:02}{d:02}T{:02}{:02}{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Floating local times: 19:30 is 19:30 wherever the calendar is opened. `now` is `Date.now()`.
pub fn build(days: &[Day], watch_time: &str, now: f64) -> String {
    let (hh, mm) = watch_time.split_once(':').unwrap_or((watch_time, "00"));
    let stamp = stamp(now);
    let mut lines: Vec<String> = [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        "PRODID:-//RMH Studios//Dunesday Marathon//EN",
        "CALSCALE:GREGORIAN",
        "X-WR-CALNAME:Dunesday Marathon",
    ]
    .map(str::to_owned)
    .to_vec();
    for day in days {
        let date = day.date.replace('-', "");
        lines.extend([
            "BEGIN:VEVENT".to_owned(),
            format!("UID:dunesday-{date}@rmhstudios.com"),
            format!("DTSTAMP:{stamp}"),
            format!("DTSTART:{date}T{hh}{mm}00"),
            format!("DURATION:PT{}M", super::round(day.minutes).max(1.0) as u64),
            fold(&format!("SUMMARY:{}", escape(&day.summary))),
            fold(&format!("DESCRIPTION:{}", escape(&day.lines.join("\n")))),
            "END:VEVENT".to_owned(),
        ]);
    }
    lines.push("END:VCALENDAR".to_owned());
    lines.join("\r\n") + "\r\n"
}

pub fn encode_component(text: &str) -> String {
    let mut out = String::new();
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}
