//! The page's spelling of figures and times (dashboard.go, home.go). Durations are in milliseconds.

use site_svc::gotime;

use crate::gofmt::esc;
use crate::store::human_duration;

pub const DATE_TIME: &str = "2 Jan 2006, 15:04 UTC";
pub const TIME: &str = "15:04:05 UTC";
pub const DATE: &str = "2 Jan 2006";
pub const CLOCK: &str = "15:04 UTC";
pub const DAY: &str = "2 Jan";
pub const ISSUE: &str = "15:04 UTC, 2 January";

pub fn pct(p: Option<f64>) -> String {
    match p {
        None => "—".into(),
        Some(p) if p >= 100.0 => "100%".into(),
        // Never rounded up to 100.
        Some(p) => format!("{:.2}%", (p * 100.0).floor() / 100.0),
    }
}

pub fn ms(p: Option<f64>) -> String {
    match p {
        None => "—".into(),
        Some(p) if p < 10.0 => format!("{p:.1} ms"),
        Some(p) => format!("{:.0} ms", p.round()),
    }
}

pub fn secs(p: Option<i64>) -> String {
    p.map_or_else(|| "—".into(), |s| human_duration(s * 1000))
}

pub fn count(n: i64) -> String {
    let s = n.to_string();
    if n < 10_000 {
        return s;
    }
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn bytes(n: i64) -> String {
    if n <= 0 {
        "—".into()
    } else if n < 1024 {
        format!("{n} B")
    } else if n < 1 << 20 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{:.1} MB", n as f64 / f64::from(1 << 20))
    }
}

/// A UTC time the script can write again in local time.
pub fn time_tag(at: i64, layout: &str) -> String {
    if at == 0 {
        return "—".into();
    }
    let kind = match layout {
        TIME => "time",
        DATE => "date",
        CLOCK => "clock",
        DAY => "day",
        ISSUE => "issue",
        _ => "datetime",
    };
    format!(
        "<time datetime=\"{}\" data-ts=\"{at}\" data-fmt=\"{kind}\">{}</time>",
        gotime::iso(at),
        esc(&gotime::format(at, layout))
    )
}

/// "3m ago", which the script keeps counting.
pub fn rel_ago(at: i64, now: i64) -> String {
    if at == 0 {
        return "never".into();
    }
    format!("<span data-ago=\"{at}\">{} ago</span>", human_duration(now - at))
}

/// A span as Go holds it, in nanoseconds: one too long for 64 bits wraps, and reads as Go would read it.
pub fn go_span(millis: i64) -> i64 {
    millis.wrapping_mul(1_000_000) / 1_000_000
}

/// "22 min", "4 h 12 m", "3 d 2 h".
pub fn dur(millis: i64) -> String {
    let s = go_span(millis).max(0) / 1000;
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else if s < 86_400 {
        let (h, m) = (s / 3600, s / 60 % 60);
        if m == 0 { format!("{h} h") } else { format!("{h} h {m} m") }
    } else {
        let (d, h) = (s / 86_400, s / 3600 % 24);
        if h == 0 { format!("{d} d") } else { format!("{d} d {h} h") }
    }
}

pub fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn title_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
