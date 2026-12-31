//! The environment, read as go-services/pkg/config reads it: a variable set to nothing is unset.

pub fn get_string(key: &str, fallback: &str) -> String {
    match std::env::var(key) {
        Ok(v) if !v.is_empty() => v,
        _ => fallback.to_string(),
    }
}

pub fn get_int(key: &str, fallback: i64) -> i64 {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(fallback)
}

pub fn get_csv(key: &str) -> Vec<String> {
    let raw = std::env::var(key).unwrap_or_default();
    raw.split(',').map(str::trim).filter(|p| !p.is_empty()).map(String::from).collect()
}

/// A duration like "30s" or "1h30m", in milliseconds, or the fallback.
pub fn get_duration_ms(key: &str, fallback: i64) -> i64 {
    std::env::var(key).ok().and_then(|v| parse_duration_ms(&v)).unwrap_or(fallback)
}

/// Go's `time.ParseDuration`, to the millisecond.
pub fn parse_duration_ms(text: &str) -> Option<i64> {
    let (neg, mut rest) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    if rest == "0" {
        return Some(0);
    }
    if rest.is_empty() {
        return None;
    }
    let mut total = 0f64;
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let number: f64 = rest[..digits].parse().ok()?;
        rest = &rest[digits..];
        let end = rest.find(|c: char| c.is_ascii_digit() || c == '.').unwrap_or(rest.len());
        let unit = match &rest[..end] {
            "ns" => 1e-6,
            "us" | "\u{b5}s" | "\u{3bc}s" => 1e-3,
            "ms" => 1.0,
            "s" => 1e3,
            "m" => 6e4,
            "h" => 3.6e6,
            _ => return None,
        };
        total += number * unit;
        rest = &rest[end..];
    }
    Some(if neg { -(total as i64) } else { total as i64 })
}
