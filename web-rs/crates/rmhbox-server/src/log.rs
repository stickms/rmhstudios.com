//! `server/shared/logger.ts`: one JSON object to a line.

use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value};

/// debug, info, warn, error.
static THRESHOLD: LazyLock<u8> =
    LazyLock::new(|| match std::env::var("LOG_LEVEL").unwrap_or_default().to_ascii_lowercase().as_str() {
        "debug" => 10,
        "info" => 20,
        "warn" => 30,
        "error" => 40,
        "silent" => 100,
        _ if std::env::var("NODE_ENV").is_ok_and(|v| v == "production") => 20,
        _ => 10,
    });

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// `new Date(ms).toISOString()`.
pub fn iso(ms: u64) -> String {
    let (secs, ms) = (ms / 1000, ms % 1000);
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{ms:03}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

fn write(level: &str, severity: u8, event: &str, fields: Value) {
    if severity < *THRESHOLD {
        return;
    }
    let mut line = Map::new();
    line.insert("level".into(), level.into());
    line.insert("service".into(), "rmhbox".into());
    line.insert("timestamp".into(), iso(now_ms()).into());
    line.insert("event".into(), event.into());
    if let Value::Object(fields) = fields {
        line.extend(fields);
    }
    let line = Value::Object(line);
    if severity >= 30 {
        eprintln!("{line}");
    } else {
        println!("{line}");
    }
}

pub fn debug(event: &str, fields: Value) {
    write("debug", 10, event, fields);
}
pub fn info(event: &str, fields: Value) {
    write("info", 20, event, fields);
}
pub fn warn(event: &str, fields: Value) {
    write("warn", 30, event, fields);
}
pub fn error(event: &str, fields: Value) {
    write("error", 40, event, fields);
}
