//! Documents that are no page: calendar files (`lib/events-ics.ts`, only what a single event uses) and the oEmbed
//! answer's parts (`lib/api/routes/embed.oembed.server.ts`).

use site_api::js::{self, At, DAY};

pub const SITE: &str = "https://rmhstudios.com";

/// One `VEVENT`.
pub struct Event {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub starts: At,
    pub ends: Option<At>,
    pub location: Option<String>,
    pub url: Option<String>,
    pub canceled: bool,
    pub sequence: i64,
    pub alarm_minutes: i64,
}

/// `YYYYMMDDTHHMMSSZ`.
fn stamp(at: At) -> String {
    let (year, month, day) = at.date();
    let second = at.0.rem_euclid(DAY) / 1000;
    format!("{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z", second / 3600, second / 60 % 60, second % 60)
}

/// A TEXT value (RFC 5545 §3.3.11).
fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace(';', "\\;").replace(',', "\\,").replace("\r\n", "\\n").replace('\n', "\\n")
}

/// At most 75 octets a line, a continuation behind a space, no character split.
fn fold(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let (mut taken, mut first) = (0, true);
    for c in line.chars() {
        let bytes = c.len_utf8();
        if taken + bytes > if first { 75 } else { 74 } {
            out.push_str("\r\n ");
            (taken, first) = (0, false);
        }
        out.push(c);
        taken += bytes;
    }
    out
}

/// Only `http(s)`, as the URL standard writes it, so that a stored value can never start a line of its own.
fn safe_url(raw: &str) -> Option<String> {
    let url = url::Url::parse(raw).ok()?;
    matches!(url.scheme(), "http" | "https").then(|| url.into())
}

/// `eventToICS`, as of `now`.
pub fn calendar(event: &Event, now: At) -> String {
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_owned(),
        "VERSION:2.0".to_owned(),
        "PRODID:-//RMH Studios//RMHEvents//EN".to_owned(),
        "CALSCALE:GREGORIAN".to_owned(),
        "METHOD:PUBLISH".to_owned(),
        "BEGIN:VEVENT".to_owned(),
        format!("UID:{}@rmhstudios.com", event.id),
        format!("DTSTAMP:{}", stamp(now)),
        format!("DTSTART:{}", stamp(event.starts)),
    ];
    lines.extend(event.ends.map(|ends| format!("DTEND:{}", stamp(ends))));
    lines.push(format!("SUMMARY:{}", escape(&event.title)));
    let text = |name: &str, value: &Option<String>| {
        value.as_deref().filter(|value| !value.is_empty()).map(|value| format!("{name}:{}", escape(value)))
    };
    lines.extend(text("DESCRIPTION", &event.description));
    lines.extend(text("LOCATION", &event.location));
    lines.extend(event.url.as_deref().and_then(safe_url).map(|url| format!("URL:{url}")));
    lines.push(format!("STATUS:{}", if event.canceled { "CANCELLED" } else { "CONFIRMED" }));
    if event.sequence > 0 {
        lines.push(format!("SEQUENCE:{}", event.sequence));
    }
    if event.alarm_minutes > 0 {
        lines.extend([
            "BEGIN:VALARM".to_owned(),
            "ACTION:DISPLAY".to_owned(),
            format!("DESCRIPTION:{}", escape(&event.title)),
            format!("TRIGGER:-PT{}M", event.alarm_minutes),
            "END:VALARM".to_owned(),
        ]);
    }
    lines.extend(["END:VEVENT".to_owned(), "END:VCALENDAR".to_owned()]);
    let lines: Vec<String> = lines
        .iter()
        .map(|line| fold(&line.chars().filter(|c| *c == '\t' || !(*c < ' ' || *c == '\u{7f}')).collect::<String>()))
        .collect();
    lines.join("\r\n") + "\r\n"
}

/// The post an address of ours is of: `/u/{handle}/post/{id}` or `/embed/post/{id}`.
pub fn post_of(address: &str) -> Option<String> {
    let parsed = url::Url::parse(address).ok()?;
    let host = parsed.host_str().unwrap_or("");
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host != "rmhstudios.com" && host != "localhost" {
        return None;
    }
    let parts: Vec<&str> = parsed.path().split('/').collect();
    let after_handle = parts
        .windows(4)
        .skip(1)
        .find(|at| at[0] == "u" && !at[1].is_empty() && at[2] == "post" && !at[3].is_empty())
        .map(|at| at[3]);
    let embedded = || {
        let found = parts.windows(3).skip(1).find(|at| at[0] == "embed" && at[1] == "post" && !at[2].is_empty());
        found.map(|at| at[2])
    };
    after_handle.or_else(embedded).map(str::to_owned)
}

pub fn xml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&apos;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

/// `previewTextFor`: the warning's reason in place of the text when there is one.
pub fn preview_text(content: Option<&str>, warning: Option<&str>) -> String {
    match warning.map(js::trim).filter(|reason| !reason.is_empty()) {
        Some(reason) => format!("Content warning: {reason}"),
        None => content.unwrap_or("").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calendar_is_folded_and_escaped() {
        let event = Event {
            id: "poll-1".into(),
            title: "a; b, c\\ d\ne".into(),
            description: Some("é".repeat(60)),
            starts: At(0),
            ends: None,
            location: Some(String::new()),
            url: Some("javascript:alert(1)".into()),
            canceled: false,
            sequence: 0,
            alarm_minutes: 0,
        };
        let text = calendar(&event, At(3_723_000));
        assert!(text.contains("DTSTAMP:19700101T010203Z\r\nDTSTART:19700101T000000Z\r\n"));
        assert!(text.contains("SUMMARY:a\\; b\\, c\\\\ d\\ne\r\n"));
        assert!(text.split("\r\n").all(|line| line.len() <= 75));
        assert!(!text.contains("URL:") && !text.contains("LOCATION:"));
    }

    #[test]
    fn only_our_posts_are_embedded() {
        assert_eq!(post_of("https://www.rmhstudios.com/u/ada/post/abc?x=1").as_deref(), Some("abc"));
        assert_eq!(post_of("https://rmhstudios.com/embed/post/abc").as_deref(), Some("abc"));
        assert_eq!(post_of("https://example.com/u/ada/post/abc"), None);
        assert_eq!(post_of("/u/ada/post/abc"), None);
    }
}
